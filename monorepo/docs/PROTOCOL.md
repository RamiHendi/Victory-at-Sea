# Network Protocol Specification (`v1.0.0-beta`)

All multiplayer transports (**LAN TCP**, **WAN WebSocket Relay**, and **Bluetooth RFCOMM/BLE**) share identical message types serialized via `crates/game-core::protocol`.

---

## 1. Wire Framing

| Transport | Framing Format | Default Encoding |
| :--- | :--- | :--- |
| **WAN WebSocket (`relay-server`)** | Native WebSocket Binary or Text frames | JSON (Text) for debug / Bincode (Binary) for release |
| **LAN Direct TCP** | 4-byte Big-Endian `u32` length prefix + payload (max 64 KiB) | Bincode (fallback JSON) |
| **Bluetooth RFCOMM** | 4-byte Big-Endian `u32` length prefix + payload (max 64 KiB) | Bincode |

**Protocol Version:** `PROTOCOL_VERSION: u16 = 1` (validated during `Hello` handshake; mismatched major versions return `Error { code: VersionMismatch }`).

---

## 2. Core Data Types

```rust
pub enum PlayerId {
    PlayerOne, // Blue Console (Host by default)
    PlayerTwo, // Red Console (Guest / AI)
}

pub enum PlayerColor {
    Blue,
    Red,
}

pub struct Coord {
    pub row: u8, // 0..=9 (A..=J)
    pub col: u8, // 0..=9 (1..=10)
}

pub enum ShipType {
    Carrier,    // length 5
    Battleship, // length 4
    Cruiser,    // length 3
    Submarine,  // length 3
    Destroyer,  // length 2
}

pub enum ShotResult {
    Hit {
        coord: Coord,
        ship_type: ShipType,
        is_sunk: bool,
    },
    Miss {
        coord: Coord,
    },
}

/// Emitted strictly AFTER confirm_turn() is committed — never during pending peg placement.
pub struct TurnResolution {
    pub shooter: PlayerId,
    pub turn_number: u32,
    pub results: Vec<ShotResult>, // Exactly 2 results per standard turn (or 1 if final cell)
    pub winner: Option<PlayerId>,
}
```

---

## 3. Session & Gameplay Message Envelopes

### Client -> Host / Relay (`ClientMessage`)

| Message | Fields | Description |
| :--- | :--- | :--- |
| `Hello` | `{ protocol_version, app_version, player_name, platform }` | Initial handshake (`app_version: "1.0.0-beta"`). |
| `CreateRoom` | `{ preferred_color: Option<PlayerColor> }` | WAN relay request; returns 6-char room code (e.g. `NAVY-42`). |
| `JoinRoom` | `{ room_code: String }` | WAN relay join with normalized 6-char code (e.g. `NAVY-42`). |
| `SubmitFleet` | `{ placements: Vec<ShipPlacement> }` | Sends validated 5-ship fleet during deployment (never forwarded raw to opponent). |
| `CommitTurnVolley` | `{ targets: Vec<Coord> }` | Sent ONLY when player presses **Confirm / End Turn** with 2 pending pegs locked in. |
| `RequestRematch` | `{}` | Proposes resetting boards while preserving room connection. |
| `Ping` | `{ timestamp_ms: u64 }` | Keepalive / RTT check. |

> **Anti-Spoiler Guarantee:** Pending ghosty-grey peg placements (`toggle_pending_peg`) remain **100% local** until `Confirm / End Turn` is pressed. Only the finalized 2-shot `CommitTurnVolley` crosses the wire, preventing premature target leaks or mid-turn hit/miss spoilers.

### Host / Relay -> Client (`ServerMessage`)

| Message | Fields | Description |
| :--- | :--- | :--- |
| `RoomCreated` | `{ room_code: String, assigned_player: PlayerId, color: PlayerColor }` | Confirms WAN room code and Blue/Red console assignment. |
| `MatchReady` | `{ opponent_name: String, your_id: PlayerId, your_color: PlayerColor }` | Both peers connected; transitions clients into Fleet Placement. |
| `OpponentFleetReady` | `{}` | Notifies local player that opponent locked in their ships. |
| `BattleStarted` | `{ first_turn: PlayerId }` | Starts looping ocean audio and activates Player 1's turn. |
| `TurnResolved` | `{ resolution: TurnResolution, next_turn: Option<PlayerId> }` | Authoritative turn-end payload driving ghosty-grey -> Red/White pegs, SFX, particles, and 3s ship hit overlay. |
| `OpponentDisconnected` | `{ reason: String }` | Clean forfeit/disconnect notification. |
| `Error` | `{ code: ProtocolErrorCode, message: String }` | Structured rejection (invalid room code, duplicate coordinate, out-of-turn). |
| `Pong` | `{ timestamp_ms: u64 }` | Heartbeat response. |

---

## 4. Transport Discovery Specs

### A. LAN Auto-Discovery (Zero-Config Wi-Fi)
- **UDP Multicast / Broadcast Port:** `47878` (interval: every `1500 ms` while hosting lobby)
- **mDNS Service Type:** `_victoryatsea._tcp.local.`
- **Beacon JSON Payload:**
  ```json
  {
    "magic": "VAS1",
    "app_version": "1.0.0-beta",
    "host_name": "Admiral-PC",
    "tcp_port": 47879,
    "host_color": "Blue",
    "players": 1,
    "max_players": 2
  }
  ```
- **Manual Fallback:** Players may enter `<IP>:<Port>` directly if multicast/broadcast is blocked by guest Wi-Fi isolation.

### B. WAN Relay Room Codes
- **Format:** 4 uppercase nautical/alphanumeric characters + hyphen + 2 digits (`^[A-Z2-9]{4}-[0-9]{2}$`, e.g., `NAVY-42`, `HULL-09`), omitting ambiguous glyphs (`O`, `0`, `I`, `1`).
- **Endpoint:** `wss://<relay-host>:7878/ws`
- **TTL:** Idle single-player rooms expire automatically after `10 minutes`. Zero database required; all state lives in an in-memory `DashMap`/`RwLock<HashMap>`.

### C. Bluetooth Classic (RFCOMM) & BLE
- **Service UUID:** `6e400001-b5a3-f393-e0a9-e50e24dcca9e` (Battleship: Victory at Sea SPP Service)
- **Flow:** Host advertises `"VictoryAtSea:<HostName>"`; Guest selects peer from in-app device picker and opens an RFCOMM stream using length-prefixed Bincode envelopes identical to LAN TCP.
