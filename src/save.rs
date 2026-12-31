//! Saving and loading. F5 saves, F9 loads, and the game autosaves every few minutes.
//!
//! What is kept: the time of day, where you are and how you're doing, everything you carry,
//! your respawn point, and every piece you built, with its damage and what's in its storage.
//! What you've looted, felled and picked is noted too, and which camps you've cleared (saves from
//! before the big map start all that fresh).
//!
//! It's all kept on the server and nothing's kept here: your own game (save/solo.rs), and the ones
//! you share (coop.rs). Up to demo build 34 your own was a file, `saves/holdout.ron`.

pub mod solo;

use crate::{
    Notify, UiMode,
    building::{BaseGrid, BuildAssets, Make, Piece, Plan, Slot, Structure, destroy, spawn_made},
    items::{Grid, Inventory, LootBox, reserve_uids_above},
    line::Call,
    physics::Colliders,
    player::{Player, SpawnPoint, Vitals},
    skills::Skills,
    sky::DayClock,
    world::WorldAssets,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Where it was kept before.
const SAVE_FILE: &str = "saves/holdout.ron";
const VERSION: u32 = 1;
const AUTOSAVE_SECS: f32 = 60.0;
const BIGGEST: usize = 2 * 1024 * 1024 - 16;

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
    /// Everything added since demo build 33 (ledger.rs).
    #[serde(default)]
    ledger: crate::ledger::Ledger,
    /// It was saved on the wide map. (See `widen`.)
    #[serde(default)]
    wide: bool,
    /// When it was saved, in milliseconds since 1970, which is also how one save is told from
    /// another (save/solo.rs). 0 if it's from before that was kept.
    #[serde(default)]
    saved: u64,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64)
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

/// Something you built.
#[derive(Serialize, Deserialize)]
pub struct StructureSave {
    pub piece: Piece,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub depth: f32,
    pub slot: Slot,
    pub hp: f32,
    // Added in build 20; older saves are all timber.
    #[serde(default)]
    pub make: Make,
    #[serde(default)]
    pub fill: f32,
    #[serde(default)]
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage: Option<Grid>,
}

impl StructureSave {
    pub fn of(s: &Structure, loot: Option<&LootBox>) -> Self {
        Self {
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
        }
    }

    /// Put it back up.
    pub fn raise(self, commands: &mut Commands, ba: &BuildAssets, wa: &WorldAssets, colliders: &mut Colliders, grid: &mut BaseGrid) -> Entity {
        let s = self;
        let plan = Plan { piece: s.piece, pos: Vec3::from_array(s.pos), yaw: s.yaw, depth: s.depth, slot: s.slot };
        let loot = s.storage.and_then(|g| crate::homestead::stored(s.piece, s.make, Some(g)));
        let e = spawn_made(commands, ba, wa, colliders, grid, plan, s.make, true, loot);
        commands.entity(e).insert(Structure { piece: s.piece, make: s.make, hp: s.hp, fill: s.fill, on: s.on, slot: s.slot, player_built: true, plan });
        e
    }

    /// Foundations first, so walls and floors find the cell heights they sit on.
    pub fn rank(slot: &Slot) -> u8 {
        match slot {
            Slot::Cell(..) => 0,
            Slot::Edge(..) | Slot::Door(..) | Slot::Fence(..) => 1,
            Slot::Roof(..) => 2,
            Slot::Pitch(..) | Slot::Free => 3,
        }
    }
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
    pub level: u32,
}

fn read(path: &str) -> Result<SaveFile, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| ron::from_str::<SaveFile>(&t).map_err(|e| e.to_string()))
}

/// The save, or the one before it if there's something wrong with it.
fn latest(path: &str) -> Result<SaveFile, String> {
    read(path).or_else(|e| {
        if std::path::Path::new(path).exists() {
            warn!("{path} can't be read ({e}), trying the one before it");
        }
        read(&format!("{path}.bak")).map_err(|_| e)
    })
}

/// Away with the file, its spare, and anything half written.
fn clear(path: &str) {
    for end in ["", ".bak", ".tmp"] {
        let at = format!("{path}{end}");
        if std::path::Path::new(&at).exists()
            && let Err(e) = std::fs::remove_file(&at)
        {
            warn!("couldn't clear away {at}: {e}");
        }
    }
}

/// A save, ready to load or to send.
struct Held {
    /// When it was saved. 0 for one that can't be sent as it is.
    saved: u64,
    data: Data,
}

enum Data {
    /// The world and you, as they go to the server.
    Packed(Vec<u8>, Vec<u8>),
    /// As an old build wrote it.
    Old(String),
}

impl Held {
    /// There's no other copy, so it has to be known to read back before it takes the last one's
    /// place.
    fn pack(f: &SaveFile) -> Result<Self, String> {
        let (world, own) = halves(f).ok_or("it won't go into halves")?;
        let (world, own) = (pack(&world), pack(&own));
        // (The server hangs up on anything bigger.)
        if world.len().max(own.len()) >= BIGGEST {
            return Err("it's too big for the server".into());
        }
        solo::read_there(&world, &own).map_err(|e| format!("it wouldn't load again: {e}"))?.ok_or("there's nothing in it")?;
        Ok(Self { saved: f.saved, data: Data::Packed(world, own) })
    }

    /// (`skills` isn't written any more, so what practice there was goes in by name.)
    fn old(f: &SaveFile) -> Result<Self, String> {
        let text = ron::to_string(f).map_err(|e| e.to_string())?;
        let skills = ron::to_string(&f.skills).map_err(|e| e.to_string())?;
        let text = text.strip_suffix(')').map(|t| format!("{t},skills:{skills})")).ok_or("it's not a save")?;
        ron::from_str::<SaveFile>(&text).map_err(|e| e.to_string())?;
        Ok(Self { saved: 0, data: Data::Old(text) })
    }

    fn halves(&self) -> Option<(&Vec<u8>, &Vec<u8>)> {
        if let Data::Packed(w, o) = &self.data { Some((w, o)) } else { None }
    }

    fn open(&self) -> Result<SaveFile, String> {
        match &self.data {
            Data::Packed(w, o) => solo::read_there(w, o)?.ok_or("there's nothing in it".into()),
            Data::Old(t) => ron::from_str(t).map_err(|e| e.to_string()),
        }
    }
}

/// Look at the saved game without loading it.
fn summary(f: SaveFile) -> Summary {
    let mins = (f.time_of_day.rem_euclid(1.0) * 24.0 * 60.0) as u32;
    let hp = f.player.body.as_ref().map_or(f.player.health / 100.0, |b| b.overall() / 100.0);
    Summary {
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
        level: f.level.level(),
        inventory: f.inventory,
    }
}

// --- With friends -------------------------------------------------------------------------------

/// What's yours alone. The rest of a save is the world, which is everybody's.
const OWN: [&str; 12] = ["player", "spawn", "inventory", "tasks", "tracked", "practice", "level", "been", "flags", "slots", "ledger", "wide"];

/// A world shared with friends is kept on the server (line.rs), in two parts: the world, which
/// whoever runs it saves for everybody, and each player's own. (Your own game's in the same two.)
#[derive(Resource, Default)]
pub struct Kept {
    /// Which world, if you're in one.
    world: Option<String>,
    /// What came down the line: the world, and you.
    parts: Option<(Vec<u8>, Vec<u8>)>,
    /// It's been loaded, so what's here is newer than anything that comes after.
    pub begun: bool,
    /// A game's under way, so there's something to save when you go.
    pub playing: bool,
    /// Saves on their way up.
    pub sent: u8,
    /// When the last one went, and whether there's another waiting till the server will have it.
    went: Option<std::time::Instant>,
    later: bool,
    /// The line dropped and it's back: save again, once it's known who runs the world.
    pub back: bool,
    /// What to say once it's there.
    pub say: Option<&'static str>,
    /// Your own game, as it was last saved.
    last: Option<Held>,
    /// You want to be off, but the last save can't be got to the server.
    pub stuck: bool,
    /// You're off, once they've got there: seconds since you said so.
    pub leaving: Option<f32>,
    /// On raids (raid.rs): what you've got is kept there, and nothing of it is saved here.
    pub online: bool,
}

impl Kept {
    /// Whether you're in a shared world and have yet to hear how it stands.
    pub fn waiting(&self) -> bool {
        self.world.is_some() && !self.begun && self.parts.is_none()
    }

    /// Whether there's a save that has yet to get to the server.
    pub fn owed(&self, solo: Option<&solo::Solo>) -> bool {
        self.sent > 0 || self.later || self.playing && !self.online && solo.is_some_and(|s| s.owes(self.last.as_ref()))
    }

    /// Whether it's too soon after the last for the server to take another of a shared world.
    /// (solo.rs keeps count for your own.)
    fn soon(&self) -> bool {
        self.went.is_some_and(|t| t.elapsed().as_secs_f32() < solo::APART + 0.8)
    }

    /// What there is to go back to in your own game.
    pub fn peek(&self) -> Option<Summary> {
        self.last.as_ref()?.open().ok().map(summary)
    }

    /// Save, if there's a game under way, and then out. If it's stuck, out regardless.
    pub fn go(&mut self, req: &mut MessageWriter<SaveRequest>) {
        if self.stuck {
            self.leaving = Some(f32::INFINITY);
        }
        if self.leaving.is_none() {
            if self.playing && !self.online {
                req.write(SaveRequest::Save { auto: true });
            }
            self.leaving = Some(0.0);
        }
    }

    pub fn shared(&self) -> bool {
        self.world.is_some()
    }

    pub fn arrived(&mut self, world: Vec<u8>, own: Vec<u8>) {
        if !self.begun {
            self.parts = Some((world, own));
        }
    }
}

type Part = serde_json::Map<String, serde_json::Value>;

fn pack(part: &Part) -> Vec<u8> {
    use std::io::Write;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
    let done = serde_json::to_vec(part).map_err(|e| e.to_string()).and_then(|t| z.write_all(&t).map_err(|e| e.to_string()));
    if let Err(e) = done {
        error!("couldn't pack a save: {e}");
        return Vec::new();
    }
    z.finish().unwrap_or_default()
}

/// `None` if there's nothing in it, or nothing that makes sense.
fn unpack(data: &[u8]) -> Option<Part> {
    use std::io::Read;
    if data.is_empty() {
        return None;
    }
    let mut text = Vec::new();
    // (A great deal more than any world comes to.)
    flate2::read::ZlibDecoder::new(data).take(64 << 20).read_to_end(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

/// A save in its two parts: the world, and you.
fn halves(f: &SaveFile) -> Option<(Part, Part)> {
    let serde_json::Value::Object(mut all) = serde_json::to_value(f).ok()? else { return None };
    let own: Part = OWN.iter().filter_map(|k| Some((k.to_string(), all.remove(*k)?))).collect();
    Some((all, own))
}

/// The two of them together, with `now` for whatever isn't there yet: a new world, or your first
/// time in it.
fn whole(now: &SaveFile, world: Option<Part>, own: Option<Part>) -> Result<SaveFile, String> {
    let (w, o) = halves(now).ok_or("nothing to go by")?;
    let mut all = world.unwrap_or(w);
    all.extend(own.unwrap_or(o));
    all.insert("wide".into(), true.into());
    serde_json::from_value(all.into()).map_err(|e| e.to_string())
}

#[derive(Message, Clone, Copy, PartialEq, Eq)]
pub enum SaveRequest {
    Save { auto: bool },
    Load,
}

/// Trying the front screens out while the game's being worked on: a game from the folder it's run
/// in, with no server. Never in a build that anyone's given.
pub fn here() -> bool {
    cfg!(debug_assertions) && std::env::var("HOLDOUT_HERE").is_ok()
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Kept { last: here().then(|| latest(SAVE_FILE).ok().and_then(|f| Held::old(&f).ok())).flatten(), world: Call::asked().map(|c| c.world), ..default() });
        // (Not in a shared world, which has a line of its own.)
        if Call::asked().is_none()
            && let Some(solo) = solo::Solo::asked()
        {
            app.insert_resource(solo);
        }
        app.add_message::<SaveRequest>().add_systems(Update, (solo::attend, close, keys_and_autosave, save_game, load_game, leave).chain());
    }
}

/// Whichever way you go, the game's saved first.
fn close(mut asked: MessageReader<bevy::window::WindowCloseRequested>, mut kept: ResMut<Kept>, mut req: MessageWriter<SaveRequest>) {
    if asked.read().next().is_some() {
        kept.go(&mut req);
    }
}

/// Out only once the game's safely on the server. If it can't be got there it says so, and it's up
/// to you whether to wait.
fn leave(mut kept: ResMut<Kept>, solo: Option<Res<solo::Solo>>, time: Res<Time<Real>>, (mut menu, mut mode): (ResMut<crate::menu::Menu>, ResMut<UiMode>), mut exit: MessageWriter<bevy::app::AppExit>) {
    let owed = kept.owed(solo.as_deref());
    // (They thought better of it.)
    if kept.stuck && menu.screen == crate::menu::Screen::None {
        (kept.stuck, kept.leaving) = (false, None);
        return;
    }
    let Some(t) = &mut kept.leaving else { return };
    *t += time.delta_secs();
    let t = *t;
    if t > 0.3 && !owed || t.is_infinite() {
        exit.write(bevy::app::AppExit::Success);
    } else if t > 10.0 && !kept.stuck {
        kept.stuck = true;
        *mode = UiMode::Menu;
        menu.go(crate::menu::Screen::Paused);
    }
}

fn keys_and_autosave(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    time: Res<Time>,
    mode: Res<UiMode>,
    showcase: Option<Res<crate::showcase::Showcase>>,
    mut kept: ResMut<Kept>,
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
    if kept.online {
        return;
    }
    // Straight into play with no menu to do it (HOLDOUT_SKIP_MENU).
    if kept.shared() && !kept.begun && !kept.waiting() && *mode == UiMode::Play {
        req.write(SaveRequest::Load);
    }
    if binds.just_pressed(&keys, crate::settings::Action::QuickSave) {
        req.write(SaveRequest::Save { auto: false });
    }
    // (There's no going back in a world that others are in.)
    if binds.just_pressed(&keys, crate::settings::Action::QuickLoad) && !kept.shared() {
        req.write(SaveRequest::Load);
    }
    if std::mem::take(&mut kept.back) {
        (kept.sent, kept.went) = (0, None);
        req.write(SaveRequest::Save { auto: true });
    }
    if kept.later && !kept.soon() {
        req.write(SaveRequest::Save { auto: true });
    }
    // Autosave only while alive and playing, never mid-death.
    if *mode == UiMode::Play {
        if !kept.playing {
            kept.playing = true;
        }
        *timer += time.delta_secs();
        if *timer >= AUTOSAVE_SECS {
            *timer = 0.0;
            if !crate::monkey::by_rote() {
                req.write(SaveRequest::Save { auto: true });
            }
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
    (bags, ties, ledger): (crate::drops::Bags, Res<crate::factions::Ties>, Res<crate::ledger::Ledger>),
    (mut kept, line, friends, solo): (ResMut<Kept>, Option<Res<crate::line::Line>>, Res<crate::coop::Friends>, Option<Res<solo::Solo>>),
) {
    let Some(auto) = reqs.read().filter_map(|r| if let SaveRequest::Save { auto } = r { Some(*auto) } else { None }).last() else { return };
    if kept.online {
        return;
    }
    kept.later = false;
    if *mode == UiMode::Dead {
        notify.write(Notify("Can't save while dead".into()));
        return;
    }
    if kept.shared() && kept.soon() {
        kept.later = true;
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
            .map(|(s, loot)| StructureSave::of(s, loot))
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
        ledger: ledger.clone(),
        wide: true,
        saved: now(),
    };
    let held = match Held::pack(&file) {
        Ok(h) => h,
        Err(e) => {
            error!("Save failed: {e}");
            notify.write(Notify(format!("NOT SAVED: {e}")));
            return;
        }
    };
    let waits = kept.sent > 0;
    kept.say = Some(if auto { "Autosaved" } else { "Game saved" });
    let sent = if kept.shared() {
        let (true, Some(line), Some((world, own))) = (kept.begun, line, held.halves()) else { return };
        if friends.yours() {
            line.say(crate::line::Say::World(world.clone()));
            kept.sent += 1;
        }
        line.say(crate::line::Say::Own(own.clone()));
        kept.sent += 1;
        kept.went = Some(std::time::Instant::now());
        !waits
    } else {
        // (With no server at all, which is only ever for trying things out, it's kept in mind.)
        let sent = solo.is_none_or(|s| *s.standing() == solo::Standing::There);
        kept.last = Some(held);
        sent
    };
    info!("Saved {} built pieces", file.structures.len());
    if !sent {
        notify.write(Notify("NOT SAVED YET. Can't reach the server. It's still trying".into()));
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
    (mut garage, terrain, bags, mut ties, mut kept, mut ledger): (crate::drive::Garage, Res<crate::terrain::Terrain>, crate::drops::Bags, ResMut<crate::factions::Ties>, ResMut<Kept>, ResMut<crate::ledger::Ledger>),
) {
    if !reqs.read().any(|r| *r == SaveRequest::Load) {
        return;
    }
    let (Some(ba), Some(wa)) = (ba, wa) else { return };
    let found = if kept.shared() {
        kept.begun = kept.parts.is_some();
        let Ok((p, tr)) = player.single() else { return };
        let now = SaveFile {
            version: VERSION,
            day: clock.day,
            time_of_day: clock.t,
            player: PlayerSave { pos: tr.translation.to_array(), yaw: p.yaw, pitch: p.pitch, health: vitals.health, energy: vitals.energy, hydration: vitals.hydration, body: Some(body.clone()) },
            spawn: spawn.0.to_array(),
            inventory: inv.clone(),
            structures: Vec::new(),
            tasks: story.save(),
            tracked: story.tracked_id(),
            skills: [0.0; 8],
            practice: skills.to_save(),
            level: level.clone(),
            been: Vec::new(),
            flags: Vec::new(),
            slots: Some(quick.0),
            looted: Vec::new(),
            taken: Vec::new(),
            empty: Vec::new(),
            trucks: Vec::new(),
            dropped: Vec::new(),
            ties: None,
            ledger: ledger.clone(),
            wide: true,
            saved: 0,
        };
        match kept.parts.take() {
            Some((world, own)) => whole(&now, unpack(&world), unpack(&own)),
            None => Err("it hasn't come from the server".into()),
        }
    } else {
        kept.last.as_ref().ok_or("there isn't one".into()).and_then(Held::open)
    };
    let mut file: SaveFile = match found {
        Ok(f) => f,
        Err(e) => {
            warn!("Couldn't load: {e}");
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
    *ledger = std::mem::take(&mut file.ledger);
    ledger.again = true;
    if let Some(w) = &kept.world {
        // Everyone in a shared world has to find the same things, whoever got there first.
        ledger.luck = w.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    }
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
    file.ledger.pinned.iter().for_each(|p| max_uid = max_uid.max(p.item.top_uid()));
    for s in &file.structures {
        if let Some(g) = &s.storage {
            g.items.iter().for_each(|p| max_uid = max_uid.max(p.item.top_uid()));
        }
    }
    reserve_uids_above(max_uid);
    *inv = file.inventory;
    inv.settle();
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
    let mut list = file.structures;
    list.sort_by_key(|s| StructureSave::rank(&s.slot));
    let count = list.len();
    info!("Loading day {}, {count} built pieces", clock.day);
    for s in list {
        s.raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
    }
    if kept.shared() {
        notify.write(Notify(format!("Day {}. Everything here is saved on the server as you go.", clock.day)));
    } else {
        notify.write(Notify(format!("Loaded day {} ({} built pieces)", clock.day, count)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{building::CELL, items::{Item, ItemId}};

    /// The file from before, if it's been cut short: the one before it will do.
    #[test]
    fn a_spoilt_save_falls_back_to_the_last() {
        let dir = std::env::temp_dir().join(format!("redmarch-saves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("holdout.ron").to_string_lossy().into_owned();
        let text = r#"(version: 1, day: 4, time_of_day: 0.5, player: (pos: (1.0, 2.0, 3.0), yaw: 0.5, pitch: 0.0, health: 64.0, energy: 50.0, hydration: 40.0),
            spawn: (0.0, 5.0, 4.0), inventory: (pockets: (w: 4, h: 1, items: []), rig: None, backpack: None, hands: None), structures: [], tasks: [], tracked: None)"#;
        std::fs::write(format!("{path}.bak"), text).unwrap();
        std::fs::write(&path, "(version: 1, day: 6, time_").unwrap();
        assert_eq!(latest(&path).unwrap().day, 4);
        clear(&path);
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// There's only the one copy, so one that wouldn't load again never takes its place.
    #[test]
    fn a_save_that_wouldnt_load_is_turned_down() {
        let text = r#"(version: 1, day: 4, time_of_day: 0.5, player: (pos: (1.0, 2.0, 3.0), yaw: 0.5, pitch: 0.0, health: 64.0, energy: 50.0, hydration: 40.0),
            spawn: (0.0, 5.0, 4.0), inventory: (pockets: (w: 4, h: 1, items: []), rig: None, backpack: None, hands: None), structures: [], tasks: [], tracked: None,
            skills: (12.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0))"#;
        let mut f: SaveFile = ron::from_str(text).unwrap();
        assert_eq!(Held::pack(&f).unwrap().open().unwrap().day, 4);
        assert_eq!(Held::old(&f).unwrap().open().unwrap().skills[0], 12.0);
        f.player.yaw = f32::NAN;
        assert!(Held::pack(&f).is_err());
    }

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
            ledger: crate::ledger::Ledger::default(),
            wide: true,
            saved: 0,
        };
        let text = ron::ser::to_string_pretty(&file, ron::ser::PrettyConfig::default()).unwrap();
        let back: SaveFile = ron::from_str(&text).unwrap();
        // In two halves by way of the server, and somebody else's first time in the same world.
        let (world, own) = halves(&file).unwrap();
        let there = |p: &Part| unpack(&pack(p));
        let mine = whole(&back, there(&world), there(&own)).unwrap();
        assert_eq!(ron::to_string(&mine).unwrap(), ron::to_string(&file).unwrap());
        let new = SaveFile { player: PlayerSave { pos: [9.0; 3], yaw: 0.0, pitch: 0.0, health: 100.0, energy: 90.0, hydration: 90.0, body: None }, tasks: Vec::new(), structures: Vec::new(), day: 1, ..ron::from_str(&text).unwrap() };
        let theirs = whole(&new, there(&world), unpack(&[])).unwrap();
        assert_eq!((theirs.day, theirs.structures.len(), theirs.tasks.len(), theirs.player.pos), (3, 2, 0, [9.0; 3]));
        assert!(!world.contains_key("inventory") && !own.contains_key("structures"));
        assert!(unpack(b"not one of ours").is_none());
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
