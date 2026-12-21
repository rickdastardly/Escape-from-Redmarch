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
    ai::{Mode, Scav, ScavRig},
    building::{BaseGrid, BuildAssets, BuildState},
    items::{Inventory, ItemId},
    physics::Colliders,
    player::{Player, PlayerCamera, STAND_EYE, Vitals},
    sky::{DayClock, ExposureState},
    terrain::Terrain,
    weapons::{Hands, ViewRoot},
    world::WorldAssets,
};
use bevy::{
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


/// Gunshots fired this frame, by whom ("player" or "scav"). Written out after each frame to
/// `<out>/<shot>/shots.txt` as "frame who" lines, so the trailer's gunfire sound can be lined up
/// with the picture (the flashes are too small to find reliably by eye).
static SHOTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Note a gunshot for the footage's shot list. Does nothing outside trailer mode.
pub fn log_shot(who: &'static str) {
    if active() {
        if let Ok(mut s) = SHOTS.lock() {
            s.push(who);
        }
    }
}

/// Camera moves: hide any tree standing within a few metres of the camera's path, so no trunk
/// or bough fills the frame as the camera passes it. (The sundown raid's first take was spoilt
/// by a backlit trunk right in front of the lens.)
fn clear_camera_path(st: Res<Trailer>, terrain: Res<Terrain>, mut trees: Query<(&crate::world::ResourceNode, &mut Visibility)>, mut done: Local<Option<usize>>) {
    let Some(&plan_i) = st.shots.get(st.cur) else { return };
    if *done == Some(st.cur) {
        return;
    }
    *done = Some(st.cur);
    let View::Cam { a, b, .. } = PLANS[plan_i].view else { return };
    let (a, b) = (ground_at(&terrain, a).xz(), ground_at(&terrain, b).xz());
    for (node, mut vis) in &mut trees {
        if node.kind != crate::world::NodeKind::Tree {
            continue;
        }
        let q = node.collider.pos.xz();
        let t = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
        if q.distance(a + (b - a) * t) < 3.5 {
            *vis = Visibility::Hidden;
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
    let path = format!("{}/{}/shots.txt", st.out, PLANS[plan_i].name);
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
    if preview() { 1 } else { plan.frames }
}

fn warm(plan: &Plan) -> u32 {
    if preview() { plan.warm.min(6) } else { plan.warm }
}
const FPS: f64 = 24.0;

/// The three scav camps (see `world::populate`).
const WEST: Vec2 = Vec2::new(-95.0, 70.0);
const SOUTH_EAST: Vec2 = Vec2::new(112.0, 92.0);
const NORTH: Vec2 = Vec2::new(-70.0, -112.0);
/// Where the night-raid base goes, in 3 m build cells: x 9..18, z 6..12 in the spawn clearing.
const BASE_CELLS: (i32, i32, i32, i32) = (3, 2, 3, 2);

pub fn active() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("HOLDOUT_TRAILER").is_ok())
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    /// First person from `at` looking at `look` ([x, z, height above ground]) unless a target
    /// scav is set, holding `gun`.
    Fp { at: Vec2, look: [f32; 3], gun: Option<ItemId>, ads: bool },
    /// A camera move from `a` to `b` looking from `la` to `lb` ([x, z, height above ground]).
    Cam { a: [f32; 3], b: [f32; 3], la: [f32; 3], lb: [f32; 3] },
    /// The intro's own camera between these two intro times (seconds).
    Intro { from: f32, to: f32 },
}

/// A scav placed for a shot, `at` relative to `camp`: fighting the player or standing calm,
/// with `hp` left. `target` marks the one a first-person shot aims at.
#[derive(Clone, Copy)]
struct Foe {
    at: Vec2,
    fight: bool,
    hp: f32,
    target: bool,
    raid: bool,
    /// On the move to here (relative to the camp) instead of standing.
    goal: Option<Vec2>,
}

const fn foe(x: f32, z: f32, fight: bool, hp: f32, target: bool) -> Foe {
    Foe { at: Vec2::new(x, z), fight, hp, target, raid: false, goal: None }
}

/// A scav on the move from (x, z) to (gx, gz), relative to the camp, at a jog and not fighting.
/// A scav fighting in the open from the start, as raiders do (they fight through the opening
/// grace period that keeps ordinary scavs quiet).
const fn raider(x: f32, z: f32) -> Foe {
    Foe { at: Vec2::new(x, z), fight: true, hp: 100.0, target: false, raid: true, goal: None }
}

const fn walker(x: f32, z: f32, gx: f32, gz: f32) -> Foe {
    Foe { at: Vec2::new(x, z), fight: false, hp: 100.0, target: false, raid: false, goal: Some(Vec2::new(gx, gz)) }
}

struct Plan {
    name: &'static str,
    /// Time of day (0..1, 0.5 = noon).
    time: f32,
    warm: u32,
    /// Frames saved (24 per second).
    frames: u32,
    view: View,
    camp: Vec2,
    foes: &'static [Foe],
    /// Saved frames (1-based, inclusive ranges) with the trigger held.
    fire: &'static [(u32, u32)],
    /// Saved frames with W held (0 = from the start of the warm-up).
    walk: Option<(u32, u32)>,
    /// Build mode: place a foundation on these saved frames.
    build: &'static [u32],
    /// Camera shots: where the scavs think you are (they fire at it), if not the camera.
    decoy: Option<Vec2>,
    /// A lit campfire set down at the start of filming.
    campfire: Option<Vec2>,
    /// Turn to the nearest thing to search ahead and open it on this saved frame.
    loot: Option<u32>,
    /// Keep the HUD and windows on screen.
    ui: bool,
}

const fn v(x: f32, z: f32, h: f32) -> [f32; 3] {
    [x, z, h]
}

const PLANS: &[Plan] = &[
    // 1. A burst from the AK-74M at a scav who is shooting back; he goes down.
    Plan {
        name: "fp_ak_burst",
        time: 0.42,
        warm: 40, frames: 120,
        view: View::Fp { at: Vec2::new(SOUTH_EAST.x + 7.0, SOUTH_EAST.y + 5.5), look: v(0.0, 0.0, 1.3), gun: Some(ItemId::Ak74m), ads: true },
        camp: SOUTH_EAST,
        foes: &[foe(-2.0, -3.0, true, 100.0, true), foe(-5.5, 1.5, true, 100.0, false)],
        // The trigger is held only while the target is up; between bursts the rifle swings to
        // the other scav for the second.
        fire: &[(20, 44), (64, 92)],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 2. Three scavs at the west camp firing at the camera, which edges along low.
    Plan {
        name: "scavs_firing",
        time: 0.44,
        warm: 48, frames: 120,
        view: View::Cam { a: v(WEST.x + 7.0, WEST.y + 6.5, 1.3), b: v(WEST.x + 5.8, WEST.y + 7.4, 1.35), la: v(WEST.x - 1.0, WEST.y - 1.0, 1.1), lb: v(WEST.x - 1.6, WEST.y - 0.4, 1.1) },
        camp: WEST,
        foes: &[raider(-3.0, -2.0), raider(1.0, -4.5), raider(-2.0, 3.0)],
        fire: &[],
        walk: None,
        // The player stands just behind the camera, so the scavs fire towards the lens. (With
        // the player at the camera itself they never saw it and held fire.)
        build: &[], decoy: Some(Vec2::new(WEST.x + 8.2, WEST.y + 8.6)), campfire: None, loot: None, ui: false,
    },
    // 3. Down the VSS scope at a scav standing by the north camp's fire: one shot.
    Plan {
        name: "vss_ads",
        time: 0.45,
        warm: 40, frames: 96,
        view: View::Fp { at: Vec2::new(NORTH.x + 15.0, NORTH.y + 14.0), look: v(0.0, 0.0, 1.3), gun: Some(ItemId::Vss), ads: true },
        camp: NORTH,
        foes: &[foe(1.0, -1.0, false, 40.0, true)],
        fire: &[(34, 34)],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 4. A slow push down Market Row at street level.
    Plan {
        name: "street_push",
        time: 0.40,
        warm: 24, frames: 96,
        view: View::Cam { a: v(-55.0, 97.0, 1.65), b: v(-50.5, 97.0, 1.65), la: v(39.0, 96.5, 2.4), lb: v(39.0, 96.5, 2.4) },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 5. The intro's move over the roofs of Market Row.
    Plan { name: "rooftops", time: 0.36, warm: 24, frames: 72, view: View::Intro { from: 17.0, to: 20.0 }, camp: WEST, foes: &[], fire: &[], walk: None, build: &[], decoy: None, campfire: None, loot: None, ui: false },
    // 6. Walking through the pines in the early morning, rifle lowered.
    Plan {
        name: "forest_dawn",
        time: 0.29,
        warm: 30, frames: 96,
        view: View::Fp { at: Vec2::new(-38.0, -26.0), look: v(-80.0, -70.0, 1.6), gun: Some(ItemId::Ak74m), ads: false },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: Some((0, 999)),
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 7. Build mode in the clearing: two foundations go down.
    Plan {
        name: "build_base",
        time: 0.55,
        warm: 24, frames: 96,
        view: View::Fp { at: Vec2::new(-6.0, 10.0), look: v(-6.0, 4.5, 0.0), gun: None, ads: false },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: None,
        build: &[16, 52], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 8. Sundown: raiders firing on a base in the clearing, a fire burning by its wall, the sun
    // just gone behind them. The camera watches from behind the raiders; they shoot at a spot just
    // outside the south wall, so the misses hit the base.
    Plan {
        name: "night_raid",
        time: 0.751,
        warm: 48, frames: 96,
        view: View::Cam { a: v(31.0, 28.0, 1.7), b: v(29.8, 27.6, 1.7), la: v(15.0, 10.5, 1.6), lb: v(15.2, 10.2, 1.6) },
        camp: Vec2::new(22.0, 20.0),
        foes: &[
            Foe { at: Vec2::new(-1.0, -2.0), fight: true, hp: 100.0, target: false, raid: true, goal: None },
            Foe { at: Vec2::new(4.0, -3.0), fight: true, hp: 100.0, target: false, raid: true, goal: None },
            Foe { at: Vec2::new(-4.0, 3.0), fight: true, hp: 100.0, target: false, raid: true, goal: None },
        ],
        fire: &[],
        walk: None,
        build: &[], decoy: Some(Vec2::new(16.8, 12.9)), campfire: Some(Vec2::new(19.6, 14.2)), loot: None, ui: false,
    },
    // 9. A high, slow drift towards Market Row and the forest beyond it.
    Plan {
        name: "aerial_flyover",
        time: 0.38,
        warm: 24, frames: 96,
        view: View::Cam { a: v(-92.0, 100.0, 40.0), b: v(-66.0, 97.0, 37.0), la: v(5.0, 92.0, 0.0), lb: v(25.0, 90.0, 0.0) },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 10. A scav patrol coming through the south-east camp towards a low camera.
    Plan {
        name: "scav_patrol",
        time: 0.47,
        warm: 24, frames: 96,
        view: View::Cam { a: v(SOUTH_EAST.x + 4.0, SOUTH_EAST.y + 9.0, 0.75), b: v(SOUTH_EAST.x + 3.4, SOUTH_EAST.y + 8.6, 0.75), la: v(SOUTH_EAST.x - 2.0, SOUTH_EAST.y - 4.0, 1.2), lb: v(SOUTH_EAST.x - 0.5, SOUTH_EAST.y - 1.5, 1.1) },
        camp: SOUTH_EAST,
        // In file down the camera's line of sight and on past it, so they never stop: the lead
        // ends about 4 m off (a third of the frame high), the others 7 m and 10 m.
        foes: &[walker(-1.8, -7.1, 7.9, 13.8), walker(-1.7, -10.4, 9.2, 13.2), walker(-6.6, -11.5, 5.6, 14.9)],
        fire: &[],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
    // 11. Walking into the Market Row pharmacy and searching the counter, inventory open.
    Plan {
        name: "loot_shop",
        time: 0.45,
        warm: 24, frames: 96,
        view: View::Fp { at: Vec2::new(-39.5, 94.0), look: v(-39.5, 80.0, 1.2), gun: None, ads: false },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: Some((0, 40)),
        build: &[], decoy: None, campfire: None, loot: Some(60), ui: true,
    },
    // 12. A slow push in on Mara by her fire in the evening light.
    Plan {
        name: "mara_camp",
        time: 0.73,
        warm: 24, frames: 96,
        view: View::Cam { a: v(11.5, -24.0, 1.55), b: v(13.6, -26.6, 1.55), la: v(16.7, -29.65, 1.2), lb: v(16.6, -29.6, 1.3) },
        camp: WEST,
        foes: &[],
        fire: &[],
        walk: None,
        build: &[], decoy: None, campfire: None, loot: None, ui: false,
    },
];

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
}

pub struct TrailerPlugin;

impl Plugin for TrailerPlugin {
    fn build(&self, app: &mut App) {
        if !active() {
            return;
        }
        let want = std::env::var("HOLDOUT_TRAILER").unwrap_or_default();
        let shots: Vec<usize> = if want.trim() == "all" { (0..PLANS.len()).collect() } else { want.split(',').filter_map(|w| PLANS.iter().position(|p| p.name == w.trim())).collect() };
        let out = std::env::var("HOLDOUT_TRAILER_OUT").unwrap_or_else(|_| "footage".into());
        info!("trailer: filming {:?} into {out}", shots.iter().map(|&i| PLANS[i].name).collect::<Vec<_>>());
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / FPS)))
            .insert_resource(Trailer { out, shots, cur: 0, frame: 0, k: 0, staged: false, foes: Vec::new(), target: None, base_yaw: 0.0, loot_target: None, done_at: None, last: None })
            .add_systems(Update, direct.before(crate::player::look).before(crate::weapons::aim_and_fire).before(crate::building::place))
            .add_systems(Update, (frame_camera.after(crate::player::camera_motion).after(crate::weapons::aim_and_fire), hide_hud))
            .add_systems(Update, clear_camera_path)
            .add_systems(Last, write_shots);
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
    (mut clock, mut exposure, mut vitals): (ResMut<DayClock>, ResMut<ExposureState>, ResMut<Vitals>),
    terrain: Res<Terrain>,
    mut player: Query<(&mut Player, &mut Transform), Without<Scav>>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav), Without<Player>>,
    rigs: Query<(), With<ScavRig>>,
    (mut inv, mut hands, mut mode, mut build): (ResMut<Inventory>, ResMut<Hands>, ResMut<UiMode>, ResMut<BuildState>),
    (mut mouse, mut keys): (ResMut<ButtonInput<MouseButton>>, ResMut<ButtonInput<KeyCode>>),
    (ba, wa, mut colliders, mut grid): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>, ResMut<Colliders>, ResMut<BaseGrid>),
    (things, mut looting): (Query<(Entity, &GlobalTransform, &Interactable)>, ResMut<Looting>),
    mut exit: MessageWriter<AppExit>,
) {
    let st = &mut *tr_state;
    st.frame += 1;
    clock.speed = 0.0;
    vitals.health = 100.0;
    vitals.hurt = 0.0;
    vitals.stamina = 100.0;
    // Let the world load and the scavs get their bodies before the first shot.
    if !st.staged {
        if st.frame < 48 || rigs.iter().count() < 5 {
            return;
        }
        st.staged = true;
        for c in st.shots.iter().filter_map(|&i| PLANS[i].campfire) {
            if let Some(wa) = &wa {
                crate::world::spawn_campfire(&mut commands, wa, Vec3::new(c.x, terrain.height(c.x, c.y), c.y), true);
            }
        }
        if st.shots.iter().any(|&i| PLANS[i].name == "night_raid") {
            if let (Some(ba), Some(wa)) = (ba, &wa) {
                let (i0, j0, w, h) = BASE_CELLS;
                crate::building::spawn_prefab_base(&mut commands, &ba, wa, &mut colliders, &mut grid, &terrain, i0, j0, w, h, true);
            }
        }
    }
    // Move on to the next shot only once the last frame of this one has been drawn, so every
    // saved frame is framed by its own shot.
    if st.shots.get(st.cur).is_some_and(|&i| st.k >= warm(&PLANS[i]) + frames(&PLANS[i])) {
        info!("trailer: {} done", PLANS[st.shots[st.cur]].name);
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
    let plan = &PLANS[plan_i];
    let Ok((mut p, mut ptr)) = player.single_mut() else { return };

    if st.k == 0 {
        info!("trailer: setting up {}", plan.name);
        clock.t = plan.time;
        // Start the exposure near where the sky's own will settle for that hour.
        exposure.ev100 = match plan.time {
            t if t > 0.8 => 2.5,
            t if t > 0.74 => 9.0,
            t if t > 0.7 => 10.5,
            _ => 13.8,
        };
        *mode = UiMode::Play;
        build.active = false;
        mouse.release_all();
        keys.release_all();
        st.foes.clear();
        st.target = None;
        st.loot_target = None;
        looting.0 = None;
        let camp = Vec3::new(plan.camp.x, terrain.height(plan.camp.x, plan.camp.y), plan.camp.y);
        // Cast the ones already nearest the spot first.
        let mut free: Vec<(Entity, f32)> = scavs.iter().filter(|(_, _, s)| !s.dead).map(|(e, t, ..)| (e, t.translation.xz().distance(plan.camp))).collect();
        free.sort_by(|a, b| b.1.total_cmp(&a.1));
        for f in plan.foes {
            let Some((e, _)) = free.pop() else { break };
            if let Ok((_, mut t, mut s)) = scavs.get_mut(e) {
                let at = camp + Vec3::new(f.at.x, 0.0, f.at.y);
                t.translation = Vec3::new(at.x, terrain.height(at.x, at.z), at.z);
                s.home = t.translation;
                s.goal = t.translation;
                s.hp = f.hp;
                s.raid = f.raid;
                s.cover = None;
                s.awareness = if f.fight { 1.0 } else { 0.0 };
                s.mode = if f.fight { Mode::Engage } else { Mode::Idle };
            }
            if f.target {
                st.target = Some(e);
            }
            st.foes.push((e, *f));
        }
        if let View::Fp { at, look, gun, .. } = plan.view {
            let y = terrain.height(at.x, at.y);
            ptr.translation = Vec3::new(at.x, y + 0.05, at.y);
            p.vel = Vec3::ZERO;
            let eye = ptr.translation + Vec3::Y * STAND_EYE;
            let (yaw, pitch) = look_angles(eye, ground_at(&terrain, look));
            p.yaw = yaw;
            p.pitch = pitch;
            st.base_yaw = yaw;
            inv.hands = gun.and_then(|g| inv.first_of(g));
        } else {
            inv.hands = None;
        }
    }

    // Keep the cast in character; everyone else stays calm and out of it. Anyone else near a
    // fight is sent to stand well behind the camera, out of the picture.
    let player_pos = ptr.translation;
    let away = (player_pos.xz() - plan.camp).normalize_or(Vec2::X);
    let behind = player_pos.xz() + away * 30.0;
    let mut n = 0.0;
    let camp3 = Vec3::new(plan.camp.x, terrain.height(plan.camp.x, plan.camp.y), plan.camp.y);
    for (e, mut t, mut s) in &mut scavs {
        let cast = st.foes.iter().any(|f| f.0 == e);
        if !cast && !s.dead && !plan.foes.is_empty() && (t.translation.xz().distance(plan.camp) < 45.0 || t.translation.xz().distance(behind) < 12.0) {
            let at = behind + away.perp() * (n * 2.5 - 6.0);
            n += 1.0;
            t.translation = Vec3::new(at.x, terrain.height(at.x, at.y), at.y);
            s.home = t.translation;
            s.goal = t.translation;
        }
        match st.foes.iter().find(|f| f.0 == e).map(|f| f.1) {
            Some(f) if f.fight => {
                if !s.dead {
                    s.mode = Mode::Engage;
                    s.awareness = 1.0;
                    s.last_seen = Some(player_pos);
                    // Stand and fight in the open where the shot can see them.
                    s.cover = None;
                    s.cover_t = 99.0;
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
        if let Some(target) = st.target.and_then(|e| scavs.get(e).ok()) {
            let (yaw, pitch) = look_angles(eye, target.1.translation + Vec3::Y * 1.3);
            // Snap on the setup frame, then track: a swing to a new target takes a few frames.
            let ease = if st.k == 0 { 1.0 } else { 0.3 };
            let dy = (yaw - p.yaw + PI).rem_euclid(TAU) - PI;
            p.yaw += dy * ease;
            p.pitch += (pitch - p.pitch) * ease;
            p.recoil_pending = 0.0;
        }
        let trigger = in_burst && target_up;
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
            let _ = std::fs::create_dir_all(format!("{}/{}", st.out, plan.name));
            let _ = std::fs::remove_file(format!("{}/{}/shots.txt", st.out, plan.name));
        }
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    st.last = saved.map(|k| (plan_i, k));
    st.k += 1;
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
    let plan = &PLANS[plan_i];
    // Progress through the saved frames (warm-up frames hold the start). A preview frame shows
    // the middle of the move.
    let u = if preview() { 0.5 } else { (tr_state.k as f32 - warm(plan) as f32).max(0.0) / (plan.frames as f32 - 1.0) };
    let pose = match plan.view {
        View::Fp { .. } => None,
        View::Cam { a, b, la, lb } => {
            let u = u.clamp(0.0, 1.0);
            Some((ground_at(&terrain, a).lerp(ground_at(&terrain, b), u), ground_at(&terrain, la).lerp(ground_at(&terrain, lb), u)))
        }
        View::Intro { from, to } => Some(crate::cinema::intro_pose(&terrain, from + (to - from) * u.clamp(0.0, 1.0))),
    };
    let hide = pose.is_some();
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
        pp.fov = crate::cinema::LENS.to_radians();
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
    let ui = tr_state.shots.get(tr_state.cur).is_some_and(|&i| PLANS[i].ui);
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
