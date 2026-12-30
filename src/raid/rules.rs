//! What goes on at the edges of a raid: which ways out are working, what each wants of you, who's
//! standing at one, and what happens to anybody who wanders off the map.
//!
//! None of this knows about the game round it. Whoever runs a raid has one `Raid` and calls `tick`.

// (The server uses all of it, and the game some.)
#![cfg_attr(not(feature = "referee"), allow(dead_code))]

use super::ground::{Exit, Ground, How};
use crate::items::{Inventory, ItemId};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Raids close to newcomers once this much of one has gone.
#[cfg_attr(not(feature = "referee"), allow(dead_code))]
pub const LATE: f32 = 0.35;
/// Seconds a driver waits, from when the first person's paid.
pub const WAITS: f32 = 60.0;
/// How far past the edge you can go before somebody fires, and how long you've got after that.
pub const VERGE: f32 = 25.0;
pub const GRACE: f32 = 8.0;

/// Which lot you've come in with. Scavs are let in part of the way through, with whatever they had.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum As {
    #[default]
    Yourself,
    Scav,
}

/// How a way out stands, for the list on your screen.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Stands {
    Open,
    /// Nobody's come for this one, this time.
    Shut,
    /// Nothing happens until somebody's thrown the switch.
    Dark,
    /// Not until then, in seconds from now.
    Until(f32),
    /// Open, but not for longer than this.
    Leaves(f32),
    /// It's been and gone.
    Gone,
    /// It's there, but nobody's been to see if it's working.
    Unsure,
}

/// Somebody in a raid, as far as leaving it goes.
pub struct Body<'a> {
    pub id: u32,
    pub at: Vec2,
    pub is: As,
    /// Which way in they had (`Ground::ins`).
    pub from: u8,
    pub inv: &'a Inventory,
    /// Trying things out: any way out will do.
    pub any: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// They're on their way out, with this long to stand there.
    Counting { id: u32, secs: f32 },
    /// They've stepped away, or it's left without them.
    Stopped { id: u32 },
    /// They can't go that way, and why. Said once each time they come up to it.
    Refused { id: u32, why: String },
    /// The driver wants paying: take it off them. They're counting from now.
    Fare { id: u32, notes: u32 },
    Out { id: u32, by: usize },
    /// Off the map, with this long to come back.
    Strayed { id: u32, secs: f32 },
    /// They came back.
    Returned { id: u32 },
    Shot { id: u32 },
    /// Something about a way out is different: everybody's list wants sending again.
    Changed,
}

#[derive(Clone, Debug, Default)]
struct Standing {
    id: u32,
    /// Which one they're at, and seconds to go if they're allowed out by it.
    at: Option<(usize, Option<f32>)>,
    paid: Vec<usize>,
    strayed: Option<f32>,
}

/// One raid: where, how far in, and how its ways out are.
pub struct Raid {
    pub ground: &'static Ground,
    seed: u64,
    /// Seconds since it opened.
    pub t: f32,
    /// Switches thrown, by the exit they're for.
    thrown: Vec<usize>,
    /// Drivers who've been paid, and seconds until they go.
    going: Vec<(usize, f32)>,
    who: Vec<Standing>,
    was: Vec<Stands>,
}

/// The same number for the same raid and exit, wherever it's worked out. 0 to 99.
fn luck(seed: u64, n: usize) -> u64 {
    let mut h = seed ^ (n as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (h ^ (h >> 31)) % 100
}

impl Raid {
    pub fn new(ground: &'static Ground, seed: u64) -> Self {
        let mut r = Self { ground, seed, t: 0.0, thrown: Vec::new(), going: Vec::new(), who: Vec::new(), was: Vec::new() };
        r.was = r.all();
        r
    }

    #[cfg(test)]
    pub fn left(&self) -> f32 {
        (self.ground.mins as f32 * 60.0 - self.t).max(0.0)
    }

    /// How one of them really stands.
    pub fn stands(&self, n: usize) -> Stands {
        match self.ground.outs[n].how {
            How::Open | How::Light | How::Needs(_) => Stands::Open,
            How::Chance(c) => if luck(self.seed, n) < c as u64 { Stands::Open } else { Stands::Shut },
            How::Fare(_) if luck(self.seed, n) >= 70 => Stands::Shut,
            How::Fare(_) => match self.going.iter().find(|g| g.0 == n) {
                Some(g) if g.1 <= 0.0 => Stands::Gone,
                Some(g) => Stands::Leaves(g.1),
                None => Stands::Open,
            },
            How::Switch(_) => if self.thrown.contains(&n) { Stands::Open } else { Stands::Dark },
            How::Train { from, stays } => {
                // (Within a couple of minutes of when it's meant to be.)
                let from = from as f32 * 60.0 + luck(self.seed, n) as f32 * 1.2;
                let to = from + stays as f32 * 60.0;
                if self.t < from { Stands::Until(from - self.t) } else if self.t < to { Stands::Leaves(to - self.t) } else { Stands::Gone }
            }
        }
    }

    fn all(&self) -> Vec<Stands> {
        (0..self.ground.outs.len()).map(|n| self.stands(n)).collect()
    }

    /// What somebody who came in there is told: the ones they can use, and how those are as far as
    /// anybody knows from a distance. `any`: all of them, for trying things out. `seen`: which ones
    /// they're near enough to see.
    pub fn list(&self, is: As, from: u8, any: bool, seen: impl Fn(usize) -> bool) -> Vec<(u8, Stands)> {
        let g = self.ground;
        (0..g.outs.len())
            .filter(|n| any || g.takes(*n, is, from))
            .map(|n| {
                let s = self.stands(n);
                let guess = matches!(g.outs[n].how, How::Chance(_) | How::Fare(_)) && matches!(s, Stands::Open | Stands::Shut) && !seen(n);
                (n as u8, if guess { Stands::Unsure } else { s })
            })
            .collect()
    }

    /// The switch by `at` that hasn't been thrown yet, if there's one in reach. True if that did
    /// anything.
    pub fn throw(&mut self, at: Vec2) -> Option<usize> {
        let n = (0..self.ground.outs.len()).find(|n| matches!(self.ground.outs[*n].how, How::Switch(_)) && self.ground.switch(*n).is_some_and(|s| s.distance(at) < 3.5))?;
        if self.thrown.contains(&n) {
            return None;
        }
        self.thrown.push(n);
        Some(n)
    }

    /// Whether they could go by that one, or why not.
    fn may(&self, n: usize, b: &Body) -> Result<(), String> {
        let e: &Exit = &self.ground.outs[n];
        if !b.any && !self.ground.takes(n, b.is, b.from) {
            return Err(if e.who.is_some_and(|w| w != b.is) { format!("{}: they don't know you here", e.name) } else { format!("{}: you came in too near here to leave this way", e.name) });
        }
        match self.stands(n) {
            Stands::Shut => return Err(match e.how { How::Fare(_) => format!("{}: nobody's come", e.name), _ => format!("{}: no smoke, no way out", e.name) }),
            Stands::Dark => return Err(format!("{}: no power. There's a switch for it somewhere", e.name)),
            Stands::Until(s) => return Err(format!("{}: nothing for {} minutes yet", e.name, (s / 60.0).ceil())),
            Stands::Gone => return Err(format!("{}: it's gone", e.name)),
            _ => {}
        }
        match &e.how {
            How::Light if b.inv.backpack.is_some() => Err(format!("{}: you won't fit with a pack on", e.name)),
            How::Needs(any) if !any.iter().any(|k| b.inv.count(*k) > 0) => Err(format!("{}: it's chained. You need {}", e.name, either(any))),
            How::Fare(notes) if b.inv.count(ItemId::Cash) < *notes && !self.who.iter().any(|w| w.id == b.id && w.paid.contains(&n)) => Err(format!("{}: the driver wants {notes} notes", e.name)),
            _ => Ok(()),
        }
    }

    pub fn tick(&mut self, dt: f32, all: &[Body]) -> Vec<Event> {
        let mut said = Vec::new();
        self.t += dt;
        for g in &mut self.going {
            g.1 -= dt;
        }
        self.who.retain(|w| all.iter().any(|b| b.id == w.id));
        for b in all {
            let i = self.who.iter().position(|w| w.id == b.id).unwrap_or_else(|| {
                self.who.push(Standing { id: b.id, ..default() });
                self.who.len() - 1
            });
            self.stray(i, b, dt, &mut said);
            let here = self.ground.at_exit(b.at);
            let was = self.who[i].at;
            let Some(n) = here else {
                if self.who[i].at.take().is_some_and(|w| w.1.is_some()) {
                    said.push(Event::Stopped { id: b.id });
                }
                continue;
            };
            if was.is_none_or(|w| w.0 != n) {
                if was.is_some_and(|w| w.1.is_some()) {
                    said.push(Event::Stopped { id: b.id });
                }
                self.who[i].at = Some((n, None));
                if let Err(why) = self.may(n, b) {
                    said.push(Event::Refused { id: b.id, why });
                }
            }
            if self.may(n, b).is_err() {
                // (It can change while you're stood there: a pack put on, a train gone.)
                if self.who[i].at.replace((n, None)).is_some_and(|w| w.1.is_some()) {
                    said.push(Event::Stopped { id: b.id });
                }
                continue;
            }
            let count = match self.who[i].at.and_then(|w| w.1) {
                Some(left) => left - dt,
                None => {
                    let mut secs = self.ground.outs[n].secs();
                    if let How::Fare(notes) = self.ground.outs[n].how {
                        // Everybody goes together, a minute after the first of them's paid.
                        if !self.who[i].paid.contains(&n) {
                            self.who[i].paid.push(n);
                            said.push(Event::Fare { id: b.id, notes });
                        }
                        if !self.going.iter().any(|g| g.0 == n) {
                            self.going.push((n, WAITS));
                        }
                        secs = self.going.iter().find(|g| g.0 == n).map_or(WAITS, |g| g.1);
                    }
                    said.push(Event::Counting { id: b.id, secs });
                    secs
                }
            };
            self.who[i].at = Some((n, Some(count)));
            // (A driver's gone by `going`, so whoever's aboard goes on that and not a frame later.)
            let driver = self.going.iter().find(|g| g.0 == n).map(|g| g.1);
            if driver.unwrap_or(count) <= dt {
                said.push(Event::Out { id: b.id, by: n });
            }
        }
        let now = self.all();
        if now.iter().zip(&self.was).any(|(a, b)| std::mem::discriminant(a) != std::mem::discriminant(b)) {
            said.push(Event::Changed);
        }
        self.was = now;
        said
    }

    fn stray(&mut self, i: usize, b: &Body, dt: f32, said: &mut Vec<Event>) {
        let off = self.ground.outside(b.at);
        let w = &mut self.who[i];
        match (&mut w.strayed, off) {
            (None, off) if off > VERGE => {
                w.strayed = Some(GRACE);
                said.push(Event::Strayed { id: b.id, secs: GRACE });
            }
            (Some(left), off) if off > 0.0 => {
                let was = *left;
                *left -= dt;
                if was > 0.0 && *left <= 0.0 {
                    said.push(Event::Shot { id: b.id });
                }
            }
            (Some(_), _) => {
                w.strayed = None;
                said.push(Event::Returned { id: b.id });
            }
            _ => {}
        }
    }
}

/// "a padlock key or bolt cutters"
pub fn either(any: &[ItemId]) -> String {
    let names: Vec<String> = any.iter().map(|k| k.def().name.to_lowercase()).collect();
    names.join(" or ")
}

/// Where somebody comes in: as far as can be from whoever's there already, and by luck among the
/// best of those. Friends who go in together are put down together by whoever asks.
#[cfg_attr(not(any(test, feature = "referee")), allow(dead_code))]
pub fn way_in(g: &Ground, taken: &[Vec2], roll: u64) -> u8 {
    let mut all: Vec<(f32, u8)> = (0..g.ins.len() as u8)
        .map(|n| (taken.iter().map(|t| t.distance(g.way_in(n))).fold(f32::MAX, f32::min), n))
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    // (With nobody there yet they're all as good as each other.)
    let good = all.iter().filter(|a| a.0 >= 260.0).count().max(1);
    all[luck(roll, 77) as usize % good].1
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::ground::GROUNDS;

    /// Any raid where the nth way out is like that.
    fn raid(n: usize, how: Stands) -> Raid {
        (0..500).map(|s| Raid::new(&GROUNDS[0], s)).find(|r| r.stands(n) == how).expect("it's never like that")
    }

    fn exit(is: impl Fn(&How) -> bool) -> usize {
        GROUNDS[0].outs.iter().position(|e| is(&e.how)).unwrap()
    }

    fn run(r: &mut Raid, secs: f32, at: Vec2, inv: &Inventory, is: As, any: bool) -> Vec<Event> {
        let mut all = Vec::new();
        for _ in 0..(secs / 0.05) as usize {
            all.extend(r.tick(0.05, &[Body { id: 1, at, is, from: 0, inv, any }]));
            if all.iter().any(|e| matches!(e, Event::Out { .. } | Event::Shot { .. })) {
                break;
            }
        }
        all
    }

    fn out(all: &[Event]) -> bool {
        all.iter().any(|e| matches!(e, Event::Out { .. }))
    }

    #[test]
    fn standing_at_an_open_one_gets_you_out_and_walking_off_doesnt() {
        let (g, inv) = (&GROUNDS[0], Inventory::starter());
        let n = (0..g.outs.len()).find(|n| g.outs[*n].how.sure() && g.takes(*n, As::Yourself, 0)).unwrap();
        let mut r = Raid::new(g, 1);
        assert!(!out(&run(&mut r, 5.0, g.outs[n].at, &inv, As::Yourself, false)));
        assert!(run(&mut r, 1.0, g.round().0, &inv, As::Yourself, false).contains(&Event::Stopped { id: 1 }));
        // (All over again: nothing's saved up from before.)
        assert!(!out(&run(&mut r, 5.0, g.outs[n].at, &inv, As::Yourself, false)));
        assert!(out(&run(&mut r, 4.0, g.outs[n].at, &inv, As::Yourself, false)));
        // The one by where they came in isn't theirs.
        let not = (0..g.outs.len()).find(|n| !g.takes(*n, As::Yourself, 0)).unwrap();
        let said = run(&mut r, 20.0, g.outs[not].at, &inv, As::Yourself, false);
        assert!(!out(&said) && said.iter().filter(|e| matches!(e, Event::Refused { .. })).count() == 1, "{said:?}");
    }

    #[test]
    fn a_driver_wants_paying_once_and_leaves_with_whoevers_there() {
        let (g, n) = (&GROUNDS[0], exit(|h| matches!(h, How::Fare(_))));
        let at = g.outs[n].at;
        let mut inv = Inventory::starter();
        inv.take(ItemId::Cash, 10_000);
        assert!(!out(&run(&mut raid(n, Stands::Open), 90.0, at, &inv, As::Yourself, true)), "for nothing");
        assert!(inv.add(crate::items::Item::new(ItemId::Cash, 900)).is_none_or(|i| i.count < 900));
        while inv.count(ItemId::Cash) < 800 {
            assert!(inv.add(crate::items::Item::new(ItemId::Cash, 100)).is_none(), "no room for the fare");
        }
        let mut r = raid(n, Stands::Open);
        let said = run(&mut r, 50.0, at, &inv, As::Yourself, true);
        assert_eq!(said.iter().filter(|e| matches!(e, Event::Fare { .. })).count(), 1);
        inv.take(ItemId::Cash, 10_000);
        // Off for a moment, and back: they've paid. Then it goes, with them on it.
        run(&mut r, 1.0, g.round().0, &inv, As::Yourself, true);
        let said = run(&mut r, 20.0, at, &inv, As::Yourself, true);
        assert!(out(&said) && !said.iter().any(|e| matches!(e, Event::Fare { .. })), "{said:?}");
        assert!(matches!(r.stands(n), Stands::Gone | Stands::Leaves(_)));
        // And once it's gone it's gone.
        run(&mut r, 2.0, g.round().0, &inv, As::Yourself, true);
        assert!(r.stands(n) == Stands::Gone && !out(&run(&mut r, 20.0, at, &inv, As::Yourself, true)));
    }

    #[test]
    fn the_rest_want_what_they_say_they_want() {
        let g = &GROUNDS[0];
        let mut inv = Inventory::starter();
        // Smoke, or nobody.
        let n = exit(|h| matches!(h, How::Chance(_)));
        assert!(out(&run(&mut raid(n, Stands::Open), 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        assert!(!out(&run(&mut raid(n, Stands::Shut), 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        // A switch, from right by it and once.
        let n = exit(|h| matches!(h, How::Switch(_)));
        let mut r = Raid::new(g, 3);
        assert!(!out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        let s = g.switch(n).unwrap();
        assert!(r.throw(s + 9.0).is_none() && r.throw(s) == Some(n) && r.throw(s).is_none());
        assert!(out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        // A key.
        let n = exit(|h| matches!(h, How::Needs(_)));
        assert!(!out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        assert!(inv.add(crate::items::Item::new(ItemId::CrateKey, 1)).is_none());
        run(&mut r, 1.0, g.round().0, &inv, As::Yourself, true);
        assert!(out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        // No pack.
        let n = exit(|h| *h == How::Light);
        assert!(inv.backpack.is_some() && !out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        inv.backpack = None;
        assert!(out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        // A train, when it's in.
        let n = exit(|h| matches!(h, How::Train { .. }));
        assert!(!out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)));
        run(&mut r, 1.0, g.round().0, &inv, As::Yourself, true);
        let Stands::Until(s) = r.stands(n) else { panic!("{:?}", r.stands(n)) };
        r.t += s + 1.0;
        assert!(out(&run(&mut r, 20.0, g.outs[n].at, &inv, As::Yourself, true)) && r.left() > 0.0);
    }

    #[test]
    fn whoever_wanders_off_is_told_and_then_shot() {
        let (g, inv) = (&GROUNDS[0], Inventory::starter());
        let (mid, far) = g.round();
        let off = (0..400).map(|k| mid + Vec2::X * (far + 200.0 - k as f32 * 2.0)).find(|p| g.outside(*p) < VERGE + 5.0).unwrap();
        let mut r = Raid::new(g, 1);
        let said = run(&mut r, GRACE - 1.0, off, &inv, As::Yourself, false);
        assert!(said.iter().any(|e| matches!(e, Event::Strayed { .. })) && !said.iter().any(|e| matches!(e, Event::Shot { .. })));
        assert!(run(&mut r, 1.0, mid, &inv, As::Yourself, false).contains(&Event::Returned { id: 1 }));
        assert!(run(&mut r, GRACE + 1.0, off, &inv, As::Yourself, false).contains(&Event::Shot { id: 1 }));
    }
}
