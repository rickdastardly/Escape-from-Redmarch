//! Base building: grid-snapped foundations, walls, floors, stairs and doors, plus things you put
//! down anywhere (campfire, storage, sandbags...). Walls and doors start as timber and can be
//! rebuilt in stone and steel. `carpentry.rs` makes the shapes.

use crate::{
    audio::{Sfx, SfxKind},
    Interact, Interactable, Notify, UiMode,
    items::{Inventory, Item, ItemId, LootBox},
    physics::{ColKind, Collider, Colliders, Shape},
    player::{DoorToggle, Player, PlayerCamera},
    terrain::Terrain,
    world::{WorldAssets, spawn_campfire},
};
use bevy::{
    asset::RenderAssetUsages,
    input::mouse::AccumulatedMouseScroll,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use crate::carpentry::{self, Stuff};
use crate::spring::{Spring, Swung};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};

pub const CELL: f32 = 3.0;
pub const WALL_H: f32 = 2.8;
/// The top of a flat roof, over the floor under it.
pub const ROOF_TOP: f32 = WALL_H + 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Piece {
    Foundation,
    Wall,
    Doorway,
    Window,
    Floor,
    Door,
    Campfire,
    Storage,
    Workbench,
    SleepingBag,
    // Added 22 Dec, build 20.
    Loophole,
    Stairs,
    Sandbags,
    Stakes,
    Lantern,
    RainBarrel,
    // Added 22 Dec, build 24 (power.rs).
    Cans,
    Generator,
    Floodlight,
    Radio,
    GunRack,
    // Added 24 Dec, build 30 (homestead.rs, gym.rs).
    Fence,
    Gate,
    Bed,
    WeaponCrate,
    AmmoLocker,
    MedCabinet,
    Strongroom,
    KeyBoard,
    FarmPlot,
    PunchBag,
    WeightBench,
    PullUpBar,
    Pitch,
}

/// In the order of the build menu, `ROW` to a row: the house, what goes in it, what to keep things
/// in, what's round it, and what keeps watch.
pub const PIECES: [Piece; 34] = [
    Piece::Foundation,
    Piece::Wall,
    Piece::Doorway,
    Piece::Door,
    Piece::Window,
    Piece::Loophole,
    Piece::Floor,
    Piece::Stairs,
    Piece::Pitch,
    Piece::Bed,
    Piece::SleepingBag,
    Piece::Campfire,
    Piece::Workbench,
    Piece::Lantern,
    Piece::PunchBag,
    Piece::WeightBench,
    Piece::PullUpBar,
    Piece::RainBarrel,
    Piece::Storage,
    Piece::GunRack,
    Piece::WeaponCrate,
    Piece::AmmoLocker,
    Piece::MedCabinet,
    Piece::Strongroom,
    Piece::KeyBoard,
    Piece::FarmPlot,
    Piece::Fence,
    Piece::Gate,
    Piece::Sandbags,
    Piece::Stakes,
    Piece::Cans,
    Piece::Generator,
    Piece::Floodlight,
    Piece::Radio,
];
pub const ROW: usize = 9;

/// What a wall or door is made of. Bullets go through timber, but not through the others.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum Make {
    #[default]
    Wood,
    /// Timber with iron straps bolted across it. Added 26 Dec, build 32, as was the last.
    Bound,
    Stone,
    Steel,
    /// Steel with armour plate bolted over it.
    Armour,
}

impl Make {
    pub fn name(self) -> &'static str {
        match self {
            Make::Wood => "timber",
            Make::Bound => "iron-bound timber",
            Make::Stone => "stone",
            Make::Steel => "steel",
            Make::Armour => "armour plate",
        }
    }

    /// How much of what somebody does to it with their boots and a rifle butt it feels.
    pub fn gives(self) -> f32 {
        match self {
            Make::Wood => 1.0,
            Make::Bound => 0.75,
            Make::Stone => 0.5,
            Make::Steel => 0.3,
            Make::Armour => 0.15,
        }
    }

    /// Blows of an axe to take one down yourself.
    fn blows(self) -> f32 {
        match self {
            Make::Wood => 4.0,
            Make::Bound => 6.0,
            Make::Stone => 8.0,
            Make::Steel => 10.0,
            Make::Armour => 12.0,
        }
    }
}

impl Piece {
    pub fn name(self) -> &'static str {
        match self {
            Piece::Foundation => "Foundation",
            Piece::Wall => "Wall",
            Piece::Doorway => "Doorway",
            Piece::Window => "Window wall",
            Piece::Loophole => "Firing slit",
            Piece::Floor => "Floor / roof",
            Piece::Stairs => "Stairs",
            Piece::Door => "Door",
            Piece::Campfire => "Campfire",
            Piece::Storage => "Storage box",
            Piece::Workbench => "Workbench",
            Piece::SleepingBag => "Sleeping bag",
            Piece::Sandbags => "Sandbags",
            Piece::Stakes => "Stakes",
            Piece::Lantern => "Lantern",
            Piece::RainBarrel => "Rain barrel",
            Piece::Cans => "Can alarm",
            Piece::Generator => "Generator",
            Piece::Floodlight => "Floodlights",
            Piece::Radio => "Radio set",
            Piece::GunRack => "Gun rack",
            Piece::Fence => "Fence",
            Piece::Gate => "Gate",
            Piece::Bed => "Bed",
            Piece::WeaponCrate => "Weapon crate",
            Piece::AmmoLocker => "Ammo crates",
            Piece::MedCabinet => "Medicines",
            Piece::Strongroom => "Safe",
            Piece::KeyBoard => "Key board",
            Piece::FarmPlot => "Farm plot",
            Piece::PunchBag => "Punch bag",
            Piece::WeightBench => "Weights",
            Piece::PullUpBar => "Pull-up bar",
            Piece::Pitch => "Pitched roof",
        }
    }
    /// What it's for, in the build menu.
    pub fn about(self) -> &'static str {
        match self {
            Piece::Foundation => "What a house stands on. Put them side by side.",
            Piece::Wall => "Bullets go through timber. Look at it and rebuild it: iron-bound, stone, steel, armour plate.",
            Piece::Doorway => "Leaves room for a door.",
            Piece::Window => "Look out, shoot out, climb out.",
            Piece::Loophole => "A slit at eye height: you can shoot out, and they've little to shoot at.",
            Piece::Floor => "A roof over your head, and a floor above it.",
            Piece::Stairs => "Up to the roof. Leave the space above it open.",
            Piece::Door => "Goes in a doorway. Rebuild it iron-bound, then in steel, then in armour plate.",
            Piece::Campfire => "Cook, boil water and keep warm.",
            Piece::Storage => "Keeps what you can't carry.",
            Piece::Workbench => "Craft and mend guns, armour and tools.",
            Piece::SleepingBag => "Sleep through the night, and wake up here if you're killed.",
            Piece::Sandbags => "Stops every bullet. Crouch behind it, or put it on the roof.",
            Piece::Stakes => "Keeps raiders off a wall, and hurts whoever pushes through.",
            Piece::Lantern => "Lights a room or a yard. Press the use key to put it out.",
            Piece::RainBarrel => "Collects clean water, about a bottle every three minutes.",
            Piece::Cans => "Tins on a string across a path. They rattle when a scav walks through.",
            Piece::Fence => "Goes on open ground, no foundation needed. Rebuild it in stone or steel.",
            Piece::Gate => "Fits between two lengths of fence. Wide enough to drive through.",
            Piece::Bed => "Sleep through the night. You mend half as fast again as in a sleeping bag.",
            Piece::WeaponCrate => "Ten by nine, for guns, their parts and their magazines.",
            Piece::AmmoLocker => "Eight by nine, for rounds, magazines and grenades.",
            Piece::MedCabinet => "Seven by eight, for anything medical.",
            Piece::Strongroom => "Seven by eight, for valuables, electronics, keys and money.",
            Piece::KeyBoard => "Forty-eight hooks. Every key you own, where you can see it.",
            Piece::FarmPlot => "Plant seed or potatoes and pick them a day or two later. Fertiliser hurries them.",
            Piece::PunchBag => "Train melee and endurance. Time your punches.",
            Piece::WeightBench => "Train strength: carry more, hit harder.",
            Piece::PullUpBar => "Train strength and vitality.",
            Piece::Pitch => "Shingles over a flat roof. Two back to back make a ridge.",
            Piece::Generator => "Powers what's within 26 metres. A jerrycan lasts a night. Raiders hear it.",
            Piece::Floodlight => "Lights the ground in front of it. Needs a generator running nearby.",
            Piece::GunRack => "Holds four long guns where you can see them, with whatever is fitted to them.",
            Piece::Radio => "Picks up scav chatter: when a raid is coming, where from and how many. Needs power.",
        }
    }
    pub fn cost(self) -> &'static [(ItemId, u16)] {
        use ItemId::*;
        match self {
            // Kept low enough that one tree and one rock make a foundation: building is the
            // heart of the game, not a grind before it.
            Piece::Foundation => &[(Wood, 20), (Stone, 10)],
            Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => &[(Wood, 15)],
            Piece::Floor => &[(Wood, 15)],
            Piece::Stairs => &[(Wood, 25)],
            Piece::Door => &[(Wood, 12), (MetalParts, 2)],
            Piece::Campfire => &[(Wood, 8), (Stone, 5)],
            Piece::Storage => &[(Wood, 20)],
            Piece::Workbench => &[(Wood, 30), (Stone, 10), (MetalParts, 4)],
            Piece::SleepingBag => &[(Cloth, 6), (Fiber, 10)],
            Piece::Sandbags => &[(Cloth, 3), (Stone, 12)],
            Piece::Stakes => &[(Wood, 18), (Fiber, 4)],
            Piece::Lantern => &[(Wood, 5), (MetalParts, 1)],
            Piece::RainBarrel => &[(Wood, 18), (Cloth, 3), (MetalParts, 1)],
            Piece::Cans => &[(Wood, 4), (Fiber, 6), (MetalParts, 1)],
            Piece::Generator => &[(Wood, 10), (MetalParts, 12), (CircuitBoard, 1)],
            Piece::Floodlight => &[(Wood, 10), (MetalParts, 3), (CircuitBoard, 1)],
            Piece::Radio => &[(Wood, 12), (CircuitBoard, 2), (Batteries, 4)],
            Piece::GunRack => &[(Wood, 16), (Cloth, 1), (MetalParts, 2)],
            Piece::Fence => &[(Wood, 12)],
            Piece::Gate => &[(Wood, 20), (MetalParts, 3)],
            Piece::Bed => &[(Wood, 16), (Cloth, 8)],
            Piece::WeaponCrate => &[(Wood, 24), (MetalParts, 4), (Cloth, 2)],
            Piece::AmmoLocker => &[(Wood, 12), (MetalParts, 6)],
            Piece::MedCabinet => &[(Wood, 18), (MetalParts, 2), (Cloth, 2)],
            Piece::Strongroom => &[(MetalParts, 18), (Stone, 20)],
            Piece::KeyBoard => &[(Wood, 8), (MetalParts, 2), (Cloth, 1)],
            Piece::FarmPlot => &[(Wood, 10), (Fiber, 8)],
            Piece::PunchBag => &[(Wood, 14), (Cloth, 6), (Rope, 1)],
            Piece::WeightBench => &[(Wood, 12), (MetalParts, 8), (Stone, 15)],
            Piece::PullUpBar => &[(Wood, 12), (MetalParts, 3)],
            Piece::Pitch => &[(Wood, 14)],
        }
    }
    /// What it can be made of, worst first.
    pub fn makes(self) -> &'static [Make] {
        match self {
            Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => &[Make::Wood, Make::Bound, Make::Stone, Make::Steel, Make::Armour],
            Piece::Storage | Piece::Fence => &[Make::Wood, Make::Stone, Make::Steel],
            Piece::Door | Piece::Gate => &[Make::Wood, Make::Bound, Make::Steel, Make::Armour],
            _ => &[Make::Wood],
        }
    }
    /// What this make of it is made of, in words.
    pub fn made(self, make: Make) -> &'static str {
        if self == Piece::Storage && make == Make::Stone { "iron-bound timber" } else { make.name() }
    }
    /// The next make up from `now`, and what rebuilding it costs.
    pub fn upgrade(self, now: Make) -> Option<(Make, &'static [(ItemId, u16)])> {
        use ItemId::*;
        let next = *self.makes().iter().find(|m| **m > now)?;
        Some((
            next,
            match (self, next) {
                (Piece::Door, Make::Bound) => &[(Wood, 6), (MetalParts, 2)],
                (Piece::Door, Make::Armour) => &[(MetalParts, 12)],
                (Piece::Door, _) => &[(MetalParts, 5)],
                (Piece::Gate, Make::Bound) => &[(Wood, 10), (MetalParts, 4)],
                (Piece::Gate, Make::Armour) => &[(MetalParts, 18)],
                (Piece::Gate, _) => &[(MetalParts, 9)],
                (Piece::Storage, Make::Stone) => &[(Wood, 10), (MetalParts, 6)],
                (Piece::Storage, _) => &[(MetalParts, 16)],
                (_, Make::Bound) => &[(Wood, 8), (MetalParts, 2)],
                (_, Make::Armour) => &[(MetalParts, 14)],
                (_, Make::Stone) => &[(Stone, 25)],
                _ => &[(MetalParts, 6)],
            },
        ))
    }
    /// All that has gone into one of this make.
    pub fn worth(self, make: Make) -> Vec<(ItemId, u16)> {
        let mut v = self.cost().to_vec();
        let mut at = Make::Wood;
        while let Some((next, cost)) = self.upgrade(at).filter(|u| u.0 <= make) {
            for (id, n) in cost {
                match v.iter_mut().find(|c| c.0 == *id) {
                    Some(c) => c.1 += n,
                    None => v.push((*id, *n)),
                }
            }
            at = next;
        }
        v
    }
    /// What mending it costs with `left` of its strength gone or going: up to half the material
    /// its make is known for.
    pub fn mend(self, make: Make, left: f32) -> (ItemId, u16) {
        let (id, n) = match make {
            Make::Wood | Make::Bound => self.cost()[0],
            Make::Stone if self == Piece::Storage => (ItemId::MetalParts, 6),
            Make::Stone => (ItemId::Stone, 25),
            Make::Steel => (ItemId::MetalParts, 6),
            Make::Armour => (ItemId::MetalParts, 12),
        };
        (id, ((n as f32 * 0.5 * (1.0 - left)).ceil() as u16).max(1))
    }
    pub fn hp(self, make: Make) -> f32 {
        let base = match self {
            Piece::Foundation => 1500.0,
            Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole => 600.0,
            Piece::Floor | Piece::Stairs | Piece::Pitch => 500.0,
            Piece::Door | Piece::Strongroom => 350.0,
            Piece::Fence | Piece::Gate => 500.0,
            Piece::Sandbags => 900.0,
            Piece::Stakes => 400.0,
            _ => 200.0,
        };
        base * match make {
            Make::Wood => 1.0,
            Make::Bound => 1.6,
            Make::Stone => 2.5,
            Make::Steel => 4.0,
            Make::Armour => 7.0,
        }
    }
    /// Stops bullets dead.
    fn solid(self, make: Make) -> bool {
        self == Piece::Foundation || self == Piece::Sandbags || make > Make::Bound
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Slot {
    Cell(i32, i32),
    Edge(i32, i32, u8),
    Roof(i32, i32),
    Door(i32, i32, u8),
    /// On the edge of a cell, as a wall is, but on the ground.
    Fence(i32, i32, u8),
    /// On top of the flat roof of a cell.
    Pitch(i32, i32),
    Free,
}

#[derive(Component)]
pub struct Structure {
    pub piece: Piece,
    pub make: Make,
    pub hp: f32,
    /// Bottles of water in a rain barrel; 1 in a lantern that's lit; seconds of fuel in a
    /// generator.
    pub fill: f32,
    /// Switched on: a generator, or floodlights.
    pub on: bool,
    pub slot: Slot,
    pub player_built: bool,
    /// Where and how it was placed, so it can be saved and rebuilt.
    pub plan: Plan,
}

/// How far a door stands open.
const AJAR: f32 = 1.6;

impl DoorHinge {
    pub fn new(open: bool, base_yaw: f32) -> Self {
        Self { open, swing: Spring { x: if open { AJAR } else { 0.0 }, v: 0.0 }, base_yaw }
    }
}

#[derive(Component)]
pub struct DoorHinge {
    pub open: bool,
    /// How far round it is, and how fast it's going.
    pub swing: Spring<f32>,
    pub base_yaw: f32,
}

#[derive(Component)]
pub struct DoorPanel(pub Entity);

#[derive(Component)]
pub struct Ghost;

/// The light of a lantern, and the glass that glows, on their way to it.
#[derive(Component)]
struct Lamp(Entity);

/// The glass of a floodlight, which glows when it's on.
#[derive(Component)]
struct FloodGlass;

/// The timbers, piers or girders where walls meet, by grid corner.
#[derive(Resource, Default)]
struct Corners(HashMap<(i32, i32), (Entity, Post)>);

/// A post's make, how high it stands, and whether it's only a fence's.
#[derive(Clone, Copy, PartialEq)]
struct Post {
    make: Make,
    y: f32,
    fence: bool,
}

#[derive(Resource, Default)]
pub struct BaseGrid {
    pub tops: HashMap<(i32, i32), f32>,
    pub slots: HashMap<Slot, Entity>,
}

#[derive(Resource, Default)]
pub struct BaseInfo {
    pub center: Option<Vec3>,
    pub pieces: usize,
    /// The part of it somebody would raid, and how big that is (haven.rs).
    pub raid: Option<(Vec3, usize)>,
}

#[derive(Message, Clone, Copy)]
pub struct StructureDamage {
    pub entity: Entity,
    pub amount: f32,
}

#[derive(Resource, Default)]
pub struct BuildState {
    pub active: bool,
    pub sel: usize,
    pub rot: u8,
    /// The see-through piece you're about to place, and how deep its foundation goes.
    pub ghost: Option<(Entity, Piece, u8)>,
    pub plan: Option<Plan>,
    pub reason: Option<&'static str>,
    /// Why the last click didn't place anything, shown in the build panel for a moment.
    pub fail: Option<(String, f32)>,
    /// The piece of your own you're looking at.
    pub over: Option<Over>,
    /// Goes up by one each time your hammer comes down on something (aid.rs swings it).
    pub blows: u32,
}

/// A piece of yours in front of you, for mending and rebuilding.
#[derive(Clone, Copy, Debug)]
pub struct Over {
    pub entity: Entity,
    pub piece: Piece,
    pub make: Make,
    /// Share of its strength left.
    pub left: f32,
    /// How many more pieces of yours come down if this does.
    pub brings: usize,
}

impl Over {
    /// What the upgrade key would do: mend it if it's damaged, or rebuild it in the next make.
    pub fn work(&self) -> Option<(Option<Make>, Vec<(ItemId, u16)>)> {
        if self.left < 0.995 {
            return Some((None, vec![self.piece.mend(self.make, self.left)]));
        }
        self.piece.upgrade(self.make).map(|(m, c)| (Some(m), c.to_vec()))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub piece: Piece,
    pub pos: Vec3,
    pub yaw: f32,
    pub depth: f32,
    pub slot: Slot,
}

pub const BUILT: &str = "Already built here";

/// The meshes of a piece, and what each is made of.
type Built = Vec<(Handle<Mesh>, Stuff)>;

#[derive(Resource)]
pub struct BuildAssets {
    stuff: HashMap<Stuff, Handle<StandardMaterial>>,
    glow_out: Handle<StandardMaterial>,
    ghost_ok: Handle<StandardMaterial>,
    ghost_bad: Handle<StandardMaterial>,
    ghost_short: Handle<StandardMaterial>,
    shapes: HashMap<(Piece, Make), Built>,
    /// Storage boxes that open: the box, its lid and what shows inside.
    boxes: HashMap<Make, [Built; 3]>,
    /// Foundations a quarter of a metre deeper each time: they stretch down to the ground.
    foundations: Vec<Built>,
    posts: HashMap<(Make, bool), Built>,
    /// Flights of one to `MOST_STEPS` doorsteps.
    doorsteps: Vec<Built>,
}

const MOST_STEPS: usize = 14;

const DEPTH_STEP: f32 = 0.25;

/// Which of the ready-made foundations reaches `depth` down.
fn depth_step(depth: f32) -> u8 {
    (depth / DEPTH_STEP).ceil().clamp(2.0, 18.0) as u8
}

impl BuildAssets {
    pub fn of(&self, stuff: Stuff) -> Handle<StandardMaterial> {
        self.stuff[&stuff].clone()
    }

    fn shape(&self, piece: Piece, make: Make, depth: f32) -> &Built {
        if piece == Piece::Foundation { &self.foundations[depth_step(depth) as usize - 2] } else { &self.shapes[&(piece, make)] }
    }
}

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BaseGrid>()
            .init_resource::<BaseInfo>()
            .init_resource::<BuildState>()
            .init_resource::<Corners>()
            .init_resource::<Doorsteps>()
            .add_message::<StructureDamage>()
            .add_systems(Startup, (setup_assets, spawn_cabin).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (build_input, plan_placement, pull_down, update_ghost, place, rework).chain().run_if(crate::in_play).run_if(crate::raid::offline))
            .add_message::<Better>()
            .add_message::<Hewn>()
            .add_systems(Update, bigger)
            .add_systems(Update, (rain, stakes).run_if(crate::in_play))
            .add_systems(Update, (hide_ghost_outside_play, doors, lids, apply_damage, update_base_info, hold_up, corners, doorsteps, lamps, settle))
            // (After whatever put it there, or it's seen in its place for a frame first.)
            .add_systems(PostUpdate, touch_down.before(TransformSystems::Propagate));
    }
}

/// A box whose UVs are in world units, so textures keep their scale on any size of piece.
pub fn box_mesh(size: Vec3, tex_m: f32) -> Mesh {
    let h = size * 0.5;
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    let faces: [(Vec3, Vec3, Vec3, f32, f32); 6] = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y, size.z, size.y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y, size.z, size.y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z, size.x, size.z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z, size.x, size.z),
        (Vec3::Z, Vec3::X, Vec3::Y, size.x, size.y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y, size.x, size.y),
    ];
    for (n, u, v, w, hh) in faces {
        let c = n * h;
        let hu = u * (w * 0.5);
        let hv = v * (hh * 0.5);
        let base = pos.len() as u32;
        for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((c + hu * su + hv * sv).to_array());
            nrm.push(n.to_array());
            uv.push([(su * 0.5 + 0.5) * w / tex_m, (1.0 - (sv * 0.5 + 0.5)) * hh / tex_m]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    let _ = m.generate_tangents();
    m
}

/// The scanned machines that stand on some pieces.
fn scanned(piece: Piece) -> Vec<(Stuff, Mesh)> {
    use crate::models::{GENERATOR, RADIO_SET, whole};
    let lift = |m: Mesh, y: f32| m.translated_by(Vec3::Y * y);
    match piece {
        Piece::Generator => vec![(Stuff::Genset, lift(whole(&GENERATOR, |_| true), carpentry::PALLET))],
        Piece::Radio => {
            let set = |n: &str| n == "vintage_radio_transceiver" || n == "vintage_radio_transceiver_dial";
            vec![(Stuff::Radio, lift(whole(&RADIO_SET, set), carpentry::RADIO_TOP)), (Stuff::RadioBits, lift(whole(&RADIO_SET, |n| !set(n)), carpentry::RADIO_TOP))]
        }
        _ => crate::homestead::scanned(piece),
    }
}

fn setup_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    use crate::textures::{PLANKS, SHUTTER_PAINTED, STONE_WALL, material};
    let ghost = |c: Color, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    let mut store = |parts: Vec<(Stuff, Mesh)>| -> Built { parts.into_iter().map(|(s, m)| (meshes.add(m), s)).collect() };
    let mut shapes = HashMap::new();
    for piece in PIECES {
        for make in piece.makes() {
            let mut parts = carpentry::shape(piece, *make, 1.0);
            parts.extend(scanned(piece));
            shapes.insert((piece, *make), store(parts));
        }
    }
    let boxes = Piece::Storage.makes().iter().map(|m| (*m, carpentry::storage_box(*m).map(|p| store(p)))).collect();
    let foundations = (2..=18).map(|i| store(carpentry::shape(Piece::Foundation, Make::Wood, i as f32 * DEPTH_STEP))).collect();
    let posts = [Make::Wood, Make::Bound, Make::Stone, Make::Steel, Make::Armour].into_iter().flat_map(|m| [((m, false), carpentry::post(m)), ((m, true), carpentry::fence_post(m))]).map(|(k, p)| (k, store(p))).collect();
    let doorsteps = (1..=MOST_STEPS).map(|n| store(carpentry::doorsteps(n))).collect();
    let mut steel = material(&SHUTTER_PAINTED, &mut images, 0.62);
    // The photo is a blue-grey shutter; this is older and duller.
    steel.base_color = Color::LinearRgba(LinearRgba::rgb(0.5, 0.47, 0.42));
    steel.metallic = 0.35;
    let stuff = [
        // New-sawn boards rather than old ones: warmer and lighter than the photo.
        (Stuff::Planks, StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(1.95, 1.72, 1.42)), ..material(&PLANKS, &mut images, 1.0) }),
        (Stuff::Stone, material(&STONE_WALL, &mut images, 0.72)),
        (Stuff::Steel, steel),
        (Stuff::Iron, StandardMaterial { base_color: Color::srgb(0.16, 0.155, 0.15), metallic: 0.6, perceptual_roughness: 0.62, ..default() }),
        // As bright as white is: the vertices say what colour it is.
        (Stuff::Cloth, StandardMaterial { uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.7)), reflectance: 0.25, ..material(&crate::textures::CANVAS, &mut images, 1.0 / crate::textures::CANVAS_AVERAGE) }),
        (Stuff::Sack, material(&crate::textures::HESSIAN, &mut images, 1.15)),
        (Stuff::Water, StandardMaterial { base_color: Color::srgb(0.03, 0.045, 0.045), perceptual_roughness: 0.12, reflectance: 0.5, ..default() }),
        (Stuff::Genset, crate::models::material(&crate::models::GENERATOR.tex, &mut images, Color::WHITE)),
        (Stuff::Radio, crate::models::material(&crate::models::RADIO_SET.tex, &mut images, Color::WHITE)),
        (Stuff::RadioBits, crate::models::material(&crate::models::RADIO_BITS.tex, &mut images, Color::WHITE)),
        (Stuff::Flood, StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(3.4, 3.2, 2.8)), unlit: true, ..default() }),
        (Stuff::Stash, crate::models::material(&crate::models::STASH_CRATE.tex, &mut images, Color::WHITE)),
        (Stuff::Ammo, crate::models::material(&crate::models::MILITARY_CRATE.tex, &mut images, Color::WHITE)),
        (Stuff::Cupboard, crate::models::material(&crate::models::CUPBOARD.tex, &mut images, Color::WHITE)),
        (Stuff::MedBox, crate::models::material(&crate::models::MED_BOX.tex, &mut images, Color::WHITE)),
        (Stuff::Safe, crate::models::material(&crate::models::SAFE.tex, &mut images, Color::WHITE)),
        (Stuff::Paint, StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, reflectance: 0.45, ..default() }),
        (Stuff::Leather, StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.42, reflectance: 0.45, ..default() }),
        (Stuff::Leaf, StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.7, reflectance: 0.2, diffuse_transmission: 0.3, cull_mode: None, double_sided: true, ..default() }),
        (Stuff::Soil, StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(0.42, 0.3, 0.2)), ..material(&crate::textures::FOREST_GROUND, &mut images, 1.0) }),
        // Unlit, so it's the same picture of a lit lamp by day and by night.
        (Stuff::Glow, StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(2.6, 1.75, 0.85)), unlit: true, ..default() }),
    ];
    commands.insert_resource(BuildAssets {
        stuff: stuff.into_iter().map(|(s, m)| (s, mats.add(m))).collect(),
        glow_out: mats.add(StandardMaterial { base_color: Color::srgb(0.34, 0.33, 0.3), perceptual_roughness: 0.25, ..default() }),
        ghost_ok: ghost(Color::srgba(0.45, 0.85, 0.5, 0.35), &mut mats),
        ghost_bad: ghost(Color::srgba(0.95, 0.3, 0.25, 0.35), &mut mats),
        ghost_short: ghost(Color::srgba(0.95, 0.68, 0.2, 0.33), &mut mats),
        shapes,
        boxes,
        foundations,
        posts,
        doorsteps,
    });
}

pub fn edge_pose(i: i32, j: i32, d: u8) -> (Vec3, f32) {
    if d == 0 {
        (Vec3::new(i as f32 * CELL + CELL * 0.5, 0.0, j as f32 * CELL), 0.0)
    } else {
        (Vec3::new(i as f32 * CELL, 0.0, j as f32 * CELL + CELL * 0.5), FRAC_PI_2)
    }
}

/// Where the foot of a fence along an edge goes, and how much the ground rises along it.
pub fn fence_foot(terrain: &Terrain, i: i32, j: i32, d: u8) -> (f32, f32) {
    let [a, b] = edge_ends(i, j, d).map(|(x, z)| terrain.height(x as f32 * CELL, z as f32 * CELL));
    // As high as it can go without showing daylight under the lower end.
    ((a + b) * 0.5, (a - b).abs())
}

fn edge_cells(i: i32, j: i32, d: u8) -> [(i32, i32); 2] {
    if d == 0 { [(i, j - 1), (i, j)] } else { [(i - 1, j), (i, j)] }
}

/// The two grid corners an edge runs between.
fn edge_ends(i: i32, j: i32, d: u8) -> [(i32, i32); 2] {
    if d == 0 { [(i, j), (i + 1, j)] } else { [(i, j), (i, j + 1)] }
}

/// Turns a wall's outside away from the only foundation beside it. `built` says where they are.
fn outward(built: impl Fn((i32, i32)) -> bool, i: i32, j: i32, d: u8) -> f32 {
    let [near, far] = edge_cells(i, j, d);
    if built(far) && !built(near) { PI } else { 0.0 }
}

/// Spawn a finished piece. Used by the player, by world generation, and by the showcase.
#[allow(clippy::too_many_arguments)]
pub fn spawn_piece(
    commands: &mut Commands,
    a: &BuildAssets,
    world: &WorldAssets,
    colliders: &mut Colliders,
    grid: &mut BaseGrid,
    plan: Plan,
    player_built: bool,
    loot: Option<LootBox>,
) -> Entity {
    spawn_made(commands, a, world, colliders, grid, plan, Make::Wood, player_built, loot)
}

/// The same, in stone or steel if you like.
#[allow(clippy::too_many_arguments)]
pub fn spawn_made(
    commands: &mut Commands,
    a: &BuildAssets,
    world: &WorldAssets,
    colliders: &mut Colliders,
    grid: &mut BaseGrid,
    plan: Plan,
    make: Make,
    player_built: bool,
    loot: Option<LootBox>,
) -> Entity {
    let Plan { piece, pos, yaw, depth, slot } = plan;
    let rot = Quat::from_rotation_y(yaw);
    let fill = if piece == Piece::Lantern { 1.0 } else { 0.0 };
    let structure = Structure { piece, make, hp: piece.hp(make), fill, on: piece == Piece::Floodlight, slot, player_built, plan };
    let e = if piece == Piece::Campfire {
        let e = spawn_campfire(commands, world, pos, true);
        commands.entity(e).insert(structure);
        e
    } else if matches!(piece, Piece::Door | Piece::Gate) {
        let gate = piece == Piece::Gate;
        // The hinge sits at the left edge of the doorway opening.
        let hinge = pos + rot * Vec3::new(if gate { crate::homestead::GATE_HINGE } else { -0.6 }, 0.0, 0.0);
        let e = commands
            .spawn((Name::new(piece.name()), Transform::from_translation(hinge).with_rotation(rot), Visibility::default(), structure, DoorHinge::new(false, yaw)))
            .id();
        commands.entity(e).with_children(|p| {
            let (middle, foot, radius) = if gate { (crate::homestead::GATE.x * 0.5, Vec3::new(-crate::homestead::GATE.x * 0.5, -1.05, 0.0), 1.25) } else { (0.59, Vec3::ZERO, 0.55) };
            let label = if gate { "Open / close gate" } else { "Open / close door" };
            p.spawn((Transform::from_xyz(middle, if gate { 1.05 } else { 1.08 }, 0.0), Visibility::default(), DoorPanel(e), Interactable { kind: Interact::Door, label: label.into(), radius })).with_children(|p| {
                for (mesh, stuff) in a.shape(piece, make, depth) {
                    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone()), Transform::from_translation(foot)));
                }
            });
        });
        e
    } else {
        let light = (piece == Piece::Lantern).then(|| {
            commands
                .spawn((
                    Lamplight { lit: true, walls: false },
                    PointLight { color: Color::srgb(1.0, 0.72, 0.42), intensity: 0.0, range: 12.0, radius: 0.05, shadow_maps_enabled: false, ..default() },
                    Transform::from_translation(pos + rot * carpentry::LAMP),
                ))
                .id()
        });
        let mut ec = commands.spawn((Name::new(piece.name()), Transform::from_translation(pos).with_rotation(rot), Visibility::default(), structure));
        let opens = a.boxes.get(&make).filter(|_| piece == Piece::Storage);
        ec.with_children(|p| {
            if let Some([_, lid, full]) = opens {
                p.spawn((Lid::default(), Transform::from_translation(carpentry::LID), Visibility::default())).with_children(|l| {
                    for (mesh, stuff) in lid {
                        l.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone())));
                    }
                });
                p.spawn((Full, Transform::default(), Visibility::Hidden)).with_children(|f| {
                    for (mesh, stuff) in full {
                        f.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone())));
                    }
                });
            }
            for (mesh, stuff) in opens.map_or_else(|| a.shape(piece, make, depth), |o| &o[0]) {
                let mut part = p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone())));
                if let (Some(light), Stuff::Glow) = (light, stuff) {
                    part.insert((Lamp(light), NotShadowCaster));
                }
                if crate::gym::moves(piece, *stuff) {
                    part.insert(crate::gym::Moves);
                }
                if *stuff == Stuff::Flood {
                    part.insert((FloodGlass, NotShadowCaster));
                }
            }
        });
        match piece {
            _ if crate::homestead::storage(piece).is_some() => {
                if let Some(b) = loot.or_else(|| crate::homestead::stored(piece, make, None)) {
                    let label = format!("Open {}", b.name.to_lowercase());
                    ec.insert((b, Interactable { kind: Interact::Loot, label, radius: 0.8 }));
                }
            }
            Piece::FarmPlot => {
                ec.insert(Interactable { kind: Interact::Farm, label: String::new(), radius: 1.1 });
            }
            Piece::PunchBag | Piece::WeightBench | Piece::PullUpBar => {
                ec.insert(Interactable { kind: Interact::Train, label: crate::gym::label(piece).into(), radius: 0.9 });
            }
            Piece::Workbench => {
                ec.insert(Interactable { kind: Interact::Workbench, label: "Use workbench".into(), radius: 0.8 });
            }
            Piece::SleepingBag | Piece::Bed => {
                ec.insert(Interactable { kind: Interact::SleepingBag, label: "Set respawn point".into(), radius: 0.7 });
            }
            Piece::Lantern => {
                ec.insert(Interactable { kind: Interact::Lantern, label: "Light / put out lantern".into(), radius: 0.9 });
            }
            Piece::RainBarrel => {
                ec.insert(Interactable { kind: Interact::RainBarrel, label: barrel_label(0.0), radius: 0.7 });
            }
            // (What these say is up to power.rs.)
            Piece::Generator => {
                ec.insert(Interactable { kind: Interact::Generator, label: String::new(), radius: 0.7 });
            }
            Piece::Floodlight => {
                ec.insert(Interactable { kind: Interact::Floodlight, label: String::new(), radius: 0.9 });
            }
            Piece::Radio => {
                ec.insert(Interactable { kind: Interact::Radio, label: String::new(), radius: 0.6 });
            }
            _ => {}
        }
        let e = ec.id();
        if piece == Piece::Floodlight {
            crate::power::beam(commands, e, pos, rot);
        }
        e
    };
    let kind = if piece.solid(make) { ColKind::Rampart } else { ColKind::Structure };
    let floor = match (piece, make) {
        (Piece::Sandbags, _) => crate::ground::Ground::Dirt,
        (Piece::Foundation, _) | (_, Make::Wood | Make::Bound) | (Piece::Storage, Make::Stone) => crate::ground::Ground::Wood,
        (_, Make::Stone) => crate::ground::Ground::Concrete,
        (_, Make::Steel | Make::Armour) => crate::ground::Ground::Metal,
    };
    colliders.paint(e, floor);
    for (c, half) in carpentry::boxes(piece, depth) {
        colliders.add(Collider { entity: e, pos: pos + rot * c, shape: Shape::Box { half, yaw }, kind, solid: true });
    }
    if slot != Slot::Free {
        grid.slots.insert(slot, e);
    }
    if let Slot::Cell(i, j) = slot {
        grid.tops.insert((i, j), pos.y);
    }
    e
}

/// An abandoned cabin near spawn: shows off the building system and holds a workbench.
#[allow(clippy::too_many_arguments)]
fn spawn_cabin(mut commands: Commands, a: Res<BuildAssets>, world: Res<WorldAssets>, terrain: Res<Terrain>, mut colliders: ResMut<Colliders>, mut grid: ResMut<BaseGrid>, mut rng: ResMut<crate::WorldRng>) {
    let (ci, cj) = (8, 19);
    let mut top: f32 = f32::MIN;
    let mut low: f32 = f32::MAX;
    for i in ci..ci + 2 {
        for j in cj..cj + 2 {
            for (x, z) in [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL)] {
                let h = terrain.height(i as f32 * CELL + x, j as f32 * CELL + z);
                top = top.max(h);
                low = low.min(h);
            }
        }
    }
    top += 0.3;
    for i in ci..ci + 2 {
        for j in cj..cj + 2 {
            let pos = Vec3::new(i as f32 * CELL + CELL * 0.5, top, j as f32 * CELL + CELL * 0.5);
            spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Foundation, pos, yaw: 0.0, depth: top - low + 0.6, slot: Slot::Cell(i, j) }, false, None);
            spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Floor, pos: pos + Vec3::Y * WALL_H, yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) }, false, None);
        }
    }
    let edges = [(ci, cj, 0, Piece::Doorway), (ci + 1, cj, 0, Piece::Window), (ci, cj + 2, 0, Piece::Wall), (ci + 1, cj + 2, 0, Piece::Window), (ci, cj, 1, Piece::Wall), (ci, cj + 1, 1, Piece::Window), (ci + 2, cj, 1, Piece::Wall), (ci + 2, cj + 1, 1, Piece::Wall)];
    for (i, j, d, piece) in edges {
        let (p, yaw) = edge_pose(i, j, d);
        let yaw = yaw + outward(|c| grid.tops.contains_key(&c), i, j, d);
        spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Edge(i, j, d) }, false, None);
    }
    let (dp, dyaw) = edge_pose(ci, cj, 0);
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Door, pos: dp.with_y(top), yaw: dyaw, depth: 0.0, slot: Slot::Door(ci, cj, 0) }, false, None);
    let inside = Vec3::new((ci + 1) as f32 * CELL, top, (cj + 1) as f32 * CELL);
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Workbench, pos: inside + Vec3::new(0.9, 0.0, 1.9), yaw: 0.0, depth: 0.0, slot: Slot::Free }, false, None);
    let spot = |name: &str| std::env::var(name).ok().and_then(|v| v.split_once(',').and_then(|(x, z)| Some((x.parse().ok()?, z.parse().ok()?))));
    if let Some(at) = spot("HOLDOUT_YARD") {
        spawn_yard(&mut commands, &a, &world, &mut colliders, &mut grid, &terrain, at);
    }
    if let Some(at) = spot("HOLDOUT_MAKES") {
        spawn_makes(&mut commands, &a, &world, &mut colliders, &mut grid, &terrain, at);
    }
    if let Some(at) = spot("HOLDOUT_ROW") {
        spawn_row(&mut commands, &a, &world, &mut colliders, &mut grid, &terrain, at);
    }
    let loot = LootBox::filled("Storage box", 6, 5, crate::items::roll_loot(crate::items::LootTable::Civilian, &mut rng.0));
    spawn_piece(&mut commands, &a, &world, &mut colliders, &mut grid, Plan { piece: Piece::Storage, pos: inside + Vec3::new(-1.6, 0.0, 1.8), yaw: 0.0, depth: 0.0, slot: Slot::Free }, false, Some(loot));
}

fn build_input(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, scroll: Res<AccumulatedMouseScroll>, mut st: ResMut<BuildState>) {
    if binds.just_pressed(&keys, crate::settings::Action::BuildMode) {
        // The build panel explains the controls, so no notification here.
        st.active = !st.active;
        st.fail = None;
    }
    if let Some((_, t)) = st.fail.as_mut() {
        *t -= time.delta_secs();
        if *t <= 0.0 {
            st.fail = None;
        }
    }
    if !st.active {
        return;
    }
    let n = PIECES.len() as i32;
    let mut d = 0;
    if scroll.delta.y > 0.0 || keys.just_pressed(KeyCode::BracketRight) { d = 1; }
    if scroll.delta.y < 0.0 || keys.just_pressed(KeyCode::BracketLeft) { d = -1; }
    st.sel = ((st.sel as i32 + d).rem_euclid(n)) as usize;
    if binds.just_pressed(&keys, crate::settings::Action::BuildRotate) {
        st.rot = (st.rot + 1) % 4;
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_placement(
    mut st: ResMut<BuildState>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    grid: Res<BaseGrid>,
    structures: Query<&Structure>,
    placed: Query<(Entity, &Structure)>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    player: Query<(&Transform, &Player)>,
) {
    st.plan = None;
    st.reason = None;
    st.over = None;
    if !st.active {
        return;
    }
    let (Ok(ct), Ok((ptr, pl))) = (cam.single(), player.single()) else { return };
    st.over = looked_at(ct.translation(), ct.forward().as_vec3(), &colliders, &placed).and_then(|entity| {
        let s = structures.get(entity).ok()?;
        Some(Over { entity, piece: s.piece, make: s.make, left: (s.hp / s.piece.hp(s.make)).clamp(0.0, 1.0), brings: comes_down(entity, s.slot, &placed).len() - 1 })
    });
    let piece = PIECES[st.sel];
    let (o, d) = (ct.translation(), ct.forward().as_vec3());
    let reach = 7.0;
    let wall = colliders.raycast(o, d, reach);
    let ground = terrain.raycast(o, d, reach);
    let hit = match (wall.as_ref(), ground) {
        (Some(w), Some((g, _))) => Some(if w.dist < g { o + d * w.dist } else { o + d * g }),
        (Some(w), None) => Some(o + d * w.dist),
        (None, Some((g, _))) => Some(o + d * g),
        (None, None) => None,
    };
    let Some(p) = hit else {
        st.reason = Some("Look at the ground");
        return;
    };
    let yaw_q = (pl.yaw / FRAC_PI_2).round() * FRAC_PI_2 + st.rot as f32 * FRAC_PI_2;
    let plan = match piece {
        Piece::Foundation => {
            let (i, j) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            let (x0, z0) = (i as f32 * CELL, j as f32 * CELL);
            let hs: Vec<f32> = [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL), (CELL * 0.5, CELL * 0.5)].iter().map(|(x, z)| terrain.height(x0 + x, z0 + z)).collect();
            let hi = hs.iter().cloned().fold(f32::MIN, f32::max);
            let lo = hs.iter().cloned().fold(f32::MAX, f32::min);
            let mut top = hi + 0.25;
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if let Some(&t) = grid.tops.get(&(i + di, j + dj)) {
                    if (t - top).abs() < 1.6 && t >= hi + 0.05 {
                        top = t;
                    }
                }
            }
            let center = Vec3::new(x0 + CELL * 0.5, top, z0 + CELL * 0.5);
            let blocked = colliders.near(center.xz(), CELL).iter().any(|c| matches!(c.kind, ColKind::Tree | ColKind::Rock | ColKind::Ore | ColKind::Prop) && (c.pos.x - center.x).abs() < CELL * 0.5 + 0.3 && (c.pos.z - center.z).abs() < CELL * 0.5 + 0.3);
            let inside = (ptr.translation.x - center.x).abs() < CELL * 0.5 + 0.3 && (ptr.translation.z - center.z).abs() < CELL * 0.5 + 0.3 && ptr.translation.y < top - 0.4;
            if grid.slots.contains_key(&Slot::Cell(i, j)) {
                st.reason = Some(BUILT);
            } else if blocked {
                st.reason = Some("Something is in the way");
            } else if top - lo > 3.4 {
                st.reason = Some("Too steep");
            } else if inside {
                st.reason = Some("You're standing there");
            }
            Plan { piece, pos: center, yaw: 0.0, depth: top - lo + 0.6, slot: Slot::Cell(i, j) }
        }
        Piece::Wall | Piece::Doorway | Piece::Window | Piece::Loophole | Piece::Door => {
            let (fx, fz) = (p.x / CELL, p.z / CELL);
            let (i, j) = (fx.floor() as i32, fz.floor() as i32);
            let (u, v) = (fx - i as f32, fz - j as f32);
            let options = [(v, (i, j, 0u8)), (1.0 - v, (i, j + 1, 0)), (u, (i, j, 1)), (1.0 - u, (i + 1, j, 1))];
            let (_, (ei, ej, ed)) = options.iter().cloned().fold((f32::MAX, (0, 0, 0)), |b, o| if o.0 < b.0 { o } else { b });
            let (pos, yaw) = edge_pose(ei, ej, ed);
            // The boarded side faces out; turning the piece swaps it.
            let yaw = yaw + outward(|c| grid.tops.contains_key(&c), ei, ej, ed) + (st.rot % 2) as f32 * PI;
            let base = edge_cells(ei, ej, ed).iter().filter_map(|c| grid.tops.get(c)).cloned().fold(None, |m: Option<f32>, t| Some(m.map_or(t, |m| m.max(t))));
            if piece == Piece::Door {
                let frame = grid.slots.get(&Slot::Edge(ei, ej, ed)).and_then(|e| structures.get(*e).ok()).map(|s| s.piece);
                if frame != Some(Piece::Doorway) {
                    st.reason = Some("Doors go in a doorway");
                } else if grid.slots.contains_key(&Slot::Door(ei, ej, ed)) {
                    st.reason = Some("Already has a door");
                }
                Plan { piece, pos: pos.with_y(base.unwrap_or(p.y)), yaw, depth: 0.0, slot: Slot::Door(ei, ej, ed) }
            } else {
                if base.is_none() {
                    st.reason = Some("Walls need a foundation");
                } else if grid.slots.contains_key(&Slot::Edge(ei, ej, ed)) {
                    st.reason = Some(BUILT);
                }
                Plan { piece, pos: pos.with_y(base.unwrap_or(p.y)), yaw, depth: 0.0, slot: Slot::Edge(ei, ej, ed) }
            }
        }
        Piece::Fence | Piece::Gate => {
            let (fx, fz) = (p.x / CELL, p.z / CELL);
            let (i, j) = (fx.floor() as i32, fz.floor() as i32);
            let (u, v) = (fx - i as f32, fz - j as f32);
            let options = [(v, (i, j, 0u8)), (1.0 - v, (i, j + 1, 0)), (u, (i, j, 1)), (1.0 - u, (i + 1, j, 1))];
            let (_, (ei, ej, ed)) = options.iter().cloned().fold((f32::MAX, (0, 0, 0)), |b, o| if o.0 < b.0 { o } else { b });
            let (pos, yaw) = edge_pose(ei, ej, ed);
            let (y, slope) = fence_foot(&terrain, ei, ej, ed);
            if grid.slots.contains_key(&Slot::Fence(ei, ej, ed)) {
                st.reason = Some(BUILT);
            } else if grid.slots.contains_key(&Slot::Edge(ei, ej, ed)) {
                st.reason = Some("There's a wall here");
            } else if slope > 1.9 {
                st.reason = Some("Too steep");
            } else if colliders.near(pos.xz(), CELL).iter().any(|c| {
                let d = Quat::from_rotation_y(-yaw) * (c.pos - pos);
                matches!(c.kind, ColKind::Tree | ColKind::Rock | ColKind::Ore) && d.z.abs() < 0.35 && d.x.abs() < CELL * 0.5
            }) {
                st.reason = Some("Something is in the way");
            }
            // It faces away from you, or towards you if you turn it.
            let away = Quat::from_rotation_y(yaw) * Vec3::Z;
            let yaw = yaw + if away.dot(d) < 0.0 { PI } else { 0.0 } + (st.rot % 2) as f32 * PI;
            Plan { piece, pos: pos.with_y(y), yaw, depth: 0.0, slot: Slot::Fence(ei, ej, ed) }
        }
        Piece::Floor | Piece::Stairs => {
            let (i, j) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            let top = grid.tops.get(&(i, j)).cloned();
            let stairs = piece == Piece::Stairs;
            // Stairs come up through where the floor above would be, so they share its place.
            if top.is_none() {
                st.reason = Some(if stairs { "Stairs need a foundation" } else { "Floors sit above a foundation" });
            } else if let Some(e) = grid.slots.get(&Slot::Roof(i, j)) {
                st.reason = Some(match structures.get(*e).map(|s| s.piece) {
                    Ok(Piece::Stairs) => "The stairs come up here",
                    Ok(Piece::Floor) if stairs => "There's a floor above here",
                    _ => BUILT,
                });
            }
            let y = top.unwrap_or(p.y) + if stairs { 0.0 } else { WALL_H };
            Plan { piece, pos: Vec3::new(i as f32 * CELL + CELL * 0.5, y, j as f32 * CELL + CELL * 0.5), yaw: if stairs { yaw_q } else { 0.0 }, depth: 0.2, slot: Slot::Roof(i, j) }
        }
        Piece::Pitch => {
            let (i, j) = ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
            let pos = Vec3::new((i as f32 + 0.5) * CELL, grid.tops.get(&(i, j)).map_or(p.y, |t| t + ROOF_TOP), (j as f32 + 0.5) * CELL);
            let me = ptr.translation - pos;
            if grid.slots.get(&Slot::Roof(i, j)).and_then(|e| structures.get(*e).ok()).map(|s| s.piece) != Some(Piece::Floor) {
                st.reason = Some("Goes on top of a flat roof");
            } else if grid.slots.contains_key(&Slot::Pitch(i, j)) {
                st.reason = Some(BUILT);
            } else if me.y > -0.5 && me.xz().abs().max_element() < CELL * 0.5 + 0.35 {
                st.reason = Some("You're standing there");
            }
            // It comes down towards you.
            Plan { piece, pos, yaw: yaw_q, depth: 0.0, slot: Slot::Pitch(i, j) }
        }
        _ => {
            let y = colliders.floor_under(p + Vec3::Y * 0.3, 0.2, 0.5).unwrap_or(terrain.height(p.x, p.z)).max(terrain.height(p.x, p.z));
            let pos = Vec3::new(p.x, y, p.z);
            let crowded = colliders.near(pos.xz(), 1.5).iter().any(|c| match c.shape {
                Shape::Cyl { r, .. } => c.pos.xz().distance(pos.xz()) < r + 0.6,
                Shape::Box { .. } => !matches!(c.kind, ColKind::Structure | ColKind::Rampart) && c.pos.xz().distance(pos.xz()) < 1.0,
            });
            if crowded {
                st.reason = Some("Not enough room");
            } else if terrain.normal(p.x, p.z).y < 0.8 && y <= terrain.height(p.x, p.z) + 0.01 {
                st.reason = Some("Too steep");
            }
            // Cover and stakes go square across the way you're facing, turning a quarter at a time
            // from there; the rest line up with the walls.
            let yaw = if matches!(piece, Piece::Sandbags | Piece::Stakes | Piece::Cans | Piece::Floodlight) { (pl.yaw / (PI / 12.0)).round() * PI / 12.0 + st.rot as f32 * FRAC_PI_2 } else { yaw_q + PI };
            Plan { piece, pos, yaw, depth: 0.0, slot: Slot::Free }
        }
    };
    st.plan = Some(plan);
}

/// The piece of your own you're looking at, within reach. Some of them (a sleeping bag, tins on a
/// string) are too low or thin to have anything solid to hit, so those go by where they lie.
fn looked_at(o: Vec3, d: Vec3, colliders: &Colliders, all: &Query<(Entity, &Structure)>) -> Option<Entity> {
    let hit = colliders.raycast(o, d, REACH);
    let far = hit.as_ref().map_or(REACH, |h| h.dist + 0.7);
    let small = all
        .iter()
        .filter(|(_, s)| s.player_built && s.slot == Slot::Free && s.plan.pos.distance(o) < REACH + 1.0)
        .filter_map(|(e, s)| crate::physics::ray_sphere(o, d, s.plan.pos + Vec3::Y * 0.25, 0.42).filter(|t| *t < far).map(|t| (t, e)))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let solid = hit.and_then(|h| h.entity).filter(|e| all.get(*e).is_ok_and(|(_, s)| s.player_built));
    // Something standing on the floor before the floor itself.
    match solid.and_then(|e| all.get(e).ok()) {
        Some((e, s)) if !matches!(s.slot, Slot::Cell(..) | Slot::Roof(..)) => Some(e),
        _ => small.map(|s| s.1).or(solid),
    }
}

/// How far off you can work on something you've built.
const REACH: f32 = 5.0;

/// What comes down with it: itself first, then your walls if it's the foundation they stand on, the
/// doors in them, the roof over it and so on.
fn comes_down(e: Entity, slot: Slot, all: &Query<(Entity, &Structure)>) -> Vec<Entity> {
    let mut gone = vec![(e, slot)];
    if slot == Slot::Free {
        return vec![e];
    }
    let stands: Vec<(Entity, Slot, bool)> = all.iter().filter(|(_, s)| s.slot != Slot::Free).map(|(e, s)| (e, s.slot, s.player_built)).collect();
    loop {
        let there = |slot: Slot| stands.iter().any(|(e, s, _)| *s == slot && !gone.iter().any(|g| g.0 == *e));
        let next: Vec<(Entity, Slot)> = stands
            .iter()
            .filter(|(e, s, yours)| *yours && !gone.iter().any(|g| g.0 == *e) && !held(*s, |c| there(Slot::Cell(c.0, c.1)), there))
            .map(|(e, s, _)| (*e, *s))
            .collect();
        if next.is_empty() {
            return gone.into_iter().map(|g| g.0).collect();
        }
        gone.extend(next);
    }
}

/// Is what this stands on still there?
fn held(slot: Slot, floor: impl Fn((i32, i32)) -> bool, there: impl Fn(Slot) -> bool) -> bool {
    match slot {
        Slot::Edge(i, j, d) => edge_cells(i, j, d).into_iter().any(floor),
        Slot::Roof(i, j) => floor((i, j)),
        Slot::Door(i, j, d) => there(Slot::Edge(i, j, d)),
        Slot::Pitch(i, j) => there(Slot::Roof(i, j)),
        Slot::Cell(..) | Slot::Fence(..) | Slot::Free => true,
    }
}

/// An axe or a pick has just landed on something built.
#[derive(Message, Clone, Copy)]
pub struct Hewn(pub Entity);

/// Take down something of yours, whenever you built it: with the key while the build menu's open,
/// or with an axe. All that went into it comes back to you, and so does whatever was in it.
#[allow(clippy::too_many_arguments)]
fn pull_down(
    (binds, keys): (Res<crate::settings::Binds>, Res<ButtonInput<KeyCode>>),
    mut commands: Commands,
    mut st: ResMut<BuildState>,
    mut hewn: MessageReader<Hewn>,
    mut inv: ResMut<Inventory>,
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    mut all: ParamSet<(Query<(Entity, &Structure)>, Query<(&mut Structure, Option<&mut LootBox>)>)>,
    you: Query<&Transform, With<Player>>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let mut down = None;
    if st.active && binds.just_pressed(&keys, crate::settings::Action::Demolish) {
        match st.over {
            Some(o) => down = Some(o.entity),
            None => st.fail = Some(("Look at something you've built".into(), 2.5)),
        }
    }
    for Hewn(e) in hewn.read() {
        let mut q = all.p1();
        let Ok((mut s, _)) = q.get_mut(*e) else { continue };
        if !s.player_built {
            continue;
        }
        let blow = s.piece.hp(s.make) / s.make.blows();
        s.hp -= blow;
        let left = (s.hp / blow).ceil();
        if left < 1.0 {
            down = Some(*e);
        } else {
            notify.write(Notify(format!("{}: {left:.0} more {} to take it down", s.piece.name(), if left > 1.0 { "blows" } else { "blow" })));
        }
    }
    let Some(e) = down else { return };
    let q = all.p0();
    let Ok(slot) = q.get(e).map(|(_, s)| s.slot) else { return };
    let gone = comes_down(e, slot, &q);
    let mut back: Vec<(ItemId, u32)> = Vec::new();
    let mut name = "";
    let mut q = all.p1();
    for (k, e) in gone.iter().enumerate() {
        let Ok((s, loot)) = q.get_mut(*e) else { continue };
        for (id, n) in s.piece.worth(s.make) {
            match back.iter_mut().find(|b| b.0 == id) {
                Some(b) => b.1 += n as u32,
                None => back.push((id, n as u32)),
            }
        }
        if k == 0 {
            name = s.piece.name();
            sfx.write(Sfx { kind: SfxKind::Build, at: Some(s.plan.pos) });
        }
        spill(&mut commands, &s, loot);
        destroy(&mut commands, &mut colliders, &mut grid, *e, &s);
    }
    let words = back.iter().map(|(id, n)| format!("{n} {}", id.def().name.to_lowercase())).collect::<Vec<_>>().join(", ");
    let mut over = Vec::new();
    for (id, mut n) in back {
        while n > 0 {
            let some = n.min(id.def().stack.max(1) as u32);
            over.extend(inv.add(Item::new(id, some as u16)));
            n -= some;
        }
    }
    inv.dirty = true;
    let full = !over.is_empty();
    if let Ok(t) = you.single() {
        crate::drops::drop_at(&mut commands, t.translation, over);
    }
    st.over = None;
    let more = if gone.len() > 1 { format!(" and {} more", gone.len() - 1) } else { String::new() };
    notify.write(Notify(format!("{name}{more} taken down: {words} back{}", if full { ". What you can't carry is at your feet" } else { "" })));
}

/// What was in it lies where it stood.
fn spill(commands: &mut Commands, s: &Structure, loot: Option<Mut<LootBox>>) {
    if let Some(mut l) = loot {
        crate::drops::drop_at(commands, s.plan.pos, l.grid.items.drain(..).map(|p| p.item).collect());
    }
}

fn update_ghost(mut commands: Commands, mut st: ResMut<BuildState>, a: Res<BuildAssets>, inv: Res<Inventory>, mut q: Query<(&mut Transform, &mut Visibility), With<Ghost>>, children: Query<&Children>, mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>) {
    let want = st.plan.map(|p| (p.piece, if p.piece == Piece::Foundation { depth_step(p.depth) } else { 0 }));
    if st.ghost.map(|g| (g.1, g.2)) != want {
        if let Some((e, ..)) = st.ghost.take() {
            commands.entity(e).despawn();
        }
        if let (Some(plan), Some((piece, step))) = (st.plan, want) {
            let e = commands.spawn((Ghost, Transform::from_translation(plan.pos).with_rotation(Quat::from_rotation_y(plan.yaw)), Visibility::default())).id();
            let lift = match piece {
                Piece::Door => Vec3::Y * 1.08,
                Piece::Gate => Vec3::X * crate::homestead::GATE_HINGE,
                _ => Vec3::ZERO,
            };
            commands.entity(e).with_children(|p| {
                for (mesh, _) in a.shape(piece, Make::Wood, plan.depth) {
                    p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.ghost_ok.clone()), Transform::from_translation(lift), NotShadowCaster, NotShadowReceiver));
                }
            });
            st.ghost = Some((e, piece, step));
        }
        return;
    }
    let (Some((e, ..)), Some(plan)) = (st.ghost, st.plan) else { return };
    let mat = if st.reason.is_some() {
        &a.ghost_bad
    } else if !inv.has_all(plan.piece.cost()) {
        &a.ghost_short
    } else {
        &a.ghost_ok
    };
    if let Ok((mut t, mut vis)) = q.get_mut(e) {
        // Over a piece that's there already it would only flicker through it.
        *vis = if st.reason == Some(BUILT) { Visibility::Hidden } else { Visibility::Inherited };
        t.translation = plan.pos;
        t.rotation = Quat::from_rotation_y(plan.yaw);
    }
    if let Ok(ch) = children.get(e) {
        for c in ch.iter() {
            if let Ok(mut m) = mats.get_mut(c) {
                if m.0 != *mat {
                    m.0 = mat.clone();
                }
            }
        }
    }
}

fn hide_ghost_outside_play(mode: Res<UiMode>, mut st: ResMut<BuildState>, mut commands: Commands) {
    if (*mode != UiMode::Play || !st.active) && st.ghost.is_some() {
        if let Some((e, ..)) = st.ghost.take() {
            commands.entity(e).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut st: ResMut<BuildState>,
    a: Res<BuildAssets>,
    world: Res<WorldAssets>,
    mut inv: ResMut<Inventory>,
    mut colliders: ResMut<Colliders>,
    mut grid: ResMut<BaseGrid>,
    mut notify: MessageWriter<Notify>,
    (mut sfx, mut built): (MessageWriter<Sfx>, MessageWriter<crate::story::Built>),
    (player, mut rng): (Query<&crate::player::Player>, ResMut<crate::WorldRng>),
) {
    if !st.active {
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(plan) = st.plan else {
        st.fail = Some(("Look at the ground within reach".into(), 2.5));
        return;
    };
    if let Some(r) = st.reason {
        st.fail = Some((r.into(), 2.5));
        return;
    }
    let cost = plan.piece.cost();
    if let Some(short) = missing(&inv, cost) {
        st.fail = Some((format!("Not enough materials: need {short}"), 3.0));
        sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
        return;
    }
    st.fail = None;
    // A practised builder sometimes gets one out of the offcuts.
    if rand::Rng::random::<f32>(&mut rng.0) < player.single().map_or(0.0, |p| p.knack.free_piece) {
        notify.write(Notify(format!("{}: made from offcuts, nothing used", plan.piece.name())));
    } else {
        for (id, n) in cost {
            inv.take(*id, *n as u32);
        }
    }
    let at = plan.pos;
    built.write(crate::story::Built(plan.piece));
    let e = spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, Make::Wood, true, None);
    commands.entity(e).insert(JustPut::new(0.13));
    sfx.write(Sfx { kind: SfxKind::Build, at: Some(at) });
    st.blows += 1;
}

/// Only just put up: it drops the last hand's breadth into its place and knocks down on to it.
#[derive(Component)]
pub struct JustPut {
    t: f32,
    /// Seconds it falls for.
    secs: f32,
    /// Where it belongs, once that's known.
    at: Option<f32>,
}

impl JustPut {
    pub fn new(secs: f32) -> Self {
        Self { t: 0.0, secs, at: None }
    }

    /// How far above its place it is, and whether it's done.
    fn above(&self) -> (f32, bool) {
        let (u, high) = (self.t / self.secs, 0.055 + 0.6 * self.secs);
        if u < 1.0 {
            return (high * (1.0 - u * u), false);
        }
        // One small bounce.
        let v = (u - 1.0) / 0.7;
        (if v < 1.0 { high * 0.10 * 4.0 * v * (1.0 - v) } else { 0.0 }, v >= 1.0)
    }
}

fn touch_down(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut JustPut, &mut Transform)>) {
    for (e, mut j, mut t) in &mut q {
        let at = *j.at.get_or_insert(t.translation.y);
        let (up, done) = j.above();
        t.translation.y = at + up;
        j.t += time.delta_secs();
        if done {
            commands.entity(e).remove::<JustPut>();
        }
    }
}

/// Mend or rebuild the piece you're looking at.
#[allow(clippy::too_many_arguments)]
fn rework(
    binds: Res<crate::settings::Binds>,
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut st: ResMut<BuildState>,
    (a, world): (Res<BuildAssets>, Res<WorldAssets>),
    mut inv: ResMut<Inventory>,
    mut colliders: ResMut<Colliders>,
    mut grid: ResMut<BaseGrid>,
    mut structures: Query<(&mut Structure, Option<&DoorHinge>, Option<&mut LootBox>)>,
    player: Query<&crate::player::Player>,
    (mut notify, mut sfx, mut deeds): (MessageWriter<Notify>, MessageWriter<Sfx>, MessageWriter<crate::deeds::Deed>),
) {
    if !st.active || !binds.just_pressed(&keys, crate::settings::Action::Upgrade) {
        return;
    }
    let Some(over) = st.over else {
        st.fail = Some(("Look at something you've built".into(), 2.5));
        return;
    };
    let free = player.single().is_ok_and(|p| p.knack.top.free_mending);
    let Some((next, cost)) = over.work().map(|(n, c)| if n.is_none() && free { (n, Vec::new()) } else { (n, c) }) else {
        st.fail = Some((format!("This {} is as good as it gets", over.piece.name().to_lowercase()), 2.5));
        return;
    };
    if let Some(short) = missing(&inv, &cost) {
        st.fail = Some((format!("Not enough materials: need {short}"), 3.0));
        sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
        return;
    }
    let Ok((mut s, hinge, loot)) = structures.get_mut(over.entity) else { return };
    for (id, n) in &cost {
        inv.take(*id, *n as u32);
    }
    st.fail = None;
    let (piece, plan, make) = (s.piece, s.plan, s.make);
    if let Some(next) = next {
        destroy(&mut commands, &mut colliders, &mut grid, over.entity, &s);
        // What was in it goes in the new one.
        let loot = loot.and_then(|mut l| crate::homestead::stored(piece, next, Some(std::mem::replace(&mut l.grid, crate::items::Grid::new(1, 1)))));
        let e = spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, next, true, loot);
        // A door that stood open still does.
        if hinge.is_some_and(|h| h.open) {
            colliders.set_solid(e, false);
            commands.entity(e).insert(DoorHinge::new(true, plan.yaw));
        }
        notify.write(Notify(format!("{} rebuilt in {}", piece.name(), piece.made(next))));
    } else {
        s.hp = piece.hp(make);
        notify.write(Notify(format!("{} mended", piece.name())));
        deeds.write(crate::deeds::Deed::Mended);
    }
    sfx.write(Sfx { kind: SfxKind::Build, at: Some(plan.pos) });
    st.blows += 1;
}

/// Asked for from the box itself, while it's open (inventory_ui.rs): the next make up.
#[derive(Message, Clone, Copy)]
pub struct Better(pub Entity);

#[allow(clippy::too_many_arguments)]
fn bigger(
    mut asked: MessageReader<Better>,
    mut commands: Commands,
    (a, world): (Res<BuildAssets>, Res<WorldAssets>),
    (mut inv, mut looting): (ResMut<Inventory>, ResMut<crate::Looting>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    mut boxes: Query<(&Structure, &mut LootBox)>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let Some(Better(e)) = asked.read().last().copied() else { return };
    let Ok((s, mut l)) = boxes.get_mut(e) else { return };
    let Some((next, cost)) = s.piece.upgrade(s.make).filter(|_| s.player_built) else { return };
    if let Some(short) = missing(&inv, cost) {
        notify.write(Notify(format!("You need {short}")));
        sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
        return;
    }
    for (id, n) in cost {
        inv.take(*id, *n as u32);
    }
    let (piece, plan) = (s.piece, s.plan);
    let loot = crate::homestead::stored(piece, next, Some(std::mem::replace(&mut l.grid, crate::items::Grid::new(1, 1))));
    destroy(&mut commands, &mut colliders, &mut grid, e, s);
    let new = spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, next, true, loot);
    if looting.0 == Some(e) {
        looting.0 = Some(new);
    }
    inv.dirty = true;
    notify.write(Notify(format!("{} rebuilt in {}", piece.name(), piece.made(next))));
    sfx.write(Sfx { kind: SfxKind::Build, at: Some(plan.pos) });
}

/// What you're short of, in words, or `None` if you have it all.
pub fn missing(inv: &Inventory, cost: &[(ItemId, u16)]) -> Option<String> {
    let v: Vec<String> = cost.iter().filter(|(id, n)| inv.count(*id) < *n as u32).map(|(id, n)| format!("{} more {}", *n as u32 - inv.count(*id), id.def().name.to_lowercase())).collect();
    (!v.is_empty()).then(|| v.join(" and "))
}

/// Things fall when what they stand on goes: walls with their foundations, doors with their frames.
fn hold_up(grid: Res<BaseGrid>, q: Query<(Entity, &Structure)>, mut breaks: MessageWriter<StructureDamage>) {
    if !grid.is_changed() {
        return;
    }
    for (e, s) in &q {
        if !held(s.slot, |c| grid.tops.contains_key(&c), |slot| grid.slots.contains_key(&slot)) {
            breaks.write(StructureDamage { entity: e, amount: f32::MAX });
        }
    }
}

/// Keep a post at every corner a wall runs to, in the best make of the walls that meet there.
fn corners(mut commands: Commands, a: Res<BuildAssets>, grid: Res<BaseGrid>, q: Query<&Structure>, added: Query<(), Added<Structure>>, mut posts: ResMut<Corners>) {
    if !grid.is_changed() && added.is_empty() {
        return;
    }
    let mut want: HashMap<(i32, i32), Post> = HashMap::new();
    for s in &q {
        let (i, j, d, fence) = match s.slot {
            Slot::Edge(i, j, d) => (i, j, d, false),
            Slot::Fence(i, j, d) => (i, j, d, true),
            _ => continue,
        };
        if !grid.slots.contains_key(&s.slot) {
            continue;
        }
        for c in edge_ends(i, j, d) {
            let new = Post { make: s.make, y: s.plan.pos.y, fence };
            let w = want.entry(c).or_insert(new);
            // A fence that runs up to a house ends at the house's own corner.
            *w = match (w.fence, fence) {
                (true, false) => new,
                (false, true) => *w,
                _ => Post { make: w.make.max(s.make), y: w.y.max(new.y), fence },
            };
        }
    }
    posts.0.retain(|c, (e, post)| {
        let stays = want.get(c) == Some(post);
        if !stays {
            commands.entity(*e).despawn();
        }
        stays
    });
    for (c, post) in want {
        posts.0.entry(c).or_insert_with(|| {
            let at = Vec3::new(c.0 as f32 * CELL, post.y, c.1 as f32 * CELL);
            let e = commands
                .spawn((Name::new("Corner post"), Transform::from_translation(at), Visibility::default()))
                .with_children(|p| {
                    for (mesh, stuff) in &a.posts[&(post.make, post.fence)] {
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone())));
                    }
                })
                .id();
            (e, post)
        });
    }
}

/// The steps outside each doorway, how many there are, and which way they go.
#[derive(Resource, Default)]
struct Doorsteps(HashMap<Slot, (Entity, usize, bool)>);

/// How many steps lead down from a sill at `sill` (facing `out`) to the ground.
fn steps_down(sill: Vec3, out: Vec3, ground: impl Fn(Vec3) -> f32) -> usize {
    let (rise, run) = carpentry::DOORSTEP;
    (0..MOST_STEPS).take_while(|k| {
        let at = sill + out * (0.1 + (*k as f32 + 0.5) * run);
        sill.y - (*k as f32 + 1.0) * rise > ground(at) + 0.06
    }).count()
}

/// A doorway that stands above the ground outside gets steps down to it.
#[allow(clippy::too_many_arguments)]
fn doorsteps(mut commands: Commands, a: Res<BuildAssets>, terrain: Res<Terrain>, grid: Res<BaseGrid>, mut colliders: ResMut<Colliders>, q: Query<&Structure>, added: Query<(), Added<Structure>>, mut flights: ResMut<Doorsteps>) {
    if !grid.is_changed() && added.is_empty() {
        return;
    }
    let mut want: HashMap<Slot, (usize, bool, Vec3)> = HashMap::new();
    for s in q.iter().filter(|s| s.piece == Piece::Doorway && grid.slots.contains_key(&s.slot)) {
        let Slot::Edge(i, j, d) = s.slot else { continue };
        let [near, far] = edge_cells(i, j, d).map(|c| grid.tops.contains_key(&c));
        // Between two rooms there's nothing to step down to.
        if near == far {
            continue;
        }
        let out = Quat::from_rotation_y(edge_pose(i, j, d).1) * if near { Vec3::Z } else { Vec3::NEG_Z };
        let n = steps_down(s.plan.pos, out, |p| terrain.height(p.x, p.z));
        if n > 0 {
            want.insert(s.slot, (n, near, s.plan.pos));
        }
    }
    flights.0.retain(|slot, (e, n, near)| {
        let stays = want.get(slot).is_some_and(|w| (w.0, w.1) == (*n, *near));
        if !stays {
            colliders.remove_entity(*e);
            commands.entity(*e).despawn();
        }
        stays
    });
    for (slot, (n, near, at)) in want {
        let Slot::Edge(i, j, d) = slot else { continue };
        flights.0.entry(slot).or_insert_with(|| {
            let yaw = edge_pose(i, j, d).1 + if near { 0.0 } else { PI };
            let rot = Quat::from_rotation_y(yaw);
            let e = commands
                .spawn((Name::new("Doorsteps"), Transform::from_translation(at).with_rotation(rot), Visibility::default()))
                .with_children(|p| {
                    for (mesh, stuff) in &a.doorsteps[n - 1] {
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(a.stuff[stuff].clone())));
                    }
                })
                .id();
            let (rise, run) = carpentry::DOORSTEP;
            for k in 0..n {
                let c = Vec3::new(0.0, -(k as f32 + 1.0) * rise - 0.2, 0.1 + (k as f32 + 0.5) * run);
                colliders.add(Collider { entity: e, pos: at + rot * c, shape: Shape::Box { half: Vec3::new(carpentry::DOORSTEP_HALF, 0.2, run * 0.5), yaw }, kind: ColKind::Rampart, solid: true });
            }
            (e, n, near)
        });
    }
}

/// How many bottles a rain barrel holds, and how long one takes to collect.
pub const BARREL: f32 = 6.0;
const BOTTLE_SECS: f32 = 180.0;

fn barrel_label(fill: f32) -> String {
    match fill as u32 {
        0 => "Rain barrel: empty for now".into(),
        1 => "Take water (1 bottle)".into(),
        n => format!("Take water ({n} bottles)"),
    }
}

fn rain(time: Res<Time>, clock: Res<crate::sky::DayClock>, mut q: Query<(&mut Structure, &mut Interactable)>) {
    for (mut s, mut it) in &mut q {
        if s.piece == Piece::RainBarrel {
            let was = s.fill;
            if was < BARREL {
                s.fill = (was + time.delta_secs() * clock.speed.max(1.0) / BOTTLE_SECS).min(BARREL);
            }
            // (Drinking changes it too, so the words are checked rather than the change.)
            let label = barrel_label(s.fill);
            if it.label != label {
                it.label = label;
            }
        }
    }
}

/// Pushing through stakes costs blood.
fn stakes(time: Res<Time>, q: Query<(&Structure, &Transform), Without<crate::ai::Scav>>, mut scavs: Query<(&Transform, &mut crate::ai::Scav)>) {
    for (s, t) in q.iter().filter(|(s, _)| s.piece == Piece::Stakes) {
        for (st, mut scav) in &mut scavs {
            let d = t.rotation.inverse() * (st.translation - t.translation);
            if !scav.dead && s.player_built && d.x.abs() < 1.3 && d.z.abs() < 0.85 && d.y.abs() < 1.0 {
                // Never the thing that kills them: they back off or break through first.
                scav.hp = (scav.hp - 14.0 * time.delta_secs()).max(8.0_f32.min(scav.hp));
            }
        }
    }
}

/// Low things built on open ground lie with the slope instead of sticking out of it. (Only how they
/// look: what they stop stays upright.)
fn settle(terrain: Res<Terrain>, new: Query<(&Structure, &Transform, &Children), Added<Structure>>, mut parts: Query<&mut Transform, (With<Mesh3d>, Without<Structure>)>) {
    for (s, t, parts_of) in &new {
        let at = t.translation;
        if !matches!(s.piece, Piece::Sandbags | Piece::Generator | Piece::SleepingBag | Piece::Stakes | Piece::Bed | Piece::WeaponCrate | Piece::AmmoLocker | Piece::WeightBench) || (at.y - terrain.height(at.x, at.z)).abs() > 0.08 {
            continue;
        }
        let up = t.rotation.inverse() * terrain.normal(at.x, at.z);
        let lean = Quat::from_rotation_arc(Vec3::Y, up);
        let lean = Quat::IDENTITY.slerp(lean, (0.28 / lean.angle_between(Quat::IDENTITY).max(1e-3)).min(1.0));
        for e in parts_of {
            if let Ok(mut part) = parts.get_mut(*e) {
                part.rotation = lean;
            }
        }
    }
}

/// How bright a flame behind glass is at a moment: it wavers a little, and now and then it dips.
fn wick(t: f32, seed: f32) -> f32 {
    let waver = 0.022 * (t * 7.1 + seed).sin() + 0.016 * (t * 12.7 + seed * 2.3).sin();
    let dip = ((t * 0.83 + seed).sin() * (t * 1.37 + seed * 1.7).sin()).max(0.0).powi(6);
    1.0 + waver - 0.10 * dip
}

/// Lanterns light up or go dark, and look equally bright by day and by night, as fires do.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn lamps(
    a: Res<BuildAssets>,
    eye: Res<crate::sky::ExposureState>,
    mut glass: Query<(&Lamp, &ChildOf, &mut MeshMaterial3d<StandardMaterial>), Without<FloodGlass>>,
    mut floods: Query<(&ChildOf, &mut MeshMaterial3d<StandardMaterial>), With<FloodGlass>>,
    power: Res<crate::power::Power>,
    structures: Query<(&Structure, &Transform), Without<Lamplight>>,
    mut lights: Query<(Entity, &mut PointLight, &mut Lamplight, &Transform)>,
    (player, time): (Query<&Transform, With<Player>>, Res<Time>),
    mut gone: RemovedComponents<Lamp>,
    mut commands: Commands,
) {
    for (lamp, parent, mut mat) in &mut glass {
        let lit = structures.get(parent.parent()).is_ok_and(|(s, t)| crate::power::lit(s, t.translation, &power));
        if let Ok((_, _, mut l, _)) = lights.get_mut(lamp.0) {
            l.lit = lit;
        }
        let want = if lit { &a.stuff[&Stuff::Glow] } else { &a.glow_out };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
    for (parent, mut mat) in &mut floods {
        let lit = structures.get(parent.parent()).is_ok_and(|(s, t)| crate::power::lit(s, t.translation, &power));
        let want = if lit { &a.stuff[&Stuff::Flood] } else { &a.glow_out };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
    let bright = LANTERN_LUMENS * 2f32.powf(eye.ev100 - 4.6).clamp(0.35, 26.0);
    let at = player.single().map(|t| t.translation).unwrap_or_default();
    let (now, k) = (time.elapsed_secs(), 1.0 - (-time.delta_secs() * 9.0).exp());
    for (_, mut light, lamp, t) in &mut lights {
        // A flame takes a moment to catch and to go out, and it's never quite still.
        let want = if lamp.lit { bright * wick(now, t.translation.x * 7.3 + t.translation.z * 3.1) } else { 0.0 };
        let was = light.intensity;
        light.intensity = if (want - was).abs() < 1.0 { want } else { was + (want - was) * k };
        // Shadows keep the light in its room, and only matter from close by.
        let shadows = lamp.walls && t.translation.distance(at) < 30.0;
        if light.shadow_maps_enabled != shadows {
            light.shadow_maps_enabled = shadows;
        }
    }
    // A placed lantern's light is its own entity: take it away with the lantern.
    if gone.read().count() > 0 {
        for (e, _, l, _) in &lights {
            if !l.walls && !glass.iter().any(|g| g.0.0 == e) {
                commands.entity(e).despawn();
            }
        }
    }
}

/// The light a lantern gives, wherever it stands. `walls`: it's in a closed room for good, so
/// it's worth having the walls stop it.
#[derive(Component)]
pub struct Lamplight {
    pub lit: bool,
    pub walls: bool,
}

/// About a third of a campfire.
const LANTERN_LUMENS: f32 = 3_400.0;

pub fn destroy(commands: &mut Commands, colliders: &mut Colliders, grid: &mut BaseGrid, e: Entity, s: &Structure) {
    colliders.remove_entity(e);
    grid.slots.remove(&s.slot);
    if let Slot::Cell(i, j) = s.slot {
        grid.tops.remove(&(i, j));
    }
    commands.entity(e).despawn();
}

fn doors(
    time: Res<Time>,
    mut msgs: MessageReader<DoorToggle>,
    panels: Query<&DoorPanel>,
    mut hinges: Query<(Entity, &mut DoorHinge, &mut Transform, &Structure)>,
    mut colliders: ResMut<Colliders>,
    mut sfx: MessageWriter<Sfx>,
) {
    for m in msgs.read() {
        let root = panels.get(m.0).map(|p| p.0).unwrap_or(m.0);
        if let Ok((e, mut h, t, _)) = hinges.get_mut(root) {
            h.open = !h.open;
            if h.open {
                sfx.write(Sfx { kind: SfxKind::Latch, at: Some(t.translation + Vec3::Y) });
            }
            colliders.set_solid(e, !h.open);
        }
    }
    for (_, mut h, mut t, s) in &mut hinges {
        // A gate's heavier than a door, and steel's heavier than wood.
        let hz = if s.piece == Piece::Gate { 0.62 } else { 0.95 } * if s.make == Make::Steel { 0.85 } else { 1.0 };
        let mut swing = h.swing;
        let did = swing.swing(if h.open { AJAR } else { 0.0 }, hz, time.delta_secs());
        if did == Swung::Still {
            continue;
        }
        h.swing = swing;
        t.rotation = Quat::from_rotation_y(h.base_yaw + swing.x);
        if did == Swung::Shut {
            sfx.write(Sfx { kind: SfxKind::Shut, at: Some(t.translation + Vec3::Y) });
        }
    }
}

/// The lid of a storage box, and what you see in it.
#[derive(Component, Default)]
struct Lid(Spring<f32>);

#[derive(Component)]
struct Full;

/// Boxes stand open for as long as you're in them.
fn lids(
    time: Res<Time>,
    looting: Res<crate::Looting>,
    boxes: Query<&LootBox>,
    mut lids: Query<(&mut Lid, &mut Transform, &GlobalTransform, &ChildOf)>,
    mut full: Query<(&mut Visibility, &ChildOf), With<Full>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let mut any = false;
    for (mut l, mut t, at, up) in &mut lids {
        let open = looting.0 == Some(up.parent());
        let mut swing = l.0;
        // (It's lifted, and it's dropped.)
        let did = swing.swing(if open { 1.75 } else { 0.0 }, if open { 0.85 } else { 1.0 }, time.delta_secs());
        if did == Swung::Still {
            continue;
        }
        any = true;
        l.0 = swing;
        t.rotation = Quat::from_rotation_x(-swing.x);
        if did == Swung::Shut {
            sfx.write(Sfx { kind: SfxKind::Shut, at: Some(at.translation()) });
        }
    }
    if any {
        for (mut v, up) in &mut full {
            let some = looting.0 == Some(up.parent()) || lids.iter().any(|l| l.3.parent() == up.parent() && l.0.0.x > 0.0);
            v.set_if_neq(if some && boxes.get(up.parent()).is_ok_and(|b| !b.grid.items.is_empty()) { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

fn apply_damage(mut commands: Commands, mut msgs: MessageReader<StructureDamage>, mut q: Query<(&mut Structure, Option<&mut LootBox>)>, mut colliders: ResMut<Colliders>, mut grid: ResMut<BaseGrid>, mut notify: MessageWriter<Notify>) {
    for m in msgs.read() {
        if let Ok((mut s, loot)) = q.get_mut(m.entity) {
            let was = s.hp;
            s.hp -= m.amount * s.make.gives();
            if s.hp <= 0.0 {
                // (Two of them at it at once: it only comes down the once.)
                if was <= 0.0 {
                    continue;
                }
                spill(&mut commands, &s, loot.filter(|_| s.player_built));
                if s.player_built {
                    notify.write(Notify(format!("Your {} was destroyed", s.piece.name().to_lowercase())));
                }
                destroy(&mut commands, &mut colliders, &mut grid, m.entity, &s);
            }
        }
    }
}

fn update_base_info(mut info: ResMut<BaseInfo>, q: Query<(&Structure, &GlobalTransform)>) {
    let all: Vec<Vec3> = q.iter().filter(|(s, _)| s.player_built).map(|(_, t)| t.translation()).collect();
    let n = all.len();
    info.pieces = n;
    info.center = (n > 0).then(|| all.iter().sum::<Vec3>() / n as f32);
    info.raid = crate::haven::worth_raiding(&all);
}

/// Lay out a small walled base on a `w` x `h` block of cells starting at (i0, j0).
/// Used by the showcase; handy as a prefab for future points of interest.
#[allow(clippy::too_many_arguments)]
pub fn spawn_prefab_base(commands: &mut Commands, a: &BuildAssets, world: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid, terrain: &Terrain, i0: i32, j0: i32, w: i32, h: i32, player_built: bool) -> Vec3 {
    let mut top = f32::MIN;
    let mut low = f32::MAX;
    for i in i0..=i0 + w {
        for j in j0..=j0 + h {
            let y = terrain.height(i as f32 * CELL, j as f32 * CELL);
            top = top.max(y);
            low = low.min(y);
        }
    }
    top += 0.3;
    for i in i0..i0 + w {
        for j in j0..j0 + h {
            let pos = Vec3::new(i as f32 * CELL + CELL * 0.5, top, j as f32 * CELL + CELL * 0.5);
            spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Foundation, pos, yaw: 0.0, depth: top - low + 0.6, slot: Slot::Cell(i, j) }, player_built, None);
            if i < i0 + w - 1 {
                spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Floor, pos: pos + Vec3::Y * WALL_H, yaw: 0.0, depth: 0.2, slot: Slot::Roof(i, j) }, player_built, None);
            }
        }
    }
    let mut edges = Vec::new();
    for i in i0..i0 + w {
        edges.push((i, j0, 0u8));
        edges.push((i, j0 + h, 0u8));
    }
    for j in j0..j0 + h {
        edges.push((i0, j, 1u8));
        edges.push((i0 + w, j, 1u8));
    }
    for (k, (i, j, d)) in edges.iter().enumerate() {
        let piece = if k == 2 { Piece::Doorway } else if k % 6 == 1 { Piece::Window } else if k % 6 == 4 { Piece::Loophole } else { Piece::Wall };
        let (p, yaw) = edge_pose(*i, *j, *d);
        let yaw = yaw + outward(|c| grid.tops.contains_key(&c), *i, *j, *d);
        spawn_piece(commands, a, world, colliders, grid, Plan { piece, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Edge(*i, *j, *d) }, player_built, None);
        if piece == Piece::Doorway {
            spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Door, pos: p.with_y(top), yaw, depth: 0.0, slot: Slot::Door(*i, *j, *d) }, player_built, None);
        }
    }
    let c = Vec3::new((i0 as f32 + w as f32 * 0.5) * CELL, top, (j0 as f32 + h as f32 * 0.5) * CELL);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Workbench, pos: c + Vec3::new(-1.5, 0.0, -1.6), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::Storage, pos: c + Vec3::new(1.4, 0.0, -1.7), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    spawn_piece(commands, a, world, colliders, grid, Plan { piece: Piece::SleepingBag, pos: c + Vec3::new(1.5, 0.0, 1.0), yaw: 0.0, depth: 0.0, slot: Slot::Free }, player_built, None);
    c
}

/// `HOLDOUT_YARD=x,z`: one of everything you can build, with its corner at that spot, to look at
/// while working on the pieces.
fn spawn_yard(commands: &mut Commands, a: &BuildAssets, world: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid, terrain: &Terrain, at: (f32, f32)) {
    for (plan, make) in yard(terrain, at) {
        spawn_made(commands, a, world, colliders, grid, plan, make, true, None);
    }
    // A rack on the west wall, with a few guns on it.
    use crate::items::{Item, ItemId::*};
    let guns = [(Slr, vec![RailCover, PrismSight]), (Ak74m, vec![Suppressor545]), (Mr133, vec![]), (Rifle, vec![RailHandguard, RedDot])];
    let guns = guns.map(|(id, mods)| Item { mods, ..Item::loaded(id, 0) }).to_vec();
    let floor = yard(terrain, at)[0].0.pos;
    let plan = Plan { piece: Piece::GunRack, pos: floor + Vec3::new(-1.22, 0.0, 0.35), yaw: FRAC_PI_2, depth: 0.0, slot: Slot::Free };
    spawn_made(commands, a, world, colliders, grid, plan, Make::Wood, true, Some(LootBox::open("Gun rack", crate::rack::GRID.0, crate::rack::GRID.1, guns)));
    // What keeps watch, with the engine running.
    let ground = |x: f32, z: f32| Vec3::new(at.0 + x, terrain.height(at.0 + x, at.1 + z), at.1 + z);
    for (piece, x, z, yaw) in [(Piece::Generator, -1.6, 4.4, 1.4), (Piece::Floodlight, 2.4, 9.8, PI + 0.25), (Piece::Radio, -1.3, 2.4, -FRAC_PI_2), (Piece::Cans, 1.4, 11.5, 0.1)] {
        let plan = Plan { piece, pos: ground(x, z), yaw, depth: 0.0, slot: Slot::Free };
        let e = spawn_made(commands, a, world, colliders, grid, plan, Make::Wood, true, None);
        commands.entity(e).entry::<Structure>().and_modify(|mut s| {
            if s.piece == Piece::Generator {
                (s.fill, s.on) = (crate::power::TANK, true);
            }
        });
    }
}

/// `HOLDOUT_ROW=x,z`: everything for a home (homestead.rs, gym.rs) in a line to the south from there.
fn spawn_row(commands: &mut Commands, a: &BuildAssets, world: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid, terrain: &Terrain, at: (f32, f32)) {
    use Piece::*;
    for (i, piece) in [Fence, Gate, Fence, Bed, WeaponCrate, AmmoLocker, MedCabinet, Strongroom, KeyBoard, PunchBag, WeightBench, PullUpBar, FarmPlot].into_iter().enumerate() {
        let (x, z) = (at.0, at.1 + i as f32 * 4.0);
        let up = if piece == KeyBoard { 1.3 } else { 0.0 };
        spawn_made(commands, a, world, colliders, grid, Plan { piece, pos: Vec3::new(x, terrain.height(x, z) + up, z), yaw: FRAC_PI_2, depth: 0.0, slot: Slot::Free }, Make::Wood, true, None);
    }
}

/// `HOLDOUT_MAKES=x,z`: walls, doors and gates in every make, in rows facing south.
fn spawn_makes(commands: &mut Commands, a: &BuildAssets, world: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid, terrain: &Terrain, at: (f32, f32)) {
    for (row, piece) in [Piece::Wall, Piece::Loophole, Piece::Door, Piece::Gate].into_iter().enumerate() {
        for (k, make) in piece.makes().iter().enumerate() {
            let (x, z) = (at.0 + k as f32 * 3.2, at.1 - row as f32 * 4.5);
            spawn_made(commands, a, world, colliders, grid, Plan { piece, pos: Vec3::new(x, terrain.height(x, z) + 0.05, z), yaw: 0.0, depth: 0.0, slot: Slot::Free }, *make, true, None);
        }
    }
}

/// A room with a side in each make, stairs up its outside, and one of everything else round it, in
/// the order you'd build it. (The trailer puts it up piece by piece.)
pub fn yard(terrain: &Terrain, at: (f32, f32)) -> Vec<(Plan, Make)> {
    let (i0, j0) = ((at.0 / CELL).floor() as i32, (at.1 / CELL).floor() as i32);
    let corners = || (0..=3).flat_map(|i| (0..=2).map(move |j| terrain.height((i0 + i) as f32 * CELL, (j0 + j) as f32 * CELL)));
    let (top, low) = (corners().fold(f32::MIN, f32::max) + 0.3, corners().fold(f32::MAX, f32::min));
    let mut list = Vec::new();
    let mut put = |piece: Piece, pos: Vec3, yaw: f32, slot: Slot, make: Make| list.push((Plan { piece, pos, yaw, depth: top - low + 0.6, slot }, make));
    let mid = |i: i32, j: i32, y: f32| Vec3::new((i0 + i) as f32 * CELL + CELL * 0.5, y, (j0 + j) as f32 * CELL + CELL * 0.5);
    use Make::*;
    use Piece::*;
    for j in 0..2 {
        for i in 0..3 {
            put(Foundation, mid(i, j, top), 0.0, Slot::Cell(i0 + i, j0 + j), Wood);
        }
    }
    let walls = [
        (0, 0, 0, Wall, Stone), (1, 0, 0, Window, Stone), (2, 0, 0, Loophole, Stone),
        (3, 0, 1, Loophole, Steel), (2, 1, 0, Wall, Steel), (2, 1, 1, Doorway, Steel),
        (0, 0, 1, Wall, Wood), (0, 1, 1, Window, Wood), (0, 2, 0, Doorway, Wood), (1, 2, 0, Loophole, Wood),
    ];
    for (i, j, d, piece, make) in walls {
        let (p, yaw) = edge_pose(i0 + i, j0 + j, d);
        let inside = |c: (i32, i32)| (i0..i0 + 3).contains(&c.0) && (j0..j0 + 2).contains(&c.1);
        put(piece, p.with_y(top), yaw + outward(inside, i0 + i, j0 + j, d), Slot::Edge(i0 + i, j0 + j, d), make);
        if piece == Doorway {
            put(Door, p.with_y(top), yaw, Slot::Door(i0 + i, j0 + j, d), make);
        }
    }
    put(Storage, mid(1, 0, top) + Vec3::new(0.0, 0.0, -0.9), 0.0, Slot::Free, Wood);
    put(Workbench, mid(0, 0, top) + Vec3::new(0.0, 0.0, -0.95), 0.0, Slot::Free, Wood);
    put(SleepingBag, mid(2, 0, top) + Vec3::new(0.6, 0.0, 0.0), 0.0, Slot::Free, Wood);
    put(Lantern, mid(1, 0, top) + Vec3::new(1.1, 0.0, 0.9), 0.0, Slot::Free, Wood);
    for (i, j) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1)] {
        put(Floor, mid(i, j, top + WALL_H), 0.0, Slot::Roof(i0 + i, j0 + j), Wood);
    }
    put(Stairs, mid(2, 1, top), FRAC_PI_2, Slot::Roof(i0 + 2, j0 + 1), Wood);
    let ground = |x: f32, z: f32| Vec3::new(at.0 + x, terrain.height(at.0 + x, at.1 + z), at.1 + z);
    put(Sandbags, mid(0, 1, top + WALL_H + 0.2) + Vec3::Z * 0.9, 0.0, Slot::Free, Wood);
    put(Sandbags, ground(5.6, 8.6), 0.1, Slot::Free, Wood);
    put(Stakes, ground(9.0, 8.8), -0.2, Slot::Free, Wood);
    put(RainBarrel, ground(-1.1, 7.0), 0.5, Slot::Free, Wood);
    put(Lantern, ground(3.4, 7.2), 2.6, Slot::Free, Wood);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_piece_comes_down_on_its_place_and_stays() {
        for secs in [0.13, 0.22] {
            let up = |t: f32| JustPut { t, ..JustPut::new(secs) }.above();
            assert!(up(0.0).0 > 0.1 && up(secs).0 < 1e-4 && up(secs * 1.35).0 > 0.005);
            assert_eq!(up(secs * 1.8), (0.0, true));
            assert!((0..200).all(|k| up(k as f32 * 0.002).0 >= 0.0));
        }
    }


    #[test]
    fn everything_can_be_rebuilt_better_and_better() {
        let steps = |p: Piece| std::iter::successors(Some(Make::Wood), |m| p.upgrade(*m).map(|u| u.0)).collect::<Vec<_>>();
        assert_eq!(steps(Piece::Wall), [Make::Wood, Make::Bound, Make::Stone, Make::Steel, Make::Armour]);
        assert_eq!(steps(Piece::Door), [Make::Wood, Make::Bound, Make::Steel, Make::Armour]);
        assert_eq!(steps(Piece::Fence), [Make::Wood, Make::Stone, Make::Steel]);
        // Each takes a raider longer to get through: a timber wall under half a minute, the best a
        // good part of an hour.
        for p in [Piece::Wall, Piece::Door, Piece::Gate, Piece::Fence] {
            let secs: Vec<f32> = steps(p).into_iter().map(|m| p.hp(m) / (30.0 * m.gives())).collect();
            assert!(secs.windows(2).all(|w| w[1] > w[0] * 1.8), "{p:?} {secs:?}");
        }
        assert!(Piece::Wall.hp(Make::Armour) / (30.0 * Make::Armour.gives()) > 900.0);
        assert!(Piece::Workbench.upgrade(Make::Wood).is_none());
        // A storage box gets bigger each time, and nothing falls out of it.
        let mut last = crate::homestead::stored(Piece::Storage, Make::Wood, None).unwrap();
        assert!(last.grid.insert(crate::items::Item::new(ItemId::Rifle, 1)).is_none());
        for make in [Make::Stone, Make::Steel] {
            let cells = last.grid.used();
            last = crate::homestead::stored(Piece::Storage, make, Some(last.grid)).unwrap();
            assert!(last.grid.used().1 as f32 > cells.1 as f32 * 1.5 && last.grid.used().0 == cells.0);
        }
        // What it's worth is all that went in.
        assert_eq!(Piece::Wall.worth(Make::Steel), [(ItemId::Wood, 23), (ItemId::MetalParts, 8), (ItemId::Stone, 25)]);
    }

    /// Take a foundation down and all that stood on it comes with it, but not next door's; every
    /// scrap of it comes back, and what was in the box is on the ground.
    #[test]
    fn a_mistake_can_be_put_right_and_costs_nothing() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Colliders>()
            .init_resource::<BaseGrid>()
            .init_resource::<BuildState>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(crate::settings::Binds(Vec::new()))
            .insert_resource(Inventory::starter_for_run())
            .add_message::<Hewn>()
            .add_message::<Notify>()
            .add_message::<Sfx>()
            .add_systems(Update, pull_down);
        app.world_mut().spawn((Player::default(), Transform::default()));
        let mut put = |piece: Piece, make, slot, loot: Option<LootBox>| {
            let plan = Plan { piece, pos: Vec3::ZERO, yaw: 0.0, depth: 0.0, slot };
            let mut e = app.world_mut().spawn(Structure { piece, make, hp: piece.hp(make), fill: 0.0, on: false, slot, player_built: true, plan });
            if let Some(l) = loot {
                e.insert(l);
            }
            let e = e.id();
            app.world_mut().resource_mut::<BaseGrid>().slots.insert(slot, e);
            e
        };
        let floor = put(Piece::Foundation, Make::Wood, Slot::Cell(0, 0), None);
        let other = put(Piece::Foundation, Make::Wood, Slot::Cell(1, 0), None);
        let frame = put(Piece::Doorway, Make::Bound, Slot::Edge(0, 0, 0), None);
        let door = put(Piece::Door, Make::Wood, Slot::Door(0, 0, 0), None);
        let shared = put(Piece::Wall, Make::Wood, Slot::Edge(1, 0, 1), None);
        let mut full = crate::homestead::stored(Piece::Storage, Make::Wood, None).unwrap();
        full.grid.insert(Item::new(ItemId::Rifle, 1));
        let chest = put(Piece::Storage, Make::Wood, Slot::Free, Some(full));
        let count = |app: &mut App, id: ItemId| {
            let lying: u32 = app.world_mut().query_filtered::<&LootBox, With<crate::drops::Dropped>>().iter(app.world()).map(|l| l.grid.count(id) as u32).sum();
            app.world().resource::<Inventory>().count(id) + lying
        };
        let had = (count(&mut app, ItemId::Wood), count(&mut app, ItemId::Stone), count(&mut app, ItemId::MetalParts), count(&mut app, ItemId::Rifle));
        // Axe it: timber takes four blows, and it's all still standing after three.
        for k in 0..4 {
            assert!(app.world().get_entity(floor).is_ok(), "down after {k}");
            app.world_mut().write_message(Hewn(floor));
            app.update();
        }
        for e in [floor, frame, door] {
            assert!(app.world().get_entity(e).is_err());
        }
        assert!(app.world().get_entity(other).is_ok() && app.world().get_entity(shared).is_ok(), "next door's still up");
        let now = (count(&mut app, ItemId::Wood), count(&mut app, ItemId::Stone), count(&mut app, ItemId::MetalParts));
        assert_eq!((now.0 - had.0, now.1 - had.1, now.2 - had.2), (20 + 15 + 8 + 12, 10, 2 + 2));
        for _ in 0..4 {
            app.world_mut().write_message(Hewn(chest));
        }
        app.update();
        assert!(app.world().get_entity(chest).is_err());
        assert_eq!(count(&mut app, ItemId::Rifle), had.3 + 1, "the rifle in it");
    }

    #[test]
    fn mending_costs_less_than_building_again() {
        for piece in PIECES {
            for make in piece.makes() {
                let (id, n) = piece.mend(*make, 0.01);
                let full = piece.worth(*make).iter().filter(|c| c.0 == id).map(|c| c.1).max().unwrap_or(0);
                assert!(n <= full.max(1), "{piece:?} {make:?}: {n} to mend, {full} to build");
            }
        }
    }

    #[test]
    fn a_walls_outside_faces_away_from_the_house() {
        // One foundation at (0, 0): the wall on its south edge (z = 3) faces south, on its north
        // edge north, and so on.
        let built = |c: (i32, i32)| c == (0, 0);
        for (i, j, d, out) in [(0, 0, 0u8, Vec3::NEG_Z), (0, 1, 0, Vec3::Z), (0, 0, 1, Vec3::NEG_X), (1, 0, 1, Vec3::X)] {
            let yaw = edge_pose(i, j, d).1 + outward(built, i, j, d);
            assert!((Quat::from_rotation_y(yaw) * Vec3::Z).dot(out) > 0.99, "edge {i} {j} {d}");
        }
    }

    /// Two parameters after the same component only show up as a crash when the game starts.
    #[test]
    fn systems_can_all_start() {
        fn starts<M>(system: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(system).initialize(&mut World::new());
        }
        starts(build_input);
        starts(plan_placement);
        starts(update_ghost);
        starts(place);
        starts(pull_down);
        starts(rework);
        starts(rain);
        starts(stakes);
        starts(doors);
        starts(apply_damage);
        starts(hold_up);
        starts(corners);
        starts(doorsteps);
        starts(lamps);
        starts(settle);
    }

    #[test]
    fn doorsteps_reach_the_ground_and_no_further() {
        let sill = Vec3::Y * 1.3;
        let flat = steps_down(sill, Vec3::Z, |_| 0.0);
        let left = 1.3 - flat as f32 * carpentry::DOORSTEP.0;
        assert!((0.0..=0.3).contains(&left), "{flat} steps leave {left} m");
        // Level with the ground: none. Falling away: more.
        assert_eq!(steps_down(Vec3::Y * 0.2, Vec3::Z, |_| 0.0), 0);
        assert!(steps_down(sill, Vec3::Z, |p| -0.3 * p.z) > flat);
    }

    /// Walk at `z = from` towards -z over some boxes, as the player does, and say where you end up.
    fn walk(boxes: &[(Vec3, Vec3)], from: Vec3, metres: f32) -> Vec3 {
        let mut c = Colliders::default();
        for (i, (pos, half)) in boxes.iter().enumerate() {
            c.add(Collider { entity: Entity::from_raw_u32(i as u32 + 1).unwrap(), pos: *pos, shape: Shape::Box { half: *half, yaw: 0.0 }, kind: ColKind::Structure, solid: true });
        }
        let mut p = from;
        for _ in 0..(metres / 0.05) as usize {
            p.z -= 0.05;
            c.resolve(&mut p, crate::player::RADIUS, 1.8);
            p.y = c.floor_under(p, crate::player::RADIUS, 0.55).unwrap_or(from.y).max(from.y);
        }
        p
    }

    #[test]
    fn you_can_walk_up_the_stairs_and_the_doorsteps() {
        let top = walk(&carpentry::boxes(Piece::Stairs, 0.0), Vec3::new(0.0, 0.0, CELL * 0.5 + 0.6), CELL + 0.4);
        assert!((top.y - (WALL_H + 0.2)).abs() < 0.01 && top.z < -1.0, "got stuck at {top}");
        // Six doorsteps up to a sill 1.3 m off the ground, and in.
        let (rise, run) = carpentry::DOORSTEP;
        let mut b: Vec<_> = (0..6).map(|k| (Vec3::new(0.0, 1.3 - (k as f32 + 1.0) * rise - 0.2, 0.1 + (k as f32 + 0.5) * run), Vec3::new(carpentry::DOORSTEP_HALF, 0.2, run * 0.5))).collect();
        b.push((Vec3::new(0.0, 0.65, -1.5), Vec3::new(1.5, 0.65, 1.5)));
        let door: Vec<_> = carpentry::boxes(Piece::Doorway, 0.0).into_iter().map(|(c, h)| (c + Vec3::Y * 1.3, h)).collect();
        b.extend(door);
        let inside = walk(&b, Vec3::new(0.0, 0.0, 2.6), 4.0);
        assert!((inside.y - 1.3).abs() < 0.01 && inside.z < -1.0, "got stuck at {inside}");
    }

    #[test]
    fn foundations_always_reach_the_ground() {
        for d in [0.6, 0.85, 1.0, 1.26, 2.9, 4.0] {
            assert!(depth_step(d) as f32 * DEPTH_STEP >= d);
        }
    }
}
