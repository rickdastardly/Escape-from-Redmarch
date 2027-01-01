//! Who holds what round Redmarch, what they think of you, and what you can take and keep yourself.
//!
//! Everybody armed belongs to a side. Sides have their own enemies and shoot at them whether you're
//! there or not, and each has a view of you that what you do moves up and down. Out in the country
//! are sites worth holding: clear one, put your banner up, leave people on it, and it sends you
//! something every day, until somebody comes to take it off you.

#![allow(deprecated)]

use crate::{
    Interact, Interactable, Notify, UiMode, WorldRng,
    ai::{Role, Scav, ScavAssets, spawn_for},
    fonts,
    items::{Inventory, ItemId},
    physics::{ColKind, Collider, Colliders, Shape},
    player::Player,
    region::{Claim, Place, PlaceKind, REGION, SpotKind},
    sky::DayClock,
    story::{TalkTo, carried},
    terrain::Terrain,
};
use bevy::{asset::RenderAssetUsages, input::keyboard::KeyboardInput, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}, tasks::{AsyncComputeTaskPool, Task, block_on, poll_once}, text::LetterSpacing};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.6);
const GOLD: Color = Color::srgb(0.93, 0.76, 0.36);
const GOOD: Color = Color::srgb(0.55, 0.78, 0.45);
const BAD: Color = Color::srgb(0.88, 0.38, 0.28);

/// At or below this they shoot on sight.
pub const HOSTILE: f32 = -20.0;
/// And from here they're friends: better prices, and they'll sell you a site.
pub const FRIENDLY: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Side {
    /// Scavs, who answer to nobody.
    #[default]
    Loose,
    Garrison,
    Tide,
    Chapter,
    Union,
    Fen,
    Wells,
    Lines,
    /// You, and whoever's with you.
    Yours,
    /// Somebody else in an online raid, out for themselves: each band of them has a number.
    Rival(u8),
}

impl Side {
    /// Everybody with an opinion of you.
    pub const ALL: [Side; 7] = [Side::Garrison, Side::Tide, Side::Chapter, Side::Union, Side::Fen, Side::Wells, Side::Lines];

    pub fn name(self) -> &'static str {
        match self {
            Side::Loose => "Scavs",
            Side::Garrison => "The Garrison",
            Side::Tide => "The Red Tide",
            Side::Chapter => "The Chapter of Orrin",
            Side::Union => "The Harbour Union",
            Side::Fen => "The Fenfolk",
            Side::Wells => "The Wellkeepers",
            Side::Lines => "The Varnholt Linemen",
            Side::Yours => "Your people",
            Side::Rival(_) => "Rivals",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Side::Loose => "Whoever's left, out for what they can carry. No leader, no flag and no memory.",
            Side::Garrison => "What stayed of the army when the orders stopped. They hold Fort Aldous and the depots, and call it keeping the peace.",
            Side::Tide => "Raiders out of the Cinderbrook foundries. They paint what they take red, and they take trucks first.",
            Side::Chapter => "They keep the bells ringing in Saint Orrin, and keep everybody else outside the wall.",
            Side::Union => "Dockers, crane crews and fishing families. Port Merrow still works because they never stopped turning up.",
            Side::Fen => "Eel catchers and reed cutters who know which ground holds. They trade fair and say little.",
            Side::Wells => "Nurses and gardeners from the old spa at Queenswell. The last clean water, and the last clean beds.",
            Side::Lines => "Engineers from the Varnholt power works. They want the lights back on, and they'll climb anything.",
            Side::Yours | Side::Rival(_) => "",
        }
    }

    pub fn colour(self) -> Color {
        match self {
            Side::Loose => Color::srgb(0.42, 0.40, 0.36),
            Side::Garrison => Color::srgb(0.30, 0.35, 0.20),
            Side::Tide => Color::srgb(0.62, 0.09, 0.07),
            Side::Chapter => Color::srgb(0.80, 0.77, 0.66),
            Side::Union => Color::srgb(0.08, 0.24, 0.42),
            Side::Fen => Color::srgb(0.44, 0.38, 0.14),
            Side::Wells => Color::srgb(0.12, 0.46, 0.44),
            Side::Lines => Color::srgb(0.88, 0.52, 0.08),
            Side::Yours | Side::Rival(_) => COLOURS[0].1,
        }
    }

    fn emblem(self) -> u8 {
        match self {
            Side::Garrison => 1,
            Side::Tide => 2,
            Side::Chapter => 3,
            Side::Union => 4,
            Side::Fen => 5,
            Side::Wells => 6,
            Side::Lines => 7,
            _ => 0,
        }
    }

    /// How they think of a stranger.
    fn to_start(self) -> f32 {
        match self {
            Side::Garrison => -50.0,
            Side::Tide => -60.0,
            Side::Chapter => -30.0,
            Side::Union | Side::Wells => 5.0,
            Side::Loose | Side::Rival(_) => -100.0,
            Side::Yours => 100.0,
            Side::Fen | Side::Lines => 0.0,
        }
    }

    /// Trained and well equipped.
    pub fn drilled(self) -> bool {
        matches!(self, Side::Garrison | Side::Tide | Side::Chapter)
    }

    /// Which bodies they come in (places in `ScavAssets::bodies`), or any.
    pub fn dress(self) -> &'static [usize] {
        match self {
            Side::Loose | Side::Yours | Side::Rival(_) => &[],
            Side::Garrison => &[0, 1, 2],
            Side::Tide => &[3, 4, 5],
            Side::Chapter => &[4, 7, 6],
            Side::Union => &[5, 6, 3],
            Side::Fen => &[7, 6, 5],
            Side::Wells => &[6, 4, 7],
            Side::Lines => &[5, 7, 4],
        }
    }

    pub fn guns(self) -> &'static [ItemId] {
        use ItemId::*;
        match self {
            Side::Loose => &[Rifle, Mr133, Pistol, Coach, Mosin, Tt33],
            Side::Garrison => &[Ak74m, Aks74u, Rifle, Rpk74, Ak15, Svd],
            Side::Tide => &[Aks74u, Rifle, Saiga12, Stechkin, Ump, Ak104],
            Side::Chapter => &[Rifle, No4, Ak74m, L85, Kar98, M14],
            Side::Union => &[Mr133, Rifle, Vityaz, Sterling, M870, Thompson],
            Side::Fen => &[Mr133, Rifle, No4, Coach, Sks],
            Side::Wells => &[Pistol, Mr133, Aks74u, Ppsh, M9],
            Side::Lines => &[Aks74u, Rifle, Pistol, Mp40, Skorpion],
            Side::Yours | Side::Rival(_) => &[Rifle, Ak74m, Sks, M870],
        }
    }

    /// Old quarrels, whatever you do.
    pub fn feuds(self, o: Side) -> bool {
        use Side::*;
        let one = |a: Side, b: Side| {
            matches!(
                (a, b),
                (Loose, Union | Wells | Lines) | (Garrison, Tide | Chapter) | (Tide, Union | Wells | Lines | Chapter) | (Chapter, Fen | Lines)
            )
        };
        // (Rivals have a quarrel with everybody, each other included.)
        self != o && matches!((self, o), (Rival(_), _) | (_, Rival(_))) || one(self, o) || one(o, self)
    }
}

/// Whose people live at a place: the ones who hold that country, or scavs.
pub fn of_home(at: Vec2, hard: bool) -> Side {
    let mine = [Side::Garrison, Side::Tide, Side::Union, Side::Chapter, Side::Fen, Side::Garrison, Side::Wells, Side::Lines];
    let land = REGION.land_at(at);
    let holds = holder_of(REGION.lands[land].name).unwrap_or(mine[0]);
    if hard {
        return holds;
    }
    // (Round Hollow Pines it's all scavs.)
    if land == 0 || ((at.x * 0.37 + at.y * 0.71).abs() as u32).is_multiple_of(2) { Side::Loose } else { holds }
}

fn holder_of(land: &str) -> Option<Side> {
    let i = REGION.lands.iter().position(|l| l.name == land)?;
    // By the city in the middle of it, which is what they fight over.
    let city = |c: &str| REGION.places[REGION.lands[i].places.clone()].iter().any(|p| p.name == c);
    [("Cinderbrook", Side::Tide), ("Port Merrow", Side::Union), ("Saint Orrin", Side::Chapter), ("Sallowmere", Side::Fen), ("Fort Aldous", Side::Garrison), ("Queenswell", Side::Wells), ("Varnholt", Side::Lines)].into_iter().find(|(c, _)| city(c)).map(|(_, s)| s)
}

/// An attack on one of yours that's on its way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attack {
    pub who: Side,
    pub due: f32,
    pub many: u8,
    /// They've been put out on the ground, and you're there to see it.
    #[serde(skip)]
    pub on: bool,
}

/// A site with somebody's banner over it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub by: Side,
    /// Hands left there to mind it (not the ones with names).
    pub guards: u8,
    /// When it last sent you something.
    pub since: f32,
    #[serde(default)]
    pub attack: Option<Attack>,
}

/// How things stand between you and everybody else.
#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ties {
    pub standing: BTreeMap<Side, f32>,
    pub name: String,
    pub emblem: u8,
    pub colour: u8,
    /// You've put a banner up somewhere.
    pub founded: bool,
    pub sites: BTreeMap<String, Held>,
    pub folk: BTreeMap<String, crate::folk::Bond>,
    /// The day the last attack on you was settled on.
    pub last_attack: u32,
    /// Notes that have gone either way between you and each trader (trade.rs).
    pub traded: BTreeMap<String, u32>,
    /// Whoever lives at your base, and what they're making of it (settle.rs).
    pub camp: crate::settle::Camp,
    /// The middle of your base, and how many pieces it has.
    #[serde(skip)]
    pub base: Option<(Vec3, usize)>,
    /// Your rank in leadership (skills.rs keeps it up to date).
    #[serde(skip)]
    pub lead: u32,
    /// Seconds since a fight in which whoever's with you may join in.
    #[serde(skip)]
    pub hot: f32,
    #[serde(skip)]
    pub rev: u32,
}

pub const COLOURS: [(&str, Color); 8] = [
    ("Pine", Color::srgb(0.10, 0.30, 0.17)),
    ("Midnight", Color::srgb(0.09, 0.11, 0.24)),
    ("Oxblood", Color::srgb(0.36, 0.05, 0.08)),
    ("Ochre", Color::srgb(0.72, 0.47, 0.09)),
    ("Slate", Color::srgb(0.22, 0.27, 0.31)),
    ("Plum", Color::srgb(0.29, 0.10, 0.31)),
    ("Ice", Color::srgb(0.52, 0.68, 0.76)),
    ("Black", Color::srgb(0.035, 0.035, 0.04)),
];

/// What you can fly: the first eight are the same marks everybody else uses, so yours start after.
pub const EMBLEMS: [(&str, u8); 8] = [("Pine", 0), ("Wolf", 8), ("Peaks", 9), ("Hammer", 10), ("Flame", 11), ("Stag", 12), ("Arrows", 13), ("Crown", 14)];

impl Default for Ties {
    fn default() -> Self {
        let mut sites = BTreeMap::new();
        for p in claims() {
            // Somebody lives there: it's theirs.
            if let Some(h) = REGION.homes.iter().find(|h| h.at.distance(p.frame.at) < 40.0) {
                let by = of_home(h.at, h.hard);
                if by != Side::Loose {
                    sites.insert(p.name.to_string(), Held { by, guards: 0, since: 0.0, attack: None });
                }
            }
        }
        Ties {
            lead: 0,
            standing: Side::ALL.into_iter().map(|s| (s, s.to_start())).collect(),
            name: "The Free Company".into(),
            emblem: 0,
            colour: 0,
            founded: false,
            sites,
            folk: BTreeMap::new(),
            last_attack: 0,
            traded: BTreeMap::new(),
            camp: default(),
            base: None,
            hot: 0.0,
            rev: 0,
        }
    }
}

impl Ties {
    /// After loading: anybody who was on their way to a fight starts out again.
    pub fn settle(&mut self) {
        for h in self.sites.values_mut() {
            if let Some(a) = &mut h.attack {
                a.on = false;
            }
        }
        self.sites.retain(|n, _| site(n).is_some());
        self.rev += 1;
    }

    pub fn of(&self, s: Side) -> f32 {
        self.standing.get(&s).copied().unwrap_or(s.to_start())
    }

    pub fn hostile(&self, s: Side) -> bool {
        s != Side::Yours && self.of(s) <= HOSTILE
    }

    pub fn at_war(&self, a: Side, b: Side) -> bool {
        match (a, b) {
            _ if a == b => false,
            (Side::Yours, o) | (o, Side::Yours) => self.hostile(o),
            _ => a.feuds(b),
        }
    }

    /// Move what a side thinks of you. Says so if it changes how they treat you.
    pub fn shift(&mut self, s: Side, by: f32) -> Option<String> {
        if matches!(s, Side::Loose | Side::Yours) || by == 0.0 {
            return None;
        }
        let was = self.of(s);
        let now = (was + by).clamp(-100.0, 100.0);
        self.standing.insert(s, now);
        self.rev += 1;
        if was > HOSTILE && now <= HOSTILE {
            Some(format!("{} will shoot you on sight from now on", s.name()))
        } else if was <= HOSTILE && now > HOSTILE {
            Some(format!("{} will let you pass now", s.name()))
        } else if was < FRIENDLY && now >= FRIENDLY {
            Some(format!("{} count you as a friend", s.name()))
        } else {
            None
        }
    }

    pub fn holds(&self, site: &str) -> bool {
        self.sites.get(site).is_some_and(|h| h.by == Side::Yours)
    }

    pub fn yours(&self) -> impl Iterator<Item = (&String, &Held)> {
        self.sites.iter().filter(|(_, h)| h.by == Side::Yours)
    }

    /// Nobody of theirs moves in where your banner is up.
    pub fn keeps_out(&self, p: Vec2) -> bool {
        claims().any(|c| c.frame.at.distance(p) < 60.0 && self.holds(c.name))
    }

    /// Countries where you hold more sites than anybody else, and at least two.
    pub fn lands(&self) -> Vec<&'static str> {
        REGION
            .lands
            .iter()
            .filter(|l| {
                let mut n: BTreeMap<Side, usize> = BTreeMap::new();
                for p in REGION.places[l.places.clone()].iter().filter(|p| claim_of(p).is_some()) {
                    if let Some(h) = self.sites.get(p.name) {
                        *n.entry(h.by).or_default() += 1;
                    }
                }
                let you = n.get(&Side::Yours).copied().unwrap_or(0);
                you >= 2 && n.iter().all(|(s, k)| *s == Side::Yours || *k < you)
            })
            .map(|l| l.name)
            .collect()
    }

    /// What holding ground takes off prices, and standing with whoever's selling.
    pub fn discount(&self, seller: Side) -> f32 {
        let ground = (self.lands().len() as f32 * 0.02).min(0.08);
        ground + (self.of(seller).max(0.0) / 100.0 * 0.08) + if crate::folk::with_you(self, crate::folk::Knack::Haggler) { 0.05 } else { 0.0 }
    }

    pub fn emblem_of(&self, s: Side) -> (u8, Color) {
        if s == Side::Yours { (EMBLEMS[self.emblem as usize % EMBLEMS.len()].1, COLOURS[self.colour as usize % COLOURS.len()].1) } else { (s.emblem(), s.colour()) }
    }

    pub fn name_for(&self, s: Side) -> String {
        if s == Side::Yours { self.name.clone() } else { s.name().to_string() }
    }
}

pub fn claim_of(p: &Place) -> Option<Claim> {
    match p.kind {
        PlaceKind::Spot(SpotKind::Claim(c)) => Some(c),
        _ => None,
    }
}

pub fn claims() -> impl Iterator<Item = &'static Place> {
    REGION.places.iter().filter(|p| claim_of(p).is_some())
}

pub fn site(name: &str) -> Option<&'static Place> {
    claims().find(|p| p.name == name)
}

/// What a site sends you in a day.
pub fn yields(c: Claim) -> &'static [(ItemId, u32)] {
    use ItemId::*;
    match c {
        Claim::Hilltop => &[(Ammo762, 20), (Bandage, 1)],
        Claim::Shore => &[(CannedStew, 2), (Water, 2), (Fiber, 6)],
        Claim::Ruin => &[(Wood, 20), (Cloth, 4)],
        Claim::Yard => &[(MetalParts, 6), (Cloth, 3)],
        Claim::Quarry => &[(Stone, 25), (IronOre, 10)],
        Claim::Mast => &[(Batteries, 2), (CircuitBoard, 1)],
        Claim::Stockade => &[(Ammo545, 30), (FuelCan, 1)],
        Claim::Garden => &[(PineTea, 2), (Bandage, 2), (Fiber, 8)],
    }
}

/// What it takes to put a banner up.
const COST: [(ItemId, u32); 2] = [(ItemId::Wood, 10), (ItemId::Cloth, 4)];
/// A day's hire for somebody to stand guard, and how many a site has room for.
const HIRE: u32 = 120;
const HANDS: u8 = 4;

fn hire(t: &Ties) -> u32 {
    crate::skills::hiring(t.lead, HIRE)
}

pub struct FactionsPlugin;

impl Plugin for FactionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ties>()
            .init_resource::<Parley>()
            .init_resource::<Crests>()
            .init_resource::<Naming>()
            .add_systems(Startup, make_bands)
            .add_systems(Update, (reckon, poles, hang, wave, watch.run_if(crate::raid::offline), mind_sites.run_if(crate::coop::yours).run_if(crate::raid::offline), dye).run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, (approach, answer, panel).chain())
            .add_systems(Update, (faction_clicks, type_name).chain());
    }
}

// --- Armbands -----------------------------------------------------------------------------------

#[derive(Component)]
pub struct Band;

#[derive(Resource)]
pub struct Bands {
    mesh: Handle<Mesh>,
    mats: BTreeMap<Side, Handle<StandardMaterial>>,
}

impl Bands {
    /// Scavs wear nothing.
    pub fn of(&self, s: Side) -> Option<(Handle<Mesh>, Handle<StandardMaterial>)> {
        Some((self.mesh.clone(), self.mats.get(&s)?.clone()))
    }
}

/// A strip of cloth tied round an arm that runs along x.
fn band() -> Mesh {
    let (n, half) = (20, 0.036f32);
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        // Gathered a little where it's knotted.
        let knot = (1.0 - (a - 1.2).abs() * 2.2).max(0.0);
        let r = 0.064 + knot * 0.007;
        for (k, x) in [-half * (1.0 - knot * 0.35), 0.0, half * (1.0 - knot * 0.35)].into_iter().enumerate() {
            pos.push([x, a.cos() * (r + if k == 1 { 0.002 } else { 0.0 }), a.sin() * r]);
            nor.push([(k as f32 - 1.0) * 0.25, a.cos(), a.sin()]);
            uv.push([i as f32 / n as f32 * 4.0, k as f32 * 0.5]);
        }
    }
    for i in 0..n as u32 {
        for k in 0..2u32 {
            let a = i * 3 + k;
            idx.extend([a, a + 3, a + 1, a + 1, a + 3, a + 4]);
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

fn make_bands(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let cloth = |c: Color| StandardMaterial { base_color: c, perceptual_roughness: 0.93, reflectance: 0.2, double_sided: true, cull_mode: None, ..default() };
    commands.insert_resource(Bands { mesh: meshes.add(band()), mats: Side::ALL.into_iter().chain([Side::Yours]).map(|s| (s, mats.add(cloth(s.colour())))).collect() });
}

/// Your people wear your colour, whatever you change it to.
fn dye(ties: Res<Ties>, bands: Option<Res<Bands>>, mut mats: ResMut<Assets<StandardMaterial>>, mut last: Local<Option<u8>>) {
    let Some(bands) = bands else { return };
    if *last == Some(ties.colour) {
        return;
    }
    *last = Some(ties.colour);
    if let Some(mut m) = bands.mats.get(&Side::Yours).and_then(|h| mats.get_mut(h)) {
        m.base_color = ties.emblem_of(Side::Yours).1;
    }
}

// --- Emblems ------------------------------------------------------------------------------------

/// How wide a flag's picture is in the lists, and flying.
const SMALL: u32 = 384;
const LARGE: u32 = 1024;

fn picture(w: u32, format: TextureFormat, data: Vec<u8>, levels: u32) -> Image {
    let mut i = Image::new_uninit(Extent3d { width: w, height: w * 2 / 3, depth_or_array_layers: 1 }, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.mip_level_count = levels;
    i.data = Some(data);
    i.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor { anisotropy_clamp: 8, ..bevy::image::ImageSamplerDescriptor::linear() });
    i
}

/// Flags drawn so far.
#[derive(Resource, Default)]
pub struct Crests(HashMap<(u8, [u8; 3]), Handle<Image>>);

impl Crests {
    pub fn get(&mut self, images: &mut Assets<Image>, (k, c): (u8, Color)) -> Handle<Image> {
        let s = c.to_srgba();
        let key = [s.red, s.green, s.blue].map(|v| (v * 255.0) as u8);
        self.0.entry((k, key)).or_insert_with(|| images.add(picture(SMALL, TextureFormat::Rgba8UnormSrgb, crate::flag::picture(k, rgb(c), SMALL as usize), 1))).clone()
    }
}

fn rgb(c: Color) -> Vec3 {
    let s = c.to_srgba();
    Vec3::new(s.red, s.green, s.blue)
}

// --- Banners ------------------------------------------------------------------------------------

/// A flag being made up, away from the frame: a second's work.
#[derive(Component)]
struct Sewing(Task<[Vec<u8>; 2]>);

/// Hang it once it's made.
fn hang(mut commands: Commands, mut sewing: Query<(Entity, &mut Sewing, &mut MeshMaterial3d<StandardMaterial>, &mut Visibility)>, (mut mats, mut images): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>)) {
    for (e, mut s, mut m, mut vis) in &mut sewing {
        let Some([colour, faces]) = block_on(poll_once(&mut s.0)) else { continue };
        let levels = crate::flag::levels(LARGE as usize);
        m.0 = mats.add(StandardMaterial {
            base_color_texture: Some(images.add(picture(LARGE, TextureFormat::Rgba8UnormSrgb, colour, levels))),
            normal_map_texture: Some(images.add(picture(LARGE, TextureFormat::Rgba8Unorm, faces, levels))),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.94,
            reflectance: 0.18,
            // Thin enough for the sun to come through.
            diffuse_transmission: 0.35,
            double_sided: true,
            cull_mode: None,
            ..default()
        });
        *vis = Visibility::Inherited;
        commands.entity(e).remove::<Sewing>();
    }
}

/// The pole at a site, and what's flying from it.
#[derive(Component)]
pub struct Pole {
    pub site: &'static str,
    cloth: Entity,
    shown: Option<(Side, u8, u8)>,
}

/// A flag on its pole: metres long and deep, and how far up it has gone.
#[derive(Component)]
struct Cloth {
    mesh: Handle<Mesh>,
    up: f32,
}

const FLAG: Vec2 = crate::flag::SIZE;
const GRID: (usize, usize) = (30, 14);
const TALL: f32 = 7.4;

fn joined(parts: Vec<Mesh>) -> Mesh {
    let mut all = parts.into_iter();
    let mut m = all.next().expect("something to join");
    all.for_each(|p| m.merge(&p).expect("all made the same way"));
    m
}

/// The pole: scaffold tube in three lengths that slide into each other, collars bolted where they
/// meet, a pulley and a cap at the top and a cleat at the bottom.
fn rigging() -> Mesh {
    let tube = |r: f32, from: f32, to: f32| Cylinder::new(r, to - from).mesh().resolution(20).build().translated_by(Vec3::Y * (from + to) * 0.5);
    let mut p = vec![tube(0.041, -0.2, 2.9), tube(0.034, 2.8, 5.4), tube(0.027, 5.3, TALL + 0.02)];
    for (y, r) in [(2.88, 0.041), (5.38, 0.034)] {
        p.push(tube(r + 0.010, y - 0.075, y + 0.02));
        for s in [-1.0, 1.0] {
            p.push(Cylinder::new(0.009, 0.03).mesh().resolution(6).build().rotated_by(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).translated_by(Vec3::new((r + 0.016) * s, y - 0.03, 0.0)));
        }
    }
    // Cap, pulley cheeks and wheel.
    p.push(tube(0.045, TALL + 0.01, TALL + 0.05));
    p.push(Sphere::new(0.05).mesh().uv(20, 12).translated_by(Vec3::Y * (TALL + 0.09)));
    for z in [-0.012, 0.012] {
        p.push(Cuboid::new(0.075, 0.05, 0.004).mesh().build().translated_by(Vec3::new(0.06, TALL - 0.02, z)));
    }
    p.push(Cylinder::new(0.022, 0.016).mesh().resolution(16).build().rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).translated_by(Vec3::new(0.075, TALL - 0.022, 0.0)));
    // The cleat.
    p.push(Cuboid::new(0.03, 0.03, 0.02).mesh().build().translated_by(Vec3::new(0.05, 1.18, 0.0)));
    p.push(Capsule3d::new(0.009, 0.14).mesh().build().translated_by(Vec3::new(0.068, 1.18, 0.0)));
    joined(p)
}

/// The halyard: up one side of the pulley, down the other, and wound on the cleat with the end hanging.
fn rope_mesh() -> Mesh {
    let run = |a: Vec3, b: Vec3| {
        let d = b - a;
        Cylinder::new(0.005, d.length()).mesh().resolution(7).build().rotated_by(Quat::from_rotation_arc(Vec3::Y, d.normalize())).translated_by((a + b) * 0.5)
    };
    let mut p = vec![
        run(Vec3::new(0.068, 1.22, 0.006), Vec3::new(0.054, TALL - 0.01, 0.004)),
        run(Vec3::new(0.075, 1.22, -0.006), Vec3::new(0.097, TALL - 0.02, -0.002)),
        run(Vec3::new(0.054, TALL - 0.01, 0.004), Vec3::new(0.075, TALL + 0.004, 0.0)),
        run(Vec3::new(0.075, TALL + 0.004, 0.0), Vec3::new(0.097, TALL - 0.02, -0.002)),
    ];
    // Figures of eight.
    let turn = |i: usize| {
        let a = i as f32 * std::f32::consts::TAU / 16.0;
        Vec3::new(0.068 + 0.014 * (a * 2.0).cos().abs() + 0.0011 * (i / 16) as f32, 1.18 + 0.047 * a.cos(), 0.017 * (a * 2.0).sin())
    };
    p.extend((0..64).map(|i| run(turn(i), turn(i + 1))));
    let mut last = turn(64);
    for (x, y, z) in [(0.078, 1.05, 0.01), (0.074, 0.80, 0.016), (0.07, 0.55, 0.01), (0.075, 0.34, 0.02)] {
        let next = Vec3::new(x, y, z);
        p.push(run(last, next));
        last = next;
    }
    joined(p)
}

/// What it stands in: a tyre's worth of poured concrete, and wedges.
fn footing() -> Mesh {
    let mut p = vec![
        ConicalFrustum { radius_top: 0.27, radius_bottom: 0.33, height: 0.36 }.mesh().resolution(28).build().translated_by(Vec3::Y * 0.04),
        Cylinder::new(0.075, 0.03).mesh().resolution(20).build().translated_by(Vec3::Y * 0.232),
    ];
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2 + 0.4);
        p.push(Cuboid::new(0.05, 0.07, 0.03).mesh().build().rotated_by(q * Quat::from_rotation_z(0.25)).translated_by(q * Vec3::X * 0.055 + Vec3::Y * 0.25));
    }
    joined(p)
}

/// Where the cloth is at a moment, `u` along from the pole and `v` down.
fn billow(u: f32, v: f32, t: f32) -> Vec3 {
    let loose = u.powf(1.15);
    let gust = 0.85 + 0.25 * (t * 0.43).sin() + 0.12 * (t * 1.13 + 2.0).sin();
    let a = (u * 7.2 - t * 6.1 + v * 0.9).sin() * 0.13 + (u * 12.5 - t * 9.3 - v * 1.7).sin() * 0.035;
    // Small folds, running out from the corners it hangs by and dying away along it.
    let pull = ((v - u * 0.55) * 21.0 + (t * 0.9).sin() * 0.6).sin() * 0.022 * (u * 9.0).min(1.0) * (1.0 - u * 0.8) * (1.0 - v * 0.6);
    // The free end cracks.
    let crack = (u * 21.0 - t * 15.0 + v * 4.0).sin() * 0.016 * u.powi(3);
    let sag = (0.22 - 0.07 * gust) * u * u + 0.03 * (t * 1.7 + u * 3.0).sin() * u;
    Vec3::new(u * FLAG.x * (1.0 - 0.05 * loose), -v * FLAG.y - sag, a * loose * gust + pull + crack)
}

fn cloth_mesh() -> Mesh {
    let (n, m) = GRID;
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..=m {
        for i in 0..=n {
            let (u, v) = (i as f32 / n as f32, j as f32 / m as f32);
            pos.push(billow(u, v, 0.0).to_array());
            uv.push([u, v]);
        }
    }
    for j in 0..m {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            let b = a + n as u32 + 1;
            idx.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let mut mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    let normals = vec![[0.0, 0.0, 1.0]; pos.len()];
    // Along the cloth, whichever way it blows: near enough for stitches.
    let along = vec![[1.0, 0.0, 0.0, 1.0]; pos.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, along);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(bevy::mesh::Indices::U32(idx));
    mesh
}

/// Put a pole up at each site as you come near it, with the right flag on it.
#[allow(clippy::too_many_arguments)]
fn poles(
    mut commands: Commands,
    time: Res<Time>,
    mut wait: Local<f32>,
    (terrain, mut colliders): (Res<Terrain>, ResMut<Colliders>),
    place: crate::menu::Place,
    ties: Res<Ties>,
    players: Query<&Transform, With<Player>>,
    mut up: Query<(Entity, &mut Pole, &Transform), Without<Player>>,
    mut cloths: Query<(&mut Visibility, &mut Cloth)>,
    (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.5;
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    for (e, mut p, tr) in &mut up {
        if tr.translation.xz().distance(me) > 420.0 {
            colliders.remove_entity(e);
            commands.entity(e).despawn();
            continue;
        }
        let by = ties.sites.get(p.site).map(|h| h.by);
        let want = by.map(|b| (b, ties.emblem, ties.colour));
        if want != p.shown {
            if let Ok((mut vis, mut c)) = cloths.get_mut(p.cloth) {
                // Down comes the old one, and the new one goes up when it's made (`hang`).
                *vis = Visibility::Hidden;
                if let Some(b) = by {
                    let (k, colour) = ties.emblem_of(b);
                    let dye = rgb(colour);
                    commands.entity(p.cloth).insert(Sewing(AsyncComputeTaskPool::get().spawn(async move { crate::flag::flown(k, dye, LARGE as usize) })));
                } else {
                    commands.entity(p.cloth).remove::<Sewing>();
                }
                // Hauled up, if you were there to do it.
                if p.shown.map(|s| s.0) != by && by == Some(Side::Yours) {
                    c.up = 0.0;
                }
            }
            p.shown = want;
        }
    }
    let Some(c) = claims().filter(|c| c.frame.at.distance(me) < 300.0 && !up.iter().any(|(_, p, _)| p.site == c.name)).min_by(|a, b| a.frame.at.distance(me).total_cmp(&b.frame.at.distance(me))) else { return };
    if c.frame.at.distance(me) > 90.0 && !place.stands(c.frame.at) {
        return;
    }
    // Somewhere clear near the middle of it.
    let spot = (0..40).find_map(|i| {
        let p = c.frame.at + Vec2::from_angle(i as f32 * 2.4) * (i as f32 * 0.55);
        let h = terrain.height(p.x, p.y);
        (h > terrain.water_at(p.x, p.y) + 0.2 && colliders.room_at(Vec3::new(p.x, h + 0.05, p.y), 0.7, 3.0)).then_some(Vec3::new(p.x, h, p.y))
    });
    let Some(at) = spot else { return };
    let mesh = meshes.add(cloth_mesh());
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.43, 0.42), metallic: 0.75, perceptual_roughness: 0.52, ..default() });
    let stone = mats.add(StandardMaterial { base_color: Color::srgb(0.33, 0.32, 0.29), perceptual_roughness: 0.96, ..default() });
    let rope = mats.add(StandardMaterial { base_color: Color::srgb(0.47, 0.40, 0.28), perceptual_roughness: 0.95, ..default() });
    let cloth = commands.spawn((Cloth { mesh: mesh.clone(), up: 1.0 }, Mesh3d(mesh), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.045, TALL - 0.12, 0.0), Visibility::Hidden, bevy::camera::visibility::NoFrustumCulling)).id();
    let e = commands
        .spawn((
            Name::new("Banner"),
            Pole { site: c.name, cloth, shown: None },
            Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.6)),
            Visibility::default(),
            Interactable { kind: Interact::Talk, label: format!("{}: see to the banner", c.name), radius: 1.0 },
            children![
                (Mesh3d(meshes.add(rigging())), MeshMaterial3d(steel), Transform::default()),
                (Mesh3d(meshes.add(rope_mesh())), MeshMaterial3d(rope), Transform::default()),
                (Mesh3d(meshes.add(footing())), MeshMaterial3d(stone), Transform::default()),
            ],
        ))
        .add_child(cloth)
        .id();
    colliders.add(Collider { entity: e, shape: Shape::Cyl { r: 0.09, h: TALL }, pos: at, kind: ColKind::Structure, solid: true });
}

/// Move the cloth of the flags you're near enough to see it on.
fn wave(time: Res<Time>, mut meshes: ResMut<Assets<Mesh>>, me: Query<&Transform, (With<Player>, Without<Cloth>)>, mut cloths: Query<(&mut Cloth, &mut Transform, &GlobalTransform, &Visibility)>) {
    let Ok(me) = me.single().map(|t| t.translation) else { return };
    let t = time.elapsed_secs_wrapped();
    let (n, m) = GRID;
    for (mut c, mut tr, gt, vis) in &mut cloths {
        if *vis == Visibility::Hidden || gt.translation().distance(me) > 140.0 {
            continue;
        }
        if c.up < 1.0 {
            c.up = (c.up + time.delta_secs() / 3.2).min(1.0);
            let k = c.up * c.up * (3.0 - 2.0 * c.up);
            tr.translation.y = 1.5 + (TALL - 0.12 - 1.5) * k;
        }
        let Some(mut mesh) = meshes.get_mut(&c.mesh) else { continue };
        let at = |i: usize, j: usize| billow(i as f32 / n as f32, j as f32 / m as f32, t);
        let mut pos = Vec::with_capacity((n + 1) * (m + 1));
        let mut nor = Vec::with_capacity(pos.capacity());
        for j in 0..=m {
            for i in 0..=n {
                let across = at((i + 1).min(n), j) - at(i.max(1) - 1, j);
                let down = at(i, (j + 1).min(m)) - at(i, j.max(1) - 1);
                pos.push(at(i, j).to_array());
                nor.push(down.cross(across).normalize_or(Vec3::Z).to_array());
            }
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    }
}

// --- What people make of it ---------------------------------------------------------------------

/// Counted already.
#[derive(Component)]
struct Counted;

/// What you've done to whom, and what everybody makes of it.
fn reckon(mut commands: Commands, time: Res<Time>, mut ties: ResMut<Ties>, mut scavs: Query<(Entity, &mut Scav, &Transform, Has<Counted>)>, mut hp: Local<HashMap<Entity, f32>>, mut notify: MessageWriter<Notify>) {
    let dt = time.delta_secs();
    if ties.hot > 0.0 {
        ties.bypass_change_detection().hot -= dt;
    }
    let mut angry: Vec<(Side, Vec3)> = Vec::new();
    for (e, s, tr, counted) in &mut scavs {
        let was = hp.insert(e, s.hp).unwrap_or(s.hp);
        let hurt = s.hp < was;
        if hurt && s.by_player {
            ties.bypass_change_detection().hot = 12.0;
            angry.push((s.side, tr.translation));
            if !s.dead && s.side != Side::Loose && s.riled <= 0.0 {
                let said = ties.shift(s.side, -4.0);
                notify.write_batch(said.map(Notify));
            }
        }
        if s.dead && !counted {
            commands.entity(e).insert(Counted);
            if s.by_player {
                let mut said = vec![ties.shift(s.side, -8.0)];
                for o in Side::ALL {
                    if o.feuds(s.side) {
                        said.push(ties.shift(o, if s.side == Side::Loose { 0.5 } else { 2.0 }));
                    }
                }
                notify.write_batch(said.into_iter().flatten().map(Notify));
            }
        }
    }
    hp.retain(|e, _| scavs.contains(*e));
    // They hold it against you a good while, and so does everybody of theirs who saw.
    for (side, at) in angry {
        for (_, mut s, tr, _) in &mut scavs {
            if !s.dead && s.side == side && tr.translation.distance(at) < 60.0 {
                s.riled = 600.0;
            }
        }
    }
}

// --- Sites --------------------------------------------------------------------------------------

/// Minding a site, or come to take it.
#[derive(Component)]
pub struct Minding {
    site: &'static str,
    attacker: bool,
}

/// Put out whoever's minding the sites near you, and count the ones who've gone down.
#[allow(clippy::too_many_arguments)]
fn watch(
    mut commands: Commands,
    time: Res<Time>,
    mut wait: Local<f32>,
    (assets, terrain, colliders): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>),
    place: crate::menu::Place,
    mut ties: ResMut<Ties>,
    mode: Res<UiMode>,
    players: Query<&Transform, With<Player>>,
    minding: Query<(Entity, &Minding, &Scav, &Transform)>,
    (scavs, friends): (Query<(&Scav, &Transform)>, Res<crate::coop::Friends>),
    mut rng: ResMut<WorldRng>,
    mut out: Local<HashMap<&'static str, u8>>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || crate::trailer::active() || *mode == UiMode::Menu {
        return;
    }
    *wait = 0.6;
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    for c in claims() {
        let far = c.frame.at.distance(me);
        let here = || minding.iter().filter(move |(_, m, ..)| m.site == c.name && !m.attacker);
        if far > 260.0 {
            if out.remove(c.name).is_some() {
                for (e, _, s, _) in here() {
                    if !s.dead {
                        commands.entity(e).despawn();
                    }
                }
            }
            continue;
        }
        let Some(h) = ties.sites.get(c.name).cloned() else { continue };
        let alive = here().filter(|(_, _, s, _)| !s.dead && s.side == h.by).count() as u8;
        let was = out.get(c.name).copied().unwrap_or(0);
        if alive < was {
            // Lost some.
            let left = h.guards.saturating_sub(was - alive);
            if let Some(h) = ties.sites.get_mut(c.name) {
                h.guards = left;
            }
            ties.rev += 1;
            out.insert(c.name, alive);
        } else if was == 0 && (!friends.falls_to_you(c.frame.at.extend(0.0).xzy(), me.extend(0.0).xzy()) || scavs.iter().any(|(s, t)| s.afar.is_some() && !s.dead && s.side == h.by && t.translation.xz().distance(c.frame.at) < 40.0)) {
            // A friend's game sees to this one.
        } else if alive < h.guards && far < 200.0 && place.stands(c.frame.at) {
            let reach = c.half.min_element().clamp(5.0, 14.0);
            if let Some(at) = crate::homes::room(c.frame.at, reach, me, &terrain, &colliders, &mut rng.0) {
                let e = spawn_for(&mut commands, &assets, &terrain, at, at, false, Role::Scav, h.by, None, None, &mut rng.0);
                commands.entity(e).insert(Minding { site: c.name, attacker: false });
                out.insert(c.name, alive + 1);
            }
        } else {
            out.insert(c.name, alive);
        }
    }
}

fn hour(t: f32) -> String {
    let m = (t.rem_euclid(1.0) * 24.0 * 60.0).round() as u32;
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}

/// Attacks on what you hold: somebody decides on one, comes, and it's fought or it's settled.
#[allow(clippy::too_many_arguments)]
fn mind_sites(
    mut commands: Commands,
    clock: Res<DayClock>,
    (assets, terrain, colliders): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>),
    place: crate::menu::Place,
    mut ties: ResMut<Ties>,
    mode: Res<UiMode>,
    players: Query<&Transform, With<Player>>,
    minding: Query<(Entity, &Minding, &Scav, &Transform)>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
    mut deeds: MessageWriter<crate::deeds::Deed>,
    mut was: Local<f32>,
) {
    let now = clock.now();
    // (A look about four times a second is plenty.)
    if *mode == UiMode::Menu || crate::trailer::active() || (now - *was).abs() < 0.0002 {
        return;
    }
    *was = now;
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    let rng = &mut rng.0;
    // One a day at most, and not in your first days with a banner up.
    let mine: Vec<String> = ties.yours().map(|(n, _)| n.clone()).collect();
    if !mine.is_empty() && ties.last_attack != clock.day && (0.42..0.8).contains(&clock.t) {
        ties.last_attack = clock.day;
        let chance = (0.25 + mine.len() as f32 * 0.07).min(0.7);
        let calm = |n: &String| ties.sites.get(n).is_some_and(|h| h.attack.is_none());
        let pick = &mine[rng.random_range(0..mine.len())];
        if rng.random::<f32>() < chance && calm(pick) {
            let who: Vec<Side> = Side::ALL.into_iter().filter(|s| ties.hostile(*s)).collect();
            let who = if who.is_empty() || rng.random::<f32>() < 0.3 { Side::Loose } else { who[rng.random_range(0..who.len())] };
            let due = now + rng.random_range(0.06..0.16);
            let many = rng.random_range(3..=5) + (mine.len() > 4) as u8;
            if let Some(h) = ties.sites.get_mut(pick) {
                h.attack = Some(Attack { who, due, many, on: false });
            }
            ties.rev += 1;
            notify.write(Notify(format!("Word comes in: {} are moving on {}. They'll be there about {}", who.name(), pick, hour(due))));
        }
    }
    for n in mine {
        let (Some(c), Some(h)) = (site(&n), ties.sites.get(&n).cloned()) else { continue };
        let Some(a) = h.attack else { continue };
        let far = c.frame.at.distance(me);
        let settle = |ties: &mut Ties, notify: &mut MessageWriter<Notify>, held: bool, lost: u8| {
            let theirs = Held { by: a.who, guards: a.many.min(4), since: now, attack: None };
            if held {
                if let Some(h) = ties.sites.get_mut(&n) {
                    (h.attack, h.guards) = (None, h.guards.saturating_sub(lost));
                }
                notify.write(Notify(format!("{n} held. {} have gone home", a.who.name())));
            } else {
                // Anybody posted there gets away.
                for b in ties.folk.values_mut().filter(|b| b.post.as_deref() == Some(n.as_str())) {
                    b.post = None;
                }
                if a.who == Side::Loose {
                    ties.sites.remove(&n);
                } else {
                    ties.sites.insert(n.clone(), theirs);
                }
                notify.write(Notify(format!("{n} is lost to {}", a.who.name())));
            }
            ties.rev += 1;
        };
        if a.on {
            let left = minding.iter().filter(|(_, m, s, _)| m.attacker && m.site == c.name && !s.dead).count();
            if left == 0 {
                settle(&mut ties, &mut notify, true, 0);
                deeds.write(crate::deeds::Deed::Held);
            } else if far > 300.0 || now > a.due + 0.12 {
                let held = far <= 300.0;
                for (e, m, s, _) in &minding {
                    if m.attacker && m.site == c.name && !s.dead {
                        commands.entity(e).despawn();
                    }
                }
                settle(&mut ties, &mut notify, held, 1);
            }
        } else if now >= a.due {
            if far < 190.0 && place.stands(c.frame.at) {
                // From the side away from you.
                let from = (c.frame.at - me).normalize_or(Vec2::X);
                let mut came = 0;
                for k in 0..a.many {
                    let p = c.frame.at + Vec2::from_angle((k as f32 - 1.5) * 0.12).rotate(from) * 75.0;
                    if let Some(at) = crate::homes::room(p, 9.0, me, &terrain, &colliders, rng) {
                        let to = c.frame.at.extend(at.y).xzy();
                        let e = spawn_for(&mut commands, &assets, &terrain, at, to, true, Role::Scav, a.who, None, None, rng);
                        commands.entity(e).insert(Minding { site: c.name, attacker: true });
                        came += 1;
                    }
                }
                if came > 0 {
                    if let Some(at) = ties.sites.get_mut(&n).and_then(|h| h.attack.as_mut()) {
                        at.on = true;
                    }
                    notify.write(Notify(format!("{} are at {n}!", a.who.name())));
                }
            } else {
                // You're not there: it's down to who is.
                let posted = ties.folk.values().filter(|b| b.post.as_deref() == Some(n.as_str())).count() as f32;
                let chance = (0.12 + h.guards as f32 * 0.17 + posted * 0.24 - (a.many as f32 - 3.0) * 0.06).clamp(0.05, 0.95);
                let held = rng.random::<f32>() < chance;
                settle(&mut ties, &mut notify, held, rng.random_range(0..=1));
            }
        }
    }
}

// --- Talking it over ----------------------------------------------------------------------------

/// Who or what the window is open on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over {
    Folk(usize),
    Banner(&'static str),
}

/// Something you can pick.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    /// Banners.
    Raise,
    Collect,
    Hire,
    Post(usize),
    Sign,
    /// People.
    Give,
    Ask,
    Come,
    Wait,
    Home,
    /// Move in at your base.
    Settle,
    /// Go out scavenging, and which kind (forays.rs).
    Forage(usize),
}

#[derive(Resource, Default)]
pub struct Parley {
    pub with: Option<Over>,
    /// What they last said.
    pub said: Option<String>,
    pub asked: usize,
    pub picks: Vec<(Pick, String, bool)>,
    pub rev: u32,
    /// What you've just picked.
    pub chose: Option<Pick>,
    /// The E that opened it is still down.
    armed: bool,
    shut: bool,
}

impl Parley {
    pub fn open(&mut self, with: Over) {
        *self = Parley { with: Some(with), rev: self.rev + 1, ..default() };
    }
}

/// E on a pole or on somebody.
fn approach(mut msgs: MessageReader<TalkTo>, poles: Query<&Pole>, folk: Query<&crate::folk::Folk>, parents: Query<&ChildOf>, mut parley: ResMut<Parley>, mut mode: ResMut<UiMode>) {
    for m in msgs.read() {
        if let Ok(p) = poles.get(m.0) {
            parley.open(Over::Banner(p.site));
            *mode = UiMode::Talk;
        } else if let Some(f) = folk.get(m.0).ok().or_else(|| folk.get(parents.get(m.0).ok()?.parent()).ok()) {
            parley.open(Over::Folk(f.0));
            *mode = UiMode::Talk;
        }
    }
}

#[derive(Component, Clone, Copy)]
struct PickBtn(usize);

/// Pay for something out of what you're carrying.
fn pay(inv: &mut Inventory, cost: &[(ItemId, u32)]) -> bool {
    if cost.iter().any(|(id, n)| carried(inv, *id) < *n) {
        return false;
    }
    let mut spill = Vec::new();
    for (id, n) in cost {
        crate::story::take(inv, *id, *n, &mut spill);
    }
    true
}

fn list(items: &[(ItemId, u32)]) -> String {
    items.iter().map(|(id, n)| format!("{n} x {}", id.def().name)).collect::<Vec<_>>().join(", ")
}

/// Days of supplies waiting at a site (three at most), and what's in them.
fn waiting(ties: &Ties, name: &str, now: f32) -> Vec<(ItemId, u32)> {
    let (Some(h), Some(c)) = (ties.sites.get(name), site(name).and_then(claim_of)) else { return Vec::new() };
    let days = (now - h.since).clamp(0.0, 3.0);
    let posted = ties.folk.values().any(|b| b.post.as_deref() == Some(name));
    let more = if posted || h.guards > 0 { 1.5 } else { 1.0 };
    yields(c).iter().map(|(id, n)| (*id, (*n as f32 * days * more).floor() as u32)).filter(|(_, n)| *n > 0).collect()
}

#[allow(clippy::too_many_arguments)]
fn answer(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    btns: Query<(&Interaction, &PickBtn), Changed<Interaction>>,
    mut parley: ResMut<Parley>,
    mut ties: ResMut<Ties>,
    mut inv: ResMut<Inventory>,
    mut mode: ResMut<UiMode>,
    clock: Res<DayClock>,
    players: Query<&Transform, With<Player>>,
    scavs: Query<(&Scav, &Transform), Without<Player>>,
    (mut notify, mut deeds): (MessageWriter<Notify>, MessageWriter<crate::deeds::Deed>),
    mut commands: Commands,
    mut journal: ResMut<crate::journal::Journal>,
) {
    let Some(with) = parley.with else { return };
    if parley.shut || *mode != UiMode::Talk {
        // (A frame after the key, so whatever else it does can't see it.)
        if *mode == UiMode::Talk {
            *mode = UiMode::Play;
        }
        parley.with = None;
        parley.rev += 1;
        return;
    }
    let now = clock.now();
    let me = players.single().map_or(Vec3::ZERO, |t| t.translation);
    // What can be done here, as things are.
    parley.picks = match with {
        Over::Folk(i) => crate::folk::picks(&ties, i, &inv),
        Over::Banner(name) => {
            let mut p = Vec::new();
            match ties.sites.get(name) {
                Some(h) if h.by == Side::Yours => {
                    let w = waiting(&ties, name, now);
                    p.push((Pick::Collect, if w.is_empty() { "Supplies: nothing yet, it takes a day".into() } else { format!("Take the supplies: {}", list(&w)) }, !w.is_empty()));
                    p.push((Pick::Hire, format!("Hire a guard: {} x {}   ({} of {HANDS} here)", hire(&ties), ItemId::Cash.def().name, h.guards), h.guards < HANDS && carried(&inv, ItemId::Cash) >= hire(&ties)));
                    match crate::folk::follower(&ties) {
                        Some(i) => p.push((Pick::Post(i), format!("Leave {} to hold it", crate::folk::PEOPLE[i].name), true)),
                        None => p.push((Pick::Sign, "Your name and banner".into(), true)),
                    }
                }
                other => {
                    let clear = !scavs.iter().any(|(s, t)| !s.dead && s.side != Side::Yours && (ties.hostile(s.side) || other.is_some_and(|h| h.by == s.side)) && t.translation.distance(me) < 60.0);
                    let paid = COST.iter().all(|(id, n)| carried(&inv, *id) >= *n);
                    let label = if clear { format!("Put your banner up: {}", list(&COST)) } else { "Put your banner up: not while there's anybody left to stop you".into() };
                    p.push((Pick::Raise, label, clear && paid));
                }
            }
            p
        }
    };
    if !parley.armed {
        parley.armed = !binds.pressed(&keys, crate::settings::Action::Interact);
        return;
    }
    let mut pick = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].iter().position(|k| keys.just_pressed(*k));
    for (i, b) in &btns {
        if *i == Interaction::Pressed {
            pick = Some(b.0);
        }
    }
    if keys.just_pressed(KeyCode::Escape) || binds.just_pressed(&keys, crate::settings::Action::Interact) || pick == Some(9) {
        parley.shut = true;
        return;
    }
    let Some((pick, _, true)) = pick.and_then(|i| parley.picks.get(i).cloned()) else { return };
    parley.chose = Some(pick);
    parley.rev += 1;
    ties.rev += 1;
    let mut spill = Vec::new();
    match (with, pick) {
        (Over::Folk(i), pick) => {
            let said = crate::folk::choose(&mut ties, i, pick, &mut inv, &mut spill, &clock, parley.asked, &mut notify, &mut deeds);
            if pick == Pick::Ask {
                parley.asked += 1;
            }
            parley.said = Some(said);
            if matches!(pick, Pick::Come | Pick::Home | Pick::Wait | Pick::Settle | Pick::Forage(_)) {
                parley.shut = true;
            }
        }
        (Over::Banner(name), Pick::Raise) => {
            if pay(&mut inv, &COST) {
                if let Some(h) = ties.sites.get(name).cloned() {
                    let said = ties.shift(h.by, -20.0);
                    notify.write_batch(said.map(Notify));
                }
                ties.sites.insert(name.to_string(), Held { by: Side::Yours, guards: 0, since: now, attack: None });
                deeds.write(crate::deeds::Deed::Claimed);
                notify.write(Notify(format!("{name} is yours")));
                if ties.last_attack == 0 {
                    // A day or two's peace to begin with.
                    ties.last_attack = clock.day;
                }
                if !std::mem::replace(&mut ties.founded, true) {
                    notify.write(Notify("You've something to call your own now. Give it a name".into()));
                    journal.open_at(crate::journal::Tab::Factions);
                    parley.with = None;
                    *mode = UiMode::Journal;
                } else {
                    parley.shut = true;
                }
            }
        }
        (Over::Banner(name), Pick::Collect) => {
            for (id, n) in waiting(&ties, name, now) {
                spill.extend(crate::story::give(&mut inv, id, n));
            }
            if let Some(h) = ties.sites.get_mut(name) {
                h.since = now;
            }
            parley.said = Some("You load up what's been put by.".into());
        }
        (Over::Banner(name), Pick::Hire) => {
            if pay(&mut inv, &[(ItemId::Cash, hire(&ties))]) {
                if let Some(h) = ties.sites.get_mut(name) {
                    h.guards += 1;
                }
                parley.said = Some("Somebody will be along to stand guard.".into());
            }
        }
        (Over::Banner(name), Pick::Post(i)) => {
            crate::folk::post(&mut ties, i, name);
            notify.write(Notify(format!("{} will hold {name}", crate::folk::PEOPLE[i].name)));
        }
        (Over::Banner(_), Pick::Sign) => {
            journal.open_at(crate::journal::Tab::Factions);
            parley.with = None;
            *mode = UiMode::Journal;
        }
        _ => {}
    }
    crate::story::drop_spill(&mut commands, me, spill, &mut notify);
}

#[derive(Component)]
struct ParleyRoot;

fn panel(mut commands: Commands, binds: Res<crate::settings::Binds>, parley: Res<Parley>, ties: Res<Ties>, (mut images, mut crests): (ResMut<Assets<Image>>, ResMut<Crests>), roots: Query<Entity, With<ParleyRoot>>, mut last: Local<(u32, Vec<(Pick, String, bool)>)>) {
    if last.0 == parley.rev && last.1 == parley.picks {
        return;
    }
    *last = (parley.rev, parley.picks.clone());
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(with) = parley.with else { return };
    let (over, title, text, crest) = match with {
        Over::Folk(i) => {
            let (over, title, text) = crate::folk::words(&ties, i, parley.said.as_deref());
            (over, title, text, None)
        }
        Over::Banner(name) => {
            let c = site(name).and_then(claim_of).map_or("", |c| c.about());
            let gives = site(name).and_then(claim_of).map(|c| list(yields(c))).unwrap_or_default();
            let by = ties.sites.get(name).map(|h| h.by);
            let over = match by {
                Some(s) => format!("HELD BY {}", ties.name_for(s).to_uppercase()),
                None => "NOBODY'S".into(),
            };
            let text = parley.said.clone().unwrap_or_else(|| format!("{c}\nWorth, every day: {gives}. Half as much again with somebody minding it."));
            (over, name.to_uppercase(), text, by.map(|s| crests.get(&mut images, ties.emblem_of(s))))
        }
    };
    commands
        .spawn((
            ParleyRoot,
            crate::menu::KeepShown,
            GlobalZIndex(30),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::End, padding: UiRect::bottom(px(90)), ..default() },
            BackgroundGradient::from(LinearGradient::to_top(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.75), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.0), 60.0)])),
        ))
        .with_children(|r| {
            r.spawn((Node { width: px(780), column_gap: px(24), padding: UiRect::all(px(26)), border: UiRect::left(px(3)), ..default() }, BorderColor::all(GOLD), BackgroundColor(Color::srgba(0.03, 0.035, 0.03, 0.92)))).with_children(|r| {
                if let Some(img) = crest {
                    r.spawn((ImageNode::new(img), Node { width: px(150), height: px(100), flex_shrink: 0.0, ..default() }));
                }
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(8), flex_grow: 1.0, flex_shrink: 1.0, ..default() }).with_children(|p| {
                    p.spawn((Text::new(over), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
                    p.spawn((Text::new(title), fonts::title(40.0), LetterSpacing::Px(2.0), TextColor(INK)));
                    p.spawn((Text::new(text), fonts::regular(18.0), TextColor(INK.with_alpha(0.9)), Node { margin: UiRect::bottom(px(8)), ..default() }));
                    for (i, (_, label, ok)) in parley.picks.iter().enumerate() {
                        line(p, PickBtn(i), &format!("{}", i + 1), label, *ok);
                    }
                    line(p, PickBtn(9), &binds.name(crate::settings::Action::Interact), "Leave it there", true);
                });
            });
        });
}

/// A row you can click, with its key.
fn line(p: &mut ChildSpawnerCommands, b: impl Bundle, key: &str, label: &str, ok: bool) {
    p.spawn((b, Interaction::default(), bevy::ui::FocusPolicy::Block, Node { column_gap: px(12), align_items: AlignItems::Center, padding: UiRect::axes(px(10), px(6)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if ok { 0.055 } else { 0.02 })))).with_children(|r| {
        r.spawn((Node { min_width: px(24), height: px(24), padding: UiRect::horizontal(px(4)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() }, BorderColor::all(if ok { GOLD } else { DIM.with_alpha(0.3) }))).with_child((Text::new(key), fonts::regular(14.0), TextColor(if ok { GOLD } else { DIM.with_alpha(0.4) })));
        r.spawn((Text::new(label), fonts::regular(17.0), TextColor(if ok { INK } else { DIM.with_alpha(0.45) })));
    });
}

// --- In the journal -----------------------------------------------------------------------------

#[derive(Component, Clone, Copy)]
enum FBtn {
    Name,
    Emblem(i8),
    Colour(u8),
}

/// You're typing a name.
#[derive(Resource, Default)]
pub struct Naming(pub Option<String>);

fn faction_clicks(q: Query<(&Interaction, &FBtn), Changed<Interaction>>, mut ties: ResMut<Ties>, mut naming: ResMut<Naming>, mut j: ResMut<crate::journal::Journal>) {
    for (i, b) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *b {
            FBtn::Name => naming.0 = Some(ties.name.clone()),
            FBtn::Emblem(e) => ties.emblem = e as u8 % EMBLEMS.len() as u8,
            FBtn::Colour(c) => ties.colour = c,
        }
        ties.rev += 1;
        j.stale();
    }
}

/// As long as a faction's name can be.
const LETTERS: usize = 26;

fn type_name(mut typed: MessageReader<KeyboardInput>, mut naming: ResMut<Naming>, mut ties: ResMut<Ties>, mode: Res<UiMode>, mut j: ResMut<crate::journal::Journal>) {
    use bevy::input::keyboard::Key;
    if naming.0.is_none() {
        typed.clear();
        return;
    }
    let mut done = *mode != UiMode::Journal;
    for k in typed.read().filter(|k| k.state.is_pressed()) {
        let Some(name) = &mut naming.0 else { break };
        match &k.logical_key {
            Key::Enter | Key::Escape => done = true,
            Key::Backspace => {
                name.pop();
            }
            Key::Space if !name.is_empty() && !name.ends_with(' ') && name.chars().count() < LETTERS => name.push(' '),
            Key::Character(c) => name.extend(c.chars().filter(|c| c.is_alphanumeric() || "'-.&".contains(*c)).take(LETTERS.saturating_sub(name.chars().count()))),
            _ => continue,
        }
        j.stale();
    }
    if done {
        if let Some(n) = naming.0.take().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
            ties.name = n;
            ties.rev += 1;
        }
        j.stale();
    }
}

/// How a side treats you, in a word.
pub fn regard(v: f32) -> (&'static str, Color) {
    match v {
        v if v <= -60.0 => ("Want you dead", BAD),
        v if v <= HOSTILE => ("Hostile", BAD),
        v if v < 0.0 => ("Wary", GOLD),
        v if v < 15.0 => ("Indifferent", DIM),
        v if v < FRIENDLY => ("Warming to you", INK),
        v if v < 70.0 => ("Friendly", GOOD),
        _ => ("One of their own", GOOD),
    }
}

/// The FACTIONS page: who thinks what of you on the left, and what's yours on the right.
pub fn page(root: &mut ChildSpawnerCommands, ties: &Ties, naming: &Naming, images: &mut Assets<Image>, crests: &mut Crests, now: f32) {
    let column = |w: f32| Node { width: px(w), flex_direction: FlexDirection::Column, row_gap: px(7), ..default() };
    root.spawn(Node { column_gap: px(44), flex_grow: 1.0, ..default() }).with_children(|r| {
        r.spawn(column(800.0)).with_children(|c| {
            for s in Side::ALL {
                let v = ties.of(s);
                let (word, tint) = regard(v);
                let foes: Vec<&str> = Side::ALL.into_iter().filter(|o| o.feuds(s)).map(|o| o.name().trim_start_matches("The ")).collect();
                let sites = ties.sites.values().filter(|h| h.by == s).count();
                c.spawn((Node { column_gap: px(16), padding: UiRect::all(px(9)), align_items: AlignItems::Center, border: UiRect::left(px(2)), ..default() }, BorderColor::all(tint), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)))).with_children(|r| {
                    r.spawn((ImageNode::new(crests.get(images, ties.emblem_of(s))), Node { width: px(96), height: px(64), flex_shrink: 0.0, ..default() }));
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), width: px(480), flex_shrink: 0.0, ..default() }).with_children(|t| {
                        t.spawn((Text::new(s.name().to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(INK)));
                        t.spawn((Text::new(s.about()), fonts::regular(13.0), TextColor(INK.with_alpha(0.75))));
                        let held = match sites {
                            0 => String::new(),
                            1 => "  Holds one site.".to_string(),
                            n => format!("  Holds {n} sites."),
                        };
                        t.spawn((Text::new(format!("At war with {}.{held}", foes.join(", "))), fonts::regular(12.0), TextColor(DIM)));
                    });
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), flex_grow: 1.0, ..default() }).with_children(|t| {
                        t.spawn((Text::new(word), fonts::regular(15.0), TextColor(tint)));
                        // From -100 on the left to 100 on the right.
                        t.spawn((Node { width: px(150), height: px(6), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)))).with_children(|b| {
                            let (a, z) = if v < 0.0 { ((v + 100.0) * 0.5, 50.0) } else { (50.0, 50.0 + v * 0.5) };
                            b.spawn((Node { position_type: PositionType::Absolute, left: percent(a), width: percent(z - a), height: percent(100), ..default() }, BackgroundColor(tint)));
                            b.spawn((Node { position_type: PositionType::Absolute, left: percent((HOSTILE + 100.0) * 0.5), width: px(1), top: px(-3), height: px(12), ..default() }, BackgroundColor(INK.with_alpha(0.5))));
                        });
                        t.spawn((Text::new(format!("{v:+.0}")), fonts::regular(12.0), TextColor(DIM)));
                    });
                });
            }
        });
        r.spawn(Node { flex_grow: 1.0, ..column(560.0) }).with_children(|c| {
            c.spawn(Node { column_gap: px(18), align_items: AlignItems::Center, ..default() }).with_children(|h| {
                h.spawn((ImageNode::new(crests.get(images, ties.emblem_of(Side::Yours))), Node { width: px(168), height: px(112), ..default() }));
                h.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|t| {
                    t.spawn((Text::new(if ties.founded { "YOUR FACTION" } else { "PUT A BANNER UP TO FOUND IT" }), fonts::with(&fonts::TITLE_MEDIUM, 14.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
                    let typing = naming.0.as_ref();
                    t.spawn((FBtn::Name, Interaction::default(), bevy::ui::FocusPolicy::Block, Node { padding: UiRect::axes(px(8), px(2)), border: UiRect::bottom(px(1)), min_width: px(300), ..default() }, BorderColor::all(if typing.is_some() { GOLD } else { DIM.with_alpha(0.3) })))
                        .with_child((Text::new(typing.map_or(ties.name.to_uppercase(), |n| format!("{}_", n.to_uppercase()))), fonts::title(30.0), LetterSpacing::Px(1.0), TextColor(INK)));
                    t.spawn((Text::new(if typing.is_some() { "Type a name, then Enter" } else { "Click the name to change it" }), fonts::regular(12.0), TextColor(DIM)));
                });
            });
            c.spawn(Node { column_gap: px(6), margin: UiRect::top(px(4)), ..default() }).with_children(|r| {
                for (i, (_, k)) in EMBLEMS.iter().enumerate() {
                    let on = i as u8 == ties.emblem;
                    let img = crests.get(images, (*k, ties.emblem_of(Side::Yours).1));
                    r.spawn((FBtn::Emblem(i as i8), Interaction::default(), bevy::ui::FocusPolicy::Block, Node { border: UiRect::all(px(2)), ..default() }, BorderColor::all(if on { GOLD } else { Color::NONE }))).with_child((ImageNode::new(img), Node { width: px(60), height: px(40), ..default() }));
                }
            });
            c.spawn(Node { column_gap: px(6), ..default() }).with_children(|r| {
                for (i, (_, col)) in COLOURS.iter().enumerate() {
                    r.spawn((FBtn::Colour(i as u8), Interaction::default(), bevy::ui::FocusPolicy::Block, Node { width: px(64), height: px(22), border: UiRect::all(px(2)), ..default() }, BorderColor::all(if i as u8 == ties.colour { GOLD } else { DIM.with_alpha(0.2) }), BackgroundColor(*col)));
                }
            });
            let head = |c: &mut ChildSpawnerCommands, t: String| {
                c.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(3.0), TextColor(GOLD), Node { margin: UiRect::top(px(12)), ..default() }));
            };
            let row = |c: &mut ChildSpawnerCommands, a: String, b: String, tint: Color| {
                c.spawn((Node { column_gap: px(12), padding: UiRect::axes(px(8), px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)))).with_children(|r| {
                    r.spawn((Text::new(a), fonts::regular(14.0), TextColor(INK), Node { width: px(190), flex_shrink: 0.0, ..default() }));
                    r.spawn((Text::new(b), fonts::regular(13.0), TextColor(tint)));
                });
            };
            let mine: Vec<_> = ties.yours().collect();
            head(c, format!("GROUND  {}", mine.len()));
            if mine.is_empty() {
                c.spawn((Text::new(format!("Flagpoles stand at {} sites round the map, marked on it. Clear one, bring {}, and it's yours: supplies every day, and nobody hostile moving in.", claims().count(), list(&COST))), fonts::regular(14.0), TextColor(DIM)));
            }
            for (n, h) in mine.iter().take(9) {
                let days = (now - h.since).clamp(0.0, 3.0);
                let (state, tint) = match h.attack {
                    Some(a) => (format!("{} due at {}", a.who.name(), hour(a.due)), BAD),
                    None => (format!("{} on guard, {}", h.guards as usize + ties.folk.values().filter(|b| b.post.as_ref() == Some(n)).count(), if days >= 1.0 { "supplies waiting" } else { "quiet" }), DIM),
                };
                row(c, n.to_string(), state, tint);
            }
            let lands = ties.lands();
            if !lands.is_empty() {
                c.spawn((Text::new(format!("You hold the most ground in {}: everybody's prices are better for it.", lands.join(" and "))), fonts::regular(13.0), TextColor(GOOD)));
            }
            let met: Vec<_> = crate::folk::PEOPLE.iter().enumerate().filter_map(|(i, p)| Some((i, p, ties.folk.get(p.id)?))).collect();
            head(c, format!("PEOPLE  {} of {}", met.iter().filter(|m| m.2.friend).count(), crate::folk::PEOPLE.len()));
            if met.is_empty() {
                c.spawn((Text::new("There are people out there worth knowing. Find out what they need, and they'll come with you."), fonts::regular(14.0), TextColor(DIM)));
            }
            for (_, p, b) in met.iter().take(12) {
                row(c, p.name.to_string(), crate::folk::whereabouts(p, b, now), if b.friend { INK.with_alpha(0.85) } else { DIM });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_country_has_its_own_people_and_somewhere_to_hold() {
        let holds: Vec<Side> = REGION.lands.iter().map(|l| of_home(l.at, true)).collect();
        for s in Side::ALL {
            assert!(holds.contains(&s), "{s:?} hold nothing");
        }
        for l in &REGION.lands {
            assert!(REGION.places[l.places.clone()].iter().filter(|p| claim_of(p).is_some()).count() >= 4, "{} has nowhere to hold", l.name);
        }
        let mut names: Vec<&str> = claims().map(|p| p.name).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "two sites with one name");
    }

    #[test]
    fn quarrels_go_both_ways_and_nobody_fights_their_own() {
        let t = Ties::default();
        for a in Side::ALL {
            assert!(!t.at_war(a, a));
            for b in Side::ALL {
                assert_eq!(t.at_war(a, b), t.at_war(b, a));
            }
            assert_eq!(t.at_war(Side::Yours, a), t.hostile(a));
        }
        assert!(t.at_war(Side::Yours, Side::Loose) && !t.at_war(Side::Yours, Side::Yours));
    }

    #[test]
    fn standing_moves_and_says_so() {
        let mut t = Ties::default();
        assert!(!t.hostile(Side::Union));
        assert!(t.shift(Side::Union, -10.0).is_none());
        assert!(t.shift(Side::Union, -20.0).is_some_and(|s| s.contains("on sight")));
        assert!(t.hostile(Side::Union));
        assert!(t.shift(Side::Union, 200.0).is_some());
        assert_eq!(t.of(Side::Union), 100.0);
        // Nothing makes a friend of a scav.
        t.shift(Side::Loose, 500.0);
        assert!(t.hostile(Side::Loose));
    }

    #[test]
    fn it_all_comes_back_from_a_save() {
        let mut t = Ties { name: "Night Shift".into(), emblem: 3, founded: true, ..default() };
        t.shift(Side::Fen, 40.0);
        let c = claims().next().unwrap().name;
        t.sites.insert(c.into(), Held { by: Side::Yours, guards: 2, since: 3.5, attack: Some(Attack { who: Side::Tide, due: 4.0, many: 4, on: false }) });
        t.folk.insert(crate::folk::PEOPLE[0].id.into(), crate::folk::Bond { friend: true, ..default() });
        let back: Ties = ron::from_str(&ron::to_string(&t).unwrap()).unwrap();
        assert_eq!((back.name.as_str(), back.emblem, back.of(Side::Fen)), ("Night Shift", 3, 40.0));
        assert_eq!(back.sites, t.sites);
        assert!(back.folk[crate::folk::PEOPLE[0].id].friend);
    }

    #[test]
    fn supplies_pile_up_for_three_days_and_no_more() {
        let mut t = Ties::default();
        let c = claims().next().unwrap().name;
        t.sites.insert(c.into(), Held { by: Side::Yours, guards: 0, since: 1.0, attack: None });
        assert!(waiting(&t, c, 1.0).is_empty());
        assert_eq!(waiting(&t, c, 9.0), waiting(&t, c, 4.0));
        let alone = waiting(&t, c, 2.0)[0].1;
        t.sites.get_mut(c).unwrap().guards = 1;
        assert!(waiting(&t, c, 2.0)[0].1 > alone);
    }

    /// Every flag has something on it, and none the same as another.
    #[test]
    fn every_flag_is_its_own() {
        let mut seen = Vec::new();
        for k in 0..15u8 {
            let c = Side::ALL.into_iter().find(|s| s.emblem() == k).map_or(COLOURS[k as usize % 8].1, |s| s.colour());
            let mut bits = Vec::new();
            for y in 0..40 {
                for x in 0..40 {
                    bits.push(crate::flag::drawn(k, Vec2::new(x as f32, y as f32) / 20.0 - 0.975));
                }
            }
            let on = bits.iter().filter(|b| **b).count();
            assert!((150..1100).contains(&on), "flag {k}: {on}");
            assert!(!seen.contains(&bits));
            seen.push(bits);
            // It's all there but for the holes and the ragged end.
            let art = crate::flag::picture(k, rgb(c), 192);
            let gone = art.chunks(4).filter(|p| p[3] == 0).count();
            assert_eq!(art.len(), 192 * 128 * 4);
            assert!((50..192 * 128 / 12).contains(&gone), "flag {k}: {gone} gone");
        }
        let [a, b] = crate::flag::flown(3, Vec3::splat(0.3), 192);
        let whole: usize = (0..crate::flag::levels(192)).map(|l| (192usize >> l).max(1) * (128usize >> l).max(1) * 4).sum();
        assert_eq!((a.len(), b.len()), (whole, whole));
    }
}
