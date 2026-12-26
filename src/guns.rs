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

use crate::{items::{Item, ItemId}, weapons::{Hands, ViewRoot}};
use bevy::{gltf::{Gltf, GltfMesh, GltfNode}, light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use rand::Rng;

pub const AK_KIT: &str = "guns/ak_kit.glb";
const ATTACHMENTS: &str = "guns/attachments.glb";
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
const SIGHTS: &[ItemId] = &[RedDot, HoloSight, PrismSight, LongScope];
/// Where there's an iron sight in the way of a long one's eyepiece.
const SHORT_SIGHTS: &[ItemId] = &[RedDot, HoloSight, PrismSight];

const AKM: &[PartSlot] = &[
    slot("Muzzle", "Slant compensator", &[Suppressor762, MuzzleBrake]),
    slot("Handguard", "Wooden handguard", &[RailHandguard]),
    slot_on("Foregrip", "None", &[Foregrip], RailHandguard),
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
    slot("Pistol grip", "Bakelite grip", &[RubberGrip]),
    slot("Stock", "Wooden stock", &[FoldingStock]),
    slot("Magazine", "30-round steel", &[PolymerMag, Mag762x45]),
    slot("Tactical", "None", TACTICAL),
];
const AK74M: &[PartSlot] = &[
    slot("Muzzle", "Muzzle brake", &[Suppressor545]),
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
    slot("Underbarrel", "None", &[HandStop, Bipod]),
    slot("Magazine", "30-round polymer", &[Mag545x45]),
    slot("Tactical", "None", TACTICAL),
];
const AKS74U: &[PartSlot] = &[
    slot("Muzzle", "Flash hider", &[Suppressor545]),
    slot("Magazine", "30-round", &[Mag545x45]),
    slot("Tactical", "None", TACTICAL),
];
const VSS: &[PartSlot] = &[
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
    slot("Magazine", "10-round", &[VssMag20]),
    slot("Tactical", "None", TACTICAL),
];
const SLR: &[PartSlot] = &[
    slot("Muzzle", "Flash hider", &[Suppressor762]),
    slot("Mount", "Pressed top cover", &[RailCover]),
    slot_on("Sight", "Iron sights", SIGHTS, RailCover),
    slot("Furniture", "Walnut", &[BlackFurniture]),
    slot("Underbarrel", "None", &[Bipod]),
    slot("Magazine", "20-round", &[SlrMag30]),
    slot("Tactical", "None", TACTICAL),
];
const MR133: &[PartSlot] = &[
    slot("Muzzle", "Cylinder bore", &[Choke]),
    slot("Sight", "Bead", &[RedDot]),
    slot("Tube", "6-shell tube", &[ShellTube]),
    slot("Tactical", "None", TACTICAL),
];
const RPK: &[PartSlot] = &[
    slot("Muzzle", "Muzzle brake", &[Suppressor545]),
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
    slot("Underbarrel", "Its own bipod", &[HandStop]),
    slot("Tactical", "None", TACTICAL),
];
const SAIGA: &[PartSlot] = &[
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SHORT_SIGHTS, SideRail),
    slot("Underbarrel", "None", &[HandStop]),
    slot("Tactical", "None", TACTICAL),
];
const VITYAZ: &[PartSlot] = &[
    slot("Muzzle", "Muzzle nut", &[SuppressorPistol]),
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SHORT_SIGHTS, SideRail),
    slot("Underbarrel", "None", &[HandStop]),
    slot("Tactical", "None", TACTICAL),
];
const M4A1: &[PartSlot] = &[
    slot("Muzzle", "Flash hider", &[Suppressor545, Brake556]),
    slot("Sight", "Iron sights", SIGHTS),
    slot("Underbarrel", "None", &[HandStop, Bipod]),
    slot("Tactical", "None", TACTICAL),
];
const L85A2: &[PartSlot] = &[
    slot("Muzzle", "Flash hider", &[Suppressor545, Brake556]),
    slot("Mount", "Carrying handle", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
    slot("Underbarrel", "None", &[HandStop, Bipod]),
    slot("Tactical", "None", TACTICAL),
];
const MP5A3: &[PartSlot] = &[
    slot("Muzzle", "Three lugs", &[SuppressorPistol]),
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Drum sight", SHORT_SIGHTS, SideRail),
    slot("Underbarrel", "None", &[HandStop]),
    slot("Tactical", "None", TACTICAL),
];
const STERLING: &[PartSlot] = &[
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SHORT_SIGHTS, SideRail),
];
const NO4: &[PartSlot] = &[
    slot("Mount", "None", &[SideRail]),
    slot_on("Sight", "Iron sights", SIGHTS, SideRail),
];
const HANDGUN: &[PartSlot] = &[slot("Muzzle", "Bare barrel", &[SuppressorPistol])];

/// The slots on a gun, muzzle first.
pub fn slots(gun: ItemId) -> &'static [PartSlot] {
    match gun {
        Rifle => AKM,
        Ak74m => AK74M,
        Aks74u => AKS74U,
        Vss => VSS,
        Slr => SLR,
        Mr133 => MR133,
        Pistol | Makarov => HANDGUN,
        Rpk74 => RPK,
        Saiga12 => SAIGA,
        Vityaz => VITYAZ,
        M4 => M4A1,
        Mp5 => MP5A3,
        L85 => L85A2,
        Sterling => STERLING,
        No4 => NO4,
        M1911 => HANDGUN,
        Stechkin => HANDGUN,
        _ => &[],
    }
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
    let keep = capacity(it)? + (it.id != Mr133) as u16;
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
        _ => f,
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
    let has = |p| it.mods.contains(&p);
    Some(match it.id {
        Rifle if has(Mag762x45) => 45,
        Ak74m | Aks74u if has(Mag545x45) => 45,
        Vss if has(VssMag20) => 20,
        Slr if has(SlrMag30) => 30,
        Mr133 if has(ShellTube) => stock + 2,
        _ => stock,
    })
}

/// The sight a gun is aimed with, if it isn't the factory one.
pub fn optic(mods: &[ItemId]) -> Option<ItemId> {
    SIGHTS.iter().copied().find(|s| mods.contains(s))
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
    fn go(list: &[PartSlot], on: &mut Vec<ItemId>, goal: Goal, have: &dyn Fn(ItemId) -> bool, best: &mut (f32, Vec<ItemId>)) {
        let Some((s, rest)) = list.split_first() else {
            let score = goal.score(&combined(on));
            if score > best.0 + 1e-4 {
                *best = (score, on.clone());
            }
            return;
        };
        go(rest, on, goal, have, best);
        if is_magazine(s) || s.needs.is_some_and(|n| !on.contains(&n)) {
            return;
        }
        for &p in s.takes.iter().filter(|p| have(**p)) {
            on.push(p);
            go(rest, on, goal, have, best);
            on.pop();
        }
    }
    let mut best = (f32::MIN, Vec::new());
    go(list, &mut Vec::new(), goal, &|p| it.mods.contains(&p) || have(p), &mut best);
    best.1.into_iter().chain(stays).collect()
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
    let placed = s.takes.iter().find_map(|p| place(gun, *p)).filter(|t| t.translation != Vec3::ZERO).map(|t| t.translation);
    let (up, along) = match s.label {
        "Muzzle" => (0.0, -0.03),
        "Sight" => (0.032, 0.0),
        "Underbarrel" => (-0.018, 0.0),
        "Tube" => (0.0, 0.05),
        _ => (0.0, 0.0),
    };
    if let Some(at) = placed {
        return at + Vec3::new(0.0, up, along);
    }
    grip + match s.label {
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
    let at = Transform::from_xyz;
    Some(match (gun, part) {
        (Rifle, Suppressor762) => at(0.0, -0.0515, -0.462),
        (Rifle, MuzzleBrake) => at(0.0, -0.0515, -0.462),
        (Rifle, RedDot | HoloSight | PrismSight | LongScope) => at(-0.005, 0.032, 0.07),
        (Rifle, WeaponLight | LaserSight) => at(-0.013, -0.0495, -0.395),
        (Ak74m, Suppressor545) => at(0.0, 0.035, -0.578),
        (Rpk74, Suppressor545) => at(0.0, 0.035, -0.743),
        (Rpk74, WeaponLight | LaserSight) => at(0.0, 0.035, -0.645),
        (Saiga12, WeaponLight | LaserSight) => at(0.0, 0.035, -0.508),
        (M4, Suppressor545) => at(0.0, 0.037, -0.5335),
        (M4, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.0695, -0.060),
        // Over the flash hider.
        (M4, Brake556) => at(0.0, 0.037, -0.5335).with_scale(Vec3::new(1.08, 1.08, 1.0)),
        (L85, Brake556) => at(0.0, 0.042, -0.3990).with_scale(Vec3::new(1.08, 1.08, 1.0)),
        (M4, Bipod) => at(0.0, 0.037, -0.438),
        (L85, Bipod) => at(0.0, 0.042, -0.318).with_scale(Vec3::new(1.0, 1.0, 0.8)),
        (Slr, Bipod) => at(0.0, 0.030, -0.600),
        (Ak74m, Bipod) => at(0.0, 0.035, -0.536),
        // In the palm of the front hand, against the handguard.
        (M4, HandStop) => at(0.0, 0.0095, -0.335),
        (L85, HandStop) => at(0.0, 0.0042, -0.245),
        (Mp5, HandStop) => at(0.0, 0.0005, -0.265),
        (Ak74m | Rpk74 | Saiga12 | Vityaz, HandStop) => at(0.0, 0.0095, -0.330),
        (L85 | Mp5 | Sterling | No4, SideRail) => Transform::IDENTITY,
        (L85, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.1120, -0.051),
        (Mp5, RedDot | HoloSight | PrismSight) => at(0.0, 0.0640, -0.090),
        (Sterling, RedDot | HoloSight | PrismSight) => at(0.0, 0.0640, -0.085),
        (No4, RedDot | HoloSight | PrismSight | LongScope) => at(0.0, 0.0780, -0.060),
        (M4, WeaponLight | LaserSight) => at(0.0, 0.037, -0.470),
        (L85, Suppressor545) => at(0.0, 0.042, -0.3990),
        (L85, WeaponLight | LaserSight) => at(0.0, 0.042, -0.345),
        (Mp5, SuppressorPistol) => at(0.0, 0.030, -0.3440),
        (Mp5, WeaponLight | LaserSight) => at(0.0, 0.030, -0.330),
        (M1911, SuppressorPistol) => at(0.0, 0.024, -0.1730),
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

/// Height of each sight's line of aim above the rail it stands on.
pub const DOT_AXIS: f32 = 0.0285;
const HOLO_AXIS: f32 = 0.034;
const PRISM_AXIS: f32 = 0.036;

/// Where the eye looks through the sight fitted to a gun, in the gun model's own space.
pub fn sight_line(gun: ItemId, mods: &[ItemId]) -> Option<Vec3> {
    let sight = optic(mods)?;
    let axis = match sight {
        PrismSight | LongScope => PRISM_AXIS,
        HoloSight => HOLO_AXIS,
        _ => DOT_AXIS,
    };
    place(gun, sight).map(|t| t.translation + Vec3::Y * axis)
}

/// How far the muzzle device sticks out past the factory muzzle.
pub fn muzzle_shift(gun: ItemId, mods: &[ItemId]) -> f32 {
    let Some((part, len)) = [(Suppressor762, 0.196), (Suppressor545, 0.18), (SuppressorPistol, 0.132), (MuzzleBrake, 0.069), (Brake556, 0.064), (Choke, 0.05)].into_iter().find(|(p, _)| mods.contains(p)) else { return 0.0 };
    let stock = match gun {
        Rifle => AK_MUZZLE.z,
        Pistol => -0.318,
        g => crate::arsenal::model(crate::weapons::HandKind::from_item(g)).map_or(0.0, |m| m.muzzle.z),
    };
    place(gun, part).map_or(0.0, |t| (t.translation.z - len - stock).min(0.0))
}

/// Which of the AKM kit's own nodes show with these parts on.
fn kit_shows(slot: &str, option: &str, mods: &[ItemId]) -> bool {
    let has = |p| mods.contains(&p);
    match (slot, option) {
        ("base", _) | ("dustcover", _) => true,
        ("muzzle", "slant") => !has(Suppressor762) && !has(MuzzleBrake),
        ("handguard", "wood") => !has(RailHandguard),
        ("handguard", _) => has(RailHandguard),
        ("foregrip", _) => has(Foregrip) && has(RailHandguard),
        ("mount", _) => has(SideRail),
        ("grip", "bakelite") => !has(RubberGrip),
        ("grip", _) => has(RubberGrip),
        ("stock", "wood") => !has(FoldingStock),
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
    match gun {
        Rifle if mods.contains(&Mag762x45) => Some(("mag/steel", Vec3::new(0.0, -0.06, -0.05), stretch)),
        Ak74m if mods.contains(&Mag545x45) => Some(("Magazine_", Vec3::new(0.0, 0.0, -0.13), stretch)),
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

/// Where a weapon light shines from, in the part's own space.
pub const LAMP: Vec3 = Vec3::new(-0.0235, -0.0095, -0.044);

/// attachments.glb once it's loaded: the pieces of each part, by node name.
#[derive(Resource)]
pub struct PartArt {
    file: Handle<Gltf>,
    parts: HashMap<String, Vec<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    dot: (Handle<Mesh>, Handle<StandardMaterial>),
    /// The holographic sight's ring and the dot inside it.
    ring: [Handle<Mesh>; 2],
}

impl PartArt {
    /// The meshes of a part (or a grenade, which are in the same file), by its name in the code.
    pub fn pieces(&self, name: &str) -> &[(Handle<Mesh>, Handle<StandardMaterial>)] {
        self.parts.get(name).map_or(&[], |v| v)
    }
}

fn load_parts(mut commands: Commands, server: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(PartArt {
        file: server.load(ATTACHMENTS),
        parts: default(),
        // The red dot's dot: a disc on the front glass, facing the eye. Emissive isn't scaled by
        // exposure, so this is a display brightness that holds up against a bright sky.
        dot: (
            meshes.add(Circle::new(0.0015).mesh().resolution(24).build()),
            mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(3.2, 0.1, 0.05), perceptual_roughness: 1.0, reflectance: 0.0, ..default() }),
        ),
        ring: [meshes.add(Annulus::new(0.0056, 0.0063).mesh().resolution(48).build()), meshes.add(Circle::new(0.0009).mesh().resolution(20).build())],
    });
}

/// Lightens the finish of the guns that need it, once each file is in.
fn lift_finishes(server: Res<AssetServer>, mut mats: ResMut<Assets<StandardMaterial>>, mut waiting: Local<Option<Vec<(Handle<StandardMaterial>, f32)>>>) {
    let waiting = waiting.get_or_insert_with(|| crate::arsenal::MODELS.iter().map(|m| (server.load(format!("{}#Material0/std", m.path)), m.lift)).collect());
    waiting.retain(|(h, k)| {
        let Some(mut m) = mats.get_mut(h) else { return true };
        let c = m.base_color.to_linear();
        // The late Russian ones are painted black, not polished: they'd be the colour of the sky.
        let painted = *k > 1.7;
        let k = if painted { *k * 0.72 } else { *k };
        m.base_color = if painted { Color::linear_rgb(c.red * k, c.green * k * 0.97, c.blue * k * 0.92) } else { Color::linear_rgb(c.red * k, c.green * k, c.blue * k) };
        if painted {
            m.metallic *= 0.5;
            m.perceptual_roughness *= 1.35;
        }
        false
    });
}

fn index_parts(mut art: ResMut<PartArt>, files: Res<Assets<Gltf>>, nodes: Res<Assets<GltfNode>>, gltf_meshes: Res<Assets<GltfMesh>>, server: Res<AssetServer>) {
    if !art.parts.is_empty() || !server.is_loaded_with_dependencies(art.file.id()) {
        return;
    }
    let Some(file) = files.get(&art.file) else { return };
    let mut parts = HashMap::default();
    for (name, node) in &file.named_nodes {
        let Some(mesh) = nodes.get(node).and_then(|n| n.mesh.as_ref()).and_then(|m| gltf_meshes.get(m)) else { continue };
        let pieces = mesh
            .primitives
            .iter()
            .filter_map(|p| {
                // The loader makes a StandardMaterial next to every glTF one.
                let label = p.material.as_ref()?.path()?.label()?.to_string();
                Some((p.mesh.clone(), server.load(format!("{ATTACHMENTS}#{label}/std"))))
            })
            .collect();
        parts.insert(name.trim_start_matches("part/").to_string(), pieces);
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
}

pub struct GunsPlugin;

impl Plugin for GunsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_parts).add_systems(Update, (lift_finishes, index_parts, follow_inventory, dress_guns, move_muzzles, no_view_shadows, show_arms).chain());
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
            } else if kit.gun == M4 && name == "sight" {
                // The rear sight comes off the rail for anything you look through.
                shown = optic(mods).is_none();
            } else if matches!(kit.gun, Ak74m | Rpk74) && name.starts_with("Barrel1_") {
                // The factory brake comes off for a suppressor.
                shown = !mods.contains(&Suppressor545);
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
        for &part in mods {
            let Some(at) = place(kit.gun, part) else { continue };
            // A part of its own for this gun, or the common one.
            let name = format!("{part:?}");
            let Some(pieces) = art.parts.get(&format!("{name}@{:?}", kit.gun)).or_else(|| art.parts.get(&name)) else { continue };
            commands.entity(root).with_children(|c| {
                c.spawn((Fitted(part), at, Visibility::Inherited)).with_children(|p| {
                    if part == WeaponLight && mine {
                        p.spawn(crate::optics::lamp());
                    }
                    for (mesh, mat) in pieces {
                        p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
                    }
                    if part == HoloSight {
                        for m in &art.ring {
                            p.spawn((Mesh3d(m.clone()), MeshMaterial3d(art.dot.1.clone()), Transform::from_xyz(0.0, HOLO_AXIS, -0.0268), NotShadowCaster));
                        }
                    }
                    if part == RedDot {
                        p.spawn((Mesh3d(art.dot.0.clone()), MeshMaterial3d(art.dot.1.clone()), Transform::from_xyz(0.0, DOT_AXIS, -0.0232), NotShadowCaster));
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
        let shown = !away && variant.is_none_or(|k| *k == holding);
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
        for p in PARTS {
            assert!(GUNS.iter().any(|g| takes(*g, p)), "{p:?} fits nothing");
        }
        for g in GUNS {
            for s in slots(g) {
                for &p in s.takes {
                    let kit = g == Rifle && matches!(p, RailHandguard | Foregrip | SideRail | RubberGrip | FoldingStock | PolymerMag) || g == Slr && matches!(p, BlackFurniture | SlrMag30);
                    assert!(kit || long_mag(g, &[p]).is_some() || place(g, p).is_some(), "{p:?} on {g:?} isn't drawn");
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
        assert!(all(Goal::Quiet).contains(&Suppressor545));
        assert!(all(Goal::Long).contains(&LongScope) && all(Goal::Long).contains(&SideRail) && all(Goal::Long).contains(&Bipod));
        assert!(all(Goal::Close).contains(&LaserSight) && all(Goal::Close).contains(&HandStop) && !all(Goal::Close).contains(&LongScope));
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

    #[test]
    fn suppressors_are_quiet_and_brakes_are_not() {
        let quiet = Item { mods: vec![Suppressor762], ..Item::new(Rifle, 1) };
        let braked = Item { mods: vec![MuzzleBrake], ..Item::new(Rifle, 1) };
        let (q, b, stock) = (crate::weapons::stats_of(&quiet).unwrap(), crate::weapons::stats_of(&braked).unwrap(), crate::weapons::stats_of(&Item::new(Rifle, 1)).unwrap());
        assert!(q.loud < 50.0 && b.loud > stock.loud && b.rise < q.rise && q.rise < stock.rise);
        assert!(muzzle_shift(Rifle, &quiet.mods) < -0.15);
    }
}
