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
    items::{Category, Grid, GridRef, Inventory, Item, ItemId, LootBox, Rarity},
    market::{self, Holder},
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

/// Somebody with a stall at a market: they come after everybody with a name in the story.
fn holder(who: usize) -> Option<&'static Holder> {
    market::holders().get(who.checked_sub(PEOPLE.len())?)
}

pub fn at_stall(i: usize) -> usize {
    PEOPLE.len() + i
}

fn everybody() -> usize {
    PEOPLE.len() + market::holders().len()
}

fn name_of(who: usize) -> &'static str {
    holder(who).map_or_else(|| PEOPLE[who].name, |h| h.name.as_str())
}

/// What a market's calling out for pays more, whoever's stall it is there.
fn extra(who: usize, day: u32, c: Category) -> f32 {
    holder(who).map_or(0.0, |h| market::premium(h.market, day, c))
}

/// What they deal in, as you'd say it: "Medicine, food and cloth".
fn line_of(who: usize) -> String {
    use Category::*;
    let words = [(Weapon, "guns"), (Ammo, "rounds"), (Magazine, "magazines"), (Part, "gun parts"), (Medical, "medicine"), (Food, "food"), (Helmet, "helmets"), (Rig, "vests"), (Backpack, "packs"), (Tool, "tools"), (Electronics, "electronics"), (Resource, "materials"), (Key, "keys"), (Case, "cases")];
    let all: Vec<&str> = words.into_iter().filter(|(c, _)| deals_in(who, *c)).map(|(_, w)| w).collect();
    let (last, rest) = all.split_last().expect("everyone deals in something");
    let s = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
    s[..1].to_uppercase() + &s[1..]
}

/// What each person mostly deals in: they carry these, and give a fair price for them.
fn deals_in(who: usize, cat: Category) -> bool {
    use Category::*;
    if let Some(h) = holder(who) {
        return h.line.deals_in(cat);
    }
    match PEOPLE[who].id {
        "mara" => matches!(cat, Key | Medical | Food | Resource | Backpack | Rig | Valuable),
        // What a quartermaster walked off with.
        "varley" => matches!(cat, Case | Ammo | Magazine | Helmet | Rig | Part | Medical | Valuable),
        "magda" => matches!(cat, Key | Tool | Resource | Food | Medical | Valuable),
        "tallow" => matches!(cat, Case | Weapon | Ammo | Magazine | Part | Valuable),
        "hester" => matches!(cat, Food | Rig | Backpack | Resource | Medical | Valuable),
        "quill" => matches!(cat, Key | Electronics | Valuable | Part | Weapon),
        "lammas" => matches!(cat, Medical | Helmet | Rig | Ammo | Valuable),
        "imre" => matches!(cat, Tool | Resource | Food | Magazine | Valuable),
        "sedge" => matches!(cat, Key | Food | Medical | Resource | Backpack | Valuable),
        "crispin" => matches!(cat, Key | Case | Tool | Electronics | Valuable | Part),
        "strand" => matches!(cat, Case | Weapon | Ammo | Magazine | Helmet | Rig | Valuable),
        "dessa" => matches!(cat, Ammo | Magazine | Part | Medical | Rig | Valuable),
        "isolde" => matches!(cat, Case | Medical | Food | Resource | Valuable),
        "barnaby" => matches!(cat, Key | Case | Tool | Valuable | Backpack | Food),
        "katya" => matches!(cat, Key | Electronics | Tool | Resource | Part | Valuable),
        "wynn" => matches!(cat, Key | Electronics | Valuable | Backpack | Medical),
        "tam" => matches!(cat, Food | Weapon | Ammo | Resource | Valuable),
        "rowan" => matches!(cat, Tool | Weapon | Ammo | Key | Backpack | Valuable),
        "posy" => matches!(cat, Food | Medical | Resource | Case | Valuable),
        "dez" => matches!(cat, Key | Case | Electronics | Valuable | Food | Magazine),
        _ => matches!(cat, Key | Case | Weapon | Ammo | Magazine | Part | Tool | Helmet | Electronics | Valuable),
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
        Category::Resource => id.def().stack.min(5),
        _ => 1,
    }
}

/// What `who` has today: the staples always, the rarer things some days.
pub fn stock(who: usize, day: u32) -> Vec<Offer> {
    let mut rng = StdRng::seed_from_u64(0x7ade_0000 ^ (day as u64) << 8 ^ who as u64);
    let mut all: Vec<ItemId> = crate::icons::every_item().into_iter().filter(|i| deals_in(who, i.def().cat) && i.def().cat != Category::Valuable && *i != ItemId::LakeWater && !crate::goods::is_marked(*i)).collect();
    all.shuffle(&mut rng);
    let mut out: Vec<Offer> = Vec::new();
    for id in all {
        // There's a lot of odds and ends in the world, and only so much of it on one table.
        let odd = if holder(who).is_some() { 1.3 } else if crate::goods::GOODS.iter().any(|g| g.id == id) { 0.45 } else { 1.0 };
        let (chance, most) = match id.rarity() {
            Rarity::Common => (0.85, 6),
            Rarity::Uncommon => (0.5, 3),
            Rarity::Rare => (0.2, 1),
        };
        if rng.random::<f32>() < chance * odd {
            out.push(Offer { id, left: rng.random_range(1..=most) * if lot(id) > 1 { 2 } else { 1 }, lot: lot(id) });
        }
    }
    out.sort_by_key(|o| (o.id.def().cat as u8, o.id.value(), o.id.def().name));
    out
}

/// How much of a discount the tasks you've done for them have earned: 2.5% each, 25% at most.
pub fn standing(story: &Story, ties: &Ties, who: usize) -> f32 {
    if holder(who).is_some() {
        // (Market folk are nobody's friend and nobody's enemy. The more you've done, the more they've heard.)
        return ((0..story.defs.len()).filter(|i| story.status[*i] == Status::Done).count() as f32 * 0.001).min(0.1);
    }
    let done = (0..story.defs.len()).filter(|i| story.status[*i] == Status::Done && story.defs[*i].giver == PEOPLE[who].id).count();
    (done as f32 * 0.025).min(0.25) + ties.discount(PEOPLE[who].side)
}

/// What a lot costs you today: a third off whatever a market has too much of.
pub fn price(who: usize, o: &Offer, standing: f32, day: u32) -> u32 {
    let off = if holder(who).is_some_and(|h| market::plenty(h.market, day) == o.id.def().cat) { 0.66 } else { 1.0 };
    ((o.id.value() * o.lot as u32) as f32 * (1.25 - standing) * off).round().max(1.0) as u32
}

/// What they'll give you for this, as it is: less for worn guns, more with parts on, and less
/// from someone who doesn't deal in it.
pub fn offer_for(who: usize, it: &Item, standing: f32, day: u32) -> u32 {
    if it.id == ItemId::Cash {
        return 0;
    }
    let wears = it.id.magazine().is_some() || it.id.is_armour();
    let state = if wears { 0.3 + 0.7 * it.condition } else { it.charge_left().map_or(1.0, |(c, m)| c as f32 / m as f32) };
    // (A case goes with whatever's in it.)
    let within: u32 = it.inside.iter().flat_map(|g| g.all()).map(|i| if i.id == ItemId::Cash { i.count as u32 } else { offer_for(who, &Item { inside: None, ..i.clone() }, standing, day) }).sum();
    let one = it.id.value() as f32 * state + it.mods.iter().map(|m| m.value() as f32).sum::<f32>();
    // (Wood and stone are lying about everywhere: nobody pays much for them.)
    // (Unless it's to somebody who sells it on by the lorry load.)
    let cat = it.id.def().cat;
    let scrap = holder(who).is_some_and(|h| h.line == market::Line::Scrap);
    let mine = deals_in(who, cat);
    let keen = if it.id.value() == 1 && !scrap { 0.15 } else if mine { 0.55 + standing * 0.6 } else { 0.3 };
    let keen = keen * (1.0 + if mine { extra(who, day, cat) } else { 0.0 });
    let rounds = it.round().map_or(0.0, |r| r.value() as f32 * it.loaded as f32 * 0.4);
    ((one * it.count as f32) * keen + rounds).floor() as u32 + within
}

/// The trade that's on.
#[derive(Resource, Default)]
pub struct Deal {
    pub who: usize,
    stock: Vec<Vec<Offer>>,
    day: Option<u32>,
    /// The truck you've parked by them, if you have: its storage.
    truck: Vec<Entity>,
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
        app.init_resource::<Deal>().add_systems(Update, (restock, up_to_the_counter.after(crate::player::interact), keys, parked, rebuild).chain());
    }
}

fn restock(clock: Res<DayClock>, mut deal: ResMut<Deal>) {
    if deal.day != Some(clock.day) {
        deal.day = Some(clock.day);
        deal.stock = (0..everybody()).map(|who| stock(who, clock.day)).collect();
        deal.dirty = true;
    }
}

/// Pressing E on somebody with a stall.
fn up_to_the_counter(mut msgs: MessageReader<crate::story::TalkTo>, stalls: Query<&market::Counter>, mut deal: ResMut<Deal>, mut mode: ResMut<UiMode>, mut say: MessageWriter<crate::voice::Say>) {
    for m in msgs.read() {
        let Ok(c) = stalls.get(m.0) else { continue };
        let line = market::greet(c.0);
        if crate::voice::exists(&line) {
            say.write(crate::voice::Say::line(line, market::holders()[c.0].name.as_str()));
        }
        deal.with(at_stall(c.0));
        *mode = UiMode::Trade;
    }
}

/// How near a truck has to be to sell out of the back of it.
const BY: f32 = 45.0;

/// Which of your trucks is parked near by: the nearest one with anything in it.
fn parked(mode: Res<UiMode>, mut deal: ResMut<Deal>, player: Query<&GlobalTransform, With<crate::player::Player>>, beds: Query<(Entity, &GlobalTransform, &LootBox, Has<crate::drive::Bed>), Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>) {
    if *mode != UiMode::Trade {
        return;
    }
    let Ok(me) = player.single().map(|p| p.translation()) else { return };
    let back = beds.iter().filter(|(_, t, _, bed)| *bed && t.translation().distance(me) < BY).min_by(|a, b| a.1.translation().distance_squared(me).total_cmp(&b.1.translation().distance_squared(me))).map(|(e, t, ..)| (e, t.translation()));
    let found: Vec<Entity> = back.map_or(Vec::new(), |(e, at)| std::iter::once(e).chain(beds.iter().filter(|(_, t, _, bed)| !*bed && t.translation().distance(at) < 6.0).map(|(e, ..)| e)).collect());
    if deal.truck != found {
        deal.truck = found;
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

/// Sell everything in the truck that's in their line.
#[derive(Component)]
struct SellLoad;

fn on_buy(ev: On<PointerClick>, q: Query<&Buy>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, keys: Res<ButtonInput<KeyCode>>, (story, level, ties, clock): (Res<Story>, Res<crate::level::Level>, Res<Ties>, Res<DayClock>), mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(b) = q.get(ev.event_target()) else { return };
    let who = deal.who;
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let times = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 5 } else { 1 };
    deal.dirty = true;
    for n in 0..times {
        let Some(o) = deal.stock[who].get_mut(b.0).filter(|o| o.left > 0 && crate::level::trusted_with(o.id) <= level.level()) else { return };
        let cost = price(who, o, k, clock.day);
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

/// Banknotes in as many bundles as it takes: into your bags, and what won't go there into the truck.
/// Gives back what there was no room for.
fn pay(inv: &mut Inventory, bed: Option<&mut Grid>, mut owed: u32) -> u32 {
    let most = ItemId::Cash.def().stack.max(1) as u32;
    let mut bed = bed;
    while owed > 0 {
        let n = owed.min(most);
        let left = match inv.add(Item::new(ItemId::Cash, n as u16)) {
            None => 0,
            Some(over) => match bed.as_deref_mut() {
                Some(b) => b.insert(over).map_or(0, |o| o.count as u32),
                None => over.count as u32,
            },
        };
        owed -= n - left;
        if left > 0 {
            break;
        }
    }
    owed
}

type Boxes<'w, 's> = Query<'w, 's, &'static mut LootBox, Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>;

fn on_sell(ev: On<PointerClick>, q: Query<&Sell>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, (story, ties, clock): (Res<Story>, Res<Ties>, Res<DayClock>), mut boxes: Boxes, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(s) = q.get(ev.event_target()) else { return };
    let k = standing(&story, &ties, deal.who) + knack.single().map_or(0.0, |p| p.knack.prices);
    // Off your back, or out of the truck.
    let from = deal.truck.iter().copied().find(|e| boxes.get(*e).is_ok_and(|b| b.grid.items.iter().any(|p| p.item.uid == s.0)));
    let it = match from {
        Some(e) => boxes.get(e).ok().and_then(|b| b.grid.items.iter().find(|p| p.item.uid == s.0).map(|p| p.item.clone())),
        None => inv.find(s.0).cloned(),
    };
    let Some(it) = it else { return };
    let paid = offer_for(deal.who, &it, k, clock.day);
    if paid == 0 {
        return;
    }
    let mut after = inv.clone();
    let mut bed = deal.truck.first().and_then(|e| boxes.get(*e).ok()).map(|b| b.grid.clone());
    let mut src = from.and_then(|e| boxes.get(e).ok()).map(|b| b.grid.clone());
    // (The one it comes out of and the one the change goes in can be the same.)
    let same = from.is_some() && from == deal.truck.first().copied();
    if let Some(g) = if same { bed.as_mut() } else { src.as_mut() } {
        g.items.retain(|p| p.item.uid != s.0);
    } else {
        for r in [GridRef::Pockets, GridRef::Rig, GridRef::Backpack] {
            if let Some(g) = after.grid_mut(r) {
                g.items.retain(|p| p.item.uid != s.0);
            }
        }
    }
    if pay(&mut after, bed.as_mut(), paid) > 0 {
        notify.write(Notify("No room for the money".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    if let (false, Some(e), Some(g)) = (same, from, src) {
        if let Ok(mut b) = boxes.get_mut(e) {
            b.grid = g;
        }
    }
    if let (Some(e), Some(g)) = (deal.truck.first(), bed) {
        if let Ok(mut b) = boxes.get_mut(*e) {
            b.grid = g;
        }
    }
    deal.dirty = true;
    deeds.write(Deed::Sold(paid));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// Everything in the back that they deal in, in one go.
fn on_sell_load(_: On<PointerClick>, knack: Query<&crate::player::Player>, mut deeds: MessageWriter<Deed>, (story, ties, clock): (Res<Story>, Res<Ties>, Res<DayClock>), mut boxes: Boxes, mut deal: ResMut<Deal>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let who = deal.who;
    let k = standing(&story, &ties, who) + knack.single().map_or(0.0, |p| p.knack.prices);
    let Some(mut g) = deal.truck.first().and_then(|e| boxes.get(*e).ok()).map(|b| b.grid.clone()) else { return };
    let (paid, sold) = load_worth(who, &g, k, clock.day);
    if sold == 0 {
        return;
    }
    g.items.retain(|p| !goes(who, &p.item, k, clock.day));
    let mut after = inv.clone();
    if pay(&mut after, Some(&mut g), paid) > 0 {
        notify.write(Notify("No room for the money".into()));
        return;
    }
    *inv = after;
    inv.dirty = true;
    if let Ok(mut b) = boxes.get_mut(deal.truck[0]) {
        b.grid = g;
    }
    deal.dirty = true;
    notify.write(Notify(format!("Sold {sold} things out of the truck for {paid} notes")));
    deeds.write(Deed::Sold(paid));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// Does this go when you sell the load? Only what they deal in, and never a case with things in it.
fn goes(who: usize, it: &Item, k: f32, day: u32) -> bool {
    it.id != ItemId::Cash && deals_in(who, it.id.def().cat) && it.inside.iter().all(|g| g.items.is_empty()) && offer_for(who, it, k, day) > 0
}

/// What they'd give for everything in there that's in their line, and how many things that is.
fn load_worth(who: usize, g: &Grid, k: f32, day: u32) -> (u32, usize) {
    g.items.iter().map(|p| &p.item).filter(|i| goes(who, i, k, day)).fold((0, 0), |(n, c), i| (n + offer_for(who, i, k, day), c + 1))
}

fn rebuild(mut commands: Commands, mode: Res<UiMode>, mut deal: ResMut<Deal>, inv: Res<Inventory>, (story, ties): (Res<Story>, Res<Ties>), level: Res<crate::level::Level>, binds: Res<crate::settings::Binds>, knack: Query<&crate::player::Player>, scrolls: Res<Scrolls>, (clock, boxes): (Res<DayClock>, Query<&LootBox, Or<(With<crate::drive::Bed>, With<crate::drive::Stow>)>>)) {
    if *mode != UiMode::Trade || !(deal.dirty || inv.dirty) {
        return;
    }
    deal.dirty = false;
    if let Some(r) = deal.root.take() {
        commands.entity(r).despawn();
    }
    let who = deal.who;
    let (name, day) = (name_of(who), clock.day);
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
                    c.spawn((Text::new(name.to_uppercase()), fonts::title(54.0), LetterSpacing::Px(3.0), TextColor(INK), Node { margin: UiRect::vertical(px(-6)), ..default() }));
                    let what = line_of(who);
                    let how = if k > 0.0 { format!("{what}.  {:.1}% off, for what you've done and how you haggle.", k * 100.0) } else { format!("{what}.  Do some tasks and the prices get better.") };
                    let how = match holder(who) {
                        Some(h) => {
                            let w = market::wanted(h.market, day);
                            format!("{}.  Wanted here today: {} (+{:.0}%) and {} (+{:.0}%).  Plenty of {}, a third off.", line_of(who), market::called(w[0].0), w[0].1 * 100.0, market::called(w[1].0), w[1].1 * 100.0, market::called(market::plenty(h.market, day)))
                        }
                        None => how,
                    };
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
                        let cost = price(who, o, k, day);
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
                panel(b, "YOURS", "What's in your bags, and in your truck if it's parked close by. Click to sell.", 2, scrolls.0[2], |l| {
                    let held: Vec<&Grid> = deal.truck.iter().filter_map(|e| boxes.get(*e).ok()).map(|b| &b.grid).collect();
                    let hauled: Vec<&Item> = held.iter().flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| i.id != ItemId::Cash).collect();
                    let mut mine: Vec<&Item> = [GridRef::Backpack, GridRef::Rig, GridRef::Pockets].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|i| i.id != ItemId::Cash).collect();
                    mine.sort_by_key(|i| std::cmp::Reverse(offer_for(who, i, k, day)));
                    if mine.is_empty() && hauled.is_empty() {
                        l.spawn((Text::new("Nothing to sell."), font(13.0), TextColor(DIM)));
                    }
                    let mut hauled = hauled;
                    hauled.sort_by_key(|i| std::cmp::Reverse(offer_for(who, i, k, day)));
                    let first = hauled.first().map(|i| i.uid);
                    let (worth, many) = held.first().map_or((0, 0), |g| load_worth(who, g, k, day));
                    for it in hauled.into_iter().chain(mine.iter().copied()) {
                        if Some(it.uid) == first {
                            l.spawn(Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, margin: UiRect::bottom(px(2)), ..default() }).with_children(|h| {
                                h.spawn((Text::new("IN YOUR TRUCK"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.8))));
                                if many > 0 {
                                    h.spawn((SellLoad, Node { padding: UiRect::axes(px(14), px(7)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(GOLD.with_alpha(0.9))))
                                        .with_children(|b| {
                                            b.spawn((Text::new(format!("SELL THE LOAD  {worth} NOTES")), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(1.5), TextColor(Color::srgb(0.06, 0.05, 0.03)), Pickable::IGNORE));
                                        })
                                        .observe(on_sell_load);
                                }
                            });
                        }
                        if first.is_some() && mine.first().is_some_and(|m| m.uid == it.uid) {
                            l.spawn((Text::new("IN YOUR BAGS"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.8)), Node { width: percent(100), margin: UiRect::top(px(10)), ..default() }));
                        }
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
                            note = format!("{}not {} line", if note.is_empty() { String::new() } else { note + "  |  " }, format!("{}'s", name_of(who).split(' ').next().unwrap_or_default()));
                        }
                        let up = if deals_in(who, it.id.def().cat) { extra(who, day, it.id.def().cat) } else { 0.0 };
                        if up > 0.0 {
                            note = format!("{}wanted today, +{:.0}%", if note.is_empty() { String::new() } else { note + "  |  " }, up * 100.0);
                        }
                        let paid = offer_for(who, it, k, day);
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
        // (Standing still, that is. From one market to another, you can.)
        for (who, day) in (0..PEOPLE.len()).map(|w| (w, 1)).chain((0..market::holders().len()).flat_map(|h| [2, 9].map(|d| (at_stall(h), d)))) {
            for id in crate::icons::every_item() {
                let o = Offer { id, left: 1, lot: 1 };
                for k in if holder(who).is_some() { [0.0, 0.15] } else { [0.0, 0.25] } {
                    let mut it = Item::new(id, 1);
                    it.loaded = 0;
                    let (back, cost) = (offer_for(who, &it, k, day), price(who, &o, k, day));
                    assert!(back <= cost, "{} and {id:?}: costs {cost}, sells back for {back}", name_of(who));
                }
            }
        }
    }

    #[test]
    fn a_truck_load_goes_in_one_and_the_money_fits() {
        let scrap = at_stall(0);
        let mut g = Grid::new(10, 6);
        for _ in 0..4 {
            g.insert(Item::new(ItemId::MetalParts, 20));
        }
        g.insert(Item::new(ItemId::Bandage, 2));
        let (worth, many) = load_worth(scrap, &g, 0.0, 3);
        assert!(worth > 0 && many >= 1);
        g.items.retain(|p| !goes(scrap, &p.item, 0.0, 3));
        assert_eq!(g.count(ItemId::MetalParts), 0);
        assert!(g.count(ItemId::Bandage) == 2, "that's not in his line");
        let mut inv = Inventory::starter();
        let (owed, had) = (90_000, inv.count(ItemId::Cash));
        let left = pay(&mut inv, Some(&mut g), owed);
        assert_eq!(inv.count(ItemId::Cash) - had + g.count(ItemId::Cash) + left, owed, "every note's somewhere");
    }

    #[test]
    fn stock_is_the_same_all_day_and_changes_overnight() {
        for who in (0..PEOPLE.len()).chain((0..5).map(at_stall)) {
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
        let ask = |i: &Item| offer_for(1, i, 0.0, 1);
        assert!(ask(&worn) < ask(&gun) && ask(&gun) < ask(&kitted));
        assert!(offer_for(0, &gun, 0.0, 1) < ask(&gun), "Mara doesn't deal in guns");
    }
}
