#![allow(dead_code)]

use crate::net::{DiscoveredLanHost, NetEvent, TransportKind};
use game_core::protocol::MAX_PACKET_BYTES;
use game_core::{
    decode_bincode_payload, decode_json, encode_bincode_frame, encode_json, ClientMessage,
    ClientPlatform, GamePhase, LanDiscoveryBeacon, MatchState, PlayerColor, PlayerId,
    ProtocolErrorCode, ServerMessage, LAN_DISCOVERY_UDP_PORT, PROTOCOL_VERSION, VERSION,
};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::mpsc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::{info, warn};

const MDNS_SERVICE_TYPE: &str = "_victoryatsea._tcp.local.";

/// Reads a single 4-byte Big-Endian length-prefixed Bincode packet from a TCP stream.
async fn read_bincode_frame<T, R>(reader: &mut R) -> std::io::Result<T>
where
    T: for<'de> serde::Deserialize<'de>,
    R: AsyncReadExt + Unpin,
{
    let mut len_buf = [0_u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let payload_len = u32::from_be_bytes(len_buf) as usize;
    if payload_len == 0 || payload_len > MAX_PACKET_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid frame size {payload_len}"),
        ));
    }
    let mut payload = vec![0_u8; payload_len];
    reader.read_exact(&mut payload).await?;
    decode_bincode_payload(&payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
}

async fn write_bincode_frame<T, W>(writer: &mut W, msg: &T) -> std::io::Result<()>
where
    T: serde::Serialize,
    W: AsyncWriteExt + Unpin,
{
    let frame = encode_bincode_frame(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    writer.write_all(&frame).await?;
    writer.flush().await
}

/// Hosts an authoritative zero-config LAN match:
/// - Broadcasts `LanDiscoveryBeacon` JSON every 1.5s on UDP 47878
/// - Registers `_victoryatsea._tcp.local.` mDNS service
/// - Accepts one TCP guest peer on `tcp_port` and runs authoritative `MatchState`
pub async fn run_lan_host(
    host_name: String,
    host_color: PlayerColor,
    tcp_port: u16,
    mut local_out_rx: UnboundedReceiver<ClientMessage>,
    ev_tx: mpsc::Sender<NetEvent>,
) {
    let listener = match TcpListener::bind(("0.0.0.0", tcp_port)).await {
        Ok(l) => l,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!("LAN TCP bind failed: {e}")));
            return;
        }
    };

    // Register optional mDNS announcement for Wi-Fi networks that prefer Bonjour/Avahi
    let _mdns_guard = register_mdns_service(&host_name, tcp_port, host_color);

    // Spawn periodic UDP broadcast beacon until guest connects
    let beacon = LanDiscoveryBeacon::new(host_name.clone(), tcp_port, host_color);
    let beacon_stop = tokio::sync::Notify::new();
    let stop_handle = std::sync::Arc::new(beacon_stop);
    let stop_clone = stop_handle.clone();
    tokio::spawn(async move {
        if let Ok(udp) = UdpSocket::bind(("0.0.0.0", 0)).await {
            let _ = udp.set_broadcast(true);
            let target = SocketAddrV4::new(Ipv4Addr::BROADCAST, LAN_DISCOVERY_UDP_PORT);
            if let Ok(json) = encode_json(&beacon) {
                loop {
                    let _ = udp.send_to(json.as_bytes(), target).await;
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(1500)) => {}
                        _ = stop_clone.notified() => break,
                    }
                }
            }
        }
    });

    info!(port = tcp_port, "LAN host waiting for challenger...");
    let (stream, peer_addr) = match listener.accept().await {
        Ok(conn) => conn,
        Err(e) => {
            stop_handle.notify_one();
            let _ = ev_tx.send(NetEvent::Error(format!("LAN accept failed: {e}")));
            return;
        }
    };
    stop_handle.notify_one();

    let _ = ev_tx.send(NetEvent::Connected {
        transport: TransportKind::LanHost,
        endpoint: peer_addr.to_string(),
    });

    let (mut reader, mut writer) = stream.into_split();
    let mut match_state = MatchState::with_colors(host_color, host_color.opposite());
    let mut guest_name = format!("Peer-{}", peer_addr.ip());

    // Wait for initial Hello or start immediately
    if let Ok(ClientMessage::Hello {
        protocol_version,
        player_name,
        ..
    }) = read_bincode_frame::<ClientMessage, _>(&mut reader).await
    {
        if protocol_version != PROTOCOL_VERSION {
            let _ = write_bincode_frame(
                &mut writer,
                &ServerMessage::Error {
                    code: ProtocolErrorCode::VersionMismatch,
                    message: format!("Expected protocol v{PROTOCOL_VERSION}"),
                },
            )
            .await;
            return;
        }
        if !player_name.trim().is_empty() {
            guest_name = player_name;
        }
    }

    // Notify both Host (local) and Guest (remote)
    let _ = ev_tx.send(NetEvent::ServerMsg(ServerMessage::MatchReady {
        opponent_name: guest_name.clone(),
        your_id: PlayerId::PlayerOne,
        your_color: host_color,
    }));
    let _ = write_bincode_frame(
        &mut writer,
        &ServerMessage::MatchReady {
            opponent_name: host_name,
            your_id: PlayerId::PlayerTwo,
            your_color: host_color.opposite(),
        },
    )
    .await;

    // Authoritative host loop processing both Host (PlayerOne) and Guest (PlayerTwo) messages
    loop {
        tokio::select! {
            local_msg = local_out_rx.recv() => {
                let Some(msg) = local_msg else { break; };
                if let Err(err) = handle_authoritative_msg(
                    &mut match_state,
                    PlayerId::PlayerOne,
                    msg,
                    &ev_tx,
                    &mut writer,
                ).await {
                    warn!(error = %err, "LAN host local send error");
                    break;
                }
            }
            remote_res = read_bincode_frame::<ClientMessage, _>(&mut reader) => {
                match remote_res {
                    Ok(msg) => {
                        if let Err(err) = handle_authoritative_msg(
                            &mut match_state,
                            PlayerId::PlayerTwo,
                            msg,
                            &ev_tx,
                            &mut writer,
                        ).await {
                            warn!(error = %err, "LAN host remote handling error");
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = ev_tx.send(NetEvent::ServerMsg(ServerMessage::OpponentDisconnected {
                            reason: format!("LAN peer closed connection: {e}"),
                        }));
                        break;
                    }
                }
            }
        }
    }
}

async fn handle_authoritative_msg<W: AsyncWriteExt + Unpin>(
    match_state: &mut MatchState,
    sender: PlayerId,
    msg: ClientMessage,
    local_tx: &mpsc::Sender<NetEvent>,
    guest_writer: &mut W,
) -> std::io::Result<()> {
    match msg {
        ClientMessage::SubmitFleet { placements } => match match_state.submit_fleet(sender, placements) {
            Ok(both_ready) => {
                if sender == PlayerId::PlayerOne {
                    write_bincode_frame(guest_writer, &ServerMessage::OpponentFleetReady).await?;
                } else {
                    let _ = local_tx.send(NetEvent::ServerMsg(ServerMessage::OpponentFleetReady));
                }
                if both_ready {
                    let start = ServerMessage::BattleStarted {
                        first_turn: PlayerId::PlayerOne,
                    };
                    let _ = local_tx.send(NetEvent::ServerMsg(start.clone()));
                    write_bincode_frame(guest_writer, &start).await?;
                }
            }
            Err(err) => {
                let err_msg = ServerMessage::Error {
                    code: ProtocolErrorCode::InvalidFleet,
                    message: err.to_string(),
                };
                if sender == PlayerId::PlayerOne {
                    let _ = local_tx.send(NetEvent::ServerMsg(err_msg));
                } else {
                    write_bincode_frame(guest_writer, &err_msg).await?;
                }
            }
        },
        ClientMessage::CommitTurnVolley { targets } => match match_state.commit_volley(sender, targets) {
            Ok(resolution) => {
                let next_turn = if match_state.phase == GamePhase::InProgress {
                    Some(match_state.active_turn)
                } else {
                    None
                };
                let msg = ServerMessage::TurnResolved {
                    resolution,
                    next_turn,
                };
                let _ = local_tx.send(NetEvent::ServerMsg(msg.clone()));
                write_bincode_frame(guest_writer, &msg).await?;
            }
            Err(err) => {
                let err_msg = ServerMessage::Error {
                    code: ProtocolErrorCode::InvalidVolley,
                    message: err.to_string(),
                };
                if sender == PlayerId::PlayerOne {
                    let _ = local_tx.send(NetEvent::ServerMsg(err_msg));
                } else {
                    write_bincode_frame(guest_writer, &err_msg).await?;
                }
            }
        },
        ClientMessage::Ping { timestamp_ms } => {
            let pong = ServerMessage::Pong { timestamp_ms };
            if sender == PlayerId::PlayerOne {
                let _ = local_tx.send(NetEvent::ServerMsg(pong));
            } else {
                write_bincode_frame(guest_writer, &pong).await?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Connects to an existing LAN host over direct TCP using 4-byte length-prefixed Bincode frames.
pub async fn run_lan_client(
    addr: SocketAddr,
    player_name: String,
    mut out_rx: UnboundedReceiver<ClientMessage>,
    ev_tx: mpsc::Sender<NetEvent>,
) {
    let stream = match TcpStream::connect(addr).await {
        Ok(s) => s,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!("Failed to reach LAN host {addr}: {e}")));
            return;
        }
    };

    let _ = ev_tx.send(NetEvent::Connected {
        transport: TransportKind::LanClient,
        endpoint: addr.to_string(),
    });

    let (mut reader, mut writer) = stream.into_split();

    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        app_version: VERSION.to_string(),
        player_name,
        platform: ClientPlatform::PcDesktop16x9,
    };
    if let Err(e) = write_bincode_frame(&mut writer, &hello).await {
        let _ = ev_tx.send(NetEvent::Error(format!("LAN handshake failed: {e}")));
        return;
    }

    loop {
        tokio::select! {
            out = out_rx.recv() => {
                let Some(msg) = out else { break; };
                if let Err(e) = write_bincode_frame(&mut writer, &msg).await {
                    let _ = ev_tx.send(NetEvent::Disconnected { reason: e.to_string() });
                    break;
                }
            }
            inc = read_bincode_frame::<ServerMessage, _>(&mut reader) => {
                match inc {
                    Ok(server_msg) => {
                        let _ = ev_tx.send(NetEvent::ServerMsg(server_msg));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(NetEvent::Disconnected { reason: e.to_string() });
                        break;
                    }
                }
            }
        }
    }
}

/// Listens on UDP port 47878 for 5 seconds to discover local Wi-Fi Victory at Sea hosts.
pub async fn scan_lan_beacons(ev_tx: mpsc::Sender<NetEvent>) {
    let Ok(socket) = UdpSocket::bind(("0.0.0.0", LAN_DISCOVERY_UDP_PORT)).await else {
        let _ = ev_tx.send(NetEvent::Error(
            "Unable to bind UDP 47878 for LAN discovery (enter IP:Port manually)".to_string(),
        ));
        return;
    };

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut buf = [0_u8; 2048];

    loop {
        let now = tokio::time::Instant::now();
        if now >= deadline {
            break;
        }
        let remaining = deadline - now;
        match tokio::time::timeout(remaining, socket.recv_from(&mut buf)).await {
            Ok(Ok((len, src_addr))) => {
                if let Ok(raw) = std::str::from_utf8(&buf[..len]) {
                    if let Ok(beacon) = decode_json::<LanDiscoveryBeacon>(raw) {
                        if beacon.magic == LanDiscoveryBeacon::MAGIC {
                            let tcp_addr = SocketAddr::new(src_addr.ip(), beacon.tcp_port);
                            let _ = ev_tx.send(NetEvent::LanHostDiscovered(DiscoveredLanHost {
                                addr: tcp_addr,
                                beacon,
                            }));
                        }
                    }
                }
            }
            _ => break,
        }
    }
}

fn register_mdns_service(
    host_name: &str,
    tcp_port: u16,
    host_color: PlayerColor,
) -> Option<mdns_sd::ServiceDaemon> {
    let daemon = mdns_sd::ServiceDaemon::new().ok()?;
    let instance = format!("VictoryAtSea-{host_name}");
    let host_fqdn = format!("{}.local.", host_name.replace(' ', "-"));
    let mut props = HashMap::new();
    props.insert("version".to_string(), VERSION.to_string());
    props.insert("color".to_string(), format!("{host_color:?}"));

    let info = mdns_sd::ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &instance,
        &host_fqdn,
        "",
        tcp_port,
        Some(props),
    )
    .ok()?;
    daemon.register(info).ok()?;
    Some(daemon)
}
