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
    tale,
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

impl Whom {
    fn is(self, k: &Dead) -> bool {
        match self {
            Whom::Anybody => true,
            Whom::Players => !k.scav && !k.chief,
            Whom::Scavs => k.scav && !k.chief,
            Whom::Bosses => k.chief,
        }
    }
}

/// Something that's somewhere, and only there because somebody wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Thing {
    Ledger,
    Letters,
    Tape,
    Case,
    Tin,
    Radio,
    Samples,
    Drawings,
    Plate,
    Bell,
    Photographs,
    Seal,
}

impl Thing {
    pub const ALL: [Thing; 12] = [Thing::Ledger, Thing::Letters, Thing::Tape, Thing::Case, Thing::Tin, Thing::Radio, Thing::Samples, Thing::Drawings, Thing::Plate, Thing::Bell, Thing::Photographs, Thing::Seal];

    pub fn name(self) -> &'static str {
        match self {
            Thing::Ledger => "the ledger",
            Thing::Letters => "the letters",
            Thing::Tape => "the tape",
            Thing::Case => "the locked case",
            Thing::Tin => "the tin",
            Thing::Radio => "the radio",
            Thing::Samples => "the samples",
            Thing::Drawings => "the drawings",
            Thing::Plate => "the printing plate",
            Thing::Bell => "the hand bell",
            Thing::Photographs => "the photographs",
            Thing::Seal => "the seal",
        }
    }

    /// What it looks like, lying there.
    pub fn looks(self) -> ItemId {
        match self {
            Thing::Ledger => CodeBook,
            Thing::Letters => FieldDiary,
            Thing::Tape => DataCassette,
            Thing::Case => JunkBox,
            Thing::Tin => AmmoCase,
            Thing::Radio => HandRadio,
            Thing::Samples => MedCase,
            Thing::Drawings => Blueprints,
            Thing::Plate => IntelFolder,
            Thing::Bell => BrassStag,
            Thing::Photographs => GreyFolder,
            Thing::Seal => SealedOrders,
        }
    }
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
    // (These are at a sight, by its place in the map's list: ground.rs.)
    /// Go and have a look at it.
    See(u8, u8),
    /// Leave one of these there.
    Leave(u8, u8, ItemId),
    /// What they want's there: pick it up, and get out with it.
    Fetch(u8, u8, Thing),
    /// Kill so many of them round about there.
    Clear(u16, Whom, u8, u8),
    /// Stay in for that many minutes, and get out.
    Last(u8),
    /// Hand over a gun with all of those on it, wherever it came from.
    Gun(ItemId, [ItemId; 4]),
}

const fn kill(n: u16, whom: Whom) -> Goal {
    Goal::Kill { n, whom, map: None, with: With::Anything, head: false, far: 0 }
}

pub const fn kill_in(n: u16, whom: Whom, map: u8) -> Goal {
    Goal::Kill { n, whom, map: Some(map), with: With::Anything, head: false, far: 0 }
}

const fn kill_with(n: u16, whom: Whom, with: With) -> Goal {
    Goal::Kill { n, whom, map: None, with, head: false, far: 0 }
}

fn place(map: u8) -> &'static str {
    &GROUNDS[map as usize % GROUNDS.len()].name
}

fn sight(map: u8, n: u8) -> &'static str {
    let all = &GROUNDS[map as usize % GROUNDS.len()].sights;
    all.get(n as usize).map_or("", |s| &s.name)
}

/// "a tape recorder"
pub fn one(id: ItemId) -> String {
    let name = id.def().name.to_lowercase();
    match name.chars().next() {
        _ if matches!(id, WritingPaper | Blueprints | FieldGlasses) => name,
        Some('a' | 'e' | 'i' | 'o' | 'u') => format!("an {name}"),
        _ => format!("a {name}"),
    }
}

impl Goal {
    /// How many of whatever it is.
    pub fn of(&self) -> u32 {
        match self {
            Goal::Hand(_, n) | Goal::Kill { n, .. } | Goal::Out { n, .. } => *n as u32,
            Goal::Clear(n, ..) => *n as u32,
            Goal::By(..) | Goal::See(..) | Goal::Leave(..) | Goal::Fetch(..) | Goal::Last(_) | Goal::Gun(..) => 1,
            Goal::Richer(n) => *n,
        }
    }

    /// The one city it has to be done in, if there's only one.
    pub fn city(&self) -> Option<u8> {
        match self {
            Goal::Kill { map, .. } | Goal::Out { map, .. } => *map,
            Goal::By(m, _) => Some(*m),
            _ => self.spot().map(|s| s.0),
        }
    }

    /// The map and the sight of it, if it's something to be done at one.
    pub fn spot(&self) -> Option<(u8, u8)> {
        match self {
            Goal::See(m, s) | Goal::Leave(m, s, _) | Goal::Fetch(m, s, _) | Goal::Clear(_, _, m, s) => Some((*m, *s)),
            _ => None,
        }
    }

    pub fn says(&self) -> String {
        let where_ = |m: u8, s: u8| format!("{}, in {}", sight(m, s), place(m));
        match self {
            Goal::See(m, s) => format!("Have a look at {}", where_(*m, *s)),
            Goal::Leave(m, s, id) => format!("Leave {} at {}", one(*id), where_(*m, *s)),
            Goal::Fetch(m, s, t) => format!("Get {} from {}, and get out with it", t.name(), where_(*m, *s)),
            Goal::Clear(n, whom, m, s) => format!("{} near {}", kill(*n, *whom).says(), where_(*m, *s)),
            Goal::Gun(gun, [a, b, c, d]) => {
                let of = |i: &ItemId| i.def().name.to_lowercase();
                format!("Hand over {} fitted with: {}, {}, {} and {}", gun.def().name, of(a), of(b), of(c), of(d))
            }
            Goal::Last(n) => format!("Stay in for {n} minutes, and get out"),
            Goal::Hand(id, n) => format!("Hand over {}, found in a raid", if *n > 1 { format!("{n} x {}", id.def().name) } else { id.def().name.into() }),
            Goal::Kill { n, whom, map, with, head, far } => {
                let who = match (whom, *n) {
                    (Whom::Anybody, 1) => "anybody".into(),
                    (Whom::Anybody, n) => format!("{n} of anybody"),
                    (Whom::Players, 1) => "a rival".into(),
                    (Whom::Players, n) => format!("{n} rivals"),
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
            Goal::Hand(..) | Goal::Gun(..) => 0,
            Goal::Kill { whom, map, with, head, far, .. } => {
                if map.is_some_and(|m| m != w.map) {
                    return 0;
                }
                let one = |k: &&Dead| {
                    whom.is(k) && with.fits(k.with) && (!head || k.part == Part::Head) && k.far >= *far as f32
                };
                w.kills.iter().filter(one).count() as u32
            }
            Goal::Out { map, .. } => (w.by.is_some() && !w.ran && map.is_none_or(|m| m == w.map)) as u32,
            Goal::By(m, e) => (w.map == *m && w.by == Some(*e)) as u32,
            Goal::Richer(_) => if w.by.is_some() { w.worth } else { 0 },
            Goal::See(..) | Goal::Leave(..) => w.did.contains(self) as u32,
            Goal::Fetch(..) => (w.by.is_some() && w.did.contains(self)) as u32,
            Goal::Clear(_, whom, m, s) => if *m == w.map { w.kills.iter().filter(|k| k.sight == Some(*s) && whom.is(k)).count() as u32 } else { 0 },
            Goal::Last(n) => (w.by.is_some() && w.secs >= *n as u32 * 60) as u32,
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
    pub secs: u32,
    /// What was seen, left and picked up.
    pub did: &'a [Goal],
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
pub const fn job(who: u8, from: u32, name: &'static str, says: &'static str, goals: &'static [Goal], notes: u32, xp: u32, gift: &'static [(ItemId, u16)]) -> Job {
    Job { who, name: Cow::Borrowed(name), says: Cow::Borrowed(says), goals: Cow::Borrowed(goals), from, notes, xp, gift: Cow::Borrowed(gift) }
}

use {Goal::*, Whom::*};

pub const MARA: u8 = 0;
pub const CORWIN: u8 = 1;
pub const VARLEY: u8 = 2;
pub const MAGDA: u8 = 3;
pub const TALLOW: u8 = 4;
pub const CRISPIN: u8 = 10;
pub const STRAND: u8 = 11;
pub const TAM: u8 = 18;

/// Everybody's, in the order they'll ask.
pub const JOBS: &[Job] = &[
    job(MARA, 1, "Clean hands", "I've run out of the simplest thing there is. You'd be surprised who dies of that.", &[Hand(Bandage, 5), Hand(Soap, 2)], 300, 600, &[(Medkit, 1)]),
    job(MARA, 2, "The lamp", "I'd a nurse at St Barbara's who lit a lamp every night she was there. Go past and tell me if it's lit.", &[See(0, 6), Out { n: 1, map: Some(0) }], 350, 800, &[(Bandage, 5), (Painkillers, 2)]),
    job(MARA, 3, "Shortages", "Everybody wants it and nobody's making it. Look in the clinics. Look in the cars.", &[Hand(Painkillers, 3), Hand(Medkit, 2)], 700, 1400, &[(SurgicalKit, 1)]),
    job(MARA, 5, "Sweet water", "They've drunk out of St Helen's Well for four hundred years. Now they're ill. I want a jar of it.", &[Fetch(4, 3, Thing::Samples)], 1100, 2300, &[(ClotPen, 2), (Medkit, 1)]),
    job(MARA, 6, "House call", "There's a man in the abbey fields who won't come in. See if the road's safe, would you?", &[Out { n: 2, map: Some(2) }, kill_in(6, Scavs, 2)], 1200, 2600, &[(Adrenaline, 2)]),
    job(MARA, 8, "Two hundred in a ditch", "They came to pray and nobody let them in. One box for Vesper, one for the Hermitage. Don't stay to be thanked.", &[Leave(2, 8, Medkit), Leave(2, 3, Medkit)], 2000, 4300, &[(MedicPack, 1), (OxPen, 1)]),
    job(MARA, 11, "First, do no harm", "I never asked you to like it. They took a stretcher party on Tuesday.", &[kill(8, Players)], 3000, 6500, &[(MedCase, 1), (MendPen, 2)]),
    job(MARA, 13, "Fen fever", "It's in the water, or it's in the eels. Nobody in Sallowmere will hear a word against the eels.", &[Fetch(6, 8, Thing::Samples), Hand(Antibiotics, 2)], 3600, 7800, &[(MendPen, 2), (HawkPen, 1)]),
    job(MARA, 16, "Ninth floor", "Eleven flights, and the lift's been out for two years. He's stopped twice. If it's there, they can start him again.", &[Leave(5, 2, Defibrillator), Clear(6, Scavs, 5, 2)], 4600, 9800, &[(SurgicalKit, 2), (OxPen, 2)]),
    job(MARA, 18, "The cold chain", "It has to be kept cold, and it has to be all of it.", &[Hand(SalineDrip, 4), Hand(CourserPen, 2), Hand(Adrenaline, 3)], 5000, 11000, &[(OxPen, 3), (HawkPen, 3)]),
    job(MARA, 22, "In your own time", "The ones I sew up are always the ones who ran.", &[Last(30), Out { n: 4, map: None }], 6500, 14000, &[(HawkPen, 3), (MendPen, 3)]),
    job(MARA, 27, "The last ambulance", "They stopped it at Highgate to look under the blanket. There's a book with a name in it. I want the name.", &[Fetch(4, 7, Thing::Ledger), Hand(BloodPlasma, 2), Hand(Ventilator, 1)], 9500, 20000, &[(MedCase, 1), (Adrenaline, 5)]),
    job(MARA, 33, "Physician", "They're shooting at people who come to the fountain to drink. I took an oath. You didn't.", &[Clear(8, Players, 4, 0)], 14000, 28000, &[(CoolBox, 1), (MendPen, 5)]),
    job(CORWIN, 1, "First day", "You any good? Everybody says yes. Go and come back.", &[kill(5, Scavs), Out { n: 1, map: None }], 400, 800, &[(Mr133, 1), (Ammo12g, 20)]),
    job(CORWIN, 2, "Spares", "I don't care what state they're in. I'll have them for the springs.", &[Hand(Aks74u, 2)], 900, 1500, &[(Mag545x30, 3), (Ammo545, 60)]),
    job(CORWIN, 3, "Eyes first", "Three places. Look at them. I didn't say shoot at them.", &[See(0, 0), See(0, 2), See(0, 3), Out { n: 1, map: Some(0) }], 700, 1500, &[(Mag762x45, 2), (Ammo762, 60)]),
    job(CORWIN, 5, "Ironworks", "They've got into the steelworks and they're not there for the steel.", &[kill_in(12, Scavs, 0)], 1300, 2800, &[(Rifle, 1), (MagAkm, 2)]),
    job(CORWIN, 7, "What the foundry left", "There's a case by the gasholders. If it ticks, leave it.", &[Fetch(0, 1, Thing::Case), kill_in(6, Scavs, 0)], 1900, 4000, &[(Ak74m, 1), (Mag545x30, 3)]),
    job(CORWIN, 9, "The old country's rifle", "If you're going to carry it, carry it properly.", &[kill_with(6, Players, With::This(Rifle))], 3000, 6000, &[(Suppressor762, 1)]),
    job(CORWIN, 11, "Loggers", "Lads who never cut a tree in their lives, sat in a yard full of them.", &[Clear(10, Scavs, 7, 3)], 3000, 6500, &[(PrismSight, 1), (Ammo762Ap, 60)]),
    job(CORWIN, 13, "Crane driver", "Get up high, by the water, and let them come to you.", &[Kill { n: 5, whom: Anybody, map: Some(1), with: With::Anything, head: false, far: 80 }], 3800, 8200, &[(Sks, 1), (HuntingScope, 1)]),
    job(CORWIN, 16, "Boss of bosses", "Somebody has to be top of the heap. I'd as soon it was nobody.", &[kill(3, Bosses)], 7000, 14000, &[(Rpk74, 1), (Ammo545Ap, 60)]),
    job(CORWIN, 20, "Issue rifle", "Everybody wants something clever on it. Use what you're given.", &[kill_with(8, Players, With::This(Ak74m)), Out { n: 3, map: None }], 6000, 13000, &[(Rpk, 1), (Ammo545Ap, 90)]),
    job(CORWIN, 24, "A quiet word", "Quiet, I said. That thing you've got sounds like a dropped tray.", &[kill_with(6, Players, With::This(Vss))], 7500, 16000, &[(AsVal, 1), (VssMag20, 3)]),
    job(CORWIN, 28, "Hold the gasholders", "You'll not want to miss.", &[Clear(8, Players, 0, 1)], 10000, 21000, &[(Mg3, 1), (Mg3Drum, 2)]),
    job(CORWIN, 34, "Old soldiers", "They don't fade away. I've looked into it. Somebody has to go round.", &[kill(25, Players), kill(5, Bosses)], 16000, 32000, &[(M249, 1), (M249Box, 3)]),
    job(VARLEY, 1, "Brass", "Everything that goes bang, I'll find a home for.", &[Hand(Ammo9, 60)], 300, 600, &[(PistolMag, 3)]),
    job(VARLEY, 3, "Dead letters", "Customs kept everybody's post for two years. Some of it's mine. Don't read it.", &[Fetch(1, 5, Thing::Letters)], 750, 1500, &[(M9, 1), (M9Mag, 2)]),
    job(VARLEY, 4, "Sidearm", "Anybody can hit something with a rifle.", &[kill_with(5, Anybody, With::Pistol)], 900, 2000, &[(AmmoCase, 1)]),
    job(VARLEY, 6, "The keeper's share", "Leave a chain at the lighthouse. A man'll be by for it. You needn't meet him, and you'll sleep better.", &[Leave(1, 2, GoldChain), Out { n: 1, map: Some(1) }], 1700, 3300, &[(Ammo9Ap, 90)]),
    job(VARLEY, 8, "Quartermaster", "They're still drawing rations up at the fort. Go and see what else they're drawing.", &[Out { n: 2, map: Some(3) }, Hand(Ammo556, 90)], 2200, 5000, &[(M4Mag, 4), (Ammo762x51, 40)]),
    job(VARLEY, 10, "Listening post", "Two recorders, two places. I like to know what's being said about me.", &[Leave(3, 3, TapeRecorder), Leave(3, 0, TapeRecorder)], 3000, 6300, &[(Skorpion, 1), (SkorpionMag30, 3)]),
    job(VARLEY, 12, "The wrong hands", "There's a tape at the Transformer Post with my voice on it. It isn't what it sounds like.", &[Fetch(5, 3, Thing::Tape), Hand(FlashDrive, 2)], 3600, 7400, &[(Ammo556Ap, 90), (DocCase, 1)]),
    job(VARLEY, 14, "Between the eyes", "It's the only place left that isn't covered in steel.", &[Kill { n: 6, whom: Players, map: None, with: With::Anything, head: true, far: 0 }], 4500, 9500, &[(Ammo762Ap, 60), (Ammo545Ap, 60)]),
    job(VARLEY, 18, "Old friends", "I used to sign their rosters. I'd like the last one I signed, before somebody reads it out in a room.", &[Fetch(3, 5, Thing::Ledger), kill_in(6, Players, 3)], 5600, 12000, &[(Ammo762x51Ap, 60), (Ammo54RAp, 40)]),
    job(VARLEY, 22, "Interest", "It's not a loan. You'd know if it was a loan.", &[Richer(60_000)], 7000, 14500, &[(MagCase, 1)]),
    job(VARLEY, 27, "Harbour dues", "Two men think they run that harbour. That's two too many, and neither of them's me.", &[kill_in(2, Bosses, 1), Clear(5, Players, 1, 0)], 9500, 20000, &[(Ammo556Ap, 120), (Ammo762Ap, 120)]),
    job(VARLEY, 32, "What's in the vault", "Paper, mostly. You'd be amazed what paper's worth when nobody else has any.", &[Hand(BearerBonds, 2), Hand(LockedDrive, 1), Hand(SealedOrders, 2)], 13000, 27000, &[(AmmoCase, 1), (GrenadeCase, 1)]),
    job(MAGDA, 1, "Bits and bobs", "It's always the little things you can't get.", &[Hand(Nails, 4), Hand(Screws, 4)], 300, 600, &[(SlingBag, 1), (FuelCan, 1)]),
    job(MAGDA, 2, "Button tin", "I left it at the works station the night we walked out. It's only got buttons in. I want it.", &[Fetch(0, 0, Thing::Tin)], 450, 900, &[(DuctTape, 2), (ToolRoll, 1)]),
    job(MAGDA, 3, "Mending", "I could fix most of it with tape. That's the truth.", &[Hand(DuctTape, 3), Hand(CopperWire, 2)], 700, 1400, &[(HikingPack, 1)]),
    job(MAGDA, 5, "Copper bottomed", "You can't make a thing without wire, and you can't make wire without a wire works. So.", &[Hand(CopperWire, 4), Hand(HexNuts, 3)], 1300, 2600, &[(FieldRucksack, 1)]),
    job(MAGDA, 7, "Lights out at the harbour", "The harbour lamps ran off a cellar full of batteries. Nobody's using them now.", &[Hand(CarBattery, 2), Out { n: 1, map: Some(1) }], 1800, 3800, &[(AssaultPack, 1)]),
    job(MAGDA, 9, "Warm feet", "One each for the two farms. Leave them where the children'll find them and not the scavs.", &[Leave(10, 4, WoolBlanket), Leave(10, 6, WoolBlanket)], 2600, 5200, &[(TrapperPack, 1)]),
    job(MAGDA, 12, "Good business", "It's not greed. Greed's when it's other people.", &[Richer(25_000)], 4000, 8000, &[(RaidPack, 1), (GasCylinder, 1)]),
    job(MAGDA, 15, "Boiler house", "The drawings are at the chimney. Whoever has the drawings has the heat.", &[Fetch(5, 1, Thing::Drawings), Hand(ElectricMotor, 1), Hand(Relay, 2)], 4600, 9200, &[(MountainPack, 1), (GasCylinder, 1)]),
    job(MAGDA, 19, "Four stitches to the inch", "I'll not send anybody out in something that comes apart.", &[Hand(SewingKit, 2), Hand(AramidCloth, 2), Out { n: 4, map: None }], 6000, 12000, &[(AssaultRig, 1), (FramePack, 1)]),
    job(MAGDA, 23, "Heavy water", "They need a wrench at the Pumping Post, and they need whoever's sat on it moved.", &[Leave(6, 4, PipeWrench), Clear(10, Scavs, 6, 4)], 7500, 15500, &[(RaidPack, 1), (SolarPanel, 1)]),
    job(MAGDA, 28, "Night shift", "Twelve hours, I did, with a tin of sardines. You can do thirty five minutes.", &[Last(35), Richer(40_000)], 10000, 20500, &[(JunkBox, 1)]),
    job(MAGDA, 33, "Everything but the sink", "If you find a sink, I'll have that as well.", &[Hand(ThermalCore, 1), Hand(PhaseConverter, 1), Hand(PowerFilter, 1), Hand(LithiumCell, 2)], 15000, 29000, &[(JunkBox, 1), (GoldBar, 1)]),
    job(TALLOW, 1, "On the books", "Guns out, guns in. I like to see it balance.", &[Hand(Pistol, 2)], 400, 700, &[(M1911, 1), (M1911Mag, 2)]),
    job(TALLOW, 3, "Stocktake", "By my book there's three more of these. By my shelf there's none.", &[Hand(Makarov, 3)], 750, 1500, &[(Uzi, 1), (UziMag, 2)]),
    job(TALLOW, 5, "Close work", "Sterling. Lovely thing. Somebody ought to be using it.", &[kill_with(8, Anybody, With::This(Sterling))], 1300, 2800, &[(Mp5, 1), (Mp5Mag, 2)]),
    job(TALLOW, 7, "Receipt", "The market at the cathedral kept a proper ledger. Nobody keeps a proper ledger. Bring it, and mind the spine.", &[Fetch(2, 0, Thing::Ledger)], 1900, 4000, &[(Ump, 1), (UmpMag, 3)]),
    job(TALLOW, 10, "Repossession", "Those rifles were lent. I've got it written down.", &[Hand(M4, 1), Hand(L85, 1)], 3500, 6500, &[(M4, 1), (M4Mag, 3)]),
    job(TALLOW, 12, "Small print", "Side arms only. It's in the agreement. You did read the agreement.", &[kill_with(8, Players, With::Pistol)], 3700, 7600, &[(Deagle, 1), (DeagleMag, 3)]),
    job(TALLOW, 15, "Competition", "There's another buyer in Queenswell. There shouldn't be.", &[kill_in(8, Players, 4)], 5500, 11000, &[(Slr, 1), (SlrMag20, 3)]),
    job(TALLOW, 18, "He'll know what it means", "My opposite number in Queenswell smokes. Leave this under the clock. He'll know what it means.", &[Leave(4, 1, CigaretteCase), Clear(4, Players, 4, 1)], 5600, 11500, &[(Mp7, 1), (Mp7Mag, 3)]),
    job(TALLOW, 23, "Nine millimetre", "Twelve, with the one I sold you. I'm thinking of putting it on a sign.", &[kill_with(12, Players, With::This(Mp5))], 7500, 15500, &[(Vector, 1), (VectorMag, 3)]),
    job(TALLOW, 28, "Audit", "One of each. I'm not selling them. I want to look at them.", &[Hand(Mp7, 1), Hand(Famas, 1), Hand(Aug, 1)], 10000, 20500, &[(G36, 1), (G36Mag, 3)]),
    job(TALLOW, 33, "In the black", "Every page balances. I've waited eleven years to say that.", &[Richer(120_000), Hand(GoldWatch, 3)], 16000, 29000, &[(Scar, 1), (ScarMag, 3)]),
    job(CRISPIN, 2, "Glass", "People drop them. People leave them on dashboards. You wouldn't credit it.", &[Hand(FieldGlasses, 1)], 600, 1000, &[(RedDot, 1)]),
    job(CRISPIN, 3, "Bench work, one", "You'll build me seven. The first's a child's exercise.", &[Gun(Rifle, [RubberGrip, FoldingStock, WeaponLight, MuzzleBrake])], 1100, 1800, &[(RailHandguard, 1), (Foregrip, 1)]),
    job(CRISPIN, 6, "Zeroed", "A sight's no better than whoever's behind it.", &[Kill { n: 4, whom: Anybody, map: None, with: With::Anything, head: false, far: 100 }], 1500, 3200, &[(HoloSight, 1), (Bipod, 1)]),
    job(CRISPIN, 8, "Bench work, two", "A suppressor's no good on a gun that rattles.", &[Gun(Ak74m, [Suppressor545, SideRail, RedDot, StubbyGrip])], 2400, 4800, &[(MatchTrigger, 1), (HeavyBarrel, 1)]),
    job(CRISPIN, 10, "High places", "Glasses at Windle, glasses at Lambhill. Then I can see what I'm selling.", &[Leave(8, 4, FieldGlasses), Leave(8, 7, FieldGlasses)], 3000, 6200, &[(LongScope, 1), (ScopeRail, 1)]),
    job(CRISPIN, 12, "Bench work, three", "Short, quiet, and it points where you look.", &[Gun(Mp5, [SuppressorPistol, ScopeRail, HoloSight, MatchTrigger])], 3600, 7200, &[(MicroDot, 1), (LaserSight, 1)]),
    job(CRISPIN, 13, "Long view", "A hundred and fifty. I'll want to hear about the wind.", &[Kill { n: 3, whom: Players, map: None, with: With::Anything, head: false, far: 150 }], 4500, 9000, &[(PrismSight, 1), (Suppressor762, 1)]),
    job(CRISPIN, 17, "Bench work, four", "Everybody hangs too much on one of these. Hang four things on it.", &[Gun(M4, [QuadHandguard, HoloSight, TallGrip, HeavyStock])], 5000, 10500, &[(CompactScope, 1), (LongSuppressor, 1)]),
    job(CRISPIN, 21, "Bench work, five", "It'll reach six hundred metres. Whether you will's another question.", &[Gun(Svd, [ScopeRail, HuntingScope, LeatherCheek, MatchTrigger])], 7000, 14000, &[(HuntingScope, 1), (NightGoggles, 1)]),
    job(CRISPIN, 25, "Wind from the west", "Two hundred. If you have to ask which way the wind is, go home.", &[Kill { n: 4, whom: Players, map: None, with: With::Anything, head: false, far: 200 }], 8500, 17500, &[(Sv98, 1), (Sv98Mag, 3)]),
    job(CRISPIN, 28, "Bench work, six", "I had one of these in pieces on this table for a month. It was the best month of the year.", &[Gun(Hk416, [Suppressor545, CompactScope, FoldingGrip, MatchTrigger])], 10000, 20500, &[(Scar, 1), (ScarMag, 2)]),
    job(CRISPIN, 33, "Bench work, the last", "No notes. I'll know.", &[Gun(Ax, [LongScope, MatchTrigger, PolishedBolt, HeavyBarrel])], 14000, 28000, &[(Ax, 1), (AxMag, 3)]),
    job(CRISPIN, 38, "A hair's breadth", "A hundred and fifty metres, and the width of a hat. Three times.", &[Kill { n: 3, whom: Players, map: None, with: With::Anything, head: true, far: 150 }], 18000, 34000, &[(TagCase, 1), (GoldBar, 2)]),
    job(STRAND, 2, "Hard hats", "They're no use to the dead. Bring them back.", &[Hand(SteelHelmet, 2)], 600, 1000, &[(SoftVest, 1)]),
    job(STRAND, 4, "My old posting", "Go and look at where I used to work. Look. I've had enough people shot there.", &[See(3, 3), See(3, 4), See(3, 8), Out { n: 1, map: Some(3) }], 1100, 2300, &[(HighCutHelmet, 1)]),
    job(STRAND, 6, "Hold the line", "Go in, stay in, come out. Do it until it's dull.", &[Out { n: 5, map: None }], 1500, 3200, &[(PlateCarrier, 1)]),
    job(STRAND, 9, "Next of kin", "They've all got one round their neck. Somebody ought to write the letters.", &[Hand(DogTag, 8)], 2600, 5400, &[(MilitiaCarrier, 1), (RaidHeadset, 1)]),
    job(STRAND, 12, "Deserters", "My own people, some of them. That's why it's you I'm asking.", &[kill_in(15, Scavs, 3), kill_in(1, Bosses, 3)], 4500, 9000, &[(ArmorCarrier, 1), (AssaultHelmet, 1)]),
    job(STRAND, 14, "Rampart", "They hold that quarry because nobody's asked them not to.", &[Clear(8, Players, 3, 7)], 4300, 9000, &[(AssaultCarrier, 1), (FaceGuard, 1)]),
    job(STRAND, 17, "Paymaster", "Eleven months' pay, in a case, in the Parade Yard. It's owed to people I could name.", &[Fetch(3, 1, Thing::Case), By(3, 0)], 5400, 11000, &[(RaiderCarrier, 1), (BallisticGoggles, 1)]),
    job(STRAND, 21, "Spare plates", "Everybody thinks about plates once. I'd like it to be sooner.", &[Hand(PlateKit, 1), Hand(ArmorCarrier, 1), Hand(AssaultHelmet, 1)], 7000, 14000, &[(SlickPlates, 1)]),
    job(STRAND, 26, "The long watch", "You'll be cold, and you'll be bored, and then you'll be glad you were paying attention.", &[Last(38), Clear(6, Scavs, 3, 3)], 9000, 18500, &[(NightGoggles, 1), (BunkerHelmet, 1)]),
    job(STRAND, 31, "Officers", "I'd have saluted all three of them, once.", &[kill_in(3, Bosses, 3)], 12500, 25500, &[(SiegeArmour, 1)]),
    job(STRAND, 36, "Court martial", "Fifteen. I've written them down. You don't need to know which is which.", &[kill_in(15, Players, 3), By(3, 1)], 17000, 33000, &[(SiegeArmour, 1), (AssaultHelmet, 1), (GoldBar, 1)]),
    job(TAM, 1, "Vermin", "They come in over the wall. You'll want something with a bit of spread.", &[kill_with(5, Scavs, With::Shotgun)], 400, 800, &[(Choke, 1), (Ammo12g, 30)]),
    job(TAM, 3, "Counting sheep", "Look in at Fell Farm and Cairn Farm. If there's a sheep, tell it I'm coming.", &[See(8, 2), See(8, 6), Out { n: 1, map: Some(8) }], 700, 1500, &[(Coach, 1), (Ammo12g, 40)]),
    job(TAM, 4, "A full tube", "I'd do it myself if it weren't for the knee.", &[Hand(Mr133, 2), kill_with(3, Players, With::Shotgun)], 1200, 2600, &[(ShellTube, 1), (Ammo12gSlug, 20)]),
    job(TAM, 7, "Both barrels", "Two shots and then you're thinking. It's good for people, thinking.", &[kill_with(4, Players, With::This(Coach))], 2000, 4200, &[(M870, 1), (Ammo12gFlechette, 30)]),
    job(TAM, 10, "Clearing the house", "Room by room. Same as birds, only they shoot back.", &[kill_with(12, Players, With::Shotgun)], 3500, 7500, &[(Saiga12, 1), (SaigaMag, 4), (RedDot, 1)]),
    job(TAM, 12, "Margaret's bell", "She had it round her neck when they took her up to the Larch Mill. I want the bell. I know about the rest.", &[Fetch(8, 3, Thing::Bell), Clear(5, Scavs, 8, 3)], 3600, 7400, &[(DuckChoke, 1), (Ammo12gSlug, 40)]),
    job(TAM, 15, "Off my hill", "Ten. With something that makes a noise, so the others know.", &[Kill { n: 10, whom: Scavs, map: Some(8), with: With::Shotgun, head: false, far: 0 }], 4600, 9400, &[(M1014, 1), (MicroDot, 1)]),
    job(TAM, 20, "Slug and snail", "Fifty metres, with a shotgun. My grandad did it with a hangover.", &[Kill { n: 4, whom: Anybody, map: None, with: With::Shotgun, head: false, far: 50 }], 6200, 13000, &[(ShotSuppressor, 1), (Ammo12gSlug, 60)]),
    job(TAM, 25, "Lambing season", "You sit up all night, you're soaked, and something tries to kill you. It's exactly like this.", &[Last(30), Clear(6, Players, 8, 1)], 8500, 17500, &[(MarksmanRig, 1), (SaigaMag12, 3)]),
    job(TAM, 30, "Wolf at the door", "Twenty. Don't tell me about them.", &[kill_with(20, Players, With::Shotgun)], 12000, 24500, &[(Saiga12k, 1), (SaigaMag12, 4)]),
    job(TAM, 35, "One up the spout", "Walk up to the worst two people in the country with a farm gun. I'd pay to watch. I am paying.", &[kill_with(2, Bosses, With::Shotgun)], 17000, 32000, &[(GoldBar, 2), (PatrolScope, 1)]),
];

pub const DAILY: usize = 3;
/// Sorts of thing it can be.
const KINDS: u32 = 6;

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
    let (goals, name, worth) = match which % KINDS {
        // Somewhere to go, as often as not.
        4 => {
            let many = (1 + k + hard / 3).min(4) as usize;
            let mut all: Vec<u8> = (0..GROUNDS[map as usize].sights.len() as u8).collect();
            all.shuffle(rng);
            all.truncate(many);
            (all.into_iter().map(|s| See(map, s)).chain([Out { n: 1, map: Some(map) }]).collect(), "A look round", 130 * many as u32)
        }
        5 => {
            let s = rng.random_range(0..GROUNDS[map as usize].sights.len()) as u8;
            let what = *Thing::ALL.choose(rng).unwrap_or(&Thing::Tin);
            let more = if k > 1 { vec![Clear(n(1 + hard), Scavs, map, s)] } else { Vec::new() };
            ([Fetch(map, s, what)].into_iter().chain(more).collect(), "Left behind", 280 * k)
        }
        0 => {
            let id = *some.choose(rng).unwrap_or(&Nails);
            let many = n(rng.random_range(2..=3) + hard / 3);
            (vec![Hand(id, many)], "Wanted", id.value() * many as u32 * 2)
        }
        1 => {
            let many = n(3 + hard);
            (vec![if rng.random_bool(0.5) { kill_in(many, Scavs, map) } else { kill(many + 2, Scavs) }], "Fewer of them", 70 * many as u32)
        }
        2 => (vec![Out { n: n(1 + hard / 3), map: rng.random_bool(0.5).then_some(map) }], "There and back", 250 * k),
        _ if level >= 5 => (vec![kill(n(1 + hard / 2), Players)], "Somebody's rival", 260 * k * (1 + hard / 2)),
        _ => (vec![Richer(1500 * k)], "Worth the trip", 260 * k),
    };
    let who = *[MARA, CORWIN, VARLEY, MAGDA, TALLOW, CRISPIN, STRAND, TAM].choose(rng).unwrap_or(&MARA);
    let notes = (200 + worth + 40 * level) * if k > 1 { 5 } else { 4 } / 4;
    let gift: &'static [(ItemId, u16)] = match (k > 1, hard) {
        (false, _) => &[],
        (_, 1) => &[(Medkit, 1), (AmmoCase, 1)],
        (_, 2) => &[(GoldWatch, 1), (Adrenaline, 1)],
        _ => &[(GoldBar, 1)],
    };
    Job { who, name: name.into(), says: "".into(), goals: goals.into(), from: 1, notes, xp: (300 + 60 * level) * k, gift: gift.into() }
}

impl Jobs {
    /// How many of the traders' own they've done. (Not the day's and the week's, or the story.)
    pub fn finished(&self) -> u32 {
        self.done.iter().filter(|n| **n < tale::FIRST).count() as u32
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
            let mut kinds: Vec<u32> = (0..KINDS).collect();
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
            // (They've two on at a time: whatever comes before the one before it has to be done.)
            let after = (0..n as usize).rev().filter(|b| JOBS[*b].who == j.who).nth(1);
            let open = j.from <= level && after.is_none_or(|a| self.done.contains(&(a as u8)));
            if open && !self.done.contains(&n) && !self.on.iter().any(|o| o.n == Some(n)) {
                self.on.push(On::new(j.clone(), Some(n), None));
                fresh = true;
            }
        }
        // The story, a part at a time, and no more of how it might have gone once it's gone.
        self.on.retain(|o| o.n.and_then(tale::find).is_none_or(|n| tale::open(n, &self.done)));
        for (n, p) in tale::PARTS.iter().enumerate().filter(|(_, p)| p.job.from <= level) {
            let id = Some(tale::FIRST + n as u8);
            if tale::open(n, &self.done) && !self.on.iter().any(|o| o.n == id) {
                self.on.push(On::new(p.job.clone(), id, None));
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

    /// All that's still to be done in that city, and nowhere else.
    pub fn there(&self, map: u8) -> Vec<Goal> {
        let mut all: Vec<Goal> = Vec::new();
        for (g, _) in self.on.iter().filter(|o| !o.over).flat_map(|o| o.job.goals.iter().zip(&o.got)).filter(|(g, n)| **n < g.of() && g.city() == Some(map)) {
            if !all.contains(g) {
                all.push(*g);
            }
        }
        all
    }

    /// What there still is to be done at one place or another in that city.
    pub fn to_do(&self, map: u8) -> Vec<Goal> {
        let left = |o: &On| o.job.goals.iter().zip(&o.got).filter(|(g, n)| **n < g.of()).map(|(g, _)| *g).collect::<Vec<_>>();
        let mut all: Vec<Goal> = Vec::new();
        for g in self.on.iter().filter(|o| !o.over).flat_map(left) {
            if !matches!(g, Clear(..)) && g.spot().is_some_and(|s| s.0 == map) && !all.contains(&g) {
                all.push(g);
            }
        }
        all
    }

    /// What there is in the stash that would do for a goal, by number, and how many that makes.
    pub fn could(goal: &Goal, stash: &Grid, found: &[u32]) -> Vec<(u32, u16)> {
        let id = match goal {
            Goal::Hand(id, _) => id,
            // (How it came by them doesn't matter. That it's in one piece does.)
            Goal::Gun(gun, on) => return stash.items.iter().map(|p| &p.item).filter(|i| i.id == *gun && on.iter().all(|m| i.mods.contains(m))).map(|i| (i.uid, 1)).collect(),
            _ => return Vec::new(),
        };
        // (Things that stack aren't kept track of one by one.)
        stash.items.iter().map(|p| &p.item).filter(|i| i.id == *id && (i.id.def().stack > 1 || found.contains(&i.uid)) && i.inside.as_ref().is_none_or(|g| g.items.is_empty())).map(|i| (i.uid, i.count)).collect()
    }

    pub fn hand(&mut self, n: u8, goal: u8, stash: &mut Grid, found: &[u32]) -> Result<(), String> {
        let o = self.on.get_mut(n as usize).filter(|o| !o.over).ok_or("That one's gone.")?;
        let g = o.job.goals.get(goal as usize).ok_or("That one's gone.")?;
        let mut wants = g.of().saturating_sub(o.got[goal as usize]) as u16;
        let have = Self::could(g, stash, found);
        if have.is_empty() || wants == 0 {
            return Err(if matches!(g, Goal::Gun(..)) { "You've nothing like that in your stash." } else { "You've none in your stash that you found yourself." }.into());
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
        self.on.iter().any(|o| o.ready() && o.n.and_then(tale::find).is_none())
    }

    pub fn of(&self, who: u8) -> impl Iterator<Item = (usize, &On)> {
        self.on.iter().enumerate().filter(move |(_, o)| o.job.who == who && who != ROWAN && o.n.and_then(tale::find).is_none())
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
                if let Gun(gun, on) = g {
                    let mut it = Item::new(*gun, 1);
                    for m in on {
                        crate::guns::attach(&mut it, *m).unwrap_or_else(|e| panic!("{}: {e}. It takes: {}", j.name, crate::guns::slots(*gun).iter().map(|s| format!("{}{} {:?}", s.label, if s.needs.is_some() { "*" } else { "" }, s.takes)).collect::<Vec<_>>().join("; ")));
                    }
                    assert!(on.iter().all(|m| it.mods.contains(m)), "{}: one took another's place", j.name);
                }
                if let Some((m, s)) = g.spot() {
                    assert!(GROUNDS[m as usize].sights.len() > s as usize, "{}", j.name);
                }
                if let Hand(id, _) = g
                    && *id != DogTag
                {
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
        let k = Dead { with: Rifle, far: 20.0, ..Dead::of("Somebody", true, false) };
        let kills = vec![k; 5];
        j.went(&Went { map: 0, kills: &kills, by: None, ran: false, worth: 0, secs: 60, did: &[] });
        assert!(!j.on[n].ready(), "they've to get out as well");
        j.went(&Went { map: 0, kills: &[], by: Some(0), ran: false, worth: 10, secs: 60, did: &[] });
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
