//! The market's page: what's up, what you're after, and what of yours is up.

#![allow(deprecated)]

use super::{Ask, Raids, after, ask, flea::*, hideout::have, hideout_page::{Press, Until, press}};
use crate::{
    fonts,
    inventory_ui::Scroller,
    items::{Grid, Inventory, Item, ItemId},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Screen, big_button},
};
use bevy::{input::{ButtonState, keyboard::{Key, KeyboardInput}}, prelude::*, text::LetterSpacing};

/// The page as you have it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Stand {
    pub up: bool,
    pub find: Search,
    /// Looking at your own, to put something up: which, and for how much.
    selling: bool,
    pick: Option<(u32, u32)>,
    /// When what's typed gets sent off, by the clock.
    due: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Open,
    Shut,
    Shelf(Option<Shelf>),
    Sort,
    Turn(i16),
    Selling(bool),
    Pick(u32),
    /// What you're asking, up or down by this much in a hundred.
    Ask(i8),
    Put,
    Buy(u32),
    Pull(u32),
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids) {
    raids.said = None;
    let send = |f: Flea| if let Some(l) = line { ask(l, &Ask::Flea(f)) };
    let s = &mut raids.stand;
    match t {
        Tap::Open => {
            s.up = true;
            send(Flea::Look(s.find.clone()));
        }
        Tap::Shut => (s.up, s.selling, s.pick) = (false, false, None),
        Tap::Shelf(c) => {
            (s.find.cat, s.find.page, s.selling) = (c, 0, false);
            send(Flea::Look(s.find.clone()));
        }
        Tap::Sort => {
            s.find.by = match s.find.by {
                Sort::Cheap => Sort::Dear,
                Sort::Dear => Sort::Ending,
                Sort::Ending => Sort::Cheap,
            };
            s.find.page = 0;
            send(Flea::Look(s.find.clone()));
        }
        Tap::Turn(n) => {
            s.find.page = s.find.page.saturating_add_signed(n);
            send(Flea::Look(s.find.clone()));
        }
        Tap::Selling(on) => (s.selling, s.pick) = (on, None),
        Tap::Pick(uid) => {
            let v = raids.stash.iter().flat_map(|g| &g.items).find(|p| p.item.uid == uid).map(|p| worth(&p.item));
            s.pick = v.map(|v| (uid, (v as f32 * 1.2).ceil() as u32));
        }
        Tap::Ask(n) => {
            if let Some((_, p)) = &mut s.pick {
                let by = (*p as f32 * n as f32 / 100.0).round();
                *p = (*p as f32 + if by == 0.0 { n.signum() as f32 } else { by }).max(1.0) as u32;
            }
        }
        Tap::Put => {
            if let Some((uid, p)) = s.pick.take() {
                send(Flea::Put(uid, p));
            }
        }
        Tap::Buy(n) => send(Flea::Buy(n)),
        Tap::Pull(n) => send(Flea::Pull(n)),
    }
}

/// What you type goes in the box, and is looked for once you've stopped.
pub fn typing(time: Res<Time<Real>>, line: Option<Res<Line>>, mut keys: MessageReader<KeyboardInput>, mut raids: ResMut<Raids>, mut menu: ResMut<Menu>) {
    if menu.screen != Screen::Online || !raids.stand.up || raids.stand.selling {
        keys.clear();
        return;
    }
    let mut any = false;
    for k in keys.read().filter(|k| k.state == ButtonState::Pressed) {
        let name = &raids.stand.find.name;
        let new = match &k.logical_key {
            Key::Character(c) if name.len() < 24 => format!("{name}{c}"),
            Key::Space if !name.is_empty() => format!("{name} "),
            Key::Backspace => {
                let mut n = name.clone();
                n.pop();
                n
            }
            _ => continue,
        };
        raids.stand.find.name = new;
        any = true;
    }
    let now = time.elapsed_secs();
    if any {
        raids.stand.find.page = 0;
        raids.stand.due = Some(now + 0.35);
        menu.touch();
    }
    if raids.stand.due.is_some_and(|d| now >= d) {
        raids.stand.due = None;
        if let Some(l) = line {
            ask(&l, &Ask::Flea(Flea::Look(raids.stand.find.clone())));
        }
    }
}

fn text(s: impl Into<String>, size: f32, c: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s.into()), fonts::regular(size), TextColor(c))
}

fn chip(p: &mut ChildSpawnerCommands, s: &str, on: bool, t: Tap) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        Btn::Hide(Press::Flea(t)),
        Node { padding: UiRect::axes(px(12), px(5)), border: UiRect::left(px(3)), ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_child((Text::new(s.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.2), TextColor(if on { ACCENT } else { INK })));
}

/// A thing, what it's called, and whatever goes to the right of it.
fn row(p: &mut ChildSpawnerCommands, i: &Item, note: impl Bundle, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((Node { align_items: AlignItems::Center, column_gap: px(12), min_height: px(44), flex_shrink: 0.0, padding: UiRect::horizontal(px(6)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.025)))).with_children(|r| {
        r.spawn(Node { width: px(84), height: px(38), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|c| {
            if let Some(img) = crate::icons::icon(i.id) {
                let d = i.id.def();
                let k = (80.0 / d.w as f32).min(36.0 / d.h as f32);
                c.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }));
            }
        });
        r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
            let mut name = if i.count > 1 { format!("{} x{}", i.id.def().name, i.count) } else { i.id.def().name.into() };
            if i.id.magazine().is_some() || i.id.is_armour() {
                name += &format!("  {:.0}%", i.condition * 100.0);
            }
            c.spawn(text(name, 15.0, INK));
            c.spawn(note);
        });
        f(r);
    });
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, down: f32) {
    let (s, now) = (&raids.stand, raids.now());
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let money = have(ItemId::Cash, inv, stash);
    let level = after::level(raids.xp).0;
    let tap = |t: Tap| Press::Flea(t);
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(64), px(40)), column_gap: px(28), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.84)))).with_children(|page| {
        page.spawn(Node { width: px(270), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|p| {
            p.spawn((Text::new("MARKET"), fonts::title(52.0), LetterSpacing::Px(5.0), TextColor(INK)));
            p.spawn((text(format!("You have {money} notes"), 16.0, ACCENT), Node { margin: UiRect::bottom(px(10)), ..default() }));
            chip(p, "Everything", s.find.cat.is_none() && !s.selling, Tap::Shelf(None));
            for c in Shelf::ALL {
                chip(p, c.name(), s.find.cat == Some(c) && !s.selling, Tap::Shelf(Some(c)));
            }
            p.spawn(Node { height: px(14), ..default() });
            chip(p, &format!("Yours ({} of {})", raids.flea.mine.len(), room(level)), s.selling, Tap::Selling(true));
            p.spawn(Node { flex_grow: 1.0, ..default() });
            big_button(p, "BACK", Btn::Hide(tap(Tap::Shut)));
        });
        page.spawn((
            Node { flex_grow: 1.0, min_width: px(0), max_width: px(1180), flex_direction: FlexDirection::Column, padding: UiRect::all(px(22)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.09)),
        ))
        .with_children(|p| {
            if let Some(said) = &raids.said {
                p.spawn(text(said.clone(), 15.0, ACCENT));
            }
            if level < FROM {
                p.spawn(text(format!("They don't know you yet. It opens at level {FROM}, and you're {level}."), 17.0, INK));
                return;
            }
            let list = |p: &mut ChildSpawnerCommands, f: &mut dyn FnMut(&mut ChildSpawnerCommands)| {
                p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(f);
            };
            if s.selling {
                let off = raids.hide.at(now).good().fee;
                if let Some((uid, price)) = s.pick
                    && let Some(i) = stash.items.iter().map(|p| &p.item).find(|i| i.uid == uid)
                {
                    let (v, cost) = (worth(i), fee(worth(i), price, off));
                    row(p, i, text(format!("Worth about {v}"), 13.0, DIM), |r| {
                        for (l, n) in [("-10%", -10), ("-1%", -1)] {
                            press(r, l, Some(tap(Tap::Ask(n))));
                        }
                        r.spawn((Text::new(price.to_string()), fonts::title(26.0), TextColor(INK)));
                        for (l, n) in [("+1%", 1), ("+10%", 10)] {
                            press(r, l, Some(tap(Tap::Ask(n))));
                        }
                        r.spawn(text(format!("{cost} to put up"), 14.0, if cost <= money { DIM } else { ACCENT }));
                        press(r, "PUT IT UP", (cost <= money).then_some(tap(Tap::Put)));
                    });
                }
                list(p, &mut |p| {
                    for l in &raids.flea.mine {
                        row(p, &l.item, (Until(l.until, "Up for another "), Text::default(), fonts::regular(13.0), TextColor(DIM)), |r| {
                            r.spawn(text(format!("{} notes", l.price), 15.0, INK));
                            press(r, "TAKE IT DOWN", Some(tap(Tap::Pull(l.n))));
                        });
                    }
                    for i in stash.items.iter().map(|p| &p.item) {
                        let ok = may(i, 1, &raids.found, raids.flea.mine.len(), level);
                        if i.id == ItemId::Cash {
                            continue;
                        }
                        row(p, i, text(ok.as_ref().err().cloned().unwrap_or_default(), 13.0, DIM), |r| press(r, "SELL", ok.is_ok().then_some(tap(Tap::Pick(i.uid)))));
                    }
                });
                return;
            }
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                r.spawn((Node { width: px(420), padding: UiRect::axes(px(12), px(8)), border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)), BorderColor::all(ACCENT)))
                    .with_child(if s.find.name.is_empty() { text("Type to look for something", 16.0, DIM) } else { text(format!("{}|", s.find.name), 16.0, INK) });
                let by = match s.find.by {
                    Sort::Cheap => "CHEAPEST FIRST",
                    Sort::Dear => "DEAREST FIRST",
                    Sort::Ending => "ENDING SOONEST",
                };
                press(r, by, Some(tap(Tap::Sort)));
            });
            list(p, &mut |p| {
                if raids.flea.lots.is_empty() {
                    p.spawn(text("Nobody has any.", 15.0, DIM));
                }
                for l in &raids.flea.lots {
                    row(p, &l.item, text(l.who.clone(), 13.0, DIM), |r| {
                        r.spawn((Node { width: px(150), ..default() }, (Until(l.until, "Ends in "), Text::default(), fonts::regular(13.0), TextColor(DIM))));
                        let each = if l.item.count > 1 { format!("  ({} each)", l.price / l.item.count as u32) } else { String::new() };
                        r.spawn(Node { width: px(190), justify_content: JustifyContent::FlexEnd, ..default() }).with_child(text(format!("{} notes{each}", l.price), 15.0, if l.price <= money { INK } else { DIM }));
                        press(r, "BUY", (l.price <= money && !raids.flea.mine.iter().any(|m| m.n == l.n)).then_some(tap(Tap::Buy(l.n))));
                    });
                }
            });
            let pages = (raids.flea.of as usize).div_ceil(PAGE).max(1);
            p.spawn(Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(20), flex_shrink: 0.0, ..default() }).with_children(|r| {
                press(r, "BACK", (s.find.page > 0).then_some(tap(Tap::Turn(-1))));
                r.spawn(text(format!("{} of {pages}", s.find.page + 1), 15.0, DIM));
                press(r, "MORE", ((s.find.page as usize) + 1 < pages).then_some(tap(Tap::Turn(1))));
            });
        });
    });
}
