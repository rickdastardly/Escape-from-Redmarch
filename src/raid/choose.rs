//! Where to go: the maps, what's on just now, and whether you're going as yourself or as a scav.

#![allow(deprecated)]

use super::{Ask, Raids, ask, ground::GROUNDS, rules::As};
use crate::{
    fonts,
    line::Line,
    menu::{ACCENT, Btn, DIM, INK, big_button},
    minimap::{MapMaterial, Pane, Sheets, spawn_pane},
};
use bevy::{prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Open,
    Shut,
    Map(u8),
    Go(As),
    /// Never mind.
    Stay,
}

const MAP: f32 = 600.0;

pub fn pressed(p: Pick, line: Option<&Line>, raids: &mut Raids) {
    raids.said = None;
    let (map, is) = raids.choosing.unwrap_or((raids.on.as_ref().map_or(0, |o| o.map), As::Yourself));
    match p {
        Pick::Open => raids.choosing = Some((map, is)),
        Pick::Shut => raids.choosing = None,
        Pick::Map(m) => raids.choosing = Some((m, is)),
        Pick::Go(is) => {
            raids.choosing = Some((map, is));
            // (Nothing on a scav's yours to insure.)
            if is == As::Yourself {
                raids.page = Some(super::after_page::Page::Insure(map, is));
            } else {
                super::enter(line, raids, map, is);
            }
        }
        Pick::Stay => {
            raids.waiting = false;
            if let Some(l) = line {
                ask(l, &Ask::Stay);
            }
        }
    }
}

pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, (map, _): (u8, As), sheets: &Sheets, materials: &mut Assets<MapMaterial>) {
    let g = &GROUNDS[map as usize];
    let small = |s: String, c: Color| (Text::new(s), fonts::regular(15.0), TextColor(c));
    let mins = |s: f32| (s / 60.0).ceil() as u32;
    root.spawn((Node { width: percent(100), height: percent(100), padding: UiRect::axes(px(64), px(44)), column_gap: px(36), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.84)))).with_children(|page| {
        page.spawn(Node { width: px(330), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|p| {
            p.spawn((Text::new("WHERE TO"), fonts::title(56.0), LetterSpacing::Px(5.0), TextColor(INK), Node { margin: UiRect::bottom(px(10)), ..default() }));
            for (n, o) in GROUNDS.iter().enumerate() {
                let on = raids.on.as_ref().filter(|w| w.map as usize == n && w.left.is_some());
                p.spawn((
                    Interaction::default(),
                    bevy::ui::FocusPolicy::Block,
                    Btn::Raid(Pick::Map(n as u8)),
                    Node { padding: UiRect::axes(px(14), px(7)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|b| {
                    b.spawn((Text::new(o.name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 23.0), LetterSpacing::Px(1.5), TextColor(if n == map as usize { ACCENT } else { INK })));
                    if let Some(w) = on {
                        b.spawn((Text::new(format!("{} IN THERE", w.inside)), fonts::bold(11.0), LetterSpacing::Px(1.0), TextColor(ACCENT)));
                    }
                });
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            big_button(p, "BACK", Btn::Raid(Pick::Shut));
        });
        page.spawn((Node { width: px(MAP + 2.0), height: px(MAP + 2.0), flex_shrink: 0.0, border: UiRect::all(px(1)), ..default() }, BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.12)))).with_children(|m| {
            let (at, r) = g.round();
            let pane = Pane { size: Vec2::splat(MAP), at, mpp: r * 2.3 / MAP, turn: 0.0, round: false, big: true };
            spawn_pane(m, pane, sheets, materials, ());
        });
        page.spawn(Node { flex_grow: 1.0, min_width: px(300), max_width: px(440), flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|p| {
            p.spawn((Text::new(g.name.to_uppercase()), fonts::title(38.0), LetterSpacing::Px(3.0), TextColor(INK)));
            p.spawn(small(g.about.clone(), INK.with_alpha(0.85)));
            p.spawn(small(format!("{} minutes, up to {} people, about {} scavs", g.mins, g.most, g.scavs), DIM));
            if let Some(w) = raids.on.as_ref().filter(|w| w.map == map)
                && let Some(left) = w.left
            {
                p.spawn(small(format!("On now: {} in there, {} minutes to go", w.inside, mins(left)), ACCENT));
            }
            p.spawn((Text::new("WAYS OUT"), fonts::bold(13.0), LetterSpacing::Px(1.5), TextColor(ACCENT), Node { margin: UiRect::top(px(8)), ..default() }));
            for e in g.outs.iter() {
                p.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                    r.spawn((Text::new(e.name.clone()), fonts::bold(13.0), TextColor(INK), Node { width: px(150), flex_shrink: 0.0, ..default() }));
                    r.spawn((Text::new(if e.who == Some(As::Scav) { "Scavs only".into() } else { e.how.about() }), fonts::regular(13.0), TextColor(DIM)));
                });
            }
            p.spawn(small("You get the ones furthest from where you come in.".into(), DIM));
            p.spawn(Node { height: px(8), ..default() });
            if raids.waiting {
                big_button(p, "NEVER MIND", Btn::Raid(Pick::Stay));
            } else {
                big_button(p, "GO IN", Btn::Raid(Pick::Go(As::Yourself)));
                let c = raids.cond.at(raids.now(), &raids.hide.at(raids.now()).good());
                if !c.well() {
                    p.spawn(small(format!("You're hurt: {:.0}% of what you should be. You'll go in like that.", c.whole() * 100.0), ACCENT));
                }
                let wait = raids.scav_at.saturating_sub(raids.now());
                if wait == 0 {
                    big_button(p, "GO IN AS A SCAV", Btn::Raid(Pick::Go(As::Scav)));
                    p.spawn(small("With whatever a scav has on. You can't lose anything of yours, and scavs leave you be until you shoot one.".into(), DIM));
                } else {
                    p.spawn(small(format!("You can go in as a scav again in {} minutes.", wait.div_ceil(60)), DIM));
                }
            }
            if let Some(s) = &raids.said {
                p.spawn(small(s.clone(), ACCENT));
            }
        });
    });
}
