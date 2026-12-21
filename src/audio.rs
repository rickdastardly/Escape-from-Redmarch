//! Sound. Every sound is synthesised at startup (no audio files yet), so the game has a
//! believable soundscape until recorded samples replace these: swap a handle in `Sounds`.
//!
//! * Your own shots are loud and dry; other shots are placed in 3D, get quieter with distance
//!   and, past about 70 m, switch to a muffled far-away crack with a long forest echo.
//! * Footsteps follow the head bob, softer when crouched, louder when sprinting, splashy in water.
//! * Wind is always there, crickets come out at night.

use crate::{
    ai::Scav,
    physics::Colliders,
    player::{Player, PlayerCamera},
    sky::DayClock,
    terrain::Terrain,
    weapons::{Gunshot, HandKind, Hands, Surface},
};
use bevy::{
    audio::{AudioSource, PlaybackMode, SpatialListener, Volume},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::TAU;

const RATE: u32 = 44_100;

/// A one-off sound effect requested by gameplay code.
#[derive(Message, Clone, Copy)]
pub struct Sfx {
    pub kind: SfxKind,
    /// World position, or None for sounds that come from the player.
    pub at: Option<Vec3>,
}

#[derive(Clone, Copy)]
pub enum SfxKind {
    DryFire,
    Reload(HandKind),
    Hit(Surface),
    Swing,
    Build,
    Hurt,
    /// Rummaging through a container while searching it.
    Rummage,
    /// Picking an item up in the inventory, and putting it down.
    ItemPick,
    ItemPlace,
}

#[derive(Resource)]
pub struct Sounds {
    rifle: Handle<AudioSource>,
    pistol: Handle<AudioSource>,
    shotgun: Handle<AudioSource>,
    /// The VSS: a heavy thump and the action cycling, no crack.
    suppressed: Handle<AudioSource>,
    far_shot: Handle<AudioSource>,
    dry: Handle<AudioSource>,
    reload_rifle: Handle<AudioSource>,
    reload_pistol: Handle<AudioSource>,
    /// Recorded footsteps (Kenney "Impact Sounds", CC0), by surface.
    steps_grass: Vec<Handle<AudioSource>>,
    steps_litter: Vec<Handle<AudioSource>>,
    steps_stone: Vec<Handle<AudioSource>>,
    steps_wood: Vec<Handle<AudioSource>>,
    /// Recorded body hits (Kenney, CC0).
    body_hit: Vec<Handle<AudioSource>>,
    crack: Handle<AudioSource>,
    splash: Handle<AudioSource>,
    hit_wood: Handle<AudioSource>,
    hit_stone: Handle<AudioSource>,
    hit_dirt: Handle<AudioSource>,
    hit_flesh: Handle<AudioSource>,
    swing: Handle<AudioSource>,
    build: Handle<AudioSource>,
}

#[derive(Component)]
struct Ambience(AmbienceKind);

#[derive(Clone, Copy, PartialEq)]
enum AmbienceKind {
    Wind,
    Crickets,
}

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sfx>()
            .add_systems(Startup, setup_sounds)
            .add_systems(Update, (add_listener, gunshots, effects, footsteps, scav_footsteps, ambience));
    }
}

// ---------------------------------------------------------------------------------------------
// Synthesis helpers

struct Synth {
    rng: StdRng,
}

impl Synth {
    fn noise(&mut self) -> f32 {
        self.rng.random_range(-1.0..1.0)
    }
    fn buf(secs: f32) -> Vec<f32> {
        vec![0.0; (secs * RATE as f32) as usize]
    }
}

/// One-pole low-pass filter, in place.
fn lowpass(x: &mut [f32], cutoff: f32) {
    let a = 1.0 - (-TAU * cutoff / RATE as f32).exp();
    let mut y = 0.0;
    for s in x.iter_mut() {
        y += a * (*s - y);
        *s = y;
    }
}

/// One-pole high-pass filter, in place.
fn highpass(x: &mut [f32], cutoff: f32) {
    let mut lp = x.to_vec();
    lowpass(&mut lp, cutoff);
    for (s, l) in x.iter_mut().zip(lp) {
        *s -= l;
    }
}

fn t(i: usize) -> f32 {
    i as f32 / RATE as f32
}

/// Add `src`, delayed and scaled, into `dst`: a cheap early reflection.
fn echo(dst: &mut [f32], src: &[f32], delay: f32, gain: f32) {
    let off = (delay * RATE as f32) as usize;
    for (i, s) in src.iter().enumerate() {
        if let Some(d) = dst.get_mut(i + off) {
            *d += s * gain;
        }
    }
}

fn normalize(x: &mut [f32], peak: f32) {
    let m = x.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-6);
    for s in x.iter_mut() {
        *s = (*s / m * peak * 1.4).tanh() / 1.4f32.tanh();
    }
}

/// A gunshot: a sharp supersonic crack, a chesty muzzle blast, and the forest throwing it back.
/// A gunshot as heard in a forest: an instant, saturated muzzle blast (crack, body and a low
/// boom), the action cycling, then dense diffuse reverb off the trees, a couple of discrete
/// reflections from the treeline and a late echo back from the valley side. `far` shots lose
/// the highs and arrive mostly as reverb.
fn gunshot(sy: &mut Synth, body_hz: f32, blast_decay: f32, tail: f32, far: bool) -> Vec<f32> {
    let mut x = Synth::buf(tail + 1.4);
    let mut blast = Synth::buf(0.35);
    for (i, s) in blast.iter_mut().enumerate() {
        let tt = t(i);
        let attack = (tt / 0.0002).min(1.0);
        let n = sy.noise();
        let crack = n * (-tt / 0.0015).exp() * 1.6;
        let body = n * (-tt / blast_decay).exp();
        let boom = (TAU * body_hz * tt * (1.0 - tt * 2.0)).sin() * (-tt / (blast_decay * 3.0)).exp() * 1.4;
        *s = attack * (crack + body * 0.9 + boom);
    }
    lowpass(&mut blast, if far { 700.0 } else { 9_000.0 });
    highpass(&mut blast, 35.0);
    // Real recordings are clipped and compressed: that's most of the "punch".
    for s in blast.iter_mut() {
        *s = (*s * 2.4).tanh();
    }
    if !far {
        // Bolt carrier slamming home.
        click(&mut blast, sy, 0.028, 1_800.0, 0.02, 0.18);
        click(&mut blast, sy, 0.045, 3_200.0, 0.012, 0.1);
    }
    let dry = if far { 0.35 } else { 1.0 };
    for (d, s) in x.iter_mut().zip(blast.iter()) {
        *d += s * dry;
    }
    // Dense diffuse reverb from the forest: hundreds of random, decaying reflections.
    let src: Vec<f32> = blast.iter().take((0.12 * RATE as f32) as usize).copied().collect();
    let mut rev = Synth::buf(tail + 0.2);
    for _ in 0..420 {
        let d = 0.012 + sy.rng.random::<f32>().powf(1.7) * tail * 0.9;
        let g = (-d / (tail * 0.22)).exp() * sy.noise() * 0.085;
        echo(&mut rev, &src, d, g);
    }
    lowpass(&mut rev, if far { 600.0 } else { 2_400.0 });
    echo(&mut x, &rev, 0.0, if far { 1.6 } else { 1.0 });
    // Discrete reflections: treeline, hillside, and the far side of the valley.
    let mut refl = blast.clone();
    lowpass(&mut refl, 1_100.0);
    for (delay, g) in [(0.16, 0.28), (0.34, 0.18), (0.62, 0.1), (1.1, 0.09)] {
        echo(&mut x, &refl, delay, g * if far { 1.5 } else { 1.0 });
    }
    normalize(&mut x, 0.95);
    x
}

/// The supersonic crack of a bullet passing close by.
fn bullet_crack(sy: &mut Synth) -> Vec<f32> {
    let mut x = Synth::buf(0.25);
    for (i, s) in x.iter_mut().enumerate() {
        let tt = t(i);
        // N-wave: a sharp overpressure then underpressure, then a little snap of noise.
        let n_wave = if tt < 0.0004 { 1.0 - tt / 0.0002 } else { 0.0 };
        *s = n_wave + sy.noise() * (-tt / 0.004).exp() * 0.5 + sy.noise() * (-tt / 0.06).exp() * 0.06;
    }
    highpass(&mut x, 400.0);
    normalize(&mut x, 0.9);
    x
}

fn click(x: &mut [f32], sy: &mut Synth, at: f32, hz: f32, len: f32, gain: f32) {
    let start = (at * RATE as f32) as usize;
    for i in 0..(len * RATE as f32) as usize {
        let tt = t(i);
        if let Some(s) = x.get_mut(start + i) {
            *s += ((TAU * hz * tt).sin() * 0.6 + sy.noise() * 0.5) * (-tt / (len * 0.25)).exp() * gain;
        }
    }
}

/// Magazine out, magazine in, charging handle: timed to the gun's reload length.
fn reload(sy: &mut Synth, secs: f32) -> Vec<f32> {
    let mut x = Synth::buf(secs + 0.2);
    click(&mut x, sy, 0.08, 2_300.0, 0.03, 0.7);
    click(&mut x, sy, 0.12, 900.0, 0.06, 0.5);
    click(&mut x, sy, secs * 0.55, 1_700.0, 0.05, 0.9);
    click(&mut x, sy, secs * 0.55 + 0.03, 600.0, 0.08, 0.7);
    click(&mut x, sy, secs * 0.82, 2_800.0, 0.04, 0.8);
    click(&mut x, sy, secs * 0.82 + 0.09, 1_900.0, 0.05, 1.0);
    highpass(&mut x, 250.0);
    normalize(&mut x, 0.6);
    x
}

/// A boot on forest floor: a heel thud and a toe scuff, with twigs and needles crunching.
fn footstep(sy: &mut Synth) -> Vec<f32> {
    let mut x = Synth::buf(0.22);
    let toe = sy.rng.random_range(0.05..0.08);
    for (i, s) in x.iter_mut().enumerate() {
        let tt = t(i);
        let heel = (-tt / 0.018).exp();
        let scuff = if tt > toe { (-(tt - toe) / 0.03).exp() * 0.7 } else { 0.0 };
        let crunch = if sy.rng.random::<f32>() < 0.02 { sy.noise() * 2.0 } else { 0.0 };
        *s = sy.noise() * (heel + scuff) + crunch * (heel + scuff);
    }
    lowpass(&mut x, sy.rng.random_range(1_800.0..3_000.0));
    highpass(&mut x, 120.0);
    normalize(&mut x, 0.5);
    x
}

fn splash(sy: &mut Synth) -> Vec<f32> {
    let mut x = Synth::buf(0.45);
    for (i, s) in x.iter_mut().enumerate() {
        let tt = t(i);
        let bubbles = (TAU * (300.0 + 900.0 * (-tt * 8.0).exp()) * tt).sin() * 0.3;
        *s = (sy.noise() + bubbles) * (-tt / 0.12).exp() * (tt / 0.01).min(1.0);
    }
    lowpass(&mut x, 2_500.0);
    highpass(&mut x, 200.0);
    normalize(&mut x, 0.45);
    x
}

/// An impact: a resonant knock (wood, stone) or a dull thump (dirt, flesh).
fn impact(sy: &mut Synth, hz: &[f32], decay: f32, noise: f32, lp: f32) -> Vec<f32> {
    let mut x = Synth::buf(decay * 6.0 + 0.05);
    for (i, s) in x.iter_mut().enumerate() {
        let tt = t(i);
        let tone: f32 = hz.iter().map(|h| (TAU * h * tt).sin()).sum::<f32>() / hz.len().max(1) as f32;
        *s = (tone + sy.noise() * noise) * (-tt / decay).exp();
    }
    lowpass(&mut x, lp);
    normalize(&mut x, 0.7);
    x
}

fn swoosh(sy: &mut Synth) -> Vec<f32> {
    let mut x = Synth::buf(0.3);
    for (i, s) in x.iter_mut().enumerate() {
        let tt = t(i) / 0.3;
        *s = sy.noise() * (tt * std::f32::consts::PI).sin().powi(2);
    }
    lowpass(&mut x, 1_400.0);
    highpass(&mut x, 300.0);
    normalize(&mut x, 0.3);
    x
}

/// Seamless wind loop: brown noise with slow gusts.
fn wind(sy: &mut Synth) -> Vec<f32> {
    let secs = 12.0;
    let mut x = Synth::buf(secs);
    let mut b = 0.0;
    for (i, s) in x.iter_mut().enumerate() {
        b = (b + sy.noise() * 0.02) * 0.998;
        // Gust rhythm made of whole cycles per loop so the ends meet.
        let p = t(i) / secs * TAU;
        let gust = 0.55 + 0.25 * (p * 2.0).sin() + 0.2 * (p * 5.0 + 1.3).sin();
        *s = b * gust;
    }
    lowpass(&mut x, 700.0);
    crossfade_loop(&mut x, 0.5);
    normalize(&mut x, 0.6);
    x
}

/// Night insects: a few crickets chirping at slightly different rates.
fn crickets(sy: &mut Synth) -> Vec<f32> {
    let secs = 6.0;
    let mut x = Synth::buf(secs);
    for c in 0..4 {
        let hz = sy.rng.random_range(4_200.0..5_200.0);
        let rate = (secs * sy.rng.random_range(1.2..2.2f32)).round() / secs;
        let gain = sy.rng.random_range(0.2..0.5);
        let phase = sy.rng.random_range(0.0..1.0);
        for (i, s) in x.iter_mut().enumerate() {
            let tt = t(i);
            let cyc = (tt * rate + phase).fract();
            // Each chirp is three quick pulses.
            let pulse = if cyc < 0.12 { ((cyc / 0.04) * std::f32::consts::PI).sin().max(0.0) } else { 0.0 };
            *s += (TAU * hz * tt + c as f32).sin() * pulse * gain;
        }
    }
    normalize(&mut x, 0.4);
    x
}

/// Blend the last `secs` of a loop into its start so it repeats without a click.
fn crossfade_loop(x: &mut Vec<f32>, secs: f32) {
    let n = (secs * RATE as f32) as usize;
    let len = x.len();
    if len <= 2 * n {
        return;
    }
    for i in 0..n {
        let a = i as f32 / n as f32;
        x[i] = x[i] * a + x[len - n + i] * (1.0 - a);
    }
    x.truncate(len - n);
}

/// Encode mono f32 samples as a 16-bit PCM WAV file in memory.
fn wav(samples: &[f32]) -> AudioSource {
    let data_len = samples.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    AudioSource { bytes: b.into() }
}

macro_rules! wavs {
    ($($f:literal),*) => { &[$(include_bytes!(concat!("../assets/sounds/", $f, ".wav")).as_slice()),*] };
}
const STEPS_GRASS: &[&[u8]] = wavs!("footstep_grass_000", "footstep_grass_001", "footstep_grass_002", "footstep_grass_003", "footstep_grass_004");
// Needle litter and dry ground: the crunchier "snow" set reads as twigs and needles.
const STEPS_LITTER: &[&[u8]] = wavs!("footstep_snow_000", "footstep_snow_001", "footstep_snow_002", "footstep_snow_003", "footstep_snow_004");
const STEPS_STONE: &[&[u8]] = wavs!("footstep_concrete_000", "footstep_concrete_001", "footstep_concrete_002", "footstep_concrete_003", "footstep_concrete_004");
const STEPS_WOOD: &[&[u8]] = wavs!("footstep_wood_000", "footstep_wood_001", "footstep_wood_002", "footstep_wood_003", "footstep_wood_004");
const BODY_HITS: &[&[u8]] = wavs!("impactPunch_heavy_000", "impactPunch_heavy_001", "impactPunch_heavy_002", "impactPunch_heavy_003", "impactPunch_heavy_004");

fn setup_sounds(mut commands: Commands, mut sources: ResMut<Assets<AudioSource>>) {
    let mut sy = Synth { rng: StdRng::seed_from_u64(77) };
    let mut rec = |set: &[&'static [u8]]| -> Vec<Handle<AudioSource>> { set.iter().map(|b| sources.add(AudioSource { bytes: (*b).into() })).collect() };
    let (steps_grass, steps_litter, steps_stone, steps_wood, body_hit) = (rec(STEPS_GRASS), rec(STEPS_LITTER), rec(STEPS_STONE), rec(STEPS_WOOD), rec(BODY_HITS));
    let mut add = |x: Vec<f32>| sources.add(wav(&x));
    let sounds = Sounds {
        rifle: add(gunshot(&mut sy, 70.0, 0.05, 1.6, false)),
        pistol: add(gunshot(&mut sy, 110.0, 0.03, 1.0, false)),
        shotgun: add(gunshot(&mut sy, 52.0, 0.08, 2.0, false)),
        suppressed: add(gunshot(&mut sy, 95.0, 0.018, 0.35, true)),
        far_shot: add(gunshot(&mut sy, 55.0, 0.09, 2.4, true)),
        dry: add({
            let mut x = Synth::buf(0.1);
            click(&mut x, &mut sy, 0.0, 3_000.0, 0.02, 1.0);
            click(&mut x, &mut sy, 0.02, 1_500.0, 0.03, 0.6);
            normalize(&mut x, 0.5);
            x
        }),
        reload_rifle: add(reload(&mut sy, 2.6)),
        reload_pistol: add(reload(&mut sy, 1.8)),
        steps_grass,
        steps_litter,
        steps_stone,
        steps_wood,
        body_hit,
        crack: add(bullet_crack(&mut sy)),
        splash: add(splash(&mut sy)),
        hit_wood: add(impact(&mut sy, &[190.0, 410.0], 0.05, 0.6, 3_000.0)),
        hit_stone: add(impact(&mut sy, &[1_250.0, 2_130.0, 3_400.0], 0.04, 0.4, 9_000.0)),
        hit_dirt: add(impact(&mut sy, &[90.0], 0.03, 1.0, 1_200.0)),
        hit_flesh: add(impact(&mut sy, &[70.0, 140.0], 0.04, 0.8, 900.0)),
        swing: add(swoosh(&mut sy)),
        build: add(impact(&mut sy, &[150.0, 330.0, 520.0], 0.07, 0.5, 2_500.0)),
    };
    let wind_h = add(wind(&mut sy));
    let crickets_h = add(crickets(&mut sy));
    commands.spawn((Name::new("Wind"), Ambience(AmbienceKind::Wind), AudioPlayer(wind_h), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.35))));
    commands.spawn((Name::new("Crickets"), Ambience(AmbienceKind::Crickets), AudioPlayer(crickets_h), PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0))));
    commands.insert_resource(sounds);
}

// ---------------------------------------------------------------------------------------------
// Playback

/// Ears on the player's head.
fn add_listener(mut commands: Commands, cam: Query<Entity, Added<PlayerCamera>>) {
    for e in &cam {
        commands.entity(e).insert(SpatialListener::new(0.3));
    }
}

/// Play a sound. Sounds with a position are placed one metre from the listener in the true
/// direction, so they pan correctly, and get their loudness from our own distance curve
/// (rodio's built-in inverse-square falloff is far too steep for gunfire across a valley).
fn play(commands: &mut Commands, h: &Handle<AudioSource>, at: Option<Vec3>, ear: Option<&GlobalTransform>, volume: f32, speed: f32) {
    let mut settings = PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(volume), speed, ..default() };
    let mut tr = Transform::default();
    if let (Some(p), Some(ear)) = (at, ear) {
        let dir = (p - ear.translation()).normalize_or_zero();
        tr.translation = ear.translation() + dir;
        settings.spatial = true;
    }
    commands.spawn((AudioPlayer(h.clone()), settings, tr));
}

fn gunshots(
    mut commands: Commands,
    sounds: Option<Res<Sounds>>,
    mut shots: MessageReader<Gunshot>,
    hands: Res<Hands>,
    ear: Query<&GlobalTransform, With<SpatialListener>>,
    mut rng: Local<Option<StdRng>>,
) {
    let Some(s) = sounds else { return };
    let rng = rng.get_or_insert_with(|| StdRng::seed_from_u64(5));
    let ear = ear.single().ok();
    for shot in shots.read() {
        let speed = rng.random_range(0.95..1.05);
        if shot.by_player {
            // 5.45 sounds sharper than 7.62, the short AKS-74U sharper still.
            let (h, vol, pitch) = match hands.kind {
                k if k.is_handgun() => (&s.pistol, 0.9, 1.0),
                HandKind::Mr133 => (&s.shotgun, 1.0, 1.0),
                HandKind::Vss => (&s.suppressed, 0.55, 1.0),
                HandKind::Ak74m => (&s.rifle, 0.9, 1.07),
                HandKind::Aks74u => (&s.rifle, 0.95, 1.12),
                _ => (&s.rifle, 0.9, 1.0),
            };
            play(&mut commands, h, None, None, vol, speed * pitch);
        } else {
            let d = ear.map(|e| e.translation().distance(shot.pos)).unwrap_or(50.0);
            let vol = 1.1 / (1.0 + d / 22.0);
            let h = if d > 70.0 { &s.far_shot } else { &s.rifle };
            play(&mut commands, h, Some(shot.pos), ear, vol, speed);
            if let Some(c) = shot.crack {
                play(&mut commands, &s.crack, Some(c), ear, 0.8, rng.random_range(0.9..1.1));
            }
        }
    }
}

fn effects(mut commands: Commands, sounds: Option<Res<Sounds>>, mut sfx: MessageReader<Sfx>, ear: Query<&GlobalTransform, With<SpatialListener>>, mut rng: Local<Option<StdRng>>) {
    let Some(s) = sounds else { return };
    let rng = rng.get_or_insert_with(|| StdRng::seed_from_u64(9));
    let ear = ear.single().ok();
    for e in sfx.read() {
        let (h, vol) = match e.kind {
            SfxKind::DryFire => (&s.dry, 0.6),
            SfxKind::Reload(k) if k.is_handgun() || k == HandKind::Mr133 => (&s.reload_pistol, 0.6),
            SfxKind::Reload(_) => (&s.reload_rifle, 0.6),
            SfxKind::Hit(Surface::Wood) => (&s.hit_wood, 0.8),
            SfxKind::Hit(Surface::Stone) => (&s.hit_stone, 0.6),
            SfxKind::Hit(Surface::Dirt) => (&s.hit_dirt, 0.6),
            SfxKind::Hit(Surface::Flesh) => (&s.hit_flesh, 0.8),
            SfxKind::Swing => (&s.swing, 0.5),
            SfxKind::Build => (&s.build, 0.8),
            SfxKind::Hurt => (&s.body_hit[rng.random_range(0..s.body_hit.len())], 1.0),
            SfxKind::Rummage => (&s.steps_litter[rng.random_range(0..s.steps_litter.len())], 0.3),
            SfxKind::ItemPick => (&s.steps_litter[rng.random_range(0..s.steps_litter.len())], 0.16),
            SfxKind::ItemPlace => (&s.steps_wood[rng.random_range(0..s.steps_wood.len())], 0.12),
        };
        let dist_vol = match (e.at, ear) {
            (Some(p), Some(ear)) => 1.0 / (1.0 + ear.translation().distance(p) / 8.0),
            _ => 1.0,
        };
        play(&mut commands, h, e.at, ear, vol * dist_vol, rng.random_range(0.92..1.08));
    }
}

/// What's underfoot, for footstep sounds.
fn step_set<'a>(s: &'a Sounds, pos: Vec3, terrain: &Terrain, colliders: &Colliders) -> &'a [Handle<AudioSource>] {
    let ground = terrain.height(pos.x, pos.z);
    if crate::street::in_street(pos.x, pos.z, 0.0) {
        return &s.steps_stone;
    }
    if colliders.floor_under(pos + Vec3::Y * 0.2, 0.3, 0.5).is_some_and(|top| top > ground + 0.1) {
        return &s.steps_wood;
    }
    if terrain.normal(pos.x, pos.z).y < 0.8 {
        return &s.steps_stone;
    }
    if terrain.forest(pos.x, pos.z) > 0.45 { &s.steps_litter } else { &s.steps_grass }
}

/// A step each time the head bob passes the bottom of its cycle.
#[allow(clippy::too_many_arguments)]
fn footsteps(
    mut commands: Commands,
    sounds: Option<Res<Sounds>>,
    q: Query<(&Player, &Transform)>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    mut last: Local<i64>,
    mut rng: Local<Option<StdRng>>,
) {
    let (Some(s), Ok((p, tr))) = (sounds, q.single()) else { return };
    let rng = rng.get_or_insert_with(|| StdRng::seed_from_u64(3));
    let step = (p.bob / std::f32::consts::PI).floor() as i64;
    if step == *last {
        return;
    }
    *last = step;
    if !p.grounded || p.moving < 0.1 {
        return;
    }
    let wet = tr.translation.y < terrain.water_at(tr.translation.x, tr.translation.z) + 0.05;
    let set = step_set(&s, tr.translation, &terrain, &colliders);
    let h = if wet { &s.splash } else { &set[rng.random_range(0..set.len())] };
    let vol = if p.crouch > 0.5 { 0.18 } else if p.sprinting { 0.7 } else { 0.42 };
    play(&mut commands, h, None, None, vol, rng.random_range(0.9..1.08));
}

/// Scavs' footsteps, placed in 3D, so you can hear someone coming through the trees.
#[allow(clippy::too_many_arguments)]
fn scav_footsteps(
    mut commands: Commands,
    sounds: Option<Res<Sounds>>,
    scavs: Query<(Entity, &Transform, &Scav)>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    ear: Query<&GlobalTransform, With<SpatialListener>>,
    mut last: Local<bevy::platform::collections::HashMap<Entity, i64>>,
    mut rng: Local<Option<StdRng>>,
) {
    let Some(s) = sounds else { return };
    let Ok(ear) = ear.single() else { return };
    let rng = rng.get_or_insert_with(|| StdRng::seed_from_u64(31));
    for (e, tr, sc) in &scavs {
        if sc.dead {
            continue;
        }
        // `walk` advances 3.2 per metre: about a step every 0.75 m at a walk.
        let step = (sc.walk / 2.4).floor() as i64;
        let prev = last.insert(e, step);
        if prev.is_none_or(|p| p == step) || sc.speed < 0.3 {
            continue;
        }
        let d = ear.translation().distance(tr.translation);
        if d > 45.0 {
            continue;
        }
        let set = step_set(&s, tr.translation, &terrain, &colliders);
        let loud = if sc.speed > 2.6 { 0.9 } else { 0.5 };
        let vol = loud / (1.0 + d / 5.0);
        play(&mut commands, &set[rng.random_range(0..set.len())], Some(tr.translation), Some(ear), vol, rng.random_range(0.92..1.06));
    }
}

/// Fade crickets in at night; wind is a little stronger at night too.
fn ambience(clock: Res<DayClock>, mut q: Query<(&Ambience, &mut AudioSink)>) {
    let night = if clock.is_night() { 1.0 } else { 0.0 };
    for (a, mut sink) in &mut q {
        let want = match a.0 {
            AmbienceKind::Wind => 0.3 + 0.1 * night,
            AmbienceKind::Crickets => 0.25 * night,
        };
        let cur = sink.volume().to_linear();
        sink.set_volume(Volume::Linear(cur + (want - cur) * 0.02));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, x: &[f32]) {
        assert!(!x.is_empty(), "{name} is empty");
        assert!(x.iter().all(|s| s.is_finite()), "{name} has NaN or inf");
        let peak = x.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.05 && peak <= 1.0, "{name} peak {peak}");
    }

    #[test]
    fn synthesised_sounds_are_sane() {
        let mut sy = Synth { rng: StdRng::seed_from_u64(1) };
        check("rifle", &gunshot(&mut sy, 70.0, 0.05, 1.6, false));
        check("far", &gunshot(&mut sy, 55.0, 0.09, 2.4, true));
        check("reload", &reload(&mut sy, 2.6));
        check("step", &footstep(&mut sy));
        check("splash", &splash(&mut sy));
        check("wood", &impact(&mut sy, &[190.0, 410.0], 0.05, 0.6, 3_000.0));
        check("swoosh", &swoosh(&mut sy));
        check("wind", &wind(&mut sy));
        check("crickets", &crickets(&mut sy));
        let w = wav(&footstep(&mut sy));
        assert_eq!(&w.bytes[0..4], b"RIFF");
    }
}
