//! `HOLDOUT_MONKEY=<seed>[,<minutes of game time>]` plays the game by hitting keys at random, with
//! no window and nothing drawn, many times faster than real time. It's looking for crashes, and
//! for anything that piles up. It writes how things stand to the log as it goes.
//!
//! Run it on a copy of the game's folder: it saves, builds and dies like any player.

use crate::{UiMode, items::{Inventory, Item, ItemId}, physics::Colliders, player::Player, settings::{Action, Binds, NONE}, sky::DayClock, terrain::Terrain};
use bevy::{
    app::{PluginGroupBuilder, ScheduleRunnerPlugin},
    input::{ButtonState, keyboard::{Key, KeyboardInput}, mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel}},
    prelude::*,
    render::{RenderPlugin, settings::WgpuSettings},
    time::TimeUpdateStrategy,
    window::{CursorMoved, PrimaryWindow, WindowEvent},
    winit::WinitPlugin,
};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use std::time::Duration;

/// Game time between frames: slow enough to be a hard case for anything that steps.
pub(crate) const STEP: f32 = 1.0 / 30.0;

fn asked() -> Option<(u64, f32)> {
    let v = std::env::var("HOLDOUT_MONKEY").ok()?;
    let (seed, mins) = v.split_once(',').unwrap_or((&v, "30"));
    Some((seed.parse().ok()?, mins.parse().ok()?))
}

/// Going round the tasks instead, or for a walk or a drive (dry_run.rs): which, and what to it.
fn dry() -> Option<(String, String)> {
    let v = std::env::var("HOLDOUT_MONKEY").ok()?;
    let (a, only) = v.split_once(',').unwrap_or((&v, ""));
    matches!(a, "tasks" | "walk" | "drive" | "drops" | "duo" | "beds" | "build" | "raid").then(|| (a.to_string(), only.to_string()))
}

/// Whether this is the server for online raids: a build of its own, unless it's been told to play.
pub fn serving() -> bool {
    cfg!(feature = "referee") && dry().is_none() && asked().is_none()
}

/// Whether it's one of the set rounds, which do their own saving.
pub fn by_rote() -> bool {
    dry().is_some() || serving()
}

/// Whether the game is playing itself, with nothing drawn (unless it's to be looked at: HOLDOUT_DRAWN).
pub fn blind() -> bool {
    asked().is_some() || dry().is_some_and(|d| d.1 != "see" && std::env::var_os("HOLDOUT_DRAWN").is_none()) || serving()
}

/// The plugins, without a window or a graphics card if this is a monkey's run.
pub fn quiet(p: PluginGroupBuilder) -> PluginGroupBuilder {
    if !blind() {
        return p;
    }
    p.disable::<WinitPlugin>().set(RenderPlugin { render_creation: WgpuSettings { backends: None, ..default() }.into(), ..default() })
}

pub struct MonkeyPlugin;

impl Plugin for MonkeyPlugin {
    fn build(&self, app: &mut App) {
        let (run, dry) = (asked(), dry());
        if !blind() {
            if (crate::raid::OPEN || crate::raid::owner()) && let Some((_, how)) = dry.filter(|d| d.0 == "raid") {
                crate::raid::trial(app, &how);
            }
            return;
        }
        // (The server's one goes by the clock on the wall, and so does somebody playing on it.)
        if (run.is_some() || dry.is_some()) && dry.as_ref().is_none_or(|d| d.0 != "raid") {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(STEP)));
        }
        app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
            // What the player's card would say it can read.
            .insert_resource(bevy::image::CompressedImageFormatSupport(bevy::image::CompressedImageFormats::BC))
            .add_systems(Last, forget_pictures);
        match &dry {
            Some((how, only)) if how == "tasks" => crate::dry_run::plugin(app, only),
            Some((how, secs)) if how == "drive" => {
                // drive,<seconds each>/<the first pickup>
                let (secs, first) = secs.split_once('/').unwrap_or((secs, "0"));
                crate::dry_run::drive(app, secs.parse().unwrap_or(40.0), first.parse().unwrap_or(0))
            },
            Some((how, part)) if how == "duo" => crate::coop::trial(app, &part),
            Some((how, part)) if how == "raid" => {
                if crate::raid::OPEN || crate::raid::owner() {
                    crate::raid::trial(app, part)
                }
            }
            Some((how, _)) if how == "beds" => crate::dry_run::beds(app),
            Some((how, _)) if how == "drops" => crate::dry_run::belongings(app),
            Some((how, _)) if how == "build" => crate::dry_run::rethink(app),
            Some((_, at)) => {
                let (x, z) = at.split_once('/').expect("walk,<x>/<z>");
                crate::dry_run::walk(app, Vec2::new(x.parse().unwrap(), z.parse().unwrap()));
            }
            None => {}
        }
        let Some((seed, mins)) = run else { return };
        app
            .insert_resource(Monkey { rng: StdRng::seed_from_u64(seed), seed, left: (mins * 60.0 / STEP) as u32, frame: 0, held: Vec::new(), at: Vec2::new(640.0, 360.0), modes: default() })
            .add_systems(First, act.after(bevy::ecs::message::MessageUpdateSystems))
            .add_systems(Last, (watch, piling_up, (tasks_can_be_done, everywhere_has_loot, every_key_has_a_door, web_guide).run_if(resource_added::<crate::street::Masonry>)));
    }
}

/// There's no graphics card to hand them to, so they'd fill the memory instead. (Nothing in the game
/// looks at a picture again once it's made. Shapes are kept if they're marked as wanted.)
fn forget_pictures(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>, mut shaped: MessageReader<AssetEvent<Mesh>>, mut shapes: ResMut<Assets<Mesh>>) {
    for e in events.read() {
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = e
            && let Some(i) = images.get_mut_untracked(*id)
        {
            i.data = None;
        }
    }
    for e in shaped.read() {
        if let AssetEvent::Added { id } | AssetEvent::Modified { id } = e
            && let Some(m) = shapes.get_mut_untracked(*id)
            && m.asset_usage == bevy::asset::RenderAssetUsages::RENDER_WORLD
        {
            _ = m.take_gpu_data();
        }
    }
}

#[derive(Resource)]
struct Monkey {
    rng: StdRng,
    seed: u64,
    left: u32,
    frame: u32,
    /// Keys and buttons being held, and the frame each is let go.
    held: Vec<(Held, u32)>,
    /// The mouse.
    at: Vec2,
    /// Frames spent in each part of the game, to see it got around.
    modes: std::collections::BTreeMap<String, u32>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Held {
    Key(KeyCode),
    Mouse(MouseButton),
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Send<'w> {
    keys: MessageWriter<'w, KeyboardInput>,
    buttons: MessageWriter<'w, MouseButtonInput>,
    moved: MessageWriter<'w, CursorMoved>,
    motion: MessageWriter<'w, MouseMotion>,
    wheel: MessageWriter<'w, MouseWheel>,
    all: MessageWriter<'w, WindowEvent>,
}

impl Send<'_> {
    pub(crate) fn set(&mut self, h: Held, down: bool, window: Entity) {
        let state = if down { ButtonState::Pressed } else { ButtonState::Released };
        match h {
            Held::Key(key_code) => {
                let e = KeyboardInput { key_code, logical_key: Key::Dead(None), state, text: None, repeat: false, window };
                self.keys.write(e.clone());
                self.all.write(e.into());
            }
            Held::Mouse(button) => {
                let e = MouseButtonInput { button, state, window };
                self.buttons.write(e);
                self.all.write(e.into());
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    mut m: ResMut<Monkey>,
    mut send: Send,
    mut window: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    binds: Res<Binds>,
    mode: Res<UiMode>,
    terrain: Option<Res<Terrain>>,
    (mut inv, mut clock, mut body): (ResMut<Inventory>, ResMut<DayClock>, ResMut<crate::health::Body>),
) {
    let m = &mut *m;
    m.frame += 1;
    let Ok((w, mut window)) = window.single_mut() else { return };
    let size = window.size();
    let frame = m.frame;
    m.held.retain(|(h, until)| {
        let keep = frame < *until;
        if !keep {
            send.set(*h, false, w);
        }
        keep
    });
    let mut hold = |rng: &mut StdRng, h: Held, frames: std::ops::Range<u32>, send: &mut Send| {
        if !m.held.iter().any(|(x, _)| *x == h) {
            send.set(h, true, w);
            m.held.push((h, frame + rng.random_range(frames)));
        }
    };
    let rng = &mut m.rng;
    let playing = *mode == UiMode::Play;
    // Any key that does something, and now and then one that doesn't.
    if rng.random_bool(0.12) {
        let a = *Action::ALL.choose(rng).unwrap();
        // (Screens shut the world out, so they don't get opened as often.)
        if binds.key(a) != NONE && !(playing && matches!(a, Action::Inventory | Action::Tasks | Action::Map) && rng.random_bool(0.6)) {
            hold(rng, Held::Key(binds.key(a)), 1..12, &mut send);
        }
    }
    if rng.random_bool(if playing { 0.001 } else { 0.01 }) {
        hold(rng, Held::Key(KeyCode::Escape), 1..3, &mut send);
    }
    if rng.random_bool(0.03) {
        let k = [KeyCode::Enter, KeyCode::Space, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit8, KeyCode::ShiftLeft, KeyCode::ControlLeft, KeyCode::AltLeft, KeyCode::F8, KeyCode::Delete];
        let k = *k.choose(rng).unwrap();
        hold(rng, Held::Key(k), 1..10, &mut send);
    }
    if playing && rng.random_bool(0.05) {
        let a = [Action::Forward, Action::Forward, Action::Forward, Action::Back, Action::Left, Action::Right, Action::Sprint];
        let k = binds.key(*a.choose(rng).unwrap());
        hold(rng, Held::Key(k), 10..90, &mut send);
    }
    // (Escape opens the pause menu, and closes it.)
    if *mode == UiMode::Menu && rng.random_bool(0.03) {
        hold(rng, Held::Key(KeyCode::Escape), 1..3, &mut send);
    }
    let click = if playing { 0.04 } else { 0.15 };
    if rng.random_bool(click) {
        let b = if rng.random_bool(0.7) { MouseButton::Left } else { MouseButton::Right };
        hold(rng, Held::Mouse(b), 1..if playing { 45 } else { 15 }, &mut send);
    }
    // The mouse: turning in the world, wandering over things on a screen.
    let delta = Vec2::new(rng.random_range(-1.0..1.0), rng.random_range(-0.5..0.5)) * if rng.random_bool(0.1) { 400.0 } else { 30.0 };
    send.motion.write(MouseMotion { delta });
    if !playing && rng.random_bool(0.3) {
        m.at = if rng.random_bool(0.5) { Vec2::new(rng.random_range(0.0..size.x), rng.random_range(0.0..size.y)) } else { (m.at + delta).clamp(Vec2::ZERO, size - 1.0) };
        window.set_cursor_position(Some(m.at));
        let e = CursorMoved { window: w, position: m.at, delta: Some(delta) };
        send.moved.write(e.clone());
        send.all.write(e.into());
    }
    if rng.random_bool(0.03) {
        let e = MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: if rng.random_bool(0.5) { 1.0 } else { -1.0 }, window: w, phase: bevy::input::touch::TouchPhase::Moved };
        send.wheel.write(e);
        send.all.write(e.into());
    }
    let Ok((mut p, mut tr)) = player.single_mut() else { return };
    // Somewhere else, with something else in the bags, at another hour, so a run sees everything.
    // Back to the shelter for half a minute in every ten, to see whether there's more there than
    // there was last time.
    if frame % 18_000 < 900 {
        if frame % 18_000 == 0 && let Some(t) = &terrain {
            tr.translation = Vec3::new(0.0, t.height(0.0, 14.0) + 0.5, 14.0);
            p.vel = Vec3::ZERO;
        }
    } else if playing && rng.random_bool(1.0 / 900.0) {
        let half = if rng.random_bool(0.6) { 60.0 } else { crate::terrain::HALF * 0.9 };
        let (mut x, mut z) = (rng.random_range(-half..half), rng.random_range(-half..half));
        // Mostly where there's something to see: somebody's camp, or a building in a town.
        if rng.random_bool(0.5) {
            let r = &*crate::region::REGION;
            let at = if rng.random_bool(0.5) { r.homes.choose(rng).map(|h| h.at) } else { r.sites.choose(rng).map(|s| s.round().0) };
            (x, z) = at.map_or((x, z), |p| (p.x + rng.random_range(-12.0..12.0), p.y + rng.random_range(-12.0..12.0)));
        }
        if let Some(t) = &terrain {
            tr.translation = Vec3::new(x, t.height(x, z) + 1.0, z);
            p.vel = Vec3::ZERO;
        }
    }
    if rng.random_bool(1.0 / 600.0) {
        let id = *crate::icons::every_item().choose(rng).unwrap();
        inv.add(Item::new(id, rng.random_range(1..=id.def().stack.max(1))));
    }
    // Get dressed again, out of anything there is to wear, whatever's on already.
    if rng.random_bool(1.0 / 400.0) {
        let it = Item::new(crate::gear::WEAR.choose(rng).unwrap().id, 1);
        if rng.random_bool(0.3) {
            (inv.rig, inv.dirty) = (None, true);
        }
        if rng.random_bool(0.3) {
            (inv.backpack, inv.dirty) = (None, true);
        }
        if let Some(s) = crate::items::Slot::ALL.choose(rng).filter(|_| rng.random_bool(0.5)) {
            inv.unequip(*s);
        }
        let _ = if it.id.grid().is_some() { inv.equip_container(it).is_ok() } else { inv.add(it).is_none() };
    }
    if rng.random_bool(1.0 / 3000.0) {
        clock.t = rng.random_range(0.0..1.0);
    }
    // Dying is part of it, but not all of it.
    if playing && body.overall() < 40.0 && rng.random_bool(0.002) {
        *body = default();
    }
}

/// Everywhere a task sends you to search has enough there to search.
fn tasks_can_be_done(story: Res<crate::story::Story>, kit: Res<crate::street::Masonry>, terrain: Res<Terrain>) {
    use crate::story::Objective;
    let mut known: std::collections::HashMap<String, usize> = default();
    for d in &story.defs {
        for o in &d.objectives {
            let (Objective::Search { near: Some(at), .. } | Objective::Find { near: at, .. }) = o else { continue };
            // (The middle of the map isn't built from sites.)
            if at.round().is_none_or(|r| r.xy().abs().max_element() < crate::region::MIDDLE) {
                continue;
            }
            let need = if let Objective::Search { count, .. } = o { *count as usize } else { 1 };
            let there = *known.entry(format!("{at:?}")).or_insert_with(|| crate::region::REGION.sites.iter().filter(|s| at.holds(s.round().0, 0.0)).map(|s| crate::town::boxes_at(s, &kit.0, &terrain)).sum());
            info!("MONKEY task {}: {there} to search, {need} needed", d.id);
            if there < need {
                error!("MONKEY task {} can't be done: {there} to search at {at:?}, {need} needed", d.id);
            }
        }
    }
}

/// Every building you can go into has something in it to search.
fn everywhere_has_loot(kit: Res<crate::street::Masonry>, terrain: Res<Terrain>) {
    use crate::region::Build;
    let mut by: std::collections::BTreeMap<String, (usize, usize, usize, Option<Vec2>)> = default();
    for s in crate::region::REGION.sites.iter().filter(|s| s.roofed() || matches!(s.build, Build::Gatehouse | Build::Shell { .. } | Build::Carriage { .. } | Build::Tent)) {
        let n = crate::town::boxes_at(s, &kit.0, &terrain);
        let what = format!("{:?}", s.build).split([' ', '{', '(']).next().unwrap_or_default().to_string();
        let e = by.entry(what).or_default();
        (e.0, e.1, e.2) = (e.0 + 1, e.1 + n, e.2 + (n == 0) as usize);
        if n == 0 {
            e.3 = Some(s.at);
        }
    }
    for (what, (all, boxes, bare, at)) in by {
        info!("MONKEY loot {what}: {all} of them, {:.1} to search in each, {bare} with nothing", boxes as f32 / all as f32);
        if let Some(at) = at {
            error!("MONKEY {bare} {what} have nothing in them to search, one at {at}");
        }
    }
}

/// Every key opens something, and there's a marked room in every territory to find.
fn every_key_has_a_door(kit: Res<crate::street::Masonry>, terrain: Res<Terrain>) {
    let mut doors: std::collections::HashMap<ItemId, Vec<(Vec3, f32)>> = default();
    for s in &crate::region::REGION.sites {
        for (key, at, face) in crate::town::doors_at(s, &kit.0, &terrain) {
            doors.entry(key).or_default().push((at, face));
        }
    }
    for key in crate::goods::FLATS.into_iter().chain(crate::goods::MARKED).chain([ItemId::WardKey, ItemId::SchoolKey, ItemId::OfficeKey, ItemId::CellKey, ItemId::BarracksKey, ItemId::HotelKey]) {
        match doors.get(&key) {
            Some(d) => info!("MONKEY key {key:?}: {} doors, one at {:.1} facing {:.2}", d.len(), d[0].0, d[0].1),
            None => error!("MONKEY key {key:?} opens nothing"),
        }
    }
}

/// For the website's guides: `HOLDOUT_WEBGUIDE=guide.json` writes out every locked and marked room,
/// everything good there is to search, where the ones who run the cities turn up, and how likely
/// each rare thing is to be in what.
fn web_guide(kit: Res<crate::street::Masonry>, terrain: Res<Terrain>, homes: Res<crate::homes::Homes>, haven: Res<crate::haven::Haven>) {
    use crate::items::{LootTable as L, Rarity};
    let Ok(file) = std::env::var("HOLDOUT_WEBGUIDE") else { return };
    let r = &*crate::region::REGION;
    let (mut rooms, mut chests) = (Vec::new(), Vec::new());
    for s in &r.sites {
        let up = |at: Vec3| at.y - terrain.height(s.at.x, s.at.y);
        let what = format!("{:?}", s.build).split([' ', '{', '(']).next().unwrap_or_default().to_string();
        for (key, at, _) in crate::town::doors_at(s, &kit.0, &terrain) {
            rooms.push(format!("[\"{key:?}\",{:?},{:.1},{:.1},{:.1},{what:?}]", key.def().name, at.x, at.z, up(at)));
        }
        for (table, label, at, lock) in crate::town::chests_at(s, &kit.0, &terrain) {
            if matches!(table, L::Marked | L::Safe | L::Military | L::Locked | L::Laboratory | L::Evidence | L::Servers) {
                chests.push(format!("[\"{table:?}\",{label:?},{:.1},{:.1},{:.1},{what:?},\"{}\"]", at.x, at.z, up(at), lock.map_or_else(String::new, |l| format!("{:?}", l.key()))));
            }
        }
    }
    let bosses: Vec<String> = crate::chiefs::CHIEFS.iter().map(|c| {
        let city = crate::story::Spot::In(c.city.into());
        let doors: Vec<String> = homes.within(&city).map(|h| h.0).filter(|p| !haven.holds(*p, 20.0)).map(|p| format!("[{:.0},{:.0}]", p.x, p.y)).collect();
        let has: Vec<String> = c.has.iter().map(|(id, n)| format!("[{:?},{n}]", id.def().name)).collect();
        format!("{{\"name\":{:?},\"city\":{:?},\"gun\":{:?},\"vest\":{:?},\"hat\":{:?},\"hp\":{:.0},\"frags\":{},\"with\":[{},{:?}],\"has\":[{}],\"at\":[{}]}}", c.name, c.city, c.gun.def().name, c.vest.def().name, c.hat.map_or("", |h| h.def().name), c.hp, c.frags, c.company.0, c.company.1.def().name, has.join(","), doors.join(","))
    }).collect();
    let mut dice = StdRng::seed_from_u64(7);
    let mut odds: std::collections::BTreeMap<String, Vec<String>> = default();
    const ROLLS: u32 = 20_000;
    for table in L::ALL {
        let mut n: std::collections::HashMap<ItemId, u32> = default();
        for _ in 0..ROLLS {
            let mut got: Vec<ItemId> = crate::items::roll_loot_in(table, Some(0), &mut dice).iter().map(|i| i.id).filter(|i| i.rarity() == Rarity::Rare).collect();
            got.sort_by_key(|i| format!("{i:?}"));
            got.dedup();
            got.into_iter().for_each(|i| *n.entry(i).or_default() += 1);
        }
        for (id, n) in n {
            odds.entry(format!("\"{id:?}\":[{:?},{}", id.def().name, id.value())).or_default().push(format!("[\"{table:?}\",{:.4}]", n as f32 / ROLLS as f32));
        }
    }
    let odds: Vec<String> = odds.into_iter().map(|(k, v)| format!("{k},[{}]]", v.join(","))).collect();
    std::fs::write(&file, format!("{{\"rooms\":[{}],\"chests\":[{}],\"bosses\":[{}],\"sexton\":[{:.0},{:.0}],\"odds\":{{{}}}}}\n", rooms.join(","), chests.join(","), bosses.join(","), crate::ai::ROW.x, crate::ai::ROW.z, odds.join(","))).unwrap();
    info!("MONKEY guide written to {file}");
}

/// What there's more of than five minutes in, by what it's made of.
fn piling_up(world: &mut World, mut was: Local<std::collections::HashMap<usize, u32>>) {
    let frame = world.resource::<Monkey>().frame;
    if frame % 1800 != 0 || frame < 9000 {
        return;
    }
    let now: Vec<(usize, u32)> = world.archetypes().iter().map(|a| (a.id().index(), a.len())).collect();
    if was.is_empty() {
        was.extend(now);
        return;
    }
    let mut more: Vec<_> = now.into_iter().map(|(a, n)| (n as i64 - was.get(&a).copied().unwrap_or(0) as i64, a)).filter(|m| m.0 > 60).collect();
    more.sort_by_key(|m| -m.0);
    for (n, a) in more.into_iter().take(6) {
        let of = &world.archetypes()[bevy::ecs::archetype::ArchetypeId::new(a)];
        // (By way of the type registry: the names themselves are left out of the build. What isn't
        // in there, one of the game's own, goes by its size.)
        let known = world.resource::<AppTypeRegistry>().read();
        let names: Vec<String> = of.components().iter().filter_map(|c| world.components().get_info(*c)).map(|i| i.type_id().and_then(|t| known.get(t)).map_or_else(|| format!("({} bytes)", i.layout().size()), |r| r.type_info().type_path_table().short_path().to_string())).filter(|n| !matches!(n.as_str(), "GlobalTransform" | "TransformTreeChanged" | "InheritedVisibility" | "ViewVisibility" | "Visibility" | "VisibilityClass" | "Transform")).collect();
        info!("MONKEY more: {n} of {}", names.join(" "));
    }
}

fn watch(
    mut m: ResMut<Monkey>,
    mut exit: ResMut<Messages<AppExit>>,
    mode: Res<UiMode>,
    player: Query<&Transform, With<Player>>,
    all: Query<()>,
    (meshes, mats, images, colliders): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>, Res<Assets<Image>>, Res<Colliders>),
    terrain: Option<Res<Terrain>>,
) {
    // It finds the Quit button sooner or later.
    exit.clear();
    if let Ok(tr) = player.single() {
        let p = tr.translation;
        assert!(p.is_finite() && tr.rotation.is_finite(), "the player is nowhere: {p}");
        if let Some(t) = &terrain {
            assert!(p.y > t.height(p.x, p.z) - 6.0 && p.y < 500.0, "the player fell out of the world at {p}");
        }
    }
    *m.modes.entry(format!("{:?}", *mode)).or_default() += 1;
    let home = m.frame % 18_000 == 890;
    if m.frame % 1800 == 0 || home {
        let rss = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0) * 4096 >> 20;
        info!("MONKEY {} {} {} min: {} things, {} meshes, {} materials, {} pictures, {:?} solid, {rss} MB, {:?}", m.seed, if home { "home again at" } else { "after" }, m.frame / 1800, all.iter().len(), meshes.len(), mats.len(), images.len(), colliders.size(), m.modes);
    }
    m.left = m.left.saturating_sub(1);
    if m.left == 0 {
        info!("MONKEY {} finished", m.seed);
        exit.write(AppExit::Success);
    }
}
