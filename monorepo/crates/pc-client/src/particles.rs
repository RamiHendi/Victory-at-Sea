use crate::camera::TabletopCameraRig;
use bevy::prelude::*;
use rand::{Rng, RngExt};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Event triggering a surface- and view-oriented 3D impact burst (splash or explosion).
///
/// Orientation convention:
/// - `surface_quat * Vec3::Z` is the outward normal of the struck board surface.
///   * On the upright targeting radar: `surface_quat = upright_radar_surface_quat()` so blasts
///     and water plumes burst directly outward toward the player's camera with shockwave/ripple
///     rings flush to the tilted radar panel.
///   * On the lower ocean grid: `surface_quat = Quat::from_rotation_x(-FRAC_PI_2)` so local `+Z`
///     maps to world `+Y` and bursts shoot straight upward with rings flat on the ocean deck.
#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnImpactBurstEvent {
    pub world_pos: Vec3,
    pub surface_quat: Quat,
    pub is_hit: bool,
    pub is_sunk: bool,
    pub delay_secs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParticleKind {
    FireCore,
    ShockRing,
    Ember,
    Smoke,
    WaterColumn,
    WaterDrop,
    FoamRipple,
}

#[derive(Component)]
struct ImpactParticle {
    kind: ParticleKind,
    velocity: Vec3,
    gravity: Vec3,
    age: f32,
    lifetime: f32,
    start_scale: Vec3,
    end_scale: Vec3,
}

#[derive(Resource)]
struct ParticleAssets {
    sphere: Handle<Mesh>,
    ring: Handle<Mesh>,
    column: Handle<Mesh>,
    fire_core_mat: Handle<StandardMaterial>,
    ember_mat: Handle<StandardMaterial>,
    smoke_mat: Handle<StandardMaterial>,
    shock_ring_mat: Handle<StandardMaterial>,
    water_column_mat: Handle<StandardMaterial>,
    water_drop_mat: Handle<StandardMaterial>,
    foam_ripple_mat: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct PendingBurstQueue {
    items: Vec<SpawnImpactBurstEvent>,
}

pub struct ImpactParticlesPlugin;

impl Plugin for ImpactParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SpawnImpactBurstEvent>()
            .init_resource::<PendingBurstQueue>()
            .add_systems(Startup, init_particle_assets)
            .add_systems(
                Update,
                (
                    enqueue_impact_bursts,
                    spawn_ready_impact_bursts,
                    step_impact_particles,
                ),
            );
    }
}

fn init_particle_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Keep ring in XY plane (normal along +Z) so aligning its transform to `surface_quat`
    // places it flush against any board orientation (upright radar or horizontal ocean deck).
    let assets = ParticleAssets {
        sphere: meshes.add(Sphere::new(0.11)),
        ring: meshes.add(Torus::new(0.032, 0.22)),
        column: meshes.add(Cylinder::new(0.09, 0.56)),

        fire_core_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.88, 0.42, 0.95),
            emissive: LinearRgba::rgb(6.0, 2.6, 0.4),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        ember_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.42, 0.08, 0.96),
            emissive: LinearRgba::rgb(4.5, 1.3, 0.1),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.16, 0.17, 0.20, 0.72),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.95,
            ..default()
        }),
        shock_ring_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.55, 0.14, 0.85),
            emissive: LinearRgba::rgb(3.4, 1.1, 0.15),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        water_column_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.84, 0.96, 1.0, 0.84),
            emissive: LinearRgba::rgb(0.45, 0.72, 0.88),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        water_drop_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.66, 0.90, 1.0, 0.88),
            emissive: LinearRgba::rgb(0.25, 0.55, 0.75),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        foam_ripple_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.98, 1.0, 0.82),
            emissive: LinearRgba::rgb(0.42, 0.65, 0.80),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    };
    commands.insert_resource(assets);
}

fn enqueue_impact_bursts(
    mut reader: MessageReader<SpawnImpactBurstEvent>,
    mut queue: ResMut<PendingBurstQueue>,
) {
    for ev in reader.read() {
        queue.items.push(*ev);
    }
}

fn spawn_ready_impact_bursts(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<ParticleAssets>,
    mut camera_rig: ResMut<TabletopCameraRig>,
    mut queue: ResMut<PendingBurstQueue>,
) {
    let dt = time.delta_secs();
    let mut rng = rand::rng();
    let mut idx = 0;

    while idx < queue.items.len() {
        queue.items[idx].delay_secs -= dt;
        if queue.items[idx].delay_secs <= 0.0 {
            let ev = queue.items.swap_remove(idx);
            spawn_oriented_burst(&mut commands, &assets, &mut rng, ev);

            let shake = if ev.is_sunk {
                0.22
            } else if ev.is_hit {
                0.13
            } else {
                0.055
            };
            camera_rig.trigger_impact_shake(shake);
        } else {
            idx += 1;
        }
    }
}

/// Derives an orthonormal surface basis `(normal, tangent_u, tangent_v)` from `surface_quat`.
pub fn surface_basis(surface_quat: Quat) -> (Vec3, Vec3, Vec3) {
    (
        (surface_quat * Vec3::Z).normalize(),
        (surface_quat * Vec3::X).normalize(),
        (surface_quat * Vec3::Y).normalize(),
    )
}

fn spawn_oriented_burst<R: Rng>(
    commands: &mut Commands,
    assets: &ParticleAssets,
    rng: &mut R,
    ev: SpawnImpactBurstEvent,
) {
    let (normal, tangent_u, tangent_v) = surface_basis(ev.surface_quat);
    // Gravity pulls along -normal so upright radar bursts recoil cleanly back toward the board face
    // while lower ocean bursts fall naturally downward onto the deck.
    let recoil_gravity = -normal * 6.8;

    // Bevy's Torus lies in the XZ plane by default; rotate +90deg around X so its ring plane is XY (normal +Z)
    let flush_ring_rot = ev.surface_quat * Quat::from_rotation_x(FRAC_PI_2);
    // Align cylinder's +Y axis along surface normal (+Z)
    let normal_axis_rot = ev.surface_quat * Quat::from_rotation_x(FRAC_PI_2);

    if ev.is_hit {
        let scale_mult = if ev.is_sunk { 1.45 } else { 1.0 };

        // 1. Incandescent fireball core
        commands.spawn((
            Mesh3d(assets.sphere.clone()),
            MeshMaterial3d(assets.fire_core_mat.clone()),
            Transform::from_translation(ev.world_pos + normal * 0.14)
                .with_scale(Vec3::splat(0.45 * scale_mult)),
            ImpactParticle {
                kind: ParticleKind::FireCore,
                velocity: normal * 0.45,
                gravity: Vec3::ZERO,
                age: 0.0,
                lifetime: if ev.is_sunk { 0.56 } else { 0.40 },
                start_scale: Vec3::splat(0.45 * scale_mult),
                end_scale: Vec3::splat(2.35 * scale_mult),
            },
        ));

        // 2. Dual concentric shockwave rings lying flush to the struck board surface
        for ring_idx in 0..2 {
            commands.spawn((
                Mesh3d(assets.ring.clone()),
                MeshMaterial3d(assets.shock_ring_mat.clone()),
                Transform::from_translation(ev.world_pos + normal * (0.06 + ring_idx as f32 * 0.05))
                    .with_rotation(flush_ring_rot)
                    .with_scale(Vec3::splat(0.25)),
                ImpactParticle {
                    kind: ParticleKind::ShockRing,
                    velocity: normal * (0.22 * ring_idx as f32),
                    gravity: Vec3::ZERO,
                    age: 0.0,
                    lifetime: 0.48 + ring_idx as f32 * 0.18,
                    start_scale: Vec3::splat(0.28),
                    end_scale: Vec3::splat((2.3 + ring_idx as f32 * 0.85) * scale_mult),
                },
            ));
        }

        // 3. Outward-erupting fiery embers & ordnance shrapnel
        let ember_count = if ev.is_sunk { 34 } else { 22 };
        for _ in 0..ember_count {
            let angle = rng.random_range(0.0..TAU);
            let radial = tangent_u * angle.cos() + tangent_v * angle.sin();
            let speed_out = rng.random_range(1.6..4.4) * scale_mult;
            let speed_tan = rng.random_range(0.7..2.6) * scale_mult;

            commands.spawn((
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(assets.ember_mat.clone()),
                Transform::from_translation(ev.world_pos + normal * 0.08)
                    .with_scale(Vec3::splat(rng.random_range(0.32..0.68))),
                ImpactParticle {
                    kind: ParticleKind::Ember,
                    velocity: normal * speed_out + radial * speed_tan,
                    gravity: recoil_gravity,
                    age: 0.0,
                    lifetime: rng.random_range(0.42..0.88),
                    start_scale: Vec3::splat(0.55),
                    end_scale: Vec3::splat(0.05),
                },
            ));
        }

        // 4. Billowing dark smoke plumes rising along surface normal
        let smoke_count = if ev.is_sunk { 16 } else { 10 };
        for _ in 0..smoke_count {
            let angle = rng.random_range(0.0..TAU);
            let radial = tangent_u * angle.cos() + tangent_v * angle.sin();
            commands.spawn((
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(assets.smoke_mat.clone()),
                Transform::from_translation(ev.world_pos + normal * 0.14 + radial * 0.08)
                    .with_scale(Vec3::splat(0.55)),
                ImpactParticle {
                    kind: ParticleKind::Smoke,
                    velocity: normal * rng.random_range(0.9..2.1) + radial * rng.random_range(0.2..0.9),
                    gravity: Vec3::ZERO,
                    age: 0.0,
                    lifetime: rng.random_range(0.75..1.35),
                    start_scale: Vec3::splat(0.55),
                    end_scale: Vec3::splat(1.95 * scale_mult),
                },
            ));
        }
    } else {
        // Confirmed Miss: Towering bomb-in-water geyser column + droplets + dual whitewater foam ripples
        commands.spawn((
            Mesh3d(assets.column.clone()),
            MeshMaterial3d(assets.water_column_mat.clone()),
            Transform::from_translation(ev.world_pos + normal * 0.16)
                .with_rotation(normal_axis_rot)
                .with_scale(Vec3::new(0.65, 0.25, 0.65)),
            ImpactParticle {
                kind: ParticleKind::WaterColumn,
                velocity: normal * 1.65,
                gravity: -normal * 4.2,
                age: 0.0,
                lifetime: 0.62,
                start_scale: Vec3::new(0.70, 0.35, 0.70),
                end_scale: Vec3::new(1.35, 1.90, 1.35),
            },
        ));

        for ring_idx in 0..2 {
            commands.spawn((
                Mesh3d(assets.ring.clone()),
                MeshMaterial3d(assets.foam_ripple_mat.clone()),
                Transform::from_translation(ev.world_pos + normal * (0.04 + ring_idx as f32 * 0.03))
                    .with_rotation(flush_ring_rot)
                    .with_scale(Vec3::splat(0.25)),
                ImpactParticle {
                    kind: ParticleKind::FoamRipple,
                    velocity: Vec3::ZERO,
                    gravity: Vec3::ZERO,
                    age: 0.0,
                    lifetime: 0.62 + ring_idx as f32 * 0.22,
                    start_scale: Vec3::splat(0.26),
                    end_scale: Vec3::splat(2.15 + ring_idx as f32 * 0.75),
                },
            ));
        }

        for _ in 0..24 {
            let angle = rng.random_range(0.0..TAU);
            let radial = tangent_u * angle.cos() + tangent_v * angle.sin();
            let speed_out = rng.random_range(1.7..3.9);
            let speed_tan = rng.random_range(0.45..1.85);

            commands.spawn((
                Mesh3d(assets.sphere.clone()),
                MeshMaterial3d(assets.water_drop_mat.clone()),
                Transform::from_translation(ev.world_pos + normal * 0.08)
                    .with_scale(Vec3::splat(rng.random_range(0.28..0.52))),
                ImpactParticle {
                    kind: ParticleKind::WaterDrop,
                    velocity: normal * speed_out + radial * speed_tan,
                    gravity: recoil_gravity * 1.15,
                    age: 0.0,
                    lifetime: rng.random_range(0.45..0.85),
                    start_scale: Vec3::splat(0.44),
                    end_scale: Vec3::splat(0.06),
                },
            ));
        }
    }
}

fn step_impact_particles(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut Transform, &mut ImpactParticle)>,
) {
    let dt = time.delta_secs().min(0.05);

    for (entity, mut transform, mut p) in &mut query {
        p.age += dt;
        if p.age >= p.lifetime {
            commands.entity(entity).despawn();
            continue;
        }

        let t = (p.age / p.lifetime).clamp(0.0, 1.0);
        let gravity = p.gravity;
        p.velocity += gravity * dt;
        transform.translation += p.velocity * dt;

        // Smooth ease-out scaling with crisp fade-out shrink near tail end
        let ease = 1.0 - (1.0 - t).powi(2);
        let tail = match p.kind {
            ParticleKind::FireCore | ParticleKind::WaterColumn => {
                if t > 0.65 {
                    1.0 - ((t - 0.65) / 0.35)
                } else {
                    1.0
                }
            }
            ParticleKind::ShockRing | ParticleKind::FoamRipple => 1.0 - t * 0.25,
            _ => 1.0,
        };
        transform.scale = p.start_scale.lerp(p.end_scale, ease) * tail.max(0.02);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console_3d::upright_radar_surface_quat;

    #[test]
    fn lower_ocean_burst_normal_points_straight_up() {
        let lower_quat = Quat::from_rotation_x(-FRAC_PI_2);
        let (normal, _, _) = surface_basis(lower_quat);
        assert!((normal - Vec3::Y).length() < 1e-4);
    }

    #[test]
    fn upright_radar_burst_normal_points_outward_toward_camera() {
        let (normal, _, _) = surface_basis(upright_radar_surface_quat());
        assert!(normal.z > 0.95, "expected outward +Z normal, got {normal:?}");
    }
}
