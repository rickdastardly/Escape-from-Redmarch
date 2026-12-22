//! Screenshots. F12 saves one any time. Setting `HOLDOUT_SHOWCASE=<dir>` runs a scripted tour
//! that stages scenes (base, scav camp, night, inventory) and saves a picture of each, then quits.

use crate::{
    Looting, UiMode,
    building::{BaseGrid, BuildAssets, BuildState, spawn_prefab_base},
    items::{Inventory, Item, ItemId, LootBox},
    physics::Colliders,
    player::Player,
    sky::{DayClock, ExposureState},
    terrain::{LAKE, Terrain},
    weapons::Hands,
    world::{Camps, ResourceNode, WorldAssets},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

#[derive(Resource)]
pub struct Showcase {
    dir: String,
    shot: usize,
    frame: u32,
    staged: bool,
    base: Option<Vec3>,
    /// Frame the current shot started on.
    start: u32,
    /// Optional subset of shots to take (`HOLDOUT_SHOTS=1,5`), handy when tuning one scene.
    only: Option<Vec<usize>>,
}

struct Shot {
    name: &'static str,
    time: f32,
    hands: Option<ItemId>,
    ads: bool,
}

const SHOTS: &[Shot] = &[
    Shot { name: "01_forest_morning", time: 0.33, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "02_scav_camp_ads", time: 0.45, hands: Some(ItemId::Rifle), ads: true },
    Shot { name: "03_base_evening", time: 0.715, hands: Some(ItemId::Hatchet), ads: false },
    Shot { name: "04_lake", time: 0.56, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "05_camp_night", time: 0.93, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "06_inventory", time: 0.5, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "07_build_mode", time: 0.6, hands: None, ads: false },
    Shot { name: "08_scav_closeup", time: 0.42, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "09_mod_bench", time: 0.45, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "10_zenitco_hip", time: 0.45, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "11_zenitco_ads", time: 0.45, hands: Some(ItemId::Rifle), ads: true },
    Shot { name: "12_high_street", time: 0.4, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "13_shop_interior", time: 0.4, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "14_cafe_front", time: 0.42, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "15_examine", time: 0.5, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "16_item_menu", time: 0.5, hands: Some(ItemId::Rifle), ads: false },
    Shot { name: "17_pharmacy", time: 0.42, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "18_med_cabinet", time: 0.42, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "19_back_alley", time: 0.4, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "20_searching", time: 0.42, hands: Some(ItemId::Pistol), ads: false },
    Shot { name: "21_character", time: 0.45, hands: Some(ItemId::Rifle), ads: false },
];

const SETTLE: u32 = 50;

pub struct ShowcasePlugin;

impl Plugin for ShowcasePlugin {
    fn build(&self, app: &mut App) {
        if let Ok(dir) = std::env::var("HOLDOUT_SHOWCASE") {
            let _ = std::fs::create_dir_all(&dir);
            let only = std::env::var("HOLDOUT_SHOTS").ok().map(|v| v.split(',').filter_map(|n| n.trim().parse::<usize>().ok()).map(|n| n.saturating_sub(1)).collect());
            app.insert_resource(Showcase { dir, shot: 0, frame: 0, staged: false, base: None, start: 0, only }).add_systems(Update, (run_showcase, freeze_search.before(crate::inventory_ui::search_loot)));
        }
        app.add_systems(Update, f12_screenshot);
    }
}

fn f12_screenshot(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, mut n: Local<u32>) {
    if keys.just_pressed(KeyCode::F12) {
        let _ = std::fs::create_dir_all("screenshots");
        *n += 1;
        let path = format!("screenshots/holdout-{}-{}.png", std::process::id(), *n);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
}

/// Shot 20 catches a search half done: the first two finds turned up (the second just now, still
/// flashing) and the third part searched; the rest still "?".
fn freeze_search(time: Res<Time>, sc: Res<Showcase>, looting: Res<Looting>, mut boxes: Query<&mut LootBox>, mut fresh: ResMut<crate::inventory_ui::FreshFind>, mut order: Local<Vec<u32>>) {
    if sc.shot != 19 {
        order.clear();
        return;
    }
    let Some(mut lb) = looting.0.and_then(|e| boxes.get_mut(e).ok()) else { return };
    if order.is_empty() {
        *order = if lb.hidden.len() >= 3 { lb.hidden.clone() } else { lb.grid.items.iter().map(|p| p.item.uid).collect() };
    }
    if order.len() < 3 {
        return;
    }
    let want: Vec<u32> = order[2..].to_vec();
    if lb.hidden != want {
        lb.hidden = want;
    }
    let need = lb.grid.items.iter().find(|p| Some(&p.item.uid) == order.get(2)).map(|p| LootBox::search_time(&p.item)).unwrap_or(1.0);
    // `search_loot` runs next and adds this frame's time.
    lb.bypass_change_detection().search_t = need * 0.55 - time.delta_secs();
    fresh.uid = order.get(1).copied();
    fresh.t = 0.2;
}

fn look_at(from: Vec3, to: Vec3) -> (f32, f32) {
    let d = (to - from).normalize();
    ((-d.x).atan2(-d.z), d.y.asin())
}

#[allow(clippy::too_many_arguments)]
fn run_showcase(
    mut commands: Commands,
    mut sc: ResMut<Showcase>,
    (mut clock, mut exposure): (ResMut<DayClock>, ResMut<ExposureState>),
    (terrain, camps): (Res<Terrain>, Res<Camps>),
    mut player: Query<(&mut Player, &mut Transform)>,
    mut scavs: Query<(&mut Transform, &mut crate::ai::Scav), Without<Player>>,
    mut inv: ResMut<Inventory>,
    (mut hands, mut inv_ui): (ResMut<Hands>, ResMut<crate::inventory_ui::InvUi>),
    (mut mode, mut looting, mut build): (ResMut<UiMode>, ResMut<Looting>, ResMut<BuildState>),
    crates: Query<(Entity, &GlobalTransform, &LootBox)>,
    nodes: Query<(Entity, &ResourceNode)>,
    (ba, wa): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    (mut exit, mut vitals): (MessageWriter<AppExit>, ResMut<crate::player::Vitals>),
) {
    clock.speed = 0.0;
    // Scavs ignore the photographer (their hits used to flinch the camera skywards).
    for (_, mut s) in &mut scavs {
        s.awareness = 0.0;
        s.last_seen = None;
        if s.mode == crate::ai::Mode::Engage || s.mode == crate::ai::Mode::Search {
            s.mode = crate::ai::Mode::Idle;
        }
    }
    vitals.health = 100.0;
    vitals.hurt = 0.0;
    sc.frame += 1;
    // Extra warm-up frames help when shaders compile slowly (software rendering, first RTX run).
    let warmup = std::env::var("HOLDOUT_WARMUP").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
    if sc.frame < warmup {
        return;
    }
    if !sc.staged {
        sc.staged = true;
        sc.start = sc.frame;
        // Gear up and put a base down in the spawn clearing.
        let mut rifle = Item::loaded(ItemId::Rifle, 27);
        rifle.rot = false;
        let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
        let _ = inv.equip_container(Item::new(ItemId::ChestRig, 1));
        for it in [rifle, Item::loaded(ItemId::Rifle, 30), Item::new(ItemId::Ammo762, 60), Item::new(ItemId::Pickaxe, 1), Item::new(ItemId::Wood, 140), Item::new(ItemId::Stone, 60), Item::new(ItemId::MetalParts, 12), Item::new(ItemId::Medkit, 1), Item::new(ItemId::Cloth, 9), Item::new(ItemId::Water, 1), Item::new(ItemId::CannedStew, 1), Item::new(ItemId::Bandage, 3), Item::new(ItemId::Cash, 230), Item::new(ItemId::Wristwatch, 1), Item::new(ItemId::Batteries, 4), Item::new(ItemId::IntelFolder, 1), Item::new(ItemId::GoldChain, 1)] {
            inv.add(it);
        }
        let (i0, j0, w, h) = (-3, -5, 3, 2);
        for (e, n) in &nodes {
            let p = n.collider.pos;
            if p.x > (i0 as f32 - 1.0) * 3.0 && p.x < (i0 + w + 1) as f32 * 3.0 && p.z > (j0 as f32 - 1.0) * 3.0 && p.z < (j0 + h + 1) as f32 * 3.0 {
                colliders.remove_entity(e);
                commands.entity(e).despawn();
            }
        }
        if let (Some(ba), Some(wa)) = (ba, wa) {
            sc.base = Some(spawn_prefab_base(&mut commands, &ba, &wa, &mut colliders, &mut grid, &terrain, i0, j0, w, h, true));
        }
        return;
    }
    if let Some(only) = sc.only.clone() {
        while sc.shot < SHOTS.len() && !only.contains(&sc.shot) {
            sc.shot += 1;
        }
    }
    let Some(shot) = SHOTS.get(sc.shot) else {
        // Give the last screenshot time to be read back and written before quitting.
        if sc.frame.saturating_sub(sc.start) > 120 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let Ok((mut p, mut tr)) = player.single_mut() else { return };
    let k = sc.frame.saturating_sub(sc.start);
    if sc.shot == 8 && k == 4 {
        *mode = UiMode::Bench;
    }
    if k == 1 {
        clock.t = shot.time;
        exposure.ev100 = if shot.time > 0.8 { 2.5 } else if shot.time > 0.7 { 10.5 } else { 13.8 };
        *mode = UiMode::Play;
        looting.0 = None;
        build.active = false;
        hands.force_ads = shot.ads;
        inv.hands = shot.hands.and_then(|id| inv.first_of(id));
        let base = sc.base.unwrap_or(Vec3::ZERO);
        let camp = camps.0.first().copied().unwrap_or(Vec3::new(-95.0, 0.0, 70.0));
        let (from, to) = match sc.shot {
            0 => (Vec3::new(-34.0, 0.0, 30.0), Vec3::new(-60.0, 3.5, 44.0)),
            1 => (camp + Vec3::new(17.0, 0.0, 22.0), camp + Vec3::new(0.0, 1.3, 0.0)),
            2 => (base + Vec3::new(9.0, 0.0, 13.0), base + Vec3::new(0.0, 1.2, 0.0)),
            3 => {
                // Walk out from the middle of the lake until we're on dry, open shore.
                let dir = Vec2::new(-0.9, 0.44).normalize();
                let mut d = 5.0;
                while d < 150.0 && terrain.height(LAKE.x + dir.x * d, LAKE.y + dir.y * d) < terrain.water + 0.6 {
                    d += 1.0;
                }
                let shore = LAKE + dir * (d + 3.0);
                (Vec3::new(shore.x, 0.0, shore.y), Vec3::new(LAKE.x - dir.x * 20.0, 0.0, LAKE.y - dir.y * 20.0))
            }
            4 => (camp + Vec3::new(8.5, 0.0, 11.0), camp + Vec3::new(0.0, 0.4, 0.0)),
            5 => (Vec3::new(4.5, 0.0, -7.5), Vec3::new(6.0, 0.0, -9.0)),
            7 => (camp + Vec3::new(9.0, 0.0, 9.0), camp + Vec3::new(4.5, 1.0, 5.0)),
            11 => (Vec3::new(crate::street::X0 + 9.0, 0.0, crate::street::ROAD_Z - 1.5), Vec3::new(crate::street::X1, 2.5, crate::street::ROAD_Z + 1.0)),
            12 => (Vec3::new(6.5, 0.0, 88.6), Vec3::new(0.5, 1.2, 81.0)),
            // Inside the south-side pharmacy, looking at the counter and the medicine cabinet.
            16 | 17 | 19 => (Vec3::new(-39.5, 0.0, 88.4), Vec3::new(-39.5, 1.1, 81.5)),
            // Behind the south row where the track comes in: the backs of the flats and pharmacy.
            18 => (Vec3::new(-15.8, 0.0, 74.2), Vec3::new(-28.0, 2.6, 80.5)),
            // The north-side cafe: awning, tables left out, the facade above.
            13 => (Vec3::new(22.5, 0.0, 96.8), Vec3::new(31.5, 2.2, 102.5)),
            _ => (base + Vec3::new(-7.5, 0.0, 6.0), base + Vec3::new(-6.0, 0.0, 0.5)),
        };
        // The opened medicine cabinet: stand within reach of the nearest one, facing it.
        let (from, to) = match (sc.shot == 17 || sc.shot == 19).then(|| crates.iter().filter(|c| c.2.name == "Medicine cabinet").min_by(|a, b| a.1.translation().distance(from).total_cmp(&b.1.translation().distance(from)))).flatten() {
            Some((_, t, _)) => {
                let c = t.translation();
                let d = (from - c).with_y(0.0).normalize_or_zero();
                (c + d * 2.3, Vec3::new(c.x, 1.0, c.z))
            }
            None => (from, to),
        };
        let fy = terrain.height(from.x, from.z);
        let ty = if sc.shot == 3 { terrain.water + 1.0 } else if to.y == 0.0 { terrain.height(to.x, to.z) } else { terrain.height(to.x, to.z) + to.y };
        let eye = Vec3::new(from.x, fy + 1.62, from.z);
        let (yaw, pitch) = look_at(eye, Vec3::new(to.x, ty, to.z));
        tr.translation = Vec3::new(from.x, fy + 0.05, from.z);
        p.yaw = yaw;
        p.pitch = pitch;
        p.vel = Vec3::ZERO;
        if sc.shot == 5 {
            let near = crates.iter().min_by(|a, b| a.1.translation().distance(tr.translation).total_cmp(&b.1.translation().distance(tr.translation)));
            if let Some((e, ..)) = near {
                looting.0 = Some(e);
            }
            *mode = UiMode::Inventory;
        }
        if sc.shot == 17 || sc.shot == 19 {
            let cab = crates.iter().filter(|c| c.2.name == "Medicine cabinet").min_by(|a, b| a.1.translation().distance(tr.translation).total_cmp(&b.1.translation().distance(tr.translation)));
            if let Some((e, ..)) = cab {
                looting.0 = Some(e);
            }
            *mode = UiMode::Inventory;
        }
        if sc.shot == 20 {
            *mode = UiMode::Inventory;
        }
        if sc.shot == 14 || sc.shot == 15 {
            *mode = UiMode::Inventory;
            if sc.shot == 14 {
                inv_ui.examine_first(&inv, ItemId::Rifle);
            } else {
                inv_ui.menu_on_first(&inv, ItemId::Medkit, Vec2::new(760.0, 300.0));
            }
        }
        if sc.shot == 6 {
            build.active = true;
            build.sel = 0;
        }
        // Shots 9-11 show the modular AKM in its Zenitco build, on the bench and in hand.
        if let Some(uid) = inv.first_of(ItemId::Rifle) {
            let full = [ItemId::Suppressor762, ItemId::RailHandguard, ItemId::Foregrip, ItemId::SideRail, ItemId::RedDot, ItemId::RubberGrip, ItemId::FoldingStock, ItemId::PolymerMag, ItemId::WeaponLight];
            if let Some(it) = inv.find_mut(uid) {
                it.mods = if sc.shot >= 8 { full.to_vec() } else { Vec::new() };
            }
        }
        if sc.shot == 7 {
            // Bring one scav in close, walking across the view.
            if let Some((mut st, mut s)) = scavs.iter_mut().find(|(_, s)| !s.dead) {
                let at = camp + Vec3::new(4.5, 0.0, 5.0);
                st.translation = Vec3::new(at.x, terrain.height(at.x, at.z), at.z);
                s.home = st.translation;
                s.goal = st.translation + Vec3::new(-6.0, 0.0, 2.0);
                s.awareness = 0.0;
                info!("showcase: scav moved to {:?}, camera at {:?}", st.translation, camp + Vec3::new(9.0, 0.0, 9.0));
            }
        }
    }
    if k == SETTLE {
        let path = format!("{}/{}.png", sc.dir, shot.name);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if k == SETTLE + 11 {
        sc.shot += 1;
        sc.start = sc.frame;
    }
}
