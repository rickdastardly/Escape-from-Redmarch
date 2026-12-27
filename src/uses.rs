//! What things out of cupboards are good for besides selling: cleaning a gun where you stand, and
//! going to see what somebody put a cross on a map for. (Bolt cutters are in `locks.rs`, tools
//! that save metal in `Inventory::repairs`, and who's after what in `trade.rs`.)

use crate::{
    Notify, UiMode,
    building::BaseInfo,
    inventory_ui::InvUi,
    items::{Inventory, Item, ItemId, LootTable, REPAIRED, roll_loot_in},
    minimap::Flags,
    physics::Colliders,
    player::Player,
    region::REGION,
    terrain::Terrain,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::TAU;

/// What the right-click menu calls using it, if it can be.
pub fn verb(id: ItemId) -> Option<&'static str> {
    match id {
        ItemId::CleaningKit => Some("Clean the gun in your hands"),
        ItemId::GunOil => Some("Oil the gun in your hands"),
        ItemId::SurveyMap => Some("Follow it"),
        _ => None,
    }
}

/// How much better a gun is for it.
fn cleans(id: ItemId) -> f32 {
    match id {
        ItemId::CleaningKit => 0.3,
        ItemId::GunOil => 0.08,
        _ => 0.0,
    }
}

/// Cleans the gun in your hands with `id`, and says how that went. False if it was no use.
fn clean(inv: &mut Inventory, id: ItemId) -> (bool, String) {
    let Some(gun) = inv.hands.and_then(|u| inv.find_mut(u)).filter(|g| g.id.magazine().is_some()) else { return (false, "Take the gun in your hands first".into()) };
    // (Rods and oil don't put back what's worn away: for that there's the workbench.)
    if gun.condition >= REPAIRED - 0.01 {
        return (false, "It's as clean as it'll get".into());
    }
    gun.condition = (gun.condition + cleans(id)).min(REPAIRED);
    (true, format!("The {} is at {:.0}%", gun.id.def().name.to_lowercase(), gun.condition * 100.0))
}

/// What's under the cross: what somebody meant to come back for.
fn cache(rng: &mut impl Rng) -> Vec<Item> {
    let land = Some(rng.random_range(0..12));
    let mut all = roll_loot_in(LootTable::Stash, land, rng);
    all.extend(roll_loot_in(LootTable::Safe, land, rng));
    let best = [ItemId::GoldBar, ItemId::SafeKey, ItemId::EnamelEgg, ItemId::ThermalCore, ItemId::PrismSight, ItemId::NightGoggles, ItemId::SurgicalKit, ItemId::SatPhone];
    all.push(Item::new(best[rng.random_range(0..best.len())], 1));
    all
}

/// Dry, level ground a walk away, out in the open.
fn buried(terrain: &Terrain, colliders: &Colliders, me: Vec2, base: Option<Vec2>, rng: &mut impl Rng) -> Option<Vec3> {
    (0..200).find_map(|_| {
        let at = me + Vec2::from_angle(rng.random_range(0.0..TAU)) * rng.random_range(160.0..380.0);
        let y = terrain.height(at.x, at.y);
        let level = [(2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0)].iter().all(|(x, z)| (terrain.height(at.x + x, at.y + z) - y).abs() < 0.8);
        // (Houses that far off may not be standing yet, but they will be.)
        let open = REGION.sites.iter().all(|s| s.at.distance(at) > 26.0) && colliders.near(at, 2.0).is_empty();
        let clear = terrain.in_play_area(at.x, at.y) && y > terrain.water_at(at.x, at.y) + 0.4 && base.is_none_or(|b| b.distance(at) > 60.0);
        (level && clear && open).then(|| Vec3::new(at.x, y, at.y))
    })
}

#[allow(clippy::too_many_arguments)]
fn put_to_use(
    mut commands: Commands,
    mut ui: ResMut<InvUi>,
    mut inv: ResMut<Inventory>,
    (terrain, colliders, base): (Option<Res<Terrain>>, Res<Colliders>, Res<BaseInfo>),
    me: Query<&Transform, With<Player>>,
    mut flags: ResMut<Flags>,
    mut mode: ResMut<UiMode>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    let Some(uid) = ui.bypass_change_detection().asked.take() else { return };
    let Some(id) = inv.find(uid).map(|i| i.id) else { return };
    if id != ItemId::SurveyMap {
        let (done, said) = clean(&mut inv, id);
        if done {
            inv.use_up(uid);
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
        notify.write(Notify(said));
        ui.dirty = true;
        return;
    }
    let (Some(terrain), Ok(me)) = (terrain, me.single()) else { return };
    let rng = &mut StdRng::seed_from_u64(rand::random());
    let Some(at) = buried(&terrain, &colliders, me.translation.xz(), base.center.map(|b| b.xz()), rng) else {
        notify.write(Notify("You can't make out where this is from here. Try it somewhere more open.".into()));
        return;
    };
    inv.use_up(uid);
    crate::drops::drop_at(&mut commands, at, cache(rng));
    flags.toggle(at.xz(), 0.0);
    let off = at - me.translation;
    notify.write(Notify(format!("The cross is {:.0} m to the {}. It's marked on your map.", (off.xz().length() / 10.0).round() * 10.0, crate::power::bearing(off))));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    ui.dirty = true;
    *mode = UiMode::Play;
}

pub struct UsesPlugin;

impl Plugin for UsesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, put_to_use);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning_helps_a_dirty_gun_and_nothing_else() {
        let mut inv = Inventory::starter();
        inv.hands = None;
        assert!(!clean(&mut inv, ItemId::CleaningKit).0, "there's no gun");
        let gun = Item { condition: 0.5, ..Item::loaded(ItemId::Pistol, 0) };
        inv.hands = Some(gun.uid);
        inv.slots[crate::items::Slot::Sidearm as usize] = Some(gun);
        let now = |inv: &Inventory| inv.hand_item().unwrap().condition;
        assert!(clean(&mut inv, ItemId::GunOil).0 && (now(&inv) - 0.58).abs() < 1e-3);
        assert!(clean(&mut inv, ItemId::CleaningKit).0 && clean(&mut inv, ItemId::CleaningKit).0);
        assert!((now(&inv) - REPAIRED).abs() < 1e-3);
        assert!(!clean(&mut inv, ItemId::CleaningKit).0, "it's clean");
    }

    #[test]
    fn a_cross_on_a_map_is_worth_the_walk() {
        let mut rng = StdRng::seed_from_u64(4);
        for _ in 0..200 {
            let worth: u32 = cache(&mut rng).iter().map(|i| i.id.value() * i.count as u32).sum();
            assert!(worth > ItemId::SurveyMap.value(), "only {worth}");
        }
    }
}
