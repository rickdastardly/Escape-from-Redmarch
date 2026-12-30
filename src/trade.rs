//! Trading. Mara deals in medicine, food and gear; Corwin in guns, rounds and parts; Varley in
//! what the Garrison carries. Talk to them (F) when they've no task for you, and buy and sell for old banknotes. What they have
//! changes every day, and the more tasks you've done for someone the better their prices.
//!
//! How much of it they'll let you see goes by how far they trust you, in four ranks: your level, the
//! tasks you've done for them and the notes that have changed hands. They'll also swap things for
//! things, and do some jobs: mend a gun, see to your wounds, feed you, send somebody for your bags.

#![allow(deprecated)]

use crate::{
    Notify, UiMode,
    deeds::Deed,
    fonts,
    hud::font,
    inventory_ui::{Scroller, Scrolls},
    items::{Category, Grid, GridRef, Inventory, Item, ItemId, LootBox, Rarity},
    market::{self, Holder},
    sky::DayClock,
    factions::Ties,
    health::{Body, Part},
    story::{PEOPLE, Status, Story},
};
use bevy::{prelude::*, text::LetterSpacing};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::{IndexedRandom, SliceRandom}};

const INK: Color = Color::srgb(0.86, 0.84, 0.76);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.5);
const GOLD: Color = Color::srgb(0.78, 0.66, 0.38);
const GREEN: Color = Color::srgb(0.62, 0.78, 0.50);
const RED: Color = Color::srgb(0.85, 0.45, 0.33);

/// Somebody with a stall at a market: they come after everybody with a name in the story.
fn holder(who: usize) -> Option<&'static Holder> {
    market::holders().get(who.checked_sub(PEOPLE.len())?)
}

pub fn at_stall(i: usize) -> usize {
    PEOPLE.len() + i
}

fn everybody() -> usize {
    PEOPLE.len() + market::holders().len()
}

fn name_of(who: usize) -> &'static str {
    holder(who).map_or_else(|| PEOPLE[who].name, |h| h.name.as_str())
}

/// What a market's calling out for pays more, whoever's stall it is there.
fn extra(who: usize, day: u32, c: Category) -> f32 {
    holder(who).map_or(0.0, |h| market::premium(h.market, day, c))
}

/// What they deal in, as you'd say it: "Medicine, food and cloth".
fn line_of(who: usize) -> String {
    use Category::*;
    let words = [(Weapon, "guns"), (Ammo, "rounds"), (Magazine, "magazines"), (Part, "gun parts"), (Medical, "medicine"), (Food, "food"), (Helmet, "helmets"), (Rig, "vests"), (Backpack, "packs"), (Tool, "tools"), (Electronics, "electronics"), (Resource, "materials"), (Key, "keys"), (Case, "cases")];
    let all: Vec<&str> = words.into_iter().filter(|(c, _)| deals_in(who, *c)).map(|(_, w)| w).collect();
    let (last, rest) = all.split_last().expect("everyone deals in something");
    let s = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
    s[..1].to_uppercase() + &s[1..]
}

/// What each person mostly deals in: they carry these, and give a fair price for them.
fn deals_in(who: usize, cat: Category) -> bool {
    use Category::*;
    if let Some(h) = holder(who) {
        return h.line.deals_in(cat);
    }
    match PEOPLE[who].id {
        "mara" => matches!(cat, Key | Medical | Food | Resource | Backpack | Rig | Glasses | Valuable),
        // What a quartermaster walked off with.
        "varley" => matches!(cat, Case | Ammo | Magazine | Helmet | Armour | Headset | Mask | Rig | Part | Medical | Valuable),
        "magda" => matches!(cat, Key | Tool | Resource | Food | Medical | Valuable),
        "tallow" => matches!(cat, Case | Weapon | Ammo | Magazine | Part | Valuable),
        "hester" => matches!(cat, Food | Rig | Mask | Glasses | Backpack | Resource | Medical | Valuable),
        "quill" => matches!(cat, Key | Electronics | Valuable | Part | Weapon),
        "lammas" => matches!(cat, Medical | Helmet | Armour | Headset | Mask | Rig | Ammo | Valuable),
        "imre" => matches!(cat, Tool | Resource | Food | Magazine | Valuable),
        "sedge" => matches!(cat, Key | Food | Medical | Resource | Backpack | Valuable),
        "crispin" => matches!(cat, Key | Case | Tool | Electronics | Valuable | Part),
        "strand" => matches!(cat, Case | Weapon | Ammo | Magazine | Helmet | Armour | Headset | Mask | Rig | Valuable),
        "dessa" => matches!(cat, Ammo | Magazine | Part | Medical | Rig | Armour | Headset | Glasses | Valuable),
        "isolde" => matches!(cat, Case | Medical | Food | Resource | Valuable),
        "barnaby" => matches!(cat, Key | Case | Tool | Valuable | Backpack | Food),
        "katya" => matches!(cat, Key | Electronics | Tool | Resource | Part | Valuable),
        "wynn" => matches!(cat, Key | Electronics | Valuable | Backpack | Medical),
        "tam" => matches!(cat, Food | Weapon | Ammo | Resource | Valuable),
        "rowan" => matches!(cat, Tool | Weapon | Ammo | Key | Backpack | Valuable),
        "posy" => matches!(cat, Food | Medical | Resource | Case | Valuable),
        "dez" => matches!(cat, Key | Case | Electronics | Valuable | Food | Magazine),
        _ => matches!(cat, Key | Case | Weapon | Ammo | Magazine | Part | Tool | Helmet | Mask | Glasses | Electronics | Valuable),
    }
}

/// One thing on offer: what, how many are left, and how many come in a purchase.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: ItemId,
    pub left: u16,
    pub lot: u16,
}

/// Rounds and materials are sold by the handful.
fn lot(id: ItemId) -> u16 {
    match id.def().cat {
        _ if matches!(id, ItemId::FragGrenade | ItemId::SmokeGrenade | ItemId::FuelCan) => 1,
        Category::Ammo => 10,
        Category::Resource => id.def().stack.min(5),
        _ => 1,
    }
}

/// What `who` has today: the staples always, the rarer things some days.
pub fn stock(who: usize, day: u32) -> Vec<Offer> {
    let mut rng = StdRng::seed_from_u64(0x7ade_0000 ^ (day as u64) << 8 ^ who as u64);
    let mut all: Vec<ItemId> = crate::icons::every_item().into_iter().filter(|i| deals_in(who, i.def().cat) && i.def().cat != Category::Valuable && *i != ItemId::LakeWater && !crate::goods::is_marked(*i)).collect();
    all.shuffle(&mut rng);
    let mut out: Vec<Offer> = Vec::new();
    for id in all {
        // There's a lot of odds and ends in the world, and only so much of it on one table.
        let odd = if holder(who).is_some() { 1.3 } else if crate::goods::knows(id) || crate::gear::find(id).is_some() { 0.45 } else { 1.0 };
        let (chance, most) = match id.rarity() {
            Rarity::Common => (0.85, 6),
            Rarity::Uncommon => (0.5, 3),
            Rarity::Rare => (0.2, 1),
        };
        if rng.random::<f32>() < chance * odd {
            out.push(Offer { id, left: rng.random_range(1..=most) * if lot(id) > 1 { 2 } else { 1 }, lot: lot(id) });
        }
    }
    out.sort_by_key(|o| (o.id.def().cat as u8, o.id.value(), o.id.def().name));
    out
}

const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// What each rank after the first takes: your level, tasks done for them, and notes changed hands.
const RANKS: [(u32, u32, u32); 3] = [(4, 1, 400), (8, 3, 1500), (13, 5, 4000)];

/// Where you've got to with somebody, in the same three.
fn been(who: usize, story: &Story, ties: &Ties, level: u32) -> (u32, u32, u32) {
    let Some(p) = PEOPLE.get(who) else { return (level, 0, 0) };
    let done = (0..story.defs.len()).filter(|i| story.status[*i] == Status::Done && story.defs[*i].giver == p.id).count();
    (level, done as u32, ties.traded.get(p.id).copied().unwrap_or(0))
}

/// One to four: how much they'll let you see. Behind a stall they only go by your name.
fn rank(who: usize, (level, done, notes): (u32, u32, u32)) -> usize {
    1 + RANKS.iter().take_while(|r| level >= r.0 && (holder(who).is_some() || done >= r.1 && notes >= r.2)).count()
}

/// The rank it takes to be sold something.
fn rank_for(id: ItemId) -> usize {
    1 + RANKS.iter().take_while(|r| crate::level::trusted_with(id) >= r.0).count()
}

/// Notes have changed hands. Says so if that's what it took.
fn dealt(who: usize, story: &Story, ties: &mut Ties, level: u32, notes: u32) -> Option<String> {
    let p = PEOPLE.get(who)?;
    let was = rank(who, been(who, story, ties, level));
    *ties.traded.entry(p.id.into()).or_default() += notes;
    let now = rank(who, been(who, story, ties, level));
    (now > was).then(|| format!("{} trusts you more: loyalty {}", p.name, NUMERALS[now - 1]))
}

/// Things for things: no notes in it.
#[derive(Clone, Debug, PartialEq)]
struct Swap {
    get: ItemId,
    lot: u16,
    want: Vec<(ItemId, u16)>,
}

/// What somebody's always after, whatever else they deal in: they pay a little over for it, and
/// most mornings there's a swap going for some.
#[rustfmt::skip]
pub fn collects(who: usize) -> &'static [ItemId] {
    use ItemId::*;
    use market::Line;
    if let Some(h) = holder(who) {
        return match h.line {
            Line::Guns => &[GunOil, CleaningKit, Gunpowder, Whetstone, FileSet, Bolts, WeldingRods, SpringSet, FuelAdditive],
            Line::Food => &[Sugar, Salt, TeaTin, CoffeeTin, Honey, Teapot, MessTin, BrownAle, JamJar, FarmCheese, Kettle],
            Line::Medicine => &[Antibiotics, Syringes, SurgicalSpirit, SalineBottle, Peroxide, RubberGloves, Stethoscope, BloodPlasma, Vitamins, Ophthalmoscope],
            Line::Scrap => &[ElectricMotor, Relay, Capacitors, Fuses, Hose, CopperWire, PowerSupply, SteelPipe, BallBearings, CircuitBoard, HeatingElement, Chain],
            Line::Curios => &[ChinaCat, SilverSpoons, Brooch, VinylRecord, ChessSet, TinGlobe, OilPainting, EnamelEgg, WoodenHorse, SilverTeapot, Decanter, BronzeLion],
        };
    }
    match PEOPLE[who].id {
        "mara" => &[Antibiotics, Syringes, SalineBottle, SurgicalSpirit, Thermometer, TeaTin, Towel, BloodPlasma, WaterTablets],
        "corwin" => &[GunOil, CleaningKit, Gunpowder, Whetstone, FileSet, RatchetSet, ThermalCore, SpringSet, BallBearings, ImageTube],
        "varley" => &[SealedOrders, Microfilm, SurveyMap, SatPhone, SignalCable, RationPack, BootPolish, GreyFolder, BodyCamera, AramidCloth],
        "magda" => &[Cement, WeldingRods, PipeWrench, Planks, Sugar, Soap, LampOil, AngleGrinder, CoalSack, Chain],
        "tallow" => &[SilverSpoons, Brooch, OldWhisky, OilPainting, FlashDrive, PlayingCards, GoldChain, SignetRing, CigaretteCase],
        "hester" => &[Rope, Canvas, BrassCompass, FishingReel, LampOil, RailwayLamp, Sardines, BottledShip, Chain],
        "quill" => &[Processor, MemorySticks, FlashDrive, HardDrive, CoolingFan, RadioValves, CircuitBoard, LithiumCell, LockedDrive],
        "lammas" => &[PrayerBook, Censer, Candlestick, PaintedSaint, LampOil, Microscope, Candles, Violin, CarvedOwl],
        "imre" => &[Whetstone, Twine, Hacksaw, Planks, Matches, Razor, Sandpaper, TinSnips],
        "sedge" => &[LampOil, Hose, SeedPacket, Fertiliser, FishingReel, Teapot, Salt, InsectSpray, WaterTablets],
        "crispin" => &[SolderingIron, Capacitors, Relay, OldCamera, AlarmClock, TapeMeasure, CircuitBoard, HeatingElement, StrongMagnet],
        "strand" => &[SealedOrders, RationPack, GunOil, SignalCable, SatPhone, BootPolish, GreyFolder, RadarTile, SpringSet],
        "dessa" => &[Gunpowder, FilterCartridge, ThermalCore, CleaningKit, EnergyDrink, Thermite, AramidCloth],
        "isolde" => &[Antibiotics, Reagent, Microscope, TestTubes, XrayPlates, Defibrillator, BloodPlasma, VeinFinder, UvLamp, Ventilator],
        "barnaby" => &[OldCoins, BrassCompass, TinGlobe, SurveyMap, EnamelEgg, ChessSet, PhotoAlbum, FirstEdition, ChinaVase, CarriageClock],
        "katya" => &[SolarPanel, ElectricMotor, PowerSupply, PowerCell, Relay, Fuses, LithiumCell, PressureGauge],
        "wynn" => &[RadioValves, VinylRecord, SignalCable, SatPhone, OldCamera, HandheldGame, TapeRecorder, OperaGlasses, FlightRecorder],
        "tam" => &[Sugar, OatBar, Gherkins, SeedPacket, Fertiliser, BrownAle, FarmCheese, JamJar, RyeLoaf],
        "rowan" => &[Whetstone, Hacksaw, Planks, GunOil, Honey, Glue, Sandpaper, CarvedOwl],
        "posy" => &[Paperback, WritingPaper, HandheldGame, ChinaCat, Chocolate, Sugar, WoodenHorse, SewingKit, Candles],
        "dez" => &[EnergyDrink, PlayingCards, FlashDrive, Cigarettes, OldWhisky, Scent, Moonshine, GoldWatch, Noodles],
        _ => &[],
    }
}

/// Who's after this, of the people with names.
pub fn wanted_by(id: ItemId) -> Vec<&'static str> {
    (0..PEOPLE.len()).filter(|w| collects(*w).contains(&id)).map(|w| PEOPLE[w].name).collect()
}

/// What `who` would take for something of theirs today. It can be a rank above what they'd sell you.
fn swaps(who: usize, day: u32) -> Vec<Swap> {
    use Category::*;
    let mut rng = StdRng::seed_from_u64(0x5a4a_0000 ^ (day as u64) << 8 ^ who as u64);
    let usual = |i: &ItemId| *i != ItemId::LakeWater && *i != ItemId::Cash && !crate::goods::is_marked(*i);
    let every = crate::icons::every_item();
    let mut goods: Vec<ItemId> = every.iter().copied().filter(|i| deals_in(who, i.def().cat) && usual(i) && !matches!(i.def().cat, Valuable | Resource | Electronics | Key) && i.value() * lot(*i) as u32 >= 45 && !collects(who).contains(i)).collect();
    goods.shuffle(&mut rng);
    let odds: Vec<ItemId> = every.into_iter().filter(|i| usual(i) && matches!(i.def().cat, Valuable | Electronics | Tool | Food | Resource | Medical) && i.value() >= 4 && !matches!(i, ItemId::Hatchet | ItemId::Pickaxe)).collect();
    let mut out: Vec<Swap> = Vec::new();
    for get in goods {
        if out.len() == 6 {
            break;
        }
        let lot = lot(get);
        let worth = (get.value() * lot as u32) as f32;
        // Two or three sorts of thing that come to about as much.
        let found = (0..40).find_map(|_| {
            let mut want: Vec<(ItemId, u16)> = Vec::new();
            let parts = rng.random_range(1..=3);
            // The first few are for what they collect.
            let from: &[ItemId] = if out.len() < 4 { collects(who) } else { &odds };
            for left in (1..=parts).rev() {
                let owed = worth - want.iter().map(|(i, n)| (i.value() * *n as u32) as f32).sum::<f32>();
                let id = *from.choose(&mut rng)?;
                let n = (owed / left as f32 / id.value() as f32).round();
                if id == get || want.iter().any(|w| w.0 == id) || !(1.0..=8.0).contains(&n) {
                    return None;
                }
                want.push((id, n as u16));
            }
            let sum: f32 = want.iter().map(|(i, n)| (i.value() * *n as u32) as f32).sum();
            (0.88..1.12).contains(&(sum / worth)).then_some(want)
        });
        out.extend(found.map(|want| Swap { get, lot, want }));
    }
    out.sort_by_key(|s| rank_for(s.get));
    out
}

/// A job somebody will do for you.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Job {
    /// The thing with this number, made good.
    Mend(u32),
    Doctor,
    Meal,
    /// Everything you've dropped by dying, brought here.
    Bags,
}

/// What they'll take on: whether they mend guns, armour, people, feed you, and fetch.
fn does(who: usize) -> [bool; 5] {
    use Category::*;
    let d = |c| deals_in(who, c);
    [d(Weapon) || d(Part) || d(Tool), d(Helmet) || d(Rig), d(Medical), d(Food), holder(who).is_none()]
}

/// How good as new they can make a thing, by how well they know you.
const GOOD: [f32; 4] = [0.85, 0.92, 0.97, 1.0];

fn mending(it: &Item, rank: usize) -> Option<u32> {
    let good = GOOD[rank - 1];
    (it.condition < good - 0.01).then(|| (it.id.value() as f32 * 0.4 * (good - it.condition)).ceil().max(4.0) as u32)
}

/// What a doctor asks for putting you right, if there's anything to put right.
fn doctoring(b: &Body) -> Option<u32> {
    let hurt: f32 = Part::ALL.into_iter().map(|p| (1.0 - b.frac(p)) * 22.0 + b.part(p).worn * 60.0 + if b.ruined(p) { 45.0 } else { 0.0 } + if b.part(p).broken { 25.0 } else { 0.0 } + if b.part(p).bleed != crate::health::Bleed::None { 12.0 } else { 0.0 }).sum();
    let n = hurt + (100.0 - b.blood) * 0.5;
    (n > 1.0).then(|| n.ceil() as u32 + 8)
}

/// And what it costs to have somebody go out for a bag: a third of what's in it.
fn fetching(b: &LootBox) -> u32 {
    (b.grid.items.iter().map(|p| p.item.id.value() * p.item.count as u32).sum::<u32>() / 3).max(25)
}

/// How much of a discount the tasks you've done for them have earned: 2.5% each, 25% at most.
pub fn standing(story: &Story, ties: &Ties, who: usize) -> f32 {
    if holder(who).is_some() {
        // (Market folk are nobody's friend and nobody's enemy. The more you've done, the more they've heard.)
        return ((0..story.defs.len()).filter(|i| story.status[*i] == Status::Done).count() as f32 * 0.001).min(0.1);
    }
    let done = (0..story.defs.len()).filter(|i| story.status[*i] == Status::Done && story.defs[*i].giver == PEOPLE[who].id).count();
    (done as f32 * 0.025).min(0.25) + ties.discount(PEOPLE[who].side)
}

/// How many times what a thing's worth it costs you today: a third off whatever a market has too
/// much of.
fn markup(who: usize, id: ItemId, standing: f32, day: u32) -> f32 {
    (1.25 - standing) * if holder(who).is_some_and(|h| market::plenty(h.market, day) == id.def().cat) { 0.66 } else { 1.0 }
}

/// What a lot costs you today.
pub fn price(who: usize, o: &Offer, standing: f32, day: u32) -> u32 {
    ((o.id.value() * o.lot as u32) as f32 * markup(who, o.id, standing, day)).round().max(1.0) as u32
}

/// What they'll give you for this, as it is: less for worn guns, more with parts on, and less
/// from someone who doesn't deal in it.
pub fn offer_for(who: usize, it: &Item, standing: f32, day: u32) -> u32 {
    if it.id == ItemId::Cash {
        return 0;
    }
    let wears = it.id.magazine().is_some() || it.id.is_armour();
    let state = if wears { 0.3 + 0.7 * it.condition } else { it.charge_left().map_or(1.0, |(c, m)| c as f32 / m as f32) };
    // (A case goes with whatever's in it.)
    let within: u32 = it.inside.iter().flat_map(|g| g.all()).map(|i| if i.id == ItemId::Cash { i.count as u32 } else { offer_for(who, &Item { inside: None, ..i.clone() }, standing, day) }).sum();
    let one = it.id.value() as f32 * state + it.mods.iter().map(|m| m.value() as f32).sum::<f32>();
    // (Wood and stone are lying about everywhere: nobody pays much for them.)
    // (Unless it's to somebody who sells it on by the lorry load.)
    let cat = it.id.def().cat;
    let scrap = holder(who).is_some_and(|h| h.line == market::Line::Scrap);
    let mine = deals_in(who, cat);
    let keen = if it.id.value() == 1 && !scrap { 0.15 } else if mine { 0.55 + standing * 0.6 } else { 0.3 };
    let more = 1.0 + if mine { extra(who, day, cat) } else { 0.0 };
    // (More for what they're after, but never what they'd sell you one for.)
    let keen = if collects(who).contains(&it.id) { ((keen + 0.1).max(0.62) * more).min(markup(who, it.id, standing, day) * 0.97).max(keen * more) } else { keen * more };
    let rounds = it.round().map_or(0.0, |r| r.value() as f32 * it.loaded as f32 * 0.4);
    ((one * it.count as f32) * keen + rounds).floor() as u32 + within
}

/// The trade that's on.
#[derive(Resource, Default)]
pub struct Deal {
    pub who: usize,
    stock: Vec<Vec<Offer>>,
    day: Option<u32>,
    /// The truck you've parked by them, if you have: its storage.
    truck: Vec<Entity>,
    open: bool,
    dirty: bool,
    root: Option<Entity>,
    page: Page,
    /// Only this sort of thing.
    only: Option<Category>,
    /// Swaps made today: who with, and which.
    swapped: Vec<(usize, usize)>,
}

#[derive(Component, Clone, Copy, PartialEq, Default, Debug)]
enum Page {
    #[default]
    Goods,
    Swaps,
    Jobs,
    /// The notice board: only at a market (board.rs).
    Board,
}

/// Something on it that you'd like, something of yours to put up or take back, and the money for what's gone.
#[derive(Component, Clone, Copy)]
enum Pin {
    Have(u8),
    Put(u32),
    Back(u32),
    Collect,
}

#[derive(Component)]
struct Only(Option<Category>);

#[derive(Component)]
struct Take(usize);

impl Deal {
    pub fn with(&mut self, who: usize) {
        self.who = who;
        self.dirty = true;
        (self.page, self.only) = (Page::Goods, None);
    }

    /// For looking at (devview.rs).
    pub fn turn_to(&mut self, page: usize) {
        let page = [Page::Goods, Page::Swaps, Page::Jobs, Page::Board][page % 4];
        self.dirty |= self.page != page;
        self.page = page;
    }
}

pub struct TradePlugin;

impl Plugin for TradePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Deal>().add_systems(Update, (restock, up_to_the_counter.after(crate::player::interact), keys, parked, rebuild).chain());
    }
}

fn restock(clock: Res<DayClock>, mut deal: ResMut<Deal>) {
    if deal.day != Some(clock.day) {
        deal.day = Some(clock.day);
        deal.swapped.clear();
        deal.stock = (0..everybody()).map(|who| stock(who, clock.day)).collect();
        deal.dirty = true;
    }
}

/// Pressing E on somebody with a stall.
fn up_to_the_counter(mut msgs: MessageReader<crate::story::TalkTo>, stalls: Query<&market::Counter>, mut deal: ResMut<Deal>, mut mode: ResMut<UiMode>, mut say: MessageWriter<crate::voice::Say>) {
    for m in msgs.read() {
        let Ok(c) = stalls.get(m.0) else { continue };
        let line = market::greet(c.0);
        if crate::voice::exists(&line) {
            say.write(crate::voice::Say::line(line, market::holders()[c.0].name.as_str()));
        }
        deal.with(at_stall(c.0));
        *mode = UiMode::Trade;
    }
}

/// How near a truck has to be to sell out of the back of it.
const BY: f32 = 45.0;

/// Which of your trucks is parked near by: the nearest one with anything in it.
fn parked(mode: Res<UiMode>, mut deal: ResMut<Deal>, player: Query<&GlobalTransform, With<crate::player::Player>>, beds: Query<(Entity, &GlobalTransform, &LootBox, Has<crate::drive::Bed>), Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>) {
    if *mode != UiMode::Trade {
        return;
    }
    let Ok(me) = player.single().map(|p| p.translation()) else { return };
    let back = beds.iter().filter(|(_, t, _, bed)| *bed && t.translation().distance(me) < BY).min_by(|a, b| a.1.translation().distance_squared(me).total_cmp(&b.1.translation().distance_squared(me))).map(|(e, t, ..)| (e, t.translation()));
    let found: Vec<Entity> = back.map_or(Vec::new(), |(e, at)| std::iter::once(e).chain(beds.iter().filter(|(_, t, _, bed)| !*bed && t.translation().distance(at) < 6.0).map(|(e, ..)| e)).collect());
    if deal.truck != found {
        deal.truck = found;
        deal.dirty = true;
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, mut mode: ResMut<UiMode>, mut deal: ResMut<Deal>, mut commands: Commands, mut scrolls: ResMut<Scrolls>, mut armed: Local<bool>) {
    let open = *mode == UiMode::Trade;
    if open != deal.open {
        deal.open = open;
        deal.dirty = open;
        *armed = false;
        (scrolls.0[1], scrolls.0[2]) = (0.0, 0.0);
        // (Whichever way it went: a screen put up in the same frame would be left behind for good.)
        if let Some(r) = deal.root.take() {
            commands.entity(r).despawn();
        }
    }
    if !open {
        return;
    }
    // The E that started the conversation mustn't also end it.
    if !*armed {
        *armed = !binds.pressed(&keys, crate::settings::Action::Interact);
    } else if keys.just_pressed(KeyCode::Escape) || binds.just_pressed(&keys, crate::settings::Action::Interact) || binds.just_pressed(&keys, crate::settings::Action::Inventory) {
        *mode = UiMode::Play;
    }
}

#[derive(Component)]
struct Buy(usize);

#[derive(Component)]
struct Sell(u32);

/// Sell everything in the truck that's in their line.
#[derive(Component)]
struct SellLoad;

fn on_buy(ev: On<PointerClick>, q: Query<&Buy>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, keys: Res<ButtonInput<KeyCode>>, (story, level, mut ties, clock): (Res<Story>, Res<crate::level::Level>, ResMut<Ties>, Res<DayClock>), mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(b) = q.get(ev.event_target()) else { return };
    let who = deal.who;
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let times = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 5 } else { 1 };
    deal.dirty = true;
    for n in 0..times {
        let trust = rank(who, been(who, &story, &ties, level.level()));
        let Some(o) = deal.stock[who].get_mut(b.0).filter(|o| o.left > 0 && rank_for(o.id) <= trust) else { return };
        let cost = price(who, o, k, clock.day);
        if inv.count(ItemId::Cash) < cost {
            if n == 0 {
                notify.write(Notify(format!("That's {cost} notes. You have {}.", inv.count(ItemId::Cash))));
            }
            return;
        }
        let item = if o.id.magazine().is_some() { Item::loaded(o.id, 0) } else { Item::new(o.id, o.lot) };
        // Try it for size on a copy, so a full pack never costs you anything.
        let mut after = inv.clone();
        after.take(ItemId::Cash, cost);
        if after.add(item).is_some() {
            notify.write(Notify("No room for that".into()));
            return;
        }
        *inv = after;
        inv.dirty = true;
        o.left -= 1;
        deeds.write(Deed::Traded(cost));
        notify.write_batch(dealt(who, &story, &mut ties, level.level(), cost).map(Notify));
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    }
}

/// Banknotes in as many bundles as it takes: into your bags, and what won't go there into the truck.
/// Gives back what there was no room for.
fn pay(inv: &mut Inventory, bed: Option<&mut Grid>, mut owed: u32) -> u32 {
    let most = ItemId::Cash.def().stack.max(1) as u32;
    let mut bed = bed;
    while owed > 0 {
        let n = owed.min(most);
        let left = match inv.add(Item::new(ItemId::Cash, n as u16)) {
            None => 0,
            Some(over) => match bed.as_deref_mut() {
                Some(b) => b.insert(over).map_or(0, |o| o.count as u32),
                None => over.count as u32,
            },
        };
        owed -= n - left;
        if left > 0 {
            break;
        }
    }
    owed
}

type Boxes<'w, 's> = Query<'w, 's, &'static mut LootBox, Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>;

fn on_sell(ev: On<PointerClick>, q: Query<&Sell>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, (story, level, mut ties, clock): (Res<Story>, Res<crate::level::Level>, ResMut<Ties>, Res<DayClock>), mut boxes: Boxes, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(s) = q.get(ev.event_target()) else { return };
    let k = standing(&story, &ties, deal.who) + knack.single().map_or(0.0, |p| p.knack.prices);
    // Off your back, or out of the truck.
    let from = deal.truck.iter().copied().find(|e| boxes.get(*e).is_ok_and(|b| b.grid.items.iter().any(|p| p.item.uid == s.0)));
    let it = match from {
        Some(e) => boxes.get(e).ok().and_then(|b| b.grid.items.iter().find(|p| p.item.uid == s.0).map(|p| p.item.clone())),
        None => inv.find(s.0).cloned(),
    };
    let Some(it) = it else { return };
    let paid = offer_for(deal.who, &it, k, clock.day);
    if paid == 0 {
        return;
    }
    let mut after = inv.clone();
    let mut bed = deal.truck.first().and_then(|e| boxes.get(*e).ok()).map(|b| b.grid.clone());
    let mut src = from.and_then(|e| boxes.get(e).ok()).map(|b| b.grid.clone());
    // (The one it comes out of and the one the change goes in can be the same.)
    let same = from.is_some() && from == deal.truck.first().copied();
    if let Some(g) = if same { bed.as_mut() } else { src.as_mut() } {
        g.items.retain(|p| p.item.uid != s.0);
    } else {
        for r in [GridRef::Pockets, GridRef::Rig, GridRef::Backpack] {
            if let Some(g) = after.grid_mut(r) {
                g.items.retain(|p| p.item.uid != s.0);
            }
        }
    }
    if pay(&mut after, bed.as_mut(), paid) > 0 {
        notify.write(Notify("No room for the money".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    if let (false, Some(e), Some(g)) = (same, from, src) {
        if let Ok(mut b) = boxes.get_mut(e) {
            b.grid = g;
        }
    }
    if let (Some(e), Some(g)) = (deal.truck.first(), bed) {
        if let Ok(mut b) = boxes.get_mut(*e) {
            b.grid = g;
        }
    }
    deal.dirty = true;
    notify.write_batch(dealt(deal.who, &story, &mut ties, level.level(), paid).map(Notify));
    deeds.write(Deed::Sold(paid));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// Everything in the back that they deal in, in one go.
fn on_sell_load(_: On<PointerClick>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, (story, level, mut ties, clock): (Res<Story>, Res<crate::level::Level>, ResMut<Ties>, Res<DayClock>), mut boxes: Boxes, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let who = deal.who;
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let Some(mut g) = deal.truck.first().and_then(|e| boxes.get(*e).ok()).map(|b| b.grid.clone()) else { return };
    let (paid, sold) = load_worth(who, &g, k, clock.day);
    if sold == 0 {
        return;
    }
    g.items.retain(|p| !goes(who, &p.item, k, clock.day));
    let mut after = inv.clone();
    if pay(&mut after, Some(&mut g), paid) > 0 {
        notify.write(Notify("No room for the money".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    if let Ok(mut b) = boxes.get_mut(deal.truck[0]) {
        b.grid = g;
    }
    deal.dirty = true;
    notify.write(Notify(format!("Sold {sold} things out of the truck for {paid} notes")));
    notify.write_batch(dealt(who, &story, &mut ties, level.level(), paid).map(Notify));
    deeds.write(Deed::Sold(paid));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

fn on_swap(ev: On<PointerClick>, q: Query<&Take>, (story, level, mut ties, clock): (Res<Story>, Res<crate::level::Level>, ResMut<Ties>, Res<DayClock>), mut deeds: MessageWriter<Deed>, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(t) = q.get(ev.event_target()) else { return };
    let who = deal.who;
    let all = swaps(who, clock.day);
    let Some(s) = all.get(t.0).filter(|s| !deal.swapped.contains(&(who, t.0)) && rank_for(s.get) <= rank(who, been(who, &story, &ties, level.level())) + 1) else { return };
    if let Some((id, n)) = s.want.iter().find(|(id, n)| inv.count(*id) < *n as u32) {
        notify.write(Notify(format!("You need {n} x {} for that. You have {}.", id.def().name.to_lowercase(), inv.count(*id))));
        return;
    }
    let mut after = inv.clone();
    for (id, n) in &s.want {
        after.take(*id, *n as u32);
    }
    let item = if s.get.magazine().is_some() { Item::loaded(s.get, 0) } else { Item::new(s.get, s.lot) };
    if after.add(item).is_some() {
        notify.write(Notify("No room for that".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    deal.swapped.push((who, t.0));
    deal.dirty = true;
    let worth = s.get.value() * s.lot as u32;
    notify.write(Notify(format!("Swapped for: {}", s.get.def().name)));
    notify.write_batch(dealt(who, &story, &mut ties, level.level(), worth).map(Notify));
    deeds.write(Deed::Traded(worth));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
}

type Mine<'w, 's> = Query<'w, 's, (Entity, &'static LootBox, &'static Transform), (With<crate::drops::Yours>, Without<crate::player::Player>)>;

#[allow(clippy::too_many_arguments)]
fn on_job(
    ev: On<PointerClick>,
    q: Query<&Job>,
    mut commands: Commands,
    (story, level, mut ties): (Res<Story>, Res<crate::level::Level>, ResMut<Ties>),
    mut deal: ResMut<Deal>,
    mut inv: ResMut<Inventory>,
    (mut body, mut vitals): (ResMut<Body>, ResMut<crate::player::Vitals>),
    bags: Mine,
    player: Query<&Transform, With<crate::player::Player>>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<crate::audio::Sfx>),
) {
    let Ok(job) = q.get(ev.event_target()) else { return };
    let who = deal.who;
    let trust = rank(who, been(who, &story, &ties, level.level()));
    let Some(cost) = (match job {
        Job::Mend(uid) => inv.find(*uid).and_then(|i| mending(i, trust)),
        Job::Doctor => doctoring(&body),
        Job::Meal => Some(MEAL),
        Job::Bags => Some(bags.iter().map(|b| fetching(b.1)).sum()).filter(|n| *n > 0),
    }) else {
        return;
    };
    if inv.count(ItemId::Cash) < cost {
        notify.write(Notify(format!("That's {cost} notes. You have {}.", inv.count(ItemId::Cash))));
        return;
    }
    inv.take(ItemId::Cash, cost);
    let said = match job {
        Job::Mend(uid) => {
            let Some(it) = inv.find_mut(*uid) else { return };
            it.condition = GOOD[trust - 1];
            format!("{} mended", it.id.def().name)
        }
        Job::Doctor => {
            *body = Body { hardy: body.hardy, ..default() };
            vitals.health = body.overall();
            "Every wound seen to".into()
        }
        Job::Meal => {
            (vitals.hydration, vitals.energy) = (100.0, 100.0);
            "A hot meal, and as much water as you can drink".into()
        }
        Job::Bags => {
            let Ok(me) = player.single() else { return };
            for (i, (e, b, _)) in bags.iter().enumerate() {
                commands.entity(e).despawn();
                let round = Quat::from_rotation_y(i as f32 * 1.7) * Vec3::Z * if i == 0 { 0.0 } else { 0.7 };
                commands.spawn(crate::drops::brought(me.translation + round, b.grid.clone()));
            }
            "Your gear's at your feet".into()
        }
    };
    inv.dirty = true;
    deal.dirty = true;
    notify.write(Notify(said));
    notify.write_batch(dealt(who, &story, &mut ties, level.level(), cost).map(Notify));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// What a square meal costs.
const MEAL: u32 = 15;

#[allow(clippy::too_many_arguments)]
fn on_pin(ev: On<PointerClick>, q: Query<&Pin>, (level, clock): (Res<crate::level::Level>, Res<DayClock>), mut ledger: ResMut<crate::ledger::Ledger>, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut rng: ResMut<crate::WorldRng>, (mut notify, mut deeds, mut sfx): (MessageWriter<Notify>, MessageWriter<Deed>, MessageWriter<crate::audio::Sfx>)) {
    use crate::audio::{Sfx, SfxKind};
    let Ok(pin) = q.get(ev.event_target()) else { return };
    let mut say = |s: String| {
        notify.write(Notify(s));
    };
    // On a copy, so that a full pack never costs you anything.
    let mut after = inv.clone();
    match *pin {
        Pin::Have(n) => {
            let all = crate::board::notices(clock.day);
            let Some(note) = all.get(n as usize).filter(|_| !ledger.had.contains(&(clock.day, n))) else { return };
            if inv.count(ItemId::Cash) < note.cost {
                return say(format!("That's {} notes. You have {}.", note.cost, inv.count(ItemId::Cash)));
            }
            after.take(ItemId::Cash, note.cost);
            if after.add(note.item.clone()).is_some() {
                return say("No room for that".into());
            }
            ledger.had.retain(|h| h.0 == clock.day);
            ledger.had.push((clock.day, n));
            deeds.write(Deed::Traded(note.cost));
            sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
        }
        Pin::Put(uid) => {
            if ledger.pinned.len() >= crate::board::room(level.level()) {
                return say(format!("You can have {} up at once. More as you level up.", crate::board::room(level.level())));
            }
            let Some(it) = inv.find(uid).cloned().filter(|i| crate::board::asking(i) > 0) else { return };
            for r in [GridRef::Pockets, GridRef::Rig, GridRef::Backpack] {
                if let Some(g) = after.grid_mut(r) {
                    g.items.retain(|p| p.item.uid != uid);
                }
            }
            ledger.pinned.push(crate::board::pin(it, clock.now(), &mut rng.0));
            sfx.write(Sfx { kind: SfxKind::ItemPlace, at: None });
        }
        Pin::Back(uid) => {
            let Some(n) = ledger.pinned.iter().position(|p| p.item.uid == uid) else { return };
            if after.add(ledger.pinned[n].item.clone()).is_some() {
                return say("No room for that".into());
            }
            ledger.pinned.remove(n);
            sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
        }
        Pin::Collect => {
            let left = pay(&mut after, None, ledger.owed);
            let got = ledger.owed - left;
            if got == 0 {
                return say("No room for the money".into());
            }
            ledger.owed = left;
            deeds.write(Deed::Sold(got));
            say(format!("{got} notes{}", if left > 0 { ". No room for the rest yet" } else { "" }));
            sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
        }
    }
    *inv = after;
    inv.dirty = true;
    deal.dirty = true;
}

/// Does this go when you sell the load? Only what they deal in, and never a case with things in it.
fn goes(who: usize, it: &Item, k: f32, day: u32) -> bool {
    it.id != ItemId::Cash && deals_in(who, it.id.def().cat) && it.inside.iter().all(|g| g.items.is_empty()) && offer_for(who, it, k, day) > 0
}

/// What they'd give for everything in there that's in their line, and how many things that is.
fn load_worth(who: usize, g: &Grid, k: f32, day: u32) -> (u32, usize) {
    g.items.iter().map(|p| &p.item).filter(|i| goes(who, i, k, day)).fold((0, 0), |(n, c), i| (n + offer_for(who, i, k, day), c + 1))
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    (mode, server): (Res<UiMode>, Res<AssetServer>),
    mut deal: ResMut<Deal>,
    inv: Res<Inventory>,
    (story, ties): (Res<Story>, Res<Ties>),
    level: Res<crate::level::Level>,
    binds: Res<crate::settings::Binds>,
    knack: Query<&crate::player::Player>,
    scrolls: Res<Scrolls>,
    (clock, body, bags, ledger): (Res<DayClock>, Res<Body>, Mine, Res<crate::ledger::Ledger>),
    boxes: Query<&LootBox, Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>,
) {
    if *mode != UiMode::Trade || !(deal.dirty || inv.dirty) {
        return;
    }
    deal.dirty = false;
    if let Some(r) = deal.root.take() {
        commands.entity(r).despawn();
    }
    let who = deal.who;
    let (name, day) = (name_of(who), clock.day);
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let so_far = been(who, &story, &ties, level.level());
    let trust = rank(who, so_far);
    let money = inv.count(ItemId::Cash);
    let root = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), column_gap: px(18), padding: UiRect::axes(px(46), px(30)), ..default() },
            BackgroundColor(Color::srgba(0.008, 0.010, 0.009, 0.90)),
            GlobalZIndex(10),
            crate::menu::KeepShown,
        ))
        .with_children(|p| {
            // Who, and how you stand with them.
            p.spawn((Node { width: px(290), flex_shrink: 0.0, flex_direction: FlexDirection::Column, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.045, 0.048, 0.045, 0.96)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.06)))).with_children(|c| {
                c.spawn(Node { width: percent(100), height: px(360), flex_shrink: 0.0, ..default() }).with_children(|f| {
                    f.spawn((ImageNode::new(server.load(portrait(who))), Node { width: percent(100), height: percent(100), ..default() }));
                    // The name over the foot of it.
                    f.spawn((
                        Node { position_type: PositionType::Absolute, bottom: px(0), width: percent(100), height: px(150), flex_direction: FlexDirection::Column, justify_content: JustifyContent::End, padding: UiRect::axes(px(16), px(10)), ..default() },
                        BackgroundGradient::from(LinearGradient::to_top(vec![ColorStop::new(Color::srgba(0.02, 0.022, 0.02, 0.97), percent(12)), ColorStop::new(Color::srgba(0.02, 0.022, 0.02, 0.0), percent(100))])),
                    ))
                    .with_children(|n| {
                        n.spawn((Text::new(name.to_uppercase()), fonts::title(if name.len() > 14 { 28.0 } else { 38.0 }), LetterSpacing::Px(2.0), TextColor(INK)));
                        n.spawn((Text::new(line_of(who)), font(12.0), TextColor(DIM)));
                    });
                });
                c.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(16)), row_gap: px(9), ..default() }).with_children(|c| {
                    let head = |c: &mut ChildSpawnerCommands, t: String| {
                        c.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(2.0), TextColor(GOLD)));
                    };
                    head(c, if holder(who).is_some() { "WHAT THEY'VE HEARD OF YOU".into() } else { "LOYALTY".into() });
                    c.spawn(Node { column_gap: px(7), ..default() }).with_children(|r| {
                        for (i, n) in NUMERALS.iter().enumerate() {
                            let on = i < trust;
                            r.spawn((Node { flex_grow: 1.0, height: px(30), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(if on { GOLD.with_alpha(0.88) } else { Color::srgba(1.0, 1.0, 1.0, 0.02) }), BorderColor::all(if on { GOLD } else { DIM.with_alpha(0.16) }))).with_children(|b| {
                                b.spawn((Text::new(*n), fonts::title(17.0), TextColor(if on { Color::srgb(0.06, 0.05, 0.03) } else { DIM })));
                            });
                        }
                    });
                    match RANKS.get(trust - 1) {
                        Some(r) => {
                            let rows = [("Your level", so_far.0, r.0), ("Tasks for them", so_far.1, r.1), ("Notes traded", so_far.2, r.2)];
                            for (what, have, need) in rows.into_iter().take(if holder(who).is_some() { 1 } else { 3 }) {
                                let met = have >= need;
                                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|c| {
                                    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                                        r.spawn((Text::new(what), font(12.5), TextColor(INK.with_alpha(0.8))));
                                        r.spawn((Text::new(format!("{have} / {need}")), font(12.5), TextColor(if met { GREEN } else { INK })));
                                    });
                                    c.spawn((Node { width: percent(100), height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)))).with_children(|b| {
                                        b.spawn((Node { width: percent((have as f32 / need as f32).min(1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(if met { GREEN } else { GOLD })));
                                    });
                                });
                            }
                        }
                        None => {
                            c.spawn((Text::new("As far in as anyone gets. Everything they have is yours to buy."), font(12.5), TextColor(DIM)));
                        }
                    }
                    if k > 0.0 {
                        c.spawn((Text::new(format!("{:.1}% off, for what you've done and how you haggle", k * 100.0)), font(12.0), TextColor(GREEN)));
                    }
                    if let Some(h) = holder(who) {
                        let w = market::wanted(h.market, day);
                        head(c, "THIS MARKET TODAY".into());
                        for (t, col) in [(format!("Wants {}: +{:.0}%", market::called(w[0].0), w[0].1 * 100.0), GREEN), (format!("Wants {}: +{:.0}%", market::called(w[1].0), w[1].1 * 100.0), GREEN), (format!("Too much of: {}, a third off", market::called(market::plenty(h.market, day))), INK)] {
                            c.spawn((Text::new(t), font(12.5), TextColor(col)));
                        }
                    }
                    let mins = ((1.0 - clock.t) * 24.0 * 60.0) as u32;
                    c.spawn((Text::new(format!("New stock in {} h {:02} min", mins / 60, mins % 60)), font(12.0), TextColor(DIM), Node { margin: UiRect::top(px(4)), ..default() }));
                });
            });
            p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(12), ..default() }).with_children(|p| {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|h| {
                    h.spawn(Node { column_gap: px(6), ..default() }).with_children(|r| {
                        for (page, t) in [(Page::Goods, "BUY AND SELL"), (Page::Swaps, "SWAP"), (Page::Jobs, "SERVICES"), (Page::Board, "NOTICE BOARD")].into_iter().take(if holder(who).is_some() { 4 } else { 3 }) {
                            let on = page == deal.page;
                            r.spawn((page, Node { padding: UiRect::axes(px(22), px(9)), border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if on { 0.07 } else { 0.015 })), BorderColor::all(if on { GOLD } else { Color::NONE })))
                                .with_children(|b| {
                                    b.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(if on { INK } else { DIM }), Pickable::IGNORE));
                                })
                                .observe(|ev: On<PointerClick>, q: Query<&Page>, mut deal: ResMut<Deal>, mut scrolls: ResMut<Scrolls>, mut sfx: MessageWriter<crate::audio::Sfx>| {
                                    if let Ok(p) = q.get(ev.event_target()) {
                                        (deal.page, deal.dirty) = (*p, true);
                                        (scrolls.0[1], scrolls.0[2]) = (0.0, 0.0);
                                        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
                                    }
                                });
                        }
                    });
                    h.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        if let Some(img) = crate::icons::icon(ItemId::Cash) {
                            r.spawn((ImageNode::new(img), Node { width: px(40), height: px(40), ..default() }));
                        }
                        r.spawn((Text::new(money.to_string()), fonts::title(36.0), TextColor(INK)));
                        r.spawn((Text::new("notes"), font(14.0), TextColor(DIM)));
                    });
                });
                p.spawn(Node { flex_grow: 1.0, min_height: px(0), column_gap: px(16), ..default() }).with_children(|b| match deal.page {
                    Page::Goods => {
                        let only = deal.only;
                        panel(b, "THEIRS", "Restocked every morning", 1, scrolls.0[1], |l| {
                            let mut cats: Vec<Category> = Vec::new();
                            for o in deal.stock[who].iter().filter(|o| o.left > 0) {
                                if !cats.contains(&o.id.def().cat) {
                                    cats.push(o.id.def().cat);
                                }
                            }
                            l.spawn(Node { width: percent(100), column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, margin: UiRect::bottom(px(3)), ..default() }).with_children(|r| {
                                for c in std::iter::once(None).chain(cats.into_iter().map(Some)) {
                                    let on = c == only;
                                    r.spawn((Only(c), Node { padding: UiRect::axes(px(9), px(4)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if on { 0.09 } else { 0.0 })), BorderColor::all(if on { GOLD } else { DIM.with_alpha(0.18) })))
                                        .with_children(|b| {
                                            b.spawn((Text::new(c.map_or("ALL".to_string(), |c| market::called(c).to_uppercase())), fonts::with(&fonts::TITLE_MEDIUM, 13.0), LetterSpacing::Px(1.0), TextColor(if on { INK } else { DIM }), Pickable::IGNORE));
                                        })
                                        .observe(|ev: On<PointerClick>, q: Query<&Only>, mut deal: ResMut<Deal>| {
                                            if let Ok(o) = q.get(ev.event_target()) {
                                                (deal.only, deal.dirty) = (o.0, true);
                                            }
                                        });
                                }
                            });
                            let there: Vec<(usize, &Offer)> = deal.stock[who].iter().enumerate().filter(|(_, o)| o.left > 0 && only.is_none_or(|c| o.id.def().cat == c)).collect();
                            if there.is_empty() {
                                l.spawn((Text::new("Sold out. Come back tomorrow."), font(13.0), TextColor(DIM)));
                            }
                            for (i, o) in there.iter().filter(|(_, o)| rank_for(o.id) <= trust) {
                                let cost = price(who, o, k, day);
                                let name = if o.lot > 1 { format!("{}  x{}", o.id.def().name, o.lot) } else { o.id.def().name.to_string() };
                                card(l, o.id, name, format!("{} left", o.left), cost, money >= cost, Buy(*i)).observe(on_buy);
                            }
                            // What they'd rather not show you yet comes last.
                            for r in trust + 1..=4 {
                                let later: Vec<ItemId> = there.iter().map(|(_, o)| o.id).filter(|id| rank_for(*id) == r).collect();
                                if later.is_empty() {
                                    continue;
                                }
                                l.spawn((Text::new(if holder(who).is_some() { format!("FROM LEVEL {}", RANKS[r - 2].0) } else { format!("AT LOYALTY {}", NUMERALS[r - 1]) }), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.7)), Node { width: percent(100), margin: UiRect::top(px(10)), ..default() }));
                                for id in later {
                                    l.spawn((Node { width: px(150), height: px(54), column_gap: px(8), align_items: AlignItems::Center, padding: UiRect::all(px(5)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.012)))).with_children(|b| {
                                        picture(b, id, 52.0, 38.0, 0.4);
                                        b.spawn((Text::new(id.def().name), font(11.0), TextColor(DIM.with_alpha(0.45))));
                                    });
                                }
                            }
                        });
                        panel(b, "YOURS", "What's in your bags, and in your truck if it's parked close by. Click to sell.", 2, scrolls.0[2], |l| {
                            let held: Vec<&Grid> = deal.truck.iter().filter_map(|e| boxes.get(*e).ok()).map(|b| &b.grid).collect();
                            let hauled: Vec<&Item> = held.iter().flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| i.id != ItemId::Cash).collect();
                            let mut mine: Vec<&Item> = [GridRef::Backpack, GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| i.id != ItemId::Cash).collect();
                            mine.sort_by_key(|i| std::cmp::Reverse(offer_for(who, i, k, day)));
                            if mine.is_empty() && hauled.is_empty() {
                                l.spawn((Text::new("Nothing to sell."), font(13.0), TextColor(DIM)));
                            }
                            let mut hauled = hauled;
                            hauled.sort_by_key(|i| std::cmp::Reverse(offer_for(who, i, k, day)));
                            let first = hauled.first().map(|i| i.uid);
                            let (worth, many) = held.first().map_or((0, 0), |g| load_worth(who, g, k, day));
                            for it in hauled.into_iter().chain(mine.iter().copied()) {
                                if Some(it.uid) == first {
                                    l.spawn(Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, margin: UiRect::bottom(px(2)), ..default() }).with_children(|h| {
                                        h.spawn((Text::new("IN YOUR TRUCK"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.8))));
                                        if many > 0 {
                                            h.spawn((SellLoad, Node { padding: UiRect::axes(px(14), px(7)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(GOLD.with_alpha(0.9))))
                                                .with_children(|b| {
                                                    b.spawn((Text::new(format!("SELL THE LOAD  {worth} NOTES")), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(1.5), TextColor(Color::srgb(0.06, 0.05, 0.03)), Pickable::IGNORE));
                                                })
                                                .observe(on_sell_load);
                                        }
                                    });
                                }
                                if first.is_some() && mine.first().is_some_and(|m| m.uid == it.uid) {
                                    l.spawn((Text::new("IN YOUR BAGS"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.8)), Node { width: percent(100), margin: UiRect::top(px(10)), ..default() }));
                                }
                                let name = if it.count > 1 { format!("{}  x{}", it.id.def().name, it.count) } else { it.id.def().name.to_string() };
                                let wears = it.id.magazine().is_some() || it.id.is_armour();
                                let mut note = if wears { format!("condition {:.0}%", it.condition * 100.0) } else { String::new() };
                                if let Some(cap) = crate::mags::holds(it.id) {
                                    note = if it.loaded == 0 { "empty".into() } else { format!("{} of {cap} rounds", it.loaded) };
                                }
                                if !it.mods.is_empty() {
                                    note += &format!("  +{} parts", it.mods.len());
                                }
                                if !deals_in(who, it.id.def().cat) {
                                    note = format!("{}not {} line", if note.is_empty() { String::new() } else { note + "  |  " }, format!("{}'s", name_of(who).split(' ').next().unwrap_or_default()));
                                }
                                let up = if deals_in(who, it.id.def().cat) { extra(who, day, it.id.def().cat) } else { 0.0 };
                                if up > 0.0 {
                                    note = format!("{}wanted today, +{:.0}%", if note.is_empty() { String::new() } else { note + "  |  " }, up * 100.0);
                                }
                                let paid = offer_for(who, it, k, day);
                                card(l, it.id, name, note, paid, paid > 0, Sell(it.uid)).observe(on_sell);
                            }
                        });
                    }
                    Page::Swaps => {
                        let all = swaps(who, day);
                        let fond: Vec<String> = collects(who).iter().take(5).map(|i| i.def().name.to_lowercase()).collect();
                        let after = format!("A different lot every morning. Always after: {}.", fond.join(", "));
                        panel(b, "SWAP", &after, 1, scrolls.0[1], |l| {
                            for (i, s) in all.iter().enumerate() {
                                let gone = deal.swapped.contains(&(who, i));
                                let shut = rank_for(s.get) > trust + 1;
                                let ready = !gone && !shut && s.want.iter().all(|(id, n)| inv.count(*id) >= *n as u32);
                                let fade = if gone || shut { 0.35 } else { 1.0 };
                                l.spawn((Node { width: percent(100), min_height: px(112), align_items: AlignItems::Center, padding: UiRect::axes(px(16), px(10)), column_gap: px(14), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.014)), BorderColor::all(if ready { GREEN.with_alpha(0.5) } else { Color::srgba(1.0, 1.0, 1.0, 0.04) }))).with_children(|r| {
                                    for (n, (id, many)) in s.want.iter().enumerate() {
                                        if n > 0 {
                                            r.spawn((Text::new("+"), fonts::title(24.0), TextColor(DIM)));
                                        }
                                        let have = inv.count(*id);
                                        r.spawn(Node { width: px(134), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default() }).with_children(|c| {
                                            tile(c, *id, 92.0, 56.0, fade);
                                            c.spawn((Text::new(format!("{many} x {}", id.def().name)), font(12.0), TextColor(INK.with_alpha(fade)), TextLayout::justify(Justify::Center)));
                                            c.spawn((Text::new(format!("you have {have}")), font(11.0), TextColor(if have >= *many as u32 { GREEN } else { RED }.with_alpha(fade))));
                                        });
                                    }
                                    r.spawn(Node { flex_grow: 1.0, ..default() });
                                    r.spawn((Text::new("FOR"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(fade))));
                                    tile(r, s.get, 150.0, 74.0, fade);
                                    r.spawn(Node { width: px(190), flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|c| {
                                        c.spawn((Text::new(if s.lot > 1 { format!("{}  x{}", s.get.def().name, s.lot) } else { s.get.def().name.into() }), font(15.0), TextColor(INK.with_alpha(fade))));
                                        c.spawn((Text::new(format!("worth about {} notes", s.get.value() * s.lot as u32)), font(11.5), TextColor(DIM)));
                                    });
                                    let t = if gone { "DONE TODAY".to_string() } else if shut && holder(who).is_some() { format!("FROM LEVEL {}", RANKS[rank_for(s.get) - 3].0) } else if shut { format!("LOYALTY {}", NUMERALS[rank_for(s.get) - 2]) } else { "SWAP".into() };
                                    let mut b = r.spawn(button(ready));
                                    b.with_children(|b| {
                                        b.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(1.5), TextColor(if ready { Color::srgb(0.06, 0.05, 0.03) } else { DIM }), Pickable::IGNORE));
                                    });
                                    if !gone && !shut {
                                        b.insert(Take(i)).observe(on_swap);
                                    }
                                });
                            }
                        });
                    }
                    Page::Board => {
                        panel(b, "PINNED UP TODAY", "From all over. One of each, first come.", 1, scrolls.0[1], |l| {
                            for (n, note) in crate::board::notices(day).into_iter().enumerate() {
                                let gone = ledger.had.contains(&(day, n as u8));
                                let it = &note.item;
                                let name = if it.count > 1 { format!("{}  x{}", it.id.def().name, it.count) } else { it.id.def().name.to_string() };
                                let state = if it.condition < 0.995 { format!("condition {:.0}%  |  ", it.condition * 100.0) } else { String::new() };
                                let less = note.cost as f32 / crate::board::worth(it).max(1) as f32;
                                let deal = if gone { "taken" } else if less < 0.97 { "a bargain" } else if less > 1.55 { "they think a lot of it" } else { "" };
                                let from = format!("{state}{}{}{deal}", note.by, if deal.is_empty() { "" } else { "  |  " });
                                let mut c = card(l, it.id, name, from, note.cost, money >= note.cost && !gone, Pin::Have(n as u8));
                                if gone {
                                    c.insert(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)));
                                } else {
                                    c.observe(on_pin);
                                }
                            }
                        });
                        let most = crate::board::room(level.level());
                        panel(b, "YOURS", "Close to full price, but it takes a few hours or a day.", 2, scrolls.0[2], |l| {
                            let line = |l: &mut ChildSpawnerCommands, t: String| {
                                l.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.8)), Node { width: percent(100), margin: UiRect::top(px(6)), ..default() }));
                            };
                            if ledger.owed > 0 {
                                l.spawn((Pin::Collect, Node { width: percent(100), height: px(44), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(GOLD.with_alpha(0.9))))
                                    .with_children(|b| {
                                        b.spawn((Text::new(format!("COLLECT {} NOTES", ledger.owed)), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(1.5), TextColor(Color::srgb(0.06, 0.05, 0.03)), Pickable::IGNORE));
                                    })
                                    .observe(on_pin);
                            }
                            line(l, format!("UP NOW  {} OF {most}", ledger.pinned.len()));
                            for p in &ledger.pinned {
                                let name = if p.item.count > 1 { format!("{}  x{}", p.item.id.def().name, p.item.count) } else { p.item.id.def().name.to_string() };
                                card(l, p.item.id, name, "click to take it back".into(), p.ask, true, Pin::Back(p.item.uid)).observe(on_pin);
                            }
                            line(l, "PIN SOMETHING UP".into());
                            let mut mine: Vec<&Item> = [GridRef::Backpack, GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| crate::board::asking(i) > 0).collect();
                            mine.sort_by_key(|i| std::cmp::Reverse(crate::board::asking(i)));
                            if mine.is_empty() {
                                l.spawn((Text::new("Nothing in your bags that anybody would come out for."), font(13.0), TextColor(DIM)));
                            }
                            for it in mine {
                                let name = if it.count > 1 { format!("{}  x{}", it.id.def().name, it.count) } else { it.id.def().name.to_string() };
                                card(l, it.id, name, format!("{} at this stall now", offer_for(who, it, k, day)), crate::board::asking(it), ledger.pinned.len() < most, Pin::Put(it.uid)).observe(on_pin);
                            }
                        });
                    }
                    Page::Jobs => {
                        let can = does(who);
                        panel(b, "SERVICES", "Paid for in notes, done while you wait.", 1, scrolls.0[1], |l| {
                            let mut job = |j: Option<Job>, id: ItemId, name: String, note: String, cost: Option<u32>| {
                                let ok = cost.is_some_and(|c| money >= c);
                                l.spawn((Node { width: percent(100), min_height: px(76), align_items: AlignItems::Center, padding: UiRect::axes(px(14), px(8)), column_gap: px(16), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.014)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.04)))).with_children(|r| {
                                    tile(r, id, 110.0, 56.0, if cost.is_some() { 1.0 } else { 0.4 });
                                    r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|c| {
                                        c.spawn((Text::new(name), font(15.0), TextColor(INK)));
                                        c.spawn((Text::new(note), font(12.0), TextColor(DIM)));
                                    });
                                    let Some(cost) = cost else { return };
                                    r.spawn((Text::new(cost.to_string()), fonts::title(24.0), TextColor(if ok { GREEN } else { RED })));
                                    let mut b = r.spawn(button(ok));
                                    b.with_children(|b| {
                                        b.spawn((Text::new("PAY"), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(1.5), TextColor(if ok { Color::srgb(0.06, 0.05, 0.03) } else { DIM }), Pickable::IGNORE));
                                    });
                                    if let Some(j) = j {
                                        b.insert(j).observe(on_job);
                                    }
                                });
                            };
                            if can[2] {
                                let cost = doctoring(&body);
                                job(Some(Job::Doctor), ItemId::SurgicalKit, "See to every wound".into(), if cost.is_some() { "Bleeding, breaks, ruined limbs and lost blood, all of it".into() } else { "There's nothing wrong with you".into() }, cost);
                            }
                            if can[3] {
                                job(Some(Job::Meal), ItemId::HotStew, "A hot meal and a drink".into(), "Energy and hydration back to full".into(), Some(MEAL));
                            }
                            if can[4] {
                                let n = bags.iter().count();
                                let cost: u32 = bags.iter().map(|b| fetching(b.1)).sum();
                                let note = match n {
                                    0 => "You've left nothing behind out there. If you're killed, your bag waits where you fell, and they'll send somebody for it".into(),
                                    1 => "Your bag's still out there where you fell. A third of what's in it, and it's at your feet".into(),
                                    _ => format!("{n} bags of yours are out there. A third of what's in them, and they're at your feet"),
                                };
                                job(Some(Job::Bags), ItemId::DuffelBag, "Fetch what I dropped".into(), note, (n > 0).then_some(cost));
                            }
                            if can[0] || can[1] {
                                let worn = inv.slots.iter().flatten().chain(inv.rig.iter().map(|r| &r.0)).chain([GridRef::Backpack, GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.all()));
                                let mut any = false;
                                for it in worn {
                                    let theirs = if it.id.magazine().is_some() { can[0] } else { it.id.is_armour() && can[1] };
                                    if let Some(cost) = mending(it, trust).filter(|_| theirs) {
                                        any = true;
                                        job(Some(Job::Mend(it.uid)), it.id, format!("Mend the {}", it.id.def().name), format!("Condition {:.0}%, up to {:.0}%{}", it.condition * 100.0, GOOD[trust - 1] * 100.0, if trust < 4 { ". They take more care for people they trust" } else { "" }), Some(cost));
                                    }
                                }
                                if !any {
                                    let what = match (can[0], can[1]) {
                                        (true, true) => "guns and armour",
                                        (true, false) => "guns",
                                        _ => "armour",
                                    };
                                    job(None, ItemId::Spanner, format!("Mending {what}"), "Nothing you have needs it".into(), None);
                                }
                            }
                        });
                    }
                });
                let how = match deal.page {
                    Page::Goods => "Click to buy or sell  |  Shift-click buys five  |  ",
                    _ => "",
                };
                p.spawn((Text::new(format!("{how}{} or Esc to leave", crate::settings::key_name(binds.key(crate::settings::Action::Interact)))), font(12.0), TextColor(DIM), Node { align_self: AlignSelf::Center, ..default() }));
            });
        })
        .id();
    deal.root = Some(root);
}

/// Everybody's picture (tools/render_portraits.py).
pub fn portrait(who: usize) -> String {
    let face = holder(who).map_or_else(|| PEOPLE[who].model.trim_start_matches("characters/").trim_end_matches(".glb"), |h| h.face);
    format!("portraits/{face}.jpg")
}

fn button(on: bool) -> impl Bundle {
    (Node { width: px(124), height: px(40), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(if on { GOLD.with_alpha(0.9) } else { Color::srgba(1.0, 1.0, 1.0, 0.03) }), BorderColor::all(if on { GOLD } else { DIM.with_alpha(0.12) }))
}

/// A thing's picture, no bigger than this.
fn picture(p: &mut ChildSpawnerCommands, id: ItemId, w: f32, h: f32, alpha: f32) {
    let d = id.def();
    let k = (w / d.w as f32).min(h / d.h as f32);
    if let Some(img) = crate::icons::icon(id) {
        p.spawn((ImageNode::new(img).with_color(Color::WHITE.with_alpha(alpha)), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), flex_shrink: 0.0, ..default() }, Pickable::IGNORE));
    }
}

/// And on its coloured ground.
fn tile(p: &mut ChildSpawnerCommands, id: ItemId, w: f32, h: f32, alpha: f32) {
    p.spawn((Node { width: px(w), height: px(h), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(id.tile_color().with_alpha(0.75 * alpha)), Pickable::IGNORE)).with_children(|f| picture(f, id, w - 6.0, h - 6.0, alpha));
}

fn panel(p: &mut ChildSpawnerCommands, title: &str, sub: &str, id: usize, at: f32, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0), min_width: px(0), padding: UiRect::all(px(16)), row_gap: px(10), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(Color::srgba(0.07, 0.075, 0.07, 0.92)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.05)),
    ))
    .with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|t| {
            t.spawn((Text::new(title), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(GOLD)));
            t.spawn((Text::new(sub), font(12.0), TextColor(DIM)));
        });
        c.spawn((
            Scroller(id),
            ScrollPosition(Vec2::new(0.0, at)),
            Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: px(8), row_gap: px(7), overflow: Overflow::scroll_y(), ..default() },
        ))
        .with_children(body);
    });
}

fn card<'a>(l: &'a mut ChildSpawnerCommands, id: ItemId, name: String, note: String, cost: u32, ok: bool, mark: impl Bundle) -> EntityCommands<'a> {
    let edge = Color::srgba(1.0, 1.0, 1.0, 0.035);
    let mut e = l.spawn((
        mark,
        Node { width: percent(49.2), height: px(66), column_gap: px(12), align_items: AlignItems::Center, padding: UiRect::all(px(7)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.012)),
        BorderColor::all(edge),
    ));
    e.observe(|ev: On<PointerOver>, mut q: Query<&mut BorderColor>| {
        if let Ok(mut b) = q.get_mut(ev.event_target()) {
            *b = BorderColor::all(GOLD);
        }
    })
    .observe(move |ev: On<PointerOut>, mut q: Query<&mut BorderColor>| {
        if let Ok(mut b) = q.get_mut(ev.event_target()) {
            *b = BorderColor::all(edge);
        }
    });
    e.with_children(|b| {
        tile(b, id, 88.0, 50.0, 1.0);
        b.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), flex_grow: 1.0, min_width: px(0), ..default() }, Pickable::IGNORE)).with_children(|t| {
            t.spawn((Text::new(name), font(14.0), TextColor(INK), Pickable::IGNORE));
            t.spawn((Text::new(note), font(11.0), TextColor(DIM), Pickable::IGNORE));
        });
        b.spawn((Text::new(cost.to_string()), fonts::title(22.0), TextColor(if ok { GREEN } else { RED }), Node { margin: UiRect::right(px(6)), ..default() }, Pickable::IGNORE));
    });
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_gets_rich_buying_and_selling_back() {
        // (Standing still, that is. From one market to another, you can.)
        for (who, day) in (0..PEOPLE.len()).map(|w| (w, 1)).chain((0..market::holders().len()).flat_map(|h| [2, 9].map(|d| (at_stall(h), d)))) {
            for id in crate::icons::every_item() {
                let o = Offer { id, left: 1, lot: 1 };
                for k in if holder(who).is_some() { [0.0, 0.15] } else { [0.0, 0.25] } {
                    let mut it = Item::new(id, 1);
                    it.loaded = 0;
                    let (back, cost) = (offer_for(who, &it, k, day), price(who, &o, k, day));
                    assert!(back <= cost, "{} and {id:?}: costs {cost}, sells back for {back}", name_of(who));
                }
            }
        }
    }

    #[test]
    fn trust_is_earned_and_swaps_are_fair() {
        assert_eq!(rank(0, (1, 0, 0)), 1);
        assert_eq!(rank(0, (30, 0, 9000)), 1, "doing nothing for them gets you nowhere");
        assert_eq!(rank(0, (4, 1, 400)), 2);
        assert_eq!(rank(0, (13, 5, 4000)), 4);
        assert_eq!(rank(at_stall(0), (8, 0, 0)), 3, "a stall goes by your level");
        for who in (0..PEOPLE.len()).chain((0..5).map(at_stall)) {
            assert_eq!(swaps(who, 3), swaps(who, 3));
            assert!((1..12).map(|d| swaps(who, d).len()).sum::<usize>() > 20, "{} hardly ever swaps", name_of(who));
            for s in (1..12).flat_map(|d| swaps(who, d)) {
                let (give, get) = (s.want.iter().map(|(i, n)| i.value() * *n as u32).sum::<u32>() as f32, (s.get.value() * s.lot as u32) as f32);
                assert!((0.88..1.12).contains(&(give / get)), "{s:?}: {give} for {get}");
                assert!(s.want.iter().all(|w| w.0 != s.get && w.1 > 0));
            }
            assert!(std::path::Path::new("assets").join(portrait(who)).exists(), "no picture of {}", name_of(who));
        }
        // What they collect is what they ask for, more than not.
        for who in (0..PEOPLE.len()).chain((0..5).map(at_stall)) {
            assert!(!collects(who).is_empty(), "{} wants nothing", name_of(who));
            let days = (1..12).filter(|d| swaps(who, *d).iter().any(|s| s.want.iter().any(|w| collects(who).contains(&w.0)))).count();
            assert!(days >= 8, "{} asks for what they want on {days} days of 11", name_of(who));
        }
        assert_eq!(wanted_by(ItemId::PrayerBook), ["Provost Lammas"]);
        let gun = Item { condition: 0.5, ..Item::loaded(ItemId::Ak74m, 0) };
        assert!(mending(&gun, 4) > mending(&gun, 1) && mending(&Item::loaded(ItemId::Ak74m, 0), 4).is_none());
        let mut hurt = Body::default();
        assert_eq!(doctoring(&hurt), None);
        hurt.part_mut(Part::ALL[1]).hp *= 0.5;
        assert!(doctoring(&hurt).is_some());
    }

    #[test]
    fn a_truck_load_goes_in_one_and_the_money_fits() {
        let scrap = at_stall(0);
        let mut g = Grid::new(10, 6);
        for _ in 0..4 {
            g.insert(Item::new(ItemId::MetalParts, 20));
        }
        g.insert(Item::new(ItemId::Bandage, 2));
        let (worth, many) = load_worth(scrap, &g, 0.0, 3);
        assert!(worth > 0 && many >= 1);
        g.items.retain(|p| !goes(scrap, &p.item, 0.0, 3));
        assert_eq!(g.count(ItemId::MetalParts), 0);
        assert!(g.count(ItemId::Bandage) == 2, "that's not in his line");
        let mut inv = Inventory::starter();
        let (owed, had) = (90_000, inv.count(ItemId::Cash));
        let left = pay(&mut inv, Some(&mut g), owed);
        assert_eq!(inv.count(ItemId::Cash) - had + g.count(ItemId::Cash) + left, owed, "every note's somewhere");
    }

    #[test]
    fn stock_is_the_same_all_day_and_changes_overnight() {
        for who in (0..PEOPLE.len()).chain((0..5).map(at_stall)) {
            assert_eq!(stock(who, 3), stock(who, 3));
            assert_ne!(stock(who, 3), stock(who, 4));
            for day in 1..30 {
                let s = stock(who, day);
                assert!(s.len() > 5, "day {day}: only {} things", s.len());
                assert!(s.iter().all(|o| o.left > 0 && deals_in(who, o.id.def().cat)));
            }
        }
    }

    #[test]
    fn worn_guns_fetch_less_and_parts_add_to_the_price() {
        let gun = Item::loaded(ItemId::Ak74m, 0);
        let worn = Item { condition: 0.4, ..gun.clone() };
        let kitted = Item { mods: vec![ItemId::Suppressor545], ..gun.clone() };
        let ask = |i: &Item| offer_for(1, i, 0.0, 1);
        assert!(ask(&worn) < ask(&gun) && ask(&gun) < ask(&kitted));
        assert!(offer_for(0, &gun, 0.0, 1) < ask(&gun), "Mara doesn't deal in guns");
    }
}
