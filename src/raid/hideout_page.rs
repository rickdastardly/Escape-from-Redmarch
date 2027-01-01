//! The hideout's page: every station down the side, and the one you're looking at.

#![allow(deprecated)]

use super::{Ask, Raids, ask, hideout::*, market::Deal};
use crate::{
    fonts,
    items::{Grid, Inventory, ItemId, ItemId::*},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Screen, big_button},
    story::PEOPLE,
};
use bevy::{prelude::*, text::LetterSpacing};

/// Something pressed on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Open,
    Shut,
    Look(Spot),
    Do(Work),
    /// This thing into the circle, or out of it again.
    Give(u32),
    /// At the gym: start, and each time you push.
    Lift,
    /// The traders, one of them, and something bought or sold.
    Trade,
    Stall(u8),
    /// What Rowan owes you, and everything on the trading screen (stall_page.rs).
    Collect,
    Desk(crate::desk::Tap),
    Between(super::after_page::Tap),
    Flea(super::flea_page::Tap),
    /// Show what the trader wants, or your stash. Something about one of those.
    Wants(bool),
    /// One of those, to look at.
    Task(u16),
    Job(super::jobs::Do),
    /// Doing it up (decor_page.rs).
    DoUp(super::decor_page::Tap),
    /// The guild (guild_page.rs).
    Guild(super::guild_page::Tap),
    /// Friends and your squad (mates_page.rs).
    Mates(super::mates_page::Tap),
    /// Somewhere else, off the bar along the bottom.
    Bar(super::bar::To),
}

/// A go in the gym. The mark runs along the bar and back, faster each time, and you push while
/// it's in the middle.
#[derive(Clone, Copy, Default)]
pub struct Lift {
    n: u8,
    hits: u8,
    at: f32,
    from: f32,
}

const LIFTS: u8 = 10;
/// How far either side of the middle will do.
const TRUE: f32 = 0.09;

impl Lift {
    /// Where the mark is, 0 to 1, after this long.
    fn mark(&self, t: f32) -> f32 {
        let x = (t - self.from) * (0.55 + 0.06 * self.n as f32);
        1.0 - (x.rem_euclid(2.0) - 1.0).abs()
    }

    /// Push. The score, out of 100, if that was the last.
    fn push(&mut self, t: f32) -> Option<u8> {
        self.hits += ((self.mark(t) - 0.5).abs() <= TRUE) as u8;
        self.n += 1;
        self.from = t;
        (self.n >= LIFTS).then(|| (self.hits as u32 * 100 / LIFTS as u32) as u8)
    }
}

#[derive(Component)]
pub struct Mark;

/// Text that counts down to a time on the server's clock.
#[derive(Component)]
pub struct Until(pub u64, pub &'static str);

/// The bar beside it: when it's full, and how long that takes.
#[derive(Component)]
pub struct Filling(u64, u32);

/// The same, for the pages next door.
pub fn needs_line(secs: u64) -> String {
    long(secs)
}

fn long(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs.div_ceil(60)),
        _ if secs % 3600 < 60 => format!("{} h", secs / 3600),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

pub fn pressed(p: Press, line: Option<&Line>, raids: &mut Raids, inv: &Inventory, scrolls: &mut crate::inventory_ui::Scrolls) {
    raids.said = None;
    match p {
        Press::Open => super::lair::walk_in(raids),
        Press::Shut => (raids.looking, raids.at, raids.lift) = (None, None, None),
        Press::Look(s) => (raids.looking, raids.lift, scrolls.0[5]) = (Some(s), None, 0.0),
        Press::Do(w) => {
            if let Work::Leave(_) = w {
                raids.giving = default();
            }
            if let Some(l) = line {
                ask(l, &Ask::Work(w));
            }
        }
        Press::Give(u) => {
            let had = raids.giving.iter().position(|g| *g == u);
            if let Some(i) = had.or_else(|| raids.giving.iter().position(|g| *g == 0)) {
                raids.giving[i] = if had.is_some() { 0 } else { u };
            }
        }
        Press::Lift => {
            // (The clock's moved on by `tick`, which has the time.)
            let mut l = raids.lift.unwrap_or_default();
            if raids.lift.is_none() {
                l.from = f32::NAN;
                raids.lift = Some(l);
                return;
            }
            let done = l.push(l.at);
            raids.lift = done.is_none().then_some(l);
            if let (Some(n), Some(line)) = (done, line) {
                ask(line, &Ask::Work(Work::Train(n)));
            }
        }
        Press::Trade => (raids.at, raids.said) = (Some(super::stall_page::ALL), None),
        Press::Stall(s) => super::stall_page::turn_to(s, raids, scrolls),
        Press::Desk(t) => super::stall_page::pressed(t, line, raids, inv, scrolls),
        Press::Between(t) => super::after_page::pressed(t, line, raids),
        Press::Bar(to) => super::bar::pressed(to, line, raids, scrolls),
        Press::Flea(t) => super::flea_page::pressed(t, line, raids, scrolls),
        Press::Wants(on) => raids.wants = on,
        Press::Task(n) => raids.task = Some(n),
        Press::DoUp(t) => super::decor_page::pressed(t, line, raids, inv, scrolls),
        Press::Guild(t) => super::guild_page::pressed(t, line, raids, scrolls),
        Press::Mates(t) => super::mates_page::pressed(t, line, raids, scrolls),
        Press::Job(d) => {
            if let Some(l) = line {
                super::ask(l, &super::Ask::Job(d));
            }
        }
        Press::Collect => if let Some(l) = line { ask(l, &Ask::Deal(Deal::Collect)) },
    }
}

/// Clocks and bars, and the page again when something's ready.
pub fn tick(time: Res<Time<Real>>, mut raids: ResMut<Raids>, mut menu: ResMut<Menu>, mut texts: Query<(&Until, &mut Text)>, mut bars: Query<(&Filling, &mut Node)>, mut mark: Query<&mut Node, (With<Mark>, Without<Filling>)>, mut had: Local<u64>) {
    if menu.screen != Screen::Online {
        return;
    }
    if let Some(l) = &mut raids.lift {
        l.at = time.elapsed_secs();
        if l.from.is_nan() {
            l.from = l.at;
        }
        let x = percent(l.mark(l.at) * 100.0);
        for mut n in &mut mark {
            n.left = x;
        }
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
const LINE: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

pub fn press(p: &mut ChildSpawnerCommands, label: &str, w: Option<Press>) {
    let look = (Node { padding: UiRect::axes(px(16), px(6)), border: UiRect::left(px(3)), flex_shrink: 0.0, ..default() }, BorderColor::all(Color::NONE));
    let text = |c| (Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.5), TextColor(c));
    match w {
        Some(w) => p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(w), BackgroundColor(Color::NONE), look)).with_child(text(ACCENT)),
        None => p.spawn(look).with_child(text(DIM.with_alpha(0.45))),
    };
}

/// What something takes: a picture of each, how many you have and how many it wants.
pub(super) fn needs(p: &mut ChildSpawnerCommands, all: Needs, inv: &Inventory, stash: &Grid, names: bool) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(if names { 20 } else { 12 }), row_gap: px(6), flex_grow: if names { 0.0 } else { 1.0 }, flex_shrink: if names { 0.0 } else { 1.0 }, min_width: px(0), ..default() }).with_children(|r| {
        for (id, n) in all {
            let got = have(*id, inv, stash);
            r.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|c| {
                if let Some(i) = crate::icons::icon(*id) {
                    c.spawn((ImageNode::new(i), Node { width: px(26), height: px(26), ..default() }));
                }
                let label = if names { format!("{}  {}/{n}", id.def().name, got.min(99999)) } else { format!("{}/{n}", got.min(99999)) };
                c.spawn((Text::new(label), fonts::regular(14.0), TextColor(if got >= *n as u32 { INK } else { SHORT })));
            });
        }
    });
}

pub(super) fn small(s: impl Into<String>, c: Color) -> impl Bundle {
    (Text::new(s.into()), fonts::regular(15.0), TextColor(c))
}

pub(super) fn rule(p: &mut ChildSpawnerCommands) {
    p.spawn((Node { height: px(1), margin: UiRect::vertical(px(5)), flex_shrink: 0.0, ..default() }, BackgroundColor(LINE)));
}

/// Things side by side, the last hard over to the right.
fn across(p: &mut ChildSpawnerCommands, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(14), flex_shrink: 0.0, ..default() }).with_children(f);
}

/// How far along something is.
fn bar(p: &mut ChildSpawnerCommands, full: u64, secs: u32) {
    p.spawn((Node { height: px(2), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_child((Filling(full, secs), Node { height: percent(100), ..default() }, BackgroundColor(ACCENT)));
}

/// A list that scrolls, under everything else.
fn list(p: &mut ChildSpawnerCommands, down: f32, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((crate::inventory_ui::Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(f);
}

pub(super) fn row(p: &mut ChildSpawnerCommands, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((Node { align_items: AlignItems::Center, column_gap: px(12), min_height: px(42), flex_shrink: 0.0, padding: UiRect::horizontal(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(f);
}

pub(super) fn picture(r: &mut ChildSpawnerCommands, id: ItemId, tint: f32) {
    if let Some(i) = crate::icons::icon(id) {
        r.spawn((ImageNode { image: i, color: Color::WHITE.with_alpha(tint), ..default() }, Node { width: px(34), height: px(34), flex_shrink: 0.0, ..default() }));
    }
}

fn many(id: ItemId, n: u16) -> String {
    if n > 1 { format!("{} x{n}", id.def().name) } else { id.def().name.into() }
}

/// Everything it's doing for you, in a line.
fn doing_you_good(g: &Good) -> String {
    let mut all = Vec::new();
    for (n, what) in [(g.health, "health"), (g.energy, "energy"), (g.water, "hydration")] {
        if n > 0.0 {
            all.push(format!("+{n:.0} {what} an hour"));
        }
    }
    for (n, what) in [(g.learning, "learned from raids"), (g.fitness, "fitter"), (g.pay, "for tasks")] {
        if n > 0.0 {
            all.push(format!("+{:.0}% {what}", n * 100.0));
        }
    }
    for (n, what) in [(g.making, "time to make things"), (g.scav, "wait to go in as a scav"), (g.insured, "wait for insured things"), (g.fee, "market fee"), (g.mending, "for repairs")] {
        if n > 0.0 {
            all.push(format!("-{:.0}% {what}", n * 100.0));
        }
    }
    all.join("   ")
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, on: Spot, down: f32) {
    let now = raids.now();
    let hide = &raids.hide.at(now);
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let deals = &raids.deals;
    let may = |w: Work| hide.may(w, inv, stash, deals);
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(64), px(32)), column_gap: px(36), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.84)))).with_children(|page| {
        page.spawn(Node { width: px(330), flex_shrink: 0.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
            p.spawn((Text::new("HIDEOUT"), fonts::title(44.0), LetterSpacing::Px(5.0), TextColor(INK)));
            let (cans, most) = hide.cans();
            let power = match (hide.level(Spot::Generator), hide.powered()) {
                (0, _) => "No power".into(),
                (_, true) => format!("Power on, petrol for {}", long((hide.hours() * 3600.0) as u64)),
                _ => format!("Power off, {cans} of {most} jerrycans"),
            };
            p.spawn(small(power, if hide.powered() { ACCENT } else { DIM })).insert(Node { margin: UiRect::bottom(px(8)), ..default() });
            for s in Spot::ALL {
                let (level, most) = (hide.level(s), s.steps().len());
                let rising = hide.rising.iter().any(|r| r.0 == s);
                let state = if may(Work::Take(s)).is_ok() {
                    Some(("READY", ACCENT))
                } else if rising {
                    Some(("BUILDING", INK))
                } else if hide.job(s).is_some() {
                    Some(("BUSY", DIM))
                } else if may(Work::Build(s)).is_ok() {
                    Some(("CAN BUILD", INK))
                } else {
                    None
                };
                p.spawn((
                    Interaction::default(),
                    bevy::ui::FocusPolicy::Block,
                    Btn::Hide(Press::Look(s)),
                    Node { padding: UiRect::axes(px(12), px(3)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    crate::menu::Rests::one(s == on),
                ))
                .with_children(|b| {
                    b.spawn((Text::new(s.name().to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(1.2), TextColor(if s == on { ACCENT } else if level > 0 { INK } else { DIM })));
                    b.spawn(Node { column_gap: px(4), align_items: AlignItems::Center, ..default() }).with_children(|d| {
                        if let Some((t, c)) = state {
                            d.spawn((Text::new(t), fonts::bold(10.0), LetterSpacing::Px(1.0), TextColor(c), Node { margin: UiRect::right(px(5)), ..default() }));
                        }
                        for n in 0..most {
                            d.spawn((Node { width: px(7), height: px(7), border: UiRect::all(px(1)), ..default() }, BorderColor::all(DIM), BackgroundColor(if n < level as usize { ACCENT } else { Color::NONE })));
                        }
                    });
                });
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            big_button(p, "BACK", Btn::Hide(Press::Shut));
        });
        page.spawn((
            Node { flex_grow: 1.0, min_width: px(0), max_width: px(1080), flex_direction: FlexDirection::Column, padding: UiRect::all(px(24)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.80)),
            BorderColor::all(LINE),
        ))
        .with_children(|p| {
            let level = hide.level(on);
            across(p, |r| {
                r.spawn((Text::new(on.name().to_uppercase()), fonts::title(34.0), LetterSpacing::Px(3.0), TextColor(INK)));
                r.spawn(small(if level == 0 { "Not built".into() } else { format!("Level {level} of {}", on.steps().len()) }, DIM));
            });
            p.spawn(small(on.about(), INK.with_alpha(0.85)));
            if level > 0 {
                p.spawn(small(format!("Now: {}", on.steps()[level as usize - 1].gives), DIM));
            }
            if hide.works(on) < level && !matches!(on, Spot::Cards) {
                p.spawn(small("There's no power, so it's doing less than it could.", SHORT));
            }
            if let Some(s) = &raids.said {
                p.spawn(small(s.clone(), ACCENT));
            }
            if let Some((_, done)) = hide.rising.iter().find(|r| r.0 == on) {
                rule(p);
                across(p, |r| {
                    r.spawn(small(format!("Level {} is going up", level + 1), INK));
                    r.spawn((Until(*done, ""), Text::default(), fonts::regular(15.0), TextColor(DIM)));
                });
                bar(p, *done, on.steps()[level as usize].secs);
            } else if let Some(next) = on.steps().get(level as usize) {
                rule(p);
                across(p, |r| {
                    let time = if next.secs > 0 { format!("   {}", long(next.secs as u64)) } else { String::new() };
                    r.spawn(small(format!("Level {}: {}{time}", level + 1, next.gives), INK));
                    press(r, if level == 0 { "BUILD" } else { "BUILD UP" }, may(Work::Build(on)).is_ok().then_some(Press::Do(Work::Build(on))));
                });
                needs(p, next.needs, inv, stash, true);
                let met = |ok: bool| if ok { DIM } else { SHORT };
                for (o, l) in next.after {
                    p.spawn(small(format!("{} at level {l}", o.name()), met(hide.level(*o) >= *l)));
                }
                for (who, l) in next.trust.iter().filter(|t| t.1 > 1) {
                    p.spawn(small(format!("{} at loyalty {l}", PEOPLE[*who as usize].name), met(deals.trust(*who) >= *l as usize)));
                }
            }
            if level > 0 {
                station(p, raids, hide, inv, stash, on, level, now, &may);
            }
            if let Some(j) = hide.job(on) {
                rule(p);
                let what = match j.doing {
                    Doing::Making(id, n) => many(id, n),
                    Doing::Errand(_) => "Out looking".into(),
                    Doing::Gift(_) => "It's been left".into(),
                };
                let ends = hide.to_go(j).map(|s| now + s as u64);
                across(p, |r| {
                    r.spawn(small(what, INK));
                    match ends {
                        Some(t) if t <= now => r.spawn(small("Ready", ACCENT)),
                        Some(t) => r.spawn((Until(t, ""), Text::default(), fonts::regular(15.0), TextColor(DIM))),
                        None => r.spawn(small(format!("Waiting for power, {} to go", long(j.left as u64)), SHORT)),
                    };
                    press(r, "TAKE", (j.left == 0).then_some(Press::Do(Work::Take(on))));
                });
                bar(p, now + j.left as u64, j.secs);
            }
            match on {
                Spot::Runner if level > 0 => {
                    rule(p);
                    list(p, down, |p| {
                        for (n, e) in ERRANDS.iter().enumerate() {
                            row(p, |r| {
                                picture(r, e.pay.0, 1.0);
                                r.spawn((small(e.says, INK), Node { width: px(270), flex_shrink: 0.0, ..default() }));
                                r.spawn(Node { flex_grow: 1.0, ..default() }).with_children(|r| needs(r, std::slice::from_ref(&e.pay), inv, stash, true));
                                r.spawn(small(long(e.secs as u64), DIM));
                                press(r, "SEND", may(Work::Send(n as u8)).is_ok().then_some(Press::Do(Work::Send(n as u8))));
                            });
                        }
                    });
                }
                Spot::Circle if level > 0 && hide.job(on).is_none() => {
                    rule(p);
                    let w = Work::Leave(raids.giving);
                    across(p, |r| {
                        r.spawn(small(format!("Up to {GIFTS} things, worth {LEAST} notes or more between them. These are worth {}.", given(&raids.giving, stash).unwrap_or(0)), INK));
                        press(r, "LEAVE THEM", may(w).is_ok().then_some(Press::Do(w)));
                    });
                    list(p, down, |p| {
                        for i in stash.items.iter().map(|p| &p.item) {
                            let mut one = [0; GIFTS];
                            one[0] = i.uid;
                            let (Ok(worth), given) = (given(&one, stash), raids.giving.contains(&i.uid)) else { continue };
                            row(p, |r| {
                                picture(r, i.id, 1.0);
                                r.spawn((small(many(i.id, i.count), if given { ACCENT } else { INK }), Node { flex_grow: 1.0, ..default() }));
                                r.spawn(small(worth.to_string(), DIM));
                                press(r, if given { "NOT THAT" } else { "THIS" }, (given || raids.giving.contains(&0)).then_some(Press::Give(i.uid)));
                            });
                        }
                    });
                }
                _ => {}
            }
            let mine: Vec<_> = CRAFTS.iter().enumerate().filter(|c| c.1.at == on).collect();
            if !mine.is_empty() {
                rule(p);
                list(p, down, |p| {
                    for (n, c) in mine {
                        let open = level >= c.level;
                        let w = Work::Make(n as u16);
                        row(p, |r| {
                            picture(r, c.out.0, if open { 1.0 } else { 0.35 });
                            r.spawn((small(many(c.out.0, c.out.1), if open { INK } else { DIM }), Node { width: px(210), flex_shrink: 0.0, ..default() }));
                            if open {
                                needs(r, c.needs, inv, stash, false);
                                let time = long((c.secs as f32 * (1.0 - hide.good().making)) as u64);
                                r.spawn((small(time, if c.power && !hide.powered() { SHORT } else { DIM }), Node { flex_shrink: 0.0, ..default() }));
                                press(r, "MAKE", may(w).is_ok().then_some(Press::Do(w)));
                            } else {
                                r.spawn(small(format!("Level {}", c.level), DIM));
                            }
                        });
                    }
                });
            }
            let good = doing_you_good(&hide.good());
            if !good.is_empty() {
                p.spawn(Node { flex_grow: 1.0, ..default() });
                p.spawn((Text::new("WHAT YOUR HIDEOUT DOES FOR YOU"), fonts::bold(11.0), LetterSpacing::Px(1.5), TextColor(ACCENT)));
                p.spawn((Text::new(good), fonts::regular(13.0), TextColor(DIM)));
            }
        });
    });
}

/// What's particular to one: the generator's switch, the collector, the cards, the bar in the gym.
#[allow(clippy::too_many_arguments)]
fn station(p: &mut ChildSpawnerCommands, raids: &Raids, hide: &Hideout, inv: &Inventory, stash: &Grid, on: Spot, level: u8, now: u64, may: &dyn Fn(Work) -> Result<(), String>) {
    let go = |w: Work| may(w).is_ok().then_some(Press::Do(w));
    let you = |id: ItemId| format!("You have {}.", have(id, inv, stash));
    match on {
        Spot::Generator => {
            rule(p);
            let (cans, most) = hide.cans();
            across(p, |r| {
                r.spawn(small(format!("{cans} of {most} jerrycans in, enough for {}. {}", long((hide.hours() * 3600.0) as u64), you(FuelCan)), INK));
                r.spawn(Node::default()).with_children(|r| {
                    press(r, "PUT ONE IN", go(Work::Feed(on)));
                    press(r, if hide.powered() { "TURN OFF" } else { "TURN ON" }, go(Work::Power(!hide.powered())));
                });
            });
        }
        Spot::Water => {
            rule(p);
            let (n, most, next) = hide.bottles();
            across(p, |r| {
                r.spawn(small(format!("{n} of {most} bottles"), INK));
                match next {
                    Some(s) => r.spawn((Until(now + s as u64, "Another in "), Text::default(), fonts::regular(15.0), TextColor(DIM))),
                    None => r.spawn(small("Full", DIM)),
                };
                press(r, "TAKE", go(Work::Take(on)));
            });
            if level >= 3 {
                across(p, |r| {
                    r.spawn(small(if hide.sieve > 0 { format!("The filter's good for {}. {}", long(hide.sieve as u64), you(WaterFilter)) } else { format!("It wants a filter. {}", you(WaterFilter)) }, INK));
                    press(r, "PUT ONE IN", go(Work::Feed(on)));
                });
            }
        }
        Spot::Air => {
            rule(p);
            across(p, |r| {
                r.spawn(small(if hide.air > 0 { format!("The filter's good for {}. {}", long(hide.air as u64), you(AirFilter)) } else { format!("It wants a filter. {}", you(AirFilter)) }, INK));
                press(r, "PUT ONE IN", go(Work::Feed(on)));
            });
        }
        Spot::Cards => {
            rule(p);
            across(p, |r| {
                r.spawn(small(format!("{} of {} cards. {}", hide.cards, CARDS[level as usize], you(GraphicsCard)), INK));
                press(r, "PUT ONE IN", go(Work::Feed(on)));
            });
            let (n, next) = hide.bonds();
            across(p, |r| {
                r.spawn(small(format!("{n} of {BONDS} bonds come"), INK));
                match next {
                    Some(s) if hide.powered() => r.spawn((Until(now + s as u64, "Another in "), Text::default(), fonts::regular(15.0), TextColor(DIM))),
                    Some(_) => r.spawn(small("Waiting for power", SHORT)),
                    None => r.spawn(small(if hide.cards == 0 { "Nothing to count on" } else { "It won't send more until you've taken those" }, DIM)),
                };
                press(r, "TAKE", go(Work::Take(on)));
            });
        }
        Spot::Trophies => {
            rule(p);
            across(p, |r| {
                r.spawn(small(format!("{} of {} tags up. Each is worth 0.2% on what you learn. {}", hide.tags, TAGS[level as usize], you(DogTag)), INK));
                press(r, "HANG ONE UP", go(Work::Feed(on)));
            });
        }
        Spot::Gym => {
            rule(p);
            let ok = may(Work::Train(0));
            across(p, |r| {
                match &raids.lift {
                    Some(l) => r.spawn(small(format!("Push when the mark's in the middle. {} of {LIFTS}, {} good", l.n, l.hits), INK)),
                    None if ok.is_ok() => r.spawn(small("Ten good pushes, faster each time.", INK)),
                    None => r.spawn((Until(hide.sore, "Your arms want a rest. Ready in "), Text::default(), fonts::regular(15.0), TextColor(DIM))),
                };
                press(r, if raids.lift.is_some() { "PUSH" } else { "TRAIN" }, ok.is_ok().then_some(Press::Lift));
            });
            if raids.lift.is_some() {
                p.spawn((Node { height: px(16), margin: UiRect::vertical(px(10)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|b| {
                    b.spawn((Node { position_type: PositionType::Absolute, left: percent((0.5 - TRUE) * 100.0), width: percent(TRUE * 200.0), height: percent(100), ..default() }, BackgroundColor(ACCENT.with_alpha(0.35))));
                    b.spawn((Mark, Node { position_type: PositionType::Absolute, width: px(4), height: percent(100), ..default() }, BackgroundColor(INK)));
                });
            }
        }
        _ => {}
    }
}
