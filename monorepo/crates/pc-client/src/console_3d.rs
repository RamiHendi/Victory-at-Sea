use crate::asset_loader::ModelOverrideRegistry;
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;
use game_core::{Coord, Orientation, PegState, PlayerColor, ShipPlacement, ShipType, GRID_SIZE};
use std::f32::consts::FRAC_PI_2;

/// Physical tabletop constants (1 unit = ~1.25 inches on the classic folding console).
pub const CELL_SIZE: f32 = 0.62;
pub const GRID_SPAN: f32 = CELL_SIZE * (GRID_SIZE as f32);

/// Lower horizontal 10x10 ocean grid center in world space.
pub const LOWER_GRID_ORIGIN: Vec3 = Vec3::new(0.0, 0.24, 1.35);

/// Hinge axis where the upright targeting radar lid meets the lower ocean tray.
pub const RADAR_HINGE_ORIGIN: Vec3 = Vec3::new(0.0, 0.36, -2.55);

/// Slight backward tilt of the upright targeting lid (matching the classic folding hinge stop).
pub const RADAR_TILT_RADIANS: f32 = -0.14;

/// Local center of the 10x10 tracking grid relative to `RADAR_HINGE_ORIGIN`.
pub const RADAR_LOCAL_CENTER: Vec3 = Vec3::new(0.0, 3.65, 0.22);

/// Marker for the root entity of the active player's single tabletop console (Blue or Red).
#[derive(Component)]
pub struct ConsoleRoot {
    #[allow(dead_code)]
    pub color: PlayerColor,
}

/// Marker for a placed ship mesh on the lower 10x10 ocean deck, storing target yaw for live rotation.
#[derive(Component)]
pub struct PlacedShipVisual {
    pub ship_type: ShipType,
    pub target_yaw: f32,
}

/// Marker for the live translucent ship preview hovering on the lower ocean deck during setup.
#[derive(Component)]
pub struct SetupGhostVisual {
    pub target_yaw: f32,
}

/// Marker for confirmed or pending peg meshes on either grid.
#[derive(Component)]
pub struct DynamicPegVisual;

/// Marker for the subtle targeting cursor ring on the hovered grid cell.
#[derive(Component)]
pub struct HoverCursorVisual;

/// Shared materials and meshes cached at startup to avoid per-frame allocations.
#[derive(Resource)]
pub struct TabletopPalette {
    pub peg_mesh: Handle<Mesh>,
    pub peg_head_mesh: Handle<Mesh>,
    pub socket_mesh: Handle<Mesh>,
    pub hover_ring_mesh: Handle<Mesh>,

    pub ghost_grey_mat: Handle<StandardMaterial>,
    pub hit_red_mat: Handle<StandardMaterial>,
    pub miss_white_mat: Handle<StandardMaterial>,
    pub hull_grey_mat: Handle<StandardMaterial>,
    pub deck_dark_mat: Handle<StandardMaterial>,
    pub gunmetal_mat: Handle<StandardMaterial>,
    pub bronze_mat: Handle<StandardMaterial>,
    pub ghost_valid_mat: Handle<StandardMaterial>,
    pub ghost_invalid_mat: Handle<StandardMaterial>,
    pub hover_cursor_mat: Handle<StandardMaterial>,
    pub socket_mat: Handle<StandardMaterial>,
}

/// Computes the world position of cell `(row, col)` on the lower 10x10 ocean grid.
pub fn lower_cell_world_pos(coord: Coord) -> Vec3 {
    let half = (GRID_SIZE as f32 - 1.0) * 0.5;
    let x = (coord.col as f32 - half) * CELL_SIZE;
    let z = (coord.row as f32 - half) * CELL_SIZE;
    LOWER_GRID_ORIGIN + Vec3::new(x, 0.0, z)
}

/// Computes the world orientation (`Quat`) of the upright targeting radar face so its `+Z`
/// normal points directly outward toward the player's camera.
pub fn upright_radar_surface_quat() -> Quat {
    Quat::from_rotation_x(RADAR_TILT_RADIANS)
}

/// Computes the world position and surface orientation for cell `(row, col)` on the upright radar.
pub fn radar_cell_world_pose(coord: Coord) -> (Vec3, Quat) {
    let half = (GRID_SIZE as f32 - 1.0) * 0.5;
    let local_x = (coord.col as f32 - half) * CELL_SIZE;
    let local_y = (half - coord.row as f32) * CELL_SIZE;
    let local_pos = RADAR_LOCAL_CENTER + Vec3::new(local_x, local_y, 0.0);
    let quat = upright_radar_surface_quat();
    let world_pos = RADAR_HINGE_ORIGIN + quat * local_pos;
    (world_pos, quat)
}

/// Projects a 3D pointer ray onto the lower 10x10 ocean grid plane and returns the hovered `Coord`.
pub fn pick_lower_grid_coord(ray: Ray3d) -> Option<Coord> {
    let distance = ray.intersect_plane(LOWER_GRID_ORIGIN, InfinitePlane3d::new(Vec3::Y))?;
    if distance < 0.0 {
        return None;
    }
    let hit = ray.get_point(distance) - LOWER_GRID_ORIGIN;
    let col_f = hit.x / CELL_SIZE + (GRID_SIZE as f32) * 0.5;
    let row_f = hit.z / CELL_SIZE + (GRID_SIZE as f32) * 0.5;
    if col_f < 0.0 || col_f >= GRID_SIZE as f32 || row_f < 0.0 || row_f >= GRID_SIZE as f32 {
        return None;
    }
    Coord::new(row_f.floor() as u8, col_f.floor() as u8).ok()
}

/// Projects a 3D pointer ray onto the upright 10x10 tracking radar plane and returns the hovered `Coord`.
pub fn pick_radar_grid_coord(ray: Ray3d) -> Option<Coord> {
    let quat = upright_radar_surface_quat();
    let plane_normal = quat * Vec3::Z;
    let plane_origin = RADAR_HINGE_ORIGIN + quat * RADAR_LOCAL_CENTER;

    let distance = ray.intersect_plane(plane_origin, InfinitePlane3d::new(plane_normal))?;
    if distance < 0.0 {
        return None;
    }
    let world_hit = ray.get_point(distance);
    let local = quat.inverse() * (world_hit - plane_origin);
    let col_f = local.x / CELL_SIZE + (GRID_SIZE as f32) * 0.5;
    let row_f = (GRID_SIZE as f32) * 0.5 - local.y / CELL_SIZE;
    if col_f < 0.0 || col_f >= GRID_SIZE as f32 || row_f < 0.0 || row_f >= GRID_SIZE as f32 {
        return None;
    }
    Coord::new(row_f.floor() as u8, col_f.floor() as u8).ok()
}

/// Initializes shared tabletop meshes and matte anti-glare materials.
pub fn init_tabletop_palette(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let palette = TabletopPalette {
        peg_mesh: meshes.add(Cylinder::new(0.072, 0.34)),
        peg_head_mesh: meshes.add(Sphere::new(0.115)),
        socket_mesh: meshes.add(Torus::new(0.025, 0.095)),
        hover_ring_mesh: meshes.add(Torus::new(0.024, CELL_SIZE * 0.42)),

        ghost_grey_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.68, 0.74, 0.80, 0.52),
            emissive: LinearRgba::rgb(0.16, 0.22, 0.28),
            perceptual_roughness: 0.45,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        hit_red_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.14, 0.12),
            emissive: LinearRgba::rgb(0.32, 0.02, 0.02),
            perceptual_roughness: 0.38,
            ..default()
        }),
        miss_white_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.96, 0.98),
            perceptual_roughness: 0.42,
            ..default()
        }),
        hull_grey_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.56, 0.60, 0.65),
            metallic: 0.25,
            perceptual_roughness: 0.54,
            ..default()
        }),
        deck_dark_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.28, 0.33),
            metallic: 0.18,
            perceptual_roughness: 0.72,
            ..default()
        }),
        gunmetal_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.34, 0.37, 0.42),
            metallic: 0.52,
            perceptual_roughness: 0.42,
            ..default()
        }),
        bronze_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.78, 0.58, 0.26),
            metallic: 0.75,
            perceptual_roughness: 0.34,
            ..default()
        }),
        ghost_valid_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.20, 0.88, 0.65, 0.46),
            emissive: LinearRgba::rgb(0.06, 0.32, 0.22),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.5,
            ..default()
        }),
        ghost_invalid_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.22, 0.22, 0.48),
            emissive: LinearRgba::rgb(0.36, 0.04, 0.04),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.5,
            ..default()
        }),
        hover_cursor_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.98, 0.78, 0.22, 0.88),
            emissive: LinearRgba::rgb(0.55, 0.38, 0.05),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        socket_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.06, 0.16, 0.26),
            perceptual_roughness: 0.88,
            ..default()
        }),
    };

    commands.insert_resource(palette);
}

/// Spawns the active player's single hinged Red or Blue tabletop console with matte anti-glare grids.
pub fn spawn_single_console(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    palette: &TabletopPalette,
    overrides: &ModelOverrideRegistry,
    color: PlayerColor,
) -> Entity {
    let (shell_rgb, trim_rgb) = match color {
        PlayerColor::Blue => (Color::srgb(0.09, 0.28, 0.54), Color::srgb(0.06, 0.19, 0.38)),
        PlayerColor::Red => (Color::srgb(0.58, 0.11, 0.13), Color::srgb(0.38, 0.07, 0.08)),
    };

    // Satin plastic shell tuned to prevent blinding front-panel reflections
    let shell_mat = materials.add(StandardMaterial {
        base_color: shell_rgb,
        perceptual_roughness: 0.58,
        reflectance: 0.22,
        metallic: 0.04,
        ..default()
    });
    let trim_mat = materials.add(StandardMaterial {
        base_color: trim_rgb,
        perceptual_roughness: 0.68,
        reflectance: 0.18,
        ..default()
    });

    // Matte anti-glare ocean and upright radar boards
    let lower_ocean_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.29, 0.48),
        perceptual_roughness: 0.90,
        reflectance: 0.08,
        ..default()
    });
    let upright_radar_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.21, 0.36),
        perceptual_roughness: 0.92,
        reflectance: 0.06,
        ..default()
    });
    let grid_line_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.68, 0.86, 0.98, 0.45),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let table_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.13, 0.16),
        perceptual_roughness: 0.86,
        reflectance: 0.12,
        ..default()
    });

    let root = commands
        .spawn((
            ConsoleRoot { color },
            Transform::default(),
            Visibility::Visible,
        ))
        .id();

    commands.entity(root).with_children(|parent| {
        // Dark tabletop surface beneath the console
        parent.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(36.0, 26.0))),
            MeshMaterial3d(table_mat),
            Transform::from_xyz(0.0, -0.18, 0.0),
        ));

        // Optional drop-in artist GLB console override
        if let Some(custom_scene) = overrides.console_scene() {
            parent.spawn((WorldAssetRoot(custom_scene), Transform::default()));
        } else {
            // Lower hinged tray housing
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 1.55, 0.42, GRID_SPAN + 1.65))),
                MeshMaterial3d(shell_mat.clone()),
                Transform::from_xyz(0.0, 0.02, LOWER_GRID_ORIGIN.z),
            ));

            // Recessed bezel trim around lower ocean grid
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 0.48, 0.08, GRID_SPAN + 0.48))),
                MeshMaterial3d(trim_mat.clone()),
                Transform::from_xyz(0.0, 0.22, LOWER_GRID_ORIGIN.z),
            ));

            // Matte lower ocean deck plate
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 0.12, 0.04, GRID_SPAN + 0.12))),
                MeshMaterial3d(lower_ocean_mat),
                Transform::from_xyz(0.0, LOWER_GRID_ORIGIN.y - 0.02, LOWER_GRID_ORIGIN.z),
            ));

            // Dual mechanical hinge barrels
            for x_hinge in [-2.4, 2.4] {
                parent.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.16, 1.05))),
                    MeshMaterial3d(trim_mat.clone()),
                    Transform::from_xyz(x_hinge, RADAR_HINGE_ORIGIN.y, RADAR_HINGE_ORIGIN.z)
                        .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                ));
            }

            // Upright targeting radar lid
            let lid_quat = upright_radar_surface_quat();
            parent
                .spawn((
                    Transform::from_translation(RADAR_HINGE_ORIGIN).with_rotation(lid_quat),
                    Visibility::Visible,
                ))
                .with_children(|lid| {
                    // Lid plastic shell
                    lid.spawn((
                        Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 1.55, GRID_SPAN + 1.35, 0.36))),
                        MeshMaterial3d(shell_mat.clone()),
                        Transform::from_xyz(0.0, RADAR_LOCAL_CENTER.y, 0.0),
                    ));
                    // Recessed bezel
                    lid.spawn((
                        Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 0.48, GRID_SPAN + 0.48, 0.08))),
                        MeshMaterial3d(trim_mat.clone()),
                        Transform::from_xyz(0.0, RADAR_LOCAL_CENTER.y, 0.16),
                    ));
                    // Matte anti-glare radar face
                    lid.spawn((
                        Mesh3d(meshes.add(Cuboid::new(GRID_SPAN + 0.12, GRID_SPAN + 0.12, 0.04))),
                        MeshMaterial3d(upright_radar_mat),
                        Transform::from_xyz(0.0, RADAR_LOCAL_CENTER.y, RADAR_LOCAL_CENTER.z - 0.02),
                    ));

                    // Radar grid lines
                    let line_v = meshes.add(Cuboid::new(0.018, GRID_SPAN, 0.012));
                    let line_h = meshes.add(Cuboid::new(GRID_SPAN, 0.018, 0.012));
                    let half_span = GRID_SPAN * 0.5;
                    for idx in 0..=GRID_SIZE {
                        let offset = -half_span + (idx as f32) * CELL_SIZE;
                        lid.spawn((
                            Mesh3d(line_v.clone()),
                            MeshMaterial3d(grid_line_mat.clone()),
                            Transform::from_xyz(offset, RADAR_LOCAL_CENTER.y, RADAR_LOCAL_CENTER.z + 0.005),
                        ));
                        lid.spawn((
                            Mesh3d(line_h.clone()),
                            MeshMaterial3d(grid_line_mat.clone()),
                            Transform::from_xyz(0.0, RADAR_LOCAL_CENTER.y + offset, RADAR_LOCAL_CENTER.z + 0.005),
                        ));
                    }

                    // Raised peg sockets on upright radar
                    for row in 0..GRID_SIZE {
                        for col in 0..GRID_SIZE {
                            let half = (GRID_SIZE as f32 - 1.0) * 0.5;
                            let sx = (col as f32 - half) * CELL_SIZE;
                            let sy = (half - row as f32) * CELL_SIZE;
                            lid.spawn((
                                Mesh3d(palette.socket_mesh.clone()),
                                MeshMaterial3d(palette.socket_mat.clone()),
                                Transform::from_xyz(
                                    sx,
                                    RADAR_LOCAL_CENTER.y + sy,
                                    RADAR_LOCAL_CENTER.z + 0.012,
                                )
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                            ));
                        }
                    }
                });
        }

        // Lower ocean grid lines & raised peg sockets
        let lower_line_x = meshes.add(Cuboid::new(GRID_SPAN, 0.012, 0.018));
        let lower_line_z = meshes.add(Cuboid::new(0.018, 0.012, GRID_SPAN));
        let half_span = GRID_SPAN * 0.5;
        for idx in 0..=GRID_SIZE {
            let offset = -half_span + (idx as f32) * CELL_SIZE;
            parent.spawn((
                Mesh3d(lower_line_x.clone()),
                MeshMaterial3d(grid_line_mat.clone()),
                Transform::from_xyz(0.0, LOWER_GRID_ORIGIN.y + 0.006, LOWER_GRID_ORIGIN.z + offset),
            ));
            parent.spawn((
                Mesh3d(lower_line_z.clone()),
                MeshMaterial3d(grid_line_mat.clone()),
                Transform::from_xyz(offset, LOWER_GRID_ORIGIN.y + 0.006, LOWER_GRID_ORIGIN.z),
            ));
        }

        for row in 0..GRID_SIZE {
            for col in 0..GRID_SIZE {
                let c = Coord { row, col };
                let p = lower_cell_world_pos(c);
                parent.spawn((
                    Mesh3d(palette.socket_mesh.clone()),
                    MeshMaterial3d(palette.socket_mat.clone()),
                    Transform::from_xyz(p.x, p.y + 0.01, p.z),
                ));
            }
        }
    });

    root
}

/// Computes the world center and target yaw angle for a ship placement on the lower 10x10 ocean grid.
pub fn ship_world_center_and_yaw(placement: &ShipPlacement) -> (Vec3, f32) {
    let len = placement.ship_type.length() as f32;
    let first = lower_cell_world_pos(placement.origin);
    let offset = (len - 1.0) * 0.5 * CELL_SIZE;
    match placement.orientation {
        Orientation::Horizontal => (first + Vec3::new(offset, 0.0, 0.0), 0.0),
        Orientation::Vertical => (first + Vec3::new(0.0, 0.0, offset), -FRAC_PI_2),
    }
}

/// Spawns a detailed procedural classic Battleship warship (or custom `.glb` override if present).
/// Local ship axis is along `+X` (bow at `+X`, stern at `-X`) so yaw `0` = Horizontal, `-PI/2` = Vertical.
pub fn spawn_sculpted_warship(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &TabletopPalette,
    overrides: &ModelOverrideRegistry,
    placement: &ShipPlacement,
    ghost_override_mat: Option<Handle<StandardMaterial>>,
) -> Entity {
    let (center, target_yaw) = ship_world_center_and_yaw(placement);
    let is_ghost = ghost_override_mat.is_some();

    let hull_mat = ghost_override_mat
        .clone()
        .unwrap_or_else(|| palette.hull_grey_mat.clone());
    let deck_mat = ghost_override_mat
        .clone()
        .unwrap_or_else(|| palette.deck_dark_mat.clone());
    let metal_mat = ghost_override_mat
        .clone()
        .unwrap_or_else(|| palette.gunmetal_mat.clone());
    let accent_mat = ghost_override_mat.unwrap_or_else(|| palette.bronze_mat.clone());

    let mut entity_cmd = commands.spawn((
        Transform::from_translation(center + Vec3::new(0.0, 0.04, 0.0))
            .with_rotation(Quat::from_rotation_y(target_yaw)),
        Visibility::Visible,
    ));

    if is_ghost {
        entity_cmd.insert(SetupGhostVisual { target_yaw });
    } else {
        entity_cmd.insert(PlacedShipVisual {
            ship_type: placement.ship_type,
            target_yaw,
        });
    }

    let ship_entity = entity_cmd.id();

    if !is_ghost {
        if let Some(scene_handle) = overrides.ship_scene(placement.ship_type) {
            commands.entity(ship_entity).with_children(|parent| {
                parent.spawn((WorldAssetRoot(scene_handle), Transform::default()));
            });
            return ship_entity;
        }
    }

    let full_len = (placement.ship_type.length() as f32) * CELL_SIZE - 0.14;

    commands.entity(ship_entity).with_children(|ship| match placement.ship_type {
        ShipType::Carrier => {
            // Lower flared hull
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len * 0.94, 0.22, 0.34))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(0.0, 0.11, 0.0),
            ));
            // Angled cantilevered flight deck
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len, 0.06, 0.50))),
                MeshMaterial3d(deck_mat.clone()),
                Transform::from_xyz(0.0, 0.25, 0.0),
            ));
            // Starboard island superstructure & radar mast
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.56, 0.34, 0.15))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(-0.22, 0.44, 0.16),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.025, 0.30))),
                MeshMaterial3d(metal_mat.clone()),
                Transform::from_xyz(-0.18, 0.72, 0.16),
            ));
            // Twin parked deck fighters
            for x_jet in [-0.85, 0.65] {
                ship.spawn((
                    Mesh3d(meshes.add(Cone::new(0.08, 0.22))),
                    MeshMaterial3d(metal_mat.clone()),
                    Transform::from_xyz(x_jet, 0.31, -0.09)
                        .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
                ));
            }
        }
        ShipType::Battleship => {
            // Tapered Iowa-style hull + teak deck
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len * 0.86, 0.22, 0.38))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(0.0, 0.11, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cone::new(0.19, 0.44))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(full_len * 0.46, 0.11, 0.0)
                    .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len * 0.82, 0.04, 0.34))),
                MeshMaterial3d(deck_mat.clone()),
                Transform::from_xyz(0.0, 0.23, 0.0),
            ));
            // Tiered citadel bridge + dual stacks
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.68, 0.26, 0.24))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(-0.05, 0.36, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.32, 0.24, 0.18))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(0.08, 0.56, 0.0),
            ));
            // 3 Heavy gun turrets (2 fore, 1 aft)
            for (tx, dir) in [(0.72, 1.0), (0.42, 1.0), (-0.78, -1.0)] {
                ship.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.20, 0.10, 0.18))),
                    MeshMaterial3d(metal_mat.clone()),
                    Transform::from_xyz(tx, 0.29, 0.0),
                ));
                for z_bar in [-0.045, 0.0, 0.045] {
                    ship.spawn((
                        Mesh3d(meshes.add(Cylinder::new(0.014, 0.24))),
                        MeshMaterial3d(metal_mat.clone()),
                        Transform::from_xyz(tx + dir * 0.16, 0.30, z_bar)
                            .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
                    ));
                }
            }
        }
        ShipType::Cruiser => {
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len * 0.86, 0.20, 0.32))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(0.0, 0.10, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cone::new(0.16, 0.36))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(full_len * 0.45, 0.10, 0.0)
                    .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.52, 0.28, 0.20))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(-0.02, 0.31, 0.0),
            ));
            for (tx, dir) in [(0.48, 1.0), (-0.54, -1.0)] {
                ship.spawn((
                    Mesh3d(meshes.add(Cuboid::new(0.16, 0.09, 0.14))),
                    MeshMaterial3d(metal_mat.clone()),
                    Transform::from_xyz(tx, 0.25, 0.0),
                ));
                ship.spawn((
                    Mesh3d(meshes.add(Cylinder::new(0.015, 0.20))),
                    MeshMaterial3d(metal_mat.clone()),
                    Transform::from_xyz(tx + dir * 0.14, 0.26, 0.0)
                        .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
                ));
            }
        }
        ShipType::Submarine => {
            // Cylindrical cigar pressure hull + rounded bow/stern caps
            ship.spawn((
                Mesh3d(meshes.add(Capsule3d::new(0.145, full_len - 0.30))),
                MeshMaterial3d(deck_mat.clone()),
                Transform::from_xyz(0.0, 0.14, 0.0)
                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
            ));
            // Conning tower sail + diving planes + periscope
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.36, 0.24, 0.12))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(0.12, 0.31, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.12, 0.025, 0.34))),
                MeshMaterial3d(metal_mat.clone()),
                Transform::from_xyz(0.15, 0.30, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.016, 0.18))),
                MeshMaterial3d(metal_mat.clone()),
                Transform::from_xyz(0.18, 0.49, 0.0),
            ));
            // Bronze stern screw
            ship.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.07, 0.03))),
                MeshMaterial3d(accent_mat),
                Transform::from_xyz(-full_len * 0.48, 0.14, 0.0)
                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
            ));
        }
        ShipType::Destroyer => {
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(full_len * 0.80, 0.18, 0.28))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(-0.04, 0.09, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cone::new(0.14, 0.30))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(full_len * 0.42, 0.09, 0.0)
                    .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.34, 0.24, 0.17))),
                MeshMaterial3d(hull_mat.clone()),
                Transform::from_xyz(-0.02, 0.27, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.018, 0.22))),
                MeshMaterial3d(metal_mat.clone()),
                Transform::from_xyz(0.04, 0.46, 0.0),
            ));
            ship.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.14, 0.08, 0.12))),
                MeshMaterial3d(metal_mat.clone()),
                Transform::from_xyz(0.28, 0.22, 0.0),
            ));
        }
    });

    ship_entity
}

/// Spawns a peg (translucent ghosty-grey, solid red hit, or solid white miss) seated cleanly
/// into either the upright radar socket (oriented along radar normal) or lower ocean deck.
pub fn spawn_peg_mesh(
    commands: &mut Commands,
    palette: &TabletopPalette,
    world_pos: Vec3,
    surface_quat: Quat,
    state: PegState,
    on_upright_radar: bool,
) {
    let mat = match state {
        PegState::Empty => return,
        PegState::PendingGhostGrey => palette.ghost_grey_mat.clone(),
        PegState::ConfirmedHitRed => palette.hit_red_mat.clone(),
        PegState::ConfirmedMissWhite => palette.miss_white_mat.clone(),
    };

    // On the upright radar, pegs protrude along local +Z; on the lower deck, along world +Y.
    let peg_rot = if on_upright_radar {
        surface_quat * Quat::from_rotation_x(FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    let normal = if on_upright_radar {
        surface_quat * Vec3::Z
    } else {
        Vec3::Y
    };

    commands
        .spawn((
            DynamicPegVisual,
            Transform::from_translation(world_pos + normal * 0.14).with_rotation(peg_rot),
            Visibility::Visible,
        ))
        .with_children(|peg| {
            peg.spawn((
                Mesh3d(palette.peg_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
            ));
            peg.spawn((
                Mesh3d(palette.peg_head_mesh.clone()),
                MeshMaterial3d(mat),
                Transform::from_xyz(0.0, 0.17, 0.0),
            ));
        });
}

/// Smoothly damps placed ships and the active setup ghost toward their live target orientation.
pub fn animate_live_ship_rotations(
    time: Res<Time>,
    mut placed_q: Query<(&mut Transform, &PlacedShipVisual), Without<SetupGhostVisual>>,
    mut ghost_q: Query<(&mut Transform, &SetupGhostVisual), Without<PlacedShipVisual>>,
) {
    let alpha = 1.0 - (-16.0 * time.delta_secs().min(0.05)).exp();

    for (mut tf, ship) in &mut placed_q {
        let target = Quat::from_rotation_y(ship.target_yaw);
        tf.rotation = tf.rotation.slerp(target, alpha);
    }

    for (mut tf, ghost) in &mut ghost_q {
        let target = Quat::from_rotation_y(ghost.target_yaw);
        tf.rotation = tf.rotation.slerp(target, alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_lower_grid_roundtrips_all_corner_cells() {
        for (row, col) in [(0, 0), (0, 9), (9, 0), (9, 9), (4, 6)] {
            let coord = Coord::new(row, col).unwrap();
            let pos = lower_cell_world_pos(coord);
            let ray = Ray3d::new(pos + Vec3::new(0.0, 5.0, 0.0), Dir3::NEG_Y);
            assert_eq!(pick_lower_grid_coord(ray), Some(coord));
        }
    }

    #[test]
    fn picking_upright_radar_roundtrips_all_corner_cells() {
        for (row, col) in [(0, 0), (0, 9), (9, 0), (9, 9), (5, 3)] {
            let coord = Coord::new(row, col).unwrap();
            let (pos, quat) = radar_cell_world_pose(coord);
            let normal = quat * Vec3::Z;
            let ray = Ray3d::new(pos + normal * 6.0, Dir3::new(-normal).unwrap());
            assert_eq!(pick_radar_grid_coord(ray), Some(coord));
        }
    }
}
