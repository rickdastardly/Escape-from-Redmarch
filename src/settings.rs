//! Player settings: graphics, mouse, audio and key bindings. Saved as RON in
//! `saves/settings.ron` and applied live (window mode, resolution, vsync, shadows, post effects,
//! ray tracing, field of view, brightness, volume).

use crate::rtx::RtxState;
use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    audio::{GlobalVolume, Volume},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    prelude::*,
    window::{MonitorSelection, PresentMode, VideoModeSelection, WindowMode},
};
use serde::{Deserialize, Serialize};

const SETTINGS_FILE: &str = "saves/settings.ron";

/// Everything you can bind a key to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Sprint,
    Crouch,
    Jump,
    Interact,
    Inventory,
    Reload,
    FireMode,
    Rifle,
    Pistol,
    Hatchet,
    Pickaxe,
    Holster,
    ModRifle,
    BuildMode,
    BuildRotate,
    Demolish,
    QuickSave,
    QuickLoad,
    Help,
    Secondary,
    Map,
    Tasks,
    // Added 22 Dec.
    LeanLeft,
    LeanRight,
    FreeLook,
    Grenade,
    Smoke,
    Prone,
    Treat,
    CheckMag,
    ZeroUp,
    ZeroDown,
    Light,
    /// Mend or rebuild, in build mode.
    Upgrade,
    Inspect,
    // Medicine, food and drink at the press of a key (quick.rs).
    Quick1,
    Quick2,
    Quick3,
    Quick4,
    MapZoom,
}

impl Action {
    pub const ALL: [Action; 44] = [
        Action::Forward,
        Action::Back,
        Action::Left,
        Action::Right,
        Action::Sprint,
        Action::Crouch,
        Action::Jump,
        Action::Prone,
        Action::LeanLeft,
        Action::LeanRight,
        Action::FreeLook,
        Action::Grenade,
        Action::Smoke,
        Action::Interact,
        Action::Inventory,
        Action::Treat,
        Action::Reload,
        Action::CheckMag,
        Action::Inspect,
        Action::Quick1,
        Action::Quick2,
        Action::Quick3,
        Action::Quick4,
        Action::FireMode,
        Action::ZeroUp,
        Action::ZeroDown,
        Action::Light,
        Action::Rifle,
        Action::Pistol,
        Action::Hatchet,
        Action::Pickaxe,
        Action::Secondary,
        Action::Holster,
        Action::ModRifle,
        Action::BuildMode,
        Action::BuildRotate,
        Action::Demolish,
        Action::Upgrade,
        Action::QuickSave,
        Action::QuickLoad,
        Action::Help,
        Action::Map,
        Action::MapZoom,
        Action::Tasks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::Forward => "Move forward",
            Action::Back => "Move back",
            Action::Left => "Strafe left",
            Action::Right => "Strafe right",
            Action::Sprint => "Sprint",
            Action::Crouch => "Crouch",
            Action::Jump => "Jump",
            Action::Interact => "Interact / search",
            Action::Inventory => "Inventory",
            Action::Reload => "Reload",
            Action::FireMode => "Fire mode",
            Action::Rifle => "Primary weapon",
            Action::Secondary => "Secondary weapon",
            Action::Pistol => "Sidearm",
            Action::Hatchet => "Hatchet",
            Action::Pickaxe => "Pickaxe",
            Action::Holster => "Holster",
            Action::ModRifle => "Modify gun",
            Action::Map => "World map",
            Action::MapZoom => "Mini map zoom",
            Action::Tasks => "Task log",
            Action::BuildMode => "Build mode",
            Action::BuildRotate => "Rotate piece",
            Action::Demolish => "Demolish piece",
            Action::Upgrade => "Mend / rebuild piece",
            Action::QuickSave => "Quick save",
            Action::QuickLoad => "Quick load",
            Action::Help => "Controls help",
            Action::LeanLeft => "Lean left",
            Action::LeanRight => "Lean right",
            Action::FreeLook => "Look around (hold)",
            Action::Grenade => "Frag grenade (hold)",
            Action::Smoke => "Smoke grenade (hold)",
            Action::Prone => "Go prone",
            Action::Treat => "Treat worst wound",
            Action::CheckMag => "Check / clear gun",
            Action::Inspect => "Look over your gun",
            Action::Quick1 => "Quick slot 1",
            Action::Quick2 => "Quick slot 2",
            Action::Quick3 => "Quick slot 3",
            Action::Quick4 => "Quick slot 4",
            Action::ZeroUp => "Sights further",
            Action::ZeroDown => "Sights nearer",
            Action::Light => "Weapon light / laser",
        }
    }

    fn default_key(self) -> KeyCode {
        use KeyCode::*;
        match self {
            Action::Forward => KeyW,
            Action::Back => KeyS,
            Action::Left => KeyA,
            Action::Right => KeyD,
            Action::Sprint => ShiftLeft,
            Action::Crouch => KeyC,
            Action::Jump => Space,
            Action::Interact => KeyE,
            Action::Inventory => Tab,
            Action::Reload => KeyR,
            Action::FireMode => KeyB,
            Action::Rifle => Digit1,
            Action::Pistol => Digit2,
            Action::Hatchet => Digit3,
            Action::Pickaxe => Digit4,
            Action::Secondary => Digit5,
            Action::Holster => KeyH,
            Action::ModRifle => KeyK,
            Action::Map => KeyM,
            Action::MapZoom => KeyZ,
            Action::Tasks => KeyJ,
            Action::BuildMode => KeyG,
            Action::BuildRotate => KeyR,
            Action::Demolish => KeyX,
            Action::Upgrade => KeyU,
            Action::QuickSave => F5,
            Action::QuickLoad => F9,
            Action::Help => F1,
            Action::LeanLeft => KeyQ,
            Action::LeanRight => KeyE,
            Action::FreeLook => AltLeft,
            Action::Grenade => KeyV,
            Action::Smoke => KeyN,
            Action::Prone => KeyX,
            Action::Treat => KeyF,
            Action::CheckMag => KeyT,
            Action::Inspect => KeyI,
            Action::Quick1 => Digit6,
            Action::Quick2 => Digit7,
            Action::Quick3 => Digit8,
            Action::Quick4 => Digit9,
            Action::ZeroUp => PageUp,
            Action::ZeroDown => PageDown,
            Action::Light => KeyL,
        }
    }
}

macro_rules! keys {
    ($($k:ident => $n:literal),* $(,)?) => {
        /// Keys that can be bound, with their display names (also the saved form).
        pub const KEYS: &[(KeyCode, &str)] = &[$((KeyCode::$k, $n)),*];
    };
}

keys! {
    KeyA => "A", KeyB => "B", KeyC => "C", KeyD => "D", KeyE => "E", KeyF => "F", KeyG => "G", KeyH => "H", KeyI => "I",
    KeyJ => "J", KeyK => "K", KeyL => "L", KeyM => "M", KeyN => "N", KeyO => "O", KeyP => "P", KeyQ => "Q", KeyR => "R",
    KeyS => "S", KeyT => "T", KeyU => "U", KeyV => "V", KeyW => "W", KeyX => "X", KeyY => "Y", KeyZ => "Z",
    Digit0 => "0", Digit1 => "1", Digit2 => "2", Digit3 => "3", Digit4 => "4", Digit5 => "5", Digit6 => "6", Digit7 => "7",
    Digit8 => "8", Digit9 => "9",
    F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6", F9 => "F9", F10 => "F10", F11 => "F11",
    Space => "Space", Tab => "Tab", Enter => "Enter", Backspace => "Backspace", CapsLock => "Caps Lock",
    ShiftLeft => "Left Shift", ShiftRight => "Right Shift", ControlLeft => "Left Ctrl", ControlRight => "Right Ctrl",
    AltLeft => "Left Alt", AltRight => "Right Alt",
    ArrowUp => "Up", ArrowDown => "Down", ArrowLeft => "Left", ArrowRight => "Right",
    Backquote => "`", Minus => "-", Equal => "=", BracketLeft => "[", BracketRight => "]", Semicolon => ";", Quote => "'",
    Comma => ",", Period => ".", Slash => "/", Backslash => "\\",
    Insert => "Insert", Delete => "Delete", Home => "Home", End => "End", PageUp => "Page Up", PageDown => "Page Down",
    Numpad0 => "Num 0", Numpad1 => "Num 1", Numpad2 => "Num 2", Numpad3 => "Num 3", Numpad4 => "Num 4", Numpad5 => "Num 5",
    Numpad6 => "Num 6", Numpad7 => "Num 7", Numpad8 => "Num 8", Numpad9 => "Num 9",
}

pub fn key_name(k: KeyCode) -> &'static str {
    KEYS.iter().find(|(c, _)| *c == k).map(|(_, n)| *n).unwrap_or("?")
}

fn key_from_name(n: &str) -> Option<KeyCode> {
    KEYS.iter().find(|(_, s)| *s == n).map(|(c, _)| *c)
}

pub const RESOLUTIONS: [(u32, u32); 5] = [(1280, 720), (1600, 900), (1920, 1080), (2560, 1440), (3840, 2160)];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DisplayMode {
    Windowed,
    Borderless,
    Fullscreen,
}

#[derive(Resource, Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub display: DisplayMode,
    pub resolution: usize,
    pub vsync: bool,
    /// 0 low, 1 medium, 2 high.
    pub shadows: u8,
    /// Temporal anti-aliasing (off: FXAA).
    pub post_high: bool,
    /// 4K texture size: 0 is 1K, 1 is 2K, 2 is full 4K. Read when the textures load.
    pub textures: u8,
    /// Overcast HDRI sky (off: clear procedural sky).
    pub overcast: bool,
    pub ambient_occlusion: bool,
    pub reflections: bool,
    pub volumetric_fog: bool,
    pub rtx: bool,
    pub fov: f32,
    /// Exposure offset in stops; positive is brighter.
    pub brightness: f32,
    pub sensitivity: f32,
    pub volume: f32,
    /// How loud each sort of sound is beside the others, 1 as it comes: guns, your own hands and
    /// feet, the world, voices.
    pub mix: [f32; 4],
    /// Left Ctrl also crouches, whatever Crouch is bound to.
    pub ctrl_crouch: bool,
    /// One press for the sights or a crouch and another to undo it, instead of holding.
    pub toggle_aim: bool,
    pub toggle_crouch: bool,
    /// How good scavs are: 0 easier, 1 normal, 2 harder.
    pub scavs: u8,
    /// Which scavs the mini map marks: 0 none, 1 those you've seen or heard, 2 everyone near.
    pub map_scavs: u8,
    /// How big the mini map is (`minimap::SIZES`; 0 is off), how far in (`minimap::ZOOMS`), whether it's round,
    /// and whether it turns with you.
    pub map_size: u8,
    pub map_zoom: u8,
    pub map_round: bool,
    pub map_turns: bool,
    /// Red marks pointing at whoever hit you.
    pub hit_marks: bool,
    /// Saved as (action, key name).
    binds: Vec<(Action, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            display: DisplayMode::Borderless,
            resolution: 2,
            vsync: true,
            shadows: 2,
            post_high: true,
            textures: 2,
            overcast: true,
            ambient_occlusion: true,
            reflections: true,
            volumetric_fog: true,
            rtx: false,
            fov: 72.0,
            brightness: 0.0,
            sensitivity: 1.0,
            volume: 0.8,
            mix: [1.0; 4],
            ctrl_crouch: true,
            toggle_aim: false,
            toggle_crouch: false,
            scavs: 1,
            map_scavs: 1,
            map_size: 2,
            map_zoom: 1,
            map_round: true,
            map_turns: true,
            hit_marks: true,
            binds: Vec::new(),
        }
    }
}

/// The names of the graphics presets, cheapest first.
pub const PRESETS: [&str; 4] = ["Low", "Medium", "High", "Ultra"];

impl Settings {
    /// Set everything that costs frame rate in one go.
    pub fn use_preset(&mut self, i: usize) {
        self.shadows = [0, 1, 2, 2][i];
        self.textures = [0, 1, 1, 2][i];
        self.post_high = i > 0;
        self.ambient_occlusion = i > 0;
        self.reflections = i > 1;
        self.volumetric_fog = i > 1;
        self.rtx = false;
    }

    /// Which preset this is, if it's one of them.
    pub fn preset(&self) -> Option<usize> {
        let key = |s: &Settings| (s.shadows, s.textures, s.post_high, s.ambient_occlusion, s.reflections, s.volumetric_fog, s.rtx);
        (0..PRESETS.len()).find(|i| {
            let mut s = self.clone();
            s.use_preset(*i);
            key(&s) == key(self)
        })
    }
}

/// Current key for each action.
#[derive(Resource, Clone)]
pub struct Binds(pub Vec<(Action, KeyCode)>);

impl Binds {
    pub fn key(&self, a: Action) -> KeyCode {
        self.0.iter().find(|(x, _)| *x == a).map(|(_, k)| *k).unwrap_or(a.default_key())
    }
    pub fn pressed(&self, keys: &ButtonInput<KeyCode>, a: Action) -> bool {
        keys.pressed(self.key(a))
    }
    pub fn just_pressed(&self, keys: &ButtonInput<KeyCode>, a: Action) -> bool {
        keys.just_pressed(self.key(a))
    }
    pub fn defaults() -> Self {
        Binds(Action::ALL.iter().map(|a| (*a, a.default_key())).collect())
    }
    /// Bind `a` to `k`; whatever had `k` before swaps to `a`'s old key.
    pub fn set(&mut self, a: Action, k: KeyCode) {
        let old = self.key(a);
        for (x, key) in self.0.iter_mut() {
            if *key == k && *x != a {
                *key = old;
            }
            if *x == a {
                *key = k;
            }
        }
    }
}

impl Settings {
    pub fn load() -> (Settings, Binds) {
        let s: Settings = std::fs::read_to_string(SETTINGS_FILE).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default();
        let mut binds = Binds::defaults();
        for (a, n) in &s.binds {
            // M was the rifle bench before the world map took it (demo build 13).
            if *a == Action::ModRifle && n == "M" {
                continue;
            }
            if let Some(k) = key_from_name(n) {
                binds.set(*a, k);
            }
        }
        (s, binds)
    }

    pub fn save(&self, binds: &Binds) {
        let mut s = self.clone();
        s.binds = binds.0.iter().map(|(a, k)| (*a, key_name(*k).to_string())).collect();
        let _ = std::fs::create_dir_all("saves");
        if let Ok(t) = ron::ser::to_string_pretty(&s, ron::ser::PrettyConfig::default()) {
            if let Err(e) = std::fs::write(SETTINGS_FILE, t) {
                warn!("couldn't save settings: {e}");
            }
        }
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let (mut s, b) = Settings::load();
        // Ray tracing is grainy until it has a denoiser, so it never comes back on by itself
        // from a saved settings file: it is on for this session only, or with HOLDOUT_RTX=1.
        s.rtx = std::env::var("HOLDOUT_RTX").is_ok_and(|v| v == "1");
        // Test renders on a software renderer: HOLDOUT_TEXTURES=0 loads the 4K sets at 1K.
        if let Some(t) = std::env::var("HOLDOUT_TEXTURES").ok().and_then(|v| v.parse().ok()) {
            s.textures = t;
        }
        app.insert_resource(s).insert_resource(b).add_systems(Update, apply.run_if(resource_changed::<Settings>));
    }
}

/// Push settings into the window, lights, camera and audio whenever they change.
#[allow(clippy::too_many_arguments)]
fn apply(
    s: Res<Settings>,
    mut commands: Commands,
    mut windows: Query<&mut Window>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    suns: Query<Entity, With<crate::sky::Celestial>>,
    cams: Query<Entity, With<crate::player::PlayerCamera>>,
    mut rtx: ResMut<RtxState>,
    mut volume: ResMut<GlobalVolume>,
    showcase: Option<Res<crate::showcase::Showcase>>,
) {
    if showcase.is_none() {
        for mut w in &mut windows {
            let (rw, rh) = RESOLUTIONS[s.resolution.min(RESOLUTIONS.len() - 1)];
            w.mode = match s.display {
                DisplayMode::Windowed => WindowMode::Windowed,
                DisplayMode::Borderless => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
                DisplayMode::Fullscreen => WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current),
            };
            if s.display == DisplayMode::Windowed && !crate::trailer::wide() {
                w.resolution.set(rw as f32, rh as f32);
            }
            w.present_mode = if s.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        }
    }
    let (size, far) = [(1024, 60.0), (2048, 100.0), (4096, 150.0)][s.shadows.min(2) as usize];
    // (Filming on a slow machine can ask for a smaller one.)
    shadow_map.size = std::env::var("HOLDOUT_SHADOW_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(size);
    for e in &suns {
        commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if s.shadows == 0 { 2 } else { 4 }, minimum_distance: 0.1, first_cascade_far_bound: 9.0, maximum_distance: far, overlap_proportion: 0.25 }.build());
    }
    for e in &cams {
        if s.post_high {
            commands.entity(e).remove::<Fxaa>().insert(TemporalAntiAliasing::default());
        } else {
            commands.entity(e).remove::<TemporalAntiAliasing>().insert(Fxaa::default());
        }
    }
    let want_rtx = s.rtx && rtx.supported && cfg!(feature = "rtx");
    if rtx.enabled != want_rtx {
        rtx.enabled = want_rtx;
    }
    volume.volume = Volume::Linear(s.volume);
}
