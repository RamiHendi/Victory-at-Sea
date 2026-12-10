use crate::board::{Board, ConfirmedCellOutcome};
use crate::types::{
    Coord, GameError, GameMode, GamePhase, PegState, PendingPegAction, PlayerColor, PlayerId,
    ShipPlacement, TurnResolution, GRID_SIZE, SHOTS_PER_TURN,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Transport-agnostic Battleship: Victory at Sea match state machine.
///
/// Guarantees:
/// - Player 1 receives the Blue console (or custom chosen color) and Player 2 receives the opposite Red console.
/// - `toggle_pending_peg(player, coord)` places or removes translucent ghosty-grey pegs (0..=2) with ZERO hit/miss spoilers.
/// - `confirm_turn(player)` is the ONLY entry point that evaluates shots and emits `TurnResolution { results, winner }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchState {
    pub phase: GamePhase,
    pub game_mode: GameMode,
    pub active_turn: PlayerId,
    pub turn_number: u32,
    pub player_one_board: Board,
    pub player_two_board: Board,
    /// Unconfirmed ghosty-grey pegs placed by the currently active player (1 in Long, 2 in Quick).
    pub pending_pegs: Vec<Coord>,
    pub winner: Option<PlayerId>,
    pub history: Vec<TurnResolution>,
}

impl MatchState {
    /// Creates a new match using classic Red/Blue console assignment (PlayerOne = Blue, PlayerTwo = Red).
    pub fn new_classic() -> Self {
        Self::with_colors_and_mode(PlayerColor::Blue, PlayerColor::Red, GameMode::QuickBattle)
    }

    /// Creates a new match with explicit Red/Blue console colors (defaulting to QuickBattle 2-shot mode).
    pub fn with_colors(player_one_color: PlayerColor, player_two_color: PlayerColor) -> Self {
        Self::with_colors_and_mode(player_one_color, player_two_color, GameMode::QuickBattle)
    }

    /// Creates a new match with explicit console colors and battle mode (LongBattle = 1/rd, QuickBattle = 2/rd).
    pub fn with_colors_and_mode(
        player_one_color: PlayerColor,
        _player_two_color: PlayerColor,
        game_mode: GameMode,
    ) -> Self {
        let p2_color = player_one_color.opposite();
        Self {
            phase: GamePhase::FleetPlacement,
            game_mode,
            active_turn: PlayerId::PlayerOne,
            turn_number: 1,
            player_one_board: Board::new(PlayerId::PlayerOne, player_one_color),
            player_two_board: Board::new(PlayerId::PlayerTwo, p2_color),
            pending_pegs: Vec::with_capacity(SHOTS_PER_TURN),
            winner: None,
            history: Vec::new(),
        }
    }

    pub fn board(&self, player: PlayerId) -> &Board {
        match player {
            PlayerId::PlayerOne => &self.player_one_board,
            PlayerId::PlayerTwo => &self.player_two_board,
        }
    }

    pub fn board_mut(&mut self, player: PlayerId) -> &mut Board {
        match player {
            PlayerId::PlayerOne => &mut self.player_one_board,
            PlayerId::PlayerTwo => &mut self.player_two_board,
        }
    }

    pub fn player_color(&self, player: PlayerId) -> PlayerColor {
        self.board(player).color
    }

    /// Submits and validates a player's 5-ship fleet. Transitions to `GamePhase::InProgress` once both fleets are locked.
    pub fn submit_fleet(
        &mut self,
        player: PlayerId,
        placements: Vec<ShipPlacement>,
    ) -> Result<bool, GameError> {
        if self.phase != GamePhase::FleetPlacement {
            return Err(GameError::InvalidPhase { phase: self.phase });
        }

        self.board_mut(player).validate_and_set_fleet(placements)?;

        if self.player_one_board.fleet_ready && self.player_two_board.fleet_ready {
            self.phase = GamePhase::InProgress;
            self.active_turn = PlayerId::PlayerOne;
            self.turn_number = 1;
            self.pending_pegs.clear();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Returns how many shots are required for `player` to confirm their turn (1 in Long Battle, 2 in Quick Battle).
    pub fn required_shots_for(&self, player: PlayerId) -> usize {
        let opponent_unshot = self.board(player.opponent()).unshot_cell_count();
        self.game_mode.shots_per_turn().min(opponent_unshot)
    }

    /// Interactive peg placement and undo on the active player's upright 10x10 tracking grid.
    ///
    /// - Pressing an empty unshot cell places a translucent ghosty-grey peg (up to 2).
    /// - Pressing an already-placed ghosty-grey peg undoes and removes it.
    /// - NEVER inspects opponent ships or reveals Hit/Miss outcomes.
    pub fn toggle_pending_peg(
        &mut self,
        player: PlayerId,
        coord: Coord,
    ) -> Result<PendingPegAction, GameError> {
        if self.phase != GamePhase::InProgress {
            return Err(GameError::InvalidPhase { phase: self.phase });
        }
        if self.active_turn != player {
            return Err(GameError::NotPlayersTurn {
                active: self.active_turn,
                attempted: player,
            });
        }
        if !coord.is_valid() {
            return Err(GameError::OutOfBounds {
                row: coord.row,
                col: coord.col,
            });
        }

        let target_board = self.board(player.opponent());
        if target_board.has_been_targeted(coord) {
            return Err(GameError::AlreadyTargeted { coord });
        }

        let required = self.required_shots_for(player);

        // Toggle off (undo) if already pending
        if let Some(pos) = self.pending_pegs.iter().position(|&c| c == coord) {
            self.pending_pegs.remove(pos);
            return Ok(PendingPegAction::Removed {
                coord,
                pending_count: self.pending_pegs.len(),
                required_count: required,
            });
        }

        if self.pending_pegs.len() >= required {
            return Err(GameError::MaxPendingPegsReached { max: required });
        }

        self.pending_pegs.push(coord);
        Ok(PendingPegAction::Placed {
            coord,
            pending_count: self.pending_pegs.len(),
            required_count: required,
        })
    }

    /// Returns whether the "Confirm / End Turn" button should be enabled for `player`.
    pub fn can_confirm_turn(&self, player: PlayerId) -> bool {
        if self.phase != GamePhase::InProgress || self.active_turn != player {
            return false;
        }
        let required = self.required_shots_for(player);
        required > 0 && self.pending_pegs.len() == required
    }

    /// Explicitly confirms the active player's turn, resolving all pending ghosty-grey pegs
    /// into solid Red (Hit) or White (Miss) pegs and emitting `TurnResolution`.
    pub fn confirm_turn(&mut self, player: PlayerId) -> Result<TurnResolution, GameError> {
        if self.phase != GamePhase::InProgress {
            return Err(GameError::InvalidPhase { phase: self.phase });
        }
        if self.active_turn != player {
            return Err(GameError::NotPlayersTurn {
                active: self.active_turn,
                attempted: player,
            });
        }

        let required = self.required_shots_for(player);
        if self.pending_pegs.len() != required || required == 0 {
            return Err(GameError::InsufficientPendingPegs {
                placed: self.pending_pegs.len(),
                required,
            });
        }

        let committed_targets = std::mem::take(&mut self.pending_pegs);
        self.resolve_committed_volley(player, committed_targets)
    }

    /// Convenience helper for network peers or AI committing a finalized 2-shot volley atomically.
    pub fn commit_volley(
        &mut self,
        player: PlayerId,
        targets: Vec<Coord>,
    ) -> Result<TurnResolution, GameError> {
        if self.phase != GamePhase::InProgress {
            return Err(GameError::InvalidPhase { phase: self.phase });
        }
        if self.active_turn != player {
            return Err(GameError::NotPlayersTurn {
                active: self.active_turn,
                attempted: player,
            });
        }

        let required = self.required_shots_for(player);
        if targets.len() != required || required == 0 {
            return Err(GameError::InsufficientPendingPegs {
                placed: targets.len(),
                required,
            });
        }

        let mut seen = HashSet::with_capacity(targets.len());
        let target_board = self.board(player.opponent());
        for &coord in &targets {
            if !coord.is_valid() {
                return Err(GameError::OutOfBounds {
                    row: coord.row,
                    col: coord.col,
                });
            }
            if !seen.insert(coord) {
                return Err(GameError::DuplicateTargetInVolley { coord });
            }
            if target_board.has_been_targeted(coord) {
                return Err(GameError::AlreadyTargeted { coord });
            }
        }

        self.pending_pegs.clear();
        self.resolve_committed_volley(player, targets)
    }

    fn resolve_committed_volley(
        &mut self,
        shooter: PlayerId,
        targets: Vec<Coord>,
    ) -> Result<TurnResolution, GameError> {
        let opponent = shooter.opponent();
        let current_turn = self.turn_number;

        let mut results = Vec::with_capacity(targets.len());
        {
            let target_board = self.board_mut(opponent);
            for coord in targets {
                let res = target_board.apply_confirmed_shot(coord)?;
                results.push(res);
            }
        }

        let winner = if self.board(opponent).all_ships_sunk() {
            self.phase = GamePhase::Finished;
            self.winner = Some(shooter);
            Some(shooter)
        } else {
            // Advance turn: after PlayerTwo finishes, increment full round counter
            if shooter == PlayerId::PlayerTwo {
                self.turn_number += 1;
            }
            self.active_turn = opponent;
            None
        };

        let resolution = TurnResolution {
            shooter,
            turn_number: current_turn,
            results,
            winner,
        };
        self.history.push(resolution.clone());
        Ok(resolution)
    }

    /// Returns a 10x10 visual peg matrix for `viewer`'s upright tracking grid
    /// (Empty, PendingGhostGrey, ConfirmedMissWhite, ConfirmedHitRed) without leaking hidden ship positions.
    pub fn tracking_grid_for(&self, viewer: PlayerId) -> [[PegState; GRID_SIZE as usize]; GRID_SIZE as usize] {
        let mut grid = [[PegState::Empty; GRID_SIZE as usize]; GRID_SIZE as usize];
        let opponent_board = self.board(viewer.opponent());

        for (&coord, &outcome) in &opponent_board.incoming_shots {
            grid[coord.row as usize][coord.col as usize] = match outcome {
                ConfirmedCellOutcome::Hit { .. } => PegState::ConfirmedHitRed,
                ConfirmedCellOutcome::Miss => PegState::ConfirmedMissWhite,
            };
        }

        if self.phase == GamePhase::InProgress && self.active_turn == viewer {
            for &coord in &self.pending_pegs {
                grid[coord.row as usize][coord.col as usize] = PegState::PendingGhostGrey;
            }
        }

        grid
    }
}
