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
use bevy::{
    post_process::dof::{DepthOfField, DepthOfFieldMode},
    prelude::*,
    text::LetterSpacing,
};
use std::f32::consts::PI;

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const ACCENT: Color = Color::srgb(0.78, 0.62, 0.3);
/// The usual cinematic lens (degrees, vertical).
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
    /// Time of day it's filmed at.
    hour: f32,
    /// Lens, in degrees top to bottom.
    lens: f32,
}

const fn shot(a: [f32; 3], b: [f32; 3], la: [f32; 3], lb: [f32; 3]) -> Shot {
    Shot { a, b, la, lb, hour: 8.0, lens: LENS }
}

impl Shot {
    const fn at(mut self, hour: f32, lens: f32) -> Shot {
        self.hour = hour;
        self.lens = lens;
        self
    }
}

struct Beat {
    line: &'static str,
    /// Its shots, each with how far through the beat it starts (0 to 1).
    shots: &'static [(f32, Shot)],
    caption: Option<(&'static str, &'static str)>,
}

/// The intro: one narrated line per beat, cut to what it says.
const INTRO: [Beat; 8] = [
    // 2031: over black, then up on an empty high street at the last of the light.
    Beat { line: "intro_1", shots: &[(0.0, shot([-60.0, 97.2, 1.5], [-52.0, 97.0, 1.6], [20.0, 95.4, 3.0], [24.0, 95.4, 3.0]).at(17.2, 28.0))], caption: Some(("2031", "")) },
    // The bombs: the picture burns in from white over the roofs, then what's left in the road.
    Beat {
        line: "intro_2",
        shots: &[
            (0.0, shot([-34.0, 128.0, 16.0], [-14.0, 125.0, 18.0], [-22.0, 96.0, 3.0], [-4.0, 95.5, 3.0]).at(17.0, 45.0)),
            (0.55, shot([13.0, 98.6, 1.15], [16.0, 98.4, 1.3], [30.0, 94.0, 1.4], [32.0, 94.0, 1.5]).at(9.0, 34.0)),
        ],
        caption: None,
    },
    // Redmarch from the air, and one of its lanes gone to grass.
    Beat {
        line: "intro_3",
        shots: &[
            (0.0, shot([150.0, 158.0, 34.0], [130.0, 134.0, 41.0], [0.0, 10.0, 0.0], [-14.0, -4.0, 0.0]).at(16.8, LENS)),
            (0.58, shot([-86.0, -13.5, 1.7], [-89.5, -14.8, 1.8], [-112.0, -23.0, 2.6], [-114.0, -23.5, 2.6]).at(16.0, 36.0)),
        ],
        caption: Some(("REDMARCH", "the borderland where it began")),
    },
    // 2063: dawn on the lake.
    Beat { line: "intro_4", shots: &[(0.0, shot([94.0, -26.0, 2.6], [88.0, -35.0, 3.2], [40.0, -62.0, 2.5], [38.0, -60.0, 2.0]).at(6.75, 44.0))], caption: Some(("2063", "thirty-two years later")) },
    // You wake: the bunk, the lantern, daylight at the door. Then from outside.
    Beat {
        line: "intro_5",
        shots: &[
            (0.0, shot([-1.05, -5.7, 1.0], [-0.55, -5.0, 1.45], [0.7, -2.2, 1.2], [0.15, -1.0, 1.35]).at(8.5, 52.0)),
            (0.55, shot([9.0, 17.0, 7.0], [4.6, 9.5, 2.2], [0.0, -3.0, 1.0], [0.1, -2.6, 1.4]).at(8.5, 42.0)),
        ],
        caption: None,
    },
    // Some will share their fire (Mara's); most will shoot first (a scav camp).
    Beat {
        line: "intro_6",
        shots: &[
            (0.0, shot([14.4, -25.6, 1.5], [15.0, -26.4, 1.45], [16.9, -29.8, 1.25], [16.9, -29.8, 1.3]).at(18.35, 34.0)),
            (0.60, shot([-84.0, 79.0, 1.7], [-86.5, 80.0, 1.9], [-95.0, 70.0, 1.3], [-96.0, 70.0, 1.2]).at(18.55, 36.0)),
        ],
        caption: None,
    },
    // West, towards the Respite: rising over the road out of Market Row at sundown.
    Beat { line: "intro_7", shots: &[(0.0, shot([44.0, 96.0, 5.0], [42.0, 96.5, 24.0], [-120.0, 96.0, 4.0], [-200.0, 97.0, 2.0]).at(17.5, 46.0))], caption: None },
    // Scavenge; the ones worth trusting (Corwin); the track out, where the title lands.
    Beat {
        line: "intro_8",
        shots: &[
            (0.0, shot([-52.6, 85.8, 1.5], [-52.1, 86.5, 1.45], [-49.6, 90.6, 1.2], [-49.3, 90.8, 1.2]).at(10.0, 40.0)),
            (0.17, shot([24.0, 52.6, 1.5], [24.4, 53.2, 1.5], [26.5, 56.9, 1.3], [26.5, 56.9, 1.3]).at(17.9, 34.0)),
            (0.33, shot([0.8, 15.0, 1.75], [-3.4, 30.0, 1.85], [-6.0, 42.0, 2.6], [-10.4, 58.0, 2.6]).at(7.2, 46.0)),
        ],
        caption: None,
    },
];

/// Behind the main menu, on a loop. What matters sits near the middle, between the menu and the
/// panel on the right.
const MENU: [Shot; 6] = [
    shot([14.0, -25.2, 1.5], [14.9, -26.0, 1.45], [16.9, -29.8, 1.15], [16.9, -29.8, 1.2]).at(18.4, 38.0),
    shot([-60.0, 97.2, 1.6], [-50.0, 96.9, 1.7], [20.0, 95.4, 3.0], [24.0, 95.4, 3.0]).at(17.2, 32.0),
    shot([5.2, 10.5, 1.7], [3.4, 8.2, 1.65], [0.4, -2.6, 1.4], [0.2, -2.6, 1.4]).at(17.7, 40.0),
    shot([94.0, -26.0, 2.6], [88.0, -35.0, 3.2], [40.0, -62.0, 2.5], [38.0, -60.0, 2.0]).at(6.8, 44.0),
    shot([23.6, 52.0, 1.5], [24.3, 53.0, 1.5], [26.5, 56.9, 1.2], [26.5, 56.9, 1.2]).at(18.3, 38.0),
    shot([-86.0, -13.5, 1.7], [-90.5, -15.0, 1.8], [-112.0, -23.0, 2.4], [-114.0, -23.5, 2.4]).at(7.4, 38.0),
];

/// Behind the loading screen.
const LOADING: Shot = shot([46.0, 150.0, 30.0], [34.0, 128.0, 34.0], [-10.0, 40.0, 0.0], [-14.0, 20.0, 0.0]).at(7.44, LENS);

/// The shot of a beat that's on at `u` through it, and how far through that shot it is.
fn on_screen(shots: &'static [(f32, Shot)], u: f32) -> (usize, &'static Shot, f32) {
    let i = shots.iter().rposition(|(from, _)| u >= *from).unwrap_or(0);
    let from = shots[i].0;
    let to = shots.get(i + 1).map_or(1.0, |s| s.0);
    (i, &shots[i].1, ((u - from) / (to - from)).clamp(0.0, 1.0))
}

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
    /// The time of day when play starts, and the cut that's on screen.
    clock: Option<f32>,
    cut: Option<(u8, usize, usize)>,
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
    if crate::shelter::inside(x, z) {
        return crate::shelter::floor(t);
    }
    t.height(x, z).max(t.water_at(x, z))
}

/// Camera position and look target for a shot at progress `u` (0..1): a steady drift, so it's
/// already moving when it's cut to.
fn pose(t: &Terrain, s: &Shot, u: f32) -> (Vec3, Vec3) {
    let e = u.clamp(0.0, 1.0);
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
    let (_, shot, u) = on_screen(INTRO[i].shots, lt / beat_secs(i).1);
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
    mut cam: Query<(Entity, &mut Transform, &mut Projection), With<PlayerCamera>>,
    mut view: Query<&mut Visibility, With<ViewRoot>>,
    mut parts: Query<(&Part, &mut Node, Option<&mut BackgroundColor>, Option<&mut TextColor>, Option<&mut Text>)>,
    (mut clock, mut exposure, kept): (ResMut<crate::sky::DayClock>, ResMut<crate::sky::ExposureState>, Res<crate::save::Kept>),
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
                    if let (Ok((mut p, mut tr)), Ok((_, mut ct, _))) = (player.single_mut(), cam.single_mut()) {
                        go_home(&cine, &mut p, &mut tr, &mut ct);
                    }
                }
            }
        }
    }
    let want = match menu.screen {
        Screen::Intro => Reel::Intro,
        Screen::Main | Screen::Settings | Screen::Online if !menu.started => Reel::Menu,
        Screen::Loading if !menu.started => Reel::Loading,
        _ => Reel::None,
    };
    if want != cine.reel {
        if cine.reel == Reel::Intro {
            voice::hush(&mut commands, &mut speaking);
            cine.cover = 1.0;
        }
        // (On a raid it's whatever time the server says.)
        if cine.reel == Reel::None && !kept.online {
            cine.clock = Some(clock.t);
        }
        if want == Reel::None && cine.reel != Reel::None {
            cine.cover = 1.0;
            // Back to the morning you start on (a loaded game sets its own time).
            if let (Some(t), false) = (cine.clock, menu.loads_save() || kept.online) {
                clock.t = t;
            }
            exposure.snap = true;
            if let Ok((e, _, _)) = cam.single() {
                commands.entity(e).remove::<DepthOfField>();
            }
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
    let mut flash = 0.0;
    // The cut on screen, the shot, and how far through it we are.
    let mut now: Option<((u8, usize, usize), &'static Shot, f32)> = None;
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
            let (k, shot, u) = on_screen(INTRO[i].shots, lt / len);
            now = Some(((0, i, k), shot, u));
            let last = i == INTRO.len() - 1;
            cover = cover.max(match i {
                // The year on black, then the street comes up.
                0 => 1.0 - 0.9 * ease((lt - 3.6) / 2.6),
                // The bombs: burning white, once, fading to the smoke-dark roofs.
                1 => {
                    flash = 1.0 - ease(lt / 2.4);
                    flash
                }
                _ => 1.0 - ramp(lt, 0.0, 0.6),
            });
            if !last {
                cover = cover.max(ramp(lt, len - 0.5, 0.5));
            } else {
                cover = cover.max(ramp(lt, len - 1.6, 1.5));
            }
            if let Some((big, small)) = INTRO[i].caption {
                // The first year goes as the picture comes up; the others stay for the line.
                let gone = if i == 0 { 3.2 } else { len - 1.6 };
                let a = ramp(lt, lead - 0.2, 1.0) * (1.0 - ramp(lt, gone, 1.0));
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
            now = Some(((1, i, 0), &MENU[i], lt / MENU_SHOT));
            under = (1.0 - ramp(lt, 0.0, 1.4)).max(ramp(lt, MENU_SHOT - 1.0, 1.0));
        }
        Reel::Loading => {
            now = Some(((2, 0, 0), &LOADING, ease(t / 30.0)));
            under = 1.0 - ramp(t, 0.2, 1.4);
        }
    }

    if let (Some((cut, shot, u)), Ok((mut p, mut tr)), Ok((ce, mut ct, mut proj))) = (now, player.single_mut(), cam.single_mut()) {
        let (pos, look) = pose(&terrain, shot, u);
        // The sun goes to the shot's hour, and the eye is already used to the light.
        clock.t = shot.hour / 24.0;
        if cine.cut != Some(cut) {
            cine.cut = Some(cut);
            exposure.snap = true;
        }
        // What's looked at is sharp and the rest falls off gently, as through a real lens.
        let focus = pos.distance(look).clamp(1.5, 60.0);
        commands.entity(ce).insert(DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: focus,
            aperture_f_stops: 1.4,
            max_circle_of_confusion_diameter: 24.0,
            max_depth: 400.0,
            ..default()
        });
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
            pp.fov = shot.lens.to_radians();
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
            Part::Cover => set_bg(bg, Color::srgb(flash, 0.97 * flash, 0.90 * flash).with_alpha(cover)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_beat_opens_with_a_shot_and_cuts_in_order() {
        for (i, b) in INTRO.iter().enumerate() {
            assert_eq!(b.shots[0].0, 0.0, "beat {i} starts on nothing");
            for w in b.shots.windows(2) {
                // At least a second and a half on screen, or it's only a flicker.
                assert!((w[1].0 - w[0].0) * beat_secs(i).1 > 1.5, "beat {i} cuts too fast");
            }
            assert_eq!(on_screen(b.shots, 0.0).0, 0);
            assert_eq!(on_screen(b.shots, 1.0).0, b.shots.len() - 1);
        }
    }

    #[test]
    fn cameras_stay_out_of_the_shelter_walls() {
        let near_wall = |p: [f32; 3]| crate::shelter::near(p[0], p[1], 0.3) && !crate::shelter::inside(p[0], p[1]);
        for s in INTRO.iter().flat_map(|b| b.shots.iter().map(|s| &s.1)).chain(&MENU).chain([&LOADING]) {
            for k in 0..=10 {
                let u = k as f32 / 10.0;
                let p = [0, 1, 2].map(|j| s.a[j] + (s.b[j] - s.a[j]) * u);
                assert!(!near_wall(p) || p[2] > 5.0, "camera in the wall at {p:?}");
            }
        }
    }
}
