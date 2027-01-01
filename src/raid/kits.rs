//! Kits: what you had on, remembered, so all of it can be put back on out of your stash with one
//! press, and whatever isn't there bought. The server does it (between.rs); your game goes by the same
//! rules to show what it'd come to.

use super::market::{Dealings, STALLS, day};
use crate::{
    guns, mags,
    items::{Category, Grid, Inventory, Item, ItemId, Slot},
    trade,
};
use bevy::prelude::default;
use serde::{Deserialize, Serialize};

/// How many anybody can have.
pub const MOST: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub name: String,
    /// What goes where, and the parts on it.
    pub worn: Vec<(Slot, ItemId, Vec<ItemId>)>,
    pub rig: Option<ItemId>,
    pub pack: Option<ItemId>,
    /// Everything else you'd be carrying, added up.
    pub loose: Vec<(ItemId, u16)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Do {
    /// Remember what's on you now, in place of that one or as a new one.
    Keep(Option<u8>),
    /// Put it on, and first buy what you haven't got.
    Wear(u8, bool),
    Forget(u8),
}

/// What's loose on somebody, but for what's in their prison pocket, which they never lose.
fn bags(inv: &Inventory) -> impl Iterator<Item = &Grid> {
    [&inv.pockets].into_iter().chain([&inv.rig, &inv.backpack].into_iter().flatten().map(|b| &b.1))
}

fn carried(inv: &Inventory, id: ItemId) -> u16 {
    bags(inv).map(|g| g.count(id)).sum::<u32>().min(u16::MAX as u32) as u16
}

impl Kit {
    pub fn of(inv: &Inventory) -> Self {
        let mut k = Kit { rig: inv.rig.as_ref().map(|r| r.0.id), pack: inv.backpack.as_ref().map(|b| b.0.id), ..Kit::default() };
        k.worn = Slot::ALL.into_iter().filter_map(|s| inv.slot(s).map(|i| (s, i.id, i.mods.clone()))).collect();
        for i in bags(inv).flat_map(|g| g.items.iter().map(|p| &p.item)).filter(|i| i.id != ItemId::Cash) {
            match k.loose.iter_mut().find(|l| l.0 == i.id) {
                Some(l) => l.1 = l.1.saturating_add(i.count),
                None => k.loose.push((i.id, i.count)),
            }
        }
        k.name = k.worn.iter().find(|w| w.0 == Slot::Primary).or(k.worn.first()).map_or("Light".into(), |w| w.1.def().short.to_string());
        k
    }

    pub fn empty(&self) -> bool {
        self.worn.is_empty() && self.rig.is_none() && self.pack.is_none() && self.loose.is_empty()
    }

    /// Put it all on out of the stash, as far as it goes, and top up what holds rounds. What's in the
    /// way goes into the stash. What there wasn't any of, or no room for.
    pub fn put_on(&self, inv: &mut Inventory, stash: &mut Grid) -> Vec<(ItemId, u16)> {
        let mut short = Vec::new();
        for (cat, want) in [(Category::Rig, self.rig), (Category::Backpack, self.pack)] {
            let Some(id) = want else { continue };
            let on = if cat == Category::Rig { &inv.rig } else { &inv.backpack };
            if on.as_ref().is_some_and(|b| b.0.id == id) {
                continue;
            }
            // (One with things in it stays on: nobody wants those tipped out.)
            let full = on.as_ref().is_some_and(|b| !b.1.items.is_empty() || !fits(stash, &b.0));
            let Some(new) = (!full).then(|| best(stash, id, &[])).flatten().and_then(|u| lift(stash, u)) else {
                short.push((id, 1));
                continue;
            };
            // (Its place in there's gone by now, if it's a smaller one.)
            let was = stash.clone();
            if let Some(old) = inv.take_off(cat)
                && let Some(old) = stash.insert(old)
            {
                *stash = was;
                let _ = (inv.equip_container(old), stash.insert(new));
                short.push((id, 1));
                continue;
            }
            match inv.equip_container(new) {
                Ok(None) => {}
                Ok(Some(back)) => _ = stash.insert(back),
                Err(back) => {
                    let _ = stash.insert(back);
                    short.push((id, 1));
                }
            }
        }
        for (s, id, mods) in &self.worn {
            if inv.slot(*s).is_some_and(|i| i.id == *id) {
                continue;
            }
            let Some(new) = best(stash, *id, mods).and_then(|u| lift(stash, u)) else {
                short.push((*id, 1));
                continue;
            };
            // (If there's no room for what's there now, it stays there.)
            if inv.slot(*s).is_some_and(|old| !fits(stash, old)) {
                let _ = stash.insert(new);
                short.push((*id, 1));
                continue;
            }
            if let Some(old) = inv.unequip(*s) {
                let _ = stash.insert(old);
            }
            match inv.equip(*s, new) {
                Ok(None) => {}
                Ok(Some(back)) | Err(back) => {
                    let _ = stash.insert(back);
                    short.push((*id, 1));
                }
            }
        }
        // Whatever takes up most room goes in first.
        let mut loose = self.loose.clone();
        loose.sort_by_key(|l| std::cmp::Reverse(l.0.def().w as u16 * l.0.def().h as u16));
        for (id, n) in loose {
            let mut wants = n.saturating_sub(carried(inv, id));
            while wants > 0 {
                let Some(mut i) = best(stash, id, &[]).and_then(|u| lift(stash, u)) else { break };
                if i.count > wants {
                    let mut rest = i.clone();
                    rest.count -= wants;
                    i = Item { count: wants, ..Item::new(id, 1) };
                    let _ = stash.insert(rest);
                }
                let had = i.count;
                if let Some(back) = inv.stow(i) {
                    wants -= had - back.count.min(had);
                    let _ = stash.insert(back);
                    break;
                }
                wants -= had;
            }
            if wants > 0 {
                short.push((id, wants));
            }
        }
        for (id, n) in top_up(inv, stash) {
            match short.iter_mut().find(|s| s.0 == id) {
                Some(s) => s.1 = s.1.saturating_add(n),
                None => short.push((id, n)),
            }
        }
        inv.dirty = true;
        short
    }

    /// What wouldn't be there, if you put it on.
    pub fn short(&self, inv: &Inventory, stash: &Grid) -> Vec<(ItemId, u16)> {
        self.put_on(&mut inv.clone(), &mut stash.clone())
    }
}

/// The one of those in there to take: with the most of those parts on, then the best kept and fullest.
fn best(stash: &Grid, id: ItemId, mods: &[ItemId]) -> Option<u32> {
    let of = |i: &Item| (i.mods.iter().filter(|m| mods.contains(m)).count() as f32) * 10.0 + i.condition + i.loaded as f32 * 0.02;
    stash.items.iter().map(|p| &p.item).filter(|i| i.id == id && i.condition > 0.0 && i.inside.as_ref().is_none_or(|g| g.items.is_empty() || id.def().cat != Category::Rig)).max_by(|a, b| of(a).total_cmp(&of(b))).map(|i| i.uid)
}

fn lift(g: &mut Grid, uid: u32) -> Option<Item> {
    let n = g.items.iter().position(|p| p.item.uid == uid)?;
    Some(g.items.remove(n).item)
}

fn fits(g: &Grid, i: &Item) -> bool {
    g.clone().insert(i.clone()).is_none()
}

/// Every gun and magazine on you filled out of the stash, with whatever's in it already. The rounds
/// there weren't.
fn top_up(inv: &mut Inventory, stash: &mut Grid) -> Vec<(ItemId, u16)> {
    let mut short = Vec::new();
    let guns: Vec<u32> = inv.slots.iter().flatten().map(|i| i.uid).collect();
    let mags: Vec<u32> = bags(inv).flat_map(|g| g.items.iter().map(|p| p.item.uid)).collect();
    for uid in guns.into_iter().chain(mags) {
        let Some(i) = inv.find_mut(uid) else { continue };
        let holds = if i.id.magazine().is_some() { guns::capacity(i) } else { mags::holds(i.id) };
        let (Some(holds), Some(round)) = (holds, i.round()) else { continue };
        let wants = holds.saturating_sub(i.loaded);
        let got = stash.take(round, wants as u32) as u16;
        if got < wants {
            short.push((round, wants - got));
        }
        if got > 0 {
            i.loaded += got;
            (i.known, i.round) = (Some(i.loaded), Some(round));
        }
    }
    short
}

/// Where to get it for the least, out of what they'd sell you today: who from, how many to a lot, how
/// many lots there still are, and what one costs.
pub fn cheapest(id: ItemId, deals: &Dealings, intel: u8, now: u64) -> Option<(u8, u16, u16, u32)> {
    let today = day(now);
    STALLS
        .iter()
        .flat_map(|s| s.has.iter().filter(|h| h.0 == id && h.1 as usize <= deals.trust(s.who)).map(move |h| (s.who, h)))
        .filter_map(|(who, (id, _, lot, most))| {
            let o = trade::Offer { id: *id, left: *most, lot: *lot };
            let left = deals.left(who, &o, today);
            (left > 0).then(|| (who, *lot, left, trade::price(who as usize, &o, deals.off(who, intel), today)))
        })
        .min_by(|a, b| (a.3 as f32 / a.1 as f32).total_cmp(&(b.3 as f32 / b.1 as f32)))
}

/// All of that bought: from whom, of what, how many lots, and what it comes to. And what nobody has.
fn shopping(short: &[(ItemId, u16)], deals: &Dealings, intel: u8, now: u64) -> (Vec<(u8, ItemId, u16)>, u32, Vec<ItemId>) {
    let (mut buy, mut cost, mut none) = (Vec::new(), 0, Vec::new());
    for (id, n) in short {
        match cheapest(*id, deals, intel, now) {
            Some((who, lot, left, each)) if n.div_ceil(lot) <= left => {
                buy.push((who, *id, n.div_ceil(lot)));
                cost += each * n.div_ceil(lot) as u32;
            }
            _ => none.push(*id),
        }
    }
    (buy, cost, none)
}

impl Kit {
    /// What there is to buy before it can all go on, what that comes to, and what nobody'll sell you.
    /// (More than once round it: a magazine that's bought wants rounds in it.)
    pub fn plan(&self, inv: &Inventory, stash: &Grid, deals: &Dealings, intel: u8, now: u64) -> (Vec<(u8, ItemId, u16)>, u32, Vec<ItemId>) {
        let (mut all, mut cost, mut none): (Vec<(u8, ItemId, u16)>, u32, Vec<ItemId>) = default();
        let mut had = Grid::new(stash.w, stash.h.saturating_add(40));
        had.items = stash.items.clone();
        for _ in 0..3 {
            let mut short = self.short(inv, &had);
            short.retain(|s| !none.contains(&s.0) && (s.0.def().cat == Category::Ammo || all.iter().all(|a| a.1 != s.0)));
            if short.is_empty() {
                break;
            }
            let (buy, some, no) = shopping(&short, deals, intel, now);
            cost += some;
            none.extend(no);
            for (who, id, lots) in buy {
                let lot = STALLS.iter().find(|s| s.who == who).and_then(|s| s.has.iter().find(|h| h.0 == id)).map_or(1, |h| h.2);
                let mut n = lots as u32 * lot as u32;
                let most = if id.magazine().is_some() { 1 } else { id.def().stack.max(1) as u32 };
                while n > 0 {
                    let i = if id.magazine().is_some() { Item::loaded(id, 0) } else { Item::new(id, n.min(most) as u16) };
                    let _ = had.insert(i);
                    n -= n.min(most);
                }
                match all.iter_mut().find(|a| (a.0, a.1) == (who, id)) {
                    Some(a) => a.2 += lots,
                    None => all.push((who, id, lots)),
                }
            }
        }
        (all, cost, none)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemId::*;

    fn dressed() -> Inventory {
        let mut inv = Inventory::starter();
        inv.slots = Default::default();
        for g in [&mut inv.pockets] {
            g.items.clear();
        }
        (inv.rig, inv.backpack) = (None, None);
        inv.equip_container(Item::new(ChestRig, 1)).unwrap();
        inv.equip_container(Item::new(HikingPack, 1)).unwrap();
        let mut gun = Item::loaded(Rifle, 30);
        guns::attach(&mut gun, RubberGrip).unwrap();
        inv.equip(Slot::Primary, gun).unwrap();
        inv.equip(Slot::Head, Item::new(SteelHelmet, 1)).unwrap();
        for (id, n) in [(Bandage, 2), (Medkit, 1), (Ammo762, 60)] {
            assert!(inv.stow(Item::new(id, n)).is_none());
        }
        assert!(inv.stow(Item::loaded(MagAkm, 30)).is_none());
        inv
    }

    #[test]
    fn it_all_goes_back_on_out_of_the_stash() {
        let was = dressed();
        let kit = Kit::of(&was);
        assert_eq!((kit.worn.len(), kit.rig, kit.pack), (2, Some(ChestRig), Some(HikingPack)));
        // Nothing on, and all of it in the stash, with a plainer rifle beside the one with the grip.
        let mut bare = Inventory { slots: Default::default(), rig: None, backpack: None, ..Inventory::starter() };
        bare.pockets.items.clear();
        let mut stash = Grid::new(10, 40);
        for i in [Item::loaded(Rifle, 0), Item::new(ChestRig, 1), Item::new(HikingPack, 1), Item::new(SteelHelmet, 1), Item::new(Bandage, 5), Item::new(Medkit, 1), Item::new(Ammo762, 60), Item::new(Ammo762, 60), Item::new(Ammo762, 40), Item::loaded(MagAkm, 0)] {
            assert!(stash.insert(i).is_none());
        }
        let mut good = Item::loaded(Rifle, 0);
        guns::attach(&mut good, RubberGrip).unwrap();
        let uid = good.uid;
        stash.insert(good);
        let rounds = stash.count(Ammo762);
        assert_eq!(kit.short(&bare, &stash), []);
        assert!(rounds == 160 && stash.count(Ammo762) == rounds, "looking changes nothing");
        assert!(kit.put_on(&mut bare, &mut stash).is_empty());
        let gun = bare.slot(Slot::Primary).unwrap();
        assert_eq!((gun.uid, gun.loaded), (uid, 30), "the one with the grip, and loaded");
        assert_eq!((carried(&bare, Bandage), stash.count(Bandage)), (2, 3));
        assert_eq!(Kit::of(&bare).loose.len(), kit.loose.len());
        // Every round's somewhere.
        let mag = bags(&bare).flat_map(|g| g.items.iter()).find(|p| p.item.id == MagAkm).unwrap().item.loaded;
        assert_eq!(rounds, stash.count(Ammo762) + carried(&bare, Ammo762) as u32 + mag as u32 + 30);
        // And again does nothing.
        let same = bare.clone();
        kit.put_on(&mut bare, &mut stash);
        assert_eq!(Kit::of(&same), Kit::of(&bare));
    }

    #[test]
    fn whats_missing_can_be_bought() {
        let kit = Kit::of(&dressed());
        let mut bare = Inventory { slots: Default::default(), rig: None, backpack: None, ..Inventory::starter() };
        bare.pockets.items.clear();
        let mut stash = Grid::new(10, 40);
        let short = kit.short(&bare, &stash);
        assert!(short.contains(&(Rifle, 1)) && short.contains(&(SteelHelmet, 1)));
        let deals = Dealings { level: 50, standing: (0..20).map(|w| (w, 900)).collect(), ..Dealings::default() };
        let (buy, cost, none) = kit.plan(&bare, &stash, &deals, 0, 86_400);
        assert!(!buy.is_empty() && cost > 0);
        // With all that in the stash, it goes on, and there's nothing in it that's empty.
        for (who, id, lots) in buy {
            let lot = STALLS.iter().find(|s| s.who == who).unwrap().has.iter().find(|h| h.0 == id).unwrap().2;
            for _ in 0..lots {
                let _ = stash.insert(if id.magazine().is_some() { Item::loaded(id, 0) } else { Item::new(id, lot) });
            }
        }
        let left = kit.put_on(&mut bare, &mut stash);
        assert!(left.iter().all(|l| none.contains(&l.0)), "{left:?}, and nobody has {none:?}");
        assert!(bags(&bare).flat_map(|g| g.items.iter()).filter(|p| p.item.id == MagAkm).all(|p| p.item.loaded == 30));
    }
}
