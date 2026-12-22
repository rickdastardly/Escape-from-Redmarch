//! Locks: the chemist's cabinet, gun crates on Market Row and the iron safes in the shops. A key
//! opens one quietly and leaves everything in it whole. Breaking in with a hatchet or a pickaxe
//! needs no key, but the whole street hears it and things get smashed.

use crate::{
    Interactable,
    audio::{Sfx, SfxKind},
    items::{Category, Inventory, ItemId, LootBox},
};
use bevy::prelude::*;
use rand::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lock {
    /// A small brass lock in a wooden door.
    Cabinet,
    /// A steel padlock on a crate.
    Crate,
    /// An iron safe: a hatchet won't do.
    Safe,
}

impl Lock {
    pub fn key(self) -> ItemId {
        match self {
            Lock::Cabinet => ItemId::ChemistKey,
            Lock::Crate => ItemId::CrateKey,
            Lock::Safe => ItemId::SafeKey,
        }
    }

    /// Blows it takes to break: with a hatchet, or a pickaxe. None if the tool can't.
    pub fn blows(self, tool: ItemId) -> Option<f32> {
        match (self, tool) {
            (Lock::Cabinet, _) => Some(3.0),
            (Lock::Crate, ItemId::Pickaxe) => Some(5.0),
            (Lock::Crate, _) => Some(8.0),
            (Lock::Safe, ItemId::Pickaxe) => Some(16.0),
            (Lock::Safe, _) => None,
        }
    }

    /// How likely each thing inside is to be smashed when it's forced.
    fn smash(self) -> f64 {
        match self {
            Lock::Cabinet => 0.3,
            Lock::Crate => 0.12,
            Lock::Safe => 0.0,
        }
    }
}

/// On a container that has to be unlocked or broken into before it can be searched.
#[derive(Component)]
pub struct Locked {
    pub lock: Lock,
    /// How much of it is still holding, 1 to 0.
    pub holds: f32,
    /// Someone has turned the key.
    pub unlocked: bool,
}

impl Locked {
    pub fn new(lock: Lock) -> Self {
        Self { lock, holds: 1.0, unlocked: false }
    }

    /// What the lock says when you try it without the key.
    pub fn hint(&self) -> String {
        let key = self.lock.key().def().name.to_lowercase();
        match self.lock {
            Lock::Safe => format!("Locked. It takes the {key}, or a pickaxe and a lot of noise."),
            _ => format!("Locked. It takes the {key}, or break it open with a hatchet or pickaxe."),
        }
    }
}

/// How far off breaking into something is heard, metres.
pub const CLATTER: f32 = 48.0;

/// One blow. Says what to tell the player, if anything.
pub fn strike(l: &mut Locked, tool: ItemId) -> Option<&'static str> {
    if l.holds <= 0.0 {
        return None;
    }
    let Some(n) = l.lock.blows(tool) else { return Some("The blade only scratches it. A pickaxe might do it.") };
    let was = l.holds;
    // (A hair over, so the last blow isn't lost to rounding.)
    l.holds -= 1.001 / n;
    if l.holds <= 0.0 {
        Some("It gives. You're in.")
    } else if was > 0.5 && l.holds <= 0.5 {
        Some("It's giving way")
    } else {
        None
    }
}

/// Things that break when a box is forced: glass and paper and tins, not steel.
fn smash(b: &mut LootBox, chance: f64, rng: &mut impl Rng) -> usize {
    let before = b.grid.items.len();
    b.grid.items.retain(|p| !matches!(p.item.id.def().cat, Category::Medical | Category::Food | Category::Electronics) || !rng.random_bool(chance));
    let left: Vec<u32> = b.grid.items.iter().map(|p| p.item.uid).collect();
    b.hidden.retain(|u| left.contains(u));
    before - b.grid.items.len()
}

/// Prompts on locked things, and opening the ones that have given way.
fn work_locks(
    mut commands: Commands,
    inv: Res<Inventory>,
    mut locked: Query<(Entity, &GlobalTransform, &Locked, &mut LootBox, &mut Interactable)>,
    mut rng: ResMut<crate::WorldRng>,
    mut notify: MessageWriter<crate::Notify>,
    mut sfx: MessageWriter<Sfx>,
    mut deeds: MessageWriter<crate::deeds::Deed>,
) {
    for (e, at, l, mut b, mut it) in &mut locked {
        if l.unlocked {
            commands.entity(e).remove::<Locked>();
            sfx.write(Sfx { kind: SfxKind::ItemPlace, at: Some(at.translation()) });
            b.set_changed();
            continue;
        }
        if l.holds <= 0.0 {
            commands.entity(e).remove::<Locked>();
            deeds.write(crate::deeds::Deed::Unlocked);
            let lost = smash(&mut b, l.lock.smash(), &mut rng.0);
            if lost > 0 {
                notify.write(crate::Notify(format!("{lost} {} inside got smashed", if lost == 1 { "thing" } else { "things" })));
            }
            sfx.write(Sfx { kind: SfxKind::Rummage, at: Some(at.translation()) });
            // (Marks it changed, so the prompt goes back to saying what's in it.)
            b.set_changed();
            continue;
        }
        let name = b.name.to_lowercase();
        let label = if inv.count(l.lock.key()) > 0 {
            format!("Unlock the {name}")
        } else if l.holds < 1.0 {
            format!("{}: locked, giving way", b.name)
        } else {
            format!("{}: locked", b.name)
        };
        if it.label != label {
            it.label = label;
        }
    }
}

pub struct LocksPlugin;

impl Plugin for LocksPlugin {
    fn build(&self, app: &mut App) {
        // After the inventory's own prompts, which don't know about locks.
        app.add_systems(PostUpdate, work_locks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Item, LootTable, roll_loot};

    #[test]
    fn locks_break_in_the_blows_they_say_and_safes_need_a_pickaxe() {
        for lock in [Lock::Cabinet, Lock::Crate, Lock::Safe] {
            for tool in [ItemId::Hatchet, ItemId::Pickaxe] {
                let mut l = Locked::new(lock);
                let Some(n) = lock.blows(tool) else {
                    assert!(strike(&mut l, tool).is_some() && l.holds == 1.0);
                    continue;
                };
                for k in 0..n as u32 {
                    assert!(l.holds > 0.0, "{lock:?} gave after {k} of {n}");
                    strike(&mut l, tool);
                }
                assert!(l.holds <= 0.0);
                assert!(strike(&mut l, tool).is_none());
            }
        }
        assert!(Lock::Safe.blows(ItemId::Hatchet).is_none());
    }

    #[test]
    fn forcing_a_box_loses_glass_but_never_guns() {
        let mut rng = rand::rng();
        let mut b = LootBox::filled("Box", 6, 4, vec![Item::new(ItemId::Pistol, 1), Item::new(ItemId::Medkit, 1), Item::new(ItemId::Water, 1)]);
        assert_eq!(smash(&mut b, 1.0, &mut rng), 2);
        assert_eq!(b.grid.items.len(), 1);
        assert_eq!(b.hidden.len(), 1);
        assert_eq!(b.grid.items[0].item.id, ItemId::Pistol);
    }

    #[test]
    fn a_safe_is_worth_the_trouble() {
        let mut rng = rand::rng();
        let worth = |t, rng: &mut rand::rngs::ThreadRng| (0..300).map(|_| roll_loot(t, rng).iter().map(|i| i.id.value() * i.count as u32).sum::<u32>()).sum::<u32>() / 300;
        let (safe, till) = (worth(LootTable::Safe, &mut rng), worth(LootTable::Till, &mut rng));
        assert!(safe > till * 4, "a safe holds {safe}, a till {till}");
    }
}
