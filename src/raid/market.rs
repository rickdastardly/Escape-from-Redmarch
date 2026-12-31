//! Buying and selling between raids, with the same people as in the story and at their prices.
//!
//! Everybody sticks to their own line, and what they have never changes, so you always know who to
//! go to. You can only have so much of it in a day. The more notes change hands the better they know
//! you, and the more of what they have they'll sell you. Rowan goes by tasks (errands.rs).

#![allow(deprecated)]

use super::{Raids, errands::{TASKS, Task}, hideout::{Spot, have}, hideout_page::{Press, press}};
use crate::{
    fonts,
    items::{Grid, Inventory, ItemId, ItemId::*, Rarity},
    inventory_ui::{Scroller, Scrolls},
    menu::{ACCENT, Btn, DIM, INK, big_button},
    story::PEOPLE,
    trade::{self, Offer},
};
use bevy::{prelude::*, text::LetterSpacing};
use serde::{Deserialize, Serialize};

/// One of them: who (their place in `PEOPLE`), what they're for, and what they have. That's always
/// the same: each thing, the loyalty it takes, how many come at once and how many times a day.
pub struct Stall {
    pub who: u8,
    pub line: &'static str,
    pub has: &'static [(ItemId, u8, u16, u16)],
}

/// The one who sets the tasks (errands.rs).
pub const ROWAN: u8 = 19;

pub const STALLS: &[Stall] = &[
    Stall { who: 0, line: "Medic", has: &[
        (Bandage, 1, 1, 10), (Tourniquet, 1, 1, 5), (Splint, 1, 1, 5), (Painkillers, 1, 1, 5), (Medkit, 1, 1, 3),
        (ClottingGauze, 2, 1, 5), (SalineDrip, 2, 1, 3), (MedCase, 2, 1, 1),
        (SurgicalKit, 3, 1, 2), (Adrenaline, 3, 1, 2), (ClotPen, 3, 1, 2), (CourserPen, 3, 1, 1),
        (MendPen, 4, 1, 1), (OxPen, 4, 1, 1), (HawkPen, 4, 1, 1),
    ] },
    Stall { who: 1, line: "AKs and shotguns", has: &[
        (Mr133, 1, 1, 2), (Ammo12g, 1, 10, 8), (Aks74u, 1, 1, 1), (Mag545x30, 1, 1, 6), (Ammo545, 1, 30, 6),
        (Rifle, 2, 1, 1), (MagAkm, 2, 1, 6), (Ammo762, 2, 30, 6), (Ak74m, 2, 1, 1),
        (Saiga12, 3, 1, 1), (SaigaMag, 3, 1, 4), (Mag545x45, 3, 1, 2), (Mag762x45, 3, 1, 2),
        (Rpk74, 4, 1, 1), (Ammo545Ap, 4, 20, 2), (Ammo762Ap, 4, 20, 2),
    ] },
    Stall { who: 4, line: "Guns, and only guns", has: &[
        (Pistol, 1, 1, 3), (Makarov, 1, 1, 3), (M1911, 1, 1, 2), (Sterling, 1, 1, 1),
        (Stechkin, 2, 1, 1), (Vityaz, 2, 1, 1), (Mp5, 2, 1, 1),
        (L85, 3, 1, 1), (M4, 3, 1, 1), (Slr, 4, 1, 1),
    ] },
    Stall { who: 18, line: "Shotguns and shotgun parts", has: &[
        (Mr133, 1, 1, 3), (Ammo12g, 1, 10, 10), (Choke, 1, 1, 2),
        (ShellTube, 2, 1, 2), (Ammo12gSlug, 2, 5, 6), (Saiga12, 2, 1, 1), (SaigaMag, 2, 1, 6),
        (WeaponLight, 3, 1, 1), (LaserSight, 3, 1, 1), (RedDot, 4, 1, 1),
    ] },
    Stall { who: 2, line: "Rounds and magazines", has: &[
        (Ammo9, 1, 30, 8), (Ammo9x18, 1, 30, 8), (Ammo45, 1, 30, 5), (PistolMag, 1, 1, 6), (MakarovMag, 1, 1, 6), (M1911Mag, 1, 1, 6), (SterlingMag, 1, 1, 4),
        (StechkinMag, 2, 1, 4), (VityazMag, 2, 1, 4), (Mp5Mag, 2, 1, 4), (AmmoCase, 2, 1, 1),
        (Ammo556, 3, 30, 6), (M4Mag, 3, 1, 6), (Ammo762x51, 3, 20, 4), (SlrMag20, 3, 1, 4),
        (SlrMag30, 4, 1, 2),
    ] },
    Stall { who: 10, line: "Sights and rifle parts", has: &[
        (RubberGrip, 1, 1, 2), (SideRail, 1, 1, 2), (MuzzleBrake, 1, 1, 2), (HandStop, 1, 1, 2),
        (RedDot, 2, 1, 1), (FoldingStock, 2, 1, 1), (Foregrip, 2, 1, 2), (RailHandguard, 2, 1, 1), (Brake556, 2, 1, 2), (PolymerMag, 2, 1, 4), (WeaponLight, 2, 1, 1),
        (HoloSight, 3, 1, 1), (LaserSight, 3, 1, 1), (Bipod, 3, 1, 1), (RailCover, 3, 1, 1), (SuppressorPistol, 3, 1, 1), (BlackFurniture, 3, 1, 1),
        (Suppressor545, 4, 1, 1), (Suppressor762, 4, 1, 1), (PrismSight, 4, 1, 1),
    ] },
    Stall { who: 11, line: "Armour, rigs and helmets", has: &[
        (ChestRig, 1, 1, 2), (SteelHelmet, 1, 1, 2), (SoftVest, 1, 1, 2), (MilitiaRig, 1, 1, 1),
        (FlakVest, 2, 1, 1), (TacticalVest, 2, 1, 1), (CompositeHelmet, 2, 1, 1), (CrewHeadset, 2, 1, 1),
        (PlateCarrier, 3, 1, 1), (HighCutHelmet, 3, 1, 1), (RaidHeadset, 3, 1, 1),
        (ArmorCarrier, 4, 1, 1), (AssaultHelmet, 4, 1, 1),
    ] },
    Stall { who: 3, line: "Tools, packs and materials", has: &[
        (Hatchet, 1, 1, 3), (Pickaxe, 1, 1, 3), (SlingBag, 1, 1, 2), (Water, 1, 1, 6), (CannedStew, 1, 1, 6), (Nails, 1, 1, 6), (Soap, 1, 1, 3), (Rope, 1, 1, 2), (SeedPacket, 1, 1, 3), (FuelCan, 1, 1, 3),
        (HikingPack, 2, 1, 1), (Screws, 2, 1, 6), (DuctTape, 2, 1, 3), (Hammer, 2, 1, 1), (Pliers, 2, 1, 1), (Spanner, 2, 1, 1), (Fertiliser, 2, 1, 2), (SparkPlugs, 2, 1, 2), (Canvas, 2, 1, 2),
        (AssaultPack, 3, 1, 1), (CopperWire, 3, 1, 3), (WaterFilter, 3, 1, 1), (CarBattery, 3, 1, 1), (HandDrill, 3, 1, 1),
        (RaidPack, 4, 1, 1), (GasCylinder, 4, 1, 1),
    ] },
    Stall { who: ROWAN, line: "Daft tasks, rare rifles", has: &[
        (Ammo303, 1, 10, 4), (FieldGlasses, 1, 1, 1),
        (No4, 2, 1, 1), (No4Mag, 2, 1, 4),
        (NightGoggles, 3, 1, 1), (LongScope, 3, 1, 1), (Ammo9x39, 3, 20, 4), (VssMag10, 3, 1, 4),
        (Vss, 4, 1, 1), (VssMag20, 4, 1, 2),
    ] },
];

/// Notes changed hands with somebody before they'll trust you further. With Rowan it's tasks done.
const TRUST: [u32; 3] = [1500, 6000, 20000];
const TASKS_FOR: [u32; 3] = [3, 6, 10];
const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// What's been bought and sold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dealings {
    /// Notes changed hands with each of them, ever.
    pub traded: Vec<(u8, u32)>,
    /// What's been bought on this day, a lot at a time.
    pub day: u32,
    pub bought: Vec<(u8, ItemId, u16)>,
    /// Rowan's tasks done, and how far you are with the next.
    #[serde(default)]
    pub done: u8,
    #[serde(default)]
    pub got: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Deal {
    /// One lot of something.
    Buy(u8, ItemId),
    /// The thing in the stash with this number.
    Sell(u8, u32),
    /// What Rowan owes you for a task.
    Collect,
}

pub fn day(now: u64) -> u32 {
    (now / 86_400) as u32
}

pub fn stall(who: u8) -> Option<&'static Stall> {
    STALLS.iter().find(|s| s.who == who)
}

impl Dealings {
    /// One to four.
    pub fn trust(&self, who: u8) -> usize {
        if who == ROWAN {
            return 1 + TASKS_FOR.iter().take_while(|t| self.done as u32 >= **t).count();
        }
        let n = self.traded.iter().find(|t| t.0 == who).map_or(0, |t| t.1);
        1 + TRUST.iter().take_while(|t| n >= **t).count()
    }

    /// What's off the price for being known, and for knowing things (the intel centre).
    pub fn standing(&self, who: u8, intel: u8) -> f32 {
        (self.trust(who) - 1) as f32 * 0.03 + intel as f32 * 0.02
    }

    /// The task you're on, unless you've done them all.
    pub fn task(&self) -> Option<&'static Task> {
        TASKS.get(self.done as usize)
    }

    /// Whether it's done, and only wants collecting for.
    pub fn owed(&self) -> bool {
        self.task().is_some_and(|t| self.got >= t.times)
    }

    /// How many lots there still are for you.
    pub fn left(&self, who: u8, o: &Offer, day: u32) -> u16 {
        let had = if self.day == day { self.bought.iter().find(|b| (b.0, b.1) == (who, o.id)).map_or(0, |b| b.2) } else { 0 };
        o.left.saturating_sub(had)
    }
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, who: u8, scrolls: &Scrolls, art: &AssetServer) {
    let (deals, today) = (&raids.deals, day(raids.now()));
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let money = have(ItemId::Cash, inv, stash);
    let k = deals.standing(who, raids.hide.at(raids.now()).works(Spot::Intel));
    let trust = deals.trust(who);
    let text = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextColor(c));
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(64), px(44)), column_gap: px(24), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.84)))).with_children(|page| {
        page.spawn(Node { width: px(290), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|p| {
            p.spawn((Text::new("TRADERS"), fonts::title(56.0), LetterSpacing::Px(5.0), TextColor(INK)));
            p.spawn(text(format!("You have {money} notes"), 16.0, ACCENT)).insert(Node { margin: UiRect::bottom(px(12)), ..default() });
            for Stall { who: s, line, .. } in STALLS {
                let s = *s;
                p.spawn((
                    Interaction::default(),
                    bevy::ui::FocusPolicy::Block,
                    Btn::Hide(Press::Stall(s)),
                    Node { padding: UiRect::axes(px(8), px(3)), border: UiRect::left(px(3)), column_gap: px(12), align_items: AlignItems::Center, ..default() },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|b| {
                    b.spawn((ImageNode::new(art.load(trade::portrait(s as usize))).with_color(Color::WHITE.with_alpha(if s == who { 1.0 } else { 0.6 })), Node { width: px(40), height: px(40), flex_shrink: 0.0, ..default() }));
                    b.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                        c.spawn((Text::new(PEOPLE[s as usize].name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.5), TextColor(if s == who { ACCENT } else { INK })));
                        c.spawn(text(format!("{line}  |  {}", NUMERALS[deals.trust(s) - 1]), 12.0, DIM));
                    });
                });
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            big_button(p, "BACK", Btn::Hide(Press::Shut));
        });
        let list = |page: &mut ChildSpawnerCommands, title: &str, sub: String, id: usize, body: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
            page.spawn((
                Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), max_width: px(620), flex_direction: FlexDirection::Column, padding: UiRect::all(px(20)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
                BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.09)),
            ))
            .with_children(|p| {
                p.spawn((Text::new(title), fonts::title(28.0), LetterSpacing::Px(3.0), TextColor(INK)));
                p.spawn(text(sub, 13.0, DIM));
                p.spawn((Scroller(id), ScrollPosition(Vec2::new(0.0, scrolls.0[id])), Node { flex_direction: FlexDirection::Column, row_gap: px(2), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(body);
            });
        };
        let row = |p: &mut ChildSpawnerCommands, id: ItemId, name: String, note: String, notes: u32, go: Option<(&str, Option<Deal>)>| {
            p.spawn((Node { align_items: AlignItems::Center, column_gap: px(10), min_height: px(42), flex_shrink: 0.0, padding: UiRect::horizontal(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(|r| {
                let tint = if go.is_some() { 1.0 } else { 0.35 };
                r.spawn(Node { width: px(76), height: px(36), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|f| {
                    let (d, i) = (id.def(), crate::icons::icon(id));
                    let one = (72.0 / d.w as f32).min(34.0 / d.h as f32);
                    if let Some(i) = i {
                        f.spawn((ImageNode::new(i).with_color(Color::WHITE.with_alpha(tint)), Node { width: px(d.w as f32 * one), height: px(d.h as f32 * one), ..default() }));
                    }
                });
                r.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..default() }).with_children(|c| {
                    c.spawn(text(name, 15.0, if go.is_none() { DIM } else if id.rarity() == Rarity::Rare { ACCENT } else { INK }));
                    if !note.is_empty() {
                        c.spawn(text(note, 12.0, DIM));
                    }
                });
                if let Some((label, deal)) = go {
                    r.spawn(text(notes.to_string(), 15.0, if deal.is_some() { INK } else { DIM }));
                    press(r, label, deal.map(Press::Deal));
                }
            });
        };
        let said = raids.said.clone().unwrap_or_else(|| "Always the same, and so many a day.".into());
        list(page, &format!("{} HAS", PEOPLE[who as usize].name.to_uppercase()), said, 6, &mut |p| {
            for (id, needs, lot, most) in stall(who).map_or(&[][..], |s| s.has) {
                let o = Offer { id: *id, left: *most, lot: *lot };
                let (needs, left) = (*needs as usize, deals.left(who, &o, today));
                let name = if o.lot > 1 { format!("{} x{}", o.id.def().name, o.lot) } else { o.id.def().name.into() };
                if needs > trust {
                    let how = if who == ROWAN { format!("After {} tasks", TASKS_FOR[needs - 2]) } else { format!("At loyalty {}", NUMERALS[needs - 1]) };
                    row(p, o.id, name, how, 0, None);
                } else {
                    let cost = trade::price(who as usize, &o, k, today);
                    let note = if left > 0 { format!("{left} more today") } else { "No more today".into() };
                    row(p, o.id, name, note, cost, Some(("BUY", (left > 0 && cost <= money).then_some(Deal::Buy(who, o.id)))));
                }
            }
        });
        if who == ROWAN {
            let sub = format!("{} of {} done. One at a time.", deals.done, TASKS.len());
            list(page, "WHAT ROWAN WANTS", sub, 7, &mut |p| tasks(p, deals));
            return;
        }
        list(page, "YOUR STASH", "What you'd get for it here. They pay more for what they deal in.".into(), 7, &mut |p| {
            let mut mine: Vec<_> = stash.items.iter().map(|p| &p.item).filter(|i| i.id != ItemId::Cash).map(|i| (trade::offer_for(who as usize, i, k, today), i)).collect();
            mine.sort_by_key(|(n, i)| (std::cmp::Reverse(*n), i.uid));
            if mine.is_empty() {
                p.spawn(text("Nothing to sell.".into(), 14.0, DIM));
            }
            for (n, i) in mine {
                let name = if i.count > 1 { format!("{} x{}", i.id.def().name, i.count) } else { i.id.def().name.into() };
                let within = i.inside.as_ref().map_or(0, |g| g.items.len());
                let note = if within > 0 { format!("and the {within} things in it") } else { String::new() };
                row(p, i.id, name, note, n, Some(("SELL", (n > 0).then_some(Deal::Sell(who, i.uid)))));
            }
        });
    });
}

/// Rowan's tasks: the one you're on, what you've done, and how many are still to come.
fn tasks(p: &mut ChildSpawnerCommands, deals: &Dealings) {
    let text = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextColor(c));
    let head = |s: &str, c: Color| (Text::new(s.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(1.5), TextColor(c));
    if let Some(t) = deals.task() {
        p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::all(px(14)), border: UiRect::left(px(3)), margin: UiRect::bottom(px(10)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)), BorderColor::all(ACCENT))).with_children(|c| {
            c.spawn(head(t.name, INK));
            c.spawn(text(format!("\"{}\"", t.says), 15.0, DIM));
            c.spawn(text(t.what.into(), 16.0, INK));
            let gift: Vec<String> = t.gift.iter().map(|(id, n)| if *n > 1 { format!("{} x{n}", id.def().name) } else { id.def().name.into() }).collect();
            c.spawn(text(format!("For {} notes and {}", t.notes, gift.join(", ")), 14.0, ACCENT));
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn(text(if deals.owed() { "Done".into() } else { format!("{} of {}", deals.got, t.times) }, 15.0, INK));
                press(r, "COLLECT", deals.owed().then_some(Press::Deal(Deal::Collect)));
            });
        });
    } else {
        p.spawn(text("You've done the lot. Rowan has nothing to say to that.".into(), 15.0, INK));
    }
    for (n, t) in TASKS.iter().enumerate().filter(|(n, _)| *n != deals.done as usize) {
        let over = n < deals.done as usize;
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::axes(px(14), px(4)), flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn(text(t.name.into(), 15.0, if over { INK } else { DIM.with_alpha(0.35) }));
            r.spawn(text(if over { "Done".into() } else { "Not yet".into() }, 13.0, DIM));
        });
    }
}
