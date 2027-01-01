//! Going on a raid, a step at a time: who's going, where to, insuring what you're taking, and a last
//! look at it all before you're let in.

#![allow(deprecated)]

use super::{
    Ask, Raids, after, ask,
    ground::{GROUNDS, Ground},
    hideout_page::{Until, needs_line},
    kits,
    mates, mates_page,
    rules::As,
};
use crate::{
    figure::Portrait,
    desk, fonts,
    items::{Category, Grid, Inventory, Item, Slot},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK},
    minimap::{MapMaterial, Pane, Sheets, spawn_pane},
};
use bevy::{ecs::system::EntityCommands, prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Open,
    Who(As),
    Map(u8),
    /// The next step, and the one before.
    On,
    Back,
    Go(As),
    /// You're ready to go in when whoever leads your squad does, or you aren't.
    Ready(bool),
    /// Never mind.
    Stay,
    /// One of your kits, to look at, and something to be done about one.
    Look(u8),
    Kit(kits::Do),
}

/// The steps, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Step {
    #[default]
    Who,
    Where,
    Insure,
    Ready,
}

impl Step {
    const ALL: [(Step, &'static str); 4] = [(Step::Who, "Who"), (Step::Where, "Where"), (Step::Insure, "Insurance"), (Step::Ready, "Ready")];

    /// The one after, or before. (Nothing on a scav's yours to insure.)
    fn then(self, is: As, on: bool) -> Option<Step> {
        let all: Vec<Step> = Self::ALL.into_iter().map(|s| s.0).filter(|s| is == As::Yourself || *s != Step::Insure).collect();
        let at = all.iter().position(|s| *s == self)?;
        if on { all.get(at + 1).copied() } else { at.checked_sub(1).map(|n| all[n]) }
    }
}

const MAP: f32 = 690.0;
const GOOD: Color = Color::srgb(0.55, 0.76, 0.47);
const BAD: Color = Color::srgb(0.80, 0.42, 0.34);

pub fn pressed(p: Pick, line: Option<&Line>, raids: &mut Raids) {
    raids.said = None;
    // (Where your squad's going, if you've one and somebody else has picked.)
    let led = raids.mates.to.filter(|_| !raids.mates.leads(&raids.name));
    let (map, is) = raids.choosing.or(led).unwrap_or((raids.on.first().map_or(0, |o| o.map), As::Yourself));
    match p {
        Pick::Open => (raids.choosing, raids.step) = (Some((map, is)), Step::Who),
        Pick::Who(is) => raids.choosing = Some((map, is)),
        Pick::Map(m) => raids.choosing = Some((m, is)),
        Pick::On => raids.step = raids.step.then(is, true).unwrap_or(raids.step),
        Pick::Back => match raids.step.then(is, false) {
            Some(s) => raids.step = s,
            None => raids.choosing = None,
        },
        Pick::Go(is) => {
            raids.choosing = Some((map, is));
            super::enter(line, raids, map, is);
        }
        Pick::Ready(on) => {
            if let Some(l) = line {
                ask(l, &Ask::Mates(mates::Do::Ready(on)));
            }
        }
        Pick::Look(n) => raids.kit = if raids.kit == Some(n) { None } else { Some(n) },
        Pick::Kit(d) => {
            if matches!(d, kits::Do::Forget(_)) {
                raids.kit = None;
            }
            if let Some(l) = line {
                ask(l, &Ask::Kit(d));
            }
        }
        Pick::Stay => {
            raids.waiting = false;
            if let Some(l) = line {
                ask(l, &Ask::Stay);
            }
        }
    }
    // Everybody you're leading hears where to, as soon as you've got as far as that.
    if let (Some((map, is)), Some(l)) = (raids.choosing, line)
        && raids.step != Step::Who
        && raids.mates.squad.len() > 1
        && raids.mates.leads(&raids.name)
        && raids.mates.to != Some((map, is))
    {
        ask(l, &Ask::Mates(mates::Do::Where(map, is)));
    }
}

fn small(s: impl Into<String>, c: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s.into()), fonts::regular(15.0), TextColor(c))
}

fn big(s: impl AsRef<str>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s.as_ref().to_uppercase()), fonts::title(size), LetterSpacing::Px(size * 0.08), TextLayout::no_wrap(), TextColor(c))
}

/// Something to press, drawn like the ones on a trader's desk.
fn go(p: &mut ChildSpawnerCommands, label: &str, loud: bool, t: Option<Pick>) {
    desk::button(p, label, loud, t.map(|t| move |e: &mut EntityCommands| _ = e.insert((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Raid(t)))));
}

fn panel(node: Node) -> impl Bundle {
    (
        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(18)), row_gap: px(8), border: UiRect::all(px(1)), min_height: px(0), ..node },
        BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, (map, is): (u8, As), inv: &Inventory, art: &AssetServer, portrait: Option<&Portrait>, sheets: &Sheets, materials: &mut Assets<MapMaterial>) {
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let g = &GROUNDS[map as usize];
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(28), px(18)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(14), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.86)))).with_children(|page| {
        if raids.waiting {
            return finding(page, raids, g, is, portrait);
        }
        page.spawn(Node { column_gap: px(34), flex_shrink: 0.0, ..default() }).with_children(|r| {
            let mut gone = true;
            for (n, (s, name)) in Step::ALL.into_iter().filter(|s| is == As::Yourself || s.0 != Step::Insure).enumerate() {
                let on = s == raids.step;
                gone &= !on;
                let c = if on { ACCENT } else if gone { INK } else { DIM.with_alpha(0.55) };
                r.spawn((Node { padding: UiRect::axes(px(8), px(4)), border: UiRect::bottom(px(2)), ..default() }, BorderColor::all(if on { ACCENT } else { Color::NONE }))).with_child(big(format!("{}  {name}", n + 1), 21.0, c));
            }
        });
        page.spawn(Node { width: percent(100), flex_grow: 1.0, flex_basis: px(0), min_height: px(0), justify_content: JustifyContent::Center, column_gap: px(18), ..default() }).with_children(|p| match raids.step {
            Step::Who => who(p, raids, is, inv, art, portrait),
            Step::Where => place(p, raids, map, is, sheets, materials),
            Step::Insure => _ = p.spawn(panel(Node { width: px(980), ..default() })).with_children(|p| super::after_page::insurance(p, raids, inv, stash)),
            Step::Ready => {
                ready(p, raids, g, map, is, inv, sheets, materials);
                if is == As::Yourself {
                    yours(p, raids, inv, stash);
                }
            }
        });
        if let Some(s) = &raids.said {
            page.spawn(small(s.clone(), ACCENT));
        }
        page.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn(Node { width: px(150), ..default() }).with_children(|r| go(r, "BACK", false, Some(Pick::Back)));
            let wait = is == As::Scav && raids.scav_at > raids.now();
            r.spawn(Node { width: px(330), ..default() }).with_children(|r| match raids.step {
                // (Somebody else takes you in, if you're in their squad.)
                Step::Ready if !raids.mates.leads(&raids.name) => {
                    let on = raids.mates.squad.iter().any(|m| m.name == raids.name && m.ready);
                    go(r, if on { "NOT READY" } else { "READY" }, !on, Some(Pick::Ready(!on)));
                }
                Step::Ready => {
                    let (ready, of) = raids.mates.ready();
                    let label = if of == 0 { "GO IN".to_string() } else if ready == of { "GO IN TOGETHER".into() } else if ready == 0 { "GO IN BY YOURSELF".into() } else { format!("GO IN WITH {ready} OF {of}") };
                    go(r, &label, true, (!wait).then_some(Pick::Go(is)));
                }
                _ => go(r, "NEXT", true, (!wait).then_some(Pick::On)),
            });
            r.spawn(Node { width: px(150), ..default() });
        });
    });
}

/// Yourself, or somebody nobody'll miss.
fn who(p: &mut ChildSpawnerCommands, raids: &Raids, is: As, inv: &Inventory, art: &AssetServer, portrait: Option<&Portrait>) {
    let mut card = |of: As, face: Option<&str>, name: &str, sub: String, f: &dyn Fn(&mut ChildSpawnerCommands)| {
        let on = of == is;
        p.spawn((Node { width: px(470), border: UiRect::all(px(2)), min_height: px(0), ..default() }, BorderColor::all(if on { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.12) }))).with_children(|p| {
            p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Raid(Pick::Who(of)), Node { width: percent(100), height: percent(100), overflow: Overflow::clip(), justify_content: JustifyContent::FlexEnd, flex_direction: FlexDirection::Column, ..default() }, BackgroundColor(Color::srgb(0.02, 0.022, 0.02)))).with_children(|p| {
                match face {
                    Some(face) => _ = p.spawn((ImageNode { image: art.load(format!("portraits/{face}.jpg")), color: Color::WHITE.with_alpha(if on { 1.0 } else { 0.38 }), ..default() }, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(466), height: px(582), ..default() }, Pickable::IGNORE)),
                    // You, as you'd go.
                    None => {
                        p.spawn((Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(466), height: px(746), ..default() }, Pickable::IGNORE)).with_children(|p| crate::figure::show(p, portrait, None));
                        if !on {
                            p.spawn((Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.6)), Pickable::IGNORE));
                        }
                    }
                }
                p.spawn((
                    Node { width: percent(100), flex_direction: FlexDirection::Column, row_gap: px(8), padding: UiRect::new(px(20), px(20), px(90), px(18)), ..default() },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.0), 0.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.92), 42.0), ColorStop::percent(Color::srgba(0.01, 0.012, 0.01, 0.97), 100.0)])),
                    Pickable::IGNORE,
                ))
                .with_children(|p| {
                    p.spawn(big(name, 46.0, if on { ACCENT } else { INK }));
                    p.spawn(small(sub, DIM));
                    f(p);
                });
            });
        });
    };
    let (now, c) = (raids.now(), raids.cond.at(raids.now(), &raids.hide.at(raids.now()).good()));
    let wait = raids.scav_at.saturating_sub(now);
    card(As::Scav, Some("scav_hoodie"), "Scav", "With whatever a scav has on. You can't lose anything of yours.".into(), &|p| {
        p.spawn(small("You come in part way through. Scavs leave you be until you shoot one, and whatever you carry out is yours to keep.", INK));
        let s = raids.deals.street;
        p.spawn(small(format!("{} ({:+.2})", super::street::word(s), s as f32 / 100.0), if s < 0 { BAD } else { DIM }));
        if wait == 0 {
            p.spawn(small("Ready to go", GOOD));
        } else {
            p.spawn((small(format!("Ready in {}", needs_line(wait)), BAD), Until(raids.scav_at, "Ready in ")));
        }
    });
    card(As::Yourself, None, &raids.name, format!("Level {}   Raids {}   Got out {}", after::level(raids.xp).0, raids.tally[0], raids.tally[1]), &|p| {
        p.spawn(small("With what's on you now. If you don't get out you lose all of it but what's in your prison pocket.", INK));
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(4), row_gap: px(4), ..default() }).with_children(|p| {
            for i in worn(inv) {
                thumb(p, i, 62.0, false);
            }
        });
        if c.well() {
            p.spawn(small("In good health", GOOD));
        } else {
            p.spawn(small(format!("You're hurt: {:.0}% of what you should be. You'll go in like that.", c.whole() * 100.0), BAD));
        }
    });
}

/// What's on you, the big things first.
fn worn(inv: &Inventory) -> Vec<&Item> {
    use Slot::*;
    let slots = [Primary, Secondary, Sidearm, Body, Head, Ears, Face, Eyes, Axe, Pick].into_iter().filter_map(|s| inv.slot(s));
    slots.chain([&inv.rig, &inv.backpack].into_iter().flatten().map(|b| &b.0)).collect()
}

/// A picture of it, so high, and whether it's insured.
fn thumb(p: &mut ChildSpawnerCommands, i: &Item, high: f32, safe: bool) {
    let d = i.id.def();
    let (w, h) = (d.w as f32, d.h as f32);
    let wide = (high * (w / h).clamp(1.0, 2.6)).round();
    p.spawn((Node { width: px(wide), height: px(high), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), ..default() }, BackgroundColor(i.id.tile_color().mix(&Color::srgb(0.03, 0.032, 0.03), 0.5)), BorderColor::all(if safe { GOOD.with_alpha(0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.10) }))).with_children(|f| {
        if let Some(img) = crate::icons::icon(i.id) {
            let k = ((wide - 8.0) / w).min((high - 8.0) / h);
            f.spawn((ImageNode::new(img), Node { width: px(w * k), height: px(h * k), ..default() }));
        }
    });
}

fn place(page: &mut ChildSpawnerCommands, raids: &Raids, map: u8, is: As, sheets: &Sheets, materials: &mut Assets<MapMaterial>) {
    let g = &GROUNDS[map as usize];
    page.spawn(panel(Node { width: px(330), flex_shrink: 0.0, row_gap: px(3), ..default() })).with_children(|p| {
        for (n, o) in GROUNDS.iter().enumerate() {
            let on: Option<u32> = raids.on.iter().filter(|w| w.map as usize == n && w.left.is_some()).map(|w| w.inside as u32).reduce(|a, b| a + b);
            p.spawn((
                Interaction::default(),
                bevy::ui::FocusPolicy::Block,
                Btn::Raid(Pick::Map(n as u8)),
                Node { padding: UiRect::axes(px(12), px(9)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                crate::menu::Rests::one(n == map as usize),
            ))
            .with_children(|b| {
                b.spawn((Text::new(o.name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 23.0), LetterSpacing::Px(1.5), TextColor(if n == map as usize { ACCENT } else { INK })));
                b.spawn(Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|b| {
                    // So many things to do there.
                    let to_do = if is == As::Yourself { raids.jobs.there(n as u8).len() } else { 0 };
                    if to_do > 0 {
                        b.spawn((Node { min_width: px(18), height: px(18), border_radius: BorderRadius::all(px(9)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(super::sights::TINT.with_alpha(0.85)))).with_child((Text::new(to_do.to_string()), fonts::bold(12.0), TextColor(Color::srgb(0.05, 0.05, 0.03))));
                    }
                    b.spawn((Text::new(on.map_or(format!("{} MIN", o.mins), |n| format!("{n} IN THERE"))), fonts::bold(11.0), LetterSpacing::Px(1.0), TextColor(if on.is_some() { ACCENT } else { DIM })));
                });
            });
        }
    });
    chart(page, g, MAP, sheets, materials);
    page.spawn(panel(Node { flex_grow: 1.0, flex_basis: px(0), max_width: px(520), ..default() })).with_children(|p| {
        about(p, raids, g, map);
        let to_do = if is == As::Yourself { raids.jobs.there(map) } else { Vec::new() };
        if !to_do.is_empty() {
            p.spawn((Text::new("WHAT YOU'VE TO DO THERE"), fonts::bold(13.0), LetterSpacing::Px(1.5), TextColor(super::sights::TINT), Node { margin: UiRect::top(px(8)), ..default() }));
            let place = format!(", in {}", g.name);
            for t in to_do.iter().take(7) {
                p.spawn(small(t.says().replace(&place, ""), INK));
            }
            if to_do.len() > 7 {
                p.spawn(small(format!("And {} more", to_do.len() - 7), DIM));
            }
        }
        p.spawn((Text::new("WAYS OUT"), fonts::bold(13.0), LetterSpacing::Px(1.5), TextColor(ACCENT), Node { margin: UiRect::top(px(8)), ..default() }));
        for e in g.outs.iter().filter(|e| e.who.is_none_or(|w| w == is)) {
            p.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                r.spawn((Text::new(e.name.clone()), fonts::bold(14.0), TextColor(INK), Node { width: px(170), flex_shrink: 0.0, ..default() }));
                r.spawn((Text::new(if e.who == Some(As::Scav) { "Scavs only".into() } else { e.how.about() }), fonts::regular(14.0), TextColor(DIM)));
            });
        }
        p.spawn(small("You get the ones furthest from where you come in.", DIM));
    });
}

fn chart(p: &mut ChildSpawnerCommands, g: &Ground, size: f32, sheets: &Sheets, materials: &mut Assets<MapMaterial>) {
    p.spawn((Node { width: px(size + 2.0), height: px(size + 2.0), flex_shrink: 0.0, border: UiRect::all(px(1)), ..default() }, BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)))).with_children(|m| {
        let (at, r) = g.round();
        spawn_pane(m, Pane { size: Vec2::splat(size), at, mpp: r * 2.3 / size, turn: 0.0, round: false, big: true }, sheets, materials, ());
    });
}

fn about(p: &mut ChildSpawnerCommands, raids: &Raids, g: &Ground, map: u8) {
    p.spawn(big(&g.name, 40.0, INK));
    p.spawn(small(g.about.clone(), INK.with_alpha(0.85)));
    p.spawn(small(format!("{} minutes, up to {} of you and your rivals, about {} scavs", g.mins, g.most, g.scavs), DIM));
    // (If there's more than one, the newest: that's the one you could go in.)
    let left = |w: &super::Now| w.left.unwrap_or(f32::MAX);
    if let Some(w) = raids.on.iter().filter(|w| w.map == map && w.ready).max_by(|a, b| left(a).total_cmp(&left(b))) {
        let on = w.left.map(|left| format!("On now: {} in there, {} minutes to go. ", w.inside, (left / 60.0).ceil() as u32)).unwrap_or_default();
        let mins = (w.hour * 24.0 * 60.0) as u32;
        let dark = !(0.24..0.77).contains(&w.hour);
        p.spawn(small(format!("{on}It's {}:{:02} there{}", mins / 60, mins % 60, if dark { ", and dark" } else { "" }), ACCENT));
    }
}

/// What there is to say about what you're taking: what of, how you're off for it, and whether that'll do.
pub(super) fn checks(inv: &Inventory) -> Vec<(&'static str, String, bool)> {
    let bags = [&inv.pockets, &inv.pouch].into_iter().chain([&inv.rig, &inv.backpack].into_iter().flatten().map(|b| &b.1));
    let loose: Vec<&Item> = bags.flat_map(|b| b.all()).collect();
    let mut all = Vec::new();
    let guns: Vec<&Item> = [Slot::Primary, Slot::Secondary, Slot::Sidearm].into_iter().filter_map(|s| inv.slot(s)).collect();
    if guns.is_empty() {
        all.push(("Gun", "None. You'll be going in with your fists.".into(), false));
    }
    for g in guns {
        let round = g.round().and_then(|r| g.id.magazine().map(|_| r)).or(g.id.magazine().map(|m| m.1));
        let same = |i: &Item| round.is_some_and(|r| i.id == r || i.id.def().cat == Category::Magazine && i.round() == Some(r));
        let n: u32 = g.loaded as u32 + loose.iter().filter(|i| same(i)).map(|i| if i.id.def().cat == Category::Magazine { i.loaded as u32 } else { i.count as u32 }).sum::<u32>();
        // (You don't know to the round what's in a magazine you haven't counted.)
        let sure = g.sure() && loose.iter().filter(|i| same(i)).all(|i| i.id.def().cat != Category::Magazine || i.sure());
        all.push(("Gun", if sure { format!("{}, {n} rounds", g.id.def().name) } else { format!("{}, {} rounds or so", g.id.def().name, (n + 5) / 10 * 10) }, n >= 10));
    }
    let has = |c: Category| loose.iter().filter(|i| i.id.def().cat == c).count();
    let vest = inv.slot(Slot::Body).or(inv.rig.as_ref().map(|r| &r.0).filter(|r| r.id.armour().is_some()));
    all.push(("Armour", vest.map_or("None".into(), |v| format!("{}, {:.0}%", v.id.def().name, v.condition * 100.0)), vest.is_some_and(|v| v.condition > 0.3)));
    all.push(("Helmet", inv.slot(Slot::Head).map_or("None".into(), |h| h.id.def().name.into()), inv.slot(Slot::Head).is_some()));
    let (med, food) = (has(Category::Medical), has(Category::Food));
    let things = |n: usize| match n { 0 => "None".to_string(), 1 => "1 thing".into(), n => format!("{n} things") };
    all.push(("Medicine", things(med), med > 0));
    all.push(("Food and drink", things(food), food > 0));
    all.push(("Pack", inv.backpack.as_ref().map_or("None. You'll have your pockets.".into(), |b| { let (u, of) = b.1.used(); format!("{}, {u} of {of} squares used", b.0.id.def().name) }), inv.backpack.is_some()));
    all
}

/// What you've had on before, to put back on.
fn yours(page: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, stash: &Grid) {
    page.spawn(panel(Node { width: px(320), flex_shrink: 0.0, row_gap: px(6), ..default() })).with_children(|p| {
        p.spawn(big("Kits", 40.0, INK));
        if raids.kits.is_empty() {
            p.spawn(small("Keep what you've on now as a kit, and next time you can put all of it back on out of your stash at once.", DIM));
        }
        for (n, k) in raids.kits.iter().enumerate() {
            let on = raids.kit == Some(n as u8);
            p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Raid(Pick::Look(n as u8)), Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, height: px(50), flex_shrink: 0.0, padding: UiRect::horizontal(px(10)), border: UiRect::left(px(3)), ..default() }, crate::menu::Rests::one(on))).with_children(|r| {
                r.spawn((Text::new(k.name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.2), TextColor(INK)));
                if let Some(w) = k.worn.iter().find(|w| w.0 == Slot::Primary).or(k.worn.first()) {
                    r.spawn(Node::default()).with_children(|r| thumb(r, &Item::new(w.1, 1), 38.0, false));
                }
            });
            if !on {
                continue;
            }
            let n = n as u8;
            let short = k.short(inv, stash);
            let (buy, cost, none) = k.plan(inv, stash, &raids.deals, raids.hide.level(super::hideout::Spot::Intel), raids.now());
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), padding: UiRect::new(px(13), px(0), px(2), px(8)), flex_shrink: 0.0, ..default() }).with_children(|p| {
                if short.is_empty() {
                    p.spawn(small("You've everything for it.", GOOD));
                } else {
                    let all: Vec<String> = short.iter().take(6).map(|(id, n)| if *n > 1 { format!("{n} x {}", id.def().name) } else { id.def().name.into() }).collect();
                    let more = if short.len() > 6 { format!(", and {} more", short.len() - 6) } else { String::new() };
                    p.spawn(small(format!("Short of: {}{more}", all.join(", ")), BAD));
                    if !none.is_empty() && !buy.is_empty() {
                        p.spawn(small(format!("Nobody'll sell you {} of those.", if none.len() == 1 { "one".to_string() } else { none.len().to_string() }), DIM));
                    }
                }
                go(p, "PUT ON", short.is_empty(), Some(Pick::Kit(kits::Do::Wear(n, false))));
                if !buy.is_empty() {
                    let has = super::hideout::have(crate::items::ItemId::Cash, inv, stash) >= cost;
                    go(p, &format!("BUY THE REST FOR {cost}"), has, has.then_some(Pick::Kit(kits::Do::Wear(n, true))));
                }
                p.spawn(Node { column_gap: px(6), ..default() }).with_children(|r| {
                    r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, ..default() }).with_children(|r| go(r, "SAVE OVER", false, Some(Pick::Kit(kits::Do::Keep(Some(n))))));
                    r.spawn(Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, ..default() }).with_children(|r| go(r, "FORGET", false, Some(Pick::Kit(kits::Do::Forget(n)))));
                });
            });
        }
        if raids.kits.len() < kits::MOST {
            p.spawn(Node { flex_direction: FlexDirection::Column, margin: UiRect::top(px(6)), ..default() }).with_children(|p| go(p, "KEEP WHAT I HAVE ON", false, Some(Pick::Kit(kits::Do::Keep(None)))));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn ready(page: &mut ChildSpawnerCommands, raids: &Raids, g: &Ground, map: u8, is: As, inv: &Inventory, sheets: &Sheets, materials: &mut Assets<MapMaterial>) {
    page.spawn(panel(Node { width: px(460), flex_shrink: 0.0, ..default() })).with_children(|p| {
        about(p, raids, g, map);
        chart(p, g, 420.0, sheets, materials);
    });
    page.spawn(panel(Node { width: px(680), ..default() })).with_children(|p| {
        p.spawn(Node { column_gap: px(6), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            for (n, m) in raids.mates.squad.iter().enumerate() {
                mates_page::chip(r, m, n == 0);
            }
            if raids.mates.squad.len() < mates::SQUAD {
                super::hideout_page::press(r, if raids.mates.squad.is_empty() { "GO WITH FRIENDS" } else { "SQUAD" }, Some(super::hideout_page::Press::Mates(mates_page::Tap::Open)));
            }
        });
        if let Some(s) = mates_page::off_to(&raids.mates, &raids.name).filter(|_| !raids.mates.leads(&raids.name)) {
            p.spawn(small(s, if raids.mates.to == Some((map, is)) { DIM } else { ACCENT }));
        }
        if let Some(g) = raids.circle.guild.as_ref().filter(|g| raids.mates.squad.is_empty() && is == As::Yourself && g.who.len() > 1) {
            p.spawn(small(format!("Go in within a minute of somebody else from {} and you'll start beside them.", g.name), ACCENT));
        }
        if is == As::Scav {
            p.spawn(big("As a scav", 40.0, INK));
            p.spawn(small("You'll have on whatever a scav has on. You can't lose anything of yours, and scavs leave you be until you shoot one.", DIM));
            return;
        }
        p.spawn(big("What you're taking", 40.0, INK));
        let to_leave = raids.jobs.there(map).into_iter().filter_map(|t| if let super::jobs::Goal::Leave(_, _, id) = t { Some(id) } else { None }).map(|id| {
            let has = inv.count(id) > 0;
            ("To leave there", format!("{}{}", id.def().name, if has { "" } else { ": you've none on you" }), has)
        });
        for (of, what, will) in checks(inv).into_iter().chain(to_leave) {
            p.spawn((Node { column_gap: px(12), align_items: AlignItems::Center, min_height: px(34), padding: UiRect::horizontal(px(10)), flex_shrink: 0.0, border: UiRect::left(px(2)), ..default() }, BorderColor::all(if will { GOOD } else { BAD }), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)))).with_children(|r| {
                r.spawn((small(of, DIM), Node { width: px(150), flex_shrink: 0.0, ..default() }));
                r.spawn(small(what, if will { INK } else { BAD }));
            });
        }
        let all = after::on_you(inv);
        let safe = all.iter().filter(|i| raids.cover.covered(i.uid)).count();
        p.spawn(small(format!("{:.1} kg on you. {safe} of {} things insured.", inv.weight(), all.len()), DIM));
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(5), row_gap: px(5), max_height: px(230), overflow: Overflow::clip(), ..default() }).with_children(|p| {
            for i in all {
                thumb(p, i, 62.0, raids.cover.covered(i.uid));
            }
        });
    });
}

/// How long you've been waiting, from then.
#[derive(Component)]
pub struct Since(u64);

pub fn waited(raids: Res<Raids>, mut texts: Query<(&Since, &mut Text)>) {
    for (s, mut t) in &mut texts {
        let n = raids.now().saturating_sub(s.0);
        let s = format!("{}:{:02}", n / 60, n % 60);
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// While they find you one.
fn finding(page: &mut ChildSpawnerCommands, raids: &Raids, g: &Ground, is: As, portrait: Option<&Portrait>) {
    if is == As::Yourself {
        crate::menu::stand(page, portrait);
    }
    page.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(10), ..default() }).with_children(|p| {
        p.spawn(big("Finding you a raid", 52.0, INK));
        p.spawn(big(&g.name, 28.0, ACCENT));
        p.spawn((big("0:00", 34.0, INK), Since(raids.asked)));
        p.spawn(small(if is == As::Scav { "Going in as a scav".to_string() } else { format!("Going in as {}", raids.name) }, DIM));
        p.spawn(small("You'll be put in with whoever's going the same way.", DIM));
        if let Some(s) = &raids.said {
            p.spawn(small(s.clone(), ACCENT));
        }
        p.spawn(Node { margin: UiRect::top(px(30)), ..default() }).with_children(|r| go(r, "NEVER MIND", false, Some(Pick::Stay)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemId;

    #[test]
    fn a_scav_has_nothing_to_insure() {
        let steps = |is| {
            let mut all = vec![Step::Who];
            while let Some(s) = all.last().unwrap().then(is, true) {
                all.push(s);
            }
            all.len()
        };
        assert_eq!((steps(As::Yourself), steps(As::Scav)), (4, 3));
        assert_eq!((Step::Ready.then(As::Scav, false), Step::Who.then(As::Scav, false)), (Some(Step::Where), None));
    }

    #[test]
    fn it_says_what_you_have_forgotten() {
        let mut inv = Inventory { slots: default(), rig: None, backpack: None, pockets: Grid::new(6, 2), pouch: Grid::new(3, 3), ..Inventory::starter() };
        assert!(checks(&inv).iter().all(|c| !c.2));
        inv.slots[Slot::Primary as usize] = Some(Item::loaded(ItemId::Rifle, 30).counted());
        assert_eq!((checks(&inv)[0].1.as_str(), checks(&inv)[0].2), ("AKM assault rifle, 30 rounds", true));
        let round = ItemId::Rifle.magazine().unwrap().1;
        assert!(inv.pockets.insert(Item::new(round, 20)).is_none());
        assert_eq!(checks(&inv)[0].1, "AKM assault rifle, 50 rounds");
    }
}
