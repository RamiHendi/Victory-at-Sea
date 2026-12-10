use game_core::{
    Coord, GamePhase, MatchState, PlayerColor, PlayerId, ProtocolErrorCode, ServerMessage,
    ShipPlacement,
};
use rand::RngExt;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, RwLock};

/// Idle rooms without a second player (or with no activity) expire after 10 minutes.
pub const ROOM_IDLE_TTL: Duration = Duration::from_secs(600);

/// Nautical 4-letter prefixes used to generate memorable 6-character codes like `NAVY-42`.
const NAUTICAL_PREFIXES: &[&str] = &[
    "NAVY", "HULL", "KEEL", "PORT", "HELM", "DECK", "BOWS", "REEF", "TIDE", "GALE", "MAST",
    "WAKE", "BUOY", "COVE", "SHIP", "WAVE", "STAR", "DEEP", "SAIL", "CREW",
];

pub type OutboundTx = mpsc::UnboundedSender<ServerMessage>;

#[derive(Debug, Clone)]
pub struct ConnectedPeer {
    #[allow(dead_code)]
    pub player_id: PlayerId,
    pub player_name: String,
    pub tx: OutboundTx,
}

#[derive(Debug)]
pub struct Room {
    #[allow(dead_code)]
    pub code: String,
    pub match_state: MatchState,
    pub player_one: Option<ConnectedPeer>,
    pub player_two: Option<ConnectedPeer>,
    pub rematch_votes: HashSet<PlayerId>,
    pub last_activity: Instant,
}

impl Room {
    fn new(code: String, host_name: String, preferred_color: PlayerColor, tx: OutboundTx) -> Self {
        let opposite = preferred_color.opposite();
        Self {
            code,
            match_state: MatchState::with_colors(preferred_color, opposite),
            player_one: Some(ConnectedPeer {
                player_id: PlayerId::PlayerOne,
                player_name: host_name,
                tx,
            }),
            player_two: None,
            rematch_votes: HashSet::new(),
            last_activity: Instant::now(),
        }
    }

    fn peer(&self, player: PlayerId) -> Option<&ConnectedPeer> {
        match player {
            PlayerId::PlayerOne => self.player_one.as_ref(),
            PlayerId::PlayerTwo => self.player_two.as_ref(),
        }
    }

    fn send_to(&self, player: PlayerId, msg: ServerMessage) {
        if let Some(peer) = self.peer(player) {
            let _ = peer.tx.send(msg);
        }
    }

    fn broadcast(&self, msg: ServerMessage) {
        if let Some(p1) = &self.player_one {
            let _ = p1.tx.send(msg.clone());
        }
        if let Some(p2) = &self.player_two {
            let _ = p2.tx.send(msg);
        }
    }
}

/// Zero-database, thread-safe in-memory registry of active WAN rooms.
#[derive(Debug, Clone, Default)]
pub struct RoomRegistry {
    rooms: Arc<RwLock<HashMap<String, Room>>>,
}

/// Normalizes user-entered room codes (accepts `navy-42`, `NAVY 42`, or `NAVY42` -> `NAVY-42`).
pub fn normalize_room_code(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    if cleaned.len() != 6 {
        return None;
    }

    let (prefix, digits) = cleaned.split_at(4);
    if !prefix.chars().all(|c| c.is_ascii_uppercase() || ('2'..='9').contains(&c)) {
        return None;
    }
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    Some(format!("{prefix}-{digits}"))
}

/// Generates a unique 6-character room code formatted as `XXXX-DD` (e.g., `NAVY-42`).
fn generate_unique_code(existing: &HashMap<String, Room>) -> String {
    let mut rng = rand::rng();
    for _ in 0..256 {
        let prefix = NAUTICAL_PREFIXES[rng.random_range(0..NAUTICAL_PREFIXES.len())];
        let num = rng.random_range(10..=99);
        let code = format!("{prefix}-{num}");
        if !existing.contains_key(&code) {
            return code;
        }
    }
    // Fallback unambiguous alphanumeric prefix if all nautical presets are busy
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    loop {
        let mut prefix = String::with_capacity(4);
        for _ in 0..4 {
            prefix.push(ALPHABET[rng.random_range(0..ALPHABET.len())] as char);
        }
        let num = rng.random_range(10..=99);
        let code = format!("{prefix}-{num}");
        if !existing.contains_key(&code) {
            return code;
        }
    }
}

impl RoomRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn active_room_count(&self) -> usize {
        self.rooms.read().await.len()
    }

    /// Creates a new WAN room, assigns PlayerOne (Blue by default), and emits `ServerMessage::RoomCreated`.
    pub async fn create_room(
        &self,
        host_name: String,
        preferred_color: Option<PlayerColor>,
        tx: OutboundTx,
    ) -> (String, PlayerId, PlayerColor) {
        let color = preferred_color.unwrap_or(PlayerColor::Blue);
        let mut rooms = self.rooms.write().await;
        let code = generate_unique_code(&rooms);
        let room = Room::new(code.clone(), host_name, color, tx.clone());
        rooms.insert(code.clone(), room);

        let _ = tx.send(ServerMessage::RoomCreated {
            room_code: code.clone(),
            assigned_player: PlayerId::PlayerOne,
            color,
        });

        (code, PlayerId::PlayerOne, color)
    }

    /// Joins an existing 6-character WAN room, assigns PlayerTwo with the opposite Red/Blue color,
    /// and notifies both players via `ServerMessage::MatchReady`.
    pub async fn join_room(
        &self,
        raw_code: &str,
        guest_name: String,
        tx: OutboundTx,
    ) -> Result<(String, PlayerId, PlayerColor), (ProtocolErrorCode, String)> {
        let code = normalize_room_code(raw_code).ok_or_else(|| {
            (
                ProtocolErrorCode::InvalidRoomCode,
                "Room code must be 6 characters like NAVY-42.".to_string(),
            )
        })?;

        let mut rooms = self.rooms.write().await;
        let room = rooms.get_mut(&code).ok_or_else(|| {
            (
                ProtocolErrorCode::RoomNotFound,
                format!("No active room found for code {code}."),
            )
        })?;

        if room.player_two.is_some() {
            return Err((
                ProtocolErrorCode::RoomFull,
                format!("Room {code} already has two commanders."),
            ));
        }

        let host_name = room
            .player_one
            .as_ref()
            .map(|p| p.player_name.clone())
            .unwrap_or_else(|| "Commander".to_string());

        let p1_color = room.match_state.player_color(PlayerId::PlayerOne);
        let p2_color = room.match_state.player_color(PlayerId::PlayerTwo);

        room.player_two = Some(ConnectedPeer {
            player_id: PlayerId::PlayerTwo,
            player_name: guest_name.clone(),
            tx: tx.clone(),
        });
        room.last_activity = Instant::now();

        // Notify both peers that fleet deployment can begin
        room.send_to(
            PlayerId::PlayerOne,
            ServerMessage::MatchReady {
                opponent_name: guest_name,
                your_id: PlayerId::PlayerOne,
                your_color: p1_color,
            },
        );
        room.send_to(
            PlayerId::PlayerTwo,
            ServerMessage::MatchReady {
                opponent_name: host_name,
                your_id: PlayerId::PlayerTwo,
                your_color: p2_color,
            },
        );

        Ok((code, PlayerId::PlayerTwo, p2_color))
    }

    /// Validates a player's 5-ship fleet server-side without ever forwarding raw ship positions to the opponent.
    pub async fn submit_fleet(
        &self,
        room_code: &str,
        player: PlayerId,
        placements: Vec<ShipPlacement>,
    ) -> Result<(), (ProtocolErrorCode, String)> {
        let mut rooms = self.rooms.write().await;
        let room = rooms.get_mut(room_code).ok_or_else(|| {
            (
                ProtocolErrorCode::RoomNotFound,
                "Room is no longer active.".to_string(),
            )
        })?;

        let both_ready = room
            .match_state
            .submit_fleet(player, placements)
            .map_err(|e| (ProtocolErrorCode::InvalidFleet, e.to_string()))?;

        room.last_activity = Instant::now();
        room.send_to(player.opponent(), ServerMessage::OpponentFleetReady);

        if both_ready {
            room.broadcast(ServerMessage::BattleStarted {
                first_turn: room.match_state.active_turn,
            });
        }

        Ok(())
    }

    /// Authoritatively resolves a finalized 2-shot volley ONLY after the active player confirms their turn.
    /// Broadcasts `ServerMessage::TurnResolved { resolution, next_turn }` to both peers.
    pub async fn commit_turn_volley(
        &self,
        room_code: &str,
        player: PlayerId,
        targets: Vec<Coord>,
    ) -> Result<(), (ProtocolErrorCode, String)> {
        let mut rooms = self.rooms.write().await;
        let room = rooms.get_mut(room_code).ok_or_else(|| {
            (
                ProtocolErrorCode::RoomNotFound,
                "Room is no longer active.".to_string(),
            )
        })?;

        let resolution = room
            .match_state
            .commit_volley(player, targets)
            .map_err(|e| {
                let code = match e {
                    game_core::GameError::NotPlayersTurn { .. } => ProtocolErrorCode::OutOfTurn,
                    _ => ProtocolErrorCode::InvalidVolley,
                };
                (code, e.to_string())
            })?;

        let next_turn = if room.match_state.phase == GamePhase::Finished {
            None
        } else {
            Some(room.match_state.active_turn)
        };

        room.last_activity = Instant::now();
        room.broadcast(ServerMessage::TurnResolved {
            resolution,
            next_turn,
        });

        Ok(())
    }

    /// Coordinates a mutual rematch while keeping the same WAN room code & Red/Blue seats.
    pub async fn request_rematch(
        &self,
        room_code: &str,
        player: PlayerId,
    ) -> Result<(), (ProtocolErrorCode, String)> {
        let mut rooms = self.rooms.write().await;
        let room = rooms.get_mut(room_code).ok_or_else(|| {
            (
                ProtocolErrorCode::RoomNotFound,
                "Room is no longer active.".to_string(),
            )
        })?;

        room.rematch_votes.insert(player);
        room.last_activity = Instant::now();

        if room.rematch_votes.len() >= 2 && room.player_one.is_some() && room.player_two.is_some() {
            let p1_color = room.match_state.player_color(PlayerId::PlayerOne);
            let p2_color = room.match_state.player_color(PlayerId::PlayerTwo);
            room.match_state = MatchState::with_colors(p1_color, p2_color);
            room.rematch_votes.clear();
            room.broadcast(ServerMessage::RematchStarted {
                first_turn: PlayerId::PlayerOne,
            });
        }

        Ok(())
    }

    /// Cleans up a disconnected peer, informs the remaining opponent, and removes empty rooms.
    pub async fn handle_disconnect(&self, room_code: &str, player: PlayerId, reason: String) {
        let mut rooms = self.rooms.write().await;
        let mut remove_room = false;

        if let Some(room) = rooms.get_mut(room_code) {
            match player {
                PlayerId::PlayerOne => room.player_one = None,
                PlayerId::PlayerTwo => room.player_two = None,
            }
            room.rematch_votes.remove(&player);
            room.send_to(
                player.opponent(),
                ServerMessage::OpponentDisconnected { reason },
            );

            if room.player_one.is_none() && room.player_two.is_none() {
                remove_room = true;
            } else {
                // Remove room once opponent leaves an in-progress match so stale codes don't linger
                remove_room = room.match_state.phase != GamePhase::FleetPlacement
                    || room.player_one.is_none();
            }
        }

        if remove_room {
            rooms.remove(room_code);
        }
    }

    /// Sweeps idle rooms older than `ROOM_IDLE_TTL`.
    pub async fn sweep_expired_rooms(&self) -> usize {
        let mut rooms = self.rooms.write().await;
        let now = Instant::now();
        let expired: Vec<String> = rooms
            .iter()
            .filter(|(_, room)| now.duration_since(room.last_activity) > ROOM_IDLE_TTL)
            .map(|(code, _)| code.clone())
            .collect();

        for code in &expired {
            if let Some(room) = rooms.remove(code) {
                room.broadcast(ServerMessage::OpponentDisconnected {
                    reason: "Room closed due to inactivity.".to_string(),
                });
            }
        }
        expired.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{Orientation, ShipType, ShotResult};

    fn sample_fleet() -> Vec<ShipPlacement> {
        vec![
            ShipPlacement {
                ship_type: ShipType::Carrier,
                origin: Coord::new(0, 0).unwrap(),
                orientation: Orientation::Horizontal,
            },
            ShipPlacement {
                ship_type: ShipType::Battleship,
                origin: Coord::new(2, 0).unwrap(),
                orientation: Orientation::Horizontal,
            },
            ShipPlacement {
                ship_type: ShipType::Cruiser,
                origin: Coord::new(4, 0).unwrap(),
                orientation: Orientation::Horizontal,
            },
            ShipPlacement {
                ship_type: ShipType::Submarine,
                origin: Coord::new(6, 0).unwrap(),
                orientation: Orientation::Horizontal,
            },
            ShipPlacement {
                ship_type: ShipType::Destroyer,
                origin: Coord::new(8, 0).unwrap(),
                orientation: Orientation::Horizontal,
            },
        ]
    }

    #[test]
    fn normalizes_six_character_room_codes() {
        assert_eq!(normalize_room_code("navy-42"), Some("NAVY-42".to_string()));
        assert_eq!(normalize_room_code(" NAVY42 "), Some("NAVY-42".to_string()));
        assert_eq!(normalize_room_code("hull 09"), Some("HULL-09".to_string()));
        assert_eq!(normalize_room_code("BAD"), None);
        assert_eq!(normalize_room_code("1234-AB"), None);
    }

    #[tokio::test]
    async fn full_wan_room_lifecycle_with_authoritative_two_shot_volley() {
        let registry = RoomRegistry::new();
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let (tx2, mut rx2) = mpsc::unbounded_channel();

        // 1. Host creates room (Blue)
        let (code, p1_id, p1_color) = registry
            .create_room("AdmiralBlue".into(), Some(PlayerColor::Blue), tx1)
            .await;
        assert_eq!(p1_id, PlayerId::PlayerOne);
        assert_eq!(p1_color, PlayerColor::Blue);
        assert!(matches!(
            rx1.recv().await.unwrap(),
            ServerMessage::RoomCreated { .. }
        ));

        // 2. Guest joins with lowercase unhyphenated code (Red)
        let compact_code = code.replace('-', "").to_lowercase();
        let (joined_code, p2_id, p2_color) = registry
            .join_room(&compact_code, "CaptainRed".into(), tx2)
            .await
            .unwrap();
        assert_eq!(joined_code, code);
        assert_eq!(p2_id, PlayerId::PlayerTwo);
        assert_eq!(p2_color, PlayerColor::Red);

        assert!(matches!(
            rx1.recv().await.unwrap(),
            ServerMessage::MatchReady {
                your_color: PlayerColor::Blue,
                ..
            }
        ));
        assert!(matches!(
            rx2.recv().await.unwrap(),
            ServerMessage::MatchReady {
                your_color: PlayerColor::Red,
                ..
            }
        ));

        // 3. Both players submit fleets -> BattleStarted
        registry
            .submit_fleet(&code, PlayerId::PlayerOne, sample_fleet())
            .await
            .unwrap();
        assert!(matches!(
            rx2.recv().await.unwrap(),
            ServerMessage::OpponentFleetReady
        ));

        registry
            .submit_fleet(&code, PlayerId::PlayerTwo, sample_fleet())
            .await
            .unwrap();
        assert!(matches!(
            rx1.recv().await.unwrap(),
            ServerMessage::OpponentFleetReady
        ));
        assert!(matches!(
            rx1.recv().await.unwrap(),
            ServerMessage::BattleStarted {
                first_turn: PlayerId::PlayerOne
            }
        ));
        assert!(matches!(
            rx2.recv().await.unwrap(),
            ServerMessage::BattleStarted {
                first_turn: PlayerId::PlayerOne
            }
        ));

        // 4. PlayerOne confirms 2-shot volley -> both receive authoritative TurnResolved
        registry
            .commit_turn_volley(
                &code,
                PlayerId::PlayerOne,
                vec![Coord::new(0, 0).unwrap(), Coord::new(9, 9).unwrap()],
            )
            .await
            .unwrap();

        match rx1.recv().await.unwrap() {
            ServerMessage::TurnResolved {
                resolution,
                next_turn,
            } => {
                assert_eq!(next_turn, Some(PlayerId::PlayerTwo));
                assert_eq!(resolution.results.len(), 2);
                assert!(matches!(
                    resolution.results[0],
                    ShotResult::Hit {
                        ship_type: ShipType::Carrier,
                        is_sunk: false,
                        ..
                    }
                ));
                assert!(matches!(resolution.results[1], ShotResult::Miss { .. }));
            }
            other => panic!("unexpected message: {other:?}"),
        }

        assert!(matches!(
            rx2.recv().await.unwrap(),
            ServerMessage::TurnResolved { .. }
        ));

        // 5. Disconnect notifies opponent and cleans up room
        registry
            .handle_disconnect(&code, PlayerId::PlayerOne, "Socket closed".into())
            .await;
        assert!(matches!(
            rx2.recv().await.unwrap(),
            ServerMessage::OpponentDisconnected { .. }
        ));
        assert_eq!(registry.active_room_count().await, 0);
    }
}
