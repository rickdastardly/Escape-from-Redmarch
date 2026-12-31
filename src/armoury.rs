//! The guns cut out of free models by `tools/found_guns.py`: everything the game needs to know
//! about one is a line in `GUNS`. Lengths are metres in "grip space" (arsenal.rs): up from the top
//! of the pistol grip, and forward is negative.
//!
//! What's new to carry with them (their magazines, rounds and parts) is in kit.rs.

use crate::{
    guns::AK_GUARDS,
    arsenal::GunModel,
    gun_anim::{By, Works},
    items::ItemId::{self, *},
    weapons::{BASE, GunStats, HandKind, RIFLE_ZEROS, SMG_ZEROS},
};
use bevy::prelude::*;
use std::{f32::consts::PI, sync::LazyLock};

/// What happens between one shot and the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// It loads itself.
    Itself,
    Bolt,
    Pump,
    /// Two barrels, and that's your lot.
    Break,
}

/// What goes in it, and how.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Feed {
    /// A magazine, from its lowest point at the back to its highest at the front: (up, along).
    Mag { low: (f32, f32), high: (f32, f32) },
    /// Pistols' are inside the grip.
    Grip { low: (f32, f32), high: (f32, f32) },
    /// Pressed into the top with the bolt open, so many at a go, with your hand at (up, along).
    Top { clip: u16, at: (f32, f32) },
    /// Into a tube underneath, or a barrel, one by one.
    Shells { at: (f32, f32) },
}

/// Where there's something to stand a sight on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rail {
    Own(f32, f32),
    /// Only with a rail put on first.
    Add(f32, f32),
    None,
}

/// Which parts from the other guns go on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Ar,
    Ak,
    Other,
}

pub struct Gun {
    pub id: ItemId,
    pub kind: HandKind,
    /// The gun of the older ones it's most like, for whatever isn't said here.
    pub like: HandKind,
    pub file: &'static str,
    pub stats: GunStats,
    pub action: Action,
    pub feed: Feed,
    pub holds: u16,
    pub mag: Option<ItemId>,
    pub rounds: &'static [ItemId],
    /// Its recording, and at what pitch.
    pub sound: (&'static str, f32),
    pub sight: f32,
    /// How far your eye is behind the grip when you're aiming.
    pub eye: f32,
    /// The line of the barrel, and how far along it the muzzle is.
    pub bore: f32,
    pub muzzle: f32,
    pub lift: f32,
    /// The handle that works it, as it lies, which hand goes to it, and how far it runs back.
    pub knob: Vec3,
    pub by: By,
    pub travel: f32,
    /// How much the magazine is rocked in.
    pub rocks: f32,
    /// How far along the empties come out.
    pub port: f32,
    /// Whose arms hold it, and where the left hand goes: under what, and how far along.
    pub arms: &'static str,
    pub fore: (f32, f32),
    // ---- parts
    pub family: Family,
    pub muzzles: &'static [ItemId],
    /// Where they screw on.
    pub thread: f32,
    pub rail: Rail,
    /// Where something can hang under it: how high, how far along.
    pub under: Option<(f32, f32)>,
    /// Where a light clamps round the barrel (or under a pistol's frame).
    pub lamp: Option<f32>,
    pub grips: &'static [ItemId],
    pub stocks: &'static [ItemId],
    /// Where the back of the receiver is.
    pub back: f32,
    pub guards: &'static [ItemId],
    /// Where the front of the receiver is, and how much of the usual length there is room for.
    pub front: (f32, f32),
    /// Its other magazines.
    pub mags: &'static [ItemId],
    /// Works by gas, so there's a valve to turn.
    pub gas: bool,
    /// How often it turns up, against the others.
    pub common: u16,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const fn mag(low: f32, high: f32, front: f32, back: f32) -> Feed {
    Feed::Mag { low: (low, back), high: (high, front) }
}
const fn grip(low: f32, high: f32, front: f32, back: f32) -> Feed {
    Feed::Grip { low: (low, back), high: (high, front) }
}

const FOR_556: &[ItemId] = &[Suppressor545, Brake556, BirdcageHider, ProngHider];
const FOR_545: &[ItemId] = &[Suppressor545, TankBrake, VentedBrake];
const FOR_762: &[ItemId] = &[Suppressor762, MuzzleBrake, TankBrake];
const FOR_LONG: &[ItemId] = &[LongSuppressor, WideSuppressor, VentedBrake];
const FOR_9: &[ItemId] = &[SuppressorPistol];
const AR_GRIPS: &[ItemId] = &[RubberisedGrip, StippledGrip, MouldedGrip];

const RIFLE: GunStats = GunStats { spread_hip: 2.2, ads_fov: 50.0, auto: true, zeros: RIFLE_ZEROS, ..BASE };
const SMG: GunStats = GunStats { barrel: 1.1, spread_hip: 1.6, ads_fov: 55.0, auto: true, loud: 100.0, zeros: SMG_ZEROS, ..BASE };
const SHOT: GunStats = GunStats { spread_hip: 1.4, spread: 0.2, ads_fov: 58.0, pellet_spread: 2.3, loud: 132.0, ..BASE };
const SNIPER: GunStats = GunStats { interval: 1.3, spread_hip: 2.5, spread: 0.02, rise: 2.7, drift: 0.2, wander: 0.5, ads_fov: 46.0, ergo: 42.0, shove: 0.041, flip: 3.1, loud: 145.0, zeros: RIFLE_ZEROS, ..BASE };

const G: Gun = Gun {
    id: Rifle, kind: HandKind::Rifle, like: HandKind::Ak74m, file: "", stats: BASE, action: Action::Itself, feed: Feed::Shells { at: (0.0, 0.0) }, holds: 30, mag: None, rounds: &[], sound: ("weapons/shots/akm", 1.0),
    sight: 0.08, eye: 0.339, bore: 0.05, muzzle: -0.6, lift: 1.35, knob: Vec3::ZERO, by: By::Right, travel: 0.075, rocks: 0.5, port: -0.12, arms: "ak74m", fore: (0.009, -0.327),
    family: Family::Other, muzzles: &[], thread: 0.0, rail: Rail::None, under: None, lamp: None, grips: &[], stocks: &[], back: 0.0, guards: &[], front: (0.0, 1.0), mags: &[], gas: false, common: 5,
};
const P: Gun = Gun { like: HandKind::Makarov, stats: BASE, eye: 0.412, by: By::Over, travel: 0.03, arms: "makarov", fore: (0.0, 0.0), muzzles: FOR_9, holds: 8, sound: ("weapons/shots/pm", 1.0), port: -0.03, ..G };

#[rustfmt::skip]
pub const GUNS: &[Gun] = &[
    // --- the ones there were already, now from better models
    // MrM0lten.
    Gun { id: M4, kind: HandKind::M4, like: HandKind::Aks74u, file: "m4", feed: mag(-0.134, 0.025, -0.161, -0.084), mag: Some(M4Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.045),
        stats: GunStats { interval: 0.075, spread: 0.038, rise: 0.46, drift: 0.08, wander: 0.2, reload: 2.35, ergo: 62.0, shove: 0.014, flip: 0.78, length: 0.80, loud: 128.0, ..RIFLE },
        sight: 0.1035, eye: 0.225, bore: 0.0444, muzzle: -0.534, knob: v(0.0, 0.069, 0.023), by: By::Over, rocks: 0.1, port: -0.108, arms: "aks74u", fore: (0.017, -0.262),
        family: Family::Ar, muzzles: FOR_556, thread: -0.500, rail: Rail::Own(0.0715, -0.050), under: Some((0.017, -0.262)), lamp: Some(-0.420), grips: AR_GRIPS, stocks: &[HeavyStock], back: 0.133, guards: &[QuadHandguard], front: (-0.180, 0.73), gas: true, common: 6, ..G },
    // michaelkarel.
    Gun { id: Mp5, kind: HandKind::Mp5, like: HandKind::Mp5, file: "mp5", feed: mag(-0.158, 0.043, -0.261, -0.144), mag: Some(Mp5Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 0.89),
        stats: GunStats { interval: 0.075, barrel: 1.12, spread_hip: 1.4, spread: 0.075, rise: 0.29, drift: 0.05, wander: 0.15, reload: 2.4, ergo: 80.0, shove: 0.009, flip: 0.55, length: 0.70, ..SMG },
        sight: 0.1454, eye: 0.235, bore: 0.0741, muzzle: -0.435, knob: v(-0.026, 0.113, -0.294), by: By::Left, travel: 0.08, rocks: 0.45, port: -0.142, arms: "mp5", fore: (0.049, -0.290),
        muzzles: FOR_9, thread: -0.392, rail: Rail::Add(0.127, -0.090), under: Some((0.049, -0.300)), lamp: Some(-0.375), common: 7, ..G },
    // 94Zazen: the silenced one.
    Gun { id: Sterling, kind: HandKind::Sterling, like: HandKind::Sterling, file: "sterling", feed: mag(-0.158, 0.037, -0.174, -0.070), holds: 34, mag: Some(SterlingMag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/quiet", 1.05),
        stats: GunStats { interval: 0.115, barrel: 0.86, spread_hip: 1.6, spread: 0.11, rise: 0.31, drift: 0.08, wander: 0.18, reload: 2.35, ergo: 66.0, shove: 0.010, flip: 0.6, length: 0.74, loud: 28.0, ..SMG },
        sight: 0.0667, eye: 0.33, bore: 0.0415, muzzle: -0.490, knob: v(0.025, 0.066, -0.035), travel: 0.075, rocks: 0.1, port: -0.080, arms: "aks74u", fore: (0.000, -0.255),
        rail: Rail::Add(0.0615, -0.090), common: 6, ..G },
    // skaveria.
    Gun { id: No4, kind: HandKind::No4, like: HandKind::No4, file: "no4", action: Action::Bolt, feed: mag(-0.043, 0.044, -0.181, -0.089), holds: 10, mag: Some(No4Mag), rounds: &[Ammo303], sound: ("weapons/shots/l1a1", 0.93),
        stats: GunStats { interval: 1.25, reload: 2.8, ergo: 44.0, length: 1.10, loud: 136.0, spread: 0.022, ..SNIPER },
        sight: 0.0787, bore: 0.052, muzzle: -0.818, knob: v(0.036, 0.018, -0.033), travel: 0.095, port: -0.115, arms: "vss", fore: (0.007, -0.330),
        rail: Rail::Add(0.0685, -0.095), common: 6, ..G },
    // skaveria.
    Gun { id: M1911, kind: HandKind::M1911, like: HandKind::M1911, file: "m1911", feed: grip(-0.098, 0.020, -0.023, 0.044), holds: 7, mag: Some(M1911Mag), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.82),
        stats: GunStats { interval: 0.14, spread: 0.15, rise: 1.75, drift: 0.14, wander: 0.4, reload: 1.75, ergo: 82.0, shove: 0.019, flip: 4.4, ..BASE },
        sight: 0.0369, bore: 0.022, muzzle: -0.158, knob: v(0.0, 0.034, 0.012), travel: 0.038, thread: -0.156, common: 7, ..P },
    // --- pistols
    // white-horse.
    Gun { id: Tt33, kind: HandKind::Made(5), file: "tt33", feed: grip(-0.096, 0.008, -0.017, 0.036), holds: 8, mag: Some(TtMag), rounds: &[Ammo762x25], sound: ("weapons/shots/pm", 1.10),
        stats: GunStats { interval: 0.13, spread: 0.16, rise: 1.30, reload: 1.7, ergo: 86.0, shove: 0.015, flip: 3.5, loud: 100.0, ..BASE },
        sight: 0.0325, bore: 0.020, muzzle: -0.1475, knob: v(0.0, 0.030, 0.020), travel: 0.034, thread: -0.146, common: 9, ..P },
    // hungdo.
    Gun { id: M9, kind: HandKind::Made(6), file: "m9", feed: grip(-0.096, 0.025, -0.021, 0.039), holds: 15, mag: Some(M9Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 1.03),
        stats: GunStats { interval: 0.12, spread: 0.13, rise: 1.18, reload: 1.7, ergo: 88.0, shove: 0.014, flip: 3.2, ..BASE },
        sight: 0.0429, bore: 0.031, muzzle: -0.1625, knob: v(0.0, 0.040, 0.015), travel: 0.036, thread: -0.161, lamp: Some(-0.100), common: 8, ..P },
    // ELIZION.
    Gun { id: Deagle, kind: HandKind::Made(7), file: "deagle", feed: grip(-0.104, 0.022, -0.026, 0.039), holds: 8, mag: Some(DeagleMag), rounds: &[Ammo44], sound: ("weapons/shots/l1a1", 1.18),
        stats: GunStats { interval: 0.2, spread: 0.12, rise: 3.1, drift: 0.2, wander: 0.6, reload: 1.95, ergo: 62.0, shove: 0.034, flip: 7.0, loud: 125.0, ..BASE },
        sight: 0.0507, bore: 0.0297, muzzle: -0.1965, knob: v(0.0, 0.044, 0.030), travel: 0.040, muzzles: &[], rail: Rail::Own(0.0445, -0.095), common: 2, ..P },
    // --- submachine guns
    // kutejnikov.
    Gun { id: Skorpion, kind: HandKind::Made(8), like: HandKind::Vityaz, file: "skorpion", feed: mag(-0.104, 0.034, -0.148, -0.081), holds: 20, mag: Some(SkorpionMag), rounds: &[Ammo9x18], sound: ("weapons/shots/pm", 1.08),
        stats: GunStats { interval: 0.071, spread: 0.16, rise: 0.36, drift: 0.12, wander: 0.3, reload: 1.95, ergo: 86.0, shove: 0.008, flip: 0.7, length: 0.55, loud: 92.0, ..SMG },
        sight: 0.0643, bore: 0.0364, muzzle: -0.238, knob: v(-0.019, 0.045, -0.154), by: By::Left, travel: 0.05, rocks: 0.2, port: -0.110, arms: "mp5", fore: (-0.004, -0.185),
        muzzles: FOR_9, thread: -0.232, common: 8, ..G },
    // warkarma.
    Gun { id: Mp40, kind: HandKind::Made(9), like: HandKind::Sterling, file: "mp40", feed: mag(-0.184, -0.002, -0.306, -0.272), holds: 32, mag: Some(Mp40Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 0.86),
        stats: GunStats { interval: 0.12, spread: 0.12, rise: 0.33, drift: 0.08, wander: 0.18, reload: 2.45, ergo: 68.0, shove: 0.010, flip: 0.65, length: 0.80, ..SMG },
        sight: 0.0928, bore: 0.0549, muzzle: -0.5565, knob: v(-0.025, 0.059, -0.221), by: By::Left, travel: 0.09, rocks: 0.1, port: -0.285, arms: "mp5", fore: (-0.004, -0.215),
        muzzles: FOR_9, thread: -0.545, rail: Rail::Add(0.0765, -0.090), common: 6, ..G },
    // Artem.Goyko.
    Gun { id: Ppsh, kind: HandKind::Made(10), like: HandKind::Vityaz, file: "ppsh", feed: mag(-0.120, 0.037, -0.260, -0.205), holds: 71, mag: Some(PpshDrum), rounds: &[Ammo762x25], sound: ("weapons/shots/ak545", 1.16),
        stats: GunStats { interval: 0.062, spread: 0.14, rise: 0.38, drift: 0.12, wander: 0.28, reload: 3.0, ergo: 56.0, shove: 0.011, flip: 0.75, length: 0.82, loud: 110.0, ..SMG },
        sight: 0.0815, bore: 0.041, muzzle: -0.5615, knob: v(0.037, 0.048, -0.178), travel: 0.08, rocks: 0.1, port: -0.180, arms: "vss", fore: (0.004, -0.300),
        rail: Rail::Add(0.066, -0.070), common: 6, ..G },
    // ImaGeniusMan.
    Gun { id: Ump, kind: HandKind::Made(11), like: HandKind::Mp5, file: "ump", feed: mag(-0.198, 0.054, -0.226, -0.130), holds: 25, mag: Some(UmpMag), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.78),
        stats: GunStats { interval: 0.1, spread: 0.085, rise: 0.42, drift: 0.07, wander: 0.18, reload: 2.35, ergo: 76.0, shove: 0.013, flip: 0.8, length: 0.62, ..SMG },
        sight: 0.1238, eye: 0.24, bore: 0.0569, muzzle: -0.375, knob: v(-0.029, 0.088, -0.295), by: By::Left, travel: 0.08, rocks: 0.1, port: -0.138, arms: "mp5", fore: (0.022, -0.275),
        muzzles: FOR_9, thread: -0.352, rail: Rail::Own(0.117, -0.084), under: Some((0.022, -0.290)), common: 5, ..G },
    // Siedh.
    Gun { id: Mp7, kind: HandKind::Made(12), like: HandKind::Vityaz, file: "mp7", feed: mag(-0.203, -0.033, -0.053, 0.019), holds: 40, mag: Some(Mp7Mag), rounds: &[Ammo46], sound: ("weapons/shots/ak545", 1.20),
        stats: GunStats { interval: 0.063, spread: 0.06, rise: 0.27, drift: 0.05, wander: 0.15, reload: 2.1, ergo: 88.0, shove: 0.007, flip: 0.5, length: 0.55, loud: 105.0, zeros: RIFLE_ZEROS, ..SMG },
        sight: 0.1184, eye: 0.30, bore: 0.047, muzzle: -0.289, knob: v(0.0, 0.070, 0.141), by: By::Over, travel: 0.06, rocks: 0.0, port: -0.050, arms: "rifle_foregrip", fore: (-0.004, -0.194),
        muzzles: FOR_556, thread: -0.262, rail: Rail::Own(0.080, -0.030), common: 2, ..G },
    // Artem.Goyko.
    Gun { id: Thompson, kind: HandKind::Made(13), like: HandKind::Sterling, file: "thompson", feed: mag(-0.111, 0.045, -0.133, -0.091), holds: 50, mag: Some(ThompsonDrum), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.80),
        stats: GunStats { interval: 0.083, spread: 0.12, rise: 0.40, drift: 0.09, wander: 0.2, reload: 3.1, ergo: 48.0, shove: 0.013, flip: 0.75, length: 0.76, ..SMG },
        sight: 0.0763, bore: 0.0483, muzzle: -0.4925, knob: v(0.0, 0.074, 0.013), by: By::Over, travel: 0.07, rocks: 0.0, port: -0.060, arms: "rifle_foregrip", fore: (0.006, -0.270),
        rail: Rail::Add(0.0635, -0.150), common: 5, ..G },
    // frankestudios71.
    Gun { id: Uzi, kind: HandKind::Made(14), like: HandKind::Sterling, file: "uzi", feed: Feed::Mag { low: (-0.141, 0.002), high: (0.000, -0.027) }, holds: 32, mag: Some(UziMag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 0.92),
        stats: GunStats { interval: 0.1, spread: 0.13, rise: 0.33, drift: 0.09, wander: 0.2, reload: 2.0, ergo: 74.0, shove: 0.010, flip: 0.65, length: 0.60, ..SMG },
        sight: 0.0703, bore: 0.0307, muzzle: -0.301, knob: v(0.0, 0.074, -0.114), by: By::Over, travel: 0.07, rocks: 0.0, port: -0.030, arms: "mp5", fore: (0.0, -0.150),
        muzzles: FOR_9, thread: -0.212, common: 7, ..G },
    // kutejnikov.
    Gun { id: Mac10, kind: HandKind::Made(15), like: HandKind::Vityaz, file: "mac11", feed: mag(-0.163, 0.021, -0.028, 0.002), holds: 32, mag: Some(MacMag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 1.10),
        stats: GunStats { interval: 0.052, spread: 0.22, rise: 0.55, drift: 0.2, wander: 0.45, reload: 1.9, ergo: 88.0, shove: 0.010, flip: 1.0, length: 0.50, ..SMG },
        sight: 0.0594, bore: 0.0267, muzzle: -0.162, knob: v(0.0, 0.056, -0.075), by: By::Over, travel: 0.055, rocks: 0.0, port: -0.030, arms: "mp5", fore: (-0.006, -0.100),
        muzzles: FOR_9, thread: -0.150, common: 7, ..G },
    // --- shotguns
    // johanpindeville.
    Gun { id: M870, kind: HandKind::Made(16), like: HandKind::Mr133, file: "m870", action: Action::Pump, feed: Feed::Shells { at: (-0.020, -0.150) }, holds: 7, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 0.97),
        stats: GunStats { interval: 0.80, rise: 3.2, drift: 0.3, wander: 0.7, reload: 0.4, per_shell: 0.52, ergo: 54.0, shove: 0.049, flip: 3.7, length: 0.98, ..SHOT },
        sight: 0.0775, bore: 0.0492, muzzle: -0.725, travel: 0.09, port: -0.165, arms: "mr133", fore: (-0.002, -0.360),
        muzzles: &[Choke], thread: -0.722, rail: Rail::Own(0.081, -0.140), common: 7, ..G },
    // NayoSkumfuk.
    Gun { id: M1014, kind: HandKind::Made(17), like: HandKind::Mr133, file: "m1014", feed: Feed::Shells { at: (-0.020, -0.130) }, holds: 7, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 1.03),
        stats: GunStats { interval: 0.19, rise: 2.8, drift: 0.36, wander: 0.75, reload: 0.4, per_shell: 0.55, ergo: 50.0, shove: 0.043, flip: 3.1, length: 0.93, ..SHOT },
        sight: 0.0798, eye: 0.25, bore: 0.047, muzzle: -0.683, knob: v(0.030, 0.042, -0.195), travel: 0.08, port: -0.165, arms: "aks74u", fore: (-0.001, -0.320),
        muzzles: &[Choke], thread: -0.680, rail: Rail::Own(0.073, -0.145), gas: true, common: 3, ..G },
    // Pepego.
    Gun { id: Coach, kind: HandKind::Made(18), like: HandKind::Mr133, file: "coach", action: Action::Break, feed: Feed::Shells { at: (0.095, -0.095) }, holds: 2, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 0.92),
        stats: GunStats { interval: 0.22, rise: 3.7, drift: 0.3, wander: 0.8, reload: 1.1, per_shell: 0.5, ergo: 58.0, shove: 0.055, flip: 4.3, length: 0.98, pellet_spread: 2.6, ..SHOT },
        sight: 0.081, bore: 0.0566, muzzle: -0.726, port: -0.120, arms: "vss", fore: (0.022, -0.290),
        muzzles: &[Choke], thread: -0.723, common: 9, ..G },
    // --- rifles
    // egorbelous.
    Gun { id: Mosin, kind: HandKind::Made(19), like: HandKind::No4, file: "mosin", action: Action::Bolt, feed: Feed::Top { clip: 5, at: (0.075, -0.110) }, holds: 5, rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 0.90),
        stats: GunStats { reload: 1.3, per_shell: 1.3, length: 1.0, ..SNIPER },
        sight: 0.0737, bore: 0.0445, muzzle: -0.725, knob: v(0.056, 0.044, -0.125), travel: 0.09, port: -0.110, arms: "vss", fore: (-0.002, -0.340),
        muzzles: FOR_LONG, thread: -0.715, rail: Rail::Add(0.0610, -0.110), common: 9, ..G },
    // rivetech.
    Gun { id: Kar98, kind: HandKind::Made(20), like: HandKind::No4, file: "kar98", action: Action::Bolt, feed: Feed::Top { clip: 5, at: (0.088, -0.100) }, holds: 5, rounds: &[Ammo792], sound: ("weapons/shots/l1a1", 0.95),
        stats: GunStats { reload: 1.3, per_shell: 1.25, spread: 0.019, length: 1.08, ..SNIPER },
        sight: 0.0777, bore: 0.0565, muzzle: -0.816, knob: v(0.038, 0.028, -0.069), travel: 0.09, port: -0.130, arms: "vss", fore: (0.022, -0.350),
        rail: Rail::Add(0.0705, -0.125), common: 5, ..G },
    // jeandiz.
    Gun { id: Sv98, kind: HandKind::Made(21), like: HandKind::No4, file: "sv98", action: Action::Bolt, feed: mag(-0.079, 0.015, -0.189, -0.074), holds: 10, mag: Some(Sv98Mag), rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 0.96),
        stats: GunStats { interval: 1.2, spread: 0.013, rise: 2.4, reload: 2.7, ergo: 34.0, length: 1.16, ..SNIPER },
        sight: 0.0876, bore: 0.0538, muzzle: -0.900, knob: v(0.028, 0.023, -0.048), travel: 0.10, port: -0.125, arms: "vss", fore: (0.002, -0.340),
        muzzles: FOR_LONG, thread: -0.880, rail: Rail::Own(0.063, -0.095), common: 2, ..G },
    // jeandiz.
    Gun { id: Sks, kind: HandKind::Made(22), like: HandKind::Slr, file: "sks", feed: Feed::Top { clip: 10, at: (0.080, -0.170) }, holds: 10, rounds: &[Ammo762, Ammo762Ap], sound: ("weapons/shots/akm", 1.03),
        stats: GunStats { interval: 0.13, spread: 0.045, rise: 1.10, drift: 0.16, wander: 0.3, reload: 1.1, per_shell: 1.3, ergo: 52.0, shove: 0.025, flip: 1.6, length: 1.0, loud: 130.0, auto: false, ..RIFLE },
        sight: 0.078, bore: 0.0356, muzzle: -0.750, knob: v(0.022, 0.058, -0.236), travel: 0.08, port: -0.185, arms: "vss", fore: (0.001, -0.350),
        muzzles: FOR_762, thread: -0.735, rail: Rail::Add(0.0645, -0.110), gas: true, common: 10, ..G },
    // Sky_Hunter.
    Gun { id: Garand, kind: HandKind::Made(23), like: HandKind::Slr, file: "garand", feed: Feed::Top { clip: 8, at: (0.085, -0.150) }, holds: 8, rounds: &[Ammo3006], sound: ("weapons/shots/l1a1", 0.98),
        stats: GunStats { interval: 0.15, spread: 0.034, rise: 1.75, drift: 0.2, wander: 0.4, reload: 1.0, per_shell: 1.5, ergo: 44.0, shove: 0.034, flip: 2.3, length: 1.07, loud: 145.0, auto: false, ..RIFLE },
        sight: 0.088, eye: 0.24, bore: 0.0602, muzzle: -0.821, knob: v(0.039, 0.058, -0.183), travel: 0.09, port: -0.160, arms: "vss", fore: (0.013, -0.340),
        gas: true, common: 5, ..G },
    // dmovwge.
    Gun { id: M14, kind: HandKind::Made(24), like: HandKind::Slr, file: "m14", feed: mag(-0.088, 0.044, -0.217, -0.133), holds: 20, mag: Some(M14Mag), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 1.03),
        stats: GunStats { interval: 0.0857, spread: 0.032, rise: 1.45, drift: 0.24, wander: 0.4, reload: 2.8, ergo: 42.0, shove: 0.032, flip: 2.1, length: 1.06, loud: 146.0, ..RIFLE },
        sight: 0.0979, eye: 0.24, bore: 0.0638, muzzle: -0.808, knob: v(0.049, 0.063, -0.194), travel: 0.09, port: -0.170, arms: "vss", fore: (0.017, -0.345),
        muzzles: FOR_LONG, thread: -0.795, gas: true, common: 3, ..G },
    // WillyG99.
    Gun { id: Svd, kind: HandKind::Made(25), like: HandKind::Slr, file: "svd", feed: mag(-0.089, 0.038, -0.219, -0.135), holds: 10, mag: Some(SvdMag), rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 1.06),
        stats: GunStats { interval: 0.16, spread: 0.022, rise: 1.85, drift: 0.22, wander: 0.4, reload: 2.8, ergo: 40.0, shove: 0.036, flip: 2.4, length: 1.10, loud: 148.0, auto: false, ..RIFLE },
        sight: 0.0952, bore: 0.0457, muzzle: -0.8513, knob: v(0.023, 0.039, -0.232), travel: 0.09, rocks: 0.9, port: -0.180, arms: "vss", fore: (0.015, -0.345),
        muzzles: FOR_LONG, thread: -0.760, rail: Rail::Add(0.0655, -0.080), gas: true, common: 3, ..G },
    // lightningocelot.
    Gun { id: Aug, kind: HandKind::Made(26), like: HandKind::L85, file: "aug", feed: mag(-0.159, 0.040, 0.082, 0.193), mag: Some(AugMag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.02),
        stats: GunStats { interval: 0.088, spread: 0.034, rise: 0.42, drift: 0.06, wander: 0.18, reload: 2.6, ergo: 66.0, shove: 0.013, flip: 0.7, length: 0.70, loud: 128.0, ..RIFLE },
        sight: 0.134, eye: 0.225, bore: 0.0476, muzzle: -0.408, knob: v(-0.048, 0.071, -0.172), by: By::Left, rocks: 0.2, port: 0.110, arms: "rifle_foregrip", fore: (0.022, -0.214),
        muzzles: FOR_556, thread: -0.3454, rail: Rail::Own(0.093, -0.070), gas: true, common: 3, ..G },
    // Frostoise.
    Gun { id: Famas, kind: HandKind::Made(27), like: HandKind::L85, file: "famas", feed: mag(-0.138, 0.005, 0.115, 0.178), holds: 25, mag: Some(FamasMag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.07),
        stats: GunStats { interval: 0.063, spread: 0.04, rise: 0.45, drift: 0.08, wander: 0.22, reload: 2.6, ergo: 62.0, shove: 0.014, flip: 0.8, length: 0.70, loud: 130.0, ..RIFLE },
        sight: 0.129, eye: 0.26, bore: 0.0358, muzzle: -0.4185, knob: v(0.0, 0.084, -0.200), by: By::Over, rocks: 0.2, port: 0.105, arms: "aks74u", fore: (0.003, -0.240),
        muzzles: FOR_556, thread: -0.385, rail: Rail::Add(0.1365, -0.010), gas: true, common: 3, ..G },
    // r4m.
    Gun { id: Hk416, kind: HandKind::Made(28), like: HandKind::Ak74m, file: "hk416", feed: mag(-0.139, 0.040, -0.171, -0.084), mag: Some(M4Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.0),
        stats: GunStats { interval: 0.0706, spread: 0.033, rise: 0.43, drift: 0.07, wander: 0.18, reload: 2.35, ergo: 60.0, shove: 0.014, flip: 0.74, length: 0.84, loud: 128.0, ..RIFLE },
        sight: 0.1172, eye: 0.225, bore: 0.0498, muzzle: -0.582, knob: v(0.0, 0.070, 0.020), by: By::Over, rocks: 0.1, port: -0.108, arms: "ak74m", fore: (0.014, -0.300),
        family: Family::Ar, muzzles: FOR_556, thread: -0.5174, rail: Rail::Own(0.085, -0.055), under: Some((0.014, -0.300)), lamp: Some(-0.480), grips: AR_GRIPS, stocks: &[CarbineStock], back: 0.132, guards: &[QuadHandguard], front: (-0.162, 1.0), gas: true, common: 2, ..G },
    // jeandiz.
    Gun { id: M16, kind: HandKind::Made(29), like: HandKind::Ak74m, file: "m16", feed: mag(-0.120, 0.020, -0.161, -0.093), mag: Some(M4Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 0.97),
        stats: GunStats { interval: 0.075, barrel: 1.04, spread: 0.03, rise: 0.42, drift: 0.07, wander: 0.18, reload: 2.4, ergo: 54.0, shove: 0.014, flip: 0.72, length: 0.90, loud: 128.0, ..RIFLE },
        sight: 0.1247, eye: 0.225, bore: 0.0522, muzzle: -0.621, knob: v(0.0, 0.078, 0.026), by: By::Over, rocks: 0.1, port: -0.128, arms: "ak74m", fore: (0.018, -0.310),
        family: Family::Ar, muzzles: FOR_556, thread: -0.585, rail: Rail::Own(0.086, -0.070), under: Some((0.018, -0.300)), lamp: Some(-0.510), grips: AR_GRIPS, guards: &[SlimHandguard], front: (-0.195, 0.83), gas: true, common: 4, ..G },
    // rwroclav.
    Gun { id: Ak15, kind: HandKind::Made(30), like: HandKind::Rifle, file: "ak12", feed: mag(-0.174, 0.014, -0.252, -0.100), mag: Some(MagAkm), mags: &[PolymerMag, Mag762x45], rounds: &[Ammo762, Ammo762Ap], sound: ("weapons/shots/akm", 1.04),
        stats: GunStats { interval: 0.0857, spread: 0.05, rise: 0.70, drift: 0.13, wander: 0.24, reload: 2.6, ergo: 56.0, shove: 0.022, flip: 1.15, length: 0.92, loud: 130.0, ..RIFLE },
        sight: 0.0969, bore: 0.0437, muzzle: -0.674, knob: v(0.044, 0.050, -0.193), rocks: 1.0, port: -0.165, arms: "ak74m", fore: (0.017, -0.385),
        family: Family::Ak, muzzles: FOR_762, thread: -0.6078, rail: Rail::Own(0.085, -0.080), lamp: Some(-0.530), grips: &[ScaledGrip], stocks: &[RailStock], back: 0.086, gas: true, common: 4, ..G },
    // jeandiz.
    Gun { id: Ak104, kind: HandKind::Made(31), like: HandKind::Aks74u, file: "ak105", feed: mag(-0.192, 0.037, -0.272, -0.096), mag: Some(MagAkm), mags: &[PolymerMag, Mag762x45], rounds: &[Ammo762, Ammo762Ap], sound: ("weapons/shots/akm", 1.08),
        stats: GunStats { interval: 0.1, barrel: 0.94, spread: 0.065, rise: 0.78, drift: 0.15, wander: 0.27, reload: 2.5, ergo: 64.0, shove: 0.024, flip: 1.3, length: 0.80, loud: 134.0, ..RIFLE },
        sight: 0.0867, bore: 0.0357, muzzle: -0.553, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.008, -0.310), lift: 1.0,
        family: Family::Ak, muzzles: FOR_762, thread: -0.4868, rail: Rail::Own(0.083, -0.060), under: Some((0.008, -0.310)), lamp: Some(-0.440), grips: &[ErgoGrip], stocks: &[CollapsingStock], back: 0.042, gas: true, common: 5, ..G },
    // --- machine guns
    // skaf13.
    Gun { id: M249, kind: HandKind::Made(32), like: HandKind::Rpk74, file: "m249", feed: mag(-0.150, 0.035, -0.190, -0.085), holds: 100, mag: Some(M249Box), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 0.94),
        stats: GunStats { interval: 0.075, barrel: 1.02, spread_hip: 3.1, spread: 0.045, rise: 0.36, drift: 0.09, wander: 0.18, reload: 4.6, ergo: 22.0, shove: 0.013, flip: 0.6, length: 0.90, loud: 138.0, ..RIFLE },
        sight: 0.155, eye: 0.27, bore: 0.0902, muzzle: -0.651, knob: v(0.045, 0.080, -0.150), travel: 0.09, rocks: 0.0, port: -0.110, arms: "ak74m", fore: (0.020, -0.320),
        muzzles: FOR_556, thread: -0.620, rail: Rail::Own(0.145, -0.020), gas: true, common: 1, ..G },
    // vipinsanil4.
    Gun { id: Mg3, kind: HandKind::Made(33), like: HandKind::Rpk74, file: "mg3", feed: mag(-0.112, 0.067, -0.192, -0.093), holds: 50, mag: Some(Mg3Drum), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 1.10),
        stats: GunStats { interval: 0.052, spread_hip: 3.4, spread: 0.055, rise: 0.62, drift: 0.16, wander: 0.3, reload: 4.4, ergo: 16.0, shove: 0.022, flip: 1.1, length: 1.12, loud: 150.0, ..RIFLE },
        sight: 0.152, bore: 0.0856, muzzle: -0.8595, knob: v(0.079, 0.040, -0.077), travel: 0.10, rocks: 0.0, port: -0.150, arms: "ak74m", fore: (0.027, -0.330),
        rail: Rail::Add(0.1200, -0.080), common: 1, ..G },
    // --- out of the ones above, by tools/more_guns.py
    Gun { id: Ak74, kind: HandKind::Made(34), file: "ak74", feed: mag(-0.176, 0.033, -0.225, -0.093), mag: Some(Mag545x30), mags: &[Mag545x45], rounds: &[Ammo545, Ammo545Ap], sound: ("weapons/shots/ak545", 0.985),
        stats: GunStats { interval: 0.092, spread: 0.050, rise: 0.50, drift: 0.10, wander: 0.20, reload: 2.65, ergo: 51.0, shove: 0.015, flip: 0.82, length: 0.9, loud: 125.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.6525,
        muzzles: FOR_545, thread: -0.578, under: Some((0.0095, -0.330)), lamp: Some(-0.508), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock, RailStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 8, ..G },
    Gun { id: Ak101, kind: HandKind::Made(35), file: "ak101", feed: mag(-0.164, 0.033, -0.205, -0.093), mag: Some(Ak101Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.025),
        stats: GunStats { interval: 0.092, spread: 0.043, rise: 0.47, drift: 0.09, wander: 0.18, reload: 2.6, ergo: 54.0, shove: 0.015, flip: 0.80, length: 0.9, loud: 127.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.6525,
        muzzles: FOR_556, thread: -0.566, under: Some((0.0095, -0.330)), lamp: Some(-0.508), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock, RailStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 4, ..G },
    Gun { id: Ak103, kind: HandKind::Made(36), file: "ak103", feed: mag(-0.192, 0.037, -0.272, -0.096), mag: Some(MagAkm), mags: &[PolymerMag, Mag762x45], rounds: &[Ammo762, Ammo762Ap], sound: ("weapons/shots/akm", 1.02),
        stats: GunStats { interval: 0.1, spread: 0.055, rise: 0.74, drift: 0.14, wander: 0.24, reload: 2.6, ergo: 53.0, shove: 0.023, flip: 1.22, length: 0.9, loud: 130.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.6525,
        muzzles: FOR_762, thread: -0.578, under: Some((0.0095, -0.330)), lamp: Some(-0.508), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock, RailStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 5, ..G },
    Gun { id: Ak105, kind: HandKind::Made(37), file: "ak105s", feed: mag(-0.176, 0.033, -0.225, -0.093), mag: Some(Mag545x30), mags: &[Mag545x45], rounds: &[Ammo545, Ammo545Ap], sound: ("weapons/shots/ak545", 1.055),
        stats: GunStats { interval: 0.092, barrel: 0.93, spread: 0.060, rise: 0.54, drift: 0.11, wander: 0.22, reload: 2.5, ergo: 63.0, shove: 0.016, flip: 0.92, length: 0.8, loud: 129.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.5425,
        muzzles: FOR_545, thread: -0.468, under: Some((0.0095, -0.330)), lamp: Some(-0.400), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock, RailStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 6, ..G },
    Gun { id: Ak12, kind: HandKind::Made(38), file: "ak12b", feed: mag(-0.176, 0.033, -0.225, -0.093), mag: Some(Mag545x30), mags: &[Mag545x45], rounds: &[Ammo545, Ammo545Ap], sound: ("weapons/shots/ak545", 1.01),
        stats: GunStats { interval: 0.0857, spread: 0.040, rise: 0.44, drift: 0.08, wander: 0.17, reload: 2.5, ergo: 58.0, shove: 0.014, flip: 0.74, length: 0.92, loud: 125.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.0969, bore: 0.0437, muzzle: -0.674, knob: v(0.044, 0.050, -0.193), rocks: 1.0, port: -0.165, arms: "ak74m", fore: (0.017, -0.385),
        family: Family::Ak, muzzles: FOR_545, thread: -0.6078, rail: Rail::Own(0.085, -0.080), under: Some((0.017, -0.330)), lamp: Some(-0.530), grips: &[ScaledGrip], stocks: &[RailStock], back: 0.086, gas: true, common: 3, ..G },
    Gun { id: Rpk, kind: HandKind::Made(39), file: "rpk", feed: mag(-0.250, 0.037, -0.330, -0.096), holds: 45, mag: Some(Mag762x45), mags: &[MagAkm, PolymerMag], rounds: &[Ammo762, Ammo762Ap], sound: ("weapons/shots/akm", 0.94),
        stats: GunStats { interval: 0.1, barrel: 1.05, spread_hip: 3.1, spread: 0.042, rise: 0.52, drift: 0.11, wander: 0.18, reload: 3.4, ads_fov: 48.0, ergo: 28.0, shove: 0.018, flip: 0.85, length: 1.06, loud: 138.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.8175,
        muzzles: FOR_762, thread: -0.743, lamp: Some(-0.645), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock, RailStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 5, ..G },
    Gun { id: Saiga12k, kind: HandKind::Made(40), file: "saiga12k", feed: mag(-0.148, 0.033, -0.205, -0.093), holds: 8, mag: Some(SaigaMag), rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 1.11),
        stats: GunStats { interval: 0.19, spread_hip: 1.6, spread: 0.24, rise: 3.2, drift: 0.46, wander: 0.85, reload: 2.8, ads_fov: 58.0, ergo: 56.0, shove: 0.048, flip: 3.5, pellet_spread: 3.1, length: 0.78, loud: 138.0, ..SHOT },
        like: HandKind::Ak74m, sight: 0.081, bore: 0.035, knob: v(0.035, 0.051, -0.197), rocks: 1.0, port: -0.160, arms: "ak74m", fore: (0.009, -0.327), lift: 1.9, muzzle: -0.545, thread: -0.462, lamp: Some(-0.395), family: Family::Ak, grips: &[ErgoGrip, ScaledGrip], stocks: &[CollapsingStock], back: 0.046, guards: AK_GUARDS, rail: Rail::Add(0.0750, -0.050), gas: true, common: 3, ..G },
    Gun { id: M4Cqb, kind: HandKind::Made(41), file: "m4cqb", feed: mag(-0.134, 0.025, -0.161, -0.084), mag: Some(M4Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.09),
        stats: GunStats { interval: 0.071, barrel: 0.90, spread: 0.052, rise: 0.52, drift: 0.10, wander: 0.23, reload: 2.25, ergo: 72.0, shove: 0.015, flip: 0.88, length: 0.70, loud: 133.0, ..RIFLE },
        like: HandKind::Aks74u, sight: 0.1035, eye: 0.225, bore: 0.0444, muzzle: -0.441, knob: v(0.0, 0.069, 0.023), by: By::Over, rocks: 0.1, port: -0.108, arms: "aks74u", fore: (0.017, -0.262),
        family: Family::Ar, muzzles: FOR_556, thread: -0.407, rail: Rail::Own(0.0715, -0.050), under: Some((0.017, -0.262)), lamp: Some(-0.385), grips: AR_GRIPS, stocks: &[HeavyStock], back: 0.133, guards: &[QuadHandguard], front: (-0.180, 0.73), gas: true, common: 3, ..G },
    Gun { id: M16A2, kind: HandKind::Made(42), file: "m16a2", feed: mag(-0.120, 0.020, -0.161, -0.093), mag: Some(M4Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 0.955),
        stats: GunStats { interval: 0.075, barrel: 1.06, spread: 0.031, rise: 0.40, drift: 0.07, wander: 0.18, reload: 2.4, ergo: 50.0, shove: 0.013, flip: 0.70, length: 1.0, loud: 127.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.1247, eye: 0.225, bore: 0.0522, muzzle: -0.736, knob: v(0.0, 0.078, 0.026), by: By::Over, rocks: 0.1, port: -0.128, arms: "ak74m", fore: (0.021, -0.320),
        family: Family::Ar, muzzles: FOR_556, thread: -0.700, rail: Rail::Own(0.086, -0.070), lamp: Some(-0.620), grips: AR_GRIPS, guards: &[SlimHandguard], front: (-0.195, 1.0), gas: true, common: 6, ..G },
    Gun { id: Hk417, kind: HandKind::Made(43), file: "hk417", feed: mag(-0.130, 0.040, -0.180, -0.080), holds: 20, mag: Some(Hk417Mag), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 1.045),
        stats: GunStats { interval: 0.1, spread: 0.024, rise: 1.12, drift: 0.17, wander: 0.30, reload: 2.6, ergo: 46.0, shove: 0.028, flip: 1.65, length: 0.98, loud: 144.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.1172, eye: 0.225, bore: 0.0498, muzzle: -0.6802, knob: v(0.0, 0.070, 0.020), by: By::Over, rocks: 0.1, port: -0.108, arms: "ak74m", fore: (0.014, -0.320),
        family: Family::Ar, muzzles: FOR_LONG, thread: -0.612, rail: Rail::Own(0.085, -0.055), under: Some((0.014, -0.330)), lamp: Some(-0.560), grips: AR_GRIPS, stocks: &[CarbineStock], back: 0.132, gas: true, common: 1, ..G },
    Gun { id: ThompsonM1, kind: HandKind::Made(44), file: "thompson_m1", feed: mag(-0.1815, 0.030, -0.134, -0.090), holds: 30, mag: Some(ThompsonMag), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.81),
        stats: GunStats { interval: 0.086, spread: 0.12, rise: 0.42, drift: 0.09, wander: 0.2, reload: 2.4, ergo: 56.0, shove: 0.013, flip: 0.78, length: 0.76, ..SMG },
        like: HandKind::Sterling, sight: 0.0763, bore: 0.0483, muzzle: -0.4925, knob: v(0.0, 0.074, 0.013), by: By::Over, travel: 0.07, rocks: 0.0, port: -0.060, arms: "vss", fore: (0.000, -0.290),
        rail: Rail::Add(0.0635, -0.150), common: 7, ..G },
    Gun { id: M21, kind: HandKind::Made(45), file: "m21", feed: mag(-0.088, 0.044, -0.217, -0.133), holds: 20, mag: Some(M14Mag), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 1.02),
        stats: GunStats { interval: 0.14, spread: 0.019, rise: 1.55, drift: 0.20, wander: 0.36, reload: 2.8, ads_fov: 47.0, ergo: 38.0, shove: 0.033, flip: 2.1, length: 1.06, loud: 146.0, auto: false, ..RIFLE },
        like: HandKind::Slr, sight: 0.0979, eye: 0.24, bore: 0.0638, muzzle: -0.808, knob: v(0.049, 0.063, -0.194), travel: 0.09, port: -0.170, arms: "vss", fore: (0.017, -0.345),
        muzzles: FOR_LONG, thread: -0.795, rail: Rail::Own(0.1165, -0.140), gas: true, common: 2, ..G },
    Gun { id: M45, kind: HandKind::Made(46), file: "m45", feed: grip(-0.098, 0.020, -0.023, 0.044), holds: 7, mag: Some(M1911Mag), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.835),
        stats: GunStats { interval: 0.135, spread: 0.115, rise: 1.65, drift: 0.12, wander: 0.36, reload: 1.65, ergo: 86.0, shove: 0.018, flip: 4.1, ..BASE },
        like: HandKind::M1911, sight: 0.0369, bore: 0.022, muzzle: -0.158, knob: v(0.0, 0.034, 0.012), travel: 0.038, thread: -0.156, lamp: Some(-0.105), common: 3, ..P },
    Gun { id: Mp5Sd, kind: HandKind::Made(47), file: "mp5sd", feed: mag(-0.158, 0.043, -0.261, -0.144), mag: Some(Mp5Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/quiet", 1.09),
        stats: GunStats { interval: 0.075, barrel: 0.92, spread_hip: 1.4, spread: 0.075, rise: 0.25, drift: 0.05, wander: 0.14, reload: 2.4, ergo: 70.0, shove: 0.008, flip: 0.48, length: 0.80, loud: 26.0, ..SMG },
        like: HandKind::Mp5, sight: 0.1454, eye: 0.235, bore: 0.0741, muzzle: -0.565, knob: v(-0.026, 0.113, -0.294), by: By::Left, travel: 0.08, rocks: 0.45, port: -0.142, arms: "mp5", fore: (0.046, -0.285),
        rail: Rail::Add(0.127, -0.090), common: 2, ..G },
    Gun { id: Mp5k, kind: HandKind::Made(48), file: "mp5k", feed: mag(-0.158, 0.043, -0.261, -0.144), mag: Some(Mp5Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 0.96),
        stats: GunStats { interval: 0.067, barrel: 0.98, spread_hip: 1.8, spread: 0.13, rise: 0.44, drift: 0.12, wander: 0.30, reload: 2.2, ergo: 90.0, shove: 0.010, flip: 0.85, length: 0.45, ..SMG },
        like: HandKind::Mp5, sight: 0.1454, eye: 0.30, bore: 0.0741, muzzle: -0.3135, knob: v(-0.026, 0.113, -0.232), by: By::Left, travel: 0.055, rocks: 0.45, port: -0.142, arms: "rifle_foregrip", fore: (0.040, -0.249),
        rail: Rail::Add(0.127, -0.090), common: 4, ..G },
    Gun { id: AsVal, kind: HandKind::Made(49), file: "asval", feed: mag(-0.149, 0.017, -0.202, -0.108), holds: 20, mag: Some(VssMag20), mags: &[VssMag10], rounds: &[Ammo9x39], sound: ("weapons/shots/quiet", 0.98),
        stats: GunStats { interval: 0.067, spread: 0.058, rise: 0.60, drift: 0.09, wander: 0.24, reload: 2.4, ergo: 66.0, shove: 0.018, flip: 0.95, length: 0.80, loud: 30.0, ..RIFLE },
        like: HandKind::Vss, sight: 0.051, bore: 0.0186, muzzle: -0.582, lift: 1.35, knob: v(0.030, 0.024, -0.164), travel: 0.07, rocks: 1.0, port: -0.140, arms: "vss", fore: (0.0, -0.330),
        rail: Rail::Add(0.0555, -0.050), grips: &[ErgoGrip, ScaledGrip], gas: true, common: 2, ..G },
    Gun { id: Svds, kind: HandKind::Made(50), file: "svds", feed: mag(-0.089, 0.038, -0.219, -0.135), holds: 10, mag: Some(SvdMag), rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 1.09),
        stats: GunStats { interval: 0.16, barrel: 0.97, spread: 0.026, rise: 1.95, drift: 0.24, wander: 0.42, reload: 2.7, ergo: 47.0, shove: 0.037, flip: 2.5, length: 1.0, loud: 149.0, auto: false, ..RIFLE },
        like: HandKind::Slr, sight: 0.0952, bore: 0.0457, muzzle: -0.7813, knob: v(0.023, 0.039, -0.232), travel: 0.09, rocks: 0.9, port: -0.180, arms: "vss", fore: (0.015, -0.345),
        muzzles: FOR_LONG, thread: -0.690, rail: Rail::Add(0.0655, -0.080), grips: &[ErgoGrip, ScaledGrip], gas: true, common: 2, ..G },
    Gun { id: SawnOff, kind: HandKind::Made(51), file: "sawnoff", action: Action::Break, feed: Feed::Shells { at: (0.095, -0.095) }, holds: 2, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 0.98),
        stats: GunStats { interval: 0.2, spread_hip: 1.9, spread: 0.45, rise: 5.0, drift: 0.5, wander: 1.1, reload: 1.0, per_shell: 0.45, ergo: 82.0, shove: 0.065, flip: 6.2, length: 0.50, pellet_spread: 5.0, loud: 140.0, ..SHOT },
        like: HandKind::Mr133, sight: 0.081, bore: 0.0566, muzzle: -0.405, port: -0.120, arms: "vss", fore: (0.022, -0.245), common: 8, ..G },
    Gun { id: Obrez, kind: HandKind::Made(52), file: "obrez", action: Action::Bolt, feed: Feed::Top { clip: 5, at: (0.075, -0.110) }, holds: 5, rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 1.0),
        stats: GunStats { interval: 1.2, barrel: 0.80, spread_hip: 3.4, spread: 0.16, rise: 5.2, drift: 0.6, wander: 1.2, reload: 1.3, per_shell: 1.3, ergo: 74.0, shove: 0.062, flip: 6.5, length: 0.52, loud: 155.0, ..SNIPER },
        like: HandKind::No4, sight: 0.0737, bore: 0.0445, muzzle: -0.462, knob: v(0.056, 0.044, -0.125), travel: 0.09, port: -0.110, arms: "vss", fore: (-0.002, -0.300), common: 5, ..G },
    Gun { id: M9130, kind: HandKind::Made(53), file: "m9130", action: Action::Bolt, feed: Feed::Top { clip: 5, at: (0.075, -0.110) }, holds: 5, rounds: &[Ammo54R, Ammo54RAp], sound: ("weapons/shots/l1a1", 0.88),
        stats: GunStats { barrel: 1.05, spread: 0.017, reload: 1.35, per_shell: 1.3, ergo: 34.0, length: 1.23, ..SNIPER },
        like: HandKind::No4, sight: 0.0737, bore: 0.0445, muzzle: -0.940, knob: v(0.056, 0.044, -0.125), travel: 0.09, port: -0.110, arms: "vss", fore: (-0.002, -0.340),
        muzzles: FOR_LONG, thread: -0.930, rail: Rail::Add(0.0610, -0.110), common: 7, ..G },
    Gun { id: M590, kind: HandKind::Made(54), file: "m590", action: Action::Pump, feed: Feed::Shells { at: (-0.020, -0.150) }, holds: 8, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 0.95),
        stats: GunStats { interval: 0.82, rise: 3.0, drift: 0.28, wander: 0.65, reload: 0.4, per_shell: 0.52, ergo: 50.0, shove: 0.047, flip: 3.5, length: 0.98, ..SHOT },
        like: HandKind::Mr133, sight: 0.0830, bore: 0.0492, muzzle: -0.725, travel: 0.09, port: -0.165, arms: "mr133", fore: (-0.002, -0.360),
        muzzles: &[Choke], thread: -0.722, common: 5, ..G },
    Gun { id: M870Short, kind: HandKind::Made(55), file: "m870short", action: Action::Pump, feed: Feed::Shells { at: (-0.020, -0.150) }, holds: 4, rounds: &[Ammo12g, Ammo12gSlug, Ammo12gFlechette], sound: ("weapons/shots/shotgun", 1.04),
        stats: GunStats { interval: 0.78, spread_hip: 1.8, spread: 0.32, rise: 4.6, drift: 0.45, wander: 1.0, reload: 0.4, per_shell: 0.5, ergo: 76.0, shove: 0.060, flip: 5.4, length: 0.60, pellet_spread: 3.8, loud: 138.0, ..SHOT },
        like: HandKind::Mr133, sight: 0.0660, bore: 0.0492, muzzle: -0.510, travel: 0.075, port: -0.165, arms: "mr133", fore: (-0.004, -0.325), common: 5, ..G },
    Gun { id: Pb, kind: HandKind::Made(56), file: "pb", feed: grip(-0.094, 0.010, -0.017, 0.030), holds: 8, mag: Some(MakarovMag), rounds: &[Ammo9x18], sound: ("weapons/shots/pm", 1.0),
        stats: GunStats { interval: 0.13, barrel: 0.94, spread: 0.17, rise: 0.95, reload: 1.7, ergo: 80.0, shove: 0.012, flip: 2.7, length: 0.68, loud: 22.0, ..BASE },
        sight: 0.0315, bore: 0.0165, muzzle: -0.262, muzzles: &[], knob: v(0.0, 0.030, 0.012), travel: 0.027, common: 4, ..P },
    // --- modelled here, by tools/build_modern.py
    Gun { id: P17, kind: HandKind::Made(57), file: "p17", feed: grip(-0.105, 0.010, -0.018, 0.040), holds: 17, mag: Some(P17Mag), rounds: &[Ammo9, Ammo9Ap, Ammo9Hp], sound: ("weapons/shots/p38", 1.05),
        stats: GunStats { interval: 0.115, spread: 0.125, rise: 1.08, reload: 1.6, ergo: 93.0, shove: 0.013, flip: 2.9, ..BASE },
        sight: 0.0343, bore: 0.0170, muzzle: -0.156, lift: 1.5, knob: v(0.0, 0.030, 0.012), travel: 0.036, thread: -0.154, lamp: Some(-0.105), common: 9, ..P },
    Gun { id: Scar, kind: HandKind::Made(58), file: "scar", feed: mag(-0.122, 0.036, -0.180, -0.090), holds: 20, mag: Some(ScarMag), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 1.055),
        stats: GunStats { interval: 0.1, spread: 0.027, rise: 1.05, drift: 0.16, wander: 0.30, reload: 2.55, ergo: 50.0, shove: 0.027, flip: 1.55, length: 0.92, loud: 145.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.1180, eye: 0.225, bore: 0.0480, muzzle: -0.605, lift: 1.5, knob: v(-0.040, 0.052, -0.175), by: By::Left, travel: 0.075, rocks: 0.1, port: -0.115, arms: "ak74m", fore: (0.012, -0.290),
        family: Family::Ar, muzzles: FOR_LONG, thread: -0.556, rail: Rail::Own(0.086, -0.055), under: Some((0.016, -0.290)), lamp: Some(-0.480), grips: AR_GRIPS, gas: true, common: 1, ..G },
    Gun { id: Vector, kind: HandKind::Made(59), file: "vector", feed: mag(-0.184, 0.010, -0.151, -0.111), holds: 25, mag: Some(VectorMag), rounds: &[Ammo45, Ammo45Ap], sound: ("weapons/shots/pm", 0.86),
        stats: GunStats { interval: 0.0546, spread: 0.095, rise: 0.24, drift: 0.05, wander: 0.16, reload: 2.1, ergo: 82.0, shove: 0.012, flip: 0.45, length: 0.60, ..SMG },
        like: HandKind::Mp5, sight: 0.1050, eye: 0.26, bore: 0.0180, muzzle: -0.282, lift: 1.5, knob: v(-0.024, 0.052, -0.136), by: By::Left, travel: 0.05, rocks: 0.0, port: -0.128, arms: "mp5", fore: (-0.020, -0.185),
        muzzles: FOR_9, thread: -0.278, rail: Rail::Own(0.076, -0.060), common: 2, ..G },
    Gun { id: G36, kind: HandKind::Made(60), file: "g36", feed: mag(-0.158, 0.028, -0.200, -0.092), mag: Some(G36Mag), rounds: &[Ammo556, Ammo556Ap, Ammo556Hp], sound: ("weapons/shots/ak545", 1.03),
        stats: GunStats { interval: 0.08, spread: 0.037, rise: 0.42, drift: 0.07, wander: 0.18, reload: 2.45, ergo: 60.0, shove: 0.013, flip: 0.72, length: 0.90, loud: 127.0, ..RIFLE },
        like: HandKind::Ak74m, sight: 0.1480, eye: 0.24, bore: 0.0480, muzzle: -0.582, lift: 1.5, knob: v(0.0, 0.080, -0.112), by: By::Over, travel: 0.075, rocks: 0.3, port: -0.100, arms: "ak74m", fore: (0.017, -0.300),
        muzzles: FOR_556, thread: -0.535, rail: Rail::Own(0.1235, -0.055), under: Some((0.017, -0.300)), lamp: Some(-0.470), gas: true, common: 4, ..G },
    Gun { id: Ax, kind: HandKind::Made(61), file: "ax", action: Action::Bolt, feed: mag(-0.072, 0.038, -0.174, -0.092), holds: 10, mag: Some(AxMag), rounds: &[Ammo762x51, Ammo762x51Ap], sound: ("weapons/shots/l1a1", 0.92),
        stats: GunStats { interval: 1.15, barrel: 1.06, spread: 0.010, rise: 2.2, reload: 2.6, ergo: 28.0, length: 1.14, ..SNIPER },
        like: HandKind::No4, sight: 0.1200, eye: 0.26, bore: 0.0520, muzzle: -0.860, lift: 1.5, knob: v(0.056, 0.020, 0.050), travel: 0.10, port: -0.125, arms: "ak74m", fore: (0.028, -0.330),
        muzzles: FOR_LONG, thread: -0.794, rail: Rail::Own(0.087, -0.070), lamp: Some(-0.610), common: 1, ..G },
];

/// What the coach gun's barrels tip about, and how far.
pub const HINGE: (Vec3, f32) = (v(0.0, 0.018, -0.178), -0.55);

pub fn of(kind: HandKind) -> Option<&'static Gun> {
    match kind {
        HandKind::Made(i) => GUNS.get(i as usize),
        k => GUNS.iter().find(|g| g.kind == k),
    }
}

pub fn find(id: ItemId) -> Option<&'static Gun> {
    GUNS.iter().find(|g| g.id == id)
}

/// The gun a magazine was made for.
pub fn magazine_of(mag: ItemId) -> Option<&'static Gun> {
    GUNS.iter().find(|g| g.mag == Some(mag))
}

/// The models, for arsenal.rs to put with the older ones.
pub fn models() -> impl Iterator<Item = GunModel> {
    static PATHS: LazyLock<Vec<String>> = LazyLock::new(|| GUNS.iter().map(|g| format!("guns/{}.glb", g.file)).collect());
    GUNS.iter().zip(PATHS.iter()).map(|(g, path)| GunModel { kind: g.kind, path, sight: g.sight, muzzle: v(0.0, g.bore, g.muzzle), lift: g.lift })
}

/// Where a bolt's handle is once it's been turned up.
pub fn raised(knob: Vec3, bore: f32) -> Vec3 {
    let about = Vec3::Y * bore;
    about + Quat::from_rotation_z(crate::gun_anim::LIFT) * (knob - about)
}

impl Gun {
    pub fn pistol(&self) -> bool {
        matches!(self.feed, Feed::Grip { .. })
    }

    /// Rounds go in one at a time, or a clip at a time, and not in a magazine.
    pub fn loose(&self) -> bool {
        matches!(self.feed, Feed::Shells { .. } | Feed::Top { .. })
    }

    /// How it's worked, for gun_anim.rs.
    pub fn works(&self) -> Works {
        // Where a Kalashnikov's handle is, which the right hand's way to one was made for.
        let from = if self.action == Action::Bolt { raised(self.knob, self.bore) } else { self.knob };
        let base = Works {
            hold: Vec3::ZERO, lip: None, out: v(-0.03, -0.30, 0.30), top: Vec3::ZERO, bolt: self.knob, travel: self.travel, by: self.by,
            breech: v(0.0, self.bore, self.port - 0.022), rocks: self.rocks, side: None, knob: from - v(0.030, 0.050, -0.125), about: self.bore, low: self.knob - from,
        };
        match self.feed {
            Feed::Mag { low, high } => {
                let hold = v(0.0, low.0 + 0.4 * (high.0 - low.0), 0.5 * (low.1 + high.1));
                let w = Works { hold, lip: Some(v(0.0, high.0 - 0.022, high.1)), top: v(0.0, high.0 - 0.006, low.1 - 0.004), ..base };
                match self.id {
                    // (Worked out as if it hung down like anybody else's, then swung round.)
                    Sterling => Works { out: v(0.26, -0.14, 0.26), hold: v(0.0, -0.060, -0.125), top: v(-0.017, 0.037, -0.076), side: Some((-0.5 * PI, v(0.0, 0.038, 0.0))), ..w },
                    // It's off to the side, and comes away that way.
                    Mg3 => Works { out: v(-0.26, -0.30, 0.22), hold: v(-0.070, -0.060, -0.140), top: v(-0.062, 0.032, -0.104), ..w },
                    // Drums are held from underneath.
                    Thompson => Works { hold: v(0.0, low.0 - 0.012, w.hold.z), ..w },
                    _ if low.1 > 0.05 => Works { out: v(-0.05, -0.30, 0.22), ..w },
                    _ => w,
                }
            }
            Feed::Grip { low, high } => Works { hold: v(0.0, low.0 - 0.005, 0.03), out: v(-0.03, -0.30, 0.22), top: v(0.0, high.0 - 0.006, high.1 + 0.030), bolt: self.knob + v(0.0, 0.018, 0.0), ..base },
            Feed::Top { at, .. } => Works { hold: v(0.0, at.0, at.1), out: v(-0.10, -0.34, 0.24), ..base },
            Feed::Shells { at } => Works { hold: v(0.0, at.0, at.1), out: v(-0.05, -0.30, 0.28), ..base },
        }
    }

    /// Where the empties come out, and which way they're thrown.
    pub fn throws(&self) -> (Vec3, Vec3) {
        let out = match self.action {
            Action::Bolt => v(1.5, 1.9, 0.9),
            Action::Break => v(0.2, 1.2, 1.4),
            _ if self.pistol() => v(1.6, 1.7, 0.5),
            _ if self.port > 0.05 => v(2.6, 1.2, -1.1),
            _ => v(2.7, 1.1, -0.8),
        };
        (v(if self.action == Action::Break { 0.0 } else { 0.014 }, self.bore + 0.004, self.port), out)
    }
}

/// How far the left hand moves from where it was posed, on the gun it was posed for, to hold this one.
pub fn shift(kind: HandKind) -> Vec3 {
    let Some(g) = of(kind).filter(|g| !g.pistol()) else { return Vec3::ZERO };
    // (What it's under there, and how far along.)
    let (under, along) = match g.arms {
        "ak74m" => (0.009, -0.327),
        "aks74u" => (0.004, -0.326),
        "mp5" => (-0.005, -0.265),
        "mr133" => (-0.020, -0.490),
        "slr" => (0.012, -0.366),
        "rifle_foregrip" => (0.020, -0.383),
        _ => (0.0, -0.351),
    };
    v(0.0, g.fore.0 - under, g.fore.1 - along)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gun_is_in_its_place() {
        for (i, g) in GUNS.iter().enumerate() {
            assert!(matches!(g.kind, HandKind::Made(n) if n as usize == i) || i < 5, "{:?} is at {i}", g.id);
            assert_eq!(HandKind::from_item(g.id), g.kind);
            assert_eq!(of(g.kind).unwrap().id, g.id);
            assert!(crate::items::GUNS.contains(&g.id), "{:?}", g.id);
            assert_eq!(g.pistol(), g.id.is_handgun());
            assert!(g.loose() == g.mag.is_none() && g.loose() == (g.stats.per_shell > 0.0), "{:?}", g.id);
            assert!(g.bore < g.sight && g.muzzle < g.thread.min(-0.1) + 0.12, "{:?}", g.id);
            assert!(std::path::Path::new("assets/guns").join(format!("{}.glb", g.file)).exists(), "{} isn't there", g.file);
        }
    }
}
