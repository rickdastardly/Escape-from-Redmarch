//! The health side of the inventory screen: the whole of you, with a card for every part of the body
//! tied to where it is, what state you're in and what that's doing to you down the left, and the
//! medicine you're carrying down the right. A click on a card treats that part with the best thing
//! you've got; a click on a medicine uses it where it'll do most good.

use crate::{
    Notify, UiMode,
    body_hud::{BodyArt, CENTRES, chip, figure, part_colour},
    health::{Bleed, Body, Medic, Part, best_part, remedy, use_time},
    hud::font,
    inventory_ui::{column, on_part, PartRow},
    items::{Inventory, ItemId},
    player::Vitals,
};
use bevy::prelude::*;

const TEXT: Color = Color::srgb(0.86, 0.85, 0.79);
const MUTED: Color = Color::srgb(0.56, 0.56, 0.52);
const ACCENT: Color = Color::srgb(0.86, 0.71, 0.38);
const RED: Color = Color::srgb(0.95, 0.30, 0.22);
const AMBER: Color = Color::srgb(0.95, 0.70, 0.30);
const BLUE: Color = Color::srgb(0.55, 0.78, 0.95);

/// The middle panel, in px: the figure stands in the middle of it with the cards either side.
const W: f32 = 664.0;
const H: f32 = 690.0;
const FIGURE: f32 = 640.0;
const CARD: (f32, f32) = (196.0, 98.0);

/// A medicine you could use.
#[derive(Component)]
struct UseButton(ItemId);

/// Everything the page shows, rounded, so that it's only drawn again when that changes.
pub fn state(body: &Body, v: &Vitals) -> Vec<i32> {
    let mut s: Vec<i32> = body.parts.iter().flat_map(|w| [w.hp.ceil() as i32, w.bleed as i32, w.broken as i32, (w.worn * 50.0) as i32]).collect();
    s.extend([body.blood as i32, (body.pain / 5.0) as i32, (body.relief / 10.0).ceil() as i32, (body.rush / 5.0).ceil() as i32, (body.crash / 5.0).ceil() as i32, v.energy as i32, v.hydration as i32]);
    s.extend(body.doses.map(|d| (d / 5.0).ceil() as i32));
    s
}

/// What your state is doing to you: picture, tint, name, and what it means.
pub fn effects(body: &Body, v: &Vitals) -> Vec<(u8, Color, String, String)> {
    let mut out: Vec<(u8, Color, String, String)> = Vec::new();
    let mut add = |i: u8, c: Color, n: &str, d: String| out.push((i, c, n.to_string(), d));
    let named = |f: &dyn Fn(&Part) -> bool| Part::ALL.into_iter().filter(|p| f(p)).map(|p| p.label().to_lowercase()).collect::<Vec<_>>().join(", ");
    let heavy = named(&|p| body.part(*p).bleed == Bleed::Heavy);
    if !heavy.is_empty() {
        add(1, RED, "Heavy bleeding", format!("From the {heavy}. A tourniquet on a limb, or clotting gauze anywhere."));
    }
    let light = named(&|p| body.part(*p).bleed == Bleed::Light);
    if !light.is_empty() {
        add(0, AMBER, "Bleeding", format!("From the {light}. A bandage stops it."));
    }
    if body.blood < 97.0 {
        let what = if body.blood < 45.0 { "You're slow, your hands shake and your sight is closing in." } else if body.blood < 70.0 { "Your breath won't come back and your aim's going." } else { "It comes back on its own if you eat and drink." };
        add(6, if body.blood < 50.0 { RED } else { AMBER }, &format!("Blood loss, {:.0}% left", body.blood), what.into());
    }
    let ruined = named(&|p| body.ruined(*p));
    if !ruined.is_empty() {
        add(2, RED, "Ruined", format!("The {ruined}. Only an operation brings it back."));
    }
    let broken = named(&|p| body.part(*p).broken && !body.ruined(*p));
    if !broken.is_empty() {
        add(2, AMBER, "Broken bone", format!("The {broken}. It needs a splint."));
    }
    if body.speed() < 0.99 {
        add(2, AMBER, &format!("Slowed by {:.0}%", (1.0 - body.speed()) * 100.0), if body.limping() { "You're limping. Painkillers will carry you for a while.".into() } else { "Your legs aren't what they should be.".into() });
    }
    if body.shakes() > 1.05 {
        add(3, AMBER, "Unsteady hands", format!("Your aim wanders {:.0}% more.", (body.shakes() - 1.0) * 100.0));
    }
    if body.clumsy() > 1.01 {
        add(3, AMBER, "Clumsy", format!("Loading and mending take {:.0}% longer.", (body.clumsy() - 1.0) * 100.0));
    }
    if body.pain > 20.0 && !body.numb() {
        add(3, if body.pain > 65.0 { RED } else { AMBER }, "In pain", "It'll fade. Painkillers see to it now.".into());
    }
    if body.appetite() > 1.05 {
        add(3, AMBER, "Stomach wound", format!("Food and water go {:.1} times as fast.", body.appetite()));
    }
    let healing = named(&|p| body.part(*p).worn > 0.02);
    if !healing.is_empty() {
        add(2, BLUE, "Healing after an operation", format!("The {healing}. Weaker for now, and stronger every hour."));
    }
    if body.relief > 0.0 {
        add(4, BLUE, "Painkillers", format!("{}:{:02} left. Nothing hurts, whether or not it should.", body.relief as u32 / 60, body.relief as u32 % 60));
    }
    if body.rush > 0.0 {
        add(5, BLUE, "Adrenaline", format!("{:.0} s left. You could run for ever.", body.rush));
    } else if body.crash > 0.0 {
        add(5, AMBER, "Drained", "Paying for the adrenaline: your breath comes back at half the pace.".into());
    }
    for (p, good, left) in body.doses() {
        let (name, says) = if good { p.on } else { p.off };
        add(5, if good { BLUE } else { AMBER }, name, format!("{left:.0} s left. {says}"));
    }
    if v.hydration < 25.0 {
        add(6, if v.hydration < 8.0 { RED } else { AMBER }, "Thirsty", "You won't mend until you drink.".into());
    }
    if v.energy < 25.0 {
        add(6, if v.energy < 8.0 { RED } else { AMBER }, "Hungry", "You won't mend until you eat.".into());
    }
    out
}

fn meter(c: &mut ChildSpawnerCommands, name: &str, value: String, frac: f32, col: Color) {
    c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), ..default() }).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(name), font(11.0), TextColor(MUTED)));
            r.spawn((Text::new(value), font(14.0), TextColor(TEXT)));
        });
        c.spawn((Node { height: px(4), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08))))
            .with_child((Node { width: percent(frac.clamp(0.0, 1.0) * 100.0), height: percent(100), ..default() }, BackgroundColor(col)));
    });
}

/// The three panels.
pub fn show(p: &mut ChildSpawnerCommands, body: &Body, v: &Vitals, inv: &Inventory, art: &BodyArt) {
    column(p, "STATE", px(350), 0.0, |_| {}, |c| {
        let (hp, all) = (body.parts.iter().map(|w| w.hp).sum::<f32>(), Part::ALL.iter().map(|p| p.max()).sum::<f32>());
        c.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }).with_children(|r| {
            r.spawn((Text::new(format!("{hp:.0}")), crate::fonts::title(52.0), TextColor(part_colour(hp / all))));
            r.spawn((Text::new(format!("/ {all:.0}")), crate::fonts::title(24.0), TextColor(MUTED)));
        });
        c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(11), margin: UiRect::vertical(px(6)), ..default() }).with_children(|c| {
            meter(c, "BLOOD", format!("{:.1} l", body.blood * 0.05), body.blood / 100.0, Color::srgb(0.72, 0.16, 0.13));
            meter(c, "ENERGY", format!("{:.0}", v.energy), v.energy / 100.0, Color::srgb(0.86, 0.68, 0.32));
            meter(c, "HYDRATION", format!("{:.0}", v.hydration), v.hydration / 100.0, Color::srgb(0.46, 0.68, 0.84));
            let pain = if body.numb() { 0.0 } else { body.pain };
            meter(c, "PAIN", if body.numb() { "numbed".into() } else if pain < 5.0 { "none".into() } else if pain < 35.0 { "sore".into() } else if pain < 65.0 { "bad".into() } else { "blinding".into() }, pain / 100.0, AMBER);
        });
        c.spawn((Text::new("EFFECTS"), font(11.0), TextColor(MUTED), Node { margin: UiRect::top(px(8)), ..default() }));
        let all = effects(body, v);
        if all.is_empty() {
            c.spawn((Text::new("Nothing wrong with you. Make the most of it."), font(13.0), TextColor(TEXT.with_alpha(0.75))));
        }
        for (icon, col, name, what) in all {
            c.spawn((Node { column_gap: px(10), align_items: AlignItems::FlexStart, padding: UiRect::axes(px(9), px(6)), border: UiRect::left(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.03)), BorderColor::all(col.with_alpha(0.8)))).with_children(|r| {
                r.spawn((ImageNode::new(art.icon(icon)).with_color(col), Node { width: px(20), height: px(20), flex_shrink: 0.0, margin: UiRect::top(px(1)), ..default() }));
                r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(1), ..default() }).with_children(|t| {
                    t.spawn((Text::new(name), font(13.0), TextColor(col)));
                    t.spawn((Text::new(what), font(11.5), TextColor(TEXT.with_alpha(0.75))));
                });
            });
        }
    });
    column(p, "BODY", auto(), 1.0, |t| {
        t.spawn((Text::new("Click a part to treat it with the best you have"), font(11.0), TextColor(MUTED)));
    }, |c| {
        c.spawn((Node { flex_grow: 1.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, min_height: px(0), ..default() }, BackgroundGradient::from(RadialGradient {
            position: UiPosition::CENTER,
            shape: RadialGradientShape::FarthestCorner,
            stops: vec![ColorStop::percent(Color::srgba(0.50, 0.55, 0.50, 0.16), 0.0), ColorStop::percent(Color::srgba(0.10, 0.12, 0.10, 0.0), 70.0)],
            ..default()
        })))
        .with_children(|c| {
            c.spawn(Node { width: px(W), height: px(H), flex_shrink: 0.0, ..default() }).with_children(|b| {
                let (left, top) = ((W - FIGURE * 0.5) * 0.5, (H - FIGURE) * 0.5);
                b.spawn(Node { position_type: PositionType::Absolute, left: px(left), top: px(top), ..default() }).with_children(|f| figure(f, art, body, FIGURE));
                for (part, right, y) in [(Part::Head, false, 72.0), (Part::RightArm, false, 232.0), (Part::Belly, false, 346.0), (Part::RightLeg, false, 520.0), (Part::Chest, true, 190.0), (Part::LeftArm, true, 318.0), (Part::LeftLeg, true, 520.0)] {
                    // A line from the card to the part itself.
                    let to = left + CENTRES[part.idx()].0 * FIGURE * 0.5;
                    let (a, z) = if right { (to, W - CARD.0) } else { (CARD.0, to) };
                    let col = part_colour(body.frac(part)).with_alpha(0.55);
                    b.spawn((Node { position_type: PositionType::Absolute, left: px(a), top: px(y), width: px(z - a), height: px(1), ..default() }, BackgroundColor(col), Pickable::IGNORE));
                    b.spawn((Node { position_type: PositionType::Absolute, left: px(to - 3.0), top: px(y - 3.0), width: px(7), height: px(7), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(col.with_alpha(1.0)), Pickable::IGNORE));
                    b.spawn(Node { position_type: PositionType::Absolute, left: px(if right { W - CARD.0 } else { 0.0 }), top: px(y - CARD.1 * 0.5), width: px(CARD.0), height: px(CARD.1), ..default() }).with_children(|c| card(c, part, body, inv, art));
                }
            });
        });
    });
    column(p, "MEDICINE", px(360), 0.0, |t| {
        t.spawn((Text::new("Click to use it"), font(11.0), TextColor(MUTED)));
    }, |c| {
        use ItemId::*;
        let mut none = true;
        for id in [Bandage, Tourniquet, ClottingGauze, Splint, Medkit, SurgicalKit, SalineDrip, Painkillers, Adrenaline, ClotPen, MendPen, CourserPen, OxPen, HawkPen] {
            let n = inv.count(id);
            if n == 0 {
                continue;
            }
            none = false;
            let at = best_part(id, body);
            let d = id.def();
            c.spawn((
                UseButton(id),
                Node { height: px(62), align_items: AlignItems::Center, column_gap: px(11), padding: UiRect::axes(px(8), px(5)), border: UiRect::all(px(1)), ..default() },
                BackgroundColor(if at.is_some() { Color::srgba(0.22, 0.19, 0.11, 0.55) } else { Color::srgba(1.0, 1.0, 1.0, 0.025) }),
                BorderColor::all(if at.is_some() { ACCENT.with_alpha(0.55) } else { Color::srgba(1.0, 1.0, 1.0, 0.07) }),
            ))
            .observe(on_use)
            .with_children(|r| {
                let k = (46.0 / d.w as f32).min(44.0 / d.h as f32);
                r.spawn((Node { width: px(50), height: px(48), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(id.tile_color()), Pickable::IGNORE)).with_children(|f| {
                    if let Some(img) = crate::icons::icon(id) {
                        f.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
                    }
                });
                r.spawn((Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(2), ..default() }, Pickable::IGNORE)).with_children(|t| {
                    t.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|t| {
                        t.spawn((Text::new(d.name), font(14.0), TextColor(if at.is_some() { TEXT } else { MUTED }), Pickable::IGNORE));
                        t.spawn((Text::new(format!("x{n}")), font(13.0), TextColor(MUTED), Pickable::IGNORE));
                    });
                    let does = match id {
                        Bandage => "Stops light bleeding",
                        Tourniquet => "Stops heavy bleeding in a limb",
                        ClottingGauze => "Stops any bleeding, anywhere",
                        Splint => "Sets a broken bone",
                        Medkit => "Heals, and stops light bleeding",
                        SurgicalKit => "Saves a ruined limb",
                        SalineDrip => "Puts back 45% of your blood",
                        Painkillers => "Four minutes without pain",
                        _ => "A minute of endless breath",
                    };
                    t.spawn((Text::new(format!("{does}, {:.0} s", use_time(id).unwrap_or(0.0) * if matches!(id, Painkillers) { 1.0 } else { body.clumsy() })), font(11.0), TextColor(MUTED), Pickable::IGNORE));
                    let (now, col) = match at {
                        Some(Some(p)) => (format!("For your {}", p.label().to_lowercase()), ACCENT),
                        Some(None) => ("Would help now".into(), ACCENT),
                        None => ("Not needed".into(), MUTED.with_alpha(0.6)),
                    };
                    t.spawn((Text::new(now), font(11.0), TextColor(col), Pickable::IGNORE));
                });
            });
        }
        if none {
            c.spawn((Text::new("You're carrying no medicine at all. Bandages and splints can be made by hand; the rest you find, buy or are given."), font(12.5), TextColor(MUTED)));
        }
    });
}

/// One part of you: its name, how it's holding up, what's wrong with it and what you'd use.
fn card(c: &mut ChildSpawnerCommands, p: Part, body: &Body, inv: &Inventory, art: &BodyArt) {
    let (w, f, fix) = (body.part(p), body.frac(p), remedy(body, inv, p));
    c.spawn((
        PartRow(p),
        Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, row_gap: px(5), padding: UiRect::axes(px(10), px(8)), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.035, 0.04, 0.036, 0.93)),
        BorderColor::all(if fix.is_some() { ACCENT.with_alpha(0.7) } else { Color::srgba(1.0, 1.0, 1.0, 0.10) }),
    ))
    .observe(on_part)
    .with_children(|b| {
        b.spawn((Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, ..default() }, Pickable::IGNORE)).with_children(|t| {
            t.spawn((Text::new(p.label().to_uppercase()), font(13.0), TextColor(TEXT), Pickable::IGNORE));
            t.spawn((Text::new(format!("{:.0}/{:.0}", w.hp.ceil(), body.best(p))), font(14.0), TextColor(part_colour(f)), Pickable::IGNORE));
        });
        b.spawn((Node { height: px(6), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)), Pickable::IGNORE))
            .with_child((Node { width: percent(f * 100.0), height: percent(100), ..default() }, BackgroundColor(part_colour(f)), Pickable::IGNORE));
        b.spawn((Node { column_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|r| {
            match w.bleed {
                Bleed::Heavy => chip(r, art, 1, RED, "Heavy"),
                Bleed::Light => chip(r, art, 0, AMBER, "Bleeding"),
                Bleed::None => {}
            }
            if w.hp <= 0.0 {
                chip(r, art, 2, RED, "Ruined");
            } else if w.broken {
                chip(r, art, 2, AMBER, "Broken");
            } else if w.worn > 0.02 && w.bleed == Bleed::None {
                chip(r, art, 2, BLUE, "Healing");
            }
        });
        if let Some(id) = fix {
            b.spawn((Text::new(id.def().name), font(11.0), TextColor(ACCENT), Pickable::IGNORE));
        }
    });
}

/// Use a medicine where it'll do most good; the work happens once the inventory's closed.
fn on_use(ev: On<PointerClick>, buttons: Query<&UseButton>, body: Res<Body>, inv: Res<Inventory>, mut medic: ResMut<Medic>, mut mode: ResMut<UiMode>, mut notify: MessageWriter<Notify>) {
    let Ok(b) = buttons.get(ev.event_target()) else { return };
    match (best_part(b.0, &body), inv.packed(b.0)) {
        (Some(at), Some(uid)) => {
            medic.request = Some((uid, at));
            *mode = UiMode::Play;
        }
        _ => {
            notify.write(Notify(format!("Nothing for the {} to do", b.0.def().name.to_lowercase())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_whats_wrong_and_nothing_when_nothing_is() {
        let v = Vitals::default();
        let mut b = Body::default();
        assert!(effects(&b, &v).is_empty());
        b.part_mut(Part::LeftLeg).broken = true;
        b.part_mut(Part::RightArm).bleed = Bleed::Heavy;
        let all = effects(&b, &v);
        assert!(all[0].2 == "Heavy bleeding" && all[0].3.contains("right arm"));
        assert!(all.iter().any(|e| e.2 == "Broken bone" && e.3.contains("left leg")));
        assert!(all.iter().any(|e| e.2.starts_with("Slowed")));
        assert_ne!(state(&b, &v), state(&Body::default(), &v));
    }
}
