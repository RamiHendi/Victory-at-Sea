use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

pub const GRID_SIZE: u8 = 10;
pub const SHOTS_PER_TURN: usize = 2;
pub const TOTAL_FLEET_SHIPS: usize = 5;

/// Identifies the two participants in a Battleship match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerId {
    /// Host / Player 1 (Blue tabletop console by default).
    PlayerOne,
    /// Guest / Opponent / Device AI (Red tabletop console by default).
    PlayerTwo,
}

impl PlayerId {
    pub fn opponent(self) -> Self {
        match self {
            Self::PlayerOne => Self::PlayerTwo,
            Self::PlayerTwo => Self::PlayerOne,
        }
    }

    pub fn default_color(self) -> PlayerColor {
        match self {
            Self::PlayerOne => PlayerColor::Blue,
            Self::PlayerTwo => PlayerColor::Red,
        }
    }
}

/// Iconic retro folding battle console themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayerColor {
    Blue,
    Red,
}

impl PlayerColor {
    pub fn opposite(self) -> Self {
        match self {
            Self::Blue => Self::Red,
            Self::Red => Self::Blue,
        }
    }
}

/// Zero-indexed coordinate on a 10x10 ocean/tracking grid (row 0..=9 -> A..=J, col 0..=9 -> 1..=10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Coord {
    pub row: u8,
    pub col: u8,
}

impl Coord {
    pub fn new(row: u8, col: u8) -> Result<Self, GameError> {
        if row < GRID_SIZE && col < GRID_SIZE {
            Ok(Self { row, col })
        } else {
            Err(GameError::OutOfBounds { row, col })
        }
    }

    pub fn is_valid(self) -> bool {
        self.row < GRID_SIZE && self.col < GRID_SIZE
    }

    pub fn index(self) -> usize {
        (self.row as usize) * (GRID_SIZE as usize) + (self.col as usize)
    }

    /// Formats as classic naval notation (e.g., `A1`, `J10`).
    pub fn to_label(self) -> String {
        let row_char = (b'A' + self.row.min(GRID_SIZE - 1)) as char;
        format!("{}{}", row_char, self.col + 1)
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_label())
    }
}

/// Classic 5-ship tabletop fleet composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipType {
    Carrier,
    Battleship,
    Cruiser,
    Submarine,
    Destroyer,
}

impl ShipType {
    pub const ALL: [ShipType; TOTAL_FLEET_SHIPS] = [
        ShipType::Carrier,
        ShipType::Battleship,
        ShipType::Cruiser,
        ShipType::Submarine,
        ShipType::Destroyer,
    ];

    pub const fn length(self) -> u8 {
        match self {
            Self::Carrier => 5,
            Self::Battleship => 4,
            Self::Cruiser => 3,
            Self::Submarine => 3,
            Self::Destroyer => 2,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Carrier => "CARRIER",
            Self::Battleship => "BATTLESHIP",
            Self::Cruiser => "CRUISER",
            Self::Submarine => "SUBMARINE",
            Self::Destroyer => "DESTROYER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Orientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShipPlacement {
    pub ship_type: ShipType,
    pub origin: Coord,
    pub orientation: Orientation,
}

impl ShipPlacement {
    /// Returns all occupied grid cells for this placement, or `Err(GameError::OutOfBounds)` if it spills off-board.
    pub fn occupied_cells(&self) -> Result<Vec<Coord>, GameError> {
        let len = self.ship_type.length();
        let mut cells = Vec::with_capacity(len as usize);
        for offset in 0..len {
            let (row, col) = match self.orientation {
                Orientation::Horizontal => (self.origin.row, self.origin.col.saturating_add(offset)),
                Orientation::Vertical => (self.origin.row.saturating_add(offset), self.origin.col),
            };
            cells.push(Coord::new(row, col)?);
        }
        Ok(cells)
    }
}

/// Visual state of a peg slot on a player's upright 10x10 tracking grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PegState {
    /// Unoccupied grid socket.
    Empty,
    /// Translucent "ghosty" grey peg placed locally before confirming turn (no hit/miss revealed).
    PendingGhostGrey,
    /// Confirmed Miss (Solid White peg).
    ConfirmedMissWhite,
    /// Confirmed Hit (Solid Red peg).
    ConfirmedHitRed,
}

/// Action returned when toggling a pending ghosty-grey peg prior to turn confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PendingPegAction {
    Placed { coord: Coord, pending_count: usize, required_count: usize },
    Removed { coord: Coord, pending_count: usize, required_count: usize },
}

/// Authoritative per-shot result emitted strictly upon `confirm_turn()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

impl ShotResult {
    pub fn coord(&self) -> Coord {
        match *self {
            Self::Hit { coord, .. } | Self::Miss { coord } => coord,
        }
    }

    pub fn is_hit(&self) -> bool {
        matches!(self, Self::Hit { .. })
    }
}

/// Emitted ONLY when a player presses "Confirm / End Turn" (or AI commits its 2-shot volley).
/// Drives ghosty-grey -> Red/White peg transitions, splash/explosion SFX, particles, and 3-second hit overlay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnResolution {
    pub shooter: PlayerId,
    pub turn_number: u32,
    pub results: Vec<ShotResult>,
    pub winner: Option<PlayerId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GamePhase {
    FleetPlacement,
    InProgress,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiDifficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GameMode {
    /// 1. Long Battle: 1 shot per round.
    LongBattle,
    /// 2. Quick Battle: 2 shots per round.
    #[default]
    QuickBattle,
}

impl GameMode {
    pub const fn shots_per_turn(self) -> usize {
        match self {
            Self::LongBattle => 1,
            Self::QuickBattle => 2,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameError {
    #[error("coordinate ({row}, {col}) is outside the 10x10 ocean grid")]
    OutOfBounds { row: u8, col: u8 },

    #[error("fleet must contain all 5 unique ship classes (got {count})")]
    IncompleteFleet { count: usize },

    #[error("duplicate ship class in fleet: {ship_type:?}")]
    DuplicateShip { ship_type: ShipType },

    #[error("ship placement overlap detected at {coord}")]
    ShipOverlap { coord: Coord },

    #[error("invalid phase for this action (current phase: {phase:?})")]
    InvalidPhase { phase: GamePhase },

    #[error("it is currently {active:?}'s turn, not {attempted:?}'s")]
    NotPlayersTurn { active: PlayerId, attempted: PlayerId },

    #[error("coordinate {coord} has already been fired upon")]
    AlreadyTargeted { coord: Coord },

    #[error("maximum pending pegs ({max}) already placed; undo one before placing another")]
    MaxPendingPegsReached { max: usize },

    #[error("cannot confirm turn: placed {placed} of {required} required pending pegs")]
    InsufficientPendingPegs { placed: usize, required: usize },

    #[error("duplicate target coordinate {coord} in volley")]
    DuplicateTargetInVolley { coord: Coord },
}
