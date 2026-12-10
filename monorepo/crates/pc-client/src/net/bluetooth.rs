#![allow(dead_code)]

use crate::net::{DiscoveredBluetoothPeer, NetEvent, TransportKind};
use btleplug::api::{Central, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::Manager;
use futures_util::StreamExt;
use game_core::protocol::MAX_PACKET_BYTES;
use game_core::{
    decode_bincode_payload, encode_bincode_frame, ClientMessage, ClientPlatform, ServerMessage,
    BLUETOOTH_SERVICE_UUID, PROTOCOL_VERSION, VERSION,
};
use std::sync::mpsc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

/// Nordic UART / Victory at Sea GATT TX/RX characteristics sharing the documented service UUID base.
const BT_RX_CHAR_UUID: &str = "6e400002-b5a3-f393-e0a9-e50e24dcca9e";
const BT_TX_CHAR_UUID: &str = "6e400003-b5a3-f393-e0a9-e50e24dcca9e";

/// Scans local desktop Bluetooth adapters for nearby PC or Android Victory at Sea peers.
pub async fn scan_nearby_peers(ev_tx: mpsc::Sender<NetEvent>) {
    let manager = match Manager::new().await {
        Ok(m) => m,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth unavailable: {e}")));
            return;
        }
    };

    let adapters = match manager.adapters().await {
        Ok(list) if !list.is_empty() => list,
        _ => {
            let _ = ev_tx.send(NetEvent::Error("No active Bluetooth adapter found".to_string()));
            return;
        }
    };

    let central = &adapters[0];
    let service_uuid = Uuid::parse_str(BLUETOOTH_SERVICE_UUID).ok();
    let filter = ScanFilter {
        services: service_uuid.into_iter().collect(),
    };

    if let Err(e) = central.start_scan(filter).await {
        let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth scan failed: {e}")));
        return;
    }

    tokio::time::sleep(Duration::from_secs(4)).await;
    let _ = central.stop_scan().await;

    let mut discovered = Vec::new();
    if let Ok(peripherals) = central.peripherals().await {
        for p in peripherals {
            let id = p.id().to_string();
            let (name, rssi) = match p.properties().await {
                Ok(Some(props)) => (
                    props
                        .local_name
                        .unwrap_or_else(|| format!("VictoryAtSea-{}", &id[..id.len().min(6)])),
                    props.rssi,
                ),
                _ => (format!("Peer-{}", &id[..id.len().min(6)]), None),
            };
            discovered.push(DiscoveredBluetoothPeer { id, name, rssi });
        }
    }

    let _ = ev_tx.send(NetEvent::BluetoothPeersFound(discovered));
}

/// Connects to a discovered Bluetooth peer over the Victory at Sea service UUID and exchanges
/// 4-byte Big-Endian length-prefixed Bincode envelopes identical to LAN TCP.
pub async fn run_bluetooth_client(
    peer_id: String,
    player_name: String,
    mut out_rx: UnboundedReceiver<ClientMessage>,
    ev_tx: mpsc::Sender<NetEvent>,
) {
    let manager = match Manager::new().await {
        Ok(m) => m,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth init error: {e}")));
            return;
        }
    };

    let adapters = match manager.adapters().await {
        Ok(a) if !a.is_empty() => a,
        _ => {
            let _ = ev_tx.send(NetEvent::Error("No Bluetooth adapter available".to_string()));
            return;
        }
    };

    let peripherals = match adapters[0].peripherals().await {
        Ok(list) => list,
        Err(e) => {
            let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth query failed: {e}")));
            return;
        }
    };

    let Some(target) = peripherals.into_iter().find(|p| p.id().to_string() == peer_id) else {
        let _ = ev_tx.send(NetEvent::Error(format!(
            "Bluetooth peer {peer_id} is no longer in range"
        )));
        return;
    };

    if let Err(e) = target.connect().await {
        let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth connect failed: {e}")));
        return;
    }
    if let Err(e) = target.discover_services().await {
        let _ = ev_tx.send(NetEvent::Error(format!("Service discovery failed: {e}")));
        return;
    }

    let rx_uuid = Uuid::parse_str(BT_RX_CHAR_UUID).expect("valid static RX UUID");
    let tx_uuid = Uuid::parse_str(BT_TX_CHAR_UUID).expect("valid static TX UUID");
    let chars = target.characteristics();

    let Some(write_char) = chars.iter().find(|c| c.uuid == rx_uuid).cloned() else {
        let _ = ev_tx.send(NetEvent::Error(
            "Peer does not expose Victory at Sea Bluetooth RX characteristic".to_string(),
        ));
        return;
    };
    let Some(notify_char) = chars.iter().find(|c| c.uuid == tx_uuid).cloned() else {
        let _ = ev_tx.send(NetEvent::Error(
            "Peer does not expose Victory at Sea Bluetooth TX characteristic".to_string(),
        ));
        return;
    };

    if let Err(e) = target.subscribe(&notify_char).await {
        let _ = ev_tx.send(NetEvent::Error(format!("Bluetooth subscribe failed: {e}")));
        return;
    }

    let _ = ev_tx.send(NetEvent::Connected {
        transport: TransportKind::BluetoothPeer,
        endpoint: peer_id,
    });

    // Send initial Hello handshake frame
    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        app_version: VERSION.to_string(),
        player_name,
        platform: ClientPlatform::PcDesktop16x9,
    };
    if let Ok(frame) = encode_bincode_frame(&hello) {
        let _ = write_chunked(&target, &write_char, &frame).await;
    }

    let Ok(mut notif_stream) = target.notifications().await else {
        let _ = ev_tx.send(NetEvent::Disconnected {
            reason: "Unable to open Bluetooth notification stream".to_string(),
        });
        return;
    };

    let mut rx_buffer: Vec<u8> = Vec::new();

    loop {
        tokio::select! {
            outbound = out_rx.recv() => {
                let Some(msg) = outbound else { break; };
                if let Ok(frame) = encode_bincode_frame(&msg) {
                    if let Err(e) = write_chunked(&target, &write_char, &frame).await {
                        let _ = ev_tx.send(NetEvent::Disconnected { reason: e });
                        break;
                    }
                }
            }
            chunk = notif_stream.next() => {
                match chunk {
                    Some(data) => {
                        rx_buffer.extend_from_slice(&data.value);
                        while rx_buffer.len() >= 4 {
                            let frame_len = u32::from_be_bytes([
                                rx_buffer[0], rx_buffer[1], rx_buffer[2], rx_buffer[3],
                            ]) as usize;
                            if frame_len == 0 || frame_len > MAX_PACKET_BYTES {
                                rx_buffer.clear();
                                break;
                            }
                            if rx_buffer.len() < 4 + frame_len {
                                break;
                            }
                            let payload: Vec<u8> = rx_buffer.drain(..4 + frame_len).skip(4).collect();
                            if let Ok(msg) = decode_bincode_payload::<ServerMessage>(&payload) {
                                let _ = ev_tx.send(NetEvent::ServerMsg(msg));
                            }
                        }
                    }
                    None => {
                        let _ = ev_tx.send(NetEvent::Disconnected {
                            reason: "Bluetooth peer disconnected".to_string(),
                        });
                        break;
                    }
                }
            }
        }
    }

    let _ = target.disconnect().await;
}

/// Splits framed Bincode envelopes into BLE MTU-safe chunks (180 bytes).
async fn write_chunked<P: btleplug::api::Peripheral>(
    peripheral: &P,
    characteristic: &btleplug::api::Characteristic,
    frame: &[u8],
) -> Result<(), String> {
    for chunk in frame.chunks(180) {
        peripheral
            .write(characteristic, chunk, WriteType::WithResponse)
            .await
            .map_err(|e| format!("Bluetooth write failed: {e}"))?;
    }
    Ok(())
}
