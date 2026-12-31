//! Modular guns. Every gun has slots (`slots`) that take parts found or made in the game: an
//! `Item` keeps a list of the parts on it (`mods`), and an empty slot holds the factory part.
//! `fit` adds up what the parts do.
//!
//! What's drawn: the AKM is a kit of real-scale, PBR-textured parts (assets/guns/ak_kit.glb,
//! built by tools/build_ak_kit.py from suspensy's AKMN and AKMN ZENITCO, CC-BY-4.0), every glTF
//! node being one part named "<slot>/<option>". Everything else that can be fitted comes from
//! assets/guns/attachments.glb (tools/build_attachments.py) and goes where `place` says. A
//! `GunKit` on a gun model's root says what's on it, and `dress_guns` makes the model match.
//!
//! First-person arms are scanned gloves and sleeves (bobeer, CC-BY-4.0), fitted to each weapon by
//! tools/pose_hands.py so nothing passes through anything, in that weapon's view-model space.

use crate::{armoury::{self, Action, Family, Rail}, items::{Item, ItemId}, mods::{self, Is, any_like, like}, weapons::{Hands, ViewRoot}};
use bevy::{gltf::{Gltf, GltfMesh, GltfNode}, light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use rand::Rng;
use std::sync::LazyLock;

pub const AK_KIT: &str = "guns/ak_kit.glb";
const ATTACHMENTS: &str = "guns/attachments.glb";
/// Pieces of the guns in armoury.rs that go on other guns too (tools/found_guns.py).
const PIECES: &str = "guns/parts.glb";
/// And what's in mods.rs (tools/build_mods.py).
const MODS: &str = "guns/mods.glb";
/// The kit's origin is the rear sight notch; the rifle view model puts it this far in front
/// of its own origin, so the eye sits at a natural cheek weld when aiming.
pub const AK_NOTCH_Z: f32 = 0.07;
/// Muzzle, in kit space.
pub const AK_MUZZLE: Vec3 = Vec3::new(0.0, -0.052, -0.493);
/// Kit space to the scavs' "grip space" (hand at the origin, barrel along -Z).
pub const AK_GRIP_OFFSET: Vec3 = Vec3::new(0.0, 0.117, -0.128);

/// The first-person arms: gloved hands closed round each weapon by `tools/pose_hands.py`, which
/// stops every finger at the surface it meets. One mesh per weapon, all sharing one material.
pub const ARMS: &str = "characters/arms";

// ---- What fits what ------------------------------------------------------------------------

/// One place on a gun that takes a part.
pub struct PartSlot {
    pub label: &'static str,
    /// What's there from the factory.
    pub factory: &'static str,
    pub takes: &'static [ItemId],
    /// Nothing goes here until this part is on the gun.
    pub needs: Option<ItemId>,
}

const fn slot(label: &'static str, factory: &'static str, takes: &'static [ItemId]) -> PartSlot {
    PartSlot { label, factory, takes, needs: None }
}

const fn slot_on(label: &'static str, factory: &'static str, takes: &'static [ItemId], needs: ItemId) -> PartSlot {
    PartSlot { label, factory, takes, needs: Some(needs) }
}

use ItemId::*;

const TACTICAL: &[ItemId] = &[WeaponLight, LaserSight];
const SIGHTS: &[ItemId] = &[RedDot, HoloSight, MicroDot, PrismSight, CompactScope, LongScope, HuntingScope];
/// Where there's an iron sight in the way of a long one's eyepiece.
const SHORT_SIGHTS: &[ItemId] = &[RedDot, HoloSight, MicroDot, PrismSight];
/// What hangs under a handguard.
const UNDER: &[ItemId] = &[HandStop, StubbyGrip, TallGrip, FoldingGrip, Bipod];
const FOR_545: &[ItemId] = &[Suppressor545, TankBrake, VentedBrake];
const AK_GRIPS: &[ItemId] = &[ErgoGrip, ScaledGrip];
const AK_STOCKS: &[ItemId] = &[CollapsingStock, RailStock];
/// Round the barrel of the late Russian guns, where the plastic one was.
pub const AK_GUARDS: &[ItemId] = &[AkRailGuard, AkSlotGuard, AkWoodGuard];

/// The places for parts on the older guns that aren't the same on every gun.
fn outside(gun: ItemId) -> Vec<PartSlot> {
    let rail = |sights| [slot("Mount", "None", &[SideRail]), slot_on("Sight", "Iron sights", sights, SideRail)];
    let ak = || [slot("Pistol grip", "Black polymer grip", AK_GRIPS), slot("Stock", "Folding polymer stock", AK_STOCKS)];
    let mut v = Vec::new();
    match gun {
        Rifle => {
            v.extend([slot("Muzzle", "Slant compensator", &[Suppressor762, MuzzleBrake, TankBrake]), slot("Handguard", "Wooden handguard", &[RailHandguard]), slot_on("Foregrip", "None", &[Foregrip], RailHandguard)]);
            v.extend(rail(SIGHTS));
            v.extend([slot("Pistol grip", "Bakelite grip", &[RubberGrip, ErgoGrip, ScaledGrip]), slot("Stock", "Wooden stock", &[FoldingStock, CollapsingStock, RailStock])]);
            v.extend([slot("Magazine", "30-round steel", &[PolymerMag, Mag762x45]), slot("Tactical", "None", TACTICAL)]);
        }
        Ak74m => {
            v.extend([slot("Muzzle", "Muzzle brake", FOR_545), slot("Handguard", "Black polymer handguard", AK_GUARDS)]);
            v.extend(rail(SIGHTS));
            v.push(slot("Underbarrel", "None", UNDER));
            v.extend(ak());
            v.extend([slot("Magazine", "30-round polymer", &[Mag545x45]), slot("Tactical", "None", TACTICAL)]);
        }
        Aks74u => v.extend([slot("Muzzle", "Flash hider", &[Suppressor545]), slot("Pistol grip", "Bakelite grip", AK_GRIPS), slot("Stock", "Folding wire stock", AK_STOCKS), slot("Magazine", "30-round", &[Mag545x45]), slot("Tactical", "None", TACTICAL)]),
        Vss => {
            v.extend(rail(SIGHTS));
            v.extend([slot("Cheek rest", "None", &[CheekRest]), slot("Magazine", "10-round", &[VssMag20]), slot("Tactical", "None", TACTICAL)]);
        }
        Slr => v.extend([
            slot("Muzzle", "Flash hider", &[Suppressor762]),
            slot("Mount", "Pressed top cover", &[RailCover]),
            slot_on("Sight", "Iron sights", SIGHTS, RailCover),
            slot("Furniture", "Walnut", &[BlackFurniture]),
            slot("Underbarrel", "None", &[Bipod]),
            slot("Magazine", "20-round", &[SlrMag30]),
            slot("Tactical", "None", TACTICAL),
        ]),
        Mr133 => v.extend([slot("Muzzle", "Cylinder bore", &[Choke]), slot("Sight", "Bead", &[RedDot]), slot("Tube", "6-shell tube", &[ShellTube]), slot("Tactical", "None", TACTICAL)]),
        Rpk74 => {
            v.extend([slot("Muzzle", "Muzzle brake", FOR_545), slot("Handguard", "Black polymer handguard", AK_GUARDS)]);
            v.extend(rail(SIGHTS));
            v.push(slot("Underbarrel", "Its own bipod", &[HandStop, StubbyGrip, TallGrip, FoldingGrip]));
            v.extend(ak());
            v.push(slot("Tactical", "None", TACTICAL));
        }
        Saiga12 => {
            v.extend([slot("Muzzle", "Bare barrel", &[Choke]), slot("Handguard", "Black polymer handguard", AK_GUARDS)]);
            v.extend(rail(SHORT_SIGHTS));
            v.push(slot("Underbarrel", "None", &[HandStop, StubbyGrip, TallGrip, FoldingGrip]));
            v.extend(ak());
            v.push(slot("Magazine", "8-round", &[SaigaMag]));
            v.push(slot("Tactical", "None", TACTICAL));
        }
        Vityaz => {
            v.extend([slot("Muzzle", "Muzzle nut", &[SuppressorPistol]), slot("Handguard", "Black polymer handguard", AK_GUARDS)]);
            v.extend(rail(SHORT_SIGHTS));
            v.push(slot("Underbarrel", "None", &[HandStop, StubbyGrip, TallGrip, FoldingGrip]));
            v.extend(ak());
            v.push(slot("Tactical", "None", TACTICAL));
        }
        L85 => {
            v.extend([slot("Muzzle", "Flash hider", &[Suppressor545, Brake556]), slot("Mount", "Carrying handle", &[SideRail]), slot_on("Sight", "Iron sights", SIGHTS, SideRail)]);
            v.extend([slot("Underbarrel", "None", UNDER), slot("Magazine", "30-round alloy", &[M4Mag]), slot("Tactical", "None", TACTICAL)]);
        }
        Pistol | Makarov | Stechkin => v.push(slot("Muzzle", "Bare barrel", &[SuppressorPistol])),
        _ => {}
    }
    v
}

/// The same for the ones in armoury.rs.
fn outside_of(g: &'static armoury::Gun) -> Vec<PartSlot> {
    let mut v = Vec::new();
    let mut put = |label, factory, takes: &'static [ItemId]| {
        if !takes.is_empty() {
            v.push(slot(label, factory, takes));
        }
    };
    put("Muzzle", "As it was made", g.muzzles);
    put("Handguard", "Factory handguard", g.guards);
    put("Underbarrel", "None", if g.under.is_some() { UNDER } else { &[] });
    let long = if g.pistol() { &SHORT_SIGHTS[..3] } else if g.stats.zeros.len() < 5 { SHORT_SIGHTS } else { SIGHTS };
    match g.rail {
        Rail::Own(..) => put("Sight", "Iron sights", long),
        Rail::Add(..) => {
            put("Mount", "None", &[ScopeRail]);
            v.push(slot_on("Sight", "Iron sights", long, ScopeRail));
        }
        Rail::None => {}
    }
    let mut put = |label, factory, takes: &'static [ItemId]| {
        if !takes.is_empty() {
            v.push(slot(label, factory, takes));
        }
    };
    put("Pistol grip", "Factory grip", g.grips);
    put("Stock", "Factory stock", g.stocks);
    // (Its own is only there for what's like it: see `slots`.)
    let own: &'static [ItemId] = g.mag.map_or(&[], |m| Vec::leak(vec![m]));
    if g.mags.is_empty() {
        put("Magazine", "As it was made", own);
    } else {
        put("Magazine", "As it was made", g.mags);
    }
    put("Tactical", "None", if g.lamp.is_none() { &[] } else if g.pistol() { &[PistolLight] } else { TACTICAL });
    v
}

/// And the ones inside, that every gun of a kind has.
fn inside(gun: ItemId, v: &mut Vec<PartSlot>) {
    let g = armoury::find(gun);
    let gas = g.map_or(!matches!(gun, Mr133 | Vityaz), |g| g.gas);
    let action = g.map_or(if gun == Mr133 { Action::Pump } else { Action::Itself }, |g| g.action);
    let loose = g.map_or(gun == Mr133, |g| g.loose());
    if gun.is_handgun() {
        v.extend([
            slot("Barrel", "Factory barrel", &[HeavyBarrel]),
            slot("Iron sights", "Notch and post", &[NightSights]),
            slot("Slide", "Factory slide", &[PolishedBolt]),
            slot("Spring", "Factory spring", &[StiffSpring]),
            slot("Trigger", "Factory trigger", &[MatchTrigger]),
            slot("Hammer", "Factory hammer", &[LightHammer]),
            slot("Grip panels", "Factory panels", &[GripTape]),
            slot("Magazine well", "None", &[Magwell]),
        ]);
        return;
    }
    v.push(slot("Barrel", "Factory barrel", &[HeavyBarrel, LightBarrel]));
    if gas {
        v.push(slot("Gas block", "Factory setting", &[GasRegulator]));
    }
    v.push(slot("Bolt", "Factory bolt", &[PolishedBolt]));
    if action == Action::Itself {
        v.extend([slot("Charging handle", "Factory handle", &[BigHandle]), slot("Spring", "Factory spring", &[StiffSpring])]);
    }
    v.push(slot("Trigger", "Factory trigger", &[MatchTrigger]));
    if !loose {
        v.push(slot("Magazine well", "None", &[Magwell]));
    }
    if g.is_some_and(|g| g.stats.zeros.len() >= 5 && g.family == Family::Other) && !v.iter().any(|s| s.label == "Cheek rest") {
        v.push(slot("Cheek rest", "None", &[CheekRest]));
    }
    v.extend([slot("Butt pad", "None", &[RecoilPad]), slot("Sling", "None", &[QuickSling])]);
}

/// The slots on a gun, muzzle first.
pub fn slots(gun: ItemId) -> &'static [PartSlot] {
    static ALL: LazyLock<HashMap<ItemId, Vec<PartSlot>>> = LazyLock::new(|| {
        crate::items::GUNS
            .into_iter()
            .map(|g| {
                let mut v = armoury::find(g).map_or_else(|| outside(g), outside_of);
                inside(g, &mut v);
                let own = crate::mags::factory(g);
                for s in &mut v {
                    let more = mods::MODS.iter().filter(|m| m.like.iter().any(|l| s.takes.contains(l) || is_magazine(s) && own == Some(*l))).map(|m| m.good.id);
                    let mut all: Vec<ItemId> = s.takes.iter().copied().filter(|p| own != Some(*p)).chain(more).collect();
                    all.dedup();
                    s.takes = Vec::leak(all);
                }
                v.retain(|s| !s.takes.is_empty());
                (g, v)
            })
            .collect()
    });
    ALL.get(&gun).map_or(&[], |v| v)
}

/// Whether `part` goes on `gun` at all.
pub fn takes(gun: ItemId, part: ItemId) -> bool {
    slots(gun).iter().any(|s| s.takes.contains(&part))
}

/// The part fitted in slot `i`, if it isn't the factory one.
pub fn in_slot(it: &Item, i: usize) -> Option<ItemId> {
    slots(it.id).get(i).and_then(|s| it.mods.iter().copied().find(|m| s.takes.contains(m)))
}

/// Fit a part, taking off whatever it replaces (and what stood on that).
pub fn attach(it: &mut Item, part: ItemId) -> Result<Vec<Item>, String> {
    let Some((i, s)) = slots(it.id).iter().enumerate().find(|(_, s)| s.takes.contains(&part)) else {
        return Err(format!("The {} doesn't fit the {}", part.def().name.to_lowercase(), it.id.def().short));
    };
    if let Some(n) = s.needs.filter(|n| !it.mods.contains(n)) {
        return Err(format!("Needs a {} first", n.def().name.to_lowercase()));
    }
    let off = in_slot(it, i).map(|old| detach(it, old)).unwrap_or_default();
    it.mods.push(part);
    Ok(off.into_iter().chain(spill(it)).collect())
}

/// Take a part off, and anything that was standing on it. Hands back the parts, and any rounds
/// that no longer fit in the gun.
pub fn detach(it: &mut Item, part: ItemId) -> Vec<Item> {
    let Some(i) = it.mods.iter().position(|m| *m == part) else { return Vec::new() };
    it.mods.remove(i);
    let mut off = vec![Item::new(part, 1)];
    let stranded: Vec<ItemId> = slots(it.id).iter().filter(|s| s.needs == Some(part)).flat_map(|s| s.takes.iter().copied()).filter(|p| it.mods.contains(p)).collect();
    for p in stranded {
        off.extend(detach(it, p));
    }
    off.extend(spill(it));
    off
}

/// Rounds past what the gun holds now (one may stay in the chamber).
fn spill(it: &mut Item) -> Option<Item> {
    let keep = capacity(it)? + (it.id.rounds().first() != Some(&Ammo12g)) as u16;
    let extra = it.loaded.saturating_sub(keep);
    let round = it.round().filter(|_| extra > 0)?;
    it.loaded -= extra;
    Some(Item::new(round, extra))
}

/// Parts a gun turns up with: each slot has a chance `p` of something in it.
pub fn random_parts(gun: ItemId, p: f32, rng: &mut impl Rng) -> Vec<ItemId> {
    let mut on: Vec<ItemId> = Vec::new();
    for s in slots(gun) {
        if s.needs.is_none_or(|n| on.contains(&n)) && rng.random::<f32>() < if s.needs.is_some() { 0.8 } else { p } {
            on.push(s.takes[rng.random_range(0..s.takes.len())]);
        }
    }
    on
}

// ---- What parts do ---------------------------------------------------------------------------

/// What a gun's parts do to its handling, as multipliers on `weapons::gun` (length is metres
/// added at the muzzle, zoom is how much a sight magnifies).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub rise: f32,
    pub side: f32,
    pub spread: f32,
    pub hip: f32,
    pub speed: f32,
    pub reload: f32,
    pub handling: f32,
    pub loud: f32,
    pub pattern: f32,
    pub length: f32,
    pub zoom: f32,
    /// How much of the kick is left lying down or with the gun rested on something.
    pub rested: f32,
}

impl Default for Fit {
    fn default() -> Self {
        Fit { rise: 1.0, side: 1.0, spread: 1.0, hip: 1.0, speed: 1.0, reload: 1.0, handling: 1.0, loud: 1.0, pattern: 1.0, length: 0.0, zoom: 1.0, rested: 1.0 }
    }
}

/// What one part does.
pub fn effect(part: ItemId) -> Fit {
    let f = Fit::default();
    match part {
        Suppressor762 => Fit { rise: 0.92, side: 0.95, spread: 0.96, speed: 1.01, handling: 0.88, loud: 0.33, length: 0.165, ..f },
        // Takes the AK-74M's brake off, so it saves little recoil.
        Suppressor545 => Fit { rise: 0.97, side: 0.96, spread: 0.96, speed: 1.01, handling: 0.9, loud: 0.33, length: 0.1, ..f },
        SuppressorPistol => Fit { rise: 0.88, handling: 0.85, loud: 0.35, length: 0.12, ..f },
        MuzzleBrake => Fit { rise: 0.8, side: 0.85, handling: 0.97, loud: 1.15, length: 0.04, ..f },
        Choke => Fit { pattern: 0.62, handling: 0.98, length: 0.05, ..f },
        RailHandguard => Fit { rise: 0.97, hip: 0.95, handling: 0.98, ..f },
        Foregrip => Fit { rise: 0.88, side: 0.85, hip: 0.85, handling: 1.05, ..f },
        SideRail => Fit { handling: 0.99, ..f },
        RedDot => Fit { handling: 1.12, ..f },
        PrismSight => Fit { spread: 0.92, handling: 0.86, zoom: 4.0, ..f },
        HoloSight => Fit { rise: 0.97, side: 0.94, handling: 1.08, ..f },
        LongScope => Fit { spread: 0.84, handling: 0.74, zoom: 6.0, ..f },
        Brake556 => Fit { rise: 0.79, side: 0.84, handling: 0.97, loud: 1.15, length: 0.023, ..f },
        Bipod => Fit { handling: 0.93, rested: 0.5, ..f },
        HandStop => Fit { rise: 0.94, side: 0.9, hip: 0.93, handling: 1.04, ..f },
        RubberGrip => Fit { side: 0.94, handling: 1.07, ..f },
        FoldingStock => Fit { rise: 0.93, side: 0.92, handling: 1.03, ..f },
        PolymerMag => Fit { reload: 0.9, handling: 1.02, ..f },
        Mag762x45 | Mag545x45 => Fit { reload: 1.14, handling: 0.93, ..f },
        VssMag20 => Fit { reload: 1.05, handling: 0.97, ..f },
        ShellTube => Fit { handling: 0.95, ..f },
        RailCover => Fit { handling: 0.99, ..f },
        SlrMag30 => Fit { reload: 1.12, handling: 0.94, ..f },
        BlackFurniture => Fit { rise: 0.96, side: 0.95, handling: 1.07, ..f },
        WeaponLight => Fit { handling: 0.98, ..f },
        LaserSight => Fit { hip: 0.62, handling: 0.98, ..f },
        _ => crate::kit::effect(part),
    }
}

/// The combined effect of everything fitted to a gun.
pub fn fit(it: &Item) -> Fit {
    combined(&it.mods)
}

pub fn combined(mods: &[ItemId]) -> Fit {
    mods.iter().map(|m| effect(*m)).fold(Fit::default(), |a, b| Fit {
        rise: a.rise * b.rise,
        side: a.side * b.side,
        spread: a.spread * b.spread,
        hip: a.hip * b.hip,
        speed: a.speed * b.speed,
        reload: a.reload * b.reload,
        handling: a.handling * b.handling,
        loud: a.loud * b.loud,
        pattern: a.pattern * b.pattern,
        length: a.length + b.length,
        zoom: a.zoom.max(b.zoom),
        rested: a.rested * b.rested,
    })
}

/// Rounds a gun holds with the magazine it has fitted.
pub fn capacity(it: &Item) -> Option<u16> {
    let (stock, _) = it.id.magazine()?;
    Some(match crate::mags::fitted(it) {
        Some(m) => crate::mags::holds(m).unwrap_or(stock),
        None => stock + if it.mods.contains(&ShellTube) { 2 } else { 0 },
    })
}

/// The sight a gun is aimed with, if it isn't the factory one.
pub fn optic(mods: &[ItemId]) -> Option<ItemId> {
    mods.iter().copied().find(|m| any_like(&[*m], SIGHTS))
}

// ---- Ready-made builds ----------------------------------------------------------------------

/// What you want a gun for: the modding screen fits the best of the parts you have for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Quiet,
    Long,
    Close,
    Steady,
    Bare,
}

impl Goal {
    pub const ALL: [Goal; 5] = [Goal::Quiet, Goal::Long, Goal::Close, Goal::Steady, Goal::Bare];

    pub fn name(self) -> &'static str {
        match self {
            Goal::Quiet => "QUIET",
            Goal::Long => "LONG RANGE",
            Goal::Close => "CLOSE UP",
            Goal::Steady => "STEADY",
            Goal::Bare => "FACTORY",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Goal::Quiet => "As little noise as you have the parts for",
            Goal::Long => "Glass, small groups and a gun that sits still",
            Goal::Close => "Quick to the shoulder and tight from the hip",
            Goal::Steady => "The least kick, for holding the trigger down",
            Goal::Bare => "Everything off, back in your bags",
        }
    }

    /// How well a set of parts does it: only ever compared with another set on the same gun.
    fn score(self, f: &Fit) -> f32 {
        let (rise, side, hand) = (-f.rise.ln(), -f.side.ln(), f.handling.ln());
        let glass = if f.zoom > 1.0 { 1.0 } else { 0.0 };
        match self {
            Goal::Quiet => -4.0 * f.loud.ln() + 0.5 * rise + 0.3 * side + 0.6 * hand - 0.4 * glass,
            Goal::Long => 0.8 * f.zoom.ln() - 3.0 * f.spread.ln() - 2.0 * f.pattern.ln() + rise + 0.5 * side - 0.4 * f.rested.ln() + 0.2 * hand,
            Goal::Close => 3.0 * hand - 1.2 * f.hip.ln() + 0.6 * rise + 0.5 * side - 1.5 * glass,
            Goal::Steady => 2.0 * rise + 1.5 * side - 0.3 * f.rested.ln() + 0.3 * hand - 0.3 * glass,
            Goal::Bare => 0.0,
        }
    }
}

/// Whether a slot is for the magazine, which is changed rounds and all (mags.rs).
pub fn is_magazine(s: &PartSlot) -> bool {
    s.label == "Magazine"
}

/// The best parts for `goal` out of those on the gun and those `have` says you've got. Whatever
/// magazine is in stays in.
pub fn suggest(it: &Item, goal: Goal, have: impl Fn(ItemId) -> bool) -> Vec<ItemId> {
    let list = slots(it.id);
    let stays: Vec<ItemId> = it.mods.iter().copied().filter(|m| list.iter().any(|s| is_magazine(s) && s.takes.contains(m))).collect();
    if goal == Goal::Bare {
        return stays;
    }
    // What each part does adds up whatever else is on the gun (see `score`), so every place can be
    // filled by itself, along with whatever stands on what's put there.
    fn best(list: &[PartSlot], s: &PartSlot, goal: Goal, have: &dyn Fn(ItemId) -> bool) -> (f32, Vec<ItemId>) {
        let mut top = (0.0, Vec::new());
        for &p in s.takes.iter().filter(|p| have(**p)) {
            let (mut score, mut on) = (goal.score(&effect(p)), vec![p]);
            for up in list.iter().filter(|s| s.needs == Some(p)) {
                let (more, with) = best(list, up, goal, have);
                score += more;
                on.extend(with);
            }
            if score > top.0 + 1e-4 {
                top = (score, on);
            }
        }
        top
    }
    let have = |p| it.mods.contains(&p) || have(p);
    list.iter().filter(|s| s.needs.is_none() && !is_magazine(s)).flat_map(|s| best(list, s, goal, &have).1).chain(stays).collect()
}

/// A few words on what a part does, for its tile.
pub fn in_short(part: ItemId) -> String {
    let f = effect(part);
    let mut v: Vec<(f32, String)> = Vec::new();
    for (name, x) in [("climb", f.rise), ("kick sideways", f.side), ("group size", f.spread), ("from the hip", f.hip), ("noise", f.loud), ("pattern", f.pattern), ("reload", f.reload)] {
        if (x - 1.0).abs() > 0.025 {
            v.push(((x - 1.0).abs(), format!("{:+.0}% {name}", (x - 1.0) * 100.0)));
        }
    }
    let ergo = crate::weapons::ergo_points(f.handling);
    if ergo.abs() >= 1.0 {
        v.push((ergo.abs() / 80.0, format!("{ergo:+.0} ergonomics")));
    }
    if f.zoom > 1.0 {
        v.push((9.0, format!("{:.0}x closer", f.zoom)));
    }
    if f.rested < 1.0 {
        v.push((9.0, format!("{:+.0}% kick lying down", (f.rested - 1.0) * 100.0)));
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(2).map(|p| p.1).collect::<Vec<_>>().join("\n")
}

/// Where a slot is on a gun, in the gun model's own space, for the modding screen to point at.
pub fn anchor(gun: ItemId, s: &PartSlot) -> Vec3 {
    let grip = if gun == Rifle { RIFLE_GRIP_IN_KIT } else { Vec3::ZERO };
    let g = armoury::find(gun);
    let muzzle = crate::arsenal::model(crate::weapons::HandKind::from_item(gun)).map_or(Vec3::new(0.0, 0.04, -0.6), |m| m.muzzle);
    let (bore, long) = (muzzle.y, -muzzle.z);
    let placed = s.takes.iter().find_map(|p| place(gun, *p)).filter(|t| t.translation != Vec3::ZERO && !matches!(s.label, "Pistol grip" | "Magazine")).map(|t| t.translation);
    let (up, along) = match s.label {
        "Muzzle" => (0.0, -0.03),
        "Sight" => (0.032, 0.0),
        "Underbarrel" => (-0.018, 0.0),
        "Stock" => (-0.02, 0.10),
        "Handguard" if gun != Rifle && g.is_none() => (0.012, -0.300),
        "Handguard" => (0.0, -0.12),
        "Tube" => (0.0, 0.05),
        _ => (0.0, 0.0),
    };
    if let Some(at) = placed {
        return at + Vec3::new(0.0, up, along);
    }
    grip + match s.label {
        "Magazine" | "Magazine well" if g.is_some() => crate::gun_anim::spot(gun, s.label == "Magazine"),
        "Barrel" => Vec3::new(0.0, bore, -0.42 * long - 0.05),
        "Gas block" => Vec3::new(0.0, bore + 0.015, -0.62 * long),
        "Bolt" | "Slide" => Vec3::new(0.0, bore + 0.004, -0.09_f32.min(long * 0.3)),
        "Charging handle" => g.map_or(Vec3::new(0.02, 0.05, -0.13), |g| g.knob),
        "Spring" => Vec3::new(0.0, bore, if gun.is_handgun() { -0.08 } else { 0.0 }),
        "Trigger" => Vec3::new(0.0, -0.012, -0.048),
        "Hammer" => Vec3::new(0.0, 0.020, 0.035),
        "Grip panels" => Vec3::new(0.0, -0.050, 0.010),
        "Iron sights" => Vec3::new(0.0, bore + 0.018, -0.12),
        "Magazine well" if gun.is_handgun() => Vec3::new(0.0, -0.095, 0.022),
        "Magazine well" => Vec3::new(0.0, -0.010, -0.140),
        "Cheek rest" => Vec3::new(0.0, 0.015, 0.170),
        "Butt pad" => Vec3::new(0.0, -0.035, 0.290),
        "Sling" => Vec3::new(0.0, -0.045, 0.225),
        "Magazine" => Vec3::new(0.0, -0.085, -0.155),
        "Mount" => Vec3::new(0.0, 0.060, -0.030),
        "Handguard" => Vec3::new(0.0, 0.025, -0.330),
        "Foregrip" => Vec3::new(0.0, -0.030, -0.300),
        "Pistol grip" => Vec3::new(0.0, -0.050, 0.015),
        "Stock" | "Furniture" => Vec3::new(0.0, -0.010, 0.210),
        _ => Vec3::new(0.0, 0.030, -0.080),
    }
}

/// Where the AKM kit's grip is, in the kit's own space.
const RIFLE_GRIP_IN_KIT: Vec3 = Vec3::new(0.0, -0.064, 0.121);

// ---- Where parts go --------------------------------------------------------------------------

/// Where a part from attachments.glb sits on a gun, in the gun model's own space (the AKM's kit
/// space, grip space for the downloaded guns, the view model's for the P38). None for parts that
/// come with the AKM kit, or that only change something already there.
pub fn place(gun: ItemId, part: ItemId) -> Option<Transform> {
    let t = stands(gun, part)?;
    // Shorter and wider than they were made, so there's more to see through them.
    Some(match part {
        RedDot => t.with_scale(Vec3::new(1.12, 1.12, 0.68)),
        HoloSight => t.with_scale(Vec3::new(1.06, 1.06, 0.72)),
        MicroDot => t.with_scale(Vec3::new(1.12, 1.12, 0.72)),
        _ => t,
    })
}

fn stands(gun: ItemId, part: ItemId) -> Option<Transform> {
    let at = Transform::from_xyz;
    if let Some(g) = armoury::find(gun) {
        return on_made(g, part);
    }
    if AK_GUARDS.contains(&part) {
        return Some(Transform::IDENTITY);
    }
    // The ones in mods.rs go where what they're like does.
    if let Some(m) = mods::find(part) {
        return m.like.iter().filter(|l| slots(gun).iter().any(|s| s.takes.contains(l))).find_map(|l| stands(gun, *l));
    }
    // The newer parts go where the older ones did.
    match (gun, part) {
        (_, MicroDot | CompactScope | HuntingScope) => return stands(gun, PrismSight).or_else(|| stands(gun, RedDot)).filter(|_| takes(gun, part)),
        (_, StubbyGrip | TallGrip | FoldingGrip) => return stands(gun, HandStop),
        (Rifle, TankBrake) => return stands(gun, MuzzleBrake),
        (Ak74m | Rpk74, TankBrake | VentedBrake) => return stands(gun, Suppressor545),
        (Rifle, ErgoGrip | ScaledGrip) => return Some(Transform::from_translation(RIFLE_GRIP_IN_KIT)),
        (Rifle, CollapsingStock | RailStock) => return Some(Transform::from_translation(RIFLE_GRIP_IN_KIT + Vec3::new(0.0, 0.035, 0.046))),
        (Ak74m | Rpk74 | Saiga12 | Vityaz | Aks74u, ErgoGrip | ScaledGrip) => return Some(Transform::IDENTITY),
        (Ak74m | Rpk74 | Saiga12 | Vityaz | Aks74u, CollapsingStock | RailStock) => return Some(at(0.0, 0.035, 0.046)),
        _ => {}
    }
    Some(match (gun, part) {
        (Rifle, Suppressor762) => at(0.0, -0.0515, -0.462),
        (Rifle, MuzzleBrake) => at(0.0, -0.0515, -0.462),
        (Rifle, RedDot | HoloSight | PrismSight | LongScope) => at(-0.005, 0.032, 0.07),
        (Rifle, WeaponLight | LaserSight) => at(-0.013, -0.0495, -0.395),
        (Ak74m, Suppressor545) => at(0.0, 0.035, -0.578),
        (Rpk74, Suppressor545) => at(0.0, 0.035, -0.743),
        (Rpk74, WeaponLight | LaserSight) => at(0.0, 0.035, -0.645),
        (Saiga12, Choke) => at(0.0, 0.035, crate::arsenal::model(crate::weapons::HandKind::from_item(Saiga12))?.muzzle.z + 0.003),
        (Saiga12, WeaponLight | LaserSight) => at(0.0, 0.035, -0.508),
        (L85, Brake556) => at(0.0, 0.042, -0.3990).with_scale(Vec3::new(1.08, 1.08, 1.0)),
        (L85, Bipod) => at(0.0, 0.042, -0.318).with_scale(Vec3::new(1.0, 1.0, 0.8)),
        (Slr, Bipod) => at(0.0, 0.030, -0.600),
        (Ak74m, Bipod) => at(0.0, 0.035, -0.536),
        // In the palm of the front hand, against the handguard.
        (L85, HandStop) => at(0.0, 0.0042, -0.245),
        (Ak74m | Rpk74 | Saiga12 | Vityaz, HandStop) => at(0.0, 0.0095, -0.330),
        (L85, SideRail) => Transform::IDENTITY,
        (L85, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.1120, -0.051),
        (L85, Suppressor545) => at(0.0, 0.042, -0.3990),
        (L85, WeaponLight | LaserSight) => at(0.0, 0.042, -0.345),
        (Vityaz, SuppressorPistol) => at(0.0, 0.035, -0.470),
        (Vityaz, WeaponLight | LaserSight) => at(0.0, 0.035, -0.428),
        (Stechkin, SuppressorPistol) => at(0.0, 0.0165, -0.1515),
        (Ak74m | Rpk74 | Saiga12 | Vityaz, SideRail) => Transform::IDENTITY,
        (Ak74m | Rpk74 | Saiga12 | Vityaz, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.0905, -0.05),
        (Ak74m, WeaponLight | LaserSight) => at(0.0, 0.035, -0.508),
        // Slides over the flash hider.
        (Aks74u, Suppressor545) => at(0.0, 0.0303, -0.404).with_scale(Vec3::new(1.06, 1.06, 1.0)),
        (Aks74u, WeaponLight | LaserSight) => at(-0.007, 0.0303, -0.34),
        (Vss, SideRail | VssMag20) => Transform::IDENTITY,
        (Vss, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.071, -0.05),
        (Vss, WeaponLight | LaserSight) => at(-0.009, 0.0186, -0.42),
        (Slr, Suppressor762) => at(0.0, 0.030, -0.722),
        (Slr, RailCover) => Transform::IDENTITY,
        (Slr, RedDot | HoloSight | PrismSight | LongScope) => at(0.0004, 0.0722, -0.075),
        (Slr, WeaponLight | LaserSight) => at(0.0, 0.030, -0.575),
        (Mr133, Choke) => at(0.0, 0.0332, -0.838),
        (Mr133, ShellTube) => at(0.0, 0.0033, -0.679),
        (Mr133, RedDot) => at(0.0, 0.0502, -0.1),
        // On the magazine tube.
        (Mr133, WeaponLight | LaserSight) => at(0.0, 0.0033, -0.642).with_scale(Vec3::new(1.34, 1.34, 1.34)),
        (Makarov, SuppressorPistol) => at(0.0, 0.0165, -0.1215),
        (Pistol, SuppressorPistol) => at(0.0, -0.016, -0.302),
        _ => return None,
    })
}

/// The same for a gun in armoury.rs, which says where its own places are.
fn on_made(g: &armoury::Gun, part: ItemId) -> Option<Transform> {
    let at = |y, z| Transform::from_xyz(0.0, y, z);
    if !takes(g.id, part) {
        return None;
    }
    if AK_GUARDS.contains(&part) {
        return Some(Transform::IDENTITY);
    }
    if let Some(m) = mods::find(part) {
        // The slings and springs of it aren't drawn. Whatever's screwed on is the size it is.
        let bare = |t: Transform| if matches!(m.is, Is::Muzzle(_)) { t.with_scale(Vec3::ONE) } else { t };
        return if m.is == Is::Inside { None } else { m.like.iter().find_map(|l| on_made(g, *l)).map(bare) };
    }
    // Over the end of the barrel, or over the flash hider if that doesn't come off.
    let bare = !matches!(g.id, Hk416 | Aug | Ak15 | Ak104 | Mp5 | Ump | Uzi);
    Some(match part {
        ProngHider | BirdcageHider if bare => at(g.bore, g.thread).with_scale(Vec3::new(1.25, 1.25, 1.0)),
        p if g.muzzles.contains(&p) => at(g.bore, g.thread),
        p if SIGHTS.contains(&p) => match g.rail {
            Rail::Own(y, z) => at(y, z),
            Rail::Add(y, z) => at(y + 0.0105, z),
            Rail::None => return None,
        },
        ScopeRail => match g.rail {
            Rail::Add(y, z) => at(y, z),
            _ => return None,
        },
        Bipod => at(g.bore, g.under?.1 - 0.11),
        HandStop | StubbyGrip | TallGrip | FoldingGrip => at(g.under?.0, g.under?.1),
        WeaponLight | LaserSight => at(g.bore, g.lamp?),
        PistolLight => at(0.002, g.lamp?),
        p if g.grips.contains(&p) => Transform::IDENTITY,
        p if g.stocks.contains(&p) => at(g.bore, g.back),
        p if g.guards.contains(&p) => at(g.bore, g.front.0).with_scale(Vec3::new(1.0, 1.0, g.front.1)),
        _ => return None,
    })
}

/// Parts that are inside a gun, or no bigger than a strap: nothing's drawn for them.
#[cfg(test)]
pub fn unseen(part: ItemId) -> bool {
    matches!(part, HeavyBarrel | LightBarrel | GasRegulator | RecoilPad | CheekRest | QuickSling | MatchTrigger | StiffSpring | PolishedBolt | BigHandle | Magwell | GripTape | NightSights | LightHammer) || mods::find(part).is_some_and(|m| m.is == Is::Inside)
}

/// Folding sights a gun has for want of any of its own, until there's something better on it.
fn flips(gun: ItemId) -> &'static [(&'static str, Vec3)] {
    const M4S: &[(&str, Vec3)] = &[("FlipSights", Vec3::new(0.0, 0.0715, 0.0))];
    const AUGS: &[(&str, Vec3)] = &[("FlipSights", Vec3::new(0.0, 0.0930, 0.010)), ("FlipSightsFront", Vec3::new(0.0, 0.0930, -0.150))];
    match gun {
        M4 | M4Cqb => M4S,
        Aug => AUGS,
        _ => &[],
    }
}

/// Whether a piece of a gun in armoury.rs is still there with these parts on.
fn still_on(name: &str, mods: &[ItemId]) -> bool {
    let Some((what, whose)) = name.split_once('/') else { return true };
    let has = |list: &[ItemId]| any_like(mods, list);
    match what {
        "muzzle" => !has(&[Suppressor762, Suppressor545, SuppressorPistol, MuzzleBrake, Brake556, BirdcageHider, ProngHider, TankBrake, VentedBrake, LongSuppressor, WideSuppressor]),
        "guard" => !has(&[QuadHandguard, SlimHandguard]) && !has(AK_GUARDS),
        "front" if whose.starts_with("flip") => optic(mods).is_none(),
        "grip" => !has(&[RubberisedGrip, StippledGrip, MouldedGrip, ErgoGrip, ScaledGrip]),
        "stock" => !has(&[CarbineStock, HeavyStock, CollapsingStock, RailStock]),
        // Folded away, or taken off, for anything you look through.
        "rear" | "front" if whose.starts_with("hk416") || whose.starts_with("mp7") => optic(mods).is_none(),
        "rear" if whose.starts_with("m16") => optic(mods).is_none(),
        _ => true,
    }
}

/// Height of each sight's line of aim above the rail it stands on.
pub const DOT_AXIS: f32 = 0.0285;
const HOLO_AXIS: f32 = 0.034;
const PRISM_AXIS: f32 = 0.036;
const TUBE_AXIS: f32 = 0.0369;

/// Where the eye looks through the sight fitted to a gun, in the gun model's own space.
pub fn sight_line(gun: ItemId, mods: &[ItemId]) -> Option<Vec3> {
    let sight = optic(mods)?;
    let axis = match sight {
        PrismSight | LongScope => PRISM_AXIS,
        CompactScope => 0.0464,
        HuntingScope => 0.0326,
        MicroDot => TUBE_AXIS,
        HoloSight => HOLO_AXIS,
        _ => match mods::find(sight).map(|m| m.is) {
            Some(Is::Glass(y) | Is::Dot(y, ..)) => y,
            _ => DOT_AXIS,
        },
    };
    place(gun, sight).map(|t| t.transform_point(Vec3::Y * axis))
}

/// How far in front of your eye a sight you look through sits when you're aiming.
pub fn eye_relief(sight: ItemId) -> f32 {
    match sight {
        RedDot => 0.205,
        MicroDot => 0.215,
        HoloSight => 0.225,
        s if is_dot(s) => 0.210,
        _ => 0.30,
    }
}

/// How far the muzzle device sticks out past the factory muzzle.
pub fn muzzle_shift(gun: ItemId, mods: &[ItemId]) -> f32 {
    let list = [
        (Suppressor762, 0.196), (Suppressor545, 0.18), (SuppressorPistol, 0.132), (MuzzleBrake, 0.069), (Brake556, 0.064), (Choke, 0.05),
        (BirdcageHider, 0.065), (ProngHider, 0.063), (TankBrake, 0.066), (VentedBrake, 0.066), (LongSuppressor, 0.188), (WideSuppressor, 0.2005),
    ];
    let more = mods.iter().find_map(|m| if let Is::Muzzle(l) = mods::find(*m)?.is { Some((*m, l)) } else { None });
    let Some((part, len)) = more.or_else(|| list.into_iter().find(|(p, _)| mods.contains(p))) else { return 0.0 };
    let stock = match gun {
        Rifle => AK_MUZZLE.z,
        Pistol => -0.318,
        g => crate::arsenal::model(crate::weapons::HandKind::from_item(g)).map_or(0.0, |m| m.muzzle.z),
    };
    place(gun, part).map_or(0.0, |t| (t.translation.z - len - stock).min(0.0))
}

/// Which of the AKM kit's own nodes show with these parts on.
fn kit_shows(slot: &str, option: &str, mods: &[ItemId]) -> bool {
    let has = |p| mods.iter().any(|m| like(*m, p));
    match (slot, option) {
        ("base", _) | ("dustcover", _) => true,
        ("muzzle", "slant") => !has(Suppressor762) && !has(MuzzleBrake) && !has(TankBrake),
        ("handguard", "wood") => !has(RailHandguard),
        ("handguard", _) => has(RailHandguard),
        ("foregrip", _) => has(Foregrip) && has(RailHandguard),
        ("mount", _) => has(SideRail),
        ("grip", "bakelite") => !has(RubberGrip) && !has(ErgoGrip) && !has(ScaledGrip),
        ("grip", _) => has(RubberGrip),
        ("stock", "wood") => !has(FoldingStock) && !has(CollapsingStock) && !has(RailStock),
        ("stock", _) => has(FoldingStock),
        ("mag", "steel") => !has(PolymerMag),
        ("mag", _) => has(PolymerMag),
        _ => false,
    }
}

/// How a long magazine stretches the gun's own one: about the point where it leaves the
/// magazine well. The first part of its node's name, that point, and the stretch.
fn long_mag(gun: ItemId, mods: &[ItemId]) -> Option<(&'static str, Vec3, Vec3)> {
    let stretch = Vec3::new(1.0, 1.38, 1.15);
    if let Some((about, by)) = mods.iter().find_map(|m| mods::stretch(gun, *m)) {
        return Some((if gun == Rifle { "mag/steel" } else if gun == Aks74u { "magazine_" } else { "Magazine_" }, about, by));
    }
    match gun {
        Rifle if mods.contains(&Mag762x45) => Some(("mag/steel", Vec3::new(0.0, -0.06, -0.05), stretch)),
        Ak74m if mods.contains(&Mag545x45) => Some(("Magazine_", Vec3::new(0.0, 0.0, -0.13), stretch)),
        Ak15 | Ak104 if mods.contains(&Mag762x45) => Some(("Magazine_", Vec3::new(0.0, 0.0, -0.17), stretch)),
        Aks74u if mods.contains(&Mag545x45) => Some(("magazine_", Vec3::new(0.0, 0.0, -0.13), stretch)),
        _ => None,
    }
}

// ---- Drawing them ------------------------------------------------------------------------------

/// What's on a gun model. Goes on the root of the model's scene.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct GunKit {
    pub gun: ItemId,
    pub mods: Vec<ItemId>,
}

impl GunKit {
    pub fn new(gun: ItemId, mods: &[ItemId]) -> Self {
        GunKit { gun, mods: mods.to_vec() }
    }
}

/// Marks the player's own guns, whose kits follow the inventory.
#[derive(Component)]
pub struct PlayerGun;

/// A part from attachments.glb standing on a gun model.
#[derive(Component)]
pub struct Fitted(pub ItemId);

/// The lit mark in a sight on one of your own guns, kept where the rounds will go (see `steer`).
#[derive(Component)]
struct Reticle(ItemId);

/// Whether it's one with a lit mark in it.
pub fn is_dot(sight: ItemId) -> bool {
    matches!(sight, RedDot | HoloSight | MicroDot) || matches!(mods::find(sight).map(|m| m.is), Some(Is::Dot(..)))
}

/// Where the glass with the mark in it is, in the sight's own space, and half its size.
fn window(sight: ItemId) -> (Vec3, Vec2) {
    if let Some(Is::Dot(y, z, half)) = mods::find(sight).map(|m| m.is) {
        // (Just this side of the glass.)
        return (Vec3::new(0.0, y, 0.0008 - z), half.into());
    }
    if sight == HoloSight { (Vec3::new(0.0, HOLO_AXIS, -0.0268), Vec2::new(0.0165, 0.0135)) } else if sight == MicroDot { (Vec3::new(0.0, TUBE_AXIS, -0.0310), Vec2::splat(0.0104)) } else { (Vec3::new(0.0, DOT_AXIS, -0.0232), Vec2::splat(0.0114)) }
}

/// Where the mark shows in the glass, and how many times its size. `from` is from the sight's space
/// to the eye's, and `aim` is where the gun points as you see it. None if it's off the glass.
fn mark(sight: ItemId, from: Mat4, aim: Vec3) -> Option<(Vec3, f32)> {
    let (at, half) = window(sight);
    let to = from.inverse();
    let (eye, d) = (to.transform_point3(Vec3::ZERO), to.transform_vector3(aim));
    if d.z >= -1e-4 {
        return None;
    }
    let t = (at.z - eye.z) / d.z;
    let p = eye + d * t;
    let off = (p.truncate() - at.truncate()) / half;
    let inside = if sight == HoloSight || mods::find(sight).is_some() { off.abs().max_element() < 1.0 } else { off.length() < 1.0 };
    (t > 0.05 && inside).then_some((p, t / (eye_relief(sight) - at.z)))
}

/// What a real one does with mirrors: the mark is as far off as what you're aiming at, so however
/// the gun sways, jolts or kicks behind the glass, it's on the spot the next round goes to.
fn steer(
    hands: Res<Hands>,
    bench: Res<crate::bench::Bench>,
    mut marks: Query<(Entity, &Reticle, &mut Transform, &mut Visibility)>,
    places: Query<(&Transform, &ChildOf), Without<Reticle>>,
    parents: Query<&ChildOf>,
    eyes: Query<(), With<crate::player::PlayerCamera>>,
) {
    let aim = Quat::from_rotation_y(hands.point.x) * Quat::from_rotation_x(hands.point.y) * Vec3::NEG_Z;
    for (e, r, mut t, mut vis) in &mut marks {
        let home = window(r.0).0;
        if bench.open {
            t.set_if_neq(Transform::from_translation(home));
            vis.set_if_neq(Visibility::Inherited);
            continue;
        }
        let (mut from, mut at) = (Mat4::IDENTITY, parents.get(e).map(|p| p.parent()).ok());
        while let Some(up) = at.filter(|a| !eyes.contains(*a)) {
            let Ok((place, p)) = places.get(up) else { break };
            from = place.to_matrix() * from;
            at = Some(p.parent());
        }
        let shown = mark(r.0, from, aim);
        if let Some((p, big)) = shown {
            t.set_if_neq(Transform::from_translation(p).with_scale(Vec3::splat(big)));
        }
        vis.set_if_neq(if shown.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The front glass of a sight is coated: next to nothing shows in it but what's behind it.
fn clear_glass(art: Res<PartArt>, mut mats: ResMut<Assets<StandardMaterial>>, mut done: Local<bool>) {
    if *done || art.parts.is_empty() {
        return;
    }
    let panes: Vec<_> = ["RedDot", "HoloSight"].iter().flat_map(|n| art.pieces(n)).map(|p| p.1.clone()).collect();
    if panes.iter().any(|h| mats.get(h).is_none()) {
        return;
    }
    *done = true;
    for h in panes {
        if mats.get(&h).is_some_and(|m| m.alpha_mode == AlphaMode::Blend)
            && let Some(mut m) = mats.get_mut(&h)
        {
            (m.reflectance, m.perceptual_roughness, m.base_color) = (0.0, 1.0, Color::linear_rgba(0.10, 0.16, 0.30, 0.045));
        }
    }
}

/// Where a weapon light shines from, in the part's own space.
pub const LAMP: Vec3 = Vec3::new(-0.0235, -0.0095, -0.044);

/// attachments.glb once it's loaded: the pieces of each part, by node name.
#[derive(Resource)]
pub struct PartArt {
    files: [(&'static str, Handle<Gltf>); 3],
    parts: HashMap<String, Vec<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    dot: (Handle<Mesh>, Handle<StandardMaterial>),
    /// The holographic sight's ring and the dot inside it.
    ring: [Handle<Mesh>; 2],
    /// What the insides of those two are lined with: flat black, as the real ones are, or the sky
    /// shines off them and washes out what you're looking at.
    lining: ([Handle<Mesh>; 3], Handle<StandardMaterial>),
}

/// The sides of a hole right through a sight, `edge` being its outline and `z` where it starts and
/// stops.
fn lining(edge: &[Vec2], z: [f32; 2]) -> Mesh {
    let n = edge.len();
    let (mut at, mut out, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n {
        let (a, b) = (edge[i], edge[(i + 1) % n]);
        let way = (b - a).perp().normalize_or(Vec2::Y);
        let first = at.len() as u32;
        at.extend([a.extend(z[0]), b.extend(z[0]), b.extend(z[1]), a.extend(z[1])]);
        out.extend([way.extend(0.0); 4]);
        idx.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out).with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

impl PartArt {
    /// The meshes of a part (or a grenade, which are in the same file), by its name in the code.
    pub fn pieces(&self, name: &str) -> &[(Handle<Mesh>, Handle<StandardMaterial>)] {
        self.parts.get(name).map_or(&[], |v| v)
    }
}

fn load_parts(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let round: Vec<Vec2> = (0..64).map(|i| Vec2::new(0.0, DOT_AXIS) + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 64.0) * 0.0119).collect();
    let tube: Vec<Vec2> = round.iter().map(|p| (*p - Vec2::Y * DOT_AXIS) * 0.92 + Vec2::Y * TUBE_AXIS).collect();
    // (As it's cut in tools/build_attachments.py, a hair smaller.)
    let square: Vec<Vec2> = [(0.0160, 0.0205), (0.0178, 0.0225), (0.0178, 0.0458), (0.0140, 0.0494), (-0.0140, 0.0494), (-0.0178, 0.0458), (-0.0178, 0.0225), (-0.0160, 0.0205)].map(|(x, y)| Vec2::new(x * 0.955, 0.035 + (y - 0.035) * 0.955)).into();
    commands.insert_resource(PartArt {
        files: [ATTACHMENTS, PIECES, MODS].map(|f| (f, server.load(f))),
        parts: default(),
        // The red dot's dot: a disc on the front glass, facing the eye. Emissive isn't scaled by
        // exposure, so this is a display brightness that holds up against a bright sky.
        dot: (
            meshes.add(Circle::new(0.0013).mesh().resolution(24).build()),
            mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(4.5, 0.06, 0.03), perceptual_roughness: 1.0, reflectance: 0.0, ..default() }),
        ),
        ring: [meshes.add(Annulus::new(0.0052, 0.0058).mesh().resolution(48).build()), meshes.add(Circle::new(0.0008).mesh().resolution(20).build())],
        lining: (
            [meshes.add(lining(&round, [0.0318, -0.0353])), meshes.add(lining(&square, [0.0036, -0.0337])), meshes.add(lining(&tube, [0.0330, -0.0330]))],
            mats.add(StandardMaterial { base_color: Color::linear_rgb(0.003, 0.003, 0.003), unlit: true, cull_mode: None, ..default() }),
        ),
    });
}

/// Lightens the finish of the guns that need it, as each file comes in.
fn lift_finishes(server: Res<AssetServer>, mut events: MessageReader<AssetEvent<StandardMaterial>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    for e in events.read() {
        let AssetEvent::Added { id } = e else { continue };
        let Some(path) = server.get_path(*id) else { continue };
        let file = path.path().to_string_lossy();
        let Some(m) = crate::arsenal::models().iter().find(|m| file == m.path) else { continue };
        // (The older files' other pictures were right to begin with.)
        if armoury::of(m.kind).is_none() && path.label() != Some("Material0/std") {
            continue;
        }
        let Some(mut mat) = mats.get_mut(*id) else { continue };
        let c = mat.base_color.to_linear();
        // The late Russian ones are painted black, not polished: they'd be the colour of the sky.
        let painted = m.lift > 1.7;
        let k = if painted { m.lift * 0.72 } else { m.lift };
        mat.base_color = if painted { Color::linear_rgb(c.red * k, c.green * k * 0.97, c.blue * k * 0.92) } else { Color::linear_rgb(c.red * k, c.green * k, c.blue * k) };
        if painted {
            mat.metallic *= 0.5;
            mat.perceptual_roughness *= 1.35;
        }
    }
}

fn index_parts(mut art: ResMut<PartArt>, files: Res<Assets<Gltf>>, nodes: Res<Assets<GltfNode>>, gltf_meshes: Res<Assets<GltfMesh>>, server: Res<AssetServer>) {
    if !art.parts.is_empty() || art.files.iter().any(|f| !server.is_loaded_with_dependencies(f.1.id())) {
        return;
    }
    let mut parts = HashMap::default();
    for (path, file) in &art.files {
        let Some(file) = files.get(file) else { return };
        for (name, node) in &file.named_nodes {
            let Some(mesh) = nodes.get(node).and_then(|n| n.mesh.as_ref()).and_then(|m| gltf_meshes.get(m)) else { continue };
            let pieces = mesh
                .primitives
                .iter()
                .filter_map(|p| {
                    // The loader makes a StandardMaterial next to every glTF one.
                    let label = p.material.as_ref()?.path()?.label()?.to_string();
                    Some((p.mesh.clone(), server.load(format!("{path}#{label}/std"))))
                })
                .collect();
            parts.insert(name.trim_start_matches("part/").to_string(), pieces);
        }
    }
    art.parts = parts;
}

/// Marks a gun model that has been made to match its kit since that last changed.
#[derive(Component)]
struct Dressed;

/// The arms on a view model, hidden while the gun is out on the modding bench.
#[derive(Component)]
pub struct ViewArms;

/// The modular rifle's arms: one pair for the wooden handguard, one for the wider railed one and
/// one round the foregrip under it.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum KitArms {
    Wood,
    Rail,
    Foregrip,
    /// For every other gun: as it's held, and with a hand round an upright grip under it.
    Open,
    Fist,
}

/// The upright grips that go under most handguards.
const UPRIGHT: [ItemId; 3] = [StubbyGrip, TallGrip, FoldingGrip];

fn upright(part: ItemId) -> bool {
    UPRIGHT.contains(&part) || matches!(mods::find(part).map(|m| m.is), Some(Is::Under(true)))
}

/// Whether a gun is held differently with one of those. (Some have a front grip of their own.)
pub fn fisted(gun: ItemId) -> bool {
    gun != Rifle && takes(gun, StubbyGrip) && armoury::find(gun).is_none_or(|g| g.arms != "rifle_foregrip")
}

/// Where the hand round the one that's fitted goes, from where it was posed on the modular rifle.
pub fn fist(it: &Item) -> Option<Vec3> {
    let part = it.mods.iter().copied().find(|m| upright(*m)).filter(|_| fisted(it.id))?;
    Some(place(it.id, part)?.translation - Vec3::new(0.0, 0.020, -0.383))
}

pub struct GunsPlugin;

impl Plugin for GunsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_parts).add_systems(Update, (lift_finishes, index_parts, follow_inventory, dress_guns, move_muzzles, no_view_shadows, show_arms, clear_glass).chain());
        app.add_systems(PostUpdate, steer.before(TransformSystems::Propagate));
    }
}

/// The player's guns wear what the one in hand has fitted.
fn follow_inventory(inv: Res<crate::items::Inventory>, mut kits: Query<&mut GunKit, With<PlayerGun>>) {
    let Some(it) = inv.hand_item() else { return };
    for mut k in &mut kits {
        if k.gun == it.id && k.mods != it.mods {
            k.mods = it.mods.clone();
        }
    }
}

#[allow(clippy::type_complexity)]
fn dress_guns(
    mut commands: Commands,
    art: Res<PartArt>,
    kits: Query<(Entity, Ref<GunKit>, Has<Dressed>, Has<PlayerGun>)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    mut nodes: Query<(&Name, &mut Visibility, &mut Transform), Without<Fitted>>,
    fitted: Query<(), With<Fitted>>,
) {
    if art.parts.is_empty() {
        return;
    }
    for (root, kit, dressed, mine) in &kits {
        if dressed && !kit.is_changed() {
            continue;
        }
        let mods = &kit.mods;
        // The gun file's own parts: show, hide or stretch them. (The P38 has none: it's built
        // from code and there from the start.)
        let mut found = kit.gun == Pistol;
        let long = long_mag(kit.gun, mods);
        for d in children.iter_descendants(root) {
            let inside = parents.get(d).ok().and_then(|p| nodes.get(p.parent()).ok()).map(|(n, ..)| n.as_str().to_string());
            let Ok((name, mut vis, mut tr)) = nodes.get_mut(d) else { continue };
            let name = name.as_str();
            found = true;
            let mut shown = true;
            if kit.gun == Rifle {
                if let Some((slot, opt)) = name.split('.').next().and_then(|k| k.split_once('/')) {
                    shown = kit_shows(slot, opt, mods);
                }
            } else if kit.gun == Slr {
                // Both patterns of furniture and both magazines are in the one file.
                let has = |p| mods.contains(&p);
                shown = match name.split('.').next().unwrap_or(name) {
                    "furniture/wood" => !has(BlackFurniture),
                    "furniture/black" => has(BlackFurniture),
                    "Magazine_20" => !has(SlrMag30),
                    "Magazine_30" => has(SlrMag30),
                    _ => true,
                };
            } else if armoury::find(kit.gun).is_some() {
                shown = still_on(name, mods);
            } else {
                // (The late Russian ones come apart into a great many pieces.)
                let has = |list: &[ItemId]| any_like(mods, list);
                shown = match name {
                    n if n.starts_with("Forend") => !has(AK_GUARDS),
                    n if n.starts_with("Barrel1_") && matches!(kit.gun, Ak74m | Rpk74) => !has(FOR_545),
                    n if n.starts_with("Handle_low") || n.starts_with("pistol grip") => !has(AK_GRIPS),
                    n if n.starts_with("Stock") || n.starts_with("folding stock") => !has(AK_STOCKS),
                    _ => true,
                };
            }
            vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
            // The node and the mesh under it can share a name; only the outer one moves.
            if ["mag/steel", "Magazine_", "magazine_"].iter().any(|m| name.starts_with(m) && !inside.as_ref().is_some_and(|i| i.starts_with(m))) {
                let want = match long {
                    Some((node, about, by)) if name.starts_with(node) => Transform::from_translation(about - about * by).with_scale(by),
                    _ => Transform::IDENTITY,
                };
                tr.set_if_neq(want);
            }
        }
        // The scene spawns a few frames after the kit; keep trying until its parts exist.
        if !found {
            continue;
        }
        for c in children.iter_descendants(root).filter(|c| fitted.contains(*c)) {
            commands.entity(c).despawn();
        }
        if optic(mods).is_none() {
            for (name, at) in flips(kit.gun) {
                for (mesh, mat) in art.pieces(name) {
                    commands.entity(root).with_child((Fitted(kit.gun), Transform::from_translation(*at).with_scale(Vec3::new(0.9, 0.85, 0.9)), Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
                }
            }
        }
        for &part in mods {
            let Some(at) = place(kit.gun, part) else { continue };
            // A part of its own for this gun, or the common one.
            let name = format!("{part:?}");
            let Some(pieces) = art.parts.get(&format!("{name}@{:?}", kit.gun)).or_else(|| art.parts.get(&name)) else { continue };
            commands.entity(root).with_children(|c| {
                let lit = |p: &mut ChildSpawnerCommands, m: &Handle<Mesh>| {
                    let mut e = p.spawn((Mesh3d(m.clone()), MeshMaterial3d(art.dot.1.clone()), Transform::from_translation(window(part).0), NotShadowCaster));
                    if mine {
                        e.insert((Reticle(part), Visibility::Hidden));
                    }
                };
                c.spawn((Fitted(part), at, Visibility::Inherited)).with_children(|p| {
                    if mods::beam(part).0 && mine {
                        p.spawn(crate::optics::lamp());
                    }
                    for (mesh, mat) in pieces {
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
                    }
                    if matches!(part, RedDot | HoloSight | MicroDot) {
                        let (shape, black) = &art.lining;
                        p.spawn((Mesh3d(shape[match part { HoloSight => 1, MicroDot => 2, _ => 0 }].clone()), MeshMaterial3d(black.clone()), NotShadowCaster));
                    }
                    if part == HoloSight {
                        for m in &art.ring {
                            lit(p, m);
                        }
                    }
                    if is_dot(part) && part != HoloSight {
                        lit(p, &art.dot.0);
                    }
                });
            });
        }
        commands.entity(root).insert(Dressed);
    }
}

/// Where a view model's muzzle is with nothing on it.
#[derive(Component)]
pub struct MuzzleHome(pub Vec3);

/// The flash and the bullets leave from the end of whatever is on the barrel.
fn move_muzzles(kits: Query<(&GunKit, &ChildOf), (With<PlayerGun>, Changed<GunKit>)>, mut muzzles: Query<(&MuzzleHome, &mut Transform, &ChildOf)>) {
    for (kit, model) in &kits {
        for (home, mut t, m) in &mut muzzles {
            if m.parent() == model.parent() {
                t.translation = home.0 + Vec3::Z * muzzle_shift(kit.gun, &kit.mods);
            }
        }
    }
}

/// Meshes that spawn from a scene under the first-person view root cast no shadows, like the
/// rest of the view model (they float in front of the camera, not on a body).
fn no_view_shadows(mut commands: Commands, roots: Query<Entity, With<ViewRoot>>, children: Query<&Children>, meshes: Query<(), (With<Mesh3d>, Without<NotShadowCaster>)>) {
    for root in &roots {
        for e in children.iter_descendants(root) {
            if meshes.contains(e) {
                commands.entity(e).insert(NotShadowCaster);
            }
        }
    }
}

fn show_arms(bench: Res<crate::bench::Bench>, hands: Res<Hands>, kits: Query<Ref<GunKit>, With<PlayerGun>>, mut arms: Query<(&mut Visibility, Option<&KitArms>), With<ViewArms>>) {
    let kit = kits.iter().find(|k| k.gun == Rifle);
    if !bench.is_changed() && !hands.is_changed() && !kit.as_ref().is_some_and(|k| k.is_changed()) {
        return;
    }
    let holding = match &kit {
        Some(k) if kit_shows("foregrip", "rk1", &k.mods) => KitArms::Foregrip,
        Some(k) if kit_shows("handguard", "lider", &k.mods) => KitArms::Rail,
        _ => KitArms::Wood,
    };
    // Out of sight while the gun is on the bench, or an eye is up to a magnifying sight.
    let away = bench.open || hands.scoped();
    for (mut v, variant) in &mut arms {
        let shown = !away && match variant {
            Some(k @ (KitArms::Open | KitArms::Fist)) => (*k == KitArms::Fist) == hands.fist.is_some(),
            Some(k) => *k == holding,
            None => true,
        };
        v.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{GUNS, PARTS};

    #[test]
    fn parts_go_on_and_come_off() {
        let mut ak = Item::loaded(Rifle, 30);
        assert!(attach(&mut ak, Suppressor545).is_err(), "wrong calibre");
        assert!(attach(&mut ak, RedDot).is_err(), "nothing to stand on");
        assert!(attach(&mut ak, SideRail).unwrap().is_empty());
        assert!(attach(&mut ak, RedDot).unwrap().is_empty());
        // A second sight swaps the first off.
        let off = attach(&mut ak, PrismSight).unwrap();
        assert_eq!(off.iter().map(|i| i.id).collect::<Vec<_>>(), [RedDot]);
        // Taking the rail off brings the sight with it.
        let off: Vec<_> = detach(&mut ak, SideRail).iter().map(|i| i.id).collect();
        assert_eq!(off, [SideRail, PrismSight]);
        assert!(ak.mods.is_empty());
        // A smaller magazine hands back the rounds that don't fit.
        attach(&mut ak, Mag762x45).unwrap();
        ak.loaded = 45;
        let off = detach(&mut ak, Mag762x45);
        assert_eq!((ak.loaded, off[1].id, off[1].count), (31, Ammo762, 14));
    }

    #[test]
    fn every_part_fits_something_and_shows() {
        for p in PARTS.into_iter().chain(crate::kit::parts()) {
            assert!(GUNS.iter().any(|g| takes(*g, p)), "{p:?} fits nothing");
        }
        for g in GUNS {
            for s in slots(g) {
                for &p in s.takes {
                    let kit = g == Rifle && matches!(p, RailHandguard | Foregrip | SideRail | RubberGrip | FoldingStock | PolymerMag) || g == Slr && matches!(p, BlackFurniture | SlrMag30);
                    assert!(kit || unseen(p) || armoury::find(g).is_some_and(|g| g.mags.contains(&p)) || long_mag(g, &[p]).is_some() || place(g, p).is_some(), "{p:?} on {g:?} isn't drawn");
                }
            }
        }
        let mut rng = rand::rng();
        for _ in 0..200 {
            for g in GUNS {
                let mut it = Item::new(g, 1);
                it.mods = random_parts(g, 0.5, &mut rng);
                for (i, s) in slots(g).iter().enumerate() {
                    assert!(in_slot(&it, i).is_none() || s.needs.is_none_or(|n| it.mods.contains(&n)));
                }
            }
        }
    }

    #[test]
    fn builds_use_what_you_have() {
        let mut gun = Item::new(Ak74m, 1);
        gun.mods = vec![Mag545x45, WeaponLight];
        // Nothing in your bags: only what's on it, and the magazine stays.
        assert!(suggest(&gun, Goal::Quiet, |_| false).contains(&Mag545x45));
        assert_eq!(suggest(&gun, Goal::Bare, |_| true), [Mag545x45]);
        let all = |g| suggest(&gun, g, |_| true);
        assert!(any_like(&all(Goal::Quiet), &[Suppressor545]), "{:?}", all(Goal::Quiet));
        assert!(any_like(&all(Goal::Long), &[HuntingScope, LongScope, CompactScope]) && all(Goal::Long).contains(&SideRail), "{:?}", all(Goal::Long));
        assert!(any_like(&all(Goal::Close), &[LaserSight, WeaponLight]) && any_like(&all(Goal::Close), &[StubbyGrip, HandStop]) && !any_like(&all(Goal::Close), &[LongScope]), "{:?}", all(Goal::Close));
        // Whatever it comes up with goes on, in the order it's given.
        for g in GUNS {
            for goal in Goal::ALL {
                let mut it = Item::new(g, 1);
                for p in suggest(&it.clone(), goal, |_| true) {
                    attach(&mut it, p).unwrap();
                }
            }
        }
        // A sight with nothing to stand on isn't offered.
        assert!(!suggest(&Item::new(Ak74m, 1), Goal::Long, |p| p == LongScope).contains(&LongScope));
    }

    /// However the gun's been knocked about, the mark is on what the next round will hit.
    #[test]
    fn the_dot_is_where_the_rounds_go() {
        for sight in [RedDot, HoloSight, MicroDot] {
            let at = Transform::from_translation(Vec3::new(0.0, 0.0, -eye_relief(sight)) - Vec3::Y * window(sight).0.y);
            let (p, big) = mark(sight, at.to_matrix(), Vec3::NEG_Z).unwrap();
            assert!(p.distance(window(sight).0) < 1e-5 && (big - 1.0).abs() < 1e-3, "{sight:?}: {p} {big}");
            for (shift, point) in [(Vec3::new(0.004, -0.003, 0.02), Vec2::new(0.01, 0.0)), (Vec3::new(-0.006, 0.004, -0.01), Vec2::new(-0.02, 0.01))] {
                let turn = Quat::from_rotation_y(point.x) * Quat::from_rotation_x(point.y);
                let aim = turn * Vec3::NEG_Z;
                let from = Transform::from_rotation(turn) * Transform { translation: at.translation + shift, rotation: Quat::from_rotation_z(0.05), ..default() };
                let (p, _) = mark(sight, from.to_matrix(), aim).unwrap();
                assert!(from.transform_point(p).normalize().dot(aim) > 0.999999);
            }
            // Held down by your side there's nothing in it.
            assert!(mark(sight, Transform::from_xyz(0.13, -0.11, -0.32).to_matrix(), Vec3::NEG_Z).is_none());
        }
    }

    #[test]
    fn suppressors_are_quiet_and_brakes_are_not() {
        let quiet = Item { mods: vec![Suppressor762], ..Item::new(Rifle, 1) };
        let braked = Item { mods: vec![MuzzleBrake], ..Item::new(Rifle, 1) };
        let (q, b, stock) = (crate::weapons::stats_of(&quiet).unwrap(), crate::weapons::stats_of(&braked).unwrap(), crate::weapons::stats_of(&Item::new(Rifle, 1)).unwrap());
        assert!(q.loud < 50.0 && b.loud > stock.loud && b.rise < q.rise && q.rise < stock.rise);
        assert!(muzzle_shift(Rifle, &quiet.mods) < -0.15);
    }
}
