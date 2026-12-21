//! The cinematic camera: the narrated intro, the slow shots behind the main menu, and the drift
//! behind the loading screen.
//!
//! While a front-end screen is up the game is paused and the play systems are off, so this moves
//! the player and camera directly, with a narrower lens, and hides the view model. The menu puts
//! the player back at home (`go_home`) the moment loading finishes, before a save is applied.
//!
//! Shots are written as (x, z, metres above the ground or water) for the camera's start and end
//! and for what it looks at, so they stay right if the terrain changes. Everything is timed on
//! real time. No grain, no noise, no lens effects: just framing, fades and letterbox bars.
//!
//! `HOLDOUT_CINE_AT=<seconds>` pins the clock of whichever reel is running (for test captures);
//! `HOLDOUT_CINE_AT=file:<path>` reads the pinned time from that file, so a script can step it.
//! `HOLDOUT_START_AT=x,z,yaw` starts play at that spot instead of the shelter.

use crate::{
    fonts,
    menu::{Menu, Screen},
    player::{Player, PlayerCamera},
    terrain::Terrain,
    voice::{self, Say, Speaking},
    weapons::ViewRoot,
};
use bevy::{prelude::*, text::LetterSpacing};
use std::f32::consts::PI;

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const ACCENT: Color = Color::srgb(0.78, 0.62, 0.3);
/// Lens for every cinematic shot (degrees, vertical).
pub(crate) const LENS: f32 = 50.0;
const BAR: f32 = 12.0;
const MENU_SHOT: f32 = 17.0;
/// Seconds the title card holds after the last line.
const TITLE: f32 = 7.5;

#[derive(Clone, Copy)]
struct Shot {
    /// Camera start and end, and the point looked at at start and end: [x, z, height above ground].
    a: [f32; 3],
    b: [f32; 3],
    la: [f32; 3],
    lb: [f32; 3],
}

const fn shot(a: [f32; 3], b: [f32; 3], la: [f32; 3], lb: [f32; 3]) -> Shot {
    Shot { a, b, la, lb }
}

struct Beat {
    line: &'static str,
    shot: Shot,
    caption: Option<(&'static str, &'static str)>,
}

/// The intro: one narrated line per shot.
const INTRO: [Beat; 8] = [
    // 2031: over black.
    Beat { line: "intro_1", shot: shot([-34.0, 128.0, 16.0], [-34.0, 128.0, 16.0], [-22.0, 96.0, 3.0], [-22.0, 96.0, 3.0]), caption: Some(("2031", "")) },
    // The cities: over the roofs of Market Row, the nearest thing to a town.
    Beat { line: "intro_2", shot: shot([-34.0, 128.0, 16.0], [-4.0, 124.0, 19.0], [-22.0, 96.0, 3.0], [6.0, 95.0, 3.0]), caption: None },
    // Redmarch from the air.
    Beat { line: "intro_3", shot: shot([150.0, 158.0, 34.0], [124.0, 128.0, 44.0], [0.0, 10.0, 0.0], [-20.0, -10.0, 0.0]), caption: Some(("REDMARCH", "the borderland where it began")) },
    // 2063: dawn on the lake.
    Beat { line: "intro_4", shot: shot([94.0, -26.0, 2.6], [88.0, -35.0, 3.2], [40.0, -62.0, 2.5], [38.0, -60.0, 2.0]), caption: Some(("2063", "thirty-two years later")) },
    // Down through the pines to the shelter door.
    Beat { line: "intro_5", shot: shot([15.0, 22.0, 17.0], [3.0, 6.5, 1.7], [0.0, -3.0, 0.4], [-0.3, -2.6, 1.3]), caption: None },
    // A scav camp.
    Beat { line: "intro_6", shot: shot([-84.0, 79.0, 2.0], [-87.5, 81.0, 2.4], [-95.0, 70.0, 1.3], [-96.0, 70.0, 1.2]), caption: None },
    // West, towards the Respite: rising over the road out of Market Row.
    Beat { line: "intro_7", shot: shot([44.0, 96.0, 5.0], [42.0, 96.5, 24.0], [-120.0, 96.0, 4.0], [-200.0, 97.0, 2.0]), caption: None },
    // The track out of the clearing; the title lands over this.
    Beat { line: "intro_8", shot: shot([0.8, 15.0, 1.75], [-4.6, 35.0, 1.85], [-6.0, 42.0, 2.6], [-11.5, 62.0, 2.6]), caption: None },
];

/// Behind the main menu, on a loop. Interest sits right of centre, clear of the menu panel.
const MENU: [Shot; 5] = [
    shot([-8.0, 9.0, 1.8], [-5.5, 10.5, 2.1], [-4.0, -6.0, 1.6], [-3.0, -6.5, 1.5]),
    shot([-56.0, 95.0, 3.0], [-44.0, 96.5, 3.4], [30.0, 97.0, 2.4], [34.0, 95.0, 2.6]),
    shot([30.0, -52.0, 1.9], [34.0, -40.0, 2.2], [66.0, -46.0, 0.5], [68.0, -52.0, 0.5]),
    shot([-150.0, -70.0, 38.0], [-128.0, -30.0, 42.0], [10.0, 0.0, 0.0], [10.0, 20.0, 0.0]),
    shot([-104.0, 61.0, 2.1], [-102.0, 65.0, 2.6], [-90.0, 76.0, 1.2], [-88.0, 72.0, 1.4]),
];

/// Behind the loading screen.
const LOADING: Shot = shot([46.0, 150.0, 30.0], [34.0, 128.0, 34.0], [-10.0, 40.0, 0.0], [-14.0, 20.0, 0.0]);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Reel {
    #[default]
    None,
    Intro,
    Menu,
    Loading,
}

#[derive(Resource, Default)]
pub struct Cine {
    reel: Reel,
    t: f32,
    /// Intro lines already started, and whether the title line has been said.
    said: usize,
    titled: bool,
    /// The black over everything, fading out after a cut (intro to menu, loading to play).
    cover: f32,
    /// Where the player stands when play starts: position and yaw.
    home: Option<(Vec3, f32)>,
    pin: Option<f32>,
    pin_file: Option<String>,
}

impl Cine {
    pub fn active(&self) -> bool {
        self.reel != Reel::None
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Root under the menu panels: dips the world to black between menu shots.
    Under,
    UnderFade,
    /// Root over everything.
    Over,
    Cover,
    BarTop,
    BarBottom,
    Caption,
    CaptionSub,
    Subtitle,
    TitleSmall,
    TitleBig,
    Skip,
}

/// Marks the cinematic overlay roots, so the menu's HUD hiding leaves them alone.
#[derive(Component)]
pub struct CineUi;

pub struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    fn build(&self, app: &mut App) {
        let v = std::env::var("HOLDOUT_CINE_AT").unwrap_or_default();
        let pin_file = v.strip_prefix("file:").map(str::to_string);
        let pin = if pin_file.is_some() { Some(0.0) } else { v.parse().ok() };
        app.insert_resource(Cine { pin, pin_file, ..default() }).add_systems(Startup, spawn_ui).add_systems(Update, drive.after(crate::menu::MenuSet));
    }
}

fn spawn_ui(mut commands: Commands) {
    let full = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    commands.spawn((CineUi, Part::Under, full.clone(), GlobalZIndex(45), Pickable::IGNORE)).with_children(|p| {
        p.spawn((Part::UnderFade, full.clone(), BackgroundColor(Color::NONE), Pickable::IGNORE));
    });
    commands.spawn((CineUi, Part::Over, full.clone(), GlobalZIndex(58), Pickable::IGNORE)).with_children(|p| {
        p.spawn((Part::Cover, full.clone(), BackgroundColor(Color::NONE), Pickable::IGNORE));
        let bar = |top: bool| Node { position_type: PositionType::Absolute, width: percent(100), height: percent(0), top: if top { percent(0) } else { auto() }, bottom: if top { auto() } else { percent(0) }, ..default() };
        p.spawn((Part::BarTop, bar(true), BackgroundColor(Color::BLACK), Pickable::IGNORE)).with_children(|b| {
            b.spawn((Part::Skip, Text::new("Press any key to skip"), fonts::regular(13.0), TextColor(INK.with_alpha(0.0)), Node { position_type: PositionType::Absolute, right: px(28), bottom: px(14), ..default() }));
        });
        p.spawn((Part::BarBottom, BackgroundColor(Color::BLACK), Pickable::IGNORE, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..bar(false) }))
            .with_children(|b| {
                b.spawn((Part::Subtitle, Text::new(""), fonts::regular(22.0), TextColor(INK.with_alpha(0.0)), TextLayout::justify(Justify::Center), Node { max_width: px(1000), ..default() }));
            });
        // Captions (dates, places) and the title card, centred.
        p.spawn((Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(6), ..default() }, Pickable::IGNORE))
            .with_children(|c| {
                c.spawn((Part::Caption, Text::new(""), fonts::title(84.0), LetterSpacing::Px(8.0), TextColor(INK.with_alpha(0.0))));
                c.spawn((Part::CaptionSub, Text::new(""), fonts::regular(19.0), LetterSpacing::Px(1.5), TextColor(INK.with_alpha(0.0))));
                c.spawn((Part::TitleSmall, Text::new("ESCAPE FROM"), fonts::with(&fonts::TITLE_MEDIUM, 36.0), LetterSpacing::Px(16.0), TextColor(ACCENT.with_alpha(0.0))));
                c.spawn((Part::TitleBig, Text::new("REDMARCH"), fonts::title(140.0), LetterSpacing::Px(10.0), TextColor(INK.with_alpha(0.0)), Node { margin: UiRect::top(px(-18)), ..default() }));
            });
    });
}

fn ease(u: f32) -> f32 {
    0.5 - 0.5 * (u.clamp(0.0, 1.0) * PI).cos()
}

fn ramp(x: f32, from: f32, secs: f32) -> f32 {
    ((x - from) / secs).clamp(0.0, 1.0)
}

fn ground(t: &Terrain, x: f32, z: f32) -> f32 {
    t.height(x, z).max(t.water_at(x, z))
}

/// Camera position and look target for a shot at progress `u` (0..1).
fn pose(t: &Terrain, s: &Shot, u: f32) -> (Vec3, Vec3) {
    let e = ease(u);
    let at = |p: [f32; 3]| Vec3::new(p[0], ground(t, p[0], p[1]) + p[2], p[1]);
    let pos = at(s.a).lerp(at(s.b), e);
    let pos = Vec3::new(pos.x, pos.y.max(ground(t, pos.x, pos.z) + 1.0), pos.z);
    (pos, at(s.la).lerp(at(s.lb), e))
}

/// The intro camera at `t` seconds into the intro (for trailer footage).
pub(crate) fn intro_pose(terrain: &Terrain, t: f32) -> (Vec3, Vec3) {
    let (mut i, mut start) = (0, 0.0);
    while i < INTRO.len() - 1 && t >= start + beat_secs(i).1 {
        start += beat_secs(i).1;
        i += 1;
    }
    let lt = t - start;
    let shot = if i == 0 { &INTRO[1].shot } else { &INTRO[i].shot };
    let u = if i == 0 { 0.0 } else { lt / beat_secs(i).1 };
    pose(terrain, shot, u)
}

/// Length of each intro beat: a beat of lead-in, the line, and a pause after it.
fn beat_secs(i: usize) -> (f32, f32) {
    let secs = voice::line(INTRO[i].line).map(|l| l.0).unwrap_or(6.0);
    let lead = if i == 0 { 1.4 } else { 0.6 };
    let tail = if i == INTRO.len() - 1 { TITLE } else { 0.9 };
    (lead, lead + secs + tail)
}

/// Put the player back where play starts, eye height and lens restored by the play systems.
pub fn go_home(cine: &Cine, player: &mut Player, tr: &mut Transform, cam: &mut Transform) {
    if let Some((pos, yaw)) = cine.home {
        tr.translation = pos;
        tr.rotation = Quat::from_rotation_y(yaw);
        player.yaw = yaw;
        player.pitch = 0.0;
        player.vel = Vec3::ZERO;
        *cam = Transform::from_xyz(0.0, crate::player::STAND_EYE, 0.0);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn drive(
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut cine: ResMut<Cine>,
    mut menu: ResMut<Menu>,
    terrain: Res<Terrain>,
    mut commands: Commands,
    mut speaking: ResMut<Speaking>,
    mut say: MessageWriter<Say>,
    mut player: Query<(&mut Player, &mut Transform), Without<PlayerCamera>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerCamera>>,
    mut view: Query<&mut Visibility, With<ViewRoot>>,
    mut parts: Query<(&Part, &mut Node, Option<&mut BackgroundColor>, Option<&mut TextColor>, Option<&mut Text>)>,
) {
    let dt = real.delta_secs().min(0.1);
    if cine.home.is_none() {
        if let Ok((p, tr)) = player.single() {
            cine.home = Some((tr.translation, p.yaw));
            // HOLDOUT_START_AT=x,z,yaw starts play somewhere else (for testing).
            let v: Vec<f32> = std::env::var("HOLDOUT_START_AT").unwrap_or_default().split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if v.len() == 3 {
                cine.home = Some((Vec3::new(v[0], terrain.height(v[0], v[1]) + 0.1, v[1]), v[2]));
                // Straight into play (HOLDOUT_SKIP_MENU): go there now.
                if menu.started {
                    if let (Ok((mut p, mut tr)), Ok((mut ct, _))) = (player.single_mut(), cam.single_mut()) {
                        go_home(&cine, &mut p, &mut tr, &mut ct);
                    }
                }
            }
        }
    }
    let want = match menu.screen {
        Screen::Intro => Reel::Intro,
        Screen::Main | Screen::Settings if !menu.started => Reel::Menu,
        Screen::Loading if !menu.started => Reel::Loading,
        _ => Reel::None,
    };
    if want != cine.reel {
        if cine.reel == Reel::Intro {
            voice::hush(&mut commands, &mut speaking);
            cine.cover = 1.0;
        }
        if want == Reel::None && cine.reel != Reel::None {
            cine.cover = 1.0;
        }
        cine.reel = want;
        cine.t = 0.0;
        cine.said = 0;
        cine.titled = false;
    }
    cine.t += dt;
    if let Some(f) = &cine.pin_file {
        if let Some(p) = std::fs::read_to_string(f).ok().and_then(|s| s.trim().parse().ok()) {
            cine.pin = Some(p);
        }
    }
    if let Some(p) = cine.pin {
        cine.t = p;
    }
    cine.cover = (cine.cover - dt / 1.3).max(0.0);
    let active = cine.active();
    for mut v in &mut view {
        v.set_if_neq(if active { Visibility::Hidden } else { Visibility::Inherited });
    }

    // Where the camera is, and the overlay levels.
    let mut under = 0.0;
    let mut cover = cine.cover;
    let mut bars = 0.0;
    let mut caption: Option<(&str, &str, f32)> = None;
    let mut title = (0.0, 0.0);
    let mut skip = 0.0;
    let mut cam_pose = None;
    let t = cine.t;
    match cine.reel {
        Reel::None => {}
        Reel::Intro => {
            bars = 1.0;
            skip = ramp(t, 1.5, 1.0) * 0.45;
            // Find the beat.
            let (mut i, mut start) = (0, 0.0);
            while i < INTRO.len() - 1 && t >= start + beat_secs(i).1 {
                start += beat_secs(i).1;
                i += 1;
            }
            let (lead, len) = beat_secs(i);
            let lt = t - start;
            if cine.pin.is_none() && i >= cine.said && lt >= lead {
                say.write(Say::line(INTRO[i].line, ""));
                cine.said = i + 1;
            }
            let shot = if i == 0 { &INTRO[1].shot } else { &INTRO[i].shot };
            let u = if i == 0 { 0.0 } else { lt / len };
            cam_pose = Some(pose(&terrain, shot, u));
            let last = i == INTRO.len() - 1;
            cover = cover.max(match i {
                0 => 1.0,
                1 => 1.0 - ease(lt / 2.2),
                _ => 1.0 - ramp(lt, 0.0, 0.6),
            });
            if !last {
                cover = cover.max(ramp(lt, len - 0.5, 0.5));
            } else {
                cover = cover.max(ramp(lt, len - 1.6, 1.5));
            }
            if let Some((big, small)) = INTRO[i].caption {
                let a = ramp(lt, lead - 0.2, 1.0) * (1.0 - ramp(lt, len - 1.6, 1.0));
                caption = Some((big, small, a));
            }
            if last {
                let speech = voice::line(INTRO[i].line).map(|l| l.0).unwrap_or(5.0);
                let t0 = lead + speech + 0.4;
                let fade_out = 1.0 - ramp(lt, len - 1.9, 1.2);
                title = (ramp(lt, t0, 1.6) * fade_out, ramp(lt, t0 + 0.5, 1.8) * fade_out);
                if cine.pin.is_none() && !cine.titled && lt >= t0 + 0.9 {
                    say.write(Say::line("title", ""));
                    cine.titled = true;
                }
            }
            let skipped = t > 0.6 && (keys.get_just_pressed().any(|k| *k != KeyCode::Escape) || mouse.just_pressed(MouseButton::Left));
            if cine.pin.is_none() && (skipped || (last && lt >= len)) {
                menu.go(Screen::Main);
            }
        }
        Reel::Menu => {
            let i = (t / MENU_SHOT) as usize % MENU.len();
            let lt = t % MENU_SHOT;
            cam_pose = Some(pose(&terrain, &MENU[i], lt / MENU_SHOT));
            under = (1.0 - ramp(lt, 0.0, 1.4)).max(ramp(lt, MENU_SHOT - 1.0, 1.0));
        }
        Reel::Loading => {
            cam_pose = Some(pose(&terrain, &LOADING, t / 30.0));
            under = 1.0 - ramp(t, 0.2, 1.4);
        }
    }

    if let (Some((pos, look)), Ok((mut p, mut tr)), Ok((mut ct, mut proj))) = (cam_pose, player.single_mut(), cam.single_mut()) {
        let d = (look - pos).normalize_or(Vec3::NEG_Z);
        let yaw = (-d.x).atan2(-d.z);
        let pitch = d.y.clamp(-1.0, 1.0).asin();
        p.yaw = yaw;
        p.pitch = pitch;
        tr.translation = pos - Vec3::Y * crate::player::STAND_EYE;
        tr.rotation = Quat::from_rotation_y(yaw);
        ct.translation = Vec3::Y * crate::player::STAND_EYE;
        ct.rotation = Quat::from_rotation_x(pitch);
        if let Projection::Perspective(pp) = proj.as_mut() {
            pp.fov = LENS.to_radians();
        }
    }

    let sub = if cine.reel == Reel::Intro && speaking.left > 0.0 { speaking.text } else { "" };
    for (part, mut node, bg, tc, text) in &mut parts {
        match part {
            Part::Under | Part::Over => {
                let d = if active || cine.cover > 0.0 { Display::Flex } else { Display::None };
                if node.display != d {
                    node.display = d;
                }
            }
            Part::UnderFade => set_bg(bg, Color::BLACK.with_alpha(under)),
            Part::Cover => set_bg(bg, Color::BLACK.with_alpha(cover)),
            Part::BarTop | Part::BarBottom => {
                let h = percent(BAR * bars);
                if node.height != h {
                    node.height = h;
                }
            }
            Part::Skip => set_tc(tc, INK.with_alpha(skip)),
            Part::Subtitle => {
                set_tc(tc, INK.with_alpha(if sub.is_empty() { 0.0 } else { 0.92 }));
                set_text(text, sub);
            }
            Part::Caption => {
                set_tc(tc, INK.with_alpha(caption.map(|c| c.2).unwrap_or(0.0)));
                if let Some(c) = caption {
                    set_text(text, c.0);
                }
            }
            Part::CaptionSub => {
                set_tc(tc, INK.with_alpha(caption.map(|c| c.2 * 0.7).unwrap_or(0.0)));
                if let Some(c) = caption {
                    set_text(text, c.1);
                }
            }
            Part::TitleSmall => set_tc(tc, ACCENT.with_alpha(title.0)),
            Part::TitleBig => set_tc(tc, INK.with_alpha(title.1)),
        }
    }
}

fn set_bg(bg: Option<Mut<BackgroundColor>>, c: Color) {
    if let Some(mut bg) = bg {
        if bg.0 != c {
            bg.0 = c;
        }
    }
}

fn set_tc(tc: Option<Mut<TextColor>>, c: Color) {
    if let Some(mut tc) = tc {
        if tc.0 != c {
            tc.0 = c;
        }
    }
}

fn set_text(text: Option<Mut<Text>>, s: &str) {
    if let Some(mut t) = text {
        if t.0 != s {
            t.0 = s.to_string();
        }
    }
}
