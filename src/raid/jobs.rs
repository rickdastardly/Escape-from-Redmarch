//! What the traders want doing. (Rowan's are another matter: errands.rs.)
//!
//! Everybody has a line of them, each opening when the one before it's done and you've got far
//! enough. You can have as many on at once as there are. Then there's a fresh few every day and
//! one that lasts the week, the same ones for you all day. What counts is what the server saw
//! happen; anything handed over has to have been found in a raid and brought out.

use super::{
    after::Kill as Dead,
    ground::GROUNDS,
    market::{ROWAN, day},
};
use crate::{
    health::Part,
    items::{Grid, Item, ItemId, ItemId::*},
};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::{IndexedRandom, SliceRandom}};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Who has to be killed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whom {
    Anybody,
    Players,
    Scavs,
    Bosses,
}

/// And what with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum With {
    Anything,
    This(ItemId),
    Shotgun,
    Pistol,
}

impl With {
    fn fits(self, id: ItemId) -> bool {
        match self {
            With::Anything => true,
            With::This(w) => id == w,
            With::Shotgun => id.magazine().is_some_and(|(_, r)| r == Ammo12g),
            With::Pistol => id.is_handgun(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Goal {
    /// Hand over so many, found in a raid.
    Hand(ItemId, u16),
    /// Kill so many: where, if it matters, where it has to hit, and from how far at least.
    Kill { n: u16, whom: Whom, map: Option<u8>, with: With, head: bool, far: u16 },
    /// Get out so many times, from there if it matters.
    Out { n: u16, map: Option<u8> },
    /// Get out of there by that way (its place in the map's list).
    By(u8, u8),
    /// Get out with that much more than you went in with.
    Richer(u32),
}

const fn kill(n: u16, whom: Whom) -> Goal {
    Goal::Kill { n, whom, map: None, with: With::Anything, head: false, far: 0 }
}

const fn kill_in(n: u16, whom: Whom, map: u8) -> Goal {
    Goal::Kill { n, whom, map: Some(map), with: With::Anything, head: false, far: 0 }
}

const fn kill_with(n: u16, whom: Whom, with: With) -> Goal {
    Goal::Kill { n, whom, map: None, with, head: false, far: 0 }
}

fn place(map: u8) -> &'static str {
    &GROUNDS[map as usize % GROUNDS.len()].name
}

impl Goal {
    /// How many of whatever it is.
    pub fn of(&self) -> u32 {
        match self {
            Goal::Hand(_, n) | Goal::Kill { n, .. } | Goal::Out { n, .. } => *n as u32,
            Goal::By(..) => 1,
            Goal::Richer(n) => *n,
        }
    }

    pub fn says(&self) -> String {
        match self {
            Goal::Hand(id, n) => format!("Hand over {}, found in a raid", if *n > 1 { format!("{n} x {}", id.def().name) } else { id.def().name.into() }),
            Goal::Kill { n, whom, map, with, head, far } => {
                let who = match (whom, *n) {
                    (Whom::Anybody, 1) => "anybody".into(),
                    (Whom::Anybody, n) => format!("{n} of anybody"),
                    (Whom::Players, 1) => "another player".into(),
                    (Whom::Players, n) => format!("{n} other players"),
                    (Whom::Scavs, 1) => "a scav".into(),
                    (Whom::Scavs, n) => format!("{n} scavs"),
                    (Whom::Bosses, 1) => "a boss".into(),
                    (Whom::Bosses, n) => format!("{n} bosses"),
                };
                let mut s = format!("Kill {who}");
                match with {
                    With::Anything => (),
                    With::This(id) => s += &format!(" with the {}", id.def().name),
                    With::Shotgun => s += " with a shotgun",
                    With::Pistol => s += " with a pistol",
                }
                if *head {
                    s += ", in the head";
                }
                if *far > 0 {
                    s += &format!(", from {far} metres or more");
                }
                if let Some(m) = map {
                    s += &format!(", in {}", place(*m));
                }
                s
            }
            Goal::Out { n, map } => {
                let from = map.map_or("a raid".into(), |m| place(m).to_string());
                match (n, map) {
                    (1, _) => format!("Get out of {from}"),
                    (n, None) => format!("Get out of {n} raids"),
                    (n, _) => format!("Get out of {from} {n} times"),
                }
            }
            Goal::By(m, e) => format!("Leave {} by {}", place(*m), GROUNDS[*m as usize].outs[*e as usize].name),
            Goal::Richer(n) => format!("Bring {n} notes' worth out of raids"),
        }
    }

    /// What a raid did for it.
    fn went(&self, w: &Went) -> u32 {
        match self {
            Goal::Hand(..) => 0,
            Goal::Kill { whom, map, with, head, far, .. } => {
                if map.is_some_and(|m| m != w.map) {
                    return 0;
                }
                let one = |k: &&Dead| {
                    let who = match whom {
                        Whom::Anybody => true,
                        Whom::Players => !k.scav && !k.chief,
                        Whom::Scavs => k.scav && !k.chief,
                        Whom::Bosses => k.chief,
                    };
                    who && with.fits(k.with) && (!head || k.part == Part::Head) && k.far >= *far as f32
                };
                w.kills.iter().filter(one).count() as u32
            }
            Goal::Out { map, .. } => (w.by.is_some() && !w.ran && map.is_none_or(|m| m == w.map)) as u32,
            Goal::By(m, e) => (w.map == *m && w.by == Some(*e)) as u32,
            Goal::Richer(_) => if w.by.is_some() { w.worth } else { 0 },
        }
    }
}

/// A raid, as far as any of this goes.
pub struct Went<'a> {
    pub map: u8,
    pub kills: &'a [Dead],
    /// The way out they took, if they got out.
    pub by: Option<u8>,
    pub ran: bool,
    pub worth: u32,
}

/// Something to do for somebody.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub who: u8,
    pub name: Cow<'static, str>,
    pub says: Cow<'static, str>,
    pub goals: Cow<'static, [Goal]>,
    /// The level it opens at.
    pub from: u32,
    pub notes: u32,
    pub xp: u32,
    pub gift: Cow<'static, [(ItemId, u16)]>,
}

#[allow(clippy::too_many_arguments)]
const fn job(who: u8, from: u32, name: &'static str, says: &'static str, goals: &'static [Goal], notes: u32, xp: u32, gift: &'static [(ItemId, u16)]) -> Job {
    Job { who, name: Cow::Borrowed(name), says: Cow::Borrowed(says), goals: Cow::Borrowed(goals), from, notes, xp, gift: Cow::Borrowed(gift) }
}

use {Goal::*, Whom::*};

const MARA: u8 = 0;
const CORWIN: u8 = 1;
const VARLEY: u8 = 2;
const MAGDA: u8 = 3;
const TALLOW: u8 = 4;
const CRISPIN: u8 = 10;
const STRAND: u8 = 11;
const TAM: u8 = 18;

/// Everybody's, in the order they'll ask.
pub const JOBS: &[Job] = &[
    job(MARA, 1, "Clean hands", "I've run out of the simplest thing there is. You'd be surprised who dies of that.", &[Hand(Bandage, 5), Hand(Soap, 2)], 300, 600, &[(Medkit, 1)]),
    job(MARA, 3, "Shortages", "Everybody wants it and nobody's making it. Look in the clinics. Look in the cars.", &[Hand(Painkillers, 3), Hand(Medkit, 2)], 700, 1400, &[(SurgicalKit, 1)]),
    job(MARA, 6, "House call", "There's a man in the abbey fields who won't come in. See if the road's safe, would you?", &[Out { n: 2, map: Some(2) }, kill_in(6, Scavs, 2)], 1200, 2600, &[(Adrenaline, 2)]),
    job(MARA, 11, "First, do no harm", "I never asked you to like it. They took a stretcher party on Tuesday.", &[kill(8, Players)], 3000, 6500, &[(MedCase, 1), (MendPen, 2)]),
    job(MARA, 18, "The cold chain", "It has to be kept cold, and it has to be all of it.", &[Hand(SalineDrip, 4), Hand(CourserPen, 2), Hand(Adrenaline, 3)], 5000, 11000, &[(OxPen, 3), (HawkPen, 3)]),
    job(CORWIN, 1, "First day", "You any good? Everybody says yes. Go and come back.", &[kill(5, Scavs), Out { n: 1, map: None }], 400, 800, &[(Mr133, 1), (Ammo12g, 20)]),
    job(CORWIN, 2, "Spares", "I don't care what state they're in. I'll have them for the springs.", &[Hand(Aks74u, 2)], 900, 1500, &[(Mag545x30, 3), (Ammo545, 60)]),
    job(CORWIN, 5, "Ironworks", "They've got into the steelworks and they're not there for the steel.", &[kill_in(12, Scavs, 0)], 1300, 2800, &[(Rifle, 1), (MagAkm, 2)]),
    job(CORWIN, 9, "The old country's rifle", "If you're going to carry it, carry it properly.", &[kill_with(6, Players, With::This(Rifle))], 3000, 6000, &[(Suppressor762, 1)]),
    job(CORWIN, 16, "Boss of bosses", "Somebody has to be top of the heap. I'd as soon it was nobody.", &[kill(3, Bosses)], 7000, 14000, &[(Rpk74, 1), (Ammo545Ap, 60)]),
    job(VARLEY, 1, "Brass", "Everything that goes bang, I'll find a home for.", &[Hand(Ammo9, 60)], 300, 600, &[(PistolMag, 3)]),
    job(VARLEY, 4, "Sidearm", "Anybody can hit something with a rifle.", &[kill_with(5, Anybody, With::Pistol)], 900, 2000, &[(AmmoCase, 1)]),
    job(VARLEY, 8, "Quartermaster", "They're still drawing rations up at the fort. Go and see what else they're drawing.", &[Out { n: 2, map: Some(3) }, Hand(Ammo556, 90)], 2200, 5000, &[(M4Mag, 4), (Ammo762x51, 40)]),
    job(VARLEY, 14, "Between the eyes", "It's the only place left that isn't covered in steel.", &[Kill { n: 6, whom: Players, map: None, with: With::Anything, head: true, far: 0 }], 4500, 9500, &[(Ammo762Ap, 60), (Ammo545Ap, 60)]),
    job(MAGDA, 1, "Bits and bobs", "It's always the little things you can't get.", &[Hand(Nails, 4), Hand(Screws, 4)], 300, 600, &[(SlingBag, 1), (FuelCan, 1)]),
    job(MAGDA, 3, "Mending", "I could fix most of it with tape. That's the truth.", &[Hand(DuctTape, 3), Hand(CopperWire, 2)], 700, 1400, &[(HikingPack, 1)]),
    job(MAGDA, 7, "Lights out at the harbour", "The harbour lamps ran off a cellar full of batteries. Nobody's using them now.", &[Hand(CarBattery, 2), Out { n: 1, map: Some(1) }], 1800, 3800, &[(AssaultPack, 1)]),
    job(MAGDA, 12, "Good business", "It's not greed. Greed's when it's other people.", &[Richer(25_000)], 4000, 8000, &[(RaidPack, 1), (GasCylinder, 1)]),
    job(TALLOW, 1, "On the books", "Guns out, guns in. I like to see it balance.", &[Hand(Pistol, 2)], 400, 700, &[(M1911, 1), (M1911Mag, 2)]),
    job(TALLOW, 5, "Close work", "Sterling. Lovely thing. Somebody ought to be using it.", &[kill_with(8, Anybody, With::This(Sterling))], 1300, 2800, &[(Mp5, 1), (Mp5Mag, 2)]),
    job(TALLOW, 10, "Repossession", "Those rifles were lent. I've got it written down.", &[Hand(M4, 1), Hand(L85, 1)], 3500, 6500, &[(M4, 1), (M4Mag, 3)]),
    job(TALLOW, 15, "Competition", "There's another buyer in Queenswell. There shouldn't be.", &[kill_in(8, Players, 4)], 5500, 11000, &[(Slr, 1), (SlrMag20, 3)]),
    job(CRISPIN, 2, "Glass", "People drop them. People leave them on dashboards. You wouldn't credit it.", &[Hand(FieldGlasses, 1)], 600, 1000, &[(RedDot, 1)]),
    job(CRISPIN, 6, "Zeroed", "A sight's no better than whoever's behind it.", &[Kill { n: 4, whom: Anybody, map: None, with: With::Anything, head: false, far: 100 }], 1500, 3200, &[(HoloSight, 1), (Bipod, 1)]),
    job(CRISPIN, 13, "Long view", "A hundred and fifty. I'll want to hear about the wind.", &[Kill { n: 3, whom: Players, map: None, with: With::Anything, head: false, far: 150 }], 4500, 9000, &[(PrismSight, 1), (Suppressor762, 1)]),
    job(STRAND, 2, "Hard hats", "They're no use to the dead. Bring them back.", &[Hand(SteelHelmet, 2)], 600, 1000, &[(SoftVest, 1)]),
    job(STRAND, 6, "Hold the line", "Go in, stay in, come out. Do it until it's dull.", &[Out { n: 5, map: None }], 1500, 3200, &[(PlateCarrier, 1)]),
    job(STRAND, 12, "Deserters", "My own people, some of them. That's why it's you I'm asking.", &[kill_in(15, Scavs, 3), kill_in(1, Bosses, 3)], 4500, 9000, &[(ArmorCarrier, 1), (AssaultHelmet, 1)]),
    job(TAM, 1, "Vermin", "They come in over the wall. You'll want something with a bit of spread.", &[kill_with(5, Scavs, With::Shotgun)], 400, 800, &[(Choke, 1), (Ammo12g, 30)]),
    job(TAM, 4, "A full tube", "I'd do it myself if it weren't for the knee.", &[Hand(Mr133, 2), kill_with(3, Players, With::Shotgun)], 1200, 2600, &[(ShellTube, 1), (Ammo12gSlug, 20)]),
    job(TAM, 10, "Clearing the house", "Room by room. Same as birds, only they shoot back.", &[kill_with(12, Players, With::Shotgun)], 3500, 7500, &[(Saiga12, 1), (SaigaMag, 4), (RedDot, 1)]),
];

pub const DAILY: usize = 3;

/// How far somebody is with one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct On {
    pub job: Job,
    /// Its place in `JOBS`, or none if it's one of the day's or the week's.
    pub n: Option<u8>,
    /// When it's no good any more.
    pub until: Option<u64>,
    pub got: Vec<u32>,
    /// Paid for.
    pub over: bool,
}

impl On {
    fn new(job: Job, n: Option<u8>, until: Option<u64>) -> Self {
        Self { got: vec![0; job.goals.len()], job, n, until, over: false }
    }

    /// What it does for how you stand with them, in hundredths.
    pub fn thanks(&self) -> u16 {
        match (self.n, self.job.from) {
            (Some(_), 0..=2) => 5,
            (Some(_), 3..=7) => 8,
            (Some(_), 8..=14) => 12,
            (Some(_), _) => 20,
            // (The week's comes with something.)
            (None, ..) => 1 + 2 * !self.job.gift.is_empty() as u16,
        }
    }

    pub fn ready(&self) -> bool {
        !self.over && self.job.goals.iter().zip(&self.got).all(|(g, n)| *n >= g.of())
    }
}

/// All somebody's done and is doing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jobs {
    pub on: Vec<On>,
    /// Places in `JOBS`.
    pub done: Vec<u8>,
    /// The day and week they were last given fresh ones.
    pub day: u32,
    pub week: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Do {
    /// Give what's in the stash for the goal in that place, of the job in that place.
    Hand(u8, u8),
    Collect(u8),
}

fn week(day: u32) -> u32 {
    (day + 3) / 7
}

/// One made up on the spot, about as hard as `level` ought to have it, and `k` times as long.
fn made_up(rng: &mut StdRng, level: u32, k: u32, which: u32) -> Job {
    let hard = 1 + level / 8;
    let map = rng.random_range(0..GROUNDS.len()) as u8;
    let n = |a: u32| (a * k) as u16;
    let some = [Bandage, Painkillers, CannedStew, Water, Nails, Screws, DuctTape, CopperWire, Soap, SparkPlugs, Rope, Medkit];
    let (goal, name, worth) = match which % 4 {
        0 => {
            let id = *some.choose(rng).unwrap_or(&Nails);
            let many = n(rng.random_range(2..=3) + hard / 3);
            (Hand(id, many), "Wanted", id.value() * many as u32 * 2)
        }
        1 => {
            let many = n(3 + hard);
            (if rng.random_bool(0.5) { kill_in(many, Scavs, map) } else { kill(many + 2, Scavs) }, "Fewer of them", 70 * many as u32)
        }
        2 => (Out { n: n(1 + hard / 3), map: rng.random_bool(0.5).then_some(map) }, "There and back", 250 * k),
        _ if level >= 5 => (kill(n(1 + hard / 2), Players), "Somebody's rival", 260 * k * (1 + hard / 2)),
        _ => (Richer(1500 * k), "Worth the trip", 260 * k),
    };
    let who = *[MARA, CORWIN, VARLEY, MAGDA, TALLOW, CRISPIN, STRAND, TAM].choose(rng).unwrap_or(&MARA);
    let notes = (200 + worth + 40 * level) * if k > 1 { 5 } else { 4 } / 4;
    let gift: &'static [(ItemId, u16)] = match (k > 1, hard) {
        (false, _) => &[],
        (_, 1) => &[(Medkit, 1), (AmmoCase, 1)],
        (_, 2) => &[(GoldWatch, 1), (Adrenaline, 1)],
        _ => &[(GoldBar, 1)],
    };
    Job { who, name: name.into(), says: "".into(), goals: vec![goal].into(), from: 1, notes, xp: (300 + 60 * level) * k, gift: gift.into() }
}

impl Jobs {
    /// How many of the traders' own they've done. (Not the day's and the week's.)
    pub fn finished(&self) -> u32 {
        self.done.len() as u32
    }

    /// Give out whatever's open to them by now and take back what's out of date. `who` is theirs
    /// and nobody else's. Whether anything's different.
    pub fn settle(&mut self, now: u64, level: u32, who: u64) -> bool {
        let today = day(now);
        let had = self.on.len();
        self.on.retain(|o| o.until.is_none_or(|u| u > now));
        let mut fresh = had != self.on.len();
        let mut give = |on: &mut Vec<On>, seed: u64, many: usize, k: u32, until: u32| {
            let rng = &mut StdRng::seed_from_u64(who ^ seed);
            let mut kinds: Vec<u32> = (0..4).collect();
            kinds.shuffle(rng);
            for kind in kinds.into_iter().take(many) {
                on.push(On::new(made_up(rng, level, k, kind), None, Some(until as u64 * 86_400)));
            }
            fresh = true;
        };
        if self.day != today {
            self.day = today;
            give(&mut self.on, today as u64, DAILY, 1, today + 1);
        }
        if self.week != week(today) {
            self.week = week(today);
            give(&mut self.on, (today as u64) << 24, 1, 4, self.week * 7 + 4);
        }
        for (n, j) in JOBS.iter().enumerate() {
            let n = n as u8;
            // The one before it, of the same person's.
            let after = JOBS[..n as usize].iter().rposition(|b| b.who == j.who);
            let open = j.from <= level && after.is_none_or(|a| self.done.contains(&(a as u8)));
            if open && !self.done.contains(&n) && !self.on.iter().any(|o| o.n == Some(n)) {
                self.on.push(On::new(j.clone(), Some(n), None));
                fresh = true;
            }
        }
        fresh
    }

    /// Somebody's back from a raid, or isn't.
    pub fn went(&mut self, w: &Went) {
        for o in self.on.iter_mut().filter(|o| !o.over) {
            for (g, n) in o.job.goals.iter().zip(&mut o.got) {
                *n = (*n + g.went(w)).min(g.of());
            }
        }
    }

    /// What there is in the stash that would do for a goal, by number, and how many that makes.
    pub fn could(goal: &Goal, stash: &Grid, found: &[u32]) -> Vec<(u32, u16)> {
        let Goal::Hand(id, _) = goal else { return Vec::new() };
        // (Things that stack aren't kept track of one by one.)
        stash.items.iter().map(|p| &p.item).filter(|i| i.id == *id && (i.id.def().stack > 1 || found.contains(&i.uid)) && i.inside.as_ref().is_none_or(|g| g.items.is_empty())).map(|i| (i.uid, i.count)).collect()
    }

    pub fn hand(&mut self, n: u8, goal: u8, stash: &mut Grid, found: &[u32]) -> Result<(), String> {
        let o = self.on.get_mut(n as usize).filter(|o| !o.over).ok_or("That one's gone.")?;
        let g = o.job.goals.get(goal as usize).ok_or("That one's gone.")?;
        let mut wants = g.of().saturating_sub(o.got[goal as usize]) as u16;
        let have = Self::could(g, stash, found);
        if have.is_empty() || wants == 0 {
            return Err("You've none in your stash that you found yourself.".into());
        }
        for (uid, count) in have {
            let some = count.min(wants);
            if some == 0 {
                break;
            }
            if let Some(at) = stash.items.iter().position(|p| p.item.uid == uid) {
                if some == count {
                    stash.items.remove(at);
                } else {
                    stash.items[at].item.count -= some;
                }
                wants -= some;
                o.got[goal as usize] += some as u32;
            }
        }
        Ok(())
    }

    /// Paid: what's owed, if there's somewhere to put it. Whose it was, and what they learn from it.
    /// Be paid for it: whose it was, what you've learned, and how much more they think of you.
    pub fn collect(&mut self, n: u8, stash: &mut Grid) -> Result<(u8, u32, u16), String> {
        let o = self.on.get_mut(n as usize).filter(|o| o.ready()).ok_or("That isn't done yet.")?;
        let mut all: Vec<Item> = Vec::new();
        for (id, many) in o.job.gift.iter().copied().chain([(Cash, o.job.notes as u16)]) {
            let mut left = many;
            while left > 0 {
                let some = left.min(id.def().stack.max(1));
                all.push(Item::new(id, some));
                left -= some;
            }
        }
        if !super::after::put_away(&all, stash) {
            return Err("There's no room for it in your stash.".into());
        }
        o.over = true;
        let paid = (o.job.who, o.job.xp, o.thanks());
        if let Some(j) = o.n {
            self.done.push(j);
            self.on.remove(n as usize);
        }
        Ok(paid)
    }

    /// Whether anybody owes them anything.
    pub fn owed(&self) -> bool {
        self.on.iter().any(On::ready)
    }

    pub fn of(&self, who: u8) -> impl Iterator<Item = (usize, &On)> {
        self.on.iter().enumerate().filter(move |(_, o)| o.job.who == who && who != ROWAN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 20_000 * 86_400 + 5000;

    #[test]
    fn they_can_all_be_done() {
        let rng = &mut StdRng::seed_from_u64(1);
        let mut there = std::collections::HashSet::new();
        for t in crate::items::LootTable::ALL {
            for _ in 0..1500 {
                there.extend(crate::items::roll_loot(t, rng).iter().map(|i| i.id));
            }
        }
        for j in JOBS {
            assert!(super::super::market::stall(j.who).is_some(), "{}", j.name);
            assert!(j.notes <= u16::MAX as u32 && j.xp > 0);
            for g in j.goals.iter() {
                assert!(g.of() > 0 && !g.says().is_empty());
                if let Hand(id, _) = g {
                    assert!(there.contains(id), "nobody finds a {id:?}, for {}", j.name);
                }
            }
        }
        // In order, each no sooner than the last.
        for (n, j) in JOBS.iter().enumerate() {
            assert!(JOBS[..n].iter().filter(|b| b.who == j.who).all(|b| b.from <= j.from), "{}", j.name);
        }
    }

    #[test]
    fn theres_some_every_day_and_one_a_week() {
        let mut j = Jobs::default();
        assert!(j.settle(NOW, 1, 7) && !j.settle(NOW + 60, 1, 7));
        let made = |j: &Jobs| j.on.iter().filter(|o| o.n.is_none()).cloned().collect::<Vec<_>>();
        assert_eq!(made(&j).len(), DAILY + 1);
        let mut other = Jobs::default();
        other.settle(NOW, 1, 7);
        assert_eq!(j, other, "the same whenever they look");
        other = Jobs::default();
        other.settle(NOW, 1, 8);
        assert_ne!(made(&j), made(&other));
        let mut most = 0;
        for d in 1..30 {
            j.settle(NOW + d * 86_400, 1, 7);
            most = most.max(made(&j).len());
            assert_eq!(made(&j).len(), DAILY + 1, "day {d}");
        }
        assert_eq!(most, DAILY + 1);
    }

    #[test]
    fn one_leads_to_another() {
        let mut j = Jobs::default();
        j.settle(NOW, 1, 7);
        let at = |j: &Jobs, name: &str| j.on.iter().position(|o| o.job.name == name);
        let n = at(&j, "First day").unwrap();
        assert!(at(&j, "Spares").is_none());
        let k = Dead { name: "Somebody".into(), scav: true, chief: false, with: Rifle, part: Part::Chest, far: 20.0, at: 60 };
        let kills = vec![k; 5];
        j.went(&Went { map: 0, kills: &kills, by: None, ran: false, worth: 0 });
        assert!(!j.on[n].ready(), "they've to get out as well");
        j.went(&Went { map: 0, kills: &[], by: Some(0), ran: false, worth: 10 });
        assert!(j.on[n].ready() && j.owed());
        let mut stash = Grid::new(9, 28);
        assert_eq!(j.collect(n as u8, &mut stash).unwrap(), (CORWIN, 800, 5));
        assert!(stash.items.iter().any(|p| p.item.id == Mr133));
        j.settle(NOW, 2, 7);
        assert!(at(&j, "Spares").is_some() && at(&j, "First day").is_none());
        // Found, not bought.
        let n = at(&j, "Spares").unwrap();
        let (a, b) = (Item::new(Aks74u, 1), Item::new(Aks74u, 1));
        let found = [a.uid];
        stash.insert(a);
        stash.insert(b);
        j.hand(n as u8, 0, &mut stash, &found).unwrap();
        assert_eq!(j.on[n].got[0], 1);
        assert!(j.hand(n as u8, 0, &mut stash, &found).is_err());
    }
}
