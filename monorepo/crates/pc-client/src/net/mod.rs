#![allow(dead_code)]

pub mod bluetooth;
pub mod lan;
pub mod wan;

use bevy::prelude::*;
use game_core::{ClientMessage, LanDiscoveryBeacon, PlayerColor, ServerMessage};
use std::net::SocketAddr;
use std::sync::{mpsc, Mutex};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    LanHost,
    LanClient,
    WanRelay,
    BluetoothPeer,
}

#[derive(Debug, Clone)]
pub struct DiscoveredLanHost {
    pub addr: SocketAddr,
    pub beacon: LanDiscoveryBeacon,
}

#[derive(Debug, Clone)]
pub struct DiscoveredBluetoothPeer {
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
}

/// Inbound networking events drained by Bevy systems each frame without blocking rendering.
#[derive(Debug, Clone)]
pub enum NetEvent {
    Connected {
        transport: TransportKind,
        endpoint: String,
    },
    ServerMsg(ServerMessage),
    LanHostDiscovered(DiscoveredLanHost),
    BluetoothPeersFound(Vec<DiscoveredBluetoothPeer>),
    Disconnected {
        reason: String,
    },
    Error(String),
}

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("network I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("codec error: {0}")]
    Codec(#[from] game_core::CodecError),

    #[error("websocket error: {0}")]
    WebSocket(String),

    #[error("bluetooth error: {0}")]
    Bluetooth(String),

    #[error("transport channel closed")]
    Closed,
}

/// Active multiplayer session handle bridged between Bevy's main loop and a dedicated Tokio runtime.
#[derive(Resource)]
pub struct NetworkBridge {
    pub active_transport: Option<TransportKind>,
    pub status_text: String,
    pub room_code: Option<String>,
    pub discovered_lan: Vec<DiscoveredLanHost>,
    pub discovered_bt: Vec<DiscoveredBluetoothPeer>,
    outbound_tx: Option<tokio::sync::mpsc::UnboundedSender<ClientMessage>>,
    inbound_rx: Mutex<mpsc::Receiver<NetEvent>>,
    inbound_tx: mpsc::Sender<NetEvent>,
    runtime: tokio::runtime::Runtime,
}

impl Default for NetworkBridge {
    fn default() -> Self {
        let (inbound_tx, inbound_rx) = mpsc::channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("failed to initialize tokio runtime for pc-client networking");

        Self {
            active_transport: None,
            status_text: "Offline · Single Player".to_string(),
            room_code: None,
            discovered_lan: Vec::new(),
            discovered_bt: Vec::new(),
            outbound_tx: None,
            inbound_rx: Mutex::new(inbound_rx),
            inbound_tx,
            runtime,
        }
    }
}

impl NetworkBridge {
    pub fn send(&self, msg: ClientMessage) -> Result<(), TransportError> {
        let tx = self.outbound_tx.as_ref().ok_or(TransportError::Closed)?;
        tx.send(msg).map_err(|_| TransportError::Closed)
    }

    pub fn disconnect(&mut self) {
        self.outbound_tx = None;
        self.active_transport = None;
        self.room_code = None;
        self.status_text = "Disconnected".to_string();
    }

    /// Connects to a self-hosted `crates/relay-server` WAN WebSocket endpoint.
    pub fn connect_wan(
        &mut self,
        relay_url: String,
        player_name: String,
        join_code: Option<String>,
        preferred_color: PlayerColor,
    ) {
        self.disconnect();
        let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        self.outbound_tx = Some(out_tx);
        self.active_transport = Some(TransportKind::WanRelay);
        self.status_text = format!("Connecting to WAN relay {relay_url}...");

        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            wan::run_wan_client(
                relay_url,
                player_name,
                join_code,
                preferred_color,
                out_rx,
                ev_tx,
            )
            .await;
        });
    }

    /// Starts hosting a zero-config LAN game (TCP server + UDP/mDNS beacon broadcast).
    pub fn host_lan(&mut self, host_name: String, host_color: PlayerColor, tcp_port: u16) {
        self.disconnect();
        let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        self.outbound_tx = Some(out_tx);
        self.active_transport = Some(TransportKind::LanHost);
        self.status_text = format!("Hosting LAN on TCP :{tcp_port} (broadcasting beacon)...");

        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            lan::run_lan_host(host_name, host_color, tcp_port, out_rx, ev_tx).await;
        });
    }

    /// Joins an existing LAN peer via direct TCP `<IP>:<Port>`.
    pub fn join_lan(&mut self, addr: SocketAddr, player_name: String) {
        self.disconnect();
        let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        self.outbound_tx = Some(out_tx);
        self.active_transport = Some(TransportKind::LanClient);
        self.status_text = format!("Joining LAN host at {addr}...");

        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            lan::run_lan_client(addr, player_name, out_rx, ev_tx).await;
        });
    }

    /// Starts a 5-second zero-config LAN discovery sweep (UDP broadcast + mDNS).
    pub fn scan_lan_hosts(&mut self) {
        self.discovered_lan.clear();
        self.status_text = "Scanning Wi-Fi LAN for Victory at Sea lobbies...".to_string();
        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            lan::scan_lan_beacons(ev_tx).await;
        });
    }

    /// Starts a Bluetooth scan for nearby PC/Android Victory at Sea peers (`btleplug`).
    pub fn scan_bluetooth_peers(&mut self) {
        self.discovered_bt.clear();
        self.status_text = "Scanning Bluetooth adapters for nearby peers...".to_string();
        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            bluetooth::scan_nearby_peers(ev_tx).await;
        });
    }

    /// Connects to a discovered Bluetooth peer over the Victory at Sea SPP/GATT service UUID.
    pub fn connect_bluetooth_peer(&mut self, peer_id: String, player_name: String) {
        self.disconnect();
        let (out_tx, out_rx) = tokio::sync::mpsc::unbounded_channel();
        self.outbound_tx = Some(out_tx);
        self.active_transport = Some(TransportKind::BluetoothPeer);
        self.status_text = format!("Pairing with Bluetooth peer {peer_id}...");

        let ev_tx = self.inbound_tx.clone();
        self.runtime.spawn(async move {
            bluetooth::run_bluetooth_client(peer_id, player_name, out_rx, ev_tx).await;
        });
    }

    /// Drains all pending network events produced by background Tokio tasks.
    pub fn drain_events(&mut self) -> Vec<NetEvent> {
        let mut drained = Vec::new();
        if let Ok(rx) = self.inbound_rx.lock() {
            while let Ok(ev) = rx.try_recv() {
                drained.push(ev);
            }
        }
        for ev in &drained {
            match ev {
                NetEvent::Connected { endpoint, .. } => {
                    self.status_text = format!("Connected: {endpoint}");
                }
                NetEvent::ServerMsg(ServerMessage::RoomCreated { room_code, .. }) => {
                    self.room_code = Some(room_code.clone());
                    self.status_text = format!("WAN Room Ready · Code: {room_code}");
                }
                NetEvent::LanHostDiscovered(host) => {
                    if !self.discovered_lan.iter().any(|h| h.addr == host.addr) {
                        self.discovered_lan.push(host.clone());
                    }
                }
                NetEvent::BluetoothPeersFound(peers) => {
                    self.discovered_bt = peers.clone();
                    self.status_text = format!("Found {} Bluetooth peer(s)", peers.len());
                }
                NetEvent::Disconnected { reason } => {
                    self.status_text = format!("Disconnected: {reason}");
                    self.active_transport = None;
                }
                NetEvent::Error(err) => {
                    self.status_text = format!("Network error: {err}");
                }
                _ => {}
            }
        }
        drained
    }
}
