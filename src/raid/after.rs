//! What comes home with you: how you are, what you insured, and what you learned.
//!
//! You're as hurt out of a raid as you were in it. It mends with time, faster the better your
//! hideout, or at once if you pay for it. Killed, you wake up with next to nothing left in you.
//! What's insured and nobody carried off comes back in a day or so. The server does the sums, with
//! what's here; the pages are after_page.rs.

use super::hideout::{Good, HOUR};
use crate::{
    health::{Bleed, Body, Part, best_part, treat},
    items::{Category, Grid, Inventory, Item, ItemId},
};
use serde::{Deserialize, Serialize};

/// What mends in an hour with no hideout to speak of, over the whole of you, and food and water.
const HEALS: f32 = 60.0;
const FEEDS: f32 = 12.0;
/// How much of your best you've left when you've been killed.
const WAKES: f32 = 0.3;

/// How you are, at `since`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub hp: [f32; 7],
    pub broken: [bool; 7],
    pub energy: f32,
    pub water: f32,
    pub since: u64,
}

impl Default for Condition {
    fn default() -> Self {
        Self { hp: Part::ALL.map(Part::max), broken: [false; 7], energy: 100.0, water: 100.0, since: 0 }
    }
}

impl Condition {
    /// As you came out.
    pub fn out(b: &Body, energy: f32, water: f32, now: u64) -> Self {
        Self { hp: b.parts.map(|w| w.hp), broken: b.parts.map(|w| w.broken), energy, water, since: now }
    }

    /// As you were brought back.
    pub fn killed(energy: f32, water: f32, now: u64) -> Self {
        Self { hp: Part::ALL.map(|p| p.max() * WAKES), broken: [false; 7], energy: energy.max(30.0), water: water.max(30.0), since: now }
    }

    pub fn body(&self) -> Body {
        let mut b = Body::default();
        for (i, w) in b.parts.iter_mut().enumerate() {
            (w.hp, w.broken, w.bleed) = (self.hp[i], self.broken[i], Bleed::None);
        }
        b
    }

    /// How it all is by now, with that much being done for it.
    pub fn at(&self, now: u64, g: &Good) -> Self {
        let mut c = self.clone();
        c.settle(now, g);
        c
    }

    pub fn settle(&mut self, now: u64, g: &Good) {
        if self.since == 0 {
            self.since = now;
        }
        let hours = now.saturating_sub(self.since) as f32 / HOUR as f32;
        self.since = now.max(self.since);
        // What there is to mend with goes round everything that wants it, until there's none.
        let mut left = (HEALS + g.health) * hours;
        while left > 0.01 {
            let short: Vec<usize> = (0..7).filter(|i| !self.broken[*i] && self.hp[*i] < Part::ALL[*i].max() - 0.01).collect();
            if short.is_empty() {
                break;
            }
            let each = left / short.len() as f32;
            for i in short {
                let some = each.min(Part::ALL[i].max() - self.hp[i]);
                self.hp[i] += some;
                left -= some;
            }
        }
        self.energy = (self.energy + (FEEDS + g.energy) * hours).min(100.0);
        self.water = (self.water + (FEEDS + g.water) * hours).min(100.0);
    }

    pub fn missing(&self) -> f32 {
        self.hp.iter().zip(Part::ALL).map(|(h, p)| p.max() - h).sum()
    }

    /// 0 to 1.
    pub fn whole(&self) -> f32 {
        1.0 - self.missing() / Part::ALL.iter().map(|p| p.max()).sum::<f32>()
    }

    pub fn well(&self) -> bool {
        self.missing() < 1.0 && !self.broken.contains(&true)
    }

    /// Seconds until you're well by yourself, if you will be.
    pub fn wait(&self, g: &Good) -> Option<u32> {
        (!self.broken.contains(&true)).then(|| (self.missing() / (HEALS + g.health) * HOUR as f32) as u32)
    }

    /// What Mara wants for seeing to all of it. The first few times are on her.
    pub fn bill(&self, raids: u32) -> u32 {
        if raids < 5 {
            return 0;
        }
        (self.missing() * 0.9).round() as u32 + self.broken.iter().filter(|b| **b).count() as u32 * 60
    }

    pub fn cured(&mut self) {
        (self.hp, self.broken) = (Part::ALL.map(Part::max), [false; 7]);
    }

    /// Whether that's any use to you, at home.
    pub fn wants(&self, i: &Item) -> bool {
        match i.id {
            ItemId::Medkit | ItemId::Splint | ItemId::SurgicalKit => best_part(i.id, &self.body()).is_some(),
            _ => feeds(i.id).is_some_and(|(e, w)| e > 0.0 && self.energy < 97.0 || w > 0.0 && self.water < 97.0),
        }
    }

    /// Use one, and as much of it as there's a use for. Whether there's any of it left.
    pub fn have(&mut self, i: &mut Item) -> bool {
        if let Some((e, w)) = feeds(i.id) {
            (self.energy, self.water) = ((self.energy + e).clamp(0.0, 100.0), (self.water + w).clamp(0.0, 100.0));
            i.count -= 1;
            return i.count > 0;
        }
        let mut b = self.body();
        while let Some(p) = best_part(i.id, &b) {
            let used = treat(i.id, &mut b, p, i.charge.max(1));
            if i.charge > used && used > 0 {
                i.charge -= used;
            } else {
                i.count -= 1;
                i.charge = i.id.charges().unwrap_or(0);
                break;
            }
        }
        (self.hp, self.broken) = (b.parts.map(|w| w.hp), b.parts.map(|w| w.broken));
        i.count > 0
    }
}

/// What eating or drinking it gives you: energy, then water.
fn feeds(id: ItemId) -> Option<(f32, f32)> {
    crate::inventory_ui::effects(id)
}

// --- insurance

/// Somebody who'll go and look for your things.
pub struct Insurer {
    pub who: u8,
    /// Their share of what a thing's worth, each time.
    pub rate: f32,
    /// How long they take, hours, and how many they'll keep it for you.
    pub takes: (u32, u32),
    pub keeps: u32,
}

/// Varley's cheap and Mara's quick.
pub const INSURERS: [Insurer; 2] = [Insurer { who: 2, rate: 0.10, takes: (24, 36), keeps: 96 }, Insurer { who: 0, rate: 0.17, takes: (12, 24), keeps: 144 }];

pub fn insurer(who: u8) -> Option<&'static Insurer> {
    INSURERS.iter().find(|i| i.who == who)
}

/// Who a parcel's from when it's what you came out with as a scav and hadn't room for.
pub const SCAV: u8 = 254;

/// Who that's from, for the list.
pub fn sender(who: u8) -> &'static str {
    match who {
        SCAV => "Your scav",
        _ => crate::story::PEOPLE.get(who as usize).map_or("Market", |p| p.name),
    }
}

/// Things on their way back, or there to be collected.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Parcel {
    pub who: u8,
    pub at: u64,
    pub until: u64,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cover {
    /// What's insured for the next raid, by its number, and with whom.
    pub on: Vec<(u32, u8)>,
    pub parcels: Vec<Parcel>,
}

/// Whether they'd take it on: not what gets used up, nor keys, blades or money.
pub fn insurable(i: &Item) -> bool {
    !matches!(i.id.def().cat, Category::Ammo | Category::Food | Category::Medical | Category::Key | Category::Tool | Category::Resource) && i.id != ItemId::Cash
}

/// Everything on you that could be: what's worn and what's in it. (Nobody can take what's in your
/// prison pocket, so there's nothing to insure.)
pub fn on_you(inv: &Inventory) -> Vec<&Item> {
    let bags = [&inv.rig, &inv.backpack].into_iter().flatten();
    let worn = inv.slots.iter().flatten().chain(bags.clone().map(|b| &b.0));
    let loose = [&inv.pockets].into_iter().chain(bags.map(|b| &b.1)).flat_map(|g| g.items.iter().map(|p| &p.item));
    worn.chain(loose).filter(|i| insurable(i)).collect()
}

impl Cover {
    pub fn covered(&self, uid: u32) -> bool {
        self.on.iter().any(|o| o.0 == uid)
    }

    /// What isn't yet, and what that would come to with this one.
    pub fn quote(&self, who: u8, inv: &Inventory) -> (Vec<u32>, u32) {
        let Some(ins) = insurer(who) else { return (Vec::new(), 0) };
        let all: Vec<&Item> = on_you(inv).into_iter().filter(|i| !self.covered(i.uid)).collect();
        let worth: f32 = all.iter().map(|i| (i.id.value() * i.count as u32 + i.mods.iter().map(|m| m.value()).sum::<u32>()) as f32 * (0.4 + 0.6 * i.condition)).sum();
        (all.iter().map(|i| i.uid).collect(), (worth * ins.rate).ceil() as u32)
    }

    /// You're out, or it's over: it was for the one raid. `left` is what of yours was still lying
    /// there when it closed. `luck` is 0 to 1, and `sooner` what's off the wait.
    pub fn over(&mut self, left: Vec<Item>, now: u64, luck: f32, sooner: f32) {
        let on = std::mem::take(&mut self.on);
        for ins in &INSURERS {
            let items: Vec<Item> = left.iter().filter(|i| on.contains(&(i.uid, ins.who))).cloned().collect();
            if items.is_empty() {
                continue;
            }
            let hours = ins.takes.0 as f32 + (ins.takes.1 - ins.takes.0) as f32 * luck;
            let at = now + (hours * (1.0 - sooner) * HOUR as f32) as u64;
            self.parcels.push(Parcel { who: ins.who, at, until: at + (ins.keeps * HOUR) as u64, items });
        }
    }

    /// They won't keep things for ever.
    pub fn settle(&mut self, now: u64) {
        self.parcels.retain(|p| p.until > now);
    }
}

// --- what a raid was worth

/// Somebody killed, or who killed you.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kill {
    pub name: String,
    pub scav: bool,
    /// One of the ones with a name.
    pub chief: bool,
    /// Somebody who'd come for what you had, and wasn't a player: how good they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rival: Option<u16>,
    pub with: ItemId,
    pub part: Part,
    pub far: f32,
    /// Seconds into it.
    pub at: u32,
    /// The place anybody's likely to be sent to that it was near (its number, ground.rs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sight: Option<u8>,
}

impl Kill {
    pub fn of(name: &str, scav: bool, chief: bool) -> Self {
        Self { name: name.into(), scav, chief, rival: None, with: ItemId::Hatchet, part: Part::Chest, far: 0.0, at: 0, sight: None }
    }
}

/// What experience was for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum For {
    Kills,
    Heads,
    Looking,
    Found,
    Time,
    Out,
}

impl For {
    pub fn name(self) -> &'static str {
        match self {
            For::Kills => "Killed",
            For::Heads => "Headshots",
            For::Looking => "Searched",
            For::Found => "Brought out",
            For::Time => "Time in there",
            For::Out => "Getting out",
        }
    }
}

/// In and out faster than this, with less than that to show for it, and it hardly counts.
pub const RAN: u32 = 7 * 60;
pub const RAN_XP: u32 = 200;

/// How somebody's raid adds up. `searched` is how many things they looked through; `found` what
/// they brought out that they didn't take in, in notes.
pub fn learned(kills: &[Kill], searched: u32, found: u32, secs: u32, out: bool, more: f32) -> (Vec<(For, u32)>, bool) {
    let each = |k: &Kill| if k.chief { 1200 } else if k.scav { 120 } else { 300 } + (k.far as u32).min(200);
    let mut all = vec![
        (For::Kills, kills.iter().map(each).sum::<u32>()),
        (For::Heads, kills.iter().filter(|k| k.part == Part::Head).count() as u32 * 80),
        (For::Looking, searched * 12),
        (For::Found, if out { found / 8 } else { 0 }),
        (For::Time, secs / 6),
    ];
    let sum: u32 = all.iter().map(|a| a.1).sum();
    let ran = out && secs < RAN && sum < RAN_XP;
    if out && !ran {
        all.push((For::Out, 300 + sum / 4));
    }
    let k = (1.0 + more) * if ran { 0.5 } else { 1.0 };
    for a in &mut all {
        a.1 = (a.1 as f32 * k).round() as u32;
    }
    all.retain(|a| a.1 > 0);
    (all, ran)
}

/// The level that much makes you, how far into it, and how much there is of it.
pub fn level(xp: u32) -> (u32, u32, Option<u32>) {
    let l = crate::level::Level { xp, ..Default::default() };
    let (into, of) = l.progress();
    (l.level(), into, of)
}

/// What can be asked for about any of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Affair {
    /// Have Mara see to everything.
    Treat,
    /// This, out of the stash, on yourself.
    Use(u32),
    /// Everything on you, with this one.
    Insure(u8),
    /// The parcel in this place.
    Claim(u8),
    /// This worn thing put right, and by whom (mend.rs).
    Mend(u32, u8),
}

/// Somewhere for all of it, or nothing's moved.
pub fn put_away(all: &[Item], stash: &mut Grid) -> bool {
    let mut new = stash.clone();
    for i in all {
        if new.insert(i.clone()).is_some() {
            return false;
        }
    }
    *stash = new;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn you_mend_at_home_and_faster_with_a_better_one() {
        let c = Condition::killed(0.0, 0.0, 1000);
        assert!(!c.well() && c.wait(&Good::default()).unwrap() > 3 * HOUR);
        let wait = c.wait(&Good::default()).unwrap() as u64;
        assert!(!c.at(1000 + wait - 120, &Good::default()).well());
        assert!(c.at(1000 + wait + 120, &Good::default()).well());
        let good = Good { health: 200.0, energy: 20.0, ..Default::default() };
        assert!(c.wait(&good).unwrap() * 3 < wait as u32);
        assert!(c.at(1000 + HOUR as u64, &good).energy > 60.0);
        // A broken leg wants more than waiting.
        let mut c = Condition { since: 1000, ..Default::default() };
        (c.broken[5], c.hp[5]) = (true, 20.0);
        assert!(c.wait(&good).is_none() && !c.at(1_000_000, &good).well());
        assert_eq!(c.bill(0), 0);
        assert!(c.bill(20) > 60);
        let mut kit = Item::new(ItemId::Splint, 1);
        assert!(c.wants(&kit));
        assert!(!c.have(&mut kit));
        assert!(!c.broken[5]);
    }

    #[test]
    fn a_medkit_does_what_it_can_and_keeps_the_rest() {
        let mut c = Condition::default();
        c.hp[1] = 70.0;
        let mut kit = Item::new(ItemId::Medkit, 1);
        let had = kit.charge;
        assert!(c.have(&mut kit) && kit.charge < had && c.well());
        assert!(!c.wants(&kit));
    }

    #[test]
    fn insured_things_come_back_if_nobody_took_them() {
        let mut inv = Inventory::starter();
        let gun = Item::new(ItemId::Rifle, 1);
        let (one, helmet) = (gun.uid, Item::new(ItemId::SteelHelmet, 1));
        inv.slots[0] = Some(gun.clone());
        inv.slots[5] = Some(helmet.clone());
        let mut c = Cover::default();
        let ((all, cheap), (_, dear)) = (c.quote(2, &inv), c.quote(0, &inv));
        assert!(all.contains(&one) && all.contains(&helmet.uid) && cheap < dear && cheap > 0);
        c.on = all.iter().map(|u| (*u, 2)).collect();
        assert_eq!(c.quote(0, &inv).1, 0, "it's insured once");
        // Somebody had the rifle.
        c.over(vec![helmet.clone(), Item::new(ItemId::Medkit, 1)], 1000, 0.5, 0.2);
        assert!(c.on.is_empty());
        assert_eq!(c.parcels.len(), 1);
        assert_eq!(c.parcels[0].items.iter().map(|i| i.uid).collect::<Vec<_>>(), vec![helmet.uid]);
        assert_eq!(c.parcels[0].at, 1000 + 24 * HOUR as u64);
        c.settle(c.parcels[0].until);
        assert!(c.parcels.is_empty());
    }

    #[test]
    fn running_straight_out_again_is_worth_little() {
        let k = Kill { with: ItemId::Rifle, part: Part::Head, far: 40.0, at: 60, ..Kill::of("Somebody", false, false) };
        let sum = |a: &(Vec<(For, u32)>, bool)| a.0.iter().map(|x| x.1).sum::<u32>();
        let ran = learned(&[], 1, 100, 200, true, 0.0);
        assert!(ran.1 && sum(&ran) < 50);
        let good = learned(&[k.clone()], 10, 3000, 1200, true, 0.0);
        assert!(!good.1 && sum(&good) > 1000);
        assert!(sum(&learned(&[k.clone()], 10, 3000, 1200, false, 0.0)) < sum(&good));
        assert!(sum(&learned(&[k], 10, 3000, 1200, true, 0.15)) > sum(&good));
    }
}
