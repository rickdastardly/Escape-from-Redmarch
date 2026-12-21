//! Saving and loading. F5 saves, F9 loads, and the game autosaves every few minutes.
//! On start the last save is loaded automatically (set `HOLDOUT_NEW=1` for a fresh world).
//!
//! What is kept: the time of day, where you are and how you're doing, everything you carry,
//! your respawn point, and every piece you built, with its damage and what's in its storage.
//! The forest itself regrows, so trees, rocks and loot crates start fresh on load.
//!
//! The file is human-readable RON at `saves/holdout.ron`, next to where the game was started.

use crate::{
    Notify, UiMode,
    building::{BaseGrid, BuildAssets, Piece, Plan, Slot, Structure, destroy, spawn_piece},
    items::{Grid, Inventory, LootBox, reserve_uids_above},
    physics::Colliders,
    player::{Player, SpawnPoint, Vitals},
    sky::DayClock,
    world::WorldAssets,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const SAVE_DIR: &str = "saves";
const SAVE_FILE: &str = "saves/holdout.ron";
const VERSION: u32 = 1;
const AUTOSAVE_SECS: f32 = 180.0;

#[derive(Serialize, Deserialize)]
struct SaveFile {
    version: u32,
    day: u32,
    time_of_day: f32,
    player: PlayerSave,
    spawn: [f32; 3],
    inventory: Inventory,
    structures: Vec<StructureSave>,
    /// Task progress (saves from before tasks have none).
    #[serde(default)]
    tasks: Vec<crate::story::TaskSave>,
    #[serde(default)]
    tracked: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct PlayerSave {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    health: f32,
    energy: f32,
    hydration: f32,
}

#[derive(Serialize, Deserialize)]
struct StructureSave {
    piece: Piece,
    pos: [f32; 3],
    yaw: f32,
    depth: f32,
    slot: Slot,
    hp: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    storage: Option<Grid>,
}

#[derive(Message, Clone, Copy, PartialEq, Eq)]
pub enum SaveRequest {
    Save { auto: bool },
    Load,
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SaveRequest>().add_systems(Update, (keys_and_autosave, save_game, load_game).chain());
    }
}

fn keys_and_autosave(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    time: Res<Time>,
    mode: Res<UiMode>,
    showcase: Option<Res<crate::showcase::Showcase>>,
    mut timer: Local<f32>,
    mut started: Local<bool>,
    mut req: MessageWriter<SaveRequest>,
) {
    if showcase.is_some() {
        return;
    }
    if !*started {
        // Load the last session once the world has been built (the first Update frame).
        *started = true;
        // The main menu's Continue loads the last session; the showcase starts fresh.
        return;
    }
    if binds.just_pressed(&keys, crate::settings::Action::QuickSave) {
        req.write(SaveRequest::Save { auto: false });
    }
    if binds.just_pressed(&keys, crate::settings::Action::QuickLoad) {
        req.write(SaveRequest::Load);
    }
    // Autosave only while alive and playing, never mid-death.
    if *mode == UiMode::Play {
        *timer += time.delta_secs();
        if *timer >= AUTOSAVE_SECS {
            *timer = 0.0;
            req.write(SaveRequest::Save { auto: true });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn save_game(
    mut reqs: MessageReader<SaveRequest>,
    clock: Res<DayClock>,
    player: Query<(&Player, &Transform)>,
    vitals: Res<Vitals>,
    inv: Res<Inventory>,
    spawn: Res<SpawnPoint>,
    mode: Res<UiMode>,
    structures: Query<(&Structure, Option<&LootBox>)>,
    mut notify: MessageWriter<Notify>,
    story: Res<crate::story::Story>,
) {
    let Some(auto) = reqs.read().filter_map(|r| if let SaveRequest::Save { auto } = r { Some(*auto) } else { None }).last() else { return };
    if *mode == UiMode::Dead {
        notify.write(Notify("Can't save while dead".into()));
        return;
    }
    let Ok((p, tr)) = player.single() else { return };
    let file = SaveFile {
        version: VERSION,
        day: clock.day,
        time_of_day: clock.t,
        player: PlayerSave { pos: tr.translation.to_array(), yaw: p.yaw, pitch: p.pitch, health: vitals.health, energy: vitals.energy, hydration: vitals.hydration },
        spawn: spawn.0.to_array(),
        inventory: inv.clone(),
        structures: structures
            .iter()
            .filter(|(s, _)| s.player_built)
            .map(|(s, loot)| StructureSave {
                piece: s.piece,
                pos: s.plan.pos.to_array(),
                yaw: s.plan.yaw,
                depth: s.plan.depth,
                slot: s.slot,
                hp: s.hp,
                storage: loot.filter(|_| s.piece == Piece::Storage).map(|l| l.grid.clone()),
            })
            .collect(),
        tasks: story.save(),
        tracked: story.tracked_id(),
    };
    let result = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())
        .and_then(|text| {
            std::fs::create_dir_all(SAVE_DIR).map_err(|e| e.to_string())?;
            // Write to a temp file first so a crash mid-save can't corrupt the last good save.
            let tmp = format!("{SAVE_FILE}.tmp");
            std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, SAVE_FILE).map_err(|e| e.to_string())
        });
    match result {
        Ok(()) => {
            info!("Saved {} built pieces to {SAVE_FILE}", file.structures.len());
            notify.write(Notify(if auto { "Autosaved".into() } else { "Game saved".into() }));
        }
        Err(e) => {
            error!("Save failed: {e}");
            notify.write(Notify("Save failed (see log)".into()));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn load_game(
    mut commands: Commands,
    mut reqs: MessageReader<SaveRequest>,
    mut clock: ResMut<DayClock>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (mut vitals, mut inv, mut spawn, mut mode): (ResMut<Vitals>, ResMut<Inventory>, ResMut<SpawnPoint>, ResMut<UiMode>),
    structures: Query<(Entity, &Structure)>,
    (ba, wa): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    mut looting: ResMut<crate::Looting>,
    mut notify: MessageWriter<Notify>,
    mut story: ResMut<crate::story::Story>,
) {
    if !reqs.read().any(|r| *r == SaveRequest::Load) {
        return;
    }
    let (Some(ba), Some(wa)) = (ba, wa) else { return };
    let file: SaveFile = match std::fs::read_to_string(SAVE_FILE).map_err(|e| e.to_string()).and_then(|t| ron::from_str(&t).map_err(|e| e.to_string())) {
        Ok(f) => f,
        Err(e) => {
            warn!("Couldn't load {SAVE_FILE}: {e}");
            notify.write(Notify("No save to load".into()));
            return;
        }
    };
    if file.version != VERSION {
        notify.write(Notify(format!("Save is from a different version ({}), not loaded", file.version)));
        return;
    }

    clock.day = file.day;
    clock.t = file.time_of_day;
    if let Ok((mut p, mut tr)) = player.single_mut() {
        tr.translation = Vec3::from_array(file.player.pos);
        p.yaw = file.player.yaw;
        p.pitch = file.player.pitch;
        p.vel = Vec3::ZERO;
    }
    vitals.health = file.player.health.max(1.0);
    vitals.energy = file.player.energy;
    vitals.hydration = file.player.hydration;
    vitals.hurt = 0.0;
    spawn.0 = Vec3::from_array(file.spawn);
    *mode = UiMode::Play;
    looting.0 = None;
    story.load(&file.tasks, file.tracked.as_deref());

    // Item ids must stay unique after loading.
    let mut max_uid = 0;
    let mut note = |g: &Grid| g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.uid));
    note(&file.inventory.pockets);
    for (it, g) in file.inventory.rig.iter().chain(file.inventory.backpack.iter()) {
        max_uid = max_uid.max(it.uid);
        g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.uid));
    }
    for s in &file.structures {
        if let Some(g) = &s.storage {
            g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.uid));
        }
    }
    reserve_uids_above(max_uid);
    *inv = file.inventory;
    inv.dirty = true;

    // Replace whatever you'd built this session with the saved base.
    for (e, s) in &structures {
        if s.player_built {
            destroy(&mut commands, &mut colliders, &mut grid, e, s);
        }
    }
    // Foundations first, so walls and floors find the cell heights they sit on.
    let mut list = file.structures;
    list.sort_by_key(|s| match s.slot {
        Slot::Cell(..) => 0,
        Slot::Edge(..) | Slot::Door(..) => 1,
        Slot::Roof(..) => 2,
        Slot::Free => 3,
    });
    let count = list.len();
    info!("Loading {SAVE_FILE}: day {}, {count} built pieces", clock.day);
    for s in list {
        let plan = Plan { piece: s.piece, pos: Vec3::from_array(s.pos), yaw: s.yaw, depth: s.depth, slot: s.slot };
        let loot = s.storage.map(|grid| LootBox { name: "Storage box".into(), grid, hidden: Vec::new(), search_t: 0.0 });
        let e = spawn_piece(&mut commands, &ba, &wa, &mut colliders, &mut grid, plan, true, loot);
        commands.entity(e).insert(Structure { piece: s.piece, hp: s.hp, slot: s.slot, player_built: true, plan });
    }
    notify.write(Notify(format!("Loaded day {} ({} built pieces)", clock.day, count)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Item, ItemId};

    #[test]
    fn save_file_round_trips() {
        let mut inv = Inventory::starter();
        let pistol = inv.first_of(ItemId::Pistol).unwrap();
        inv.find_mut(pistol).unwrap().loaded = 7;
        let mut storage = Grid::new(6, 5);
        assert!(storage.insert(Item::new(ItemId::Wood, 80)).is_none());
        let file = SaveFile {
            version: VERSION,
            day: 3,
            time_of_day: 0.71,
            player: PlayerSave { pos: [1.0, 2.0, 3.0], yaw: 0.5, pitch: -0.1, health: 64.0, energy: 50.0, hydration: 40.0 },
            spawn: [0.0, 5.0, 4.0],
            inventory: inv.clone(),
            structures: vec![
                StructureSave { piece: Piece::Foundation, pos: [3.0, 1.0, 3.0], yaw: 0.0, depth: 1.2, slot: Slot::Cell(1, 1), hp: 1400.0, storage: None },
                StructureSave { piece: Piece::Storage, pos: [3.5, 1.5, 3.2], yaw: 1.57, depth: 0.0, slot: Slot::Free, hp: 200.0, storage: Some(storage) },
            ],
            tasks: vec![crate::story::TaskSave { id: "hp_m01".into(), status: crate::story::Status::Active, progress: vec![9, 0], start_day: 1 }],
            tracked: Some("hp_m01".into()),
        };
        let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).unwrap();
        let back: SaveFile = ron::from_str(&text).unwrap();
        assert_eq!(back.day, 3);
        assert_eq!(back.structures.len(), 2);
        assert_eq!(back.tasks[0].progress, vec![9, 0]);
        assert_eq!(back.tracked.as_deref(), Some("hp_m01"));
        assert_eq!(back.structures[1].storage.as_ref().unwrap().count(ItemId::Wood), 80);
        assert_eq!(back.inventory.count(ItemId::Ammo9), inv.count(ItemId::Ammo9));
        assert_eq!(back.inventory.hands, Some(pistol));
        assert_eq!(back.inventory.hand_item().unwrap().loaded, 7);
    }
}
