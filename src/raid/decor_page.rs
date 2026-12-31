//! Doing the hideout up: a page down one side of the screen, so that you can see the room behind it
//! change. Walls, floors and lights, then furniture, then what goes on show.

#![allow(deprecated)]

use super::{
    Ask, Raids, after, ask,
    decor::{self, Change, Goes, Kind, Own, Side, looks},
    hideout::have,
    hideout_page::{Press, needs, press, row, rule, small},
};
use crate::{
    fonts,
    inventory_ui::Scroller,
    items::{Grid, Inventory},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, big_button},
};
use bevy::{prelude::*, text::LetterSpacing};

/// What it's open at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Side(Side),
    Kind(Kind),
    /// What's on one of the things you show things on.
    Show(u16),
}

/// The page as you have it: where, which room you're in, and which way round something comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Open {
    pub tab: Tab,
    pub room: u8,
    look: Option<(Own, u8)>,
}

impl Open {
    pub fn at(tab: Tab, room: u8) -> Self {
        Open { tab, room, look: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Shut,
    Tab(Tab),
    Do(Change),
    /// The next way one of them comes, or the one before.
    Turn(Own, i8),
    /// Take it with you, to put somewhere.
    Take(Own, u8),
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids, inv: &Inventory, scrolls: &mut crate::inventory_ui::Scrolls) {
    let Some(o) = &mut raids.doing_up else { return };
    match t {
        Tap::Shut => raids.doing_up = None,
        Tap::Tab(tab) => {
            if o.tab != tab {
                scrolls.0[5] = 0.0;
            }
            (o.tab, o.look) = (tab, None);
        }
        Tap::Turn(w, by) => {
            let n = w.is().looks as i16;
            let now = o.look.filter(|l| l.0 == w).map_or(0, |l| l.1) as i16;
            o.look = Some((w, (now + by as i16).rem_euclid(n) as u8));
        }
        Tap::Take(w, look) => (raids.doing_up, raids.carry) = (None, Some((w, look))),
        Tap::Do(c) => _ = raids.do_up(c, line, inv),
    }
}

impl Raids {
    /// Ask for something to be done to it, and do it here if there's no doubt that it will be.
    pub(super) fn do_up(&mut self, c: Change, line: Option<&Line>, inv: &Inventory) -> Result<(), String> {
        let got = self.look().state.got;
        let empty = Grid::new(1, 1);
        self.decor().may(c, &got, after::level(self.xp).0 as u8, inv, self.stash.as_ref().unwrap_or(&empty)).inspect_err(|e| self.said = Some(e.clone()))?;
        self.said = None;
        if let Some(l) = line {
            ask(l, &if self.place == super::guild::Where::Hall { Ask::Guild(super::guild::Do::Decorate(c)) } else { Ask::Decorate(c) });
        }
        // (What comes out of the stash or goes back in it is for the server.)
        if !matches!(c, Change::Show { .. } | Change::Take { .. }) || line.is_none() {
            let with = match c {
                Change::Show { uid, .. } => self.stash.as_mut().and_then(|g| g.items.iter().position(|p| p.item.uid == uid).map(|i| g.items.remove(i).item)),
                _ => None,
            };
            let back = match &mut self.circle.guild {
                Some(g) if self.place == super::guild::Where::Hall => g.decor.change(c, with),
                _ => self.hide.decor.change(c, with),
            };
            if let (Some(i), Some(g)) = (back, &mut self.stash) {
                g.insert(i);
            }
        }
        Ok(())
    }
}

fn tab(p: &mut ChildSpawnerCommands, name: &str, on: bool, t: Tab) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        Btn::Hide(Press::DoUp(Tap::Tab(t))),
        Node { padding: UiRect::axes(px(10), px(3)), border: UiRect::left(px(3)), ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_child((Text::new(name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(1.0), TextColor(if on { ACCENT } else { INK })));
}

fn head(p: &mut ChildSpawnerCommands, s: &str) {
    p.spawn((Text::new(s.to_uppercase()), fonts::bold(11.0), LetterSpacing::Px(1.5), TextColor(DIM), Node { margin: UiRect::new(px(13), px(0), px(10), px(2)), ..default() }));
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, on: Open, down: f32) {
    let decor = raids.decor();
    let got = raids.look().state.got;
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let level = after::level(raids.xp).0 as u8;
    root.spawn((
        Node { width: px(1180), height: percent(100), padding: UiRect::axes(px(48), px(30)), column_gap: px(22), ..default() },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.97), 0.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.94), 70.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.0), 100.0)])),
    ))
    .with_children(|page| {
        page.spawn(Node { width: px(210), flex_shrink: 0.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
            p.spawn((Text::new("DO IT UP"), fonts::title(40.0), LetterSpacing::Px(4.0), TextColor(INK)));
            head(p, decor.plan().names.get(on.room as usize).copied().unwrap_or("Main room"));
            for (s, name) in Side::ALL {
                tab(p, name, on.tab == Tab::Side(s), Tab::Side(s));
            }
            head(p, "Furniture");
            for (k, name) in Kind::ALL {
                tab(p, name, on.tab == Tab::Kind(k), Tab::Kind(k));
            }
            if let Tab::Show(id) = on.tab {
                head(p, "On this");
                tab(p, decor.things.iter().find(|t| t.id == id).map_or("Nothing", |t| t.what.is().name), true, on.tab);
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            press(p, "ALL STATIONS BACK", (!decor.moved.is_empty()).then_some(Press::DoUp(Tap::Do(Change::Tidy))));
            big_button(p, "BACK", Btn::Hide(Press::DoUp(Tap::Shut)));
        });
        page.spawn(Node { width: px(620), flex_direction: FlexDirection::Column, padding: UiRect::top(px(12)), row_gap: px(4), ..default() }).with_children(|p| {
            let said = raids.said.clone().unwrap_or_default();
            p.spawn(small(if said.is_empty() { format!("You're level {level}. What you've bought is yours to keep, and use again.") } else { said.clone() }, if said.is_empty() { DIM } else { ACCENT }));
            rule(p);
            p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(3), min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(|p| match on.tab {
                Tab::Side(side) => {
                    for (n, l) in looks(side).iter().enumerate() {
                        let c = Change::Paint { room: on.room, side, nth: n as u8 };
                        let now = decor.style[on.room as usize][side as usize] == n as u8;
                        let mine = decor.has(side, n as u8);
                        row(p, |r| {
                            swatch(r, side, n as u8);
                            r.spawn((small(l.name, if now { ACCENT } else { INK }), Node { width: px(170), flex_shrink: 0.0, ..default() }));
                            r.spawn(Node { flex_grow: 1.0, ..default() }).with_children(|r| {
                                if n == 0 {
                                    r.spawn(small("Gets better as you build", DIM));
                                } else if !mine && level < l.level {
                                    r.spawn(small(format!("Level {}", l.level), DIM));
                                } else if !mine {
                                    needs(r, l.needs, inv, stash, false);
                                }
                            });
                            if now {
                                r.spawn((small("ON", DIM), Node { margin: UiRect::right(px(16)), ..default() }));
                            } else {
                                press(r, if mine { "USE" } else { "BUY" }, decor.may(c, &got, level, inv, stash).is_ok().then_some(Press::DoUp(Tap::Do(c))));
                            }
                        });
                    }
                }
                Tab::Kind(kind) => {
                    for f in decor::FURNISHINGS.iter().filter(|f| f.kind == kind) {
                        let look = on.look.filter(|l| l.0 == f.id).map_or(0, |l| l.1);
                        let spare = decor.put_away(f.id);
                        let open = spare > 0 || level >= f.level;
                        let able = spare > 0 || f.needs.iter().all(|(id, n)| have(*id, inv, stash) >= *n as u32);
                        row(p, |r| {
                            r.spawn((small(f.name, if open { INK } else { DIM }), Node { width: px(178), flex_shrink: 0.0, ..default() }));
                            r.spawn(Node { flex_grow: 1.0, align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|r| {
                                if spare > 0 {
                                    r.spawn(small(format!("{spare} put away"), ACCENT));
                                } else if open {
                                    needs(r, f.needs, inv, stash, false);
                                } else {
                                    r.spawn(small(format!("Level {}", f.level), DIM));
                                }
                            });
                            if f.looks > 1 {
                                press(r, "<", Some(Press::DoUp(Tap::Turn(f.id, -1))));
                                r.spawn((small(format!("{}/{}", look + 1, f.looks), DIM), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }));
                                press(r, ">", Some(Press::DoUp(Tap::Turn(f.id, 1))));
                            }
                            press(r, "PUT OUT", (open && able).then_some(Press::DoUp(Tap::Take(f.id, look))));
                        });
                    }
                    let how = match kind {
                        Kind::Walls => "Point at a wall to hang it, as high as you like.",
                        Kind::Lights => "Lamps want power. Lanterns and candles don't.",
                        Kind::Show => "Put it up, then press the key at it to choose what goes on it.",
                        _ => "It goes wherever you point, once there's room for it.",
                    };
                    p.spawn((small(how, DIM), Node { margin: UiRect::top(px(8)), ..default() }));
                }
                Tab::Show(id) => {
                    let Some(t) = decor.things.iter().find(|t| t.id == id) else { return };
                    let Some((of, most)) = t.what.is().shows else { return };
                    for (slot, i) in &t.on {
                        let c = Change::Take { id, slot: *slot };
                        row(p, |r| {
                            super::hideout_page::picture(r, i.id, 1.0);
                            r.spawn((small(i.id.def().name, ACCENT), Node { flex_grow: 1.0, ..default() }));
                            press(r, "TAKE DOWN", Some(Press::DoUp(Tap::Do(c))));
                        });
                    }
                    p.spawn(small(format!("{} of {most} on it. From your stash:", t.on.len()), DIM));
                    let Some(slot) = (0..most).find(|s| !t.on.iter().any(|o| o.0 == *s)) else { return };
                    let mut any = false;
                    for i in stash.items.iter().map(|p| &p.item).filter(|i| of.takes(i)) {
                        any = true;
                        let c = Change::Show { id, slot, uid: i.uid };
                        row(p, |r| {
                            super::hideout_page::picture(r, i.id, 1.0);
                            r.spawn((small(i.id.def().name, INK), Node { flex_grow: 1.0, ..default() }));
                            press(r, "SHOW", decor.may(c, &got, level, inv, stash).is_ok().then_some(Press::DoUp(Tap::Do(c))));
                        });
                    }
                    if !any {
                        p.spawn(small("There's nothing in it that goes on here.", DIM));
                    }
                }
            });
        });
    });
    let _ = Goes::Down;
}

/// About what colour it is.
fn swatch(r: &mut ChildSpawnerCommands, side: Side, n: u8) {
    let c = |r: u8, g: u8, b: u8| Color::srgb_u8(r, g, b);
    let of = match (side, n) {
        (_, 0) => Color::NONE,
        (Side::Walls, n) => [c(214, 205, 180), c(140, 138, 132), c(176, 164, 146), c(140, 150, 122), c(190, 150, 84), c(120, 142, 158), c(196, 158, 138), c(226, 224, 214), c(128, 74, 58), c(168, 158, 138), c(104, 76, 52), c(150, 128, 92), c(158, 122, 104), c(104, 122, 92), c(120, 124, 126)][(n as usize - 1).min(14)],
        (Side::Lower, 1) => Color::NONE,
        (Side::Lower, n) => [c(44, 70, 54), c(92, 34, 30), c(88, 104, 116), c(204, 202, 192), c(126, 128, 124), c(112, 88, 62), c(120, 124, 126)][(n as usize - 2).min(6)],
        (Side::Floor, n) => [c(120, 118, 112), c(196, 192, 182), c(178, 142, 112), c(150, 150, 146), c(168, 132, 92), c(110, 78, 52), c(122, 100, 74), c(112, 116, 118)][(n as usize - 1).min(7)],
        (Side::Ceiling, n) => [c(132, 130, 124), c(226, 224, 214), c(208, 206, 198), c(120, 124, 126), c(104, 76, 52)][(n as usize - 1).min(4)],
        (Side::Light, n) => [c(255, 214, 158), c(236, 246, 255), c(255, 158, 64), c(255, 46, 30), c(86, 240, 110), c(90, 130, 255)][(n as usize - 1).min(5)],
    };
    r.spawn((Node { width: px(26), height: px(26), border: UiRect::all(px(1)), flex_shrink: 0.0, ..default() }, BackgroundColor(of), BorderColor::all(DIM.with_alpha(0.5))));
}
