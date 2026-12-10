use crate::types::{Coord, PlayerColor, PlayerId, ShipPlacement, TurnResolution};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Wire protocol version validated during initial handshake.
pub const PROTOCOL_VERSION: u16 = 1;

/// UDP broadcast port for zero-configuration LAN auto-discovery.
pub const LAN_DISCOVERY_UDP_PORT: u16 = 47878;

/// Default direct LAN TCP gameplay port.
pub const LAN_DEFAULT_TCP_PORT: u16 = 47879;

/// Bluetooth Classic RFCOMM / BLE SPP Service UUID for offline peer-to-peer matches.
pub const BLUETOOTH_SERVICE_UUID: &str = "6e400001-b5a3-f393-e0a9-e50e24dcca9e";

/// Maximum accepted framed packet size (64 KiB).
pub const MAX_PACKET_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientPlatform {
    PcDesktop16x9,
    AndroidMobile9x16,
    WebPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtocolErrorCode {
    VersionMismatch,
    RoomNotFound,
    RoomFull,
    InvalidRoomCode,
    InvalidFleet,
    OutOfTurn,
    InvalidVolley,
    MalformedPacket,
}

/// Messages sent from a PC or Android client to a LAN host, Bluetooth peer, or WAN relay server.
/// Note: Unconfirmed ghosty-grey pending pegs are strictly local — only finalized `CommitTurnVolley` crosses the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    Hello {
        protocol_version: u16,
        app_version: String,
        player_name: String,
        platform: ClientPlatform,
    },
    CreateRoom {
        preferred_color: Option<PlayerColor>,
    },
    JoinRoom {
        room_code: String,
    },
    SubmitFleet {
        placements: Vec<ShipPlacement>,
    },
    /// Sent strictly when the player clicks/taps "Confirm / End Turn" with 2 pending pegs locked in.
    CommitTurnVolley {
        targets: Vec<Coord>,
    },
    RequestRematch,
    Ping {
        timestamp_ms: u64,
    },
}

/// Messages emitted by the authoritative host or WAN relay server back to connected clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    RoomCreated {
        room_code: String,
        assigned_player: PlayerId,
        color: PlayerColor,
    },
    MatchReady {
        opponent_name: String,
        your_id: PlayerId,
        your_color: PlayerColor,
    },
    OpponentFleetReady,
    BattleStarted {
        first_turn: PlayerId,
    },
    /// Authoritative turn-end reveal driving Red/White pegs, SFX, particles, and 3-second hit overlay.
    TurnResolved {
        resolution: TurnResolution,
        next_turn: Option<PlayerId>,
    },
    RematchStarted {
        first_turn: PlayerId,
    },
    OpponentDisconnected {
        reason: String,
    },
    Error {
        code: ProtocolErrorCode,
        message: String,
    },
    Pong {
        timestamp_ms: u64,
    },
}

/// UDP broadcast payload emitted every 1.5s by LAN hosts for 1-click Wi-Fi lobby discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanDiscoveryBeacon {
    pub magic: String,
    pub app_version: String,
    pub host_name: String,
    pub tcp_port: u16,
    pub host_color: PlayerColor,
    pub players: u8,
    pub max_players: u8,
}

impl LanDiscoveryBeacon {
    pub const MAGIC: &'static str = "VAS1";

    pub fn new(host_name: impl Into<String>, tcp_port: u16, host_color: PlayerColor) -> Self {
        Self {
            magic: Self::MAGIC.to_string(),
            app_version: crate::VERSION.to_string(),
            host_name: host_name.into(),
            tcp_port,
            host_color,
            players: 1,
            max_players: 2,
        }
    }
}

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("payload exceeds maximum frame size of {MAX_PACKET_BYTES} bytes (got {size})")]
    FrameTooLarge { size: usize },

    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("bincode serialization error: {0}")]
    Bincode(#[from] bincode::Error),
}

pub fn encode_json<T: Serialize>(msg: &T) -> Result<String, CodecError> {
    let encoded = serde_json::to_string(msg)?;
    if encoded.len() > MAX_PACKET_BYTES {
        return Err(CodecError::FrameTooLarge {
            size: encoded.len(),
        });
    }
    Ok(encoded)
}

pub fn decode_json<'a, T: Deserialize<'a>>(raw: &'a str) -> Result<T, CodecError> {
    if raw.len() > MAX_PACKET_BYTES {
        return Err(CodecError::FrameTooLarge { size: raw.len() });
    }
    Ok(serde_json::from_str(raw)?)
}

/// Encodes a message into a 4-byte Big-Endian length-prefixed Bincode frame (LAN TCP & Bluetooth RFCOMM).
pub fn encode_bincode_frame<T: Serialize>(msg: &T) -> Result<Vec<u8>, CodecError> {
    let payload = bincode::serialize(msg)?;
    if payload.len() > MAX_PACKET_BYTES {
        return Err(CodecError::FrameTooLarge {
            size: payload.len(),
        });
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Decodes a Bincode payload (after the 4-byte length prefix has been read from the stream).
pub fn decode_bincode_payload<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, CodecError> {
    if bytes.len() > MAX_PACKET_BYTES {
        return Err(CodecError::FrameTooLarge { size: bytes.len() });
    }
    Ok(bincode::deserialize(bytes)?)
}
