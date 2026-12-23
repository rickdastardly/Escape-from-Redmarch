//! Things put down on the ground: what you drop or have no room for, and everything you had on
//! you when you were killed (all but what's in the pouch). A duffel bag shows where they are; it
//! goes when it's empty.

use crate::{Interact, Interactable, items::{Inventory, Item, LootBox}, physics::Colliders, terrain::Terrain, world::WorldAssets};
use bevy::prelude::*;

/// A bag of things lying about.
#[derive(Component)]
pub struct Dropped;

/// The one with what you had when you were last killed.
#[derive(Component)]
pub struct Yours;

pub struct DropsPlugin;

impl Plugin for DropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (show, clear_empty));
    }
}

fn bag(name: &str, at: Vec3, items: Vec<Item>, label: &str) -> impl Bundle {
    // Big enough for all of it.
    let cells: usize = items.iter().map(|i| i.size()).map(|(w, h)| w as usize * h as usize).sum();
    let rows = (cells as f32 * 1.35 / 8.0).ceil().clamp(4.0, 18.0) as u8;
    (Name::new(name.to_string()), Dropped, Transform::from_translation(at), Visibility::default(), LootBox::open(name, 8, rows, items), Interactable { kind: Interact::Loot, label: label.into(), radius: 0.6 })
}

pub fn drop_at(commands: &mut Commands, at: Vec3, items: Vec<Item>) {
    commands.spawn(bag("Dropped items", at, items, "Pick up dropped items"));
}

/// Everything out of your pockets, off your back and out of your hands.
fn empty_out(inv: &mut Inventory) -> Vec<Item> {
    let mut all: Vec<Item> = inv.slots.iter_mut().filter_map(Option::take).collect();
    for (worn, grid) in [inv.rig.take(), inv.backpack.take()].into_iter().flatten() {
        all.push(worn);
        all.extend(grid.items.into_iter().map(|p| p.item));
    }
    all.extend(std::mem::take(&mut inv.pockets.items).into_iter().map(|p| p.item));
    // The biggest first, or they don't all fit.
    all.sort_by_key(|i| std::cmp::Reverse(i.size().0 as u16 * i.size().1 as u16));
    all
}

/// You were killed at `at`: what you had stays there, and only the pouch comes with you. There's
/// one such bag at a time, so what was in the last one is gone.
pub fn fall(commands: &mut Commands, inv: &mut Inventory, at: Vec3, last: impl Iterator<Item = Entity>) {
    for e in last {
        commands.entity(e).despawn();
    }
    let all = empty_out(inv);
    if !all.is_empty() {
        commands.spawn((bag("Your gear", at, all, "Get your gear back"), Yours));
    }
}

/// A duffel for each, lying on whatever's under it.
fn show(mut commands: Commands, assets: Option<Res<WorldAssets>>, terrain: Res<Terrain>, colliders: Res<Colliders>, mut meshes: ResMut<Assets<Mesh>>, mut shape: Local<Option<(Handle<Mesh>, Handle<Mesh>)>>, mut new: Query<(Entity, &mut Transform), Added<Dropped>>) {
    let Some(a) = assets else { return };
    for (e, mut t) in &mut new {
        let (body, strap) = shape.get_or_insert_with(|| {
            let uv = |m: Mesh| m.with_generated_tangents().unwrap_or_else(|_| Capsule3d::new(0.15, 0.36).into());
            (meshes.add(uv(Capsule3d::new(0.15, 0.36).mesh().build())), meshes.add(uv(Torus::new(0.150, 0.164).mesh().build())))
        });
        let p = t.translation;
        let ground = terrain.height(p.x, p.z);
        t.translation.y = colliders.floor_under(p + Vec3::Y * 0.4, 0.15, 0.5).map_or(ground, |f| f.max(ground));
        t.rotation = Quat::from_rotation_y((p.x * 12.9 + p.z * 78.2).sin() * 3.0);
        commands.entity(e).with_children(|c| {
            // Slumped: wider than it's high.
            c.spawn((Mesh3d(body.clone()), MeshMaterial3d(a.cloth_mat.clone()), Transform { translation: Vec3::Y * 0.115, rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), scale: Vec3::new(0.80, 1.0, 1.05) }));
            for x in [-0.13, 0.13] {
                c.spawn((Mesh3d(strap.clone()), MeshMaterial3d(a.rock_mat.clone()), Transform { translation: Vec3::new(x, 0.115, 0.0), rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), scale: Vec3::new(0.80, 1.6, 1.05) }));
            }
        });
    }
}

fn clear_empty(mut commands: Commands, looting: Res<crate::Looting>, bags: Query<(Entity, &LootBox), (With<Dropped>, Changed<LootBox>)>, all: Query<(Entity, &LootBox), With<Dropped>>) {
    // (Not from under your hands.)
    if bags.is_empty() && !looting.is_changed() {
        return;
    }
    for (e, b) in &all {
        if b.grid.items.is_empty() && looting.0 != Some(e) {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemId;

    #[test]
    fn you_keep_the_pouch_and_nothing_else() {
        let mut inv = crate::level::kit(24);
        assert!(inv.pouch.insert(Item::new(ItemId::Medkit, 1)).is_none());
        let had: usize = inv.slots.iter().flatten().count();
        let kg = inv.weight();
        let all = empty_out(&mut inv);
        assert!(had > 2 && all.len() > had + 5);
        let left = inv.weight();
        assert!((left - Item::new(ItemId::Medkit, 1).weight()).abs() < 1e-3, "{left} kg left");
        let out: f32 = all.iter().map(|i| i.weight()).sum();
        assert!((out + left - kg).abs() < 0.01);
        // And it all goes in the bag.
        let n = all.len();
        let mut world = World::new();
        let e = world.spawn(bag("x", Vec3::ZERO, all, "x")).id();
        assert!(world.get::<LootBox>(e).unwrap().grid.items.len() >= n - 3, "stacks may merge, but nothing's lost");
    }
}
