//! # `game-core` — Battleship: Victory at Sea (`1.0.0-beta`)
//!
//! Pure Rust, transport-agnostic core rules engine shared across:
//! - `crates/pc-client` (Bevy 3D 16:9 widescreen desktop client)
//! - `crates/relay-server` (Tokio/Axum WAN room code relay)
//! - `crates/uniffi-bridge` -> `android-client` (Kotlin + Compose + Filament 9:16 mobile client)

pub mod ai;
pub mod board;
pub mod protocol;
pub mod state;
pub mod types;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use ai::AiEngine;
pub use board::{Board, ConfirmedCellOutcome, PlacedShip};
pub use protocol::{
    decode_bincode_payload, decode_json, encode_bincode_frame, encode_json, ClientMessage,
    ClientPlatform, CodecError, LanDiscoveryBeacon, ProtocolErrorCode, ServerMessage,
    BLUETOOTH_SERVICE_UUID, LAN_DEFAULT_TCP_PORT, LAN_DISCOVERY_UDP_PORT, PROTOCOL_VERSION,
};
pub use state::MatchState;
pub use types::{
    AiDifficulty, Coord, GameError, GameMode, GamePhase, Orientation, PegState, PendingPegAction,
    PlayerColor, PlayerId, ShipPlacement, ShipType, ShotResult, TurnResolution, GRID_SIZE,
    SHOTS_PER_TURN, TOTAL_FLEET_SHIPS,
};

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn sample_valid_fleet() -> Vec<ShipPlacement> {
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
    fn classic_console_colors_are_blue_and_red() {
        let m = MatchState::new_classic();
        assert_eq!(VERSION, "1.0.0-beta");
        assert_eq!(m.player_color(PlayerId::PlayerOne), PlayerColor::Blue);
        assert_eq!(m.player_color(PlayerId::PlayerTwo), PlayerColor::Red);
        assert_eq!(m.phase, GamePhase::FleetPlacement);
    }

    #[test]
    fn rejects_overlapping_out_of_bounds_and_incomplete_fleets() {
        let mut board = Board::new(PlayerId::PlayerOne, PlayerColor::Blue);

        // Incomplete fleet
        let err = board
            .validate_and_set_fleet(vec![ShipPlacement {
                ship_type: ShipType::Destroyer,
                origin: Coord::new(0, 0).unwrap(),
                orientation: Orientation::Horizontal,
            }])
            .unwrap_err();
        assert_eq!(err, GameError::IncompleteFleet { count: 1 });

        // Out-of-bounds carrier starting at col 7 horizontally (needs cols 7..=11)
        let mut oob = sample_valid_fleet();
        oob[0].origin = Coord::new(0, 7).unwrap();
        assert!(matches!(
            board.validate_and_set_fleet(oob),
            Err(GameError::OutOfBounds { .. })
        ));

        // Overlapping ships at (0, 0)
        let mut overlap = sample_valid_fleet();
        overlap[1].origin = Coord::new(0, 0).unwrap();
        overlap[1].orientation = Orientation::Vertical;
        assert_eq!(
            board.validate_and_set_fleet(overlap),
            Err(GameError::ShipOverlap {
                coord: Coord::new(0, 0).unwrap()
            })
        );
    }

    #[test]
    fn two_shot_pending_peg_place_undo_and_delayed_turn_resolution() {
        let mut m = MatchState::new_classic();
        assert!(!m.submit_fleet(PlayerId::PlayerOne, sample_valid_fleet()).unwrap());
        assert!(m.submit_fleet(PlayerId::PlayerTwo, sample_valid_fleet()).unwrap());
        assert_eq!(m.phase, GamePhase::InProgress);

        let hit_target = Coord::new(0, 0).unwrap(); // Carrier cell on P2 board
        let miss_target = Coord::new(9, 9).unwrap(); // Empty ocean on P2 board
        let alt_target = Coord::new(8, 0).unwrap(); // Destroyer cell on P2 board

        // 1. Place first ghosty-grey peg (no hit/miss revealed!)
        let a1 = m.toggle_pending_peg(PlayerId::PlayerOne, hit_target).unwrap();
        assert_eq!(
            a1,
            PendingPegAction::Placed {
                coord: hit_target,
                pending_count: 1,
                required_count: 2
            }
        );
        assert!(!m.can_confirm_turn(PlayerId::PlayerOne));
        assert!(m.player_two_board.incoming_shots.is_empty());
        assert_eq!(
            m.tracking_grid_for(PlayerId::PlayerOne)[0][0],
            PegState::PendingGhostGrey
        );

        // Confirming with only 1/2 pegs must fail
        assert_eq!(
            m.confirm_turn(PlayerId::PlayerOne),
            Err(GameError::InsufficientPendingPegs {
                placed: 1,
                required: 2
            })
        );

        // 2. Place second ghosty-grey peg
        m.toggle_pending_peg(PlayerId::PlayerOne, miss_target).unwrap();
        assert!(m.can_confirm_turn(PlayerId::PlayerOne));

        // Attempting a 3rd pending peg before undoing must fail
        assert_eq!(
            m.toggle_pending_peg(PlayerId::PlayerOne, alt_target),
            Err(GameError::MaxPendingPegsReached { max: 2 })
        );

        // 3. Undo the second ghosty-grey peg by toggling same coord again
        let undo = m.toggle_pending_peg(PlayerId::PlayerOne, miss_target).unwrap();
        assert_eq!(
            undo,
            PendingPegAction::Removed {
                coord: miss_target,
                pending_count: 1,
                required_count: 2
            }
        );
        assert_eq!(
            m.tracking_grid_for(PlayerId::PlayerOne)[9][9],
            PegState::Empty
        );
        assert!(!m.can_confirm_turn(PlayerId::PlayerOne));

        // Re-place on miss_target and still ZERO shots revealed before confirm_turn()
        m.toggle_pending_peg(PlayerId::PlayerOne, miss_target).unwrap();
        assert!(m.player_two_board.incoming_shots.is_empty());

        // 4. Confirm / End Turn -> NOW results are emitted atomically via TurnResolution!
        let res = m.confirm_turn(PlayerId::PlayerOne).unwrap();
        assert_eq!(res.shooter, PlayerId::PlayerOne);
        assert_eq!(res.turn_number, 1);
        assert_eq!(res.winner, None);
        assert_eq!(
            res.results,
            vec![
                ShotResult::Hit {
                    coord: hit_target,
                    ship_type: ShipType::Carrier,
                    is_sunk: false,
                },
                ShotResult::Miss { coord: miss_target },
            ]
        );

        // Tracking grid now shows solid Red (Hit) and solid White (Miss)
        let grid = m.tracking_grid_for(PlayerId::PlayerOne);
        assert_eq!(grid[0][0], PegState::ConfirmedHitRed);
        assert_eq!(grid[9][9], PegState::ConfirmedMissWhite);

        // Active turn passed to PlayerTwo
        assert_eq!(m.active_turn, PlayerId::PlayerTwo);
    }

    #[test]
    fn sinking_last_ship_declares_winner_and_finishes_match() {
        let mut m = MatchState::new_classic();
        m.submit_fleet(PlayerId::PlayerOne, sample_valid_fleet()).unwrap();
        m.submit_fleet(PlayerId::PlayerTwo, sample_valid_fleet()).unwrap();

        // All 17 ship coordinates on PlayerTwo's board
        let p2_ship_cells: Vec<Coord> = m
            .player_two_board
            .ships
            .iter()
            .flat_map(|s| s.cells.iter().copied())
            .collect();
        assert_eq!(p2_ship_cells.len(), 17);

        let mut p1_cursor = 0usize;
        let mut p2_row = 0u8;
        let mut p2_col = 5u8;

        while m.phase == GamePhase::InProgress {
            if m.active_turn == PlayerId::PlayerOne {
                let c1 = p2_ship_cells[p1_cursor];
                p1_cursor += 1;
                let c2 = if p1_cursor < p2_ship_cells.len() {
                    let c = p2_ship_cells[p1_cursor];
                    p1_cursor += 1;
                    c
                } else {
                    Coord::new(9, 9).unwrap()
                };
                m.toggle_pending_peg(PlayerId::PlayerOne, c1).unwrap();
                m.toggle_pending_peg(PlayerId::PlayerOne, c2).unwrap();
                let res = m.confirm_turn(PlayerId::PlayerOne).unwrap();
                if p1_cursor >= p2_ship_cells.len() {
                    assert_eq!(res.winner, Some(PlayerId::PlayerOne));
                    assert!(res.results.iter().any(|r| matches!(
                        r,
                        ShotResult::Hit { is_sunk: true, .. }
                    )));
                }
            } else {
                // PlayerTwo fires harmlessly at empty right half of P1 board
                let a = Coord::new(p2_row, p2_col).unwrap();
                let b = Coord::new(p2_row, p2_col + 1).unwrap();
                p2_row = (p2_row + 1) % GRID_SIZE;
                if p2_row == 0 {
                    p2_col += 2;
                }
                m.commit_volley(PlayerId::PlayerTwo, vec![a, b]).unwrap();
            }
        }

        assert_eq!(m.phase, GamePhase::Finished);
        assert_eq!(m.winner, Some(PlayerId::PlayerOne));
    }

    #[test]
    fn all_three_ai_tiers_play_legal_two_shot_matches_to_completion() {
        for (seed, diff) in [
            (101_u64, AiDifficulty::Easy),
            (202_u64, AiDifficulty::Medium),
            (303_u64, AiDifficulty::Hard),
        ] {
            let mut rng = StdRng::seed_from_u64(seed);
            let mut m = MatchState::new_classic();
            let f1 = Board::generate_random_fleet(&mut rng);
            let f2 = Board::generate_random_fleet(&mut rng);
            m.submit_fleet(PlayerId::PlayerOne, f1).unwrap();
            m.submit_fleet(PlayerId::PlayerTwo, f2).unwrap();

            let mut safety_turns = 0;
            while m.phase == GamePhase::InProgress {
                let shooter = m.active_turn;
                let target_board = m.board(shooter.opponent());
                let volley = AiEngine::select_volley(target_board, diff, &mut rng);
                let expected_len = m.required_shots_for(shooter);
                assert_eq!(volley.len(), expected_len);
                m.commit_volley(shooter, volley).unwrap();
                safety_turns += 1;
                assert!(safety_turns <= 105, "AI match should always finish within 100 shots");
            }

            assert!(m.winner.is_some());
        }
    }

    #[test]
    fn protocol_json_and_bincode_roundtrip() {
        let client_msg = ClientMessage::CommitTurnVolley {
            targets: vec![Coord::new(1, 3).unwrap(), Coord::new(5, 7).unwrap()],
        };
        let json = encode_json(&client_msg).unwrap();
        let decoded_json: ClientMessage = decode_json(&json).unwrap();
        assert_eq!(client_msg, decoded_json);

        let server_msg = ServerMessage::TurnResolved {
            resolution: TurnResolution {
                shooter: PlayerId::PlayerOne,
                turn_number: 4,
                results: vec![
                    ShotResult::Hit {
                        coord: Coord::new(1, 3).unwrap(),
                        ship_type: ShipType::Battleship,
                        is_sunk: true,
                    },
                    ShotResult::Miss {
                        coord: Coord::new(5, 7).unwrap(),
                    },
                ],
                winner: None,
            },
            next_turn: Some(PlayerId::PlayerTwo),
        };
        let frame = encode_bincode_frame(&server_msg).unwrap();
        let payload_len = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
        assert_eq!(payload_len, frame.len() - 4);
        let decoded_bin: ServerMessage = decode_bincode_payload(&frame[4..]).unwrap();
        assert_eq!(server_msg, decoded_bin);
    }
}
