//! The notice board at every market. Whatever anybody has and doesn't want is pinned up there, at
//! what they think it's worth, which isn't always what it is. You can pin up your own: it goes for
//! nearly twice what a stall gives, but you have to wait for somebody to want it.
//!
//! There's one list for the whole country, and a new one every morning. The window's in `trade.rs`.

use crate::{
    Notify, UiMode,
    items::{Category, Item, ItemId, Rarity},
    ledger::Ledger,
    sky::DayClock,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng, seq::{IndexedRandom, SliceRandom}};
use serde::{Deserialize, Serialize};

/// Something somebody else has up.
#[derive(Clone, Debug)]
pub struct Notice {
    pub by: &'static str,
    pub item: Item,
    pub cost: u32,
}

/// Something of yours.
#[derive(Clone, Serialize, Deserialize)]
pub struct Pinned {
    pub item: Item,
    pub ask: u32,
    /// When somebody'll want it.
    due: f32,
}

const NAMES: [&str; 28] = [
    "Halloran", "Mrs Teague", "Little Dunstan", "The Widow Carrow", "Osk", "Benno", "Pike", "Aunt Sal", "Two Coats", "Merriman", "Fenwick", "J. Rudd", "Old Tolliver", "Cass", "Hob", "The Tinker", "Lorne", "Miss Ivory", "Garth", "Wick",
    "Penny Marl", "Doctor No-Name", "Thackeray", "Bix", "The Ferryman", "Sorrel", "Quill", "Nan Hollis",
];

/// How many are up each day.
pub const UP: usize = 18;

/// What's up today. The same for everybody, all day.
pub fn notices(day: u32) -> Vec<Notice> {
    let mut rng = StdRng::seed_from_u64(0x0b0a_4d00 ^ (day as u64).wrapping_mul(0x9e37_79b9));
    let all: Vec<ItemId> = crate::icons::every_item().into_iter().filter(|i| !matches!(*i, ItemId::Cash | ItemId::LakeWater) && i.value() > 1).collect();
    let mut names = NAMES.to_vec();
    names.shuffle(&mut rng);
    let mut out: Vec<Notice> = Vec::new();
    while out.len() < UP {
        let id = *all.choose(&mut rng).expect("there are things in the world");
        // More that's worth walking to a market for than a stall has.
        let keep = match id.rarity() {
            Rarity::Common => 0.35,
            Rarity::Uncommon => 0.8,
            Rarity::Rare => 1.0,
        } * if id.def().cat == Category::Key { 0.4 } else { 1.0 };
        if !rng.random_bool(keep) || out.iter().any(|n| n.item.id == id) {
            continue;
        }
        let gun = id.magazine().is_some();
        let lot = match id.def().cat {
            Category::Ammo if !matches!(id, ItemId::FragGrenade | ItemId::SmokeGrenade) => id.def().stack.min(30),
            Category::Resource => id.def().stack.min(10),
            _ => 1,
        };
        let mut item = if gun { Item::loaded(id, 0) } else { Item::new(id, lot) };
        if gun || id.is_armour() {
            item.condition = rng.random_range(0.45..1.0);
        }
        // Some don't know what they've got. Some think they do.
        let think = *[0.8, 0.95, 1.1, 1.3, 1.6, 2.1].choose(&mut rng).expect("not empty");
        let cost = ((worth(&item) as f32 * think).round() as u32).max(2);
        out.push(Notice { by: names[out.len()], item, cost });
    }
    out.sort_by_key(|n| (n.item.id.def().cat as u8, n.cost));
    out
}

/// What it's worth, to somebody who wants one.
pub fn worth(it: &Item) -> u32 {
    if it.id == ItemId::Cash {
        return 0;
    }
    let state = if it.id.magazine().is_some() || it.id.is_armour() { 0.3 + 0.7 * it.condition } else { it.charge_left().map_or(1.0, |(c, m)| c as f32 / m as f32) };
    let one = it.id.value() as f32 * state + it.mods.iter().map(|m| m.value() as f32).sum::<f32>();
    let rounds = it.round().map_or(0.0, |r| r.value() as f32 * it.loaded as f32 * 0.6);
    (one * it.count as f32 + rounds) as u32
}

/// What you'd be asking for it: near enough what it's worth.
pub fn asking(it: &Item) -> u32 {
    // (Nobody walks to a market for a stick of wood.)
    if it.id.value() <= 1 || it.inside.iter().any(|g| !g.items.is_empty()) { 0 } else { (worth(it) as f32 * 0.92) as u32 }
}

/// How many of yours can be up at once.
pub fn room(level: u32) -> usize {
    3 + (level / 8).min(5) as usize
}

pub fn pin(item: Item, now: f32, rng: &mut impl Rng) -> Pinned {
    // Cheap things go quickly; there are fewer people with the money for the rest.
    let ask = asking(&item);
    let slow = (ask as f32 / 1500.0).min(1.0);
    Pinned { item, ask, due: now + rng.random_range(0.12..0.45) + slow * rng.random_range(0.1..0.6) }
}

/// Somebody's come by for it.
fn sold(clock: Res<DayClock>, mode: Res<UiMode>, mut ledger: ResMut<Ledger>, mut notify: MessageWriter<Notify>) {
    if *mode == UiMode::Menu || ledger.pinned.is_empty() {
        return;
    }
    let now = clock.now();
    if !ledger.pinned.iter().any(|p| now >= p.due) {
        return;
    }
    let gone: Vec<Pinned> = ledger.pinned.extract_if(.., |p| now >= p.due).collect();
    for p in gone {
        ledger.owed += p.ask;
        notify.write(Notify(format!("Sold off the notice board: {}, {} notes. It's waiting for you at any market.", p.item.id.def().name, p.ask)));
    }
}

pub struct BoardPlugin;

impl Plugin for BoardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sold);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_something_up_and_some_of_it_is_a_bargain() {
        let mut seen = std::collections::HashSet::new();
        let (mut cheap, mut dear) = (0, 0);
        for day in 1..60 {
            let all = notices(day);
            assert_eq!(all.len(), UP);
            assert!(all.iter().zip(notices(day)).all(|(a, b)| a.item.id == b.item.id && a.cost == b.cost), "the same all day");
            for n in all {
                assert!(n.cost > 0);
                cheap += (n.cost < worth(&n.item)) as u32;
                dear += (n.cost > worth(&n.item) * 3 / 2) as u32;
                // Nobody gets rich by reading it and walking to a stall.
                assert!(n.cost as f32 > worth(&n.item) as f32 * 0.75 - 2.0, "{:?} at {}", n.item.id, n.cost);
                seen.insert(n.item.id);
            }
        }
        assert!(cheap > 100 && dear > 100 && seen.len() > 150, "{cheap} {dear} {}", seen.len());
    }

    #[test]
    fn yours_goes_for_more_than_a_stall_gives_but_not_at_once() {
        let mut rng = StdRng::seed_from_u64(1);
        let it = Item::new(ItemId::GoldChain, 1);
        let p = pin(it.clone(), 5.0, &mut rng);
        assert!(p.due > 5.1 && p.ask as f32 > it.id.value() as f32 * 0.8);
        assert_eq!(asking(&Item::new(ItemId::Wood, 20)), 0);
        assert!(room(1) == 3 && room(50) == 8);
    }
}
