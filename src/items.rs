//! Item definitions, Tarkov-style grid containers, the player's inventory and crafting recipes.
//!
//! Everything in here is plain data and logic with no rendering, so it can later be shared
//! with a dedicated server when multiplayer arrives.

use bevy::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub enum ItemId {
    Wood,
    Stone,
    Fiber,
    Cloth,
    IronOre,
    MetalParts,
    Ammo762,
    Ammo9,
    Rifle,
    Pistol,
    Hatchet,
    Pickaxe,
    Bandage,
    Medkit,
    CannedStew,
    Crackers,
    Water,
    SlingBag,
    HikingPack,
    RaidPack,
    ChestRig,
    // Barter goods: worth carrying out for trade (traders come later), no use of their own.
    Cash,
    Wristwatch,
    GoldChain,
    Batteries,
    CircuitBoard,
    IntelFolder,
    // Gear added 20 Dec (Megan: more rigs, bigger backpacks).
    AssaultPack,
    FieldRucksack,
    DuffelBag,
    TacticalVest,
    PlateCarrier,
    ArmorCarrier,
    // Guns and their ammunition added 20 Dec (Megan: "a lot more weapons, modular").
    Ammo545,
    Ammo12g,
    Ammo9x39,
    Ammo9x18,
    Ak74m,
    Aks74u,
    Mr133,
    Vss,
    Makarov,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Resource,
    Ammo,
    Weapon,
    Tool,
    Medical,
    Food,
    Backpack,
    Rig,
    Valuable,
    Electronics,
}

pub struct ItemDef {
    pub name: &'static str,
    pub short: &'static str,
    pub w: u8,
    pub h: u8,
    pub stack: u16,
    pub cat: Category,
    pub desc: &'static str,
}

impl ItemId {
    pub fn def(self) -> ItemDef {
        use Category::*;
        use ItemId::*;
        let d = |name, short, w, h, stack, cat, desc| ItemDef { name, short, w, h, stack, cat, desc };
        match self {
            Wood => d("Wood", "WOOD", 1, 1, 100, Resource, "Split logs. Building and crafting."),
            Stone => d("Stone", "STONE", 1, 1, 100, Resource, "Chunks of granite."),
            Fiber => d("Plant fiber", "FIBER", 1, 1, 100, Resource, "Twisted into cloth and rope."),
            Cloth => d("Cloth", "CLOTH", 1, 1, 50, Resource, "Woven from fiber. Gear and bandages."),
            IronOre => d("Iron ore", "ORE", 1, 1, 50, Resource, "Smelted into metal parts at a workbench."),
            MetalParts => d("Metal parts", "METAL", 1, 1, 50, Resource, "Springs, pins and plates."),
            Ammo762 => d("7.62x39 rounds", "7.62", 1, 1, 60, Ammo, "Rifle ammunition."),
            Ammo9 => d("9x19 rounds", "9x19", 1, 1, 50, Ammo, "Pistol ammunition."),
            Rifle => d("AKM assault rifle", "AKM", 5, 2, 1, Weapon, "7.62x39, 30-round magazine, auto and semi. Moddable (K)."),
            Pistol => d("P38 service pistol", "P38", 2, 1, 1, Weapon, "9x19, 8-round magazine."),
            Ammo545 => d("5.45x39 rounds", "5.45", 1, 1, 60, Ammo, "Ammunition for the AK-74M and AKS-74U."),
            Ammo12g => d("12 gauge buckshot", "12GA", 1, 1, 20, Ammo, "Shotgun shells: eight pellets each."),
            Ammo9x39 => d("9x39 SP-5 rounds", "9x39", 1, 1, 40, Ammo, "Heavy subsonic rounds for the VSS."),
            Ammo9x18 => d("9x18 PM rounds", "9x18", 1, 1, 50, Ammo, "Ammunition for the PM pistol."),
            Ak74m => d("AK-74M assault rifle", "AK-74M", 5, 2, 1, Weapon, "5.45x39, 30-round magazine, auto and semi."),
            Aks74u => d("AKS-74U carbine", "AKS-74U", 4, 2, 1, Weapon, "5.45x39, 30 rounds, auto and semi, with a red dot."),
            Mr133 => d("MR-133 shotgun", "MR-133", 5, 1, 1, Weapon, "12 gauge pump action, 6 in the tube."),
            Vss => d("VSS Vintorez", "VSS", 5, 2, 1, Weapon, "9x39 suppressed rifle, 10 rounds, auto and semi."),
            Makarov => d("PM pistol", "PM", 2, 1, 1, Weapon, "9x18, 8-round magazine."),
            Hatchet => d("Hatchet", "AXE", 2, 1, 1, Tool, "Chops trees. Also a weapon."),
            Pickaxe => d("Pickaxe", "PICK", 3, 1, 1, Tool, "Breaks rock and ore."),
            Bandage => d("Bandage", "BAND", 1, 1, 5, Medical, "+15 health."),
            Medkit => d("Medkit", "MED", 1, 2, 1, Medical, "+55 health."),
            CannedStew => d("Canned stew", "STEW", 1, 1, 1, Food, "+45 energy."),
            Crackers => d("Crackers", "CRACK", 1, 1, 3, Food, "+20 energy, -5 hydration."),
            Water => d("Water bottle", "WATER", 1, 2, 1, Food, "+50 hydration."),
            SlingBag => d("Sling bag", "SLING", 3, 3, 1, Backpack, "4x3 storage."),
            HikingPack => d("Canvas rucksack", "CANVAS", 3, 4, 1, Backpack, "5x5 storage. Carries 4 kg more comfortably."),
            AssaultPack => d("Assault pack", "ASSAULT", 4, 4, 1, Backpack, "5x6 storage. Carries 5 kg more comfortably."),
            RaidPack => d("Raid pack", "RAID", 4, 5, 1, Backpack, "6x7 storage. Carries 7 kg more comfortably."),
            FieldRucksack => d("Field rucksack", "FIELD", 5, 5, 1, Backpack, "7x8 storage. Carries 9 kg more comfortably."),
            DuffelBag => d("Duffel bag", "DUFFEL", 5, 3, 1, Backpack, "8x6 storage, but no help with the weight."),
            ChestRig => d("Chest rig", "RIG", 3, 2, 1, Rig, "4x2 quick-access storage. Carries 3 kg more comfortably."),
            TacticalVest => d("Tactical vest", "VEST", 3, 3, 1, Rig, "5x2 storage. Armour: stops 25% of bullet damage."),
            PlateCarrier => d("Plate carrier", "PLATES", 3, 3, 1, Rig, "5x3 storage. Armour: stops 30% of bullet damage."),
            ArmorCarrier => d("Armour carrier", "ARMOUR", 3, 3, 1, Rig, "4x2 storage. Armour: stops 40% of bullet damage."),
            Cash => d("Banknotes", "CASH", 1, 1, 500, Valuable, "Old money. Traders still count it."),
            Wristwatch => d("Wristwatch", "WATCH", 1, 1, 1, Valuable, "Mechanical, still ticking. Good barter."),
            GoldChain => d("Gold chain", "GOLD", 1, 1, 3, Valuable, "Rare. Worth a lot to the right trader."),
            Batteries => d("Batteries", "BATT", 1, 1, 8, Electronics, "AA cells. Torches, radios, barter."),
            CircuitBoard => d("Circuit board", "PCB", 1, 1, 4, Electronics, "Salvaged electronics. Crafting and barter."),
            IntelFolder => d("Intel folder", "INTEL", 2, 1, 1, Valuable, "Scav orders and maps. Someone will pay for these."),
        }
    }

    /// The longer write-up shown when you examine an item.
    pub fn lore(self) -> &'static str {
        use ItemId::*;
        match self {
            Wood => "Split pine logs, dry enough to burn. The backbone of any base: foundations, walls, floors and doors all start here.",
            Stone => "Fist-sized chunks of granite broken off the outcrops with a pickaxe. Goes into foundations, campfires and the workbench.",
            Fiber => "Long grass stripped and twisted by hand. Spun into cloth, and binds tool heads and sleeping bags together.",
            Cloth => "Coarse hand-woven fabric. Cut into bandages, stitched into rigs and packs, or rolled into a sleeping bag.",
            IronOre => "Rust-red rock from the outcrops. Worthless as it is, until a workbench smelts it into metal parts.",
            MetalParts => "Springs, pins, plates and screws. Every door hinge, every round of ammunition and every gun you build needs them.",
            Ammo762 => "7.62x39mm full metal jacket. The heavy, dependable round the AK was built around: it hits hard and drops quickly at range.",
            Ammo9 => "9x19mm Parabellum. A light, flat-shooting pistol round, best inside fifty metres.",
            Rifle => "A stamped-receiver AKM in 7.62x39mm. Crude, heavy and nearly unbreakable. With it in your hands, press K to strip and refit it: muzzle devices, railed handguards, grips, stocks, magazines and a red dot.",
            Pistol => "A wartime double-action service pistol in 9x19mm with an 8-round magazine. Quick to draw and quick to reload, for when the rifle runs dry.",
            Ammo545 => "5.45x39mm with a steel core. Small, fast and flat-shooting: less punch than 7.62, but far less recoil and lighter to carry.",
            Ammo12g => "12 gauge 8.5mm buckshot. Eight lead pellets a shell: devastating up close, useless past forty metres.",
            Ammo9x39 => "9x39mm SP-5 subsonic. A heavy bullet moving slowly, so it stays quiet through a suppressor and still hits hard.",
            Ammo9x18 => "9x18mm Makarov. The old Soviet pistol round: cheap, common and short on punch.",
            Ak74m => "The Russian army's AK-74M in 5.45x39mm, with a folding polymer stock and a side rail. Controllable on full auto and accurate in short bursts.",
            Aks74u => "A cut-down AKS-74U with a folding wire stock and an OKP-7 reflex sight. Short enough for rooms and vehicles, loud and lively on full auto.",
            Mr133 => "A Russian MR-133 pump-action 12 gauge with a wooden stock and pump. Holds six shells in the tube. Rack it, point it, end the argument.",
            Vss => "The VSS Vintorez: an integrally suppressed rifle in 9x39mm with a skeleton stock. Quiet, hard-hitting and made for close-in work.",
            Makarov => "The Makarov PM: the Soviet officer's pistol in 9x18mm. Simple, reliable and everywhere. Eight rounds in the grip.",
            Hatchet => "A forged hatchet on a hickory handle. Fells trees for wood, and does real damage up close in a pinch.",
            Pickaxe => "A heavy steel pick. Breaks boulders for stone, and the rusty outcrops for iron ore.",
            Bandage => "Sterile gauze, rolled tight. Enough for scrapes and grazes. Stacks five to a roll.",
            Medkit => "A green first-aid tin: dressings, a tourniquet, antiseptic and painkillers. Patches up serious wounds in one go.",
            CannedStew => "Beef stew in a dented tin, years past its date and still the best meal you'll find out here.",
            Crackers => "Dry army crackers. Filling enough, but they leave you thirsty.",
            Water => "A litre of clean water in a plastic bottle. Drink before you're thirsty.",
            SlingBag => "A small canvas sling bag: better than pockets alone. Drop it on the backpack slot to wear it.",
            HikingPack => "An old Soviet-pattern canvas rucksack with leather straps and two front pockets. Patched, faded and still going.",
            AssaultPack => "A three-day assault pack in digital camouflage, covered in webbing. Sits high and tight, so it rides well when you run.",
            RaidPack => "An olive military raid pack with a padded harness. Room for everything a long raid turns up, and it spreads the weight well.",
            FieldRucksack => "A big army field rucksack with a stiff frame and webbing on every side. The most you can carry and still move, and the frame takes a lot of the weight off your shoulders.",
            DuffelBag => "An air force kit duffel. Enormous, but it hangs off one shoulder and bangs against your legs: no help at all with heavy loads.",
            ChestRig => "A webbing chest rig with magazine pouches. Its quick-access pockets keep ammunition and meds within reach.",
            TacticalVest => "A multicam plate vest with a row of rifle magazine pouches. Soft armour panels front and back take the edge off a hit.",
            PlateCarrier => "A black plate carrier with steel plates front and back, padded shoulder straps and webbing all over. Heavy, but it can stop a rifle round.",
            ArmorCarrier => "A coyote armour carrier with thick ceramic plates and only a few pouches. The best protection you'll find, and you'll feel every gram.",
            Cash => "Bundles of old banknotes. The country that printed them is gone, but traders still count them.",
            Wristwatch => "A mechanical wristwatch that still keeps time. Small, light and always worth something in a trade.",
            GoldChain => "A heavy gold chain, taken from someone's neck. Light, compact and worth a great deal to the right trader.",
            Batteries => "AA cells, mostly still holding a charge. Torches, radios and night-vision gear all run on them, so everyone wants them.",
            CircuitBoard => "A salvaged control board with its components intact. Wanted for crafting electronics, and by traders.",
            IntelFolder => "Scav orders, patrol routes and hand-drawn maps in a battered folder. Someone will pay well for what's in here.",
        }
    }

    /// How hard it is to come by: rare finds take longer to turn up when searching and get a
    /// gold border in the inventory.
    pub fn rarity(self) -> Rarity {
        use ItemId::*;
        match self {
            GoldChain | IntelFolder | Rifle | RaidPack | FieldRucksack | PlateCarrier | ArmorCarrier | Ak74m | Vss | Ammo9x39 => Rarity::Rare,
            Wristwatch | CircuitBoard | Pistol | Medkit | HikingPack | ChestRig | Ammo762 | AssaultPack | DuffelBag | TacticalVest | Aks74u | Mr133 | Ammo545 => Rarity::Uncommon,
            _ => Rarity::Common,
        }
    }

    /// Inner grid size for containers you can wear.
    pub fn grid(self) -> Option<(u8, u8)> {
        match self {
            ItemId::SlingBag => Some((4, 3)),
            ItemId::HikingPack => Some((5, 5)),
            ItemId::AssaultPack => Some((5, 6)),
            ItemId::RaidPack => Some((6, 7)),
            ItemId::FieldRucksack => Some((7, 8)),
            ItemId::DuffelBag => Some((8, 6)),
            ItemId::ChestRig => Some((4, 2)),
            ItemId::TacticalVest => Some((5, 2)),
            ItemId::PlateCarrier => Some((5, 3)),
            ItemId::ArmorCarrier => Some((4, 2)),
            _ => None,
        }
    }

    /// Tile colour in the inventory screen, by category.
    pub fn tile_color(self) -> Color {
        match self.def().cat {
            Category::Resource => Color::srgb(0.20, 0.19, 0.16),
            Category::Ammo => Color::srgb(0.27, 0.24, 0.12),
            Category::Weapon => Color::srgb(0.13, 0.15, 0.17),
            Category::Tool => Color::srgb(0.19, 0.16, 0.13),
            Category::Medical => Color::srgb(0.30, 0.11, 0.11),
            Category::Food => Color::srgb(0.15, 0.21, 0.13),
            Category::Backpack | Category::Rig => Color::srgb(0.17, 0.19, 0.13),
            Category::Valuable => Color::srgb(0.30, 0.25, 0.10),
            Category::Electronics => Color::srgb(0.10, 0.18, 0.24),
        }
    }

    /// Weight of one unit, in kg.
    pub fn weight(self) -> f32 {
        use ItemId::*;
        match self {
            // Building resources are kept light (a game choice, not a real weight), or gathering
            // enough to build would pin you to the spot.
            Wood => 0.1,
            Stone => 0.12,
            Fiber => 0.02,
            Cloth => 0.05,
            IronOre => 0.15,
            MetalParts => 0.08,
            Ammo762 => 0.016,
            Ammo9 => 0.012,
            Rifle => 3.6,
            Pistol => 0.95,
            Ammo545 => 0.011,
            Ammo12g => 0.045,
            Ammo9x39 => 0.023,
            Ammo9x18 => 0.010,
            Ak74m => 3.4,
            Aks74u => 2.7,
            Mr133 => 3.4,
            Vss => 2.6,
            Makarov => 0.73,
            Hatchet => 0.9,
            Pickaxe => 2.2,
            Bandage => 0.05,
            Medkit => 0.6,
            CannedStew => 0.45,
            Crackers => 0.12,
            Water => 0.6,
            SlingBag => 0.5,
            HikingPack => 1.3,
            AssaultPack => 1.4,
            RaidPack => 2.4,
            FieldRucksack => 3.1,
            DuffelBag => 1.6,
            ChestRig => 1.1,
            TacticalVest => 4.2,
            PlateCarrier => 6.5,
            ArmorCarrier => 7.8,
            Cash => 0.001,
            Wristwatch => 0.1,
            GoldChain => 0.05,
            Batteries => 0.025,
            CircuitBoard => 0.12,
            IntelFolder => 0.3,
        }
    }

    pub fn magazine(self) -> Option<(u16, ItemId)> {
        match self {
            ItemId::Rifle => Some((30, ItemId::Ammo762)),
            ItemId::Pistol => Some((8, ItemId::Ammo9)),
            ItemId::Ak74m | ItemId::Aks74u => Some((30, ItemId::Ammo545)),
            ItemId::Mr133 => Some((6, ItemId::Ammo12g)),
            ItemId::Vss => Some((10, ItemId::Ammo9x39)),
            ItemId::Makarov => Some((8, ItemId::Ammo9x18)),
            _ => None,
        }
    }

    /// Rifles and shotguns: they go in the primary and secondary slots.
    pub fn is_long_gun(self) -> bool {
        matches!(self, ItemId::Rifle | ItemId::Ak74m | ItemId::Aks74u | ItemId::Mr133 | ItemId::Vss)
    }

    /// Pistols: they go in the sidearm slot.
    pub fn is_handgun(self) -> bool {
        matches!(self, ItemId::Pistol | ItemId::Makarov)
    }
}

/// Every gun, for "fits" lists on ammunition.
pub const GUNS: [ItemId; 7] = [ItemId::Rifle, ItemId::Ak74m, ItemId::Aks74u, ItemId::Mr133, ItemId::Vss, ItemId::Pistol, ItemId::Makarov];

static NEXT_UID: AtomicU32 = AtomicU32::new(1);

/// After loading a save, make sure new items never reuse a loaded item's id.
pub fn reserve_uids_above(max: u32) {
    NEXT_UID.fetch_max(max + 1, Ordering::Relaxed);
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub uid: u32,
    pub id: ItemId,
    pub count: u16,
    pub rot: bool,
    /// Rounds currently loaded (weapons only).
    pub loaded: u16,
}

impl Item {
    pub fn new(id: ItemId, count: u16) -> Self {
        Self { uid: NEXT_UID.fetch_add(1, Ordering::Relaxed), id, count, rot: false, loaded: 0 }
    }
    pub fn loaded(id: ItemId, rounds: u16) -> Self {
        let mut it = Self::new(id, 1);
        it.loaded = rounds;
        it
    }
    pub fn size(&self) -> (u8, u8) {
        let d = self.id.def();
        if self.rot { (d.h, d.w) } else { (d.w, d.h) }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    pub item: Item,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Grid {
    pub w: u8,
    pub h: u8,
    pub items: Vec<Placed>,
}

impl Grid {
    pub fn new(w: u8, h: u8) -> Self {
        Self { w, h, items: Vec::new() }
    }

    pub fn at(&self, x: u8, y: u8) -> Option<usize> {
        self.items.iter().position(|p| {
            let (w, h) = p.item.size();
            x >= p.x && x < p.x + w && y >= p.y && y < p.y + h
        })
    }

    pub fn fits(&self, w: u8, h: u8, x: u8, y: u8) -> bool {
        if x as u16 + w as u16 > self.w as u16 || y as u16 + h as u16 > self.h as u16 {
            return false;
        }
        !self.items.iter().any(|p| {
            let (pw, ph) = p.item.size();
            x < p.x + pw && p.x < x + w && y < p.y + ph && p.y < y + h
        })
    }

    /// Put an item with its top-left corner at (x, y). Merges into a matching stack under the cursor.
    pub fn place(&mut self, mut item: Item, x: u8, y: u8) -> Result<(), Item> {
        if let Some(i) = self.at(x, y) {
            let p = &mut self.items[i];
            let max = p.item.id.def().stack;
            if p.item.id == item.id && max > 1 && p.item.count < max {
                let n = item.count.min(max - p.item.count);
                p.item.count += n;
                item.count -= n;
                return if item.count == 0 { Ok(()) } else { Err(item) };
            }
            return Err(item);
        }
        let (w, h) = item.size();
        if self.fits(w, h, x, y) {
            self.items.push(Placed { item, x, y });
            Ok(())
        } else {
            Err(item)
        }
    }

    /// Stack onto existing piles first, then the first free spot (trying both rotations).
    pub fn insert(&mut self, mut item: Item) -> Option<Item> {
        let max = item.id.def().stack;
        if max > 1 {
            for p in self.items.iter_mut().filter(|p| p.item.id == item.id) {
                let n = item.count.min(max.saturating_sub(p.item.count));
                p.item.count += n;
                item.count -= n;
                if item.count == 0 {
                    return None;
                }
            }
        }
        while item.count > 0 {
            let mut piece = item.clone();
            piece.count = item.count.min(max);
            let mut placed = false;
            'search: for rot in [false, true] {
                piece.rot = rot;
                let (w, h) = piece.size();
                for y in 0..self.h {
                    for x in 0..self.w {
                        if self.fits(w, h, x, y) {
                            item.count -= piece.count;
                            if item.count > 0 {
                                piece.uid = Item::new(piece.id, 1).uid;
                            }
                            self.items.push(Placed { item: piece.clone(), x, y });
                            placed = true;
                            break 'search;
                        }
                    }
                }
            }
            if !placed {
                return Some(item);
            }
        }
        None
    }

    pub fn count(&self, id: ItemId) -> u32 {
        self.items.iter().filter(|p| p.item.id == id).map(|p| p.item.count as u32).sum()
    }

    /// Remove up to `n` of an item, returning how many were taken.
    pub fn take(&mut self, id: ItemId, mut n: u32) -> u32 {
        let mut taken = 0;
        for p in self.items.iter_mut().rev().filter(|p| p.item.id == id) {
            let t = (p.item.count as u32).min(n);
            p.item.count -= t as u16;
            n -= t;
            taken += t;
            if n == 0 {
                break;
            }
        }
        self.items.retain(|p| p.item.count > 0);
        taken
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum GridRef {
    Pockets,
    Rig,
    Backpack,
    Loot,
}

/// Equipment slots on the character, Tarkov-style: weapons and harvesting tools worn ready to
/// draw (number keys), not packed in a grid.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Slot {
    Primary,
    Secondary,
    Sidearm,
    Axe,
    Pick,
}

impl Slot {
    pub const ALL: [Slot; 5] = [Slot::Primary, Slot::Secondary, Slot::Sidearm, Slot::Axe, Slot::Pick];

    pub fn label(self) -> &'static str {
        match self {
            Slot::Primary => "PRIMARY WEAPON",
            Slot::Secondary => "SECONDARY WEAPON",
            Slot::Sidearm => "SIDEARM",
            Slot::Axe => "HATCHET",
            Slot::Pick => "PICKAXE",
        }
    }

    /// What can go in the slot: long guns in primary and secondary, the pistol as the sidearm,
    /// and one harvesting tool each.
    pub fn accepts(self, id: ItemId) -> bool {
        match self {
            Slot::Primary | Slot::Secondary => id.is_long_gun(),
            Slot::Sidearm => id.is_handgun(),
            Slot::Axe => id == ItemId::Hatchet,
            Slot::Pick => id == ItemId::Pickaxe,
        }
    }

    pub fn idx(self) -> usize {
        self as usize
    }
}

/// The player's carried gear. A plain resource for now; with multiplayer it becomes a component per player.
#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub struct Inventory {
    pub pockets: Grid,
    pub rig: Option<(Item, Grid)>,
    pub backpack: Option<(Item, Grid)>,
    /// Weapons and tools equipped on the character, indexed by `Slot`. (Older saves have none:
    /// their weapons sit in the grids, and a number key equips them.)
    #[serde(default)]
    pub slots: [Option<Item>; 5],
    /// uid of the item in the player's hands.
    pub hands: Option<u32>,
    #[serde(skip)]
    pub dirty: bool,
}

/// How heavy your load is and where the limits sit. Gentler than Tarkov's: nothing happens until
/// you're properly laden, a good backpack or rig raises every limit, and even badly overloaded
/// you can still walk home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub kg: f32,
    /// Up to here: no effect at all.
    pub comfy: f32,
    /// From `comfy` to here: a little slower, and sprinting tires you a bit sooner.
    pub heavy: f32,
    /// From `heavy` to here: noticeably slower and sprinting is hard work. Past it: no sprinting
    /// or jumping, a slow walk.
    pub max: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadTier {
    Light,
    Heavy,
    Overloaded,
    Critical,
}

impl Load {
    pub const BASE_COMFY: f32 = 35.0;

    pub fn tier(&self) -> LoadTier {
        if self.kg <= self.comfy {
            LoadTier::Light
        } else if self.kg <= self.heavy {
            LoadTier::Heavy
        } else if self.kg <= self.max {
            LoadTier::Overloaded
        } else {
            LoadTier::Critical
        }
    }

    /// 0 when comfortable, 1 at `heavy`, 2 at `max`, 3 well past it: one number for the effects.
    pub fn strain(&self) -> f32 {
        if self.kg <= self.comfy {
            0.0
        } else if self.kg <= self.heavy {
            (self.kg - self.comfy) / (self.heavy - self.comfy)
        } else if self.kg <= self.max {
            1.0 + (self.kg - self.heavy) / (self.max - self.heavy)
        } else {
            (2.0 + (self.kg - self.max) / 15.0).min(3.0)
        }
    }

    /// Walking and running speed multiplier.
    pub fn speed(&self) -> f32 {
        let s = self.strain();
        if s <= 1.0 { 1.0 - 0.08 * s } else if s <= 2.0 { 0.92 - 0.17 * (s - 1.0) } else { 0.75 - 0.07 * (s - 2.0) }
    }

    /// Sprint stamina drain multiplier.
    pub fn stamina_drain(&self) -> f32 {
        1.0 + 0.4 * self.strain().min(2.0)
    }

    pub fn can_sprint(&self) -> bool {
        self.kg <= self.max
    }
}

impl ItemId {
    /// Extra kg a backpack or rig lets you carry comfortably, by spreading the weight.
    pub fn load_bearing(self) -> f32 {
        use ItemId::*;
        match self {
            SlingBag => 0.0,
            HikingPack => 4.0,
            AssaultPack => 5.0,
            RaidPack => 7.0,
            FieldRucksack => 9.0,
            DuffelBag => 0.0,
            ChestRig => 3.0,
            // Armour carriers spread their own weight and some more.
            TacticalVest => 5.0,
            PlateCarrier => 7.0,
            ArmorCarrier => 7.0,
            _ => 0.0,
        }
    }

    /// Share of bullet damage a worn rig's armour stops.
    pub fn armour(self) -> f32 {
        use ItemId::*;
        match self {
            TacticalVest => 0.25,
            PlateCarrier => 0.30,
            ArmorCarrier => 0.40,
            _ => 0.0,
        }
    }
}

impl Inventory {
    /// The weight carried and the limits that apply with the backpack and rig worn now.
    pub fn load(&self) -> Load {
        let bonus: f32 = [&self.rig, &self.backpack].into_iter().flatten().map(|(it, _)| it.id.load_bearing()).sum();
        let comfy = Load::BASE_COMFY + bonus;
        Load { kg: self.weight(), comfy, heavy: comfy + 20.0, max: comfy + 40.0 }
    }

    /// Everything carried, in kg: every item in pockets, rig and backpack, plus the rig and
    /// backpack themselves. Loaded rounds count too.
    pub fn weight(&self) -> f32 {
        let grid = |g: &Grid| g.items.iter().map(|p| p.item.id.weight() * p.item.count as f32 + p.item.id.magazine().map_or(0.0, |(_, a)| a.weight() * p.item.loaded as f32)).sum::<f32>();
        let mut w = grid(&self.pockets);
        for (it, g) in [&self.rig, &self.backpack].into_iter().flatten() {
            w += it.id.weight() + grid(g);
        }
        for it in self.slots.iter().flatten() {
            w += it.id.weight() + it.id.magazine().map_or(0.0, |(_, a)| a.weight() * it.loaded as f32);
        }
        w
    }

    /// The starting kit, plus building materials when `HOLDOUT_DEV_KIT` is set (for testing
    /// building without gathering first).
    pub fn starter_for_run() -> Self {
        let mut inv = Self::starter();
        if std::env::var("HOLDOUT_DEV_KIT").is_ok() {
            let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
            let _ = inv.equip_container(Item::new(ItemId::PlateCarrier, 1));
            for (id, n) in [(ItemId::Wood, 100), (ItemId::Wood, 100), (ItemId::Stone, 100), (ItemId::MetalParts, 20), (ItemId::Cloth, 20), (ItemId::Fiber, 30)] {
                inv.add(Item::new(id, n));
            }
            // One of every gun, loaded, with spare rounds. HOLDOUT_DEV_KIT=2 puts the AKS-74U,
            // MR-133 and PM in the slots instead.
            let second = std::env::var("HOLDOUT_DEV_KIT").is_ok_and(|v| v == "2");
            if second {
                let pm = Item::loaded(ItemId::Makarov, 8);
                inv.hands = Some(pm.uid);
                if let Some(p) = inv.slots[Slot::Sidearm.idx()].replace(pm) {
                    inv.add(p);
                }
            }
            let order = if second { [ItemId::Aks74u, ItemId::Mr133, ItemId::Ak74m, ItemId::Vss, ItemId::Makarov] } else { [ItemId::Ak74m, ItemId::Vss, ItemId::Aks74u, ItemId::Mr133, ItemId::Makarov] };
            for id in order {
                if second && id == ItemId::Makarov {
                    continue;
                }
                let cap = id.magazine().map_or(0, |(c, _)| c);
                inv.add(Item::loaded(id, cap));
            }
            for (id, n) in [(ItemId::Ammo545, 60), (ItemId::Ammo9x39, 40), (ItemId::Ammo12g, 20), (ItemId::Ammo9x18, 24)] {
                inv.add(Item::new(id, n));
            }
        }
        inv
    }

    pub fn starter() -> Self {
        let mut inv = Inventory {
            pockets: Grid::new(4, 1),
            rig: None,
            backpack: Some((Item::new(ItemId::SlingBag, 1), Grid::new(4, 3))),
            slots: Default::default(),
            hands: None,
            dirty: true,
        };
        let pistol = Item::loaded(ItemId::Pistol, 8);
        inv.hands = Some(pistol.uid);
        for it in [
            pistol,
            Item::new(ItemId::Hatchet, 1),
            Item::new(ItemId::Pickaxe, 1),
            Item::new(ItemId::Ammo9, 24),
            Item::new(ItemId::Bandage, 2),
            Item::new(ItemId::CannedStew, 1),
            Item::new(ItemId::Water, 1),
        ] {
            let id = it.id;
            assert!(inv.add(it).is_none(), "starter kit item {id:?} doesn't fit");
        }
        inv
    }

    pub fn grid(&self, r: GridRef) -> Option<&Grid> {
        match r {
            GridRef::Pockets => Some(&self.pockets),
            GridRef::Rig => self.rig.as_ref().map(|(_, g)| g),
            GridRef::Backpack => self.backpack.as_ref().map(|(_, g)| g),
            GridRef::Loot => None,
        }
    }

    pub fn grid_mut(&mut self, r: GridRef) -> Option<&mut Grid> {
        match r {
            GridRef::Pockets => Some(&mut self.pockets),
            GridRef::Rig => self.rig.as_mut().map(|(_, g)| g),
            GridRef::Backpack => self.backpack.as_mut().map(|(_, g)| g),
            GridRef::Loot => None,
        }
    }

    fn grids_mut(&mut self) -> impl Iterator<Item = &mut Grid> {
        let Inventory { pockets, rig, backpack, .. } = self;
        rig.as_mut().map(|(_, g)| g).into_iter().chain(Some(pockets)).chain(backpack.as_mut().map(|(_, g)| g))
    }

    fn grids(&self) -> impl Iterator<Item = &Grid> {
        self.rig.as_ref().map(|(_, g)| g).into_iter().chain(Some(&self.pockets)).chain(self.backpack.as_ref().map(|(_, g)| g))
    }

    /// Add an item: weapons and tools go straight into an empty equipment slot that takes them,
    /// anything else anywhere it fits in the grids. Returns what did not fit.
    pub fn add(&mut self, item: Item) -> Option<Item> {
        if let Some(s) = Slot::ALL.into_iter().find(|s| s.accepts(item.id) && self.slots[s.idx()].is_none()) {
            self.slots[s.idx()] = Some(item);
            self.dirty = true;
            return None;
        }
        self.stow(item)
    }

    /// Put an item in the grids (never an equipment slot). Returns what did not fit.
    pub fn stow(&mut self, item: Item) -> Option<Item> {
        self.dirty = true;
        let small = item.size() == (1, 1);
        let mut rest = Some(item);
        // Small things prefer the rig and pockets, big things go straight to the backpack.
        let order: [GridRef; 3] = if small {
            [GridRef::Rig, GridRef::Pockets, GridRef::Backpack]
        } else {
            [GridRef::Backpack, GridRef::Rig, GridRef::Pockets]
        };
        for r in order {
            let Some(it) = rest.take() else { break };
            rest = match self.grid_mut(r) {
                Some(g) => g.insert(it),
                None => Some(it),
            };
        }
        rest
    }

    pub fn count(&self, id: ItemId) -> u32 {
        self.grids().map(|g| g.count(id)).sum()
    }

    pub fn take(&mut self, id: ItemId, n: u32) -> u32 {
        self.dirty = true;
        let mut left = n;
        for g in self.grids_mut() {
            left -= g.take(id, left);
            if left == 0 {
                break;
            }
        }
        n - left
    }

    pub fn has_all(&self, needs: &[(ItemId, u16)]) -> bool {
        needs.iter().all(|(id, n)| self.count(*id) >= *n as u32)
    }

    pub fn find(&self, uid: u32) -> Option<&Item> {
        self.slots.iter().flatten().find(|i| i.uid == uid).or_else(|| self.grids().flat_map(|g| g.items.iter()).map(|p| &p.item).find(|i| i.uid == uid))
    }

    pub fn find_mut(&mut self, uid: u32) -> Option<&mut Item> {
        if let Some(i) = self.slots.iter().position(|s| s.as_ref().is_some_and(|i| i.uid == uid)) {
            return self.slots[i].as_mut();
        }
        self.grids_mut().flat_map(|g| g.items.iter_mut()).map(|p| &mut p.item).find(|i| i.uid == uid)
    }

    /// The first `id` carried, equipped ones first.
    pub fn first_of(&self, id: ItemId) -> Option<u32> {
        self.slots.iter().flatten().find(|i| i.id == id).map(|i| i.uid).or_else(|| self.grids().flat_map(|g| g.items.iter()).find(|p| p.item.id == id).map(|p| p.item.uid))
    }

    pub fn slot(&self, s: Slot) -> Option<&Item> {
        self.slots[s.idx()].as_ref()
    }

    /// Put `item` in slot `s`, handing back what was there. Refused (item returned) if the slot
    /// doesn't take it. Whatever was in your hands from that slot is put away.
    pub fn equip(&mut self, s: Slot, item: Item) -> Result<Option<Item>, Item> {
        if !s.accepts(item.id) {
            return Err(item);
        }
        let old = self.slots[s.idx()].replace(item);
        if let Some(o) = &old {
            if self.hands == Some(o.uid) {
                self.hands = None;
            }
        }
        self.dirty = true;
        Ok(old)
    }

    /// Take the item out of slot `s` (putting it away if it was in your hands).
    pub fn unequip(&mut self, s: Slot) -> Option<Item> {
        let it = self.slots[s.idx()].take()?;
        if self.hands == Some(it.uid) {
            self.hands = None;
        }
        self.dirty = true;
        Some(it)
    }

    /// Equip the first item in the grids that slot `s` takes (for an empty slot), so a number
    /// key still finds a weapon that's only packed away.
    pub fn equip_from_grids(&mut self, s: Slot) -> bool {
        if self.slots[s.idx()].is_some() {
            return false;
        }
        let found = self.grids_mut().find_map(|g| g.items.iter().position(|p| s.accepts(p.item.id)).map(|i| g.items.remove(i).item));
        let Some(it) = found else { return false };
        self.slots[s.idx()] = Some(it);
        self.dirty = true;
        true
    }

    pub fn hand_item(&self) -> Option<&Item> {
        self.hands.and_then(|u| self.find(u))
    }

    /// Everything the player carries, including worn containers, for dropping on death.
    pub fn drain_all(&mut self) -> Vec<Item> {
        let mut out = Vec::new();
        for g in self.grids_mut() {
            out.extend(g.items.drain(..).map(|p| p.item));
        }
        if let Some((it, _)) = self.rig.take() {
            out.push(it);
        }
        if let Some((it, _)) = self.backpack.take() {
            out.push(it);
        }
        out.extend(self.slots.iter_mut().filter_map(|s| s.take()));
        self.hands = None;
        self.dirty = true;
        out
    }

    /// Swap in a new backpack or rig, moving the old contents across. Returns the old container item.
    pub fn equip_container(&mut self, item: Item) -> Result<Option<Item>, Item> {
        let Some((w, h)) = item.id.grid() else { return Err(item) };
        let is_rig = item.id.def().cat == Category::Rig;
        let slot = if is_rig { &mut self.rig } else { &mut self.backpack };
        let mut grid = Grid::new(w, h);
        if let Some((_, old)) = slot.as_ref() {
            for p in &old.items {
                if grid.insert(p.item.clone()).is_some() {
                    return Err(item);
                }
            }
        }
        let old = slot.replace((item, grid)).map(|(it, _)| it);
        self.dirty = true;
        Ok(old)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Hand,
    Workbench,
}

pub struct Recipe {
    pub out: ItemId,
    pub qty: u16,
    pub needs: &'static [(ItemId, u16)],
    pub station: Station,
}

use ItemId::*;
pub const RECIPES: &[Recipe] = &[
    Recipe { out: Cloth, qty: 1, needs: &[(Fiber, 3)], station: Station::Hand },
    Recipe { out: Bandage, qty: 2, needs: &[(Cloth, 1)], station: Station::Hand },
    Recipe { out: Pickaxe, qty: 1, needs: &[(Wood, 10), (Fiber, 5)], station: Station::Hand },
    Recipe { out: Hatchet, qty: 1, needs: &[(Wood, 8), (Stone, 4)], station: Station::Hand },
    Recipe { out: ChestRig, qty: 1, needs: &[(Cloth, 6), (Fiber, 4)], station: Station::Hand },
    Recipe { out: HikingPack, qty: 1, needs: &[(Cloth, 10), (Fiber, 8), (Wood, 4)], station: Station::Hand },
    Recipe { out: MetalParts, qty: 2, needs: &[(IronOre, 3)], station: Station::Workbench },
    Recipe { out: Ammo9, qty: 10, needs: &[(MetalParts, 2), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo762, qty: 10, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo545, qty: 10, needs: &[(MetalParts, 3), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo9x18, qty: 10, needs: &[(MetalParts, 2), (Stone, 2)], station: Station::Workbench },
    Recipe { out: Ammo12g, qty: 6, needs: &[(MetalParts, 2), (Stone, 2), (Cloth, 1)], station: Station::Workbench },
    Recipe { out: Medkit, qty: 1, needs: &[(Cloth, 4), (Bandage, 2)], station: Station::Workbench },
    Recipe { out: RaidPack, qty: 1, needs: &[(Cloth, 16), (MetalParts, 6)], station: Station::Workbench },
    Recipe { out: Pistol, qty: 1, needs: &[(MetalParts, 12), (Wood, 4)], station: Station::Workbench },
    Recipe { out: Rifle, qty: 1, needs: &[(MetalParts, 25), (Wood, 10)], station: Station::Workbench },
];

/// Random loot tables for crates and bodies.
pub fn roll_loot(kind: LootTable, rng: &mut impl rand::Rng) -> Vec<Item> {
    let mut out = Vec::new();
    let notes: u16 = rng.random_range(40..260);
    let mut maybe = |p: f32, it: Item, out: &mut Vec<Item>| {
        if rng.random::<f32>() < p {
            out.push(it);
        }
    };
    match kind {
        LootTable::Military => {
            maybe(0.85, Item::new(Ammo762, 30), &mut out);
            maybe(0.5, Item::new(Ammo9, 25), &mut out);
            maybe(0.35, Item::loaded(Rifle, 0), &mut out);
            maybe(0.5, Item::new(Medkit, 1), &mut out);
            maybe(0.4, Item::new(MetalParts, 8), &mut out);
            maybe(0.2, Item::new(RaidPack, 1), &mut out);
            maybe(0.25, Item::new(ChestRig, 1), &mut out);
            maybe(0.18, Item::new(AssaultPack, 1), &mut out);
            maybe(0.08, Item::new(FieldRucksack, 1), &mut out);
            maybe(0.15, Item::new(TacticalVest, 1), &mut out);
            maybe(0.1, Item::new(PlateCarrier, 1), &mut out);
            maybe(0.05, Item::new(ArmorCarrier, 1), &mut out);
            maybe(0.12, Item::new(IntelFolder, 1), &mut out);
            maybe(0.18, Item::loaded(Ak74m, 0), &mut out);
            maybe(0.12, Item::loaded(Aks74u, 0), &mut out);
            maybe(0.05, Item::loaded(Vss, 0), &mut out);
            maybe(0.5, Item::new(Ammo545, 30), &mut out);
            maybe(0.15, Item::new(Ammo9x39, 20), &mut out);
            maybe(0.2, Item::new(Ammo12g, 12), &mut out);
        }
        LootTable::Civilian => {
            maybe(0.7, Item::new(CannedStew, 1), &mut out);
            maybe(0.6, Item::new(Water, 1), &mut out);
            maybe(0.5, Item::new(Crackers, 2), &mut out);
            maybe(0.5, Item::new(Cloth, 4), &mut out);
            maybe(0.5, Item::new(Bandage, 2), &mut out);
            maybe(0.3, Item::new(Ammo9, 15), &mut out);
            maybe(0.25, Item::new(Pickaxe, 1), &mut out);
            maybe(0.15, Item::new(HikingPack, 1), &mut out);
            maybe(0.08, Item::new(DuffelBag, 1), &mut out);
            maybe(0.2, Item::new(Batteries, 2), &mut out);
            maybe(0.08, Item::new(Wristwatch, 1), &mut out);
        }
        LootTable::Medical => {
            maybe(0.8, Item::new(Bandage, 3), &mut out);
            maybe(0.45, Item::new(Medkit, 1), &mut out);
            maybe(0.3, Item::new(Water, 1), &mut out);
            maybe(0.25, Item::new(Bandage, 2), &mut out);
        }
        LootTable::Industrial => {
            maybe(0.7, Item::new(MetalParts, 6), &mut out);
            maybe(0.35, Item::new(Cloth, 4), &mut out);
            maybe(0.2, Item::new(Hatchet, 1), &mut out);
            maybe(0.2, Item::new(Pickaxe, 1), &mut out);
            maybe(0.25, Item::new(Ammo9, 20), &mut out);
            maybe(0.15, Item::new(Ammo762, 20), &mut out);
            maybe(0.2, Item::new(Ammo12g, 8), &mut out);
            maybe(0.06, Item::loaded(Mr133, 0), &mut out);
            maybe(0.3, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.3, Item::new(Batteries, 4), &mut out);
        }
        LootTable::Scav => {
            maybe(0.6, Item::new(CannedStew, 1), &mut out);
            maybe(0.5, Item::new(Water, 1), &mut out);
            maybe(0.4, Item::new(Bandage, 1), &mut out);
            maybe(0.35, Item::new(MetalParts, 3), &mut out);
            maybe(0.3, Item::new(Cloth, 3), &mut out);
            maybe(0.15, Item::new(Medkit, 1), &mut out);
            maybe(0.15, Item::new(Cash, 60), &mut out);
            // Some scavs were wearing something worth taking.
            maybe(0.12, Item::new(ChestRig, 1), &mut out);
            maybe(0.06, Item::new(TacticalVest, 1), &mut out);
            maybe(0.03, Item::new(PlateCarrier, 1), &mut out);
            maybe(0.08, Item::new(AssaultPack, 1), &mut out);
            maybe(0.05, Item::new(HikingPack, 1), &mut out);
            maybe(0.25, Item::new(Ammo545, 15), &mut out);
            maybe(0.25, Item::new(Ammo9x18, 12), &mut out);
            maybe(0.06, Item::loaded(Makarov, 0), &mut out);
        }
        LootTable::Till => {
            maybe(0.9, Item::new(Cash, notes), &mut out);
            maybe(0.25, Item::new(Batteries, 4), &mut out);
            maybe(0.1, Item::new(Wristwatch, 1), &mut out);
            maybe(0.04, Item::new(GoldChain, 1), &mut out);
        }
        LootTable::Groceries => {
            maybe(0.55, Item::new(CannedStew, 1), &mut out);
            maybe(0.5, Item::new(Crackers, 2), &mut out);
            maybe(0.5, Item::new(Water, 1), &mut out);
            maybe(0.2, Item::new(Water, 1), &mut out);
            maybe(0.15, Item::new(Batteries, 2), &mut out);
            maybe(0.05, Item::new(Cash, 20), &mut out);
        }
        LootTable::MedCabinet => {
            maybe(0.85, Item::new(Bandage, 4), &mut out);
            maybe(0.6, Item::new(Medkit, 1), &mut out);
            maybe(0.2, Item::new(Medkit, 1), &mut out);
            maybe(0.2, Item::new(Water, 1), &mut out);
            maybe(0.1, Item::new(Cash, 40), &mut out);
        }
        LootTable::Tools => {
            maybe(0.8, Item::new(MetalParts, 8), &mut out);
            maybe(0.4, Item::new(MetalParts, 4), &mut out);
            maybe(0.2, Item::new(Hatchet, 1), &mut out);
            maybe(0.15, Item::new(Pickaxe, 1), &mut out);
            maybe(0.35, Item::new(Batteries, 4), &mut out);
            maybe(0.35, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.15, Item::new(Ammo9, 20), &mut out);
        }
        LootTable::Wardrobe => {
            maybe(0.6, Item::new(Cloth, 6), &mut out);
            maybe(0.25, Item::new(SlingBag, 1), &mut out);
            maybe(0.15, Item::new(HikingPack, 1), &mut out);
            maybe(0.12, Item::new(ChestRig, 1), &mut out);
            maybe(0.3, Item::new(Cash, 80), &mut out);
            maybe(0.12, Item::new(Wristwatch, 1), &mut out);
            maybe(0.05, Item::new(GoldChain, 1), &mut out);
            // Someone kept a pistol in the wardrobe.
            maybe(0.05, Item::loaded(Makarov, 4), &mut out);
        }
        LootTable::Suitcase => {
            maybe(0.6, Item::new(Cloth, 4), &mut out);
            maybe(0.35, Item::new(Cash, notes / 2 + 10), &mut out);
            maybe(0.15, Item::new(Wristwatch, 1), &mut out);
            maybe(0.06, Item::new(GoldChain, 1), &mut out);
            maybe(0.3, Item::new(Crackers, 1), &mut out);
            maybe(0.3, Item::new(Water, 1), &mut out);
            maybe(0.25, Item::new(Bandage, 2), &mut out);
        }
        LootTable::Stash => {
            maybe(0.8, Item::new(Ammo762, 30), &mut out);
            maybe(0.5, Item::new(Ammo9, 24), &mut out);
            maybe(0.6, Item::new(Cash, notes), &mut out);
            maybe(0.3, Item::new(IntelFolder, 1), &mut out);
            maybe(0.35, Item::new(Medkit, 1), &mut out);
            maybe(0.2, Item::loaded(Pistol, 0), &mut out);
            maybe(0.1, Item::new(GoldChain, 1), &mut out);
            maybe(0.15, Item::loaded(Mr133, 0), &mut out);
            maybe(0.25, Item::loaded(Makarov, 0), &mut out);
            maybe(0.4, Item::new(Ammo9x18, 24), &mut out);
            maybe(0.3, Item::new(Ammo12g, 10), &mut out);
        }
        LootTable::Desk => {
            maybe(0.5, Item::new(Cash, 30), &mut out);
            maybe(0.4, Item::new(Batteries, 2), &mut out);
            maybe(0.3, Item::new(CircuitBoard, 1), &mut out);
            maybe(0.15, Item::new(Wristwatch, 1), &mut out);
            maybe(0.06, Item::new(GoldChain, 1), &mut out);
            maybe(0.3, Item::new(Crackers, 1), &mut out);
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LootTable {
    Military,
    Civilian,
    Scav,
    /// Pharmacies: dressings and kits.
    Medical,
    /// Garages and workshops: parts, tools, the odd box of rounds.
    Industrial,
    /// Shop tills: banknotes, and now and then something better.
    Till,
    /// Desks and cabinets in flats: small valuables and electronics.
    Desk,
    /// Shop and cafe shelves and kitchen cupboards: food and drink.
    Groceries,
    /// The pharmacy's locked cabinet: the good medical supplies.
    MedCabinet,
    /// Garage tool chests: parts, tools, electronics.
    Tools,
    /// Sideboards and wardrobes in flats: clothes, bags, the family silver.
    Wardrobe,
    /// Suitcases left behind when people fled: a bit of everything.
    Suitcase,
    /// Scav stashes: ammunition, money and the odd intel folder.
    Stash,
}

/// A container in the world: supply crates, bodies, storage boxes.
#[derive(Component)]
pub struct LootBox {
    pub name: String,
    pub grid: Grid,
    /// Items not yet found, by uid, in the order a search turns them up (Tarkov-style: you
    /// rummage and items appear one at a time). Anything you put in is visible at once.
    pub hidden: Vec<u32>,
    /// Seconds spent on the item currently being searched for.
    pub search_t: f32,
}

impl LootBox {
    /// A container that has to be searched before its contents show.
    pub fn filled(name: &str, w: u8, h: u8, items: Vec<Item>) -> Self {
        let mut b = Self::open(name, w, h, items);
        // Top-left first, row by row, like eyes scanning a shelf.
        let mut order: Vec<_> = b.grid.items.iter().map(|p| (p.y, p.x, p.item.uid)).collect();
        order.sort();
        b.hidden = order.into_iter().map(|(_, _, u)| u).collect();
        b
    }

    /// A container whose contents you already know (your own storage, dropped items, your body).
    pub fn open(name: &str, w: u8, h: u8, items: Vec<Item>) -> Self {
        let mut grid = Grid::new(w, h);
        for it in items {
            let _ = grid.insert(it);
        }
        Self { name: name.to_string(), grid, hidden: Vec::new(), search_t: 0.0 }
    }

    pub fn is_hidden(&self, uid: u32) -> bool {
        self.hidden.contains(&uid)
    }

    /// How long finding an item takes: bigger things take a little longer to dig out.
    pub fn search_time(item: &Item) -> f32 {
        let (w, h) = item.size();
        let extra = match item.id.rarity() {
            Rarity::Common => 0.0,
            Rarity::Uncommon => 0.4,
            Rarity::Rare => 1.0,
        };
        0.55 + 0.18 * (w as f32 * h as f32).min(8.0) + extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons_and_tools_go_to_their_slots() {
        let mut inv = Inventory::starter();
        // The starting pistol, hatchet and pickaxe are worn, not packed, and the pistol is drawn.
        assert_eq!(inv.slot(Slot::Sidearm).map(|i| i.id), Some(ItemId::Pistol));
        assert_eq!(inv.slot(Slot::Axe).map(|i| i.id), Some(ItemId::Hatchet));
        assert_eq!(inv.slot(Slot::Pick).map(|i| i.id), Some(ItemId::Pickaxe));
        assert_eq!(inv.hand_item().map(|i| i.id), Some(ItemId::Pistol));
        assert_eq!(inv.count(ItemId::Pistol), 0, "nothing equipped is left in the grids");
        // Rifles fill primary, then secondary, then the bags (a raid pack has room for one).
        assert!(inv.equip_container(Item::new(ItemId::RaidPack, 1)).is_ok());
        for _ in 0..3 {
            assert!(inv.add(Item::loaded(ItemId::Rifle, 30)).is_none());
        }
        assert!(inv.slot(Slot::Primary).is_some() && inv.slot(Slot::Secondary).is_some());
        assert_eq!(inv.count(ItemId::Rifle), 1);
        // A slot only takes what it's for, and swapping hands back what was there.
        let axe = Item::new(ItemId::Hatchet, 1);
        let axe = inv.equip(Slot::Sidearm, axe).unwrap_err();
        let old = inv.equip(Slot::Axe, axe).unwrap().unwrap();
        assert_eq!(old.id, ItemId::Hatchet);
        // Taking the drawn pistol off puts it away.
        assert!(inv.unequip(Slot::Sidearm).is_some());
        assert!(inv.hands.is_none());
        // A number key equips a packed weapon into an empty slot.
        assert!(inv.stow(Item::loaded(ItemId::Pistol, 5)).is_none());
        assert!(inv.equip_from_grids(Slot::Sidearm));
        assert_eq!(inv.slot(Slot::Sidearm).map(|i| i.loaded), Some(5));
        // Weight counts what's worn.
        let w0 = inv.weight();
        inv.unequip(Slot::Primary);
        assert!(inv.weight() < w0);
    }

    #[test]
    fn every_container_table_turns_things_up() {
        let mut rng = rand::rng();
        for t in [LootTable::Groceries, LootTable::MedCabinet, LootTable::Tools, LootTable::Wardrobe, LootTable::Suitcase, LootTable::Stash] {
            let n: usize = (0..200).map(|_| roll_loot(t, &mut rng).len()).sum();
            assert!(n > 150, "{t:?} is nearly always empty");
            // Everything rolled fits a stack.
            for it in roll_loot(t, &mut rng) {
                assert!(it.count >= 1 && it.count <= it.id.def().stack, "{t:?}: {:?} x{}", it.id, it.count);
            }
        }
        assert_eq!(ItemId::GoldChain.rarity(), Rarity::Rare);
    }

    #[test]
    fn load_is_forgiving_and_packs_help() {
        let mut inv = Inventory::starter();
        let l = inv.load();
        assert_eq!(l.tier(), LoadTier::Light);
        assert_eq!(l.speed(), 1.0);
        assert_eq!(l.stamina_drain(), 1.0);
        // A big pack raises the limits.
        let before = l.comfy;
        let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
        assert!(inv.load().comfy > before);
        // Even far past the limit you can still walk at a fair pace.
        let worst = Load { kg: 500.0, comfy: 35.0, heavy: 55.0, max: 75.0 };
        assert_eq!(worst.tier(), LoadTier::Critical);
        assert!(worst.speed() >= 0.6 && !worst.can_sprint());
        // Speed never jumps as weight goes up.
        let mut last = 1.0;
        for kg in 0..200 {
            let v = Load { kg: kg as f32, comfy: 35.0, heavy: 55.0, max: 75.0 }.speed();
            assert!(v <= last + 1e-6 && last - v < 0.02, "{kg}");
            last = v;
        }
    }

    #[test]
    fn carried_weight_adds_up() {
        let inv = Inventory::starter();
        let w = inv.weight();
        // Sling bag, pistol with 12 loaded, hatchet, pickaxe, 24 rounds, bandages, stew, water...
        assert!(w > 4.0 && w < 12.0, "starter kit weighs {w} kg");
        let mut heavy = Inventory::starter();
        let before = heavy.weight();
        heavy.add(Item::new(ItemId::Stone, 10));
        assert!((heavy.weight() - before - 1.2).abs() < 0.01);
    }

    #[test]
    fn grid_insert_stacks_and_rotates() {
        let mut g = Grid::new(2, 5);
        assert!(g.insert(Item::new(ItemId::Wood, 150)).is_none());
        assert_eq!(g.count(ItemId::Wood), 150);
        assert_eq!(g.items.len(), 2);
        // A 5x2 rifle only fits rotated in the remaining 2x4 space? No: it needs 2x5 free.
        let mut g2 = Grid::new(2, 5);
        assert!(g2.insert(Item::new(ItemId::Rifle, 1)).is_none());
        assert!(g2.items[0].item.rot);
    }

    #[test]
    fn inventory_take_across_grids() {
        let mut inv = Inventory::starter();
        inv.add(Item::new(ItemId::Wood, 30));
        assert_eq!(inv.take(ItemId::Wood, 20), 20);
        assert_eq!(inv.count(ItemId::Wood), 10);
    }

    #[test]
    fn equip_bigger_pack_moves_contents() {
        let mut inv = Inventory::starter();
        let before = inv.count(ItemId::Ammo9);
        let old = inv.equip_container(Item::new(ItemId::HikingPack, 1)).unwrap();
        assert_eq!(old.unwrap().id, ItemId::SlingBag);
        assert_eq!(inv.count(ItemId::Ammo9), before);
        assert_eq!(inv.backpack.as_ref().unwrap().1.w, 5);
    }
}
