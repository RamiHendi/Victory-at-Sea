use bevy::prelude::*;

/// Situation-driven 16:9 tabletop camera framing presets.
/// Manual free-orbit rotation is intentionally disabled so the camera stays locked to the
/// active gameplay phase and smoothly glides between tactical focus angles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraPreset {
    /// Wide 16:9 tabletop view showing both the upright radar and lower ocean deck.
    Battle,
    /// Framed on the lower 10x10 ocean grid with extra forward clearance above the setup dock
    /// so bottom rows I and J remain unobstructed during fleet deployment or incoming enemy fire.
    #[default]
    Fleet,
    /// Elevated focus directly facing the upright 10x10 targeting radar for crisp 2-peg aiming.
    Target,
}

impl CameraPreset {
    pub fn pose(self) -> (Vec3, Vec3) {
        match self {
            Self::Battle => (Vec3::new(0.0, 9.6, 12.6), Vec3::new(0.0, 1.55, -0.35)),
            Self::Fleet => (Vec3::new(0.0, 9.8, 8.6), Vec3::new(0.0, 0.25, 2.35)),
            Self::Target => (Vec3::new(0.0, 6.2, 10.6), Vec3::new(0.0, 3.85, -3.55)),
        }
    }
}

/// Studio lighting presets tuned for matte, anti-glare visibility on both console grids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LightingPreset {
    #[default]
    StudioDay,
    NavalDusk,
    GoldenHour,
}

impl LightingPreset {
    pub fn next(self) -> Self {
        match self {
            Self::StudioDay => Self::NavalDusk,
            Self::NavalDusk => Self::GoldenHour,
            Self::GoldenHour => Self::StudioDay,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::StudioDay => "Studio Day",
            Self::NavalDusk => "Naval Dusk",
            Self::GoldenHour => "Golden Hour",
        }
    }
}

#[derive(Resource, Debug)]
pub struct TabletopCameraRig {
    pub preset: CameraPreset,
    pub lighting: LightingPreset,
    pub current_pos: Vec3,
    pub current_look_at: Vec3,
    pub shake_intensity: f32,
    pub shake_phase: f32,
}

impl Default for TabletopCameraRig {
    fn default() -> Self {
        let (pos, look_at) = CameraPreset::Fleet.pose();
        Self {
            preset: CameraPreset::Fleet,
            lighting: LightingPreset::StudioDay,
            current_pos: pos,
            current_look_at: look_at,
            shake_intensity: 0.0,
            shake_phase: 0.0,
        }
    }
}

impl TabletopCameraRig {
    /// Triggers damped tactile camera recoil on confirmed shell impacts or ship sinkings.
    pub fn trigger_impact_shake(&mut self, intensity: f32) {
        self.shake_intensity = self.shake_intensity.max(intensity.clamp(0.0, 0.35));
    }
}

#[derive(Component)]
pub struct MainTabletopCamera;

#[derive(Component)]
pub struct KeyLightTag;

#[derive(Component)]
pub struct FillLightTag;

#[derive(Component)]
pub struct RimLightTag;

pub struct TabletopCameraPlugin;

impl Plugin for TabletopCameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TabletopCameraRig>()
            .add_systems(Startup, spawn_camera_and_lights)
            .add_systems(Update, (update_camera_rig, apply_lighting_preset));
    }
}

fn spawn_camera_and_lights(mut commands: Commands, rig: Res<TabletopCameraRig>) {
    // Main 16:9 perspective tabletop camera (locked to situation-driven framing)
    commands.spawn((
        MainTabletopCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 38.0_f32.to_radians(),
            near: 0.1,
            far: 120.0,
            ..default()
        }),
        Transform::from_translation(rig.current_pos).looking_at(rig.current_look_at, Vec3::Y),
    ));

    // Off-axis anti-glare key light (angled from upper-left to prevent specular reflection on front panel)
    commands.spawn((
        KeyLightTag,
        DirectionalLight {
            color: Color::srgb(1.0, 0.98, 0.95),
            illuminance: 13_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-9.0, 14.0, 4.5).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));

    // Soft cool fill light from right flank
    commands.spawn((
        FillLightTag,
        DirectionalLight {
            color: Color::srgb(0.82, 0.90, 1.0),
            illuminance: 4_800.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(10.5, 9.0, 5.5).looking_at(Vec3::new(0.0, 1.5, -1.0), Vec3::Y),
    ));

    // Subtle back-rim accent light outlining the upright radar housing and warship silhouettes
    commands.spawn((
        RimLightTag,
        DirectionalLight {
            color: Color::srgb(0.75, 0.88, 1.0),
            illuminance: 3_600.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(2.5, 8.0, -12.0).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
    ));

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.86, 0.91, 0.98),
        brightness: 420.0,
        ..default()
    });
}

fn update_camera_rig(
    time: Res<Time>,
    mut rig: ResMut<TabletopCameraRig>,
    mut camera_q: Query<&mut Transform, With<MainTabletopCamera>>,
) {
    let Ok(mut transform) = camera_q.single_mut() else {
        return;
    };

    let dt = time.delta_secs().min(0.05);
    let smooth = 1.0 - (-6.2 * dt).exp();
    let (target_pos, target_look_at) = rig.preset.pose();

    rig.current_pos = rig.current_pos.lerp(target_pos, smooth);
    rig.current_look_at = rig.current_look_at.lerp(target_look_at, smooth);

    let mut final_pos = rig.current_pos;
    let mut final_look_at = rig.current_look_at;

    if rig.shake_intensity > 0.0015 {
        rig.shake_phase += dt * 42.0;
        let sx = (rig.shake_phase * 1.13).sin() * rig.shake_intensity;
        let sy = (rig.shake_phase * 1.79).cos() * rig.shake_intensity * 0.72;
        final_pos += Vec3::new(sx, sy, 0.0);
        final_look_at += Vec3::new(sx * 0.45, sy * 0.45, 0.0);
        rig.shake_intensity *= (-10.5 * dt).exp();
    } else {
        rig.shake_intensity = 0.0;
    }

    transform.translation = final_pos;
    transform.look_at(final_look_at, Vec3::Y);
}

#[allow(clippy::type_complexity)]
fn apply_lighting_preset(
    rig: Res<TabletopCameraRig>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut key_q: Query<&mut DirectionalLight, (With<KeyLightTag>, Without<FillLightTag>, Without<RimLightTag>)>,
    mut fill_q: Query<&mut DirectionalLight, (With<FillLightTag>, Without<KeyLightTag>, Without<RimLightTag>)>,
    mut rim_q: Query<&mut DirectionalLight, (With<RimLightTag>, Without<KeyLightTag>, Without<FillLightTag>)>,
) {
    if !rig.is_changed() {
        return;
    }

    match rig.lighting {
        LightingPreset::StudioDay => {
            clear_color.0 = Color::srgb(0.07, 0.11, 0.17);
            ambient.color = Color::srgb(0.86, 0.91, 0.98);
            ambient.brightness = 420.0;
            if let Ok(mut l) = key_q.single_mut() {
                l.color = Color::srgb(1.0, 0.98, 0.95);
                l.illuminance = 13_500.0;
            }
            if let Ok(mut l) = fill_q.single_mut() {
                l.color = Color::srgb(0.82, 0.90, 1.0);
                l.illuminance = 4_800.0;
            }
            if let Ok(mut l) = rim_q.single_mut() {
                l.color = Color::srgb(0.76, 0.89, 1.0);
                l.illuminance = 3_600.0;
            }
        }
        LightingPreset::NavalDusk => {
            clear_color.0 = Color::srgb(0.04, 0.07, 0.13);
            ambient.color = Color::srgb(0.58, 0.72, 0.95);
            ambient.brightness = 310.0;
            if let Ok(mut l) = key_q.single_mut() {
                l.color = Color::srgb(0.76, 0.88, 1.0);
                l.illuminance = 10_200.0;
            }
            if let Ok(mut l) = fill_q.single_mut() {
                l.color = Color::srgb(0.45, 0.65, 0.98);
                l.illuminance = 4_200.0;
            }
            if let Ok(mut l) = rim_q.single_mut() {
                l.color = Color::srgb(0.95, 0.72, 0.45);
                l.illuminance = 4_600.0;
            }
        }
        LightingPreset::GoldenHour => {
            clear_color.0 = Color::srgb(0.11, 0.09, 0.10);
            ambient.color = Color::srgb(0.98, 0.85, 0.72);
            ambient.brightness = 380.0;
            if let Ok(mut l) = key_q.single_mut() {
                l.color = Color::srgb(1.0, 0.84, 0.62);
                l.illuminance = 13_800.0;
            }
            if let Ok(mut l) = fill_q.single_mut() {
                l.color = Color::srgb(0.70, 0.80, 0.96);
                l.illuminance = 3_900.0;
            }
            if let Ok(mut l) = rim_q.single_mut() {
                l.color = Color::srgb(1.0, 0.68, 0.36);
                l.illuminance = 4_500.0;
            }
        }
    }
}
