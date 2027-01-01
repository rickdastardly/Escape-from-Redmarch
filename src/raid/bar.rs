//! Along the bottom of every online page: everywhere else there is to go, a press away.

#![allow(deprecated)]

use super::{
    Raids,
    after::{SCAV, sender},
    after_page::{Page, Tap},
    flea::MARKET,
    flea_page, guild_page,
    mates_page,
    hideout::Doing,
    hideout_page::{Press, Until, needs_line},
    stall_page,
};
use crate::{
    fonts,
    inventory_ui::Scrolls,
    line::Line,
    menu::{ACCENT, BAR, Btn, DIM, INK},
    story::PEOPLE,
};
use bevy::{prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum To {
    Front,
    Hideout,
    /// (Your stash and what you've on, which is the menu's to open.)
    Character,
    Traders,
    Story,
    Market,
    Friends,
    Guild,
    Health,
}

impl To {
    const ALL: [(To, &'static str); 9] = [(To::Front, "Main menu"), (To::Hideout, "Hideout"), (To::Character, "Character"), (To::Traders, "Traders"), (To::Story, "Story"), (To::Market, "Market"), (To::Friends, "Friends"), (To::Guild, "Guild"), (To::Health, "Health")];
}

/// Which of them's up.
fn at(raids: &Raids) -> To {
    match () {
        _ if matches!(raids.page, Some(Page::Mend(_) | Page::Record(_) | Page::Table(_))) => To::Character,
        _ if matches!(raids.page, Some(Page::Story(_))) => To::Story,
        _ if raids.page.is_some() => To::Health,
        _ if raids.pals.is_some() => To::Friends,
        _ if raids.stand.up => To::Market,
        _ if raids.at.is_some() => To::Traders,
        _ if raids.board.is_some() => To::Guild,
        _ if raids.doing_up.is_some() || raids.looking.is_some() => To::Hideout,
        _ => To::Front,
    }
}

/// Shut whatever's up.
pub fn clear(raids: &mut Raids) {
    (raids.page, raids.at, raids.board, raids.pals, raids.doing_up, raids.looking, raids.lift, raids.choosing) = (None, None, None, None, None, None, None, None);
    raids.stand.up = false;
}

pub fn pressed(to: To, line: Option<&Line>, raids: &mut Raids, scrolls: &mut Scrolls) {
    clear(raids);
    scrolls.0[5] = 0.0;
    match to {
        To::Front | To::Character => raids.walking = false,
        To::Hideout => super::lair::walk_in(raids),
        To::Traders => raids.at = Some(stall_page::ALL),
        To::Market => flea_page::pressed(flea_page::Tap::Open, line, raids, scrolls),
        To::Friends => mates_page::pressed(mates_page::Tap::Open, line, raids, scrolls),
        To::Guild => guild_page::pressed(guild_page::Tap::Open, line, raids, scrolls),
        To::Story => raids.page = Some(Page::Story(None)),
        To::Health => raids.page = Some(Page::Health),
    }
}

pub fn draw(root: &mut ChildSpawnerCommands, raids: &Raids) {
    let here = at(raids);
    root.spawn((
        Node { width: percent(100), height: px(BAR), flex_shrink: 0.0, justify_content: JustifyContent::Center, column_gap: px(2), border: UiRect::top(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.018, 0.020, 0.021, 0.96)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)),
    ))
    .with_children(|r| {
        for (to, name) in To::ALL {
            let on = to == here;
            // Something waiting for you there.
            let (say, much) = match to {
                To::Traders if raids.owed() => ("!".to_string(), true),
                To::Story if raids.told() => ("!".to_string(), true),
                To::Health if raids.parcels() > 0 => (raids.parcels().to_string(), true),
                To::Health => (String::new(), !raids.cond.at(raids.now(), &raids.hide.at(raids.now()).good()).well()),
                To::Friends => { let n = raids.mates.waiting() + raids.unread.len(); (n.to_string(), n > 0) }
                To::Guild => (raids.circle.asked.len().to_string(), !raids.circle.asked.is_empty()),
                _ => (String::new(), false),
            };
            let go = if to == To::Character { Btn::Stash } else { Btn::Hide(Press::Bar(to)) };
            r.spawn((Node { border: UiRect::top(px(2)), ..default() }, BorderColor::all(if on { ACCENT } else { Color::NONE }))).with_children(|r| {
                r.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, go, Node { min_width: px(128), padding: UiRect::horizontal(px(14)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(8), ..default() }, BackgroundColor(Color::NONE))).with_children(|b| {
                    b.spawn((Text::new(name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(1.5), TextColor(if on { ACCENT } else { INK.with_alpha(0.85) })));
                    if much {
                        b.spawn((Node { min_width: px(if say.is_empty() { 8.0 } else { 18.0 }), height: px(if say.is_empty() { 8.0 } else { 18.0 }), border_radius: BorderRadius::all(px(9)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgb(0.72, 0.30, 0.22)))).with_child((Text::new(say), fonts::bold(12.0), TextColor(INK)));
                    }
                });
            });
        }
    });
}

/// What's come of things while you were out, and what's still to come: what it is, how it is, when
/// it's done if it isn't yet, and where to go about it.
fn news(raids: &Raids) -> Vec<(String, Option<u64>, Press)> {
    let (now, mut all) = (raids.now(), Vec::new());
    let hide = raids.hide.at(now);
    for (n, p) in PEOPLE.iter().enumerate() {
        let done = raids.jobs.of(n as u8).filter(|(_, o)| o.ready() && !o.over).count();
        if done > 0 {
            all.push((format!("{} owes you for {}", p.name, if done == 1 { "a task".into() } else { format!("{done} tasks") }), None, Press::Stall(n as u8)));
        }
    }
    for who in &raids.mates.invites {
        all.push((format!("{who} wants you in their squad"), None, Press::Bar(To::Friends)));
    }
    for who in &raids.mates.asking {
        all.push((format!("{who} would like to be friends"), None, Press::Bar(To::Friends)));
    }
    if raids.told() {
        all.push(("There's more to hear of the Line".into(), None, Press::Bar(To::Story)));
    }
    for p in &raids.cover.parcels {
        let what = match p.who {
            SCAV => "What your scav brought out".into(),
            MARKET => "A parcel from the market".into(),
            who => format!("What you'd insured with {}", sender(who)),
        };
        all.push((what, (p.at > now).then_some(p.at), Press::Between(Tap::Open(Page::Parcels))));
    }
    for j in &hide.busy {
        let what = match &j.doing {
            Doing::Making(id, _) => format!("{}: {}", j.at.name(), id.def().name),
            _ => j.at.name().into(),
        };
        // (Stopped for want of power, there's no telling when.)
        let stopped = j.power && !hide.powered();
        all.push((if stopped { format!("{what}, stopped: no power") } else { what }, (j.left > 0).then_some(now + j.left as u64), Press::Look(j.at)));
    }
    for (s, at) in &hide.rising {
        all.push((format!("{}, level {}", s.name(), hide.level(*s) + 1), (*at > now).then_some(*at), Press::Look(*s)));
    }
    all.sort_by_key(|n| n.1);
    all
}

/// That, down the side of the front page.
pub fn board(p: &mut ChildSpawnerCommands, raids: &Raids) {
    let all = news(raids);
    p.spawn((Text::new("WAITING FOR YOU"), fonts::bold(13.0), LetterSpacing::Px(1.5), TextColor(ACCENT)));
    if all.is_empty() {
        p.spawn((Text::new("Nothing. Your hideout's standing idle."), fonts::regular(16.0), TextColor(DIM)));
    }
    for (what, at, go) in all.into_iter().take(9) {
        p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Hide(go), Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(14), padding: UiRect::axes(px(10), px(7)), ..default() }, BackgroundColor(Color::NONE))).with_children(|r| {
            r.spawn((Text::new(what), fonts::regular(16.0), TextColor(if at.is_none() { INK } else { INK.with_alpha(0.7) })));
            match at {
                None => _ = r.spawn((Text::new("Ready"), fonts::bold(14.0), TextColor(ACCENT))),
                Some(t) => _ = r.spawn((Text::new(needs_line(t.saturating_sub(raids.now()))), fonts::regular(15.0), TextColor(DIM), Until(t, ""))),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_things_up_at_once() {
        let (mut raids, mut scrolls) = (Raids::default(), Scrolls::default());
        for (to, _) in To::ALL {
            pressed(to, None, &mut raids, &mut scrolls);
            let up = [raids.page.is_some(), raids.stand.up, raids.at.is_some(), raids.board.is_some(), raids.pals.is_some()].into_iter().filter(|u| *u).count();
            assert_eq!(up, !matches!(to, To::Front | To::Hideout | To::Character) as usize, "{to:?}");
        }
    }
    /// Whoever a parcel's from, there's a line for it.
    #[test]
    fn a_parcel_from_anybody_has_a_line() {
        let mut raids = Raids::default();
        for who in [0, 2, MARKET, SCAV] {
            raids.cover.parcels.push(crate::raid::after::Parcel { who, at: 0, until: 9, items: Vec::new() });
        }
        let all = news(&raids);
        assert_eq!(all.len(), 4);
        assert!(all[2].0.contains("market") && all[3].0.contains("scav"), "{all:?}", all = all.iter().map(|a| &a.0).collect::<Vec<_>>());
    }
}
