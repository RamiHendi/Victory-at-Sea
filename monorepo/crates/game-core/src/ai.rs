use crate::board::{Board, ConfirmedCellOutcome};
use crate::types::{AiDifficulty, Coord, GameMode, Orientation, ShipPlacement, GRID_SIZE};
use rand::seq::SliceRandom;
use rand::{Rng, RngExt};
use std::collections::HashSet;

/// 3-Tier Device AI Engine selecting 1 (Long Battle) or 2 (Quick Battle) distinct targets per turn.
pub struct AiEngine;

impl AiEngine {
    /// Chooses the AI's 2-shot volley (QuickBattle default) without peeking at unhit hidden ships.
    pub fn select_volley<R: Rng + ?Sized>(
        target_board: &Board,
        difficulty: AiDifficulty,
        rng: &mut R,
    ) -> Vec<Coord> {
        Self::select_volley_for_mode(target_board, difficulty, GameMode::QuickBattle, rng)
    }

    /// Chooses the AI's targets for the given battle mode (1 shot in LongBattle, 2 in QuickBattle).
    pub fn select_volley_for_mode<R: Rng + ?Sized>(
        target_board: &Board,
        difficulty: AiDifficulty,
        game_mode: GameMode,
        rng: &mut R,
    ) -> Vec<Coord> {
        let required = game_mode
            .shots_per_turn()
            .min(target_board.unshot_cell_count());
        if required == 0 {
            return Vec::new();
        }

        let mut available = Vec::with_capacity(target_board.unshot_cell_count());
        for row in 0..GRID_SIZE {
            for col in 0..GRID_SIZE {
                let c = Coord { row, col };
                if !target_board.has_been_targeted(c) {
                    available.push(c);
                }
            }
        }

        match difficulty {
            AiDifficulty::Easy => Self::select_easy(available, required, rng),
            AiDifficulty::Medium => Self::select_medium(target_board, available, required, rng),
            AiDifficulty::Hard => Self::select_hard_heatmap(target_board, available, required, rng),
        }
    }

    /// Easy: Uniform random unshot coordinates.
    fn select_easy<R: Rng + ?Sized>(
        mut available: Vec<Coord>,
        required: usize,
        rng: &mut R,
    ) -> Vec<Coord> {
        available.shuffle(rng);
        available.into_iter().take(required).collect()
    }

    /// Medium: Hunt & Target (orthogonal neighbors of unsunk hits, otherwise parity checkerboard sweep).
    fn select_medium<R: Rng + ?Sized>(
        target_board: &Board,
        available: Vec<Coord>,
        required: usize,
        rng: &mut R,
    ) -> Vec<Coord> {
        let sunk_cells = target_board.sunk_cells();
        let active_hits: Vec<Coord> = target_board
            .incoming_shots
            .iter()
            .filter_map(|(&coord, &outcome)| match outcome {
                ConfirmedCellOutcome::Hit { .. } if !sunk_cells.contains(&coord) => Some(coord),
                _ => None,
            })
            .collect();

        let mut chosen = Vec::with_capacity(required);
        let mut chosen_set = HashSet::with_capacity(required);

        // Target Mode: probe orthogonal neighbors around active unsunk hits
        let mut neighbor_candidates = Vec::new();
        let deltas: [(i8, i8); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        for hit in &active_hits {
            for (dr, dc) in deltas {
                let nr = hit.row as i8 + dr;
                let nc = hit.col as i8 + dc;
                if nr >= 0 && nr < GRID_SIZE as i8 && nc >= 0 && nc < GRID_SIZE as i8 {
                    let next = Coord {
                        row: nr as u8,
                        col: nc as u8,
                    };
                    if !target_board.has_been_targeted(next) {
                        neighbor_candidates.push(next);
                    }
                }
            }
        }
        neighbor_candidates.shuffle(rng);
        for cand in neighbor_candidates {
            if chosen_set.insert(cand) {
                chosen.push(cand);
                if chosen.len() == required {
                    return chosen;
                }
            }
        }

        // Hunt Mode: prefer checkerboard parity squares
        let mut parity: Vec<Coord> = available
            .iter()
            .copied()
            .filter(|c| (c.row + c.col) % 2 == 0 && !chosen_set.contains(c))
            .collect();
        parity.shuffle(rng);
        for cand in parity {
            if chosen_set.insert(cand) {
                chosen.push(cand);
                if chosen.len() == required {
                    return chosen;
                }
            }
        }

        // Fallback to any remaining unshot cell
        let mut rest: Vec<Coord> = available
            .into_iter()
            .filter(|c| !chosen_set.contains(c))
            .collect();
        rest.shuffle(rng);
        for cand in rest {
            chosen.push(cand);
            if chosen.len() == required {
                break;
            }
        }
        chosen
    }

    /// Hard: Probability Density Heatmap enumerating all valid placements of every remaining unsunk ship.
    fn select_hard_heatmap<R: Rng + ?Sized>(
        target_board: &Board,
        available: Vec<Coord>,
        required: usize,
        rng: &mut R,
    ) -> Vec<Coord> {
        let sunk_cells = target_board.sunk_cells();
        let remaining_ships = target_board.remaining_ship_types();
        let mut scores = [[0.0_f64; GRID_SIZE as usize]; GRID_SIZE as usize];
        let mut has_active_hits = false;

        for ship_type in remaining_ships {
            let len = ship_type.length();
            for orientation in [Orientation::Horizontal, Orientation::Vertical] {
                let max_row = match orientation {
                    Orientation::Vertical => GRID_SIZE - len,
                    Orientation::Horizontal => GRID_SIZE - 1,
                };
                let max_col = match orientation {
                    Orientation::Horizontal => GRID_SIZE - len,
                    Orientation::Vertical => GRID_SIZE - 1,
                };

                for row in 0..=max_row {
                    for col in 0..=max_col {
                        let placement = ShipPlacement {
                            ship_type,
                            origin: Coord { row, col },
                            orientation,
                        };
                        let cells = match placement.occupied_cells() {
                            Ok(c) => c,
                            Err(_) => continue,
                        };

                        let mut blocked = false;
                        let mut active_hit_overlap = 0usize;

                        for &cell in &cells {
                            if sunk_cells.contains(&cell) {
                                blocked = true;
                                break;
                            }
                            if let Some(outcome) = target_board.incoming_shots.get(&cell) {
                                match outcome {
                                    ConfirmedCellOutcome::Miss => {
                                        blocked = true;
                                        break;
                                    }
                                    ConfirmedCellOutcome::Hit { .. } => {
                                        active_hit_overlap += 1;
                                        has_active_hits = true;
                                    }
                                }
                            }
                        }

                        if !blocked {
                            let weight = if active_hit_overlap > 0 {
                                1.0 + (active_hit_overlap as f64) * 18.0
                            } else {
                                1.0
                            };
                            for cell in cells {
                                if !target_board.has_been_targeted(cell) {
                                    scores[cell.row as usize][cell.col as usize] += weight;
                                }
                            }
                        }
                    }
                }
            }
        }

        let mut ranked: Vec<(Coord, f64)> = available
            .into_iter()
            .map(|c| {
                let jitter: f64 = rng.random_range(0.0..0.35);
                (c, scores[c.row as usize][c.col as usize] + jitter)
            })
            .collect();

        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

        if ranked.len() <= required {
            return ranked.into_iter().map(|(c, _)| c).collect();
        }

        let first = ranked[0].0;
        if required == 1 {
            return vec![first];
        }

        // During open-ocean hunting, gently spread the 2-shot volley across distinct cells when near-optimal
        if !has_active_hits && ranked.len() > 2 {
            let second_threshold = ranked[1].1 * 0.85;
            if let Some(&(spread_coord, _)) = ranked[1..].iter().find(|&&(cand, score)| {
                let manhattan =
                    (cand.row as i16 - first.row as i16).abs() + (cand.col as i16 - first.col as i16).abs();
                manhattan >= 2 && score >= second_threshold
            }) {
                return vec![first, spread_coord];
            }
        }

        vec![first, ranked[1].0]
    }
}
