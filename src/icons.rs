//! Pictures of every item for the inventory grid, rendered from 3D models by
//! `tools/render_icons.py` (Blender, Eevee) at 96 px per grid cell and embedded in the binary.

use crate::items::ItemId;
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};
use std::{collections::HashMap, sync::OnceLock};

macro_rules! icons {
    ($($id:ident => $file:literal),* $(,)?) => {
        const ICON_PNGS: &[(ItemId, &[u8])] = &[$((ItemId::$id, include_bytes!(concat!("../assets/icons/", $file, ".png")))),*];
    };
}

icons! {
    Wood => "wood", Stone => "stone", Fiber => "fiber", Cloth => "cloth", IronOre => "ironore",
    MetalParts => "metalparts", Ammo762 => "ammo762", Ammo9 => "ammo9", Rifle => "rifle",
    Pistol => "pistol", Hatchet => "hatchet", Pickaxe => "pickaxe", Bandage => "bandage",
    Medkit => "medkit", CannedStew => "cannedstew", Crackers => "crackers", Water => "water",
    SlingBag => "slingbag", HikingPack => "hikingpack", RaidPack => "raidpack", ChestRig => "chestrig",
    Cash => "cash", Wristwatch => "wristwatch", GoldChain => "goldchain", Batteries => "batteries",
    CircuitBoard => "circuitboard", IntelFolder => "intelfolder",
    AssaultPack => "assaultpack", FieldRucksack => "fieldrucksack", DuffelBag => "duffelbag",
    TacticalVest => "tacticalvest", PlateCarrier => "platecarrier", ArmorCarrier => "armorcarrier",
    Ammo545 => "ammo545", Ammo12g => "ammo12g", Ammo9x39 => "ammo9x39", Ammo9x18 => "ammo9x18",
    Ak74m => "ak74m", Aks74u => "aks74u", Mr133 => "mr133", Vss => "vss", Makarov => "makarov",
}

/// Layers for the character view, rendered by `tools/render_loadout.py` at 320x680 with the
/// body held out, so each piece of gear stacks on the bare character in the right place.
macro_rules! loadout {
    ($($name:literal),* $(,)?) => {
        const LOADOUT_PNGS: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../assets/icons/loadout/", $name, ".png")))),*];
    };
}

loadout! {
    "base", "primary", "secondary", "sidearm", "hatchet", "pickaxe",
    "hikingpack", "assaultpack", "raidpack", "fieldrucksack", "duffelbag",
    "chestrig", "tacticalvest", "platecarrier", "armorcarrier",
}

static ICONS: OnceLock<HashMap<ItemId, Handle<Image>>> = OnceLock::new();
static LOADOUT: OnceLock<HashMap<&'static str, Handle<Image>>> = OnceLock::new();

/// A gear layer for the character view ("primary", "raidpack", "platecarrier", ...).
pub fn loadout_layer(name: &str) -> Option<Handle<Image>> {
    LOADOUT.get().and_then(|m| m.get(name).cloned())
}

/// The character-view layer for a worn pack or rig, if it has one.
pub fn worn_layer(id: ItemId) -> Option<&'static str> {
    Some(match id {
        ItemId::HikingPack => "hikingpack",
        ItemId::AssaultPack => "assaultpack",
        ItemId::RaidPack => "raidpack",
        ItemId::FieldRucksack => "fieldrucksack",
        ItemId::DuffelBag => "duffelbag",
        ItemId::ChestRig => "chestrig",
        ItemId::TacticalVest => "tacticalvest",
        ItemId::PlateCarrier => "platecarrier",
        ItemId::ArmorCarrier => "armorcarrier",
        _ => return None,
    })
}

/// The picture for an item, once `load_icons` has run.
pub fn icon(id: ItemId) -> Option<Handle<Image>> {
    ICONS.get().and_then(|m| m.get(&id).cloned())
}

pub fn load_icons(mut images: ResMut<Assets<Image>>) {
    let mut map = HashMap::new();
    for (id, bytes) in ICON_PNGS {
        match Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD) {
            Ok(img) => {
                map.insert(*id, images.add(img));
            }
            Err(e) => warn!("item icon for {id:?}: {e}"),
        }
    }
    let _ = ICONS.set(map);
    let mut layers = HashMap::new();
    for (name, bytes) in LOADOUT_PNGS {
        match Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD) {
            Ok(img) => {
                layers.insert(*name, images.add(img));
            }
            Err(e) => warn!("character layer {name}: {e}"),
        }
    }
    let _ = LOADOUT.set(layers);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_picture_of_the_right_shape() {
        for (id, bytes) in ICON_PNGS {
            let img = Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).unwrap();
            let d = id.def();
            assert_eq!((img.width(), img.height()), (d.w as u32 * 96, d.h as u32 * 96), "{id:?}");
        }
    }

    #[test]
    fn character_layers_line_up() {
        for (name, bytes) in LOADOUT_PNGS {
            let img = Image::from_buffer(bytes, ImageType::Extension("png"), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD).unwrap();
            assert_eq!((img.width(), img.height()), (320, 680), "{name}");
        }
        for id in [ItemId::HikingPack, ItemId::AssaultPack, ItemId::RaidPack, ItemId::FieldRucksack, ItemId::DuffelBag, ItemId::ChestRig, ItemId::TacticalVest, ItemId::PlateCarrier, ItemId::ArmorCarrier] {
            let name = worn_layer(id).unwrap();
            assert!(LOADOUT_PNGS.iter().any(|(n, _)| *n == name), "{name}");
        }
    }
}
