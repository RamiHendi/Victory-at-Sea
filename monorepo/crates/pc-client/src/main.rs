#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod asset_loader;
mod audio;
mod camera;
mod console_3d;
mod hud;
mod net;
mod particles;

use asset_loader::{AssetOverridePlugin, ModelOverrideRegistry};
use audio::{NavalAudioBank, NavalAudioPlugin, NavalSfxKind, PlayNavalSfxEvent};
use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use bevy::winit::WINIT_WINDOWS;
use camera::{CameraPreset, MainTabletopCamera, TabletopCameraPlugin, TabletopCameraRig};
use console_3d::{
    animate_live_ship_rotations, init_tabletop_palette, lower_cell_world_pos,
    pick_lower_grid_coord, pick_radar_grid_coord, radar_cell_world_pose, ship_world_center_and_yaw,
    spawn_peg_mesh, spawn_sculpted_warship, spawn_single_console, ConsoleRoot, DynamicPegVisual,
    HoverCursorVisual, PlacedShipVisual, SetupGhostVisual, TabletopPalette,
};
use game_core::{
    AiDifficulty, AiEngine, Board, ClientMessage, ConfirmedCellOutcome, Coord, GameMode, GamePhase,
    MatchState, Orientation, PegState, PlayerColor, PlayerId, ServerMessage, ShipPlacement,
    ShipType, ShotResult, TurnResolution, GRID_SIZE, LAN_DEFAULT_TCP_PORT, TOTAL_FLEET_SHIPS,
};
use hud::{HudActionEvent, HudViewModel, ShipHitBannerState, TabletopHudPlugin};
use net::{NetEvent, NetworkBridge};
use particles::{ImpactParticlesPlugin, SpawnImpactBurstEvent};
use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

/// Authoritative local match controller resource driving Single Player AI and Multiplayer sync.
#[derive(Resource)]
struct GameSession {
    match_state: MatchState,
    local_player: PlayerId,
    local_color: PlayerColor,
    game_mode: GameMode,
    ai_difficulty: AiDifficulty,
    is_multiplayer: bool,

    // Fleet setup state: player's ocean deck starts completely empty; AI fleet is pre-placed
    staged_ships: Vec<ShipPlacement>,
    selected_ship: ShipType,
    active_orientation: Orientation,
    hovered_lower_coord: Option<Coord>,
    hovered_radar_coord: Option<Coord>,

    // Paced turn-resolution timers (preventing instant jarring transitions between player & AI)
    post_player_resolve_timer: Option<f32>,
    ai_think_timer: Option<f32>,
    post_ai_resolve_timer: Option<f32>,
    scene_dirty: bool,
    console_dirty: bool,
}

impl Default for GameSession {
    fn default() -> Self {
        let mut session = Self {
            match_state: MatchState::with_colors_and_mode(
                PlayerColor::Blue,
                PlayerColor::Red,
                GameMode::QuickBattle,
            ),
            local_player: PlayerId::PlayerOne,
            local_color: PlayerColor::Blue,
            game_mode: GameMode::QuickBattle,
            ai_difficulty: AiDifficulty::Medium,
            is_multiplayer: false,
            staged_ships: Vec::new(),
            selected_ship: ShipType::Carrier,
            active_orientation: Orientation::Horizontal,
            hovered_lower_coord: None,
            hovered_radar_coord: None,
            post_player_resolve_timer: None,
            ai_think_timer: None,
            post_ai_resolve_timer: None,
            scene_dirty: true,
            console_dirty: true,
        };
        session.preplace_ai_fleet();
        session
    }
}

impl GameSession {
    /// Pre-places the AI opponent's 5-ship fleet automatically while leaving the player's board empty.
    fn preplace_ai_fleet(&mut self) {
        let mut rng = rand::rng();
        let ai_fleet = Board::generate_random_fleet(&mut rng);
        let _ = self
            .match_state
            .submit_fleet(self.local_player.opponent(), ai_fleet);
    }

    fn reset_single_player(&mut self, color: PlayerColor) {
        self.local_player = PlayerId::PlayerOne;
        self.local_color = color;
        self.is_multiplayer = false;
        self.match_state =
            MatchState::with_colors_and_mode(color, color.opposite(), self.game_mode);
        self.staged_ships.clear();
        self.selected_ship = ShipType::Carrier;
        self.active_orientation = Orientation::Horizontal;
        self.post_player_resolve_timer = None;
        self.ai_think_timer = None;
        self.post_ai_resolve_timer = None;
        self.preplace_ai_fleet();
        self.scene_dirty = true;
        self.console_dirty = true;
    }

    fn is_placement_valid(&self, candidate: &ShipPlacement) -> bool {
        let Ok(cells) = candidate.occupied_cells() else {
            return false;
        };
        let mut occupied = HashSet::new();
        for existing in &self.staged_ships {
            if existing.ship_type == candidate.ship_type {
                continue;
            }
            if let Ok(c_list) = existing.occupied_cells() {
                for c in c_list {
                    occupied.insert(c);
                }
            }
        }
        cells.iter().all(|c| !occupied.contains(c))
    }

    fn upsert_ship(&mut self, placement: ShipPlacement) -> bool {
        if !self.is_placement_valid(&placement) {
            return false;
        }
        if let Some(slot) = self
            .staged_ships
            .iter_mut()
            .find(|s| s.ship_type == placement.ship_type)
        {
            *slot = placement;
        } else {
            self.staged_ships.push(placement);
        }
        self.scene_dirty = true;
        true
    }

    /// Rotates the active ship live (if already placed on board, attempts in-place 90-deg rotation
    /// with edge-clamping fallback so the player sees live rotation feedback right on the deck).
    fn rotate_active_ship_live(&mut self) {
        let next_orient = match self.active_orientation {
            Orientation::Horizontal => Orientation::Vertical,
            Orientation::Vertical => Orientation::Horizontal,
        };
        self.active_orientation = next_orient;

        if let Some(existing) = self
            .staged_ships
            .iter()
            .find(|s| s.ship_type == self.selected_ship)
            .copied()
        {
            let len = existing.ship_type.length();
            let clamped_origin = match next_orient {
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
                ship_type: existing.ship_type,
                origin: clamped_origin,
                orientation: next_orient,
            };
            let _ = self.upsert_ship(rotated);
        }
        self.scene_dirty = true;
    }

    fn is_resolving(&self) -> bool {
        self.post_player_resolve_timer.is_some()
            || self.ai_think_timer.is_some()
            || self.post_ai_resolve_timer.is_some()
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: format!(
                    "Battleship: Victory at Sea (v{})",
                    game_core::VERSION
                ),
                resolution: WindowResolution::new(1280, 720),
                present_mode: PresentMode::AutoVsync,
                resizable: true,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            AssetOverridePlugin,
            TabletopCameraPlugin,
            NavalAudioPlugin,
            ImpactParticlesPlugin,
            TabletopHudPlugin,
        ))
        .init_resource::<GameSession>()
        .init_resource::<NetworkBridge>()
        .add_systems(Startup, (set_window_icon, init_tabletop_palette))
        .add_systems(
            Update,
            (
                poll_network_events,
                handle_hud_and_keyboard_actions,
                handle_pointer_picking_and_clicks,
                step_ai_and_resolution_timers,
                sync_situation_camera,
                rebuild_console_and_board_visuals,
                animate_live_ship_rotations,
                sync_hud_view_model,
            )
                .chain(),
        )
        .run();
}

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn set_window_icon(_main_thread: NonSendMarker) {
    let Ok(icon) = winit::window::Icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64) else {
        return;
    };
    WINIT_WINDOWS.with_borrow(|winit_windows| {
        for window in winit_windows.windows.values() {
            window.set_window_icon(Some(icon.clone()));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_hud_and_keyboard_actions(
    keys: Res<ButtonInput<KeyCode>>,
    mut hud_events: MessageReader<HudActionEvent>,
    mut session: ResMut<GameSession>,
    mut rig: ResMut<TabletopCameraRig>,
    mut audio: ResMut<NavalAudioBank>,
    mut net: ResMut<NetworkBridge>,
    mut sfx_writer: MessageWriter<PlayNavalSfxEvent>,
    mut burst_writer: MessageWriter<SpawnImpactBurstEvent>,
    mut banner: ResMut<ShipHitBannerState>,
) {
    let mut actions: Vec<HudActionEvent> = hud_events.read().copied().collect();

    if keys.just_pressed(KeyCode::KeyR) && session.match_state.phase == GamePhase::FleetPlacement {
        actions.push(HudActionEvent::ToggleOrientation);
    }
    if (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space))
        && session.match_state.phase == GamePhase::InProgress
        && session.match_state.can_confirm_turn(session.local_player)
        && !session.is_resolving()
    {
        actions.push(HudActionEvent::ConfirmEndTurn);
    }

    for action in actions {
        match action {
            HudActionEvent::SelectShip(ship) => {
                // Selecting the next ship piece from the control panel confirms the previous ship
                session.selected_ship = ship;
                if let Some(existing) = session.staged_ships.iter().find(|s| s.ship_type == ship) {
                    session.active_orientation = existing.orientation;
                }
                session.scene_dirty = true;
            }
            HudActionEvent::ToggleOrientation => {
                session.rotate_active_ship_live();
            }
            HudActionEvent::DeleteSelectedShip => {
                let target = session.selected_ship;
                session.staged_ships.retain(|s| s.ship_type != target);
                session.scene_dirty = true;
            }
            HudActionEvent::AutoPlaceFleet => {
                let mut rng = rand::rng();
                session.staged_ships = Board::generate_random_fleet(&mut rng);
                session.scene_dirty = true;
            }
            HudActionEvent::StartBattle => {
                if session.staged_ships.len() == TOTAL_FLEET_SHIPS {
                    let placements = session.staged_ships.clone();
                    let local_player = session.local_player;
                    if session.is_multiplayer {
                        let _ = net.send(ClientMessage::SubmitFleet { placements });
                    } else if session
                        .match_state
                        .submit_fleet(local_player, placements)
                        .is_ok()
                    {
                        session.scene_dirty = true;
                    }
                }
            }
            HudActionEvent::ConfirmEndTurn => {
                let local_player = session.local_player;
                if session.is_resolving() || !session.match_state.can_confirm_turn(local_player) {
                    continue;
                }
                if session.is_multiplayer {
                    let targets = session.match_state.pending_pegs.clone();
                    let _ = net.send(ClientMessage::CommitTurnVolley { targets });
                } else if let Ok(resolution) = session.match_state.confirm_turn(local_player) {
                    trigger_resolution_feedback(
                        &resolution,
                        local_player,
                        &mut sfx_writer,
                        &mut burst_writer,
                        &mut banner,
                    );
                    if resolution.winner.is_none() {
                        session.post_player_resolve_timer = Some(1.35);
                    }
                    session.scene_dirty = true;
                }
            }
            HudActionEvent::CycleConsoleColor => {
                let next_color = session.local_color.opposite();
                session.reset_single_player(next_color);
            }
            HudActionEvent::CycleGameMode => {
                session.game_mode = match session.game_mode {
                    GameMode::LongBattle => GameMode::QuickBattle,
                    GameMode::QuickBattle => GameMode::LongBattle,
                };
                let color = session.local_color;
                session.reset_single_player(color);
            }
            HudActionEvent::CycleAiDifficulty => {
                session.ai_difficulty = match session.ai_difficulty {
                    AiDifficulty::Easy => AiDifficulty::Medium,
                    AiDifficulty::Medium => AiDifficulty::Hard,
                    AiDifficulty::Hard => AiDifficulty::Easy,
                };
            }
            HudActionEvent::CycleLighting => {
                rig.lighting = rig.lighting.next();
            }
            HudActionEvent::ToggleMute => {
                audio.muted = !audio.muted;
            }
            HudActionEvent::NewMatch => {
                net.disconnect();
                let color = session.local_color;
                session.reset_single_player(color);
            }
            HudActionEvent::HostLan => {
                net.host_lan("Admiral-PC".to_string(), session.local_color, LAN_DEFAULT_TCP_PORT);
            }
            HudActionEvent::ScanLan => {
                net.scan_lan_hosts();
            }
            HudActionEvent::CreateWanRoom => {
                net.connect_wan(
                    "ws://127.0.0.1:7878/ws".to_string(),
                    "Admiral-PC".to_string(),
                    None,
                    session.local_color,
                );
            }
            HudActionEvent::ScanBluetooth => {
                net.scan_bluetooth_peers();
            }
        }
    }
}

fn handle_pointer_picking_and_clicks(
    windows: Query<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<MainTabletopCamera>>,
    mut session: ResMut<GameSession>,
    mut sfx_writer: MessageWriter<PlayNavalSfxEvent>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let Ok((camera, cam_tf)) = camera_q.single() else {
        return;
    };
    let Ok(ray) = camera.viewport_to_world(cam_tf, cursor_pos) else {
        return;
    };

    match session.match_state.phase {
        GamePhase::FleetPlacement => {
            let hovered = pick_lower_grid_coord(ray);
            if hovered != session.hovered_lower_coord {
                session.hovered_lower_coord = hovered;
                session.scene_dirty = true;
            }
            session.hovered_radar_coord = None;

            // Right-click rotates active ship live during setup
            if mouse.just_pressed(MouseButton::Right) {
                session.rotate_active_ship_live();
                return;
            }

            // Left-click places or repositions the active ship while keeping it selected
            if mouse.just_pressed(MouseButton::Left) {
                if let Some(coord) = hovered {
                    let placement = ShipPlacement {
                        ship_type: session.selected_ship,
                        origin: coord,
                        orientation: session.active_orientation,
                    };
                    if session.upsert_ship(placement) {
                        sfx_writer.write(PlayNavalSfxEvent {
                            kind: NavalSfxKind::PegClick,
                            delay_secs: 0.0,
                        });
                    }
                }
            }
        }
        GamePhase::InProgress => {
            session.hovered_lower_coord = None;
            if session.match_state.active_turn != session.local_player || session.is_resolving() {
                session.hovered_radar_coord = None;
                return;
            }

            let hovered = pick_radar_grid_coord(ray);
            if hovered != session.hovered_radar_coord {
                session.hovered_radar_coord = hovered;
                session.scene_dirty = true;
            }

            // Click upright radar cell to place or undo a translucent ghosty-grey peg
            if mouse.just_pressed(MouseButton::Left) {
                if let Some(coord) = hovered {
                    let local_player = session.local_player;
                    if session
                        .match_state
                        .toggle_pending_peg(local_player, coord)
                        .is_ok()
                    {
                        sfx_writer.write(PlayNavalSfxEvent {
                            kind: NavalSfxKind::PegClick,
                            delay_secs: 0.0,
                        });
                        session.scene_dirty = true;
                    }
                }
            }
        }
        GamePhase::Finished => {
            session.hovered_lower_coord = None;
            session.hovered_radar_coord = None;
        }
    }
}

fn step_ai_and_resolution_timers(
    time: Res<Time>,
    mut session: ResMut<GameSession>,
    mut sfx_writer: MessageWriter<PlayNavalSfxEvent>,
    mut burst_writer: MessageWriter<SpawnImpactBurstEvent>,
    mut banner: ResMut<ShipHitBannerState>,
) {
    let dt = time.delta_secs();

    if let Some(timer) = session.post_player_resolve_timer.as_mut() {
        *timer -= dt;
        if *timer <= 0.0 {
            session.post_player_resolve_timer = None;
            if !session.is_multiplayer && session.match_state.phase == GamePhase::InProgress {
                session.ai_think_timer = Some(0.95);
            }
        }
        return;
    }

    if let Some(timer) = session.ai_think_timer.as_mut() {
        *timer -= dt;
        if *timer <= 0.0 {
            session.ai_think_timer = None;
            let ai_player = session.local_player.opponent();
            let mut rng = rand::rng();
            let volley = AiEngine::select_volley_for_mode(
                session.match_state.board(session.local_player),
                session.ai_difficulty,
                session.match_state.game_mode,
                &mut rng,
            );
            if let Ok(resolution) = session.match_state.commit_volley(ai_player, volley) {
                trigger_resolution_feedback(
                    &resolution,
                    session.local_player,
                    &mut sfx_writer,
                    &mut burst_writer,
                    &mut banner,
                );
                if resolution.winner.is_none() {
                    session.post_ai_resolve_timer = Some(1.35);
                }
                session.scene_dirty = true;
            }
        }
        return;
    }

    if let Some(timer) = session.post_ai_resolve_timer.as_mut() {
        *timer -= dt;
        if *timer <= 0.0 {
            session.post_ai_resolve_timer = None;
        }
    }
}

fn poll_network_events(
    mut net: ResMut<NetworkBridge>,
    mut session: ResMut<GameSession>,
    mut sfx_writer: MessageWriter<PlayNavalSfxEvent>,
    mut burst_writer: MessageWriter<SpawnImpactBurstEvent>,
    mut banner: ResMut<ShipHitBannerState>,
) {
    for ev in net.drain_events() {
        if let NetEvent::ServerMsg(msg) = ev {
            match msg {
                ServerMessage::MatchReady {
                    your_id,
                    your_color,
                    ..
                } => {
                    session.is_multiplayer = true;
                    session.local_player = your_id;
                    session.local_color = your_color;
                    session.match_state = MatchState::with_colors(
                        if your_id == PlayerId::PlayerOne {
                            your_color
                        } else {
                            your_color.opposite()
                        },
                        your_color.opposite(),
                    );
                    session.staged_ships.clear();
                    session.console_dirty = true;
                    session.scene_dirty = true;
                }
                ServerMessage::BattleStarted { first_turn } => {
                    session.match_state.phase = GamePhase::InProgress;
                    session.match_state.active_turn = first_turn;
                    session.scene_dirty = true;
                }
                ServerMessage::TurnResolved {
                    resolution,
                    next_turn,
                } => {
                    let target_player = resolution.shooter.opponent();
                    for r in &resolution.results {
                        let board = session.match_state.board_mut(target_player);
                        match *r {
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
                    session.match_state.pending_pegs.clear();
                    if let Some(winner) = resolution.winner {
                        session.match_state.phase = GamePhase::Finished;
                        session.match_state.winner = Some(winner);
                    } else if let Some(next) = next_turn {
                        session.match_state.active_turn = next;
                    }
                    trigger_resolution_feedback(
                        &resolution,
                        session.local_player,
                        &mut sfx_writer,
                        &mut burst_writer,
                        &mut banner,
                    );
                    session.scene_dirty = true;
                }
                _ => {}
            }
        }
    }
}

/// Emits staggered view-oriented 3D impact bursts, naval explosion/bomb-splash SFX, and the 3-second hit banner.
fn trigger_resolution_feedback(
    resolution: &TurnResolution,
    local_player: PlayerId,
    sfx_writer: &mut MessageWriter<PlayNavalSfxEvent>,
    burst_writer: &mut MessageWriter<SpawnImpactBurstEvent>,
    banner: &mut ShipHitBannerState,
) {
    let shooter_is_local = resolution.shooter == local_player;
    let lower_deck_quat = Quat::from_rotation_x(-FRAC_PI_2);

    for (idx, result) in resolution.results.iter().enumerate() {
        let delay = (idx as f32) * 0.22;
        let (world_pos, surface_quat) = if shooter_is_local {
            // Local player struck the upright targeting radar -> burst outward toward camera
            radar_cell_world_pose(result.coord())
        } else {
            // Opponent struck the local player's lower ocean grid -> burst straight upward
            (lower_cell_world_pos(result.coord()), lower_deck_quat)
        };

        match *result {
            ShotResult::Hit { is_sunk, .. } => {
                burst_writer.write(SpawnImpactBurstEvent {
                    world_pos,
                    surface_quat,
                    is_hit: true,
                    is_sunk,
                    delay_secs: delay,
                });
                sfx_writer.write(PlayNavalSfxEvent {
                    kind: if is_sunk {
                        NavalSfxKind::ShipSunkExplosion
                    } else {
                        NavalSfxKind::NavalExplosion
                    },
                    delay_secs: delay,
                });
            }
            ShotResult::Miss { .. } => {
                burst_writer.write(SpawnImpactBurstEvent {
                    world_pos,
                    surface_quat,
                    is_hit: false,
                    is_sunk: false,
                    delay_secs: delay,
                });
                sfx_writer.write(PlayNavalSfxEvent {
                    kind: NavalSfxKind::BombWaterSplash,
                    delay_secs: delay,
                });
            }
        }
    }

    banner.show_from_results(shooter_is_local, &resolution.results);
}

/// Automatically drives the locked 16:9 camera preset from the active match situation.
fn sync_situation_camera(session: Res<GameSession>, mut rig: ResMut<TabletopCameraRig>) {
    let target = match session.match_state.phase {
        GamePhase::FleetPlacement => CameraPreset::Fleet,
        GamePhase::Finished => CameraPreset::Battle,
        GamePhase::InProgress => {
            if session.ai_think_timer.is_some()
                || session.post_ai_resolve_timer.is_some()
                || (session.match_state.active_turn != session.local_player
                    && session.post_player_resolve_timer.is_none())
            {
                CameraPreset::Fleet
            } else {
                CameraPreset::Target
            }
        }
    };
    if rig.preset != target {
        rig.preset = target;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn rebuild_console_and_board_visuals(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    palette: Res<TabletopPalette>,
    overrides: Res<ModelOverrideRegistry>,
    mut session: ResMut<GameSession>,
    console_q: Query<Entity, With<ConsoleRoot>>,
    mut ship_q: Query<(Entity, &mut PlacedShipVisual, &mut Transform)>,
    ghost_q: Query<Entity, With<SetupGhostVisual>>,
    peg_q: Query<Entity, With<DynamicPegVisual>>,
    cursor_q: Query<Entity, With<HoverCursorVisual>>,
) {
    if session.console_dirty {
        for e in &console_q {
            commands.entity(e).despawn();
        }
        spawn_single_console(
            &mut commands,
            &mut meshes,
            &mut materials,
            &palette,
            &overrides,
            session.local_color,
        );
        session.console_dirty = false;
        session.scene_dirty = true;
    }

    if !session.scene_dirty {
        return;
    }
    session.scene_dirty = false;

    // Clear ghosts, pegs, and hover ring before re-syncing
    for e in &ghost_q {
        commands.entity(e).despawn();
    }
    for e in &peg_q {
        commands.entity(e).despawn();
    }
    for e in &cursor_q {
        commands.entity(e).despawn();
    }

    // 1. Sync local player's warships on lower 10x10 ocean grid in-place for smooth live rotation
    let ships_to_render: Vec<ShipPlacement> = if session.match_state.phase == GamePhase::FleetPlacement
    {
        session.staged_ships.clone()
    } else {
        session
            .match_state
            .board(session.local_player)
            .ships
            .iter()
            .map(|s| s.placement)
            .collect()
    };

    let mut matched_types = HashSet::new();
    for (entity, mut visual, mut tf) in &mut ship_q {
        if let Some(placement) = ships_to_render
            .iter()
            .find(|p| p.ship_type == visual.ship_type)
        {
            let (center, target_yaw) = ship_world_center_and_yaw(placement);
            tf.translation = center + Vec3::new(0.0, 0.04, 0.0);
            visual.target_yaw = target_yaw;
            matched_types.insert(visual.ship_type);
        } else {
            commands.entity(entity).despawn();
        }
    }

    for placement in &ships_to_render {
        if !matched_types.contains(&placement.ship_type) {
            spawn_sculpted_warship(
                &mut commands,
                &mut meshes,
                &palette,
                &overrides,
                placement,
                None,
            );
        }
    }

    // 2. Setup hover preview ghost
    if session.match_state.phase == GamePhase::FleetPlacement {
        if let Some(hover_coord) = session.hovered_lower_coord {
            let preview = ShipPlacement {
                ship_type: session.selected_ship,
                origin: hover_coord,
                orientation: session.active_orientation,
            };
            let valid = session.is_placement_valid(&preview);
            let mat = if valid {
                palette.ghost_valid_mat.clone()
            } else {
                palette.ghost_invalid_mat.clone()
            };
            let (_, target_yaw) = ship_world_center_and_yaw(&preview);
            let ghost_entity = spawn_sculpted_warship(
                &mut commands,
                &mut meshes,
                &palette,
                &overrides,
                &preview,
                Some(mat),
            );
            commands
                .entity(ghost_entity)
                .insert(SetupGhostVisual { target_yaw });
        }
    }

    // 3. Upright 10x10 tracking radar pegs (PendingGhostGrey, ConfirmedHitRed, ConfirmedMissWhite)
    let tracking = session.match_state.tracking_grid_for(session.local_player);
    for (row_idx, row) in tracking.iter().enumerate() {
        for (col_idx, &peg_state) in row.iter().enumerate() {
            if peg_state != PegState::Empty {
                let coord = Coord {
                    row: row_idx as u8,
                    col: col_idx as u8,
                };
                let (pos, quat) = radar_cell_world_pose(coord);
                spawn_peg_mesh(&mut commands, &palette, pos, quat, peg_state, true);
            }
        }
    }

    // 4. Confirmed incoming opponent shots on lower 10x10 ocean deck
    let own_board = session.match_state.board(session.local_player);
    for (&coord, &outcome) in &own_board.incoming_shots {
        let state = match outcome {
            ConfirmedCellOutcome::Hit { .. } => PegState::ConfirmedHitRed,
            ConfirmedCellOutcome::Miss => PegState::ConfirmedMissWhite,
        };
        let pos = lower_cell_world_pos(coord);
        spawn_peg_mesh(&mut commands, &palette, pos, Quat::IDENTITY, state, false);
    }

    // 5. Crisp hover target ring on the upright radar during player's turn
    if let Some(radar_coord) = session.hovered_radar_coord {
        let (pos, quat) = radar_cell_world_pose(radar_coord);
        let normal = quat * Vec3::Z;
        commands.spawn((
            HoverCursorVisual,
            Mesh3d(palette.hover_ring_mesh.clone()),
            MeshMaterial3d(palette.hover_cursor_mat.clone()),
            Transform::from_translation(pos + normal * 0.04)
                .with_rotation(quat * Quat::from_rotation_x(FRAC_PI_2)),
        ));
    }
}

fn sync_hud_view_model(session: Res<GameSession>, mut vm: ResMut<HudViewModel>) {
    vm.phase = session.match_state.phase;
    vm.local_player = session.local_player;
    vm.local_color = session.local_color;
    vm.active_turn = session.match_state.active_turn;
    vm.turn_number = session.match_state.turn_number;
    vm.game_mode = session.match_state.game_mode;
    vm.ai_difficulty = session.ai_difficulty;
    vm.is_multiplayer = session.is_multiplayer;
    vm.pending_pegs = session.match_state.pending_pegs.len();
    vm.required_pegs = session.match_state.required_shots_for(session.local_player);
    vm.can_confirm_turn = session.match_state.can_confirm_turn(session.local_player);
    vm.selected_ship = session.selected_ship;
    vm.active_orientation = session.active_orientation;
    vm.staged_ships = session.staged_ships.clone();
    vm.winner = session.match_state.winner;
    vm.resolving_volley = session.is_resolving();

    vm.status_banner = match session.match_state.phase {
        GamePhase::FleetPlacement => {
            if session.staged_ships.len() == TOTAL_FLEET_SHIPS {
                "ALL 5 WARSHIPS DEPLOYED · PRESS START BATTLE".to_string()
            } else {
                format!(
                    "DEPLOYING {} · LEFT-CLICK GRID · RIGHT-CLICK OR [R] TO ROTATE LIVE",
                    session.selected_ship.display_name()
                )
            }
        }
        GamePhase::InProgress => {
            if session.match_state.active_turn == session.local_player && !session.is_resolving() {
                format!(
                    "YOUR TURN · PLACE {} GHOSTY-GREY {} THEN CONFIRM",
                    vm.required_pegs,
                    if vm.required_pegs == 1 { "PEG" } else { "PEGS" }
                )
            } else {
                "INCOMING ENEMY VOLLEY · WATCH YOUR FLEET DECK".to_string()
            }
        }
        GamePhase::Finished => {
            if session.match_state.winner == Some(session.local_player) {
                "VICTORY AT SEA! ENEMY FLEET DESTROYED".to_string()
            } else {
                "DEFEAT · YOUR FLEET HAS BEEN SUNK".to_string()
            }
        }
    };
}
