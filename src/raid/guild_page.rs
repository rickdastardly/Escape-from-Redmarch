//! The guild's page: who's in it, what's going up in its hall, what it's after this week and what
//! it calls itself. And, for somebody who isn't in one, asking to be or starting one.

#![allow(deprecated)]

use super::{
    Ask, Raids, after, ask,
    guild::{self, Aim, COLOURS, Do, FOUNDER, FOUNDING, Guild, Here, NAME, Rank, TAG, Where, Wing},
    hideout::have,
    hideout_page::{Press, Until, needs_line, picture, press, row, rule, small},
};
use crate::{
    fonts,
    inventory_ui::Scroller,
    items::{Grid, Inventory, ItemId},
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Screen},
};
use bevy::{
    input::{ButtonState, keyboard::{Key, KeyboardInput}},
    prelude::*,
    text::LetterSpacing,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    People,
    Wing(Wing),
    Week,
    Colours,
    Log,
}

/// Which box what you type goes in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Field {
    #[default]
    None,
    Name,
    Tag,
    /// Somebody's name, or the short of a guild's.
    Who,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Open {
    pub tab: Tab,
    field: Field,
    pub(super) name: String,
    pub(super) tag: String,
    pub(super) who: String,
    /// Something that wants pressing twice.
    sure: Option<Tap>,
}

impl Open {
    pub fn at(tab: Tab) -> Self {
        Open { tab, ..default() }
    }

    fn boxed(&mut self) -> Option<(&mut String, usize)> {
        match self.field {
            Field::None => None,
            Field::Name => Some((&mut self.name, NAME)),
            Field::Tag => Some((&mut self.tag, TAG)),
            Field::Who => Some((&mut self.who, 24)),
        }
    }
}

/// People are said by where they come in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Open,
    Shut,
    Tab(Tab),
    Type(Field),
    Hall,
    Found,
    Knock,
    Invite,
    Answer(u32, bool),
    Let(u8, bool),
    Out(u8),
    Rank(u8, Rank),
    Hand(Wing),
    Help(u8),
    Build(Wing),
    Stores(bool),
    Mark(u8),
    Colour(u8),
}

/// What it comes to, for the server.
fn wanted(t: Tap, o: &Open, g: Option<&Guild>) -> Option<Do> {
    let who = |n: u8| g.and_then(|g| g.who.get(n as usize)).map(|m| m.name.clone());
    Some(match t {
        Tap::Found => Do::Found { name: o.name.clone(), tag: o.tag.clone() },
        Tap::Knock => Do::Knock(o.who.trim().to_uppercase()),
        Tap::Invite => Do::Invite(o.who.trim().into()),
        Tap::Answer(id, yes) => Do::Answer(id, yes),
        Tap::Let(n, yes) => Do::Let(g?.asking.get(n as usize)?.clone(), yes),
        Tap::Out(n) => Do::Out(who(n)?),
        Tap::Rank(n, r) => Do::Rank(who(n)?, r),
        Tap::Hand(w) => Do::Hand(w),
        Tap::Help(n) => Do::Help(n),
        Tap::Build(w) => Do::Build(w),
        Tap::Stores(on) => Do::Open(on),
        Tap::Mark(mark) => Do::Mark { mark, colour: g?.colour },
        Tap::Colour(colour) => Do::Mark { mark: g?.mark, colour },
        Tap::Open | Tap::Shut | Tap::Tab(_) | Tap::Type(_) | Tap::Hall => return None,
    })
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids, scrolls: &mut crate::inventory_ui::Scrolls) {
    let twice = matches!(t, Tap::Out(_) | Tap::Rank(_, Rank::Head));
    let Some(o) = &mut raids.board else {
        if t == Tap::Open {
            raids.board = Some(default());
        }
        return;
    };
    if twice && o.sure != Some(t) {
        o.sure = Some(t);
        return;
    }
    o.sure = None;
    match t {
        Tap::Shut => raids.board = None,
        Tap::Tab(tab) => {
            if o.tab != tab {
                scrolls.0[5] = 0.0;
            }
            (o.tab, o.field) = (tab, Field::None);
        }
        Tap::Type(f) => o.field = f,
        Tap::Hall => {
            raids.board = None;
            raids.place = Where::Hall;
            raids.walking = true;
        }
        _ => {
            let d = wanted(t, o, raids.circle.guild.as_ref());
            if matches!(t, Tap::Invite | Tap::Knock) {
                (o.who, o.field) = (String::new(), Field::None);
            }
            if let (Some(d), Some(l)) = (d, line) {
                ask(l, &Ask::Guild(d));
            }
        }
    }
}

/// What's typed goes in whichever box was pressed last.
pub fn typing(mut keys: MessageReader<KeyboardInput>, mut raids: ResMut<Raids>, mut menu: ResMut<Menu>) {
    let on = menu.screen == Screen::Online && raids.board.as_ref().is_some_and(|b| b.field != Field::None);
    if !on {
        keys.clear();
        return;
    }
    for k in keys.read().filter(|k| k.state == ButtonState::Pressed) {
        let Some(o) = &mut raids.board else { return };
        let caps = o.field == Field::Tag;
        let Some((s, most)) = o.boxed() else { return };
        match &k.logical_key {
            Key::Character(c) if s.chars().count() + c.chars().count() <= most && c.chars().all(|c| c.is_ascii_graphic()) => s.push_str(&if caps { c.to_uppercase() } else { c.to_string() }),
            Key::Space if !caps && !s.is_empty() && s.len() < most => s.push(' '),
            Key::Backspace => _ = s.pop(),
            Key::Tab => o.field = if o.field == Field::Name { Field::Tag } else { o.field },
            Key::Enter => o.field = Field::None,
            _ => continue,
        }
        menu.touch();
    }
}

/// One side of the page: so wide, or whatever's left.
fn panel<'a>(p: &'a mut ChildSpawnerCommands, wide: Option<f32>) -> bevy::ecs::system::EntityCommands<'a> {
    let size = match wide {
        Some(w) => Node { width: px(w), flex_shrink: 0.0, ..default() },
        None => Node { flex_grow: 1.0, flex_basis: px(0), ..default() },
    };
    p.spawn((
        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(if wide.is_some() { 1 } else { 6 }), border: UiRect::all(px(1)), min_height: px(0), ..size },
        BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
    ))
}

/// The guild's mark in its colour, for a page.
pub fn badge(p: &mut ChildSpawnerCommands, art: &AssetServer, (mark, colour): (u8, u8), size: f32) {
    let c = COLOURS[colour as usize % COLOURS.len()].1;
    let pale = colour as usize % COLOURS.len() == 7;
    let r = super::hall::mark(mark);
    p.spawn((Node { width: px(size), height: px(size), padding: UiRect::all(px(size * 0.1)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgb_from_array(c.map(|c| c.powf(1.0 / 2.2)))))).with_child((
        ImageNode { image: art.load("signs/marks.png"), rect: Some(Rect::from_corners(r.min * 1024.0, r.max * 1024.0)), color: if pale { Color::srgb(0.07, 0.07, 0.07) } else { Color::srgb(0.93, 0.91, 0.84) }, ..default() },
        Node { width: percent(100), height: percent(100), ..default() },
    ));
}

fn tab(p: &mut ChildSpawnerCommands, name: &str, note: &str, on: bool, t: Tab) {
    p.spawn((
        Interaction::default(),
        bevy::ui::FocusPolicy::Block,
        Btn::Hide(Press::Guild(Tap::Tab(t))),
        Node { padding: UiRect::axes(px(10), px(4)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, ..default() },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_children(|r| {
        r.spawn((Text::new(name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.0), TextColor(if on { ACCENT } else { INK })));
        r.spawn((Text::new(note), fonts::regular(13.0), TextColor(DIM)));
    });
}

fn head(p: &mut ChildSpawnerCommands, s: &str) {
    p.spawn((Text::new(s.to_uppercase()), fonts::bold(11.0), LetterSpacing::Px(1.5), TextColor(DIM), Node { margin: UiRect::new(px(4), px(0), px(12), px(2)), flex_shrink: 0.0, ..default() }));
}

/// Somewhere to type.
fn field(p: &mut ChildSpawnerCommands, o: &Open, f: Field, s: &str, hint: &str, wide: f32) {
    let on = o.field == f;
    let shown = if s.is_empty() && !on { hint.into() } else { format!("{s}{}", if on { "_" } else { "" }) };
    p.spawn((Node { width: px(wide), border: UiRect::bottom(px(1)), flex_shrink: 0.0, ..default() }, BorderColor::all(if on { ACCENT } else { DIM.with_alpha(0.4) }), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)))).with_children(|p| {
        p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Guild(Tap::Type(f))), Node { flex_grow: 1.0, padding: UiRect::axes(px(12), px(8)), ..default() }, BackgroundColor(Color::NONE)))
            .with_child((Text::new(shown), fonts::regular(16.0), TextLayout::no_wrap(), TextColor(if s.is_empty() && !on { DIM } else { INK })));
    });
}

/// A bar that's so far along.
fn far(p: &mut ChildSpawnerCommands, share: f32) {
    p.spawn((Node { height: px(4), flex_shrink: 0.0, margin: UiRect::vertical(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_child((Node { width: percent(share.clamp(0.0, 1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(ACCENT)));
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, o: &Open, down: f32, art: &AssetServer) {
    let empty = Grid::new(1, 1);
    let stash = raids.stash.as_ref().unwrap_or(&empty);
    let level = after::level(raids.xp).0 as u8;
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(28), px(20)), flex_direction: FlexDirection::Column, row_gap: px(14), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.88)))).with_children(|root| {
        let Some(g) = &raids.circle.guild else { return none(root, raids, inv, stash, level, o) };
        root.spawn(Node { height: px(60), column_gap: px(16), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            badge(r, art, (g.mark, g.colour), 60.0);
            r.spawn((Text::new(g.name.to_uppercase()), fonts::title(44.0), LetterSpacing::Px(4.0), TextLayout::no_wrap(), TextColor(INK)));
            r.spawn(Node { width: px(300), flex_direction: FlexDirection::Column, margin: UiRect::left(px(14)), ..default() }).with_children(|c| {
                let (l, into, of) = guild::level(g.xp);
                c.spawn(small(if of == 0 { format!("[{}]   Level {l}", g.tag) } else { format!("[{}]   Level {l}   {into} of {of}", g.tag) }, DIM));
                far(c, if of == 0 { 1.0 } else { into as f32 / of as f32 });
            });
            r.spawn((small(raids.said.clone().unwrap_or_default(), ACCENT), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
            if raids.place != Where::Hall {
                press(r, "GO TO THE HALL", Some(Press::Guild(Tap::Hall)));
            }
            press(r, "BACK", Some(Press::Guild(Tap::Shut)));
        });
        root.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(12), ..default() }).with_children(|page| {
        panel(page, Some(290.0)).with_children(|p| {
            tab(p, "People", &format!("{}/{}", g.who.len(), g.room()), o.tab == Tab::People, Tab::People);
            tab(p, "This week", &format!("{}/{}", g.jobs.iter().filter(|j| j.over()).count(), g.jobs.len()), o.tab == Tab::Week, Tab::Week);
            tab(p, "Colours", "", o.tab == Tab::Colours, Tab::Colours);
            tab(p, "What's happened", "", o.tab == Tab::Log, Tab::Log);
            head(p, "In the hall");
            for w in Wing::ALL {
                let l = g.level(w);
                let note = if g.rising.iter().any(|r| r.0 == w) { "Going up".into() } else if l == 0 { "Not built".into() } else { format!("Level {l}") };
                tab(p, w.name(), &note, o.tab == Tab::Wing(w), Tab::Wing(w));
            }
        });
        panel(page, None).with_children(|p| {
            let can = |d: Do| g.may(&d, &raids.name, level, inv, stash);
            let does = |t: Tap| wanted(t, o, Some(g)).filter(|d| can(d.clone()).is_ok()).map(|_| Press::Guild(t));
            let ask_twice = |p: &mut ChildSpawnerCommands, label: &str, t: Tap| {
                if let Some(w) = does(t) {
                    press(p, if o.sure == Some(t) { "SURE?" } else { label }, Some(w));
                }
            };
            match o.tab {
                Tab::People => {
                    let officer = g.rank(&raids.name) >= Some(Rank::Officer);
                    if officer {
                        p.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                            field(r, o, Field::Who, &o.who, "Somebody's name", 300.0);
                            press(r, "ASK THEM TO JOIN", if o.who.trim().len() >= 2 { does(Tap::Invite) } else { None });
                            if g.who.len() >= g.room() {
                                r.spawn(small("It's full. Dig the passage further.", DIM));
                            }
                        });
                    }
                    p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(3), min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                        for (n, name) in g.asking.iter().enumerate() {
                            row(p, |r| {
                                r.spawn((small(format!("{name} would like to join"), ACCENT), Node { flex_grow: 1.0, ..default() }));
                                press(r, "LET THEM IN", does(Tap::Let(n as u8, true)));
                                press(r, "NO", does(Tap::Let(n as u8, false)));
                            });
                        }
                        for (n, m) in g.who.iter().enumerate() {
                            let n = n as u8;
                            row(p, |r| {
                                let (c, is) = match m.here {
                                    Here::Off => (DIM.with_alpha(0.6), "Away"),
                                    Here::In => (Color::srgb(0.45, 0.78, 0.42), "Here"),
                                    Here::Hall => (Color::srgb(0.45, 0.78, 0.42), "In the hall"),
                                    Here::Raid => (Color::srgb(0.90, 0.62, 0.26), "On a raid"),
                                };
                                r.spawn((Node { width: px(8), height: px(8), border_radius: BorderRadius::all(px(4)), flex_shrink: 0.0, ..default() }, BackgroundColor(c)));
                                r.spawn((small(m.name.clone(), if m.name == raids.name { ACCENT } else { INK }), Node { width: px(230), flex_shrink: 0.0, ..default() }));
                                r.spawn((small(is, DIM), Node { width: px(130), flex_shrink: 0.0, ..default() }));
                                r.spawn((small(format!("{}, level {}", m.rank.name(), m.level), DIM), Node { width: px(190), flex_shrink: 0.0, ..default() }));
                                r.spawn((small(format!("Put in {} notes' worth", m.gave), DIM), Node { flex_grow: 1.0, ..default() }));
                                match m.rank {
                                    Rank::Member => ask_twice(r, "MAKE OFFICER", Tap::Rank(n, Rank::Officer)),
                                    Rank::Officer => {
                                        ask_twice(r, "MAKE MEMBER", Tap::Rank(n, Rank::Member));
                                        ask_twice(r, "MAKE HEAD", Tap::Rank(n, Rank::Head));
                                    }
                                    Rank::Head => {}
                                }
                                ask_twice(r, if m.name == raids.name { "LEAVE" } else { "PUT OUT" }, Tap::Out(n));
                            });
                        }
                        for name in &g.asked {
                            row(p, |r| _ = r.spawn(small(format!("{name} has been asked, and hasn't said"), DIM)));
                        }
                    });
                }
                Tab::Wing(w) => wing(p, raids, g, w, inv, stash, &does),
                Tab::Week => {
                    let left = ((g.week as u64 + 1) * 7 * 86_400).saturating_sub(3 * 86_400);
                    p.spawn((Text::new("THIS WEEK"), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
                    p.spawn((small(format!("{} left", needs_line(left.saturating_sub(raids.now()))), DIM), Until(left, "New ones in ")));
                    for (n, j) in g.jobs.iter().enumerate() {
                        rule(p);
                        p.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                            if let Aim::Hand(id) = j.aim {
                                picture(r, id, 1.0);
                            }
                            r.spawn((Text::new(j.says()), fonts::with(&fonts::TITLE_MEDIUM, 21.0), TextColor(if j.over() { DIM } else { INK }), Node { flex_grow: 1.0, ..default() }));
                            r.spawn(small(if j.over() { "Done".into() } else { format!("{}/{}", j.done, j.need) }, ACCENT));
                            if matches!(j.aim, Aim::Hand(_)) {
                                press(r, "HAND IN", does(Tap::Help(n as u8)));
                            }
                        });
                        far(p, j.done as f32 / j.need.max(1) as f32);
                        p.spawn(small(format!("The guild learns {}. {} notes between whoever helped: yours comes to {}.", j.xp, j.pay, j.share(&raids.name)), DIM));
                        if !j.by.is_empty() {
                            p.spawn(small(j.by.iter().map(|(who, n)| format!("{who} {n}")).collect::<Vec<_>>().join("    "), DIM));
                        }
                    }
                }
                Tab::Colours => {
                    p.spawn((Text::new("COLOURS"), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
                    p.spawn(small(if g.rank(&raids.name) == Some(Rank::Head) { "They go up in the hall, on every door that's yours, and on any banner you hang." } else { "It's for whoever's Head to choose." }, DIM));
                    let square = |p: &mut ChildSpawnerCommands, at: (u8, u8), on: bool, t: Tap| {
                        p.spawn((Node { border: UiRect::all(px(3)), ..default() }, BorderColor::all(if on { ACCENT } else { Color::NONE }))).with_children(|p| {
                            p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Guild(t)), Node { padding: UiRect::all(px(3)), ..default() }, BackgroundColor(Color::NONE))).with_children(|p| badge(p, art, at, 96.0));
                        });
                    };
                    let wrap = || Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), max_width: px(910), flex_shrink: 0.0, margin: UiRect::top(px(10)), ..default() };
                    p.spawn(wrap()).with_children(|p| (0..16).for_each(|m| square(p, (m, g.colour), m == g.mark, Tap::Mark(m))));
                    p.spawn(wrap()).with_children(|p| (0..COLOURS.len() as u8).for_each(|c| square(p, (g.mark, c), c == g.colour, Tap::Colour(c))));
                }
                Tab::Log => {
                    p.spawn((Text::new("WHAT'S HAPPENED"), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
                    p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(5), min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                        for (at, s) in g.log.iter().rev() {
                            p.spawn(Node { column_gap: px(16), flex_shrink: 0.0, ..default() }).with_children(|r| {
                                r.spawn((small(ago(raids.now().saturating_sub(*at)), DIM), Node { width: px(110), flex_shrink: 0.0, ..default() }));
                                r.spawn(small(s.clone(), INK));
                            });
                        }
                    });
                }
            }
        });
        });
    });
}

fn ago(secs: u64) -> String {
    match secs {
        0..60 => "Just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..172_800 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86_400),
    }
}

fn wing(p: &mut ChildSpawnerCommands, raids: &Raids, g: &Guild, w: Wing, inv: &Inventory, stash: &Grid, does: &dyn Fn(Tap) -> Option<Press>) {
    let l = g.level(w);
    p.spawn((Text::new(w.name().to_uppercase()), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
    p.spawn(small(w.says(), DIM));
    for (n, s) in w.steps().iter().enumerate() {
        let (at, on) = (n as u8 + 1, n < l as usize);
        p.spawn(Node { column_gap: px(12), flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn((small(format!("Level {at}"), if on { ACCENT } else { DIM }), Node { width: px(64), flex_shrink: 0.0, ..default() }));
            r.spawn(small(s.gives, if on { INK } else { DIM }));
        });
    }
    if w == Wing::Stores && l > 0 {
        rule(p);
        p.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn((small(if g.open { "Anybody can take things out." } else { "Only officers can take things out. Anybody can put things in." }, INK), Node { flex_grow: 1.0, ..default() }));
            press(r, if g.open { "OFFICERS ONLY" } else { "LET ANYBODY" }, does(Tap::Stores(!g.open)));
        });
    }
    rule(p);
    if let Some((_, at)) = g.rising.iter().find(|r| r.0 == w) {
        p.spawn((small(format!("Done in {}", needs_line(at.saturating_sub(raids.now()))), ACCENT), Until(*at, "Done in ")));
        return;
    }
    let Some(s) = g.next(w) else {
        p.spawn(small("That's as good as it gets.", DIM));
        return;
    };
    p.spawn((Text::new(format!("LEVEL {}", l + 1)), fonts::with(&fonts::TITLE_MEDIUM, 21.0), LetterSpacing::Px(1.0), TextColor(INK)));
    let far_on = guild::level(g.xp).0;
    if far_on < s.rank {
        p.spawn(small(format!("The guild has to be level {} for this. It's {far_on}.", s.rank), Color::srgb(0.80, 0.42, 0.34)));
    }
    far(p, g.share(w));
    for (id, n) in s.needs {
        let (in_, yours) = (g.given(w, *id).min(*n), have(*id, inv, stash));
        row(p, |r| {
            picture(r, *id, if in_ == *n { 0.45 } else { 1.0 });
            r.spawn((small(id.def().name, if in_ == *n { DIM } else { INK }), Node { width: px(260), flex_shrink: 0.0, ..default() }));
            r.spawn((small(format!("{in_}/{n} handed in"), if in_ == *n { ACCENT } else { INK }), Node { width: px(190), flex_shrink: 0.0, ..default() }));
            r.spawn(small(if in_ == *n { String::new() } else { format!("You have {yours}") }, DIM));
        });
    }
    p.spawn(small(format!("Anybody can hand things in. It takes {} once it's started.", needs_line(s.secs as u64)), DIM));
    p.spawn(Node { column_gap: px(8), flex_shrink: 0.0, ..default() }).with_children(|r| {
        press(r, "HAND IN WHAT YOU HAVE", does(Tap::Hand(w)));
        press(r, "START ON IT", does(Tap::Build(w)));
    });
}

/// The page for somebody who isn't in one.
fn none(page: &mut ChildSpawnerCommands, raids: &Raids, inv: &Inventory, stash: &Grid, level: u8, o: &Open) {
    page.spawn(Node { height: px(60), column_gap: px(16), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
        r.spawn((Text::new("GUILD"), fonts::title(44.0), LetterSpacing::Px(4.0), TextColor(INK)));
        r.spawn(small("A hall between you, with a door in it to everybody's hideout.", DIM));
        r.spawn((small(raids.said.clone().unwrap_or_default(), ACCENT), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
        press(r, "BACK", Some(Press::Guild(Tap::Shut)));
    });
    panel(page, None).with_children(|p| {
        if !raids.circle.asked.is_empty() {
            head(p, "You've been asked");
            for (id, name) in &raids.circle.asked {
                row(p, |r| {
                    r.spawn((small(name.clone(), INK), Node { flex_grow: 1.0, ..default() }));
                    press(r, "JOIN", Some(Press::Guild(Tap::Answer(*id, true))));
                    press(r, "NO THANKS", Some(Press::Guild(Tap::Answer(*id, false))));
                });
            }
        }
        head(p, "Ask to join one");
        p.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            field(r, o, Field::Who, &o.who, "The short of its name", 300.0);
            press(r, "ASK", (o.who.trim().len() >= 2).then_some(Press::Guild(Tap::Knock)));
        });
        if let Some(n) = &raids.circle.knocked {
            p.spawn(small(format!("You've asked {n}. It's for them to say."), DIM));
        }
        head(p, "Start one");
        p.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            field(r, o, Field::Name, &o.name, "What it's called", 300.0);
            field(r, o, Field::Tag, &o.tag, "For short", 110.0);
        });
        let money = have(ItemId::Cash, inv, stash);
        let good = guild::named(&o.name, &o.tag);
        let able = level >= FOUNDER && money >= FOUNDING;
        p.spawn(small(format!("It costs {FOUNDING} notes (you have {money}), and you've to be level {FOUNDER} (you're level {level})."), if able { DIM } else { Color::srgb(0.80, 0.42, 0.34) }));
        if let (Err(e), false) = (&good, o.name.is_empty() && o.tag.is_empty()) {
            p.spawn(small(e.clone(), DIM));
        }
        p.spawn(Node::default()).with_children(|r| press(r, "START IT", (able && good.is_ok()).then_some(Press::Guild(Tap::Found))));
        p.spawn((small("There's room for five of you to begin with, and for sixteen once the passage has been dug right along. What you put in the hall together does everybody in it some good: less of a wait to go in as a scav, quicker making, cheaper repairs, a smaller market fee.", DIM), Node { margin: UiRect::top(px(14)), max_width: px(620), ..default() }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_says_who_it_means() {
        let who = ["Ann", "Bo"].map(|n| guild::Member { name: n.into(), ..default() }).to_vec();
        let g = Guild { who, asking: vec!["Cy".into()], mark: 3, colour: 2, ..default() };
        let o = Open { who: " di ".into(), name: "Red Stags".into(), tag: "RS".into(), ..default() };
        assert_eq!(wanted(Tap::Out(1), &o, Some(&g)), Some(Do::Out("Bo".into())));
        assert_eq!(wanted(Tap::Out(9), &o, Some(&g)), None);
        assert_eq!(wanted(Tap::Let(0, true), &o, Some(&g)), Some(Do::Let("Cy".into(), true)));
        assert_eq!(wanted(Tap::Knock, &o, None), Some(Do::Knock("DI".into())));
        assert_eq!(wanted(Tap::Invite, &o, Some(&g)), Some(Do::Invite("di".into())));
        assert_eq!(wanted(Tap::Colour(5), &o, Some(&g)), Some(Do::Mark { mark: 3, colour: 5 }));
        assert_eq!(wanted(Tap::Shut, &o, Some(&g)), None);
    }
}
