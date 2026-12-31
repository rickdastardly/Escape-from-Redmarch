//! The market: what other people are selling, and somewhere to sell what no trader pays properly for.
//!
//! You need to have got somewhere first, you pay to put a thing up whether it sells or not (more
//! the further what you ask is from what it's worth), and only what you've found yourself can go up.
//! There are always some of the city's own people at it as well, so there's something on it however
//! few are playing. The server keeps it: this has what it goes by. The page is flea_page.rs.

use super::hideout::HOUR;
use crate::{
    finds::FINDS,
    goods::GOODS,
    items::{Category, Item, ItemId},
};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use serde::{Deserialize, Serialize};

/// The level it opens at.
pub const FROM: u32 = 10;
/// How long a thing stays up.
pub const LASTS: u32 = 48 * HOUR;
/// How many to a page.
pub const PAGE: usize = 12;
/// Who a parcel's from when it's from here.
pub const MARKET: u8 = 255;
/// Numbers from here up are the city's own people's.
pub const THEIRS: u32 = 1 << 31;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lot {
    pub n: u32,
    pub who: String,
    pub item: Item,
    /// For all of it.
    pub price: u32,
    pub until: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Cheap,
    Dear,
    Ending,
}

/// What somebody's looking for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Search {
    pub name: String,
    pub cat: Option<Shelf>,
    pub by: Sort,
    pub page: u16,
}

/// The parts it's in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shelf {
    Guns,
    Parts,
    Rounds,
    Gear,
    Medicine,
    Food,
    Valuables,
    Materials,
    Keys,
}

impl Shelf {
    pub const ALL: [Shelf; 9] = [Shelf::Guns, Shelf::Parts, Shelf::Rounds, Shelf::Gear, Shelf::Medicine, Shelf::Food, Shelf::Valuables, Shelf::Materials, Shelf::Keys];

    pub fn name(self) -> &'static str {
        match self {
            Shelf::Guns => "Guns",
            Shelf::Parts => "Gun parts",
            Shelf::Rounds => "Rounds",
            Shelf::Gear => "Gear",
            Shelf::Medicine => "Medicine",
            Shelf::Food => "Food",
            Shelf::Valuables => "Valuables",
            Shelf::Materials => "Materials",
            Shelf::Keys => "Keys",
        }
    }

    pub fn of(id: ItemId) -> Shelf {
        if id.magazine().is_some() {
            return Shelf::Guns;
        }
        match id.def().cat {
            Category::Ammo => Shelf::Rounds,
            Category::Medical => Shelf::Medicine,
            Category::Food => Shelf::Food,
            Category::Key => Shelf::Keys,
            Category::Valuable | Category::Electronics => Shelf::Valuables,
            Category::Resource | Category::Tool => Shelf::Materials,
            Category::Weapon => Shelf::Guns,
            Category::Backpack | Category::Rig | Category::Helmet | Category::Armour | Category::Headset | Category::Mask | Category::Glasses => Shelf::Gear,
            _ => Shelf::Parts,
        }
    }
}

/// What can be asked for there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Flea {
    Look(Search),
    /// The thing in the stash with this number, for so much.
    Put(u32, u32),
    Buy(u32),
    /// Your own, back again. You don't get back what it cost to put it up.
    Pull(u32),
}

/// What it says.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Shown {
    pub lots: Vec<Lot>,
    /// How many there are in all.
    pub of: u32,
    pub mine: Vec<Lot>,
}

/// What a thing's worth as it is.
pub fn worth(i: &Item) -> u32 {
    let wears = i.id.magazine().is_some() || i.id.is_armour();
    let state = if wears { 0.3 + 0.7 * i.condition } else { i.charge_left().map_or(1.0, |(c, m)| c as f32 / m as f32) };
    let mods: u32 = i.mods.iter().map(|m| m.value()).sum();
    (((i.id.value() * i.count as u32) as f32 * state) as u32 + mods).max(1)
}

/// What it costs to put something worth `v` up for `p`: a bit of each, and far more of whichever
/// the other's nowhere near. `off` is what the intel centre takes off it.
pub fn fee(v: u32, p: u32, off: f32) -> u32 {
    let (v, p) = (v.max(1) as f32, p.max(1) as f32);
    let (mut po, mut pr) = ((v / p).log10(), (p / v).log10());
    if p < v {
        po = po.powf(1.08);
    } else {
        pr = pr.powf(1.08);
    }
    ((0.03 * v * 4f32.powf(po) + 0.03 * p * 4f32.powf(pr)) * (1.0 - off)).ceil() as u32
}

/// How many things you can have up at once.
pub fn room(level: u32) -> usize {
    match level {
        0..10 => 0,
        10..16 => 3,
        16..24 => 5,
        24..34 => 8,
        _ => 12,
    }
}

/// Whether it can go up at all. `found`: the numbers of what they've brought out of raids.
pub fn may(i: &Item, price: u32, found: &[u32], up: usize, level: u32) -> Result<(), String> {
    if level < FROM {
        return Err(format!("You have to be level {FROM}."));
    }
    if up >= room(level) {
        return Err("You've as much up as they'll let you.".into());
    }
    if i.id == ItemId::Cash || i.inside.as_ref().is_some_and(|g| !g.items.is_empty()) {
        return Err("You can't sell that here.".into());
    }
    if i.id.def().stack == 1 && !found.contains(&i.uid) {
        return Err("Only what you've found in a raid and brought out.".into());
    }
    if price == 0 || price > worth(i).saturating_mul(100) {
        return Err("Nobody's going to believe that.".into());
    }
    Ok(())
}

/// If one of the city's own will have it: how long it takes them to come by, seconds. The nearer it
/// is to a bargain the sooner. `roll` is 0 to 1.
pub fn taken_after(v: u32, p: u32, roll: f32) -> Option<u32> {
    let k = p as f32 / v.max(1) as f32;
    if k > 1.45 {
        return None;
    }
    let hours = 0.3 + (k - 0.6).max(0.0).powf(2.0) * 40.0 * (0.4 + roll);
    (hours < 47.0).then_some((hours * HOUR as f32) as u32)
}

const NAMES: [&str; 28] = [
    "Aldwin", "Brannock", "Cole", "Dunmarrow", "Ebba", "Fenwick", "Greta", "Hobb", "Isbet", "Joss", "Kester", "Lorne", "Merrin", "Nettle", "Osric", "Pell", "Quarrie", "Reave", "Sorrel", "Thackeray", "Una", "Vesper", "Wick", "Yarrow", "Oldcastle", "Three Dogs",
    "Bess of the Fen", "Nobody",
];

/// What the city's own people have up on a day: the same whoever's looking.
pub fn theirs(day: u32) -> Vec<Lot> {
    let rng = &mut StdRng::seed_from_u64(0xf1ea ^ (day as u64) << 20);
    let every: Vec<ItemId> = GOODS.iter().chain(FINDS).map(|g| g.id).chain(super::market::STALLS.iter().flat_map(|s| s.has.iter().map(|h| h.0))).filter(|i| *i != ItemId::Cash).collect();
    let from = day as u64 * 86_400;
    (0..140)
        .filter_map(|n| {
            let id = *every.choose(rng)?;
            // Rounds come by the box, and everything else by the handful.
            let count = match id.def().stack {
                1 => 1,
                s if s >= 20 && id.def().cat == Category::Ammo => rng.random_range(s / 3..=s),
                s => rng.random_range(1..=s.min(6)),
            };
            let k: f32 = 1.05 + rng.random::<f32>().powi(2) * 1.3;
            let price = ((id.value() * count as u32) as f32 * k).ceil().max(2.0) as u32;
            // (Its number's its place in the list, so that it's the same thing every time.)
            let item = Item { uid: THEIRS + n, ..Item::new(id, count) };
            Some(Lot { n: THEIRS + n, who: (*NAMES.choose(rng)?).into(), item, price, until: from + 86_400 + rng.random_range(0..3600) })
        })
        .collect()
}

/// The page of all that which somebody asked for, and how many there were.
pub fn find(all: impl Iterator<Item = Lot>, s: &Search) -> (Vec<Lot>, u32) {
    let name = s.name.trim().to_lowercase();
    let mut got: Vec<Lot> = all.filter(|l| s.cat.is_none_or(|c| Shelf::of(l.item.id) == c)).filter(|l| name.is_empty() || l.item.id.def().name.to_lowercase().contains(&name)).collect();
    let each = |l: &Lot| l.price as u64 * 1000 / l.item.count.max(1) as u64;
    match s.by {
        Sort::Cheap => got.sort_by_key(|l| (each(l), l.n)),
        Sort::Dear => got.sort_by_key(|l| (std::cmp::Reverse(each(l)), l.n)),
        Sort::Ending => got.sort_by_key(|l| (l.until, l.n)),
    }
    let of = got.len() as u32;
    (got.into_iter().skip(s.page as usize * PAGE).take(PAGE).collect(), of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_too_much_costs_more_to_try() {
        let (fair, dear, cheap) = (fee(1000, 1000, 0.0), fee(1000, 5000, 0.0), fee(1000, 100, 0.0));
        assert_eq!(fair, 60);
        assert!(dear > fair * 6 && cheap > fair * 2, "{fair} {dear} {cheap}");
        assert_eq!(fee(1000, 1000, 0.3), 42);
    }

    #[test]
    fn bargains_go_quickly_and_nobody_pays_anything_for_anything() {
        assert!(taken_after(1000, 700, 0.5).unwrap() < taken_after(1000, 1200, 0.5).unwrap());
        assert!(taken_after(1000, 2000, 0.0).is_none());
    }

    #[test]
    fn only_what_you_found_and_only_when_youre_known() {
        let i = Item::new(ItemId::GoldWatch, 1);
        assert!(may(&i, 1000, &[i.uid], 0, 9).is_err());
        assert!(may(&i, 1000, &[], 0, 12).is_err());
        assert!(may(&i, 1000, &[i.uid], 0, 12).is_ok());
        assert!(may(&i, 1000, &[i.uid], 3, 12).is_err());
        assert!(may(&i, 0, &[i.uid], 0, 12).is_err());
        assert!(may(&Item::new(ItemId::Ammo762, 30), 100, &[], 0, 12).is_ok());
    }

    #[test]
    fn theres_always_something_and_its_the_same_for_everybody() {
        let (a, b) = (theirs(20_000), theirs(20_000));
        assert!(a.len() > 100);
        assert!(a.iter().zip(&b).all(|(a, b)| (a.n, a.item.id, a.price, a.item.count) == (b.n, b.item.id, b.price, b.item.count)));
        let (got, of) = find(a.iter().cloned(), &Search { cat: Some(Shelf::Valuables), ..Default::default() });
        assert!(got.len() == PAGE.min(of as usize) && got.iter().all(|l| Shelf::of(l.item.id) == Shelf::Valuables));
        let one = &a[7];
        let (got, _) = find(a.iter().cloned(), &Search { name: one.item.id.def().name[..4].to_uppercase(), ..Default::default() });
        assert!(got.iter().any(|l| l.item.id == one.item.id));
        // Never for less than a trader would give you for it.
        assert!(a.iter().all(|l| l.price >= worth(&l.item)));
    }
}
