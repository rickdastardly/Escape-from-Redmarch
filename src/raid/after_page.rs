//! Between raids: how the last one went, a page at a time, how you are, insuring what you're
//! taking in, and collecting what's come back.

#![allow(deprecated)]

use super::{
    Ask, End, Raids, Result, after::*, ask,
    hideout::{Hideout, have},
    hideout_page::{Press, Until, needs_line as line_of, press},
};
use crate::{
    fonts,
    health::Part,
    items::{Grid, Inventory, ItemId},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, big_button},
    skills::Skill,
    story::PEOPLE,
};
use bevy::{prelude::*, text::LetterSpacing};

/// Which of these pages is up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// How it went: 0 the end of it, 1 who you killed, 2 what you learned, 3 how you are.
    Went(u8),
    Health,
    Parcels,
    /// What wants repairing, and the one of them that's picked (mend.rs).
    Mend(Option<u32>),
    /// Everything you've done, or what you've been given for it (record.rs).
    Record(bool),
    /// How everybody's doing, by what (table.rs).
    Table(super::table::By),
    /// The story, and the part of it to look at if it isn't the one you're on (tale.rs).
    Story(Option<u8>),
}

/// Something pressed on one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Open(Page),
    Next,
    Shut,
    Do(Affair),
}

const BAD: Color = Color::srgb(0.80, 0.42, 0.34);
const GOOD: Color = Color::srgb(0.55, 0.76, 0.47);
const LINE: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids) {
    raids.said = None;
    match t {
        Tap::Open(p) => {
            raids.page = Some(p);
            if let (Page::Table(by), Some(l)) = (p, line) {
                ask(l, &Ask::Table(by));
            }
        }
        Tap::Next => {
            raids.page = match raids.page {
                Some(Page::Went(0)) => Some(Page::Went(if raids.last.as_ref().is_some_and(|l| l.killed.is_empty()) { 2 } else { 1 })),
                Some(Page::Went(1)) => Some(Page::Went(2)),
                Some(Page::Went(2)) if !raids.cond.well() => Some(Page::Went(3)),
                _ => None,
            }
        }
        Tap::Shut => raids.page = None,
        Tap::Do(a) => {
            if let Some(l) = line {
                ask(l, &Ask::About(a));
            }
        }
    }
}

fn text(s: impl Into<String>, size: f32, c: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s.into()), fonts::regular(size), TextColor(c))
}

fn label(s: &str, c: Color) -> impl Bundle {
    (Text::new(s.to_uppercase()), fonts::bold(12.0), LetterSpacing::Px(1.5), TextColor(c))
}

/// A panel in the middle of the screen, and what's along the bottom of it.
pub fn sheet(root: &mut ChildSpawnerCommands, wide: f32, f: impl FnOnce(&mut ChildSpawnerCommands), foot: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.86)))).with_children(|p| {
        p.spawn((
            Node { width: px(wide), max_height: percent(92), flex_direction: FlexDirection::Column, padding: UiRect::all(px(32)), row_gap: px(10), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.86)),
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            f(p);
            p.spawn((Node { height: px(1), margin: UiRect::vertical(px(6)), flex_shrink: 0.0, ..default() }, BackgroundColor(LINE)));
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..default() }).with_children(foot);
        });
    });
}

fn title(p: &mut ChildSpawnerCommands, s: &str, size: f32, c: Color) {
    p.spawn((Text::new(s), fonts::title(size), LetterSpacing::Px(size * 0.08), TextColor(c)));
}

fn row(p: &mut ChildSpawnerCommands, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((Node { align_items: AlignItems::Center, column_gap: px(14), min_height: px(38), flex_shrink: 0.0, padding: UiRect::horizontal(px(8)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.025)))).with_children(f);
}

/// So wide and no wider, for columns that line up.
fn cell(r: &mut ChildSpawnerCommands, wide: f32, s: impl Into<String>, size: f32, c: Color) {
    r.spawn(Node { width: px(wide), flex_shrink: 0.0, ..default() }).with_child(text(s, size, c));
}

fn clock(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// What they were. (Nobody's told a rival was a player who wasn't.)
fn kind(k: &Kill) -> String {
    match k.rival {
        _ if k.chief => "Boss".into(),
        _ if k.scav => "Scav".into(),
        Some(l) => format!("Rival, {l}"),
        None => "Player".into(),
    }
}

fn how_far(k: &Kill) -> String {
    format!("{}, {}, {:.0} m", k.with.def().name, k.part.label().to_lowercase(), k.far)
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, portrait: Option<&crate::figure::Portrait>, art: &AssetServer, on: Page, down: f32) {
    let now = raids.now();
    let hide = raids.hide.at(now);
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    match (on, &raids.last) {
        (Page::Went(n @ 0..=2), Some(last)) => went(root, raids, last, n, down),
        (Page::Went(_), _) | (Page::Health, _) => health(root, raids, &hide, inv, stash, on, down),
        (Page::Parcels, _) => parcels(root, raids, now, down),
        (Page::Record(_) | Page::Table(_), _) => super::record::page(root, raids, &hide, inv, portrait, on, down),
        (Page::Story(one), _) => super::tale::page(root, raids, art, one, down),
        (Page::Mend(one), _) => super::mend::page(root, raids, &hide, inv, stash, one, down),
    }
}

fn went(root: &mut ChildSpawnerCommands, raids: &Raids, last: &Result, n: u8, down: f32) {
    let (word, how) = super::how_it_went(last);
    let foot = |p: &mut ChildSpawnerCommands| {
        big_button(p, "NEXT", Btn::Between(Tap::Next));
        big_button(p, "SKIP", Btn::Between(Tap::Shut));
    };
    let out = last.end == End::Out;
    match n {
        0 => sheet(root, 760.0, |p| {
            title(p, word, 64.0, if out { GOOD } else if last.end == End::Never { INK } else { BAD });
            p.spawn(text(how, 17.0, INK));
            if last.ran {
                p.spawn(text("In and straight out again hardly counts: you've half of what you'd have learned, and nothing you found is worth anything to a task.", 15.0, DIM));
            }
            if let Some(k) = &last.by {
                p.spawn(Node { height: px(6), ..default() });
                p.spawn(label("Killed by", ACCENT));
                title(p, &k.name.to_uppercase(), 30.0, INK);
                p.spawn(text(format!("{}. {}", if k.rival.is_some() { format!("{}, not a player", kind(k).replace(", ", ", level ")) } else { kind(k) }, how_far(k)), 15.0, DIM));
            }
            p.spawn(Node { column_gap: px(44), margin: UiRect::top(px(10)), ..default() }).with_children(|r| {
                for (what, n) in [("Time", clock(last.secs)), ("Rivals", last.kills.to_string()), ("Scavs", last.scavs.to_string()), ("Worth", if out { last.worth.to_string() } else { "-".into() })] {
                    r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                        c.spawn(label(what, DIM));
                        title(c, &n, 30.0, INK);
                    });
                }
            });
        }, foot),
        1 => sheet(root, 860.0, |p| {
            title(p, "WHO YOU KILLED", 40.0, INK);
            p.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), max_height: px(520), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                for k in &last.killed {
                    row(p, |r| {
                        cell(r, 60.0, clock(k.at), 14.0, DIM);
                        cell(r, 230.0, k.name.clone(), 16.0, if k.chief { ACCENT } else { INK });
                        cell(r, 90.0, kind(k), 14.0, DIM);
                        r.spawn(text(how_far(k), 14.0, if k.part == Part::Head { ACCENT } else { INK }));
                    });
                }
            });
        }, foot),
        _ => sheet(root, 760.0, |p| {
            let sum: u32 = last.xp.iter().map(|x| x.1).sum();
            title(p, "WHAT YOU LEARNED", 40.0, INK);
            for (what, n) in &last.xp {
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                    r.spawn(text(what.name(), 16.0, DIM));
                    r.spawn(text(format!("+{n}"), 16.0, INK));
                });
            }
            let (l, into, of) = level(raids.xp);
            let was = level(raids.xp.saturating_sub(sum)).0;
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, margin: UiRect::top(px(10)), ..default() }).with_children(|r| {
                r.spawn((Text::new(format!("LEVEL {l}")), fonts::title(34.0), LetterSpacing::Px(3.0), TextColor(if l > was { ACCENT } else { INK })));
                r.spawn(text(match of { Some(of) => format!("{into} of {of}"), None => "As far as it goes".into() }, 15.0, DIM));
            });
            let k = of.map_or(1.0, |of| into as f32 / of as f32);
            bar(p, k, ACCENT, 6.0);
            if l > was {
                p.spawn(text(format!("Up from {was}."), 15.0, ACCENT));
            }
            // What you got better at, the most first.
            let mut better: Vec<_> = last.better.iter().filter_map(|(key, n, up)| Some((Skill::ALL.into_iter().find(|s| s.key() == key)?, *n, *up))).collect();
            better.sort_by(|a, b| b.2.is_some().cmp(&a.2.is_some()).then(b.1.total_cmp(&a.1)));
            if !better.is_empty() {
                p.spawn((label("Practice", ACCENT), Node { margin: UiRect::top(px(12)), ..default() }));
            }
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(28), row_gap: px(8), ..default() }).with_children(|p| {
                for (s, n, up) in better.into_iter().take(10) {
                    p.spawn(Node { width: px(340), align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|r| {
                        if let Some(img) = crate::icons::skill(s.key()) {
                            r.spawn((ImageNode::new(img), Node { width: px(34), height: px(34), flex_shrink: 0.0, ..default() }));
                        }
                        r.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(4), ..default() }).with_children(|c| {
                            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                                r.spawn(text(s.name(), 14.0, INK));
                                r.spawn(match up {
                                    Some(rank) => text(format!("Up to rank {rank}"), 13.0, ACCENT),
                                    None => text(format!("+{n:.1}"), 13.0, DIM),
                                });
                            });
                            bar(c, raids.skills.progress(s), if up.is_some() { ACCENT } else { INK.with_alpha(0.7) }, 3.0);
                        });
                    });
                }
            });
        }, foot),
    }
}

fn bar(p: &mut ChildSpawnerCommands, k: f32, c: Color, high: f32) {
    p.spawn((Node { height: px(high), flex_shrink: 0.0, flex_grow: 1.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_child((Node { width: percent(k.clamp(0.0, 1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(c)));
}

fn health(root: &mut ChildSpawnerCommands, raids: &Raids, hide: &Hideout, inv: &Inventory, stash: &Grid, on: Page, down: f32) {
    let good = hide.good();
    let c = raids.cond.at(raids.now(), &good);
    sheet(root, 900.0, |p| {
        title(p, "HOW YOU ARE", 40.0, INK);
        let how = match (c.well(), c.wait(&good)) {
            (true, _) => "Nothing wrong with you.".to_string(),
            (_, Some(s)) => format!("Well again by yourself in {}. A better laboratory and a warm hideout make that quicker.", line_of(s as u64)),
            (_, None) => "Something's broken. That won't mend by itself: splint it, or have Mara see to it.".into(),
        };
        p.spawn(text(how, 15.0, DIM));
        if let Some(s) = &raids.said {
            p.spawn(text(s.clone(), 15.0, ACCENT));
        }
        p.spawn(Node { column_gap: px(40), ..default() }).with_children(|two| {
            two.spawn(Node { width: px(400), flex_direction: FlexDirection::Column, row_gap: px(8), ..default() }).with_children(|p| {
                let mut one = |name: &str, n: f32, of: f32, broken: bool, col: Option<Color>| {
                    p.spawn(Node { align_items: AlignItems::Center, column_gap: px(12), ..default() }).with_children(|r| {
                        cell(r, 90.0, name, 15.0, INK);
                        let k = n / of;
                        bar(r, k, col.unwrap_or(if k > 0.7 { GOOD } else if k > 0.35 { ACCENT } else { BAD }), 7.0);
                        cell(r, 90.0, if broken { "Broken".into() } else { format!("{n:.0}/{of:.0}") }, 14.0, if broken { BAD } else { DIM });
                    });
                };
                for (i, part) in Part::ALL.into_iter().enumerate() {
                    one(part.label(), c.hp[i], part.max(), c.broken[i], None);
                }
                one("Energy", c.energy, 100.0, false, Some(Color::srgb(0.86, 0.68, 0.32)));
                one("Hydration", c.water, 100.0, false, Some(Color::srgb(0.46, 0.68, 0.84)));
            });
            two.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(8), min_width: px(0), ..default() }).with_children(|p| {
                let bill = c.bill(raids.tally[0]);
                p.spawn(label("Mara", ACCENT));
                let money = have(ItemId::Cash, inv, stash);
                p.spawn(text(if c.well() { "She's nothing to do for you.".into() } else if bill == 0 { "She'll see to all of it for nothing, while you're new.".to_string() } else { format!("She'll see to all of it for {bill} notes. You have {money}.") }, 15.0, INK));
                p.spawn(Node::default()).with_children(|r| press(r, "HAVE IT SEEN TO", (!c.well() && bill <= money).then_some(Press::Between(Tap::Do(Affair::Treat)))));
                p.spawn(label("From your stash", ACCENT));
                let any: Vec<_> = stash.items.iter().map(|p| &p.item).filter(|i| c.wants(i)).collect();
                if any.is_empty() {
                    p.spawn(text("Nothing there that would help.", 15.0, DIM));
                }
                p.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), max_height: px(230), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                    for i in any {
                        row(p, |r| {
                            if let Some(img) = crate::icons::icon(i.id) {
                                r.spawn((ImageNode::new(img), Node { width: px(30), height: px(30), flex_shrink: 0.0, ..default() }));
                            }
                            let left = i.charge_left().map_or(String::new(), |(c, m)| format!("  {c}/{m}"));
                            r.spawn((text(format!("{}{left}", i.id.def().name), 15.0, INK), Node { flex_grow: 1.0, ..default() }));
                            press(r, "USE", Some(Press::Between(Tap::Do(Affair::Use(i.uid)))));
                        });
                    }
                });
            });
        });
    }, |p| {
        big_button(p, if matches!(on, Page::Went(_)) { "DONE" } else { "BACK" }, Btn::Between(Tap::Shut));
    });
}

pub(super) fn insurance(p: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, stash: &Grid) {
    let money = have(ItemId::Cash, inv, stash);
    let all = on_you(inv);
    {
        title(p, "INSURANCE", 40.0, INK);
        p.spawn(text("If you don't come back and nobody else carries it off, it's returned to you. It's for the one raid. What gets used up isn't covered, and nor are keys, blades and money.", 15.0, DIM));
        p.spawn(text(format!("You have {money} notes."), 15.0, ACCENT));
        for ins in &INSURERS {
            let (what, cost) = raids.cover.quote(ins.who, inv);
            row(p, |r| {
                cell(r, 110.0, PEOPLE[ins.who as usize].name, 18.0, INK);
                r.spawn((text(format!("Back in {} to {} hours, and kept for {} days", ins.takes.0, ins.takes.1, ins.keeps / 24), 15.0, DIM), Node { flex_grow: 1.0, ..default() }));
                if what.is_empty() {
                    r.spawn(text(if all.is_empty() { "Nothing to insure" } else { "All insured" }, 15.0, GOOD));
                } else {
                    r.spawn(text(format!("{} things, {cost} notes", what.len()), 15.0, INK));
                    press(r, "INSURE ALL", (cost <= money).then_some(Press::Between(Tap::Do(Affair::Insure(ins.who)))));
                }
            });
        }
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(8), max_height: px(300), overflow: Overflow::clip(), margin: UiRect::top(px(8)), ..default() }).with_children(|p| {
            for i in all {
                let on = raids.cover.covered(i.uid);
                p.spawn((
                    Node { width: px(96), height: px(64), padding: UiRect::all(px(4)), border: UiRect::bottom(px(2)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)),
                    BorderColor::all(if on { GOOD } else { Color::srgba(1.0, 1.0, 1.0, 0.15) }),
                ))
                .with_children(|c| {
                    if let Some(img) = crate::icons::icon(i.id) {
                        let d = i.id.def();
                        let k = (86.0 / d.w as f32).min(52.0 / d.h as f32);
                        c.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }));
                    }
                });
            }
        });
    }
}

fn parcels(root: &mut ChildSpawnerCommands, raids: &Raids, now: u64, down: f32) {
    sheet(root, 900.0, |p| {
        title(p, "WHAT'S COME BACK", 40.0, INK);
        if let Some(s) = &raids.said {
            p.spawn(text(s.clone(), 15.0, ACCENT));
        }
        if raids.cover.parcels.is_empty() {
            p.spawn(text("Nothing. What you insure and lose turns up here, if nobody else had it.", 15.0, DIM));
        }
        p.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(8), max_height: px(560), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
            for (n, b) in raids.cover.parcels.iter().enumerate() {
                let here = b.at <= now;
                row(p, |r| {
                    cell(r, 100.0, sender(b.who), 17.0, INK);
                    r.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, min_width: px(0), padding: UiRect::vertical(px(6)), ..default() }).with_children(|c| {
                        if here {
                            let names: Vec<&str> = b.items.iter().map(|i| i.id.def().name).collect();
                            c.spawn(text(names.join(", "), 14.0, INK));
                            c.spawn((Until(b.until, "Kept for you another "), Text::default(), fonts::regular(13.0), TextColor(DIM)));
                        } else {
                            c.spawn(text("Somebody's gone to look.", 14.0, DIM));
                            c.spawn((Until(b.at, "Back in "), Text::default(), fonts::regular(13.0), TextColor(DIM)));
                        }
                    });
                    press(r, "TAKE IT", here.then_some(Press::Between(Tap::Do(Affair::Claim(n as u8)))));
                });
            }
        });
    }, |p| big_button(p, "BACK", Btn::Between(Tap::Shut)));
}
