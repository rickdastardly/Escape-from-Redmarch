//! The hideout: what you put up at home, between raids, with what you've carried out of them.
//!
//! There's no building in a raid. Wood, stone, ore and whatever you've found go into stations, each
//! better than the last at every level, and the stations make things while you're away. As with the
//! rest of the raids it's the server that keeps count (what it takes, and the clock): this has what
//! both of them go by, and the page that shows it.

#![allow(deprecated)]

use super::{Ask, Raids, ask, market::{Deal, STALLS}};
use crate::{
    fonts,
    items::{Grid, Inventory, ItemId, ItemId::*},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Screen, big_button},
};
use bevy::{prelude::*, text::LetterSpacing};
use serde::{Deserialize, Serialize};

const N: usize = 8;
pub const MIN: u32 = 60;
pub const HOUR: u32 = 60 * MIN;
/// How long a jerrycan keeps the generator going, hours.
pub const CAN: u32 = 6;
const TANK: [u32; 4] = [0, 12, 24, 48];
/// How often the collector fills a bottle, and how many it has room for.
pub const RAIN: [(u32, u32); 4] = [(0, 0), (2 * HOUR, 3), (HOUR, 6), (HOUR / 2, 12)];
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Spot {
    Stash,
    Generator,
    Workbench,
    Laboratory,
    Intel,
    Water,
    Kitchen,
    Wash,
}

pub type Needs = &'static [(ItemId, u16)];

/// What it takes to get a station up a level.
pub struct Step {
    pub needs: Needs,
    /// What has to be there first.
    pub after: &'static [(Spot, u8)],
    pub gives: &'static str,
}

const fn step(needs: Needs, after: &'static [(Spot, u8)], gives: &'static str) -> Step {
    Step { needs, after, gives }
}

impl Spot {
    pub const ALL: [Spot; N] = [Spot::Stash, Spot::Generator, Spot::Workbench, Spot::Laboratory, Spot::Intel, Spot::Water, Spot::Kitchen, Spot::Wash];

    pub fn name(self) -> &'static str {
        match self {
            Spot::Stash => "Stash",
            Spot::Generator => "Generator",
            Spot::Workbench => "Workbench",
            Spot::Laboratory => "Laboratory",
            Spot::Intel => "Intel centre",
            Spot::Water => "Water collector",
            Spot::Kitchen => "Farm and kitchen",
            Spot::Wash => "Wash room",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Spot::Stash => "Shelves and crates for everything you're not taking with you.",
            Spot::Generator => "Power. The better things to make use some, and it runs on petrol you bring out.",
            Spot::Workbench => "Ammunition, magazines, gun parts and armour.",
            Spot::Laboratory => "Medicine, from bandages to injectors.",
            Spot::Intel => "Maps, a radio and somebody listening to it. You hear who's turned up before you go and look, and more scavs will have you along.",
            Spot::Water => "Rain off the roof, bottled. It fills while you're away.",
            Spot::Kitchen => "Something hot, and a few rows of vegetables.",
            Spot::Wash => "Cloth, and what can be sewn from it.",
        }
    }

    pub fn steps(self) -> &'static [Step] {
        use Spot::*;
        const GEN: &[(Spot, u8)] = &[(Generator, 1)];
        match self {
            Stash => const { &[
                step(&[(Wood, 40), (Nails, 2)], &[], "28 rows"),
                step(&[(Wood, 80), (Nails, 4), (Screws, 4)], &[], "36 rows"),
                step(&[(Wood, 120), (MetalParts, 20), (Screws, 6), (HandDrill, 1)], &[(Workbench, 2)], "44 rows"),
                step(&[(MetalParts, 60), (Screws, 10), (StrongBox, 1)], &[(Workbench, 3)], "56 rows"),
            ] },
            Generator => const { &[
                step(&[(MetalParts, 10), (SparkPlugs, 1), (CopperWire, 1)], &[], "Room for 12 hours of petrol"),
                step(&[(MetalParts, 25), (SparkPlugs, 2), (CarBattery, 1)], &[], "Room for 24 hours of petrol"),
                step(&[(MetalParts, 50), (CopperWire, 5), (CarBattery, 2), (PowerCell, 1)], &[(Workbench, 2)], "Room for 48 hours, and everything's made a quarter faster"),
            ] },
            Workbench => const { &[
                step(&[(Wood, 50), (Stone, 20), (IronOre, 10)], &[], "Pistol and shotgun rounds, tools, metal parts"),
                step(&[(Wood, 80), (MetalParts, 25), (Hammer, 1), (Pliers, 1), (Screws, 4)], GEN, "Rifle rounds, magazines, gun parts, a soft vest"),
                step(&[(MetalParts, 60), (HandDrill, 1), (Multimeter, 1), (CircuitBoard, 2)], &[(Generator, 2)], "Armour-piercing rounds, sights, a suppressor, plates"),
            ] },
            Laboratory => const { &[
                step(&[(Wood, 30), (Stone, 20), (Cloth, 10), (Soap, 1)], &[], "Bandages, tourniquets, painkillers"),
                step(&[(MetalParts, 20), (WaterFilter, 1), (LightBulbs, 2), (GasCylinder, 1)], &[(Generator, 1), (Water, 1)], "Medkits, clotting gauze, surgical kits"),
                step(&[(MetalParts, 40), (SampleCase, 1), (GeigerCounter, 1), (WaterFilter, 2)], &[(Generator, 2), (Water, 2)], "Adrenaline and injectors"),
            ] },
            Intel => const { &[
                step(&[(Wood, 40), (HandRadio, 1), (Batteries, 2)], &[], "You hear which drivers and lookouts have come, and better prices"),
                step(&[(IntelFolder, 2), (HandPhone, 2), (CircuitBoard, 2), (CopperWire, 3)], GEN, "In as a scav every 10 minutes, not 15"),
                step(&[(IntelFolder, 4), (LaptopComputer, 1), (HardDrive, 2), (CodeBook, 1)], &[(Generator, 3)], "In as a scav every 5 minutes"),
            ] },
            Water => const { &[
                step(&[(Wood, 30), (Canvas, 1), (EmptyBottle, 2)], &[], "A bottle every 2 hours, up to 3"),
                step(&[(MetalParts, 15), (WaterFilter, 1), (DuctTape, 1)], &[], "A bottle every hour, up to 6"),
                step(&[(MetalParts, 30), (WaterFilter, 2), (Spanner, 1)], GEN, "Two bottles an hour, up to 12"),
            ] },
            Kitchen => const { &[
                step(&[(Stone, 30), (Wood, 20)], &[], "Hot stew, pine tea"),
                step(&[(Wood, 60), (SeedPacket, 1), (Fertiliser, 1)], &[(Water, 1)], "Potatoes and cabbages, crackers"),
                step(&[(MetalParts, 25), (GasCylinder, 1), (CopperWire, 2)], &[(Water, 2), (Generator, 1)], "Jerky, and something stronger"),
            ] },
            Wash => const { &[
                step(&[(Wood, 30), (Rope, 1), (Soap, 1)], &[], "Cloth, slings and satchels"),
                step(&[(Wood, 40), (MetalParts, 10), (Soap, 2), (Rope, 2)], &[(Water, 1)], "Chest rigs and rucksacks"),
                step(&[(MetalParts, 30), (Spanner, 1), (Soap, 3), (Canvas, 2)], &[(Water, 2), (Generator, 1)], "Belt kits and raid packs"),
            ] },
        }
    }
}

/// Something a station makes.
pub struct Craft {
    pub at: Spot,
    pub level: u8,
    pub out: (ItemId, u16),
    pub needs: Needs,
    pub secs: u32,
    /// Hours of petrol it uses.
    pub power: u32,
}

const fn make(at: Spot, level: u8, out: (ItemId, u16), needs: Needs, secs: u32, power: u32) -> Craft {
    Craft { at, level, out, needs, secs, power }
}

pub const CRAFTS: &[Craft] = &[
    make(Spot::Workbench, 1, (MetalParts, 4), &[(IronOre, 5)], 10 * MIN, 0),
    make(Spot::Workbench, 1, (Ammo9, 30), &[(MetalParts, 5), (Stone, 5)], 15 * MIN, 0),
    make(Spot::Workbench, 1, (Ammo12g, 12), &[(MetalParts, 4), (Stone, 4), (Cloth, 1)], 15 * MIN, 0),
    make(Spot::Workbench, 1, (Pickaxe, 1), &[(Wood, 10), (MetalParts, 2)], 10 * MIN, 0),
    make(Spot::Workbench, 2, (Ammo762, 30), &[(MetalParts, 9), (Stone, 6)], 40 * MIN, 1),
    make(Spot::Workbench, 2, (Ammo545, 30), &[(MetalParts, 9), (Stone, 6)], 40 * MIN, 1),
    make(Spot::Workbench, 2, (Ammo556, 30), &[(MetalParts, 9), (Stone, 6)], 40 * MIN, 1),
    make(Spot::Workbench, 2, (MuzzleBrake, 1), &[(MetalParts, 8)], HOUR, 1),
    make(Spot::Workbench, 2, (SoftVest, 1), &[(Cloth, 18), (MetalParts, 8)], 2 * HOUR, 2),
    make(Spot::Workbench, 3, (Ammo762Ap, 20), &[(MetalParts, 18), (Stone, 10)], 3 * HOUR, 3),
    make(Spot::Workbench, 3, (RedDot, 1), &[(CircuitBoard, 1), (Batteries, 1), (MetalParts, 6)], 2 * HOUR, 2),
    make(Spot::Workbench, 3, (Suppressor762, 1), &[(MetalParts, 20), (DuctTape, 1)], 4 * HOUR, 3),
    make(Spot::Workbench, 3, (MilitiaCarrier, 1), &[(Cloth, 14), (MetalParts, 30)], 6 * HOUR, 4),
    make(Spot::Laboratory, 1, (Bandage, 4), &[(Cloth, 2)], 5 * MIN, 0),
    make(Spot::Laboratory, 1, (Tourniquet, 2), &[(Cloth, 2), (MetalParts, 1)], 10 * MIN, 0),
    make(Spot::Laboratory, 1, (Painkillers, 1), &[(Fiber, 12), (Water, 1)], 20 * MIN, 0),
    make(Spot::Laboratory, 2, (ClottingGauze, 2), &[(Bandage, 2), (Stone, 4), (Water, 1)], 30 * MIN, 1),
    make(Spot::Laboratory, 2, (Medkit, 1), &[(Bandage, 4), (Painkillers, 1), (Cloth, 2)], HOUR, 1),
    make(Spot::Laboratory, 2, (SurgicalKit, 1), &[(MetalParts, 6), (Bandage, 2), (Soap, 1)], 90 * MIN, 1),
    make(Spot::Laboratory, 3, (Adrenaline, 1), &[(Painkillers, 2), (Water, 1), (SampleCase, 1)], 2 * HOUR, 2),
    make(Spot::Laboratory, 3, (ClotPen, 1), &[(ClottingGauze, 2), (Adrenaline, 1)], 3 * HOUR, 3),
    make(Spot::Laboratory, 3, (MendPen, 1), &[(Medkit, 1), (Adrenaline, 1)], 4 * HOUR, 3),
    make(Spot::Kitchen, 1, (HotStew, 2), &[(CannedStew, 2), (Wood, 2)], 5 * MIN, 0),
    make(Spot::Kitchen, 1, (PineTea, 1), &[(Fiber, 4), (Water, 1), (Wood, 1)], 5 * MIN, 0),
    make(Spot::Kitchen, 2, (Potatoes, 4), &[(SeedPacket, 1), (Water, 1)], 4 * HOUR, 0),
    make(Spot::Kitchen, 2, (Cabbage, 3), &[(SeedPacket, 1), (Water, 1)], 3 * HOUR, 0),
    make(Spot::Kitchen, 2, (Crackers, 3), &[(Potatoes, 2), (Wood, 2)], 30 * MIN, 0),
    make(Spot::Kitchen, 3, (OldWhisky, 1), &[(Potatoes, 6), (Water, 2), (EmptyBottle, 1)], 8 * HOUR, 2),
    make(Spot::Wash, 1, (Cloth, 4), &[(Fiber, 10)], 10 * MIN, 0),
    make(Spot::Wash, 1, (SlingBag, 1), &[(Cloth, 5), (Fiber, 3)], 20 * MIN, 0),
    make(Spot::Wash, 1, (Satchel, 1), &[(Cloth, 7), (Fiber, 4)], 30 * MIN, 0),
    make(Spot::Wash, 2, (ChestRig, 1), &[(Cloth, 8), (Fiber, 4)], 45 * MIN, 0),
    make(Spot::Wash, 2, (HikingPack, 1), &[(Cloth, 12), (Rope, 1)], HOUR, 0),
    make(Spot::Wash, 3, (BeltKit, 1), &[(Cloth, 14), (Canvas, 1), (MetalParts, 4)], 2 * HOUR, 1),
    make(Spot::Wash, 3, (RaidPack, 1), &[(Cloth, 18), (Canvas, 1), (MetalParts, 8)], 3 * HOUR, 1),
];

/// Something being made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub at: Spot,
    pub out: (ItemId, u16),
    /// When it's ready, and how long it takes, by the server's clock.
    pub done: u64,
    pub secs: u32,
}

/// Everything somebody has put up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hideout {
    pub up: Vec<(Spot, u8)>,
    pub jobs: Vec<Job>,
    /// Hours of petrol in the generator.
    pub fuel: u32,
    /// When the collector was last empty.
    pub rain: u64,
}

/// What can be asked for there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Work {
    Build(Spot),
    /// One of `CRAFTS`.
    Make(u16),
    /// What a station's finished with.
    Take(Spot),
    /// A jerrycan into the generator.
    Fuel,
}

/// How many of something you have at home, on you or in the stash.
pub fn have(id: ItemId, inv: &Inventory, stash: &Grid) -> u32 {
    inv.count(id) + stash.count(id)
}

fn all_there(needs: Needs, inv: &Inventory, stash: &Grid) -> bool {
    needs.iter().all(|(id, n)| have(*id, inv, stash) >= *n as u32)
}

impl Hideout {
    pub fn level(&self, s: Spot) -> u8 {
        self.up.iter().find(|u| u.0 == s).map_or(0, |u| u.1)
    }

    pub fn tank(&self) -> u32 {
        TANK[self.level(Spot::Generator).min(3) as usize]
    }

    pub fn job(&self, s: Spot) -> Option<&Job> {
        self.jobs.iter().find(|j| j.at == s)
    }

    /// Bottles in the collector, and when there'll be another.
    pub fn bottles(&self, now: u64) -> (u32, Option<u64>) {
        let (each, most) = RAIN[self.level(Spot::Water).min(3) as usize];
        if each == 0 {
            return (0, None);
        }
        let n = (now.saturating_sub(self.rain) / each as u64).min(most as u64) as u32;
        (n, (n < most).then(|| self.rain + (n as u64 + 1) * each as u64))
    }

    /// Whether that can be done, and if not, why.
    pub fn may(&self, w: Work, inv: &Inventory, stash: &Grid, now: u64) -> Result<(), String> {
        let short = |needs| if all_there(needs, inv, stash) { Ok(()) } else { Err("You haven't got everything that takes.".to_string()) };
        match w {
            Work::Build(s) => {
                let Some(next) = s.steps().get(self.level(s) as usize) else { return Err("That's as good as it gets.".into()) };
                if let Some((o, l)) = next.after.iter().find(|(o, l)| self.level(*o) < *l) {
                    return Err(format!("Needs the {} at level {l} first.", o.name().to_lowercase()));
                }
                short(next.needs)
            }
            Work::Make(n) => {
                let Some(c) = CRAFTS.get(n as usize) else { return Err("There's no such thing.".into()) };
                if self.level(c.at) < c.level {
                    return Err(format!("Needs level {}.", c.level));
                }
                if self.job(c.at).is_some() {
                    return Err("There's something on already.".into());
                }
                if self.fuel < c.power {
                    return Err("The generator hasn't enough petrol.".into());
                }
                short(c.needs)
            }
            Work::Take(Spot::Water) => if self.bottles(now).0 > 0 { Ok(()) } else { Err("It's empty.".into()) },
            Work::Take(s) => if self.job(s).is_some_and(|j| j.done <= now) { Ok(()) } else { Err("It isn't ready.".into()) },
            Work::Fuel => {
                if self.fuel + CAN > self.tank() {
                    return Err("There's no room for a can.".into());
                }
                short(&[(FuelCan, 1)])
            }
        }
    }
}

// The page.

/// Something pressed on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Open,
    Shut,
    Look(Spot),
    Do(Work),
    /// The traders, one of them, and something bought or sold.
    Trade,
    Stall(u8),
    Deal(Deal),
}

/// Text that counts down to a time on the server's clock.
#[derive(Component)]
pub struct Until(u64, &'static str);

/// The bar beside it: when it's full, and how long that takes.
#[derive(Component)]
pub struct Filling(u64, u32);

fn clock() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

impl Raids {
    /// What the time is where the server is.
    pub fn now(&self) -> u64 {
        (clock() + self.ahead).max(0.0) as u64
    }

    pub(super) fn set_clock(&mut self, now: u64) {
        self.ahead = now as f64 - clock();
    }
}

fn long(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs.div_ceil(60)),
        _ if secs.is_multiple_of(3600) => format!("{} h", secs / 3600),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

pub fn pressed(p: Press, line: Option<&Line>, raids: &mut Raids, scrolls: &mut crate::inventory_ui::Scrolls) {
    raids.said = None;
    match p {
        Press::Open => raids.looking = Some(raids.looking.unwrap_or(Spot::Workbench)),
        Press::Shut => (raids.looking, raids.at) = (None, None),
        Press::Look(s) => (raids.looking, scrolls.0[5]) = (Some(s), 0.0),
        Press::Do(w) => if let Some(l) = line { ask(l, &Ask::Work(w)) },
        Press::Trade => raids.at = Some(raids.at.unwrap_or(STALLS[0].who)),
        Press::Stall(s) => (raids.at, scrolls.0[6], scrolls.0[7]) = (Some(s), 0.0, 0.0),
        Press::Deal(d) => if let Some(l) = line { ask(l, &Ask::Deal(d)) },
    }
}

/// Clocks and bars, and the page again when something's ready.
pub fn tick(raids: Res<Raids>, mut menu: ResMut<Menu>, mut texts: Query<(&Until, &mut Text)>, mut bars: Query<(&Filling, &mut Node)>, mut had: Local<u64>) {
    if menu.screen != Screen::Online || raids.looking.is_none() {
        return;
    }
    let now = raids.now();
    for (u, mut t) in &mut texts {
        if u.0 <= now && u.0 > *had && *had > 0 {
            menu.touch();
        }
        let s = format!("{}{}", u.1, long(u.0.saturating_sub(now)));
        if t.0 != s {
            t.0 = s;
        }
    }
    for (f, mut n) in &mut bars {
        let w = percent(100.0 * (1.0 - f.0.saturating_sub(now) as f32 / f.1.max(1) as f32).clamp(0.0, 1.0));
        if n.width != w {
            n.width = w;
        }
    }
    *had = now;
}

const SHORT: Color = Color::srgb(0.80, 0.42, 0.34);

pub fn press(p: &mut ChildSpawnerCommands, label: &str, w: Option<Press>) {
    let look = (Node { padding: UiRect::axes(px(16), px(6)), border: UiRect::left(px(3)), flex_shrink: 0.0, ..default() }, BorderColor::all(Color::NONE));
    let text = |c| (Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.5), TextColor(c));
    match w {
        Some(w) => p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(w), BackgroundColor(Color::NONE), look)).with_child(text(ACCENT)),
        None => p.spawn(look).with_child(text(DIM.with_alpha(0.45))),
    };
}

/// What something takes: a picture of each, how many you have and how many it wants.
fn needs(p: &mut ChildSpawnerCommands, all: Needs, inv: &Inventory, stash: &Grid, names: bool) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(if names { 20 } else { 12 }), row_gap: px(6), flex_grow: if names { 0.0 } else { 1.0 }, ..default() }).with_children(|r| {
        for (id, n) in all {
            let got = have(*id, inv, stash);
            r.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|c| {
                if let Some(i) = crate::icons::icon(*id) {
                    c.spawn((ImageNode::new(i), Node { width: px(26), height: px(26), ..default() }));
                }
                let label = if names { format!("{}  {}/{n}", id.def().name, got.min(9999)) } else { format!("{}/{n}", got.min(9999)) };
                c.spawn((Text::new(label), fonts::regular(14.0), TextColor(if got >= *n as u32 { INK } else { SHORT })));
            });
        }
    });
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, on: Spot, down: f32) {
    let (hide, now) = (&raids.hide, raids.now());
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let small = |s: String, c: Color| (Text::new(s), fonts::regular(15.0), TextColor(c));
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(64), px(44)), column_gap: px(36), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.84)))).with_children(|page| {
        page.spawn(Node { width: px(330), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|p| {
            p.spawn((Text::new("HIDEOUT"), fonts::title(56.0), LetterSpacing::Px(5.0), TextColor(INK), Node { margin: UiRect::bottom(px(10)), ..default() }));
            for s in Spot::ALL {
                let (level, most) = (hide.level(s), s.steps().len());
                let ready = hide.may(Work::Take(s), inv, stash, now).is_ok();
                p.spawn((
                    Interaction::default(),
                    bevy::ui::FocusPolicy::Block,
                    Btn::Hide(Press::Look(s)),
                    Node { padding: UiRect::axes(px(14), px(7)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|b| {
                    b.spawn((Text::new(s.name().to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 21.0), LetterSpacing::Px(1.5), TextColor(if s == on { ACCENT } else if level > 0 { INK } else { DIM })));
                    b.spawn(Node { column_gap: px(5), align_items: AlignItems::Center, ..default() }).with_children(|d| {
                        if ready {
                            d.spawn((Text::new("READY"), fonts::bold(11.0), LetterSpacing::Px(1.0), TextColor(ACCENT), Node { margin: UiRect::right(px(6)), ..default() }));
                        }
                        for n in 0..most {
                            d.spawn((Node { width: px(8), height: px(8), border: UiRect::all(px(1)), ..default() }, BorderColor::all(DIM), BackgroundColor(if n < level as usize { ACCENT } else { Color::NONE })));
                        }
                    });
                });
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            big_button(p, "BACK", Btn::Hide(Press::Shut));
        });
        page.spawn((
            Node { flex_grow: 1.0, min_width: px(0), max_width: px(980), flex_direction: FlexDirection::Column, padding: UiRect::all(px(24)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.09)),
        ))
        .with_children(|p| {
            let level = hide.level(on);
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, ..default() }).with_children(|r| {
                r.spawn((Text::new(on.name().to_uppercase()), fonts::title(34.0), LetterSpacing::Px(3.0), TextColor(INK)));
                r.spawn(small(if level == 0 { "Not built".into() } else { format!("Level {level} of {}", on.steps().len()) }, DIM));
            });
            p.spawn(small(on.about().into(), INK.with_alpha(0.85)));
            if let Some(s) = &raids.said {
                p.spawn(small(s.clone(), ACCENT));
            }
            let rule = |p: &mut ChildSpawnerCommands| {
                p.spawn((Node { height: px(1), margin: UiRect::vertical(px(5)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09))));
            };
            if let Some(next) = on.steps().get(level as usize) {
                rule(p);
                let may = hide.may(Work::Build(on), inv, stash, now);
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn(small(format!("Level {}: {}", level + 1, next.gives), INK));
                    press(r, if level == 0 { "BUILD" } else { "BUILD UP" }, may.is_ok().then_some(Press::Do(Work::Build(on))));
                });
                needs(p, next.needs, inv, stash, true);
                for (o, l) in next.after.iter().filter(|(o, l)| hide.level(*o) < *l) {
                    p.spawn(small(format!("Needs the {} at level {l} first", o.name().to_lowercase()), SHORT));
                }
            }
            if on == Spot::Generator && level > 0 {
                rule(p);
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn(small(format!("Petrol for {} hours, of {}. You have {} jerrycans, {CAN} hours each.", hide.fuel, hide.tank(), have(FuelCan, inv, stash)), INK));
                    press(r, "FILL UP", hide.may(Work::Fuel, inv, stash, now).is_ok().then_some(Press::Do(Work::Fuel)));
                });
            }
            if on == Spot::Water && level > 0 {
                rule(p);
                let (n, next) = hide.bottles(now);
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    r.spawn(small(format!("{n} {} ready", if n == 1 { "bottle" } else { "bottles" }), INK));
                    match next {
                        Some(t) => r.spawn((Until(t, "Another in "), Text::default(), fonts::regular(15.0), TextColor(DIM))),
                        None => r.spawn(small("Full".into(), DIM)),
                    };
                    press(r, "TAKE", (n > 0).then_some(Press::Do(Work::Take(on))));
                });
            }
            if let Some(j) = hide.job(on) {
                rule(p);
                let done = j.done <= now;
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(14), ..default() }).with_children(|r| {
                    r.spawn(small(format!("{} x{}", j.out.0.def().name, j.out.1), INK));
                    if done {
                        r.spawn(small("Ready".into(), ACCENT));
                    } else {
                        r.spawn((Until(j.done, ""), Text::default(), fonts::regular(15.0), TextColor(DIM)));
                    }
                    press(r, "TAKE", done.then_some(Press::Do(Work::Take(on))));
                });
                p.spawn((Node { height: px(2), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_child((Filling(j.done, j.secs), Node { height: percent(100), ..default() }, BackgroundColor(ACCENT)));
            }
            let mine: Vec<_> = CRAFTS.iter().enumerate().filter(|c| c.1.at == on).collect();
            if !mine.is_empty() {
                rule(p);
                p.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                    for (n, c) in mine {
                        let open = level >= c.level;
                        let w = Work::Make(n as u16);
                        p.spawn((Node { align_items: AlignItems::Center, column_gap: px(12), min_height: px(42), flex_shrink: 0.0, padding: UiRect::horizontal(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(|r| {
                            if let Some(i) = crate::icons::icon(c.out.0) {
                                r.spawn((ImageNode { image: i, color: Color::WHITE.with_alpha(if open { 1.0 } else { 0.35 }), ..default() }, Node { width: px(34), height: px(34), flex_shrink: 0.0, ..default() }));
                            }
                            let name = if c.out.1 > 1 { format!("{} x{}", c.out.0.def().name, c.out.1) } else { c.out.0.def().name.into() };
                            r.spawn((small(name, if open { INK } else { DIM }), Node { width: px(210), flex_shrink: 0.0, ..default() }));
                            if open {
                                needs(r, c.needs, inv, stash, false);
                                let power = if c.power > 0 { format!("   {} h petrol", c.power) } else { String::new() };
                                r.spawn((small(format!("{}{power}", long(c.secs as u64)), DIM), Node { flex_shrink: 0.0, ..default() }));
                                press(r, "MAKE", hide.may(w, inv, stash, now).is_ok().then_some(Press::Do(w)));
                            } else {
                                r.spawn(small(format!("Level {}", c.level), DIM));
                            }
                        });
                    }
                });
            }
        });
    });
}
