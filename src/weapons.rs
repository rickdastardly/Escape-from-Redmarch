//! Weapons and tools held in first person: view models, handling and recoil, magazines, reloads,
//! stoppages, melee harvesting, and the visual effects that go with them. Bullets themselves fly
//! in ballistics.rs.

use crate::{
    audio::{Sfx, SfxKind},
    Notify, UiMode, WorldRng,
    ai::{Scav, hit_scav},
    deeds::Deed,
    mags,
    items::{Inventory, Item, ItemId},
    health::Body,
    physics::{Colliders, ray_body},
    player::{Player, PlayerCamera, Vitals},
    rig::{self, Hold, Motion, Rig},
    sky::ExposureState,
    terrain::Terrain,
    world::{ResourceNode, WorldAssets, harvest_hit},
};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use rand::Rng;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HandKind {
    Empty,
    /// The modular AKM (guns.rs).
    Rifle,
    /// The P38 service pistol.
    Pistol,
    Hatchet,
    Pickaxe,
    // The downloaded guns (arsenal.rs).
    Ak74m,
    Aks74u,
    Mr133,
    Vss,
    Makarov,
    Slr,
    // Made out of two of those (tools/build_family.py).
    Rpk74,
    Saiga12,
    Vityaz,
    M4,
    L85,
    No4,
    Mp5,
    Sterling,
    M1911,
    Stechkin,
    /// One of the newer ones, by its place in armoury.rs.
    Made(u8),
}

impl HandKind {
    pub fn from_item(id: ItemId) -> Self {
        match id {
            ItemId::Rifle => HandKind::Rifle,
            ItemId::Pistol => HandKind::Pistol,
            ItemId::Hatchet => HandKind::Hatchet,
            ItemId::Pickaxe => HandKind::Pickaxe,
            ItemId::Ak74m => HandKind::Ak74m,
            ItemId::Aks74u => HandKind::Aks74u,
            ItemId::Mr133 => HandKind::Mr133,
            ItemId::Vss => HandKind::Vss,
            ItemId::Slr => HandKind::Slr,
            ItemId::Makarov => HandKind::Makarov,
            ItemId::Rpk74 => HandKind::Rpk74,
            ItemId::Saiga12 => HandKind::Saiga12,
            ItemId::Vityaz => HandKind::Vityaz,
            ItemId::L85 => HandKind::L85,
            ItemId::Stechkin => HandKind::Stechkin,
            id => crate::armoury::find(id).map_or(HandKind::Empty, |g| g.kind),
        }
    }
    pub fn is_gun(self) -> bool {
        !matches!(self, HandKind::Empty | HandKind::Hatchet | HandKind::Pickaxe)
    }
    pub fn is_handgun(self) -> bool {
        match self {
            HandKind::Made(_) => crate::armoury::of(self).is_some_and(|g| g.pistol()),
            _ => matches!(self, HandKind::Pistol | HandKind::Makarov | HandKind::Stechkin | HandKind::M1911),
        }
    }
    /// The older gun a newer one is most like, for whatever goes by what sort of gun it is.
    pub fn like(self) -> Self {
        match self {
            HandKind::Made(_) => crate::armoury::of(self).map_or(self, |g| g.like),
            k => k,
        }
    }
    fn action(self) -> crate::armoury::Action {
        crate::armoury::of(self).map_or(if self == HandKind::Mr133 { crate::armoury::Action::Pump } else { crate::armoury::Action::Itself }, |g| g.action)
    }
    /// Worked by its fore-end after each shot.
    pub fn pump(self) -> bool {
        self.action() == crate::armoury::Action::Pump
    }
    /// Worked by its bolt.
    pub fn bolt(self) -> bool {
        self.action() == crate::armoury::Action::Bolt
    }
    /// Opened like a door.
    pub fn breaks(self) -> bool {
        self.action() == crate::armoury::Action::Break
    }
    /// Fed by hand and not by magazine: shell by shell, or a clip at a time.
    pub fn loose(self) -> bool {
        self == HandKind::Mr133 || crate::armoury::of(self).is_some_and(|g| g.loose())
    }
    /// How many rounds go in at a push.
    pub fn clip(self) -> u16 {
        crate::armoury::of(self).map_or(1, |g| if let crate::armoury::Feed::Top { clip, .. } = g.feed { clip } else { 1 })
    }
}

/// How a gun handles. What its bullets do is the round's business (ballistics.rs).
#[derive(Clone, Copy)]
pub struct GunStats {
    pub interval: f32,
    /// Share of the round's full speed this barrel gives it.
    pub barrel: f32,
    /// Cone of fire in degrees: from the hip, and what the barrel itself is good for.
    pub spread_hip: f32,
    pub spread: f32,
    /// Muzzle climb per shot, how far it pulls to the right, and how much it wanders, degrees.
    pub rise: f32,
    pub drift: f32,
    pub wander: f32,
    /// A magazine change, or for a tube-fed shotgun the time to start loading.
    pub reload: f32,
    pub ads_fov: f32,
    /// Ergonomics, 0 to 100: how readily it does what you want. Everything about how it handles in
    /// your hands (rig.rs) comes from this.
    pub ergo: f32,
    /// Seconds to bring the sights up (from `ergo`).
    pub ads_time: f32,
    /// What a shot does to you: how far the butt comes back, metres, and how far the muzzle jumps
    /// before it settles, degrees.
    pub shove: f32,
    pub flip: f32,
    /// Has a full-auto setting (B switches).
    pub auto: bool,
    /// Cone of a shotgun's pattern, degrees.
    pub pellet_spread: f32,
    /// Tube-fed: seconds per shell loaded.
    pub per_shell: f32,
    /// Eye to muzzle, metres: walls closer than this push the gun up.
    pub length: f32,
    /// How ponderous it is to swing: 1 is a full rifle (from `ergo`).
    pub heft: f32,
    /// How far off a shot is heard, metres.
    pub loud: f32,
    /// Distances the sights can be set to.
    pub zeros: &'static [f32],
}

pub const RIFLE_ZEROS: &[f32] = &[50.0, 100.0, 200.0, 300.0, 400.0];
pub const SMG_ZEROS: &[f32] = &[25.0, 50.0, 100.0];

pub const BASE: GunStats = GunStats {
    interval: 0.14, barrel: 1.0, spread_hip: 1.9, spread: 0.14, rise: 1.35, drift: 0.1, wander: 0.35, reload: 1.8, ads_fov: 60.0, ergo: 86.0, ads_time: 0.17, shove: 0.016, flip: 3.6, auto: false,
    pellet_spread: 0.0, per_shell: 0.0, length: 0.55, heft: 0.525, loud: 95.0, zeros: &[25.0],
};

pub fn gun(kind: HandKind) -> GunStats {
    handled(match kind {
        k if let Some(g) = crate::armoury::of(k) => g.stats,
        // AKM, 7.62x39, 600 rpm: hits hard, climbs hard.
        HandKind::Rifle => GunStats { interval: 0.1, spread_hip: 2.4, spread: 0.06, rise: 0.82, drift: 0.16, wander: 0.26, reload: 2.7, ads_fov: 50.0, ergo: 50.0, shove: 0.024, flip: 1.35, auto: true, length: 0.86, loud: 130.0, zeros: RIFLE_ZEROS, ..BASE },
        // AK-74M, 5.45x39, 650 rpm: less punch than 7.62 but much softer recoil.
        HandKind::Ak74m => GunStats { interval: 0.092, spread_hip: 2.2, spread: 0.045, rise: 0.48, drift: 0.09, wander: 0.18, reload: 2.6, ads_fov: 50.0, ergo: 54.0, shove: 0.015, flip: 0.8, auto: true, length: 0.9, loud: 125.0, zeros: RIFLE_ZEROS, ..BASE },
        // AKS-74U, 700 rpm, short barrel: quick to swing, looser and jumpier.
        HandKind::Aks74u => GunStats { interval: 0.086, barrel: 0.835, spread_hip: 2.0, spread: 0.1, rise: 0.6, drift: 0.12, wander: 0.3, reload: 2.4, ads_fov: 54.0, ergo: 70.0, shove: 0.019, flip: 1.1, auto: true, length: 0.74, loud: 130.0, zeros: RIFLE_ZEROS, ..BASE },
        // VSS, 9x39 subsonic, 900 rpm on auto with a 10-round magazine, silenced as built.
        HandKind::Vss => GunStats { interval: 0.067, spread_hip: 2.1, spread: 0.05, rise: 0.58, drift: 0.08, wander: 0.24, reload: 2.3, ads_fov: 48.0, ergo: 60.0, shove: 0.018, flip: 0.95, auto: true, length: 0.82, loud: 30.0, zeros: RIFLE_ZEROS, ..BASE },
        // L1A1, 7.62x51, one shot a pull: reaches far, kicks hard, long and slow to swing.
        HandKind::Slr => GunStats { interval: 0.15, spread_hip: 2.7, spread: 0.032, rise: 1.75, drift: 0.24, wander: 0.4, reload: 2.9, ads_fov: 47.0, ergo: 38.0, shove: 0.036, flip: 2.3, length: 1.08, loud: 150.0, zeros: RIFLE_ZEROS, ..BASE },
        // MR-133 pump.
        HandKind::Mr133 => GunStats { interval: 0.85, spread_hip: 1.4, spread: 0.2, rise: 3.3, drift: 0.3, wander: 0.7, reload: 0.4, ads_fov: 58.0, ergo: 48.0, shove: 0.05, flip: 3.8, pellet_spread: 2.2, per_shell: 0.55, length: 1.05, loud: 130.0, ..BASE },
        // PM, 9x18.
        HandKind::Makarov => GunStats { interval: 0.13, spread: 0.18, rise: 1.15, reload: 1.7, ergo: 90.0, shove: 0.014, flip: 3.2, ..BASE },
        // RPK-74, 600 rpm from a long heavy barrel: slow to bring up, and then it stays there.
        HandKind::Rpk74 => GunStats { interval: 0.1, barrel: 1.06, spread_hip: 3.0, spread: 0.036, rise: 0.34, drift: 0.07, wander: 0.14, reload: 3.3, ads_fov: 48.0, ergo: 30.0, shove: 0.012, flip: 0.55, auto: true, length: 1.06, loud: 135.0, zeros: RIFLE_ZEROS, ..BASE },
        // Saiga-12: every pull's a shell, and every shell lifts it further.
        HandKind::Saiga12 => GunStats { interval: 0.2, spread_hip: 1.7, spread: 0.22, rise: 3.0, drift: 0.42, wander: 0.8, reload: 2.9, ads_fov: 57.0, ergo: 44.0, shove: 0.046, flip: 3.2, pellet_spread: 2.5, length: 0.95, loud: 135.0, ..BASE },
        // PP-19-01, 9x19, 750 rpm.
        HandKind::Vityaz => GunStats { interval: 0.08, barrel: 1.12, spread_hip: 1.5, spread: 0.11, rise: 0.32, drift: 0.07, wander: 0.17, reload: 2.2, ads_fov: 55.0, ergo: 78.0, shove: 0.010, flip: 0.6, auto: true, length: 0.76, loud: 100.0, zeros: SMG_ZEROS, ..BASE },
        // L85A2, 5.56x45, 650 rpm: a lot of weight close to you, so slow up and hardly moving after.
        HandKind::L85 => GunStats { interval: 0.0923, spread_hip: 1.7, spread: 0.030, rise: 0.40, drift: 0.06, wander: 0.18, reload: 2.7, ads_fov: 48.0, ergo: 56.0, shove: 0.013, flip: 0.7, auto: true, length: 0.80, loud: 128.0, zeros: RIFLE_ZEROS, ..BASE },
        // APS, 9x18, 750 rpm if you let it.
        HandKind::Stechkin => GunStats { interval: 0.08, barrel: 1.07, spread_hip: 2.0, spread: 0.15, rise: 0.92, drift: 0.2, wander: 0.5, reload: 1.8, ergo: 80.0, shove: 0.012, flip: 2.4, auto: true, ..BASE },
        // P38 service pistol, 9x19.
        _ => BASE,
    })
}

/// Works out what follows from a gun's ergonomics.
fn handled(g: GunStats) -> GunStats {
    GunStats { ads_time: rig::sights_up(g.ergo), heft: rig::heft(g.ergo), ..g }
}

/// Points of ergonomics a part is worth, from how much it changes the handling.
pub fn ergo_points(handling: f32) -> f32 {
    (handling - 1.0) * 65.0
}

/// Whether a gun has a full-auto setting.
pub fn can_auto(id: ItemId) -> bool {
    let k = HandKind::from_item(id);
    k.is_gun() && gun(k).auto
}

/// A gun with its parts fitted and its wear counted.
pub fn stats_of(it: &Item) -> Option<GunStats> {
    let kind = HandKind::from_item(it.id);
    if !kind.is_gun() {
        return None;
    }
    let g = gun(kind);
    let f = crate::guns::fit(it);
    // A shot-out barrel throws wide.
    let worn = 1.0 + (0.9 - it.condition).max(0.0) * 1.6;
    Some(handled(GunStats {
        ergo: (g.ergo + ergo_points(f.handling)).clamp(5.0, 100.0),
        shove: g.shove * (0.5 + 0.5 * f.rise),
        flip: g.flip * f.rise,
        spread: g.spread * f.spread * worn,
        spread_hip: g.spread_hip * f.hip,
        rise: g.rise * f.rise,
        drift: g.drift * f.side,
        wander: g.wander * f.side,
        barrel: g.barrel * f.speed,
        reload: g.reload * f.reload,
        length: g.length + f.length,
        loud: g.loud * f.loud,
        pellet_spread: g.pellet_spread * f.pattern,
        ..g
    }))
}

/// How likely a worn gun is to jam on any one shot. Nothing to speak of above 80%.
pub fn jam_chance(condition: f32) -> f32 {
    (0.8 - condition).max(0.0).powi(2) * 0.055
}

/// How much one shot wears a gun.
const SHOT_WEAR: f32 = 0.00035;

#[derive(Resource)]
pub struct Hands {
    pub kind: HandKind,
    pub auto: bool,
    pub ads: f32,
    pub cooldown: f32,
    pub reload: Option<f32>,
    pub swing: Option<(f32, bool)>,
    /// Counts down from 1 as the action cycles after a shot.
    pub kick: f32,
    /// Where the gun has got to on its springs (rig.rs).
    pub rig: Rig,
    pub raise: f32,
    /// What you've just let go of, and how far down it still has to go (1 to 0).
    pub away: Option<(HandKind, f32)>,
    /// The blow under way has struck something, so the blade stops there.
    pub bite: bool,
    /// How this blow leans, -1 to 1: no two are quite the same.
    pub vary: f32,
    pub flash: f32,
    /// Lets the showcase camera hold aim without a mouse.
    pub force_ads: bool,
    /// Sights up by a single press, for those who'd rather not hold the button.
    pub sights_on: bool,
    /// The spare magazine going in, until it's in.
    pub new_mag: Option<u32>,
    /// Pressing loose rounds into the gun's own magazine, for want of a loaded one.
    pub thumb: Option<Thumb>,
    /// The gun was empty when the reload began, so its bolt has to be worked.
    pub dry: bool,
    /// How long the reload (or checking the magazine, or clearing a jam) under way takes in all.
    pub reload_total: f32,
    /// How many shells it puts in, for a tube magazine.
    pub shells: f32,
    /// Where the gun points relative to your eyes (yaw left, pitch up, radians), springs, breathing
    /// and shaking together: what's drawn, and what's fired along.
    pub point: Vec2,
    /// Shots in the current burst.
    pub string: u32,
    /// The gun is carried low: 1 while sprinting, easing back to 0 before it can fire.
    pub run: f32,
    /// How far a wall has the muzzle tipped out of the way, 0 to 1.
    pub wall: f32,
    /// Aim is wanted: the button's held and nothing stops you.
    pub aiming: bool,
    /// A round is stuck: nothing fires until it's cleared.
    pub jam: bool,
    /// What kind of jam it is.
    pub fault: crate::faults::Fault,
    /// How hot each gun has got.
    pub barrels: crate::faults::Barrels,
    /// Held out blind: round to the side (-1 to 1) and over the top (0 to 1).
    pub blind: Vec2,
    /// Working the action to clear it, or checking the magazine: seconds left.
    pub clear: Option<f32>,
    pub check: Option<f32>,
    /// Drawing the bolt back to see what's in the chamber, or putting the gun's own magazine back
    /// after filling it: seconds left.
    pub chamber: Option<f32>,
    pub seat: Option<f32>,
    /// In a hurry: the magazine that comes out is dropped.
    pub fast: bool,
    /// Turning the gun over in your hands to look at it: seconds since you began.
    pub inspect: Option<f32>,
    /// How far it's turned to show its right side and its left.
    pub turned: (f32, f32),
    /// Seconds the HUD goes on showing what you've just looked at: the magazine, the chamber.
    pub known: f32,
    pub seen: f32,
    /// Which of the gun's `zeros` the sights are set to.
    pub zero: usize,
    /// The round to load next, chosen in the inventory.
    pub next_round: Option<ItemId>,
    /// The magazine asked for from the inventory, by uid.
    pub next_mag: Option<u32>,
    /// Hands full with something else (a dressing, a ledge): the gun is down.
    pub busy: f32,
    /// Getting a grenade ready.
    pub throwing: bool,
    /// The weapon light or laser is switched on.
    pub light: bool,
    /// Which of them, on a gun with both: both, the light, the laser.
    pub beam: u8,
    /// The reload key held to choose a magazine (mag_pick.rs).
    pub pick: Option<crate::mag_pick::Pick>,
    /// A sight with two powers is on its low one.
    pub low: bool,
    /// How much the sight on the gun held magnifies.
    pub zoom: f32,
    /// An upright grip is fitted: how far the hand round it is from where that was posed.
    pub fist: Option<Vec3>,
    /// The small things done with it in between (asides.rs).
    pub small: crate::asides::Small,
}

/// Thumbing rounds in: seconds since the magazine came out, and when the next goes in.
#[derive(Clone, Copy, Debug)]
pub struct Thumb {
    pub t: f32,
    pub next: f32,
    /// How long one takes.
    pub every: f32,
}

impl Thumb {
    /// How far along the round now going in is, 0 to 1.
    pub fn along(&self) -> f32 {
        (1.0 - (self.next - self.t) / self.every.max(0.05)).clamp(0.0, 1.0)
    }
}

/// How long it takes to get the gun's magazine out to press rounds into it, and to put it back.
pub const THUMB_OUT: f32 = 0.75;
const THUMB_IN: f32 = 0.95;

impl Hands {
    /// Stop reloading, or whatever else you were doing to the gun, for something more pressing.
    pub fn leave_off(&mut self) {
        self.reload = None;
        self.new_mag = None;
        self.next_mag = None;
        self.thumb = None;
        self.check = None;
        self.chamber = None;
        self.seat = None;
        self.pick = None;
    }

    /// Whether the light's lit, on a gun with or without a laser too.
    pub fn lamp(&self, laser: bool) -> bool {
        self.light && !(laser && self.beam == 2)
    }
    /// And the laser, with or without a light.
    pub fn dot(&self, lamp: bool) -> bool {
        self.light && !(lamp && self.beam == 1)
    }

    /// Looking through a magnifying sight: the picture fills the screen (optics.rs).
    pub fn scoped(&self) -> bool {
        self.zoom > 1.0 && self.ads > 0.93
    }

    /// The distance the sights are set to, for the gun held.
    pub fn zeroed(&self) -> f32 {
        let z = gun(self.kind).zeros;
        z[self.zero.min(z.len() - 1)]
    }
}

/// The setting a gun's sights come up at: 100 m on a rifle.
fn default_zero(kind: HandKind) -> usize {
    (gun(kind).zeros.len() > 1) as usize
}

impl Default for Hands {
    fn default() -> Self {
        Self { kind: HandKind::Empty, auto: true, ads: 0.0, cooldown: 0.0, reload: None, swing: None, vary: 0.0, kick: 0.0, rig: default(), raise: 0.0, away: None, bite: false, flash: 0.0, force_ads: false, sights_on: false, new_mag: None, thumb: None, dry: false, reload_total: 1.0, shells: 1.0, point: Vec2::ZERO, string: 0, run: 0.0, wall: 0.0, aiming: false, jam: false, fault: default(), barrels: default(), blind: Vec2::ZERO, clear: None, check: None, chamber: None, seat: None, fast: false, inspect: None, turned: (0.0, 0.0), known: 0.0, seen: 0.0, zero: 0, next_round: None, next_mag: None, busy: 0.0, throwing: false, light: false, beam: 0, pick: None, low: false, zoom: 1.0, fist: None, small: default() }
    }
}

#[derive(Component)]
pub struct ViewRoot;

#[derive(Component)]
pub struct ViewModel(pub HandKind);

#[derive(Component)]
pub struct Muzzle;

#[derive(Component)]
pub struct MuzzleFlash;

#[derive(Component)]
pub struct Particle {
    pub vel: Vec3,
    pub life: f32,
    /// Tumbling, in radians a second about each axis.
    pub spin: Vec3,
}


#[derive(Component)]
pub struct ShortLight(pub f32);

#[derive(Message, Clone, Copy)]
pub struct Gunshot {
    pub pos: Vec3,
    pub by_player: bool,
    /// Where a scav's bullet passed close to the player's head without hitting, for the crack.
    pub crack: Option<Vec3>,
    /// How far off it's heard, metres. 0 for a `crack` on its own, long after its shot.
    pub loud: f32,
    /// What fired it. None for a grenade, or a bullet passing.
    pub gun: Option<HandKind>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Surface {
    Dirt,
    Wood,
    Stone,
    Metal,
    Flesh,
}

#[derive(Resource, Default)]
pub struct FxAssets {
    /// A muzzle flash: a star-burst card across the muzzle and two flame fins along the barrel,
    /// soft-edged, glowing and added onto what's behind.
    flash_face: Handle<Mesh>,
    flash_fin: Handle<Mesh>,
    flash_face_mat: Handle<StandardMaterial>,
    flash_fin_mat: Handle<StandardMaterial>,
    tracer: Handle<Mesh>,
    tracer_mat: Handle<StandardMaterial>,
    /// Broken bits: chips of stone and clods, and splinters of wood.
    chips: [Handle<Mesh>; 3],
    splinters: [Handle<Mesh>; 2],
    dirt: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    flesh: Handle<StandardMaterial>,
}

impl FxAssets {
    pub fn tracer(&self) -> (Handle<Mesh>, Handle<StandardMaterial>) {
        (self.tracer.clone(), self.tracer_mat.clone())
    }
}

pub struct WeaponsPlugin;

impl Plugin for WeaponsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .add_message::<Gunshot>()
            .add_systems(Startup, (setup_fx, spawn_view_models).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (select_weapon, handle_gun, aim_and_fire, melee.run_if(not_building)).chain().run_if(crate::in_play))
            .add_systems(Update, (sync_hands, stock_guns, animate_view_model, update_fx));
    }
}

/// In build mode the left mouse button places pieces and R rotates them, so guns and tools stay
/// lowered and quiet.
fn not_building(b: Res<crate::building::BuildState>) -> bool {
    !b.active
}

/// A soft glow shape for an additive effect card: white, with the shape in alpha (additive
/// blending multiplies colour by alpha).
pub(crate) fn glow_image(size: u32, shape: impl Fn(f32, f32) -> f32) -> Image {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for j in 0..size {
        for i in 0..size {
            let (u, v) = ((i as f32 + 0.5) / size as f32, (j as f32 + 0.5) / size as f32);
            let a = (shape(u, v).clamp(0.0, 1.0) * 255.0) as u8;
            px.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

fn setup_fx(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let solid = |c: Color, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.9, ..default() });
    // Seen down the barrel: a hot core with five spikes, fading out well inside the card.
    let star = glow_image(64, |u, v| {
        let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let core = (-(r / 0.38).powi(2)).exp();
        let spikes = (0.5 + 0.5 * (a * 5.0 + 0.4).cos()).powf(6.0) * (1.0 - r).max(0.0).powf(1.2);
        (core + spikes * 0.9) * (1.0 - r).clamp(0.0, 1.0).powf(0.5)
    });
    // Side on: a flame tongue, widest just out of the muzzle (u = 0) and tapering to its tip.
    let tongue = glow_image(64, |u, v| {
        let y = (v * 2.0 - 1.0).abs();
        let width = 0.9 * (u * 5.0).min(1.0).sqrt() * (1.0 - u).powf(0.9);
        let edge = 1.0 - ((y - width * 0.35) / (width * 0.65 + 1e-3)).clamp(0.0, 1.0);
        edge * edge * (1.0 - u).powf(1.3) * (u * 12.0).min(1.0)
    });
    let glow = |tex: Image, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>| {
        mats.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::rgb(5.0, 2.7, 0.95)),
            base_color_texture: Some(images.add(tex)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    commands.insert_resource(FxAssets {
        flash_face: meshes.add(Rectangle::new(0.22, 0.22)),
        flash_fin: meshes.add(Rectangle::new(0.32, 0.13)),
        flash_face_mat: glow(star, &mut mats, &mut images),
        flash_fin_mat: glow(tongue, &mut mats, &mut images),
        tracer: meshes.add(Cuboid::new(0.018, 0.018, 1.0)),
        tracer_mat: mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(9.0, 5.0, 1.6)), unlit: true, ..default() }),
        chips: [(3, Vec3::new(1.0, 0.55, 0.8)), (8, Vec3::new(0.7, 0.5, 1.1)), (21, Vec3::new(0.9, 0.8, 0.6))].map(|(seed, shape)| meshes.add(shard(seed, shape * 0.013))),
        splinters: [(5, Vec3::new(0.22, 0.16, 2.6)), (13, Vec3::new(0.30, 0.14, 1.7))].map(|(seed, shape)| meshes.add(shard(seed, shape * 0.013))),
        dirt: solid(Color::srgb(0.22, 0.17, 0.12), &mut mats),
        wood: solid(Color::srgb(0.46, 0.35, 0.23), &mut mats),
        stone: solid(Color::srgb(0.37, 0.355, 0.33), &mut mats),
        steel: solid(Color::srgb(0.24, 0.24, 0.235), &mut mats),
        flesh: solid(Color::srgb(0.25, 0.02, 0.02), &mut mats),
    });
}

fn spawn_view_models(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cam: Query<Entity, With<PlayerCamera>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    fx: Res<FxAssets>,
) {
    use crate::guns::{ARMS, GunKit, PlayerGun};
    let Ok(cam) = cam.single() else { return };

    // Multicam sleeves and tactical gloves, posed for each weapon.
    let arms_mat = mats.add(StandardMaterial { reflectance: 0.35, ..crate::surface::scan_material(&server, ARMS) });
    let arms = |weapon: &str| pair_of_arms(&server, &arms_mat, weapon);

    let root = commands.spawn((ViewRoot, Transform::default(), Visibility::default())).id();
    commands.entity(cam).add_child(root);
    commands.insert_resource(Stock { root, arms: arms_mat.clone(), idle: default() });

    // Pistol.
    let pistol = commands.spawn((ViewModel(HandKind::Pistol), Transform::default(), Visibility::Hidden)).id();
    commands.entity(root).add_child(pistol);
    // A photo-scanned wartime service pistol: frame, slide (which kicks back when it fires),
    // hammer, trigger and a magazine seated in the grip.
    let pistol_mat = mats.add(crate::models::material(&crate::models::SERVICE_PISTOL.tex, &mut images, Color::srgb(0.62, 0.63, 0.66)));
    let place = crate::models::service_pistol_place(-0.30);
    commands.entity(pistol).with_children(|p| {
        p.spawn(arms("pistol"));
        for (name, mesh) in crate::models::parts_placed(&crate::models::SERVICE_PISTOL, place, |n| n.ends_with("_a") || n.ends_with("magazine_loaded")) {
            // The magazine sits beside the gun in the file; slide it home into the grip.
            let mesh = if name.ends_with("magazine_loaded") { mesh.translated_by(place.transform_vector3(Vec3::X * 0.1)) } else { mesh };
            let mut e = p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(pistol_mat.clone()), Transform::default(), NotShadowCaster));
            if name.ends_with("slide_a") {
                e.insert(crate::gun_anim::Moving(crate::gun_anim::Role::Slide));
            } else if name.ends_with("magazine_loaded") {
                e.insert(crate::gun_anim::Moving(crate::gun_anim::Role::Magazine));
            }
        }
        // What's on its muzzle hangs from here.
        p.spawn((PlayerGun, GunKit::new(ItemId::Pistol, &[]), Transform::default(), Visibility::default()));
        spawn_flash(p, &fx, crate::models::service_pistol_muzzle(-0.30));
    });

    // Hatchet and pickaxe. A right hand closes on the bottom of the
    // handle (y = -0.08) with the blade or pick facing away (-z).
    let tools = [
        // Hatchet: handle along +y, blade towards +z in the file. A little bigger than the scan
        // (29 cm), which reads as a toy in first person.
        (HandKind::Hatchet, &crate::models::HATCHET, Mat4::from_translation(Vec3::Y * 0.004) * Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_scale(Vec3::splat(1.35))),
        // Pickaxe: made for this hand (`tools/make_pickaxe.py`), its point facing forward in the file.
        (HandKind::Pickaxe, &crate::models::PICKAXE, Mat4::IDENTITY),
    ];
    for (kind, src, place) in tools {
        let vm = commands.spawn((ViewModel(kind), Transform::default(), Visibility::Hidden)).id();
        commands.entity(root).add_child(vm);
        let mat = mats.add(crate::models::material(&src.tex, &mut images, Color::WHITE));
        commands.entity(vm).with_children(|p| {
            p.spawn(arms(if kind == HandKind::Hatchet { "hatchet" } else { "pickaxe" }));
            for (_, mesh) in crate::models::parts_placed(src, place, |_| true) {
                p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster));
            }
        });
    }
}

/// Multicam sleeves and tactical gloves, posed for a weapon.
fn pair_of_arms(server: &AssetServer, mat: &Handle<StandardMaterial>, weapon: &str) -> impl Bundle + use<> {
    let mesh: Handle<Mesh> = server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("{}/{weapon}.glb", crate::guns::ARMS)));
    (crate::guns::ViewArms, Mesh3d(mesh), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster)
}

fn spawn_flash(p: &mut ChildSpawnerCommands, fx: &FxAssets, at: Vec3) {
    p.spawn((Muzzle, crate::guns::MuzzleHome(at), Transform::from_translation(at), Visibility::default())).with_children(|f| {
        for (mesh, mat, t) in flash_parts(fx) {
            f.spawn((MuzzleFlash, Mesh3d(mesh), MeshMaterial3d(mat), t.with_scale(Vec3::splat(0.9)), Visibility::Hidden, NotShadowCaster, NotShadowReceiver));
        }
    });
}

/// The guns that are ready to be seen in your hands. There are too many to keep them all in
/// graphics memory: only the ones you're carrying are there, and any others go once they've been
/// out of use for a while.
#[derive(Resource)]
struct Stock {
    root: Entity,
    arms: Handle<StandardMaterial>,
    idle: std::collections::HashMap<HandKind, f32>,
}

/// How long a gun you've put away for good is kept ready.
const IDLE_SECS: f32 = 20.0;

#[allow(clippy::too_many_arguments)]
fn stock_guns(
    mut commands: Commands,
    time: Res<Time>,
    stock: Option<ResMut<Stock>>,
    server: Res<AssetServer>,
    fx: Res<FxAssets>,
    (hands, inv): (Res<Hands>, Res<Inventory>),
    showing: Res<crate::loading::Showing>,
    spare: Query<(), Or<(With<crate::loading::LeftHand>, With<crate::reach::FreeHand>)>>,
    vms: Query<(Entity, &ViewModel)>,
) {
    use crate::items::Slot;
    let Some(mut stock) = stock else { return };
    let mut want: Vec<HandKind> = [Slot::Primary, Slot::Secondary, Slot::Sidearm].into_iter().filter_map(|s| inv.slot(s)).map(|i| HandKind::from_item(i.id)).collect();
    want.extend([hands.kind, hands.away.map_or(HandKind::Empty, |a| a.0), showing.gun()]);
    if spare.iter().count() < 2 {
        // The hands for everything else are copied from the ones that hold this.
        want.push(HandKind::Ak74m);
    }
    let there = |k: HandKind| vms.iter().any(|(_, v)| v.0 == k);
    want.retain(|k| k.is_gun() && *k != HandKind::Pistol);
    want.sort_by_key(|k| format!("{k:?}"));
    want.dedup();
    for k in &want {
        stock.idle.remove(k);
        if !there(*k) {
            let vm = spawn_gun(&mut commands, *k, &server, &stock.arms, &fx);
            commands.entity(stock.root).add_child(vm);
        }
    }
    for (e, v) in &vms {
        if !v.0.is_gun() || v.0 == HandKind::Pistol || want.contains(&v.0) {
            continue;
        }
        let idle = stock.idle.entry(v.0).or_default();
        *idle += time.delta_secs();
        if *idle > IDLE_SECS {
            stock.idle.remove(&v.0);
            commands.entity(e).despawn();
        }
    }
}

fn spawn_gun(commands: &mut Commands, kind: HandKind, server: &AssetServer, arms_mat: &Handle<StandardMaterial>, fx: &FxAssets) -> Entity {
    use crate::guns::{AK_KIT, AK_MUZZLE, AK_NOTCH_Z, GunKit, KitArms, PlayerGun};
    let scene = |path: &'static str| WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path)));
    let arms = |weapon: &str| pair_of_arms(server, arms_mat, weapon);
    let mut vm = commands.spawn((ViewModel(kind), Transform::default(), Visibility::Hidden));
    vm.with_children(|p| {
        // Each of the others is normalised to grip space, and placed so its grip lands where the
        // AKM's (or the service pistol's) is.
        if let Some(m) = crate::arsenal::model(kind) {
            let grip = m.grip();
            p.spawn((PlayerGun, GunKit::new(m.item(), &[]), scene(m.path), Transform::from_translation(grip)));
            // (Most are held just as another one is.)
            // (And another with the front hand round an upright grip, if it takes one.)
            if crate::guns::fisted(m.item()) {
                p.spawn((arms("rifle_foregrip"), KitArms::Fist, Visibility::Hidden));
            }
            p.spawn((KitArms::Open, arms(match kind {
                k if let Some(g) = crate::armoury::of(k) => g.arms,
                HandKind::Rpk74 | HandKind::Saiga12 | HandKind::Vityaz => "ak74m",
                HandKind::L85 => "aks74u",
                HandKind::Stechkin => "makarov",
                _ => m.path.trim_start_matches("guns/").trim_end_matches(".glb"),
            })));
            spawn_flash(p, fx, grip + m.muzzle);
            return;
        }
        // The modular AKM kit: sight line along local -Z at y = 0, with arms posed on its grip and
        // handguard (or its foregrip).
        p.spawn((PlayerGun, GunKit::new(ItemId::Rifle, &[]), scene(AK_KIT), Transform::from_xyz(0.0, 0.0, AK_NOTCH_Z)));
        p.spawn((arms("rifle"), KitArms::Wood));
        for (name, fits) in [("rifle_rail", KitArms::Rail), ("rifle_foregrip", KitArms::Foregrip)] {
            p.spawn((arms(name), fits, Visibility::Hidden));
        }
        spawn_flash(p, fx, AK_MUZZLE + Vec3::Z * AK_NOTCH_Z);
    });
    vm.id()
}

pub fn hip_pose(kind: HandKind) -> Transform {
    match kind {
        k if k.is_gun() && !k.is_handgun() => Transform::from_xyz(0.13, -0.11, -0.32).with_rotation(Quat::from_rotation_y(0.04)),
        k if k.is_gun() => Transform::from_xyz(0.10, -0.125, -0.32),
        HandKind::Hatchet => Transform::from_xyz(0.22, -0.27, -0.42).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.25, 0.25, -0.35)),
        // The pickaxe is long: lean it forward and in towards the middle so the head is in view.
        HandKind::Pickaxe => Transform::from_xyz(0.22, -0.28, -0.40).with_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, 0.3, 0.22)),
        _ => Transform::from_xyz(0.0, -1.0, 0.0),
    }
}

/// How far out a gun held blind is from your eye, as you face it. `blind` is as in `Hands`.
pub fn blind_reach(blind: Vec2) -> Vec3 {
    Vec3::new(0.46 * blind.x, 0.38 * blind.y - 0.06 * blind.x.abs(), 0.0)
}

/// Degrees added to a gun's cone of fire when you can't see what it's pointing at.
const BLIND_CONE: f32 = 5.5;

/// The view model's pose when aiming, looking through whatever sight is fitted.
fn ads_pose(kind: HandKind, held: Option<&Item>) -> Transform {
    let sight = held.and_then(|i| crate::guns::sight_line(i.id, &i.mods));
    if let Some(s) = sight {
        // The eye rises to look through the sight, and the gun comes back until the glass is close.
        let away = held.and_then(|i| crate::guns::optic(&i.mods)).map_or(0.4, crate::guns::eye_relief);
        // (Your hand's over the top of a shotgun's stock, so that stays further off.)
        let away = if kind.like() == HandKind::Mr133 { away + 0.09 } else { away };
        if kind == HandKind::Rifle {
            return Transform::from_translation(-s - Vec3::Z * (away + crate::guns::AK_NOTCH_Z));
        }
        if let Some(m) = crate::arsenal::model(kind) {
            let g = m.grip();
            return Transform::from_translation(-(g + s) - Vec3::Z * away);
        }
    }
    match kind {
        // The kit sits AK_NOTCH_Z behind this frame. Put the rear sight notch 0.46 m in front of
        // the eye, so the eye is over the stock about 12 cm behind the receiver (cheek weld).
        HandKind::Rifle => Transform::from_xyz(0.0, 0.0, -0.46 - crate::guns::AK_NOTCH_Z),
        HandKind::Pistol => Transform::from_xyz(0.0, 0.0, -0.28),
        k => crate::arsenal::model(k).map(|m| m.ads_pose()).unwrap_or_else(|| hip_pose(kind)),
    }
}

/// The middle of a gun in its view model, and how long it is, to frame it on the bench.
fn bench_frame(kind: HandKind) -> (Vec3, f32) {
    let (muzzle, butt, y) = match kind {
        HandKind::Rifle => (crate::guns::AK_MUZZLE.z + crate::guns::AK_NOTCH_Z, 0.47, -0.08),
        HandKind::Pistol => (-0.318, -0.10, -0.045),
        HandKind::Makarov => (-0.255, -0.095, -0.06),
        HandKind::M1911 => (-0.306, -0.095, -0.065),
        HandKind::Stechkin => (-0.285, -0.095, -0.065),
        k => match crate::arsenal::model(k) {
            Some(m) if k.is_handgun() => (m.grip().z + m.muzzle.z, -0.090, -0.065),
            Some(m) => (m.grip().z + m.muzzle.z, m.grip().z + if k == HandKind::Slr { 0.314 } else { 0.29 }, m.grip().y),
            None => (-0.6, 0.3, 0.0),
        },
    };
    (Vec3::new(0.0, y, (muzzle + butt) * 0.5), butt - muzzle)
}

/// Keep `Hands` in step with what the inventory says is in your hands.
fn sync_hands(mut hands: ResMut<Hands>, inv: Res<Inventory>, mut vms: Query<(&ViewModel, &mut Visibility)>) {
    let kind = inv.hand_item().map(|i| HandKind::from_item(i.id)).unwrap_or(HandKind::Empty);
    if kind != hands.kind {
        // Whatever was up goes down first, from as high as it had got.
        hands.away = Some((hands.kind, hands.raise)).filter(|(k, up)| *k != HandKind::Empty && *up > 0.05);
        hands.kind = kind;
        hands.raise = 0.0;
        hands.leave_off();
        (hands.known, hands.seen) = (0.0, 0.0);
        hands.swing = None;
        hands.ads = 0.0;
        hands.clear = None;
        hands.inspect = None;
        hands.jam = false;
        hands.next_round = None;
        hands.zero = default_zero(kind);
        (hands.low, hands.pick) = (false, None);
    }
    hands.fist = inv.hand_item().and_then(crate::guns::fist);
    let glass = inv.hand_item().map_or(1.0, |i| crate::guns::fit(i).zoom);
    hands.zoom = crate::optics::low_power(glass).filter(|_| hands.low).unwrap_or(glass);
    let seen = !hands.scoped();
    // One thing in your hands at a time: the new one comes up once the old one's gone.
    let shown = hands.away.map_or(kind, |(k, _)| k);
    for (vm, mut vis) in &mut vms {
        vis.set_if_neq(if vm.0 == shown && seen { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Take what's in a slot in your hands, or put it away again. False if there's nothing for it.
pub fn draw(inv: &mut Inventory, s: crate::items::Slot) -> bool {
    inv.equip_from_grids(s);
    let Some(uid) = inv.slot(s).map(|i| i.uid) else { return false };
    inv.hands = if inv.hands == Some(uid) { None } else { Some(uid) };
    true
}

/// Number keys draw what's equipped in each slot (pressing again puts it away). An empty slot
/// takes the first thing that fits from your bags first.
fn select_weapon(keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>) {
    use crate::{items::Slot, settings::Action};
    let pick = [(Action::Rifle, Slot::Primary), (Action::Secondary, Slot::Secondary), (Action::Pistol, Slot::Sidearm), (Action::Hatchet, Slot::Axe), (Action::Pickaxe, Slot::Pick)];
    for (k, s) in pick {
        if binds.just_pressed(&keys, k) && !draw(&mut inv, s) {
            notify.write(Notify(format!("Nothing in your {} slot", s.label().to_lowercase())));
        }
    }
    if binds.just_pressed(&keys, crate::settings::Action::Holster) {
        inv.hands = None;
    }
}

/// Where the gun points: it trails behind as you turn, drifts with your breathing, shakes when
/// you're hurt or tired, jumps with recoil, comes up slowly after a run, and is shoved aside by
/// walls. All of it is a few numbers in `Hands` that the view model and the bullets share.
#[allow(clippy::too_many_arguments)]
fn handle_gun(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    mut hands: ResMut<Hands>,
    inv: Res<Inventory>,
    body: Res<Body>,
    vitals: Res<Vitals>,
    (medic, pressing, mode, sight, build): (Res<crate::health::Medic>, Res<mags::Pressing>, Res<UiMode>, Res<crate::night::Sight>, Res<crate::building::BuildState>),
    (colliders, terrain): (Res<Colliders>, Res<Terrain>),
    mut players: Query<&mut Player>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
) {
    let Ok(mut p) = players.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let ease = |x: f32, to: f32, rate: f32| x + (to - x) * (1.0 - (-rate * dt).exp());
    let g = inv.hand_item().and_then(stats_of);
    // Bad arms and tired ones make any gun clumsier.
    let ergo = g.map_or(80.0, |g| (g.ergo + p.knack.ergo).min(100.0)) * (0.78 + 0.22 * vitals.arms / 100.0) / body.clumsy().sqrt();
    let hold = Hold { ergo, heft: rig::heft(ergo), handgun: hands.kind.is_handgun() };
    let heft = hold.heft;
    p.burden = heft;
    let up = if p.knack.top.quick_up && !p.sprinting { 26.0 } else { 9.0 };
    hands.run = ease(hands.run, if p.sprinting { 1.0 } else { 0.0 }, up / (0.6 + 0.6 * heft));
    hands.busy = ease(hands.busy, if medic.job.is_some() || sight.glasses || build.active || p.vault.is_some() || p.climb_out.is_some_and(|c| c.1 < 0.35) || hands.throwing || crate::loading::busy(&hands, &pressing, *mode) { 1.0 } else { 0.0 }, 11.0);
    // Held out over what you're behind, or round the side of it with a lean key.
    let on = |a: crate::settings::Action| binds.pressed(&keys, a);
    // (With your eye to the sights, Alt is for your breath, whichever way you're walking.)
    // It takes a press to start: walking along with W when you reach for Alt doesn't.
    use crate::settings::Action::BlindFire;
    let out = g.is_some() && on(BlindFire) && (hands.blind != Vec2::ZERO || binds.just_pressed(&keys, BlindFire)) && !hands.aiming && !build.active && !p.sprinting && p.prone < 0.3 && hands.run < 0.3 && hands.busy < 0.3 && p.glance.abs().max_element() < 0.2 && crate::gun_anim::doing(&hands).0 == crate::gun_anim::Doing::Nothing;
    let side = on(crate::settings::Action::LeanRight) as i8 as f32 - on(crate::settings::Action::LeanLeft) as i8 as f32;
    let to = if !out { Vec2::ZERO } else if side != 0.0 { Vec2::X * side } else { Vec2::Y };
    let b = hands.blind + (to - hands.blind) * (1.0 - (-dt * 11.0 / (0.6 + 0.6 * heft)).exp());
    hands.blind = if to == Vec2::ZERO && b.length() < 0.01 { Vec2::ZERO } else { b };
    p.blind = hands.blind;
    hands.barrels.cool(dt);
    hands.known = (hands.known - dt).max(0.0);
    hands.seen = (hands.seen - dt).max(0.0);
    let motion = Motion {
        turned: p.turned,
        jolt: p.jolt,
        stride: (p.bob / PI).floor() as i64,
        tread: if p.grounded { (p.moving / 4.5).min(1.35) * (1.0 - 0.4 * p.crouch) * (1.0 - p.prone) } else { 0.0 },
        aiming: hands.aiming,
        ..default()
    };
    let Some(g) = g else {
        hands.wall = 0.0;
        p.breath = false;
        p.rest = 0.0;
        // Tools have weight as well.
        hands.rig.step(&Motion { aiming: false, ..motion }, &hold, dt);
        return;
    };
    // How much of the gun there's no room for, along the barrel and along your eye line.
    let short = cam.single().map_or(0.0, |c| {
        let (_, rot, eye) = c.to_scale_rotation_translation();
        let aside = hip_pose(hands.kind).translation * (1.0 - hands.ads);
        let ahead = rot * Vec3::NEG_Z;
        if hands.blind.length() > 0.3 {
            // It's where your arms are that counts, and they have to get there.
            let off = rot * blind_reach(hands.blind);
            if colliders.raycast(eye, off.normalize(), off.length() + 0.08).is_some() {
                return g.length;
            }
            return colliders.raycast(eye + off, ahead, g.length + 0.04).map_or(0.0, |h| g.length + 0.04 - h.dist);
        }
        [Vec3::ZERO, rot * Vec3::new(aside.x, aside.y, 0.0)]
            .into_iter()
            .filter_map(|o| colliders.raycast(eye + o, ahead, g.length + 0.04))
            .map(|h| g.length + 0.04 - h.dist)
            .fold(0.0, f32::max)
    });
    // Stand still behind a sill, a wall or sandbags and the gun settles onto it.
    let still = p.grounded && p.moving < 0.4 && hands.ads > 0.5 && hands.wall < 0.3;
    let on = if still { cam.single().map_or(0.0, |c| gun_rest(&colliders, |x, z| terrain.height(x, z), c.translation(), c.forward().as_vec3())) } else { 0.0 };
    let before = p.rest;
    p.rest = ease(before, on, if on > before { 6.0 } else { 14.0 });
    if before < 0.3 && p.rest >= 0.3 {
        hands.rig.swing.shove(Vec2::NEG_Y * 0.1);
    }
    // Holding your breath, while your arms last.
    let want = [crate::settings::Action::Breath, crate::settings::Action::Sprint].iter().any(|a| binds.pressed(&keys, *a)) && hands.ads > 0.6 && p.moving < 1.5;
    p.breath = want && vitals.arms > if p.breath { 1.0 } else { 22.0 };
    // Breathing, tired arms, wounds, walking.
    let t = time.elapsed_secs();
    let tired = 1.0 + 1.7 * (1.0 - vitals.arms / 100.0).powi(2);
    let puffed = 1.0 + 1.2 * (1.0 - vitals.stamina / 100.0).powi(2);
    let amp = 0.0023 * p.sway() * p.knack.sway * body.shakes() * tired * puffed * (1.0 + 0.4 * p.moving) * (0.6 + 0.4 * heft) * if p.breath { 0.12 } else { 1.0 };
    let drift = Vec2::new((t * 0.93).sin() + 0.45 * (t * 2.17 + 1.0).sin(), (t * 1.31 + 0.6).sin() + 0.35 * (t * 2.9).sin()) * 0.7 * amp;
    hands.rig.step(&Motion { drift, short, ..motion }, &hold, dt);
    hands.wall = hands.rig.tipped();
    // Pain and blood loss add a finer tremble on top.
    let shiver = ((body.shakes() - 1.25).max(0.0) * 0.0009).min(0.002);
    let tremble = Vec2::new((t * 17.0).sin(), (t * 21.0 + 2.0).sin()) * shiver * (1.0 - 0.6 * p.rest);
    hands.point = hands.rig.point() + tremble;
}

/// How well a gun held at `eye` could be propped on what's around it: 1 with something just under
/// the barrel, 0.55 with something beside it to lean on, 0 out in the open.
fn gun_rest(colliders: &Colliders, ground: impl Fn(f32, f32) -> f32, eye: Vec3, forward: Vec3) -> f32 {
    let Some(flat) = Vec3::new(forward.x, 0.0, forward.z).try_normalize() else { return 0.0 };
    const DROP: f32 = 0.36;
    for ahead in [0.4, 0.55, 0.7, 0.85] {
        let p = eye + forward * ahead;
        if p.y - ground(p.x, p.z) < DROP || colliders.raycast(p, Vec3::NEG_Y, DROP).is_some_and(|h| h.dist > 0.02) {
            return 1.0;
        }
    }
    let side = flat.cross(Vec3::Y);
    let p = eye + forward * 0.45 - Vec3::Y * 0.1;
    if [side, -side].into_iter().any(|d| colliders.raycast(p, d, 0.36).is_some()) { 0.55 } else { 0.0 }
}

/// The round a reload will put in: the one asked for in the inventory, else more of the same,
/// else anything that fits.
fn round_to_load(inv: &Inventory, it: &Item, asked: Option<ItemId>) -> Option<ItemId> {
    let fits = it.id.rounds();
    asked.into_iter().chain(it.round()).chain(fits.iter().copied()).find(|r| fits.contains(r) && inv.count(*r) > 0)
}

/// How far through `gun_anim::swap` one magazine gives way to the other.
const SWAP_AT: f32 = 0.43;
/// What a hurried reload takes of the usual time.
const HURRIED: f32 = 0.74;

/// Fill the tube of gun `uid` with `round`, taking out what was there if it's a different kind.
fn load_tube(inv: &mut Inventory, uid: u32, round: ItemId) {
    let Some(it) = inv.find(uid) else { return };
    let (cap, _) = it.id.magazine().unwrap_or((0, round));
    let cap = crate::guns::capacity(it).unwrap_or(cap);
    let (had, old) = (it.loaded, it.round());
    let mut loaded = had;
    if had > 0 && old != Some(round) {
        if let Some(o) = old {
            let left = inv.add(Item::new(o, had)).map_or(0, |r| r.count);
            if left > 0 {
                // No room for the old rounds: they stay in, and nothing changes.
                inv.take(o, (had - left) as u32);
                return;
            }
        }
        loaded = 0;
    }
    let room = cap.saturating_sub(loaded);
    let got = inv.take(round, room as u32) as u16;
    if let Some(it) = inv.find_mut(uid) {
        it.known = (it.known == Some(it.loaded) || loaded == 0 || loaded + got == cap).then_some(loaded + got);
        it.loaded = loaded + got;
        it.round = Some(round);
    }
}

/// You know what's in it now.
fn look_at(inv: &mut Inventory, uid: u32) {
    if let Some(it) = inv.find_mut(uid) {
        it.known = Some(it.loaded);
    }
}

fn eye_at(cam: &Query<&GlobalTransform, With<PlayerCamera>>) -> Vec3 {
    cam.single().map(|c| c.translation()).unwrap_or_default()
}

/// Which way the barrel lies for a bullet from `muzzle` to pass through `to`, tipped up by `up` for
/// what it will drop on the way. `sight` says which way up the gun is held.
fn barrel(muzzle: Vec3, to: Vec3, sight: Quat, up: f32) -> Quat {
    let ahead = (to - muzzle).try_normalize().unwrap_or(sight * Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y).try_normalize().unwrap_or(sight * Vec3::X);
    let ahead = Quat::from_axis_angle(right, up) * ahead;
    Transform::IDENTITY.looking_to(ahead, right.cross(ahead)).rotation
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn aim_and_fire(
    mut commands: Commands,
    time: Res<Time>,
    (mouse, keys, scroll): (Res<ButtonInput<MouseButton>>, Res<ButtonInput<KeyCode>>, Res<bevy::input::mouse::AccumulatedMouseScroll>),
    mut hands: ResMut<Hands>,
    (mut inv, body, vitals): (ResMut<Inventory>, Res<Body>, Res<Vitals>),
    mut players: Query<&mut Player>,
    (cam, mut proj): (Query<&GlobalTransform, With<PlayerCamera>>, Query<&mut Projection, With<PlayerCamera>>),
    (muzzles, vms): (Query<(&GlobalTransform, &ChildOf), With<Muzzle>>, Query<&ViewModel>),
    (build, sight): (Res<crate::building::BuildState>, Res<crate::night::Sight>),
    (fx, exposure, binds, settings, colliders): (Res<FxAssets>, Res<ExposureState>, Res<crate::settings::Binds>, Res<crate::settings::Settings>, Res<Colliders>),
    mut rng: ResMut<WorldRng>,
    (mut shots, mut notify, mut sfx, mut empties, mut deeds): (MessageWriter<Gunshot>, MessageWriter<Notify>, MessageWriter<Sfx>, MessageWriter<crate::gunfeel::Ejected>, MessageWriter<Deed>),
    mut fired: Local<u32>,
) {
    use crate::settings::Action;
    let dt = time.delta_secs();
    let Ok(mut player) = players.single_mut() else { return };
    let kind = hands.kind;
    hands.cooldown -= dt;
    let stats = inv.hand_item().and_then(stats_of);
    match &mut hands.away {
        // (It's out of sight well before it's all the way down.)
        Some((_, up)) if *up > 0.3 => *up -= dt * STOW,
        Some(_) => hands.away = None,
        None => hands.raise = (hands.raise + dt / draw_secs(kind, stats.as_ref())).min(1.0),
    }
    let free = crate::gun_anim::doing(&hands).0 == crate::gun_anim::Doing::Nothing && hands.busy < 0.3 && hands.blind.length() < 0.1;
    // A sight with two powers goes between them on the right button with the breath key held, or on the
    // wheel once your eye's to it.
    let glass = inv.hand_item().map_or(1.0, |i| crate::guns::fit(i).zoom);
    let turning = crate::optics::low_power(glass).is_some() && binds.pressed(&keys, Action::Breath) && hands.ads > 0.5;
    let click = turning && settings.toggle_aim && mouse.just_pressed(MouseButton::Right);
    if click || turning && scroll.delta.y != 0.0 {
        let low = if click { !hands.low } else { scroll.delta.y < 0.0 };
        if low != hands.low {
            hands.low = low;
            sfx.write(Sfx { kind: SfxKind::Click, at: None });
        }
    }
    player.wheel_taken = turning || hands.pick.is_some();
    if mouse.just_pressed(MouseButton::Right) && !click {
        hands.sights_on = !hands.sights_on;
    }
    if !settings.toggle_aim || !kind.is_gun() || player.sprinting || hands.reload.is_some() {
        hands.sights_on = false;
    }
    let ads_want = kind.is_gun() && (if settings.toggle_aim { hands.sights_on } else { mouse.pressed(MouseButton::Right) } || hands.force_ads) && free && !player.sprinting && hands.run < 0.5 && hands.wall < 0.5 && !build.active && !sight.busy();
    // How fast they come up is the gun's ergonomics (rig.rs).
    hands.aiming = ads_want;
    hands.ads = hands.rig.aim.x;
    player.ads = hands.ads;
    player.zoom = if hands.scoped() { hands.zoom } else { 1.0 };
    if let Ok(mut p) = proj.single_mut() {
        if let Projection::Perspective(pp) = p.as_mut() {
            let base = settings.fov;
            // Holding your breath narrows your focus a touch.
            let focus = if player.breath { 0.93 } else { 1.0 };
            let target = match &stats {
                _ if let Some(near) = sight.fov() => near,
                Some(_) if hands.scoped() => crate::optics::scope_fov(hands.zoom),
                Some(s) => base + (s.ads_fov.min(base) * focus - base) * hands.ads,
                None => base,
            };
            let now = pp.fov.to_degrees();
            pp.fov = (if (now - target).abs() > 12.0 { target } else { now + (target - now) * (1.0 - (-18.0 * dt).exp()) }).to_radians();
        }
    }
    let Some(stats) = stats else { return };
    if build.active || sight.busy() {
        return;
    }
    let Some(uid) = inv.hands else { return };
    let Some(held) = inv.find(uid).cloned() else { return };
    let cap = crate::guns::capacity(&held).unwrap_or(0);
    let tube = stats.per_shell > 0.0;
    if player.since_shot > 0.28 {
        hands.string = 0;
    }

    if binds.just_pressed(&keys, Action::FireMode) && stats.auto {
        hands.auto = !hands.auto; // (The thumb that does it, and the click, are in asides.rs.)
        notify.write(Notify(if hands.auto { "Fire mode: auto".into() } else { "Fire mode: single".into() }));
    }
    if binds.just_pressed(&keys, Action::CheckMode) {
        sfx.write(Sfx { kind: SfxKind::Click, at: None });
        notify.write(Notify(format!("Fire mode: {}", if kind.pump() { "pump" } else if kind.bolt() { "bolt" } else if kind.breaks() { "break" } else if stats.auto && hands.auto { "auto" } else { "single" })));
    }
    for (a, d) in [(Action::ZeroUp, 1i32), (Action::ZeroDown, -1)] {
        if binds.just_pressed(&keys, a) && stats.zeros.len() > 1 {
            hands.zero = (hands.zero as i32 + d).clamp(0, stats.zeros.len() as i32 - 1) as usize;
            notify.write(Notify(format!("Sights set to {:.0} m", stats.zeros[hands.zero])));
        }
    }
    // Clearing a stoppage: the stuck round is thrown out.
    if let Some(t) = hands.clear.as_mut() {
        *t -= dt;
        if *t <= 0.0 {
            hands.clear = None;
            hands.jam = false;
            if let Some(it) = inv.find_mut(uid).filter(|_| hands.fault.costs_one()) {
                it.loaded = it.loaded.saturating_sub(1);
            }
            notify.write(Notify("Cleared".into()));
            deeds.write(Deed::Cleared);
        }
        return;
    }
    // Checking the magazine: out, a look, and back in.
    if let Some(t) = hands.check.as_mut() {
        *t -= dt;
        if *t <= 0.0 {
            hands.check = None;
            hands.known = 7.0;
            look_at(&mut inv, uid);
            deeds.write(Deed::Checked);
        } else if *t < 0.55 * hands.reload_total {
            // You've seen it by now, before it's back in.
            hands.known = 7.0;
            look_at(&mut inv, uid);
        }
        return;
    }
    // The chamber: seen once the bolt's back.
    if let Some(t) = hands.chamber.as_mut() {
        *t -= dt;
        let left = *t;
        if left <= 0.0 {
            hands.chamber = None;
            deeds.write(Deed::Checked);
        }
        if left < 0.6 * hands.reload_total {
            hands.seen = 6.0;
        }
        return;
    }
    if let Some(t) = hands.seat.as_mut() {
        *t -= dt;
        if *t <= 0.0 {
            hands.seat = None;
            hands.known = 4.0;
        }
        return;
    }
    // Reloading.
    if let Some(left) = hands.reload.map(|t| t - dt) {
        hands.reload = (left > 0.0).then_some(left);
        // The magazines change over at the moment neither is in the gun (gun_anim.rs).
        let end = if hands.dry { 1.25 } else { 1.0 };
        let over = SWAP_AT / end;
        // Tapped again before the old one's out: never mind putting it away.
        let gone = 1.0 - left / hands.reload_total;
        if !tube && !hands.fast && gone * end < 0.2 && binds.just_pressed(&keys, Action::Reload) {
            hands.fast = true;
            hands.reload_total *= HURRIED;
            hands.reload = Some(left * HURRIED);
            return;
        }
        if 1.0 - left / hands.reload_total >= over {
            if let Some(mag) = hands.new_mag.take() {
                let rest = mags::change(&mut inv, uid, mag, !hands.fast);
                if !rest.is_empty() {
                    let at = eye_at(&cam);
                    notify.write(Notify(if hands.fast { "Old magazine dropped at your feet" } else { "No room for the old magazine: it's at your feet" }.into()));
                    crate::inventory_ui::drop_at(&mut commands, at - Vec3::Y * 1.5, rest);
                }
            }
        }
        if left <= 0.0 {
            // (What you know of what's in it is what you knew of the magazine.)
            hands.known = 3.0;
            hands.jam = false;
            if let (true, Some(r)) = (tube, round_to_load(&inv, &held, hands.next_round.take())) {
                load_tube(&mut inv, uid, r);
            }
            deeds.write(Deed::Reloaded(kind));
        }
        return;
    }
    // Nothing loaded to put in: rounds go into the gun's own magazine, one at a time, until it's
    // full, there are no more, or there's something better to do.
    if let Some(mut th) = hands.thumb {
        let mut stop = player.sprinting || mouse.just_pressed(MouseButton::Left) || binds.just_pressed(&keys, Action::Reload);
        th.t += dt;
        if !stop && th.t >= th.next {
            th.every = mags::per_round(held.id) * player.knack.press * body.clumsy();
            th.next += th.every;
            match mags::one_round(&mut inv, mags::Press { mag: uid, with: hands.next_round, out: false }) {
                Some(_) => {
                    inv.dirty = true;
                    sfx.write(Sfx { kind: SfxKind::Press, at: None });
                    deeds.write(Deed::Pressed(held.id));
                }
                None => stop = true,
            }
        }
        hands.known = 5.0;
        hands.thumb = (!stop).then_some(th);
        if stop {
            // And back in.
            hands.next_round = None;
            hands.reload_total = THUMB_IN * body.clumsy();
            hands.seat = Some(hands.reload_total);
        }
        return;
    }
    // (Nor while you're looking over your shoulder with the gun hanging low.)
    if hands.busy > 0.3 || player.glance.abs().max_element() > 0.4 {
        hands.pick = None;
        return;
    }
    // Looking it over, until you want it for something else.
    if let Some(t) = hands.inspect.as_mut() {
        *t += dt;
        let over = *t >= INSPECT_SECS;
        if over || mouse.any_pressed([MouseButton::Left, MouseButton::Right]) || player.sprinting || [Action::Inspect, Action::Reload, Action::CheckMag, Action::CheckChamber].iter().any(|k| binds.just_pressed(&keys, *k)) {
            hands.inspect = None;
        }
    } else if binds.just_pressed(&keys, Action::Inspect) && hands.ads < 0.2 && !player.sprinting {
        hands.inspect = Some(0.0);
    }
    let work = binds.just_pressed(&keys, Action::CheckMag);
    // The reload key loads the best to hand when it's let go. Held, it's a list and the wheel goes down it.
    use crate::mag_pick::{self, Says};
    let mut tapped = binds.just_pressed(&keys, Action::Reload);
    if !tube && !hands.jam && (tapped || hands.pick.is_some()) {
        let list: Vec<u32> = mag_pick::list(&inv, &held).iter().map(|m| m.0.uid).collect();
        match mag_pick::step(&mut hands.pick, tapped, binds.pressed(&keys, Action::Reload), scroll.delta.y, dt, list.len()) {
            Says::Nothing => tapped = false,
            Says::Choosing => return,
            Says::Best => tapped = true,
            Says::This(i) => (tapped, hands.next_mag) = (false, Some(list[i])),
        }
    }
    let asked = hands.next_mag.take().filter(|m| inv.find(*m).is_some_and(|i| mags::goes_in(held.id, i.id)));
    let want_reload = tapped || asked.is_some() || hands.next_round.is_some_and(|r| held.round() != Some(r) || held.loaded < cap);
    if hands.jam && (work || want_reload) {
        hands.reload_total = hands.fault.secs() * body.clumsy() * player.knack.clear;
        hands.clear = Some(hands.reload_total);
        return;
    }
    if work {
        hands.reload_total = if tube { 1.3 } else if kind.is_handgun() { 1.8 } else { 2.2 } * body.clumsy() * player.knack.reload;
        hands.check = Some(hands.reload_total);
        return;
    }
    if binds.just_pressed(&keys, Action::CheckChamber) && !hands.jam {
        hands.reload_total = 1.5 * body.clumsy() * player.knack.reload;
        hands.chamber = Some(hands.reload_total);
        return;
    }
    if want_reload && !tube {
        let other = hands.next_round.is_some_and(|r| held.round() != Some(r));
        if let Some((mag, packed)) = asked.map(|m| (m, false)).or_else(|| mags::spare(&inv, &held, hands.next_round)) {
            hands.dry = held.loaded == 0;
            hands.fast = false;
            // An empty gun needs its bolt working too, and a magazine in your pack takes finding.
            let secs = stats.reload * if hands.dry { 1.25 } else { 1.0 } * player.knack.reload + if packed { 1.3 } else { 0.0 };
            hands.reload_total = secs * body.clumsy();
            hands.reload = Some(hands.reload_total);
            hands.new_mag = Some(mag);
            hands.next_round = None;
        } else if held.loaded < cap || other {
            if mags::loose(&inv, &held, hands.next_round).is_some() {
                hands.thumb = Some(Thumb { t: 0.0, next: THUMB_OUT + 0.4, every: 0.4 });
                notify.write(Notify("No loaded magazine: pressing rounds in by hand".into()));
            } else {
                hands.next_round = None;
                let empties = mags::spares(&inv, &held).len();
                notify.write(Notify(if empties > 0 { "Your spare magazines are empty, and you've no rounds for them".into() } else { "No loaded magazines, and no loose rounds".to_string() }));
            }
        } else {
            hands.next_round = None;
        }
        return;
    }
    if want_reload {
        let next = round_to_load(&inv, &held, hands.next_round);
        match next {
            Some(r) if held.loaded < cap || held.round() != Some(r) => {
                // A tube-fed shotgun loads shell by shell; reloading puts in all it can.
                let keep = if held.round() == Some(r) { held.loaded } else { 0 };
                let shells = (cap.saturating_sub(keep) as u32).min(inv.count(r)).div_ceil(kind.clip() as u32) as f32;
                if kind.breaks() {
                    // What's been fired is still in the barrels: it comes out as they open.
                    for _ in held.loaded..cap {
                        empties.write(crate::gunfeel::Ejected(held.round().unwrap_or(r)));
                    }
                }
                let secs = (stats.reload + stats.per_shell * shells) * body.clumsy() * player.knack.reload;
                hands.reload = Some(secs);
                hands.fast = false;
                hands.reload_total = secs;
                hands.shells = shells.max(1.0);
            }
            Some(_) => hands.next_round = None,
            None => {
                hands.next_round = None;
                notify.write(Notify(format!("No {} left", held.id.rounds().first().map_or("rounds", |r| r.def().name))));
            }
        }
        return;
    }
    let trigger = if stats.auto && hands.auto { mouse.pressed(MouseButton::Left) } else { mouse.just_pressed(MouseButton::Left) };
    if !trigger || hands.cooldown > 0.0 || player.sprinting || hands.run > 0.3 || hands.wall > 0.6 || hands.raise < 0.8 {
        return;
    }
    if hands.jam {
        if mouse.just_pressed(MouseButton::Left) {
            sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
            notify.write(Notify(format!("{}. {} clears it", hands.fault.name(), binds.name(Action::CheckMag))));
        }
        return;
    }
    if held.loaded == 0 {
        if mouse.just_pressed(MouseButton::Left) {
            sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
            notify.write(Notify(format!("Click. Empty ({} to reload)", binds.name(Action::Reload))));
            look_at(&mut inv, uid);
            hands.known = 4.0;
        }
        hands.cooldown = 0.25;
        return;
    }
    let rng = &mut rng.0;
    let heat = hands.barrels.of(uid);
    let jams = !player.knack.top.no_jams && rng.random::<f32>() < (jam_chance(held.condition) + crate::faults::seizes(heat)) * player.knack.wear;
    if jams {
        hands.jam = true;
        hands.fault = crate::faults::Fault::pick(kind, heat, rng);
        notify.write(Notify(format!("{}! {} clears it", hands.fault.name(), binds.name(Action::CheckMag))));
        // (Some of them only show once the round's gone.)
        if !hands.fault.after() {
            sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
            return;
        }
    }
    if let Some(it) = inv.find_mut(uid) {
        it.loaded -= 1;
        it.known = None;
        it.condition = (it.condition - SHOT_WEAR * player.knack.wear * crate::faults::widened(heat)).max(0.02);
    }
    hands.cooldown = stats.interval;
    hands.kick = 1.0;
    hands.flash = 0.04;
    crate::trailer::log_shot("player");
    let Ok(ct) = cam.single() else { return };
    let cartridge = held.round().unwrap_or(ItemId::Ammo9);
    let round = crate::ballistics::round(cartridge);
    if !jams && !kind.breaks() {
        empties.write(crate::gunfeel::Ejected(cartridge));
    }
    hands.barrels.fired(uid, crate::faults::warms(kind, round.damage * round.pellets as f32, stats.loud < 50.0));
    let speed = round.speed * stats.barrel;

    // Out of the muzzle, where it was on screen when you pulled the trigger, towards the spot the
    // sights are set for: the barrel lies below them, so up close you hit a little low. From the
    // hip it crosses your eye line sooner.
    let blind = hands.blind.length().min(1.0);
    let cone = stats.spread * crate::faults::widened(heat) + (stats.spread_hip - stats.spread) * (1.0 - hands.ads) * (1.0 + player.moving * 0.15) * player.sway();
    let cone = (cone + BLIND_CONE * blind).to_radians();
    let a = rng.random_range(0.0..std::f32::consts::TAU);
    let r = rng.random::<f32>().sqrt() * cone;
    let eye = ct.translation();
    let sight = ct.rotation() * Quat::from_rotation_y(hands.point.x) * Quat::from_rotation_x(hands.point.y);
    let zero = stats.zeros[hands.zero.min(stats.zeros.len() - 1)];
    let meet = if hands.ads > 0.5 { zero } else { zero.min(25.0) };
    let muzzle = muzzles.iter().find(|(_, parent)| vms.get(parent.parent()).is_ok_and(|v| v.0 == kind)).map(|(g, _)| g.translation()).unwrap_or(eye);
    // (Poked through something thin, it still has to go through it.)
    let out = muzzle - eye;
    let origin = if blind > 0.3 {
        // From where your arms have got it to: what you're behind is between it and your eye.
        eye + ct.rotation() * (blind_reach(hands.blind) + Vec3::NEG_Z * 0.3)
    } else if colliders.raycast(eye, out.normalize_or(Vec3::NEG_Z), out.length()).is_some() {
        eye
    } else {
        muzzle
    };
    let aim = barrel(origin, eye + sight * Vec3::NEG_Z * meet, sight, crate::ballistics::elevation(&round, speed, meet)) * Quat::from_rotation_y(r * a.cos()) * Quat::from_rotation_x(r * a.sin());
    *fired += 1;
    for n in 0..round.pellets {
        let dir = if round.pellets == 1 {
            aim * Vec3::NEG_Z
        } else {
            let pa = rng.random_range(0.0..std::f32::consts::TAU);
            let pr = rng.random::<f32>().sqrt() * stats.pellet_spread.to_radians();
            aim * Quat::from_rotation_x(pr * pa.sin()) * Quat::from_rotation_y(pr * pa.cos()) * Vec3::NEG_Z
        };
        // One in three rifle rounds is a tracer.
        let traced = if round.pellets > 1 { n < 3 } else { *fired % 3 == 0 };
        let b = crate::ballistics::Bullet::new(origin, dir.normalize(), speed, round, true, None);
        crate::ballistics::spawn_bullet(&mut commands, &fx, b, muzzle, traced);
    }

    // Recoil comes in stages: the butt into your shoulder and the muzzle up round it (rig.rs),
    // then your view climbing after them. A third of that climb is yours to pull down; the rest
    // settles once you let up. The first shots of a burst climb, then you're leaning into it and
    // it wanders.
    let n = hands.string;
    hands.string += 1;
    player.since_shot = 0.0;
    let stance = 1.0 - 0.18 * player.crouch;
    let stance = (stance + (0.55 - stance) * player.prone) * (1.0 - 0.38 * player.rest);
    let legs = inv.hand_item().map_or(1.0, |i| crate::guns::fit(i).rested);
    let stance = stance * (1.0 + (legs - 1.0) * player.prone.max(player.rest));
    let tired = 1.0 + 0.35 * (1.0 - vitals.arms / 100.0);
    let hold = stance * tired * player.knack.kick * round.kick * (0.8 + 0.2 * body.shakes().min(2.5)) * if hands.ads > 0.5 { 0.8 } else { 1.0 };
    // (Held out blind, it's your wrists that take it and not your shoulder or your eye.)
    let climb = (stats.rise * hold * match n { 0 => 1.0, 1..=3 => 1.15, 4..=9 => 0.72, _ => 0.45 }).to_radians() * (1.0 - 0.7 * blind);
    let side = -stats.drift * (n.min(6) as f32 / 6.0) + stats.wander * (0.7 + 0.08 * n.min(8) as f32) * rng.random_range(-1.0..1.0f32);
    let side = (side * hold).to_radians();
    // (Enough practice and all of it settles.)
    let yours = if player.knack.top.settle { 0.0 } else { 0.34 };
    player.kick += Vec2::new(side, climb * yours);
    player.recoil_hold += Vec2::new(0.0, climb * (1.0 - yours));
    player.recoil.knock(Vec2::new(side * 0.5, climb * 0.5), 3.2, 0.72);
    let grip = Hold { ergo: (stats.ergo + player.knack.ergo).min(100.0), heft: stats.heft, handgun: kind.is_handgun() };
    // Away from your shoulder and cheek it jumps about a good deal more.
    let loose = 1.0 - hands.ads + 1.2 * blind;
    let flip = (stats.flip * hold * (1.0 + 0.75 * loose)).to_radians();
    hands.rig.kick(stats.shove * hold * (1.0 + 0.35 * loose), flip, flip * rng.random_range(-0.3..0.3f32), rng.random_range(-1.0..1.0f32), &grip);
    player.shake = player.shake.max(0.12 + stats.rise * 0.1);

    spawn_flash_light(&mut commands, muzzle + aim * Vec3::NEG_Z * 0.3, if stats.loud < 50.0 { exposure.ev100 - 2.0 } else { exposure.ev100 });
    if stats.loud < 50.0 {
        hands.flash = 0.0;
    }
    shots.write(Gunshot { pos: origin, by_player: true, crack: None, loud: stats.loud, gun: Some(kind) });
}

pub enum ShotTarget {
    Scav(Entity, bool),
    World(Surface),
}

pub struct ShotHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub target: ShotTarget,
}

/// The first thing along a line: characters, colliders or the ground. For blades and tools
/// (bullets fly in ballistics.rs).
pub fn cast_shot(origin: Vec3, dir: Vec3, max: f32, colliders: &Colliders, terrain: &Terrain, scavs: &mut Query<(Entity, &Transform, &mut Scav)>) -> Option<ShotHit> {
    let mut best: Option<(f32, ShotHit)> = None;
    for (e, tr, s) in scavs.iter() {
        if s.dead {
            continue;
        }
        if let Some((t, head)) = ray_body(origin, dir, tr.translation + s.tail, tr.translation + s.skull, if s.tail == Vec3::ZERO { 0.3 } else { 0.2 }) {
            if t < max && best.as_ref().is_none_or(|b| t < b.0) {
                best = Some((t, ShotHit { point: origin + dir * t, normal: -dir, target: ShotTarget::Scav(e, head) }));
            }
        }
    }
    if let Some(h) = colliders.raycast(origin, dir, max) {
        if best.as_ref().is_none_or(|b| h.dist < b.0) {
            let surface = crate::ballistics::substance(h.kind, h.entity.and_then(|e| colliders.made_of(e)));
            best = Some((h.dist, ShotHit { point: h.point, normal: h.normal, target: ShotTarget::World(surface) }));
        }
    }
    if let Some((t, n)) = terrain.raycast(origin, dir, max) {
        if best.as_ref().is_none_or(|b| t < b.0) {
            best = Some((t, ShotHit { point: origin + dir * t, normal: n, target: ShotTarget::World(Surface::Dirt) }));
        }
    }
    best.map(|b| b.1)
}

/// The cards of a muzzle flash, in the muzzle's frame (barrel along -Z): the star across the
/// muzzle and two flame fins at right angles reaching forward from it.
fn flash_parts(fx: &FxAssets) -> [(Handle<Mesh>, Handle<StandardMaterial>, Transform); 3] {
    let fin = |rz: f32| Transform::from_xyz(0.0, 0.0, -0.17).with_rotation(Quat::from_rotation_z(rz) * Quat::from_rotation_y(PI / 2.0));
    [
        (fx.flash_face.clone(), fx.flash_face_mat.clone(), Transform::from_xyz(0.0, 0.0, -0.02)),
        (fx.flash_fin.clone(), fx.flash_fin_mat.clone(), fin(0.0)),
        (fx.flash_fin.clone(), fx.flash_fin_mat.clone(), fin(PI / 2.0)),
    ]
}

/// A muzzle flash that lasts a couple of frames, for guns other than the player's own (whose
/// flash is part of the view model).
#[derive(Component)]
pub struct ShortFx(pub f32);

pub fn spawn_muzzle_flash(commands: &mut Commands, fx: &FxAssets, at: Vec3, dir: Vec3, rng: &mut impl Rng) {
    let rot = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_z(rng.random_range(0.0..PI));
    commands
        .spawn((Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(rng.random_range(1.1..1.6))), Visibility::default(), ShortFx(0.05)))
        .with_children(|f| {
            for (mesh, mat, t) in flash_parts(fx) {
                f.spawn((Mesh3d(mesh), MeshMaterial3d(mat), t, NotShadowCaster, NotShadowReceiver));
            }
        });
}

/// A broken bit of something: an uneven eight-sided lump with flat faces, about `half` across each
/// way from its middle.
fn shard(seed: u32, half: Vec3) -> Mesh {
    // How far each corner sticks out, uneven but the same every time.
    let k = |i: u32| 0.62 + 0.38 * ((seed * 7 + i * 13) as f32 * 1.7).sin();
    let c = [Vec3::X * k(0), Vec3::Z * k(1), Vec3::NEG_X * k(2), Vec3::NEG_Z * k(3), Vec3::Y * k(4), Vec3::NEG_Y * k(5)].map(|v| v * half);
    let mut pos: Vec<[f32; 3]> = Vec::with_capacity(24);
    for i in 0..4 {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        pos.extend([b, a, c[4], a, b, c[5]].map(|v| v.to_array()));
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_computed_flat_normals()
}

pub fn spawn_impact(commands: &mut Commands, fx: &FxAssets, at: Vec3, normal: Vec3, surface: Surface, rng: &mut impl Rng) {
    let mat = match surface {
        Surface::Dirt => fx.dirt.clone(),
        Surface::Wood => fx.wood.clone(),
        Surface::Stone => fx.stone.clone(),
        Surface::Metal => fx.steel.clone(),
        Surface::Flesh => fx.flesh.clone(),
    };
    let bits: &[Handle<Mesh>] = if surface == Surface::Wood { &fx.splinters } else { &fx.chips };
    let turn = |rng: &mut dyn FnMut() -> f32| Vec3::new(rng(), rng(), rng());
    for i in 0..9 {
        let v = (normal + Vec3::new(rng.random_range(-0.8..0.8), rng.random_range(-0.2..0.9), rng.random_range(-0.8..0.8))).normalize() * rng.random_range(1.2..4.2);
        // Mostly crumbs, with one or two bits big enough to follow.
        let size = if i < 2 { rng.random_range(1.0..1.7) } else { rng.random_range(0.35..0.8) };
        let spin = turn(&mut || rng.random_range(-14.0..14.0));
        commands.spawn((
            Mesh3d(bits[i % bits.len()].clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(at + normal * 0.03).with_rotation(Quat::from_scaled_axis(spin)).with_scale(Vec3::splat(size)),
            Particle { vel: v, life: rng.random_range(0.4..0.9), spin },
            NotShadowCaster,
        ));
    }
}

pub fn spawn_flash_light(commands: &mut Commands, at: Vec3, ev100: f32) {
    commands.spawn((
        PointLight { color: Color::srgb(1.0, 0.75, 0.45), intensity: (40.0 * 2f32.powf(ev100)).max(600.0), range: 18.0, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(at),
        ShortLight(0.045),
    ));
}

#[allow(clippy::too_many_arguments)]
fn melee(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut hands: ResMut<Hands>,
    mut inv: ResMut<Inventory>,
    mut vitals: ResMut<Vitals>,
    mut players: Query<&mut Player>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut colliders: ResMut<Colliders>,
    terrain: Res<Terrain>,
    mut nodes: Query<(&mut ResourceNode, &Transform, Option<&crate::world::TreeLook>)>,
    mut scavs: Query<(Entity, &Transform, &mut Scav)>,
    world: Res<WorldAssets>,
    fx: Res<FxAssets>,
    mut rng: ResMut<WorldRng>,
    (mut notify, mut sfx, mut locks, mut chopped, mut hewn, mut hacked, kept): (MessageWriter<Notify>, MessageWriter<Sfx>, Query<&mut crate::locks::Locked>, MessageWriter<crate::felling::Blow>, MessageWriter<crate::building::Hewn>, MessageWriter<crate::salvage::Hacked>, Res<crate::save::Kept>),
) {
    let kind = hands.kind;
    if !matches!(kind, HandKind::Hatchet | HandKind::Pickaxe) {
        return;
    }
    let dt = time.delta_secs();
    if hands.swing.is_none() && mouse.pressed(MouseButton::Left) && vitals.arms > 4.0 && hands.raise > 0.8 && hands.busy < 0.3 && hands.run < 0.5 {
        (hands.swing, hands.bite) = (Some((0.0, false)), false);
        hands.vary = rng.0.random_range(-1.0..1.0);
        sfx.write(Sfx { kind: SfxKind::Swing, at: None });
        vitals.arms -= 6.0 * players.single().map_or(1.0, |p| p.knack.swing);
        vitals.winded = vitals.winded.max(0.5);
    }
    let mut bit = false;
    let (_, strike, swing) = beat(kind);
    let Some((t, done)) = hands.swing.as_mut() else { return };
    *t += dt;
    if *t >= strike && !*done {
        *done = true;
        let Ok(ct) = cam.single() else { return };
        let (o, d) = (ct.translation(), ct.forward().as_vec3());
        let rng = &mut rng.0;
        let tool = if kind == HandKind::Hatchet { ItemId::Hatchet } else { ItemId::Pickaxe };
        let reach = 2.3;
        if let Some(h) = cast_shot(o, d, reach, &colliders, &terrain, &mut scavs) {
            bit = true;
            if let Ok(mut p) = players.single_mut() {
                p.shake = if kind == HandKind::Pickaxe { 0.5 } else { 0.35 };
            }
            match h.target {
                ShotTarget::Scav(e, head) => {
                    // Your own people get out of the way of it.
                    if let Ok((_, tr, mut s)) = scavs.get_mut(e)
                        && s.side != crate::factions::Side::Yours
                    {
                        use crate::health::Part;
                        let (strong, assassin) = players.single().map_or((1.0, false), |p| (p.knack.blow, p.knack.top.backstab));
                        // From behind, someone who doesn't know you're there can't brace for it.
                        let unseen = !s.sees && s.awareness < 0.8 && (tr.rotation * Vec3::NEG_Z).dot(d) > 0.3;
                        let strong = strong * if unseen { if assassin { 20.0 } else { 1.6 } } else { 1.0 };
                        if !s.dead {
                            s.struck = (s.struck.0 + 1, h.point.distance(o));
                        }
                        // A blade ignores armour's rating but not the plate in front of it.
                        hit_scav(&mut s, if head { Part::Head } else { Part::Chest }, if head { 32.0 } else { 42.0 } * strong, 12.0, o, rng);
                        s.by_player = true;
                    }
                    spawn_impact(&mut commands, &fx, h.point, -d, Surface::Flesh, rng);
                    sfx.write(Sfx { kind: SfxKind::Hit(Surface::Flesh), at: Some(h.point) });
                }
                ShotTarget::World(surface) => {
                    spawn_impact(&mut commands, &fx, h.point, h.normal, surface, rng);
                    sfx.write(Sfx { kind: SfxKind::Hit(surface), at: Some(h.point) });
                    if let Some(rh) = colliders.raycast(o, d, reach) {
                        if let Some(e) = rh.entity {
                            let mut heard = 0.0;
                            // Something you've built and thought better of (building.rs).
                            hewn.write(crate::building::Hewn(e));
                            hacked.write(crate::salvage::Hacked { car: e, at: h.point, normal: h.normal, dir: d, tool });
                            if let Ok(mut l) = locks.get_mut(e) {
                                heard = crate::locks::CLATTER;
                                if let Some(say) = crate::locks::strike(&mut l, tool) {
                                    notify.write(Notify(say.into()));
                                }
                            } else if nodes.contains(e) {
                                heard = 24.0;
                            }
                            if let Ok(mut p) = players.single_mut() {
                                p.clatter = p.clatter.max(heard);
                            }
                            if let Ok((mut node, tr, look)) = nodes.get_mut(e) {
                                let was = node.hp;
                                let knack = players.single().map_or((1.0, 1.0), |p| (p.knack.haul, if p.knack.top.fell { 2.0 } else { 1.0 }));
                                // (And it's for the server to say when it comes down.)
                                let knack = if kept.online { (1.0, if node.hp < 30.0 { 0.01 } else { 1.0 }) } else { knack };
                                let got = harvest_hit(&mut commands, &mut colliders, &terrain, e, &mut node, tr, look, o, tool, &world, knack, rng);
                                if node.hp < was {
                                    chopped.write(crate::felling::Blow { node: e, kind: node.kind, at: h.point, normal: h.normal, dir: d, left: (node.hp / node.max).max(0.0), theirs: false });
                                }
                                match got {
                                    // (In a raid, what comes off it is for the server to give you.)
                                    Ok(_) if kept.online => {}
                                    Ok(yields) => {
                                        for (id, n) in yields {
                                            if inv.add(Item::new(id, n)).is_some() {
                                                notify.write(Notify("Inventory full".into()));
                                            } else {
                                                notify.write(Notify(format!("+{} {}", n, id.def().name.to_lowercase())));
                                            }
                                        }
                                    }
                                    Err(msg) if !msg.is_empty() => {
                                        notify.write(Notify(msg.into()));
                                    }
                                    Err(_) => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let over = *t >= swing;
    hands.bite |= bit;
    if over {
        hands.swing = None;
    }
}

/// When a blow's wound up, when it lands, and when the arms are back where they were. A pickaxe is
/// slower than a hatchet, and does more each time (world.rs).
fn beat(kind: HandKind) -> (f32, f32, f32) {
    if kind == HandKind::Pickaxe { (0.27, 0.385, 0.95) } else { (0.145, 0.24, 0.66) }
}

/// How fast things go down out of your hands: an eighth of a second and they're gone.
const STOW: f32 = 5.5;

/// How long something takes to come up: a pistol's quick, a machine gun has to be hauled.
fn draw_secs(kind: HandKind, stats: Option<&GunStats>) -> f32 {
    match stats {
        Some(_) if kind.is_handgun() => 0.34,
        Some(g) => 0.36 + 0.16 * (crate::rig::heft(g.ergo) - 0.35).clamp(0.0, 1.25),
        None => 0.36,
    }
}

/// How far off its place something is on the way up, or down again (`up` from 0 to 1), as you see
/// it. A long gun comes off your back: butt first, muzzle low and rolled over, turning in towards
/// the front as it rises. A pistol comes up from the hip and is pushed out. A tool swings up by
/// its handle.
fn drawn(kind: HandKind, up: f32) -> Transform {
    use crate::terrain::smoothstep as ramp;
    // It rises first, then turns to the front, and settles a touch past its place.
    let rise = (1.0 - up / 0.78).max(0.0).powi(2);
    let turn = 1.0 - ramp(0.12, 0.92, up);
    let past = (ramp(0.55, 0.8, up) - ramp(0.8, 1.0, up)) * 0.5;
    let (from, tip) = if kind.is_handgun() {
        (Vec3::new(0.10, -0.40, 0.16), Vec3::new(-0.95, -0.12, -0.35))
    } else if kind.is_gun() {
        (Vec3::new(0.16, -0.46, 0.10), Vec3::new(-0.62, -0.42, -0.70))
    } else {
        (Vec3::new(0.12, -0.55, 0.06), Vec3::new(-0.80, 0.10, -0.45))
    };
    let at = from * rise + Vec3::new(0.0, 0.010, 0.0) * past;
    let r = tip * turn + Vec3::new(0.05, 0.0, 0.03) * past;
    // Turned about the hands, not about your eye.
    let hold = hip_pose(kind).translation;
    let q = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
    Transform { translation: at + hold - q * hold, rotation: q, ..default() }
}

/// A blow with the hatchet or the pickaxe, `t` seconds in, as you see it: back over the shoulder,
/// down and across with all your weight, then either stopped dead in what it hit and pulled free,
/// or carried on past and brought round again.
/// `vary` (-1 to 1) leans each blow a little differently, so no two in a row look the same.
fn swing_pose(kind: HandKind, t: f32, bite: bool, vary: f32) -> (Vec3, Quat) {
    use crate::terrain::smoothstep as ramp;
    let pick = kind == HandKind::Pickaxe;
    let (wound, strike, swing) = beat(kind);
    // (place, turn) with it wound up, at the moment it lands, and at the end of a miss.
    let (mut back, mut hit, past) = if pick {
        // Up past your ear until the head's out of sight, then the whole weight of it down in front, at
        // arm's length and turned enough that both hands show on the handle.
        (
            (Vec3::new(0.02, 0.16, -0.08), Vec3::new(0.85, 0.10, -0.35)),
            (Vec3::new(-0.12, 0.0, -0.34), Vec3::new(-0.55, 0.60, 0.50)),
            (Vec3::new(-0.17, -0.17, -0.28), Vec3::new(-0.80, 0.70, 0.60)),
        )
    } else {
        // From over the right shoulder, down to the left, the edge landing where you're looking. The arm
        // comes in from low on the right, so where the sleeve ends stays out of a 21:9 picture too.
        (
            (Vec3::new(0.06, 0.15, 0.06), Vec3::new(0.75, -0.30, -0.40)),
            (Vec3::new(-0.13, 0.027, -0.108), Vec3::new(-0.59, 0.485, 0.54)),
            (Vec3::new(-0.20, -0.24, -0.05), Vec3::new(-0.95, 0.75, 0.70)),
        )
    };
    back.0 += Vec3::new(0.025, 0.012, 0.0) * vary;
    back.1 += Vec3::new(0.06, 0.05, -0.10) * vary;
    hit.0 += Vec3::new(0.012, 0.006, 0.0) * vary;
    hit.1 += Vec3::new(0.02, 0.03, -0.05) * vary;
    let mix = |a: (Vec3, Vec3), b: (Vec3, Vec3), k: f32| (a.0.lerp(b.0, k), a.1.lerp(b.1, k));
    let still = (Vec3::ZERO, Vec3::ZERO);
    let (at, r) = if t < wound {
        let (mut p, mut q) = mix(still, back, ramp(0.0, wound, t));
        if pick {
            // It dips first, as the knees and shoulders get under the weight.
            let dip = (std::f32::consts::PI * (t / (wound * 0.5)).min(1.0)).sin();
            p += Vec3::new(0.0, -0.035, 0.012) * dip;
            q.x -= 0.07 * dip;
        }
        (p, q)
    } else if t < strike {
        // Slow to start and fastest as it lands.
        let k = (t - wound) / (strike - wound);
        mix(back, hit, k * k)
    } else {
        let u = t - strike;
        let rest = swing - strike;
        if bite && pick {
            // The point's in the rock: the handle rings, then you lean on it and lever until a piece
            // gives, and it comes away with a jerk.
            let ring = (u * 105.0).sin() * (-u * 26.0).exp() * 0.055;
            let lever = ramp(0.08, 0.21, u) * (1.0 - ramp(0.21, 0.27, u));
            let give = ramp(0.21, 0.26, u) * (1.0 - ramp(0.27, 0.40, u));
            let (mut p, mut q) = mix(hit, still, ramp(0.22, rest, u));
            q += Vec3::new(ring - 0.13 * lever + 0.12 * give, 0.03 * lever, ring * 0.5 + 0.09 * lever * (1.0 + vary));
            // It swings back low, past your knees, so the arms never fill the view.
            let low = (std::f32::consts::PI * ((u - 0.22) / (rest - 0.22)).clamp(0.0, 1.0)).sin();
            p += Vec3::new(0.0, -0.022 * lever + 0.018 * give - 0.13 * low, -0.012 * lever + 0.035 * give);
            (p, q)
        } else if bite {
            // Stuck: it shudders, then has to be worked loose before it comes back.
            let ring = (u * 95.0).sin() * (-u * 22.0).exp() * 0.05;
            let (mut p, mut q) = mix(hit, still, ramp(0.13, rest, u));
            let loose = ramp(0.07, 0.14, u) * (1.0 - ramp(0.14, 0.26, u));
            q += Vec3::new(ring + 0.10 * loose, 0.0, ring * 0.6 - 0.10 * loose);
            p += Vec3::new(0.0, 0.0, 0.03 * loose);
            (p, q)
        } else {
            let on = 1.0 - (1.0 - (u / 0.13).min(1.0)).powi(2);
            let (p, q) = mix(hit, past, on);
            mix((p, q), still, ramp(0.12, rest, u))
        }
    };
    (at, Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z))
}

/// How long looking a gun over takes.
const INSPECT_SECS: f32 = 4.4;

/// Where the model of a gun stands in its view model.
fn kit_at(kind: HandKind) -> Vec3 {
    crate::arsenal::model(kind).map_or(Vec3::Z * crate::guns::AK_NOTCH_Z, |m| m.grip())
}

/// A gun held up so that what's stamped into it can be read: `at` on the model, square to your eye.
fn read_pose(kind: HandKind, at: Vec3) -> Transform {
    let far = if kind.is_handgun() { 0.20 } else { 0.235 };
    // The left side to you, muzzle a little up, and the top leaning away to catch the light.
    let turn = Quat::from_rotation_z(-0.13) * Quat::from_rotation_x(-0.10) * Quat::from_rotation_y(1.12);
    Transform::from_translation(Vec3::new(-0.012, -0.030, -far) - turn * (kit_at(kind) + at)).with_rotation(turn)
}

/// Eases the gun towards showing its left side, then its right, then back: how far each is on.
fn hands_over(turned: &mut (f32, f32), t: Option<f32>, dt: f32) {
    let want = match t {
        Some(t) if t < 2.4 => (1.0, 0.0),
        Some(t) if t < 4.1 => (0.0, 1.0),
        _ => (0.0, 0.0),
    };
    let k = 1.0 - (-dt * 7.0).exp();
    turned.0 += (want.0 - turned.0) * k;
    turned.1 += (want.1 - turned.1) * k;
}

pub fn animate_view_model(
    time: Res<Time>,
    mode: Res<UiMode>,
    mut hands: ResMut<Hands>,
    players: Query<&Player>,
    mut root: Query<&mut Transform, (With<ViewRoot>, Without<ViewModel>)>,
    mut vms: Query<(&ViewModel, &mut Transform), Without<ViewRoot>>,
    mut flashes: Query<(&mut Visibility, &mut Transform), (With<MuzzleFlash>, Without<ViewRoot>, Without<ViewModel>)>,
    mut rng: ResMut<WorldRng>,
    (bench, inv): (Res<crate::bench::Bench>, Res<Inventory>),
    (build, mut was): (Res<crate::building::BuildState>, Local<(crate::gun_anim::Doing, f32)>),
) {
    let dt = time.delta_secs();
    let held = inv.hand_item();
    let p = players.single().ok();
    let (bob, pitch) = p.map(|p| (p.bob, p.pitch)).unwrap_or((0.0, 0.0));
    hands.kick = (hands.kick - dt * 9.0).max(0.0);
    // Shown on the frame the shot was fired however long that frame is (at low frame rates the
    // flash would otherwise time out before it's ever drawn).
    let on = hands.flash > 0.0;
    hands.flash -= dt;
    let kind = hands.kind;
    // Magazines knock and bolts slam: each gives the gun a jolt as it happens.
    let (what, u) = crate::gun_anim::doing(&hands);
    let from = if was.0 == what && was.1 <= u { was.1 } else { 0.0 };
    for m in crate::gun_anim::moments(kind, what).into_iter().filter(|m| m.at > from && m.at <= u) {
        hands.rig.carry.shove(m.shove);
        hands.rig.roll.shove(m.roll);
        hands.rig.swing.shove(Vec2::new(0.0, m.nose));
    }
    *was = (what, u);
    for (vm, mut tr) in &mut vms {
        if let Some((old, up)) = hands.away.filter(|(k, _)| *k == vm.0) {
            *tr = drawn(old, up).mul_transform(hip_pose(old));
            continue;
        }
        if vm.0 != kind {
            continue;
        }
        let hip = hip_pose(kind);
        let ads = ads_pose(kind, held);
        let a = hands.ads;
        let mut t = Transform { translation: hip.translation.lerp(ads.translation, a), rotation: hip.rotation.slerp(ads.rotation, a), ..default() };
        // The way up to the eye isn't a straight line: it dips into the shoulder first.
        let mid = 4.0 * a * (1.0 - a);
        t.translation += Vec3::new(0.004, -0.013, 0.012) * mid;
        // Alive, even standing still: your chest lifts it and lets it down, never twice quite the
        // same. Looking at your feet brings it in to you; looking up, it hangs a little lower.
        if kind.is_gun() {
            let loose = 1.0 - 0.88 * a;
            let now = time.elapsed_secs();
            let chest = (now * 1.45).sin() * 0.75 + (now * 0.83 + 1.3).sin() * 0.35;
            t.translation += Vec3::new((now * 0.61).sin() * 0.0009, chest * 0.0021, (now * 1.45 - 0.9).sin() * 0.0011) * loose;
            t.rotation *= Quat::from_euler(EulerRot::XYZ, chest * 0.0042 * loose, (now * 0.53 + 2.0).sin() * 0.003 * loose, (now * 0.71).sin() * 0.005 * loose);
            let look = pitch.clamp(-1.2, 1.2);
            t.translation += Vec3::new(0.0, -0.020 * look.max(0.0) + 0.012 * look.min(0.0), -0.030 * look.min(0.0)) * (1.0 - a);
        }
        // Everything the springs have to say.
        let rig = &hands.rig;
        t.translation += rig.carry.x + rig.push.x * Vec3::new(1.0, 1.0, 1.0 - 0.25 * a);
        t.rotation *= Quat::from_rotation_z(rig.roll.x + 0.10 * mid);
        // Carried low across the body while running (or building), easing in and out.
        let low = if build.active { 1.0 } else { hands.run };
        if low > 0.001 {
            // Your arms pump with your legs, one stride to each side, and the gun drops as each boot
            // lands. Its muzzle is always a little late.
            let run = if build.active { 0.0 } else { 1.0 };
            let (side, late, fall) = (bob.sin() * run, (bob - 0.7).sin() * run, (bob * 2.0).cos() * run);
            t.translation += Vec3::new(-0.05 + 0.030 * side, -0.06 - (0.5 + 0.5 * fall) * 0.022, 0.04 + 0.016 * (bob * 2.0 + 0.9).sin() * run) * low;
            t.rotation = t.rotation.slerp(t.rotation * Quat::from_euler(EulerRot::XYZ, -0.35 - 0.05 * fall, 0.6 + 0.085 * late, 0.2 + 0.10 * late), low);
        }
        // Held out at arm's length: laid over on its side above your head, or canted round a corner.
        let (side, over) = (hands.blind.x, hands.blind.y);
        if hands.blind != Vec2::ZERO && kind.is_gun() {
            let k = hands.blind.length().min(1.0);
            let to = Vec3::new(0.06 * over + 0.30 * side, 0.15 * over - 0.08 * side.abs(), -0.42 * over - 0.50 * side.abs()) / (over + side.abs()).max(k);
            t.translation = t.translation.lerp(to, k);
            t.rotation *= Quat::from_euler(EulerRot::ZYX, 0.9 * over - 0.5 * side, 0.0, 0.15 * over);
        }
        // Something in front of the muzzle: drawn straight back first, then tipped up out of the
        // way, or down if you're looking up.
        if kind.is_gun() {
            let (back, w) = (hands.rig.tucked(), hands.wall);
            let up = 1.0 - 2.0 * crate::terrain::smoothstep(0.45, 0.75, pitch);
            t.translation += Vec3::new(0.0, -0.2 * back - 0.03 * w, back);
            t.rotation = Quat::from_rotation_x(0.75 * w * up) * t.rotation;
        }
        // Reloading, checking the magazine or the chamber, or clearing a jam: brought up and
        // tipped over, so you see what the other hand is doing.
        if let Some(pose) = crate::gun_anim::pose(&hands, hip) {
            pose.held(&mut t);
        }
        if kind.is_gun() {
            hands.small.held(&mut t);
        }
        let looking = hands.inspect;
        hands_over(&mut hands.turned, looking, dt);
        if hands.turned.0.max(hands.turned.1) > 0.001 && kind.is_gun() {
            let [(l1, r1), (l2, r2)] = if kind.is_handgun() {
                [(Vec3::new(-0.08, 0.06, 0.06), Vec3::new(0.20, 0.85, 0.20)), (Vec3::new(-0.16, 0.05, 0.06), Vec3::new(0.20, -0.70, -0.40))]
            } else {
                [(Vec3::new(-0.06, 0.055, -0.13), Vec3::new(0.25, 0.85, 0.48)), (Vec3::new(-0.20, 0.06, -0.12), Vec3::new(0.22, -0.68, -0.55))]
            };
            let (a, b) = hands.turned;
            // Close enough to read what's stamped on it, if anything is.
            let spot = held.and_then(|i| crate::marking::spot(i.id));
            let a = if let Some(at) = spot {
                let near = read_pose(kind, at);
                let a = a * a * (3.0 - 2.0 * a);
                t.translation = t.translation.lerp(near.translation, a);
                t.rotation = t.rotation.slerp(near.rotation, a);
                0.0
            } else {
                a
            };
            t.translation += l1 * a + l2 * b;
            let r = r1 * a + r2 * b;
            t.rotation *= Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
        }
        if hands.busy > 0.001 {
            t.translation.y -= hands.busy * 0.55;
            t.rotation *= Quat::from_rotation_x(-0.5 * hands.busy);
        }
        if let Some((s, _)) = hands.swing {
            let (at, turn) = swing_pose(kind, s, hands.bite, hands.vary);
            t.translation += at;
            t.rotation = turn * t.rotation;
        }
        if hands.raise < 1.0 {
            t = drawn(kind, hands.raise).mul_transform(t);
        }
        if bench.open && kind.is_gun() {
            // On the modding bench: side-on in front of you, muzzle to the right.
            let (mut mid, mut len) = bench_frame(kind);
            if let Some(it) = held {
                // Room for whatever is on the muzzle.
                let further = crate::guns::muzzle_shift(it.id, &it.mods); // forward is -Z
                (mid.z, len) = (mid.z + further * 0.5, len - further);
            }
            t = bench.pose(mid, len);
        } else if kind.is_gun() {
            // Swung about the eye, so the sights stay lined up while they wander off the middle.
            t = Transform::from_rotation(Quat::from_rotation_y(hands.point.x) * Quat::from_rotation_x(hands.point.y)) * t;
        }
        *tr = t;
    }
    if let Ok(mut r) = root.single_mut() {
        *r = p.filter(|_| !bench.open).map_or(Transform::IDENTITY, |p| p.gun_view());
        if *mode == UiMode::Dead {
            r.translation.y -= 4.0; // it falls from your hands
        }
    }
    let rng = &mut rng.0;
    for (mut vis, mut t) in &mut flashes {
        *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
        if on {
            // Sized for the view model, a hand's width from the muzzle.
            t.scale = Vec3::splat(0.9 * rng.random_range(0.75..1.35));
        }
    }
}

fn update_fx(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut parts: Query<(Entity, &mut Particle, &mut Transform)>,
    mut lights: Query<(Entity, &mut ShortLight)>,
    mut flashes: Query<(Entity, &mut ShortFx)>,
) {
    let dt = time.delta_secs();
    for (e, mut f) in &mut flashes {
        f.0 -= dt;
        if f.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut p, mut t) in &mut parts {
        p.life -= dt;
        p.vel.y -= 12.0 * dt;
        t.translation += p.vel * dt;
        t.rotation = Quat::from_scaled_axis(p.spin * dt) * t.rotation;
        let floor = terrain.height(t.translation.x, t.translation.z);
        if t.translation.y < floor {
            t.translation.y = floor;
            p.vel *= 0.3;
            p.spin *= 0.3;
        }
        t.scale *= 1.0 - dt * 1.2;
        if p.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut l) in &mut lights {
        l.0 -= dt;
        if l.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::Piece;
    use crate::physics::{ColKind, Collider, Shape};

    fn around(boxes: &[(Vec3, Vec3)]) -> Colliders {
        let mut c = Colliders::default();
        for (i, (pos, half)) in boxes.iter().enumerate() {
            c.add(Collider { entity: Entity::from_raw_u32(i as u32 + 1).unwrap(), pos: *pos, shape: Shape::Box { half: *half, yaw: 0.0 }, kind: ColKind::Rampart, solid: true });
        }
        c
    }

    #[test]
    fn weapons_come_up_and_blows_go_round_without_a_jump() {
        let tip = |t: Transform| t.transform_point(Vec3::NEG_Z * 0.5);
        for k in [HandKind::Rifle, HandKind::Pistol, HandKind::Hatchet, HandKind::Pickaxe] {
            let up = |i: i32| tip(drawn(k, i as f32 / 200.0).mul_transform(hip_pose(k)));
            for i in 0..200 {
                assert!(up(i).distance(up(i + 1)) < 0.03, "{k:?} jumps at {i} on the way up");
            }
            assert!(up(0).y < -0.6 && up(200).distance(tip(hip_pose(k))) < 1e-4, "{k:?} starts out of sight and ends in its place");
        }
        for (k, bite, vary) in [HandKind::Hatchet, HandKind::Pickaxe].into_iter().flat_map(|k| [false, true].into_iter().flat_map(move |b| [-1.0, 0.0, 1.0].map(|v| (k, b, v)))) {
            let at = |i: i32| {
                let (p, q) = swing_pose(k, beat(k).2 * i as f32 / 400.0, bite, vary);
                tip(Transform { translation: p, rotation: q, ..default() })
            };
            for i in 0..400 {
                assert!(at(i).distance(at(i + 1)) < 0.05, "{k:?} jumps at {i} ({bite})");
            }
            assert!(at(0).distance(at(400)) < 0.01);
        }
    }

    #[test]
    fn guns_rest_on_sills_and_sandbags_but_not_on_air() {
        let flat = |_: f32, _: f32| 0.0;
        let p = Player::default();
        let stand = Vec3::Y * p.eye();
        let crouch = Vec3::Y * Player { crouch: 1.0, ..default() }.eye();
        let lie = Vec3::Y * Player { prone: 1.0, ..default() }.eye();
        // In the open: only the ground helps, and only lying down.
        let open = Colliders::default();
        assert_eq!(gun_rest(&open, flat, stand, Vec3::NEG_Z), 0.0);
        assert_eq!(gun_rest(&open, flat, crouch, Vec3::NEG_Z), 0.0);
        assert_eq!(gun_rest(&open, flat, lie, Vec3::NEG_Z), 1.0);
        // Up against a firing slit you built, standing on the floor 0.2 m up.
        let slit: Vec<_> = crate::carpentry::boxes(Piece::Loophole, 0.0).into_iter().map(|(c, h)| (c - Vec3::Z * 0.55, h)).collect();
        assert_eq!(gun_rest(&around(&slit), flat, stand, Vec3::NEG_Z), 1.0);
        // Crouched behind something waist high, and beside a corner.
        assert_eq!(gun_rest(&around(&[(Vec3::new(0.0, crouch.y * 0.5 - 0.1, -0.6), Vec3::new(1.0, crouch.y * 0.5 - 0.1, 0.2))]), flat, crouch, Vec3::NEG_Z), 1.0);
        assert_eq!(gun_rest(&around(&[(Vec3::new(1.25, 1.0, -0.5), Vec3::new(1.0, 1.0, 0.5))]), flat, stand, Vec3::NEG_Z), 0.55);
    }
}
