//! The pickups that still run. They stand at the roadside in every territory with a little
//! in the tank. Get in at the driver's door and it's yours: it goes where you left it on the map,
//! carries what you put in the bed, and drinks petrol from the same jerrycans as a generator.
//!
//! `Motion::step` is all of how it drives, and knows nothing of the game around it. The wheels
//! follow the ground and the body rides above them on springs, so a crest lifts it and braking
//! dips its nose. It holds the road up to what the ground gives, and slides past that. Everything
//! solid pushes it back, and what it hits at speed it damages, scavs included.
//!
//! An engine carries: scavs hear it from much further off than a sprint.

use crate::{
    Interact, Interactable, Notify, UiMode, WorldRng,
    ai::Scav,
    audio::{Sfx, SfxKind},
    fonts,
    ground::Ground,
    guns::ARMS,
    health::{Body, Part},
    cab::{GLOVEBOX, MAKES, Make},
    items::{Grid, Inventory, Item, ItemId, LootBox},
    physics::{ColKind, Collider, Colliders, Shape},
    player::{Player, STAND_EYE},
    region::REGION,
    settings::{Action, Binds, key_name},
    spring::{Spring, Swung},
    story::{Objective, Status, Story},
    surface::SurfaceKit,
    terrain::Terrain,
};
use bevy::{light::NotShadowCaster, prelude::*};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// What a jerrycan holds, litres.
/// What the storage in the back of one is called.
pub const TRUCK_BED: &str = "The back of the truck";
const CAN: f32 = 20.0;
/// Metal parts it takes to get a wreck of an engine going again.
const PARTS: u32 = 4;

// From tools/build_truck.py. Metres; front towards -Z, the origin on the ground in the middle.
const WHEEL_R: f32 = 0.413;
const TRACK: f32 = 0.9;
const FRONT: f32 = -1.788;
const REAR: f32 = 1.292;
const BASE: f32 = REAR - FRONT;
const STEER_AT: Vec3 = Vec3::new(-0.494, 1.306, -0.753);
const STEER_AXIS: Vec3 = Vec3::new(0.0, 0.617, 0.787);
const HINGE: Vec3 = Vec3::new(1.002, 0.51, -0.951);
/// The driver's eyes.
pub const EYE: Vec3 = Vec3::new(-0.49, 1.65, -0.2);
/// Where your hands are when you've nothing to do with them: on your knees.
pub const LAP: [Vec3; 2] = [Vec3::new(0.35, 0.86, -0.62), Vec3::new(0.63, 0.86, -0.62)];
/// Half its width and length, for running into things.
const HALF: Vec2 = Vec2::new(1.0, 2.65);
/// How much of the daylight outside goes round in the cab, as lumens from the middle of it for each lux.
const CAB_DAYLIGHT: f32 = 1.0;
/// How far you can turn your head from straight ahead (radians).
const LOOK_ROUND: f32 = 2.3;
/// The middles of the lamps.
const LAMPS: Vec3 = Vec3::new(0.76, 0.97, -2.56);
/// And of the red ones at the back, just off the glass that's on the model, with their size.
const TAIL: (Vec3, Vec2) = (Vec3::new(0.889, 1.089, 2.5625), Vec2::new(0.212, 0.138));

const G: f32 = 9.8;

// ---------------------------------------------------------------------------------------------
// How it drives

/// What the driver's doing.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pedals {
    /// 1 forward, -1 back (which brakes first).
    pub gas: f32,
    /// 1 right, -1 left.
    pub turn: f32,
    pub hand: bool,
    /// The engine's running.
    pub engine: bool,
    pub tune: Tune,
}

/// How one kind of truck goes, against the plain one.
#[derive(Clone, Copy, Debug)]
pub struct Tune {
    pub pull: f32,
    /// As fast as it'll go, m/s.
    pub top: f32,
    /// How much soft ground drags at it.
    pub rough: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self { pull: 1.0, top: 24.0, rough: 1.0 }
    }
}

/// What's under the wheels: how well they hold, and how much it drags, both in m/s².
#[derive(Clone, Copy, Debug)]
pub struct Going {
    pub grip: f32,
    pub drag: f32,
}

impl Going {
    pub fn of(g: Ground) -> Self {
        let (grip, drag) = match g {
            Ground::Tarmac | Ground::Concrete | Ground::Tile => (0.84, 0.16),
            Ground::Gravel | Ground::Rock | Ground::Metal | Ground::Wood => (0.62, 0.35),
            Ground::Dirt => (0.60, 0.42),
            Ground::Grass => (0.54, 0.75),
            Ground::Litter => (0.50, 0.95),
            Ground::Mud => (0.40, 1.2),
            Ground::Water => (0.40, 3.0),
        };
        Self { grip: grip * G, drag }
    }
}

/// The body's own swing about where the wheels would hold it.
#[derive(Clone, Copy, Default, Debug)]
struct Ride {
    off: Spring<f32>,
    /// Where it was held last, and how fast that was moving.
    last: Option<f32>,
    rate: f32,
}

impl Ride {
    /// Follow `to`. A sudden change in how fast that moves leaves the body behind; `push` is the
    /// steady lean of braking or cornering. Never further off than `most`.
    fn follow(&mut self, to: f32, push: f32, hz: f32, most: f32, dt: f32) -> f32 {
        let last = self.last.unwrap_or(to);
        let rate = (to - last) / dt;
        self.off.v -= rate - self.rate;
        (self.rate, self.last) = (rate, Some(to));
        self.off.step(push, hz, 0.62, dt);
        if self.off.x.abs() > most {
            self.off = Spring { x: self.off.x.clamp(-most, most), v: self.off.v * 0.3 };
        }
        to + self.off.x
    }
}

/// Where it is and how it's moving. On the map, x is x and y is z.
#[derive(Clone, Copy, Default, Debug)]
pub struct Motion {
    pub at: Vec2,
    pub yaw: f32,
    pub vel: Vec2,
    /// Turning, radians a second, and the front wheels' angle (right is positive).
    pub spin: f32,
    pub steer: f32,
    /// 0 is reverse.
    pub gear: usize,
    shift: f32,
    pub revs: f32,
    /// How hard the engine's working, 0 to 1.
    pub load: f32,
    /// How far past what the ground gives, m/s: skidding.
    pub slip: f32,
    /// How far round the wheels are.
    pub roll: f32,
    pub y: f32,
    lift: Ride,
    nose: Ride,
    lean: Ride,
    /// The chassis as it's drawn: height, pitch and roll.
    pub sits: Vec3,
    /// Each wheel's height against the chassis: front left, front right, back left, back right.
    pub hubs: [f32; 4],
}

const GEARS: [f32; 5] = [-3.4, 3.4, 2.1, 1.4, 1.0];
const FINAL: f32 = 3.7;
const MASS: f32 = 1850.0;
const IDLE: f32 = 780.0;

pub fn ahead(yaw: f32) -> Vec2 {
    -Vec2::new(yaw.sin(), yaw.cos())
}

fn right(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}

/// Turning force at the crank, N m: a tired six that pulls from low down and gives up early.
fn torque(revs: f32) -> f32 {
    let r = revs / 1000.0;
    let up = 200.0 + 85.0 * ((r - 0.7) / 1.3).clamp(0.0, 1.0);
    up * (1.0 - 0.55 * ((r - 2.8) / 1.6).clamp(0.0, 1.0)) * (1.0 - ((r - 4.4) / 0.4).clamp(0.0, 1.0))
}

fn towards_zero(x: f32, by: f32) -> f32 {
    x.signum() * (x.abs() - by).max(0.0)
}

impl Motion {
    pub fn speed(&self) -> f32 {
        self.vel.dot(ahead(self.yaw))
    }

    /// A wheel's place on the map: `side` -1 left, 1 right.
    fn wheel(&self, side: f32, z: f32) -> Vec2 {
        self.at + right(self.yaw) * side * TRACK - ahead(self.yaw) * z
    }

    /// `dt` seconds on. `fall` is how the ground pulls it, m/s², and which way.
    pub fn step(&mut self, c: Pedals, on: Going, fall: Vec2, dt: f32) {
        let v = self.speed();
        // Back on the stick brakes until it stops, then reverses; the other way about in reverse.
        let (gas, brake) = match c.gas {
            g if g > 0.0 && v < -0.4 => (0.0, g),
            g if g < 0.0 && v > 0.4 => (0.0, -g),
            g => (g, 0.0),
        };
        let gas = if c.engine { gas } else { 0.0 };
        // It changes up and down by itself, and takes its time over it.
        self.shift = (self.shift - dt).max(0.0);
        let turning = |gear: usize| v.abs() / WHEEL_R * GEARS[gear].abs() * FINAL * 60.0 / TAU;
        let want = if gas < 0.0 || (self.gear == 0 && gas == 0.0 && v < -0.1) {
            0
        } else if self.gear == 0 {
            1
        } else if turning(self.gear) > 3500.0 && gas > 0.0 {
            (self.gear + 1).min(GEARS.len() - 1)
        } else if self.gear > 1 && turning(self.gear) < if gas > 0.5 { 1500.0 } else { 1150.0 } {
            self.gear - 1
        } else {
            self.gear
        };
        if want != self.gear && self.shift == 0.0 {
            (self.gear, self.shift) = (want, 0.32);
        }
        let engaged = self.shift == 0.0;
        // The clutch slips up to what pulls away well.
        let floor = if gas != 0.0 { 1500.0 } else { IDLE };
        let revs = if !c.engine { 0.0 } else if engaged { turning(self.gear).max(floor) } else { (turning(self.gear) * 0.8).max(IDLE) };
        self.revs += (revs - self.revs) * (dt * if engaged { 9.0 } else { 5.0 }).min(1.0);
        self.load += (if engaged { gas.abs() } else { 0.0 } - self.load) * (dt * 7.0).min(1.0);

        // Along: only the back wheels drive.
        let pull = if engaged { torque(self.revs.max(floor)) * GEARS[self.gear] * FINAL * 0.86 / WHEEL_R / MASS * gas.abs() * c.tune.pull } else { 0.0 };
        let holds = on.grip * 0.55;
        // Nothing left in it past ninety.
        let pull = pull.clamp(-holds, holds) * (1.0 - ((v.abs() - c.tune.top) / 3.0).clamp(0.0, 1.0));
        let rolling = on.drag * if on.drag > 0.2 { c.tune.rough } else { 1.0 } * (1.0 + v.abs() / 11.0) + 0.0007 * v * v + if gas == 0.0 && c.engine { 0.55 } else { 0.0 };
        let stop = (brake * on.grip * 0.9).max(if c.hand { on.grip * 0.5 } else { 0.0 });
        let (f, r) = (ahead(self.yaw), right(self.yaw));
        let mut along = v + (pull + fall.dot(f)) * dt;
        along = towards_zero(along, (rolling + stop) * dt);

        // Steering: as far as the ground will hold it at this speed, and a touch over.
        let lock = (0.62f32).min((on.grip * 1.06 * BASE / (v * v).max(0.1)).atan());
        self.steer += (c.turn.clamp(-1.0, 1.0) * lock - self.steer) * (dt * if c.turn == 0.0 { 7.0 } else { 4.2 }).min(1.0);
        let round = -along * self.steer.tan() / BASE;
        let most = on.grip * if c.hand { 1.5 } else { 1.0 } / along.abs().max(0.5);
        self.spin += (round.clamp(-most, most) - self.spin) * (dt * 9.0).min(1.0);
        self.yaw += self.spin * dt;

        // Across: the tyres take out what they can. With the back wheels locked, much less.
        let (f2, r2) = (ahead(self.yaw), right(self.yaw));
        let old = f * along + r * self.vel.dot(r) + r * fall.dot(r) * dt;
        let across = old.dot(r2);
        let bite = on.grip * if c.hand && along.abs() > 3.0 { 0.38 } else { 1.05 } * dt;
        let left = towards_zero(across, bite);
        let spun = if pull.abs() >= holds * 0.99 { 1.2 } else { 0.0 } + if stop > on.grip * 0.45 && along.abs() > 2.5 { 2.2 } else { 0.0 };
        self.slip += (left.abs() + spun - self.slip) * (dt * 10.0).min(1.0);
        self.vel = f2 * old.dot(f2) + r2 * left;
        self.at += self.vel * dt;
        if !(c.hand && along.abs() > 0.5) {
            self.roll = (self.roll + along / WHEEL_R * dt).rem_euclid(TAU);
        }
    }

    /// Sit on the ground, which is this high under each wheel. `gone` is the change of speed since
    /// last time, m/s².
    pub fn sit(&mut self, under: [f32; 4], gone: Vec2, dt: f32) {
        let [fl, fr, bl, br] = under;
        let mean = (fl + fr + bl + br) * 0.25;
        let nose = ((fl + fr - bl - br) * 0.5).atan2(BASE);
        let lean = ((fr + br - fl - bl) * 0.5).atan2(TRACK * 2.0);
        self.y = mean;
        let along = gone.dot(ahead(self.yaw)).clamp(-8.0, 8.0);
        let across = gone.dot(right(self.yaw)).clamp(-8.0, 8.0);
        let y = self.lift.follow(mean, 0.0, 1.6, 0.16, dt);
        let p = self.nose.follow(nose, along * 0.0062, 1.5, 0.12, dt);
        let r = self.lean.follow(lean, across * 0.0085, 1.5, 0.11, dt);
        self.sits = Vec3::new(y, p, r);
        // The middle of the wheels isn't the middle of the truck.
        let mid = (FRONT + REAR) * 0.5;
        for (i, (side, z)) in WHEELS.into_iter().enumerate() {
            let body = y - (z - mid) * p.tan() + side * TRACK * r.tan();
            self.hubs[i] = (under[i] - body).clamp(-0.16, 0.14);
        }
    }

    /// Start again standing here, for the first time or after a jump.
    fn settle(&mut self) {
        (self.lift, self.nose, self.lean) = default();
        (self.vel, self.spin, self.slip, self.load) = (Vec2::ZERO, 0.0, 0.0, 0.0);
    }

    fn place(&self) -> Transform {
        let mid = (FRONT + REAR) * 0.5;
        let turn = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.sits.y) * Quat::from_rotation_z(self.sits.z);
        // (`sits` is the height at the middle of the wheels.)
        Transform::from_xyz(self.at.x, self.sits.x + mid * self.sits.y.sin(), self.at.y).with_rotation(turn)
    }
}

const WHEELS: [(f32, f32); 4] = [(-1.0, FRONT), (1.0, FRONT), (-1.0, REAR), (1.0, REAR)];

// ---------------------------------------------------------------------------------------------
// The truck in the world

#[derive(Component)]
pub struct Truck {
    /// Which of them it is (`LEFT`).
    pub n: usize,
    pub go: Motion,
    pub fuel: f32,
    /// 0 to 100. At nothing the engine's done for.
    pub hp: f32,
    pub engine: bool,
    /// Seconds until the starter has it going.
    crank: f32,
    pub lights: bool,
    braking: bool,
    /// You've driven it, so you know where it is.
    pub known: bool,
    /// The driver's door: how far open, and whether it's meant to be.
    door: Spring<f32>,
    door_wants: f32,
    /// Whether it's on its way.
    door_moves: bool,
    /// Standing still, with something to bump into.
    parked: bool,
    /// Put somewhere else, so it's to be parked afresh.
    shifted: bool,
    /// A friend was the last to have anything to do with it, so it's theirs to say how it is.
    pub theirs: bool,
    /// A friend's at the wheel (coop.rs).
    pub lead: Option<Lead>,
}

/// How a friend's driving: their feet and hands, and where that had got them.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Lead {
    pub n: u16,
    pub at: Vec2,
    pub yaw: f32,
    vel: Vec2,
    gas: f32,
    turn: f32,
    hand: bool,
    engine: bool,
    lights: bool,
    /// Seconds since that was so.
    #[serde(skip)]
    age: f32,
}

impl Lead {
    pub fn sound(&self) -> bool {
        self.at.is_finite() && self.vel.is_finite() && self.vel.length() < 90.0 && (self.yaw + self.gas + self.turn).is_finite()
    }
}

#[derive(Component)]
struct Wheel(usize);
#[derive(Component)]
struct SteeringWheel;
/// Your hands on it (tools/pose_hands.py `wheel`), there while you're driving.
#[derive(Component)]
struct HandsOnWheel;
#[derive(Component)]
struct DriversDoor;
#[derive(Component)]
struct Lamp;
#[derive(Component)]
struct LampGlass;
#[derive(Component)]
struct TailGlass;
/// What they throw on the road behind.
#[derive(Component)]
struct TailGlow;
/// The daylight that gets into the cab and goes round it, and the glow of the dials at night.
#[derive(Component)]
struct CabLight;
/// The box you look at to get in, to fill it or to mend it, and to open the bed.
#[derive(Component)]
pub struct Bed(pub usize);
/// The other places to keep things: which truck's, and which of `Make::holds`.
#[derive(Component)]
pub struct Stow(pub usize, pub usize);

/// What you're driving, if anything.
#[derive(Resource, Default)]
pub struct Driving {
    pub truck: Option<Entity>,
    /// Seconds since you got in or out.
    since: f32,
    /// Where your eyes were when you got in.
    from: Vec3,
    /// What was in your hands.
    held: Option<u32>,
    /// The glovebox, which is what you can reach from the seat.
    pub glovebox: Option<Entity>,
    /// A friend's driving, and you're beside them.
    pub ride: bool,
    /// What you're doing with the pedals and the wheel, for telling whoever's about.
    pedals: (f32, f32, bool),
}

/// Not driving, and not only just out of the door.
pub fn on_foot(d: Option<Res<Driving>>) -> bool {
    d.is_none_or(|d| d.truck.is_none() && d.since > 0.35)
}

/// Using one of the places on a truck (player.rs `interact`).
#[derive(Message, Clone, Copy)]
pub struct Use(pub Entity, pub Interact);

/// How a truck is kept in a save.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TruckSave {
    n: usize,
    pub at: Vec2,
    yaw: f32,
    fuel: f32,
    hp: f32,
    known: bool,
    bed: Grid,
    /// The glovebox, behind the seats and the roof, as far as it has them. (None in older saves.)
    #[serde(default)]
    more: Vec<Grid>,
}

/// Where they stand to begin with: by the road nearest to each of these, with this much in the
/// tank, and which of `MAKES` each is. (Saves go by the order: add to the end.)
const LEFT: [(f32, f32, f32, usize); 44] = [
    (74.0, 108.0, 14.0, 0),
    (-400.0, 192.0, 9.0, 1),
    (-1000.0, 338.0, 22.0, 2),
    (-540.0, -820.0, 7.0, 3),
    (930.0, -730.0, 12.0, 4),
    (420.0, 420.0, 10.0, 0),
    (1430.0, 836.0, 24.0, 2),
    (-430.0, 1320.0, 6.0, 1),
    (260.0, 1530.0, 18.0, 3),
    (-1240.0, 368.0, 8.0, 0),
    // The Cinderlands.
    (-6864.0, -753.0, 16.0, 3),
    (-6950.0, 100.0, 9.0, 4),
    (-7040.0, 5741.0, 13.0, 1),
    // The Merrow coast.
    (6306.0, 1149.0, 30.0, 2),
    (6674.0, -227.0, 11.0, 1),
    (7000.0, 1000.0, 8.0, 0),
    // The Orrin vale.
    (-742.0, -6918.0, 25.0, 1),
    (5253.0, -6869.0, 12.0, 2),
    (0.0, -6950.0, 7.0, 0),
    // The Sallow fen.
    (-6976.0, 6016.0, 28.0, 2),
    (-1315.0, 7040.0, 10.0, 1),
    (-6850.0, 6750.0, 9.0, 0),
    // The Marches.
    (7446.0, -6790.0, 32.0, 4),
    (6635.0, -5296.0, 14.0, 3),
    (6786.0, -5973.0, 10.0, 4),
    // The Wells.
    (-7431.0, -6662.0, 26.0, 0),
    (-1047.0, -6758.0, 12.0, 1),
    (-6900.0, -6600.0, 9.0, 3),
    // The Varn flats.
    (-534.0, 6944.0, 24.0, 3),
    (2021.0, 6834.0, 11.0, 1),
    (1150.0, 6946.0, 20.0, 4),
    (100.0, 6950.0, 8.0, 2),
    // The country between.
    (-3500.0, -3400.0, 12.0, 2),
    (-4050.0, -700.0, 6.0, 0),
    (-2500.0, -3650.0, 19.0, 3),
    (3500.0, -3400.0, 10.0, 1),
    (3500.0, -900.0, 21.0, 4),
    (5600.0, -3700.0, 8.0, 2),
    (3900.0, 3800.0, 15.0, 3),
    (3850.0, 1700.0, 9.0, 1),
    (4150.0, 5600.0, 26.0, 0),
    (-3500.0, 3500.0, 13.0, 4),
    (-3250.0, 1200.0, 17.0, 1),
    (-3700.0, 5700.0, 7.0, 2),
];

/// A place half on the road, along it.
fn berth(near: Vec2) -> (Vec2, f32) {
    let mut best = (f32::MAX, near, 0.0);
    for road in REGION.roads.iter().filter(|r| r.way == crate::region::Way::Tarmac) {
        for w in road.points.windows(2) {
            let d = w[0].distance(near);
            if d < best.0 && w[0].distance(w[1]) > 0.5 {
                let along = (w[1] - w[0]).normalize();
                let yaw = (-along.x).atan2(-along.y);
                best = (d, w[0] + right(yaw) * (road.way.half() - 0.55), yaw + 0.03);
            }
        }
    }
    (best.1, best.2)
}

/// One of them's left within `room` of here, to begin with.
pub fn stands_near(p: Vec2, room: f32) -> bool {
    static ALL: std::sync::LazyLock<Vec<Vec2>> = std::sync::LazyLock::new(|| LEFT.iter().map(|l| berth(Vec2::new(l.0, l.1)).0).collect());
    ALL.iter().any(|q| q.distance(p) < room)
}

pub struct DrivePlugin;

impl Plugin for DrivePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Driving>()
            .add_message::<Use>()
            .add_systems(Startup, (spawn, dash).in_set(crate::StartupSet::Late))
            .add_systems(Update, (get_in, roll).chain().after(crate::player::look).before(crate::player::camera_motion).run_if(playing))
            .add_systems(Update, (labels, turn_parts, lamps, cab_light, show_dash, arrive));
    }
}

/// Everything but the menus, where the world stands still.
fn playing(mode: Res<UiMode>) -> bool {
    *mode != UiMode::Menu
}

fn spawn(mut commands: Commands, mut kit: SurfaceKit, mut mats: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>, terrain: Res<Terrain>) {
    let looks = crate::cab::looks(&mut commands, &mut kit, &mut mats);
    let vinyl = mats.add(StandardMaterial { base_color: Color::srgb(0.27, 0.262, 0.25), perceptual_roughness: 0.68, reflectance: 0.35, ..default() });
    // The cab, in the order tools/build_truck.py puts it: bare metal, the bench and the dashboard.
    let cab: [Handle<Mesh>; 3] = std::array::from_fn(|i| kit.mesh("vehicles/truck_cab.glb", i));
    let part_of = |path: &str| kit.mesh(path, 0);
    let part = |name: &str| part_of(&format!("vehicles/{name}.glb"));
    let lining = |name: &str| kit.mesh(&format!("vehicles/{name}.glb"), 1);
    let (lining_l, lining_r) = (lining("truck_door_l"), lining("truck_door_r"));
    let (body, wheel, steer, door_l, door_r) = (part("truck"), part("truck_wheel"), part("truck_steer"), part("truck_door_l"), part("truck_door_r"));
    let arms = part_of(&format!("{ARMS}/wheel.glb"));
    // (There's a roof over your arms.)
    let sleeve = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::gray(0.62)), reflectance: 0.35, ..kit.scan(ARMS) });
    let glass = meshes.add(Circle::new(0.085));
    let tail = meshes.add(Rectangle::from_size(TAIL.1));
    for (n, (x, z, fuel, kind)) in LEFT.into_iter().enumerate() {
        let (make, look) = (&MAKES[kind], &looks[kind]);
        let (paint, metal) = (&look.paint, &look.metal);
        let inside: Vec<_> = cab.iter().cloned().zip([metal.clone(), look.seat.clone(), vinyl.clone()]).collect();
        let (at, yaw) = berth(Vec2::new(x, z));
        let mut go = Motion { at, yaw, gear: 1, ..default() };
        go.sit(under(&go, &terrain, None), Vec2::ZERO, 1.0 / 60.0);
        go.settle();
        let place = go.place();
        let lit = mats.add(StandardMaterial { base_color: Color::srgb(0.5, 0.5, 0.47), perceptual_roughness: 0.25, ..default() });
        let red = mats.add(StandardMaterial { base_color: Color::srgb(0.32, 0.02, 0.015), perceptual_roughness: 0.3, ..default() });
        commands
            .spawn((
                Name::new("Pickup"),
                Truck { n, go, fuel, hp: 72.0, engine: false, crank: 0.0, lights: false, braking: false, known: false, door: default(), door_wants: 0.0, door_moves: false, parked: false, shifted: false, theirs: false, lead: None },
                Mesh3d(body.clone()),
                MeshMaterial3d(paint.clone()),
                place,
            ))
            .with_children(|t| {
                for i in 0..4 {
                    t.spawn((Wheel(i), Mesh3d(wheel.clone()), MeshMaterial3d(paint.clone()), Transform::default()));
                }
                t.spawn((SteeringWheel, Mesh3d(steer.clone()), MeshMaterial3d(look.wheel.clone()), Transform::from_translation(STEER_AT).with_rotation(steering(0.0)), NotShadowCaster));
                t.spawn((HandsOnWheel, Mesh3d(arms.clone()), MeshMaterial3d(sleeve.clone()), Transform::from_translation(STEER_AT), Visibility::Hidden, NotShadowCaster));
                t.spawn((DriversDoor, Mesh3d(door_l.clone()), MeshMaterial3d(paint.clone()), Transform::from_translation(HINGE * Vec3::new(-1.0, 1.0, 1.0)))).with_child((Mesh3d(lining_l.clone()), MeshMaterial3d(metal.clone()), NotShadowCaster));
                t.spawn((Mesh3d(door_r.clone()), MeshMaterial3d(paint.clone()), Transform::from_translation(HINGE))).with_child((Mesh3d(lining_r.clone()), MeshMaterial3d(metal.clone()), NotShadowCaster));
                t.spawn((CabLight, PointLight { color: Color::srgb(0.94, 0.97, 1.0), intensity: 0.0, range: 1.7, radius: 0.3, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.05, 1.36, -0.42)));
                look.fit_out(t, make, &inside);
                for side in [-1.0, 1.0] {
                    let at = LAMPS * Vec3::new(side, 1.0, 1.0);
                    t.spawn((LampGlass, Mesh3d(glass.clone()), MeshMaterial3d(lit.clone()), Transform::from_translation(at).looking_to(Vec3::Z, Vec3::Y), NotShadowCaster));
                    t.spawn((
                        Lamp,
                        SpotLight { color: Color::srgb(1.0, 0.91, 0.76), intensity: 0.0, range: 62.0, radius: 0.09, inner_angle: 0.16, outer_angle: 0.52, shadow_maps_enabled: false, ..default() },
                        Transform::from_translation(at + Vec3::NEG_Z * 0.06).with_rotation(Quat::from_rotation_y(-side * 0.05) * Quat::from_rotation_x(-0.055)),
                        Visibility::Hidden,
                    ));
                }
                for side in [-1.0, 1.0] {
                    t.spawn((TailGlass, Mesh3d(tail.clone()), MeshMaterial3d(red.clone()), Transform::from_translation(TAIL.0 * Vec3::new(side, 1.0, 1.0)), Visibility::Hidden, NotShadowCaster));
                }
                t.spawn((TailGlow, PointLight { color: Color::srgb(1.0, 0.06, 0.03), intensity: 0.0, range: 5.0, radius: 0.3, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.95, 3.0), Visibility::Hidden));
                let spot = |x: f32, y: f32, z: f32| (Transform::from_xyz(x, y, z), Visibility::default());
                t.spawn((spot(-1.02, 0.85, -0.45), Interactable { kind: Interact::Drive, label: "Get in".into(), radius: 0.55 }));
                t.spawn((spot(-1.02, 0.85, 1.75), Interactable { kind: Interact::Refuel, label: "Fuel cap".into(), radius: 0.42 }));
                t.spawn((spot(0.0, 0.85, -2.55), Interactable { kind: Interact::Mend, label: "Look at the engine".into(), radius: 0.6 }));
                t.spawn((Bed(n), spot(0.0, 0.5, 2.75), LootBox::open(TRUCK_BED, make.bed.0, make.bed.1, Vec::new()), Interactable { kind: Interact::Loot, label: "Access storage".into(), radius: 1.0 }));
                for (k, h) in make.holds().enumerate() {
                    t.spawn((Stow(n, k), spot(h.at.x, h.at.y, h.at.z), LootBox::filled(h.name, h.size.0, h.size.1, make.left_in(n, k)), Interactable { kind: Interact::Loot, label: h.label.into(), radius: h.near }));
                }
            });
    }
}

/// The steering wheel turned `by`, clockwise to the driver.
fn steering(by: f32) -> Quat {
    let up = STEER_AXIS.normalize();
    let f = up.cross(Vec3::X).normalize();
    Quat::from_mat3(&Mat3::from_cols(f.cross(up), up, -f)) * Quat::from_rotation_y(-by)
}

/// How high the ground is under each wheel: the earth, or a kerb or a slab on it.
fn under(m: &Motion, terrain: &Terrain, colliders: Option<&Colliders>) -> [f32; 4] {
    WHEELS.map(|(side, z)| {
        let p = m.wheel(side, z);
        // A tyre bridges what's shorter than it is, and only sinks part of the way in.
        let on = |by: f32| { let q = p + ahead(m.yaw) * by; terrain.height(q.x, q.y) };
        let earth = (on(-0.17) + on(0.0) * 2.0 + on(0.17)) * 0.25;
        let step = colliders.and_then(|c| c.floor_under(Vec3::new(p.x, earth.max(m.y), p.y), 0.05, 0.42));
        earth.max(step.unwrap_or(f32::MIN))
    })
}

/// Something solid where it stands: the body, and the cab on top of it.
fn park(e: Entity, m: &Motion, colliders: &mut Colliders) {
    colliders.paint(e, Ground::Metal);
    let mut block = |half: Vec3, z: f32, bottom: f32| {
        let at = m.at - ahead(m.yaw) * z;
        colliders.add(Collider { entity: e, pos: Vec3::new(at.x, m.y + bottom + half.y, at.y), shape: Shape::Box { half, yaw: m.yaw }, kind: ColKind::Prop, solid: true });
    };
    block(Vec3::new(HALF.x, 0.6, HALF.y), 0.0, 0.0);
    block(Vec3::new(0.86, 0.38, 0.62), -0.36, 1.2);
}

/// Out of the driver's side if there's room, or the other, or over the back.
fn way_out(m: &Motion, terrain: &Terrain, colliders: &Colliders) -> Vec3 {
    let spot = |x: f32, z: f32| {
        let p = m.at + right(m.yaw) * x - ahead(m.yaw) * z;
        let earth = terrain.height(p.x, p.y);
        let at = Vec3::new(p.x, earth.max(m.y - 0.6), p.y);
        at.with_y(colliders.floor_under(at + Vec3::Y * 0.3, 0.3, 0.5).unwrap_or(earth).max(earth))
    };
    let ways = [spot(-1.55, -0.3), spot(1.55, -0.3), spot(0.0, 3.2), spot(0.0, -3.2)];
    ways.into_iter().find(|p| colliders.room_at(*p + Vec3::Y * 0.02, 0.32, 1.75) && terrain.water_at(p.x, p.z) - p.y < 1.2).unwrap_or(ways[0])
}

/// Somebody else at the pedals of one of them, for filming it: along these points, at this speed (m/s).
#[derive(Resource)]
pub struct Chauffeur {
    /// Which one.
    n: usize,
    way: Vec<Vec2>,
    speed: f32,
}

impl Chauffeur {
    /// On the right of the road that goes by both of these places.
    pub fn new(n: usize, from: Vec2, to: Vec2, speed: f32) -> Self {
        let near = |points: &[Vec2], p: Vec2| (0..points.len()).map(|i| (i, points[i].distance(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX));
        let road = REGION.roads.iter().filter(|r| r.points.len() > 2).min_by(|a, b| (near(&a.points, from).1 + near(&a.points, to).1).total_cmp(&(near(&b.points, from).1 + near(&b.points, to).1))).expect("there are roads");
        let (a, b) = (near(&road.points, from).0, near(&road.points, to).0);
        let mut mid: Vec<Vec2> = road.points[a.min(b)..=a.max(b)].to_vec();
        if a > b {
            mid.reverse();
        }
        let way = mid
            .windows(2)
            .filter(|w| w[0].distance(w[1]) > 0.01)
            .flat_map(|w| {
                let (n, over) = (w[0].distance(w[1]).ceil(), (w[1] - w[0]).normalize().perp() * road.way.half() * 0.45);
                (0..n as usize).map(move |i| w[0].lerp(w[1], i as f32 / n) + over)
            })
            .collect();
        let way = Self::round_the_holes(way, &Terrain::generate(crate::terrain::SEED));
        Self { n, way, speed }
    }

    /// The same way, but easing over to miss whatever's in the road.
    fn round_the_holes(way: Vec<Vec2>, terrain: &Terrain) -> Vec<Vec2> {
        let to = |i: usize| (way[(i + 1).min(way.len() - 1)] - way[i.saturating_sub(1)]).normalize_or(Vec2::Y);
        let lane = (0..way.len()).map(|i| {
            let (p, on) = (way[i], to(i));
            let mut over = 0.0f32;
            for j in i.saturating_sub(16)..(i + 17).min(way.len()) {
                for h in terrain.holes.near(way[j]).filter(|h| h.at.distance(way[j]) < 0.8 + h.r * 1.3 + TRACK && h.at.distance(way[j]) < 4.0) {
                    let (x, z) = (on.perp_dot(h.at - p), on.dot(h.at - p));
                    let need = TRACK + 0.25 + h.r * 1.25 - x.abs();
                    if need > 0.0 {
                        // Towards the middle of the road, unless that's where the hole is.
                        let by = -x.signum() * need * (1.0 - crate::terrain::smoothstep(3.0, 16.0, z.abs()));
                        if by.abs() > over.abs() {
                            over = by;
                        }
                    }
                }
            }
            p + on.perp() * over.clamp(-3.0, 1.0)
        });
        let eased: Vec<Vec2> = lane.collect();
        (0..eased.len()).map(|i| { let all = &eased[i.saturating_sub(4)..(i + 5).min(eased.len())]; all.iter().sum::<Vec2>() / all.len() as f32 }).collect()
    }

    /// Puts it on the road at the start, already moving.
    pub fn set_off(&self, t: &mut Truck, tr: &mut Transform, terrain: &Terrain) {
        let along = (self.way[4.min(self.way.len() - 1)] - self.way[0]).normalize_or(Vec2::Y);
        let at = self.way[0];
        t.go = Motion { at, yaw: (-along.x).atan2(-along.y), vel: along * self.speed, gear: 3, revs: 2000.0, y: terrain.height(at.x, at.y), ..default() };
        (t.fuel, t.hp, t.engine, t.lights) = (t.make().tank, 100.0, true, true);
        *tr = t.go.place();
    }

    /// Steers for a point on the way ahead, as you would.
    fn pedals(&self, m: &Motion) -> Pedals {
        let from = (0..self.way.len()).min_by(|a, b| self.way[*a].distance(m.at).total_cmp(&self.way[*b].distance(m.at))).unwrap_or(0);
        let far = 5.0 + m.vel.length() * 0.55;
        let aim = self.way[from..].iter().find(|p| p.distance(m.at) > far).or(self.way.last()).copied().unwrap_or(m.at);
        let off = ahead(m.yaw).perp_dot((aim - m.at).normalize_or_zero());
        Pedals { gas: ((self.speed - m.speed()) * 0.5).clamp(-0.5, 1.0), turn: (off * 3.2).clamp(-1.0, 1.0), hand: false, engine: true, tune: default() }
    }
}

impl Truck {
    pub fn make(&self) -> &'static Make {
        &MAKES[LEFT[self.n].3]
    }

    /// While the starter's going: how far through it is, 0 to 1.
    pub fn waking(&self) -> Option<f32> {
        (self.crank > 0.0).then(|| (1.0 - self.crank / 1.5).clamp(0.0, 1.0))
    }

    pub fn is(&self, n: usize) -> bool {
        self.n == n
    }

    /// Where a driver's hands go on the wheel as it's turned, left then right, and the way out of
    /// the wheel towards them.
    pub fn rim(&self) -> ([Vec3; 2], Vec3) {
        let out = STEER_AXIS.normalize();
        let up = out.cross(Vec3::X);
        let by = Quat::from_axis_angle(out, -grip(self.go.steer * GEARING));
        ([-1.0, 1.0].map(|side| STEER_AT + by * (Vec3::X * side * 0.17 + up * 0.08)), out)
    }
}

/// F at the door, the cap or the bonnet.
#[allow(clippy::too_many_arguments)]
fn get_in(
    mut uses: MessageReader<Use>,
    (parents, kids, stowed): (Query<&ChildOf>, Query<&Children>, Query<&Stow>),
    mut trucks: Query<(&mut Truck, &Transform), Without<Player>>,
    mut driving: ResMut<Driving>,
    mut inv: ResMut<Inventory>,
    (mut medic, mut finished): (ResMut<crate::health::Medic>, MessageReader<crate::health::Finished>),
    (mut players, mut hands, mut build): (Query<(&mut Player, &Transform)>, ResMut<crate::weapons::Hands>, ResMut<crate::building::BuildState>),
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    for f in finished.read() {
        let Ok((mut t, at)) = trucks.get_mut(f.on) else { continue };
        match f.id {
            ItemId::FuelCan if inv.count(ItemId::FuelCan) > 0 => {
                inv.take(ItemId::FuelCan, 1);
                t.fuel = (t.fuel + CAN).min(t.make().tank);
                notify.write(Notify(format!("You empty a jerrycan into the tank ({:.0} litres)", t.fuel)));
            }
            ItemId::Spanner if inv.count(ItemId::MetalParts) >= PARTS => {
                inv.take(ItemId::MetalParts, PARTS);
                t.hp = if players.iter().any(|p| p.0.knack.top.mechanic) { 100.0 } else { (t.hp + 45.0).min(100.0) };
                sfx.write(Sfx { kind: SfxKind::Latch, at: Some(at.translation) });
                notify.write(Notify(format!("You patch the engine up ({:.0}%)", t.hp)));
            }
            _ => {}
        }
    }
    for Use(what, kind) in uses.read().copied() {
        let Ok(e) = parents.get(what).map(|c| c.parent()) else { continue };
        let Ok((mut t, _)) = trucks.get_mut(e) else { continue };
        t.theirs = false;
        match kind {
            Interact::Refuel => {
                let tank = t.make().tank;
                if t.fuel > tank - CAN * 0.4 {
                    notify.write(Notify("The tank's full".into()));
                } else if let Some(uid) = inv.first_of(ItemId::FuelCan) {
                    medic.work = Some((ItemId::FuelCan, uid, e));
                } else {
                    notify.write(Notify("You need a jerrycan. They turn up in garages and at filling stations.".into()));
                }
            }
            Interact::Mend => {
                if t.hp > 92.0 {
                    notify.write(Notify("It's as good as it's going to get".into()));
                } else if let Some(uid) = inv.first_of(ItemId::MetalParts).filter(|_| inv.count(ItemId::MetalParts) >= PARTS) {
                    medic.work = Some((ItemId::Spanner, uid, e));
                } else {
                    notify.write(Notify(format!("You need {PARTS} metal parts to patch it up")));
                }
            }
            Interact::Drive => {
                let Ok((mut p, pt)) = players.single_mut() else { continue };
                let from = pt.translation + Vec3::Y * p.eye();
                let glovebox = kids.get(e).ok().and_then(|all| all.iter().find(|k| stowed.get(*k).is_ok_and(|s| s.1 == GLOVEBOX)));
                let ride = t.lead.is_some();
                *driving = Driving { truck: Some(e), since: 0.0, from, held: inv.hands, glovebox, ride, ..default() };
                hands.leave_off();
                build.active = false;
                inv.hands = None;
                inv.dirty = true;
                (p.want_prone, p.prone, p.crouch, p.crouch_on, p.stance, p.lean) = (false, 0.0, 0.0, false, None, 0.0);
                (p.sprinting, p.vault) = (false, None);
                t.known = true;
                t.door_wants = 1.0;
                sfx.write(Sfx { kind: SfxKind::DoorOpen, at: None });
                if ride {
                    // (Their engine, and their worry.)
                } else if t.hp <= 0.0 {
                    notify.write(Notify("The engine's done for. Patch it up under the bonnet.".into()));
                } else if t.fuel <= 0.0 {
                    notify.write(Notify("The tank's dry".into()));
                } else {
                    t.crank = 1.5;
                }
            }
            _ => {}
        }
    }
}

/// Drives the one you're in, and lets the others roll to a stop.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn roll(
    (time, mode): (Res<Time>, Res<UiMode>),
    (keys, binds): (Res<ButtonInput<KeyCode>>, Res<Binds>),
    terrain: Res<Terrain>,
    mut colliders: ResMut<Colliders>,
    mut driving: ResMut<Driving>,
    mut trucks: Query<(Entity, &mut Truck, &mut Transform), (Without<Player>, Without<Scav>)>,
    mut players: Query<(&mut Player, &mut Transform), Without<Scav>>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav)>,
    (mut inv, mut body, mut rng, mut build): (ResMut<Inventory>, ResMut<Body>, ResMut<WorldRng>, ResMut<crate::building::BuildState>),
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
    mut struck: Local<Vec<(Entity, f32)>>,
    chauffeur: Option<Res<Chauffeur>>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    driving.since += dt;
    struck.iter_mut().for_each(|s| s.1 -= dt);
    struck.retain(|s| s.1 > 0.0);
    let Ok((mut p, mut pt)) = players.single_mut() else { return };
    // Killed at the wheel: you're found beside it, and so is your gear.
    if *mode == UiMode::Dead
        && let Some((_, t, _)) = driving.truck.take().and_then(|e| trucks.get(e).ok())
    {
        pt.translation = way_out(&t.go, &terrain, &colliders);
    }
    let at_wheel = *mode == UiMode::Play;
    for (e, mut t, mut tr) in &mut trucks {
        let aboard = driving.truck == Some(e);
        // Nothing heard for a while: they've got out, or gone.
        t.lead = t.lead.map(|l| Lead { age: l.age + dt, ..l }).filter(|l| l.age < 1.2);
        if aboard && driving.ride && t.lead.is_none() {
            // They've left you the wheel.
            driving.ride = false;
        } else if aboard && !driving.ride && t.lead.is_some() && t.go.vel.length() < 1.0 && driving.since < 1.0 {
            // You both went for it.
            driving.ride = true;
        }
        let mine = aboard && !driving.ride;
        let lead = t.lead.filter(|_| !mine);
        let to = t.door_wants;
        let swung = t.door.swing(to, 1.25, dt);
        t.door_moves = swung != Swung::Still;
        if swung == Swung::Shut {
            sfx.write(Sfx { kind: SfxKind::DoorShut, at: (!aboard).then_some(tr.translation) });
        }
        if t.door_wants > 0.0 && (!aboard || driving.since > 0.65) && driving.since > 0.45 {
            t.door_wants = 0.0;
        }
        let driven = chauffeur.as_ref().filter(|c| t.n == c.n);
        if !mine && driven.is_none() {
            t.engine = lead.is_some_and(|l| l.engine);
        }
        if std::mem::take(&mut t.shifted) && t.parked {
            colliders.remove_entity(e);
            t.parked = false;
        }
        // Nobody in it and going nowhere: leave it be.
        if !mine && t.parked && driven.is_none() && lead.is_none() {
            continue;
        }
        let was = tr.translation;
        let mut c = Pedals { engine: t.engine, hand: !mine, tune: t.make().tune, ..default() };
        if mine {
            if t.parked {
                colliders.remove_entity(e);
                t.parked = false;
            }
            let held = |a: Action| at_wheel && binds.pressed(&keys, a);
            c.gas = held(Action::Forward) as i8 as f32 - held(Action::Back) as i8 as f32;
            c.turn = held(Action::Right) as i8 as f32 - held(Action::Left) as i8 as f32;
            c.hand = held(Action::Jump) || driving.since < 0.6;
            if at_wheel && binds.just_pressed(&keys, Action::Light) {
                t.lights = !t.lights;
                sfx.write(Sfx { kind: SfxKind::Click, at: None });
            }
            // The starter, once the door's shut.
            if t.crank > 0.0 {
                let before = t.crank;
                t.crank -= dt;
                if before > 0.8 && t.crank <= 0.8 {
                    sfx.write(Sfx { kind: SfxKind::Starter, at: None });
                }
                t.engine = t.crank <= 0.0;
            } else if !t.engine && t.fuel > 0.0 && t.hp > 0.0 && c.gas != 0.0 && driving.since > 1.0 {
                t.crank = 0.85;
            }
            if t.engine {
                t.fuel -= dt * p.knack.thirst * (0.0011 + 0.0135 * t.go.load * (t.go.revs / 3000.0));
                if t.fuel <= 0.0 {
                    (t.fuel, t.engine) = (0.0, false);
                    notify.write(Notify("It coughs and dies. The tank's dry.".into()));
                }
            }
        }
        if mine {
            driving.pedals = (c.gas, c.turn, c.hand);
        }
        if let Some(l) = lead {
            if t.parked {
                colliders.remove_entity(e);
                t.parked = false;
            }
            (t.crank, t.lights, t.known) = (0.0, l.lights, true);
            (c.gas, c.turn, c.hand) = (l.gas.clamp(-1.0, 1.0), l.turn.clamp(-1.0, 1.0), l.hand);
        }
        if let Some(d) = driven {
            if t.parked {
                colliders.remove_entity(e);
                t.parked = false;
            }
            (t.engine, t.crank) = (true, 0.0);
            c = d.pedals(&t.go);
        }
        // (Against the way it's going, that's the brakes.)
        t.braking = (mine || driven.is_some() || lead.is_some()) && (c.hand || c.gas * t.go.speed() < -0.05);
        // Small steps, so that a slow frame doesn't put it through a wall.
        let before = t.go.vel;
        let turned = t.go.yaw;
        let ground = crate::ground::under(Vec3::new(t.go.at.x, t.go.y, t.go.at.y), &terrain, &colliders).map_or(Ground::Dirt, |f| f.kind);
        let going = Going::of(ground);
        let n = terrain.normal(t.go.at.x, t.go.at.y);
        let fall = n.xz() * n.y * G;
        let bits = (dt / 0.0125).ceil().max(1.0);
        let mut worst = 0.0f32;
        for _ in 0..bits as usize {
            let old = t.go.at;
            t.go.step(c, going, fall, dt / bits);
            worst = worst.max(bump(&mut t.go, &colliders));
            // Deep water and the edge of the map stop it dead.
            let q = t.go.at;
            if terrain.water_at(q.x, q.y) - terrain.height(q.x, q.y) > 0.85 || !terrain.in_play_area(q.x, q.y) {
                t.go.at = old;
                t.go.vel *= -0.15;
            }
        }
        // Driven the same way it ends up in much the same place; the rest is made up bit by bit.
        if let Some(l) = lead {
            let off = l.at + l.vel * l.age - t.go.at;
            let k = if off.length() > 8.0 { 1.0 } else { 1.0 - (-dt * 7.0).exp() };
            t.go.at += off * k;
            t.go.yaw += ((l.yaw - t.go.yaw + PI).rem_euclid(TAU) - PI) * k;
            t.go.vel = t.go.vel.lerp(l.vel, k);
        }
        let gone = (t.go.vel - before) / dt;
        let floor = under(&t.go, &terrain, Some(&colliders));
        t.go.sit(floor, gone, dt);
        *tr = t.go.place();
        if worst > 2.5 && lead.is_none() {
            sfx.write(Sfx { kind: SfxKind::Crash, at: Some(tr.translation + Vec3::Y * 0.8) });
            t.hp = (t.hp - (worst - 2.5).powi(2) * 0.55 * t.make().soft * if mine { p.knack.knocks } else { 1.0 }).max(0.0);
            if mine {
                p.shake = p.shake.max((worst * 0.1).min(1.2));
                if worst > 9.0 && body.fall(4.5 + worst * 0.6) {
                    notify.write(Notify("The crash throws you into the wheel".into()));
                }
                if t.hp <= 0.0 && t.engine {
                    t.engine = false;
                    notify.write(Notify("The engine's done for. Patch it up under the bonnet.".into()));
                }
            }
        }
        // (Whoever a friend runs down, their own game says so.)
        if lead.is_none() {
            run_over(&mut t.go, tr.translation.y, mine, &mut scavs, &mut struck, &mut rng, &mut sfx);
        }
        if aboard {
            p.yaw += t.go.yaw - turned;
            // You can look over your shoulder, but not turn right round.
            let looks = (p.yaw - t.go.yaw + PI).rem_euclid(TAU) - PI;
            p.yaw -= (looks - looks.clamp(-LOOK_ROUND, LOOK_ROUND)) * (dt * 9.0).min(1.0);
            let tilt = Quat::from_rotation_arc(Vec3::Y, tr.rotation * Vec3::Y);
            pt.rotation = tilt * Quat::from_rotation_y(p.yaw);
            // Climbing in, your head goes from where it was to where it belongs.
            let k = (driving.since / 0.7).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            let eye = driving.from.lerp(*tr * if driving.ride { EYE * Vec3::new(-1.0, 1.0, 1.0) } else { EYE }, k);
            pt.translation = eye - pt.rotation * Vec3::Y * STAND_EYE;
            p.vel = Vec3::new(t.go.vel.x, 0.0, t.go.vel.y);
            (p.moving, p.grounded, p.jolt, p.step, p.sprinting) = (0.0, true, Vec3::ZERO, 0.0, false);
            p.noise = p.clatter.max(if t.engine { 48.0 + 55.0 * t.go.load } else { t.go.speed().abs() * 2.0 });
            p.clatter = (p.clatter - dt * 55.0).max(0.0);
            build.active = false;
            if inv.hands.is_some() {
                inv.hands = None;
                inv.dirty = true;
            }
            if at_wheel && driving.since > 0.9 && binds.just_pressed(&keys, Action::Interact) {
                if t.go.vel.length() > 4.0 && !driving.ride {
                    notify.write(Notify("Slow down first".into()));
                } else {
                    let out = way_out(&t.go, &terrain, &colliders);
                    (pt.translation, pt.rotation) = (out, Quat::from_rotation_y(p.yaw));
                    (p.vel, p.grounded, p.step) = (Vec3::ZERO, true, 0.0);
                    p.climb_out = Some((eye - (out + Vec3::Y * STAND_EYE), 0.0));
                    t.door_wants = 1.0;
                    t.engine &= driving.ride;
                    sfx.write(Sfx { kind: SfxKind::DoorOpen, at: None });
                    let held = driving.held.filter(|u| inv.find(*u).is_some());
                    if held.is_some() {
                        inv.hands = held;
                        inv.dirty = true;
                    }
                    *driving = Driving::default();
                }
            }
        }
        // Stopped, with nobody at the wheel: something to walk round and hide behind.
        let still = driven.is_none() && was.distance(tr.translation) < 0.002 && t.go.vel.length() < 0.05 && t.go.lift.off.v.abs() < 0.01;
        if !mine && still && lead.is_none() && driving.truck != Some(e) {
            t.go.vel = Vec2::ZERO;
            t.parked = true;
            park(e, &t.go, &mut colliders);
        }
    }
}

/// How one of them stands, apart from what's in it: for friends to have the same (share.rs).
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Stood {
    pub at: Vec2,
    yaw: f32,
    fuel: f32,
    hp: f32,
    known: bool,
}

impl Stood {
    /// To the nearest bit that's worth a word.
    pub fn print(&self) -> [i32; 6] {
        [self.at.x * 5.0, self.at.y * 5.0, self.yaw * 20.0, self.fuel, self.hp * 0.25, self.known as u8 as f32].map(|v| v.round() as i32)
    }
}

impl Truck {
    /// `None` while it's going anywhere.
    pub fn stood(&self) -> Option<Stood> {
        (self.parked && self.lead.is_none()).then_some(Stood { at: self.go.at, yaw: self.go.yaw, fuel: self.fuel, hp: self.hp, known: self.known })
    }

    pub fn stand(&mut self, s: &Stood, terrain: &Terrain) {
        if !(s.at.is_finite() && s.yaw.is_finite()) {
            return;
        }
        (self.fuel, self.hp, self.known) = (s.fuel.clamp(0.0, 500.0), s.hp.clamp(0.0, 100.0), s.known);
        if self.go.at.distance(s.at) > 0.05 || (self.go.yaw - s.yaw).abs() > 0.02 {
            // (It finds its own feet, and then it's parked again.)
            self.go = Motion { at: s.at, yaw: s.yaw, gear: 1, y: terrain.height(s.at.x, s.at.y), ..default() };
            self.shifted = true;
        }
        (self.lead, self.theirs) = (None, true);
    }
}

/// What to tell friends about the one you're driving.
pub fn leading(d: &Driving, trucks: &Query<&Truck>) -> Option<Lead> {
    let t = trucks.get(d.truck.filter(|_| !d.ride)?).ok()?;
    let (gas, turn, hand) = d.pedals;
    Some(Lead { n: t.n as u16, at: t.go.at, yaw: t.go.yaw, vel: t.go.vel, gas, turn, hand, engine: t.engine, lights: t.lights, age: 0.0 })
}

/// Push it out of whatever it's run into. Three rounds along its length stand in for the body.
/// Says how fast it hit.
fn bump(m: &mut Motion, colliders: &Colliders) -> f32 {
    let mut worst = 0.0f32;
    for z in [-1.68, 0.0, 1.68] {
        let arm = -ahead(m.yaw) * z;
        let c = m.at + arm;
        let mut p = Vec3::new(c.x, m.y, c.y);
        if !colliders.resolve(&mut p, 0.97, 1.7) {
            continue;
        }
        let push = p.xz() - c;
        // Off centre, some of it goes into turning it.
        if z != 0.0 {
            m.yaw += (push.dot(Vec2::new(arm.y, -arm.x)) / arm.length_squared() * 0.4).clamp(-0.05, 0.05);
        }
        m.at += push;
        let n = push.normalize_or_zero();
        let into = -m.vel.dot(n);
        if into > 0.0 {
            m.vel += n * into * 1.12;
            worst = worst.max(into);
        }
    }
    worst
}

/// Scavs in the way.
fn run_over(m: &mut Motion, y: f32, mine: bool, scavs: &mut Query<(Entity, &mut Transform, &mut Scav)>, struck: &mut Vec<(Entity, f32)>, rng: &mut WorldRng, sfx: &mut MessageWriter<Sfx>) {
    let speed = m.vel.length();
    if speed < 0.3 {
        return;
    }
    let (f, r) = (ahead(m.yaw), right(m.yaw));
    for (e, mut st, mut s) in scavs {
        let to = st.translation.xz() - m.at;
        let (x, z) = (to.dot(r), to.dot(f));
        if s.dead || x.abs() > HALF.x + 0.3 || z.abs() > HALF.y + 0.3 || (st.translation.y - y).abs() > 1.6 {
            continue;
        }
        if speed > 3.0 && !struck.iter().any(|h| h.0 == e) {
            struck.push((e, 0.7));
            let from = Vec3::new(m.at.x, y + 0.8, m.at.y);
            let harm = (speed - 1.0) * 14.0;
            crate::ai::hit_scav(&mut s, Part::LeftLeg, harm * 0.5, 40.0, from, &mut rng.0);
            crate::ai::hit_scav(&mut s, Part::Belly, harm, 40.0, from, &mut rng.0);
            s.by_player = mine;
            s.awareness = 1.0;
            sfx.write(Sfx { kind: SfxKind::Thud, at: Some(st.translation + Vec3::Y) });
            m.vel *= 0.94;
        }
        // Off to whichever side is nearer.
        let side = if x < 0.0 { -1.0 } else { 1.0 };
        let out = m.at + r * side * (HALF.x + 0.32) + f * z;
        (st.translation.x, st.translation.z) = (out.x, out.y);
    }
}

/// How far round the steering wheel goes for each radian of the front wheels. Less than the real
/// thing, so that your hands can stay where they are on it.
const GEARING: f32 = 2.4;

/// Your hands go round with the wheel at first, and let it slide through them near full lock.
fn grip(wheel: f32) -> f32 {
    0.8 * (wheel / 0.8).tanh()
}

/// Wheels, steering wheel, hands and door.
#[allow(clippy::type_complexity)]
fn turn_parts(
    driving: Res<Driving>,
    trucks: Query<(Entity, &Truck, &Children)>,
    mut hands: Query<(&mut Transform, &mut Visibility), (With<HandsOnWheel>, Without<Wheel>, Without<SteeringWheel>, Without<DriversDoor>)>,
    mut parts: ParamSet<(Query<(&Wheel, &mut Transform)>, Query<&mut Transform, With<SteeringWheel>>, Query<&mut Transform, With<DriversDoor>>)>,
) {
    for (e, t, kids) in &trucks {
        if t.parked && !t.door_moves {
            continue;
        }
        let m = &t.go;
        for kid in kids {
            if let Ok((mut tr, mut vis)) = hands.get_mut(*kid) {
                // They come up from your lap once you're in the seat.
                let up = if driving.truck == Some(e) && !driving.ride { ((driving.since - 0.55) / 0.4).clamp(0.0, 1.0) } else { 0.0 };
                vis.set_if_neq(if up > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
                let left = 1.0 - up * up * (3.0 - 2.0 * up);
                tr.translation = STEER_AT + Vec3::new(0.0, -0.32, 0.12) * left;
                tr.rotation = Quat::from_axis_angle(STEER_AXIS.normalize(), -grip(m.steer * GEARING));
            } else if let Ok((w, mut tr)) = parts.p0().get_mut(*kid) {
                let (side, z) = WHEELS[w.0];
                let turn = if z < 0.0 { Quat::from_rotation_y(-m.steer) } else { Quat::IDENTITY };
                let flip = if side < 0.0 { Quat::from_rotation_y(PI) } else { Quat::IDENTITY };
                *tr = Transform::from_xyz(side * TRACK, WHEEL_R + m.hubs[w.0], z).with_rotation(turn * Quat::from_rotation_x(-m.roll) * flip);
            } else if let Ok(mut tr) = parts.p1().get_mut(*kid) {
                tr.rotation = steering(m.steer * GEARING);
            } else if let Ok(mut tr) = parts.p2().get_mut(*kid) {
                tr.rotation = Quat::from_rotation_y(-1.05 * t.door.x);
            }
        }
    }
}

/// The lights front and back: as bright to look at whatever the eye is set to, like everything else that glows.
#[allow(clippy::type_complexity)]
fn lamps(
    eye: Res<crate::sky::ExposureState>,
    trucks: Query<(&Truck, &Children)>,
    mut beams: Query<(&mut SpotLight, &mut Visibility), With<Lamp>>,
    mut glow: Query<(&mut PointLight, &mut Visibility), (With<TailGlow>, Without<Lamp>)>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<LampGlass>>,
    mut tails: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility), (With<TailGlass>, Without<Lamp>, Without<TailGlow>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut was: Local<Vec<(bool, bool)>>,
) {
    was.resize(LEFT.len(), (false, false));
    // They show at dusk as they do at night, but you hardly see them on the road by day.
    let by_day = 1.0 - 0.88 * ((eye.ev100 - 10.2) / 1.6).clamp(0.0, 1.0);
    let seen = 2f32.powf(eye.ev100);
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (t, kids) in &trucks {
        let (lit, brakes) = (t.lights && t.fuel > 0.0, t.braking);
        let changed = std::mem::replace(&mut was[t.n], (lit, brakes)) != (lit, brakes);
        if !lit && !brakes && !changed {
            continue;
        }
        let red = if brakes { 5.0 } else { 1.3 };
        for kid in kids {
            if let Ok((mut l, mut vis)) = beams.get_mut(*kid) {
                l.intensity = if lit { t.make().lamps * 5_500_000.0 * 2f32.powf(eye.ev100 - 7.0).clamp(0.02, 3.0) * by_day } else { 0.0 };
                vis.set_if_neq(show(lit));
            } else if let Ok((mut l, mut vis)) = glow.get_mut(*kid) {
                l.intensity = red * 7.0 * seen * by_day * by_day;
                vis.set_if_neq(show(lit || brakes));
            } else if let Ok((m, mut vis)) = tails.get_mut(*kid) {
                vis.set_if_neq(show(lit || brakes));
                if let Some(mut m) = mats.get_mut(&m.0) {
                    // (What glows is drawn as bright as it says, whatever the exposure. Much over 2 and
                    // the red burns out to white.)
                    m.emissive = LinearRgba::rgb(1.0, 0.02, 0.01) * if brakes { 2.4 } else { 0.9 };
                }
            } else if let Some(mut m) = glass.get(*kid).ok().and_then(|g| mats.get_mut(&g.0)) {
                m.emissive = if lit { LinearRgba::rgb(1.0, 0.92, 0.78) * seen * 9.0 } else { LinearRgba::BLACK };
            }
        }
    }
}

/// A cab is all windows: with nothing bouncing round in it, it looks like a cave.
#[allow(clippy::type_complexity)]
fn cab_light(eye: Res<crate::sky::ExposureState>, cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, trucks: Query<(&Truck, &Children, &GlobalTransform)>, mut lights: Query<(&mut PointLight, &mut Visibility, Has<crate::cab::Neon>), Or<(With<CabLight>, With<crate::cab::Neon>)>>) {
    let Ok(cam) = cam.single().map(|c| c.translation()) else { return };
    for (t, kids, at) in &trucks {
        let far = at.translation().distance(cam);
        let on = t.lights && t.fuel > 0.0;
        let seen = 2f32.powf(eye.ev100);
        let (day, dials) = (eye.daylight * CAB_DAYLIGHT, if on { 3.0 * seen } else { 0.0 });
        for kid in kids {
            let Ok((mut l, mut vis, neon)) = lights.get_mut(*kid) else { continue };
            // (Nobody can tell from further off, and every light there is costs something.)
            let show = if neon { on && far < 90.0 } else { far < 30.0 };
            vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
            let level = if neon { 26.0 * seen } else { day + dials };
            if show && (l.intensity - level).abs() > level * 0.02 + 0.1 {
                l.intensity = level;
                if !neon {
                    // Daylight by day, and the colour of the dials by night.
                    let k = dials / level.max(1e-3);
                    l.color = (LinearRgba::rgb(0.87, 0.93, 1.0) * (1.0 - k) + t.make().lit() * k).into();
                }
            }
        }
    }
}

/// What it says when you look at each part of it.
fn labels(inv: Res<Inventory>, trucks: Query<(&Truck, &Children), Changed<Truck>>, everyone: Query<(&Truck, &Children)>, mut things: Query<&mut Interactable>) {
    let each: Vec<_> = if inv.is_changed() { everyone.iter().collect() } else { trucks.iter().collect() };
    let (can, parts) = (inv.count(ItemId::FuelCan) > 0, inv.count(ItemId::MetalParts));
    for (t, kids) in each {
        let (make, full) = (t.make(), t.make().tank);
        let tank = (t.fuel / full * 100.0).ceil();
        for kid in kids {
            let Ok(mut it) = things.get_mut(*kid) else { continue };
            let label = match it.kind {
                Interact::Drive => if t.hp <= 0.0 { "Get in (the engine's done for)".into() } else { format!("Drive the {} (tank {tank:.0}%)", make.name) },
                Interact::Refuel if can => format!("Fill the tank from a jerrycan ({tank:.0}%)"),
                Interact::Refuel => format!("Fuel: {:.0} of {full:.0} litres", t.fuel),
                Interact::Mend if t.hp > 92.0 => "Engine: runs well".into(),
                Interact::Mend => format!("Patch up the engine ({:.0}%, {parts} of {PARTS} metal parts)", t.hp),
                _ => continue,
            };
            if it.label != label {
                it.label = label;
            }
        }
    }
}

/// Whether all of it's in there.
fn carries(bed: &Grid, load: &[(ItemId, u32)]) -> bool {
    load.iter().all(|(id, n)| bed.count(*id) >= *n)
}

/// Pulled up where a task wants a pickup, with what it wants in the back.
#[allow(clippy::too_many_arguments)]
fn arrive(
    driving: Res<Driving>,
    trucks: Query<(&Truck, &Children)>,
    mut beds: Query<&mut LootBox, With<Bed>>,
    mut story: ResMut<Story>,
    (inv, clock): (Res<Inventory>, Res<crate::sky::DayClock>),
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
    mut told: Local<Option<(usize, usize)>>,
) {
    let Some((t, kids)) = driving.truck.and_then(|e| trucks.get(e).ok()) else { return };
    if t.go.vel.length() > 0.8 || driving.since < 1.0 {
        return;
    }
    let mut here = None;
    for i in 0..story.defs.len() {
        if story.status[i] != Status::Active {
            continue;
        }
        for k in 0..story.defs[i].objectives.len() {
            let Objective::Drive { at, load, .. } = &story.defs[i].objectives[k] else { continue };
            if story.progress[i][k] > 0 || !at.holds(t.go.at, 0.0) || !story.earlier_done((i, k), &inv, clock.day) {
                continue;
            }
            here = Some((i, k));
            let Some(kid) = kids.iter().find(|k| beds.contains(*k)) else { continue };
            let Ok(mut bed) = beds.get_mut(kid) else { continue };
            if carries(&bed.grid, load) {
                let load = load.clone();
                for (id, n) in &load {
                    bed.grid.take(*id, *n);
                }
                if !load.is_empty() {
                    sfx.write(Sfx { kind: SfxKind::Thud, at: None });
                }
                story.advance((i, k), 1, &mut notify);
            } else if *told != here {
                let want: Vec<String> = load.iter().filter(|(id, n)| bed.grid.count(*id) < *n).map(|(id, n)| format!("{} of {}", bed.grid.count(*id), id.counted(*n))).collect();
                notify.write(Notify(format!("This is the place, but the back of the truck has {}", want.join(" and "))));
            }
        }
    }
    *told = here;
}

/// Bullets that would have hit your legs hit the door. Says whether it took this one.
pub fn shields(part: Part) -> bool {
    part.is_leg() || part == Part::Belly
}

// ---------------------------------------------------------------------------------------------
// The dashboard

#[derive(Component)]
struct Dash;
#[derive(Component, Clone, Copy, PartialEq)]
enum Dial {
    Speed,
    Gear,
    Fuel,
    Engine,
    Note,
}
#[derive(Component)]
struct Gauge(Dial);

const PALE: Color = Color::srgb(0.90, 0.89, 0.83);
const DIM: Color = Color::srgba(0.80, 0.80, 0.74, 0.62);
const RED: Color = Color::srgb(0.90, 0.36, 0.28);
const AMBER: Color = Color::srgb(0.93, 0.70, 0.34);

/// Bottom right, where the gun's panel goes: speed, gear, fuel and what state it's in.
fn dash(mut commands: Commands) {
    let say = |what: Dial, face: TextFont, c: Color| (what, Text::new(""), face, TextColor(c), crate::hud::shadow(), Pickable::IGNORE);
    commands
        .spawn((
            Dash,
            Node {
                position_type: PositionType::Absolute,
                right: px(18),
                bottom: px(18),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(5),
                padding: UiRect::new(px(70), px(14), px(9), px(10)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.0), 0), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.42), 45), ColorStop::percent(Color::srgba(0.02, 0.025, 0.02, 0.62), 100)])),
            Pickable::IGNORE,
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|r| {
                r.spawn(say(Dial::Gear, fonts::with(&fonts::TITLE_MEDIUM, 21.0), DIM));
                r.spawn(say(Dial::Speed, fonts::title(50.0), PALE));
                r.spawn((Text::new("km/h"), fonts::bold(13.0), TextColor(DIM), crate::hud::shadow(), Pickable::IGNORE));
            });
            for (dial, name) in [(Dial::Fuel, "FUEL"), (Dial::Engine, "ENGINE")] {
                p.spawn((Node { align_items: AlignItems::Center, column_gap: px(9), ..default() }, Pickable::IGNORE)).with_children(|r| {
                    r.spawn((Text::new(name), fonts::bold(11.5), TextColor(DIM), crate::hud::shadow(), Pickable::IGNORE));
                    r.spawn((Node { width: px(126), height: px(5), border_radius: BorderRadius::all(px(2)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), Pickable::IGNORE))
                        .with_child((Gauge(dial), Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(PALE), Pickable::IGNORE));
                });
            }
            p.spawn((say(Dial::Note, fonts::with(&fonts::BODY, 13.5), DIM), TextLayout::justify(Justify::Right)));
        });
}

fn show_dash(
    (mode, driving, binds): (Res<UiMode>, Res<Driving>, Res<Binds>),
    trucks: Query<&Truck>,
    mut panel: Query<&mut Visibility, With<Dash>>,
    mut says: Query<(&Dial, &mut Text, &mut TextColor)>,
    mut gauges: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let t = driving.truck.and_then(|e| trucks.get(e).ok()).filter(|_| *mode == UiMode::Play);
    for mut v in &mut panel {
        v.set_if_neq(if t.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some(t) = t else { return };
    let kmh = t.go.vel.length() * 3.6;
    for (d, mut text, mut c) in &mut says {
        let (want, tint) = match d {
            Dial::Speed => (format!("{:.0}", kmh), PALE),
            Dial::Gear => (if t.go.gear == 0 { "R".into() } else if kmh < 1.0 && t.go.load < 0.1 { "N".into() } else { t.go.gear.to_string() }, DIM),
            Dial::Note if t.hp <= 0.0 => ("The engine's done for".into(), RED),
            Dial::Note if t.fuel <= 0.0 => ("Out of fuel".into(), RED),
            Dial::Note if t.crank > 0.0 => ("Starting".into(), DIM),
            Dial::Note => (format!("{} out   {} lights   {} handbrake", key_name(binds.key(Action::Interact)), key_name(binds.key(Action::Light)), key_name(binds.key(Action::Jump))), DIM),
            _ => continue,
        };
        if text.0 != want {
            text.0 = want;
        }
        c.set_if_neq(TextColor(tint));
    }
    for (g, mut node, mut colour) in &mut gauges {
        let k = if g.0 == Dial::Fuel { t.fuel / t.make().tank } else { t.hp / 100.0 };
        let w = percent((k * 100.0).round());
        if node.width != w {
            node.width = w;
        }
        colour.set_if_neq(BackgroundColor(if k < 0.12 { RED } else if k < 0.3 { AMBER } else { PALE }));
    }
}

// ---------------------------------------------------------------------------------------------
// Saving

/// Every truck there is, for save.rs.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Garage<'w, 's> {
    trucks: Query<'w, 's, (Entity, &'static mut Truck, &'static mut Transform), Without<Player>>,
    beds: Query<'w, 's, (&'static Bed, &'static mut LootBox), (Without<crate::building::Structure>, Without<crate::mason::Stocked>, Without<crate::drops::Dropped>)>,
    stowed: Query<'w, 's, (&'static Stow, &'static mut LootBox), (Without<Bed>, Without<crate::building::Structure>, Without<crate::mason::Stocked>, Without<crate::drops::Dropped>)>,
    driving: ResMut<'w, Driving>,
}

impl Garage<'_, '_> {
    /// All of them: any may have had its glovebox turned out.
    pub fn save(&self) -> Vec<TruckSave> {
        let bed = |n: usize| self.beds.iter().find(|b| b.0.0 == n).map(|b| b.1.grid.clone());
        let more = |n: usize| {
            let mut all: Vec<_> = self.stowed.iter().filter(|s| s.0.0 == n).collect();
            all.sort_by_key(|s| s.0.1);
            all.into_iter().map(|s| s.1.grid.clone()).collect()
        };
        self.trucks.iter().filter_map(|(_, t, _)| Some(TruckSave { n: t.n, at: t.go.at, yaw: t.go.yaw, fuel: t.fuel, hp: t.hp, known: t.known, bed: bed(t.n)?, more: more(t.n) })).collect()
    }

    pub fn load(&mut self, all: &[TruckSave], terrain: &Terrain, colliders: &mut Colliders) {
        *self.driving = Driving { since: 9.0, ..default() };
        for (e, mut t, mut tr) in &mut self.trucks {
            let (at, yaw) = berth(Vec2::new(LEFT[t.n].0, LEFT[t.n].1));
            let saved = all.iter().find(|s| s.n == t.n);
            let (at, yaw) = saved.map_or((at, yaw), |s| (s.at, s.yaw));
            (t.fuel, t.hp, t.known) = saved.map_or((LEFT[t.n].2, 72.0, false), |s| (s.fuel, s.hp, s.known));
            (t.engine, t.crank, t.lights, t.parked, t.door, t.door_wants) = (false, 0.0, false, false, default(), 0.0);
            t.go = Motion { at, yaw, gear: 1, y: terrain.height(at.x, at.y), ..default() };
            let floor = under(&t.go, terrain, None);
            t.go.sit(floor, Vec2::ZERO, 1.0 / 60.0);
            t.go.settle();
            *tr = t.go.place();
            colliders.remove_entity(e);
        }
        for (b, mut l) in &mut self.beds {
            let (w, h) = MAKES[LEFT[b.0].3].bed;
            l.grid = all.iter().find(|s| s.n == b.0).map_or_else(|| Grid::new(w, h), |s| roomy(&s.bed, w, h));
        }
        for (b, mut l) in &mut self.stowed {
            let make = &MAKES[LEFT[b.0].3];
            let Some(hold) = make.holds().nth(b.1) else { continue };
            *l = match all.iter().find(|s| s.n == b.0).and_then(|s| s.more.get(b.1)) {
                Some(g) => LootBox { grid: roomy(g, hold.size.0, hold.size.1), ..LootBox::open(hold.name, 1, 1, Vec::new()) },
                None => LootBox::filled(hold.name, hold.size.0, hold.size.1, make.left_in(b.0, b.1)),
            };
        }
    }
}

/// The same things in at least this much room: a save may be older than the truck.
fn roomy(g: &Grid, w: u8, h: u8) -> Grid {
    Grid { w: g.w.max(w), h: g.h.max(h), items: g.items.clone(), only: g.only, of: None }
}

/// Out of the cab, for somebody who'd otherwise be standing in the middle of a truck.
pub fn beside(all: &[TruckSave], at: Vec3, terrain: &Terrain, colliders: &Colliders) -> Option<Vec3> {
    let s = all.iter().find(|s| {
        let to = at.xz() - s.at;
        to.dot(right(s.yaw)).abs() < HALF.x + 0.3 && to.dot(ahead(s.yaw)).abs() < HALF.y + 0.3
    })?;
    let m = Motion { at: s.at, yaw: s.yaw, y: terrain.height(s.at.x, s.at.y), ..default() };
    Some(way_out(&m, terrain, colliders))
}

impl TruckSave {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.bed.items.iter().chain(self.more.iter().flat_map(|g| &g.items)).map(|p| &p.item)
    }
}

/// For the automatic driver and the test view: where each stands, and its door.
pub fn doors(trucks: &Query<(Entity, &Truck, &Children)>, things: &Query<&Interactable>) -> Vec<(Entity, Entity, Motion)> {
    let mut all: Vec<_> = trucks.iter().filter_map(|(e, t, kids)| kids.iter().find(|k| things.get(*k).is_ok_and(|i| i.kind == Interact::Drive)).map(|k| (t.n, (e, k, t.go)))).collect();
    all.sort_by_key(|a| a.0);
    all.into_iter().map(|a| a.1).collect()
}

/// Where the nth stands to begin with.
pub fn home(n: usize) -> Vec2 {
    berth(Vec2::new(LEFT[n].0, LEFT[n].1)).0
}

/// The ones you know of, for the map.
pub fn known<'a>(trucks: impl Iterator<Item = &'a Truck>) -> Vec<Vec2> {
    trucks.filter(|t| t.known).map(|t| t.go.at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROAD: Going = Going { grip: 0.84 * G, drag: 0.16 };

    fn drive(m: &mut Motion, c: Pedals, on: Going, secs: f32) {
        for _ in 0..(secs * 80.0) as usize {
            m.step(c, on, Vec2::ZERO, 1.0 / 80.0);
        }
    }

    fn going(gas: f32, turn: f32) -> Pedals {
        Pedals { gas, turn, hand: false, engine: true, tune: default() }
    }

    #[test]
    fn it_pulls_away_changes_up_and_tops_out() {
        let mut m = Motion { gear: 1, ..default() };
        drive(&mut m, going(1.0, 0.0), ROAD, 8.0);
        let (v8, y8) = (m.speed(), m.at.y);
        assert!((13.0..24.0).contains(&v8), "after eight seconds: {v8} m/s");
        assert!(y8 < -40.0 && m.at.x.abs() < 0.01, "straight ahead is -Z: {:?}", m.at);
        drive(&mut m, going(1.0, 0.0), ROAD, 40.0);
        assert!((23.0..27.5).contains(&m.speed()) && m.gear >= 3, "flat out: {} m/s in {}", m.speed(), m.gear);
        // The brakes pull it up in a sensible distance.
        let from = m.at.y;
        while m.speed() > 0.3 {
            m.step(going(-1.0, 0.0), ROAD, Vec2::ZERO, 1.0 / 80.0);
        }
        assert!((30.0..75.0).contains(&(from - m.at.y)), "stops in {} m", from - m.at.y);
        // And then it backs up.
        drive(&mut m, going(-1.0, 0.0), ROAD, 3.0);
        assert!(m.speed() < -2.0 && m.gear == 0);
    }

    /// The one that's filmed keeps to its side of the road, at the speed it's told.
    #[test]
    fn a_chauffeur_stays_on_the_road() {
        let c = Chauffeur::new(0, Vec2::new(88.0, 126.0), Vec2::new(370.0, 330.0), 13.0);
        let along = (c.way[2] - c.way[0]).normalize();
        let mut m = Motion { at: c.way[0], yaw: (-along.x).atan2(-along.y), vel: along * 13.0, gear: 3, revs: 2000.0, ..default() };
        for i in 0..(15.0 / 0.0125) as usize {
            m.step(c.pedals(&m), Going::of(Ground::Tarmac), Vec2::ZERO, 0.0125);
            let off = c.way.iter().map(|p| p.distance(m.at)).fold(f32::MAX, f32::min);
            assert!(off < 1.3, "{off} m off its line after {:.1} s", i as f32 * 0.0125);
            if i % 80 == 0 {
                println!("{:.1} s: {:.1}, {:.1} m/s, steering {:.2}", i as f32 * 0.0125, m.at, m.speed(), m.steer);
            }
        }
        assert!((m.speed() - 13.0).abs() < 1.5 && m.at.distance(c.way[0]) > 150.0);
    }

    #[test]
    fn grass_and_mud_are_slower() {
        let top = |g: Ground| {
            let mut m = Motion { gear: 1, ..default() };
            drive(&mut m, going(1.0, 0.0), Going::of(g), 40.0);
            m.speed()
        };
        let (road, grass, mud) = (top(Ground::Tarmac), top(Ground::Grass), top(Ground::Mud));
        assert!(road > grass + 4.0 && grass > mud + 2.0 && mud > 3.0, "{road} {grass} {mud}");
    }

    #[test]
    fn it_turns_the_way_you_steer_and_holds_the_road() {
        for (turn, sign) in [(1.0, 1.0), (-1.0, -1.0)] {
            let mut m = Motion { gear: 1, ..default() };
            drive(&mut m, going(0.5, 0.0), ROAD, 4.0);
            drive(&mut m, going(0.3, turn), ROAD, 1.0);
            assert!(m.at.x * sign > 0.5, "steering {turn} goes to {:?}", m.at);
            let across = m.vel.dot(right(m.yaw));
            assert!(across.abs() < 0.8, "sliding at {across} m/s");
        }
        // The handbrake lets the back go.
        let mut m = Motion { gear: 2, vel: Vec2::new(0.0, -15.0), ..default() };
        let mut most = 0.0f32;
        for _ in 0..80 {
            m.step(Pedals { gas: 0.0, turn: 1.0, hand: true, engine: true, tune: default() }, ROAD, Vec2::ZERO, 1.0 / 80.0);
            most = most.max(m.vel.dot(right(m.yaw)).abs());
        }
        assert!(most > 1.5, "handbrake slide {most}");
    }

    #[test]
    fn it_stays_put_on_a_hill_with_the_handbrake_on() {
        let mut m = Motion { gear: 1, ..default() };
        let slope = Vec2::new(0.6, 2.4);
        for _ in 0..800 {
            m.step(Pedals { hand: true, ..default() }, Going::of(Ground::Grass), slope, 1.0 / 80.0);
        }
        assert!(m.at.length() < 0.05, "slid {:?}", m.at);
    }

    #[test]
    fn a_wall_stops_it_and_a_glancing_one_turns_it() {
        let mut c = Colliders::default();
        let e = Entity::from_raw_u32(1).unwrap();
        c.add(Collider { entity: e, pos: Vec3::new(0.0, 1.5, -30.0), shape: Shape::Box { half: Vec3::new(10.0, 1.5, 0.3), yaw: 0.0 }, kind: ColKind::Masonry, solid: true });
        let mut m = Motion { gear: 1, ..default() };
        let mut worst = 0.0f32;
        for _ in 0..800 {
            m.step(going(1.0, 0.0), ROAD, Vec2::ZERO, 1.0 / 80.0);
            worst = worst.max(bump(&mut m, &c));
        }
        assert!(m.at.y > -30.3 + 1.68 && m.at.y < -26.0, "stopped at {:?}", m.at);
        assert!(worst > 6.0, "hit at {worst}");
        assert!(m.vel.length() < 1.0);
    }

    #[test]
    fn it_rides_over_bumps_without_blowing_up() {
        let mut m = Motion { gear: 3, vel: Vec2::new(0.0, -20.0), ..default() };
        for i in 0..2000 {
            let dt = if i % 7 == 0 { 0.033 } else { 0.011 };
            m.step(going(1.0, 0.0), ROAD, Vec2::ZERO, dt);
            let ground = WHEELS.map(|(s, z)| { let p = m.wheel(s, z); (p.y * 0.35).sin() * 0.25 + (p.x + p.y * 0.11).cos() * 0.25 });
            m.sit(ground, Vec2::ZERO, dt);
            let t = m.place();
            assert!(t.is_finite() && (m.sits.x - m.y).abs() < 0.17 && m.sits.y.abs() < 0.5 && m.sits.z.abs() < 0.5, "{m:?}");
            assert!((t.rotation * Vec3::Y).y > 0.8);
        }
    }

    /// How hard it throws you about along every road, at a good pace: the worst places first.
    #[test]
    fn the_roads_are_smooth() {
        let terrain = Terrain::generate(crate::terrain::SEED);
        let mut all = Vec::new();
        for road in REGION.roads.iter().filter(|r| r.way == crate::region::Way::Tarmac) {
            let long: Vec<f32> = road.points.windows(2).scan(0.0, |l, s| { *l += s[0].distance(s[1]); Some(*l) }).collect();
            let end = *long.last().unwrap();
            let at = |d: f32| {
                let k = long.partition_point(|l| *l < d).min(long.len() - 1);
                let from = if k == 0 { 0.0 } else { long[k - 1] };
                (road.points[k].lerp(road.points[k + 1], ((d - from) / (long[k] - from)).clamp(0.0, 1.0)), road.points[k + 1] - road.points[k])
            };
            let (v, dt) = (15.0, 1.0 / 60.0);
            let mut m = Motion::default();
            let mut was = Vec::new();
            for i in 0..(end / v / dt) as usize {
                let (p, to) = at(i as f32 * v * dt);
                let to = to.normalize();
                (m.at, m.yaw) = (p + right((-to.x).atan2(-to.y)) * 1.6, (-to.x).atan2(-to.y));
                m.sit(under(&m, &terrain, None), Vec2::ZERO, dt);
                was.push(m.sits);
                if i > 60 {
                    let n = was.len();
                    let push = ((was[n - 1] - was[n - 7]) - (was[n - 7] - was[n - 13])) / (dt * 6.0).powi(2);
                    all.push((push.x.abs(), push.y.abs(), (m.sits - Vec3::new(m.y, 0.0, 0.0)).z.abs(), p, road.name));
                }
            }
        }
        let n = all.len();
        let rms = |f: &dyn Fn(&(f32, f32, f32, Vec2, &str)) -> f32| (all.iter().map(|a| f(a) * f(a)).sum::<f32>() / n as f32).sqrt();
        println!("SMOOTH heave {:.3} m/s2, pitch {:.3} rad/s2, lean {:.4} rad", rms(&|a| a.0), rms(&|a| a.1), rms(&|a| a.2));
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        for q in [0, n / 1000, n / 100, n / 20, n / 4] {
            println!("SMOOTH {q}: {:.2} m/s2 pitch {:.2} at {:.0} on {}", all[q].0, all[q].1, all[q].3, all[q].4);
        }
    }

    #[test]
    fn they_stand_on_roads_and_out_of_the_water() {
        let terrain = Terrain::generate(crate::terrain::SEED);
        let mut lost = Vec::new();
        for (x, z, ..) in LEFT {
            let (at, yaw) = berth(Vec2::new(x, z));
            if at.distance(Vec2::new(x, z)) > 60.0 && REGION.lands[REGION.land_at(at)].at.distance(at) > 500.0 {
                lost.push(format!("({x}, {z}) is nearest to {at:.0}"));
            }
            for k in [-2.6, 0.0, 2.6] {
                let p = at + ahead(yaw) * k;
                assert!(terrain.water_at(p.x, p.y) < terrain.height(p.x, p.y), "in the water at {p:?}");
                assert!(REGION.road_dist(p) < 1.0, "off the road at {p:?}: {}", REGION.road_dist(p));
            }
        }
        assert!(lost.is_empty(), "{lost:#?}");
    }

    #[test]
    fn a_load_counts_only_when_its_all_there_and_every_load_fits() {
        let mut bed = Grid::new(10, 7);
        let load = [(ItemId::Wood, 60), (ItemId::FuelCan, 2)];
        assert!(carries(&bed, &[]) && !carries(&bed, &load));
        assert!(bed.insert(Item::new(ItemId::Wood, 80)).is_none());
        assert!(bed.insert(Item::new(ItemId::FuelCan, 1)).is_none());
        assert!(!carries(&bed, &load));
        assert!(bed.insert(Item::new(ItemId::FuelCan, 1)).is_none());
        assert!(carries(&bed, &load));
        // What the tasks ask for goes in the back of one pickup.
        for d in crate::story::TERRITORIES.iter().flat_map(|t| crate::story::parse(t).unwrap()) {
            for o in &d.objectives {
                let Objective::Drive { load, .. } = o else { continue };
                let mut bed = Grid::new(10, 7);
                for (id, n) in load {
                    let each = id.def().stack.max(1) as u32;
                    let mut left = *n;
                    while left > 0 {
                        assert!(bed.insert(Item::new(*id, left.min(each) as u16)).is_none(), "{}'s load doesn't fit", d.id);
                        left -= left.min(each);
                    }
                }
            }
        }
    }

    #[test]
    fn hands_stay_with_the_wheel_for_small_turns_and_never_cross_over() {
        assert!((grip(0.2) - 0.2).abs() < 0.01);
        assert!(grip(9.0) < 0.81 && grip(-9.0) > -0.81);
    }

    #[test]
    fn the_steering_wheel_faces_the_driver() {
        assert!((steering(0.0) * Vec3::Y).distance(STEER_AXIS.normalize()) < 1e-3);
        let to_eye = (EYE - STEER_AT).normalize();
        assert!((steering(0.0) * Vec3::Y).dot(to_eye) > 0.85);
    }
}
