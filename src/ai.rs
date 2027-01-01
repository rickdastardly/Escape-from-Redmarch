//! Scavs: armed AI that patrol their camps, notice you, fight, search, and raid your base at night.

use crate::{
    Interact, Interactable, Notify, WorldRng,
    ballistics::{Bullet, meet_armour, spawn_bullet},
    building::{BaseInfo, StructureDamage},
    factions::{Side, Ties},
    health::Part,
    items::{Category, Item, ItemId, LootBox, LootTable, Rarity, roll_loot},
    limbs::{Cue, DROPS, Hold, Limbs, RISES},
    physics::{ColKind, Colliders},
    player::{Player, PlayerCamera},
    sky::{DayClock, ExposureState},
    spring::Spring,
    terrain::Terrain,
    weapons::{FxAssets, Gunshot, HandKind, gun, spawn_flash_light, spawn_muzzle_flash},
};
use bevy::{camera::visibility::VisibilityRange, prelude::*};
use rand::{Rng, rngs::StdRng};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Idle,
    Patrol,
    Engage,
    Search,
}

#[derive(Component)]
pub struct Scav {
    pub hp: f32,
    pub dead: bool,
    pub mode: Mode,
    pub home: Vec3,
    pub goal: Vec3,
    pub awareness: f32,
    pub last_seen: Option<Vec3>,
    pub lost_t: f32,
    pub fire_cd: f32,
    pub burst: u8,
    pub weapon: ItemId,
    pub raid: bool,
    pub stuck: f32,
    pub walk: f32,
    pub death_t: f32,
    /// Which way they fell.
    pub fall: u8,
    pub yaw: f32,
    pub think: f32,
    pub sees: bool,
    pub idle_t: f32,
    pub sidestep: f32,
    pub engaged_t: f32,
    /// Ground speed last frame (m/s), drives the walk/run animation.
    pub speed: f32,
    /// In a fight: the spot behind cover it's heading for or holding, and when to move on.
    pub cover: Option<Cover>,
    /// Out from behind it to shoot, and how long until they change their mind.
    out: bool,
    peek_t: f32,
    /// The way round whatever's between them and where they're going.
    route: crate::nav::Route,
    /// Going over a wall or through a window.
    vault: Option<crate::player::Vault>,
    pub cover_t: f32,
    /// Crouched behind cover (lower profile, crouched aim pose).
    pub crouch: bool,
    /// Flat on the ground, how far down they've got (0 to 1), and seconds before they think again about it.
    pub prone: bool,
    pub down: f32,
    prone_t: f32,
    /// Rifle shouldered: standing still in a fight.
    pub aiming: bool,
    /// Body armour worn, and its condition. Dropped with everything else when they die.
    pub vest: Option<(ItemId, f32)>,
    pub helmet: Option<(ItemId, f32)>,
    /// A backpack, with what they've picked up in it.
    pub pack: Option<ItemId>,
    /// And a rig over their armour, a hat, a mask, glasses, a headset: nothing that stops much.
    pub also: Vec<ItemId>,
    pub role: Role,
    /// One of the city chiefs (chiefs.rs).
    pub chief: Option<u8>,
    /// Whose people they are, and seconds they'll go on holding what you did against you.
    pub side: Side,
    pub riled: f32,
    /// Who they're after, if it isn't you.
    pub foe: Option<Entity>,
    /// The hits of yours they know about, and how long they'll go on answering the last of them
    /// from outside the haven (haven.rs).
    stung: (u32, f32),
    /// Goes where you go.
    pub follows: bool,
    /// How fast they go about when there's nobody to fight, if they've somewhere to be (0 if not).
    pub pace: f32,
    /// Where they live. They'll fight for it, but they've work to do: they don't go looking for one.
    pub keeps: Option<Vec3>,
    /// Holding this place: they fight from cover no further than this from here.
    pub holds: Option<(Vec2, f32)>,
    /// Parts on their gun (guns.rs).
    pub mods: Vec<ItemId>,
    /// Rounds snapping past keep heads down: over 1 they stop shooting back. Fades quickly.
    pub suppress: f32,
    /// Seconds left of holding the gun up over what they're behind and firing without looking.
    pub blind: f32,
    /// A quick step out of the line of fire: which way, and seconds left of it (below zero, seconds since).
    dash: (Vec3, f32),
    /// The hits and the near misses they've already reacted to.
    minded: (u32, f32),
    /// Fighting in the open: which way they're stepping (0 is planted, to shoot), and for how long.
    strafe: (f32, f32),
    /// On the way from one bit of cover to the next, while the others keep heads down for them.
    bound: bool,
    /// Down on a knee to lean out this time, and how many times they've leaned out from here.
    knee: bool,
    leaned: u8,
    /// The gun's down off the eye, stock still in the shoulder: nothing to shoot at just now.
    ready: bool,
    /// Hit in the leg: slower from then on. Hit in the arm: worse shots.
    pub lame: f32,
    pub shaky: f32,
    /// Just been hit: rocked back and thrown off for a moment.
    pub flinch: f32,
    /// Metres a second along the ground, and radians a second round. A body has weight: it takes a
    /// moment to get going, to stop and to turn, and it goes on a little when its legs give way.
    going: Vec3,
    turning: f32,
    /// The last round to hit them was yours.
    pub by_player: bool,
    /// How many times you've hit them, and from how far the last time.
    pub struck: (u32, f32),
    /// The last thing to hit them: in the head, and whether it was a grenade.
    pub head: bool,
    pub blast: bool,
    /// Rounds left in the gun, and seconds of a reload still to go.
    pub mag: u32,
    pub reload_t: f32,
    /// Frag grenades left, and how long before thinking of throwing one again.
    pub frags: u8,
    frag_cd: f32,
    /// In a fight with friends about: works round to your side instead of facing you.
    flank: f32,
    /// Dressings left, and seconds of putting one on still to go.
    pub meds: u8,
    heal_t: f32,
    /// Seconds of rushing you left: they heard you change magazines.
    rush: f32,
    /// Places still to look in for you, and how long they stand and look in this one.
    sweep: u8,
    look_t: f32,
    /// Something to call out (voice.rs says it, if nobody else is shouting).
    pub shout: Option<&'static str>,
    // What the body needs to know (limbs.rs).
    /// Shots fired so far, and times hit; the last hit's origin, how hard it was, and where.
    pub shots: u32,
    pub hits: u32,
    knock: (Vec3, f32, Part),
    /// How long the reload under way takes altogether.
    reload_all: f32,
    /// Winding up to throw something: seconds in, and where it's to land. `None` once it's gone.
    throw: Option<(f32, Option<Vec3>)>,
    /// The gun's in the shoulder though the legs are running.
    raised: bool,
    /// How far the gun has come up to be aimed, 0 to 1 (limbs.rs): nobody shoots from the hip.
    pub up: f32,
    /// Up or down to what they're aiming at, and where the head is turned otherwise (left, up).
    pitch: f32,
    look: Vec2,
    /// Where the muzzle is, as drawn, and the throwing hand.
    pub muzzle: Option<Vec3>,
    pub hand: Vec3,
    /// The middle of the head as drawn, from the feet.
    pub skull: Vec3,
    /// And their feet, if those aren't under them.
    pub tail: Vec3,
    /// Where they're going to pass the time, or are passing it (campworks.rs), and whether they've
    /// got there.
    pub post: Option<crate::campworks::Post>,
    pub posted: bool,
    /// Blows struck with a hammer, each of them heard (settle.rs).
    pub taps: u32,
    /// The floor of the watchtower they're up, which they stay on.
    pub perch: Option<Vec3>,
    /// Somebody in a friend's game, not ours to move (coop.rs).
    pub afar: Option<Afar>,
    /// What's landed on somebody of a friend's, to be passed on.
    pub wounds: Vec<crate::coop::Wound>,
    /// The friend whose blow was the last to land on them, if it was a friend's.
    pub by_friend: Option<u8>,
    /// A friend in a truck, whose body sits in the cab instead (coop.rs).
    pub sat: bool,
    pub looks: Looks,
}

/// Which body somebody has: one of the eight, or a face of their own by its file.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Looks {
    Body(u8),
    Face(String),
}

/// Whose they are, when they're run by a friend's game: which friend, and what that game calls
/// them (0 is the friend themselves).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Afar {
    pub friend: u8,
    pub id: u32,
}

/// How somebody's standing and what they're at, as one game tells another.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub at: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub look: [f32; 2],
    pub speed: f32,
    pub crouch: bool,
    pub aiming: bool,
    pub raised: bool,
    /// Seconds of a reload still to go, and how long it takes altogether.
    pub reload: [f32; 2],
    pub shots: u32,
    /// Firing over something with their head down.
    pub blind: bool,
    /// Gun up, but off the eye.
    pub ready: bool,
    pub prone: bool,
    /// Sat down, or busy with something.
    pub rest: Option<crate::campworks::Act>,
}

impl Pose {
    /// Part of the way from this to `b`.
    pub fn towards(&self, b: &Self, u: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * u;
        let turn = (b.yaw - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        Self {
            at: std::array::from_fn(|i| mix(self.at[i], b.at[i])),
            yaw: self.yaw + turn * u,
            pitch: mix(self.pitch, b.pitch),
            look: std::array::from_fn(|i| mix(self.look[i], b.look[i])),
            speed: mix(self.speed, b.speed),
            ..if u < 0.5 { *self } else { *b }
        }
    }
}

/// What someone is to the others.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Role {
    #[default]
    Scav,
    /// A soldier of the Garrison: better armed, better dressed, and a better shot.
    Garrison,
    /// Runs Market Row and takes a cut of everything on it.
    Sexton,
    /// Keeps close to someone.
    Guard(Entity),
}

impl Role {
    /// Enough of it for another game to go by.
    pub fn told(self) -> u8 {
        match self {
            Role::Scav => 0,
            Role::Garrison | Role::Guard(_) => 1,
            Role::Sexton => 2,
        }
    }

    pub fn heard(n: u8) -> Self {
        [Role::Scav, Role::Garrison, Role::Sexton][n.min(2) as usize]
    }
}

/// The middle of Market Row, where the Sexton walks.
pub const ROW: Vec3 = Vec3::new(-4.0, 0.0, 96.0);

impl Scav {
    /// Stuck `k` of the way over something `high` metres, to look at them (devview.rs). Where that is.
    pub fn halfway_over(&mut self, from: Vec3, to: Vec3, high: f32, k: f32) -> Vec3 {
        // (A second of it takes an hour.)
        let v = crate::player::Vault { from, to, over: from.y + high + 0.06, t: k * 3600.0, secs: 3600.0 };
        self.yaw = self.yaw_to(to - from);
        self.vault = Some(v);
        v.at()
    }

    /// Everything they've got on that shows.
    pub fn wearing(&self) -> Vec<ItemId> {
        self.vest.map(|v| v.0).into_iter().chain(self.helmet.map(|h| h.0)).chain(self.pack).chain(self.also.iter().copied()).collect()
    }

    pub(crate) fn new(home: Vec3, weapon: ItemId, raid: bool) -> Self {
        Self {
            hp: 100.0,
            dead: false,
            mode: if raid { Mode::Search } else { Mode::Idle },
            home,
            goal: home,
            awareness: 0.0,
            last_seen: if raid { Some(home) } else { None },
            lost_t: 0.0,
            fire_cd: 1.0,
            burst: 0,
            weapon,
            raid,
            stuck: 0.0,
            walk: 0.0,
            death_t: 0.0,
            fall: 0,
            yaw: 0.0,
            think: 0.0,
            sees: false,
            idle_t: 2.0,
            sidestep: 0.0,
            engaged_t: 0.0,
            speed: 0.0,
            cover: None,
            out: false,
            peek_t: 0.0,
            route: default(),
            cover_t: 0.0,
            crouch: false,
            prone: false,
            down: 0.0,
            prone_t: 0.0,
            vault: None,
            aiming: false,
            vest: None,
            helmet: None,
            pack: None,
            also: Vec::new(),
            role: Role::Scav,
            chief: None,
            side: Side::Loose,
            riled: 0.0,
            stung: (0, 0.0),
            foe: None,
            pace: 0.0,
            follows: false,
            keeps: None,
            holds: None,
            mods: Vec::new(),
            suppress: 0.0,
            blind: 0.0,
            dash: (Vec3::ZERO, -9.0),
            minded: (0, 0.0),
            strafe: (0.0, 0.0),
            bound: false,
            knee: false,
            leaned: 0,
            ready: false,
            lame: 0.0,
            shaky: 0.0,
            flinch: 0.0,
            going: Vec3::ZERO,
            turning: 0.0,
            by_player: false,
            frags: 0,
            frag_cd: 0.0,
            struck: (0, 0.0),
            head: false,
            blast: false,
            mag: weapon.magazine().map_or(8, |m| m.0 as u32),
            reload_t: 0.0,
            flank: 0.0,
            meds: 1,
            heal_t: 0.0,
            rush: 0.0,
            sweep: 0,
            look_t: 0.0,
            shout: None,
            shots: 0,
            hits: 0,
            knock: (Vec3::ZERO, 0.0, Part::Chest),
            reload_all: 1.0,
            throw: None,
            raised: false,
            up: 1.0,
            pitch: 0.0,
            look: Vec2::ZERO,
            muzzle: None,
            skull: Vec3::Y * 1.66,
            tail: Vec3::ZERO,
            post: None,
            posted: false,
            taps: 0,
            perch: None,
            afar: None,
            wounds: Vec::new(),
            by_friend: None,
            sat: false,
            looks: Looks::Body(0),
            hand: Vec3::ZERO,
        }
    }

    /// What the body should be doing. `felt` is how many shots and hits it has shown already.
    pub fn cue(&self, clip: usize, dt: f32, pos: Vec3, felt: (u32, u32)) -> Cue {
        let gun = HandKind::from_item(self.weapon);
        let prone = self.prone || crate::devview::laid();
        let hold = if crate::devview::laid() {
            Hold::Aim
        } else if self.vault.is_some() {
            Hold::Ready
        } else if self.throw.is_some() {
            Hold::Throw
        } else if self.heal_t > 0.0 && self.aiming {
            Hold::Heal
        } else if self.reload_t > 0.0 {
            Hold::Reload
        } else if self.blind > 0.0 && self.aiming {
            Hold::Blind
        } else if self.ready && self.aiming {
            Hold::Ready
        } else if self.aiming || self.raised {
            Hold::Aim
        } else if let Some(act) = self.at_rest() {
            Hold::Rest(act)
        } else if self.weapon.is_long_gun() || matches!(self.mode, Mode::Engage | Mode::Search) {
            Hold::Carry
        } else {
            Hold::Holster
        };
        let (from, hard, part) = self.knock;
        // Leaning out round the side of what they're behind.
        let lean = self.cover.filter(|c| self.out && !c.low && self.aiming).map_or(0.0, |c| (Quat::from_rotation_y(-self.yaw) * (c.peek - c.at)).x.signum());
        Cue {
            dt,
            pos,
            yaw: self.yaw,
            step: self.aiming || prone || self.vault.is_some() || matches!(hold, Hold::Rest(_)),
            crouch: self.crouch,
            prone,
            hold,
            gun,
            carry: if gun.is_handgun() { (Vec3::new(0.03, -0.26, -0.36), 0.12, -0.75) } else { carry(clip) },
            pitch: self.pitch,
            look: self.look,
            shot: (self.shots != felt.0).then_some(0.03),
            hit: (self.hits != felt.1).then_some((pos - from, hard, part)),
            reload: 1.0 - self.reload_t / self.reload_all.max(0.1),
            heal: 1.0 - self.heal_t / HEAL_SECS,
            throw: self.throw.map_or(0.0, |t| t.0 / THROW_SECS),
            shaken: (0.7 * self.suppress + 0.25 * self.shaky).min(1.0),
            lame: self.lame,
            lean,
            beat: None,
            hips: None,
            climb: self.vault.map(|v| (v.t / v.secs, v.top())),
        }
    }
}

/// Somebody to shoot at, as far as whoever's shooting is concerned.
#[derive(Clone, Copy, Debug)]
struct Mark {
    /// None is you.
    who: Option<Entity>,
    side: Side,
    at: Vec3,
    eye: Vec3,
    vel: Vec3,
    moving: f32,
    crouch: f32,
    prone: f32,
    lean: f32,
    /// In a fight already.
    roused: bool,
}

impl Mark {
    fn of(e: Entity, at: Vec3, s: &Scav) -> Self {
        let ahead = Vec3::new(-s.yaw.sin(), 0.0, -s.yaw.cos());
        Self { who: Some(e), side: s.side, at, eye: at + Vec3::Y * s.eyes(), vel: ahead * s.speed, moving: (s.speed / 4.0).min(1.0), crouch: s.crouch as u8 as f32, prone: s.down, lean: 0.0, roused: s.mode == Mode::Engage }
    }
}

/// Where a gun's muzzle is from its grip.
pub fn muzzle(gun: ItemId, mods: &[ItemId]) -> Vec3 {
    let bare = match gun {
        ItemId::Rifle => crate::guns::AK_MUZZLE + crate::guns::AK_GRIP_OFFSET,
        ItemId::Pistol => crate::models::service_pistol_muzzle(PISTOL_Z) + PISTOL_UP,
        g => crate::arsenal::model(HandKind::from_item(g)).map_or(Vec3::new(0.0, 0.03, -0.6), |m| m.muzzle),
    };
    bare + Vec3::Z * crate::guns::muzzle_shift(gun, mods)
}

/// How the service pistol is put into a hand here: `service_pistol_place`, and up by this.
const PISTOL_Z: f32 = -0.159;
const PISTOL_UP: Vec3 = Vec3::new(0.0, 0.078, 0.0);

/// How long a throw takes, and how far into it the thing leaves the hand.
const THROW_SECS: f32 = 1.0;
const LET_GO: f32 = 0.52;

/// A bullet or a blade reaching a scav: their armour first, then what's behind it.
pub fn hit_scav(s: &mut Scav, part: Part, dmg: f32, pen: f32, from: Vec3, rng: &mut impl Rng) {
    if s.dead {
        return;
    }
    if s.afar.is_some() {
        // Not ours to hurt: their own game sees to it.
        s.wounds.push(crate::coop::Wound { part, amount: dmg, pen, from: from.to_array() });
        s.hits += 1;
        s.knock = (from, (dmg / 38.0).clamp(0.0, 1.0), part);
        return;
    }
    s.by_friend = None;
    let mut dmg = dmg;
    (s.head, s.blast) = (part == Part::Head, false);
    if let Some((id, cond)) = s.vest.as_mut() {
        if let Some((rating, belly)) = id.armour() {
            if *cond > 0.0 && (part == Part::Chest || belly && part == Part::Belly) {
                let (left, _, wear) = meet_armour(dmg, pen, rating, *cond, rng.random());
                *cond = (*cond - wear).max(0.0);
                dmg = left;
            }
        }
    }
    if let (Part::Head, Some((id, cond))) = (part, s.helmet.as_mut()) {
        if *cond > 0.0 {
            let (left, _, wear) = meet_armour(dmg, pen, id.helmet().unwrap_or(0.0), *cond, rng.random());
            *cond = (*cond - wear).max(0.0);
            dmg = left;
        }
    }
    s.hp -= dmg * match part {
        Part::Head => 3.2,
        Part::Chest => 1.0,
        Part::Belly => 0.85,
        _ => 0.55,
    };
    if part.is_leg() {
        s.lame = (s.lame + dmg / 60.0).min(0.6);
    }
    if part.is_arm() {
        s.shaky = (s.shaky + dmg / 20.0).min(3.0);
    }
    s.suppress = (s.suppress + 0.6).min(1.6);
    // Being hit spoils whatever they were doing: more so for a hard hit.
    s.flinch = (dmg / 38.0).clamp(0.35, 1.0);
    s.fire_cd = s.fire_cd.max(0.25 + 0.5 * s.flinch);
    s.hits += 1;
    s.knock = (from, s.flinch, part);
    s.awareness = 1.0;
    s.last_seen = Some(from);
    if s.mode != Mode::Engage {
        s.mode = Mode::Search;
    }
}

/// Clips in the soldier glTFs, in the order Blender exported them (alphabetical).
const CLIP_CROUCH: usize = 2;
const CLIP_AIM: usize = 0;
const CLIP_AIM_CROUCH: usize = 1;
const CLIP_IDLE: usize = 3;
/// Around the spawn point scavs don't spot you (unless raiding or already fighting).
pub const SAFE_RADIUS: f32 = 45.0;
/// Seconds after starting during which scavs don't spot you anywhere.
const GRACE_SECS: f32 = 120.0;
const CLIP_RUN: usize = 4;
const CLIP_WALK: usize = 5;
/// Clips in `scav_clips.glb` (tools/scav_clips.py), also alphabetical, after the soldier's own six:
/// carrying a rifle in both hands, and three ways to go down.
const CLIP_CARRY_IDLE: usize = 6;
const CLIP_CARRY_RUN: usize = 7;
const CLIP_CARRY_WALK: usize = 8;
const CLIP_DIE_BACK: usize = 9;
const CLIP_DIE_FRONT: usize = 10;
const CLIP_DIE_SIDE: usize = 11;

/// Where a carried rifle's grip is from the chest bone, and its yaw and pitch. KEEP IN STEP WITH
/// `CARRY` in tools/scav_clips.py, which put the hands there.
fn carry(clip: usize) -> (Vec3, f32, f32) {
    match clip {
        CLIP_RUN | CLIP_CARRY_RUN => (Vec3::new(0.13, -0.17, -0.25), 0.95, 0.35),
        CLIP_WALK | CLIP_CARRY_WALK => (Vec3::new(0.11, -0.18, -0.24), 0.74, -0.40),
        _ => (Vec3::new(0.12, -0.20, -0.24), 0.74, -0.50),
    }
}

#[derive(Resource)]
pub struct ScavAssets {
    /// Scanned-quality soldiers from Microsoft Rocketbox (MIT), converted to glTF with
    /// Rocketbox's own idle, walk, run and crouch motion capture.
    bodies: Vec<Handle<WorldAsset>>,
    graph: Handle<AnimationGraph>,
    clips: Vec<AnimationNodeIndex>,
    moves: Vec<Handle<AnimationClip>>,
    /// The modular AKM kit (each scav fits a random set of parts) and textured pistol parts,
    /// both in "grip space" (grip at the origin, barrel along -Z).
    rifle: Handle<WorldAsset>,
    pistol: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Option<crate::gun_anim::Role>)>,
    /// Vests, helmets and packs (tools/render_loadout.py), each in the space of the bone it rides on.
    pub worn: [Handle<Gltf>; 2],
    server: AssetServer,
}

impl ScavAssets {
    /// Put a gun with these parts on it under `g`, with its grip where `g` is.
    pub fn arm(&self, g: &mut ChildSpawnerCommands, weapon: ItemId, mods: &[ItemId]) {
        let kit = crate::guns::GunKit::new(weapon, mods);
        if weapon == ItemId::Rifle {
            g.spawn((kit, crate::gun_anim::Theirs::default(), WorldAssetRoot(self.rifle.clone()), Transform::from_translation(crate::guns::AK_GRIP_OFFSET)));
        } else if let Some(m) = crate::arsenal::model(HandKind::from_item(weapon)) {
            // (Kept only for as long as somebody has one.)
            let scene = self.server.load(GltfAssetLabel::Scene(0).from_asset(m.path));
            g.spawn((kit, crate::gun_anim::Theirs::default(), WorldAssetRoot(scene), Transform::default()));
        } else {
            for (m, mat, role) in &self.pistol {
                let mut p = g.spawn((Mesh3d(m.clone()), MeshMaterial3d(mat.clone())));
                if let Some(role) = role {
                    p.insert(crate::gun_anim::TheirPart(*role));
                }
            }
        }
    }
}

/// On a scav until what they wear has been put on them.
#[derive(Component)]
pub struct Undressed;

/// A vest, helmet or pack on somebody.
#[derive(Component)]
struct Worn {
    scav: Entity,
    id: ItemId,
}

/// On the scav: the entity holding its `AnimationPlayer`, once the model has loaded.
#[derive(Component)]
pub struct ScavRig {
    player: Entity,
    clip: usize,
}

impl ScavRig {
    pub fn clip(&self) -> usize {
        self.clip
    }
}

/// On the scav: its weapon, a separate entity that limbs.rs puts in its hands. (Parenting it to a
/// bone would inherit the skeleton's centimetre scale from the FBX conversion.)
#[derive(Component)]
pub struct HeldGun {
    pub gun: Entity,
    chest: Option<Entity>,
    head: Option<Entity>,
    /// Where it last was, relative to the scav, and how long since they let go of it.
    pub was: (Quat, Vec3),
    since: f32,
}

impl Scav {
    /// What hit them last: where from, how hard and where.
    pub fn blow(&self) -> (Vec3, f32, Part) {
        self.knock
    }

    /// How fast they were going when they were last on their feet.
    pub fn moving(&self) -> Vec3 {
        self.going
    }
}

impl HeldGun {
    /// Out of a dead scav's hands and down beside them, to lie there until somebody takes it.
    pub fn fall(&mut self, root: &Transform, s: &Scav, body: Option<&LootBox>, terrain: &Terrain, guns: &mut Query<(&mut Transform, Option<&mut Visibility>), Without<Scav>>, dt: f32) {
        let Ok((mut tr, Some(mut vis))) = guns.get_mut(self.gun) else { return };
        if !body.is_some_and(|b| b.grid.items.iter().any(|p| p.item.id == s.weapon)) {
            vis.set_if_neq(Visibility::Hidden);
            return;
        }
        if self.since > 1.0 {
            return;
        }
        self.since += dt;
        // Flat on its side, just out of reach. (Roads and floors sit a little above the terrain:
        // as much here as under the scav.)
        let turn = Quat::from_rotation_y(s.yaw);
        let mut at = root.translation + turn * Vec3::new(0.75, 0.0, -0.45);
        let up = terrain.normal(at.x, at.z);
        let raised = root.translation.y - terrain.height(root.translation.x, root.translation.z);
        at.y = terrain.height(at.x, at.z) + raised + 0.035;
        let lie = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(s.yaw + 0.9) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let u = (self.since / 0.42).min(1.0);
        let from = root.translation + turn * self.was.1;
        *tr = Transform::from_translation(from.lerp(at, u).with_y(from.y + (at.y - from.y) * u * u)).with_rotation((turn * self.was.0).slerp(lie, u));
        vis.set_if_neq(Visibility::Inherited);
    }
}

#[derive(Resource)]
pub struct Director {
    pub respawn_t: f32,
    pub raided_day: u32,
    /// Tonight's raid, once it's settled: the day, which way it comes from, how many, and whether
    /// the radio has told you.
    omen: Option<(u32, f32, usize, bool)>,
    /// The Sexton's gang: whether they're out there, and the day they next turn up.
    gang: (bool, u32),
}

impl Director {
    /// A game's been loaded: nobody's about yet.
    pub fn start_again(&mut self, day: u32) {
        *self = Self { respawn_t: 40.0, raided_day: self.raided_day.min(day), omen: None, gang: (false, day.max(1)) };
    }
}

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::nav::Nav>().insert_resource(Director { respawn_t: 120.0, raided_day: 0, omen: None, gang: (false, 1) })
            .add_systems(Startup, setup_assets.in_set(crate::StartupSet::Late))
            .add_systems(Update, (hear_shots, think, act, animate, director, cleared).chain())
            .add_systems(Update, (hook_rigs, grow_limbs, attach_guns, dress, undress));
    }
}

impl ScavAssets {
    /// The vests, packs and helmets they wear.
    pub fn worn<'a>(&self, all: &'a Assets<Gltf>) -> Option<[&'a Gltf; 2]> {
        Some([all.get(&self.worn[0])?, all.get(&self.worn[1])?])
    }

    /// A soldier, with the helmet and the vest as part of the model.
    pub fn soldier(&self) -> Handle<WorldAsset> {
        self.bodies[0].clone()
    }

    /// Fraction of the soldier and rifle models loaded, for the loading screen.
    pub fn load_progress(&self, server: &AssetServer) -> f32 {
        let ids: Vec<bevy::asset::UntypedAssetId> = self.bodies.iter().map(|h| h.id().untyped()).chain([self.rifle.id().untyped()]).collect();
        ids.iter().filter(|id| server.is_loaded_with_dependencies(**id)).count() as f32 / ids.len().max(1) as f32
    }
}

fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    use crate::{
        gun_anim::Role as Works,
        models::{SERVICE_PISTOL, material, parts_placed, service_pistol_place},
    };
    let rifle = server.load(GltfAssetLabel::Scene(0).from_asset(crate::guns::AK_KIT));
    // The same service pistol you start with, in the same pieces.
    let steel = mats.add(material(&SERVICE_PISTOL.tex, &mut images, Color::srgb(0.62, 0.63, 0.66)));
    let place = Mat4::from_translation(PISTOL_UP) * service_pistol_place(PISTOL_Z);
    let pistol = parts_placed(&SERVICE_PISTOL, place, |n| n.ends_with("_a") || n.ends_with("magazine_loaded"))
        .into_iter()
        .map(|(name, mesh)| {
            let (mesh, role) = if name.ends_with("magazine_loaded") {
                (mesh.translated_by(place.transform_vector3(Vec3::X * 0.1)), Some(Works::Magazine))
            } else {
                (mesh, name.ends_with("slide_a").then_some(Works::Slide))
            };
            (meshes.add(mesh), steel.clone(), role)
        })
        .collect();
    // Three soldiers in ACU and five scav-looking civilians: tracksuit, hoodie, work jacket and
    // wellies, flannel shirt, cap and jeans.
    let files = [
        "characters/soldier_01.glb",
        "characters/soldier_03.glb",
        "characters/soldier_05.glb",
        "characters/scav_tracksuit.glb",
        "characters/scav_hoodie.glb",
        "characters/scav_worker.glb",
        "characters/scav_flannel.glb",
        "characters/scav_woodsman.glb",
    ];
    let bodies = files.iter().map(|f| server.load(GltfAssetLabel::Scene(0).from_asset(*f))).collect();
    // All Rocketbox characters share one skeleton, so one set of clips drives every variant.
    let clips = [CLIP_AIM, CLIP_AIM_CROUCH, CLIP_CROUCH, CLIP_IDLE, CLIP_RUN, CLIP_WALK].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(files[0])));
    let more = (0..6).map(|i| server.load(GltfAssetLabel::Animation(i).from_asset("characters/scav_clips.glb")));
    let moves: Vec<Handle<AnimationClip>> = clips.into_iter().chain(more).collect();
    let (graph, nodes) = AnimationGraph::from_clips(moves.iter().cloned());
    commands.insert_resource(ScavAssets {
        bodies,
        graph: graphs.add(graph),
        clips: nodes,
        moves,
        rifle,
        pistol,
        worn: WORN.map(|f| server.load(f)),
        server: server.clone(),
    });
}

/// The bodies in a peaked cap: no helmet goes over one. (Places in the list above.)
const CAPS: [usize; 3] = [2, 3, 7];

/// What scavs carry, and how often.
const SCAV_GUNS: &[(ItemId, f32)] = &[(ItemId::Rifle, 0.28), (ItemId::Ak74m, 0.12), (ItemId::Aks74u, 0.12), (ItemId::Mr133, 0.12), (ItemId::Pistol, 0.16), (ItemId::Vityaz, 0.07), (ItemId::Sterling, 0.06), (ItemId::Mp5, 0.04), (ItemId::M4, 0.04), (ItemId::L85, 0.04), (ItemId::No4, 0.06), (ItemId::M1911, 0.05), (ItemId::Stechkin, 0.06), (ItemId::Saiga12, 0.03), (ItemId::Rpk74, 0.03)];

fn pick_weapon(rng: &mut impl Rng) -> ItemId {
    // `HOLDOUT_SCAV_GUN=Pistol` gives everyone that, to look at how it's held.
    if let Some(id) = std::env::var("HOLDOUT_SCAV_GUN").ok().and_then(|g| crate::items::GUNS.into_iter().find(|id| format!("{id:?}") == g)) {
        return id;
    }
    let all = || SCAV_GUNS.iter().copied().chain(crate::armoury::GUNS.iter().filter(|g| !SCAV_GUNS.iter().any(|s| s.0 == g.id)).map(|g| (g.id, g.common as f32 * 0.007)));
    let mut r = rng.random::<f32>() * all().map(|g| g.1).sum::<f32>();
    for (id, p) in all() {
        r -= p;
        if r <= 0.0 {
            return id;
        }
    }
    ItemId::Rifle
}

pub fn spawn_scav(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, at: Vec3, home: Vec3, raid: bool, rng: &mut impl Rng) -> Entity {
    spawn_as(commands, a, terrain, at, home, raid, Role::Scav, rng)
}

/// The Sexton, who runs Market Row, and the two who walk it with him.
fn spawn_gang(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, rng: &mut impl Rng) {
    let boss = spawn_as(commands, a, terrain, ROW, ROW, false, Role::Sexton, rng);
    for x in [-2.5, 2.5] {
        let at = ROW + Vec3::new(x, 0.0, 1.5);
        spawn_as(commands, a, terrain, at, at, false, Role::Guard(boss), rng);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_as(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, at: Vec3, home: Vec3, raid: bool, role: Role, rng: &mut impl Rng) -> Entity {
    spawn_armed(commands, a, terrain, at, home, raid, role, None, rng)
}

/// The same, with a gun of our choosing if there's one named.
#[allow(clippy::too_many_arguments)]
pub fn spawn_armed(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, at: Vec3, home: Vec3, raid: bool, role: Role, gun: Option<ItemId>, rng: &mut impl Rng) -> Entity {
    let side = if role == Role::Garrison { Side::Garrison } else { Side::Loose };
    spawn_for(commands, a, terrain, at, home, raid, role, side, None, gun, rng)
}

/// Somebody of one side or another, with the body and gun named if there are any.
#[allow(clippy::too_many_arguments)]
pub fn spawn_for(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, at: Vec3, home: Vec3, raid: bool, role: Role, side: Side, face: Option<Handle<WorldAsset>>, gun: Option<ItemId>, rng: &mut impl Rng) -> Entity {
    let weapon = gun.unwrap_or_else(|| match role {
        Role::Scav if !side.drilled() => pick_weapon(rng),
        Role::Scav => if rng.random::<f32>() < 0.6 { side.guns()[rng.random_range(0..side.guns().len())] } else { pick_weapon(rng) },
        Role::Garrison => if rng.random::<f32>() < 0.6 { [ItemId::Ak74m, ItemId::Ak74m, ItemId::Aks74u, ItemId::Rifle, ItemId::Rpk74][rng.random_range(0..5)] } else { pick_weapon(rng) },
        Role::Guard(_) => if rng.random() { ItemId::Ak74m } else { ItemId::Aks74u },
        Role::Sexton => ItemId::Ak74m,
    });
    let y = terrain.height(at.x, at.z);
    let mut s = Scav::new(home, weapon, raid);
    s.yaw = rng.random_range(0.0..6.28);
    // About one in five wears body armour, and it's seen some use. Raiders come better dressed.
    // The Garrison's own have the pick of it.
    let (tough, drilled) = (raid, side.drilled());
    let raid = tough || drilled;
    let r = rng.random::<f32>() * if drilled { 0.3 } else if raid { 0.6 } else { 1.0 };
    // Dealt out in turn, so that a camp isn't three of the same man.
    static DEALT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let which = match role {
        Role::Scav | Role::Garrison => {
            let n = DEALT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) * 3 + 1;
            match side.dress() {
                [] => n % a.bodies.len(),
                some => some[n % some.len()],
            }
        }
        // The guards are the two soldiers with their kit built in. The Sexton wears a hood.
        Role::Guard(_) => (at.x > ROW.x) as usize,
        Role::Sexton => 4,
    };
    let known = face.is_some();
    s.looks = face.and_then(|f| f.path().map(|p| Looks::Face(p.to_string()))).unwrap_or(Looks::Body(which as u8));
    // What they wear shows, so you know where to aim. The first two soldiers have their vest and
    // helmet as part of the model.
    // (Nothing's put on over the clothes of somebody with a name.)
    let kitted = which < 2 || known;
    // `HOLDOUT_GEARED` dresses everyone, each a little differently, to look at it all.
    let shown = std::env::var("HOLDOUT_GEARED").is_ok().then_some(which % 4);
    let r = shown.map_or(r, |k| [0.02, 0.08, 0.2, 0.9][k]);
    s.vest = if kitted { Some(ItemId::TacticalVest) } else if r < 0.05 { Some(ItemId::ArmorCarrier) } else if r < 0.12 { Some(ItemId::PlateCarrier) } else if r < 0.22 { Some(ItemId::TacticalVest) } else { None }.map(|id| (id, rng.random_range(0.35..0.9)));
    // (Not over a vest: those are fitted close.)
    if !known && s.vest.is_none() && (shown.is_some() || rng.random::<f32>() < 0.32) {
        s.pack = Some(if rng.random() { ItemId::HikingPack } else { ItemId::AssaultPack });
    }
    let h = shown.map_or(rng.random::<f32>() * if raid { 0.6 } else { 1.0 }, |k| [0.02, 0.2, 0.08, 0.2][k]);
    s.helmet = if kitted { Some(ItemId::CompositeHelmet) } else if CAPS.contains(&which) { None } else if h < 0.05 { Some(ItemId::AssaultHelmet) } else if h < 0.12 { Some(ItemId::CompositeHelmet) } else if h < 0.3 { Some(ItemId::SteelHelmet) } else { None }.map(|id| (id, rng.random_range(0.35..0.95)));
    if weapon != ItemId::Pistol {
        s.mods = crate::guns::random_parts(weapon, if raid { 0.4 } else { 0.22 }, rng);
        s.frags = (rng.random::<f32>() < if raid { 0.6 } else { 0.35 }) as u8;
    }
    (s.role, s.side) = (role, side);
    if !kitted {
        attire(&mut s, raid || shown.is_some(), CAPS.contains(&which), rng);
    }
    if role == Role::Sexton {
        // The best of what comes through the Row, and all of it can be yours.
        s.hp = 150.0;
        s.vest = Some((ItemId::AssaultCarrier, 1.0));
        s.helmet = Some((ItemId::BunkerHelmet, 0.95));
        s.also = vec![ItemId::RaidHeadset];
        s.mods = vec![ItemId::Suppressor545, ItemId::Mag545x45];
        (s.frags, s.pack) = (2, None);
    }
    embody(commands, a, s, Vec3::new(at.x, y, at.z), kitted)
}

/// The rest of what they've got on, each dressed out of whatever came their way: better things on
/// those who came for a fight.
pub fn attire(s: &mut Scav, raid: bool, cap: bool, rng: &mut impl Rng) {
    use crate::gear::{any, issue};
    let mut chance = |p: f32| rng.random::<f32>() < p;
    let (new_vest, new_hat, hat, rig, pack) = (chance(0.6), chance(0.6), !cap && chance(0.5), chance(if raid { 0.85 } else { 0.55 }), chance(0.75));
    let (mask, glasses, ears) = (chance(if raid { 0.6 } else { 0.35 }), chance(0.14), chance(if raid { 0.25 } else { 0.08 }));
    if s.vest.is_some() && new_vest {
        // (Nobody walks about in siege armour.)
        if let Some(id) = any(rng, |w| w.id.armour().is_some() && w.id != ItemId::SiegeArmour) {
            s.vest = s.vest.map(|(_, c)| (id, c));
        }
    }
    if s.helmet.is_some() && new_hat {
        if let Some(id) = any(rng, |w| w.id.helmet().is_some() && w.id.def().cat == Category::Helmet && w.id != ItemId::BunkerHelmet) {
            s.helmet = s.helmet.map(|(_, c)| (id, c));
        }
    } else if s.helmet.is_none() && hat {
        s.also.extend(any(rng, |w| w.id.def().cat == Category::Helmet && w.id.helmet().is_none()));
    }
    if s.vest.is_none_or(|v| v.0.def().cat == Category::Armour) && rig {
        s.also.extend(any(rng, |w| w.id.def().cat == Category::Rig && w.id.armour().is_none() && (raid || !issue(w.id) || w.rarity() != Rarity::Rare)));
    }
    if s.pack.is_some() && pack {
        s.pack = any(rng, |w| w.id.def().cat == Category::Backpack && w.id != ItemId::FramePack);
    }
    let covered = if mask { any(rng, |w| w.id.def().cat == Category::Mask) } else { None };
    s.also.extend(covered);
    if glasses && covered != Some(ItemId::GasMask) {
        s.also.extend(any(rng, |w| w.id.def().cat == Category::Glasses));
    }
    if ears {
        s.also.extend(any(rng, |w| w.id.def().cat == Category::Headset));
    }
}

/// Somebody with their mind made up already: a body, a gun in its hands and, unless it's part of
/// the model, what they wear.
pub fn embody(commands: &mut Commands, a: &ScavAssets, s: Scav, at: Vec3, kitted: bool) -> Entity {
    let body = match &s.looks {
        Looks::Body(n) => a.bodies[*n as usize % a.bodies.len()].clone(),
        Looks::Face(f) => a.server.load(f.clone()),
    };
    let gun = commands
        .spawn((Transform::default(), Visibility::Hidden))
        .with_children(|g| {
            a.arm(g, s.weapon, &s.mods);
        })
        .id();
    let e = commands
        .spawn((Name::new("Scav"), s, Transform::from_translation(at), Visibility::Hidden, HeldGun { gun, chest: None, head: None, since: 0.0, was: (Quat::IDENTITY, Vec3::Y) }))
        .with_children(|p| {
            // The models face +Z; scavs walk towards -Z.
            p.spawn((WorldAssetRoot(body), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))));
        })
        .id();
    if !kitted {
        commands.entity(e).insert(Undressed);
    }
    e
}

/// When a soldier model finishes loading, give its animation player the shared graph and
/// remember it on the scav.
fn hook_rigs(
    mut commands: Commands,
    a: Res<ScavAssets>,
    players: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    scavs: Query<(), With<Scav>>,
) {
    for pe in &players {
        let Some(scav) = parents.iter_ancestors(pe).find(|e| scavs.contains(*e)) else { continue };
        let mut transitions = AnimationTransitions::new();
        commands.entity(pe).insert((AnimationGraphHandle(a.graph.clone()), transitions.clone()));
        let _ = &mut transitions;
        commands.entity(scav).insert(ScavRig { player: pe, clip: usize::MAX });
        debug!("scav {scav} rig ready");
    }
}

/// And find its bones, for limbs.rs to move.
fn grow_limbs(mut commands: Commands, scavs: Query<Entity, (With<ScavRig>, Without<Limbs>)>, children: Query<&Children>, names: Query<&Name>, places: Query<(Option<&ChildOf>, &Transform)>) {
    for scav in &scavs {
        let bones = children.iter_descendants(scav).filter_map(|e| Some((e, names.get(e).ok()?.to_string())));
        if let Some(l) = Limbs::find(scav, bones, |e| places.get(e).ok().map(|(p, t)| (p.map(|p| p.parent()), *t))) {
            commands.entity(scav).insert(l);
        }
    }
}

/// Find each scav's chest bone once the skeleton exists.
fn attach_guns(mut commands: Commands, bands: Option<Res<crate::factions::Bands>>, bones: Query<(Entity, &Name), Added<Name>>, parents: Query<&ChildOf>, mut scavs: Query<&mut HeldGun>, who: Query<&Scav>) {
    for (bone, name) in &bones {
        // An armband says whose they are.
        if let (true, Some(bands)) = (matches!(name.as_str(), "Bip01 L UpperArm" | "Bip01 R UpperArm"), &bands) {
            if let Some((mesh, mat)) = parents.iter_ancestors(bone).find_map(|e| who.get(e).ok()).and_then(|s| bands.of(s.side)) {
                commands.spawn((crate::factions::Band, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_xyz(0.13, 0.0, 0.0), ChildOf(bone)));
            }
        }
        let (chest, head) = (name.as_str() == "Bip01 Spine2", name.as_str() == "Bip01 Head");
        if !chest && !head {
            continue;
        }
        if let Some(scav) = parents.iter_ancestors(bone).find(|e| scavs.contains(*e)) {
            if let Ok(mut held) = scavs.get_mut(scav) {
                if chest {
                    held.chest = Some(bone);
                } else {
                    held.head = Some(bone);
                }
            }
        }
    }
}

const WORN: [&str; 2] = ["characters/worn.glb", "characters/gear.glb"];

/// What a vest, a helmet or a pack is made of, in the space of the bone it rides on.
pub fn worn_parts(id: ItemId, files: [&Gltf; 2], meshes: &Assets<bevy::gltf::GltfMesh>, server: &AssetServer) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
    let which = crate::gear::find(id).is_some() as usize;
    let Some(m) = crate::icons::model(id).and_then(|n| files[which].named_meshes.get(n)).and_then(|m| meshes.get(m)) else { return Vec::new() };
    // Three bags have the same pictures on your back as on the ground (tools/more_gear.py).
    let ground: &[u8] = match id {
        ItemId::DuffelBag => &[0],
        ItemId::RaidPack => &[1],
        ItemId::FieldRucksack => &[2, 3],
        _ => &[],
    };
    let part = |(i, p): (usize, &bevy::gltf::GltfPrimitive)| {
        let mat = match ground.get(i) {
            Some(n) => format!("{}#Material{n}/std", crate::drops::BAGS),
            None => format!("{}#{}/std", WORN[which], p.material.as_ref()?.path()?.label()?),
        };
        Some((p.mesh.clone(), server.load(mat)))
    };
    m.primitives.iter().enumerate().filter_map(part).collect()
}

/// Put a scav's vest, helmet and pack on them, once both the skeleton and the gear are in.
fn dress(mut commands: Commands, a: Res<ScavAssets>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, meshes: Res<Assets<bevy::gltf::GltfMesh>>, scavs: Query<(Entity, &Scav, &HeldGun), With<Undressed>>, had: Query<(Entity, &Worn)>) {
    let Some(g) = a.worn(&gltfs) else { return };
    for (e, s, h) in &scavs {
        let (Some(chest), Some(head)) = (h.chest, h.head) else { continue };
        // (A friend's changed what they've got on.)
        for (old, _) in had.iter().filter(|w| w.1.scav == e) {
            commands.entity(old).despawn();
        }
        for id in s.wearing() {
            let bone = if crate::gear::on_head(id) { head } else { chest };
            for (mesh, mat) in worn_parts(id, g, &meshes, &server) {
                let mut w = commands.spawn((Worn { scav: e, id }, Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), ChildOf(bone)));
                if matches!(id.def().cat, Category::Mask | Category::Glasses | Category::Headset) {
                    // Too small to make out from far off.
                    w.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: 90.0..90.0, use_aabb: false });
                }
            }
        }
        commands.entity(e).remove::<Undressed>();
    }
}

/// Take what they wore off a body once it's been looted.
fn undress(looted: Query<(&Scav, &LootBox), Changed<LootBox>>, mut worn: Query<(&Worn, &mut Visibility)>) {
    if looted.is_empty() {
        return;
    }
    for (w, mut vis) in &mut worn {
        if let Ok((s, b)) = looted.get(w.scav) {
            let there = !s.dead || b.grid.items.iter().any(|p| p.item.id == w.id);
            vis.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// How long the arms take to move from one pose to the next.
const BLEND_SECS: f32 = 0.25;

fn hear_shots(mut shots: MessageReader<Gunshot>, out: Option<Res<crate::weather::Elements>>, ties: Option<Res<Ties>>, mut scavs: Query<(&Transform, &mut Scav)>) {
    // Rain drowns out a good deal.
    let carry = out.map_or(1.0, |o| o.carry());
    for s in shots.read() {
        for (tr, mut sc) in &mut scavs {
            // (It's nothing to them if they've no quarrel with you, and yours stay by you.)
            let mind = sc.riled > 0.0 || ties.as_ref().is_none_or(|t| t.hostile(sc.side));
            if sc.dead || sc.afar.is_some() || sc.side == Side::Yours || s.by_player && !mind {
                continue;
            }
            let d = tr.translation.distance(s.pos);
            if s.by_player {
                if d < s.loud * carry {
                    sc.awareness = (sc.awareness + 0.6).min(1.0);
                    if sc.mode != Mode::Engage {
                        sc.last_seen = Some(s.pos);
                        sc.mode = Mode::Search;
                    }
                }
            } else if d > 1.5 && d < s.loud.min(70.0) * carry && matches!(sc.mode, Mode::Idle | Mode::Patrol) {
                // One of their own shooting at something: come and help.
                (sc.last_seen, sc.mode) = (Some(s.pos), Mode::Search);
            }
        }
    }
}

/// How far from the middle of their base settlers will go for somebody.
const MINE: f32 = 40.0;

pub fn line_of_sight(from: Vec3, to: Vec3, colliders: &Colliders, terrain: &Terrain) -> bool {
    let d = to - from;
    let len = d.length();
    let dir = d / len;
    if colliders.raycast(from, dir, len - 0.4).is_some() {
        return false;
    }
    terrain.raycast(from, dir, len - 0.4).is_none()
}

#[allow(clippy::too_many_arguments)]
fn think(
    time: Res<Time>,
    clock: Res<DayClock>,
    colliders: Res<Colliders>,
    terrain: Res<Terrain>,
    players: Query<(&Transform, &Player)>,
    mut scavs: Query<(Entity, &Transform, &mut Scav)>,
    mode: Res<crate::UiMode>,
    spawn: Res<crate::player::SpawnPoint>,
    hands: Res<crate::weapons::Hands>,
    clouds: Query<(&Transform, &crate::grenade::Cloud)>,
    (settings, out, ties, haven): (Res<crate::settings::Settings>, Option<Res<crate::weather::Elements>>, Option<Res<Ties>>, Option<Res<crate::haven::Haven>>),
    mut was_busy: Local<bool>,
) {
    let dt = time.delta_secs();
    let Ok((ptr, player)) = players.single() else { return };
    let skill = Skill::at(settings.scavs);
    // Your gun just stopped working for you: they can hear that much.
    let busy = crate::gun_anim::doing(&hands).0 != crate::gun_anim::Doing::Nothing;
    let caught = busy && !std::mem::replace(&mut *was_busy, busy);
    let friends = scavs.iter().filter(|(_, _, s)| !s.dead && s.mode == Mode::Engage).count();
    // Where you've just been seen, and by whom: they shout, and the rest hear it.
    let mut seen_from: Vec<(Vec3, Side, Vec3)> = Vec::new();
    let folk: Vec<Mark> = scavs.iter().filter(|(_, _, s)| !s.dead).map(|(e, t, s)| Mark::of(e, t.translation, s)).collect();
    // Grace period and safe zone: nobody spots you in the first two minutes, or inside the
    // spawn clearing unless they're raiding or already fighting you.
    let in_safe_zone = ptr.translation.with_y(0.0).distance(spawn.0.with_y(0.0)) < SAFE_RADIUS;
    let grace = time.elapsed_secs() < GRACE_SECS;
    // And in the country round the shelter nobody comes for you at all, raiding or not.
    let in_haven = haven.as_ref().is_some_and(|h| h.holds(ptr.translation.xz(), 0.0));
    let alive = *mode != crate::UiMode::Dead;
    let eye_p = ptr.translation + Vec3::Y * (player.eye() - 0.1) + player.lean_offset(ptr.rotation) * 0.8;
    for (e, tr, mut s) in &mut scavs {
        if s.dead || s.afar.is_some() {
            continue;
        }
        s.think -= dt;
        s.riled = (s.riled - dt).max(0.0);
        s.stung.1 = (s.stung.1 - dt).max(0.0);
        if s.struck.0 != s.stung.0 {
            s.stung = (s.struck.0, crate::haven::STUNG);
        }
        // Shoot at them from in there and they'll shoot back, but that's all.
        let sheltered = in_haven && s.stung.1 <= 0.0;
        if sheltered && s.foe.is_none() && s.side != Side::Yours && matches!(s.mode, Mode::Engage | Mode::Search) {
            (s.sees, s.awareness, s.last_seen, s.cover, s.aiming, s.crouch) = (false, 0.0, None, None, false, false);
            (s.mode, s.goal, s.rush, s.sweep) = (Mode::Patrol, s.home, 0.0, 0);
        }
        let minds = s.side != Side::Yours && (s.riled > 0.0 || ties.as_ref().is_none_or(|t| t.hostile(s.side)));
        let mut foe = s.foe.and_then(|f| folk.iter().find(|m| m.who == Some(f)));
        // Nor does anybody start a fight across the edge of it, those who live there included.
        let peace = |at: Vec3| haven.as_ref().is_some_and(|h| h.holds(at.xz(), 0.0));
        let calm = s.stung.1 <= 0.0 && !s.follows;
        let here = calm && peace(tr.translation);
        // Whoever lives somewhere sees off what comes to it, and lets it go again.
        let keeps = s.keeps;
        let minding = |m: &Mark, slack: f32| keeps.is_none_or(|k| m.at.distance(k) < MINE + slack || m.at.distance(tr.translation) < 13.0 && tr.translation.distance(k) < MINE);
        if calm && foe.is_some_and(|m| here || peace(m.at)) || foe.is_some_and(|m| !minding(m, 14.0)) {
            foe = None;
        }
        // Somebody you caught sight of once and lost isn't somebody you're fighting.
        if foe.is_some() && !s.sees && s.awareness <= 0.0 && !matches!(s.mode, Mode::Engage | Mode::Search) {
            foe = None;
        }
        if s.foe.is_some() && foe.is_none() {
            // Down, or gone, or better left alone.
            (s.foe, s.sees, s.awareness, s.last_seen, s.cover) = (None, false, 0.0, None, None);
            (s.mode, s.idle_t, s.rush, s.sweep) = (Mode::Idle, 1.5, 0.0, 0);
        }
        if s.think <= 0.0 {
            // Rain and mist hide you from them as they hide them from you.
            let murk = out.as_ref().map_or(1.0, |o| o.sight());
            s.think = 0.2;
            let eye = tr.translation + Vec3::Y * s.eyes();
            let to = eye_p - eye;
            let dist = to.length();
            let facing = Vec3::new(-s.yaw.sin(), 0.0, -s.yaw.cos());
            let angle = facing.angle_between(to.with_y(0.0).normalize_or_zero());
            // At night a lit torch gives you away from right across a field.
            let mut range = if clock.is_night() { if hands.light { 75.0 } else { 30.0 } } else { 80.0 };
            range *= murk;
            // Low and still is hard to see; running is easy.
            range *= (1.0 - player.crouch * 0.35) * (1.0 - player.prone * 0.4) * if player.sprinting { 1.2 } else { 1.0 };
            let in_cone = angle < 1.25 || dist < 7.0 || s.mode == Mode::Engage;
            let protected = !minds || sheltered || (grace || in_safe_zone) && !s.raid && s.mode != Mode::Engage;
            let you = alive && !protected && dist < range && in_cone && line_of_sight(eye, eye_p, &colliders, &terrain) && !crate::grenade::smoked(eye, eye_p, clouds.iter());
            // Then anybody else they've a quarrel with, the nearest first.
            let reach = if clock.is_night() { 34.0 } else { 75.0 } * murk;
            let mut near: Vec<(f32, &Mark)> = folk
                .iter()
                .filter(|m| m.who != Some(e) && (ties.as_ref().is_some_and(|t| t.at_war(s.side, m.side)) || s.riled > 0.0 && m.side == Side::Yours && s.side != Side::Yours))
                .filter(|m| !(here || calm && peace(m.at)) && minding(m, 0.0))
                .map(|m| (m.at.distance(tr.translation), m))
                .filter(|(d, m)| *d < reach && (s.mode == Mode::Engage || *d < 9.0 || facing.angle_between((m.at - tr.translation).with_y(0.0).normalize_or_zero()) < 1.25))
                // (Whoever's with you doesn't start it.)
                .filter(|(d, m)| !s.follows || m.roused || *d < 16.0 || ties.as_ref().is_some_and(|t| t.hot > 0.0))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let found = near.into_iter().take(3).find(|(d, m)| (!you || *d < dist * 0.6) && line_of_sight(eye, m.eye, &colliders, &terrain) && !crate::grenade::smoked(eye, m.eye, clouds.iter())).map(|(_, m)| m);
            s.sees = you || found.is_some();
            if found.is_some() || you {
                (s.foe, foe) = (found.and_then(|m| m.who), found);
            }
        }
        // Whoever it is they're after.
        let (mark, yours) = foe.map_or((ptr.translation, true), |m| (m.at, false));
        let dist = tr.translation.distance(mark);
        s.suppress = (s.suppress - dt * if s.role == Role::Sexton || s.chief.is_some() { 1.2 } else { 0.55 }).max(0.0);
        // Footsteps: they turn and come looking once they've heard enough.
        let quiet = !minds || !yours || sheltered || (grace || in_safe_zone) && !s.raid;
        if alive && !quiet && !s.sees && dist < player.noise && s.mode != Mode::Engage {
            s.awareness = (s.awareness + dt * (0.35 + 0.9 * (1.0 - dist / player.noise))).min(0.95);
            if s.awareness > 0.6 {
                s.last_seen = Some(ptr.translation);
                s.mode = Mode::Search;
            }
        }
        if s.sees {
            let gain = (2.2 - dist / 45.0).max(0.4) * skill.eyes * if yours { player.knack.seen } else { 1.0 };
            s.awareness = (s.awareness + gain * dt).min(1.0);
            if s.awareness >= 1.0 {
                if s.mode != Mode::Engage {
                    s.engaged_t = 0.0;
                    seen_from.push((tr.translation, s.side, mark));
                }
                s.mode = Mode::Engage;
                s.last_seen = Some(mark);
                s.lost_t = 0.0;
            }
        } else if s.mode == Mode::Engage {
            s.lost_t += dt;
            // With others in the fight they keep your last place under fire a while longer.
            if s.lost_t > if friends > 1 { 8.0 } else { 4.0 } && s.heal_t <= 0.0 {
                s.mode = Mode::Search;
                s.sweep = 3;
            }
        } else {
            s.awareness = (s.awareness - dt * 0.08).max(0.0);
        }
        s.rush = (s.rush - dt).max(0.0);
        // One or two of them come at you while your gun's in pieces, if they're in a state to.
        if caught && yours && skill.team && s.mode == Mode::Engage && dist < 26.0 && s.hp > 50.0 && s.suppress < 0.6 && s.heal_t <= 0.0 && (dist < 12.0 || e.index_u32() % 2 == 0) {
            s.rush = 3.2;
            s.shout = Some("rush");
        }
    }
    for (at, side, mark) in seen_from {
        for (_, tr, mut s) in &mut scavs {
            if !s.dead && s.side == side && !s.follows && matches!(s.mode, Mode::Idle | Mode::Patrol) && tr.translation.distance(at) < 38.0 && s.keeps.is_none_or(|k| mark.distance(k) < MINE) {
                (s.last_seen, s.mode, s.sweep) = (Some(mark), Mode::Search, 2);
                s.awareness = s.awareness.max(0.7);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    mut commands: Commands,
    time: Res<Time>,
    colliders: Res<Colliders>,
    terrain: Res<Terrain>,
    base: Res<BaseInfo>,
    players: Query<(&Transform, &Player), Without<Scav>>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav)>,
    fx: Res<FxAssets>,
    exposure: Res<ExposureState>,
    mut rng: ResMut<WorldRng>,
    (mut structure_damage, mut shots, mut throws): (MessageWriter<StructureDamage>, MessageWriter<Gunshot>, MessageWriter<crate::grenade::Throw>),
    (live, mut calm, settings, mut nav): (Query<(&Transform, &crate::grenade::Live), (Without<Scav>, Without<Player>)>, Local<f32>, Res<crate::settings::Settings>, ResMut<crate::nav::Nav>),
    (haven, ties): (Option<Res<crate::haven::Haven>>, Option<Res<Ties>>),
) {
    nav.refresh(&colliders);
    let skill = Skill::at(settings.scavs);
    *calm -= time.delta_secs();
    let dt = time.delta_secs();
    let Ok((ptr, player)) = players.single() else { return };
    // Filming the trailer, the camera can be away from the player: scavs aim at the player.
    let pcam = if crate::trailer::active() { ptr.translation + Vec3::Y * 1.6 } else { cam.single().map(|c| c.translation()).unwrap_or(ptr.translation + Vec3::Y * 1.6) };
    let rng = &mut rng.0;
    let fighting = scavs.iter().filter(|(_, _, s)| !s.dead && s.mode == Mode::Engage).count() as i32;
    // Where everybody is, and the cover they've already picked.
    let others: Vec<(Entity, Vec3)> = scavs.iter().filter(|(_, _, s)| !s.dead).map(|(e, t, _)| (e, t.translation)).collect();
    let taken: Vec<(Entity, Vec3)> = scavs.iter().filter(|(_, _, s)| !s.dead).filter_map(|(e, _, s)| s.cover.map(|c| (e, c.at))).chain(others.iter().copied()).collect();
    // Who's crossing open ground just now, and for which side.
    let crossing: Vec<(Entity, Side)> = scavs.iter().filter(|(_, _, s)| !s.dead && s.bound && s.mode == Mode::Engage).map(|(e, _, s)| (e, s.side)).collect();
    // The seats and jobs that are taken.
    let mut busy: Vec<Vec2> = scavs.iter().filter(|(_, _, s)| !s.dead).filter_map(|(_, _, s)| s.post.map(|p| p.at)).collect();
    let folk: Vec<Mark> = scavs.iter().filter(|(_, _, s)| !s.dead).map(|(e, t, s)| Mark::of(e, t.translation, s)).collect();
    let you = Mark { who: None, side: Side::Yours, at: ptr.translation, eye: pcam, vel: player.vel, moving: player.moving, crouch: player.crouch, prone: player.prone, lean: player.lean, roused: false };
    for (e, mut tr, mut s) in &mut scavs {
        if s.dead || s.afar.is_some() {
            continue;
        }
        let mark = s.foe.and_then(|f| folk.iter().find(|m| m.who == Some(f))).copied().unwrap_or(you);
        s.flinch = (s.flinch - dt * 2.4).max(0.0);
        if s.reload_t > 0.0 {
            s.reload_t -= dt;
            if s.reload_t <= 0.0 {
                s.mag = crate::guns::capacity(&Item { mods: s.mods.clone(), ..Item::new(s.weapon, 1) }).unwrap_or(8) as u32;
            }
        }
        let pos = tr.translation;
        if s.hp <= 0.0 {
            die(&mut commands, e, &mut s, pos, rng);
            continue;
        }
        s.raised = false;
        // Halfway over something, there's nothing else they can do.
        if let Some(v) = s.vault.as_mut() {
            v.t += dt;
            let v = *v;
            let way = (v.to - v.from).with_y(0.0);
            tr.translation = if v.t < v.secs { v.at() } else { v.to };
            let off = crate::limbs::wrap(s.yaw_to(way) - s.yaw);
            s.yaw += off * (1.0 - (-dt * 12.0).exp());
            tr.rotation = Quat::from_rotation_y(s.yaw);
            s.speed = way.length() / v.secs;
            s.going = way.normalize_or_zero() * 1.8;
            (s.aiming, s.crouch, s.ready, s.prone, s.out) = (false, false, false, false, false);
            (s.stuck, s.turning) = (0.0, 0.0);
            s.fire_cd = s.fire_cd.max(0.35);
            s.vault = (v.t < v.secs).then_some(v);
            continue;
        }
        // Down on their front, only while there's a fight on and something to be said for it.
        let was_prone = std::mem::take(&mut s.prone);
        s.prone_t -= dt;
        let to_player = mark.at - pos;
        let dist = to_player.length();
        let mut want = Vec3::ZERO;
        // Where that's towards, if it's a place and not only a direction.
        let mut going: Option<Vec3> = None;
        let mut speed = if s.pace > 0.0 { s.pace } else { 1.5 };
        let mut face: Option<Vec3> = None;
        // Guards keep within a few steps of whoever they're guarding.
        let ward = match s.role {
            Role::Guard(who) if !crate::trailer::active() => others.iter().find(|o| o.0 == who).map(|o| o.1),
            _ => None,
        };
        // And those with you keep to you: at a run if they've fallen behind.
        let mut late = 1.0f32;
        // (Lending a hand with your base while you're there, they get on with that.)
        let building = s.post.is_some_and(|p| p.act == crate::campworks::Act::Build);
        let follows = s.follows && !building;
        if follows {
            let gap = pos.distance(you.at);
            s.home = you.at;
            if gap > 38.0 && s.mode != Mode::Idle && s.mode != Mode::Patrol && !s.sees {
                (s.mode, s.foe, s.last_seen, s.cover, s.awareness) = (Mode::Idle, None, None, None, 0.0);
            }
            if gap > 5.5 && (s.mode == Mode::Idle || s.goal.distance(you.at) > 5.0) && matches!(s.mode, Mode::Idle | Mode::Patrol) {
                let side = if e.index_u32() % 2 == 0 { 1.0 } else { -1.0 };
                let ahead = Quat::from_rotation_y(player.yaw);
                (s.goal, s.mode) = (you.at + ahead * Vec3::new(1.7 * side, 0.0, 1.6 + (e.index_u32() % 3) as f32), Mode::Patrol);
            }
            late = if gap > 16.0 { 4.9 } else if gap > 8.0 { 3.4 } else { 1.9 };
        }
        if let Some(at) = ward {
            s.home = at;
            if s.mode == Mode::Idle && pos.distance(at) > 7.0 {
                s.idle_t = 0.0;
            }
            // Falling behind, they jog to catch up.
            speed = if pos.distance(at) > 9.0 { 2.8 } else { 1.6 };
        }
        if building {
            speed = 3.1;
        }
        if follows {
            speed = late;
        }
        // Whatever they were at, this comes first.
        if s.post.is_some() && (!matches!(s.mode, Mode::Idle | Mode::Patrol) || follows || s.stung.1 > 0.0) {
            (s.post, s.posted) = (None, false);
        }
        match s.mode {
            Mode::Idle if s.posted && s.idle_t > dt => {
                (s.aiming, s.crouch) = (false, false);
                s.idle_t -= dt;
                if let Some(p) = s.post {
                    let off = Vec3::new(p.at.x - pos.x, 0.0, p.at.y - pos.z);
                    (want, speed) = (off.clamp_length_max(0.3) / 0.3, 0.5);
                    if off.length() < 0.04 {
                        want = Vec3::ZERO;
                    }
                    face = Some(Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
                }
            }
            Mode::Idle if s.posted => {
                // Up again, and a moment to do it in.
                (s.post, s.posted, s.idle_t) = (None, false, 0.9);
            }
            Mode::Idle => {
                (s.aiming, s.crouch) = (false, false);
                s.idle_t -= dt;
                if s.idle_t <= 0.0 {
                    let a = rng.random_range(0.0..6.28f32);
                    let (near, r) = if ward.is_some() || s.follows { (1.8, 4.5) } else if s.raid || s.side == Side::Yours { (3.0, 8.0) } else { (3.0, 22.0) };
                    s.goal = s.home + Vec3::new(a.cos(), 0.0, a.sin()) * rng.random_range(near..r);
                    if s.role == Role::Sexton {
                        // Up and down the middle of the road.
                        s.goal = ROW + Vec3::new(rng.random_range(-34.0..34.0), 0.0, rng.random_range(-2.5..2.5));
                    } else if ward.is_none() && !s.follows && !s.raid && rng.random::<f32>() < 0.72 {
                        // More often than not there's something to do, or somewhere to sit.
                        let home = s.home.xz();
                        let free: Vec<_> = crate::region::REGION.sites_near(home).filter(|p| p.at.distance(home) < 26.0).flat_map(crate::campworks::posts).filter(|p| busy.iter().all(|t| t.distance(p.at) > 0.8)).collect();
                        if !free.is_empty() {
                            let p = free[rng.random_range(0..free.len())];
                            busy.push(p.at);
                            (s.post, s.goal) = (Some(p), Vec3::new(p.at.x, pos.y, p.at.y));
                        }
                    }
                    s.mode = Mode::Patrol;
                }
            }
            Mode::Patrol => {
                (s.aiming, s.crouch) = (false, false);
                let d = (s.goal - pos).with_y(0.0);
                if d.length() < if s.post.is_some() { 0.45 } else { 1.0 } {
                    s.mode = Mode::Idle;
                    s.idle_t = rng.random_range(2.0..7.0);
                    if let Some(p) = s.post {
                        (s.posted, s.idle_t) = (true, if p.act == crate::campworks::Act::Guard { rng.random_range(12.0..35.0) } else { rng.random_range(25.0..80.0) });
                    }
                } else if s.post.is_some() && s.stuck > 0.7 {
                    // Can't get at it.
                    (s.post, s.mode, s.idle_t) = (None, Mode::Idle, 1.0);
                } else {
                    (want, going) = (d.normalize(), Some(s.goal));
                }
            }
            Mode::Search => {
                (s.ready, s.bound) = (false, false);
                speed = 2.6;
                let target = s.last_seen.unwrap_or(s.home);
                let d = (target - pos).with_y(0.0);
                if s.look_t > 0.0 {
                    // Stands and looks about, one side and then the other.
                    s.look_t -= dt;
                    let turn = s.yaw + (s.look_t * 2.4).sin() * 0.5;
                    face = Some(Vec3::new(-turn.sin(), 0.0, -turn.cos()));
                    s.aiming = s.look_t > 0.0;
                } else if d.length() < 2.5 && s.sweep > 0 {
                    // Not here. Somewhere near, then: each of them tries a different way.
                    s.sweep -= 1;
                    s.look_t = rng.random_range(1.4..2.6);
                    let a = rng.random_range(0.0..std::f32::consts::TAU);
                    let next = target + Vec3::new(a.cos(), 0.0, a.sin()) * rng.random_range(6.0..13.0);
                    s.last_seen = Some(if terrain.in_play_area(next.x, next.z) { next } else { target });
                } else if d.length() < 2.5 {
                    s.aiming = false;
                    s.last_seen = None;
                    s.mode = Mode::Idle;
                    s.idle_t = 4.0;
                    if s.raid {
                        s.home = base.raid.map_or(s.home, |b| b.0);
                    }
                } else {
                    (want, going) = (d.normalize(), Some(target));
                    // The last few steps with the gun up, ready for you.
                    s.aiming = d.length() < 16.0;
                    if s.aiming {
                        speed = 2.1;
                        // Gun to one side and then the other, into whatever they're passing.
                        let a = s.yaw_to(d) + 0.55 * (time.elapsed_secs() * 1.7 + e.index_u32() as f32).sin().clamp(-0.8, 0.8);
                        face = Some(Vec3::new(-a.sin(), 0.0, -a.cos()));
                    }
                }
                s.crouch = false;
            }
            Mode::Engage => {
                s.engaged_t += dt;
                face = Some(to_player);
                speed = 2.8;
                let flat = to_player.with_y(0.0).normalize_or_zero();
                let aside = Vec3::new(-flat.z, 0.0, flat.x);
                // Soldiers, chiefs and raiders have been taught this. The rest have picked it up.
                let trained = s.role != Role::Scav || s.raid || s.chief.is_some() || matches!(s.side, Side::Garrison | Side::Rival(_));
                let covered = skill.team && crossing.iter().any(|c| c.0 != e && c.1 == s.side);
                // Shot at, they don't stand there: a quick step out of the way, gun still up.
                s.dash.1 -= dt;
                let stung = s.hits != s.minded.0 || s.suppress > s.minded.1 + 0.3;
                s.minded = (s.hits, s.suppress);
                let hidden = s.cover.is_some_and(|c| !s.out && pos.with_y(c.at.y).distance(c.at) < 0.5);
                if (stung || s.engaged_t < 0.1 && s.sees) && !hidden && s.dash.1 < -1.1 && s.heal_t <= 0.0 && s.perch.is_none() && rng.random::<f32>() < if trained { 0.85 } else { 0.55 } {
                    let first = if rng.random::<bool>() { 1.0 } else { -1.0 };
                    // (Back towards their cover, if they've just leaned out of it.)
                    let first = s.cover.filter(|_| s.out).map_or(first, |c| (c.at - pos).dot(aside).signum());
                    let free = |way: Vec3| colliders.raycast(pos + Vec3::Y * 0.9, way, 1.9).is_none();
                    if let Some(way) = [first, -first].into_iter().map(|k| (aside * k - flat * 0.25).normalize_or_zero()).find(|w| free(*w)) {
                        s.dash = (way, rng.random_range(0.35..0.6));
                    }
                }
                // If they were sent to take the place, they won't trade shots across it all day: now and then
                // one goes in while the others keep you busy.
                let fit = s.hp > 55.0 && s.suppress < 0.5 && s.heal_t <= 0.0 && s.reload_t <= 0.0 && s.rush <= 0.0;
                if s.raid && skill.team && fighting > 1 && fit && s.sees && s.engaged_t > 12.0 && (15.0..34.0).contains(&dist) && rng.random::<f32>() < 0.03 * dt {
                    // (As far as is worth it: near enough to hurt you, and still with something to get behind.)
                    s.rush = ((dist - 9.5) / 4.2).min(4.0);
                    s.shout = Some("rush");
                }
                // Fight from cover: pick something to put between you and the player, run there,
                // then lean out to shoot and get back behind it. Move on now and then.
                s.cover_t -= dt;
                // Badly hurt, they get further back and see to it before they come on again.
                if s.hp < 45.0 && s.meds > 0 && s.heal_t <= 0.0 {
                    (s.meds, s.heal_t, s.rush, s.flank) = (s.meds - 1, HEAL_SECS, 0.0, 0.0);
                    s.cover = find_cover(pos - flat * 8.0, 16.0, mark.eye, &colliders, &terrain, |c| taken.iter().any(|(o, t)| *o != e && t.distance(c) < 1.6));
                    s.cover_t = 14.0;
                    (s.out, s.peek_t) = (false, 0.0);
                    if fighting > 1 {
                        s.shout = Some("heal");
                    }
                }
                // One moves at a time, and only once the last one's in.
                if covered && s.cover_t <= 0.0 && s.cover.is_some() && !s.bound {
                    s.cover_t = 0.4;
                }
                if s.heal_t <= 0.0 && (s.cover_t <= 0.0 || s.cover.is_some_and(|c| c.at.distance(mark.at) < 6.0)) {
                    // With someone else keeping you busy, some of them come round the side.
                    let friends = fighting - 1;
                    s.flank = if skill.team && friends > 0 && dist > 14.0 && rng.random::<f32>() < 0.45 { if rng.random::<bool>() { 1.0 } else { -1.0 } } else { 0.0 };
                    // Sent to take the place off you, they come on from cover to cover: most of them, most of the time.
                    let on = if s.raid && friends > 0 && s.hp > 45.0 && rng.random::<f32>() < 0.65 { (dist - 9.0).clamp(0.0, 11.0) } else { 0.0 };
                    let around = pos + Vec3::new(-flat.z, 0.0, flat.x) * s.flank * 16.0 + flat * on.max(7.0 * s.flank.abs());
                    let holds = s.holds;
                    let full = |c: Vec3| taken.iter().any(|(o, t)| *o != e && t.distance(c) < 1.6) || holds.is_some_and(|(at, far)| c.xz().distance(at) > far);
                    s.cover = find_cover(around, 14.0, mark.eye, &colliders, &terrain, full).or_else(|| find_cover(pos, 26.0, mark.eye, &colliders, &terrain, full));
                    s.cover_t = if trained { rng.random_range(5.0..9.0) } else { rng.random_range(7.0..12.0) } + 3.0 * s.flank.abs();
                    s.leaned = 0;
                    s.bound = s.cover.is_some_and(|c| c.at.distance(pos) > 3.0);
                    if s.flank != 0.0 && rng.random::<f32>() < 0.5 {
                        s.shout = Some("flank");
                    }
                    if s.cover.is_none() {
                        s.cover_t = 2.0;
                    }
                    (s.out, s.peek_t) = (false, rng.random_range(0.3..0.9));
                    s.crouch = rng.random::<f32>() < 0.6;
                }
                let mut holding = false;
                if let Some(c) = s.cover {
                    let was_out = s.out;
                    s.peek(&c, dt, pos, rng);
                    if s.out && !was_out {
                        // Never twice at the same height, or for the same time: sometimes it's only a look.
                        s.leaned += 1;
                        s.knee = !c.low && rng.random::<f32>() < 0.45;
                        if rng.random::<f32>() < 0.25 {
                            s.peek_t = rng.random_range(0.5..0.8);
                        } else if trained && !c.low && dist > 16.0 && s.weapon.is_long_gun() && rng.random::<f32>() < 0.28 && room_to_lie(c.peek, s.yaw, mark.eye, &colliders, &terrain) {
                            // Or flat on the ground, where nobody's looking for a head.
                            s.peek_t = rng.random_range(4.0..6.5);
                            s.prone_t = s.peek_t - RISES;
                        }
                        // They've seen where you shoot from. Somewhere else, after this one.
                        if trained && s.leaned > 2 {
                            s.cover_t = s.cover_t.min(s.peek_t + 0.5);
                        }
                    }
                    if s.out && covered {
                        // Somebody's running: stay on the gun until they're in.
                        s.peek_t = s.peek_t.max(0.4);
                    }
                    let d = (if s.out { c.peek } else { c.at } - pos).with_y(0.0);
                    if d.length() > 0.25 {
                        want = d.normalize();
                        let there = pos.with_y(c.at.y).distance(c.at) < c.at.distance(c.peek) + 0.4;
                        // A short way, they go gun up and shooting. Further, head down and run.
                        let fighting = s.sees && d.length() < 6.0 && s.suppress < 0.9 && s.reload_t <= 0.0;
                        speed = if there { 2.2 } else if fighting { 2.9 } else { 4.7 };
                        going = (!there).then_some(c.at);
                        // (Shuffling out and back, the rifle stays up.)
                        holding = there;
                        if d.length() > 2.5 && !fighting {
                            face = None;
                        }
                    } else {
                        holding = true;
                    }
                    if holding {
                        s.bound = false;
                        s.crouch = if s.out { s.knee && (s.sees || s.lost_t < 0.5) } else { c.low };
                        // You've got round it: time to find somewhere better.
                        if s.sees && !s.out && d.length() < 0.25 {
                            s.cover_t -= dt * 6.0;
                        }
                    }
                } else if s.heal_t > 0.0 {
                    // Nothing to get behind: back off a little, then down on one knee.
                    if s.sees && s.heal_t > HEAL_SECS - 0.1 && dist < 20.0 {
                        want = -flat;
                        s.heal_t = (s.heal_t - dt * 0.05).max(HEAL_SECS - 0.1);
                    } else {
                        holding = true;
                    }
                } else if dist > 35.0 || !s.sees {
                    // On to where you are, or were when they last saw you.
                    let at = if s.sees { mark.at } else { s.last_seen.unwrap_or(mark.at) };
                    let d = (at - pos).with_y(0.0);
                    if d.length() > 1.5 {
                        (want, going) = (d.normalize(), Some(at));
                    }
                } else if dist < 8.0 {
                    // Backing off to one side, and facing you.
                    (want, speed) = ((aside * if e.index_u32() % 2 == 0 { 0.7 } else { -0.7 } - flat).normalize_or_zero(), 2.8);
                } else {
                    // Caught in the open: a few steps one way, plant, shoot, a few the other.
                    holding = true;
                    s.crouch = false;
                    // Or down on their front, if it's far enough for that to make them hard to hit; sooner with
                    // rounds going past. Then up and off to somewhere else.
                    let keen = (if trained { 0.35 } else { 0.08 }) + 0.6 * s.suppress.min(1.0);
                    if s.prone_t < -3.5 && dist > 22.0 && s.weapon.is_long_gun() && rng.random::<f32>() < keen * dt && room_to_lie(pos, s.yaw, mark.eye, &colliders, &terrain) {
                        s.prone_t = rng.random_range(4.5..9.0);
                    }
                    s.strafe.1 -= dt;
                    if s.strafe.1 <= 0.0 {
                        let planted = s.strafe.0 != 0.0 && rng.random::<f32>() < 0.45;
                        s.strafe = if planted { (0.0, rng.random_range(0.35..0.8)) } else { (if rng.random::<bool>() { 1.0 } else { -1.0 }, rng.random_range(0.5..1.2)) };
                    }
                    if s.strafe.0 != 0.0 && colliders.raycast(pos + Vec3::Y * 0.9, aside * s.strafe.0, 1.0).is_some() {
                        s.strafe.0 *= -1.0;
                    }
                    // (Closer if it's a long shot, further back if you're on top of them.)
                    let nearer = if dist > 24.0 { 0.45 } else if dist < 12.0 { -0.45 } else { 0.0 };
                    want = (aside * s.strafe.0 + flat * nearer * s.strafe.0.abs()).normalize_or_zero();
                    speed = if trained { 2.7 } else { 2.2 };
                }
                // Going to ground, or getting up again, takes them a moment that they can't do much else with.
                if s.prone_t > 0.0 && s.rush <= 0.0 && s.throw.is_none() && dist > 9.0 && (s.sees || s.lost_t < 2.5 || !was_prone) {
                    (s.prone, holding, going) = (true, true, None);
                    s.dash.1 = s.dash.1.min(0.0);
                    if s.cover.is_none() {
                        // Pulling themselves along a bit between bursts.
                        want = if s.fire_cd > 0.7 && s.down >= 1.0 { want } else { Vec3::ZERO };
                    }
                    (s.crouch, s.cover_t) = (true, s.cover_t.max(0.3));
                } else {
                    s.prone_t = s.prone_t.min(0.0);
                }
                if s.dash.1 > 0.0 {
                    (want, speed, face, holding, going) = (s.dash.0, 3.1, Some(to_player), true, None);
                    s.crouch = false;
                }
                if s.down > 0.0 {
                    speed = speed.min(0.62);
                    s.crouch = true;
                }
                if s.rush > 0.0 && dist > 3.5 {
                    // You're busy with your gun: now.
                    (s.cover, s.cover_t) = (None, 0.5);
                    (want, speed, face, holding) = (flat, 4.2, Some(to_player), false);
                    going = Some(mark.at);
                }
                if s.heal_t > 0.0 && holding {
                    s.heal_t -= dt;
                    if s.heal_t <= 0.0 {
                        s.hp = (s.hp + 35.0).min(75.0);
                        (s.lame, s.shaky) = (s.lame * 0.5, s.shaky * 0.5);
                        s.cover_t = 1.0;
                    }
                }
                let healing = s.heal_t > 0.0;
                if !s.sees && holding && !healing && s.engaged_t > 3.0 && s.cover_t < 3.0 && (2.0..6.0).contains(&s.lost_t) {
                    // Lost sight from cover: push forward to find the player again.
                    s.cover = None;
                    going = Some(s.last_seen.unwrap_or(mark.at));
                    want = flat;
                    holding = false;
                }
                // (Any time they face you and aren't running, it's with the gun up.)
                s.aiming = holding || face.is_some() && speed <= 3.3 && !healing;
                // Nothing to shoot at from down here: the gun comes off the eye, and goes back up on the way out.
                s.ready = holding && !s.out && !s.sees && s.dash.1 <= 0.0 && s.cover.is_some();
                s.raised = s.sees && dist < 14.0 && face.is_some() && !healing;
                if !holding {
                    s.crouch = false;
                } else if s.dash.1 <= 0.0 && (s.suppress > 0.7 && s.cover.is_some() || s.reload_t > 0.0 && s.cover.is_some() || healing) {
                    s.crouch = true;
                }
                // Pinned behind something low, some put the gun over the top and let go without looking.
                let hidden = holding && !s.out && s.cover.is_some_and(|c| c.low && pos.with_y(c.at.y).distance(c.at) < 0.4);
                let able = hidden && !healing && s.reload_t <= 0.0 && s.throw.is_none() && s.mag > 2 && s.last_seen.is_some() && (4.0..45.0).contains(&dist);
                if !able {
                    s.blind = 0.0;
                } else if s.blind > 0.0 {
                    s.blind -= dt;
                    if s.blind <= 0.0 {
                        (s.fire_cd, s.burst) = (rng.random_range(1.0..2.2), 0);
                    }
                } else if (0.6..1.6).contains(&s.suppress) && s.fire_cd <= 0.0 && rng.random::<f32>() < 0.5 * dt {
                    (s.blind, s.fire_cd, s.burst) = (rng.random_range(1.1..1.9), 0.45, 0);
                }
                let blind = s.blind > 0.0;
                // Out of sight but not forgotten: with friends on the move, somebody keeps your
                // head down by shooting at where you were.
                let pinning = skill.team && !s.sees && holding && s.out && fighting > 1 && s.flank == 0.0 && (s.lost_t > 0.6 || covered) && s.mag > 4 && (9.0..55.0).contains(&dist) && s.last_seen.is_some();
                // Shooting.
                s.fire_cd -= dt;
                // Pinned down, they wait for a gap.
                let settled = s.down <= 0.0 || s.down >= 1.0 && s.speed < 0.2;
                let ready = if blind { true } else { settled && (s.sees || pinning) && s.suppress < if s.prone { 1.4 } else { 1.0 } && s.up > 0.9 && (holding || s.aiming) };
                if ready && s.fire_cd <= 0.0 && s.reload_t <= 0.0 && !healing && s.throw.is_none() {
                    let kind = HandKind::from_item(s.weapon);
                    let g = gun(kind);
                    let parts = crate::guns::combined(&s.mods);
                    let quiet = g.loud * parts.loud < 50.0;
                    let round = crate::ballistics::round(s.weapon.rounds().first().copied().unwrap_or(ItemId::Ammo762));
                    let muzzle = barrel(&s, pos, &colliders);
                    let mut aim = mark.eye - Vec3::Y * if mark.prone > 0.5 { 0.05 } else { 0.35 };
                    if blind {
                        aim = s.last_seen.unwrap_or(mark.at) + Vec3::Y * 1.0;
                    } else if pinning {
                        aim = s.last_seen.unwrap_or(mark.at) + Vec3::Y * 1.25;
                        if s.burst == 0 && rng.random::<f32>() < 0.3 {
                            s.shout = Some("pin");
                        }
                    }
                    // They hold over for the drop and lead a runner, though not perfectly.
                    let speed = round.speed * g.barrel;
                    let (drop, eta) = crate::ballistics::drop_at(&round, speed, muzzle.distance(aim));
                    aim += Vec3::Y * drop + if pinning || blind { Vec3::ZERO } else { mark.vel.with_y(0.0) * eta * 0.75 };
                    let mut spread = (2.2 + dist * 0.05 + mark.moving * 0.4 - (s.engaged_t * 0.4).min(1.4)).max(0.8);
                    spread += 0.6 * mark.crouch + 0.5 * mark.prone + 0.5 * mark.lean.abs() + 2.2 * s.suppress + s.shaky;
                    if s.role != Role::Scav {
                        spread *= 0.8;
                    }
                    if pinning {
                        spread += 1.2;
                    }
                    // Elbows on the ground, it hardly moves.
                    spread *= 1.0 - 0.25 * s.down;
                    // On the move it goes wide.
                    spread += 0.55 * s.speed.min(3.3);
                    if blind {
                        spread += 6.0;
                    }
                    // (They fire a good deal more than they used to: this keeps what it costs you about the same.)
                    spread *= skill.spread * 1.12;
                    let base_dir = (aim - muzzle).normalize();
                    let jitter = Quat::from_euler(EulerRot::YXZ, rng.random_range(-1.0..1.0f32) * spread.to_radians(), rng.random_range(-1.0..1.0f32) * spread.to_radians(), 0.0);
                    let dir = jitter * base_dir;
                    // Their aim is a game choice, so their bullets do a bit less than yours.
                    let soft = crate::ballistics::Round { damage: round.damage * 0.62 * skill.hurt, ..round };
                    for n in 0..round.pellets {
                        let d = if round.pellets == 1 {
                            dir
                        } else {
                            let cone = g.pellet_spread.to_radians();
                            Quat::from_euler(EulerRot::YXZ, rng.random_range(-cone..cone), rng.random_range(-cone..cone), 0.0) * dir
                        };
                        spawn_bullet(&mut commands, &fx, Bullet::new(muzzle, d, speed, soft, false, Some(e)), muzzle, n < 3);
                    }
                    let dir = base_dir;
                    crate::trailer::log_shot("scav");
                    if !quiet {
                        spawn_muzzle_flash(&mut commands, &fx, muzzle, dir, rng);
                        spawn_flash_light(&mut commands, muzzle, exposure.ev100);
                    }
                    shots.write(Gunshot { pos: muzzle, by_player: false, crack: None, loud: g.loud * parts.loud, gun: Some(kind) });
                    s.shots += 1;
                    // An empty gun means a few seconds' reload with their head down: your chance.
                    s.mag = s.mag.saturating_sub(1);
                    if s.mag == 0 {
                        s.reload_t = rng.random_range(2.6..3.8);
                        s.reload_all = s.reload_t;
                        s.shout = Some("reload");
                        if s.cover.is_none() {
                            s.cover_t = 0.0;
                        }
                    }
                    s.burst += 1;
                    // Long bursts close up or for a friend on the move; two or three, or one at a time, further out.
                    let burst_len = if g.auto { if dist < 11.0 || covered { rng.random_range(5..9) } else if dist > 38.0 { rng.random_range(1..3) } else { rng.random_range(2..5) } } else if round.pellets > 1 { 1 } else { 2 };
                    if blind {
                        // (Until their arms come down.)
                        s.fire_cd = if g.auto { g.interval } else { rng.random_range(0.3..0.45) };
                    } else if s.burst >= burst_len {
                        s.burst = 0;
                        // Shot said, and usually back behind it before you answer.
                        if s.out && rng.random::<f32>() < 0.65 {
                            s.peek_t = s.peek_t.min(0.3);
                        }
                        s.fire_cd = if covered { rng.random_range(0.3..0.7) } else { rng.random_range(0.5..1.5) * if pinning { 1.4 } else { 1.0 } };
                    } else {
                        s.fire_cd = if g.auto { g.interval } else { 0.35 };
                    }
                }
            }
        }
        s.down = (s.down + if s.prone { dt / DROPS } else { -dt / RISES }).clamp(0.0, 1.0);
        // A grenade over your cover flushes you out: from somewhere behind their own, if they've
        // not had a clear shot for a while.
        s.frag_cd -= dt;
        if s.mode == Mode::Engage && s.down <= 0.0 && s.frags > 0 && s.frag_cd <= 0.0 && *calm <= 0.0 && s.engaged_t > 6.0 && (10.0..27.0).contains(&dist) && !s.sees && s.lost_t < 4.0 {
            s.frag_cd = rng.random_range(2.0..5.0);
            let from = pos + Vec3::Y * 1.75;
            let to = s.last_seen.unwrap_or(mark.at) + Vec3::new(rng.random_range(-2.0..2.0), 0.0, rng.random_range(-2.0..2.0));
            let vel = crate::grenade::lob(from, to);
            // Not into the wall or the branch right in front of them.
            if rng.random::<f32>() < 0.6 && colliders.raycast(from, vel.normalize(), 5.0).is_none() {
                s.frags -= 1;
                *calm = 14.0;
                s.fire_cd = s.fire_cd.max(1.6);
                s.throw = Some((0.0, Some(to)));
                s.shout = Some("throw");
            }
        }
        // Back, over and away: it leaves the hand part of the way through.
        if let Some((t, to)) = s.throw {
            let t = t + dt;
            let mut left = to;
            if let Some(to) = to.filter(|_| t >= LET_GO) {
                let head = pos + Vec3::Y * 1.75;
                let from = if s.hand.distance(head) < 1.2 { s.hand } else { head };
                let vel = crate::grenade::lob(from, to);
                throws.write(crate::grenade::Throw { kind: ItemId::FragGrenade, from: from + vel.normalize() * 0.25, vel, by_player: false, fuse: None, show: false });
                left = None;
            }
            s.throw = (t < THROW_SECS).then_some((t, left));
            // Up on both feet for it.
            s.crouch = false;
            want *= 0.3;
        }
        // Round corners and through doorways. Raiders come through what they can't get round.
        if let Some(at) = going.filter(|_| s.sidestep <= 0.0) {
            // In a fight, or looking for one, the short way: over what's in between. (Raiders on your
            // base have to come through it.)
            s.route.climbs = matches!(s.mode, Mode::Engage | Mode::Search) && !s.raid && s.lame < 0.35 && s.perch.is_none();
            let way = s.route.steer(pos, at, dt, &mut nav, (&colliders, &terrain));
            if way.is_some() && s.route.at_a_wall() {
                if s.down > 0.05 || s.throw.is_some() || s.reload_t > 0.0 || s.heal_t > 0.0 {
                    // (With their hands full, or still getting up, it has to wait.)
                    speed = 0.0;
                } else {
                    s.vault = s.route.climb(pos, &mut nav, (&colliders, &terrain)).map(|v| crate::player::Vault { secs: v.secs * 1.35, ..v });
                }
            }
            if let Some(way) = way.filter(|_| s.route.whole || !s.raid) {
                want = way;
                if s.mode != Mode::Engage {
                    face = None;
                }
            } else if s.route.no_further() && !s.raid && s.mode != Mode::Engage {
                // There's no way in: near enough.
                want = Vec3::ZERO;
                (s.goal, s.last_seen) = (pos, s.last_seen.map(|_| pos));
            }
        }
        // And one landing near them has them running.
        if let Some((gt, _)) = live.iter().find(|(gt, g)| g.kind == ItemId::FragGrenade && gt.translation.distance(pos) < 8.0) {
            want = (pos - gt.translation).with_y(0.0).normalize_or(Vec3::X);
            speed = 5.0;
            face = None;
            if s.aiming || s.cover.is_some() {
                s.shout = Some("nade");
            }
            (s.aiming, s.crouch, s.raised) = (false, false, false);
            (s.prone, s.prone_t) = (false, 0.0);
            speed *= 1.0 - 0.8 * s.down;
            (s.cover, s.cover_t) = (None, 0.0);
            s.fire_cd = s.fire_cd.max(0.8);
        }
        if s.sidestep > 0.0 {
            s.sidestep -= dt;
            let side = Vec3::new(-want.z, 0.0, want.x);
            want = (want * 0.3 + side).normalize_or_zero();
        }
        // Not shoulder to shoulder.
        for (o, at) in &others {
            let apart = (pos - *at).with_y(0.0);
            if *o != e && apart.length() < 1.15 {
                let push = apart.normalize_or(if e.index_u32() > o.index_u32() { Vec3::X } else { Vec3::NEG_X }) * (1.15 - apart.length()) * 1.6;
                want = (want + push).clamp_length_max(1.0);
            }
        }
        // Up a tower, that's where they stay: they've the best of it from there.
        if s.perch.is_some() {
            (want, s.cover) = (Vec3::ZERO, None);
        }
        // Move.
        let to = want * speed * (1.0 - s.lame) * (1.0 - 0.8 * s.flinch);
        // (Quicker to stop than to get going, or they'd run out past the cover they were making for.)
        let secs = if to.length_squared() < s.going.length_squared() { 0.07 } else { 0.15 };
        s.going = if s.perch.is_some() || to == Vec3::ZERO && s.going.length_squared() < 0.0025 { Vec3::ZERO } else { to + (s.going - to) * (-dt / secs).exp() };
        let step = s.going * dt;
        let mut next = pos + step;
        colliders.resolve(&mut next, 0.32, 1.8);
        if !terrain.in_play_area(next.x, next.z) || terrain.height(next.x, next.z) < terrain.water_at(next.x, next.z) - 0.6 {
            next = pos;
        }
        // The country round the shelter is out of bounds to anybody who means you harm (haven.rs).
        let mut turned_back = false;
        if let Some(h) = haven.as_ref().filter(|_| !crate::trailer::active() && s.side != Side::Yours && !s.follows && (s.riled > 0.0 || ties.as_ref().is_none_or(|t| t.hostile(s.side)))) {
            if h.holds(pos.xz(), 0.0) || h.bars(pos.xz(), next.xz()) {
                turned_back = h.bars(pos.xz(), next.xz());
                if turned_back {
                    next = pos;
                }
                if h.holds(s.home.xz(), 4.0) {
                    s.home = h.outside(if s.home.xz().distance(h.0) > 1.0 { s.home.xz() } else { pos.xz() }).extend(0.0).xzy();
                }
                // Off home, unless there's somebody shooting at them.
                if s.stung.1 <= 0.0 && s.foe.is_none() || h.holds(s.goal.xz(), 0.0) && s.mode == Mode::Patrol {
                    (s.sees, s.awareness, s.last_seen, s.cover, s.aiming, s.crouch) = (false, 0.0, None, None, false, false);
                    (s.mode, s.goal, s.rush, s.sweep) = (Mode::Patrol, s.home, 0.0, 0);
                }
            }
        }
        next.y = terrain.height(next.x, next.z);
        if let Some(top) = colliders.floor_under(next, 0.3, 0.5) {
            next.y = next.y.max(top);
        }
        if let Some(p) = s.perch {
            next = p;
        }
        let moved = (next - pos).with_y(0.0).length();
        if turned_back {
            s.stuck = 0.0;
        } else if want.length() > 0.1 && moved < step.length() * 0.3 {
            s.stuck += dt;
            if s.stuck > 0.8 {
                // Raiders break through what blocks them; others walk around.
                let chest = pos + Vec3::Y * 1.1;
                if let Some(h) = colliders.raycast(chest, want, 1.4) {
                    if matches!(h.kind, Some(ColKind::Structure | ColKind::Rampart)) && (s.raid || s.mode == Mode::Engage) {
                        if let Some(target) = h.entity {
                            structure_damage.write(StructureDamage { entity: target, amount: 30.0 * dt });
                        }
                    } else if s.sidestep <= 0.0 {
                        s.sidestep = rng.random_range(0.8..1.6);
                    }
                } else if s.sidestep <= 0.0 {
                    s.sidestep = 1.0;
                }
            }
        } else {
            s.stuck = 0.0;
        }
        if !s.aiming {
            // (With the gun up, limbs.rs counts each foot as it comes down.)
            s.walk += moved * 3.2;
        }
        s.speed = moved / dt.max(1e-4);
        tr.translation = next;
        let look = face.unwrap_or(want);
        if look.with_y(0.0).length() > 0.01 {
            let target_yaw = (-look.x).atan2(-look.z);
            let mut dyaw = target_yaw - s.yaw;
            while dyaw > std::f32::consts::PI { dyaw -= std::f32::consts::TAU; }
            while dyaw < -std::f32::consts::PI { dyaw += std::f32::consts::TAU; }
            let mut round = Spring { x: 0.0, v: s.turning };
            // (Quicker on to somebody to shoot at than out for a stroll.)
            round.step(dyaw, if s.aiming && s.mode == Mode::Engage { 2.5 } else { 1.45 }, 1.0, dt);
            (s.yaw, s.turning) = (s.yaw + round.x, round.v);
        } else {
            s.turning = 0.0;
        }
        tr.rotation = Quat::from_rotation_y(s.yaw);
        // Eyes: on what they're fighting, on a noise they aren't sure of, or here and there.
        let eyes = next + Vec3::Y * s.eyes();
        let at = if s.sees { Some(mark.eye - Vec3::Y * 0.3) } else { s.last_seen.map(|p| p + Vec3::Y * 1.2) };
        s.pitch = at.filter(|_| s.mode == Mode::Engage).map_or(0.0, |a| (a.y - eyes.y).atan2(a.xz().distance(eyes.xz()).max(0.5)));
        let t = time.elapsed_secs() + e.index_u32() as f32 * 3.7;
        s.look = if s.mode == Mode::Engage || s.awareness > 0.25 && dist < 60.0 {
            let d = Quat::from_rotation_y(-s.yaw) * to_player;
            Vec2::new((-d.x).atan2(-d.z).clamp(-1.0, 1.0), 0.0)
        } else if s.speed < 0.25 {
            // Standing about: over one shoulder, then the other, never quite the same.
            Vec2::new(0.62 * ((t * 0.31).sin() + 0.5 * (t * 0.73).sin()).clamp(-1.0, 1.0), 0.06 * (t * 0.47).sin() - 0.04)
        } else {
            Vec2::new(0.35 * (t * 0.8).sin(), -0.05)
        };
    }
}

/// Whether there's a body's length of clear, level ground behind `at` for somebody facing `yaw` to lie
/// on, and a sight of `mark` from down there.
fn room_to_lie(at: Vec3, yaw: f32, mark: Vec3, colliders: &Colliders, terrain: &Terrain) -> bool {
    let back = Quat::from_rotation_y(yaw) * Vec3::Z;
    let h = |p: Vec3| terrain.height(p.x, p.z);
    let feet = at + back * 1.15;
    (h(feet) - h(at)).abs() < 0.4 && (at.y - h(at)).abs() < 0.15 && colliders.raycast(at + Vec3::Y * 0.35, back, 1.4).is_none() && colliders.raycast(at + Vec3::Y * 0.35, -back, 0.7).is_none() && line_of_sight(at + Vec3::Y * EYE_PRONE, mark, colliders, terrain)
}

/// Where a shot leaves their gun: the muzzle, or short of whatever it's poking into.
fn barrel(s: &Scav, pos: Vec3, colliders: &Colliders) -> Vec3 {
    let tall = if s.prone { 0.34 } else if s.crouch { 1.0 } else { 1.5 };
    let guess = pos + Quat::from_rotation_y(s.yaw) * Vec3::new(0.06, tall, -0.85);
    let at = s.muzzle.filter(|m| m.xz().distance(pos.xz()) < 1.5 && (m.y - pos.y - tall).abs() < 0.8).unwrap_or(guess);
    let chest = pos + Vec3::Y * (at.y - pos.y);
    let way = at - chest;
    match colliders.raycast(chest, way.normalize_or(Vec3::NEG_Z), way.length()) {
        Some(h) => chest + way.normalize_or_zero() * (h.dist - 0.08).max(0.0),
        None => at,
    }
}

impl Scav {
    /// What they're passing the time with, if they're at it: sat down, or their hands full.
    pub fn at_rest(&self) -> Option<crate::campworks::Act> {
        use crate::campworks::Act;
        let calm = self.posted && !self.aiming && !self.crouch && matches!(self.mode, Mode::Idle);
        // (A gun won't go over a shoulder with a pack on it.)
        self.post.map(|p| p.act).filter(|a| calm && *a != Act::Guard && (matches!(a, Act::Sit | Act::Build) || self.pack.is_none()))
    }

    /// How high their eyes are.
    fn eyes(&self) -> f32 {
        let up = if self.crouch { EYES.1 } else { EYES.0 };
        up + (EYE_PRONE - up) * self.down
    }

    /// The way to face to look along `d`.
    fn yaw_to(&self, d: Vec3) -> f32 {
        if d.xz().length_squared() < 1e-6 { self.yaw } else { (-d.x).atan2(-d.z) }
    }

    pub fn pose(&self, at: Vec3) -> Pose {
        Pose { at: at.to_array(), yaw: self.yaw, pitch: self.pitch, look: self.look.to_array(), speed: self.speed, crouch: self.crouch, aiming: self.aiming, raised: self.raised, reload: [self.reload_t.max(0.0), self.reload_all], shots: self.shots, blind: self.blind > 0.0, ready: self.ready, prone: self.prone, rest: self.at_rest() }
    }

    pub fn stand(&mut self, p: &Pose) {
        (self.yaw, self.pitch, self.look, self.speed) = (p.yaw, p.pitch, Vec2::from_array(p.look), p.speed);
        (self.crouch, self.aiming, self.raised, self.shots) = (p.crouch, p.aiming, p.raised, p.shots);
        [self.reload_t, self.reload_all] = p.reload;
        self.blind = p.blind as u8 as f32;
        self.ready = p.ready;
        self.prone = p.prone;
        self.posted = p.rest.is_some();
        self.post = p.rest.map(|act| crate::campworks::Post { at: Vec2::ZERO, yaw: p.yaw, act });
    }

    /// In and out from behind cover `c`, once they're at it.
    fn peek(&mut self, c: &Cover, dt: f32, pos: Vec3, rng: &mut impl Rng) {
        let there = pos.with_y(c.at.y).distance(c.at) < c.at.distance(c.peek) + 0.5;
        if !there || self.reload_t > 0.0 || self.heal_t > 0.0 || self.suppress > 0.8 {
            // Not while there's lead in the air, or an empty gun in their hands.
            (self.out, self.peek_t) = (false, self.peek_t.max(0.4));
            return;
        }
        self.peek_t -= dt;
        if self.peek_t <= 0.0 {
            self.out = !self.out;
            self.peek_t = if self.out { rng.random_range(1.5..2.8) } else { rng.random_range(0.6..1.7) };
        }
    }
}

/// What the difficulty setting does to them.
struct Skill {
    /// How quickly they make you out.
    eyes: f32,
    spread: f32,
    hurt: f32,
    /// Whether they flank, pin you down and rush you while you reload.
    team: bool,
}

impl Skill {
    fn at(level: u8) -> Self {
        match level {
            0 => Skill { eyes: 0.6, spread: 1.4, hurt: 0.7, team: false },
            1 => Skill { eyes: 1.0, spread: 1.0, hurt: 1.0, team: true },
            _ => Skill { eyes: 1.4, spread: 0.78, hurt: 1.2, team: true },
        }
    }
}

/// How long a scav takes to dress a wound, once they're behind something.
const HEAL_SECS: f32 = 4.5;

/// Somewhere to fight from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    /// Down here you can't be seen.
    pub at: Vec3,
    /// And from here you've a shot: a step to the side, or the same spot if standing up will do.
    pub peek: Vec3,
    /// Too low to stand behind.
    pub low: bool,
}

/// How high a scav's eyes are, standing and down on one knee.
const EYES: (f32, f32) = (1.6, 1.0);
/// And flat on the ground, up on their elbows.
const EYE_PRONE: f32 = 0.45;

/// The nearest good place to fight from within `reach` metres: behind a tree, a rock, a car or the
/// corner of a building, out of sight of `threat` (someone's eyes) but a step from a clear shot at
/// it, and that nobody has `taken`.
fn find_cover(pos: Vec3, reach: f32, threat: Vec3, colliders: &Colliders, terrain: &Terrain, taken: impl Fn(Vec3) -> bool) -> Option<Cover> {
    let mut spots: Vec<(f32, Vec3, Vec3, f32)> = Vec::new();
    let mut offer = |at: Vec3, peek: Vec3, top: f32| {
        let (at, peek) = (at.with_y(pos.y), peek.with_y(pos.y));
        let to_threat = at.distance(threat);
        // Not by running right past them.
        let run = at - pos;
        let along = ((threat - pos).with_y(0.0).dot(run) / run.length_squared().max(1e-3)).clamp(0.0, 1.0);
        let nearest = (pos + run * along).with_y(0.0).distance(threat.with_y(0.0));
        if nearest < 6.5 && nearest < pos.with_y(0.0).distance(threat.with_y(0.0)) - 1.0 {
            return;
        }
        if to_threat < 7.0 || run.length() > reach + 2.0 || !terrain.in_play_area(at.x, at.z) {
            return;
        }
        // Closer is better; don't run towards the threat to get there.
        spots.push((run.length() + (pos.distance(threat) - to_threat).max(0.0) * 2.0, at, peek, top));
    };
    for c in colliders.near(pos.xz(), reach) {
        if !c.solid || c.kind == ColKind::Ore || c.top() - pos.y < 0.8 {
            continue;
        }
        let from = (c.pos - threat).with_y(0.0);
        match c.shape {
            crate::physics::Shape::Box { half, yaw } if half.x.max(half.z) > 0.9 => {
                // A wall or a car: behind it, near one end or the other.
                let turn = Quat::from_rotation_y(yaw);
                let (long, thin, l, w) = if half.x > half.z { (turn * Vec3::X, turn * Vec3::Z, half.x, half.z) } else { (turn * Vec3::Z, turn * Vec3::X, half.z, half.x) };
                let back = thin * from.dot(thin).signum() * (w + 0.5);
                if half.y * 2.0 < 0.5 || from.dot(thin).abs() < w {
                    continue;
                }
                for end in [-1.0, 1.0] {
                    offer(c.pos + back + long * end * (l - 0.6), c.pos + back + long * end * (l + 0.55), c.top());
                }
            }
            shape => {
                let r = match shape {
                    crate::physics::Shape::Cyl { r, .. } => r,
                    crate::physics::Shape::Box { half, .. } => half.x.max(half.z),
                };
                if r < 0.2 {
                    continue;
                }
                let away = from.normalize_or_zero();
                let side = Vec3::new(-away.z, 0.0, away.x);
                for end in [-1.0, 1.0] {
                    offer(c.pos + away * (r + 0.55), c.pos + away * (r + 0.45) + side * end * (r + 0.6), c.top());
                }
            }
        }
    }
    spots.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Then look at them properly, the likeliest first. (A furnished street has hundreds.)
    let clear = |c: &Cover| {
        let way = (c.at - pos).with_y(0.0);
        // They go straight there, so not with a wall or a car in the way.
        way.length() < 0.8 || ![0.5, 1.1].into_iter().any(|y| colliders.raycast(pos + Vec3::Y * y, way.normalize_or(Vec3::X), way.length()).is_some_and(|h| !matches!(h.kind, None | Some(ColKind::Tree | ColKind::Rock | ColKind::Ore))))
    };
    let feet = |p: Vec3| p.with_y(terrain.height(p.x, p.z).max(colliders.floor_under(p, 0.3, 0.5).unwrap_or(f32::MIN)));
    let sees = |p: Vec3, up: f32| line_of_sight(p + Vec3::Y * up, threat, colliders, terrain);
    spots.into_iter().take(90).find_map(|(_, at, peek, top)| {
        let at = feet(at);
        let low = top - at.y < 1.5;
        let peek = if low { at } else { feet(peek) };
        // (Both shoulders hidden, not only the nose.)
        let side = Vec3::new(-(threat - at).z, 0.0, (threat - at).x).normalize_or_zero() * 0.28;
        let c = Cover { at, peek, low };
        (!sees(at + side, EYES.1) && !sees(at - side, EYES.1) && sees(peek, EYES.0) && !taken(at) && colliders.room_at(at, 0.3, 1.0) && colliders.room_at(peek, 0.3, 1.7) && clear(&c)).then_some(c)
    })
}

fn die(commands: &mut Commands, e: Entity, s: &mut Scav, pos: Vec3, rng: &mut StdRng) {
    s.dead = true;
    s.death_t = 0.0;
    // Over the way they were hit: back from a shot in front, on their face from one behind.
    let d = Quat::from_rotation_y(-s.yaw) * (pos - s.knock.0).with_y(0.0).normalize_or_zero();
    s.fall = if rng.random::<f32>() < 0.15 { rng.random_range(0..3) } else if d.z > 0.6 { 0 } else if d.z < -0.6 { 1 } else { 2 };
    let mut items = roll_loot(LootTable::Scav, rng);
    let (cap, ammo) = s.weapon.magazine().unwrap();
    let rounds = rng.random_range(0..cap);
    let mut gun = Item::found(s.weapon, rounds, rng);
    gun.mods = s.mods.clone();
    items.push(gun);
    for (id, c) in [s.vest, s.helmet].into_iter().flatten() {
        let mut v = Item::new(id, 1);
        v.condition = c;
        items.push(v);
    }
    for id in &s.also {
        let mut v = Item::new(*id, 1);
        if v.id.is_armour() {
            v.condition = rng.random_range(0.4..0.9);
        }
        items.push(v);
    }
    if let Some(id) = s.pack {
        items.push(Item::new(id, 1));
        items.extend(roll_loot(LootTable::Civilian, rng).into_iter().take(4));
    }
    items.push(Item::new(ammo, rng.random_range(8..30)));
    // And, more often than not, the spare magazine they never got to.
    if let Some(m) = crate::mags::factory(s.weapon).filter(|_| rng.random::<f32>() < 0.6) {
        let holds = crate::mags::holds(m).unwrap_or(1);
        items.push(Item::loaded(m, rng.random_range(holds / 3..=holds)));
    }
    let boss = s.role == Role::Sexton;
    if boss {
        items.push(Item::new(ItemId::Cash, rng.random_range(380..720)));
        items.push(Item::new(ItemId::Ammo545Ap, rng.random_range(20..45)));
        items.extend([ItemId::SafeKey, ItemId::IntelFolder, ItemId::GoldChain, ItemId::Medkit, ItemId::Adrenaline].map(|id| Item::new(id, 1)));
    }
    if let Some(c) = s.chief {
        items.extend(crate::chiefs::leaves(c));
    }
    if s.side == Side::Garrison {
        items.push(Item::new(ItemId::DogTag, 1));
    }
    for _ in 0..s.frags {
        items.push(Item::new(ItemId::FragGrenade, 1));
    }
    let big = boss || s.chief.is_some();
    lie(commands, e, big.then_some(s.chief.map_or("the Sexton", |c| crate::chiefs::CHIEFS[c as usize].name)), LootBox::filled(if boss { "The Sexton" } else { s.chief.map_or("Scav body", |c| crate::chiefs::CHIEFS[c as usize].name) }, 8, if big { 11 } else if s.pack.is_some() { 9 } else { 7 }, items));
}

/// A body to search.
pub fn lie(commands: &mut Commands, e: Entity, boss: Option<&str>, left: LootBox) {
    commands.entity(e).insert((left, Interactable { kind: Interact::Loot, label: boss.map_or("Search body".into(), |b| format!("Search {}", b.replacen("The ", "the ", 1))), radius: 0.9 }));
}

/// No clip at all.
const LIMP: usize = usize::MAX;

fn animate(
    time: Res<Time>,
    (terrain, colliders): (Res<Terrain>, Res<Colliders>),
    (a, all): (Res<ScavAssets>, Res<Assets<AnimationClip>>),
    mut scavs: Query<(Entity, &mut Scav, &mut Transform, &mut Visibility, Option<&mut ScavRig>, Option<&Limbs>)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let long = |clip: usize| a.moves.get(clip).and_then(|h| all.get(h)).map_or(1.0, |c| c.duration().max(0.05));
    for (e, mut s, mut tr, mut vis, rig, limbs) in &mut scavs {
        if s.dead && limbs.is_some_and(Limbs::falls) {
            // (limbs.rs lets them fall. Nothing's to move their bones but that.)
            s.death_t = (s.death_t + time.delta_secs() / 0.9).min(1.0);
            if let Some(mut rig) = rig.filter(|r| r.clip != LIMP) {
                if let Ok((mut p, _)) = players.get_mut(rig.player) {
                    p.stop_all();
                    rig.clip = LIMP;
                }
            }
            continue;
        }
        if s.dead {
            // Go down, then stay down, lying with the slope.
            if s.death_t < 1.0 {
                s.death_t = (s.death_t + time.delta_secs() / 0.9).min(1.0);
                // Shot on the run, they go down over the next couple of steps, not on the spot.
                if s.going != Vec3::ZERO && s.afar.is_none() {
                    let was = tr.translation;
                    s.going *= (-time.delta_secs() * 5.5).exp();
                    let mut next = was + s.going * time.delta_secs();
                    colliders.resolve(&mut next, 0.32, 1.8);
                    next.y = terrain.height(next.x, next.z).max(colliders.floor_under(next, 0.3, 0.5).unwrap_or(f32::MIN));
                    if (next.y - was.y).abs() < 0.3 {
                        tr.translation = next;
                    } else {
                        s.going = Vec3::ZERO;
                    }
                }
                let lie = Quat::from_rotation_arc(Vec3::Y, terrain.normal(tr.translation.x, tr.translation.z));
                let level = (terrain.height(tr.translation.x, tr.translation.z) - tr.translation.y).abs() > 0.12;
                let k = if level { 0.0 } else { s.death_t * s.death_t };
                tr.rotation = Quat::IDENTITY.slerp(lie, k) * Quat::from_rotation_y(s.yaw);
            }
            if let Some(mut rig) = rig {
                let clip = [CLIP_DIE_BACK, CLIP_DIE_FRONT, CLIP_DIE_SIDE][s.fall as usize % 3];
                if rig.clip != clip {
                    if let Ok((mut p, mut transitions)) = players.get_mut(rig.player) {
                        // (From a crouch they're some of the way down already.)
                        let low = ((1.60 - s.skull.y) / 0.42).clamp(0.0, 1.0);
                        transitions.play(&mut p, a.clips[clip], std::time::Duration::from_millis(140)).seek_to(low * 0.36);
                        rig.clip = clip;
                    }
                }
            }
            continue;
        }
        let Some(mut rig) = rig else { continue };
        let Ok((mut player, mut transitions)) = players.get_mut(rig.player) else { continue };
        // Walk clip covers about 1.4 m/s, the run about 4.5 m/s.
        let (clip, rate) = if s.aiming {
            // (limbs.rs does the rest: stepping, kneeling, all of it.)
            (CLIP_AIM, 1.0)
        } else if s.speed > 2.6 {
            (CLIP_RUN, s.speed / 4.5)
        } else if s.speed > 0.25 {
            (CLIP_WALK, s.speed / 1.4)
        } else {
            (CLIP_IDLE, 1.0)
        };
        // With a rifle, the same moves with both hands on it.
        let clip = match clip {
            CLIP_RUN if s.weapon.is_long_gun() => CLIP_CARRY_RUN,
            CLIP_WALK if s.weapon.is_long_gun() => CLIP_CARRY_WALK,
            CLIP_IDLE if s.weapon.is_long_gun() => CLIP_CARRY_IDLE,
            c => c,
        };
        let node = a.clips[clip];
        if rig.clip != clip {
            // From a walk into a run and back it's the same foot that comes down next. And people
            // standing about don't all breathe together.
            let from = if [CLIP_RUN, CLIP_WALK, CLIP_CARRY_RUN, CLIP_CARRY_WALK].contains(&clip) {
                let was = rig.clip;
                let gait = [CLIP_RUN, CLIP_WALK, CLIP_CARRY_RUN, CLIP_CARRY_WALK].contains(&was);
                player.animation(a.clips[was.min(a.clips.len() - 1)]).filter(|_| gait).map_or(0.0, |p| (p.seek_time() / long(was)).fract())
            } else if [CLIP_IDLE, CLIP_CARRY_IDLE].contains(&clip) {
                (e.index_u32() as f32 * 0.381).fract()
            } else {
                0.0
            };
            transitions.play(&mut player, node, std::time::Duration::from_secs_f32(BLEND_SECS)).repeat().seek_to(from * long(clip));
            rig.clip = clip;
        } else {
            // Not seen until they're moving: the model stands with its arms out before that.
            vis.set_if_neq(if s.sat { Visibility::Hidden } else { Visibility::Inherited });
        }
        if let Some(active) = player.animation_mut(node) {
            active.set_speed(rate.clamp(0.5, 1.6));
        }
    }
}

/// Bodies kept on the map before the furthest are cleared away.
const MAX_BODIES: usize = 6;

/// Once you've had everything off somebody they're gone: down into the ground, and away.
fn cleared(mut commands: Commands, time: Res<Time>, looting: Res<crate::Looting>, mut bodies: Query<(Entity, &Scav, Ref<LootBox>, &mut Transform)>, mut going: Local<Vec<(Entity, f32)>>) {
    for (e, s, b, _) in &bodies {
        // (Somebody who never had anything on them hasn't been looted.)
        let looted = s.dead && b.grid.items.is_empty() && b.last_changed() != b.added();
        if looted && looting.0 != Some(e) && going.iter().all(|g| g.0 != e) {
            going.push((e, 0.0));
            commands.entity(e).remove::<Interactable>();
        }
    }
    going.retain_mut(|(e, t)| {
        let Ok((_, _, _, mut tr)) = bodies.get_mut(*e) else { return false };
        *t += time.delta_secs();
        if *t > 1.0 {
            tr.translation.y -= time.delta_secs() * 0.45;
        }
        if *t > 2.2 {
            commands.entity(*e).despawn();
        }
        *t <= 2.2
    });
}

#[allow(clippy::too_many_arguments)]
fn director(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<DayClock>,
    base: Res<BaseInfo>,
    assets: Res<ScavAssets>,
    terrain: Res<Terrain>,
    mut dir: ResMut<Director>,
    scavs: Query<(Entity, &Scav, &Transform)>,
    players: Query<&Transform, With<Player>>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
    (power, friends): (Res<crate::power::Power>, Res<crate::coop::Friends>),
) {
    let ppos = players.single().map(|t| t.translation).unwrap_or_default();
    let rng = &mut rng.0;
    dir.respawn_t -= time.delta_secs();
    if dir.respawn_t <= 0.0 {
        dir.respawn_t = 40.0;
        // The dead lie where they fell while you're about. The furthest are cleared away once there
        // are more than a few, or a long day's fighting would slow the game down.
        let mut bodies: Vec<(f32, Entity)> = scavs.iter().filter(|(_, s, _)| s.dead).map(|(e, _, t)| (t.translation.distance(ppos), e)).collect();
        bodies.sort_by(|a, b| b.0.total_cmp(&a.0));
        let extra = bodies.len().saturating_sub(MAX_BODIES);
        for (n, (far, e)) in bodies.into_iter().enumerate() {
            if n < extra && far > 45.0 || far > 260.0 {
                commands.entity(e).despawn();
            }
        }
    }
    // The Sexton walks Market Row from the second day. Kill him and someone else takes the name
    // two days later. (`HOLDOUT_GANG` has them there from the start, to look at.)
    let gang = |s: &Scav| matches!(s.role, Role::Sexton | Role::Guard(_)) && !s.dead;
    let boss = scavs.iter().any(|(_, s, _)| s.role == Role::Sexton && !s.dead);
    // (They're put away while you're across the map, and there again when you're not.)
    let off = ppos.distance(ROW);
    if boss && off > 330.0 && scavs.iter().filter(|(_, s, _)| gang(s)).all(|(_, _, t)| t.translation.distance(ppos) > 230.0) {
        for (e, _, t) in scavs.iter().filter(|(_, s, _)| gang(s) && s.afar.is_none()) {
            friends.part(&mut commands, e, t.translation.xz(), None);
        }
        dir.gang = (false, clock.day);
        return;
    }
    let early = std::env::var("HOLDOUT_GANG").is_ok();
    // (A friend's game may have been the one to put him there.)
    if boss {
        dir.gang = (true, u32::MAX);
    }
    if dir.gang.0 && !boss {
        dir.gang = (false, clock.day + 2);
    } else if !boss && friends.falls_to_you(ROW, ppos) && (clock.day >= dir.gang.1 && (80.0..280.0).contains(&off) || early && dir.gang.1 == 1) {
        spawn_gang(&mut commands, &assets, &terrain, rng);
        dir.gang = (true, u32::MAX);
    }
    // A raid on your base once per night, from the second night on: never on the country round the
    // shelter, so it's only once you've settled somewhere else that there's anything to raid.
    if let Some((center, pieces)) = base.raid {
        let hour = clock.hhmm().0;
        let due = clock.day >= 1 && dir.raided_day != clock.day && pieces >= 4;
        // It's settled by the evening, and a radio with power hears them settle it. A generator
        // they can hear running brings one more.
        if due && hour >= 20 && dir.omen.is_none_or(|o| o.0 != clock.day) {
            let heard = power.live(center) as usize;
            dir.omen = Some((clock.day, rng.random_range(0.0..6.28f32), 3 + (clock.day as usize / 2).min(3) + heard, false));
        }
        if let (true, true, Some((_, a, n, told))) = (due, power.radio, dir.omen.as_mut().filter(|o| o.0 == clock.day)) {
            if !*told {
                *told = true;
                let many = ["Nobody", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"].get(*n).copied().unwrap_or("A dozen");
                notify.write(Notify(format!("The radio crackles. {many} of them, coming at eleven tonight, from the {}.", crate::power::bearing(Vec3::new(a.cos(), 0.0, a.sin())))));
            }
        }
        if due && hour == 23 {
            dir.raided_day = clock.day;
            notify.write(Notify("You hear voices in the treeline. Raiders are coming.".into()));
            let (_, a, n, _) = dir.omen.unwrap_or((0, 0.0, 3, false));
            // (One lot of them, however many of you live there.)
            for k in 0..if friends.falls_to_you(center, ppos) { n } else { 0 } {
                let p = center + Vec3::new((a + k as f32 * 0.15).cos(), 0.0, (a + k as f32 * 0.15).sin()) * 95.0;
                if terrain.in_play_area(p.x, p.z) {
                    let e = spawn_scav(&mut commands, &assets, &terrain, p, center, true, rng);
                    commands.entity(e).insert(Name::new("Raider"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything a scav can be dressed in has a model to show.
    #[test]
    fn worn_gear_has_models() {
        let d = std::fs::read(format!("assets/{}", WORN[0])).unwrap();
        let n = u32::from_le_bytes(d[12..16].try_into().unwrap()) as usize;
        let json = String::from_utf8_lossy(&d[20..20 + n]).into_owned();
        use ItemId::*;
        for id in [SteelHelmet, CompositeHelmet, AssaultHelmet, TacticalVest, PlateCarrier, ArmorCarrier, ChestRig, HikingPack, AssaultPack, RaidPack, FieldRucksack, DuffelBag] {
            let name = crate::icons::model(id).unwrap();
            assert!(json.contains(&format!("\"name\":\"{name}\"")), "{name} isn't in {}", WORN[0]);
        }
    }

    /// A field at noon with you in the middle of it, and nothing going on but raiders thinking
    /// (scavs leave you be for the first two minutes).
    fn field(scavs: Vec<(Vec3, f32)>) -> (App, Vec<Entity>) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)))
            .insert_resource(DayClock { t: 0.5, day: 3, day_length: 1920.0, speed: 0.0 })
            .insert_resource(Colliders::default())
            .insert_resource(Terrain::flat())
            .insert_resource(crate::UiMode::Play)
            .insert_resource(crate::player::SpawnPoint(Vec3::splat(900.0)))
            .insert_resource(crate::weapons::Hands::default())
            .insert_resource(crate::settings::Settings::default())
            .add_systems(Update, think);
        app.world_mut().spawn((Player::default(), Transform::default()));
        let all = scavs
            .into_iter()
            .map(|(at, yaw)| {
                let s = Scav { yaw, mode: Mode::Idle, last_seen: None, ..Scav::new(at, ItemId::Rifle, true) };
                app.world_mut().spawn((s, Transform::from_translation(at))).id()
            })
            .collect();
        (app, all)
    }

    fn run(app: &mut App, secs: f32) {
        for _ in 0..(secs / 0.05) as usize {
            app.update();
        }
    }

    /// A raid that's right on the edge of the country round the shelter, all of them told where you
    /// are: not one of them sets foot in it, or shoots, and by the end they're off home. Nor do the
    /// ones who were in it already stay.
    #[test]
    fn nobody_comes_for_you_at_the_start() {
        use crate::haven::{Haven, REACH};
        let you = Vec3::new(20.0, 0.0, 0.0);
        let at = |d: f32, a: f32| Vec3::new(a.cos() * d, 0.0, a.sin() * d);
        let (mut app, all) = field(vec![(at(REACH + 6.0, 0.0), 1.57), (at(REACH + 14.0, 0.2), 1.57), (at(REACH + 9.0, -0.2), 1.57), (at(30.0, 1.0), 1.57)]);
        app.insert_resource(Haven(Vec2::ZERO))
            .insert_resource(FxAssets::default())
            .insert_resource(ExposureState::default())
            .insert_resource(BaseInfo::default())
            .init_resource::<crate::nav::Nav>()
            .insert_resource(WorldRng(<StdRng as rand::SeedableRng>::seed_from_u64(9)))
            .add_message::<StructureDamage>()
            .add_message::<Gunshot>()
            .add_message::<crate::grenade::Throw>()
            .add_systems(Update, act.after(think));
        app.world_mut().query_filtered::<&mut Transform, With<Player>>().single_mut(app.world_mut()).unwrap().translation = you;
        app.world_mut().spawn((PlayerCamera, GlobalTransform::from_translation(you + Vec3::Y * 1.6)));
        for e in &all {
            let mut s = app.world_mut().get_mut::<Scav>(*e).unwrap();
            // (Sent for your base, as raiders are, and in the middle of a fight.)
            (s.mode, s.last_seen, s.home) = (Mode::Engage, Some(you), Vec3::ZERO);
        }
        let mut shots = 0;
        for _ in 0..(75.0 / 0.05) as usize {
            app.update();
            shots += app.world_mut().resource_mut::<Messages<Gunshot>>().drain().count();
            for e in &all[..3] {
                let p = app.world().get::<Transform>(*e).unwrap().translation;
                assert!(p.xz().length() >= REACH - 0.01, "one of them is in at {p}");
            }
        }
        assert_eq!(shots, 0);
        let p = app.world().get::<Transform>(all[3]).unwrap().translation;
        assert!(p.xz().length() > REACH, "still in there, at {p}");
        // Shoot one of them from in here, though, and he'll answer.
        let e = all[0];
        app.world_mut().get_mut::<Transform>(e).unwrap().translation = at(REACH + 3.0, 0.0);
        let mut s = app.world_mut().get_mut::<Scav>(e).unwrap();
        (s.struck.0, s.awareness, s.last_seen, s.mode) = (1, 1.0, Some(you), Mode::Engage);
        app.world_mut().query_filtered::<&mut Transform, With<Player>>().single_mut(app.world_mut()).unwrap().translation = at(REACH - 30.0, 0.0);
        run(&mut app, 6.0);
        assert!(app.world().get::<Scav>(e).unwrap().mode == Mode::Engage);
        assert!(app.world().get::<Transform>(e).unwrap().translation.xz().length() >= REACH - 0.01);
    }

    /// One of them sees you and shouts; another with his back to you comes to look.
    #[test]
    fn they_tell_each_other() {
        // (Yaw 0 looks toward -Z.)
        let (mut app, all) = field(vec![(Vec3::new(0.0, 0.0, 20.0), 0.0), (Vec3::new(6.0, 0.0, 40.0), std::f32::consts::PI), (Vec3::new(0.0, 0.0, 75.0), std::f32::consts::PI)]);
        run(&mut app, 3.0);
        let s = |i: usize| app.world().get::<Scav>(all[i]).unwrap();
        assert!(s(0).mode == Mode::Engage);
        assert!(s(1).mode == Mode::Search && s(1).last_seen.is_some(), "he heard the shout");
        assert!(!matches!(s(2).mode, Mode::Search | Mode::Engage), "too far off to hear");
    }

    /// People with no quarrel with you leave you be, until you give them one.
    #[test]
    fn they_mind_their_own_business() {
        let (mut app, all) = field(vec![(Vec3::new(0.0, 0.0, 20.0), 0.0), (Vec3::new(3.0, 0.0, 22.0), 0.0)]);
        app.init_resource::<Ties>();
        for (e, side) in all.iter().zip([Side::Union, Side::Yours]) {
            app.world_mut().get_mut::<Scav>(*e).unwrap().side = side;
        }
        run(&mut app, 4.0);
        assert!(all.iter().all(|e| app.world().get::<Scav>(*e).unwrap().mode != Mode::Engage));
        app.world_mut().get_mut::<Scav>(all[0]).unwrap().riled = 60.0;
        run(&mut app, 3.0);
        assert!(app.world().get::<Scav>(all[0]).unwrap().mode == Mode::Engage, "you shot at him");
        // And then whoever's with you takes your part.
        assert!(app.world().get::<Scav>(all[1]).unwrap().foe.is_none(), "it's only between him and you");
    }

    /// Two sides who can't stand each other fight it out, whether you're there or not.
    #[test]
    fn old_enemies_find_each_other() {
        let far = Vec3::new(300.0, 0.0, 300.0);
        let (mut app, all) = field(vec![(far, 0.0), (far - Vec3::Z * 40.0, std::f32::consts::PI), (far + Vec3::X * 8.0, 0.0)]);
        app.init_resource::<Ties>();
        for (e, side) in all.iter().zip([Side::Garrison, Side::Tide, Side::Union]) {
            app.world_mut().get_mut::<Scav>(*e).unwrap().side = side;
        }
        run(&mut app, 5.0);
        let foe = |app: &App, i: usize| app.world().get::<Scav>(all[i]).unwrap().foe;
        assert_eq!((foe(&app, 0), foe(&app, 1), foe(&app, 2)), (Some(all[1]), Some(all[0]), Some(all[1])));
        // One of them goes down, and that's the end of it.
        app.world_mut().get_mut::<Scav>(all[1]).unwrap().dead = true;
        run(&mut app, 2.0);
        assert!(foe(&app, 0).is_none() && app.world().get::<Scav>(all[0]).unwrap().mode != Mode::Engage);
    }

    /// Those who live by the shelter and the camp across the way leave each other alone, though
    /// they'd go for each other anywhere else.
    #[test]
    fn no_fights_on_the_doorstep() {
        use crate::haven::{Haven, REACH};
        for (home, fights) in [(Vec2::new(4000.0, 4000.0), true), (Vec2::ZERO, false)] {
            let edge = Vec3::new(REACH, 0.0, 0.0);
            let (mut app, all) = field(vec![(edge - Vec3::X * 20.0, -std::f32::consts::FRAC_PI_2), (edge + Vec3::X * 20.0, std::f32::consts::FRAC_PI_2)]);
            app.init_resource::<Ties>().insert_resource(Haven(home));
            app.world_mut().get_mut::<Scav>(all[0]).unwrap().side = Side::Yours;
            app.world_mut().get_mut::<Scav>(all[1]).unwrap().side = Side::Loose;
            run(&mut app, 6.0);
            for e in &all {
                assert_eq!(app.world().get::<Scav>(*e).unwrap().foe.is_some(), fights, "round {home}");
            }
        }
    }

    /// Whoever lives at your base fights for it, and otherwise gets on with what they were doing.
    #[test]
    fn settlers_stay_and_mind_the_base() {
        for (off, fights) in [(60.0, false), (30.0, true)] {
            let far = Vec3::new(300.0, 0.0, 300.0);
            let (mut app, all) = field(vec![(far, 0.0), (far - Vec3::Z * off, 0.0)]);
            app.init_resource::<Ties>();
            app.world_mut().get_mut::<Scav>(all[0]).unwrap().side = Side::Yours;
            app.world_mut().get_mut::<Scav>(all[0]).unwrap().keeps = Some(far);
            run(&mut app, 5.0);
            assert_eq!(app.world().get::<Scav>(all[0]).unwrap().foe.is_some(), fights, "somebody {off} m off");
        }
    }

    /// What came of a fight.
    #[derive(Debug, Default)]
    struct Fight {
        frames: u32,
        hidden: u32,
        peeks: u32,
        /// Times one of them put his gun over the top without looking.
        blind: u32,
        shots: usize,
        /// Damage that would have found you, a minute.
        harm: f32,
        /// Frames stood still in plain sight of you.
        idle: u32,
        close: u32,
        /// Times any of them went to ground, and frames they were moving faster than anybody crawls.
        flat: u32,
        slid: u32,
        /// Times any of them went over a wall.
        climbs: u32,
        /// How near any of them came to you.
        nearest: f32,
        /// The longest any of them went getting nowhere, seconds.
        stuck: f32,
        /// The longest frame, milliseconds: nobody should notice them thinking.
        slowest: f32,
    }

    /// `secs` of scavs, each starting `at` a place, against someone standing at `you`.
    /// `HOLDOUT_FIGHT=<file>` writes down who was where.
    fn fight(c: Colliders, t: Terrain, you: Vec3, at: &[Vec3], secs: f32, seed: u64, told: bool) -> Fight {
        fight_under(c, t, you, at, secs, seed, told, 0.0, |_| {})
    }

    /// The same, with rounds passing so close that they never feel less than `fire` of it.
    #[allow(clippy::too_many_arguments)]
    fn fight_under(c: Colliders, t: Terrain, you: Vec3, at: &[Vec3], secs: f32, seed: u64, told: bool, fire: f32, how: fn(&mut Scav)) -> Fight {
        let ground = |p: Vec3| p.with_y(t.height(p.x, p.z));
        let you = ground(you);
        let yaw = |p: Vec3| (p - you).x.atan2((p - you).z);
        let (mut app, all) = field(at.iter().map(|p| (ground(*p), yaw(*p))).collect());
        let walls = std::env::var("HOLDOUT_FIGHT").is_ok().then(|| c.write_down(you.xz(), 70.0));
        app.insert_resource(c)
            .insert_resource(t)
            .insert_resource(FxAssets::default())
            .insert_resource(ExposureState::default())
            .insert_resource(BaseInfo::default())
            .init_resource::<crate::nav::Nav>()
            .insert_resource(WorldRng(<rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(seed)))
            .add_message::<StructureDamage>()
            .add_message::<Gunshot>()
            .add_message::<crate::grenade::Throw>()
            .add_systems(Update, act.after(think));
        app.world_mut().query_filtered::<&mut Transform, With<Player>>().single_mut(app.world_mut()).unwrap().translation = you;
        app.world_mut().spawn((PlayerCamera, GlobalTransform::from_translation(you + Vec3::Y * 1.6)));
        if told {
            for e in &all {
                let mut s = app.world_mut().get_mut::<Scav>(*e).unwrap();
                (s.mode, s.last_seen) = (Mode::Search, Some(you));
            }
        }
        for e in &all {
            how(&mut app.world_mut().get_mut::<Scav>(*e).unwrap());
        }
        let mut log = String::new();
        let mut end = Fight { nearest: f32::MAX, ..default() };
        let mut out = vec![false; all.len()];
        let mut blind = vec![false; all.len()];
        let mut flat = vec![false; all.len()];
        let mut over = vec![false; all.len()];
        let mut going = vec![(Vec3::ZERO, 0.0f32); all.len()];
        for f in 0..(secs / 0.05) as u32 {
            for e in &all {
                let mut s = app.world_mut().get_mut::<Scav>(*e).unwrap();
                s.suppress = s.suppress.max(fire);
            }
            let t0 = std::time::Instant::now();
            app.update();
            end.slowest = end.slowest.max(t0.elapsed().as_secs_f32() * 1000.0);
            end.shots += app.world_mut().resource_mut::<Messages<Gunshot>>().drain().count();
            let flying: Vec<(Entity, Vec3, Vec3, f32)> = app.world_mut().query::<(Entity, &Bullet)>().iter(app.world()).map(|(e, b)| (e, b.pos, b.vel, b.round.damage)).collect();
            for (e, at, way, hurt) in flying {
                let t = (you - at).with_y(0.0).dot(way) / way.with_y(0.0).length_squared().max(1e-3);
                let by = at + way * t - Vec3::Y * 4.9 * t * t - you;
                if t > 0.0 && by.xz().length() < 0.24 && (0.0..1.75).contains(&by.y) {
                    end.harm += hurt * 60.0 / secs;
                }
                app.world_mut().despawn(e);
            }
            let now: Vec<(Vec3, &Scav)> = all.iter().map(|e| (app.world().get::<Transform>(*e).unwrap().translation, app.world().get::<Scav>(*e).unwrap())).collect();
            for (i, (p, s)) in now.iter().enumerate() {
                end.frames += 1;
                end.nearest = end.nearest.min(p.distance(you));
                end.hidden += (s.cover.is_some() && !s.sees) as u32;
                end.peeks += (s.out && !out[i]) as u32;
                end.idle += (s.sees && s.speed < 0.3 && s.cover.is_none_or(|c| p.distance(c.at) > 2.5)) as u32;
                out[i] = s.out;
                end.blind += (s.blind > 0.0 && !blind[i]) as u32;
                blind[i] = s.blind > 0.0;
                end.flat += (s.prone && !flat[i]) as u32;
                end.slid += (s.down >= 1.0 && s.prone && s.speed > 1.0) as u32;
                flat[i] = s.prone;
                end.climbs += (s.vault.is_some() && !over[i]) as u32;
                over[i] = s.vault.is_some();
                assert!(s.blind <= 0.0 || s.cover.is_some_and(|c| c.low) && !s.out, "firing blind from nowhere");
                end.close += now.iter().enumerate().any(|(j, q)| j != i && q.0.distance(*p) < 0.7) as u32;
                // Meaning to be somewhere else, and not getting any nearer to it.
                let to = s.cover.filter(|c| p.distance(c.at) > 2.0);
                going[i] = if to.is_none() || p.distance(going[i].0) > 1.0 { (*p, 0.0) } else { (going[i].0, going[i].1 + 0.05) };
                end.stuck = end.stuck.max(going[i].1);
                if f % 5 == 0 {
                    log += &format!("{f},{i},{:.2},{:.2},{},{},{},{}\n", p.x, p.z, s.sees as u8, s.out as u8, s.crouch as u8, s.cover.is_some() as u8);
                }
            }
        }
        if let (Ok(file), Some(walls)) = (std::env::var("HOLDOUT_FIGHT"), walls) {
            std::fs::write(format!("{file}{seed}"), format!("you {} {}\n{walls}{log}", you.x, you.z)).unwrap();
        }
        println!("{end:?}");
        end
    }

    /// A street to fight in.
    fn street() -> Colliders {
        let mut c = Colliders::default();
        let mut n = 0;
        let mut put = |at: Vec3, half: Vec3, kind| {
            n += 1;
            c.add(crate::physics::Collider { entity: Entity::from_raw_u32(5000 + n).unwrap(), pos: at, shape: crate::physics::Shape::Box { half, yaw: 0.0 }, kind, solid: true });
        };
        // Shops down both sides with alleys between them, two cars and a barrel in the road.
        for z in [0.0, 14.0, 28.0, 42.0] {
            for side in [-1.0, 1.0] {
                put(Vec3::new(side * 9.0, 1.6, z), Vec3::new(0.15, 1.6, 5.0), ColKind::Masonry);
                put(Vec3::new(side * 13.0, 1.6, z - 5.0), Vec3::new(4.0, 1.6, 0.15), ColKind::Masonry);
                put(Vec3::new(side * 13.0, 1.6, z + 5.0), Vec3::new(4.0, 1.6, 0.15), ColKind::Masonry);
            }
        }
        put(Vec3::new(-4.0, 0.7, 24.0), Vec3::new(0.95, 0.7, 2.2), ColKind::Prop);
        put(Vec3::new(4.5, 0.7, 19.0), Vec3::new(2.2, 0.7, 0.95), ColKind::Prop);
        put(Vec3::new(0.5, 0.45, 27.0), Vec3::new(0.35, 0.45, 0.35), ColKind::Prop);
        c
    }

    /// Four of them against someone standing in a street, for a minute: they get behind things, lean
    /// out, shoot, and keep clear of each other.
    #[test]
    fn a_fight() {
        let four = [Vec3::new(-6.0, 0.0, 30.0), Vec3::new(-2.0, 0.0, 33.0), Vec3::new(3.0, 0.0, 31.0), Vec3::new(7.0, 0.0, 34.0)];
        // Four fights: how one of them goes has a lot of luck in it, and whether anybody charges.
        let ends: Vec<_> = (4..8).map(|seed| fight(street(), Terrain::flat(), Vec3::ZERO, &four, 60.0, seed, false)).collect();
        for end in &ends {
            assert!(end.peeks > 12 && end.shots > 30, "{end:?}");
            assert!(end.close * 20 < end.frames, "on top of each other: {end:?}");
        }
        let (hidden, frames) = ends.iter().fold((0, 0), |n, e| (n.0 + e.hidden, n.1 + e.frames));
        assert!(hidden * 4 > frames, "out in the open: {ends:?}");
    }

    /// Kept down behind a car, they put their guns over the top of it instead of their heads.
    #[test]
    fn pinned_down_they_fire_blind() {
        let two = [Vec3::new(-4.0, 0.0, 30.0), Vec3::new(4.0, 0.0, 26.0), Vec3::new(0.5, 0.0, 31.0)];
        let ends: Vec<_> = (40..43).map(|seed| fight_under(street(), Terrain::flat(), Vec3::ZERO, &two, 60.0, seed, false, 1.1, |_| {})).collect();
        assert!(ends.iter().map(|e| e.blind).sum::<u32>() > 2 && ends.iter().map(|e| e.shots).sum::<usize>() > 6, "{ends:?}");
    }

    /// In a field with nothing to get behind, soldiers go down on their fronts, shoot from there, and
    /// get up again to move.
    #[test]
    fn soldiers_go_to_ground_in_the_open() {
        let three = [Vec3::new(-7.0, 0.0, 34.0), Vec3::new(0.0, 0.0, 38.0), Vec3::new(8.0, 0.0, 33.0)];
        let ends: Vec<_> = (60..63).map(|seed| fight_under(Colliders::default(), Terrain::flat(), Vec3::ZERO, &three, 40.0, seed, false, 0.0, |s| (s.side, s.weapon) = (Side::Garrison, ItemId::Rifle))).collect();
        assert!(ends.iter().all(|e| e.shots > 20 && e.slid < 40), "{ends:?}");
        assert!(ends.iter().map(|e| e.flat).sum::<u32>() > 4, "{ends:?}");
    }

    /// The same on Market Row as it really is, from a few places.
    #[test]
    fn a_fight_on_market_row() {
        let walls = include_str!("../tests/market_row.txt");
        for (n, (you, four)) in [
            (Vec3::new(-44.0, 0.0, 97.0), [Vec3::new(-14.0, 0.0, 95.0), Vec3::new(-10.0, 0.0, 98.0), Vec3::new(-18.0, 0.0, 99.0), Vec3::new(-6.0, 0.0, 96.0)]),
            (Vec3::new(20.0, 0.0, 95.0), [Vec3::new(-14.0, 0.0, 95.0), Vec3::new(-10.0, 0.0, 98.0), Vec3::new(-18.0, 0.0, 99.0), Vec3::new(-6.0, 0.0, 96.0)]),
            (Vec3::new(-10.0, 0.0, 86.0), [Vec3::new(-20.0, 0.0, 97.0), Vec3::new(-2.0, 0.0, 98.0), Vec3::new(-10.0, 0.0, 99.0), Vec3::new(6.0, 0.0, 96.0)]),
        ]
        .into_iter()
        .enumerate()
        {
            let end = fight(Colliders::read_back(walls), Terrain::generate(crate::terrain::SEED), you, &four, 60.0, 20 + n as u64, false);
            assert!(end.stuck < 9.0, "{n}: {end:?}");
        }
    }

    /// Told you're in the shop, one behind it comes round to the door and in.
    #[test]
    fn they_come_in_after_you() {
        let walls = include_str!("../tests/market_row.txt");
        for (n, from) in [Vec3::new(-10.0, 0.0, 70.0), Vec3::new(-30.0, 0.0, 72.0)].into_iter().enumerate() {
            let you = Vec3::new(-10.0, 0.0, 85.0);
            let end = fight(Colliders::read_back(walls), Terrain::generate(crate::terrain::SEED), you, &[from], 40.0, 30 + n as u64, true);
            assert!(end.nearest < 8.0 && end.shots > 0, "{n}: {end:?}");
        }
    }

    /// A long garden wall between them and where they think you are, and a fence in front of you: over
    /// the one and round the other.
    #[test]
    fn they_come_over_walls() {
        let mut c = Colliders::default();
        c.add(block(Vec3::new(0.0, 0.45, 14.0), Vec3::new(45.0, 0.45, 0.15), ColKind::Masonry));
        c.add(block(Vec3::new(1.0, 1.2, 6.0), Vec3::new(9.0, 1.2, 0.1), ColKind::Masonry));
        let three = [Vec3::new(-4.0, 0.0, 27.0), Vec3::new(1.0, 0.0, 25.0), Vec3::new(5.0, 0.0, 28.0)];
        // (Not raiders: those come through things. And it's too early in the game for them to shoot.)
        let end = fight_under(c, Terrain::flat(), Vec3::ZERO, &three, 40.0, 60, true, 0.0, |s| s.raid = false);
        assert!(end.climbs > 1 && end.nearest < 4.0, "{end:?}");
    }

    /// They come for you while your gun's in pieces, unless they're hurt, or told to go easy.
    #[test]
    fn they_rush_a_reload() {
        for (level, rushes) in [(1, true), (0, false)] {
            let (mut app, all) = field(vec![(Vec3::new(0.0, 0.0, 9.0), 0.0), (Vec3::new(3.0, 0.0, 9.0), 0.0)]);
            app.world_mut().resource_mut::<crate::settings::Settings>().scavs = level;
            run(&mut app, 3.0);
            app.world_mut().get_mut::<Scav>(all[1]).unwrap().hp = 20.0;
            app.world_mut().resource_mut::<crate::weapons::Hands>().reload = Some(2.0);
            run(&mut app, 0.2);
            let s = |i: usize| app.world().get::<Scav>(all[i]).unwrap();
            assert_eq!(s(0).rush > 0.0, rushes);
            assert!(s(1).rush <= 0.0, "he's in no state to");
            // The one shout for the one reload, not one every frame.
            app.world_mut().get_mut::<Scav>(all[0]).unwrap().shout = None;
            run(&mut app, 1.0);
            assert!(app.world().get::<Scav>(all[0]).unwrap().shout.is_none());
        }
    }

    fn block(at: Vec3, half: Vec3, kind: ColKind) -> crate::physics::Collider {
        crate::physics::Collider { entity: Entity::from_raw_u32((at.x * 10.0 + 500.0) as u32).unwrap(), pos: at, shape: crate::physics::Shape::Box { half, yaw: 0.0 }, kind, solid: true }
    }

    /// Behind a wall, by its end, and never two in one place.
    #[test]
    fn cover_with_a_way_to_shoot() {
        let (t, mut c) = (Terrain::flat(), Colliders::default());
        c.add(block(Vec3::new(0.0, 1.5, 0.0), Vec3::new(4.0, 1.5, 0.15), ColKind::Masonry));
        let threat = Vec3::new(0.0, 1.6, -25.0);
        let me = Vec3::new(-1.0, 0.0, 5.0);
        let first = find_cover(me, 14.0, threat, &c, &t, |_| false).expect("somewhere to hide");
        assert!(first.at.z > 0.15 && first.at.x < -3.0 && !first.low, "{first:?}");
        assert!(first.peek.x < -4.0, "past the end of the wall: {first:?}");
        let second = find_cover(me, 14.0, threat, &c, &t, |s| s.distance(first.at) < 1.6).expect("the other end");
        assert!(second.at.x > 3.0, "{second:?}");
        // From the front there's no walking through it to get behind.
        assert!(find_cover(Vec3::new(-1.0, 0.0, -9.0), 14.0, Vec3::new(0.0, 1.6, -40.0), &c, &t, |_| false).is_none());
    }

    /// Something low hides them on one knee, and they stand up to shoot over it.
    #[test]
    fn low_cover_is_shot_over() {
        let (t, mut c) = (Terrain::flat(), Colliders::default());
        c.add(block(Vec3::new(0.0, 0.6, 0.0), Vec3::new(2.0, 0.6, 0.8), ColKind::Prop));
        let got = find_cover(Vec3::new(0.0, 0.0, 5.0), 14.0, Vec3::new(0.0, 1.6, -25.0), &c, &t, |_| false).expect("behind the car");
        assert!(got.low && got.peek == got.at);
    }

    /// Out, back, out again; and not at all while the shots are landing.
    #[test]
    fn they_peek() {
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(3);
        let c = Cover { at: Vec3::ZERO, peek: Vec3::X, low: false };
        let mut s = Scav::new(Vec3::ZERO, ItemId::Rifle, false);
        let (mut turns, mut was) = (0, false);
        for _ in 0..400 {
            s.peek(&c, 0.05, Vec3::ZERO, &mut rng);
            turns += (s.out != was) as u32;
            was = s.out;
        }
        assert!((6..30).contains(&turns), "{turns}");
        s.suppress = 1.5;
        for _ in 0..200 {
            s.peek(&c, 0.05, Vec3::ZERO, &mut rng);
            assert!(!s.out);
        }
    }
}
