//! The traders' screens: everybody at once, to choose from, and then one of them, with what they
//! have, what you have and what they want done. The rules are in market.rs, and the middle of it
//! (the two sides and the deal between) in desk.rs.

#![allow(deprecated)]

use super::{
    Ask, Raids, ask,
    errands::TASKS,
    hideout::{Spot, have},
    hideout_page::{Press, Until, press},
    jobs::{Do, Goal, JOBS, Jobs, On},
    market::{Deal, Dealings, NUMERALS, ROWAN, STALLS, Stall, TASKS_FOR, TRUST, day, stall},
};
use crate::{
    desk::{self, Cost, Done, Tap, View, Ware},
    fonts,
    inventory_ui::{Scroller, Scrolls},
    items::{Grid, Inventory, Item, ItemId},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, big_button},
    story::PEOPLE,
    trade::{self, Offer},
};
use bevy::{ecs::system::EntityCommands, prelude::*, text::LetterSpacing};

/// Nobody yet: the page with all of them on.
pub const ALL: u8 = u8::MAX;
const SCROLLS: [usize; 2] = [6, 7];
const FRESH: u16 = 500;

fn text(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s), fonts::regular(size), TextColor(c))
}

fn head(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s), fonts::with(&fonts::TITLE_MEDIUM, size), LetterSpacing::Px(1.5), TextColor(c))
}

/// Something you can press, whatever's on it.
fn tap(p: Press) -> impl Bundle {
    (Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(p), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE))
}

pub fn turn_to(who: u8, raids: &mut Raids, scrolls: &mut Scrolls) {
    (raids.at, raids.desk, raids.wants, raids.task) = (Some(who), default(), false, None);
    SCROLLS.iter().for_each(|s| scrolls.0[*s] = 0.0);
}

/// What they have, and after it what they'd swap.
fn wares(raids: &Raids, who: u8) -> Vec<Ware> {
    let (deals, today) = (&raids.deals, day(raids.now()));
    let Some(s) = stall(who) else { return Vec::new() };
    let (k, trust) = (deals.off(who, raids.hide.at(raids.now()).works(Spot::Intel)), deals.trust(who));
    let shut = |rank: u8| (rank as usize > trust).then(|| {
        let n = NUMERALS[rank as usize - 1];
        (n.to_string(), if who == ROWAN { format!("after {} tasks", TASKS_FOR[rank as usize - 2]) } else { format!("at loyalty {n}") })
    });
    // (Guns come empty.)
    let of = |id: ItemId, n: u16| if id.magazine().is_some() { Item::loaded(id, 0) } else { Item { count: n, ..Item::new(id, 1) } };
    let sold = s.has.iter().map(|(id, rank, lot, most)| {
        let o = Offer { id: *id, left: *most, lot: *lot };
        Ware { item: of(*id, *lot), cost: Cost::Notes(trade::price(who as usize, &o, k, today)), left: deals.left(who, &o, today), shut: shut(*rank) }
    });
    let swaps = s.swaps.iter().enumerate().map(|(n, w)| Ware { item: of(w.get, w.lot), cost: Cost::Things(w.want.to_vec()), left: deals.swaps_left(who, n as u8, today), shut: shut(w.rank) });
    sold.chain(swaps).collect()
}

/// Both sides of it, for as long as it takes to look at them.
fn with<R>(raids: &Raids, inv: &Inventory, who: u8, f: impl FnOnce(&View) -> R) -> R {
    let empty = Grid::new(10, 1);
    let (stash, today) = (raids.stash.as_ref().unwrap_or(&empty), day(raids.now()));
    let k = raids.deals.off(who, raids.hide.at(raids.now()).works(Spot::Intel));
    let left = 86_400 - raids.now() % 86_400;
    let said = raids.said.clone().unwrap_or_else(|| format!("More in {} h {:02} min", left / 3600, left % 3600 / 60));
    f(&View {
        name: PEOPLE[who as usize].name,
        wares: &wares(raids, who),
        mine: &[(String::new(), stash)],
        have: &|id| have(id, inv, stash),
        worth: &|i| if i.id == ItemId::Cash { 0 } else { trade::offer_for(who as usize, i, k, today) },
        said: &said,
        load: &[],
    })
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids, inv: &Inventory, scrolls: &mut Scrolls) {
    let Some(who) = raids.at.filter(|w| stall(*w).is_some()) else { return };
    let mut desk = std::mem::take(&mut raids.desk);
    let done = with(raids, inv, who, |v| desk.tap(t, v));
    raids.desk = desk;
    if matches!(t, Tap::Only(_)) {
        scrolls.0[SCROLLS[0]] = 0.0;
    }
    let (Some(done), Some(l)) = (done, line) else { return };
    let sold = stall(who).map_or(&[][..], |s| s.has);
    ask(l, &Ask::Deal(match done {
        Done::Buy(n, many) => match sold.get(n) {
            Some(h) => Deal::Buy(who, h.0, many),
            None => Deal::Swap(who, (n - sold.len()) as u8, many),
        },
        Done::Sell(all) => Deal::Sell(who, all),
    }));
}

/// Somebody owes you for something: done, and only wants collecting.
fn owes(raids: &Raids, who: u8) -> bool {
    if who == ROWAN { raids.deals.owed() } else { raids.jobs.of(who).any(|(_, o)| o.ready()) }
}

/// A picture of somebody, `w` across, with how far they trust you in the corner.
fn face(p: &mut ChildSpawnerCommands, who: u8, (w, h): (f32, f32), trust: usize, lit: bool, art: &AssetServer) {
    p.spawn(Node { width: px(w), height: px(h), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }).with_children(|f| {
        // (They're square: across the middle of a tall one.)
        let side = w.max(h);
        f.spawn((ImageNode::new(art.load(trade::portrait(who as usize))).with_color(Color::WHITE.with_alpha(if lit { 1.0 } else { 0.55 })), Node { position_type: PositionType::Absolute, left: px((w - side) * 0.5), top: px((h - side) * 0.5), width: px(side), height: px(side), ..default() }));
        let size = (w * 0.13).clamp(12.0, 21.0);
        f.spawn((Node { position_type: PositionType::Absolute, right: px(0), top: px(0), padding: UiRect::axes(px(size * 0.42), px(1)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.78)))).with_child(head(NUMERALS[trust - 1], size, ACCENT));
    });
}

/// How many of what they want is waiting to be paid for, or on: a mark on a face.
fn mark(p: &mut ChildSpawnerCommands, raids: &Raids, who: u8) {
    if owes(raids, who) {
        p.spawn((Node { position_type: PositionType::Absolute, left: px(5), top: px(5), width: px(11), height: px(11), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(ACCENT)));
    }
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, who: u8, scrolls: &Scrolls, art: &AssetServer) {
    if stall(who).is_none() {
        return everybody(root, raids, inv, art);
    }
    let deals = &raids.deals;
    root.spawn((Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(28), px(20)), row_gap: px(12), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.90)))).with_children(|page| {
        page.spawn(Node { height: px(112), flex_shrink: 0.0, column_gap: px(18), ..default() }).with_children(|r| {
            face(r, who, (112.0, 112.0), deals.trust(who), true, art);
            r.spawn(Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, width: px(430), flex_shrink: 0.0, ..default() }).with_children(|c| {
                c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                    c.spawn((Text::new(PEOPLE[who as usize].name.to_uppercase()), fonts::title(38.0), LetterSpacing::Px(3.0), TextColor(INK)));
                    c.spawn(text(stall(who).map_or("", |s| s.line), 14.0, DIM));
                });
                trusted(c, deals, who);
            });
            r.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, ..default() }).with_children(|c| {
                c.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                    for s in STALLS {
                        let on = s.who == who;
                        r.spawn((Node { border: UiRect::all(px(2)), ..default() }, BorderColor::all(if on { ACCENT } else { Color::NONE }))).with_children(|b| {
                            face(b, s.who, (58.0, 58.0), deals.trust(s.who), on, art);
                            mark(b, raids, s.who);
                            if !on {
                                b.spawn((tap(Press::Stall(s.who)), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border: UiRect::all(px(2)), ..default() }));
                            }
                        });
                    }
                });
                c.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    let all = raids.jobs.of(who).filter(|(_, o)| !o.over).count();
                    let jobs = if who == ROWAN || all == 0 { "TASKS".to_string() } else { format!("TASKS ({all})") };
                    for (on, t) in [(false, "TRADE".to_string()), (true, jobs)] {
                        let now = raids.wants == on;
                        r.spawn((Node { border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if now { 0.08 } else { 0.02 })), BorderColor::all(if now { ACCENT } else { Color::NONE }))).with_children(|b| {
                            b.spawn((tap(Press::Wants(on)), Node { padding: UiRect::axes(px(26), px(5)), border: UiRect::all(px(1)), ..default() })).with_child(head(t, 19.0, if on && owes(raids, who) { ACCENT } else if now { INK } else { DIM }));
                        });
                    }
                    r.spawn(Node { width: px(18), ..default() });
                    if super::mend::MENDERS.iter().any(|m| m.who == who) {
                        press(r, "REPAIRS", Some(Press::Between(super::after_page::Tap::Open(super::after_page::Page::Mend(None)))));
                    }
                    press(r, "EVERYBODY", Some(Press::Stall(ALL)));
                    press(r, "BACK", Some(Press::Shut));
                });
            });
        });
        if raids.wants {
            if who != ROWAN {
                return asked(page, raids, who, scrolls, art);
            }
            page.spawn((Scroller(SCROLLS[1]), ScrollPosition(Vec2::new(0.0, scrolls.0[SCROLLS[1]])), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                p.spawn(Node { width: px(900), flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|p| tasks(p, deals));
            });
            return;
        }
        with(raids, inv, who, |v| desk::draw(page, v, &raids.desk, scrolls, SCROLLS, &|e: &mut EntityCommands, t: Tap| {
            e.insert(tap(Press::Desk(t)));
        }));
    });
}

/// How far they trust you, and what it'd take for them to trust you further.
fn trusted(c: &mut ChildSpawnerCommands, deals: &Dealings, who: u8) {
    let trust = deals.trust(who);
    c.spawn(Node { column_gap: px(16), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        r.spawn(Node { column_gap: px(4), ..default() }).with_children(|r| {
            for (i, n) in NUMERALS.iter().enumerate() {
                let on = i < trust;
                r.spawn((Node { width: px(34), height: px(24), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() }, BackgroundColor(if on { ACCENT.with_alpha(0.88) } else { Color::srgba(1.0, 1.0, 1.0, 0.02) }), BorderColor::all(if on { ACCENT } else { DIM.with_alpha(0.18) }))).with_child(head(*n, 14.0, if on { Color::srgb(0.06, 0.05, 0.03) } else { DIM }));
            }
        });
        let met = |on: bool| if on { INK } else { Color::srgb(0.83, 0.42, 0.33) };
        if trust > TRUST.len() {
            r.spawn(text("As far as it goes", 13.0, DIM));
        } else if who == ROWAN {
            r.spawn(text(format!("Tasks {} of {}", deals.done, TASKS_FOR[trust - 1]), 14.0, INK));
        } else {
            let (level, stands) = (TRUST[trust - 1], deals.stands(who));
            r.spawn(text(format!("Level {} of {}", deals.level.max(1), level.0), 14.0, met(deals.level >= level.0)));
            r.spawn(text(format!("Standing 0.{:02} of 0.{:02}", stands, level.1), 14.0, met(stands >= level.1)));
        }
    });
}

/// All of them, side by side.
fn everybody(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, art: &AssetServer) {
    let (deals, empty) = (&raids.deals, Grid::new(1, 1));
    let money = have(ItemId::Cash, inv, raids.stash.as_ref().unwrap_or(&empty));
    root.spawn((Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(48), px(38)), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.86)))).with_children(|page| {
        page.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, ..default() }).with_children(|r| {
            r.spawn((Text::new("TRADERS"), fonts::title(56.0), LetterSpacing::Px(5.0), TextColor(INK)));
            r.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, margin: UiRect::bottom(px(12)), ..default() }).with_children(|r| {
                if let Some(img) = crate::icons::icon(ItemId::Cash) {
                    r.spawn((ImageNode::new(img), Node { width: px(34), height: px(34), ..default() }));
                }
                r.spawn((Text::new(money.to_string()), fonts::title(30.0), TextColor(INK)));
                r.spawn(text("notes", 14.0, DIM));
            });
        });
        page.spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|r| {
            for Stall { who, line, .. } in STALLS {
                let (who, trust) = (*who, deals.trust(*who));
                let on = raids.jobs.of(who).filter(|(_, o)| !o.over).count();
                r.spawn((Node { width: px(156), height: px(372), flex_direction: FlexDirection::Column, border: UiRect::all(px(1)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.045, 0.050, 0.045, 0.96)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_children(|b| {
                    face(b, who, (154.0, 226.0), trust, true, art);
                    mark(b, raids, who);
                    b.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(px(11), px(9)), row_gap: px(3), flex_grow: 1.0, ..default() }).with_children(|c| {
                        let name = PEOPLE[who as usize].name.to_uppercase();
                        c.spawn(head(name.clone(), if name.len() > 13 { 14.0 } else { 17.0 }, INK));
                        c.spawn(text(*line, 12.5, DIM));
                        c.spawn(Node { flex_grow: 1.0, ..default() });
                        c.spawn(text(if who == ROWAN { format!("{} tasks done", deals.done) } else { format!("Standing 0.{:02}", deals.stands(who)) }, 12.5, INK));
                        let (s, col) = match (owes(raids, who), on) {
                            (true, _) => ("Owes you for a task".to_string(), ACCENT),
                            (_, 0) => (String::new(), DIM),
                            (_, 1) => ("1 task on".into(), DIM),
                            (_, n) => (format!("{n} tasks on"), DIM),
                        };
                        c.spawn(text(s, 12.5, col));
                    });
                    b.spawn((tap(Press::Stall(who)), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border: UiRect::all(px(2)), ..default() }));
                });
            }
        });
        page.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, ..default() }).with_children(|r| {
            r.spawn(Node::default()).with_children(|b| big_button(b, "BACK", Btn::Hide(Press::Shut)));
            r.spawn(text("What each of them has never changes. How much of it they'll sell you does: get further, and do what they ask.", 14.0, DIM));
        });
    });
}

/// What it's worth to them: notes, whatever else, and a picture of each thing.
fn reward(p: &mut ChildSpawnerCommands, notes: u32, more: &str, gift: &[(ItemId, u16)]) {
    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), margin: UiRect::top(px(4)), ..default() }).with_children(|r| {
        for (id, n) in std::iter::once((ItemId::Cash, notes)).chain(gift.iter().map(|(id, n)| (*id, *n as u32))) {
            let d = id.def();
            let wide = 44.0 * d.w.min(3) as f32 / d.h.min(2) as f32;
            r.spawn((Node { width: px(wide.max(44.0)), height: px(44), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), ..default() }, BackgroundColor(id.tile_color().mix(&Color::srgb(0.03, 0.032, 0.03), 0.5)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_children(|f| {
                if let Some(img) = crate::icons::icon(id) {
                    let k = ((wide.max(44.0) - 6.0) / d.w as f32).min(38.0 / d.h as f32);
                    f.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }));
                }
                if n > 1 {
                    f.spawn((Node { position_type: PositionType::Absolute, right: px(0), bottom: px(0), padding: UiRect::horizontal(px(3)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.75)))).with_child(text(n.to_string(), 11.5, ACCENT));
                }
            });
        }
        r.spawn((text(more, 14.0, ACCENT), Node { margin: UiRect::left(px(8)), ..default() }));
    });
}

/// Everything they've asked, are asking and will: down the side, and whichever's picked beside it.
/// (`Raids::task` goes by its place among everybody's, or from `FRESH` up for the day's and the week's.)
fn asked(page: &mut ChildSpawnerCommands, raids: &Raids, who: u8, scrolls: &Scrolls, art: &AssetServer) {
    let jobs = &raids.jobs;
    let level = super::after::level(raids.xp).0;
    // What it's called, which it is, how it stands, and whether that's worth shouting about.
    let mut all: Vec<(&str, u16, String, Color)> = Vec::new();
    for (i, o) in jobs.of(who) {
        let key = o.n.map_or(FRESH + i as u16, u16::from);
        let (how, c) = match () {
            _ if o.over => ("Done".to_string(), DIM),
            _ if o.ready() => ("Collect".to_string(), ACCENT),
            _ if o.until.is_some() => (if o.job.gift.is_empty() { "Today" } else { "This week" }.to_string(), Color::srgb(0.60, 0.72, 0.78)),
            _ => {
                let (got, of) = o.job.goals.iter().zip(&o.got).fold((0, 0), |a, (g, n)| (a.0 + (*n >= g.of()) as u32, a.1 + 1));
                (if of > 1 { format!("{got} of {of}") } else { "On".to_string() }, INK)
            }
        };
        all.push((&o.job.name, key, how, c));
    }
    all.sort_by_key(|a| (a.3 != ACCENT, a.1));
    let first = all.first().map(|a| a.1);
    let (on, mut done, mut later) = (all.len(), Vec::new(), Vec::new());
    for (n, j) in JOBS.iter().enumerate().filter(|(n, j)| j.who == who && !jobs.on.iter().any(|o| o.n == Some(*n as u8))) {
        if jobs.done.contains(&(n as u8)) {
            done.push((&*j.name, n as u16, "Done".to_string(), DIM));
        } else {
            later.push((&*j.name, n as u16, if j.from > level { format!("Level {}", j.from) } else { "Later".into() }, DIM.with_alpha(0.45)));
        }
    }
    let (did, to_come) = (done.len(), later.len());
    all.extend(later);
    all.extend(done);
    let picked = raids.task.filter(|t| all.iter().any(|a| a.1 == *t)).or(first).or(all.first().map(|a| a.1));
    page.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(18), justify_content: JustifyContent::Center, ..default() }).with_children(|r| {
        r.spawn(Node { width: px(430), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(8), min_height: px(0), ..default() }).with_children(|c| {
            c.spawn(text(format!("{on} on   {to_come} to come   {did} done"), 14.0, DIM));
            c.spawn((Scroller(SCROLLS[1]), ScrollPosition(Vec2::new(0.0, scrolls.0[SCROLLS[1]])), Node { flex_direction: FlexDirection::Column, row_gap: px(2), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|c| {
                for (name, key, how, colour) in &all {
                    let here = Some(*key) == picked;
                    let faint = *colour == DIM.with_alpha(0.45);
                    c.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Task(*key)), Node { flex_shrink: 0.0, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(10), padding: UiRect::axes(px(14), px(9)), border: UiRect::left(px(3)), ..default() }, crate::menu::Rests::one(here))).with_children(|b| {
                        b.spawn((head(name.to_uppercase(), 17.0, if faint { DIM.with_alpha(0.6) } else if *colour == DIM { DIM } else { INK }), Node { flex_shrink: 1.0, ..default() }));
                        b.spawn((Text::new(how.to_uppercase()), fonts::bold(11.0), LetterSpacing::Px(1.0), TextColor(*colour), Node { flex_shrink: 0.0, ..default() }));
                    });
                }
            });
        });
        r.spawn(Node { width: px(860), flex_direction: FlexDirection::Column, row_gap: px(14), min_height: px(0), ..default() }).with_children(|c| {
            let empty = Grid::new(1, 1);
            let Some(key) = picked else { return };
            // Them, and what they said.
            let mut says = |words: &str, faint: bool| {
                c.spawn((Node { column_gap: px(20), padding: UiRect::all(px(14)), flex_shrink: 0.0, border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.9)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.06)))).with_children(|r| {
                    r.spawn((ImageNode { image: art.load(trade::portrait(who as usize)), color: Color::WHITE.with_alpha(if faint { 0.5 } else { 1.0 }), ..default() }, Node { width: px(105), height: px(132), flex_shrink: 0.0, ..default() }));
                    r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(8), flex_shrink: 1.0, ..default() }).with_children(|t| {
                        t.spawn((Text::new(PEOPLE[who as usize].name.to_uppercase()), fonts::bold(12.0), LetterSpacing::Px(1.5), TextColor(ACCENT)));
                        t.spawn((Text::new(words.to_string()), fonts::regular(18.0), TextColor(if faint { DIM } else { INK })));
                    });
                });
            };
            if let Some((i, o)) = jobs.of(who).find(|(i, o)| o.n.map_or(FRESH + *i as u16, u16::from) == key) {
                if !o.job.says.is_empty() {
                    says(&o.job.says, false);
                }
                wanted(c, i as u8, o, raids, raids.stash.as_ref().unwrap_or(&empty));
                c.spawn(text(if o.job.goals.iter().any(|g| matches!(g, Goal::Hand(..))) { "They'll only take what you found in a raid yourself, and brought out." } else { "It counts as soon as you're out, and some of it even if you aren't." }, 14.0, DIM));
            } else if let Some(j) = JOBS.get(key as usize) {
                let over = jobs.done.contains(&(key as u8));
                if over {
                    says(&j.says, true);
                }
                c.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(8), padding: UiRect::all(px(18)), border: UiRect::left(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)))).with_children(|c| {
                    c.spawn(head(j.name.to_uppercase(), 24.0, DIM));
                    if over {
                        for g in j.goals.iter() {
                            c.spawn(text(g.says(), 15.0, DIM));
                        }
                        c.spawn(text("Done, and paid for.", 15.0, ACCENT));
                    } else if j.from > level {
                        c.spawn(text(format!("They'll ask you at level {}. You're level {level}.", j.from), 15.0, INK));
                    } else {
                        c.spawn(text("They'll ask when you've done what's before it.", 15.0, INK));
                    }
                });
            }
        });
    });
}

/// One thing a trader wants, how far you are with it, and what it's worth to them.
pub fn wanted(p: &mut ChildSpawnerCommands, n: u8, o: &On, raids: &Raids, stash: &Grid) {
    let text = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextColor(c));
    let edge = if o.ready() { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.2) };
    p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::all(px(14)), border: UiRect::left(px(3)), margin: UiRect::bottom(px(8)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.016)), BorderColor::all(edge))).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
            r.spawn((Text::new(o.job.name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(1.5), TextColor(if o.over { DIM } else { INK })));
            if o.over {
                r.spawn(text("Done".into(), 13.0, DIM));
            } else if let Some(u) = o.until {
                r.spawn((Until(u, "For another "), Text::default(), fonts::regular(13.0), TextColor(DIM)));
            }
        });
        if o.over {
            return;
        }
        for (g, (goal, got)) in o.job.goals.iter().zip(&o.got).enumerate() {
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|r| {
                let all = *got >= goal.of();
                r.spawn((text(goal.says(), 15.0, if all { DIM } else { INK }), Node { flex_shrink: 1.0, ..default() }));
                r.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), flex_shrink: 0.0, ..default() }).with_children(|r| {
                    r.spawn(text(format!("{got} of {}", goal.of()), 14.0, if all { ACCENT } else { DIM }));
                    if let (Goal::Hand(..) | Goal::Gun(..), false) = (goal, all) {
                        press(r, "HAND OVER", (!Jobs::could(goal, stash, &raids.found).is_empty()).then_some(Press::Job(Do::Hand(n, g as u8))));
                    }
                });
            });
        }
        reward(c, o.job.notes, &format!("{} experience   Standing +0.{:02}", o.job.xp, o.thanks()), &o.job.gift);
        if o.ready() {
            press(c, "COLLECT", Some(Press::Job(Do::Collect(n))));
        }
    });
}

/// Everything anybody's asked you to do, for looking at wherever you are.
pub fn mine(root: &mut ChildSpawnerCommands, raids: &Raids, down: f32) {
    let text = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextColor(c));
    let rowan = raids.deals.task().filter(|_| !raids.deals.owed()).map(|t| (ROWAN, t.name.to_string(), vec![(t.what.to_string(), raids.deals.got as u32, t.times as u32)]));
    let rest = raids.jobs.on.iter().filter(|o| !o.over).map(|o| (o.job.who, o.job.name.to_string(), o.job.goals.iter().zip(&o.got).map(|(g, got)| (g.says(), *got, g.of())).collect::<Vec<_>>()));
    let all: Vec<_> = rest.chain(rowan).collect();
    root.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: px(14), row_gap: px(12), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
        if all.is_empty() {
            p.spawn(text("Nobody wants anything done. Call on the traders for more.".into(), 17.0, DIM));
        }
        for (who, name, goals) in all {
            let done = goals.iter().all(|g| g.1 >= g.2);
            p.spawn((Node { width: px(470), flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::all(px(14)), border: UiRect::left(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)), BorderColor::all(if done { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.2) }))).with_children(|c| {
                c.spawn((Text::new(name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(1.5), TextColor(INK)));
                c.spawn(text(if done { format!("Done. {} owes you for it", PEOPLE[who as usize].name) } else { format!("For {}", PEOPLE[who as usize].name) }, 13.0, if done { ACCENT } else { DIM }));
                for (says, got, of) in goals {
                    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(12), ..default() }).with_children(|r| {
                        r.spawn((text(says, 15.0, if got >= of { DIM } else { INK }), Node { flex_shrink: 1.0, ..default() }));
                        r.spawn((text(format!("{got} of {of}"), 14.0, if got >= of { ACCENT } else { DIM }), Node { flex_shrink: 0.0, ..default() }));
                    });
                }
            });
        }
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
            reward(c, t.notes, "", t.gift);
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn(text(if deals.owed() { "Done".into() } else { format!("{} of {}", deals.got, t.times) }, 15.0, INK));
                press(r, "COLLECT", deals.owed().then_some(Press::Collect));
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
