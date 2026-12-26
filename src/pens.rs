//! Injectors. Each does one thing very well for a minute or few, and then you pay for it.
//! `health.rs` works them like any other medicine; what's here is what they do.
//!
//! `Body::doses` has a number for each: seconds left of the good part, or, below nothing, seconds
//! left of the bad.

use crate::{health::{Bleed, Body, Part}, items::ItemId};
use ItemId::{ClotPen, CourserPen, HawkPen, MendPen, OxPen};

pub struct Pen {
    pub id: ItemId,
    /// Seconds of it, and of paying for it.
    secs: f32,
    pays: f32,
    /// What the health page says about each.
    pub on: (&'static str, &'static str),
    pub off: (&'static str, &'static str),
    /// What you notice first.
    pub feels: &'static str,
}

pub const N: usize = 5;

pub static PENS: [Pen; N] = [
    Pen { id: CourserPen, secs: 90.0, pays: 60.0, on: ("Courser", "You run faster and your breath keeps coming back."), off: ("Run dry", "Paying for the courser: thirst, at three times the pace."), feels: "Your legs want to go" },
    Pen { id: OxPen, secs: 300.0, pays: 60.0, on: ("Ox", "25 kg more before you feel any of it."), off: ("Weak arms", "Paying for the ox: your hands aren't steady."), feels: "Everything weighs less" },
    Pen { id: ClotPen, secs: 60.0, pays: 40.0, on: ("Clot", "Nothing you've got will bleed, or start to."), off: ("Thick blood", "Paying for the clot: your breath comes back slowly."), feels: "The bleeding stops dead" },
    Pen { id: HawkPen, secs: 75.0, pays: 45.0, on: ("Hawk", "Your aim hardly moves, and you hear further."), off: ("Dull", "Paying for the hawk: your hands shake."), feels: "It all goes very clear" },
    Pen { id: MendPen, secs: 40.0, pays: 90.0, on: ("Mend", "Everything that isn't ruined is closing up."), off: ("Starved", "Paying for the mend: hunger, at three times the pace."), feels: "It itches, all of it, at once" },
];

pub fn which(id: ItemId) -> Option<usize> {
    PENS.iter().position(|p| p.id == id)
}

impl Body {
    /// Whether the good part of one is still going, or the bad.
    pub fn dosed(&self, id: ItemId) -> bool {
        which(id).is_some_and(|k| self.doses[k] > 0.0)
    }

    pub fn paying(&self, id: ItemId) -> bool {
        which(id).is_some_and(|k| self.doses[k] < 0.0)
    }

    pub fn inject(&mut self, k: usize) {
        self.doses[k] = PENS[k].secs;
        if PENS[k].id == ClotPen {
            self.blood = (self.blood + 12.0).min(100.0);
            for w in &mut self.parts {
                w.bleed = Bleed::None;
            }
        }
    }

    /// What they do as time goes by.
    pub fn wear_off(&mut self, dt: f32) {
        if self.dosed(MendPen) {
            self.mend_all(1.6 * dt);
        }
        if self.dosed(ClotPen) {
            for w in &mut self.parts {
                w.bleed = Bleed::None;
            }
        }
        for (d, p) in self.doses.iter_mut().zip(&PENS) {
            if *d > 0.0 {
                *d -= dt;
                if *d <= 0.0 {
                    *d = if self.hardy.no_crash { 0.0 } else { -p.pays };
                }
            } else {
                *d = (*d + dt).min(0.0);
            }
        }
    }

    /// Seconds left of each that's doing anything, good (true) or bad.
    pub fn doses(&self) -> impl Iterator<Item = (&'static Pen, bool, f32)> {
        PENS.iter().zip(self.doses).filter(|(_, d)| *d != 0.0).map(|(p, d)| (p, d > 0.0, d.abs()))
    }

    /// Kilos on top of what you could carry.
    pub fn lifts(&self) -> f32 {
        if self.dosed(OxPen) { 25.0 } else { 0.0 }
    }

    /// Hunger and thirst, against what they'd be.
    pub fn starved(&self) -> (f32, f32) {
        (if self.paying(MendPen) { 3.0 } else { 1.0 }, if self.paying(CourserPen) { 3.0 } else { 1.0 })
    }
}

/// Whether anything's hurt enough for the mending one to be worth it.
pub fn wants(body: &Body, k: usize) -> bool {
    body.doses[k] <= 0.0
        && match PENS[k].id {
            ClotPen => body.bleeding() != Bleed::None,
            MendPen => Part::ALL.into_iter().any(|p| body.part(p).hp > 0.0 && body.part(p).hp < body.best(p) - 8.0),
            _ => true,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_does_its_job_and_then_costs_you() {
        for (k, p) in PENS.iter().enumerate() {
            let mut b = Body::default();
            b.part_mut(Part::LeftLeg).bleed = Bleed::Heavy;
            b.part_mut(Part::Chest).hp = 30.0;
            let (still, breath, pace) = (b.shakes(), b.wind(), b.speed());
            b.inject(k);
            assert!(b.dosed(p.id) && !b.paying(p.id));
            match p.id {
                CourserPen => assert!(b.wind() > breath && b.speed() > pace),
                OxPen => assert!(b.lifts() > 0.0),
                ClotPen => assert_eq!(b.bleeding(), Bleed::None),
                HawkPen => assert!(b.shakes() < still),
                _ => {}
            }
            let mut t = 0.0;
            while b.dosed(p.id) {
                b.wear_off(0.1);
                t += 0.1;
            }
            assert!((t - p.secs).abs() < 0.3 && b.paying(p.id), "{:?}", p.id);
            if p.id == MendPen {
                assert!(b.part(Part::Chest).hp >= b.best(Part::Chest).min(90.0) - 1.0);
                assert!(b.starved().0 > 1.0);
            }
            for _ in 0..(p.pays * 10.0) as usize + 5 {
                b.wear_off(0.1);
            }
            assert!(!b.paying(p.id) && b.lifts() == 0.0);
        }
    }
}
