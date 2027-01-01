//! The page for friends: your squad and everybody you know down the side, and what's been said beside
//! them.

#![allow(deprecated)]

use super::{
    Ask, Raids, ask,
    ground::GROUNDS,
    guild::Here,
    hideout_page::{Press, press, row, small},
    mates::{Do, KEPT, LONGEST, Mate, Mine, SQUAD, Said, With},
    rules::As,
};
use crate::{
    fonts,
    inventory_ui::Scroller,
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, Menu, Rests, Screen},
};
use bevy::{
    input::{ButtonState, keyboard::{Key, KeyboardInput}},
    prelude::*,
    text::LetterSpacing,
};

/// Which box what you type goes in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Field {
    None,
    /// Somebody's name.
    Who,
    #[default]
    Say,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Open {
    field: Field,
    pub(super) who: String,
    pub(super) words: String,
    /// Who you're talking to.
    pub(super) with: Option<With>,
    /// Something that wants pressing twice.
    sure: Option<Tap>,
    /// Whoever you'd rather not hear from, listed instead.
    shut: bool,
}

impl Open {
    pub(super) fn to(with: With, words: &str) -> Self {
        Open { with: Some(with), words: words.into(), ..default() }
    }
}

/// People are said by where they come in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tap {
    Open,
    Shut,
    Type(Field),
    Add,
    Answer(u8, bool),
    /// Somebody who's asked, and won't be again.
    Never(u8),
    Join(u8, bool),
    Squad,
    Guild,
    Friend(u8),
    Bring(u8),
    /// The same, for somebody in your guild.
    BringMate(u8),
    Drop(u8),
    Block(u8),
    Unblock(u8),
    Blocked(bool),
    Out(u8),
    Unbring(u8),
    Leave,
    Ready(bool),
    Send,
}

/// What it comes to, for the server.
fn wanted(t: Tap, o: &Open, m: &Mine, guild: &[String]) -> Option<Do> {
    let name = |l: &[String], n: u8| l.get(n as usize).cloned();
    let friend = |n: u8| m.friends.get(n as usize).map(|f| f.name.clone());
    Some(match t {
        Tap::Add => Do::Ask(o.who.trim().into()),
        Tap::Answer(n, yes) => Do::Answer(name(&m.asking, n)?, yes),
        Tap::Never(n) => Do::Shut(name(&m.asking, n)?, true),
        Tap::Join(n, yes) => Do::Join(name(&m.invites, n)?, yes),
        Tap::Bring(n) => Do::Bring(friend(n)?),
        Tap::BringMate(n) => Do::Bring(name(guild, n)?),
        Tap::Drop(n) => Do::Drop(friend(n)?),
        Tap::Block(n) => Do::Shut(friend(n)?, true),
        Tap::Unblock(n) => Do::Shut(name(&m.shut, n)?, false),
        Tap::Out(n) => Do::Out(m.squad.get(n as usize)?.name.clone()),
        Tap::Unbring(n) => Do::Out(name(&m.brought, n)?),
        Tap::Leave => Do::Leave,
        Tap::Ready(on) => Do::Ready(on),
        Tap::Send => Do::Say(o.with.clone()?, o.words.clone()),
        Tap::Open | Tap::Shut | Tap::Type(_) | Tap::Squad | Tap::Guild | Tap::Friend(_) | Tap::Blocked(_) => return None,
    })
}

/// Everybody else in your guild who's about.
fn guild(raids: &Raids) -> Vec<String> {
    raids.circle.guild.as_ref().map_or(Vec::new(), |g| g.who.iter().filter(|m| m.name != raids.name && m.here != Here::Off).map(|m| m.name.clone()).collect())
}

pub fn pressed(t: Tap, line: Option<&Line>, raids: &mut Raids, scrolls: &mut crate::inventory_ui::Scrolls) {
    if t == Tap::Open {
        // Whoever's said something, or else whoever you're off with.
        let with = raids.unread.first().cloned().or((!raids.mates.squad.is_empty()).then_some(With::Squad)).or(raids.mates.friends.first().map(|f| With::One(f.name.clone())));
        raids.pals = Some(Open { with: with.clone(), ..default() });
        raids.unread.retain(|u| Some(u) != with.as_ref());
        scrolls.0[5] = 0.0;
        return;
    }
    // (Being ready's asked about from elsewhere too.)
    let all = guild(raids);
    let mut lone = Open::default();
    let up = raids.pals.is_some();
    let o = raids.pals.as_mut().unwrap_or(&mut lone);
    if matches!(t, Tap::Drop(_) | Tap::Block(_)) && o.sure != Some(t) {
        o.sure = Some(t);
        return;
    }
    o.sure = None;
    let to = match t {
        Tap::Squad => Some(With::Squad),
        Tap::Guild => Some(With::Guild),
        Tap::Friend(n) => raids.mates.friends.get(n as usize).map(|f| With::One(f.name.clone())),
        _ => None,
    };
    if let Some(to) = to {
        (o.with, o.field, o.words) = (Some(to.clone()), Field::Say, String::new());
        raids.unread.retain(|u| *u != to);
        return;
    }
    match t {
        Tap::Shut => return raids.pals = None,
        Tap::Type(f) => return o.field = f,
        Tap::Blocked(on) => return o.shut = on,
        _ => {}
    }
    let d = wanted(t, o, &raids.mates, &all);
    match t {
        Tap::Add => (o.who, o.field) = (String::new(), Field::Say),
        Tap::Send => o.words = String::new(),
        Tap::Join(_, true) => o.with = Some(With::Squad),
        _ => {}
    }
    if !up {
        raids.pals = None;
    }
    if let (Some(d), Some(l)) = (d, line) {
        ask(l, &Ask::Mates(d));
    }
}

/// Something's been said, or that's everything there's been. What of it there is to make anything of.
pub fn heard(raids: &mut Raids, all: bool, said: Vec<Said>) -> Vec<Said> {
    let reading = |r: &Raids, w: &With| r.pals.as_ref().is_some_and(|p| p.with.as_ref() == Some(w));
    if all {
        // Anything newer than what you'd had, from somebody else. (With nothing yet, whatever anybody's
        // left for you to find.)
        let had = raids.talk.iter().map(|s| s.at).max();
        for s in said.iter().filter(|s| s.from != raids.name && match had { Some(h) => s.at > h, None => matches!(s.with, With::One(_)) }) {
            if !raids.unread.contains(&s.with) && !reading(raids, &s.with) {
                raids.unread.push(s.with.clone());
            }
        }
        raids.talk = said;
        raids.unread.retain(|u| raids.talk.iter().any(|s| s.with == *u));
        return Vec::new();
    }
    let mut new = Vec::new();
    for s in said {
        if s.from != raids.name && !reading(raids, &s.with) {
            if !raids.unread.contains(&s.with) {
                raids.unread.push(s.with.clone());
            }
            new.push(s.clone());
        }
        raids.talk.push(s);
    }
    // (No more of any of it than the server has.)
    if raids.talk.len() > KEPT * 12 {
        raids.talk.drain(..KEPT);
    }
    new
}

/// What's typed goes in whichever box was pressed last.
pub fn typing(mut keys: MessageReader<KeyboardInput>, mut raids: ResMut<Raids>, mut menu: ResMut<Menu>, line: Option<Res<Line>>, mut scrolls: ResMut<crate::inventory_ui::Scrolls>) {
    let on = menu.screen == Screen::Online && raids.pals.as_ref().is_some_and(|b| b.field == Field::Who || b.field == Field::Say && b.with.is_some());
    if !on {
        keys.clear();
        return;
    }
    let all: Vec<KeyboardInput> = keys.read().filter(|k| k.state == ButtonState::Pressed).cloned().collect();
    for k in all {
        let Some(o) = &mut raids.pals else { return };
        let (s, most) = match o.field {
            Field::Who => (&mut o.who, 24),
            Field::Say => (&mut o.words, LONGEST),
            Field::None => return,
        };
        let n = s.chars().count();
        match &k.logical_key {
            Key::Character(c) if n + c.chars().count() <= most && !c.chars().any(char::is_control) => s.push_str(c),
            Key::Space if n > 0 && n < most => s.push(' '),
            Key::Backspace => _ = s.pop(),
            Key::Enter => {
                let t = if o.field == Field::Who { Tap::Add } else { Tap::Send };
                if !s.trim().is_empty() {
                    pressed(t, line.as_deref(), &mut raids, &mut scrolls);
                }
            }
            _ => continue,
        }
        menu.touch();
    }
}

/// Where somebody is, and what colour to say it in.
fn state(h: Here) -> (&'static str, Color) {
    match h {
        Here::Off => ("Away", DIM.with_alpha(0.6)),
        Here::In | Here::Hall => ("Here", Color::srgb(0.55, 0.76, 0.47)),
        Here::Raid => ("In a raid", ACCENT),
    }
}

fn head(p: &mut ChildSpawnerCommands, s: &str) {
    p.spawn((Text::new(s.to_uppercase()), fonts::bold(11.0), LetterSpacing::Px(1.5), TextColor(DIM), Node { margin: UiRect::new(px(4), px(0), px(10), px(2)), flex_shrink: 0.0, ..default() }));
}

fn panel(node: Node) -> impl Bundle {
    (
        Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(4), border: UiRect::all(px(1)), min_height: px(0), ..node },
        BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
    )
}

/// Somewhere to type.
fn field(p: &mut ChildSpawnerCommands, o: &Open, f: Field, s: &str, hint: &str, grow: bool) {
    let on = o.field == f;
    let shown = if s.is_empty() && !on { hint.into() } else { format!("{s}{}", if on { "_" } else { "" }) };
    p.spawn((Node { border: UiRect::bottom(px(1)), flex_grow: 1.0, flex_basis: px(0), min_width: px(if grow { 0 } else { 200 }), overflow: Overflow::clip(), ..default() }, BorderColor::all(if on { ACCENT } else { DIM.with_alpha(0.4) }), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)))).with_children(|p| {
        p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Mates(Tap::Type(f))), Node { flex_grow: 1.0, padding: UiRect::axes(px(12), px(8)), ..default() }, BackgroundColor(Color::NONE)))
            .with_child((Text::new(shown), fonts::regular(16.0), TextColor(if s.is_empty() && !on { DIM } else { INK })));
    });
}

/// Something in the list to talk to: what it's called, how it is, and whether you've not read it.
fn line(p: &mut ChildSpawnerCommands, name: &str, note: &str, c: Color, on: bool, new: bool, t: Tap) {
    p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(Press::Mates(t)), Node { padding: UiRect::axes(px(10), px(6)), border: UiRect::left(px(3)), column_gap: px(8), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }, Rests::one(on))).with_children(|r| {
        r.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(name.to_string()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(0.8), TextLayout::no_wrap(), TextColor(if on { ACCENT } else { INK })));
            if new {
                r.spawn((Node { width: px(8), height: px(8), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(Color::srgb(0.72, 0.30, 0.22))));
            }
        });
        r.spawn((small(note, c), TextLayout::no_wrap()));
    });
}

/// Where the squad's going, if whoever leads it has said.
pub fn off_to(m: &Mine, me: &str) -> Option<String> {
    let (map, is) = m.to?;
    let g = GROUNDS.get(map as usize)?;
    let who = if m.leads(me) { "You've".to_string() } else { format!("{} has", m.squad.first()?.name) };
    Some(format!("{who} picked {}{}.", g.name, if is == As::Scav { ", as scavs" } else { "" }))
}

/// Somebody in your squad, in a small box of their own.
pub fn chip(p: &mut ChildSpawnerCommands, m: &Mate, leads: bool) {
    let (say, c) = if leads { ("Leading", ACCENT) } else if m.here == Here::Raid { ("In a raid", ACCENT) } else if m.ready { ("Ready", Color::srgb(0.55, 0.76, 0.47)) } else { ("Not ready", DIM) };
    p.spawn((Node { width: px(118), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(10), px(5)), border: UiRect::bottom(px(2)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.012)), BorderColor::all(c))).with_children(|b| {
        b.spawn((Text::new(m.name.clone()), fonts::with(&fonts::TITLE_MEDIUM, 17.0), TextLayout::no_wrap(), TextColor(INK)));
        b.spawn((Text::new(say), fonts::regular(12.5), TextColor(c)));
    });
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, o: &Open, down: f32) {
    let m = &raids.mates;
    let new = |w: &With| raids.unread.contains(w);
    let does = |t: Tap| Some(Press::Mates(t));
    let leads = m.leads(&raids.name);
    let room = m.squad.len().max(1) + m.brought.len() < SQUAD;
    let in_it = |n: &String| m.squad.iter().any(|s| s.name == *n) || m.brought.contains(n);
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(28), px(20)), flex_direction: FlexDirection::Column, row_gap: px(14), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.88)))).with_children(|root| {
        root.spawn(Node { height: px(56), column_gap: px(18), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn((Text::new("FRIENDS"), fonts::title(44.0), LetterSpacing::Px(4.0), TextColor(INK)));
            let on = m.friends.iter().filter(|f| f.here != Here::Off).count();
            r.spawn(small(format!("{on} of {} about", m.friends.len()), DIM));
            r.spawn((small(raids.said.clone().unwrap_or_default(), ACCENT), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
            press(r, "BACK", does(Tap::Shut));
        });
        root.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(12), ..default() }).with_children(|page| {
            page.spawn(panel(Node { width: px(480), flex_shrink: 0.0, ..default() })).with_children(|p| {
                for (n, who) in m.invites.iter().enumerate() {
                    row(p, |r| {
                        r.spawn((small(format!("{who} wants you in their squad"), ACCENT), Node { flex_grow: 1.0, ..default() }));
                        press(r, "JOIN", does(Tap::Join(n as u8, true)));
                        press(r, "NO", does(Tap::Join(n as u8, false)));
                    });
                }
                line(p, "Your squad", &if m.squad.is_empty() { "Nobody but you".into() } else { format!("{} of {SQUAD}", m.squad.len()) }, DIM, o.with == Some(With::Squad), new(&With::Squad), Tap::Squad);
                if let Some(g) = &raids.circle.guild {
                    let on = g.who.iter().filter(|w| w.here != Here::Off).count();
                    line(p, &g.name, &format!("{on} of {} about", g.who.len()), DIM, o.with == Some(With::Guild), new(&With::Guild), Tap::Guild);
                }
                head(p, "Friends");
                p.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_direction: FlexDirection::Column, row_gap: px(2), min_height: px(0), flex_grow: 1.0, flex_basis: px(0), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                    if o.shut {
                        for (n, who) in m.shut.iter().enumerate() {
                            row(p, |r| {
                                r.spawn((small(who.clone(), INK), Node { flex_grow: 1.0, ..default() }));
                                press(r, "HEAR FROM THEM AGAIN", does(Tap::Unblock(n as u8)));
                            });
                        }
                        return;
                    }
                    for (n, who) in m.asking.iter().enumerate() {
                        let n = n as u8;
                        row(p, |r| {
                            r.spawn((small(format!("{who} would like to be friends"), ACCENT), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
                            press(r, "YES", does(Tap::Answer(n, true)));
                            press(r, "NO", does(Tap::Answer(n, false)));
                            press(r, "NEVER", does(Tap::Never(n)));
                        });
                    }
                    for (n, f) in m.friends.iter().enumerate() {
                        let (say, c) = state(f.here);
                        let with = With::One(f.name.clone());
                        line(p, &f.name, &format!("Level {}   {say}", f.level), c, o.with.as_ref() == Some(&with), new(&with), Tap::Friend(n as u8));
                    }
                    if m.friends.is_empty() && m.asking.is_empty() {
                        p.spawn((small("Nobody yet. Ask somebody by the name they sign in with, and when they've said yes you can talk to them, and go in together.", DIM), Node { margin: UiRect::all(px(8)), ..default() }));
                    }
                    if !m.asked.is_empty() {
                        p.spawn((small(format!("You've asked {}.", m.asked.join(", ")), DIM), Node { margin: UiRect::all(px(8)), ..default() }));
                    }
                });
                p.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, flex_shrink: 0.0, margin: UiRect::top(px(8)), ..default() }).with_children(|r| {
                    field(r, o, Field::Who, &o.who, "Somebody's name", false);
                    press(r, "ASK", (o.who.trim().len() >= 2).then_some(Press::Mates(Tap::Add)));
                    if !m.shut.is_empty() || o.shut {
                        press(r, if o.shut { "FRIENDS" } else { "BLOCKED" }, does(Tap::Blocked(!o.shut)));
                    }
                });
            });
            page.spawn(panel(Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), row_gap: px(8), ..default() })).with_children(|p| {
                let Some(with) = &o.with else {
                    p.spawn(small("Pick somebody to talk to.", DIM));
                    return;
                };
                match with {
                    With::Squad => squad(p, raids, leads, room),
                    With::Guild => {
                        let g = raids.circle.guild.as_ref();
                        p.spawn((Text::new(g.map_or(String::new(), |g| g.name.to_uppercase())), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK)));
                        let all = guild(raids);
                        if leads && room && all.iter().any(|n| !in_it(n)) {
                            p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(4), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                r.spawn(small("Ask into your squad:", DIM));
                                for (n, who) in all.iter().enumerate().filter(|(_, n)| !in_it(n)) {
                                    press(r, &who.to_uppercase(), does(Tap::BringMate(n as u8)));
                                }
                            });
                        }
                    }
                    With::One(who) => {
                        let Some((n, f)) = m.friends.iter().enumerate().find(|(_, f)| f.name == *who) else {
                            p.spawn(small("You're not friends any more.", DIM));
                            return;
                        };
                        let n = n as u8;
                        p.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                            let (say, c) = state(f.here);
                            r.spawn((Text::new(f.name.to_uppercase()), fonts::title(30.0), LetterSpacing::Px(2.0), TextLayout::no_wrap(), TextColor(INK)));
                            r.spawn((small(format!("Level {}   {say}", f.level), c), Node { flex_grow: 1.0, ..default() }));
                            if in_it(&f.name) {
                                r.spawn(small("In your squad", ACCENT));
                            } else {
                                press(r, "ASK INTO SQUAD", (leads && room && f.here != Here::Off).then_some(Press::Mates(Tap::Bring(n))));
                            }
                            let twice = |label: &'static str, t: Tap| if o.sure == Some(t) { "SURE?" } else { label };
                            press(r, twice("REMOVE", Tap::Drop(n)), does(Tap::Drop(n)));
                            press(r, twice("BLOCK", Tap::Block(n)), does(Tap::Block(n)));
                        });
                    }
                }
                p.spawn((Node { height: px(1), margin: UiRect::vertical(px(4)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09))));
                // The newest at the bottom, just over where you type.
                p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, row_gap: px(5), overflow: Overflow::clip(), ..default() }).with_children(|p| {
                    let all: Vec<&Said> = raids.talk.iter().filter(|s| s.with == *with).collect();
                    let from = all.len().saturating_sub(24);
                    let mut last = "";
                    for s in &all[from..] {
                        p.spawn(Node { column_gap: px(14), flex_shrink: 0.0, ..default() }).with_children(|r| {
                            // (Only named when it's somebody else's turn.)
                            let who = if s.from == last { "" } else { &s.from };
                            r.spawn((Text::new(who.to_string()), fonts::bold(14.5), TextLayout::no_wrap(), TextColor(if s.from == raids.name { ACCENT } else { Color::srgb(0.60, 0.72, 0.78) }), Node { width: px(120), flex_shrink: 0.0, overflow: Overflow::clip(), ..default() }));
                            r.spawn((small(s.words.clone(), INK), Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: px(0), ..default() }));
                            r.spawn((small(ago(raids.now().saturating_sub(s.at)), DIM.with_alpha(0.5)), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }));
                        });
                        last = &s.from;
                    }
                    if all.is_empty() {
                        p.spawn(small(if *with == With::Squad && m.squad.len() < 2 { "There's nobody to hear you." } else { "Nothing's been said." }, DIM));
                    }
                });
                p.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
                    field(r, o, Field::Say, &o.words, "Say something", true);
                    press(r, "SAY IT", (!o.words.trim().is_empty()).then_some(Press::Mates(Tap::Send)));
                });
                p.spawn(small("Nothing anybody says is kept once the server's restarted.", DIM.with_alpha(0.45)));
            });
        });
    });
}

fn ago(secs: u64) -> String {
    match secs {
        0..60 => "now".into(),
        60..3600 => format!("{} min", secs / 60),
        _ => format!("{} h", secs / 3600),
    }
}

/// Your squad, and what's to be done about it.
fn squad(p: &mut ChildSpawnerCommands, raids: &Raids, leads: bool, room: bool) {
    let m = &raids.mates;
    let does = |t: Tap| Some(Press::Mates(t));
    p.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|r| {
        r.spawn((Text::new("YOUR SQUAD"), fonts::title(30.0), LetterSpacing::Px(2.0), TextColor(INK), Node { flex_grow: 1.0, ..default() }));
        if !leads {
            let ready = m.squad.iter().any(|s| s.name == raids.name && s.ready);
            press(r, if ready { "NOT READY" } else { "READY" }, does(Tap::Ready(!ready)));
        }
        if !m.squad.is_empty() {
            press(r, "LEAVE IT", does(Tap::Leave));
        }
    });
    if m.squad.is_empty() {
        p.spawn(small(format!("Up to {SQUAD} of you, who go in together and start side by side. Pick a friend who's about, or your guild, and ask."), DIM));
        return;
    }
    for (n, w) in m.squad.iter().enumerate() {
        row(p, |r| {
            let (say, c) = if n == 0 { ("Leading", ACCENT) } else if w.here == Here::Raid { ("In a raid", ACCENT) } else if w.ready { ("Ready", Color::srgb(0.55, 0.76, 0.47)) } else { ("Not ready", DIM) };
            r.spawn((small(w.name.clone(), INK), Node { width: px(200), flex_shrink: 0.0, ..default() }));
            r.spawn((small(format!("Level {}", w.level), DIM), Node { width: px(110), flex_shrink: 0.0, ..default() }));
            r.spawn((small(say, c), Node { flex_grow: 1.0, ..default() }));
            if leads && n > 0 {
                press(r, "PUT THEM OUT", does(Tap::Out(n as u8)));
            }
        });
    }
    for (n, w) in m.brought.iter().enumerate() {
        row(p, |r| {
            r.spawn((small(w.clone(), DIM), Node { width: px(200), flex_shrink: 0.0, ..default() }));
            r.spawn((small("Asked", DIM), Node { flex_grow: 1.0, ..default() }));
            if leads {
                press(r, "NEVER MIND", does(Tap::Unbring(n as u8)));
            }
        });
    }
    let to = off_to(m, &raids.name).unwrap_or_default();
    let who = if leads { "Pick somewhere and go in, and whoever's ready goes with you.".into() } else { format!("Say when you're ready. {} takes you in.", m.squad[0].name) };
    p.spawn(small(format!("{to} {who}{}", if leads && room { " There's room for more." } else { "" }).trim().to_string(), DIM));
}

#[cfg(test)]
mod tests {
    use super::{super::mates::Friend, *};
    use crate::inventory_ui::Scrolls;

    #[test]
    fn what_you_havent_read_is_marked_till_you_have() {
        let mut raids = Raids { name: "Ann".into(), ..default() };
        raids.mates.friends = ["Bo", "Cy"].map(|n| Friend { name: n.into(), ..default() }).into();
        let said = |from: &str, with: With, at: u64| Said { with, from: from.into(), words: "well".into(), at };
        let bo = With::One("Bo".into());
        // Left for you while you were away, and one of your own.
        assert!(heard(&mut raids, true, vec![said("Bo", bo.clone(), 5), said("Ann", With::One("Cy".into()), 6), said("Di", With::Guild, 7)]).is_empty());
        assert_eq!(raids.unread, [bo.clone()]);
        let mut scrolls = Scrolls::default();
        pressed(Tap::Open, None, &mut raids, &mut scrolls);
        assert!(raids.unread.is_empty() && raids.pals.as_ref().unwrap().with == Some(bo.clone()));
        // What they say now, you see. What anybody else does, you're told of.
        assert!(heard(&mut raids, false, vec![said("Bo", bo.clone(), 8), said("Ann", bo.clone(), 9)]).is_empty());
        assert_eq!(heard(&mut raids, false, vec![said("Cy", With::One("Cy".into()), 9)]).len(), 1);
        assert_eq!(raids.unread, [With::One("Cy".into())]);
        pressed(Tap::Friend(1), None, &mut raids, &mut scrolls);
        assert!(raids.unread.is_empty());
        // Back from a raid, only what's new to you's new.
        raids.pals = None;
        heard(&mut raids, true, vec![said("Bo", bo.clone(), 8), said("Di", With::Guild, 20)]);
        assert_eq!(raids.unread, [With::Guild]);
    }

    #[test]
    fn it_takes_two_presses_to_lose_a_friend() {
        let mut raids = Raids { name: "Ann".into(), pals: Some(Open::default()), ..default() };
        raids.mates.friends = vec![Friend { name: "Bo".into(), ..default() }];
        let o = raids.pals.clone().unwrap();
        assert_eq!(wanted(Tap::Drop(0), &o, &raids.mates, &[]), Some(Do::Drop("Bo".into())));
        assert_eq!((wanted(Tap::Drop(3), &o, &raids.mates, &[]), wanted(Tap::Send, &o, &raids.mates, &[])), (None, None));
        pressed(Tap::Drop(0), None, &mut raids, &mut Scrolls::default());
        assert_eq!(raids.pals.unwrap().sure, Some(Tap::Drop(0)));
    }
}
