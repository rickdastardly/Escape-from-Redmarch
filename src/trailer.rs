//! Trailer footage, filmed frame by frame.
//!
//! `HOLDOUT_TRAILER=fp_ak_burst,scavs_firing,...` (or `all`) films those scripted shots in turn
//! and quits. Game time advances exactly 1/24 s per rendered frame, so however slow the renderer
//! is the footage plays back at a smooth 24 fps. Each shot runs some warm-up frames (scavs start
//! fighting, the rifle comes up), then saves its frames (3 to 5 seconds) as
//! `<HOLDOUT_TRAILER_OUT>/<shot>/f_0001.png`... (default folder `footage`).
//!
//! While filming the HUD is hidden, the player can't be hurt, the clock stands still at each
//! shot's time of day, and scavs not in the shot are kept calm. Camera shots hide the rifle and
//! use the cinema lens; first-person shots aim at their target for you and pull the trigger on cue.

use crate::{
    Interact, Interactable, Looting, UiMode,
    ai::{Mode, Scav},
    building::{self, BaseGrid, BuildAssets, BuildState},
    items::{Inventory, Item, ItemId},
    physics::Colliders,
    player::{Player, PlayerCamera, STAND_EYE, Vitals},
    sky::{DayClock, ExposureState},
    terrain::Terrain,
    weapons::{Hands, ViewRoot},
    world::WorldAssets,
};
use serde::Deserialize;
use bevy::{
    camera::SubCameraView,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
    io::Write,
    sync::{Mutex, OnceLock},
    time::Duration,
};


/// What made a noise this frame: a gunshot, by whom ("player" or "scav"), a "blast", a "build", a
/// "press", a "mag_in" and so on. Written out after each frame to `<out>/<shot>/shots.txt` as
/// "frame what" lines, which `trailer/cut.py` lays the sounds on (flashes are too small to find
/// reliably by eye).
static SHOTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Note a noise for the footage's list. Does nothing outside trailer mode.
pub fn log_shot(who: &'static str) {
    if active() {
        if let Ok(mut s) = SHOTS.lock() {
            s.push(who);
        }
    }
}

/// Camera moves: hide any tree standing within a few metres of the camera's path, so no trunk
/// or bough fills the frame as the camera passes it. (The sundown raid's first take was spoilt
/// by a backlit trunk right in front of the lens.) Trees come and go as the camera moves, so
/// this looks again every frame.
fn clear_camera_path(st: Res<Trailer>, terrain: Res<Terrain>, mut trees: Query<(&crate::world::ResourceNode, &mut Visibility)>) {
    let Some(&plan_i) = st.shots.get(st.cur) else { return };
    let View::Rail(keys) = &plans()[plan_i].view else { return };
    let path: Vec<Vec2> = keys.iter().map(|k| ground_at(&terrain, k.at).xz()).collect();
    // And what the camera looks along, as far as whatever it's looking at or 14 m of the way.
    let sight: Vec<[Vec2; 2]> = keys
        .iter()
        .map(|k| {
            let (a, b) = (ground_at(&terrain, k.at).xz(), ground_at(&terrain, k.look).xz());
            [a, a + (b - a).clamp_length_max(14.0)]
        })
        .collect();
    let felled = &plans()[plan_i];
    for (node, mut vis) in &mut trees {
        // (Not the one that's being felled.)
        if node.kind != crate::world::NodeKind::Tree || !felled.blows.is_empty() && node.collider.pos.xz().distance(felled.camp) < 3.0 {
            continue;
        }
        let q = node.collider.pos.xz();
        let near = |a: Vec2, b: Vec2| q.distance(a + (b - a) * ((q - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0));
        if path.windows(2).any(|w| near(w[0], w[1]) < 3.5) || sight.iter().any(|w| near(w[0], w[1]) < 1.6) {
            vis.set_if_neq(Visibility::Hidden);
        }
    }
}

/// After everything has fired this frame: add this frame's gunshots to the shot's list.
fn write_shots(st: Res<Trailer>) {
    let fired = SHOTS.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
    let Some((plan_i, k)) = st.last else { return };
    if fired.is_empty() {
        return;
    }
    let path = format!("{}/{}/shots.txt", st.out, plans()[plan_i].name);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        for who in fired {
            let _ = writeln!(f, "{k} {who}");
        }
    }
}

/// `HOLDOUT_TRAILER_PREVIEW=1`: a few warm-up frames and one saved frame per shot, to check
/// the framing quickly.
fn preview() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HOLDOUT_TRAILER_PREVIEW").is_ok())
}

fn frames(plan: &Plan) -> u32 {
    if preview() { 1 } else { last_frame(&plan.name).map_or(plan.frames, |n| n.min(plan.frames)) }
}

/// `HOLDOUT_TRAILER=scavs_firing:69` stops that shot after frame 69, when the edit needs no more.
fn last_frame(name: &str) -> Option<u32> {
    let part = part_wanted(name)?;
    part.split_once('-').map_or(part, |p| p.1).parse().ok()
}

/// `HOLDOUT_TRAILER=fp_reload:72-108` only draws and saves from frame 72, when the edit comes in
/// late. (What's heard before then still goes in the shot's list.)
fn first_frame(name: &str) -> u32 {
    if preview() { 1 } else { part_wanted(name).and_then(|p| p.split_once('-')?.0.parse().ok()).unwrap_or(1) }
}

fn part_wanted(name: &str) -> Option<&'static str> {
    static WANT: OnceLock<String> = OnceLock::new();
    let want = WANT.get_or_init(|| std::env::var("HOLDOUT_TRAILER").unwrap_or_default());
    want.split(',').filter_map(|w| w.trim().split_once(':')).find(|w| w.0 == name).map(|w| w.1)
}

fn warm(plan: &Plan) -> u32 {
    if preview() { plan.warm.min(6) } else { plan.warm }
}
const FPS: f64 = 24.0;

/// Frames for each second of the game: `HOLDOUT_TRAILER_FPS`, fewer to get through a long scene
/// quickly when it's only being looked over.
fn fps() -> f64 {
    static F: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("HOLDOUT_TRAILER_FPS").ok().and_then(|f| f.parse().ok()).unwrap_or(FPS))
}

/// Where the night-raid base goes, in 3 m build cells: x 9..18, z 6..12 in the spawn clearing.
const BASE_CELLS: (i32, i32, i32, i32) = (3, 2, 3, 2);

pub fn active() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HOLDOUT_TRAILER").is_ok())
}

/// The height kept of a 900-line picture for a 2.39:1 trailer.
pub const WIDE_H: u32 = 670;

/// With `HOLDOUT_TRAILER_WIDE` set only the strip the trailer shows is drawn, which is quicker.
/// Not for shots with the interface in them: it would be laid out for the strip.
pub fn wide() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| active() && std::env::var("HOLDOUT_TRAILER_WIDE").is_ok())
}

/// Aim each new camera at the middle strip of the full picture, so the framing doesn't change.
fn letterbox(mut cams: Query<&mut Camera, (Added<Camera3d>, crate::figure::InTheWorld)>) {
    for mut cam in &mut cams {
        cam.sub_camera_view = Some(SubCameraView {
            full_size: UVec2::new(1600, 900),
            offset: Vec2::new(0.0, (900 - WIDE_H) as f32 / 2.0),
            size: UVec2::new(1600, WIDE_H),
        });
    }
}

/// What the camera does.
#[derive(Clone, Debug, Deserialize)]
enum View {
    /// First person from `at` looking at `look` ([x, z, height above ground]) unless a target
    /// scav is set, holding `gun`.
    Fp {
        at: Vec2,
        look: [f32; 3],
        #[serde(default)]
        gun: Option<ItemId>,
        #[serde(default)]
        ads: bool,
    },
    /// Along a rail through these points, in step with the saved frames.
    Rail(Vec<Key>),
    /// The intro's own camera between these two intro times (seconds).
    Intro { from: f32, to: f32 },
}

/// A point on a rail: where the camera is and what it looks at ([x, z, height above ground]).
/// With two points it goes straight from one to the other at one speed. With more it takes a
/// smooth curve through them.
#[derive(Clone, Debug, Deserialize)]
struct Key {
    at: [f32; 3],
    look: [f32; 3],
    /// The saved frame it's here on. Points without one are spread evenly.
    #[serde(default)]
    frame: Option<f32>,
    /// How wide the lens is, in degrees top to bottom. The film's own, if it isn't said.
    #[serde(default)]
    lens: Option<f32>,
}

/// A scav placed for a shot, `at` relative to `camp`: fighting the player or standing calm,
/// with `hp` left. `target` marks the one a first-person shot aims at.
#[derive(Clone, Copy, Debug, Deserialize)]
struct Foe {
    at: Vec2,
    #[serde(default)]
    fight: bool,
    /// Fights as he would in the game, cover and all, going wherever that takes him.
    #[serde(default)]
    free: bool,
    #[serde(default = "whole")]
    hp: f32,
    #[serde(default)]
    target: bool,
    /// Fights in the open from the start, as raiders do (they fight through the opening grace
    /// period that keeps ordinary scavs quiet).
    #[serde(default)]
    raid: bool,
    /// On the move to here (relative to the camp) at a jog, instead of standing.
    #[serde(default)]
    goal: Option<Vec2>,
    /// Rounds left in the gun, to see it run dry.
    #[serde(default)]
    rounds: Option<u32>,
    /// One of the Garrison's, in their kit.
    #[serde(default)]
    garrison: bool,
    /// Whose he is. With `free` on both sides, two of them have it out.
    #[serde(default)]
    side: Option<crate::factions::Side>,
    /// What he carries, instead of whatever he'd have picked up.
    #[serde(default)]
    gun: Option<ItemId>,
    /// One of the city chiefs (which of `chiefs::CHIEFS`), in all they wear.
    #[serde(default)]
    chief: Option<u8>,
    /// Fighting, he keeps within this many metres of where he's put, so the camera doesn't lose him.
    #[serde(default)]
    leash: Option<f32>,
    /// What they're passing the time with, and which way they face at it.
    #[serde(default)]
    act: Option<(crate::campworks::Act, f32)>,
    /// The saved frames he's hit on, by rounds from where the player's standing (0 for none). The
    /// last of them is the end of him.
    #[serde(default)]
    hit: [u32; 4],
}

fn whole() -> f32 {
    100.0
}

/// A grenade thrown in a shot: on which frame since it was set up (warm-up counts), what, from
/// where to where, and its fuse.
#[derive(Clone, Copy, Debug, Deserialize)]
struct Lob {
    k: u32,
    what: ItemId,
    from: [f32; 3],
    to: [f32; 3],
    fuse: f32,
}

/// The pickup, with its lamps on, going along the road between two places at `speed` metres a second.
/// `inside` puts you at the wheel, looking `look` radians up (or down) from level; otherwise the
/// camera's wherever `view` has it.
#[derive(Clone, Copy, Debug, Deserialize)]
struct Outing {
    from: Vec2,
    to: Vec2,
    speed: f32,
    #[serde(default)]
    inside: bool,
    #[serde(default)]
    look: f32,
    /// Which of them (`LEFT` in drive.rs).
    #[serde(default)]
    which: usize,
}

#[derive(Clone, Debug, Deserialize)]
struct Plan {
    name: String,
    /// Time of day (0..1, 0.5 = noon).
    time: f32,
    warm: u32,
    /// Frames saved (24 per second).
    frames: u32,
    view: View,
    camp: Vec2,
    #[serde(default)]
    foes: Vec<Foe>,
    /// Saved frames (1-based, inclusive ranges) with the trigger held.
    #[serde(default)]
    fire: Vec<(u32, u32)>,
    /// Saved frames with W held (0 = from the start of the warm-up).
    #[serde(default)]
    walk: Option<(u32, u32)>,
    /// First person: keys held down between these saved frames (0 = from the start of the warm-up),
    /// to step, lean, crouch and run with.
    #[serde(default)]
    hold: Vec<(crate::settings::Action, u32, u32)>,
    /// Build mode: place a foundation on these saved frames.
    #[serde(default)]
    build: Vec<u32>,
    /// Camera shots: where the scavs think you are (they fire at it), if not the camera.
    #[serde(default)]
    decoy: Option<Vec2>,
    /// A lit campfire set down at the start of filming.
    #[serde(default)]
    campfire: Option<Vec2>,
    /// Turn to the nearest thing to search ahead and open it on this saved frame.
    #[serde(default)]
    loot: Option<u32>,
    /// Keep the HUD and windows on screen.
    #[serde(default)]
    ui: bool,
    /// Parts on the gun.
    #[serde(default)]
    parts: Vec<ItemId>,
    #[serde(default)]
    lobs: Vec<Lob>,
    /// Sandbags stacked where these are, and which way round (0 is lengthways along x).
    #[serde(default)]
    bags: Vec<(Vec2, f32)>,
    /// The gun is dry by this saved frame, and R is pressed.
    #[serde(default)]
    reload: Option<u32>,
    /// Something else in your hands from this saved frame on.
    #[serde(default)]
    swap: Vec<(u32, ItemId)>,
    /// The jump key's pressed on this saved frame (with `walk`, you go over what's ahead).
    #[serde(default)]
    jump: Option<u32>,
    /// Rounds pressed into the gun's magazine in your lap: one goes in on each of these saved
    /// frames, and the hands stay on it to the end of the shot.
    #[serde(default)]
    press: Vec<u32>,
    /// The raid base stands in the clearing (for the whole run of shots).
    #[serde(default)]
    base: bool,
    /// Your banner is up over the site nearest `camp`.
    #[serde(default)]
    own: bool,
    /// Under the clear sky instead of the overcast one, with this share of the usual mist.
    #[serde(default)]
    clear: Option<f32>,
    /// The pickup goes along the road by itself.
    #[serde(default)]
    drive: Option<Outing>,
    /// Stand at arm's length from the tree, rock or ore nearest `camp`, the sun behind you.
    #[serde(default)]
    node: Option<crate::world::NodeKind>,
    /// Camera shots: the tree or rock nearest `camp` takes a blow on each of these saved frames.
    #[serde(default)]
    blows: Vec<u32>,
    /// Every point above is counted from here instead of the middle of the map, along (x) and
    /// across (z) something turned this far from east towards south: a town's streets, say.
    #[serde(default)]
    from: Option<(Vec2, f32)>,
    /// Night goggles on your head, swung down on this saved frame (0 has them down already).
    #[serde(default)]
    goggles: Option<u32>,
    /// Field glasses up from this saved frame to that one.
    #[serde(default)]
    glasses: Option<(u32, u32)>,
    /// Tripwires of yours: where, and which way round.
    #[serde(default)]
    wires: Vec<(Vec2, f32)>,
    /// The journal's page of skills is open, and they climb as it runs.
    #[serde(default)]
    skills: bool,
    /// Working out on one of these, stood at `camp`. (`fire` is when you put your back into it.)
    #[serde(default)]
    gym: Option<building::Piece>,
}

impl Plan {
    /// Its points as they are on the map.
    fn placed(mut self) -> Self {
        let Some((at, turn)) = self.from.take() else { return self };
        let f = crate::region::Frame { at, turn };
        let up = |p: &mut [f32; 3]| (p[0], p[1]) = f.out(Vec2::new(p[0], p[1])).into();
        match &mut self.view {
            View::Fp { at, look, .. } => {
                *at = f.out(*at);
                up(look);
            }
            View::Rail(keys) => keys.iter_mut().for_each(|k| {
                up(&mut k.at);
                up(&mut k.look);
            }),
            View::Intro { .. } => {}
        }
        for p in [Some(&mut self.camp), self.decoy.as_mut(), self.campfire.as_mut()].into_iter().flatten() {
            *p = f.out(*p);
        }
        for l in &mut self.lobs {
            up(&mut l.from);
            up(&mut l.to);
        }
        // (Where the scavs are is counted from the camp already, so these only turn.)
        for p in self.foes.iter_mut().flat_map(|f| [Some(&mut f.at), f.goal.as_mut()]).flatten() {
            *p = Vec2::from_angle(turn).rotate(*p);
        }
        for (at, yaw) in &mut self.wires {
            (*at, *yaw) = (f.out(*at), *yaw - turn);
        }
        for (at, yaw) in &mut self.bags {
            (*at, *yaw) = (f.out(*at), *yaw - turn);
        }
        for (_, yaw) in self.foes.iter_mut().filter_map(|f| f.act.as_mut()) {
            *yaw -= turn;
        }
        self
    }
}

/// Every shot there is, from `trailer/shots.ron`: what they are, where the camera goes, who's in
/// them and what happens on which frame. Nothing needs compiling again to change one.
fn plans() -> &'static [Plan] {
    static ALL: OnceLock<Vec<Plan>> = OnceLock::new();
    ALL.get_or_init(|| {
        let path = std::env::var("HOLDOUT_TRAILER_SHOTS").unwrap_or_else(|_| "trailer/shots.ron".into());
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("trailer: can't read {path}: {e}"));
        let all: Vec<Plan> = ron::from_str(&text).unwrap_or_else(|e| panic!("trailer: {path}: {e}"));
        all.into_iter().map(Plan::placed).collect()
    })
}


/// The fort that goes up in `build_fort`: where, the saved frame its first piece appears on, and
/// how many pieces a frame.
const FORT: ((f32, f32), u32, f32) = ((9.0, 0.0), 3, 0.62);


#[derive(Resource)]
struct Trailer {
    out: String,
    shots: Vec<usize>,
    cur: usize,
    /// Frames since start, and since the current shot began.
    frame: u32,
    k: u32,
    staged: bool,
    foes: Vec<(Entity, Foe)>,
    target: Option<Entity>,
    /// Yaw the build shot sweeps from.
    base_yaw: f32,
    /// What the looting shot opens.
    loot_target: Option<Entity>,
    done_at: Option<u32>,
    /// The shot and saved frame number of the frame being made, if it is saved.
    last: Option<(usize, u32)>,
    /// Time is stopped until the shot's scenery has arrived (see `hold_still`).
    holding: bool,
    /// The buildings and woods round the shot are still going up, so there's nothing to draw yet.
    raising: bool,
    /// The shot's scavs have been put in.
    cast: bool,
    /// How many shots have had their scenery arrive.
    settled: usize,
    /// Frames since the one you are aiming at last showed himself.
    unseen: u32,
}

pub struct TrailerPlugin;

impl Plugin for TrailerPlugin {
    fn build(&self, app: &mut App) {
        if !active() {
            return;
        }
        let want = std::env::var("HOLDOUT_TRAILER").unwrap_or_default();
        let shots: Vec<usize> = if want.trim() == "all" { (0..plans().len()).collect() } else { want.split(',').filter_map(|w| plans().iter().position(|p| p.name == w.trim().split(':').next().unwrap_or_default())).collect() };
        let out = std::env::var("HOLDOUT_TRAILER_OUT").unwrap_or_else(|_| "footage".into());
        info!("trailer: filming {:?} into {out}", shots.iter().map(|&i| &plans()[i].name).collect::<Vec<_>>());
        // (There's a fight filmed on the shelter's own doorstep, where there never is one in the game.)
        app.insert_resource(crate::haven::Haven(Vec2::splat(1.0e6)));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / fps())))
            .insert_resource(Trailer { out, shots, cur: 0, frame: 0, k: 0, staged: false, foes: Vec::new(), target: None, base_yaw: 0.0, loot_target: None, done_at: None, last: None, holding: false, raising: false, cast: false, settled: 0, unseen: 0 })
            .add_systems(Update, hold_still.before(direct))
            .add_systems(Update, direct.before(crate::player::look).before(crate::weapons::aim_and_fire).before(crate::building::place))
            .add_systems(Update, open_fire.after(direct))
            .add_systems(Update, better_yourself.after(direct).before(crate::player::look))
            .add_systems(Update, drive_pickup.after(direct).before(crate::player::look))
            .add_systems(Update, frame_camera.after(crate::player::camera_motion).after(crate::weapons::aim_and_fire))
            // (After everything that builds panels, or a new one shows for a single frame.)
            .add_systems(PostUpdate, hide_hud.before(bevy::ui::UiSystems::Layout))
            .add_systems(Update, (clear_camera_path, rest_camera.after(direct)))
            .add_systems(Update, letterbox.run_if(wide))
            .add_systems(Last, write_shots);
    }
}

/// Rounds for the ones who are to be hit on cue, when the camera isn't behind the gun.
fn open_fire(mut commands: Commands, st: Res<Trailer>, fx: Option<Res<crate::weapons::FxAssets>>, me: Query<&Transform, (With<Player>, Without<Scav>)>, mut scavs: Query<(&Transform, &mut Scav), Without<Player>>) {
    use crate::ballistics::{Bullet, round, spawn_bullet};
    let (Some((_, now)), Some(fx), Ok(me)) = (st.last, fx, me.single()) else { return };
    for (e, f) in &st.foes {
        if now == 0 || !f.hit.contains(&now) {
            continue;
        }
        let Ok((t, mut s)) = scavs.get_mut(*e) else { continue };
        if f.hit.iter().max() == Some(&now) {
            s.hp = s.hp.min(1.0);
        }
        let from = me.translation + Vec3::Y * 1.4;
        // The middle of the chest, standing or kneeling, high and low by turns.
        let to = t.translation + s.skull * (0.68 + 0.04 * (now % 3) as f32);
        let r = round(ItemId::Ammo762x51);
        let dir = (to - from).normalize();
        spawn_bullet(&mut commands, &fx, Bullet::new(from, dir, r.speed, r, true, None), from, true);
        log_shot("player");
    }
}

/// Just after a shot is set up, stop time until its models, textures and shaders have all
/// arrived. Shots used to start with walls and ground still missing.
fn hold_still(
    mut st: ResMut<Trailer>,
    mut step: ResMut<TimeUpdateStrategy>,
    server: Res<AssetServer>,
    (surfaces, shaders): (Res<crate::surface::Surfaces>, Res<crate::surface::ShadersLeft>),
    scavs: Option<Res<crate::ai::ScavAssets>>,
    (place, cam): (crate::menu::Place, Query<&GlobalTransform, With<PlayerCamera>>),
    (mut raised, mut held, mut ready): (Local<u32>, Local<u32>, Local<u32>),
) {
    let hold = st.k == 1 && st.settled == st.cur && st.cur < st.shots.len();
    if hold && !st.cast {
        // First whatever stands there: a town takes a few hundred frames to go up, and none of
        // them are worth drawing.
        *raised += 1;
        let up = *raised > 4 && cam.single().is_ok_and(|c| place.ready_far(c.translation().xz()));
        (st.holding, st.raising) = (true, !up && *raised < 6000);
        if !st.raising {
            info!("trailer: the place is up after {} frames", *raised);
            *raised = 0;
        }
    } else if hold {
        let there = surfaces.load_progress(&server) >= 1.0 && scavs.is_none_or(|s| s.load_progress(&server) >= 1.0) && shaders.count() == 0;
        *held += 1;
        *ready = if there { *ready + 1 } else { 0 };
        // A few frames more once it's all there, for the renderer to take it in.
        st.holding = *held < 6 || (*ready < 4 && *held < 60);
        if !st.holding {
            info!("trailer: scenery ready after {} frames (shaders left {})", *held, shaders.count());
            st.settled += 1;
            (*held, *ready) = (0, 0);
        }
    } else {
        st.holding = false;
    }
    *step = TimeUpdateStrategy::ManualDuration(if st.holding { Duration::ZERO } else { Duration::from_secs_f64(1.0 / fps()) });
}

/// Most warm-up frames are only there for the scavs to get going, so they aren't drawn: that's a
/// third of the filming time saved. Drawing starts again a few frames before the first saved one.
fn rest_camera(st: Res<Trailer>, mut cam: Query<&mut Camera, With<PlayerCamera>>) {
    let draw = st.staged && !st.raising && (st.holding || st.shots.get(st.cur).is_none_or(|&i| st.k + 11 >= warm(&plans()[i]) + first_frame(&plans()[i].name)));
    for mut c in &mut cam {
        if c.is_active != draw {
            c.is_active = draw;
        }
    }
}

fn ground_at(t: &Terrain, p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], t.height(p[0], p[1]).max(t.water_at(p[0], p[1])) + p[2], p[1])
}

fn look_angles(from: Vec3, to: Vec3) -> (f32, f32) {
    let d = (to - from).normalize_or(Vec3::NEG_Z);
    ((-d.x).atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
}

/// Sets up each shot, steers the player and scavs, presses the buttons, and saves the frames.
#[allow(clippy::too_many_arguments)]
fn direct(
    mut commands: Commands,
    mut tr_state: ResMut<Trailer>,
    (mut clock, mut exposure, mut vitals, mut settings): (ResMut<DayClock>, ResMut<ExposureState>, ResMut<Vitals>, ResMut<crate::settings::Settings>),
    terrain: Res<Terrain>,
    mut player: Query<(&mut Player, &mut Transform), Without<Scav>>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav), Without<Player>>,
    (people, mut rng, mut ties): (Option<Res<crate::ai::ScavAssets>>, ResMut<crate::WorldRng>, ResMut<crate::factions::Ties>),
    (mut inv, mut hands, mut mode, mut build): (ResMut<Inventory>, ResMut<Hands>, ResMut<UiMode>, ResMut<BuildState>),
    (mut mouse, mut keys): (ResMut<ButtonInput<MouseButton>>, ResMut<ButtonInput<KeyCode>>),
    (ba, wa, mut colliders, mut grid): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>, ResMut<Colliders>, ResMut<BaseGrid>),
    (things, mut looting, mut throws): (Query<(Entity, &GlobalTransform, &Interactable), Without<crate::locks::Locked>>, ResMut<Looting>, MessageWriter<crate::grenade::Throw>),
    (binds, mut sight, mut wires): (Res<crate::settings::Binds>, ResMut<crate::night::Sight>, MessageWriter<crate::trips::Set>),
    (mut nodes, mut blows): (Query<(Entity, &mut crate::world::ResourceNode, &Transform, Option<&crate::world::TreeLook>), (Without<Scav>, Without<Player>, Without<crate::world::Depleted>)>, MessageWriter<crate::felling::Blow>),
    mut exit: MessageWriter<AppExit>,
) {
    let st = &mut *tr_state;
    st.last = None;
    st.frame += 1;
    clock.speed = 0.0;
    vitals.health = 100.0;
    vitals.hurt = 0.0;
    vitals.stamina = 100.0;
    // Let the world load before the first shot.
    if !st.staged {
        if st.frame < 48 || people.is_none() {
            return;
        }
        st.staged = true;
        for c in st.shots.iter().filter_map(|&i| plans()[i].campfire) {
            if let Some(wa) = &wa {
                crate::world::spawn_campfire(&mut commands, wa, Vec3::new(c.x, terrain.height(c.x, c.y), c.y), true);
            }
        }
        if st.shots.iter().any(|&i| plans()[i].base) {
            if let (Some(ba), Some(wa)) = (&ba, &wa) {
                let (i0, j0, w, h) = BASE_CELLS;
                crate::building::spawn_prefab_base(&mut commands, ba, wa, &mut colliders, &mut grid, &terrain, i0, j0, w, h, true);
                // A floodlight out front, facing them, and the generator that runs it round the side.
                for (piece, x, z, yaw) in [(building::Piece::Floodlight, 13.6, 15.4, -2.25), (building::Piece::Generator, 7.6, 10.0, 1.5)] {
                    let plan = building::Plan { piece, pos: Vec3::new(x, terrain.height(x, z), z), yaw, depth: 0.0, slot: building::Slot::Free };
                    let e = building::spawn_made(&mut commands, ba, wa, &mut colliders, &mut grid, plan, building::Make::Wood, true, None);
                    commands.entity(e).entry::<building::Structure>().and_modify(|mut s| {
                        if s.piece == building::Piece::Generator {
                            (s.fill, s.on) = (crate::power::TANK, true);
                        }
                    });
                }
            }
        }
    }
    if st.holding {
        // The place is up: put the shot's own scavs in it.
        if let (true, false, false, Some(people), Some(&i)) = (st.k == 1, st.raising, st.cast, &people, st.shots.get(st.cur)) {
            let plan = &plans()[i];
            for f in &plan.foes {
                let at = plan.camp + f.at;
                let at = Vec3::new(at.x, terrain.height(at.x, at.y), at.y);
                let role = if f.garrison { crate::ai::Role::Garrison } else { crate::ai::Role::Scav };
                let e = match f.side {
                    Some(side) => crate::ai::spawn_for(&mut commands, people, &terrain, at, at, f.raid, role, side, None, f.gun, &mut rng.0),
                    None => crate::ai::spawn_armed(&mut commands, people, &terrain, at, at, f.raid, role, f.gun, &mut rng.0),
                };
                if let Some(n) = f.chief {
                    crate::chiefs::dress(&mut commands, e, n);
                }
                if f.target {
                    st.target = Some(e);
                }
                st.foes.push((e, *f));
            }
            // And stand by the tree or rock it's about, which has only just grown there.
            if let (Some((_, n, t, _)), Ok((mut p, mut ptr))) = (plan.node.and_then(|kind| nodes.iter().filter(|n| n.1.kind == kind).min_by(|a, b| a.2.translation.xz().distance(plan.camp).total_cmp(&b.2.translation.xz().distance(plan.camp)))), player.single_mut()) {
                let off = if n.kind == crate::world::NodeKind::Tree { 1.3 } else { 1.0 + 0.9 * t.scale.x };
                let to = t.translation.xz();
                // With the sun over your shoulder, so what's being worked on is in the light.
                let sun = crate::sky::sun_at(plan.time).xz();
                let from = to + sun.normalize_or(Vec2::Y) * off;
                ptr.translation = Vec3::new(from.x, terrain.height(from.x, from.y) + 0.05, from.y);
                let low = if n.kind == crate::world::NodeKind::Tree { 1.5 } else { 0.5 * t.scale.y };
                (p.yaw, p.pitch) = look_angles(ptr.translation + Vec3::Y * STAND_EYE, t.translation + Vec3::Y * low);
                st.base_yaw = p.yaw;
            }
            if let (Some(ba), Some(wa)) = (&ba, &wa) {
                // (Two shots at one place share them.)
                let there: Vec<Vec2> = st.shots[..st.cur].iter().flat_map(|&i| plans()[i].bags.iter().map(|b| b.0)).collect();
                for &(at, yaw) in plan.bags.iter().filter(|b| !there.contains(&b.0)) {
                    let piece = building::Plan { piece: building::Piece::Sandbags, pos: Vec3::new(at.x, terrain.height(at.x, at.y), at.y), yaw, depth: 0.0, slot: building::Slot::Free };
                    building::spawn_made(&mut commands, ba, wa, &mut colliders, &mut grid, piece, building::Make::Wood, true, None);
                }
            }
            st.cast = true;
        }
        return;
    }
    // Move on to the next shot only once the last frame of this one has been drawn, so every
    // saved frame is framed by its own shot.
    if st.shots.get(st.cur).is_some_and(|&i| st.k >= warm(&plans()[i]) + frames(&plans()[i])) {
        info!("trailer: {} done", plans()[st.shots[st.cur]].name);
        st.cur += 1;
        st.k = 0;
        mouse.release_all();
        keys.release_all();
    }
    let Some(&plan_i) = st.shots.get(st.cur) else {
        // Give the last screenshots a few frames to be read back and written, then quit.
        let at = *st.done_at.get_or_insert(st.frame);
        if st.frame > at + 6 {
            info!("trailer: all shots filmed");
            exit.write(AppExit::Success);
        }
        return;
    };
    let plan = &plans()[plan_i];
    let Ok((mut p, mut ptr)) = player.single_mut() else { return };

    if st.k == 0 {
        info!("trailer: setting up {}", plan.name);
        clock.t = plan.time;
        exposure.snap = true;
        exposure.thinned = 1.0 - plan.clear.unwrap_or(1.0);
        (settings.weather, settings.overcast) = (false, plan.clear.is_none());
        if plan.own && let Some(c) = crate::factions::claims().min_by(|a, b| a.frame.at.distance(plan.camp).total_cmp(&b.frame.at.distance(plan.camp))) {
            ties.sites.insert(c.name.into(), crate::factions::Held { by: crate::factions::Side::Yours, guards: 2, since: -5.0, attack: None });
            ties.founded = true;
        }
        if plan.name == "supply_drop" {
            // Far enough into its fall to touch down on frame 57.
            if let Ok(mut ask) = crate::airdrop::ASK.lock() {
                *ask = Some((ground_at(&terrain, [2.5, 31.2, 0.0]), crate::airdrop::FALL - (warm(plan) + 57) as f32 / 24.0));
            }
        }
        *mode = UiMode::Play;
        build.active = false;
        hands.leave_off();
        mouse.release_all();
        keys.release_all();
        st.foes.clear();
        (st.target, st.unseen) = (None, 0);
        st.loot_target = None;
        looting.0 = None;
        // Nobody but the shot's own scavs, who are put in once the place is up.
        st.cast = false;
        for (e, ..) in &scavs {
            commands.entity(e).despawn();
        }
        if let View::Fp { at, look, gun, .. } = plan.view {
            let y = terrain.height(at.x, at.y);
            ptr.translation = Vec3::new(at.x, y + 0.05, at.y);
            p.vel = Vec3::ZERO;
            let eye = ptr.translation + Vec3::Y * STAND_EYE;
            let (yaw, pitch) = look_angles(eye, ground_at(&terrain, look));
            p.yaw = yaw;
            p.pitch = pitch;
            st.base_yaw = p.yaw;
            // (One that isn't in the kit takes the place of whatever's on your shoulder.)
            if let Some(g) = gun.filter(|g| inv.first_of(*g).is_none()) {
                inv.slots[crate::items::Slot::Primary.idx()] = Some(Item::loaded(g, g.magazine().map_or(0, |m| m.0)));
                if matches!(g, ItemId::M4 | ItemId::L85) && inv.add(Item::loaded(ItemId::M4Mag, 30)).is_some() {
                    if let Some(bag) = inv.grid_mut(crate::items::GridRef::Backpack) {
                        bag.items.clear();
                    }
                    inv.add(Item::loaded(ItemId::M4Mag, 30));
                }
            }
            inv.hands = gun.and_then(|g| inv.first_of(g));
            if let Some(it) = inv.hands.and_then(|u| inv.find_mut(u)) {
                it.mods = plan.parts.clone();
            }
            inv.dirty = true;
        } else {
            inv.hands = None;
        }
        inv.slots[crate::items::Slot::Eyes.idx()] = plan.goggles.map(|_| Item::new(ItemId::NightGoggles, 1));
        if plan.glasses.is_some() && inv.count(ItemId::FieldGlasses) == 0 {
            let _ = inv.add(Item::new(ItemId::FieldGlasses, 1));
        }
    }

    if st.k == 1 {
        for (e, f) in &st.foes {
            let Ok((_, _, mut s)) = scavs.get_mut(*e) else { continue };
            s.hp = f.hp;
            s.mag = f.rounds.unwrap_or(s.mag);
            s.raid = f.raid;
            s.holds = f.leash.filter(|_| f.free).map(|far| (plan.camp + f.at, far));
            s.awareness = if f.fight || f.free { 1.0 } else { 0.0 };
            s.mode = if f.fight || f.free { Mode::Engage } else { Mode::Idle };
            if let Some((act, yaw)) = f.act {
                s.post = Some(crate::campworks::Post { at: plan.camp + f.at, yaw, act });
                (s.posted, s.yaw) = (true, yaw);
            }
        }
        for &(at, yaw) in &plan.wires {
            wires.write(crate::trips::Set { at: Vec3::new(at.x, terrain.height(at.x, at.y), at.y), yaw, yours: true });
        }
    }

    if let (true, Some(k), Some(ba), Some(wa)) = (plan.name == "build_fort", st.k.checked_sub(warm(plan)).map(|k| k + 1), &ba, &wa) {
        // However many pieces are due by this frame, less those by the last.
        let due = |k: u32| if preview() { k as usize * 100 } else { (k.saturating_sub(FORT.1 - 1) as f32 * FORT.2) as usize };
        for (piece, make) in crate::building::yard(&terrain, FORT.0).into_iter().take(due(k)).skip(due(k - 1)) {
            let e = crate::building::spawn_made(&mut commands, ba, wa, &mut colliders, &mut grid, piece, make, true, None);
            commands.entity(e).insert(crate::building::JustPut::new(0.21));
        }
    }
    for l in plan.lobs.iter().filter(|l| l.k == st.k) {
        let (from, to) = (ground_at(&terrain, l.from), ground_at(&terrain, l.to));
        throws.write(crate::grenade::Throw { kind: l.what, from, vel: crate::grenade::lob(from, to), by_player: true, fuse: Some(l.fuse), show: false });
    }

    // Keep the cast in character; anyone else stays calm and out of it.
    let player_pos = ptr.translation;
    let camp3 = Vec3::new(plan.camp.x, terrain.height(plan.camp.x, plan.camp.y), plan.camp.y);
    for (e, mut t, mut s) in &mut scavs {
        match st.foes.iter().find(|f| f.0 == e).map(|f| f.1) {
            // Left to it.
            Some(f) if f.free => {
                // (But they've just seen you, and know what you're about.)
                if !s.dead && f.side.is_none() && st.k <= warm(plan) {
                    s.last_seen = Some(player_pos);
                    s.awareness = 1.0;
                }
            }
            Some(f) if f.fight => {
                if !s.dead {
                    s.mode = Mode::Engage;
                    s.awareness = 1.0;
                    s.last_seen = Some(player_pos);
                    // Stand and fight in the open where the shot can see them.
                    s.cover = None;
                    s.cover_t = 99.0;
                    if let Some(far) = f.leash {
                        let post = plan.camp + f.at;
                        let at = post + (t.translation.xz() - post).clamp_length_max(far);
                        (t.translation.x, t.translation.z) = (at.x, at.y);
                    }
                }
            }
            Some(f) if f.goal.is_some() => {
                if !s.dead {
                    let g = f.goal.unwrap_or_default();
                    s.mode = Mode::Search;
                    s.awareness = 0.0;
                    s.cover = None;
                    s.last_seen = Some(camp3 + Vec3::new(g.x, 0.0, g.y));
                }
            }
            Some(_) => {
                if !s.dead {
                    s.mode = Mode::Idle;
                    s.awareness = 0.0;
                    s.last_seen = None;
                    s.goal = s.home;
                    s.idle_t = 99.0;
                    t.translation = s.home.with_y(t.translation.y);
                }
            }
            None => {
                s.awareness = 0.0;
                s.last_seen = None;
                if matches!(s.mode, Mode::Engage | Mode::Search) {
                    s.mode = Mode::Idle;
                }
            }
        }
    }

    // First person: aim, walk, shoot and build on cue.
    let saved = st.k.checked_sub(warm(plan)).map(|k| k + 1);
    if saved.is_some_and(|k| plan.blows.contains(&k))
        && let Some(wa) = &wa
        && let Some((e, mut n, t, look)) = nodes.iter_mut().min_by(|a, b| a.2.translation.xz().distance(plan.camp).total_cmp(&b.2.translation.xz().distance(plan.camp)))
    {
        // From whichever side `decoy` is on.
        let from = plan.decoy.unwrap_or(plan.camp + Vec2::Y * 2.0);
        let dir = (t.translation.xz() - from).normalize_or(Vec2::X);
        let dir = Vec3::new(dir.x, -0.2, dir.y);
        let tool = if n.kind == crate::world::NodeKind::Tree { ItemId::Hatchet } else { ItemId::Pickaxe };
        let at = t.translation + Vec3::Y * 1.1 - dir * 0.3 * t.scale.x;
        let force = n.hp / 20.0 / plan.blows.iter().filter(|b| Some(**b) >= saved).count() as f32;
        _ = crate::world::harvest_hit(&mut commands, &mut colliders, &terrain, e, &mut n, t, look, Vec3::new(from.x, at.y, from.y), tool, wa, (1.0, force + 0.001), &mut rng.0);
        blows.write(crate::felling::Blow { node: e, kind: n.kind, at, normal: -dir, dir, left: (n.hp / n.max).max(0.0), theirs: false });
    }
    sight.goggles = plan.goggles.is_some_and(|g| saved.unwrap_or(0) >= g);
    let glasses = binds.key(crate::settings::Action::Glasses);
    if plan.glasses.is_some_and(|(a, b)| saved.is_some_and(|k| (a..=b).contains(&k))) {
        keys.press(glasses);
    } else {
        keys.release(glasses);
    }
    if let View::Fp { ads, .. } = plan.view {
        hands.force_ads = ads;
        let eye = ptr.translation + Vec3::Y * STAND_EYE;
        let in_burst = saved.is_some_and(|k| plan.fire.iter().any(|&(a, b)| k >= a && k <= b));
        let target_up = st.target.and_then(|e| scavs.get(e).ok()).is_some_and(|t| !t.2.dead);
        // Between bursts, once the target is down, swing to the next scav still fighting.
        if !target_up && !in_burst && saved.is_some() {
            if let Some(next) = st.foes.iter().find(|(e, f)| f.fight && scavs.get(*e).is_ok_and(|t| !t.2.dead)) {
                st.target = Some(next.0);
            }
        }
        // Against those who fight by their own wits, whoever's showing: the nearest to where the
        // gun already points. With nobody to shoot at, it stays where the last of them went.
        let free = st.foes.iter().any(|f| f.1.free);
        let shows = |e: Entity| scavs.get(e).is_ok_and(|t| !t.2.dead && t.2.sees);
        st.unseen = if st.target.is_some_and(shows) { 0 } else { st.unseen + 1 };
        if free && (st.unseen > 7 || !target_up) {
            let off = |e: Entity| scavs.get(e).map_or(9.0, |t| ((look_angles(eye, t.1.translation + Vec3::Y).0 - p.yaw + PI).rem_euclid(TAU) - PI).abs());
            if let Some(next) = st.foes.iter().map(|f| f.0).filter(|e| shows(*e)).min_by(|a, b| off(*a).total_cmp(&off(*b))) {
                (st.target, st.unseen) = (Some(next), 0);
            }
        }
        if let Some(target) = st.target.and_then(|e| scavs.get(e).ok()) {
            let (mut yaw, mut pitch) = look_angles(eye, target.1.translation + if free { target.2.skull * 0.76 } else { Vec3::Y * 1.3 });
            // Snap on the setup frame, then track: a swing to a new target takes a few frames.
            let mut ease = if st.k == 0 { 1.0 } else { 0.3 };
            if free {
                // A pair of hands, not a machine: a little behind, and never quite still.
                let t = st.k as f32 / fps() as f32;
                yaw += 0.0035 * (t * 2.3).sin() + 0.002 * (t * 5.1 + 1.0).sin();
                pitch += 0.003 * (t * 2.9 + 0.6).sin();
                ease = if st.k <= 1 { 1.0 } else if st.unseen > 0 { 0.0 } else { 0.2 };
            }
            let dy = (yaw - p.yaw + PI).rem_euclid(TAU) - PI;
            p.yaw += dy * ease;
            p.pitch += (pitch - p.pitch) * ease;
            if !free {
                (p.recoil, p.recoil_hold) = (default(), Vec2::ZERO);
            }
        }
        // The magazine in your lap, and rounds going into it on their frames.
        if !plan.press.is_empty() {
            let now = saved.unwrap_or(0);
            let secs = |k: u32| 1.0 + k as f32 / FPS as f32;
            let next = plan.press.iter().find(|k| **k > now).map_or(60.0, |k| secs(*k));
            hands.thumb = Some(crate::weapons::Thumb { t: secs(now), next, every: 0.55 });
            if saved.is_some_and(|k| plan.press.contains(&k)) {
                log_shot("press");
            }
        }
        let trigger = in_burst && (target_up || plan.foes.is_empty()) && (!free || st.unseen < 8);
        for &(what, a, b) in &plan.hold {
            let key = binds.key(what);
            if saved.map_or(a == 0, |k| (a..=b).contains(&k)) {
                keys.press(key);
            } else {
                keys.release(key);
            }
        }
        if plan.reload.is_some() && saved == plan.reload {
            if let Some(uid) = inv.hand_item().map(|i| i.uid) {
                if let Some(it) = inv.find_mut(uid) {
                    it.loaded = 0;
                }
            }
            keys.press(KeyCode::KeyR);
        } else {
            keys.release(KeyCode::KeyR);
        }
        if let Some((_, id)) = plan.swap.iter().find(|s| Some(s.0) == saved) {
            inv.hands = inv.first_of(*id);
            inv.dirty = true;
        }
        if plan.jump.is_some() && saved == plan.jump {
            keys.press(KeyCode::Space);
        } else {
            keys.release(KeyCode::Space);
        }
        if trigger {
            mouse.press(MouseButton::Left);
        } else if plan.build.is_empty() {
            mouse.release(MouseButton::Left);
        }
        let walking = plan.walk.is_some_and(|(a, b)| saved.map_or(a == 0, |k| k >= a && k <= b));
        if walking {
            keys.press(KeyCode::KeyW);
        } else {
            keys.release(KeyCode::KeyW);
        }
        // Looting: pick the nearest thing to search ahead, turn to it, then open it.
        if let (Some(open_at), Some(k)) = (plan.loot, saved) {
            if k + 18 >= open_at && st.loot_target.is_none() {
                let fwd = Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos());
                st.loot_target = things
                    .iter()
                    .filter(|(_, _, it)| it.kind == Interact::Loot)
                    .map(|(e, gt, it)| (e, gt.translation() + Vec3::Y * it.radius * 0.6))
                    .filter(|(_, c)| c.distance(eye) < 5.0 && (*c - eye).with_y(0.0).normalize_or_zero().dot(fwd) > 0.5)
                    .min_by(|a, b| a.1.distance(eye).total_cmp(&b.1.distance(eye)))
                    .map(|(e, _)| e);
            }
            if let Some((_, gt, it)) = st.loot_target.and_then(|e| things.get(e).ok()) {
                let (yaw, pitch) = look_angles(eye, gt.translation() + Vec3::Y * it.radius * 0.6);
                let dy = (yaw - p.yaw + PI).rem_euclid(TAU) - PI;
                p.yaw += dy * 0.22;
                p.pitch += (pitch - p.pitch) * 0.22;
            }
            if k == open_at {
                if let Some(e) = st.loot_target {
                    looting.0 = Some(e);
                    *mode = UiMode::Inventory;
                }
            }
        }
        if !plan.build.is_empty() {
            build.active = true;
            build.sel = 0;
            // Sweep a little to the right between the two foundations.
            let k = saved.unwrap_or(0) as f32;
            p.yaw = st.base_yaw - (((k - 20.0) / 28.0).clamp(0.0, 1.0)) * 0.55;
            if saved.is_some_and(|k| plan.build.contains(&k)) {
                mouse.press(MouseButton::Left);
            } else {
                mouse.release(MouseButton::Left);
            }
        }
    } else {
        hands.force_ads = false;
    }

    if let Some(k) = saved {
        let path = format!("{}/{}/f_{:04}.png", st.out, plan.name, k);
        if k == 1 {
            for (e, f) in &st.foes {
                match scavs.get(*e) {
                    Ok((_, t, s)) => info!("trailer: one of them is at {:.1}, sent to {:.1}, {:?}{}", t.translation, plan.camp + f.at, s.mode, if s.dead { ", dead" } else { "" }),
                    Err(_) => warn!("trailer: one of them is gone"),
                }
            }
            let _ = std::fs::create_dir_all(format!("{}/{}", st.out, plan.name));
            let _ = std::fs::remove_file(format!("{}/{}/shots.txt", st.out, plan.name));
        }
        if k >= first_frame(&plan.name) {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    }
    st.last = saved.map(|k| (plan_i, k));
    st.k += 1;
}

/// The shots of skills climbing, and of what makes them climb.
#[allow(clippy::too_many_arguments)]
fn better_yourself(
    mut commands: Commands,
    st: Res<Trailer>,
    terrain: Res<Terrain>,
    (ba, wa): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    (mut skills, mut journal): (ResMut<crate::skills::Skills>, ResMut<crate::journal::Journal>),
    (mut mode, mut workout): (ResMut<UiMode>, ResMut<crate::gym::Workout>),
    pieces: Query<&building::Structure>,
    mut at: Local<Option<(usize, Entity, bool)>>,
) {
    let Some((cur, plan)) = st.shots.get(st.cur).map(|&i| (st.cur, &plans()[i])) else { return };
    if st.k == 0 || st.holding {
        return;
    }
    if plan.skills {
        let far = (st.k as f32 - warm(plan) as f32).max(0.0) / plan.frames as f32;
        let full = crate::skills::Skills::sample();
        // Each in its own time, so that they don't all go up together.
        let now = crate::skills::Skills(std::array::from_fn(|i| full.0[i] * (0.25 + far * (0.9 + 0.13 * (i * 7 % 11) as f32)).min(1.0)));
        // (A new page is a frame behind, so not every frame.)
        if *mode != UiMode::Journal || st.k % 3 == 0 {
            *skills = now;
            journal.open_at(crate::journal::Tab::Skills);
        }
        *mode = UiMode::Journal;
    }
    if let (Some(piece), Some(ba), Some(wa)) = (plan.gym, &ba, &wa) {
        if at.is_none_or(|a| a.0 != cur) {
            let pos = Vec3::new(plan.camp.x, terrain.height(plan.camp.x, plan.camp.y), plan.camp.y);
            let spot = building::Plan { piece, pos, yaw: 0.0, depth: 0.0, slot: building::Slot::Free };
            let e = building::spawn_made(&mut commands, ba, wa, &mut colliders, &mut grid, spot, building::Make::Wood, true, None);
            *at = Some((cur, e, false));
        }
        // (Once it's stood there.)
        if let Some((_, e, begun @ false)) = at.as_mut()
            && let Ok(s) = pieces.get(*e)
        {
            workout.begin(*e, piece, (s.plan.pos, 0.0));
            *begun = true;
        }
        *mode = UiMode::Workout;
    }
}

/// Gets the pickup going for a shot that wants it, and keeps your eyes on the road.
#[allow(clippy::type_complexity)]
fn drive_pickup(
    mut commands: Commands,
    st: Res<Trailer>,
    terrain: Res<Terrain>,
    mut trucks: ParamSet<(Query<(Entity, &crate::drive::Truck, &Children)>, Query<(&mut crate::drive::Truck, &mut Transform), Without<Player>>)>,
    things: Query<&Interactable>,
    mut uses: MessageWriter<crate::drive::Use>,
    mut player: Query<&mut Player>,
    (people, drivers): (Option<Res<crate::ai::ScavAssets>>, Query<Entity, With<crate::limbs::AtTheWheel>>),
    mut going: Local<Option<usize>>,
) {
    let Some((cur, d)) = st.shots.get(st.cur).and_then(|&i| Some((st.cur, plans()[i].drive?))) else {
        if going.take().is_some() {
            commands.remove_resource::<crate::drive::Chauffeur>();
            drivers.iter().for_each(|e| commands.entity(e).despawn());
        }
        return;
    };
    // (`direct` has just set the shot up, and time stands still until the place is there.)
    // (The trucks may be a few frames behind the place itself.)
    if st.k >= 1 && !st.raising && *going != Some(cur) && trucks.p0().iter().any(|t| t.1.is(d.which)) {
        let door = crate::drive::doors(&trucks.p0(), &things).get(d.which).map(|d| d.1);
        let c = crate::drive::Chauffeur::new(d.which, d.from, d.to, d.speed);
        for (mut t, mut tr) in &mut trucks.p1() {
            if t.is(d.which) {
                c.set_off(&mut t, &mut tr, &terrain);
            }
        }
        commands.insert_resource(c);
        drivers.iter().for_each(|e| commands.entity(e).despawn());
        if let (true, Some(door)) = (d.inside, door) {
            uses.write(crate::drive::Use(door, Interact::Drive));
        }
        if let (false, Some(a), Some((truck, ..))) = (d.inside, people, trucks.p0().iter().find(|t| t.1.is(d.which))) {
            // Seen from outside, there's somebody in it.
            commands.entity(truck).with_children(|t| {
                t.spawn((crate::limbs::AtTheWheel::default(), Transform::default(), Visibility::Hidden)).with_child((WorldAssetRoot(a.soldier()), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))));
            });
        }
        *going = Some(cur);
    }
    if d.inside && *going == Some(cur) {
        let Some(m) = crate::drive::doors(&trucks.p0(), &things).get(d.which).map(|d| d.2) else { return };
        for mut p in &mut player {
            // A little into the bend, as you look where you're going.
            (p.yaw, p.pitch) = (m.yaw - m.steer * 0.35, d.look);
        }
    }
}

/// Where a rail has the camera on saved frame `f` of `frames`, what it looks at, and its lens.
fn along(terrain: &Terrain, keys: &[Key], f: f32, frames: f32) -> (Vec3, Vec3, f32) {
    let last = keys.len().saturating_sub(1);
    let when = |i: usize| keys[i].frame.unwrap_or(1.0 + (frames - 1.0) * i as f32 / last.max(1) as f32);
    let lens = |i: usize| keys[i].lens.unwrap_or(crate::cinema::LENS);
    let (at, look) = (|i: usize| ground_at(terrain, keys[i].at), |i: usize| ground_at(terrain, keys[i].look));
    let i = (1..=last).find(|i| f < when(*i)).unwrap_or(last).max(1) - 1;
    if last == 0 || i >= last {
        return (at(last), look(last), lens(last));
    }
    let u = ((f - when(i)) / (when(i + 1) - when(i)).max(0.001)).clamp(0.0, 1.0);
    if last == 1 {
        return (at(0).lerp(at(1), u), look(0).lerp(look(1), u), lens(0).lerp(lens(1), u));
    }
    // A curve through all of them (Catmull-Rom), coming to rest at both ends.
    let curve = |p: &dyn Fn(usize) -> Vec3| {
        let (a, b, c, d) = (p(i.saturating_sub(1)), p(i), p(i + 1), p((i + 2).min(last)));
        let (m0, m1) = ((c - a) * 0.5, (d - b) * 0.5);
        let (u2, u3) = (u * u, u * u * u);
        b * (2.0 * u3 - 3.0 * u2 + 1.0) + m0 * (u3 - 2.0 * u2 + u) + c * (-2.0 * u3 + 3.0 * u2) + m1 * (u3 - u2)
    };
    (curve(&at), curve(&look), lens(i).lerp(lens(i + 1), u * u * (3.0 - 2.0 * u)))
}

/// Camera shots: put the camera on its move (after the player's own camera has been placed),
/// hide the rifle and use the cinema lens. First-person shots show the rifle.
#[allow(clippy::type_complexity)]
fn frame_camera(
    tr_state: Res<Trailer>,
    terrain: Res<Terrain>,
    mut player: Query<(&mut Player, &mut Transform), Without<PlayerCamera>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerCamera>>,
    mut view: Query<&mut Visibility, With<ViewRoot>>,
) {
    let Some(&plan_i) = tr_state.shots.get(tr_state.cur) else { return };
    let plan = &plans()[plan_i];
    // Progress through the saved frames (warm-up frames hold the start). A preview frame shows
    // the middle of the move.
    let u = if preview() { 0.5 } else { (tr_state.k as f32 - warm(plan) as f32).max(0.0) / (plan.frames as f32 - 1.0) };
    let mut lens = crate::cinema::LENS;
    let pose = match plan.view {
        View::Fp { .. } => None,
        View::Rail(ref keys) => {
            let (at, look, l) = along(&terrain, keys, u * (plan.frames as f32 - 1.0) + 1.0, plan.frames as f32);
            lens = l;
            Some((at, look))
        }
        View::Intro { from, to } => Some(crate::cinema::intro_pose(&terrain, from + (to - from) * u.clamp(0.0, 1.0))),
    };
    // (At the bag your hands are fists, not whatever was in them.)
    let hide = pose.is_some() || plan.gym.is_some();
    for mut v in &mut view {
        v.set_if_neq(if hide { Visibility::Hidden } else { Visibility::Inherited });
    }
    let (Some((pos, look)), Ok((mut p, mut tr)), Ok((mut ct, mut proj))) = (pose, player.single_mut(), cam.single_mut()) else { return };
    let (yaw, pitch) = look_angles(pos, look);
    p.vel = Vec3::ZERO;
    if let Some(d) = plan.decoy {
        // The player stands at the decoy (the scavs aim at the player's eye in trailer mode,
        // see `ai`) and the camera is moved out to the shot from there.
        let feet = Vec3::new(d.x, terrain.height(d.x, d.y) + 0.3, d.y);
        p.yaw = 0.0;
        p.pitch = 0.0;
        tr.translation = feet;
        tr.rotation = Quat::IDENTITY;
        ct.translation = pos - feet;
        ct.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    } else {
        p.yaw = yaw;
        p.pitch = pitch;
        tr.translation = pos - Vec3::Y * STAND_EYE;
        tr.rotation = Quat::from_rotation_y(yaw);
        ct.translation = Vec3::Y * STAND_EYE;
        ct.rotation = Quat::from_rotation_x(pitch);
    }
    if let Projection::Perspective(pp) = proj.as_mut() {
        pp.fov = lens.to_radians();
    }
}

/// No HUD, help text or notices in the footage, except in shots that want them (each hidden
/// panel gets its own display back).
fn hide_hud(
    tr_state: Res<Trailer>,
    mut nodes: Query<(Entity, &mut Node, Has<crate::minimap::MapRoot>), Without<ChildOf>>,
    mut hidden: Local<HashMap<Entity, Display>>,
    mut help: ResMut<crate::hud::HelpTimer>,
) {
    // The F1 help card never belongs in footage, and the mini map stays out even in the shots
    // that show the HUD (only the bars and the panels are wanted there).
    help.0 = 0.0;
    let ui = tr_state.shots.get(tr_state.cur).is_some_and(|&i| plans()[i].ui);
    for (e, mut n, map) in &mut nodes {
        if ui && !map {
            if let Some(d) = hidden.remove(&e) {
                n.display = d;
            }
        } else if n.display != Display::None {
            hidden.insert(e, n.display);
            n.display = Display::None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shots_file_reads_and_makes_sense() {
        let all = plans();
        assert!(all.len() >= 19);
        for (i, p) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|o| o.name != p.name), "two shots called {}", p.name);
            assert!((0.0..1.0).contains(&p.time) && p.frames > 0, "{}", p.name);
            assert!(p.fire.iter().all(|(a, b)| a <= b && *b <= p.frames), "{}: fires after it ends", p.name);
            assert!(p.press.iter().chain(&p.reload).chain(&p.loot).all(|k| *k <= p.frames), "{}: a cue after it ends", p.name);
            if let View::Rail(keys) = &p.view {
                assert!(!keys.is_empty(), "{}: a rail with no points", p.name);
                let f: Vec<f32> = keys.iter().filter_map(|k| k.frame).collect();
                assert!(f.windows(2).all(|w| w[0] < w[1]), "{}: points out of order", p.name);
            }
        }
    }
}
