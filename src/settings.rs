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
    // Added 23 Dec.
    Quick5,
    CheckChamber,
    /// Tapped, silent or loud; held, the wheel sets anything between.
    Quiet,
    /// Slip your pack off.
    DropPack,
    // Added 26 Dec.
    Goggles,
    Glasses,
    // Added 29 Dec.
    /// Hold the gun out over what you're behind, or round it with a lean key.
    BlindFire,
    // Added 30 Dec.
    /// The list of ways out, in an online raid.
    WaysOut,
    /// Everything the screen leaves out, for a few seconds (quiet.rs).
    Glance,
}

/// What an action is bound to when it isn't bound to anything (no keyboard has this key).
pub const NONE: KeyCode = KeyCode::Abort;

impl Action {
    pub const ALL: [Action; 53] = [
        Action::Forward,
        Action::Back,
        Action::Left,
        Action::Right,
        Action::Sprint,
        Action::Crouch,
        Action::Jump,
        Action::Prone,
        Action::Quiet,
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
        Action::CheckChamber,
        Action::Inspect,
        Action::DropPack,
        Action::FireMode,
        Action::BlindFire,
        Action::ZeroUp,
        Action::ZeroDown,
        Action::Light,
        Action::Goggles,
        Action::Glasses,
        Action::WaysOut,
        Action::Rifle,
        Action::Secondary,
        Action::Pistol,
        Action::Quick1,
        Action::Quick2,
        Action::Quick3,
        Action::Quick4,
        Action::Quick5,
        Action::Hatchet,
        Action::Pickaxe,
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
        Action::Glance,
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
            Action::Demolish => "Take down a piece",
            Action::Upgrade => "Mend or upgrade a piece",
            Action::QuickSave => "Quick save",
            Action::QuickLoad => "Quick load",
            Action::Help => "Controls help",
            Action::LeanLeft => "Lean left",
            Action::LeanRight => "Lean right",
            Action::FreeLook => "Look around (hold)",
            Action::Grenade => "Frag grenade (hold)",
            Action::Smoke => "Smoke grenade (hold)",
            Action::Prone => "Go prone",
            Action::Quiet => "Silent / loud walk",
            Action::Treat => "Treat worst wound (hold to choose)",
            Action::CheckMag => "Check magazine / clear jam",
            Action::CheckChamber => "Check chamber",
            Action::Inspect => "Look over your gun",
            Action::DropPack => "Drop your backpack",
            Action::Quick1 => "Slot 4",
            Action::Quick2 => "Slot 5",
            Action::Quick3 => "Slot 6",
            Action::Quick4 => "Slot 7",
            Action::Quick5 => "Slot 8",
            Action::ZeroUp => "Sights further",
            Action::ZeroDown => "Sights nearer",
            Action::Light => "Weapon light / laser",
            Action::Goggles => "Night goggles, up or down",
            Action::Glasses => "Field glasses (hold)",
            Action::BlindFire => "Fire blind (hold, lean for the side)",
            Action::WaysOut => "Ways out (online raids)",
            Action::Glance => "Show health, slots and task",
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
            Action::Interact => KeyF,
            Action::Inventory => Tab,
            Action::Reload => KeyR,
            Action::FireMode => KeyB,
            Action::Rifle => Digit1,
            Action::Secondary => Digit2,
            Action::Pistol => Digit3,
            Action::Hatchet => Digit9,
            Action::Pickaxe => Digit0,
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
            // Grenades and medicine go on a number, or on a key you pick.
            Action::Grenade | Action::Smoke | Action::Treat => NONE,
            Action::Prone => KeyV,
            Action::Quiet => CapsLock,
            Action::CheckMag => KeyT,
            Action::CheckChamber => KeyY,
            Action::Inspect => KeyI,
            Action::DropPack => KeyN,
            Action::Quick1 => Digit4,
            Action::Quick2 => Digit5,
            Action::Quick3 => Digit6,
            Action::Quick4 => Digit7,
            Action::Quick5 => Digit8,
            Action::ZeroUp => PageUp,
            Action::ZeroDown => PageDown,
            Action::Light => KeyL,
            Action::Goggles => KeyO,
            Action::Glasses => KeyP,
            // (X takes a piece down in build mode, where you can't fire.)
            Action::BlindFire => KeyX,
            // (Upgrade has it too, and only in build mode: there's no building on a raid.)
            Action::WaysOut => KeyU,
            Action::Glance => Backquote,
        }
    }
}

/// The keys these had before 23 December (settings files without `keys`): whoever still has them
/// gets the new ones.
fn moved(a: Action, key: &str) -> bool {
    let was = match a {
        Action::Interact => "E",
        Action::Pistol => "2",
        Action::Hatchet => "3",
        Action::Pickaxe => "4",
        Action::Secondary => "5",
        Action::Quick1 => "6",
        Action::Quick2 => "7",
        Action::Quick3 => "8",
        Action::Quick4 => "9",
        Action::Treat => "F",
        Action::Grenade => "V",
        Action::Prone => "X",
        Action::Smoke => "N",
        // M was the rifle bench before the world map took it.
        Action::ModRifle => "M",
        _ => return false,
    };
    was == key
}
const KEYS_NOW: u8 = 1;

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
    if k == NONE {
        return "-";
    }
    KEYS.iter().find(|(c, _)| *c == k).map(|(_, n)| *n).unwrap_or("?")
}

fn key_from_name(n: &str) -> Option<KeyCode> {
    if n == "-" {
        return Some(NONE);
    }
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
    /// Most days are cloudy and some aren't, whatever `overcast` says.
    pub weather: bool,
    pub ambient_occlusion: bool,
    pub reflections: bool,
    pub volumetric_fog: bool,
    pub rtx: bool,
    /// Frames a second to keep up, by drawing more cheaply when it has to (smooth.rs); 0 is never.
    pub keep_fps: u16,
    /// The step it had got to.
    pub rung: u8,
    /// Which defaults for those two the file was saved with.
    #[serde(default)]
    pace: u8,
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
    /// Bars, slots, the gun's name and the task show only when they've something to say (quiet.rs).
    pub quiet_hud: bool,
    /// Which set of default keys `binds` was saved with.
    #[serde(default)]
    keys: u8,
    /// Saved as (action, key name).
    binds: Vec<(Action, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            display: DisplayMode::Borderless,
            resolution: 2,
            vsync: false,
            shadows: 2,
            post_high: true,
            textures: 2,
            keep_fps: 200,
            rung: 2,
            pace: PACE_NOW,
            overcast: false,
            weather: true,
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
            map_size: 0,
            map_zoom: 1,
            map_round: true,
            map_turns: true,
            hit_marks: true,
            quiet_hud: true,
            keys: KEYS_NOW,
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
        self.has(a) && keys.pressed(self.key(a))
    }
    pub fn just_pressed(&self, keys: &ButtonInput<KeyCode>, a: Action) -> bool {
        self.has(a) && keys.just_pressed(self.key(a))
    }
    /// Whether it's on any key at all.
    pub fn has(&self, a: Action) -> bool {
        self.key(a) != NONE
    }
    /// Put the saved keys over the defaults. From an `old` file, only those that had been changed.
    fn take(&mut self, saved: &[(Action, String)], old: bool) {
        for (a, n) in saved.iter().filter(|(a, n)| !(old && moved(*a, n))) {
            if let (Some(k), Some(b)) = (key_from_name(n), self.0.iter_mut().find(|b| b.0 == *a)) {
                b.1 = k;
            }
        }
    }
    pub fn defaults() -> Self {
        Binds(Action::ALL.iter().map(|a| (*a, a.default_key())).collect())
    }
    /// Bind `a` to `k`; whatever had `k` before swaps to `a`'s old key.
    pub fn set(&mut self, a: Action, k: KeyCode) {
        let old = self.key(a);
        for (x, key) in self.0.iter_mut() {
            if *key == k && *x != a && k != NONE {
                *key = old;
            }
            if *x == a {
                *key = k;
            }
        }
    }
}

/// Build 29 aims for 200 frames a second, not 100, and doesn't wait for the screen (1). Build 35 has
/// no mini map unless you ask for one (2).
const PACE_NOW: u8 = 2;

impl Settings {
    /// A file from before that, with what it came with left alone, gets the new defaults.
    fn quicken(mut self) -> Self {
        if self.pace < 1 && self.vsync && self.keep_fps == 100 {
            (self.vsync, self.keep_fps) = (false, 200);
        }
        if self.pace < 2 && self.map_size == 2 {
            self.map_size = 0;
        }
        self.pace = PACE_NOW;
        self
    }

    pub fn load() -> (Settings, Binds) {
        let s: Settings = std::fs::read_to_string(SETTINGS_FILE).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default();
        let s = s.quicken();
        let mut binds = Binds::defaults();
        binds.take(&s.binds, s.keys < KEYS_NOW);
        (s, binds)
    }

    pub fn save(&self, binds: &Binds) {
        let mut s = self.clone();
        (s.keys, s.pace) = (KEYS_NOW, PACE_NOW);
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
        app.insert_resource(s).insert_resource(b).add_systems(Update, apply.run_if(|s: Res<Settings>, r: Res<crate::smooth::Rate>| s.is_changed() || r.is_changed()));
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
    (mut volume, rate): (ResMut<GlobalVolume>, Res<crate::smooth::Rate>),
    showcase: Option<Res<crate::showcase::Showcase>>,
) {
    if showcase.is_none() && s.is_changed() {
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
    // (The last is for looking out over a whole town from a hill.)
    let (size, far): (usize, f32) = [(1024, 60.0), (2048, 100.0), (4096, 150.0), (4096, 500.0)][s.shadows.min(3) as usize];
    let rung = rate.rung();
    let (size, far) = (size.min(rung.shadow_map), far.min(rung.shadow_far));
    // (Filming on a slow machine can ask for a smaller one, and for shadows that end nearer.)
    let asked = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<usize>().ok());
    shadow_map.size = asked("HOLDOUT_SHADOW_MAP").unwrap_or(size);
    let far = asked("HOLDOUT_SHADOW_FAR").map_or(far, |v| v as f32);
    for e in &suns {
        commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: if s.shadows == 0 || far < 30.0 { 2 } else { 4 }, minimum_distance: 0.1, first_cascade_far_bound: 9.0, maximum_distance: far, overlap_proportion: 0.25 }.build());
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody who left the frame rate alone gets the new aim; somebody who chose one keeps it.
    #[test]
    fn old_files_get_the_new_frame_rate() {
        let read = |t: &str| ron::from_str::<Settings>(t).unwrap().quicken();
        assert_eq!((read("(vsync: true, keep_fps: 100)").vsync, read("(vsync: true, keep_fps: 100)").keep_fps), (false, 200));
        assert_eq!(read("(vsync: true, keep_fps: 144)").keep_fps, 144);
        assert!(read("(vsync: true, keep_fps: 100, pace: 1)").vsync);
        // The mini map goes for whoever never touched it, once.
        assert_eq!(["(map_size: 2, pace: 1)", "(map_size: 1, pace: 1)", "(map_size: 2, pace: 2)"].map(|t| read(t).map_size), [0, 1, 2]);
    }

    /// Two actions on one key only where they can't both be meant: turning a piece and reloading,
    /// taking one down and lying down.
    #[test]
    fn no_two_things_on_one_key() {
        let b = Binds::defaults();
        for (i, (a, k)) in b.0.iter().enumerate() {
            for (c, l) in &b.0[i + 1..] {
                let apart = [*a, *c].iter().any(|x| matches!(x, Action::BuildRotate | Action::Demolish | Action::Upgrade));
                assert!(k != l || *k == NONE || apart, "{a:?} and {c:?} are both on {}", key_name(*k));
            }
            assert!(*k == NONE || key_from_name(key_name(*k)) == Some(*k), "{a:?} wouldn't be saved");
        }
        assert_eq!(b.0.len(), Action::ALL.len());
        for a in [Action::Grenade, Action::Smoke, Action::Treat] {
            assert!(!b.has(a), "nothing is thrown or used from a key nobody chose");
        }
    }

    /// An old settings file gets the new keys, but keeps what its owner had changed.
    #[test]
    fn old_files_get_the_new_keys() {
        let mut b = Binds::defaults();
        let saved = [(Action::Interact, "E"), (Action::Pistol, "2"), (Action::Treat, "F"), (Action::Jump, "Enter"), (Action::Grenade, "O")].map(|(a, k)| (a, k.to_string()));
        b.take(&saved, true);
        assert_eq!(b.key(Action::Interact), KeyCode::KeyF);
        assert_eq!(b.key(Action::Pistol), KeyCode::Digit3);
        assert_eq!(b.key(Action::Treat), NONE);
        assert_eq!((b.key(Action::Jump), b.key(Action::Grenade)), (KeyCode::Enter, KeyCode::KeyO));
        // Saved by this version, E is E because somebody wanted it.
        b.take(&saved, false);
        assert_eq!(b.key(Action::Interact), KeyCode::KeyE);
    }
}
