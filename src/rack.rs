//! The gun rack: a storage piece that shows what's on it, parts and all. The top four long guns
//! in it lie across the pegs, in the order you put them.

use crate::{
    building::{Piece, Structure},
    carpentry::RACK_ROWS,
    guns::GunKit,
    items::{ItemId, LootBox},
};
use bevy::{gltf::GltfAssetLabel, prelude::*};
use std::f32::consts::FRAC_PI_2;

/// Its grid: four long guns, one above the other.
pub const GRID: (u8, u8) = (5, 8);

/// A gun lying on a rack.
#[derive(Component)]
struct OnRack;

/// The long guns to show, top row first, with their parts.
fn on_show(b: &LootBox) -> Vec<(ItemId, Vec<ItemId>)> {
    let mut guns: Vec<_> = b.grid.items.iter().filter(|p| p.item.id.is_long_gun()).collect();
    guns.sort_by_key(|p| (p.y, p.x));
    guns.into_iter().take(RACK_ROWS.len()).map(|p| (p.item.id, p.item.mods.clone())).collect()
}

fn fill(
    mut commands: Commands,
    server: Res<AssetServer>,
    racks: Query<(Entity, &Structure, &LootBox, Option<&Children>), Changed<LootBox>>,
    old: Query<(), With<OnRack>>,
    mut shown: Local<std::collections::HashMap<Entity, Vec<(ItemId, Vec<ItemId>)>>>,
) {
    for (rack, s, b, children) in &racks {
        if s.piece != Piece::GunRack {
            continue;
        }
        let want = on_show(b);
        if shown.get(&rack) == Some(&want) {
            continue;
        }
        for c in children.into_iter().flatten().filter(|c| old.contains(**c)) {
            commands.entity(*c).despawn();
        }
        commands.entity(rack).with_children(|p| {
            for ((gun, mods), y) in want.iter().zip(RACK_ROWS) {
                let (path, within) = match crate::arsenal::model(crate::weapons::HandKind::from_item(*gun)) {
                    Some(m) => (m.path, Transform::default()),
                    None => (crate::guns::AK_KIT, Transform::from_translation(crate::guns::AK_GRIP_OFFSET)),
                };
                // Side-on, muzzle to the left, tipped back against the boards.
                let turn = Quat::from_rotation_x(-0.05) * Quat::from_rotation_y(FRAC_PI_2);
                p.spawn((OnRack, Transform::from_xyz(0.2, y, -0.018).with_rotation(turn), Visibility::default())).with_children(|g| {
                    g.spawn((GunKit::new(*gun, mods), WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))), within));
                });
            }
        });
        shown.insert(rack, want);
    }
}

pub struct RackPlugin;

impl Plugin for RackPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Item;

    #[test]
    fn a_rack_holds_four_long_guns_and_shows_them_from_the_top() {
        let guns = [ItemId::Slr, ItemId::Ak74m, ItemId::Mr133, ItemId::Rifle];
        let b = LootBox::open("Gun rack", GRID.0, GRID.1, guns.iter().map(|g| Item::loaded(*g, 0)).collect());
        assert_eq!(b.grid.items.len(), 4);
        assert_eq!(on_show(&b).iter().map(|g| g.0).collect::<Vec<_>>(), guns);
        // Anything else stays out of sight.
        let b = LootBox::open("Gun rack", GRID.0, GRID.1, vec![Item::new(ItemId::Bandage, 2), Item::loaded(ItemId::Vss, 0)]);
        assert_eq!(on_show(&b).len(), 1);
    }
}
