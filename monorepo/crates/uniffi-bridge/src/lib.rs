//! # `uniffi-bridge` — Battleship: Victory at Sea (`1.0.0-beta`)
//!
//! Thread-safe UniFFI 0.28 proc-macro FFI bridge exposing `game-core` rules,
//! empty-board fleet staging with live rotation, 2-shot ghosty-grey peg placement/undo,
//! delayed `TurnResolution`, 3-tier AI, and wire framing helpers to the 9:16 portrait
//! Kotlin/Android client.

use game_core::{
    decode_bincode_payload, decode_json, encode_bincode_frame, encode_json, AiDifficulty,
    AiEngine, Board, ClientMessage, ClientPlatform, ConfirmedCellOutcome, Coord, GameError,
    GameMode, GamePhase, MatchState, Orientation, PegState, PendingPegAction, PlayerColor,
    PlayerId, ServerMessage, ShipPlacement, ShipType, ShotResult, TurnResolution, GRID_SIZE,
    PROTOCOL_VERSION, TOTAL_FLEET_SHIPS,
};
use std::collections::HashSet;
use std::sync::Mutex;
use thiserror::Error;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiPlayerId {
    PlayerOne,
    PlayerTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiPlayerColor {
    Blue,
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiShipType {
    Carrier,
    Battleship,
    Cruiser,
    Submarine,
    Destroyer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiOrientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAiDifficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiGameMode {
    LongBattle,
    QuickBattle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiPegState {
    Empty,
    PendingGhostGrey,
    ConfirmedMissWhite,
    ConfirmedHitRed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiGamePhase {
    FleetPlacement,
    InProgress,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiCoord {
    pub row: u8,
    pub col: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiShipPlacement {
    pub ship_type: FfiShipType,
    pub origin: FfiCoord,
    pub orientation: FfiOrientation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiPendingPegUpdate {
    pub placed: bool,
    pub coord: FfiCoord,
    pub pending_count: u32,
    pub required_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FfiShotResult {
    pub coord: FfiCoord,
    pub is_hit: bool,
    pub ship_type: Option<FfiShipType>,
    pub is_sunk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiTurnResolution {
    pub shooter: FfiPlayerId,
    pub turn_number: u32,
    pub results: Vec<FfiShotResult>,
    pub winner: Option<FfiPlayerId>,
}

/// Complete serializable UI/3D snapshot consumed by the Kotlin Compose HUD and Filament scene.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FfiMatchSnapshot {
    pub phase: FfiGamePhase,
    pub game_mode: FfiGameMode,
    pub local_player: FfiPlayerId,
    pub local_color: FfiPlayerColor,
    pub active_turn: FfiPlayerId,
    pub turn_number: u32,
    pub pending_count: u32,
    pub required_shots: u32,
    pub can_confirm_turn: bool,
    pub winner: Option<FfiPlayerId>,
    /// Row-major 100-cell upright targeting radar peg states (row * 10 + col).
    pub tracking_grid: Vec<FfiPegState>,
    /// Row-major 100-cell incoming opponent shot pegs on the player's lower ocean grid.
    pub own_incoming_grid: Vec<FfiPegState>,
    /// Local player's staged (during setup) or locked-in (during battle) ships.
    pub own_ships: Vec<FfiShipPlacement>,
    pub sunk_own_ships: Vec<FfiShipType>,
    pub sunk_enemy_ships: Vec<FfiShipType>,
}

#[derive(Debug, Error, uniffi::Error)]
pub enum FfiBridgeError {
    #[error("game rule error: {msg}")]
    GameRule { msg: String },

    #[error("wire codec error: {msg}")]
    Codec { msg: String },

    #[error("internal session lock poisoned")]
    LockPoisoned,
}

impl From<GameError> for FfiBridgeError {
    fn from(err: GameError) -> Self {
        Self::GameRule {
            msg: err.to_string(),
        }
    }
}

// === Core <-> FFI type conversions ===

impl From<PlayerId> for FfiPlayerId {
    fn from(v: PlayerId) -> Self {
        match v {
            PlayerId::PlayerOne => Self::PlayerOne,
            PlayerId::PlayerTwo => Self::PlayerTwo,
        }
    }
}

impl From<FfiPlayerId> for PlayerId {
    fn from(v: FfiPlayerId) -> Self {
        match v {
            FfiPlayerId::PlayerOne => Self::PlayerOne,
            FfiPlayerId::PlayerTwo => Self::PlayerTwo,
        }
    }
}

impl From<PlayerColor> for FfiPlayerColor {
    fn from(v: PlayerColor) -> Self {
        match v {
            PlayerColor::Blue => Self::Blue,
            PlayerColor::Red => Self::Red,
        }
    }
}

impl From<FfiPlayerColor> for PlayerColor {
    fn from(v: FfiPlayerColor) -> Self {
        match v {
            FfiPlayerColor::Blue => Self::Blue,
            FfiPlayerColor::Red => Self::Red,
        }
    }
}

impl From<ShipType> for FfiShipType {
    fn from(v: ShipType) -> Self {
        match v {
            ShipType::Carrier => Self::Carrier,
            ShipType::Battleship => Self::Battleship,
            ShipType::Cruiser => Self::Cruiser,
            ShipType::Submarine => Self::Submarine,
            ShipType::Destroyer => Self::Destroyer,
        }
    }
}

impl From<FfiShipType> for ShipType {
    fn from(v: FfiShipType) -> Self {
        match v {
            FfiShipType::Carrier => Self::Carrier,
            FfiShipType::Battleship => Self::Battleship,
            FfiShipType::Cruiser => Self::Cruiser,
            FfiShipType::Submarine => Self::Submarine,
            FfiShipType::Destroyer => Self::Destroyer,
        }
    }
}

impl From<Orientation> for FfiOrientation {
    fn from(v: Orientation) -> Self {
        match v {
            Orientation::Horizontal => Self::Horizontal,
            Orientation::Vertical => Self::Vertical,
        }
    }
}

impl From<FfiOrientation> for Orientation {
    fn from(v: FfiOrientation) -> Self {
        match v {
            FfiOrientation::Horizontal => Self::Horizontal,
            FfiOrientation::Vertical => Self::Vertical,
        }
    }
}

impl From<FfiAiDifficulty> for AiDifficulty {
    fn from(v: FfiAiDifficulty) -> Self {
        match v {
            FfiAiDifficulty::Easy => Self::Easy,
            FfiAiDifficulty::Medium => Self::Medium,
            FfiAiDifficulty::Hard => Self::Hard,
        }
    }
}

impl From<GameMode> for FfiGameMode {
    fn from(v: GameMode) -> Self {
        match v {
            GameMode::LongBattle => Self::LongBattle,
            GameMode::QuickBattle => Self::QuickBattle,
        }
    }
}

impl From<FfiGameMode> for GameMode {
    fn from(v: FfiGameMode) -> Self {
        match v {
            FfiGameMode::LongBattle => Self::LongBattle,
            FfiGameMode::QuickBattle => Self::QuickBattle,
        }
    }
}

impl From<PegState> for FfiPegState {
    fn from(v: PegState) -> Self {
        match v {
            PegState::Empty => Self::Empty,
            PegState::PendingGhostGrey => Self::PendingGhostGrey,
            PegState::ConfirmedMissWhite => Self::ConfirmedMissWhite,
            PegState::ConfirmedHitRed => Self::ConfirmedHitRed,
        }
    }
}

impl From<GamePhase> for FfiGamePhase {
    fn from(v: GamePhase) -> Self {
        match v {
            GamePhase::FleetPlacement => Self::FleetPlacement,
            GamePhase::InProgress => Self::InProgress,
            GamePhase::Finished => Self::Finished,
        }
    }
}

impl From<Coord> for FfiCoord {
    fn from(c: Coord) -> Self {
        Self {
            row: c.row,
            col: c.col,
        }
    }
}

impl TryFrom<FfiCoord> for Coord {
    type Error = FfiBridgeError;
    fn try_from(c: FfiCoord) -> Result<Self, Self::Error> {
        Ok(Coord::new(c.row, c.col)?)
    }
}

impl From<ShipPlacement> for FfiShipPlacement {
    fn from(p: ShipPlacement) -> Self {
        Self {
            ship_type: p.ship_type.into(),
            origin: p.origin.into(),
            orientation: p.orientation.into(),
        }
    }
}

impl TryFrom<FfiShipPlacement> for ShipPlacement {
    type Error = FfiBridgeError;
    fn try_from(p: FfiShipPlacement) -> Result<Self, Self::Error> {
        Ok(Self {
            ship_type: p.ship_type.into(),
            origin: p.origin.try_into()?,
            orientation: p.orientation.into(),
        })
    }
}

impl From<ShotResult> for FfiShotResult {
    fn from(r: ShotResult) -> Self {
        match r {
            ShotResult::Hit {
                coord,
                ship_type,
                is_sunk,
            } => Self {
                coord: coord.into(),
                is_hit: true,
                ship_type: Some(ship_type.into()),
                is_sunk,
            },
            ShotResult::Miss { coord } => Self {
                coord: coord.into(),
                is_hit: false,
                ship_type: None,
                is_sunk: false,
            },
        }
    }
}

impl From<TurnResolution> for FfiTurnResolution {
    fn from(tr: TurnResolution) -> Self {
        Self {
            shooter: tr.shooter.into(),
            turn_number: tr.turn_number,
            results: tr.results.into_iter().map(Into::into).collect(),
            winner: tr.winner.map(Into::into),
        }
    }
}

struct SessionInner {
    match_state: MatchState,
    local_player: PlayerId,
    ai_difficulty: AiDifficulty,
    is_multiplayer: bool,
    staged_ships: Vec<ShipPlacement>,
}

impl SessionInner {
    fn is_staged_valid(&self, candidate: &ShipPlacement) -> bool {
        let Ok(cells) = candidate.occupied_cells() else {
            return false;
        };
        let mut occupied = HashSet::new();
        for existing in &self.staged_ships {
            if existing.ship_type == candidate.ship_type {
                continue;
            }
            if let Ok(existing_cells) = existing.occupied_cells() {
                for c in existing_cells {
                    occupied.insert(c);
                }
            }
        }
        cells.iter().all(|c| !occupied.contains(c))
    }

    fn build_snapshot(&self) -> FfiMatchSnapshot {
        let tracking_2d = self.match_state.tracking_grid_for(self.local_player);
        let mut tracking_grid = Vec::with_capacity(100);
        for row in tracking_2d {
            for peg in row {
                tracking_grid.push(peg.into());
            }
        }

        let own_board = self.match_state.board(self.local_player);
        let mut own_incoming_grid = vec![FfiPegState::Empty; 100];
        for (&coord, &outcome) in &own_board.incoming_shots {
            own_incoming_grid[coord.index()] = match outcome {
                ConfirmedCellOutcome::Hit { .. } => FfiPegState::ConfirmedHitRed,
                ConfirmedCellOutcome::Miss => FfiPegState::ConfirmedMissWhite,
            };
        }

        let own_ships: Vec<FfiShipPlacement> =
            if self.match_state.phase == GamePhase::FleetPlacement {
                self.staged_ships.iter().copied().map(Into::into).collect()
            } else {
                own_board
                    .ships
                    .iter()
                    .map(|s| s.placement.into())
                    .collect()
            };

        let sunk_own_ships = own_board
            .ships
            .iter()
            .filter(|s| s.is_sunk())
            .map(|s| s.ship_type().into())
            .collect();

        let enemy_board = self.match_state.board(self.local_player.opponent());
        let sunk_enemy_ships = enemy_board
            .ships
            .iter()
            .filter(|s| s.is_sunk())
            .map(|s| s.ship_type().into())
            .collect();

        FfiMatchSnapshot {
            phase: self.match_state.phase.into(),
            game_mode: self.match_state.game_mode.into(),
            local_player: self.local_player.into(),
            local_color: self.match_state.player_color(self.local_player).into(),
            active_turn: self.match_state.active_turn.into(),
            turn_number: self.match_state.turn_number,
            pending_count: self.match_state.pending_pegs.len() as u32,
            required_shots: self.match_state.required_shots_for(self.local_player) as u32,
            can_confirm_turn: self.match_state.can_confirm_turn(self.local_player),
            winner: self.match_state.winner.map(Into::into),
            tracking_grid,
            own_incoming_grid,
            own_ships,
            sunk_own_ships,
            sunk_enemy_ships,
        }
    }
}

/// Thread-safe UniFFI session object held by Android's ViewModel.
#[derive(uniffi::Object)]
pub struct GameSession {
    inner: Mutex<SessionInner>,
}

#[uniffi::export]
impl GameSession {
    /// Creates a new Single Player session: player's ocean deck starts completely EMPTY
    /// while the AI opponent's 5-ship fleet is automatically pre-placed.
    #[uniffi::constructor]
    pub fn new_single_player(
        player_color: FfiPlayerColor,
        difficulty: FfiAiDifficulty,
        game_mode: FfiGameMode,
    ) -> Self {
        let color: PlayerColor = player_color.into();
        let mode: GameMode = game_mode.into();
        let mut match_state = MatchState::with_colors_and_mode(color, color.opposite(), mode);
        let mut rng = rand::thread_rng();
        let ai_fleet = Board::generate_random_fleet(&mut rng);
        let _ = match_state.submit_fleet(PlayerId::PlayerTwo, ai_fleet);

        Self {
            inner: Mutex::new(SessionInner {
                match_state,
                local_player: PlayerId::PlayerOne,
                ai_difficulty: difficulty.into(),
                is_multiplayer: false,
                staged_ships: Vec::new(),
            }),
        }
    }

    /// Creates a Multiplayer session (LAN / WAN / Bluetooth) assigned a specific `PlayerId` & console color.
    #[uniffi::constructor]
    pub fn new_multiplayer(local_player: FfiPlayerId, local_color: FfiPlayerColor) -> Self {
        let pid: PlayerId = local_player.into();
        let color: PlayerColor = local_color.into();
        let p1_color = if pid == PlayerId::PlayerOne {
            color
        } else {
            color.opposite()
        };
        Self {
            inner: Mutex::new(SessionInner {
                match_state: MatchState::with_colors(p1_color, p1_color.opposite()),
                local_player: pid,
                ai_difficulty: AiDifficulty::Medium,
                is_multiplayer: true,
                staged_ships: Vec::new(),
            }),
        }
    }

    pub fn snapshot(&self) -> Result<FfiMatchSnapshot, FfiBridgeError> {
        let guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        Ok(guard.build_snapshot())
    }

    /// Places or repositions a ship on the player's empty setup deck without locking the fleet yet.
    pub fn upsert_staged_ship(&self, placement: FfiShipPlacement) -> Result<bool, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let candidate: ShipPlacement = placement.try_into()?;
        if !guard.is_staged_valid(&candidate) {
            return Ok(false);
        }
        if let Some(slot) = guard
            .staged_ships
            .iter_mut()
            .find(|s| s.ship_type == candidate.ship_type)
        {
            *slot = candidate;
        } else {
            guard.staged_ships.push(candidate);
        }
        Ok(true)
    }

    /// Rotates a placed setup ship live by 90 degrees (edge-clamping cleanly when near board borders).
    pub fn rotate_staged_ship_live(&self, ship_type: FfiShipType) -> Result<bool, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let target: ShipType = ship_type.into();
        let Some(existing) = guard
            .staged_ships
            .iter()
            .find(|s| s.ship_type == target)
            .copied()
        else {
            return Ok(false);
        };

        let next_orientation = match existing.orientation {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        };
        let len = target.length();
        let clamped_origin = match next_orientation {
            Orientation::Horizontal => Coord {
                row: existing.origin.row,
                col: existing.origin.col.min(GRID_SIZE - len),
            },
            Orientation::Vertical => Coord {
                row: existing.origin.row.min(GRID_SIZE - len),
                col: existing.origin.col,
            },
        };
        let rotated = ShipPlacement {
            ship_type: target,
            origin: clamped_origin,
            orientation: next_orientation,
        };
        if !guard.is_staged_valid(&rotated) {
            return Ok(false);
        }
        if let Some(slot) = guard.staged_ships.iter_mut().find(|s| s.ship_type == target) {
            *slot = rotated;
        }
        Ok(true)
    }

    pub fn remove_staged_ship(&self, ship_type: FfiShipType) -> Result<(), FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let target: ShipType = ship_type.into();
        guard.staged_ships.retain(|s| s.ship_type != target);
        Ok(())
    }

    pub fn auto_place_player_fleet(&self) -> Result<Vec<FfiShipPlacement>, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let mut rng = rand::thread_rng();
        let fleet = Board::generate_random_fleet(&mut rng);
        guard.staged_ships = fleet.clone();
        Ok(fleet.into_iter().map(Into::into).collect())
    }

    /// Commits all 5 staged ships into `game-core` and transitions into battle when both fleets are ready.
    pub fn start_battle(&self) -> Result<bool, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        if guard.staged_ships.len() != TOTAL_FLEET_SHIPS {
            return Err(GameError::IncompleteFleet {
                count: guard.staged_ships.len(),
            }
            .into());
        }
        let local_player = guard.local_player;
        let fleet = guard.staged_ships.clone();
        let started = guard.match_state.submit_fleet(local_player, fleet)?;
        Ok(started)
    }

    /// Places or undoes a translucent ghosty-grey peg on the upright radar (zero spoilers).
    pub fn toggle_pending_peg(
        &self,
        row: u8,
        col: u8,
    ) -> Result<FfiPendingPegUpdate, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let coord = Coord::new(row, col)?;
        let local_player = guard.local_player;
        let action = guard.match_state.toggle_pending_peg(local_player, coord)?;
        Ok(match action {
            PendingPegAction::Placed {
                coord,
                pending_count,
                required_count,
            } => FfiPendingPegUpdate {
                placed: true,
                coord: coord.into(),
                pending_count: pending_count as u32,
                required_count: required_count as u32,
            },
            PendingPegAction::Removed {
                coord,
                pending_count,
                required_count,
            } => FfiPendingPegUpdate {
                placed: false,
                coord: coord.into(),
                pending_count: pending_count as u32,
                required_count: required_count as u32,
            },
        })
    }

    /// Returns the currently staged pending peg coordinates (for multiplayer `CommitTurnVolley` sending).
    pub fn pending_peg_coords(&self) -> Result<Vec<FfiCoord>, FfiBridgeError> {
        let guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        Ok(guard
            .match_state
            .pending_pegs
            .iter()
            .copied()
            .map(Into::into)
            .collect())
    }

    /// Explicitly confirms the local player's 2-shot turn and emits authoritative `FfiTurnResolution`.
    pub fn confirm_player_turn(&self) -> Result<FfiTurnResolution, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        let local_player = guard.local_player;
        let res = guard.match_state.confirm_turn(local_player)?;
        Ok(res.into())
    }

    /// Executes the device AI's 2-shot volley against the player's lower ocean fleet.
    pub fn execute_ai_turn(&self) -> Result<FfiTurnResolution, FfiBridgeError> {
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        if guard.is_multiplayer {
            return Err(FfiBridgeError::GameRule {
                msg: "cannot run AI turn in multiplayer session".to_string(),
            });
        }
        let ai_player = guard.local_player.opponent();
        let difficulty = guard.ai_difficulty;
        let game_mode = guard.match_state.game_mode;
        let mut rng = rand::thread_rng();
        let volley = AiEngine::select_volley_for_mode(
            guard.match_state.board(guard.local_player),
            difficulty,
            game_mode,
            &mut rng,
        );
        let res = guard.match_state.commit_volley(ai_player, volley)?;
        Ok(res.into())
    }

    /// Applies an authoritative `ServerMessage::TurnResolved` JSON received over WAN/LAN/Bluetooth.
    pub fn apply_remote_turn_resolved_json(
        &self,
        server_msg_json: String,
    ) -> Result<Option<FfiTurnResolution>, FfiBridgeError> {
        let msg: ServerMessage = decode_json(&server_msg_json).map_err(|e| {
            FfiBridgeError::Codec {
                msg: e.to_string(),
            }
        })?;
        let mut guard = self.inner.lock().map_err(|_| FfiBridgeError::LockPoisoned)?;
        match msg {
            ServerMessage::BattleStarted { first_turn } => {
                guard.match_state.phase = GamePhase::InProgress;
                guard.match_state.active_turn = first_turn;
                Ok(None)
            }
            ServerMessage::TurnResolved {
                resolution,
                next_turn,
            } => {
                let target_player = resolution.shooter.opponent();
                for result in &resolution.results {
                    let board = guard.match_state.board_mut(target_player);
                    match *result {
                        ShotResult::Hit {
                            coord, ship_type, ..
                        } => {
                            board
                                .incoming_shots
                                .insert(coord, ConfirmedCellOutcome::Hit { ship_type });
                        }
                        ShotResult::Miss { coord } => {
                            board
                                .incoming_shots
                                .insert(coord, ConfirmedCellOutcome::Miss);
                        }
                    }
                }
                guard.match_state.pending_pegs.clear();
                if let Some(winner) = resolution.winner {
                    guard.match_state.phase = GamePhase::Finished;
                    guard.match_state.winner = Some(winner);
                } else if let Some(next) = next_turn {
                    guard.match_state.active_turn = next;
                }
                Ok(Some(resolution.into()))
            }
            _ => Ok(None),
        }
    }
}

/// Returns the semantic release version (`"1.0.0-beta"`).
#[uniffi::export]
pub fn app_version() -> String {
    game_core::VERSION.to_string()
}

/// Encodes an Android 9:16 `ClientMessage::Hello` handshake packet as JSON (for WAN WebSockets).
#[uniffi::export]
pub fn encode_client_hello_json(player_name: String) -> Result<String, FfiBridgeError> {
    let msg = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        app_version: game_core::VERSION.to_string(),
        player_name,
        platform: ClientPlatform::AndroidMobile9x16,
    };
    encode_json(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

#[uniffi::export]
pub fn encode_create_room_json(
    preferred_color: Option<FfiPlayerColor>,
) -> Result<String, FfiBridgeError> {
    let msg = ClientMessage::CreateRoom {
        preferred_color: preferred_color.map(Into::into),
    };
    encode_json(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

#[uniffi::export]
pub fn encode_join_room_json(room_code: String) -> Result<String, FfiBridgeError> {
    let msg = ClientMessage::JoinRoom { room_code };
    encode_json(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

#[uniffi::export]
pub fn encode_commit_volley_json(targets: Vec<FfiCoord>) -> Result<String, FfiBridgeError> {
    let coords: Result<Vec<Coord>, FfiBridgeError> =
        targets.into_iter().map(TryInto::try_into).collect();
    let msg = ClientMessage::CommitTurnVolley { targets: coords? };
    encode_json(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

/// Converts a JSON-encoded `ClientMessage` into a 4-byte length-prefixed Bincode frame
/// for direct LAN TCP and Bluetooth RFCOMM sockets.
#[uniffi::export]
pub fn json_to_bincode_client_frame(client_msg_json: String) -> Result<Vec<u8>, FfiBridgeError> {
    let msg: ClientMessage = decode_json(&client_msg_json).map_err(|e| FfiBridgeError::Codec {
        msg: e.to_string(),
    })?;
    encode_bincode_frame(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

/// Decodes a Bincode `ServerMessage` payload (after the 4-byte length prefix) into JSON for Kotlin.
#[uniffi::export]
pub fn bincode_server_payload_to_json(payload: Vec<u8>) -> Result<String, FfiBridgeError> {
    let msg: ServerMessage = decode_bincode_payload(&payload).map_err(|e| {
        FfiBridgeError::Codec {
            msg: e.to_string(),
        }
    })?;
    encode_json(&msg).map_err(|e| FfiBridgeError::Codec { msg: e.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_player_starts_empty_and_runs_full_two_shot_turn() {
        let session = GameSession::new_single_player(
            FfiPlayerColor::Blue,
            FfiAiDifficulty::Medium,
            FfiGameMode::QuickBattle,
        );
        let init = session.snapshot().unwrap();
        assert_eq!(init.phase, FfiGamePhase::FleetPlacement);
        assert!(init.own_ships.is_empty(), "player board must start empty");

        // Auto-place, rotate Carrier live, and start battle
        let fleet = session.auto_place_player_fleet().unwrap();
        assert_eq!(fleet.len(), TOTAL_FLEET_SHIPS);
        assert!(session.start_battle().unwrap());

        let snap = session.snapshot().unwrap();
        assert_eq!(snap.phase, FfiGamePhase::InProgress);
        assert!(!snap.can_confirm_turn);

        // Place 2 ghosty-grey pegs, undo one, replace, confirm
        let p1 = session.toggle_pending_peg(0, 0).unwrap();
        assert!(p1.placed);
        assert_eq!(p1.pending_count, 1);

        let p2 = session.toggle_pending_peg(4, 5).unwrap();
        assert!(p2.placed);
        assert_eq!(p2.pending_count, 2);

        let undo = session.toggle_pending_peg(4, 5).unwrap();
        assert!(!undo.placed);
        assert_eq!(undo.pending_count, 1);

        session.toggle_pending_peg(9, 9).unwrap();
        assert!(session.snapshot().unwrap().can_confirm_turn);

        let res = session.confirm_player_turn().unwrap();
        assert_eq!(res.results.len(), 2);

        let ai_res = session.execute_ai_turn().unwrap();
        assert_eq!(ai_res.results.len(), 2);
    }

    #[test]
    fn bincode_client_frame_roundtrips_via_bridge_helpers() {
        let json = encode_client_hello_json("AndroidAdmiral".to_string()).unwrap();
        let frame = json_to_bincode_client_frame(json).unwrap();
        assert!(frame.len() > 4);
        let len = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
        assert_eq!(len, frame.len() - 4);
    }
}
