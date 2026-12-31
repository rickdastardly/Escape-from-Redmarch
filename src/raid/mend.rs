//! Having worn guns and damaged armour put right between raids: by a trader for notes, or by
//! yourself at your own workbench for materials. Nobody but you at your best makes a thing new
//! again, and the cheap ones leave it rougher than the dear ones.

#![allow(deprecated)]

use super::{
    Raids,
    after_page::{Page, Tap},
    hideout::{Hideout, Spot, have},
    hideout_page::{Press, press},
    market::Dealings,
};
use crate::{
    fonts,
    inventory_ui::Scroller,
    items::{Grid, Inventory, Item, ItemId, repair_cost},
    menu::{ACCENT, Btn, DIM, INK, big_button},
    skills::Skill,
    story::PEOPLE,
};
use bevy::{prelude::*, text::LetterSpacing};

pub struct Mender {
    pub who: u8,
    pub guns: bool,
    pub armour: bool,
    /// How good it is when they've finished: 1 is new.
    pub best: f32,
    /// What they want for it, as a share of what the wear's taken off it.
    pub rate: f32,
    /// How far they've to trust you.
    pub trust: usize,
    pub says: &'static str,
}

pub const MENDERS: [Mender; 4] = [
    Mender { who: 1, guns: true, armour: true, best: 0.80, rate: 0.30, trust: 1, says: "Cheap and rough" },
    Mender { who: 3, guns: true, armour: true, best: 0.89, rate: 0.55, trust: 1, says: "Fair work, fair price" },
    Mender { who: 11, guns: false, armour: true, best: 0.96, rate: 0.85, trust: 2, says: "Garrison plates, garrison prices" },
    Mender { who: 4, guns: true, armour: false, best: 0.97, rate: 0.90, trust: 2, says: "Better than when you bought it" },
];

/// Yourself, at your own workbench.
pub const BENCH: u8 = 255;

/// How good you can make it at a bench of that level.
fn bench_best(level: u8, as_new: bool) -> f32 {
    match level {
        0 => 0.0,
        _ if as_new => 1.0,
        1 => 0.84,
        2 => 0.91,
        _ => crate::items::REPAIRED,
    }
}

/// Whether it's a thing that wears, and has.
pub fn worn(i: &Item) -> bool {
    (i.id.magazine().is_some() || i.id.is_armour()) && i.condition < 0.995
}

/// What somebody would do for it, and what they'd want.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub by: u8,
    pub to: f32,
    pub notes: u32,
    pub needs: Vec<(ItemId, u16)>,
    /// Why not.
    pub no: Option<String>,
}

/// Everybody who does that sort of thing, the roughest first and you last. Those who couldn't make
/// it any better than it is aren't in it.
pub fn offers(it: &Item, hide: &Hideout, deals: &Dealings, as_new: bool) -> Vec<Offer> {
    if !worn(it) {
        return Vec::new();
    }
    let armour = it.id.is_armour();
    let off = hide.good().mending;
    let mut all: Vec<Offer> = MENDERS
        .iter()
        .filter(|m| if armour { m.armour } else { m.guns } && m.best > it.condition + 0.005)
        .map(|m| {
            let off = (off + deals.off(m.who, hide.level(Spot::Intel))).min(0.5);
            let notes = (it.id.value() as f32 * (m.best - it.condition) * m.rate * (1.0 - off)).ceil().max(3.0) as u32;
            let no = (deals.trust(m.who) < m.trust).then(|| "Doesn't know you well enough".to_string());
            Offer { by: m.who, to: m.best, notes, needs: Vec::new(), no }
        })
        .collect();
    let level = hide.level(Spot::Workbench);
    let to = bench_best(level.max(1), as_new);
    if to > it.condition + 0.005 {
        // (Something that's barely worn still wants a bit of cloth and a bit of metal.)
        let asked = repair_cost(it).unwrap_or_else(|| vec![(ItemId::MetalParts, 1), (ItemId::Cloth, 1)]);
        let share = ((to - it.condition) / (crate::items::REPAIRED - it.condition).max(0.05)).min(1.0) * (1.0 - off.min(0.5));
        let needs = asked.into_iter().map(|(id, n)| (id, (n as f32 * share).ceil().max(1.0) as u16)).collect();
        all.push(Offer { by: BENCH, to, notes: 0, needs, no: (level == 0).then(|| "You've no workbench yet".to_string()) });
    }
    all
}

/// Whether there's enough at home for it.
pub fn afford(o: &Offer, inv: &Inventory, stash: &Grid) -> bool {
    have(ItemId::Cash, inv, stash) >= o.notes && o.needs.iter().all(|(id, n)| have(*id, inv, stash) >= *n as u32)
}

/// Everything there is at home that's worn, the worst first.
pub fn all_worn<'a>(inv: &'a Inventory, stash: &'a Grid) -> Vec<&'a Item> {
    let on = inv.slots.iter().flatten().chain([&inv.rig, &inv.backpack].into_iter().flatten().map(|b| &b.0));
    let mut all: Vec<&Item> = on.chain(inv.grids().flat_map(|g| g.all())).chain(stash.all()).filter(|i| worn(i)).collect();
    all.sort_by(|a, b| a.condition.total_cmp(&b.condition).then(a.uid.cmp(&b.uid)));
    all
}

/// It's done.
pub fn done(uid: u32, to: f32, inv: &mut Inventory, stash: &mut Grid) -> bool {
    let it = match inv.find_mut(uid) {
        Some(i) => Some(i),
        None => within(stash, uid),
    };
    it.map(|i| i.condition = to.clamp(i.condition, 1.0)).is_some()
}

/// The thing with that number, in a case or out of one.
fn within(g: &mut Grid, uid: u32) -> Option<&mut Item> {
    for p in &mut g.items {
        if p.item.uid == uid {
            return Some(&mut p.item);
        }
        if let Some(i) = p.item.inside.as_deref_mut().and_then(|g| within(g, uid)) {
            return Some(i);
        }
    }
    None
}

// --- the page

const LINE: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

fn text(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s.into()), fonts::regular(size), TextColor(c))
}

fn label(s: &str) -> impl Bundle {
    (Text::new(s.to_uppercase()), fonts::bold(12.0), LetterSpacing::Px(1.5), TextColor(ACCENT))
}

fn picture(p: &mut ChildSpawnerCommands, id: ItemId, size: f32) {
    if let Some(img) = crate::icons::icon(id) {
        p.spawn((ImageNode::new(img), Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() }));
    }
}

/// How worn it is, and in paler what it'd be.
fn bar(p: &mut ChildSpawnerCommands, k: f32, to: Option<f32>, high: f32) {
    p.spawn((Node { height: px(high), width: percent(100), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_children(|b| {
        if let Some(to) = to {
            b.spawn((Node { position_type: PositionType::Absolute, width: percent(to * 100.0), height: percent(100), ..default() }, BackgroundColor(INK.with_alpha(0.30))));
        }
        b.spawn((Node { position_type: PositionType::Absolute, width: percent(k * 100.0), height: percent(100), ..default() }, BackgroundColor(crate::body_hud::part_colour(k))));
    });
}

/// Everything that's worn down the left, and who'd put the one that's picked right on the other side.
pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, hide: &Hideout, inv: &Inventory, stash: &Grid, on: Option<u32>, down: f32) {
    let all = all_worn(inv, stash);
    let one = on.and_then(|u| all.iter().find(|i| i.uid == u)).or(all.first()).copied();
    root.spawn((Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(48), px(30)), row_gap: px(16), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.88)))).with_children(|page| {
        page.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn((Text::new("REPAIRS"), fonts::title(46.0), LetterSpacing::Px(4.0), TextColor(INK)));
            r.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, margin: UiRect::bottom(px(8)), ..default() }).with_children(|r| {
                picture(r, ItemId::Cash, 30.0);
                r.spawn((Text::new(have(ItemId::Cash, inv, stash).to_string()), fonts::title(28.0), TextColor(INK)));
                r.spawn(text("notes", 14.0, DIM));
            });
        });
        page.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(28), ..default() }).with_children(|two| {
            two.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { width: px(520), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(4), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
                for i in &all {
                    let up = one.is_some_and(|o| o.uid == i.uid);
                    p.spawn((Node { height: px(62), flex_shrink: 0.0, border: UiRect::left(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if up { 0.09 } else { 0.03 })), BorderColor::all(if up { ACCENT } else { Color::NONE }))).with_children(|r| {
                        r.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Between(Tap::Open(Page::Mend(Some(i.uid)))), BackgroundColor(Color::NONE), Node { width: percent(100), align_items: AlignItems::Center, column_gap: px(14), padding: UiRect::horizontal(px(12)), ..default() })).with_children(|r| {
                            picture(r, i.id, 48.0);
                            r.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(6), min_width: px(0), ..default() }).with_children(|c| {
                                c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                                    r.spawn(text(i.id.def().name, 16.0, INK));
                                    r.spawn(text(format!("{:.0}%{}", i.condition * 100.0, if inv.find(i.uid).is_some() { ", on you" } else { "" }), 14.0, DIM));
                                });
                                bar(c, i.condition, None, 5.0);
                            });
                        });
                    });
                }
                if all.is_empty() {
                    p.spawn(text("Nothing you have is any the worse for wear.", 17.0, DIM));
                }
            });
            let Some(it) = one else { return };
            let offers = offers(it, hide, &raids.deals, raids.skills.topped(Skill::GunCare));
            two.spawn((Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(12), padding: UiRect::all(px(26)), border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.03, 0.035, 0.03, 0.80)), BorderColor::all(LINE))).with_children(|p| {
                p.spawn(Node { column_gap: px(24), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    picture(r, it.id, 132.0);
                    r.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(8), ..default() }).with_children(|c| {
                        c.spawn((Text::new(it.id.def().name.to_uppercase()), fonts::title(28.0), LetterSpacing::Px(2.0), TextColor(INK)));
                        let most = offers.iter().filter(|o| o.no.is_none()).map(|o| o.to).fold(0.0, f32::max);
                        bar(c, it.condition, (most > 0.0).then_some(most), 9.0);
                        let jam = crate::weapons::jam_chance(it.condition);
                        let how = if it.id.is_armour() {
                            format!("Plates at {:.0}%. The worse they are, the more gets through.", it.condition * 100.0)
                        } else if jam > 0.0 {
                            format!("{:.0}%. It jams about one shot in {:.0}.", it.condition * 100.0, 1.0 / jam)
                        } else {
                            format!("{:.0}%. It's not jamming yet.", it.condition * 100.0)
                        };
                        c.spawn(text(how, 15.0, DIM));
                    });
                });
                if let Some(s) = &raids.said {
                    p.spawn(text(s.clone(), 15.0, ACCENT));
                }
                p.spawn(label("Who can put it right"));
                if offers.is_empty() {
                    p.spawn(text("Nobody could make it any better than it is.", 15.0, DIM));
                }
                for o in &offers {
                    let m = MENDERS.iter().find(|m| m.who == o.by);
                    p.spawn((Node { min_height: px(62), flex_shrink: 0.0, align_items: AlignItems::Center, column_gap: px(16), padding: UiRect::axes(px(14), px(6)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)))).with_children(|r| {
                        r.spawn(Node { width: px(230), flex_shrink: 0.0, flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                            c.spawn(text(m.map_or("You, at your workbench", |m| PEOPLE[m.who as usize].name), 18.0, if o.no.is_some() { DIM } else { INK }));
                            c.spawn(text(o.no.clone().unwrap_or_else(|| m.map_or("For materials and no notes", |m| m.says).to_string()), 13.0, DIM));
                        });
                        r.spawn(Node { width: px(90), flex_shrink: 0.0, ..default() }).with_child(text(format!("to {:.0}%", o.to * 100.0), 17.0, crate::body_hud::part_colour(o.to)));
                        r.spawn(Node { flex_grow: 1.0, align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|r| {
                            if o.notes > 0 {
                                let short = have(ItemId::Cash, inv, stash) < o.notes;
                                r.spawn(text(format!("{} notes", o.notes), 17.0, if short { Color::srgb(0.83, 0.42, 0.33) } else { INK }));
                            }
                            for (id, n) in &o.needs {
                                let got = have(*id, inv, stash);
                                picture(r, *id, 26.0);
                                r.spawn(text(format!("{got}/{n}"), 14.0, if got < *n as u32 { Color::srgb(0.83, 0.42, 0.33) } else { INK }));
                            }
                        });
                        press(r, "REPAIR", (o.no.is_none() && afford(o, inv, stash)).then_some(Press::Between(Tap::Do(super::after::Affair::Mend(it.uid, o.by)))));
                    });
                }
                p.spawn(Node { flex_grow: 1.0, ..default() });
                p.spawn(text("A better workbench does better work for less, and so does an armoury in your guild's hall.", 14.0, DIM));
            });
        });
        page.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|b| big_button(b, "BACK", Btn::Between(Tap::Shut)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(k: f32) -> Item {
        Item { condition: k, ..Item::new(ItemId::Rifle, 1) }
    }

    #[test]
    fn everybody_who_mends_keeps_a_stall() {
        for m in &MENDERS {
            assert!(super::super::market::stall(m.who).is_some() && (m.guns || m.armour) && m.best < 1.0);
        }
    }

    #[test]
    fn dearer_is_better_and_the_worse_it_is_the_more_it_costs() {
        let (hide, deals) = (Hideout::default(), Dealings { level: 40, standing: MENDERS.iter().map(|m| (m.who, 90)).collect(), ..default() });
        for it in [gun(0.4), Item { condition: 0.4, ..Item::new(ItemId::PlateCarrier, 1) }] {
            let all: Vec<Offer> = offers(&it, &hide, &deals, false).into_iter().filter(|o| o.by != BENCH).collect();
            assert!(all.len() == 3 && all.iter().all(|o| o.no.is_none() && o.notes > 0), "{all:?}");
            assert!(all.windows(2).all(|w| w[1].to > w[0].to && w[1].notes > w[0].notes), "{all:?}");
            // (Never so much that you'd sooner have a new one.)
            assert!(all.iter().all(|o| o.notes < it.id.value()));
            let less = offers(&Item { condition: 0.6, ..it.clone() }, &hide, &deals, false);
            assert!(less[0].notes < all[0].notes);
        }
        assert!(offers(&gun(1.0), &hide, &deals, false).is_empty() && offers(&Item::new(ItemId::Bandage, 1), &hide, &deals, false).is_empty());
        // (Corwin can't help with something that's better than he leaves things.)
        assert!(offers(&gun(0.85), &hide, &deals, false).iter().all(|o| o.by != 1));
    }

    #[test]
    fn your_own_bench_wants_building_first() {
        let deals = Dealings::default();
        let at = |level: u8| {
            let hide = Hideout { up: vec![(Spot::Workbench, level)], ..Hideout::default() };
            offers(&gun(0.4), &hide, &deals, false).into_iter().find(|o| o.by == BENCH).unwrap()
        };
        assert!(at(0).no.is_some() && at(1).no.is_none());
        assert!(at(3).to > at(2).to && at(2).to > at(1).to);
        assert!(!at(1).needs.is_empty() && at(1).notes == 0);
        // (Nobody does it for a stranger who's particular about strangers.)
        assert!(offers(&gun(0.4), &Hideout::default(), &deals, false).iter().any(|o| o.by == 4 && o.no.is_some()));
    }

    #[test]
    fn whats_worn_is_found_wherever_it_is() {
        let (mut inv, mut stash) = (Inventory::starter(), Grid::new(9, 28));
        inv.slots[0] = Some(gun(0.7));
        let g = gun(0.2);
        let uid = g.uid;
        stash.insert(g);
        assert_eq!(all_worn(&inv, &stash).iter().map(|i| i.condition).collect::<Vec<_>>()[..2], [0.2, 0.7]);
        assert!(done(uid, 0.8, &mut inv, &mut stash) && !done(1, 0.8, &mut inv, &mut stash));
        assert!((stash.items[0].item.condition - 0.8).abs() < 1e-6);
        // Never worse than it was.
        done(uid, 0.5, &mut inv, &mut stash);
        assert!(stash.items[0].item.condition > 0.79);
    }
}
