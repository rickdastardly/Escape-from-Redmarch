//! Saving and loading. F5 saves, F9 loads, and the game autosaves every few minutes.
//! On start the last save is loaded automatically (set `HOLDOUT_NEW=1` for a fresh world).
//!
//! What is kept: the time of day, where you are and how you're doing, everything you carry,
//! your respawn point, and every piece you built, with its damage and what's in its storage.
//! What you've looted, felled and picked is noted too, and which camps you've cleared (saves from
//! before the big map start all that fresh).
//!
//! The file is human-readable RON at `saves/holdout.ron`, next to where the game was started.

use crate::{
    Notify, UiMode,
    building::{BaseGrid, BuildAssets, Make, Piece, Plan, Slot, Structure, destroy, spawn_made},
    items::{Grid, Inventory, LootBox, reserve_uids_above},
    physics::Colliders,
    player::{Player, SpawnPoint, Vitals},
    skills::Skills,
    sky::DayClock,
    world::WorldAssets,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const SAVE_DIR: &str = "saves";
pub const SAVE_FILE: &str = "saves/holdout.ron";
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
    /// Practice in the first eight skills, from demo build 25 and before.
    #[serde(default, skip_serializing)]
    skills: [f32; 8],
    /// Practice in each skill, by name.
    #[serde(default)]
    practice: std::collections::BTreeMap<String, f32>,
    #[serde(default)]
    level: crate::level::Level,
    /// Places found (deeds.rs).
    #[serde(default)]
    been: Vec<usize>,
    /// Places you've marked on the map.
    #[serde(default)]
    flags: Vec<Vec2>,
    #[serde(default)]
    slots: Option<[Option<crate::items::ItemId>; 5]>,
    /// Cupboards you've been in (town.rs), what you've felled and picked, with seconds until it's
    /// back (land.rs), and the camps with nobody left in them (homes.rs).
    #[serde(default)]
    looted: Vec<(crate::mason::Stocked, crate::town::Rummaged)>,
    #[serde(default)]
    taken: Vec<(crate::land::Planted, f32)>,
    #[serde(default)]
    empty: Vec<(u16, f32)>,
    /// The pickups you've driven or left things in (drive.rs).
    #[serde(default)]
    trucks: Vec<crate::drive::TruckSave>,
    /// What's lying about, your gear where you were killed included (drops.rs).
    #[serde(default)]
    dropped: Vec<crate::drops::BagSave>,
    /// Who thinks what of you, what you hold and who's with you (factions.rs).
    #[serde(default)]
    ties: Option<crate::factions::Ties>,
    /// It was saved on the wide map. (See `widen`.)
    #[serde(default)]
    wide: bool,
}

/// The map was made wider in demo build 30, and everything outside Hollow Pines went further out.
/// What a save from before says about anywhere out there goes with it: you, your bases, your
/// trucks and whatever you left lying about.
fn widen(f: &mut SaveFile, ground: impl Fn(Vec2) -> f32) {
    use crate::{building::CELL, region::moved};
    if std::mem::replace(&mut f.wide, true) {
        return;
    }
    // In whole cells, so what's built still fits together.
    let went = |p: Vec2| ((moved(p) - p) / CELL).round();
    let mut bases: Vec<(IVec2, f32)> = Vec::new();
    // A base sits as high over the ground in its new place as it did, going by its lowest piece.
    for s in &f.structures {
        let cells = went(Vec2::new(s.pos[0], s.pos[2]));
        if cells == Vec2::ZERO {
            continue;
        }
        let at = Vec2::new(s.pos[0], s.pos[2]) + cells * CELL;
        let up = ground(at) + 0.25 - s.pos[1];
        match bases.iter_mut().find(|b| b.0 == cells.as_ivec2()) {
            Some(b) => b.1 = b.1.max(up),
            None => bases.push((cells.as_ivec2(), up)),
        }
    }
    let shift = |p: &mut [f32; 3]| {
        let cells = went(Vec2::new(p[0], p[2]));
        if cells != Vec2::ZERO {
            p[0] += cells.x * CELL;
            p[2] += cells.y * CELL;
            // On your floor if you've one there, or on the ground.
            let up = bases.iter().find(|b| b.0 == cells.as_ivec2()).map_or(f32::MIN, |b| p[1] + b.1);
            p[1] = up.max(ground(Vec2::new(p[0], p[2])) + 0.1);
        }
    };
    shift(&mut f.player.pos);
    shift(&mut f.spawn);
    for s in &mut f.structures {
        let cells = went(Vec2::new(s.pos[0], s.pos[2])).as_ivec2();
        let Some(base) = bases.iter().find(|b| b.0 == cells) else { continue };
        s.pos = [s.pos[0] + cells.x as f32 * CELL, s.pos[1] + base.1, s.pos[2] + cells.y as f32 * CELL];
        match &mut s.slot {
            Slot::Cell(i, j) | Slot::Edge(i, j, _) | Slot::Roof(i, j) | Slot::Pitch(i, j) | Slot::Door(i, j, _) | Slot::Fence(i, j, _) => {
                *i += cells.x;
                *j += cells.y;
            }
            Slot::Free => {}
        }
    }
    let flat = |p: &mut Vec2| *p += went(*p) * CELL;
    f.flags.iter_mut().for_each(flat);
    f.trucks.iter_mut().for_each(|t| flat(&mut t.at));
    for at in f.dropped.iter_mut().map(|b| &mut b.at).chain(f.ties.iter_mut().flat_map(|t| t.folk.values_mut().filter_map(|b| b.waits.as_mut()))) {
        let mut p = at.to_array();
        shift(&mut p);
        *at = Vec3::from_array(p);
    }
    // Trees and camps are numbered by where they are.
    f.taken.clear();
    f.empty.clear();
}

#[derive(Serialize, Deserialize)]
struct PlayerSave {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    health: f32,
    energy: f32,
    hydration: f32,
    /// Wounds and all (older saves have only `health`).
    #[serde(default)]
    body: Option<crate::health::Body>,
}

#[derive(Serialize, Deserialize)]
struct StructureSave {
    piece: Piece,
    pos: [f32; 3],
    yaw: f32,
    depth: f32,
    slot: Slot,
    hp: f32,
    // Added in build 20; older saves are all timber.
    #[serde(default)]
    make: Make,
    #[serde(default)]
    fill: f32,
    #[serde(default)]
    on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    storage: Option<Grid>,
}

/// What the main menu shows of the last game.
pub struct Summary {
    pub day: u32,
    pub time: (u32, u32),
    pub at: Vec2,
    /// Hydration, energy and health, 0 to 1.
    pub health: f32,
    pub energy: f32,
    pub hydration: f32,
    pub inventory: Inventory,
    pub built: usize,
    pub tasks_done: usize,
}

/// Look at the saved game without loading it.
pub fn peek() -> Option<Summary> {
    let f: SaveFile = ron::from_str(&std::fs::read_to_string(SAVE_FILE).ok()?).ok()?;
    let mins = (f.time_of_day.rem_euclid(1.0) * 24.0 * 60.0) as u32;
    let hp = f.player.body.as_ref().map_or(f.player.health / 100.0, |b| b.overall() / 100.0);
    Some(Summary {
        day: f.day,
        time: (mins / 60, mins % 60),
        at: {
            let at = Vec2::new(f.player.pos[0], f.player.pos[2]);
            if f.wide { at } else { crate::region::moved(at) }
        },
        health: hp.clamp(0.0, 1.0),
        energy: f.player.energy / 100.0,
        hydration: f.player.hydration / 100.0,
        built: f.structures.len(),
        tasks_done: f.tasks.iter().filter(|t| t.status == crate::story::Status::Done).count(),
        inventory: f.inventory,
    })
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
    (vitals, body): (Res<Vitals>, Res<crate::health::Body>),
    inv: Res<Inventory>,
    spawn: Res<SpawnPoint>,
    mode: Res<UiMode>,
    structures: Query<(&Structure, Option<&LootBox>)>,
    mut notify: MessageWriter<Notify>,
    (story, skills, level, been, quick, flags): (Res<crate::story::Story>, Res<Skills>, Res<crate::level::Level>, Res<crate::deeds::Been>, Res<crate::quick::Quick>, Res<crate::minimap::Flags>),
    (shelves, land, homes, time, garage): (crate::town::Shelves, Option<Res<crate::land::Land>>, Res<crate::homes::Homes>, Res<Time>, crate::drive::Garage),
    (bags, ties): (crate::drops::Bags, Res<crate::factions::Ties>),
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
        player: PlayerSave { pos: tr.translation.to_array(), yaw: p.yaw, pitch: p.pitch, health: vitals.health, energy: vitals.energy, hydration: vitals.hydration, body: Some(body.clone()) },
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
                make: s.make,
                fill: s.fill,
                on: s.on,
                storage: loot.filter(|_| crate::homestead::storage(s.piece).is_some()).map(|l| l.grid.clone()),
            })
            .collect(),
        tasks: story.save(),
        tracked: story.tracked_id(),
        skills: [0.0; 8],
        practice: skills.to_save(),
        level: level.clone(),
        been: been.0.iter().copied().collect(),
        flags: flags.0.clone(),
        slots: Some(quick.0),
        looted: shelves.save(clock.now()),
        taken: land.map_or_else(Vec::new, |l| l.save(time.elapsed_secs())),
        empty: homes.save(clock.now()),
        trucks: garage.save(),
        dropped: bags.save(),
        ties: Some(ties.clone()),
        wide: true,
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
    (mut vitals, mut body, mut inv, mut spawn, mut mode): (ResMut<Vitals>, ResMut<crate::health::Body>, ResMut<Inventory>, ResMut<SpawnPoint>, ResMut<UiMode>),
    structures: Query<(Entity, &Structure)>,
    (ba, wa): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    mut looting: ResMut<crate::Looting>,
    mut notify: MessageWriter<Notify>,
    (mut story, mut skills, mut level, mut been, mut quick, mut flags): (ResMut<crate::story::Story>, ResMut<Skills>, ResMut<crate::level::Level>, ResMut<crate::deeds::Been>, ResMut<crate::quick::Quick>, ResMut<crate::minimap::Flags>),
    (mut shelves, land, mut homes, mut director, scavs, time): (crate::town::Shelves, Option<ResMut<crate::land::Land>>, ResMut<crate::homes::Homes>, ResMut<crate::ai::Director>, Query<Entity, With<crate::ai::Scav>>, Res<Time>),
    (mut garage, terrain, bags, mut ties): (crate::drive::Garage, Res<crate::terrain::Terrain>, crate::drops::Bags, ResMut<crate::factions::Ties>),
) {
    if !reqs.read().any(|r| *r == SaveRequest::Load) {
        return;
    }
    let (Some(ba), Some(wa)) = (ba, wa) else { return };
    let mut file: SaveFile = match std::fs::read_to_string(SAVE_FILE).map_err(|e| e.to_string()).and_then(|t| ron::from_str(&t).map_err(|e| e.to_string())) {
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

    widen(&mut file, |p| terrain.height(p.x, p.y));
    clock.day = file.day;
    clock.t = file.time_of_day;
    if let Ok((mut p, mut tr)) = player.single_mut() {
        tr.translation = Vec3::from_array(file.player.pos);
        p.yaw = file.player.yaw;
        p.pitch = file.player.pitch;
        p.vel = Vec3::ZERO;
    }
    *body = file.player.body.clone().filter(|b| !b.dead()).unwrap_or_else(|| {
        let mut b = crate::health::Body::default();
        b.set_overall(file.player.health.max(5.0));
        b
    });
    vitals.health = body.overall();
    vitals.energy = file.player.energy;
    vitals.hydration = file.player.hydration;
    vitals.hurt = 0.0;
    spawn.0 = Vec3::from_array(file.spawn);
    *mode = UiMode::Play;
    looting.0 = None;
    story.load(&file.tasks, file.tracked.as_deref());
    let old = file.practice.is_empty() && file.level == crate::level::Level::default();
    *skills = if file.practice.is_empty() { Skills::from_eight(file.skills) } else { Skills::from_save(&file.practice) };
    *level = file.level.clone();
    been.0 = file.been.iter().copied().collect();
    flags.0.clone_from(&file.flags);
    *ties = file.ties.clone().unwrap_or_default();
    ties.settle();
    if let Some(q) = file.slots {
        quick.0 = q;
    }

    // Item ids must stay unique after loading.
    let mut max_uid = 0;
    let mut note = |g: &Grid| g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.top_uid()));
    note(&file.inventory.pockets);
    note(&file.inventory.pouch);
    file.inventory.slots.iter().flatten().for_each(|it| max_uid = max_uid.max(it.uid));
    for (it, g) in file.inventory.rig.iter().chain(file.inventory.backpack.iter()) {
        max_uid = max_uid.max(it.uid);
        g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.top_uid()));
    }
    file.dropped.iter().flat_map(|b| b.items()).for_each(|i| max_uid = max_uid.max(i.top_uid()));
    file.trucks.iter().flat_map(|t| t.items()).for_each(|i| max_uid = max_uid.max(i.top_uid()));
    file.looted.iter().flat_map(|(_, r)| &r.items).for_each(|i| max_uid = max_uid.max(i.top_uid()));
    for s in &file.structures {
        if let Some(g) = &s.storage {
            g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.top_uid()));
        }
    }
    reserve_uids_above(max_uid);
    *inv = file.inventory;
    // The prison pocket was smaller before demo build 30.
    (inv.pouch.w, inv.pouch.h) = (inv.pouch.w.max(3), inv.pouch.h.max(3));
    // From before there were magazines to carry: one spare for each gun, already loaded.
    if old {
        let guns: Vec<_> = inv.slots.iter().flatten().map(|i| i.id).collect();
        for m in guns.into_iter().filter_map(crate::mags::factory) {
            let _ = inv.stow(crate::items::Item::loaded(m, crate::mags::holds(m).unwrap_or(0)));
        }
    }
    inv.dirty = true;

    // Whoever was about was in the other game.
    for e in &scavs {
        commands.entity(e).despawn();
    }
    director.start_again(file.day);
    homes.load(&file.empty);
    shelves.load(file.looted);
    if let Some(mut l) = land {
        l.load(file.taken, time.elapsed_secs());
    }

    bags.load(file.dropped, &mut commands);
    garage.load(&file.trucks, &terrain, &mut colliders);
    // Saved at the wheel: you start again beside it.
    if let (Some(at), Ok((_, mut tr))) = (crate::drive::beside(&file.trucks, Vec3::from_array(file.player.pos), &terrain, &colliders), player.single_mut()) {
        tr.translation = at;
    }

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
        Slot::Edge(..) | Slot::Door(..) | Slot::Fence(..) => 1,
        Slot::Roof(..) => 2,
        Slot::Pitch(..) | Slot::Free => 3,
    });
    let count = list.len();
    info!("Loading {SAVE_FILE}: day {}, {count} built pieces", clock.day);
    for s in list {
        let plan = Plan { piece: s.piece, pos: Vec3::from_array(s.pos), yaw: s.yaw, depth: s.depth, slot: s.slot };
        let loot = s.storage.and_then(|g| crate::homestead::stored(s.piece, Some(g)));
        let e = spawn_made(&mut commands, &ba, &wa, &mut colliders, &mut grid, plan, s.make, true, loot);
        commands.entity(e).insert(Structure { piece: s.piece, make: s.make, hp: s.hp, fill: s.fill, on: s.on, slot: s.slot, player_built: true, plan });
    }
    notify.write(Notify(format!("Loaded day {} ({} built pieces)", clock.day, count)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{building::CELL, items::{Item, ItemId}};

    /// A save as demo build 18.1 wrote it: no wounds, wear, gun parts or skills.
    #[test]
    fn saves_from_build_18_still_load() {
        let old = r#"(
            version: 1, day: 4, time_of_day: 0.5,
            player: (pos: (1.0, 2.0, 3.0), yaw: 0.5, pitch: 0.0, health: 64.0, energy: 50.0, hydration: 40.0),
            spawn: (0.0, 5.0, 4.0),
            inventory: (
                pockets: (w: 4, h: 1, items: [(item: (uid: 9, id: Bandage, count: 2, rot: false, loaded: 0), x: 0, y: 0)]),
                rig: None,
                backpack: Some(((uid: 3, id: HikingPack, count: 1, rot: false, loaded: 0), (w: 5, h: 5, items: []))),
                slots: (Some((uid: 7, id: Ak74m, count: 1, rot: false, loaded: 22)), None, None, None, None),
                hands: Some(7),
            ),
            structures: [(piece: Foundation, pos: (3.0, 1.0, 3.0), yaw: 0.0, depth: 1.2, slot: Cell(1, 1), hp: 1400.0)],
            tasks: [], tracked: None,
        )"#;
        let f: SaveFile = ron::from_str(old).unwrap();
        let gun = f.inventory.slots[0].clone().unwrap();
        assert_eq!((gun.id, gun.loaded, gun.mods.len()), (ItemId::Ak74m, 22, 0));
        assert!(gun.condition > 0.5, "an old gun isn't scrap: {}", gun.condition);
        assert!(f.player.body.is_none() && f.skills == [0.0; 8]);
        assert_eq!(f.structures.len(), 1);
    }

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
            player: PlayerSave { pos: [1.0, 2.0, 3.0], yaw: 0.5, pitch: -0.1, health: 64.0, energy: 50.0, hydration: 40.0, body: None },
            spawn: [0.0, 5.0, 4.0],
            inventory: inv.clone(),
            structures: vec![
                StructureSave { piece: Piece::Foundation, pos: [3.0, 1.0, 3.0], yaw: 0.0, depth: 1.2, slot: Slot::Cell(1, 1), hp: 1400.0, make: Make::Wood, fill: 0.0, on: false, storage: None },
                StructureSave { piece: Piece::Storage, pos: [3.5, 1.5, 3.2], yaw: 1.57, depth: 0.0, slot: Slot::Free, hp: 200.0, make: Make::Wood, fill: 0.0, on: false, storage: Some(storage) },
            ],
            tasks: vec![crate::story::TaskSave { id: "hp_m01".into(), status: crate::story::Status::Active, progress: vec![9, 0], start_day: 1 }],
            tracked: Some("hp_m01".into()),
            skills: [0.0; 8],
            practice: Skills::from_eight([12.0, 0.0, 3.5, 0.0, 0.0, 8.0, 0.0, 0.0]).to_save(),
            level: crate::level::Level { xp: 1234, ..default() },
            been: vec![0, 2],
            flags: vec![Vec2::new(4.0, -60.5)],
            slots: None,
            looted: vec![(crate::mason::Stocked { site: 11 << 32 | 40, nth: 3 }, crate::town::Rummaged { day: 3.2, unlocked: true, items: vec![Item::new(ItemId::Bandage, 1)], hidden: vec![0] })],
            taken: Vec::new(),
            empty: vec![(4, 3.9)],
            trucks: Vec::new(),
            dropped: Vec::new(),
            ties: None,
            wide: true,
        };
        let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).unwrap();
        let back: SaveFile = ron::from_str(&text).unwrap();
        assert_eq!(back.day, 3);
        assert_eq!(back.structures.len(), 2);
        assert_eq!((back.looted[0].0.nth, back.looted[0].1.items.len(), back.empty[0]), (3, 1, (4, 3.9)));
        assert_eq!(back.tasks[0].progress, vec![9, 0]);
        assert_eq!(back.tracked.as_deref(), Some("hp_m01"));
        assert_eq!((Skills::from_save(&back.practice).0[0], back.practice.len(), back.level.xp, back.been.as_slice()), (12.0, 3, 1234, &[0, 2][..]));
        assert_eq!(back.flags, vec![Vec2::new(4.0, -60.5)]);
        assert_eq!(back.structures[1].storage.as_ref().unwrap().count(ItemId::Wood), 80);
        assert_eq!(back.inventory.count(ItemId::Ammo9), inv.count(ItemId::Ammo9));
        assert_eq!(back.inventory.hands, Some(pistol));
        assert_eq!(back.inventory.hand_item().unwrap().loaded, 7);
    }

    /// A base outside Hollow Pines goes out with its city, all in one piece, and the player in it.
    #[test]
    fn a_base_from_before_the_wide_map_moves_with_its_city() {
        let old = r#"(
            version: 1, day: 4, time_of_day: 0.5,
            player: (pos: (-2700.0, 21.0, 900.0), yaw: 0.5, pitch: 0.0, health: 64.0, energy: 50.0, hydration: 40.0),
            spawn: (0.0, 5.0, 4.0),
            inventory: (pockets: (w: 4, h: 1, items: []), rig: None, backpack: None, slots: (None, None, None, None, None), hands: None),
            structures: [
                (piece: Foundation, pos: (-2700.0, 20.0, 900.0), yaw: 0.0, depth: 1.2, slot: Cell(-900, 300), hp: 1400.0),
                (piece: Foundation, pos: (3.0, 1.0, 3.0), yaw: 0.0, depth: 1.2, slot: Cell(1, 1), hp: 1400.0),
            ],
            flags: [(-2700.0, 900.0), (10.0, 10.0)], tasks: [], tracked: None,
        )"#;
        let mut f: SaveFile = ron::from_str(old).unwrap();
        widen(&mut f, |_| 50.0);
        let (away, home) = (&f.structures[0], &f.structures[1]);
        let to = crate::region::moved(Vec2::new(-2700.0, 900.0));
        assert!(Vec2::new(away.pos[0], away.pos[2]).distance(to) < 2.2 && away.pos[1] == 50.25, "{:?}", away.pos);
        assert!(matches!(away.slot, Slot::Cell(i, j) if (i as f32 * CELL, j as f32 * CELL) == (away.pos[0], away.pos[2])));
        assert_eq!(f.player.pos, [away.pos[0], 51.25, away.pos[2]]);
        assert_eq!((home.pos, f.spawn, f.flags[1]), ([3.0, 1.0, 3.0], [0.0, 5.0, 4.0], Vec2::splat(10.0)));
        // Only the once.
        let was = f.player.pos;
        widen(&mut f, |_| 0.0);
        assert_eq!(f.player.pos, was);
    }
}
