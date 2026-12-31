//! Sending somebody out scavenging. A friend who lives at your base will go out by themselves for
//! part of a day and come back with a pack full: what's in it depends on where you sent them, and so
//! does whether they come back in one piece. What they bring goes in your storage boxes, and waits
//! by the gate if there's no room.

use crate::{
    Notify, UiMode, WorldRng,
    building::{Piece, Structure},
    factions::Ties,
    folk::{Bond, Knack, PEOPLE},
    items::{Inventory, Item, ItemId, LootBox, LootTable, roll_loot_in},
    ledger::Ledger,
    region::REGION,
    sky::DayClock,
    story::{carried, take},
};
use bevy::prelude::*;
use rand::Rng;

pub struct Foray {
    /// What you say to them, and what they say back.
    pub ask: &'static str,
    says: &'static str,
    /// Days they're gone.
    days: f32,
    /// Banknotes they'll want for the road.
    pub cash: u32,
    /// How often it goes wrong.
    risk: f32,
    /// What they go through, and how many of each.
    looks: &'static [(LootTable, u32)],
}

pub static FORAYS: [Foray; 3] = [
    Foray { ask: "Go and find us food and medicine", says: "Kitchens and bathroom cabinets. I'll be back before it's dark.", days: 0.25, cash: 0, risk: 0.05, looks: &[(LootTable::Groceries, 3), (LootTable::Medical, 2)] },
    Foray { ask: "Go and find us parts and tools", says: "There's always a garage nobody's done properly. Give me half a day.", days: 0.45, cash: 0, risk: 0.12, looks: &[(LootTable::Industrial, 2), (LootTable::Tools, 2), (LootTable::Desk, 1)] },
    Foray { ask: "Go and find us guns and ammunition", says: "That's a long walk with a lot of people at the end of it. Keep my bed made.", days: 0.8, cash: 400, risk: 0.24, looks: &[(LootTable::Military, 1), (LootTable::Stash, 1), (LootTable::MedCabinet, 1)] },
];

impl Foray {
    fn says_how(&self) -> String {
        let how = ["Safe", "Some risk", "Dangerous"][(self.risk > 0.1) as usize + (self.risk > 0.2) as usize];
        let long = match self.days {
            d if d < 0.3 => "a few hours",
            d if d < 0.6 => "half a day",
            _ => "most of a day",
        };
        if self.cash > 0 { format!("{how}, {long}, {} x {}", self.cash, ItemId::Cash.def().name.to_lowercase()) } else { format!("{how}, {long}") }
    }
}

/// What you can ask of somebody who lives with you: a line for each, and whether you can.
pub fn asks(b: &Bond, inv: &Inventory) -> Vec<(usize, String, bool)> {
    if b.post.as_deref() != Some(crate::settle::HERE) || b.out.is_some() {
        return Vec::new();
    }
    FORAYS.iter().enumerate().map(|(k, f)| (k, format!("{}   ({})", f.ask, f.says_how()), carried(inv, ItemId::Cash) >= f.cash)).collect()
}

/// Off they go. What they say to it.
pub fn send(b: &mut Bond, k: usize, inv: &mut Inventory, spill: &mut Vec<Item>, now: f32) -> String {
    let f = &FORAYS[k];
    if carried(inv, ItemId::Cash) < f.cash {
        return "Not on an empty pocket.".into();
    }
    if f.cash > 0 {
        take(inv, ItemId::Cash, f.cash, spill);
    }
    b.out = Some((k as u8, now + f.days));
    f.says.into()
}

/// What's in their pack.
fn haul(f: &Foray, land: Option<usize>, hurt: bool, rng: &mut impl Rng) -> Vec<Item> {
    let mut got: Vec<Item> = Vec::new();
    for (table, n) in f.looks {
        for _ in 0..*n {
            // (Whoever comes back limping has thrown half of it away.)
            if !hurt || rng.random_bool(0.4) {
                got.extend(roll_loot_in(*table, land, rng));
            }
        }
    }
    got
}

fn back(clock: Res<DayClock>, mode: Res<UiMode>, mut ties: ResMut<Ties>, mut ledger: ResMut<Ledger>, mut rng: ResMut<WorldRng>, mut notify: MessageWriter<Notify>) {
    if *mode == UiMode::Menu {
        return;
    }
    let now = clock.now();
    let land = ties.base.map(|b| REGION.land_at(b.0.xz()));
    for p in &PEOPLE {
        if !ties.folk.get(p.id).is_some_and(|b| b.out.is_some_and(|o| now >= o.1)) {
            continue;
        }
        let Some(b) = ties.folk.get_mut(p.id) else { continue };
        let Some((k, due)) = b.out.take() else { continue };
        let f = &FORAYS[(k as usize).min(FORAYS.len() - 1)];
        let hurt = rng.0.random_bool((f.risk * if p.knack == Knack::Tough { 0.4 } else { 1.0 }) as f64);
        let got = haul(f, land, hurt, &mut rng.0);
        if hurt {
            // Home, and to bed. (They keep the bed.)
            b.laid_up = due.max(now) + 1.0;
        }
        ties.rev += 1;
        let mut names: Vec<String> = got.iter().map(|i| i.id.def().name.to_lowercase()).collect();
        names.dedup();
        let (n, more) = (names.len(), names.len().saturating_sub(3));
        let what = if n == 0 { "nothing".into() } else { names[..n.min(3)].join(", ") + &if more > 0 { format!(" and {more} more things") } else { String::new() } };
        notify.write(Notify(if hurt { format!("{} is back, hurt, with {what}. They need a day in bed.", p.name) } else { format!("{} is back with {what}", p.name) }));
        ledger.hauls.extend(got.into_iter().map(|i| (i.id, i.count)));
    }
}

/// Into the boxes with it, as there's room.
fn unpack(time: Res<Time>, mode: Res<UiMode>, mut ledger: ResMut<Ledger>, mut boxes: Query<(&Structure, &mut LootBox)>, mut notify: MessageWriter<Notify>, mut wait: Local<f32>, mut told: Local<bool>) {
    *wait -= time.delta_secs();
    if ledger.hauls.is_empty() {
        *told = false;
        return;
    }
    if *wait > 0.0 || *mode != UiMode::Play {
        return;
    }
    *wait = 4.0;
    let had = ledger.hauls.len();
    let mut left: Vec<Item> = ledger.hauls.iter().map(|(id, n)| Item::new(*id, *n)).collect();
    for (_, mut b) in boxes.iter_mut().filter(|(s, _)| s.player_built && s.piece == Piece::Storage) {
        if left.is_empty() {
            break;
        }
        let grid = &mut b.bypass_change_detection().grid;
        let before = left.len();
        left = left.into_iter().filter_map(|i| grid.insert(i)).collect();
        if left.len() != before {
            b.set_changed();
        }
    }
    if left.len() < had {
        ledger.hauls = left.iter().map(|i| (i.id, i.count)).collect();
        notify.write(Notify(if left.is_empty() { "What they brought back is in your storage boxes".into() } else { format!("Your storage boxes are full: {} things are still waiting to go in", left.len()) }));
        *told = !left.is_empty();
    } else if !std::mem::replace(&mut *told, true) {
        notify.write(Notify("There's no room in your storage boxes for what they brought back. Build another, or make some.".into()));
    }
}

pub struct ForaysPlugin;

impl Plugin for ForaysPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (back, unpack).chain().run_if(resource_exists::<crate::ai::ScavAssets>));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn further_and_riskier_is_worth_more() {
        let mut rng = StdRng::seed_from_u64(4);
        let worth = |f: &Foray, hurt: bool, rng: &mut StdRng| (0..300).map(|_| haul(f, None, hurt, rng).iter().map(|i| i.id.value() * i.count as u32).sum::<u32>()).sum::<u32>() / 300;
        let all: Vec<u32> = FORAYS.iter().map(|f| worth(f, false, &mut rng)).collect();
        println!("a pack is worth {all:?}");
        assert!(all[2] > all[0] + FORAYS[2].cash && all[1] > all[0] / 2, "{all:?}");
        for f in &FORAYS {
            assert!(worth(f, true, &mut rng) < worth(f, false, &mut rng));
        }
    }

    #[test]
    fn only_those_who_live_with_you_go() {
        let inv = Inventory::starter_for_run();
        let mut b = Bond { friend: true, ..default() };
        assert!(asks(&b, &inv).is_empty());
        b.post = Some(crate::settle::HERE.into());
        assert_eq!(asks(&b, &inv).len(), FORAYS.len());
        let mut inv = inv;
        send(&mut b, 0, &mut inv, &mut Vec::new(), 3.0);
        assert!(b.out.is_some_and(|o| o.1 > 3.0) && asks(&b, &inv).is_empty(), "out already");
    }
}
