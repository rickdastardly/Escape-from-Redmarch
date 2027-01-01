//! The market's page: what's up, what you're after, and what of yours is up.

#![allow(deprecated)]

use super::{
    Ask, Raids, after, ask,
    flea::*,
    hideout::have,
    hideout_page::{Press, Until, press},
    market::{Deal, NUMERALS},
};
use crate::{
    desk::{self, GOOD, SHORT},
    fonts,
    inventory_ui::{CPX, Scroller, Scrolls, item_tile},
    items::{Grid, Inventory, Item, ItemId},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Screen, big_button},
    story::PEOPLE,
    trade,
};
use bevy::{
    ecs::system::EntityCommands,
    input::{ButtonState, keyboard::{Key, KeyboardInput}},
    prelude::*,
    text::LetterSpacing,
};

/// The page as you have it.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Stand {
    pub up: bool,
    pub find: Search,
    /// Looking at your own, to put something up: which, and for how much.
    selling: bool,
    pick: Option<(u32, u32)>,
    /// Part way through typing what you want for it.
    fresh: bool,
    /// Something of somebody's you've about settled on, and how many out of it.
    taking: Option<(u32, u16)>,
    /// When what's typed gets sent off, by the clock.
    due: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Open,
    Shut,
    /// All there is, or your list.
    Wished(bool),
    Shelf(Option<Shelf>),
    /// Just this.
    Only(Option<ItemId>),
    Whose(Whose),
    Sound,
    Sort(Sort),
    Turn(i16),
    Wish(ItemId),
    Selling(bool),
    Pick(u32),
    /// What you're asking, up or down by this much in a hundred.
    Ask(i8),
    Put,
    /// This one, or not after all; more of it or fewer; and that's it.
    Take(u32),
    More(i16),
    Buy,
    Pull(u32),
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids, scrolls: &mut Scrolls) {
    raids.said = None;
    let send = |f: Flea| if let Some(l) = line { ask(l, &Ask::Flea(f)) };
    let s = &mut raids.stand;
    // (Anything that changes what's shown starts at the top of it.)
    let look = |s: &mut Stand, scrolls: &mut Scrolls| {
        (s.find.page, s.taking, scrolls.0[5]) = (0, None, 0.0);
        send(Flea::Look(s.find.clone()));
    };
    match t {
        Tap::Open => {
            s.up = true;
            send(Flea::Look(s.find.clone()));
        }
        Tap::Shut => (s.up, s.selling, s.pick, s.taking) = (false, false, None, None),
        Tap::Wished(on) => {
            (s.find.wished, s.selling) = (on, false);
            (s.find.id, s.find.cat, scrolls.0[6]) = (None, None, 0.0);
            look(s, scrolls);
        }
        Tap::Shelf(c) => {
            (s.find.cat, s.find.id) = (if s.find.id.is_none() && s.find.cat == c { None } else { c }, None);
            look(s, scrolls);
        }
        Tap::Only(id) => {
            s.find.id = id;
            if let Some(id) = id {
                (s.find.cat, s.selling) = (Some(Shelf::of(id)), false);
            }
            look(s, scrolls);
        }
        Tap::Whose(w) => {
            s.find.whose = w;
            look(s, scrolls);
        }
        Tap::Sound => {
            s.find.sound ^= true;
            look(s, scrolls);
        }
        Tap::Sort(by) => {
            s.find.by = if (by, s.find.by) == (Sort::Cheap, Sort::Cheap) { Sort::Dear } else { by };
            look(s, scrolls);
        }
        Tap::Turn(n) => {
            (s.find.page, s.taking, scrolls.0[5]) = (s.find.page.saturating_add_signed(n), None, 0.0);
            send(Flea::Look(s.find.clone()));
        }
        Tap::Wish(id) => {
            // (Shown at once. The server says the same in a moment.)
            let w = &mut raids.flea.wish;
            match w.iter().position(|i| *i == id) {
                Some(n) => _ = w.remove(n),
                None => w.push(id),
            }
            send(Flea::Wish(id));
        }
        Tap::Selling(on) => (s.selling, s.pick, s.taking) = (on, None, None),
        Tap::Pick(uid) => {
            let v = raids.stash.iter().flat_map(|g| &g.items).find(|p| p.item.uid == uid).map(|p| worth(&p.item));
            (s.pick, s.fresh) = (v.map(|v| (uid, (v as f32 * 1.2).ceil() as u32)), true);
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
        Tap::Take(n) => {
            let all = raids.flea.lots.iter().find(|l| l.n == n).map_or(1, |l| l.item.count.max(1));
            s.taking = if s.taking.is_some_and(|t| t.0 == n) { None } else { Some((n, all)) };
        }
        Tap::More(by) => {
            if let Some((n, many)) = &mut s.taking {
                let all = raids.flea.lots.iter().find(|l| l.n == *n).map_or(1, |l| l.item.count.max(1));
                *many = many.saturating_add_signed(by).clamp(1, all);
            }
        }
        Tap::Buy => {
            let Some((n, many)) = s.taking.take() else { return };
            match raids.flea.lots.iter().find(|l| l.n == n) {
                // What's a trader's is bought from the trader.
                Some(Lot { stall: Some((who, _)), item, .. }) => {
                    if let Some(l) = line {
                        ask(l, &Ask::Deal(Deal::Buy(*who, item.id, 1)));
                    }
                    send(Flea::Look(s.find.clone()));
                }
                Some(_) => send(Flea::Buy(n, many)),
                None => {}
            }
        }
        Tap::Pull(n) => send(Flea::Pull(n)),
    }
}

/// What you type goes in the box, and is looked for once you've stopped.
pub fn typing(time: Res<Time<Real>>, line: Option<Res<Line>>, mut keys: MessageReader<KeyboardInput>, mut raids: ResMut<Raids>, mut menu: ResMut<Menu>) {
    if menu.screen != Screen::Online || !raids.stand.up {
        keys.clear();
        return;
    }
    if raids.stand.selling {
        // What you want for it, straight off the number keys.
        for k in keys.read().filter(|k| k.state == ButtonState::Pressed) {
            let fresh = raids.stand.fresh;
            let Some((_, p)) = &mut raids.stand.pick else { continue };
            *p = match &k.logical_key {
                Key::Character(c) => match c.parse::<u32>() {
                    Ok(d) if d < 10 => if fresh { d } else { (*p * 10 + d).min(9_999_999) },
                    _ => continue,
                },
                Key::Backspace => *p / 10,
                _ => continue,
            };
            raids.stand.fresh = false;
            menu.touch();
        }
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

/// Something you can press, whatever's on it.
fn tap(t: Tap) -> impl Bundle {
    (Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Flea(t)), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE))
}

fn on(t: Option<Tap>) -> Option<impl FnOnce(&mut EntityCommands)> {
    t.map(|t| move |e: &mut EntityCommands| _ = e.insert(tap(t)))
}

fn tab(p: &mut ChildSpawnerCommands, s: String, now: bool, t: Tap) {
    p.spawn((Node { border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if now { 0.08 } else { 0.02 })), BorderColor::all(if now { ACCENT } else { Color::NONE })))
        .with_children(|b| _ = b.spawn((tap(t), Node { padding: UiRect::axes(px(24), px(6)), border: UiRect::all(px(1)), ..default() })).with_child(desk::head(s, 19.0, if now { INK } else { DIM })));
}

fn chip(p: &mut ChildSpawnerCommands, s: &str, now: bool, t: Tap) {
    p.spawn((Node { border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if now { 0.10 } else { 0.02 })), BorderColor::all(if now { ACCENT.with_alpha(0.8) } else { Color::srgba(1.0, 1.0, 1.0, 0.08) })))
        .with_children(|b| _ = b.spawn((tap(t), Node { padding: UiRect::axes(px(12), px(4)), border: UiRect::all(px(1)), ..default() })).with_child(desk::head(s, 13.5, if now { INK } else { DIM })));
}

/// A thing's picture on its own colour, no bigger than this.
fn picture(p: &mut ChildSpawnerCommands, id: ItemId, w: f32, h: f32) {
    p.spawn((Node { width: px(w), height: px(h), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(id.tile_color().with_alpha(0.7)))).with_children(|c| {
        if let Some(img) = crate::icons::icon(id) {
            let d = id.def();
            let k = ((w - 4.0) / d.w as f32).min((h - 4.0) / d.h as f32);
            c.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }));
        }
    });
}

/// How wide each part of a line is: who, what, for how much, for how long, and what there is to press.
const COLS: [f32; 5] = [168.0, 0.0, 190.0, 120.0, 150.0];

fn col(n: usize, end: bool) -> Node {
    let wide = COLS[n] == 0.0;
    Node { width: if wide { auto() } else { px(COLS[n]) }, flex_grow: wide as u8 as f32, flex_basis: if wide { px(0) } else { auto() }, min_width: px(0), flex_shrink: 0.0, align_items: AlignItems::Center, column_gap: px(10), justify_content: if end { JustifyContent::FlexEnd } else { JustifyContent::FlexStart }, ..default() }
}

fn stars(n: u16) -> String {
    format!("{}.{:02}", n / 100, n % 100)
}

fn frame() -> impl Bundle {
    (
        Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.030, 0.034, 0.030, 0.93)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
    )
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, scrolls: &Scrolls) {
    let s = &raids.stand;
    let empty = Grid::new(10, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let money = have(ItemId::Cash, inv, stash);
    let level = after::level(raids.xp).0;
    root.spawn((Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(28), px(20)), row_gap: px(12), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.90)))).with_children(|page| {
        page.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn(Node { column_gap: px(28), align_items: AlignItems::End, ..default() }).with_children(|r| {
                r.spawn((Text::new("MARKET"), fonts::title(44.0), LetterSpacing::Px(4.0), TextColor(INK)));
                r.spawn(Node { column_gap: px(6), margin: UiRect::bottom(px(6)), ..default() }).with_children(|r| {
                    tab(r, "BROWSE".into(), !s.selling && !s.find.wished, Tap::Wished(false));
                    tab(r, format!("WISH LIST ({})", raids.flea.wish.len()), !s.selling && s.find.wished, Tap::Wished(true));
                    tab(r, format!("YOURS ({} OF {})", raids.flea.mine.len(), room(level)), s.selling, Tap::Selling(true));
                });
            });
            r.spawn(Node { column_gap: px(18), align_items: AlignItems::Center, margin: UiRect::bottom(px(6)), ..default() }).with_children(|r| {
                r.spawn(text(format!("Your rating {}", stars(raids.flea.stars)), 14.0, DIM));
                r.spawn(desk::head(format!("{money} NOTES"), 20.0, INK));
                press(r, "BACK", Some(Press::Flea(Tap::Shut)));
            });
        });
        if let Some(said) = &raids.said {
            page.spawn(text(said.clone(), 15.0, ACCENT));
        }
        if level < FROM {
            page.spawn(text(format!("They don't know you yet. It opens at level {FROM}, and you're {level}."), 17.0, INK));
            page.spawn(Node { flex_grow: 1.0, ..default() });
            page.spawn(Node::default()).with_children(|b| big_button(b, "BACK", Btn::Hide(Press::Flea(Tap::Shut))));
            return;
        }
        page.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(12), ..default() }).with_children(|p| {
            if s.selling {
                yours(p, raids, stash, money, level, scrolls);
            } else {
                shelves(p, raids, scrolls);
                offers(p, raids, stash, money, scrolls);
            }
        });
    });
}

/// Down the side: what to look for, and every sort of thing there is with how many are up.
fn shelves(p: &mut ChildSpawnerCommands, raids: &Raids, scrolls: &Scrolls) {
    let (s, tally) = (&raids.stand.find, &raids.flea.tally);
    p.spawn((Node { width: px(290), flex_shrink: 0.0, flex_direction: FlexDirection::Column, padding: UiRect::all(px(12)), row_gap: px(8), border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.030, 0.034, 0.030, 0.93)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|p| {
        p.spawn((Node { padding: UiRect::axes(px(12), px(8)), border: UiRect::bottom(px(2)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)), BorderColor::all(ACCENT)))
            .with_child(if s.name.is_empty() { text("Type to look for something", 15.0, DIM) } else { text(format!("{}|", s.name), 15.0, INK) });
        p.spawn((Scroller(6), ScrollPosition(Vec2::new(0.0, scrolls.0[6])), Node { flex_direction: FlexDirection::Column, row_gap: px(1), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
            let line = |p: &mut ChildSpawnerCommands, name: String, n: usize, now: bool, deep: bool, t: Tap| {
                p.spawn((tap(t), crate::menu::Rests::one(now), Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(8), flex_shrink: 0.0, padding: UiRect::new(px(if deep { 24.0 } else { 8.0 }), px(8), px(3), px(3)), border: UiRect::left(px(3)), ..default() })).with_children(|r| {
                    let c = if now { ACCENT } else if n == 0 { DIM.with_alpha(0.3) } else if deep { DIM } else { INK };
                    if deep { r.spawn(text(name, 13.5, c)) } else { r.spawn(desk::head(name.to_uppercase(), 17.0, c)) };
                    r.spawn(text(n.to_string(), 12.5, DIM));
                });
            };
            let many = |f: &dyn Fn(ItemId) -> bool| tally.iter().filter(|t| f(t.0)).map(|t| t.1 as usize).sum::<usize>();
            line(p, "Everything".into(), many(&|_| true), s.cat.is_none(), false, Tap::Shelf(None));
            for c in Shelf::ALL {
                line(p, c.name().into(), many(&|i| Shelf::of(i) == c), s.cat == Some(c) && s.id.is_none(), false, Tap::Shelf(Some(c)));
                if s.cat == Some(c) {
                    for (id, n) in tally.iter().filter(|t| Shelf::of(t.0) == c) {
                        line(p, id.def().name.into(), *n as usize, s.id == Some(*id), true, Tap::Only((s.id != Some(*id)).then_some(*id)));
                    }
                }
            }
        });
    });
}

/// What's up.
fn offers(p: &mut ChildSpawnerCommands, raids: &Raids, stash: &Grid, money: u32, scrolls: &Scrolls) {
    let (s, f) = (&raids.stand, &raids.flea);
    p.spawn(frame()).with_children(|p| {
        if let Some(id) = s.find.id {
            about(p, id, raids, stash);
        }
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                for (w, t) in [(Whose::Everybodys, "EVERYBODY"), (Whose::Peoples, "PEOPLE"), (Whose::Traders, "TRADERS")] {
                    chip(r, t, s.find.whose == w, Tap::Whose(w));
                }
                r.spawn(Node { width: px(10), ..default() });
                chip(r, "NOTHING WORN OUT", s.find.sound, Tap::Sound);
            });
            let pages = (f.of as usize).div_ceil(PAGE).max(1);
            r.spawn(Node { align_items: AlignItems::Center, column_gap: px(12), ..default() }).with_children(|r| {
                press(r, "BACK", (s.find.page > 0).then_some(Press::Flea(Tap::Turn(-1))));
                r.spawn(text(format!("{} of {pages}", s.find.page + 1), 14.0, DIM));
                press(r, "MORE", ((s.find.page as usize) + 1 < pages).then_some(Press::Flea(Tap::Turn(1))));
            });
        });
        // What each part of a line is, and by which of them they're in order.
        p.spawn((Node { column_gap: px(14), align_items: AlignItems::Center, flex_shrink: 0.0, padding: UiRect::axes(px(10), px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.05)))).with_children(|r| {
            let price = match s.find.by {
                Sort::Cheap => "PRICE, LEAST FIRST",
                Sort::Dear => "PRICE, MOST FIRST",
                _ => "PRICE",
            };
            for (n, (t, by)) in [("SELLER", Sort::Seller), ("THING", Sort::Name), (price, Sort::Cheap), ("ENDS IN", Sort::Ending)].into_iter().enumerate() {
                let now = s.find.by == by || (by, s.find.by) == (Sort::Cheap, Sort::Dear);
                r.spawn(col(n, n >= 2)).with_children(|c| _ = c.spawn((tap(Tap::Sort(by)), Node { padding: UiRect::axes(px(6), px(3)), border: UiRect::all(px(1)), ..default() })).with_child(desk::head(t, 13.5, if now { ACCENT } else { DIM })));
            }
            r.spawn(col(4, true));
        });
        p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, scrolls.0[5])), Node { flex_direction: FlexDirection::Column, row_gap: px(3), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
            if f.lots.is_empty() {
                p.spawn(text(if s.find.wished && f.wish.is_empty() { "There's nothing on your list. The star by a thing puts it on." } else { "Nobody has any." }, 15.0, DIM));
            }
            for l in &f.lots {
                let shy = l.stall.filter(|(who, rank)| raids.deals.trust(*who) < *rank as usize);
                let taking = s.taking.filter(|t| t.0 == l.n);
                let own = f.mine.iter().any(|m| m.n == l.n);
                p.spawn((Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if taking.is_some() { 0.07 } else { 0.022 })), BorderColor::all(if taking.is_some() { ACCENT.with_alpha(0.6) } else { Color::NONE }))).with_children(|b| {
                    b.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, min_height: px(50), padding: UiRect::horizontal(px(10)), ..default() }).with_children(|r| {
                        r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..col(0, false) }).with_children(|c| {
                            c.spawn((text(l.who.clone(), 14.5, if own { ACCENT } else { INK }), Node { max_height: px(20), overflow: Overflow::clip(), ..default() }));
                            c.spawn(text(if l.stall.is_some() { "Trader".into() } else { stars(l.stars) }, 12.0, DIM));
                        });
                        r.spawn(col(1, false)).with_children(|c| {
                            picture(c, l.item.id, 92.0, 42.0);
                            c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                                c.spawn(text(called(&l.item), 15.0, INK));
                                let state = condition(&l.item);
                                if !state.is_empty() {
                                    c.spawn(text(state, 12.0, DIM));
                                }
                            });
                        });
                        r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..col(2, true) }).with_children(|c| {
                            c.spawn(text(format!("{} notes", l.price), 15.5, if l.each() <= money { INK } else { SHORT }));
                            if l.item.count > 1 {
                                c.spawn(text(format!("{} each", l.each()), 12.0, DIM));
                            }
                        });
                        r.spawn(col(3, true)).with_child((Until(l.until, ""), Text::default(), fonts::regular(13.5), TextColor(DIM)));
                        r.spawn(col(4, true)).with_children(|c| {
                            star(c, l.item.id, &f.wish);
                            c.spawn(Node { min_width: px(112), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|c| match shy {
                                Some((_, rank)) => _ = c.spawn(text(format!("Loyalty {}", NUMERALS[(rank as usize - 1).min(3)]), 13.0, DIM)),
                                None if own => press(c, "TAKE DOWN", Some(Press::Flea(Tap::Pull(l.n)))),
                                None => press(c, if taking.is_some() { "NOT THAT" } else { "BUY" }, (l.each() <= money).then_some(Press::Flea(Tap::Take(l.n)))),
                            });
                        });
                    });
                    let Some((_, many)) = taking else { return };
                    let (all, cost) = (l.item.count.max(1), l.part(many));
                    b.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, justify_content: JustifyContent::FlexEnd, padding: UiRect::new(px(10), px(10), px(2), px(8)), ..default() }).with_children(|r| {
                        if all > 1 && l.stall.is_none() {
                            r.spawn((text("How many", 14.0, DIM), Node { margin: UiRect::right(px(6)), ..default() }));
                            desk::button(r, "1", false, on((many > 1).then_some(Tap::More(-999))));
                            desk::button(r, "-", false, on((many > 1).then_some(Tap::More(-1))));
                            r.spawn((Node { width: px(52), height: px(34), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)))).with_child(desk::head(many.to_string(), 18.0, INK));
                            desk::button(r, "+", false, on((many < all).then_some(Tap::More(1))));
                            desk::button(r, "ALL", false, on((many < all).then_some(Tap::More(999))));
                        }
                        r.spawn(Node { width: px(260), margin: UiRect::left(px(12)), ..default() }).with_children(|r| desk::button(r, format!("BUY FOR {cost}"), true, on((cost <= money).then_some(Tap::Buy))));
                    });
                });
            }
        });
    });
}

fn called(i: &Item) -> String {
    if i.count > 1 { format!("{} x{}", i.id.def().name, i.count) } else { i.id.def().name.into() }
}

fn condition(i: &Item) -> String {
    let mut s = if i.id.magazine().is_some() || i.id.is_armour() { format!("Condition {:.0}%", i.condition * 100.0) } else { i.charge_left().filter(|(c, m)| c < m).map_or(String::new(), |(c, m)| format!("{c} of {m} left")) };
    if !i.mods.is_empty() {
        s += &format!("  +{} parts", i.mods.len());
    }
    s
}

/// On your list, or on to it.
fn star(p: &mut ChildSpawnerCommands, id: ItemId, wish: &[ItemId]) {
    let had = wish.contains(&id);
    p.spawn((tap(Tap::Wish(id)), Node { width: px(30), height: px(30), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() })).with_child((
        Node { width: px(12), height: px(12), border: UiRect::all(px(2)), ..default() },
        UiTransform { rotation: Rot2::degrees(45.0), ..default() },
        BackgroundColor(if had { ACCENT } else { Color::NONE }),
        BorderColor::all(if had { ACCENT } else { DIM }),
    ));
}

/// The one thing you're looking at: what it is, what it goes for, and what a trader would give you.
fn about(p: &mut ChildSpawnerCommands, id: ItemId, raids: &Raids, stash: &Grid) {
    let (d, today) = (id.def(), super::market::day(raids.now()));
    let one = Item::new(id, 1);
    let best = super::market::STALLS.iter().map(|s| (trade::offer_for(s.who as usize, &one, raids.deals.off(s.who, 0), today), s.who)).max();
    p.spawn((Node { column_gap: px(16), align_items: AlignItems::Center, padding: UiRect::all(px(10)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.28)))).with_children(|r| {
        picture(r, id, 150.0, 78.0);
        r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|c| {
            c.spawn(desk::head(d.name.to_uppercase(), 22.0, INK));
            c.spawn(text(d.desc, 13.5, DIM));
        });
        r.spawn(Node { width: px(300), flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|c| {
            if let Some((_, n)) = raids.flea.usual.filter(|u| u.0 == id) {
                desk::line(c, "Goes for", format!("{n} notes"), INK);
            }
            if let Some((n, who)) = best.filter(|b| b.0 > 0) {
                desk::line(c, &format!("{} would give you", PEOPLE[who as usize].name), format!("{n}"), INK);
            }
            desk::line(c, "You have", stash.count(id).to_string(), INK);
        });
        star(r, id, &raids.flea.wish);
        press(r, "EVERYTHING", Some(Press::Flea(Tap::Only(None))));
    });
}

/// Yours: the stash to pick from, what you want for it, and what's up already.
fn yours(p: &mut ChildSpawnerCommands, raids: &Raids, stash: &Grid, money: u32, level: u32, scrolls: &Scrolls) {
    let (s, up) = (&raids.stand, raids.flea.mine.len());
    p.spawn((Node { width: px(stash.w as f32 * CPX + 30.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, padding: UiRect::all(px(12)), row_gap: px(8), border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.030, 0.034, 0.030, 0.93)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|p| {
        p.spawn(desk::head("YOUR STASH", 19.0, INK));
        p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, scrolls.0[5])), Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|l| {
            desk::squares(l, stash.w as usize, stash.h as usize).with_children(|g| {
                for i in &stash.items {
                    let (x, y, size) = (i.x as f32 * CPX, i.y as f32 * CPX, i.item.size());
                    item_tile(g, &i.item, x, y, None);
                    if may(&i.item, 1, &raids.found, 0, level).is_err() {
                        desk::veil(g, desk::over(x, y, size), 0.72, Color::NONE, None);
                        continue;
                    }
                    if s.pick.is_some_and(|p| p.0 == i.item.uid) {
                        desk::veil(g, desk::over(x, y, size), 0.0, ACCENT, None);
                    }
                    g.spawn((tap(Tap::Pick(i.item.uid)), desk::over(x, y, size)));
                }
            });
        });
        p.spawn(text("Only what you found in a raid and brought out.", 13.0, DIM));
    });
    p.spawn((Node { width: px(360), flex_shrink: 0.0, flex_direction: FlexDirection::Column, padding: UiRect::all(px(12)), row_gap: px(10), border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|p| {
        let Some((i, price)) = s.pick.and_then(|(uid, price)| stash.items.iter().map(|p| (&p.item, price)).find(|i| i.0.uid == uid)) else {
            desk::gap(p);
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), ..default() }).with_children(|c| {
                c.spawn(desk::head("NOTHING PICKED", 20.0, DIM));
                c.spawn((text("Pick something out of your stash to put it up.", 14.0, DIM), TextLayout::justify(Justify::Center), Node { max_width: px(270), ..default() }));
            });
            desk::gap(p);
            return;
        };
        desk::show(p, i);
        let (v, off) = (worth(i), raids.hide.at(raids.now()).good().fee);
        let (cost, ok) = (fee(v, price, off), may(i, price, &raids.found, up, level));
        if i.count > 1 {
            desk::line(p, "How many", i.count.to_string(), INK);
        }
        desk::line(p, "Worth about", format!("{v} notes"), INK);
        desk::gap(p);
        p.spawn(text("What you want for it. Type it, or:", 14.0, DIM));
        p.spawn(Node { column_gap: px(5), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            desk::button(r, "-10%", false, on(Some(Tap::Ask(-10))));
            desk::button(r, "-1%", false, on(Some(Tap::Ask(-1))));
            r.spawn((Node { flex_grow: 1.0, height: px(40), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)), BorderColor::all(ACCENT))).with_child(desk::head(price.to_string(), 24.0, INK));
            desk::button(r, "+1%", false, on(Some(Tap::Ask(1))));
            desk::button(r, "+10%", false, on(Some(Tap::Ask(10))));
        });
        desk::line(p, "To put it up", format!("{cost} notes"), if cost <= money { INK } else { SHORT });
        desk::line(p, "You'd be up by", format!("{} notes", price as i64 - cost as i64), if price > cost { GOOD } else { SHORT });
        if let Err(why) = &ok {
            p.spawn(text(why.clone(), 13.5, SHORT));
        }
        p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|r| desk::button(r, "PUT IT UP", true, on((ok.is_ok() && cost <= money).then_some(Tap::Put))));
    });
    p.spawn(frame()).with_children(|p| {
        p.spawn(desk::head("UP NOW", 19.0, INK));
        if up == 0 {
            p.spawn(text("Nothing. What's sold is paid for by parcel.", 14.0, DIM));
        }
        for l in &raids.flea.mine {
            p.spawn((Node { column_gap: px(12), align_items: AlignItems::Center, min_height: px(54), padding: UiRect::horizontal(px(8)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.025)))).with_children(|r| {
                picture(r, l.item.id, 72.0, 42.0);
                r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                    c.spawn(text(called(&l.item), 14.5, INK));
                    c.spawn((Until(l.until, "Up for another "), Text::default(), fonts::regular(12.5), TextColor(DIM)));
                });
                r.spawn(text(format!("{} notes", l.price), 14.5, INK));
                press(r, "TAKE DOWN", Some(Press::Flea(Tap::Pull(l.n))));
            });
        }
    });
}
