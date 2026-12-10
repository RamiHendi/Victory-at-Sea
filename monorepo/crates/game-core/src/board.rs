use crate::types::{
    Coord, GameError, Orientation, PlayerColor, PlayerId, ShipPlacement, ShipType, ShotResult,
    GRID_SIZE, TOTAL_FLEET_SHIPS,
};
use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Tracks an individual ship placed on a player's lower 10x10 ocean grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedShip {
    pub placement: ShipPlacement,
    pub cells: Vec<Coord>,
    pub hit_cells: HashSet<Coord>,
}

impl PlacedShip {
    pub fn ship_type(&self) -> ShipType {
        self.placement.ship_type
    }

    pub fn length(&self) -> usize {
        self.cells.len()
    }

    pub fn is_sunk(&self) -> bool {
        self.hit_cells.len() >= self.cells.len()
    }

    pub fn occupies(&self, coord: Coord) -> bool {
        self.cells.contains(&coord)
    }
}

/// Authoritative record of confirmed incoming shots on a player's lower ocean grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfirmedCellOutcome {
    Miss,
    Hit { ship_type: ShipType },
}

/// Complete 10x10 ocean grid belonging to a single player console (Blue or Red).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub owner: PlayerId,
    pub color: PlayerColor,
    pub ships: Vec<PlacedShip>,
    pub incoming_shots: HashMap<Coord, ConfirmedCellOutcome>,
    pub fleet_ready: bool,
}

impl Board {
    pub fn new(owner: PlayerId, color: PlayerColor) -> Self {
        Self {
            owner,
            color,
            ships: Vec::new(),
            incoming_shots: HashMap::new(),
            fleet_ready: false,
        }
    }

    /// Validates and commits a complete 5-ship fleet (Carrier 5, Battleship 4, Cruiser 3, Submarine 3, Destroyer 2).
    pub fn validate_and_set_fleet(
        &mut self,
        placements: Vec<ShipPlacement>,
    ) -> Result<(), GameError> {
        if placements.len() != TOTAL_FLEET_SHIPS {
            return Err(GameError::IncompleteFleet {
                count: placements.len(),
            });
        }

        let mut seen_types = HashSet::with_capacity(TOTAL_FLEET_SHIPS);
        let mut occupied = HashSet::with_capacity(17);
        let mut validated_ships = Vec::with_capacity(TOTAL_FLEET_SHIPS);

        for placement in placements {
            if !seen_types.insert(placement.ship_type) {
                return Err(GameError::DuplicateShip {
                    ship_type: placement.ship_type,
                });
            }

            let cells = placement.occupied_cells()?;
            for &coord in &cells {
                if !occupied.insert(coord) {
                    return Err(GameError::ShipOverlap { coord });
                }
            }

            validated_ships.push(PlacedShip {
                placement,
                cells,
                hit_cells: HashSet::new(),
            });
        }

        if seen_types.len() != TOTAL_FLEET_SHIPS {
            return Err(GameError::IncompleteFleet {
                count: seen_types.len(),
            });
        }

        self.ships = validated_ships;
        self.incoming_shots.clear();
        self.fleet_ready = true;
        Ok(())
    }

    /// Generates a valid, non-overlapping random 5-ship fleet using any provided RNG.
    pub fn generate_random_fleet<R: Rng + ?Sized>(rng: &mut R) -> Vec<ShipPlacement> {
        loop {
            let mut occupied = HashSet::with_capacity(17);
            let mut placements = Vec::with_capacity(TOTAL_FLEET_SHIPS);
            let mut ok = true;

            for ship_type in ShipType::ALL {
                let len = ship_type.length();
                let mut placed = false;

                for _ in 0..250 {
                    let orientation = if rng.random_bool(0.5) {
                        Orientation::Horizontal
                    } else {
                        Orientation::Vertical
                    };
                    let max_row = match orientation {
                        Orientation::Vertical => GRID_SIZE - len,
                        Orientation::Horizontal => GRID_SIZE - 1,
                    };
                    let max_col = match orientation {
                        Orientation::Horizontal => GRID_SIZE - len,
                        Orientation::Vertical => GRID_SIZE - 1,
                    };

                    let origin = Coord {
                        row: rng.random_range(0..=max_row),
                        col: rng.random_range(0..=max_col),
                    };
                    let candidate = ShipPlacement {
                        ship_type,
                        origin,
                        orientation,
                    };

                    if let Ok(cells) = candidate.occupied_cells() {
                        if cells.iter().all(|c| !occupied.contains(c)) {
                            for c in cells {
                                occupied.insert(c);
                            }
                            placements.push(candidate);
                            placed = true;
                            break;
                        }
                    }
                }

                if !placed {
                    ok = false;
                    break;
                }
            }

            if ok && placements.len() == TOTAL_FLEET_SHIPS {
                return placements;
            }
        }
    }

    pub fn has_been_targeted(&self, coord: Coord) -> bool {
        self.incoming_shots.contains_key(&coord)
    }

    pub fn unshot_cell_count(&self) -> usize {
        let total = (GRID_SIZE as usize) * (GRID_SIZE as usize);
        total.saturating_sub(self.incoming_shots.len())
    }

    pub fn all_ships_sunk(&self) -> bool {
        self.fleet_ready && !self.ships.is_empty() && self.ships.iter().all(PlacedShip::is_sunk)
    }

    pub fn remaining_ship_types(&self) -> Vec<ShipType> {
        self.ships
            .iter()
            .filter(|s| !s.is_sunk())
            .map(PlacedShip::ship_type)
            .collect()
    }

    pub fn sunk_cells(&self) -> HashSet<Coord> {
        let mut cells = HashSet::new();
        for ship in &self.ships {
            if ship.is_sunk() {
                for &c in &ship.cells {
                    cells.insert(c);
                }
            }
        }
        cells
    }

    /// Resolves a single confirmed shot against this board.
    /// Must ONLY be invoked during `confirm_turn()`, never during pending peg placement.
    pub(crate) fn apply_confirmed_shot(&mut self, coord: Coord) -> Result<ShotResult, GameError> {
        if !coord.is_valid() {
            return Err(GameError::OutOfBounds {
                row: coord.row,
                col: coord.col,
            });
        }
        if self.incoming_shots.contains_key(&coord) {
            return Err(GameError::AlreadyTargeted { coord });
        }

        if let Some(ship) = self.ships.iter_mut().find(|s| s.occupies(coord)) {
            ship.hit_cells.insert(coord);
            let ship_type = ship.ship_type();
            let is_sunk = ship.is_sunk();
            self.incoming_shots
                .insert(coord, ConfirmedCellOutcome::Hit { ship_type });
            Ok(ShotResult::Hit {
                coord,
                ship_type,
                is_sunk,
            })
        } else {
            self.incoming_shots
                .insert(coord, ConfirmedCellOutcome::Miss);
            Ok(ShotResult::Miss { coord })
        }
    }
}
