use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;

const SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavalSfxKind {
    PegClick,
    BombWaterSplash,
    NavalExplosion,
    ShipSunkExplosion,
}

#[derive(Message, Debug, Clone, Copy)]
pub struct PlayNavalSfxEvent {
    pub kind: NavalSfxKind,
    pub delay_secs: f32,
}

#[derive(Resource)]
pub struct NavalAudioBank {
    pub ocean_loop: Handle<AudioSource>,
    pub peg_click: Handle<AudioSource>,
    pub bomb_splash: Handle<AudioSource>,
    pub explosion: Handle<AudioSource>,
    pub ship_sunk: Handle<AudioSource>,
    pub muted: bool,
}

#[derive(Component)]
struct OceanAmbiencePlayer;

#[derive(Resource, Default)]
struct DelayedSfxQueue {
    items: Vec<(f32, NavalSfxKind)>,
}

pub struct NavalAudioPlugin;

impl Plugin for NavalAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlayNavalSfxEvent>()
            .init_resource::<DelayedSfxQueue>()
            .add_systems(Startup, init_naval_audio_bank)
            .add_systems(Update, (enqueue_sfx_events, drain_delayed_sfx_queue, sync_ocean_mute));
    }
}

fn load_or_synth_wav(
    asset_server: &AssetServer,
    audio_assets: &mut Assets<AudioSource>,
    override_filename: &str,
    samples: &[f32],
) -> Handle<AudioSource> {
    let rel = format!("audio/{override_filename}");
    if Path::new("assets").join(&rel).is_file() {
        info!(path = %rel, "Loaded custom audio override");
        return asset_server.load(rel);
    }
    let wav_bytes = encode_pcm16_mono_wav(samples, SAMPLE_RATE);
    audio_assets.add(AudioSource {
        bytes: Arc::from(wav_bytes),
    })
}

fn init_naval_audio_bank(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut audio_assets: ResMut<Assets<AudioSource>>,
) {
    let ocean_samples = synthesize_ocean_loop(SAMPLE_RATE, 6.0);
    let peg_samples = synthesize_peg_click(SAMPLE_RATE);
    let splash_samples = synthesize_bomb_water_splash(SAMPLE_RATE);
    let explosion_samples = synthesize_naval_explosion(SAMPLE_RATE, false);
    let sunk_samples = synthesize_naval_explosion(SAMPLE_RATE, true);

    let bank = NavalAudioBank {
        ocean_loop: load_or_synth_wav(&asset_server, &mut audio_assets, "ocean.wav", &ocean_samples),
        peg_click: load_or_synth_wav(&asset_server, &mut audio_assets, "peg.wav", &peg_samples),
        bomb_splash: load_or_synth_wav(&asset_server, &mut audio_assets, "splash.wav", &splash_samples),
        explosion: load_or_synth_wav(&asset_server, &mut audio_assets, "explosion.wav", &explosion_samples),
        ship_sunk: load_or_synth_wav(&asset_server, &mut audio_assets, "sunk.wav", &sunk_samples),
        muted: false,
    };

    // Start gentle continuous looping ocean ambience
    commands.spawn((
        OceanAmbiencePlayer,
        AudioPlayer::new(bank.ocean_loop.clone()),
        PlaybackSettings {
            mode: PlaybackMode::Loop,
            volume: Volume::Linear(0.24),
            ..default()
        },
    ));

    commands.insert_resource(bank);
}

fn enqueue_sfx_events(
    mut events: MessageReader<PlayNavalSfxEvent>,
    mut queue: ResMut<DelayedSfxQueue>,
) {
    for ev in events.read() {
        queue.items.push((ev.delay_secs.max(0.0), ev.kind));
    }
}

fn drain_delayed_sfx_queue(
    mut commands: Commands,
    time: Res<Time>,
    bank: Res<NavalAudioBank>,
    mut queue: ResMut<DelayedSfxQueue>,
) {
    let dt = time.delta_secs();
    let mut i = 0;
    while i < queue.items.len() {
        queue.items[i].0 -= dt;
        if queue.items[i].0 <= 0.0 {
            let (_, kind) = queue.items.swap_remove(i);
            if !bank.muted {
                let (handle, vol) = match kind {
                    NavalSfxKind::PegClick => (bank.peg_click.clone(), 0.45),
                    NavalSfxKind::BombWaterSplash => (bank.bomb_splash.clone(), 0.85),
                    NavalSfxKind::NavalExplosion => (bank.explosion.clone(), 0.92),
                    NavalSfxKind::ShipSunkExplosion => (bank.ship_sunk.clone(), 0.98),
                };
                commands.spawn((
                    AudioPlayer::new(handle),
                    PlaybackSettings {
                        mode: PlaybackMode::Despawn,
                        volume: Volume::Linear(vol),
                        ..default()
                    },
                ));
            }
        } else {
            i += 1;
        }
    }
}

fn sync_ocean_mute(
    bank: Res<NavalAudioBank>,
    ocean_q: Query<&AudioSink, With<OceanAmbiencePlayer>>,
) {
    if !bank.is_changed() {
        return;
    }
    if let Ok(sink) = ocean_q.single() {
        if bank.muted {
            sink.pause();
        } else {
            sink.play();
        }
    }
}

/// Deterministic fast PRNG for crisp procedural naval audio synthesis (no external state needed).
struct LcgRng(u64);

impl LcgRng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_bipolar(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let top = ((self.0 >> 33) as u32) as f32 / (u32::MAX as f32 / 2.0);
        (top * 2.0 - 1.0).clamp(-1.0, 1.0)
    }
}

/// Soft-saturation limiter curve preventing digital clipping while preserving intense ordnance punch.
fn soft_clip(x: f32) -> f32 {
    (x * 1.45).tanh() * 0.92
}

/// Seamless looping ocean surf ambience using modulated brown-filtered waves.
pub fn synthesize_ocean_loop(sample_rate: u32, duration_secs: f32) -> Vec<f32> {
    let total = (sample_rate as f32 * duration_secs) as usize;
    let mut rng = LcgRng::new(0x0CEA_9001);
    let mut raw = vec![0.0_f32; total];
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;

    for (i, sample) in raw.iter_mut().enumerate() {
        let t = i as f32 / sample_rate as f32;
        // Periodic slow wave swell so loop seam aligns naturally
        let swell = 0.55 + 0.45 * (TAU * t / duration_secs).sin();
        let ripple = 0.78 + 0.22 * (TAU * 2.0 * t / duration_secs + 1.1).cos();
        let white = rng.next_bipolar();
        lp1 += (white - lp1) * (0.015 + 0.028 * swell);
        lp2 += (lp1 - lp2) * 0.06;
        *sample = (lp2 * 2.4 * swell * ripple).clamp(-0.65, 0.65);
    }

    // Crossfade final 0.35s into opening 0.35s for a click-free infinite loop
    let fade = (sample_rate as f32 * 0.35) as usize;
    let fade = fade.min(total / 4);
    for i in 0..fade {
        let a = i as f32 / fade as f32;
        let tail_idx = total - fade + i;
        raw[i] = raw[i] * a + raw[tail_idx] * (1.0 - a);
    }
    raw.truncate(total - fade);
    raw
}

/// Crisp tactile plastic peg seat/undo click.
pub fn synthesize_peg_click(sample_rate: u32) -> Vec<f32> {
    let total = (sample_rate as f32 * 0.09) as usize;
    let mut out = vec![0.0_f32; total];
    let mut rng = LcgRng::new(0x50E6_C11C);
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / sample_rate as f32;
        let env = (-t * 78.0).exp();
        let tone = (TAU * (980.0 - 460.0 * t * 8.0) * t).sin() * 0.55;
        let snap = rng.next_bipolar() * (-t * 140.0).exp() * 0.45;
        *s = soft_clip((tone + snap) * env * 0.85);
    }
    out
}

/// Intense 5-layer naval bomb-in-water plunge SFX for confirmed misses:
/// 1) Deep cavitation thump (145 -> 38 Hz)
/// 2) Sharp surface breach slap
/// 3) Surging pink-noise water-column geyser roar
/// 4) Delayed cascading whitewater spray rain-back
/// 5) Deep underwater churn tail
pub fn synthesize_bomb_water_splash(sample_rate: u32) -> Vec<f32> {
    let duration = 1.72;
    let total = (sample_rate as f32 * duration) as usize;
    let mut out = vec![0.0_f32; total];
    let mut rng = LcgRng::new(0xB0BB_591A);

    let mut phase_cav = 0.0_f32;
    let mut lp_plume = 0.0_f32;
    let mut lp_churn = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sample_rate as f32;
        let n = rng.next_bipolar();

        // Layer 1: Heavy bomb cavitation plunge thump (145 Hz -> 38 Hz)
        let cav_freq = 38.0 + 107.0 * (-t * 11.5).exp();
        phase_cav += TAU * cav_freq / sample_rate as f32;
        let cav_env = (t / 0.008).min(1.0) * (-t * 6.8).exp();
        let cavitation = phase_cav.sin() * cav_env * 0.78;

        // Layer 2: Crisp surface-breach slap transient
        let hp = n - hp_prev;
        hp_prev = n * 0.72 + hp_prev * 0.28;
        let slap = hp * (-t * 48.0).exp() * 0.58;

        // Layer 3: Massive surging water-column geyser plume
        let plume_attack = ((t - 0.035).max(0.0) / 0.09).min(1.0);
        let plume_env = if t >= 0.035 {
            plume_attack * (-(t - 0.035) * 2.7).exp()
        } else {
            0.0
        };
        lp_plume += (n - lp_plume) * 0.14;
        let plume = lp_plume * plume_env * 1.15;

        // Layer 4: Delayed cascading whitewater spray rain-back (~0.32s)
        let spray_env = if t >= 0.30 {
            let st = t - 0.30;
            (st / 0.14).min(1.0) * (-st * 2.4).exp()
        } else {
            0.0
        };
        let spray = hp * spray_env * 0.52;

        // Layer 5: Deep underwater churn tail
        lp_churn += (n - lp_churn) * 0.025;
        let churn_env = (t / 0.06).min(1.0) * (-t * 1.85).exp();
        let churn = lp_churn * churn_env * 0.95;

        *sample = soft_clip(cavitation + slap + plume + spray + churn);
    }

    out
}

/// Intense 5-layer naval ordnance detonation SFX for confirmed hits (with secondary magazine
/// explosion + groaning steel hull collapse when `is_sunk` is true).
pub fn synthesize_naval_explosion(sample_rate: u32, is_sunk: bool) -> Vec<f32> {
    let duration = if is_sunk { 2.55 } else { 1.85 };
    let total = (sample_rate as f32 * duration) as usize;
    let mut out = vec![0.0_f32; total];
    let mut rng = LcgRng::new(if is_sunk { 0x5011_4B00 } else { 0xE191_0510 });

    let mut phase_sub1 = 0.0_f32;
    let mut phase_sub2 = 0.0_f32;
    let mut phase_sec = 0.0_f32;
    let mut lp_roar = 0.0_f32;
    let mut lp_debris = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sample_rate as f32;
        let n = rng.next_bipolar();

        // Layer 1: Supersonic shockfront crack
        let crack = n * (-t * 58.0).exp() * 1.35;

        // Layer 2: Dual-oscillator chest-thumping sub-bass shockwave
        let f1 = 24.0 + 141.0 * (-t * 10.0).exp();
        let f2 = 20.0 + 66.0 * (-t * 5.2).exp();
        phase_sub1 += TAU * f1 / sample_rate as f32;
        phase_sub2 += TAU * f2 / sample_rate as f32;
        let sub_env = (t / 0.005).min(1.0) * (-t * 3.2).exp();
        let sub = (phase_sub1.sin() * 0.72 + phase_sub2.sin() * 0.58) * sub_env;

        // Layer 3: Rolling saturated brown-noise fireball roar
        lp_roar += (n - lp_roar) * 0.055;
        let roar_env = (t / 0.018).min(1.0) * (-t * 1.95).exp();
        let roar = (lp_roar * 2.8).tanh() * roar_env * 0.92;

        // Layer 4: Fiery debris crackle + inharmonic steel-plate armor clang
        lp_debris += (n - lp_debris) * 0.24;
        let debris = (n - lp_debris) * (-t * 4.5).exp() * 0.44;
        let steel_env = (-t * 11.5).exp();
        let steel = ((TAU * 412.0 * t).sin() * 0.45
            + (TAU * 689.0 * t).sin() * 0.35
            + (TAU * 1124.0 * t).sin() * 0.20)
            * steel_env
            * 0.38;

        // Layer 5 (Sunk only): Delayed secondary magazine blast (~0.42s) + hull groan
        let secondary = if is_sunk && t >= 0.42 {
            let st = t - 0.42;
            let sf = 22.0 + 115.0 * (-st * 7.5).exp();
            phase_sec += TAU * sf / sample_rate as f32;
            let s_sub = phase_sec.sin() * (-st * 2.1).exp() * 0.95;
            let s_crack = n * (-st * 36.0).exp() * 0.85;
            let s_roar = (lp_roar * 2.4).tanh() * (-st * 1.4).exp() * 0.78;
            let groan = (TAU * (74.0 - 18.0 * st.min(1.5)) * st).sin() * (-st * 1.2).exp() * 0.28;
            s_sub + s_crack + s_roar + groan
        } else {
            0.0
        };

        *sample = soft_clip(crack + sub + roar + debris + steel + secondary);
    }

    out
}

/// Encodes mono floating-point audio samples (`-1.0..=1.0`) into a standard RIFF PCM-16 WAV buffer.
pub fn encode_pcm16_mono_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16_u32.to_le_bytes()); // PCM fmt chunk size
    buf.extend_from_slice(&1_u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    buf.extend_from_slice(&2_u16.to_le_bytes()); // Block align
    buf.extend_from_slice(&16_u16.to_le_bytes()); // Bits per sample
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * i16::MAX as f32) as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_naval_audio_produces_valid_non_silent_wavs() {
        for samples in [
            synthesize_ocean_loop(8_000, 1.0),
            synthesize_peg_click(8_000),
            synthesize_bomb_water_splash(8_000),
            synthesize_naval_explosion(8_000, false),
            synthesize_naval_explosion(8_000, true),
        ] {
            let peak = samples.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));
            assert!(peak > 0.15 && peak <= 1.0, "unexpected peak amplitude: {peak}");

            let wav = encode_pcm16_mono_wav(&samples, 8_000);
            assert_eq!(&wav[0..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(wav.len(), 44 + samples.len() * 2);
        }
    }
}
