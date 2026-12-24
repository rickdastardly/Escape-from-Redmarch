//! Trading. Mara deals in medicine, food and gear; Corwin in guns, rounds and parts; Varley in
//! what the Garrison carries. Talk to them (F) when they've no task for you, and buy and sell for old banknotes. What they have
//! changes every day, and the more tasks you've done for someone the better their prices.

#![allow(deprecated)]

use crate::{
    Notify, UiMode,
    deeds::Deed,
    fonts,
    hud::font,
    inventory_ui::{Scroller, Scrolls},
    items::{Category, GridRef, Inventory, Item, ItemId, Rarity},
    sky::DayClock,
    factions::Ties,
    story::{PEOPLE, Status, Story},
};
use bevy::{prelude::*, text::LetterSpacing};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};

const INK: Color = Color::srgb(0.86, 0.84, 0.76);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.5);
const GOLD: Color = Color::srgb(0.78, 0.66, 0.38);
const GREEN: Color = Color::srgb(0.62, 0.78, 0.50);
const RED: Color = Color::srgb(0.85, 0.45, 0.33);

/// What they deal in, as you'd say it: "Medicine, food and cloth".
fn line_of(who: usize) -> String {
    use Category::*;
    let words = [(Weapon, "guns"), (Ammo, "rounds"), (Magazine, "magazines"), (Part, "gun parts"), (Medical, "medicine"), (Food, "food"), (Helmet, "helmets"), (Rig, "vests"), (Backpack, "packs"), (Tool, "tools"), (Electronics, "electronics"), (Resource, "materials")];
    let all: Vec<&str> = words.into_iter().filter(|(c, _)| deals_in(who, *c)).map(|(_, w)| w).collect();
    let (last, rest) = all.split_last().expect("everyone deals in something");
    let s = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
    s[..1].to_uppercase() + &s[1..]
}

/// What each person mostly deals in: they carry these, and give a fair price for them.
fn deals_in(who: usize, cat: Category) -> bool {
    use Category::*;
    match PEOPLE[who].id {
        "mara" => matches!(cat, Medical | Food | Resource | Backpack | Rig | Valuable),
        // What a quartermaster walked off with.
        "varley" => matches!(cat, Ammo | Magazine | Helmet | Rig | Part | Medical | Valuable),
        "magda" => matches!(cat, Tool | Resource | Food | Medical | Valuable),
        "tallow" => matches!(cat, Weapon | Ammo | Magazine | Part | Valuable),
        "hester" => matches!(cat, Food | Rig | Backpack | Resource | Medical | Valuable),
        "quill" => matches!(cat, Electronics | Valuable | Part | Weapon),
        "lammas" => matches!(cat, Medical | Helmet | Rig | Ammo | Valuable),
        "imre" => matches!(cat, Tool | Resource | Food | Magazine | Valuable),
        "sedge" => matches!(cat, Food | Medical | Resource | Backpack | Valuable),
        "crispin" => matches!(cat, Tool | Electronics | Valuable | Part),
        "strand" => matches!(cat, Weapon | Ammo | Magazine | Helmet | Rig | Valuable),
        "dessa" => matches!(cat, Ammo | Magazine | Part | Medical | Rig | Valuable),
        "isolde" => matches!(cat, Medical | Food | Resource | Valuable),
        "barnaby" => matches!(cat, Tool | Valuable | Backpack | Food),
        "katya" => matches!(cat, Electronics | Tool | Resource | Part | Valuable),
        "dez" => matches!(cat, Electronics | Valuable | Food | Magazine),
        _ => matches!(cat, Weapon | Ammo | Magazine | Part | Tool | Helmet | Electronics | Valuable),
    }
}

/// One thing on offer: what, how many are left, and how many come in a purchase.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub id: ItemId,
    pub left: u16,
    pub lot: u16,
}

/// Rounds and materials are sold by the handful.
fn lot(id: ItemId) -> u16 {
    match id.def().cat {
        _ if matches!(id, ItemId::FragGrenade | ItemId::SmokeGrenade | ItemId::FuelCan) => 1,
        Category::Ammo => 10,
        Category::Resource => 5,
        _ => 1,
    }
}

/// What `who` has today: the staples always, the rarer things some days.
pub fn stock(who: usize, day: u32) -> Vec<Offer> {
    let mut rng = StdRng::seed_from_u64(0x7ade_0000 ^ (day as u64) << 8 ^ who as u64);
    let mut all: Vec<ItemId> = crate::icons::every_item().into_iter().filter(|i| deals_in(who, i.def().cat) && i.def().cat != Category::Valuable && *i != ItemId::LakeWater).collect();
    all.shuffle(&mut rng);
    let mut out: Vec<Offer> = Vec::new();
    for id in all {
        let (chance, most) = match id.rarity() {
            Rarity::Common => (0.85, 6),
            Rarity::Uncommon => (0.5, 3),
            Rarity::Rare => (0.2, 1),
        };
        if rng.random::<f32>() < chance {
            out.push(Offer { id, left: rng.random_range(1..=most) * if lot(id) > 1 { 2 } else { 1 }, lot: lot(id) });
        }
    }
    out.sort_by_key(|o| (o.id.def().cat as u8, o.id.value(), o.id.def().name));
    out
}

/// How much of a discount the tasks you've done for them have earned: 2.5% each, 25% at most.
pub fn standing(story: &Story, ties: &Ties, who: usize) -> f32 {
    let done = (0..story.defs.len()).filter(|i| story.status[*i] == Status::Done && story.defs[*i].giver == PEOPLE[who].id).count();
    (done as f32 * 0.025).min(0.25) + ties.discount(PEOPLE[who].side)
}

/// What a lot costs you.
pub fn price(o: &Offer, standing: f32) -> u32 {
    ((o.id.value() * o.lot as u32) as f32 * (1.25 - standing)).round().max(1.0) as u32
}

/// What they'll give you for this, as it is: less for worn guns, more with parts on, and less
/// from someone who doesn't deal in it.
pub fn offer_for(who: usize, it: &Item, standing: f32) -> u32 {
    if it.id == ItemId::Cash {
        return 0;
    }
    let wears = it.id.magazine().is_some() || it.id.is_armour();
    let state = if wears { 0.3 + 0.7 * it.condition } else { it.charge_left().map_or(1.0, |(c, m)| c as f32 / m as f32) };
    let one = it.id.value() as f32 * state + it.mods.iter().map(|m| m.value() as f32).sum::<f32>();
    // (Wood and stone are lying about everywhere: nobody pays much for them.)
    let keen = if it.id.value() == 1 { 0.15 } else if deals_in(who, it.id.def().cat) { 0.55 + standing * 0.6 } else { 0.3 };
    let rounds = it.round().map_or(0.0, |r| r.value() as f32 * it.loaded as f32 * 0.4);
    ((one * it.count as f32) * keen + rounds).floor() as u32
}

/// The trade that's on.
#[derive(Resource, Default)]
pub struct Deal {
    pub who: usize,
    stock: [Vec<Offer>; PEOPLE.len()],
    day: Option<u32>,
    open: bool,
    dirty: bool,
    root: Option<Entity>,
}

impl Deal {
    pub fn with(&mut self, who: usize) {
        self.who = who;
        self.dirty = true;
    }
}

pub struct TradePlugin;

impl Plugin for TradePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Deal>().add_systems(Update, (restock, keys, rebuild).chain());
    }
}

fn restock(clock: Res<DayClock>, mut deal: ResMut<Deal>) {
    if deal.day != Some(clock.day) {
        deal.day = Some(clock.day);
        for who in 0..PEOPLE.len() {
            deal.stock[who] = stock(who, clock.day);
        }
        deal.dirty = true;
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, mut mode: ResMut<UiMode>, mut deal: ResMut<Deal>, mut commands: Commands, mut scrolls: ResMut<Scrolls>, mut armed: Local<bool>) {
    let open = *mode == UiMode::Trade;
    if open != deal.open {
        deal.open = open;
        deal.dirty = open;
        *armed = false;
        (scrolls.0[1], scrolls.0[2]) = (0.0, 0.0);
        // (Whichever way it went: a screen put up in the same frame would be left behind for good.)
        if let Some(r) = deal.root.take() {
            commands.entity(r).despawn();
        }
    }
    if !open {
        return;
    }
    // The E that started the conversation mustn't also end it.
    if !*armed {
        *armed = !binds.pressed(&keys, crate::settings::Action::Interact);
    } else if keys.just_pressed(KeyCode::Escape) || binds.just_pressed(&keys, crate::settings::Action::Interact) || binds.just_pressed(&keys, crate::settings::Action::Inventory) {
        *mode = UiMode::Play;
    }
}

#[derive(Component)]
struct Buy(usize);

#[derive(Component)]
struct Sell(u32);

fn on_buy(ev: On<PointerClick>, q: Query<&Buy>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, keys: Res<ButtonInput<KeyCode>>, (story, level, ties): (Res<Story>, Res<crate::level::Level>, Res<Ties>), mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(b) = q.get(ev.event_target()) else { return };
    let who = deal.who;
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let times = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 5 } else { 1 };
    deal.dirty = true;
    for n in 0..times {
        let Some(o) = deal.stock[who].get_mut(b.0).filter(|o| o.left > 0 && crate::level::trusted_with(o.id) <= level.level()) else { return };
        let cost = price(o, k);
        if inv.count(ItemId::Cash) < cost {
            if n == 0 {
                notify.write(Notify(format!("That's {cost} notes. You have {}.", inv.count(ItemId::Cash))));
            }
            return;
        }
        let item = if o.id.magazine().is_some() { Item::loaded(o.id, 0) } else { Item::new(o.id, o.lot) };
        // Try it for size on a copy, so a full pack never costs you anything.
        let mut after = inv.clone();
        after.take(ItemId::Cash, cost);
        if after.add(item).is_some() {
            notify.write(Notify("No room for that".into()));
            return;
        }
        *inv = after;
        inv.dirty = true;
        o.left -= 1;
        deeds.write(Deed::Traded(cost));
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    }
}

fn on_sell(ev: On<PointerClick>, q: Query<&Sell>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, (story, ties): (Res<Story>, Res<Ties>), mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(s) = q.get(ev.event_target()) else { return };
    let k = standing(&story, &ties, deal.who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let Some(it) = inv.find(s.0).cloned() else { return };
    let paid = offer_for(deal.who, &it, k);
    if paid == 0 {
        return;
    }
    let mut after = inv.clone();
    for r in [GridRef::Pockets, GridRef::Rig, GridRef::Backpack] {
        if let Some(g) = after.grid_mut(r) {
            g.items.retain(|p| p.item.uid != s.0);
        }
    }
    if after.add(Item::new(ItemId::Cash, paid as u16)).is_some() {
        notify.write(Notify("No room for the money".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    deal.dirty = true;
    deeds.write(Deed::Traded(paid));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

fn rebuild(mut commands: Commands, mode: Res<UiMode>, mut deal: ResMut<Deal>, inv: Res<Inventory>, (story, ties): (Res<Story>, Res<Ties>), level: Res<crate::level::Level>, binds: Res<crate::settings::Binds>, knack: Query<&crate::player::Player>, scrolls: Res<Scrolls>) {
    if *mode != UiMode::Trade || !(deal.dirty || inv.dirty) {
        return;
    }
    deal.dirty = false;
    if let Some(r) = deal.root.take() {
        commands.entity(r).despawn();
    }
    let who = deal.who;
    let person = &PEOPLE[who];
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let level = level.level();
    let money = inv.count(ItemId::Cash);
    let root = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(60), px(34)), row_gap: px(16), ..default() },
            BackgroundColor(Color::srgba(0.008, 0.010, 0.009, 0.88)),
            GlobalZIndex(10),
            crate::menu::KeepShown,
        ))
        .with_children(|p| {
            // Who, how you stand with them, and what's in your purse.
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, ..default() }).with_children(|h| {
                h.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                    c.spawn((Text::new("TRADING WITH"), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
                    c.spawn((Text::new(person.name.to_uppercase()), fonts::title(54.0), LetterSpacing::Px(3.0), TextColor(INK), Node { margin: UiRect::vertical(px(-6)), ..default() }));
                    let what = line_of(who);
                    let how = if k > 0.0 { format!("{what}.  {:.1}% off, for what you've done and how you haggle.", k * 100.0) } else { format!("{what}.  Do some tasks and the prices get better.") };
                    c.spawn((Text::new(how), font(14.0), TextColor(DIM)));
                });
                h.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    if let Some(img) = crate::icons::icon(ItemId::Cash) {
                        r.spawn((ImageNode::new(img), Node { width: px(44), height: px(44), ..default() }));
                    }
                    r.spawn((Text::new(money.to_string()), fonts::title(40.0), TextColor(INK)));
                    r.spawn((Text::new("notes"), font(14.0), TextColor(DIM)));
                });
            });
            p.spawn(Node { flex_grow: 1.0, min_height: px(0), column_gap: px(20), ..default() }).with_children(|b| {
                panel(b, "THEIRS", "Restocked every morning", 1, scrolls.0[1], |l| {
                    if deal.stock[who].iter().all(|o| o.left == 0) {
                        l.spawn((Text::new("Sold out. Come back tomorrow."), font(13.0), TextColor(DIM)));
                    }
                    // What they'd rather not show a stranger comes last, and only the next of it.
                    let shut = |o: &Offer| crate::level::trusted_with(o.id) > level;
                    let next = deal.stock[who].iter().filter(|o| shut(o)).map(|o| crate::level::trusted_with(o.id)).min().unwrap_or(0);
                    let (open, later): (Vec<_>, Vec<_>) = deal.stock[who].iter().enumerate().filter(|(_, o)| o.left > 0 && (!shut(o) || crate::level::trusted_with(o.id) == next)).partition(|(_, o)| !shut(o));
                    for (i, o) in open {
                        let cost = price(o, k);
                        let name = if o.lot > 1 { format!("{}  x{}", o.id.def().name, o.lot) } else { o.id.def().name.to_string() };
                        card(l, o.id, name, format!("{} left", o.left), cost, money >= cost, Buy(i)).observe(on_buy);
                    }
                    if !later.is_empty() {
                        l.spawn((Text::new(format!("FROM LEVEL {next}")), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.7)), Node { width: percent(100), margin: UiRect::top(px(10)), ..default() }));
                        for id in later.iter().map(|(_, o)| o.id) {
                            l.spawn((Node { width: px(150), height: px(54), column_gap: px(8), align_items: AlignItems::Center, padding: UiRect::all(px(5)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.012)))).with_children(|b| {
                                let d = id.def();
                                let k = (52.0 / d.w as f32).min(38.0 / d.h as f32);
                                if let Some(img) = crate::icons::icon(id) {
                                    b.spawn((ImageNode::new(img).with_color(Color::WHITE.with_alpha(0.35)), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), flex_shrink: 0.0, ..default() }));
                                }
                                b.spawn((Text::new(d.name), font(11.0), TextColor(DIM.with_alpha(0.4))));
                            });
                        }
                    }
                });
                panel(b, "YOURS", "What's in your bags. Click to sell.", 2, scrolls.0[2], |l| {
                    let mut mine: Vec<&Item> = [GridRef::Backpack, GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| i.id != ItemId::Cash).collect();
                    mine.sort_by_key(|i| std::cmp::Reverse(offer_for(who, i, k)));
                    if mine.is_empty() {
                        l.spawn((Text::new("Nothing to sell."), font(13.0), TextColor(DIM)));
                    }
                    for it in mine {
                        let name = if it.count > 1 { format!("{}  x{}", it.id.def().name, it.count) } else { it.id.def().name.to_string() };
                        let wears = it.id.magazine().is_some() || it.id.is_armour();
                        let mut note = if wears { format!("condition {:.0}%", it.condition * 100.0) } else { String::new() };
                        if let Some(cap) = crate::mags::holds(it.id) {
                            note = if it.loaded == 0 { "empty".into() } else { format!("{} of {cap} rounds", it.loaded) };
                        }
                        if !it.mods.is_empty() {
                            note += &format!("  +{} parts", it.mods.len());
                        }
                        if !deals_in(who, it.id.def().cat) {
                            note = format!("{}not {} line", if note.is_empty() { String::new() } else { note + "  |  " }, format!("{}'s", person.name));
                        }
                        let paid = offer_for(who, it, k);
                        card(l, it.id, name, note, paid, paid > 0, Sell(it.uid)).observe(on_sell);
                    }
                });
            });
            p.spawn((Text::new(format!("Click to buy or sell  |  Shift-click buys five  |  {} or Esc to leave", crate::settings::key_name(binds.key(crate::settings::Action::Interact)))), font(12.0), TextColor(DIM), Node { align_self: AlignSelf::Center, ..default() }));
        })
        .id();
    deal.root = Some(root);
}

fn panel(p: &mut ChildSpawnerCommands, title: &str, sub: &str, id: usize, at: f32, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0), min_width: px(0), padding: UiRect::all(px(16)), row_gap: px(10), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(Color::srgba(0.07, 0.075, 0.07, 0.92)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.05)),
    ))
    .with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|t| {
            t.spawn((Text::new(title), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(GOLD)));
            t.spawn((Text::new(sub), font(12.0), TextColor(DIM)));
        });
        c.spawn((
            Scroller(id),
            ScrollPosition(Vec2::new(0.0, at)),
            Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: px(8), row_gap: px(7), overflow: Overflow::scroll_y(), ..default() },
        ))
        .with_children(body);
    });
}

fn card<'a>(l: &'a mut ChildSpawnerCommands, id: ItemId, name: String, note: String, cost: u32, ok: bool, mark: impl Bundle) -> EntityCommands<'a> {
    let edge = Color::srgba(1.0, 1.0, 1.0, 0.035);
    let mut e = l.spawn((
        mark,
        Node { width: percent(49.2), height: px(66), column_gap: px(12), align_items: AlignItems::Center, padding: UiRect::all(px(7)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.012)),
        BorderColor::all(edge),
    ));
    e.observe(|ev: On<PointerOver>, mut q: Query<&mut BorderColor>| {
        if let Ok(mut b) = q.get_mut(ev.event_target()) {
            *b = BorderColor::all(GOLD);
        }
    })
    .observe(move |ev: On<PointerOut>, mut q: Query<&mut BorderColor>| {
        if let Ok(mut b) = q.get_mut(ev.event_target()) {
            *b = BorderColor::all(edge);
        }
    });
    e.with_children(|b| {
        let d = id.def();
        let k = (84.0 / d.w as f32).min(48.0 / d.h as f32);
        b.spawn((Node { width: px(88), height: px(50), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(id.tile_color()), Pickable::IGNORE)).with_children(|f| {
            if let Some(img) = crate::icons::icon(id) {
                f.spawn((ImageNode::new(img), Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
            }
        });
        b.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), flex_grow: 1.0, min_width: px(0), ..default() }, Pickable::IGNORE)).with_children(|t| {
            t.spawn((Text::new(name), font(14.0), TextColor(INK), Pickable::IGNORE));
            t.spawn((Text::new(note), font(11.0), TextColor(DIM), Pickable::IGNORE));
        });
        b.spawn((Text::new(cost.to_string()), fonts::title(22.0), TextColor(if ok { GREEN } else { RED }), Node { margin: UiRect::right(px(6)), ..default() }, Pickable::IGNORE));
    });
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_gets_rich_buying_and_selling_back() {
        for who in 0..PEOPLE.len() {
            for id in crate::icons::every_item() {
                let o = Offer { id, left: 1, lot: 1 };
                for k in [0.0, 0.25] {
                    let mut it = Item::new(id, 1);
                    it.loaded = 0;
                    let back = offer_for(who, &it, k);
                    assert!(back <= price(&o, k), "{id:?}: costs {}, sells back for {back}", price(&o, k));
                }
            }
        }
    }

    #[test]
    fn stock_is_the_same_all_day_and_changes_overnight() {
        for who in 0..PEOPLE.len() {
            assert_eq!(stock(who, 3), stock(who, 3));
            assert_ne!(stock(who, 3), stock(who, 4));
            for day in 1..30 {
                let s = stock(who, day);
                assert!(s.len() > 5, "day {day}: only {} things", s.len());
                assert!(s.iter().all(|o| o.left > 0 && deals_in(who, o.id.def().cat)));
            }
        }
    }

    #[test]
    fn worn_guns_fetch_less_and_parts_add_to_the_price() {
        let gun = Item::loaded(ItemId::Ak74m, 0);
        let worn = Item { condition: 0.4, ..gun.clone() };
        let kitted = Item { mods: vec![ItemId::Suppressor545], ..gun.clone() };
        let ask = |i: &Item| offer_for(1, i, 0.0);
        assert!(ask(&worn) < ask(&gun) && ask(&gun) < ask(&kitted));
        assert!(offer_for(0, &gun, 0.0) < ask(&gun), "Mara doesn't deal in guns");
    }
}
