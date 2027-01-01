//! How everybody who goes on raids is doing, side by side. The server keeps it.

#![allow(deprecated)]

use super::{
    Raids,
    after::level,
    after_page::{Page, Tap},
    record::grouped,
};
use crate::{
    fonts,
    menu::{ACCENT, Btn, DIM, INK, Rests},
};
use bevy::{prelude::*, text::LetterSpacing};
use serde::{Deserialize, Serialize};

/// What they're put in order of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum By {
    #[default]
    Level,
    Raids,
    Out,
    Share,
    Kills,
    Streak,
    Worth,
}

/// How many are shown.
pub const SHOWN: usize = 15;
/// How many raids it takes before how many of them you got out of says anything.
pub const ENOUGH: u32 = 10;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub name: String,
    /// The short of their guild's name.
    pub tag: String,
    pub xp: u32,
    pub raids: u32,
    pub out: u32,
    /// (Of people, theirs and the city's.)
    pub kills: u32,
    pub streak: u32,
    pub worth: u64,
}

impl Row {
    pub fn by(&self, by: By) -> u64 {
        match by {
            By::Level => self.xp as u64,
            By::Raids => self.raids as u64,
            By::Out => self.out as u64,
            By::Share if self.raids < ENOUGH => 0,
            By::Share => self.out as u64 * 10_000 / self.raids as u64,
            By::Kills => self.kills as u64,
            By::Streak => self.streak as u64,
            By::Worth => self.worth,
        }
    }
}

/// The top of it, where you are in it, and how many there are.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Shown {
    pub by: By,
    pub top: Vec<Row>,
    pub you: Option<(u32, Row)>,
    pub of: u32,
}

/// Everybody who's been on one, in order. Whoever's name comes first goes first, where there's nothing
/// else between them.
pub fn shown<'a>(all: impl Iterator<Item = &'a Row>, by: By, who: &str) -> Shown {
    let mut all: Vec<&Row> = all.filter(|r| r.raids > 0).collect();
    all.sort_by(|a, b| b.by(by).cmp(&a.by(by)).then(b.xp.cmp(&a.xp)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Shown { by, you: all.iter().position(|r| r.name == who).map(|n| (n as u32 + 1, all[n].clone())), of: all.len() as u32, top: all.into_iter().take(SHOWN).cloned().collect() }
}

const COLS: [(By, &str, f32); 7] = [(By::Level, "Level", 110.0), (By::Raids, "Raids", 110.0), (By::Out, "Got out", 120.0), (By::Share, "Of those", 120.0), (By::Kills, "Kills", 110.0), (By::Streak, "Best run", 120.0), (By::Worth, "Brought out", 170.0)];

fn says(r: &Row, by: By) -> String {
    match by {
        By::Level => level(r.xp).0.to_string(),
        By::Share if r.raids == 0 => "-".into(),
        By::Share => format!("{:.0}%", r.out as f32 / r.raids as f32 * 100.0),
        by => grouped(r.by(by)),
    }
}

pub fn page(two: &mut ChildSpawnerCommands, raids: &Raids) {
    let t = &raids.table;
    let text = |s: String, size: f32, c: Color| (Text::new(s), fonts::regular(size), TextLayout::no_wrap(), TextColor(c));
    let line = |p: &mut ChildSpawnerCommands, n: u32, r: &Row, odd: bool| {
        let you = r.name == raids.name;
        let c = if you { ACCENT } else { INK };
        p.spawn((Node { height: px(32), align_items: AlignItems::Center, padding: UiRect::horizontal(px(14)), border: UiRect::left(px(3)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if you { 0.03 } else if odd { 0.008 } else { 0.0 })), BorderColor::all(if you { ACCENT } else { Color::NONE }))).with_children(|l| {
            l.spawn((text(n.to_string(), 15.0, DIM), Node { width: px(56), flex_shrink: 0.0, ..default() }));
            l.spawn(Node { flex_grow: 1.0, flex_basis: px(0), column_gap: px(8), align_items: AlignItems::Center, overflow: Overflow::clip(), ..default() }).with_children(|l| {
                l.spawn((Text::new(r.name.clone()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(0.6), TextLayout::no_wrap(), TextColor(c)));
                if !r.tag.is_empty() {
                    l.spawn(text(format!("[{}]", r.tag), 13.0, DIM));
                }
            });
            for (by, _, wide) in COLS {
                l.spawn(Node { width: px(wide), flex_shrink: 0.0, justify_content: JustifyContent::FlexEnd, ..default() }).with_child(text(says(r, by), 15.0, if by == t.by { c } else { DIM }));
            }
        });
    };
    two.spawn((Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), border: UiRect::all(px(1)), min_height: px(0), ..default() }, BackgroundColor(Color::srgba(0.018, 0.021, 0.018, 0.95)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)))).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Center, padding: UiRect::new(px(17), px(14), px(0), px(6)), flex_shrink: 0.0, ..default() }).with_children(|h| {
            h.spawn((text("#".into(), 13.0, DIM), Node { width: px(56), flex_shrink: 0.0, ..default() }));
            h.spawn((text(format!("{} who've been on a raid", t.of), 13.0, DIM), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
            for (by, name, wide) in COLS {
                let on = by == t.by;
                h.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Between(Tap::Open(Page::Table(by))), Rests(Color::NONE, if on { ACCENT } else { Color::NONE }), Node { width: px(wide), flex_shrink: 0.0, justify_content: JustifyContent::FlexEnd, padding: UiRect::vertical(px(5)), border: UiRect::bottom(px(2)), ..default() }))
                    .with_child((Text::new(name.to_uppercase()), fonts::bold(12.0), LetterSpacing::Px(1.2), TextColor(if on { ACCENT } else { DIM })));
            }
        });
        for (n, r) in t.top.iter().enumerate() {
            line(p, n as u32 + 1, r, n % 2 == 1);
        }
        if t.top.is_empty() {
            p.spawn((text("Nobody's been on one yet.".into(), 16.0, DIM), Node { margin: UiRect::all(px(16)), ..default() }));
        }
        // (You, if you're further down than that.)
        if let Some((n, you)) = t.you.as_ref().filter(|y| y.0 as usize > t.top.len()) {
            p.spawn(Node { height: px(14), flex_shrink: 0.0, ..default() });
            line(p, *n, you, false);
        }
        if t.by == By::Share {
            p.spawn((text(format!("It takes {ENOUGH} raids before it counts for anything here."), 13.0, DIM), Node { margin: UiRect::all(px(12)), ..default() }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybodys_in_their_place() {
        let row = |name: &str, xp, raids, out| Row { name: name.into(), xp, raids, out, ..default() };
        let mut all: Vec<Row> = (0..30).map(|n| row(&format!("P{n:02}"), 1000 - n, 20, 10)).collect();
        all.extend([row("Never", 9000, 0, 0), row("Lucky", 5, 1, 1), row("Good", 4, 10, 9)]);
        let s = shown(all.iter(), By::Level, "Lucky");
        assert_eq!((s.of, s.top.len(), s.top[0].name.as_str(), s.you.unwrap().0), (32, SHOWN, "P00", 31));
        // One lucky raid isn't a record.
        let s = shown(all.iter(), By::Share, "Lucky");
        assert_eq!((s.top[0].name.as_str(), s.you.unwrap().0), ("Good", 32));
        assert_eq!(shown(all.iter(), By::Kills, "Never").you, None);
    }
}
