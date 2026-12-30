//! What goes wrong with a gun, and the heat that brings it on.
//!
//! Every shot warms the barrel, and it cools by itself, quickest when it's hottest. A hot one throws
//! wide, smokes, wears faster and jams more. A gun jams in one of four ways, each of which looks
//! like itself and is put right in its own way (gun_anim.rs):
//!
//! * a dud: the hammer falls and nothing happens. Work the bolt once.
//! * a stovepipe: the empty case is caught standing in the port. Work it twice.
//! * a double feed: two rounds trying for one chamber. The magazine has to come out.
//! * a stuck bolt: a case has swollen in a hot chamber. Wrench at it until it gives.

use crate::{gun_anim::Doing, weapons::HandKind};
use bevy::platform::collections::HashMap;
use rand::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Fault {
    #[default]
    Dud,
    Stovepipe,
    DoubleFeed,
    Stuck,
}

impl Fault {
    /// Which of them it is this time.
    pub fn pick(kind: HandKind, heat: f32, rng: &mut impl Rng) -> Self {
        // (A bolt you work yourself throws the case clear, and a tube only ever gives up one shell.)
        let by_hand = kind.pump() || kind.bolt() || kind.breaks();
        let odds = [
            (Fault::Dud, 1.0),
            (Fault::Stovepipe, if by_hand { 0.0 } else { 1.2 }),
            (Fault::DoubleFeed, if by_hand { 0.0 } else { 0.7 }),
            (Fault::Stuck, 0.15 + 3.0 * hot(heat)),
        ];
        let mut at = rng.random::<f32>() * odds.iter().map(|o| o.1).sum::<f32>();
        for (f, k) in odds {
            at -= k;
            if at <= 0.0 && k > 0.0 {
                return f;
            }
        }
        Fault::Dud
    }

    pub fn name(self) -> &'static str {
        match self {
            Fault::Dud => "Dud round",
            Fault::Stovepipe => "Case caught in the port",
            Fault::DoubleFeed => "Double feed",
            Fault::Stuck => "Bolt stuck",
        }
    }

    /// Seconds to put it right, for good hands without practice.
    pub fn secs(self) -> f32 {
        match self {
            Fault::Dud => 0.9,
            Fault::Stovepipe => 1.25,
            Fault::DoubleFeed => 3.1,
            Fault::Stuck => 2.1,
        }
    }

    /// What your hands do about it.
    pub fn cure(self) -> Doing {
        match self {
            Fault::Dud => Doing::Cycle,
            Fault::Stovepipe => Doing::Rack,
            Fault::DoubleFeed => Doing::Strip,
            Fault::Stuck => Doing::Wrench,
        }
    }

    /// How far back the bolt has been left.
    pub fn open(self) -> f32 {
        match self {
            Fault::Dud => 0.0,
            Fault::Stovepipe => 0.55,
            Fault::DoubleFeed => 0.38,
            Fault::Stuck => 0.10,
        }
    }

    /// Whether a live round is lost putting it right.
    pub fn costs_one(self) -> bool {
        matches!(self, Fault::Dud | Fault::DoubleFeed)
    }

    /// Whether the shot had gone off before it happened.
    pub fn after(self) -> bool {
        matches!(self, Fault::Stovepipe | Fault::Stuck)
    }
}

/// 0 up to where heat begins to tell, 1 at as hot as they get.
pub fn hot(heat: f32) -> f32 {
    ((heat - 0.5) / 0.5).clamp(0.0, 1.0)
}

/// How much wider a gun throws, and how much faster it wears.
pub fn widened(heat: f32) -> f32 {
    1.0 + 1.4 * hot(heat).powi(2)
}

/// The chance of a jam that heat adds to any one shot.
pub fn seizes(heat: f32) -> f32 {
    0.022 * hot(heat).powi(2)
}

/// How hot each gun's barrel is, by its uid: 0 cold, 1 as hot as it gets.
#[derive(Default)]
pub struct Barrels(HashMap<u32, f32>);

impl Barrels {
    pub fn of(&self, uid: u32) -> f32 {
        self.0.get(&uid).copied().unwrap_or(0.0)
    }

    pub fn fired(&mut self, uid: u32, by: f32) {
        let h = self.0.entry(uid).or_default();
        *h = (*h + by).min(1.0);
    }

    /// They all cool, whoever's holding them.
    pub fn cool(&mut self, dt: f32) {
        self.0.retain(|_, h| {
            *h -= (*h * 0.020 + 0.0025) * dt;
            *h > 0.0
        });
    }
}

/// How much one shot warms a barrel. `punch` is the round's damage, all its pellets together.
pub fn warms(kind: HandKind, punch: f32, silenced: bool) -> f32 {
    let barrel = match kind.like() {
        // Made to be fired all day.
        HandKind::Rpk74 => 0.55,
        // Short, thin and close to the gas.
        HandKind::Aks74u => 1.35,
        HandKind::Slr | HandKind::No4 | HandKind::Mr133 => 0.85,
        k if k.is_handgun() => 0.8,
        _ => 1.0,
    };
    0.0082 * (punch / 40.0).clamp(0.4, 2.5).sqrt() * barrel * if silenced { 1.35 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    /// Magazines of 30 fired flat out with a reload between, until it's as hot as asked.
    fn mags_until(kind: HandKind, heat: f32) -> usize {
        let mut b = Barrels::default();
        for n in 1..20 {
            for _ in 0..30 {
                b.fired(1, warms(kind, 39.0, false));
                b.cool(0.1);
            }
            if b.of(1) >= heat {
                return n;
            }
            b.cool(3.0);
        }
        20
    }

    #[test]
    fn it_takes_a_long_fight_to_cook_a_barrel() {
        // Two magazines never tell. Four or so do, and a machine gun takes far more.
        assert!((3..=4).contains(&mags_until(HandKind::Ak74m, 0.6)), "{}", mags_until(HandKind::Ak74m, 0.6));
        assert!(mags_until(HandKind::Rpk74, 0.6) > mags_until(HandKind::Ak74m, 0.6) + 2);
        assert!(widened(0.5) == 1.0 && seizes(0.5) == 0.0 && widened(1.0) > 2.0);
    }

    #[test]
    fn barrels_cool_and_are_forgotten() {
        let mut b = Barrels::default();
        b.fired(7, 5.0);
        assert_eq!(b.of(7), 1.0);
        for _ in 0..30 {
            b.cool(1.0);
        }
        assert!((0.3..0.65).contains(&b.of(7)), "{}", b.of(7));
        for _ in 0..200 {
            b.cool(1.0);
        }
        assert!(b.of(7) == 0.0 && b.0.is_empty());
    }

    #[test]
    fn each_gun_only_jams_as_it_could() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(4);
        let mut stuck = [0, 0];
        for i in 0..4000 {
            let f = Fault::pick(HandKind::Mr133, 0.9, &mut rng);
            assert!(matches!(f, Fault::Dud | Fault::Stuck), "{f:?}");
            let hot = i % 2;
            stuck[hot] += (Fault::pick(HandKind::Ak74m, hot as f32, &mut rng) == Fault::Stuck) as u32;
        }
        assert!(stuck[1] > 5 * stuck[0], "{stuck:?}");
    }
}
