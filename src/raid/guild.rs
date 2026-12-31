//! Guilds: people who keep a hall between them, with a door in it to everybody's hideout. What a
//! guild is, what its hall can have in it and what that does for whoever's in it, and who may do
//! what. The server keeps them, and works out what comes of anything that's asked for here.

use super::{
    decor::{Change, Decor, Got, Own, Put, Thing},
    hideout::{Good, HOUR, Needs, Spot, have},
};
use crate::items::{Grid, Inventory, ItemId, ItemId::*};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// What it takes to start one: money, and to have learned a bit first.
pub const FOUNDING: u32 = 25_000;
pub const FOUNDER: u8 = 5;
/// The most letters there can be in a name, and in the short of it.
pub const NAME: usize = 20;
pub const TAG: usize = 4;
/// Doors along the passage.
pub const DOORS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Rank {
    /// In it, and that's all.
    #[default]
    Member,
    /// Lets people in, puts things up and moves them about.
    Officer,
    /// Whose it is. There's only one.
    Head,
}

impl Rank {
    pub fn name(self) -> &'static str {
        match self {
            Rank::Member => "Member",
            Rank::Officer => "Officer",
            Rank::Head => "Head",
        }
    }
}

/// Where somebody is just now.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Here {
    #[default]
    Off,
    /// Playing, but not on a raid.
    In,
    /// In the hall.
    Hall,
    Raid,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    pub rank: Rank,
    pub level: u8,
    /// Which of the doors is theirs.
    pub door: u8,
    pub since: u64,
    /// What everything they've handed in was worth, and what they've done for the guild's jobs.
    pub gave: u32,
    pub helped: u32,
    /// (Only as told to a game: nobody's anywhere in what's kept.)
    #[serde(skip_serializing_if = "off")]
    pub here: Here,
}

fn off(h: &Here) -> bool {
    *h == Here::Off
}

/// What a hall can have in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Wing {
    Passage,
    Stores,
    Radio,
    Workshop,
    Infirmary,
    Counter,
    Armoury,
    Mess,
}

pub struct Step {
    /// How far the guild has to have got.
    pub rank: u8,
    pub secs: u32,
    pub needs: Needs,
    pub gives: &'static str,
}

const fn step(rank: u8, secs: u32, needs: Needs, gives: &'static str) -> Step {
    Step { rank, secs, needs, gives }
}

impl Wing {
    pub const ALL: [Wing; 8] = [Wing::Passage, Wing::Stores, Wing::Radio, Wing::Workshop, Wing::Infirmary, Wing::Counter, Wing::Armoury, Wing::Mess];

    pub fn name(self) -> &'static str {
        match self {
            Wing::Passage => "Passage",
            Wing::Stores => "Stores",
            Wing::Radio => "Radio room",
            Wing::Workshop => "Workshop",
            Wing::Infirmary => "Infirmary",
            Wing::Counter => "Trading desk",
            Wing::Armoury => "Armoury",
            Wing::Mess => "Mess",
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Wing::Passage => "Everybody's hideout opens off it. Dig further, and there's room for more of you.",
            Wing::Stores => "What's in here is everybody's. Carry it in, carry it out. It's written down who did.",
            Wing::Radio => "A set that's always on, and somebody who knows the boatmen.",
            Wing::Workshop => "Between you there's every tool there is. What you make at home takes less time.",
            Wing::Infirmary => "Clean beds, and somebody awake. You mend quicker at home.",
            Wing::Counter => "The market knows you by the guild's name, and takes less for it.",
            Wing::Armoury => "Racks, a bench, and people who can put a rifle right. Repairs cost less.",
            Wing::Mess => "A long table. You learn more from a raid when there's somebody to tell.",
        }
    }

    /// What goes up in the hall for it, borrowed from the hideout.
    pub fn looks(self) -> Option<Spot> {
        Some(match self {
            Wing::Passage => return None,
            Wing::Stores => Spot::Stash,
            Wing::Radio => Spot::Intel,
            Wing::Workshop => Spot::Workbench,
            Wing::Infirmary => Spot::Laboratory,
            Wing::Counter => Spot::Library,
            Wing::Armoury => Spot::Rack,
            Wing::Mess => Spot::Kitchen,
        })
    }

    pub fn steps(self) -> &'static [Step] {
        match self {
            Wing::Passage => const { &[
                step(2, 12 * HOUR, &[(Cash, 10_000), (Wood, 400), (Stone, 600), (Cement, 8), (Sledgehammer, 2)], "Room for 8 of you"),
                step(4, 24 * HOUR, &[(Cash, 30_000), (Planks, 40), (Stone, 1200), (Cement, 20), (SteelPipe, 20), (AngleGrinder, 3)], "Room for 12 of you"),
                step(7, 36 * HOUR, &[(Cash, 60_000), (Planks, 60), (MetalParts, 400), (Cement, 40), (QuarryCharge, 10), (ArmouredCable, 6)], "Room for 16 of you"),
            ] },
            Wing::Stores => const { &[
                step(1, HOUR, &[(Wood, 200), (Nails, 10), (Bolts, 6)], "Shelves for everybody: 12 rows"),
                step(3, 12 * HOUR, &[(Cash, 15_000), (Planks, 30), (MetalParts, 150), (Padlock, 6)], "24 rows"),
                step(6, 24 * HOUR, &[(Cash, 45_000), (MetalParts, 400), (HexNuts, 30), (StrongBox, 1), (JunkBox, 1)], "40 rows"),
            ] },
            Wing::Radio => const { &[
                step(1, 4 * HOUR, &[(Cash, 5_000), (HandRadio, 6), (Batteries, 8), (CopperWire, 10)], "10% less wait to go in as a scav"),
                step(4, 12 * HOUR, &[(Cash, 20_000), (SignalCable, 8), (RadioValves, 6), (WorkingScreen, 3)], "20% less wait"),
                step(6, 24 * HOUR, &[(Cash, 50_000), (SignalAmp, 3), (PictureSender, 2), (DataCassette, 6), (LaptopComputer, 4)], "30% less wait, and insured things come back 10% sooner"),
            ] },
            Wing::Workshop => const { &[
                step(2, 6 * HOUR, &[(Cash, 7_500), (Planks, 10), (ToolRoll, 4), (Screws, 20)], "Things take 5% less time to make"),
                step(4, 12 * HOUR, &[(Cash, 22_500), (AngleGrinder, 4), (HandDrill, 6), (Multimeter, 4), (WorkshopManual, 6)], "10% less"),
                step(7, 24 * HOUR, &[(Cash, 55_000), (ElectricMotor, 10), (PowerFilter, 4), (PhaseConverter, 6), (Multitool, 8)], "15% less"),
            ] },
            Wing::Infirmary => const { &[
                step(2, 6 * HOUR, &[(Cash, 7_500), (Bandage, 30), (SurgicalSpirit, 8), (Towel, 10), (Soap, 10)], "You mend 10% quicker at home"),
                step(5, 12 * HOUR, &[(Cash, 22_500), (Scalpels, 4), (Syringes, 20), (SalineBottle, 10), (Thermometer, 6)], "20% quicker"),
                step(8, 24 * HOUR, &[(Cash, 55_000), (Defibrillator, 2), (Microscope, 2), (Ventilator, 1), (BloodPlasma, 10)], "30% quicker"),
            ] },
            Wing::Counter => const { &[
                step(3, 6 * HOUR, &[(Cash, 15_000), (Planks, 16), (WritingPaper, 10), (RubberStamp, 4)], "The market takes 5% less for itself"),
                step(5, 12 * HOUR, &[(Cash, 37_500), (SilverSpoons, 4), (CarriageClock, 1), (Banknotes, 20)], "10% less"),
                step(8, 24 * HOUR, &[(Cash, 60_000), (GoldBar, 4), (BearerBonds, 6), (GiltCockerel, 3), (OilPainting, 2)], "15% less"),
            ] },
            Wing::Armoury => const { &[
                step(2, 6 * HOUR, &[(Cash, 7_500), (Planks, 12), (GunOil, 10), (CleaningKit, 6)], "Repairs cost 5% less"),
                step(5, 12 * HOUR, &[(Cash, 25_000), (GunBits, 12), (SpringSet, 10), (FileSet, 6), (SteelPipe, 20)], "10% less"),
                step(8, 24 * HOUR, &[(Cash, 60_000), (PlateKit, 4), (AramidCloth, 10), (Thermite, 2), (WeaponCase, 1)], "15% less"),
            ] },
            Wing::Mess => const { &[
                step(1, 4 * HOUR, &[(Cash, 4_000), (Planks, 12), (Kettle, 2), (FryingPan, 3), (MessTin, 8)], "You learn 2% more from every raid"),
                step(3, 12 * HOUR, &[(Cash, 15_000), (CookeryBook, 3), (GasCylinder, 4), (BrownAle, 24), (Sugar, 12)], "4% more"),
                step(6, 24 * HOUR, &[(Cash, 40_000), (OldWhisky, 10), (Decanter, 3), (VinylRecord, 12), (Violin, 1)], "6% more"),
            ] },
        }
    }
}

/// What the guild's after this week, between you.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Aim {
    Scavs,
    Players,
    Bosses,
    /// Get out alive.
    Out,
    /// What's carried out is worth so much.
    Worth,
    /// Handed in, wherever it came from.
    Hand(ItemId),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Task {
    pub aim: Aim,
    pub need: u32,
    pub done: u32,
    /// Who did how much of it.
    pub by: Vec<(String, u32)>,
    /// What the guild learns by it, and what's shared out among whoever helped.
    pub xp: u32,
    pub pay: u32,
}

impl Task {
    pub fn says(&self) -> String {
        match self.aim {
            Aim::Scavs => format!("Kill {} scavs", self.need),
            Aim::Players => format!("Kill {} other players", self.need),
            Aim::Bosses => format!("Kill {} of the ones with names", self.need),
            Aim::Out => format!("Get out alive {} times", self.need),
            Aim::Worth => format!("Carry out {} notes' worth", self.need),
            Aim::Hand(id) => format!("Hand in {} x {}", self.need, id.def().name.to_lowercase()),
        }
    }

    pub fn over(&self) -> bool {
        self.done >= self.need
    }

    /// Somebody's done some of it. How much of that counted.
    pub fn help(&mut self, who: &str, n: u32) -> u32 {
        let n = n.min(self.need.saturating_sub(self.done));
        if n > 0 {
            self.done += n;
            match self.by.iter_mut().find(|b| b.0 == who) {
                Some(b) => b.1 += n,
                None => self.by.push((who.into(), n)),
            }
        }
        n
    }

    /// What somebody's share of the money is.
    pub fn share(&self, who: &str) -> u32 {
        let by = self.by.iter().find(|b| b.0 == who).map_or(0, |b| b.1) as u64;
        (self.pay as u64 * by / self.need.max(1) as u64) as u32
    }
}

/// Which week it is, from Monday.
pub fn week(now: u64) -> u32 {
    ((now + 3 * 86_400) / (7 * 86_400)) as u32
}

/// What a guild of that many's asked for in a week.
pub fn tasks(id: u32, week: u32, many: usize) -> Vec<Task> {
    let mut dice = StdRng::seed_from_u64((id as u64) << 32 | week as u64);
    let n = many.clamp(2, DOORS) as u32;
    let new = |aim, need: u32, xp: u32, pay: u32| Task { aim, need, done: 0, by: Vec::new(), xp: xp * n, pay: pay * n };
    let fight = match dice.random_range(0..5) {
        0 | 1 => new(Aim::Scavs, n * 12, 1400, 5000),
        2 => new(Aim::Bosses, n, 2000, 7000),
        _ => new(Aim::Players, n * 3, 2000, 7000),
    };
    let carry = if dice.random_bool(0.5) { new(Aim::Out, n * 5, 1500, 5000) } else { new(Aim::Worth, n * 25_000, 1700, 5500) };
    const WANTED: &[(ItemId, u32)] = &[
        (SparkPlugs, 6), (CopperWire, 6), (Bolts, 10), (HexNuts, 10), (EcoLamp, 6), (MotorOil, 3), (DuctTape, 4), (Capacitors, 4), (Relay, 3), (HandPhone, 3), (HardDrive, 2), (CircuitBoard, 4),
        (Antibiotics, 2), (SurgicalSpirit, 3), (Syringes, 5), (Fleece, 2), (NylonCloth, 2), (GunBits, 2), (Gunpowder, 3), (OldWhisky, 1), (CoffeeTin, 2), (TeaTin, 3), (Fuses, 6), (LooseOil, 3), (IntelFolder, 1), (GraphicsCard, 1),
    ];
    let (id, each) = *WANTED.choose(&mut dice).unwrap_or(&WANTED[0]);
    vec![fight, carry, new(Aim::Hand(id), n * each, 1500, 6000)]
}

/// How far a guild's got by what it's learned: its level, how far into it, and how long that is.
pub fn level(xp: u32) -> (u8, u32, u32) {
    const TO: [u32; 9] = [8_000, 20_000, 40_000, 70_000, 110_000, 160_000, 230_000, 320_000, 450_000];
    let mut left = xp;
    for (i, n) in TO.iter().enumerate() {
        if left < *n {
            return (i as u8 + 1, left, *n);
        }
        left -= n;
    }
    (10, 0, 0)
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Guild {
    pub id: u32,
    pub name: String,
    pub tag: String,
    /// What's painted on the wall over the table, and what colour the cloth is.
    pub mark: u8,
    pub colour: u8,
    pub who: Vec<Member>,
    /// Who'd like to be let in, and who's been asked.
    pub asking: Vec<String>,
    pub asked: Vec<String>,
    pub xp: u32,
    pub up: Vec<(Wing, u8)>,
    /// What's going up, and when it's done.
    pub rising: Vec<(Wing, u64)>,
    /// What's been handed in for the next of each.
    pub given: Vec<(Wing, Vec<(ItemId, u16)>)>,
    pub decor: Decor,
    pub week: u32,
    pub jobs: Vec<Task>,
    /// Anybody can take things out of the stores, not only officers.
    pub open: bool,
    /// The last things that happened, newest last.
    pub log: Vec<(u64, String)>,
}

pub const COLOURS: [(&str, [f32; 3]); 8] = [
    ("Red", [0.42, 0.05, 0.04]),
    ("Green", [0.07, 0.20, 0.09]),
    ("Blue", [0.05, 0.12, 0.30]),
    ("Ochre", [0.52, 0.32, 0.05]),
    ("Black", [0.03, 0.03, 0.035]),
    ("Grey", [0.26, 0.27, 0.28]),
    ("Purple", [0.20, 0.06, 0.24]),
    ("White", [0.62, 0.60, 0.54]),
];

/// Something asked for.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Do {
    Found { name: String, tag: String },
    /// Ask to be let into one, by the short of its name.
    Knock(String),
    Invite(String),
    /// Say yes or no to one that's asked you.
    Answer(u32, bool),
    /// Say yes or no to somebody who's asked.
    Let(String, bool),
    /// Put somebody out, or leave if that's you.
    Out(String),
    Rank(String, Rank),
    /// Hand in whatever you've got that something's still short of.
    Hand(Wing),
    /// The same, for one of the week's jobs.
    Help(u8),
    Build(Wing),
    Open(bool),
    Mark { mark: u8, colour: u8 },
    Decorate(Change),
}

/// Somewhere to be, out of a raid.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
pub enum Where {
    /// The menus, or your own hideout by yourself.
    #[default]
    Home,
    Hall,
    /// Somebody's hideout: theirs, or yours with people in it.
    Of(String),
}

/// What's known about guilds here.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub guild: Option<Guild>,
    /// Who's asked you to join: which guild, and its name.
    pub asked: Vec<(u32, String)>,
    /// Who you've asked.
    pub knocked: Option<String>,
}

/// A name that'll do, tidied up, or why it won't.
pub fn named(name: &str, tag: &str) -> Result<(String, String), String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let tag = tag.trim().to_uppercase();
    let n = name.chars().count();
    if !(3..=NAME).contains(&n) || !name.chars().all(|c| c.is_ascii_alphanumeric() || " '-.&".contains(c)) || !name.chars().any(char::is_alphabetic) {
        return Err(format!("A name's 3 to {NAME} letters."));
    }
    if !(2..=TAG).contains(&tag.chars().count()) || !tag.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(format!("The short of it's 2 to {TAG} letters or numbers."));
    }
    Ok((name, tag))
}

impl Guild {
    pub fn member(&self, name: &str) -> Option<&Member> {
        self.who.iter().find(|m| m.name == name)
    }

    pub fn rank(&self, name: &str) -> Option<Rank> {
        self.member(name).map(|m| m.rank)
    }

    pub fn level(&self, w: Wing) -> u8 {
        self.up.iter().find(|u| u.0 == w).map_or(0, |u| u.1)
    }

    /// How many there's room for.
    pub fn room(&self) -> usize {
        [5, 8, 12, DOORS][self.level(Wing::Passage).min(3) as usize]
    }

    /// Rows of ten in the stores.
    pub fn rows(&self) -> u8 {
        [0, 12, 24, 40][self.level(Wing::Stores).min(3) as usize]
    }

    /// The next step of something, if there is one.
    pub fn next(&self, w: Wing) -> Option<&'static Step> {
        w.steps().get(self.level(w) as usize)
    }

    pub fn given(&self, w: Wing, id: ItemId) -> u16 {
        self.given.iter().find(|g| g.0 == w).and_then(|g| g.1.iter().find(|i| i.0 == id)).map_or(0, |i| i.1)
    }

    /// What's still short for the next of something.
    pub fn short(&self, w: Wing) -> Vec<(ItemId, u16)> {
        self.next(w).map_or(&[][..], |s| s.needs).iter().map(|(id, n)| (*id, n - self.given(w, *id).min(*n))).filter(|s| s.1 > 0).collect()
    }

    /// How much of it's been handed in, going by what it's all worth.
    pub fn share(&self, w: Wing) -> f32 {
        let Some(s) = self.next(w) else { return 1.0 };
        let worth = |id: ItemId, n: u16| id.value().max(1) as f32 * n as f32;
        let all: f32 = s.needs.iter().map(|(id, n)| worth(*id, *n)).sum();
        s.needs.iter().map(|(id, n)| worth(*id, self.given(w, *id).min(*n))).sum::<f32>() / all.max(1.0)
    }

    /// Somewhere between nothing and everything, for how the hall looks.
    pub fn built(&self) -> f32 {
        let all: usize = Wing::ALL.iter().map(|w| w.steps().len()).sum();
        self.up.iter().map(|u| u.1 as usize).sum::<usize>() as f32 / all as f32
    }

    /// Whether `by` can have that done, and if not, why. `level` is how much they've learned.
    pub fn may(&self, d: &Do, by: &str, level: u8, inv: &Inventory, stash: &Grid) -> Result<(), String> {
        let no = |s: &str| Err(s.to_string());
        let me = self.rank(by).ok_or("You're not in it.")?;
        let officer = if me >= Rank::Officer { Ok(()) } else { Err("That's for officers.".to_string()) };
        let head = if me == Rank::Head { Ok(()) } else { Err("That's for whoever's Head.".to_string()) };
        let full = self.who.len() >= self.room();
        match d {
            Do::Found { .. } | Do::Knock(_) | Do::Answer(..) => return no("You're in a guild already."),
            Do::Invite(name) => {
                officer?;
                if full {
                    return no("There's no room. Dig the passage further.");
                }
                if self.member(name).is_some() {
                    return no("They're in it already.");
                }
                if self.asked.len() >= 20 {
                    return no("There are too many people you've not heard back from.");
                }
            }
            Do::Let(name, yes) => {
                officer?;
                if !self.asking.contains(name) {
                    return no("They're not asking any more.");
                }
                if *yes && full {
                    return no("There's no room. Dig the passage further.");
                }
            }
            Do::Out(name) => {
                let them = self.rank(name).ok_or("They're not in it.")?;
                if name == by {
                    if me == Rank::Head && self.who.len() > 1 {
                        return no("Make somebody else Head first.");
                    }
                } else if them >= me {
                    return no("That isn't for you to do.");
                }
            }
            Do::Rank(name, _) => {
                head?;
                if name == by || self.member(name).is_none() {
                    return no("That can't be done.");
                }
            }
            Do::Hand(w) => {
                if self.rising.iter().any(|r| r.0 == *w) {
                    return no("It's going up already.");
                }
                let Some(s) = self.next(*w) else { return no("That's as good as it gets.") };
                if self::level(self.xp).0 < s.rank {
                    return Err(format!("The guild has to be level {} first.", s.rank));
                }
                if !self.short(*w).iter().any(|s| have(s.0, inv, stash) > 0) {
                    return no("You haven't got anything it's short of.");
                }
            }
            Do::Help(n) => {
                let t = self.jobs.get(*n as usize).ok_or("That's last week's.")?;
                let Aim::Hand(id) = t.aim else { return no("That's to be done, not handed in.") };
                if t.over() {
                    return no("That's done.");
                }
                if have(id, inv, stash) == 0 {
                    return no("You haven't got any.");
                }
            }
            Do::Build(w) => {
                officer?;
                let Some(s) = self.next(*w) else { return no("That's as good as it gets.") };
                if self.rising.iter().any(|r| r.0 == *w) {
                    return no("It's going up already.");
                }
                if self::level(self.xp).0 < s.rank {
                    return Err(format!("The guild has to be level {} first.", s.rank));
                }
                if !self.short(*w).is_empty() {
                    return no("It isn't all handed in yet.");
                }
            }
            Do::Open(_) => head?,
            Do::Mark { colour, .. } => {
                head?;
                if *colour as usize >= COLOURS.len() {
                    return no("There's no such colour.");
                }
            }
            Do::Decorate(c) => {
                officer?;
                self.decor.may(*c, &Got::hall(&self.up), level, inv, stash)?;
            }
        }
        Ok(())
    }

    /// Put things up that are due, and start the week again if it's a new one.
    pub fn settle(&mut self, now: u64) {
        let done: Vec<Wing> = self.rising.iter().filter(|r| r.1 <= now).map(|r| r.0).collect();
        self.rising.retain(|r| r.1 > now);
        for w in done {
            match self.up.iter_mut().find(|u| u.0 == w) {
                Some(u) => u.1 += 1,
                None => self.up.push((w, 1)),
            }
            self.note(now, format!("The {} is finished", w.name().to_lowercase()));
        }
        if self.week != week(now) {
            self.week = week(now);
            self.jobs = tasks(self.id, self.week, self.who.len());
        }
    }

    pub fn note(&mut self, now: u64, s: String) {
        self.log.push((now, s));
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }

    /// Where everybody's hideout is along the passage.
    pub fn door(&self, n: u8) -> Option<&Member> {
        self.who.iter().find(|m| m.door == n)
    }
}

/// What being in a guild does for you, on top of what your own hideout does.
pub fn good(up: &[(Wing, u8)], g: &mut Good) {
    let of = |w: Wing, by: [f32; 4]| by[up.iter().find(|u| u.0 == w).map_or(0, |u| u.1.min(3)) as usize];
    g.scav = 1.0 - (1.0 - g.scav) * (1.0 - of(Wing::Radio, [0.0, 0.1, 0.2, 0.3]));
    g.insured += of(Wing::Radio, [0.0, 0.0, 0.0, 0.1]);
    g.making += of(Wing::Workshop, [0.0, 0.05, 0.1, 0.15]);
    g.health *= 1.0 + of(Wing::Infirmary, [0.0, 0.1, 0.2, 0.3]);
    g.fee += of(Wing::Counter, [0.0, 0.05, 0.1, 0.15]);
    g.mending += of(Wing::Armoury, [0.0, 0.05, 0.1, 0.15]);
    g.learning += of(Wing::Mess, [0.0, 0.02, 0.04, 0.06]);
}

/// How a hall's done up to begin with: somewhere to sit, and something to sit by.
pub fn bare() -> &'static Decor {
    static BARE: OnceLock<Decor> = OnceLock::new();
    BARE.get_or_init(|| {
        let all = [
            (Own::LongTable, -112, 40, 0), (Own::LongTable, 112, 40, 0), (Own::Bench, -110, -42, 0), (Own::Bench, 112, -42, 0), (Own::Bench, -112, 124, 0), (Own::Bench, 110, 124, 0),
            (Own::Brazier, 390, 60, 0), (Own::Crates, -440, 300, 3), (Own::Drum, 860, 560, 0), (Own::Lantern, -300, 40, 0),
        ];
        let things = all.into_iter().zip(1..).map(|((what, x, z, turn), id)| Thing { id, what, look: 0, put: Put { x, z, y: 0, turn }, on: Vec::new() }).collect::<Vec<_>>();
        Decor { hall: true, next: things.len() as u16 + 1, things, ..Decor::default() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(names: &[&str]) -> Guild {
        let who = names.iter().enumerate().map(|(i, n)| Member { name: n.to_string(), rank: if i == 0 { Rank::Head } else { Rank::Member }, door: i as u8, ..default() }).collect();
        Guild { id: 3, name: "The Lot".into(), tag: "LOT".into(), who, decor: bare().clone(), ..default() }
    }

    fn default<T: Default>() -> T {
        T::default()
    }

    #[test]
    fn names_are_names() {
        assert_eq!(named("  Red   Stags ", "rs"), Ok(("Red Stags".into(), "RS".into())));
        for (n, t) in [("ab", "AB"), ("Red Stags", "R"), ("Red Stags", "TOOLONG"), ("<b>hello</b>", "AB"), ("....", "AB"), (&"x".repeat(21), "AB"), ("Red Stags", "R S")] {
            assert!(named(n, t).is_err(), "{n} {t}");
        }
    }

    #[test]
    fn who_may_do_what() {
        let mut g = of(&["Ann", "Bo", "Cy"]);
        g.who[1].rank = Rank::Officer;
        let (inv, stash) = (Inventory::starter(), Grid::new(10, 10));
        let may = |g: &Guild, d: Do, by: &str| g.may(&d, by, 20, &inv, &stash).is_ok();
        assert!(may(&g, Do::Invite("Di".into()), "Bo") && !may(&g, Do::Invite("Di".into()), "Cy") && !may(&g, Do::Invite("Di".into()), "Di"));
        // Nobody puts out anybody above them, or as high.
        assert!(may(&g, Do::Out("Cy".into()), "Bo") && !may(&g, Do::Out("Ann".into()), "Bo") && !may(&g, Do::Out("Bo".into()), "Cy"));
        // Anybody can go but the Head, who's to hand it on first.
        assert!(may(&g, Do::Out("Cy".into()), "Cy") && !may(&g, Do::Out("Ann".into()), "Ann"));
        assert!(may(&g, Do::Rank("Cy".into(), Rank::Officer), "Ann") && !may(&g, Do::Rank("Cy".into(), Rank::Officer), "Bo"));
        g.who.push(Member { name: "Di".into(), ..default() });
        g.who.push(Member { name: "Ed".into(), ..default() });
        assert!(!may(&g, Do::Invite("Flo".into()), "Ann"), "five's all there's room for");
        g.up = vec![(Wing::Passage, 1)];
        assert!(may(&g, Do::Invite("Flo".into()), "Ann"));
    }

    #[test]
    fn things_go_up_when_its_all_there() {
        let mut g = of(&["Ann"]);
        let (inv, mut stash) = (Inventory::starter(), Grid::new(10, 40));
        assert_eq!(g.rows(), 0);
        assert!(g.may(&Do::Build(Wing::Stores), "Ann", 9, &inv, &stash).is_err());
        stash.insert(crate::items::Item::new(Nails, 4));
        assert!(g.may(&Do::Hand(Wing::Stores), "Ann", 9, &inv, &stash).is_ok());
        g.given = vec![(Wing::Stores, vec![(Nails, 4)])];
        assert!(g.short(Wing::Stores).contains(&(Nails, 6)) && (0.0..0.5).contains(&g.share(Wing::Stores)));
        g.given = vec![(Wing::Stores, Wing::Stores.steps()[0].needs.to_vec())];
        assert!(g.short(Wing::Stores).is_empty() && g.may(&Do::Build(Wing::Stores), "Ann", 9, &inv, &stash).is_ok());
        g.rising = vec![(Wing::Stores, 500)];
        g.settle(499);
        assert_eq!(g.rows(), 0);
        g.settle(500);
        assert_eq!((g.rows(), g.rising.len()), (12, 0));
        // Nothing past what the guild's learned.
        assert!(g.may(&Do::Hand(Wing::Stores), "Ann", 9, &inv, &stash).unwrap_err().contains("level 3"));
    }

    #[test]
    fn a_week_is_the_same_for_all_of_you() {
        // (A Thursday, and the Monday after.)
        let now = 1_798_675_200;
        assert_eq!(week(now), week(now + 3 * 86_400));
        assert_eq!(week(now) + 1, week(now + 5 * 86_400));
        assert_eq!(tasks(7, 9, 4), tasks(7, 9, 4));
        for w in 0..200 {
            for n in [1, 5, 16] {
                let all = tasks(7, w, n);
                assert_eq!(all.len(), 3);
                assert!(all.iter().all(|t| t.need > 0 && t.xp > 0 && t.pay > 0 && !t.says().is_empty()));
            }
        }
        let mut t = tasks(7, 9, 4).remove(0);
        (t.need, t.pay) = (10, 1000);
        assert_eq!((t.help("Ann", 6), t.help("Bo", 9), t.help("Ann", 1)), (6, 4, 0));
        assert!(t.over() && t.share("Ann") == 600 && t.share("Bo") == 400 && t.share("Cy") == 0);
    }

    #[test]
    fn it_does_you_good() {
        let mut h = super::super::hideout::Hideout { up: vec![(Spot::Laboratory, 1)], ..default() };
        let base = h.good();
        h.wings = Wing::ALL.iter().map(|w| (*w, 3)).collect();
        let with = h.good();
        assert!(with.making > base.making && with.fee > base.fee && with.mending > base.mending && with.scav > base.scav && with.learning > base.learning && with.health > base.health);
        let g = Guild { up: h.wings.clone(), ..of(&["Ann"]) };
        assert!(g.built() == 1.0 && g.room() == DOORS);
        assert!(level(0).0 == 1 && level(8_000).0 == 2 && level(u32::MAX).0 == 10);
    }

    /// What it all takes can be had, and there's something at every level.
    #[test]
    fn the_steps_make_sense() {
        for w in Wing::ALL {
            assert_eq!(w.steps().len(), 3, "{w:?}");
            assert!(w.steps().is_sorted_by_key(|s| (s.rank, s.secs)), "{w:?}");
            for s in w.steps() {
                assert!(s.rank <= 10 && s.needs.len() <= 6 && s.needs.iter().all(|n| n.1 > 0) && !s.gives.is_empty(), "{w:?}");
            }
        }
        assert!((1..=8).all(|l| Wing::ALL.iter().any(|w| w.steps().iter().any(|s| s.rank == l))));
    }
}
