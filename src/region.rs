//! The lie of the land: everything in Hollow Pines beyond the middle 400 metres, worked out from
//! `assets/map/hollow_pines.ron`. Towns become streets, junctions and plots, villages a lane of
//! cottages, farms and the rest their buildings, and every one of them a way to the nearest road.
//!
//! It's only a plan: where things stand, which way they face and what they are, always the same
//! for the same file. terrain.rs shapes the ground to it, land.rs and town.rs put it up round you as
//! you walk, and carto.rs draws it on the map.

use crate::{campworks::{Trade, Works}, cities, market::{self, Line}, outposts::{HUT, Made}, street::Kind, terrain::HALF, village};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::Deserialize;
use std::{f32::consts::PI, sync::LazyLock};

/// Each territory's file. Hollow Pines comes first and stays first: saves and tasks know what's in
/// it by number, so new land goes on the end.
const LANDS: [&str; 12] = [
    include_str!("../assets/map/hollow_pines.ron"),
    include_str!("../assets/map/cinderlands.ron"),
    include_str!("../assets/map/orrin_vale.ron"),
    include_str!("../assets/map/merrow_coast.ron"),
    include_str!("../assets/map/varn_flats.ron"),
    include_str!("../assets/map/the_marches.ron"),
    include_str!("../assets/map/sallow_fen.ron"),
    include_str!("../assets/map/the_wells.ron"),
    include_str!("../assets/map/the_barrows.ron"),
    include_str!("../assets/map/high_harrock.ron"),
    include_str!("../assets/map/the_weald.ron"),
    include_str!("../assets/map/greyfield.ron"),
];

/// Everywhere there is.
pub static REGION: LazyLock<Region> = LazyLock::new(whole);

fn whole() -> Region {
    // (So a test can try other files out, numbered as above, without building them in.)
    let trying = std::env::var("HOLDOUT_LANDS").ok().filter(|_| cfg!(test));
    let now = |i: usize| trying.as_ref().map(|d| std::fs::read_to_string(format!("{d}/{i}.ron")).unwrap());
    let files: Vec<File> = LANDS.iter().enumerate().map(|(i, d)| ron::from_str(now(i).as_deref().unwrap_or(d)).unwrap_or_else(|e| panic!("map file {i}: {e}"))).collect();
    Region::lay(&files)
}

/// How far out the middle, which is laid out by hand, reaches.
pub const MIDDLE: f32 = 200.0;
/// How far out Hollow Pines goes.
pub const CORE: f32 = 3000.0;
/// Seeds from here on are of places that came with the wide map, in demo build 30.
const LATER: u64 = 1000;

/// Which lot of new places this came with: the wide map's have seeds from 1000, the markets from 2000.
fn later(seed: u64) -> u8 {
    (seed / LATER).min(2) as u8
}

/// Where somewhere in a save from before the map was made wider is now: everything outside Hollow
/// Pines went further out along with its city.
pub fn moved(p: Vec2) -> Vec2 {
    const WENT: [(Vec2, Vec2); 7] = [
        (Vec2::new(-2900.0, 420.0), Vec2::new(-4050.0, -320.0)),
        (Vec2::new(-500.0, -2900.0), Vec2::new(470.0, -4030.0)),
        (Vec2::new(2900.0, 900.0), Vec2::new(4120.0, 90.0)),
        (Vec2::new(200.0, 2950.0), Vec2::new(-90.0, 4050.0)),
        (Vec2::new(2750.0, -2700.0), Vec2::new(4070.0, -3980.0)),
        (Vec2::new(-2800.0, 2700.0), Vec2::new(-4070.0, 4030.0)),
        (Vec2::new(-2800.0, -2500.0), Vec2::new(-4050.0, -4120.0)),
    ];
    if p.abs().max_element() < 2060.0 {
        return p;
    }
    p + WENT.iter().min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p))).unwrap().1
}

// --- the file -----------------------------------------------------------------------------------

#[derive(Deserialize)]
struct File {
    name: String,
    about: String,
    /// The middle of it: which territory you're in is whichever's is nearest.
    at: Vec2,
    lakes: Vec<LakeSpec>,
    towns: Vec<TownSpec>,
    #[serde(default)]
    cities: Vec<cities::CitySpec>,
    villages: Vec<VillageSpec>,
    roads: Vec<RoadSpec>,
    spots: Vec<SpotSpec>,
}

#[derive(Deserialize)]
struct LakeSpec {
    name: String,
    at: Vec2,
    r: f32,
    /// A great lake, full nearly to its banks.
    #[serde(default)]
    full: bool,
    /// It came with the wide map.
    #[serde(default)]
    later: bool,
}

#[derive(Deserialize)]
struct TownSpec {
    name: String,
    at: Vec2,
    heading: f32,
    streets: usize,
    blocks: usize,
    floors: u8,
    seed: u64,
}

#[derive(Deserialize)]
struct VillageSpec {
    name: String,
    at: Vec2,
    heading: f32,
    length: f32,
    seed: u64,
}

#[derive(Deserialize)]
struct RoadSpec {
    name: String,
    points: Vec<Stop>,
}

#[derive(Deserialize)]
enum Stop {
    At(f32, f32),
    Gate(String, Side),
}

/// A side of a town, as its own streets run: west is where they start.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum Side {
    West,
    East,
    North,
    South,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpotKind {
    Farm,
    Station,
    Sawmill,
    Depot,
    Church,
    Camp,
    /// Stalls, and a yard to park in (market.rs).
    Market,
    /// Good ground to build on, with something about it that's worth having (`Ground`).
    Claim(Claim),
}

/// What makes a piece of ground worth settling on.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Claim {
    /// Above everything round it, with old sandbag walls.
    Hilltop,
    /// By the water: fish, reeds and something to drink.
    Shore,
    /// What's left of a big farm: walls to build against.
    Ruin,
    /// A yard with a wall all round and one gate.
    Yard,
    /// Cut stone lying about, a crane, and one way in.
    Quarry,
    /// Under a mast: you hear raids coming.
    Mast,
    /// Shipping containers stood in a square.
    Stockade,
    /// A walled garden: the soil's still good.
    Garden,
}

impl Claim {

    /// What you'd tell somebody about it.
    pub fn about(self) -> &'static str {
        match self {
            Claim::Hilltop => "High ground: you see them coming. Old sandbags to start from.",
            Claim::Shore => "On the water: something to drink at the door, and reeds for cloth.",
            Claim::Ruin => "A big house's walls still stand. Half the work is done.",
            Claim::Yard => "A brick wall all the way round, and one gate to watch.",
            Claim::Quarry => "Stone and iron underfoot, and one way in.",
            Claim::Mast => "Under the old mast. A radio here hears everything.",
            Claim::Stockade => "Steel containers in a square: nothing comes through them.",
            Claim::Garden => "A walled garden with good soil and an old well.",
        }
    }
}

#[derive(Deserialize)]
struct SpotSpec {
    kind: SpotKind,
    name: String,
    at: Vec2,
    seed: u64,
}

// --- what comes of it ---------------------------------------------------------------------------

/// A place with its own right (u) and away (v), turned `turn` radians from east towards south.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: Vec2,
    pub turn: f32,
}

impl Frame {
    pub fn out(self, l: Vec2) -> Vec2 {
        self.at + Vec2::from_angle(self.turn).rotate(l)
    }

    pub fn within(self, p: Vec2) -> Vec2 {
        Vec2::from_angle(-self.turn).rotate(p - self.at)
    }

    /// The yaw that turns a model's x to u and its z to v.
    pub fn yaw(self) -> f32 {
        -self.turn
    }
}

/// How far `l` is outside a box with these half sizes.
fn outside(l: Vec2, half: Vec2) -> f32 {
    (l.abs() - half).max(Vec2::ZERO).length()
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ground made level for something to stand on.
#[derive(Clone, Copy, Debug)]
pub struct Shelf {
    pub frame: Frame,
    pub half: Vec2,
    /// Metres over which it eases back into the hillside.
    pub fade: f32,
    /// How far it's raised above the ground it's cut from, and what that is.
    pub lift: f32,
    pub base: Base,
    /// The water it stops at, if it's a harbour's: the middle of the bay, and how far out from that
    /// the quays are.
    pub bay: Option<(Vec2, f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Base {
    /// The average of what was there.
    #[default]
    Own,
    /// The shelf before it: a hill in the middle of a town.
    Before,
    /// Just over the nearest lake.
    Shore,
}

impl Shelf {
    pub fn weight(&self, p: Vec2) -> f32 {
        let w = 1.0 - ease(outside(self.frame.within(p), self.half) / self.fade);
        self.bay.map_or(w, |(at, r)| w * ease((p.distance(at) - r) / 5.0))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lake {
    pub name: &'static str,
    pub at: Vec2,
    pub r: f32,
    pub full: bool,
    /// It came with the wide map, as `Place::later`.
    pub later: bool,
    /// What makes its shore wander: nothing for the one by the shelter, which is as it always was.
    twist: Option<f32>,
}

impl Lake {
    /// How far its shore is that way, more or less, as a share of `r`.
    pub fn reach(&self, angle: f32) -> f32 {
        if self.full {
            // (A harbour's quays want deep water all along them.)
            return 1.0 + 0.025 * (angle * 3.0).sin() + 0.02 * (angle * 7.0).sin();
        }
        self.twist.map_or(1.0, |t| {
            let wave = |n: f32, k: f32| (angle * n + t * k).sin();
            0.84 * (1.0 + 0.16 * wave(2.0, 1.0) + 0.10 * wave(3.0, 2.3) + 0.055 * wave(5.0, 3.1) + 0.03 * wave(9.0, 4.7))
        })
    }

    /// How far out `p` is: 1 is about where the shore is.
    pub fn out(&self, p: Vec2) -> f32 {
        let d = p - self.at;
        d.length() / (self.r * self.reach(d.to_angle()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Track,
    /// Stony, through a village.
    Lane,
    Tarmac,
}

impl Way {
    pub fn half(self) -> f32 {
        match self {
            Way::Track => 1.5,
            Way::Lane => 2.1,
            Way::Tarmac => 3.2,
        }
    }
}

pub struct Road {
    pub name: &'static str,
    pub way: Way,
    pub points: Vec<Vec2>,
}

/// What stands at a site. Each is put up in its own frame: x to the right, z away from its front.
#[derive(Clone, Debug, PartialEq)]
pub enum Build {
    /// From the building kit. `garden` puts a low wall round a bit of ground in front.
    House { w: f32, floors: u8, brick: bool, kind: Kind, garden: bool },
    /// A gap in the row where something came down.
    Lot { w: f32 },
    /// A stretch of street: its road and pavements, and everything on them.
    Street { len: f32, busy: bool },
    /// Where two meet. Which ways it's open: back along x, on along x, back along z, on along z.
    Junction { open: [bool; 4] },
    /// A brick wall along the ends of the back yards.
    Wall { len: f32, h: f32 },
    Green { w: f32, d: f32 },
    CarPark { w: f32, d: f32 },
    Shed { w: f32, d: f32, h: f32 },
    Church,
    Graves { w: f32, d: f32 },
    Forecourt,
    Logs { n: u8 },
    /// What's lying about a farm, a sawmill or a depot.
    Yard { kind: SpotKind, w: f32, d: f32 },
    Tent,
    Fire,
    Crates { n: u8 },
    // The big cities' own (landmarks.rs).
    /// Where streets meet at any angle: which way each leaves, and how far out the paving goes.
    Circus { spokes: Vec<f32>, r: f32 },
    /// Flats piled high, with stairs to the roof.
    Block { w: f32, d: f32, floors: u8 },
    /// A public building: a hall, and rooms either side of a passage.
    Hall { w: f32, d: f32, floors: u8, of: Office },
    /// A factory under a saw-toothed roof.
    Works { w: f32, d: f32, h: f32 },
    /// Something you see from a long way off.
    Tall(Tall),
    /// A stretch of a city's old wall, and a gate through it.
    Rampart { len: f32, h: f32 },
    Gatehouse,
    /// The edge of a harbour, a crane on it, and steel boxes stacked.
    Quay { len: f32 },
    Crane,
    Containers { n: u8 },
    Cathedral,
    Palace,
    Keep,
    /// Market stalls about a square, and what stands in the middle of one.
    Market { w: f32, d: f32 },
    Monument { kind: u8 },
    /// Railway line, what's standing on it, and somewhere to wait.
    Rails { len: f32 },
    Carriage { goods: bool },
    Platform { len: f32 },
    /// Burnt out: walls, and holes where the windows were.
    Shell { w: f32, floors: u8 },
    /// Steps for a crowd.
    Stand { len: f32, rows: u8 },
    /// Sandbags in a ring, and stone and iron lying loose (the claims').
    Sandbags { r: f32 },
    Boulders { n: u8 },
    // What a faction lives behind (outposts.rs).
    Palisade { len: f32, made: Made },
    Gateway { wide: f32, made: Made },
    Watchtower,
    Hut,
    /// What they do there all day (campworks.rs).
    Life(Works),
    /// One of a market's stalls (market.rs).
    Stall(Line),
}

/// What a public building is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Office {
    Hospital,
    School,
    Police,
    Civic,
    Barracks,
    Station,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tall {
    Chimney { h: f32 },
    Cooling { h: f32 },
    GasHolder { r: f32 },
    WaterTower,
    Mast { h: f32 },
    Lighthouse,
    Turbine,
    ClockTower,
    RoundTower,
}

impl Tall {
    /// Half as wide as it is at the bottom.
    pub fn foot(self) -> f32 {
        match self {
            Tall::Chimney { h } => 1.2 + h * 0.035,
            Tall::Cooling { h } => h * 0.42,
            Tall::GasHolder { r } => r + 0.6,
            Tall::WaterTower => 3.4,
            Tall::Mast { .. } => 1.6,
            Tall::Lighthouse => 3.2,
            Tall::Turbine => 1.8,
            Tall::ClockTower => 3.0,
            Tall::RoundTower => 4.2,
        }
    }
}

/// Something to put up.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub build: Build,
    /// The middle of its front.
    pub at: Vec2,
    pub yaw: f32,
    pub seed: u64,
}

impl Site {
    /// Its floor, from its front: half its width, and how deep. Nothing grows or stands in it.
    pub fn floor(&self) -> Option<(f32, f32, f32)> {
        use crate::street::{DEPTH, ROAD_HALF, WALK};
        let street = ROAD_HALF + WALK;
        match self.build {
            Build::House { w, .. } => Some((w * 0.5, 0.0, DEPTH + 1.0)),
            Build::Street { len, .. } => Some((len * 0.5, -street, street)),
            Build::Junction { .. } => Some((street, -street, street)),
            Build::Shed { w, d, .. } => Some((w * 0.5, 0.0, d)),
            Build::CarPark { w, d } => Some((w * 0.5, -d * 0.5, d * 0.5)),
            Build::Church => Some((4.6, -5.0, 19.0)),
            Build::Forecourt => Some((13.0, -8.0, 8.0)),
            Build::Logs { .. } => Some((3.2, -1.6, 1.6)),
            Build::Tent => Some((1.6, -2.3, 2.3)),
            Build::Fire => Some((1.2, -1.2, 1.2)),
            Build::Circus { r, .. } => Some((r * 0.7, -r * 0.7, r * 0.7)),
            Build::Block { w, d, .. } | Build::Hall { w, d, .. } | Build::Works { w, d, .. } => Some((w * 0.5, 0.0, d)),
            Build::Tall(t) => Some((t.foot(), -t.foot(), t.foot())),
            Build::Rampart { len, .. } => Some((len * 0.5, -1.5, 1.5)),
            Build::Gatehouse => Some((8.5, -2.6, 2.6)),
            Build::Quay { len } => Some((len * 0.5, -5.0, 5.0)),
            Build::Crane => Some((3.4, -3.4, 3.4)),
            Build::Containers { .. } => Some((6.6, -2.7, 2.7)),
            Build::Cathedral => Some((11.0, -7.0, 44.0)),
            Build::Palace => Some((24.0, -5.0, 22.0)),
            Build::Keep => Some((12.0, 0.0, 24.0)),
            Build::Monument { .. } => Some((2.6, -2.6, 2.6)),
            Build::Rails { len } => Some((len * 0.5, -1.7, 1.7)),
            Build::Platform { len } => Some((len * 0.5, -2.0, 2.0)),
            Build::Shell { w, .. } => Some((w * 0.5, 0.0, DEPTH + 0.5)),
            Build::Stand { len, rows } => Some((len * 0.5, 0.0, rows as f32 * 0.8 + 0.4)),
            Build::Palisade { len, made } => Some((len * 0.5, -made.half(), made.half())),
            Build::Watchtower => Some((1.7, -1.6, 6.3)),
            Build::Hut => Some((HUT.0 * 0.5, -0.6, HUT.1)),
            Build::Life(w) => Some(w.floor()),
            Build::Stall(_) => Some((2.3, -0.2, 3.6)),
            // (A carriage stands on its rails.)
            Build::Gateway { .. } => None,
            Build::Carriage { .. } | Build::Market { .. } | Build::Sandbags { .. } | Build::Boulders { .. } => None,
            Build::Lot { .. } | Build::Wall { .. } | Build::Green { .. } | Build::Graves { .. } | Build::Yard { .. } | Build::Crates { .. } => None,
        }
    }

    /// Something with a door and a roof.
    pub fn roofed(&self) -> bool {
        matches!(self.build, Build::House { .. } | Build::Shed { .. } | Build::Church | Build::Block { .. } | Build::Hall { .. } | Build::Works { .. } | Build::Cathedral | Build::Palace | Build::Keep | Build::Hut)
    }

    /// A building, for the map and for finding a way: its middle, its half width and half depth.
    pub fn plan(&self) -> Option<(Vec2, Vec2)> {
        if !self.roofed() {
            return None;
        }
        let depth = if let Build::House { .. } = self.build { crate::street::DEPTH } else { self.floor()?.2 };
        let (half, near, _) = self.floor()?;
        Some((self.spot(Vec2::new(0.0, (near + depth) * 0.5)), Vec2::new(half, (depth - near) * 0.5)))
    }

    /// The middle of whatever it is, and how far it reaches from there.
    pub fn round(&self) -> (Vec2, f32) {
        let of = |w: f32, z0: f32, z1: f32| (self.spot(Vec2::new(0.0, (z0 + z1) * 0.5)), Vec2::new(w, (z1 - z0) * 0.5).length());
        match self.build {
            Build::Lot { w } => of(w * 0.5, 0.0, 10.0),
            Build::Wall { len, .. } => of(len * 0.5, 0.0, 0.5),
            Build::Green { w, d } | Build::Graves { w, d } | Build::Yard { w, d, .. } => of(w * 0.5, -d * 0.5, d * 0.5),
            Build::Crates { .. } => of(2.0, -1.0, 1.0),
            Build::Market { w, d } => of(w * 0.5, -d * 0.5, d * 0.5),
            Build::Carriage { .. } => of(10.0, -1.6, 1.6),
            Build::Sandbags { r } => (self.at, r + 1.0),
            Build::Boulders { .. } => (self.at, 9.0),
            Build::Gateway { wide, .. } => of(wide * 0.5 + 0.5, -0.5, 1.7 + wide * 0.5),
            Build::Circus { r, .. } => (self.at, r),
            _ => self.floor().map_or((self.at, 1.0), |(w, a, b)| of(w, a, b)),
        }
    }

    /// Its own (x, z) in the world.
    pub fn spot(&self, l: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.at + Vec2::new(c, -s) * l.x + Vec2::new(s, c) * l.y
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        let d = p - self.at;
        Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)
    }

    /// Is `p` on its floor, or within `room` of it?
    pub fn covers(&self, p: Vec2, room: f32) -> bool {
        if let Build::Circus { r, .. } = self.build {
            return p.distance(self.at) < r + room;
        }
        self.floor().is_some_and(|(w, a, b)| {
            let l = self.local(p);
            l.x.abs() < w + room && l.y > a - room && l.y < b + room
        })
    }

    pub fn corners(&self) -> Option<[Vec2; 4]> {
        let (w, a, b) = self.floor()?;
        Some([Vec2::new(-w, a), Vec2::new(w, a), Vec2::new(w, b), Vec2::new(-w, b)].map(|l| self.spot(l)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceKind {
    City,
    Town,
    Village,
    Spot(SpotKind),
}

/// Whether a camp has a wall round it.
fn walled(seed: u64) -> bool {
    seed % 3 != 2
}

/// Somewhere with a name.
#[derive(Clone, Debug)]
pub struct Place {
    pub name: &'static str,
    pub kind: PlaceKind,
    pub frame: Frame,
    /// Half its size, in its own frame.
    pub half: Vec2,
    /// It came with the wide map, so it's counted after everywhere that was there before.
    pub later: u8,
}

impl Place {
    pub fn holds(&self, p: Vec2, room: f32) -> bool {
        outside(self.frame.within(p), self.half) <= room
    }
}

/// Where scavs hang about, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub at: Vec2,
    pub many: (u8, u8),
    /// The Garrison's own: better armed.
    pub hard: bool,
}

/// What there is in one square of the map, so nothing has to look through all of it.
#[derive(Default)]
struct Cell {
    /// Road, and which stretch of it.
    ways: Vec<(u16, u16)>,
    sites: Vec<u16>,
    shelves: Vec<u16>,
    lakes: Vec<u16>,
    groves: Vec<u16>,
}

const CELL: f32 = 32.0;
const CELLS: usize = (HALF * 2.0 / CELL) as usize;
/// How far off a road is still known about in a square.
const ROAD_REACH: f32 = 56.0;

/// A territory: Hollow Pines, or what's round one of the other cities.
pub struct Land {
    pub name: &'static str,
    /// A line on it for the map.
    pub about: &'static str,
    pub at: Vec2,
    pub places: std::ops::Range<usize>,
    pub lakes: std::ops::Range<usize>,
}

pub struct Region {
    pub lands: Vec<Land>,
    pub lakes: Vec<Lake>,
    pub places: Vec<Place>,
    pub shelves: Vec<Shelf>,
    pub roads: Vec<Road>,
    pub sites: Vec<Site>,
    pub homes: Vec<Home>,
    /// Parks and gardens in among the houses: where, how big, and how thick the trees stand.
    pub groves: Vec<(Frame, Vec2, f32)>,
    cells: Vec<Cell>,
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn cell_of(p: Vec2) -> Option<usize> {
    let g = ((p + HALF) / CELL).floor();
    let n = CELLS as f32;
    (g.x >= 0.0 && g.y >= 0.0 && g.x < n && g.y < n).then(|| g.y as usize * CELLS + g.x as usize)
}

/// A smooth line through all of these, a point every few metres.
fn curve(p: &[Vec2]) -> Vec<Vec2> {
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let len = a.distance(b);
        // Which way it's going at each end, as long as this stretch is.
        let dir = |i: usize| {
            let (before, after) = (p[i.saturating_sub(1)], p[(i + 1).min(p.len() - 1)]);
            (after - before).normalize_or_zero()
        };
        let (da, db) = (dir(i) * len, dir(i + 1) * len);
        let n = (len / 7.0).ceil().max(1.0) as usize;
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(a * (2.0 * t3 - 3.0 * t2 + 1.0) + da * (t3 - 2.0 * t2 + t) + b * (-2.0 * t3 + 3.0 * t2) + db * (t3 - t2));
        }
    }
    out
}

/// How far `q` is from a stretch.
pub fn off(a: Vec2, b: Vec2, q: Vec2) -> f32 {
    nearest(a, b, q).distance(q)
}

/// The nearest point to `q` on a stretch.
fn nearest(a: Vec2, b: Vec2, q: Vec2) -> Vec2 {
    let d = b - a;
    a + d * ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)
}

// How towns are laid out, in metres.
/// Between the middles of two streets: a street, a row, two back yards and another row.
const PITCH: f32 = 40.0;
const BLOCK: f32 = 84.0;
/// Half a street, pavements included.
const STREET: f32 = crate::street::ROAD_HALF + crate::street::WALK;

struct Town {
    name: &'static str,
    frame: Frame,
    streets: usize,
    blocks: usize,
}

impl Town {
    /// Half its length along the streets, out to the far kerbs.
    fn half_u(&self) -> f32 {
        (self.blocks as f32 * BLOCK + (self.blocks + 1) as f32 * STREET * 2.0) * 0.5
    }
    fn street(&self, i: usize) -> f32 {
        (i as f32 - (self.streets - 1) as f32 * 0.5) * PITCH
    }
    fn cross(&self, j: usize) -> f32 {
        -self.half_u() + STREET + j as f32 * (BLOCK + STREET * 2.0)
    }
    /// The street and the cross street the roads come in by.
    fn main(&self) -> (usize, usize) {
        (self.streets / 2, self.blocks.div_ceil(2))
    }
    /// Where a road meets it, and which way it leaves.
    fn gate(&self, side: Side) -> (Vec2, Vec2) {
        let (i, j) = self.main();
        let (l, d) = match side {
            Side::West => (Vec2::new(-self.half_u(), self.street(i)), -Vec2::X),
            Side::East => (Vec2::new(self.half_u(), self.street(i)), Vec2::X),
            Side::North => (Vec2::new(self.cross(j), self.street(0) - STREET), -Vec2::Y),
            Side::South => (Vec2::new(self.cross(j), self.street(self.streets - 1) + STREET), Vec2::Y),
        };
        (self.frame.out(l), self.frame.out(l + d) - self.frame.out(l))
    }
}

/// What's there already on a piece of good ground: something to start from, and room in the middle
/// for eight foundations by eight.
fn claim(c: Claim, seed: u64, rng: &mut StdRng, put: &mut dyn FnMut(Build, f32, f32, f32)) {
    let flip = if seed % 2 == 0 { 1.0 } else { -1.0 };
    let walls = |put: &mut dyn FnMut(Build, f32, f32, f32), r: f32, h: f32| {
        for (u, v, len, turn) in [(0.0, r, r * 2.0, 0.0), (-r, 0.0, r * 2.0, PI * 0.5), (r, 0.0, r * 2.0, PI * 0.5), (-r * 0.6, -r, r * 0.8, 0.0), (r * 0.6, -r, r * 0.8, 0.0)] {
            put(Build::Wall { len, h }, u, v, turn);
        }
    };
    match c {
        Claim::Hilltop => {
            put(Build::Sandbags { r: 19.0 }, 0.0, 0.0, rng.random_range(-0.5..0.5));
            put(Build::Crates { n: 2 }, 14.0 * flip, 10.0, 0.4);
            put(Build::Tent, -14.5 * flip, 9.0, 0.7);
        }
        Claim::Shore => {
            put(Build::Shed { w: 7.0, d: 9.0, h: 3.2 }, 15.0 * flip, 8.0, 0.0);
            put(Build::Logs { n: 3 }, -16.0 * flip, 12.0, 0.4);
            put(Build::Fire, -13.0 * flip, -12.0, 0.0);
        }
        Claim::Ruin => {
            put(Build::Shell { w: 15.0, floors: 2 }, -11.0 * flip, 12.5, 0.0);
            put(Build::Shell { w: 9.0, floors: 1 }, 14.0 * flip, 12.5, 0.0);
            put(Build::Boulders { n: 5 }, 12.0 * flip, -14.0, 0.0);
        }
        Claim::Yard => {
            walls(put, 21.0, 2.6);
            put(Build::Shed { w: 9.0, d: 8.0, h: 3.6 }, -14.0 * flip, 11.5, 0.0);
            put(Build::Crates { n: 3 }, 14.0 * flip, 15.0, 0.1);
        }
        Claim::Quarry => {
            put(Build::Boulders { n: 12 }, 15.0 * flip, 13.0, 0.0);
            put(Build::Boulders { n: 9 }, -15.0 * flip, 15.0, 1.0);
            put(Build::Crane, -17.0 * flip, -4.0, 0.3);
            put(Build::Shed { w: 7.0, d: 7.0, h: 3.2 }, 17.0 * flip, -14.0, 0.0);
        }
        Claim::Mast => {
            put(Build::Tall(Tall::Mast { h: 46.0 }), 15.0 * flip, 14.0, 0.0);
            put(Build::Shed { w: 6.0, d: 6.0, h: 3.0 }, 6.5 * flip, 15.0, 0.0);
            put(Build::Crates { n: 1 }, -15.0, 12.0, 0.8);
        }
        Claim::Stockade => {
            for (u, v, turn) in [(-13.0, 18.0, 0.0), (1.5, 18.0, 0.0), (15.5, 15.0, PI * 0.5), (-19.5, 3.0, PI * 0.5), (15.5, 0.0, PI * 0.5), (-13.0, -17.0, 0.0f32)] {
                put(Build::Containers { n: 1 + (rng.random_range(0..3u8)) }, u, v, turn);
            }
            put(Build::Crates { n: 2 }, -9.0, 11.5, 0.2);
        }
        Claim::Garden => {
            walls(put, 20.0, 2.0);
            put(Build::House { w: 8.0, floors: 1, brick: true, kind: Kind::House, garden: false }, 13.0 * flip, 9.0, 0.0);
            put(Build::Tall(Tall::WaterTower), -14.0 * flip, 14.5, 0.0);
        }
    }
}

impl Region {
    fn lay(files: &[File]) -> Self {
        let mut r = Region { lands: vec![], lakes: vec![], places: vec![], shelves: vec![], roads: vec![], sites: vec![], homes: vec![], groves: vec![], cells: vec![] };
        // Every lake first, so no track's laid through one across the border.
        let mut lakes = Vec::new();
        for l in files.iter().flat_map(|f| &f.lakes) {
            lakes.push(Lake { name: leak(&l.name), at: l.at, r: l.r, full: l.full, later: l.later, twist: (!lakes.is_empty()).then(|| l.at.x * 0.013 + l.at.y * 0.007) });
        }
        r.lakes = lakes;
        // Which gates have a road at them, whoever's territory the road's in.
        let gates: Vec<(&str, Side)> = files.iter().flat_map(|f| &f.roads).flat_map(|r| &r.points).filter_map(|s| if let Stop::Gate(n, s) = s { Some((n.as_str(), *s)) } else { None }).collect();
        let towns: Vec<Town> = files.iter().flat_map(|f| &f.towns).map(|t| Town { name: leak(&t.name), frame: Frame { at: t.at, turn: t.heading }, streets: t.streets, blocks: t.blocks }).collect();
        let mut ways_in: Vec<(&str, Side, Vec2, Vec2)> = towns.iter().flat_map(|t| [Side::West, Side::East, Side::North, Side::South].map(|s| (t.name, s, t.gate(s).0, t.gate(s).1))).collect();
        let mut wet = 0;
        for c in files.iter().flat_map(|f| &f.cities) {
            let wanted: Vec<Side> = gates.iter().filter(|g| g.0 == c.name).map(|g| g.1).collect();
            ways_in.extend(cities::lay(c, &wanted).gates.iter().map(|g| (leak(&c.name), g.0, g.1, g.2)));
        }
        for f in files {
            let first = r.places.len();
            r.land(f, &towns, &gates, &ways_in);
            r.lands.push(Land { name: leak(&f.name), about: leak(&f.about), at: f.at, places: first..r.places.len(), lakes: wet..wet + f.lakes.len() });
            wet += f.lakes.len();
        }
        // A fire and a tent for each of those you meet first, facing the shelter.
        for (i, (_, at)) in crate::folk::ROUND_THE_SHELTER.iter().enumerate() {
            let f = Frame { at: *at, turn: at.to_angle() - std::f32::consts::FRAC_PI_2 };
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            r.shelves.push(Shelf { frame: f, half: Vec2::new(4.5, 4.0), fade: 9.0, lift: 0.0, base: Base::Own, bay: None });
            for (build, l, turn) in [(Build::Fire, Vec2::ZERO, 0.0), (Build::Tent, Vec2::new(-3.6 * side, 2.8), -0.9 * side)] {
                let n = r.sites.len() as u64;
                r.sites.push(Site { build, at: f.out(l), yaw: f.yaw() + turn, seed: 0xf01c << 32 | n });
            }
        }
        r.index();
        r
    }

    fn land(&mut self, f: &File, towns: &[Town], gates: &[(&str, Side)], ways_in: &[(&str, Side, Vec2, Vec2)]) {
        let r = self;
        let (sites, roads) = (r.sites.len(), r.roads.len());
        for s in &f.towns {
            r.town(towns.iter().find(|t| t.name == s.name).unwrap(), s, gates);
        }
        for c in &f.cities {
            let wanted: Vec<Side> = gates.iter().filter(|g| g.0 == c.name).map(|g| g.1).collect();
            let name = leak(&c.name);
            let made = cities::lay(c, &wanted);
            r.places.push(Place { name, kind: PlaceKind::City, frame: made.frame, half: made.half, later: later(c.seed) });
            r.shelves.extend(made.shelves);
            r.sites.extend(made.sites);
            r.roads.extend(made.roads.into_iter().map(|p| Road { name, way: Way::Tarmac, points: curve(&p) }));
            r.homes.extend(made.homes);
            r.groves.extend(made.groves);
        }
        for road in &f.roads {
            let mut line = Vec::new();
            for (i, s) in road.points.iter().enumerate() {
                match s {
                    Stop::At(x, z) => line.push(Vec2::new(*x, *z)),
                    Stop::Gate(name, side) => {
                        let &(_, _, at, dir) = ways_in.iter().find(|g| g.0 == name && g.1 == *side).unwrap_or_else(|| panic!("{}: {name} has no gate to the {side:?}", road.name));
                        // Straight out for a bit before it bends.
                        let ahead = at + dir * 34.0;
                        line.extend(if i == 0 { [at, ahead] } else { [ahead, at] });
                    }
                }
            }
            r.roads.push(Road { name: leak(&road.name), way: Way::Tarmac, points: curve(&line) });
        }
        // No house where a road ended up: a curve can bring one closer than the plan had it.
        let (new, mut n) = (&r.roads[roads..], 0);
        r.sites.retain(|s| {
            n += 1;
            n <= sites || s.plan().is_none() || !new.iter().any(|w| w.points.iter().any(|p| p.distance(s.at) < 60.0 && s.covers(*p, w.way.half() + 0.4)))
        });
        for v in &f.villages {
            r.village(v);
        }
        for s in &f.spots {
            r.spot(s);
        }
    }

    /// Which territory `p` is in: Hollow Pines in the middle, and beyond it whichever city's nearest.
    pub fn land_at(&self, p: Vec2) -> usize {
        if p.abs().max_element() < CORE {
            return 0;
        }
        (1..self.lands.len()).min_by(|a, b| self.lands[*a].at.distance_squared(p).total_cmp(&self.lands[*b].at.distance_squared(p))).unwrap_or(0)
    }

    fn town(&mut self, t: &Town, spec: &TownSpec, gates: &[(&str, Side)]) {
        let mut rng = StdRng::seed_from_u64(spec.seed);
        let (f, city) = (t.frame, t.streets * t.blocks > 20);
        let half = Vec2::new(t.half_u(), t.street(t.streets - 1) + STREET + crate::street::DEPTH + 2.0);
        self.shelves.push(Shelf { frame: f, half: half + 6.0, fade: 70.0, lift: 0.0, base: Base::Own, bay: None });
        self.places.push(Place { name: t.name, kind: if city { PlaceKind::City } else { PlaceKind::Town }, frame: f, half, later: later(spec.seed) });
        let mut n = 0u64;
        let mut put = |sites: &mut Vec<Site>, build: Build, l: Vec2, turn: f32| {
            n += 1;
            sites.push(Site { build, at: f.out(l), yaw: f.yaw() + turn, seed: spec.seed << 32 | n });
        };
        let gate = |s: Side| gates.contains(&(t.name, s));
        let (main_i, main_j) = t.main();
        let sites = &mut self.sites;
        // Streets, and the ones across them.
        for i in 0..t.streets {
            for j in 0..t.blocks {
                put(sites, Build::Street { len: BLOCK, busy: true }, Vec2::new(t.cross(j) + STREET + BLOCK * 0.5, t.street(i)), 0.0);
            }
            for j in 0..=t.blocks {
                let at = Vec2::new(t.cross(j), t.street(i));
                let open = [
                    j > 0 || i == main_i && gate(Side::West),
                    j < t.blocks || i == main_i && gate(Side::East),
                    i > 0 || j == main_j && gate(Side::North),
                    i + 1 < t.streets || j == main_j && gate(Side::South),
                ];
                put(sites, Build::Junction { open }, at, 0.0);
                if i + 1 < t.streets {
                    put(sites, Build::Street { len: PITCH - STREET * 2.0, busy: false }, at + Vec2::Y * PITCH * 0.5, PI * 0.5);
                }
            }
        }
        // A few blocks are left open: a church green, a park, a car park.
        let mut open: Vec<(usize, usize, usize)> = Vec::new();
        for kind in 0..if city { 5 } else { 1 } {
            for _ in 0..40 {
                let (i, j) = (rng.random_range(0..t.streets - 1), rng.random_range(0..t.blocks));
                if open.iter().all(|o| o.0.abs_diff(i) + o.1.abs_diff(j) > 1) {
                    open.push((i, j, kind % 3));
                    break;
                }
            }
        }
        for &(i, j, kind) in &open {
            let mid = Vec2::new(t.cross(j) + STREET + BLOCK * 0.5, t.street(i) + PITCH * 0.5);
            let (w, d) = (BLOCK, PITCH - STREET * 2.0);
            match kind {
                0 => {
                    // The church lies along the green, its tower towards the middle of town.
                    put(sites, Build::Church, mid + Vec2::new(-14.0, 0.0), PI * 0.5);
                    put(sites, Build::Graves { w: 26.0, d: d - 6.0 }, mid + Vec2::new(24.0, 0.0), 0.0);
                    put(sites, Build::Green { w, d }, mid, 0.0);
                }
                1 => put(sites, Build::Green { w, d }, mid, 0.0),
                _ => put(sites, Build::CarPark { w: w - 2.0, d: d - 1.0 }, mid, 0.0),
            }
        }
        // The rows, facing each other across every street.
        for i in 0..t.streets {
            for side in [-1.0f32, 1.0] {
                for j in 0..t.blocks {
                    // The gap this row backs on to.
                    let gap = if side > 0.0 { Some(i) } else { i.checked_sub(1) };
                    if gap.is_some_and(|g| open.iter().any(|o| (o.0, o.1) == (g, j))) {
                        continue;
                    }
                    let (a, b) = (t.cross(j) + STREET, t.cross(j) + STREET + BLOCK);
                    let v = t.street(i) + side * STREET;
                    let turn = if side > 0.0 { 0.0 } else { PI };
                    let mut u = a;
                    while b - u > 7.0 {
                        let left = b - u;
                        // 0 in the middle of town, 1 at its edge.
                        let out = (Vec2::new(u, v) / half).length().min(1.3);
                        let roll: f32 = rng.random();
                        let kind = if out < 0.45 {
                            match roll {
                                r if r < 0.30 => Kind::Shop,
                                r if r < 0.44 => Kind::Cafe,
                                r if r < 0.53 => Kind::Pharmacy,
                                r if r < 0.96 => Kind::Flats,
                                _ => Kind::Garage,
                            }
                        } else if out < 0.8 {
                            match roll {
                                r if r < 0.17 => Kind::Shop,
                                r if r < 0.25 => Kind::Cafe,
                                r if r < 0.30 => Kind::Pharmacy,
                                r if r < 0.62 => Kind::Flats,
                                r if r < 0.72 => Kind::Garage,
                                _ => Kind::House,
                            }
                        } else {
                            match roll {
                                r if r < 0.10 => Kind::Shop,
                                r if r < 0.24 => Kind::Flats,
                                r if r < 0.36 => Kind::Garage,
                                _ => Kind::House,
                            }
                        };
                        let (lo, hi) = match kind {
                            Kind::Flats => (12.0, 15.0),
                            Kind::Garage => (9.0, 10.5),
                            Kind::House => (7.5, 9.5),
                            _ => (9.0, 13.0),
                        };
                        let mut w = rng.random_range(lo..hi);
                        if left < w + 7.5 {
                            // The last one takes what's left, if that's a size it can be.
                            w = if left <= 15.0 { left } else { left * 0.5 };
                        }
                        let tall = 2.0 + (spec.floors as f32 - 2.0) * (1.15 - out).clamp(0.0, 1.0) + rng.random_range(-0.9..0.9);
                        let floors = match kind {
                            Kind::Garage => 1,
                            Kind::House => if rng.random_bool(0.8) { 2 } else { 1 },
                            Kind::Flats => (tall + 0.4).round().clamp(2.0, spec.floors as f32) as u8,
                            _ => (tall - 0.3).round().clamp(1.0, spec.floors as f32) as u8,
                        };
                        // (Local x runs the other way on the near side of the street.)
                        let at = Vec2::new(u + w * 0.5, v);
                        if rng.random_bool(0.06) && w > 8.0 {
                            put(sites, Build::Lot { w }, at, turn);
                        } else {
                            put(sites, Build::House { w, floors, brick: rng.random_bool(0.6), kind, garden: false }, at, turn);
                        }
                        u += w;
                        // An alley now and then, and houses stand apart.
                        if b - u > 12.0 && (kind == Kind::House || rng.random_bool(0.16)) {
                            u += rng.random_range(2.2..3.4);
                        }
                    }
                }
            }
        }
        // Walls across the ends of the back yards.
        for i in 0..t.streets - 1 {
            for j in 0..t.blocks {
                if open.iter().any(|o| (o.0, o.1) == (i, j)) {
                    continue;
                }
                let deep = PITCH - 2.0 * (STREET + crate::street::DEPTH + 1.0);
                for u in [t.cross(j) + STREET + 0.4, t.cross(j) + STREET + BLOCK - 0.4] {
                    put(sites, Build::Wall { len: deep * 0.55, h: 2.0 }, Vec2::new(u, t.street(i) + PITCH * 0.5 + deep * 0.2), PI * 0.5);
                }
            }
        }
        // Whoever holds it: at the crossings, and thicker in the city.
        for i in 0..t.streets {
            for j in 0..=t.blocks {
                if (i + j) % 2 == 0 && (city || (i + j) % 4 == 0 || i == main_i && j == main_j) {
                    let l = Vec2::new(t.cross(j), t.street(i));
                    self.homes.push(Home { at: f.out(l), many: if city { (2, 4) } else { (2, 3) }, hard: city && (l / half).length() < 0.35 });
                }
            }
        }
    }

    fn village(&mut self, s: &VillageSpec) {
        let to = self.nearest_way(s.at);
        let track: &'static [Vec2] = Box::leak(Box::new([to]));
        let v = village::generate(&village::Spec { name: leak(&s.name), seed: s.seed, centre: s.at, heading: s.heading, length: s.length, bend: 0.3 + (s.seed % 5) as f32 * 0.06, track });
        let frame = Frame { at: v.centre, turn: 0.0 };
        self.shelves.push(Shelf { frame, half: Vec2::splat(v.r), fade: 34.0, lift: 0.0, base: Base::Own, bay: None });
        self.places.push(Place { name: v.name, kind: PlaceKind::Village, frame, half: Vec2::splat(v.r * 0.8), later: later(s.seed) });
        for (i, c) in v.cottages.iter().enumerate() {
            let (at, yaw) = v.site(c);
            let kind = match c.kind {
                village::Use::Shop => Kind::Shop,
                village::Use::Garage => Kind::Garage,
                village::Use::Cottage => Kind::House,
            };
            self.sites.push(Site { build: Build::House { w: c.w, floors: c.floors, brick: c.brick, kind, garden: kind == Kind::House }, at, yaw, seed: s.seed << 32 | i as u64 + 1 });
        }
        let end = v.track[0];
        self.roads.push(Road { name: v.name, way: Way::Lane, points: curve(&v.lane) });
        self.way_out(v.name, end, (end - v.centre).normalize_or(Vec2::X), 1.0);
        self.homes.push(Home { at: v.scav_spot(), many: (2, 3), hard: false });
    }

    /// The nearest point on any road.
    fn nearest_way(&self, p: Vec2) -> Vec2 {
        let near = |r: &Road| r.points.windows(2).map(|s| nearest(s[0], s[1], p)).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap();
        self.roads.iter().map(near).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p)
    }

    /// A track from `from`, leaving along `dir`, to the nearest road it can get to without crossing
    /// water or somebody's yard.
    fn way_out(&mut self, name: &'static str, from: Vec2, dir: Vec2, lead: f32) {
        let start = from + dir * 16.0 * lead;
        let mut ends: Vec<Vec2> = self.roads.iter().filter(|r| r.name != name).flat_map(|r| r.points.iter().copied()).collect();
        // The old tracks out of the middle count as well.
        ends.extend(crate::street::TRACK);
        ends.extend(village::VILLAGES.iter().flat_map(|v| v.track.clone()));
        ends.sort_by(|a, b| a.distance(start).total_cmp(&b.distance(start)));
        let clear = |to: Vec2| {
            if (to - start).dot(dir) < 0.0 {
                return false;
            }
            let n = (start.distance(to) / 6.0).ceil() as usize;
            (0..=n).all(|i| {
                let p = start.lerp(to, i as f32 / n.max(1) as f32);
                self.lakes.iter().all(|l| l.at.distance(p) > l.r * if l.full { 1.2 } else { 1.7 })
                    && self.shelves.iter().all(|s| s.weight(from) > 0.99 || outside(s.frame.within(p), s.half) > 3.0 || p.distance(to) < 8.0)
                    && !crate::street::in_street(p.x, p.y, 4.0)
            })
        };
        // Nor across another road, at whatever height that is. (Hollow Pines has its tracks already.)
        let over = |to: Vec2| {
            let n = (start.distance(to) / 5.0).ceil() as usize;
            from.abs().max_element() > CORE
                && (0..n).map(|i| start.lerp(to, i as f32 / n as f32)).filter(|p| p.distance(to) > 24.0).any(|p| self.roads.iter().filter(|r| r.name != name).any(|r| r.points.iter().any(|q| q.distance(p) < 10.0)))
        };
        let good = || ends.iter().copied().take(4000).filter(|e| clear(*e));
        let to = good().take(60).find(|e| !over(*e)).or_else(|| good().next()).unwrap_or(ends[0]);
        // It wanders a little on the way.
        let side = if (from.x as i32) % 2 == 0 { 1.0 } else { -1.0 };
        let line = |lean: f32| {
            let mid = start.lerp(to, 0.5) + (to - start).perp() * 0.07 * lean;
            curve(&if start.distance(to) > 40.0 { vec![from, start, mid, to] } else { vec![from, start, to] })
        };
        // The other way round if that's through somebody's shed.
        let open = |l: &Vec<Vec2>| l.iter().all(|p| self.sites.iter().all(|s| s.at.distance(*p) > 60.0 || s.plan().is_none() || !s.covers(*p, Way::Track.half() + 0.3)));
        let points = [side, -side, 0.0, side * 3.0, -side * 3.0].into_iter().map(line).find(open).unwrap_or_else(|| line(side));
        self.roads.push(Road { name, way: Way::Track, points });
    }

    fn spot(&mut self, s: &SpotSpec) {
        let mut rng = StdRng::seed_from_u64(s.seed);
        // Its front towards the nearest road, give or take.
        let to = self.nearest_way(s.at) - s.at;
        let f = Frame { at: s.at, turn: to.x.atan2(-to.y) + rng.random_range(-0.25..0.25) };
        let mut n = 0;
        let mut put = |sites: &mut Vec<Site>, build: Build, u: f32, v: f32, turn: f32| {
            n += 1;
            sites.push(Site { build, at: f.out(Vec2::new(u, v)), yaw: f.yaw() + turn, seed: s.seed << 32 | n });
        };
        let house = |w: f32, floors: u8, kind: Kind| Build::House { w, floors, brick: s.seed % 2 == 0, kind, garden: false };
        let sites = &mut self.sites;
        let flip = if s.seed % 2 == 0 { 1.0 } else { -1.0 };
        let half = match s.kind {
            SpotKind::Farm => {
                put(sites, house(9.0, 2, Kind::House), -15.0 * flip, 2.0, 0.0);
                put(sites, Build::Shed { w: 12.0, d: 19.0, h: 4.6 }, 9.0 * flip, 1.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 13.0, h: 3.8 }, -14.0 * flip, 17.0, 0.12);
                put(sites, Build::Logs { n: 3 }, 20.0 * flip, 8.0, 1.5);
                // Out on the flats and the vale they pump and grind by wind.
                if (328..=382).contains(&s.seed) || (426..=430).contains(&s.seed) {
                    put(sites, Build::Tall(Tall::Turbine), -3.0 * flip, 25.0, 0.0);
                }
                put(sites, Build::Yard { kind: s.kind, w: 40.0, d: 18.0 }, 0.0, -8.0, 0.0);
                Vec2::new(26.0, 28.0)
            }
            SpotKind::Station => {
                put(sites, house(10.0, 1, Kind::Garage), 5.5, 9.5, 0.0);
                put(sites, house(9.0, 1, Kind::Shop), -4.5, 9.5, 0.0);
                put(sites, Build::Forecourt, 0.0, 0.0, 0.0);
                put(sites, Build::Yard { kind: s.kind, w: 24.0, d: 14.0 }, 0.0, 0.0, 0.0);
                Vec2::new(17.0, 20.0)
            }
            SpotKind::Sawmill => {
                put(sites, Build::Shed { w: 14.0, d: 26.0, h: 5.2 }, -12.0 * flip, -6.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 11.0, h: 3.6 }, 15.0 * flip, 12.0, 0.0);
                for k in 0..5 {
                    put(sites, Build::Logs { n: 4 + (k % 3) as u8 }, (6.0 + (k % 2) as f32 * 9.0) * flip, -14.0 + (k / 2) as f32 * 6.5, rng.random_range(-0.1..0.1));
                }
                put(sites, Build::Yard { kind: s.kind, w: 34.0, d: 26.0 }, 6.0 * flip, -4.0, 0.0);
                Vec2::new(27.0, 27.0)
            }
            SpotKind::Depot => {
                put(sites, Build::Shed { w: 13.0, d: 22.0, h: 5.2 }, -17.0, 0.0, 0.0);
                put(sites, Build::Shed { w: 13.0, d: 22.0, h: 5.2 }, 17.0, 0.0, 0.0);
                put(sites, Build::Shed { w: 9.0, d: 9.0, h: 3.4 }, 0.0, 16.0, 0.0);
                let made = Made::of(s.seed);
                put(sites, Build::Tent, -9.0, -4.0, 0.4);
                // Where they sleep, behind the sheds, and somewhere to watch from at each corner.
                for side in [-1.0, 1.0] {
                    put(sites, Build::Hut, side * 10.5, -7.0 - 9.5, 0.0);
                    put(sites, Build::Watchtower, side * 28.0, -18.8, 0.0);
                    put(sites, Build::Sandbags { r: 2.3 }, side * 6.4, -26.4, PI);
                }
                put(sites, Build::Watchtower, -28.0 * flip, 28.8, PI);
                put(sites, Build::Fire, 0.0, -3.0, 0.0);
                put(sites, Build::Crates { n: 3 }, 6.0, 4.0, 0.3);
                put(sites, Build::Crates { n: 2 }, -6.5, 10.0, 1.2);
                // Where they plan it, mend it, practise it and eat after it.
                put(sites, Build::Life(Works::Cookhouse), 0.0, 5.6, 0.0);
                put(sites, Build::Life(Works::Ops), 18.0 * flip, -9.6, 0.0);
                put(sites, Build::Life(Works::Armourer), -17.4 * flip, -9.0, 0.0);
                put(sites, Build::Life(Works::Range { len: 27.0 }), 28.4 * flip, -7.0, 0.0);
                put(sites, Build::Life(Works::Latrine), -29.4 * flip, 6.0, 0.0);
                put(sites, Build::Life(Works::Cage), -6.6 * flip, 27.4, 0.0);
                put(sites, Build::Life(Works::Scrap), 6.8 * flip, 27.0, 0.0);
                for side in [-1.0, 1.0] {
                    put(sites, Build::Life(Works::Stakes { len: 8.0 }), side * 14.6, -26.0, side * 0.12);
                }
                // A wall all round, and one way through it at the front. (Each stretch's outside
                // is its front.)
                for (u, v, len, turn) in [(0.0, 32.0, 64.0, PI), (-32.0, 5.0, 54.0, PI * 0.5), (32.0, 5.0, 54.0, -PI * 0.5), (-18.0, -22.0, 28.0, 0.0), (18.0, -22.0, 28.0, 0.0)] {
                    put(sites, Build::Palisade { len, made }, u, v, turn);
                }
                put(sites, Build::Gateway { wide: 7.6, made }, 0.0, -22.0, 0.0);
                put(sites, Build::Yard { kind: s.kind, w: 40.0, d: 30.0 }, 0.0, -8.0, 0.0);
                Vec2::new(33.0, 33.0)
            }
            SpotKind::Church => {
                put(sites, Build::Church, 0.0, 0.0, 0.0);
                put(sites, Build::Graves { w: 12.0, d: 24.0 }, 13.0, 8.0, 0.0);
                put(sites, Build::Graves { w: 10.0, d: 20.0 }, -12.5, 9.0, 0.0);
                for (u, v, len, turn) in [(0.0, 23.5, 42.0, 0.0), (-21.0, 7.0, 32.0, PI * 0.5), (21.0, 7.0, 32.0, PI * 0.5), (-12.5, -9.0, 17.0, 0.0), (12.5, -9.0, 17.0, 0.0)] {
                    put(sites, Build::Wall { len, h: 1.1 }, u, v, turn);
                }
                Vec2::new(22.0, 24.0)
            }
            // Two in three have been there long enough to put a wall round it.
            SpotKind::Camp if walled(s.seed) => {
                let made = Made::of(s.seed);
                put(sites, Build::Watchtower, 9.6 * flip, -9.8, 0.0);
                // By how they live, and always so that whoever's in the tower can see the gate, the
                // stores are at the back, and nobody sleeps next to the latrine.
                let side = PI * 0.5 * flip;
                match Trade::of(s.seed) {
                    Trade::Soldiers => {
                        put(sites, Build::Fire, -3.2 * flip, -5.6, 0.0);
                        put(sites, Build::Hut, -8.6 * flip, 2.4, 0.0);
                        put(sites, Build::Life(Works::Ops), -1.6 * flip, 1.6, 0.0);
                        put(sites, Build::Life(Works::Range { len: 12.8 }), 9.8 * flip, -1.6, 0.0);
                        put(sites, Build::Life(Works::Armourer), -11.6 * flip, -6.0, -side + PI);
                        put(sites, Build::Life(Works::Latrine), 5.6 * flip, 10.4, 0.0);
                        put(sites, Build::Crates { n: 3 }, -1.4 * flip, 10.6, 0.0);
                    }
                    Trade::Raiders => {
                        put(sites, Build::Fire, 0.0, -2.4, 0.0);
                        put(sites, Build::Hut, 6.4 * flip, 2.4, 0.0);
                        put(sites, Build::Life(Works::Cage), -1.8 * flip, 9.4, 0.0);
                        put(sites, Build::Life(Works::Scrap), -8.6 * flip, 8.4, 0.0);
                        put(sites, Build::Tent, -8.6 * flip, 1.6, -1.1 * flip);
                        put(sites, Build::Tent, -8.2 * flip, -5.2, -1.4 * flip);
                        put(sites, Build::Life(Works::Latrine), 10.9 * flip, 10.3, 0.0);
                        put(sites, Build::Crates { n: 2 }, 0.2 * flip, 4.4, 0.4);
                    }
                    Trade::Growers => {
                        put(sites, Build::Fire, 3.4 * flip, -5.4, 0.0);
                        put(sites, Build::Life(Works::Garden { w: 7.0, d: 9.4 }), -8.2 * flip, -6.8, 0.0);
                        put(sites, Build::Hut, -8.6 * flip, 3.3, 0.0);
                        put(sites, Build::Life(Works::Cookhouse), 0.6 * flip, 1.0, 0.0);
                        put(sites, Build::Tent, 8.2 * flip, 2.4, 1.3 * flip);
                        put(sites, Build::Life(Works::Latrine), 10.8 * flip, 10.3, 0.0);
                        put(sites, Build::Crates { n: 2 }, 1.6 * flip, 10.4, 0.1);
                    }
                    Trade::Hunters => {
                        put(sites, Build::Fire, -0.8 * flip, -3.4, 0.0);
                        put(sites, Build::Life(Works::Racks), -8.6 * flip, -8.4, 0.0);
                        put(sites, Build::Tent, -8.4 * flip, 0.6, -1.2 * flip);
                        put(sites, Build::Hut, -4.4 * flip, 3.4, 0.0);
                        put(sites, Build::Life(Works::Armourer), 11.6 * flip, 1.0, -side);
                        put(sites, Build::Tent, 4.4 * flip, 6.2, 1.2 * flip);
                        put(sites, Build::Logs { n: 3 }, 9.4 * flip, 6.4, side);
                        put(sites, Build::Life(Works::Latrine), 5.0 * flip, 10.6, 0.0);
                        put(sites, Build::Crates { n: 2 }, -10.4 * flip, 8.0, 1.5);
                    }
                }
                for (u, v, len, turn) in [(0.0, 13.0, 26.0, PI), (-13.0, 0.0, 26.0, PI * 0.5), (13.0, 0.0, 26.0, -PI * 0.5), (-7.75, -13.0, 10.5, 0.0), (7.75, -13.0, 10.5, 0.0)] {
                    put(sites, Build::Palisade { len, made }, u, v, turn);
                }
                put(sites, Build::Gateway { wide: 4.6, made }, 0.0, -13.0, 0.0);
                // Nothing comes at the gate in a straight line.
                for side in [-1.0, 1.0] {
                    put(sites, Build::Life(Works::Stakes { len: 5.6 }), side * 6.6, -16.6, side * 0.22);
                }
                Vec2::new(14.0, 14.0)
            }
            SpotKind::Camp => {
                put(sites, Build::Fire, 0.0, 0.0, 0.0);
                put(sites, Build::Tent, -4.6, 2.2, -1.1);
                if s.seed % 3 != 0 {
                    put(sites, Build::Tent, 4.2, 3.4, 1.2);
                }
                put(sites, Build::Crates { n: 2 }, 3.4, -2.6, 0.4);
                Vec2::new(9.0, 9.0)
            }
            SpotKind::Market => {
                put(sites, Build::Gateway { wide: 9.0, made: Made::Logs }, 0.0, -26.0, 0.0);
                for (u, v, len, turn) in [(0.0, 26.0, 60.0, PI), (-30.0, 0.0, 52.0, PI * 0.5), (30.0, 0.0, 52.0, -PI * 0.5), (-17.4, -26.0, 25.2, 0.0), (17.4, -26.0, 25.2, 0.0)] {
                    put(sites, Build::Palisade { len, made: Made::Logs }, u, v, turn);
                }
                put(sites, Build::CarPark { w: 42.0, d: 13.0 }, 0.0, -15.5, 0.0);
                for (i, line) in market::LINES.into_iter().enumerate() {
                    let l = market::stall_at(i);
                    put(sites, Build::Stall(line), l.x, l.y, 0.0);
                }
                put(sites, Build::Shed { w: 13.0, d: 15.0, h: 4.8 }, -14.0 * flip, 8.0, 0.0);
                put(sites, Build::Hut, 6.0 * flip, 13.0, 0.0);
                put(sites, Build::Fire, 17.5 * flip, 13.0, 0.0);
                put(sites, Build::Tent, 22.5 * flip, 16.5, -1.2 * flip);
                put(sites, Build::Tent, 14.5 * flip, 20.0, 0.4);
                put(sites, Build::Logs { n: 3 }, 25.5 * flip, 7.5, PI * 0.5);
                put(sites, Build::Watchtower, 26.6 * flip, -19.6, 0.0);
                market::HALF
            }
            SpotKind::Claim(c) => {
                claim(c, s.seed, &mut rng, &mut |build, u, v, turn| put(sites, build, u, v, turn));
                Vec2::new(24.0, 24.0)
            }
        };
        let lift = match s.kind {
            SpotKind::Claim(Claim::Hilltop) => 9.0,
            SpotKind::Claim(Claim::Mast) => 4.0,
            SpotKind::Claim(Claim::Quarry) => -5.0,
            _ => 0.0,
        };
        self.shelves.push(Shelf { frame: f, half, fade: if s.kind == SpotKind::Camp { 16.0 } else { 34.0 }, lift, base: Base::Own, bay: None });
        let name = leak(&s.name);
        self.places.push(Place { name, kind: PlaceKind::Spot(s.kind), frame: f, half, later: later(s.seed) });
        if !matches!(s.kind, SpotKind::Camp) {
            let away = f.out(-Vec2::Y) - f.at;
            self.way_out(name, f.out(Vec2::new(0.0, -half.y * 0.72)), away, 1.0);
        }
        let home = |u: f32, v: f32, many, hard| Home { at: f.out(Vec2::new(u, v)), many, hard };
        match s.kind {
            SpotKind::Depot => self.homes.extend([home(0.0, -5.0, (3, 4), true), home(0.0, 11.0, (2, 3), true)]),
            SpotKind::Camp if walled(s.seed) => self.homes.push(home(0.0, -4.6, (3, 5), false)),
            SpotKind::Camp => self.homes.push(home(0.0, 0.0, (2, 4), false)),
            // Somebody's always there first, now and then.
            SpotKind::Claim(_) => self.homes.extend((s.seed % 3 == 0).then(|| home(0.0, 0.0, (1, 3), false))),
            // (Nobody makes trouble where they buy their bread.)
            SpotKind::Market => {}
            SpotKind::Church => self.homes.extend((s.seed % 2 == 1).then(|| home(0.0, -7.0, (1, 2), false))),
            _ => self.homes.push(home(0.0, -8.0, (1, 3), false)),
        }
    }

    /// Note what's in each square.
    fn index(&mut self) {
        self.cells = (0..CELLS * CELLS).map(|_| Cell::default()).collect();
        let span = |lo: Vec2, hi: Vec2| {
            let g = |v: f32| ((v + HALF) / CELL).floor().clamp(0.0, CELLS as f32 - 1.0) as usize;
            (g(lo.y)..=g(hi.y)).flat_map(move |j| (g(lo.x)..=g(hi.x)).map(move |i| j * CELLS + i)).collect::<Vec<_>>()
        };
        for (i, r) in self.roads.iter().enumerate() {
            for (k, s) in r.points.windows(2).enumerate() {
                for c in span(s[0].min(s[1]) - ROAD_REACH, s[0].max(s[1]) + ROAD_REACH) {
                    self.cells[c].ways.push((i as u16, k as u16));
                }
            }
        }
        for (i, s) in self.sites.iter().enumerate() {
            let (at, r) = s.round();
            for c in span(at - r - 4.0, at + r + 4.0) {
                self.cells[c].sites.push(i as u16);
            }
        }
        for (i, s) in self.shelves.iter().enumerate() {
            let r = s.half.length() + s.fade;
            for c in span(s.frame.at - r, s.frame.at + r) {
                self.cells[c].shelves.push(i as u16);
            }
        }
        for (i, g) in self.groves.iter().enumerate() {
            let r = g.1.length();
            for c in span(g.0.at - r, g.0.at + r) {
                self.cells[c].groves.push(i as u16);
            }
        }
        for (i, l) in self.lakes.iter().enumerate() {
            for c in span(l.at - l.r * 1.9, l.at + l.r * 1.9) {
                self.cells[c].lakes.push(i as u16);
            }
        }
    }

    // --- asking about a spot --------------------------------------------------------------------

    /// The stretches of road round here: which road, and which stretch.
    pub fn ways_near(&self, p: Vec2) -> &[(u16, u16)] {
        cell_of(p).map_or(&[], |c| &self.cells[c].ways)
    }

    /// There's a road, a lake or a place to stand on somewhere in this square of the map.
    pub fn anything_in(&self, corner: Vec2, side: f32) -> bool {
        let n = (side / CELL) as usize;
        (0..n * n).filter_map(|k| cell_of(corner + Vec2::new((k % n) as f32 + 0.5, (k / n) as f32 + 0.5) * CELL)).any(|c| {
            let c = &self.cells[c];
            !(c.ways.is_empty() && c.shelves.is_empty() && c.lakes.is_empty())
        })
    }

    pub fn shelves_near(&self, p: Vec2) -> &[u16] {
        cell_of(p).map_or(&[], |c| &self.cells[c].shelves)
    }

    pub fn lakes_near(&self, p: Vec2) -> &[u16] {
        cell_of(p).map_or(&[], |c| &self.cells[c].lakes)
    }

    pub fn sites_near(&self, p: Vec2) -> impl Iterator<Item = &Site> {
        cell_of(p).map_or(&[][..], |c| &self.cells[c].sites).iter().map(|i| &self.sites[*i as usize])
    }

    /// Metres past the edge of the nearest road (negative on it), if there's one near.
    pub fn road_dist(&self, p: Vec2) -> f32 {
        self.ways_near(p)
            .iter()
            .map(|&(r, k)| {
                let road = &self.roads[r as usize];
                let (a, b) = (road.points[k as usize], road.points[k as usize + 1]);
                nearest(a, b, p).distance(p) - road.way.half()
            })
            .fold(f32::MAX, f32::min)
    }

    /// Nothing built there and no road over it, with `room` to spare.
    pub fn free(&self, p: Vec2, room: f32) -> bool {
        self.road_dist(p) > room && !self.sites_near(p).any(|s| s.covers(p, room))
    }

    /// How thick the trees stand at `p`, if it's in a park.
    pub fn grove(&self, p: Vec2) -> f32 {
        cell_of(p).map_or(0.0, |c| self.cells[c].groves.iter().map(|&i| &self.groves[i as usize]).filter(|g| outside(g.0.within(p), g.1) <= 0.0).map(|g| g.2).fold(0.0, f32::max))
    }

    /// 1 on ground made level for a place, easing to 0 round it.
    pub fn levelled(&self, p: Vec2) -> f32 {
        self.shelves_near(p).iter().map(|&i| self.shelves[i as usize].weight(p)).fold(0.0, f32::max)
    }

    /// 1 on the level part itself, gone a few metres outside it.
    pub fn on_a_shelf(&self, p: Vec2) -> f32 {
        self.shelves_near(p).iter().map(|&i| &self.shelves[i as usize]).fold(0.0, |on, s| {
            let own = 1.0 - (outside(s.frame.within(p), s.half) / 8.0).min(1.0);
            // (The side of a hill in a town isn't level, though the town is.)
            if s.base == Base::Before && s.weight(p) > 0.0 { own } else { own.max(on) }
        })
    }

    /// The place `p` is in, if any.
    pub fn place(&self, p: Vec2) -> Option<&Place> {
        self.places.iter().find(|q| q.holds(p, if q.kind == PlaceKind::Village { 8.0 } else { 14.0 }))
    }

    /// The road under your feet, and how far you are from its middle.
    pub fn road(&self, p: Vec2) -> Option<(&Road, f32)> {
        self.ways_near(p)
            .iter()
            .map(|&(r, k)| {
                let road = &self.roads[r as usize];
                (road, nearest(road.points[k as usize], road.points[k as usize + 1], p).distance(p))
            })
            .filter(|(r, d)| *d < r.way.half() + 0.5)
            .min_by(|a, b| (a.1 - a.0.way.half()).total_cmp(&(b.1 - b.0.way.half())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map on the website: `HOLDOUT_WEBMAP=website/map.json` writes out where everything is.
    #[test]
    #[ignore]
    fn web_map() {
        let Ok(file) = std::env::var("HOLDOUT_WEBMAP") else { return };
        let r = &*REGION;
        let list = |v: Vec<String>| format!("[{}]", v.join(","));
        let lands = r.lands.iter().map(|l| format!("[{:?},{:?},{:.0},{:.0}]", l.name, l.about, l.at.x, l.at.y)).collect();
        // Twenty-four points round each shore.
        let lakes = r.lakes.iter().map(|l| {
            let shore = (0..24).map(|i| i as f32 / 24.0 * std::f32::consts::TAU).map(|a| l.at + Vec2::from_angle(a) * l.r * l.reach(a)).map(|p| format!("{:.0},{:.0}", p.x, p.y)).collect();
            format!("[{:?},{}]", l.name, list(shore))
        }).collect();
        let roads = r.roads.iter().map(|w| format!("[{},{}]", w.way as u8, list(w.points.iter().map(|p| format!("{:.0},{:.0}", p.x, p.y)).collect()))).collect();
        let places = r.places.iter().map(|p| {
            let (kind, about) = match p.kind {
                PlaceKind::City => ("city".into(), ""),
                PlaceKind::Town => ("town".into(), ""),
                PlaceKind::Village => ("village".into(), ""),
                PlaceKind::Spot(SpotKind::Claim(c)) => ("claim".into(), c.about()),
                PlaceKind::Spot(k) => (format!("{k:?}").to_lowercase(), ""),
            };
            format!("[{:?},{kind:?},{:.0},{:.0},{about:?}]", p.name, p.frame.at.x, p.frame.at.y)
        }).collect();
        // Middle, half sizes and degrees round.
        let houses = r.sites.iter().filter_map(|s| s.plan().map(|(at, half)| format!("{:.0},{:.0},{:.0},{:.0},{:.0}", at.x, at.y, half.x, half.y, -s.yaw.to_degrees().rem_euclid(180.0)))).collect();
        std::fs::write(file, format!("{{\"lands\":{},\"lakes\":{},\"roads\":{},\"places\":{},\"houses\":{}}}\n", list(lands), list(lakes), list(roads), list(places), list(houses))).unwrap();
    }

    /// The models of the cities on the website: `HOLDOUT_WEBMODEL=cities.json` writes out the ground
    /// each of them stands on, everything that's built there and where the trees are.
    #[test]
    #[ignore]
    fn web_model() {
        const HALF: f32 = 340.0;
        const STEP: f32 = 10.0;
        let Ok(file) = std::env::var("HOLDOUT_WEBMODEL") else { return };
        let r = &*REGION;
        let t = crate::terrain::Terrain::generate(crate::terrain::SEED);
        let list = |v: Vec<String>| format!("[{}]", v.join(","));
        let n = (HALF * 2.0 / STEP) as i32;
        let cities = r.places.iter().filter(|p| p.kind == PlaceKind::City).map(|p| {
            let c = p.frame.at;
            let at = |i: i32, j: i32| c + Vec2::new(i as f32 * STEP - HALF, j as f32 * STEP - HALF);
            let ground = (0..=n).flat_map(|j| (0..=n).map(move |i| at(i, j))).map(|q| format!("{:.1}", t.height(q.x, q.y))).collect();
            let water = (0..=n).flat_map(|j| (0..=n).map(move |i| at(i, j))).map(|q| t.water_at(q.x, q.y)).fold(f32::MIN, f32::max);
            // What it is, its middle, its half sizes, degrees round, how high, and whether it's brick.
            let built = r.sites.iter().filter(|s| (s.at - c).abs().max_element() < HALF - 6.0).filter_map(|s| {
                let (kind, h, brick) = match &s.build {
                    Build::House { floors, brick, .. } => ("house", *floors as f32 * 3.0, *brick),
                    Build::Shell { floors, .. } => ("shell", *floors as f32 * 3.0, true),
                    Build::Block { floors, .. } => ("block", *floors as f32 * 3.0, false),
                    Build::Hall { floors, .. } => ("hall", *floors as f32 * 3.6, false),
                    Build::Works { h, .. } => ("works", *h, true),
                    Build::Shed { h, .. } => ("shed", *h, false),
                    Build::Hut => ("shed", 2.6, false),
                    Build::Church => ("church", 7.0, false),
                    Build::Cathedral => ("cathedral", 16.0, false),
                    Build::Palace => ("palace", 11.0, false),
                    Build::Keep => ("keep", 18.0, false),
                    Build::Rampart { h, .. } => ("rampart", *h, false),
                    Build::Gatehouse => ("gatehouse", 9.0, false),
                    Build::Containers { n } => ("containers", *n as f32 * 1.3, false),
                    Build::Crane => ("crane", 24.0, false),
                    Build::Quay { .. } => ("quay", 0.6, false),
                    Build::Street { .. } => ("street", 0.0, false),
                    Build::Junction { .. } | Build::Circus { .. } => ("street", 0.0, true),
                    Build::Rails { .. } => ("rails", 0.0, false),
                    Build::Tall(tall) => match tall {
                        Tall::Chimney { h } => ("chimney", *h, true),
                        Tall::Cooling { h } => ("cooling", *h, false),
                        Tall::GasHolder { .. } => ("holder", 14.0, false),
                        Tall::WaterTower => ("watertower", 20.0, false),
                        Tall::Mast { h } => ("mast", *h, false),
                        Tall::Lighthouse => ("lighthouse", 22.0, false),
                        Tall::Turbine => ("mast", 30.0, false),
                        Tall::ClockTower => ("clock", 26.0, false),
                        Tall::RoundTower => ("tower", 12.0, false),
                    },
                    _ => return None,
                };
                let (half, near, far) = s.floor()?;
                let m = s.spot(Vec2::new(0.0, (near + far) * 0.5)) - c;
                Some(format!("[{kind:?},{:.1},{:.1},{:.1},{:.1},{:.0},{h:.1},{}]", m.x, m.y, half, (far - near) * 0.5, s.yaw.to_degrees().rem_euclid(360.0), brick as u8))
            }).collect();
            let trees = (0..5200).filter_map(|i| {
                let chance = |k: u32| crate::carpentry::chance(i, k);
                let q = (Vec2::new(chance(11), chance(29)) - 0.5) * (HALF * 2.0 - 8.0);
                let w = c + q;
                let near = q.length() / HALF;
                (chance(47) < 0.10 + 0.9 * near * near && r.free(w, 5.0) && r.road_dist(w) > 7.0 && t.height(w.x, w.y) > t.water_at(w.x, w.y) + 0.5 && r.sites_near(w).all(|s| !s.covers(w, 4.0))).then(|| format!("{:.0},{:.0}", q.x, q.y))
            }).collect();
            format!("{{\"name\":{:?},\"water\":{water:.1},\"ground\":{},\"built\":{},\"trees\":{}}}", p.name, list(ground), list(built), list(trees))
        }).collect();
        std::fs::write(file, format!("{}\n", list(cities))).unwrap();
    }

    /// Where to stand for a look at each place from its front, for HOLDOUT_LOOK.
    #[test]
    #[ignore]
    fn viewpoints() {
        for r in REGION.roads.iter().filter(|r| r.name == "Eastgate Fuel") {
            println!("ROAD {:?} {:?}", r.way, r.points);
        }
        for p in &REGION.places {
            let (back, side) = (p.half.y + 14.0, p.half.x * 0.35);
            let (cam, to) = (p.frame.out(Vec2::new(side, -back)), p.frame.out(Vec2::new(0.0, -2.0)));
            let d = to - cam;
            println!("VIEW {}|{:.1},{:.1},{:.2}", p.name, cam.x, cam.y, (-d.x).atan2(-d.y));
        }
    }

    /// `HOLDOUT_BY="Ashfold;Ironholt" cargo test camp_spots -- --ignored --nocapture`: level, open
    /// ground just outside each of those, for somebody to have a fire on.
    #[test]
    #[ignore]
    fn camp_spots() {
        let t = crate::terrain::Terrain::generate(crate::terrain::SEED);
        for name in std::env::var("HOLDOUT_BY").unwrap_or_default().split(';') {
            let Some(p) = REGION.places.iter().find(|p| p.name == name) else { continue };
            let found = (4..60).flat_map(|r| (0..36).map(move |a| (r as f32 * 4.0, a as f32 * 0.1745))).find_map(|(r, a)| {
                let dir = Vec2::from_angle(a);
                let at = p.frame.at + dir * r;
                let road = REGION.road_dist(at);
                let level = (0..8).all(|k| {
                    let q = at + Vec2::from_angle(k as f32 * 0.785) * 5.5;
                    (t.height(q.x, q.y) - t.height(at.x, at.y)).abs() < 0.7 && t.height(q.x, q.y) > t.water_at(q.x, q.y) + 0.3
                });
                (!p.holds(at, 3.0) && (9.0..34.0).contains(&road) && level && REGION.free(at, 8.0) && REGION.sites_near(at).all(|s| !s.covers(at, 9.0)) && REGION.homes.iter().all(|h| h.at.distance(at) > 45.0)).then_some(at)
            });
            println!("CAMP {name} {found:?}");
        }
    }

    /// Two of each kind of walled camp, as places to stand over the gate and look in.
    #[test]
    #[ignore]
    fn camps_by_trade() {
        let mut seen = std::collections::HashMap::new();
        for s in REGION.sites.iter() {
            let Build::Life(w) = s.build else { continue };
            let name = format!("{w:?}");
            let kind = name.split([' ', '{']).next().unwrap_or_default().to_string();
            let n = seen.entry(kind.clone()).or_insert(0);
            *n += 1;
            if *n <= 3 {
                println!("LIFE {kind} {:.1} {:.1} yaw {:.2}", s.at.x, s.at.y, s.yaw);
            }
        }
        println!("LIFE {seen:?}");
    }

    use crate::cities::overlap;

    #[test]
    fn region_nothing_stands_on_anything_else() {
        let r = &*REGION;
        let all: Vec<_> = r.sites.iter().filter_map(|s| s.corners().map(|c| (s, c))).collect();
        let mut wrong = Vec::new();
        for (i, (a, ca)) in all.iter().enumerate() {
            for (b, cb) in &all[i + 1..] {
                // (A city's wall does run into its towers, and one quay into the next.)
                let joined = |a: &Site, b: &Site| matches!((&a.build, &b.build), (Build::Rampart { .. }, Build::Tall(_)) | (Build::Quay { .. }, Build::Quay { .. }) | (Build::Palisade { .. }, Build::Palisade { .. }));
                if a.at.distance(b.at) < 110.0 && !joined(a, b) && !joined(b, a) && overlap(ca, cb) {
                    wrong.push(format!("{:?} at {} and {:?} at {}", a.build, a.at, b.build, b.at));
                }
            }
        }
        assert!(wrong.is_empty(), "{} overlaps:\n{}", wrong.len(), wrong[..wrong.len().min(12)].join("\n"));
    }

    #[test]
    fn region_roads_keep_out_of_houses_and_water() {
        let r = &*REGION;
        let mut wrong = Vec::new();
        for road in &r.roads {
            for p in &road.points {
                if let Some(l) = r.lakes.iter().find(|l| l.at.distance(*p) < l.r * if l.full { 1.15 } else { 1.3 }) {
                    wrong.push(format!("{} ({:?}) runs into {} at {p}", road.name, road.way, l.name));
                }
                for s in r.sites_near(*p) {
                    if s.plan().is_some() && s.covers(*p, road.way.half() + 0.2) {
                        wrong.push(format!("{} ({:?}) runs through {:?} at {p}", road.name, road.way, s.build));
                    }
                }
                if crate::village::in_village(p.x, p.y, -4.0) || crate::street::in_street(p.x, p.y, -4.5) {
                    wrong.push(format!("{} ({:?}) runs through the middle at {p}", road.name, road.way));
                }
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong[..wrong.len().min(400)].join("\n"));
    }

    #[test]
    fn region_places_keep_apart() {
        let r = &*REGION;
        let mut wrong = Vec::new();
        for (i, a) in r.places.iter().enumerate() {
            let reach = a.half.length();
            if a.frame.at.abs().max_element() + reach > HALF - 60.0 {
                wrong.push(format!("{} runs off the map", a.name));
            }
            if a.frame.at.abs().max_element() - reach < MIDDLE - 10.0 {
                wrong.push(format!("{} is in the middle", a.name));
            }
            // A harbour's meant to be.
            for l in r.lakes.iter().filter(|l| !l.full) {
                if a.holds(l.at, l.r * 1.45) {
                    wrong.push(format!("{} is in {}", a.name, l.name));
                }
            }
            for b in &r.places[i + 1..] {
                let d = a.frame.at.distance(b.frame.at);
                if d < reach + b.half.length() + 10.0 && (a.holds(b.frame.at, b.half.max_element() + 8.0) || b.holds(a.frame.at, a.half.max_element() + 8.0)) {
                    wrong.push(format!("{} and {} run together", a.name, b.name));
                }
            }
            // Something runs to it.
            if !matches!(a.kind, PlaceKind::Spot(SpotKind::Camp | SpotKind::Claim(_))) && !r.roads.iter().any(|w| w.points.iter().any(|p| a.holds(*p, 6.0))) {
                wrong.push(format!("nothing runs to {}", a.name));
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn region_is_a_big_place() {
        let r = &*REGION;
        let houses = r.sites.iter().filter(|s| s.plan().is_some()).count();
        eprintln!("{houses} buildings, {} sites, {} roads, {} homes, {} places", r.sites.len(), r.roads.len(), r.homes.len(), r.places.len());
        assert!(houses > 900 && r.places.len() > 60);
        assert!(r.sites.len() < u16::MAX as usize);
        // The same every time.
        assert_eq!(whole().sites, r.sites);
    }

    /// Going by road at forty miles an hour, which is good going round the bends, it's five minutes and more from any of the
    /// eight cities to the next.
    #[test]
    fn it_is_a_long_way_between_cities() {
        use std::{cmp::Reverse, collections::BinaryHeap};
        let r = &*REGION;
        // Where roads come within a few metres of each other, you can turn off one onto another.
        let at: Vec<Vec2> = r.roads.iter().flat_map(|w| w.points.iter().copied()).collect();
        let mut next: Vec<Vec<(usize, f32)>> = vec![Vec::new(); at.len()];
        let mut join = |a: usize, b: usize| {
            let d = at[a].distance(at[b]);
            next[a].push((b, d));
            next[b].push((a, d));
        };
        let mut first = 0;
        for w in &r.roads {
            (first + 1..first + w.points.len()).for_each(|i| join(i - 1, i));
            first += w.points.len();
        }
        let cell = |p: Vec2| (p / 40.0).floor().as_ivec2();
        let mut near: std::collections::HashMap<IVec2, Vec<usize>> = default();
        for (i, p) in at.iter().enumerate() {
            near.entry(cell(*p)).or_default().push(i);
        }
        for (i, p) in at.iter().enumerate() {
            for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                for &j in near.get(&(cell(*p) + IVec2::new(x, y))).into_iter().flatten().filter(|j| **j > i && at[**j].distance(*p) < 30.0) {
                    join(i, j);
                }
            }
        }
        // And in a town you can get from any street to any other.
        for p in &r.places {
            let inside: Vec<usize> = (0..at.len()).filter(|i| p.holds(at[*i], 25.0)).collect();
            inside.windows(2).for_each(|w| join(w[0], w[1]));
            if let (Some(a), Some(b)) = (inside.first(), inside.last()) {
                join(*a, *b);
            }
        }
        let names = ["Pinewick", "Cinderbrook", "Saint Orrin", "Port Merrow", "Varnholt", "Fort Aldous", "Sallowmere", "Queenswell"];
        let cities: Vec<_> = names.iter().map(|n| r.places.iter().find(|p| p.name == *n).unwrap()).collect();
        for (i, from) in cities.iter().enumerate() {
            let mut best = vec![f32::MAX; at.len()];
            let mut todo = BinaryHeap::new();
            for (k, _) in at.iter().enumerate().filter(|(_, p)| from.holds(**p, 0.0)) {
                best[k] = 0.0;
                todo.push(Reverse((0u32, k)));
            }
            while let Some(Reverse((d, k))) = todo.pop() {
                if d as f32 > best[k] * 10.0 + 1.0 {
                    continue;
                }
                for &(j, step) in &next[k] {
                    if best[k] + step < best[j] {
                        best[j] = best[k] + step;
                        todo.push(Reverse(((best[j] * 10.0) as u32, j)));
                    }
                }
            }
            let mins = |to: &Place| at.iter().zip(&best).filter(|(p, _)| to.holds(**p, 0.0)).map(|(_, d)| *d).fold(f32::MAX, f32::min) / 18.0 / 60.0;
            let mut all: Vec<_> = cities.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, c)| (mins(c), c.name)).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{}: {}", from.name, all.iter().map(|(m, n)| format!("{n} {m:.1}")).collect::<Vec<_>>().join(", "));
            assert!(all[0].0 > 5.0, "{} is only {:.1} minutes from {}", from.name, all[0].0, all[0].1);
            assert!(all[6].0 < 60.0, "there's no road from {} to {}", from.name, all[6].1);
        }
    }

    /// `cargo test region_picture -- --ignored`: the plan as a picture, in /tmp/region.ppm.
    #[test]
    #[ignore]
    fn region_picture() {
        let r = &*REGION;
        const N: usize = 2048;
        let mut px = vec![[70u8, 84, 60]; N * N];
        for j in 0..N {
            for i in 0..N {
                let p = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * (HALF * 2.0 / N as f32) - HALF;
                let c = &mut px[j * N + i];
                if r.levelled(p) > 0.5 {
                    *c = [96, 104, 80];
                }
                if r.lakes_near(p).iter().any(|l| r.lakes[*l as usize].at.distance(p) < r.lakes[*l as usize].r) {
                    *c = [70, 110, 150];
                }
                for &(w, k) in r.ways_near(p) {
                    let road = &r.roads[w as usize];
                    if nearest(road.points[k as usize], road.points[k as usize + 1], p).distance(p) < road.way.half().max(1.6) {
                        *c = if road.way == Way::Tarmac { [235, 225, 200] } else { [190, 150, 100] };
                    }
                }
                for s in r.sites_near(p).filter(|s| s.covers(p, 0.0)) {
                    *c = if s.plan().is_some() { [40, 30, 25] } else { [200, 195, 185] };
                }
                if p.abs().max_element() < MIDDLE {
                    c[0] = c[0].saturating_add(25);
                    if crate::street::in_street(p.x, p.y, 0.0) || crate::village::in_village(p.x, p.y, 0.0) {
                        *c = [120, 60, 50];
                    }
                }
            }
        }
        for h in &r.homes {
            let q = (h.at + HALF) / (HALF * 2.0 / N as f32);
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                px[(q.y as usize + b) * N + q.x as usize + a] = [230, 40, 30];
            }
        }
        let mut out = format!("P6 {N} {N} 255\n").into_bytes();
        out.extend(px.iter().flatten());
        std::fs::write("/tmp/region.ppm", out).unwrap();
    }
}
