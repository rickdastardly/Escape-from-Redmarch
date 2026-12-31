//! The trading screen: what they have on the left, what you have on the right, and between the two
//! the deal you're putting together. It's the same one in the story (trade.rs) and online
//! (raid/market.rs). They say what's there and what it costs, and do the deal; this draws it, and
//! keeps track of what's been picked.

use crate::{
    fonts,
    inventory_ui::{CPX, Scroller, Scrolls, item_tile},
    items::{Category, Grid, Item, ItemId, Rarity},
    menu::{ACCENT, DIM, INK},
};
use bevy::{ecs::system::EntityCommands, prelude::*, text::LetterSpacing};
use std::sync::RwLock;

/// How many squares across their side is.
const WIDE: usize = 10;
/// And the table between you, with what you're selling on it.
const TABLE: usize = 6;
pub const SHORT: Color = Color::srgb(0.83, 0.42, 0.33);
pub const GOOD: Color = Color::srgb(0.56, 0.72, 0.45);
/// Written on something bright.
const INKED: Color = Color::srgb(0.06, 0.05, 0.03);

/// What you're after, and marked wherever it turns up: what's on your list at the market (true), and
/// what your next bits of building want.
static AFTER: RwLock<Vec<(ItemId, bool)>> = RwLock::new(Vec::new());

pub fn after(all: Vec<(ItemId, bool)>) {
    if let Ok(mut a) = AFTER.write() {
        *a = all;
    }
}

/// The mark for something you're after, in the corner of its tile.
pub fn marked(p: &mut ChildSpawnerCommands, id: ItemId) {
    let Some(listed) = AFTER.read().ok().and_then(|a| a.iter().find(|a| a.0 == id).map(|a| a.1)) else { return };
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(5), top: px(5), width: px(8), height: px(8), border: UiRect::all(px(1)), ..default() },
        UiTransform { rotation: Rot2::degrees(45.0), ..default() },
        BackgroundColor(if listed { ACCENT } else { Color::srgb(0.38, 0.68, 0.72) }),
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.8)),
        Pickable::IGNORE,
    ));
}

/// What one lot of something costs.
#[derive(Clone, Debug, PartialEq)]
pub enum Cost {
    Notes(u32),
    Things(Vec<(ItemId, u16)>),
}

/// Something of theirs, as many of it as come at once.
#[derive(Clone, Debug)]
pub struct Ware {
    pub item: Item,
    pub cost: Cost,
    /// How many lots there still are.
    pub left: u16,
    /// Why they won't let you have it yet: in a word, and what'd change their mind.
    pub shut: Option<(String, String)>,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    /// Only show this sort of thing.
    Only(Option<Category>),
    Ware(u16),
    /// This thing of yours, on or off the table.
    Mine(u32),
    More(i16),
    Selling(bool),
    Load,
    Clear,
    Go,
}

/// What's come of it: so many lots of one of theirs, or these of yours.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Buy(usize, u16),
    Sell(Vec<u32>),
}

/// The deal so far.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Desk {
    pub selling: bool,
    pub pick: Option<u16>,
    many: u16,
    out: Vec<u32>,
    pub only: Option<Category>,
}

/// Both sides of it.
pub struct View<'a> {
    pub name: &'a str,
    pub wares: &'a [Ware],
    /// Yours, a grid at a time.
    pub mine: &'a [(String, &'a Grid)],
    pub have: &'a dyn Fn(ItemId) -> u32,
    /// What they'd give you for something.
    pub worth: &'a dyn Fn(&Item) -> u32,
    pub said: &'a str,
    /// What can go on the table all at once: a truck load.
    pub load: &'a [u32],
}

impl View<'_> {
    /// How many lots of it you could have.
    fn most(&self, w: &Ware) -> u16 {
        let can = match &w.cost {
            Cost::Notes(n) => (self.have)(ItemId::Cash) / (*n).max(1),
            Cost::Things(all) => all.iter().map(|(id, n)| (self.have)(*id) / (*n).max(1) as u32).min().unwrap_or(0),
        };
        if w.shut.is_some() { 0 } else { can.min(w.left as u32) as u16 }
    }

    fn all(&self) -> impl Iterator<Item = &Item> {
        self.mine.iter().flat_map(|(_, g)| g.items.iter()).map(|p| &p.item)
    }

    fn find(&self, uid: u32) -> Option<&Item> {
        self.all().find(|i| i.uid == uid)
    }
}

impl Desk {
    pub fn tap(&mut self, t: Tap, v: &View) -> Option<Done> {
        // (Something may have gone since it was put there.)
        self.out.retain(|u| v.find(*u).is_some());
        let picked = self.pick.and_then(|n| v.wares.get(n as usize));
        match t {
            Tap::Only(c) => self.only = c,
            Tap::Selling(on) => self.selling = on,
            Tap::Ware(n) => (self.selling, self.pick, self.many) = (false, Some(n), 1),
            Tap::Mine(uid) => {
                self.selling = true;
                if let Some(n) = self.out.iter().position(|u| *u == uid) {
                    self.out.remove(n);
                } else if v.find(uid).is_some_and(|i| i.id != ItemId::Cash && (v.worth)(i) > 0) {
                    self.out.push(uid);
                }
            }
            Tap::More(by) => self.many = (self.many as i32 + by as i32).clamp(1, picked.map_or(1, |w| v.most(w).max(1)) as i32) as u16,
            Tap::Load => {
                self.selling = true;
                let more: Vec<u32> = v.load.iter().copied().filter(|u| !self.out.contains(u) && v.find(*u).is_some_and(|i| (v.worth)(i) > 0)).collect();
                self.out.extend(more);
            }
            Tap::Clear => self.out.clear(),
            Tap::Go if self.selling => {
                let all = std::mem::take(&mut self.out);
                return (!all.is_empty()).then_some(Done::Sell(all));
            }
            Tap::Go => {
                let most = v.most(picked?);
                return (most > 0).then(|| Done::Buy(self.pick.unwrap_or(0) as usize, std::mem::replace(&mut self.many, 1).clamp(1, most)));
            }
        }
        None
    }
}

/// Where everything goes on so many squares across, each as high up as there's room for it, and how
/// many rows that comes to.
fn pack(all: impl Iterator<Item = (u8, u8)>, wide: usize) -> (Vec<(usize, usize)>, usize) {
    let mut rows: Vec<u32> = Vec::new();
    let at = all
        .map(|(w, h)| {
            let (w, h) = ((w as usize).min(wide), h as usize);
            let bits = (1u32 << w) - 1;
            let spot = (0..).flat_map(|y| (0..=wide - w).map(move |x| (x, y))).find(|(x, y)| (*y..y + h).all(|r| rows.get(r).is_none_or(|row| row & (bits << x) == 0)));
            let (x, y) = spot.unwrap_or_default();
            rows.resize(rows.len().max(y + h), 0);
            rows[y..y + h].iter_mut().for_each(|r| *r |= bits << x);
            (x, y)
        })
        .collect();
    (at, rows.len())
}

/// The order they lay it out in: what you can have, by what sort of thing it is, the big things first.
fn laid_out(wares: &[Ware], only: Option<Category>) -> Vec<usize> {
    let mut all: Vec<usize> = (0..wares.len()).filter(|n| only.is_none_or(|c| wares[*n].item.id.def().cat == c)).collect();
    all.sort_by_key(|n| {
        let (w, d) = (&wares[*n], wares[*n].item.id.def());
        let rank = match d.cat {
            Category::Weapon => 0,
            Category::Magazine => 1,
            Category::Ammo => 2,
            Category::Part => 3,
            _ => 4,
        };
        (w.shut.is_some(), rank, std::cmp::Reverse(d.w as u16 * d.h as u16), std::cmp::Reverse(d.w), *n)
    });
    all
}

/// What a button does is up to whoever's drawing it.
pub type Hook<'a> = &'a dyn Fn(&mut EntityCommands, Tap);

pub fn text(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s), fonts::regular(size), TextColor(c), Pickable::IGNORE)
}

pub fn head(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s), fonts::with(&fonts::TITLE_MEDIUM, size), LetterSpacing::Px(1.5), TextColor(c), Pickable::IGNORE)
}

pub fn over(x: f32, y: f32, (w, h): (u8, u8)) -> Node {
    Node { position_type: PositionType::Absolute, left: px(x + 1.0), top: px(y + 1.0), width: px(w as f32 * CPX - 4.0), height: px(h as f32 * CPX - 4.0), border: UiRect::all(px(2)), ..default() }
}

/// Squares, ruled across and down.
pub fn squares<'a>(p: &'a mut ChildSpawnerCommands, wide: usize, high: usize) -> EntityCommands<'a> {
    let (w, h) = (wide as f32 * CPX, high as f32 * CPX);
    let mut e = p.spawn((Node { width: px(w), height: px(h), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.30))));
    e.with_children(|g| {
        let line = |l: f32, t: f32, w: f32, h: f32| (Node { position_type: PositionType::Absolute, left: px(l), top: px(t), width: px(w), height: px(h), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.045)), Pickable::IGNORE);
        for x in 0..=wide {
            g.spawn(line((x as f32 * CPX - 1.0).max(0.0), 0.0, 1.0, h));
        }
        for y in 0..=high {
            g.spawn(line(0.0, (y as f32 * CPX - 1.0).max(0.0), w, 1.0));
        }
    });
    e
}

/// Something laid over a thing: why you can't have it, or that it's been picked.
pub fn veil(g: &mut ChildSpawnerCommands, at: Node, dark: f32, edge: Color, mark: Option<(&str, Color)>) {
    g.spawn((Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..at }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, dark)), BorderColor::all(edge), Pickable::IGNORE)).with_children(|v| {
        if let Some((s, c)) = mark {
            v.spawn((head(s, 14.0, c), TextLayout::default().with_no_wrap(), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }));
        }
    });
}

/// A side of it, with something to scroll.
fn side(p: &mut ChildSpawnerCommands, title: String, note: String, wide: usize, (id, scrolls): (usize, &Scrolls), top: impl FnOnce(&mut ChildSpawnerCommands), body: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        Node { width: px(wide as f32 * CPX + 30.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, padding: UiRect::new(px(12), px(12), px(10), px(12)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.030, 0.034, 0.030, 0.93)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
    ))
    .with_children(|p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, min_height: px(24), ..default() }).with_children(|r| {
            r.spawn(head(title, 19.0, INK));
            r.spawn(text(note, 13.0, DIM));
        });
        top(p);
        p.spawn((Scroller(id), ScrollPosition(Vec2::new(0.0, scrolls.0[id])), Node { flex_direction: FlexDirection::Column, row_gap: px(8), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(body);
    });
}

/// A button you can't miss, or the ghost of one.
pub fn button(p: &mut ChildSpawnerCommands, label: impl Into<String>, loud: bool, go: Option<impl FnOnce(&mut EntityCommands)>) {
    let (back, edge, ink) = match (go.is_some(), loud) {
        (true, true) => (ACCENT.with_alpha(0.92), ACCENT, INKED),
        (true, false) => (Color::srgba(1.0, 1.0, 1.0, 0.05), Color::srgba(1.0, 1.0, 1.0, 0.16), INK),
        _ => (Color::srgba(1.0, 1.0, 1.0, 0.02), Color::srgba(1.0, 1.0, 1.0, 0.05), DIM.with_alpha(0.45)),
    };
    p.spawn((Node { flex_grow: if loud { 1.0 } else { 0.0 }, min_width: px(36), height: px(if loud { 46.0 } else { 34.0 }), border: UiRect::all(px(1)), ..default() }, BackgroundColor(back), BorderColor::all(edge))).with_children(|b| {
        let mut e = b.spawn(Node { width: percent(100), height: percent(100), padding: UiRect::horizontal(px(12)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() });
        if let Some(go) = go {
            go(&mut e);
        }
        e.with_child((head(label, if loud { 21.0 } else { 16.0 }, ink), TextLayout::default().with_no_wrap()));
    });
}

/// The three of them, side by side. `ids` are which scrollers they have.
pub fn draw(p: &mut ChildSpawnerCommands, v: &View, desk: &Desk, scrolls: &Scrolls, ids: [usize; 2], hook: Hook) {
    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(12), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
        theirs(p, v, desk, (ids[0], scrolls), hook);
        p.spawn((
            Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(TABLE as f32 * CPX + 26.0), flex_direction: FlexDirection::Column, padding: UiRect::all(px(12)), row_gap: px(10), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
        ))
        .with_children(|p| {
            p.spawn(Node { column_gap: px(6), flex_shrink: 0.0, ..default() }).with_children(|r| {
                for (on, t) in [(false, "BUY"), (true, "SELL")] {
                    let now = on == desk.selling;
                    r.spawn((Node { flex_grow: 1.0, height: px(36), border: UiRect::bottom(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if now { 0.08 } else { 0.02 })), BorderColor::all(if now { ACCENT } else { Color::NONE }))).with_children(|b| {
                        let mut e = b.spawn(Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() });
                        hook(&mut e, Tap::Selling(on));
                        e.with_child(head(t, 19.0, if now { INK } else { DIM }));
                    });
                }
            });
            if desk.selling { sale(p, v, desk, hook) } else { purchase(p, v, desk, hook) }
        });
        yours(p, v, desk, (ids[1], scrolls), hook);
    });
}

fn theirs(p: &mut ChildSpawnerCommands, v: &View, desk: &Desk, at: (usize, &Scrolls), hook: Hook) {
    let filters = |p: &mut ChildSpawnerCommands| {
        let mut cats: Vec<Category> = Vec::new();
        for w in v.wares {
            let c = w.item.id.def().cat;
            if !cats.contains(&c) {
                cats.push(c);
            }
        }
        if cats.len() < 2 {
            return;
        }
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(4), row_gap: px(4), flex_shrink: 0.0, ..default() }).with_children(|r| {
            for c in std::iter::once(None).chain(cats.into_iter().map(Some)) {
                let on = desk.only == c;
                r.spawn((Node { border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if on { 0.10 } else { 0.02 })), BorderColor::all(if on { ACCENT.with_alpha(0.8) } else { Color::srgba(1.0, 1.0, 1.0, 0.08) }))).with_children(|b| {
                    let mut e = b.spawn(Node { padding: UiRect::axes(px(9), px(3)), border: UiRect::all(px(1)), ..default() });
                    hook(&mut e, Tap::Only(c));
                    e.with_child(head(c.map_or("ALL".into(), |c| crate::market::called(c).to_uppercase()), 13.0, if on { INK } else { DIM }));
                });
            }
        });
    };
    side(p, format!("{} HAS", v.name.to_uppercase()), v.said.into(), WIDE, at, filters, |l| {
        let order = laid_out(v.wares, desk.only);
        let (spots, high) = pack(order.iter().map(|n| v.wares[*n].item.size()), WIDE);
        squares(l, WIDE, high.max(12)).with_children(|g| {
            for (n, (x, y)) in order.into_iter().zip(spots) {
                let (w, x, y) = (&v.wares[n], x as f32 * CPX, y as f32 * CPX);
                let size = w.item.size();
                item_tile(g, &w.item, x, y, None);
                match &w.shut {
                    Some((why, _)) => veil(g, over(x, y, size), 0.72, Color::NONE, Some((why, DIM))),
                    None if w.left == 0 => veil(g, over(x, y, size), 0.72, Color::NONE, Some(("OUT", DIM))),
                    None => {
                        // What it costs, across the foot of it.
                        let (s, c) = match &w.cost {
                            Cost::Notes(n) => (n.to_string(), if v.most(w) > 0 { INK } else { SHORT }),
                            Cost::Things(_) => ("SWAP".into(), if v.most(w) > 0 { GOOD } else { SHORT }),
                        };
                        g.spawn((Node { position_type: PositionType::Absolute, left: px(x + 3.0), top: px(y + size.1 as f32 * CPX - if size.0 == 1 && w.item.count > 1 { 32.0 } else { 18.0 }), padding: UiRect::horizontal(px(2)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.72)), Pickable::IGNORE)).with_child((text(s, 10.5, c), TextLayout::default().with_no_wrap()));
                    }
                }
                if !desk.selling && desk.pick == Some(n as u16) {
                    veil(g, over(x, y, size), 0.0, ACCENT, None);
                }
                hook(&mut g.spawn(over(x, y, size)), Tap::Ware(n as u16));
            }
        });
    });
}

fn yours(p: &mut ChildSpawnerCommands, v: &View, desk: &Desk, at: (usize, &Scrolls), hook: Hook) {
    let wide = v.mine.iter().map(|(_, g)| g.w as usize).max().unwrap_or(WIDE).max(WIDE);
    let notes = format!("{} notes", (v.have)(ItemId::Cash));
    side(p, "YOURS".into(), notes, wide, at, |_| {}, |l| {
        for (name, grid) in v.mine {
            if v.mine.len() > 1 {
                l.spawn(head(name.to_uppercase(), 14.0, DIM));
            }
            squares(l, grid.w as usize, grid.h as usize).with_children(|g| {
                for i in &grid.items {
                    let (x, y, size) = (i.x as f32 * CPX, i.y as f32 * CPX, i.item.size());
                    item_tile(g, &i.item, x, y, None);
                    if i.item.id == ItemId::Cash {
                        continue;
                    }
                    if desk.out.contains(&i.item.uid) {
                        veil(g, over(x, y, size), 0.78, ACCENT.with_alpha(0.8), Some(("SELL", ACCENT)));
                    } else if desk.selling && (v.worth)(&i.item) == 0 {
                        veil(g, over(x, y, size), 0.72, Color::NONE, None);
                        continue;
                    }
                    hook(&mut g.spawn(over(x, y, size)), Tap::Mine(i.item.uid));
                }
            });
        }
    });
}

/// Something, big, with its name and what it is.
pub fn show(p: &mut ChildSpawnerCommands, i: &Item) {
    let d = i.id.def();
    p.spawn((Node { width: percent(100), height: px(158), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() }, BackgroundColor(i.id.tile_color().mix(&Color::srgb(0.03, 0.032, 0.03), 0.62)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.07)))).with_children(|b| {
        if let Some(img) = crate::icons::icon(i.id) {
            let k = (290.0 / d.w as f32).min(140.0 / d.h as f32).min(120.0);
            b.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
        }
    });
    p.spawn(head(d.name.to_uppercase(), 23.0, if i.id.rarity() == Rarity::Rare { ACCENT } else { INK }));
    p.spawn((text(d.desc, 13.5, DIM), Node { max_width: px(370), ..default() }));
}

pub fn gap(p: &mut ChildSpawnerCommands) {
    p.spawn(Node { flex_grow: 1.0, ..default() });
}

pub fn line(p: &mut ChildSpawnerCommands, what: &str, s: String, c: Color) {
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|r| {
        r.spawn(text(what, 14.0, DIM));
        r.spawn(text(s, 15.0, c));
    });
}

fn purchase(p: &mut ChildSpawnerCommands, v: &View, desk: &Desk, hook: Hook) {
    let Some(w) = desk.pick.and_then(|n| v.wares.get(n as usize)) else {
        gap(p);
        p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), ..default() }).with_children(|c| {
            c.spawn(head("NOTHING PICKED", 20.0, DIM));
            c.spawn((text("Pick something of theirs to buy it, or something of yours to sell it.", 14.0, DIM), TextLayout::justify(Justify::Center), Node { max_width: px(270), ..default() }));
        });
        gap(p);
        return;
    };
    show(p, &w.item);
    let (most, lot) = (v.most(w), w.item.count.max(1));
    let many = desk.many.clamp(1, most.max(1));
    if lot > 1 {
        line(p, "Come in", format!("{lot}s"), INK);
    }
    match &w.shut {
        Some((_, when)) => line(p, "They'll sell you it", when.clone(), SHORT),
        None => line(p, "Left today", w.left.to_string(), if w.left > 0 { INK } else { SHORT }),
    }
    gap(p);
    p.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
        r.spawn((text("How many", 14.0, DIM), Node { flex_grow: 1.0, ..default() }));
        button(r, "-", false, (many > 1).then_some(Tap::More(-1)).map(|t| move |e: &mut EntityCommands| hook(e, t)));
        r.spawn((Node { width: px(52), height: px(34), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)))).with_child(head((many as u32 * lot as u32).to_string(), 18.0, INK));
        button(r, "+", false, (many < most).then_some(Tap::More(1)).map(|t| move |e: &mut EntityCommands| hook(e, t)));
        button(r, "MAX", false, (many < most).then_some(Tap::More(999)).map(|t| move |e: &mut EntityCommands| hook(e, t)));
    });
    match &w.cost {
        Cost::Notes(n) => {
            let all = n * many as u32;
            line(p, "You give", format!("{all} notes"), if (v.have)(ItemId::Cash) >= all { INK } else { SHORT });
        }
        Cost::Things(all) => {
            p.spawn(text("You give", 14.0, DIM));
            for (id, n) in all {
                let (n, got) = (*n as u32 * many as u32, (v.have)(*id));
                p.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), flex_shrink: 0.0, ..default() }).with_children(|r| {
                    if let Some(img) = crate::icons::icon(*id) {
                        let d = id.def();
                        let k = 30.0 / d.w.max(d.h) as f32;
                        r.spawn(Node { width: px(32), height: px(32), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_child((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
                    }
                    r.spawn((text(id.def().name, 14.0, INK), Node { flex_grow: 1.0, ..default() }));
                    r.spawn(text(format!("{}/{n}", got.min(9999)), 14.0, if got >= n { GOOD } else { SHORT }));
                });
            }
        }
    }
    let label = if matches!(w.cost, Cost::Notes(_)) { "BUY" } else { "SWAP" };
    p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|r| button(r, label, true, (most > 0).then_some(Tap::Go).map(|t| move |e: &mut EntityCommands| hook(e, t))));
}

fn sale(p: &mut ChildSpawnerCommands, v: &View, desk: &Desk, hook: Hook) {
    let out: Vec<&Item> = desk.out.iter().filter_map(|u| v.find(*u)).collect();
    p.spawn(text(if out.is_empty() { "Pick what you'd like rid of from your side." } else { "Press something to take it back." }, 13.0, DIM));
    let (spots, high) = pack(out.iter().map(|i| i.size()), TABLE);
    p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), justify_content: JustifyContent::Center, overflow: Overflow::clip(), ..default() }).with_children(|p| {
        squares(p, TABLE, high.max(10)).with_children(|g| {
            for (i, (x, y)) in out.iter().zip(spots) {
                let (x, y) = (x as f32 * CPX, y as f32 * CPX);
                item_tile(g, i, x, y, None);
                hook(&mut g.spawn(over(x, y, i.size())), Tap::Mine(i.uid));
            }
        });
    });
    let all: u32 = out.iter().map(|i| (v.worth)(i)).sum();
    line(p, if out.len() == 1 { "1 thing" } else { "On the table" }, if out.len() == 1 { String::new() } else { format!("{} things", out.len()) }, INK);
    line(p, "You get", format!("{all} notes"), if all > 0 { GOOD } else { DIM });
    p.spawn(Node { flex_shrink: 0.0, column_gap: px(8), align_items: AlignItems::Center, ..default() }).with_children(|r| {
        button(r, "CLEAR", false, (!out.is_empty()).then_some(Tap::Clear).map(|t| move |e: &mut EntityCommands| hook(e, t)));
        if !v.load.is_empty() {
            button(r, "THE LOAD", false, v.load.iter().any(|u| !desk.out.contains(u)).then_some(Tap::Load).map(|t| move |e: &mut EntityCommands| hook(e, t)));
        }
        button(r, "SELL", true, (!out.is_empty()).then_some(Tap::Go).map(|t| move |e: &mut EntityCommands| hook(e, t)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ItemId::*;

    fn ware(id: ItemId, n: u16, cost: Cost, left: u16) -> Ware {
        Ware { item: Item::new(id, n), cost, left, shut: None }
    }

    #[test]
    fn nothing_lies_on_top_of_anything() {
        let sizes = [(4u8, 2u8), (1, 1), (2, 2), (5, 2), (1, 2), (3, 1), (10, 1), (2, 3), (1, 1)];
        let (at, high) = pack(sizes.into_iter(), 10);
        let mut used = std::collections::HashSet::new();
        for ((w, h), (x, y)) in sizes.iter().zip(&at) {
            assert!(x + *w as usize <= 10 && y + *h as usize <= high);
            for i in 0..*w as usize {
                for j in 0..*h as usize {
                    assert!(used.insert((x + i, y + j)));
                }
            }
        }
        assert_eq!(pack(std::iter::empty(), 10).1, 0);
    }

    #[test]
    fn you_buy_what_you_can_pay_for_and_sell_what_they_want() {
        let mut g = Grid::new(10, 6);
        for i in [Item::new(Cash, 100), Item::new(Bandage, 1), Item::new(Nails, 9)] {
            g.insert(i);
        }
        let uid = |id| g.items.iter().find(|p| p.item.id == id).unwrap().item.uid;
        let (cash, bandage) = (uid(Cash), uid(Bandage));
        let mut wares = vec![ware(Water, 1, Cost::Notes(30), 9), ware(Rope, 1, Cost::Things(vec![(Nails, 4)]), 9), ware(Soap, 1, Cost::Notes(1), 2), ware(Rifle, 1, Cost::Notes(1), 1)];
        wares[3].shut = Some(("II".into(), "".into()));
        let mine = [("".to_string(), &g)];
        let v = View { name: "", wares: &wares, mine: &mine, have: &|id| g.count(id), worth: &|i| if i.id == Bandage { 5 } else { 0 }, said: "", load: &[bandage] };
        let mut d = Desk::default();
        assert_eq!(d.tap(Tap::Go, &v), None);
        for (n, most) in [(0u16, 3), (1, 2), (2, 2)] {
            d.tap(Tap::Ware(n), &v);
            assert_eq!(d.clone().tap(Tap::Go, &v), Some(Done::Buy(n as usize, 1)));
            d.tap(Tap::More(999), &v);
            assert_eq!(d.tap(Tap::Go, &v), Some(Done::Buy(n as usize, most)));
        }
        d.tap(Tap::Ware(3), &v);
        assert_eq!(d.tap(Tap::Go, &v), None);
        // Money's not for sale, and nor is what they don't want.
        for u in [cash, uid(Nails), bandage] {
            d.tap(Tap::Mine(u), &v);
        }
        assert!(d.selling);
        assert_eq!(d.clone().tap(Tap::Go, &v), Some(Done::Sell(vec![bandage])));
        d.tap(Tap::Mine(bandage), &v);
        assert_eq!(d.tap(Tap::Go, &v), None);
        d.tap(Tap::Load, &v);
        d.tap(Tap::Load, &v);
        assert_eq!(d.tap(Tap::Go, &v), Some(Done::Sell(vec![bandage])));
    }
}
