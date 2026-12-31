//! `HOLDOUT_MONKEY=tasks[,<part of an id>]` goes to every place a task sends you, one after the
//! other, and does what's asked there with the same keys a player would use: leaves things, works
//! on things, holds the ground, goes through the cupboards, and counts whoever's there to be shot.
//! Last, it saves in a far town, goes home, loads, and looks whether everything's as it was.
//! `HOLDOUT_MONKEY=walk,<x>/<z>` walks about there for two minutes instead, and says how long the
//! processor takes over a frame.
//! `HOLDOUT_MONKEY=drive[,<seconds>]` gets into every pickup in turn and drives it that long towards
//! the next one, backing off whatever it gets stuck on; then it saves at the wheel and loads.
//! `HOLDOUT_MONKEY=drops` puts the pack down and on again, drops a rifle and takes it back, dies,
//! gets up, saves, loads and fetches everything, and adds up whether any of it went missing.
//! `HOLDOUT_MONKEY=beds` opens everything there is to open in the shelter, closing each with Escape,
//! sleeps in its bunk till morning, and then in a bed in a house, a hospital and a hotel.
//! `HOLDOUT_MONKEY=build` puts up a floor, a doorway, a door and a box, betters them, saves, loads,
//! and takes them all down again, from the menu and with an axe, and counts what it gets back.
//! No window and nothing drawn, like the monkey (monkey.rs), whose rules it runs by.

use crate::{
    Interact, Interactable, UiMode,
    errands::Errands,
    homes::{Walker, room},
    items::{Inventory, Item, ItemId, LootBox},
    locks::Locked,
    monkey::{Held, STEP, Send},
    physics::Colliders,
    player::{Focus, Player, Vitals},
    settings::{Action, Binds},
    story::{Objective, Status, Story},
    terrain::Terrain,
};
use bevy::{platform::collections::HashSet, prelude::*, window::PrimaryWindow};
use std::f32::consts::TAU;
use rand::{SeedableRng, rngs::StdRng};

type Goal = (usize, usize);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// On the way there, and waiting for it all to be put up.
    Go,
    /// Waiting for the box or the set.
    Look,
    /// Beside it: the nth side tried.
    Beside(u32),
    Key,
    Hold,
    Count,
    /// Going through the cupboards: pick one, reach for it, search it.
    Pick,
    Open(Entity, u32),
    Search(Entity),
    Save,
    Away,
    Load,
}

#[derive(Resource)]
pub struct DryRun {
    goals: Vec<Goal>,
    n: usize,
    stage: Stage,
    /// Game seconds at this stage, and at this goal.
    t: f32,
    all: f32,
    before: u32,
    met: HashSet<Entity>,
    nearest: f32,
    tried: HashSet<Entity>,
    opened: u32,
    /// Times it's been shot dead at this one.
    killed: u32,
    out_of_reach: u32,
    /// Which cupboard was emptied, and where from.
    emptied: Option<(crate::mason::Stocked, Vec3)>,
    keys: Vec<(KeyCode, u32)>,
    frame: u32,
    failed: Vec<String>,
}

pub fn plugin(app: &mut App, only: &str) {
    app.insert_resource(DryRun { goals: Vec::new(), n: 0, stage: Stage::Go, t: 0.0, all: 0.0, before: 0, met: default(), nearest: f32::MAX, tried: default(), opened: 0, killed: 0, out_of_reach: 0, emptied: None, keys: Vec::new(), frame: 0, failed: Vec::new() })
        .insert_resource(Only(only.to_string()))
        .add_systems(First, go.after(bevy::ecs::message::MessageUpdateSystems));
}

#[derive(Resource)]
struct Only(String);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn go(
    mut r: ResMut<DryRun>,
    only: Res<Only>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (binds, mut mode, focus, errands, homes): (Res<Binds>, ResMut<UiMode>, Res<Focus>, Res<Errands>, Res<crate::homes::Homes>),
    (mut story, mut inv, mut body, mut vitals): (ResMut<Story>, ResMut<Inventory>, ResMut<crate::health::Body>, ResMut<Vitals>),
    (terrain, colliders): (Option<Res<Terrain>>, Res<Colliders>),
    place: crate::menu::Place,
    scavs: Query<(Entity, &crate::ai::Scav, &Transform, Has<Walker>), Without<Player>>,
    mut boxes: Query<(Entity, &Interactable, &GlobalTransform, &mut LootBox, Option<&crate::mason::Stocked>, Option<&Locked>)>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Ok(w), Ok((mut p, mut tr)), Some(terrain)) = (window.single(), player.single_mut(), terrain) else { return };
    let r = &mut *r;
    r.frame += 1;
    if r.frame < 30 || story.defs.is_empty() {
        return;
    }
    let frame = r.frame;
    r.keys.retain(|(k, until)| {
        if frame >= *until {
            send.set(Held::Key(*k), false, w);
        }
        frame < *until
    });
    // Can't be stopped by being shot.
    *body = default();
    *vitals = default();
    if *mode == UiMode::Dead {
        *mode = UiMode::Play;
        r.killed += 1;
        // (A shot to the head does it, and whatever it was in the middle of has to be begun again.)
        if matches!(r.stage, Stage::Key) {
            r.keys.clear();
            send.set(Held::Key(binds.key(Action::Interact)), false, w);
            (r.stage, r.t) = (Stage::Beside(0), 0.0);
        }
    }
    if r.goals.is_empty() {
        // (`tasks,2/3`: every third, from the third one on, to share them out between three runs.)
        let share = only.0.split_once('/').and_then(|(k, n)| Some((k.parse::<usize>().ok()?, n.parse::<usize>().ok()?)));
        r.goals = (0..story.defs.len()).filter(|i| share.map_or(true, |(k, n)| i % n == k)).filter(|i| share.is_some() || only.0.split('+').any(|p| story.defs[*i].id.contains(p))).flat_map(|i| story.defs[i].objectives.iter().enumerate().filter(|(_, o)| o.spot().is_some() && !matches!(o, Objective::Search { .. } | Objective::Drive { .. })).map(move |(k, _)| (i, k)).collect::<Vec<_>>()).collect();
        info!("DRY {} goals to try", r.goals.len());
    }
    let press = |a: Action, frames: u32, keys: &mut Vec<(KeyCode, u32)>, send: &mut Send| {
        let k = binds.key(a);
        if !keys.iter().any(|x| x.0 == k) {
            send.set(Held::Key(k), true, w);
            keys.push((k, frame + frames));
        }
    };
    r.t += STEP;
    r.all += STEP;
    let put = |tr: &mut Transform, p: &mut Player, at: Vec3| {
        tr.translation = at;
        p.vel = Vec3::ZERO;
    };
    // Eyes on something.
    let face = |p: &mut Player, from: Vec3, at: Vec3| {
        let d = at - (from + Vec3::Y * crate::player::STAND_EYE);
        p.yaw = (-d.x).atan2(-d.z);
        p.pitch = d.y.atan2(d.xz().length());
    };
    let mut rng = StdRng::seed_from_u64(frame as u64);
    let me = tr.translation;

    if r.n >= r.goals.len() {
        if r.emptied.is_none() {
            info!("DRY finished: {} goals, {} failed", r.goals.len(), r.failed.len());
            exit.write(AppExit::Success);
            return;
        }
        // Everything's been tried. Is a far town as it was left?
        match r.stage {
            Stage::Save => {
                if *mode != UiMode::Play || !place.ready(me.xz()) {
                    r.t = 0.0;
                } else if r.t < 0.5 {
                    press(Action::QuickSave, 3, &mut r.keys, &mut send);
                } else if r.t > 2.0 {
                    if let Some(e) = &r.emptied {
                        info!("DRY saved at {:.0?} with {:?} emptied", me, e.0);
                    }
                    (r.stage, r.t) = (Stage::Away, 0.0);
                    put(&mut tr, &mut p, Vec3::new(0.0, terrain.height(0.0, 14.0) + 0.5, 14.0));
                }
            }
            Stage::Away if r.t > 20.0 => (r.stage, r.t) = (Stage::Load, 0.0),
            Stage::Load => {
                if r.t <= STEP * 1.5 {
                    press(Action::QuickLoad, 3, &mut r.keys, &mut send);
                }
                let Some((which, at)) = r.emptied else { return };
                let back = tr.translation.xz().distance(at.xz()) < 6.0;
                let now = boxes.iter().find(|b| b.4 == Some(&which));
                if back && *mode == UiMode::Play && let Some(b) = now {
                    if b.3.grid.items.is_empty() {
                        info!("DRY ok   loading in a far town: back in {:.0} s, and the {} is still empty", r.t, b.3.name);
                    } else {
                        r.failed.push(format!("loaded, but the {} is full again", b.3.name));
                    }
                } else if r.t < 60.0 {
                    return;
                } else {
                    r.failed.push(format!("not back where the game was saved after a minute: at {me:.0?}, {:?}, box there: {}, missing {:?}", *mode, now.is_some(), place.missing(at.xz())));
                }
                for f in &r.failed {
                    error!("DRY failed: {f}");
                }
                info!("DRY finished: {} goals, {} failed", r.goals.len(), r.failed.len());
                exit.write(AppExit::Success);
            }
            _ => {}
        }
        return;
    }

    let g = r.goals[r.n];
    let id = story.defs[g.0].id.clone();
    let o = story.defs[g.0].objectives[g.1].clone();
    let round = o.spot().and_then(|s| s.round()).unwrap_or(Vec3::new(0.0, 0.0, 10.0));
    let mut done: Option<Result<String, String>> = None;
    let finished = story.progress[g.0][g.1] >= o.target();
    match r.stage {
        Stage::Go => {
            if r.t <= STEP * 1.5 {
                // Only this task, up to this goal, and with what it takes.
                for s in story.status.iter_mut() {
                    *s = Status::Done;
                }
                story.status[g.0] = Status::Active;
                *inv = Inventory::starter();
                _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
                for j in 0..=g.1 {
                    let o = story.defs[g.0].objectives[j].clone();
                    story.progress[g.0][j] = if j == g.1 { 0 } else { o.target() };
                    if let Objective::Have { item, count } | Objective::Deliver { item, count } | Objective::Leave { item, count, .. } = o {
                        let mut left = count;
                        while left > 0 {
                            let n = left.min(item.def().stack.max(1) as u32);
                            left -= n;
                            if inv.add(Item::new(item, n as u16)).is_some() {
                                done = Some(Err(format!("{} don't fit in the biggest bag there is", item.counted(count))));
                                break;
                            }
                        }
                    }
                }
                story.rev += 1;
                // (Those to be shot turn up while you're still a way off.)
                // (Within sight of where some of them live: a city's too wide to see across.)
                let to = if let Objective::Kill { near, who, .. } = &o {
                    use crate::{factions::Side, story::Who};
                    let theirs = |s: Side| match who {
                        Some(Who::Garrison) => s == Side::Garrison,
                        Some(Who::Tide) => s == Side::Tide,
                        Some(Who::Chapter) => s == Side::Chapter,
                        _ => true,
                    };
                    let lived = near.as_ref().and_then(|n| homes.within(n).find(|h| theirs(h.1)));
                    if round.z > 60.0 && let Some((at, _)) = lived { at + Vec2::new(0.0, 125.0) } else { Vec2::new(round.x, round.y + round.z + 40.0) }
                } else {
                    round.xy()
                };
                put(&mut tr, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y) + 0.5, to.y));
            } else if matches!(o, Objective::Kill { .. }) {
                if r.t > 2.0 && place.ready(me.xz()) {
                    (r.stage, r.t) = (Stage::Count, 0.0);
                }
            } else if r.t > 1.0 && place.ready(round.xy()) && *mode == UiMode::Play {
                // On clear ground.
                if let Some(at) = room(round.xy(), round.z.min(14.0), Vec2::INFINITY, &terrain, &colliders, &mut rng) {
                    put(&mut tr, &mut p, at + Vec3::Y * 0.1);
                    r.t = 0.0;
                    r.stage = match o {
                        Objective::Leave { .. } | Objective::Work { .. } => Stage::Look,
                        Objective::Hold { .. } => Stage::Hold,
                        Objective::Find { .. } => Stage::Pick,
                        Objective::Kill { .. } => Stage::Count,
                        _ => Stage::Count,
                    };
                } else if finished {
                    done = Some(Ok("been there (afloat)".into()));
                } else if r.t > 30.0 {
                    done = Some(Err("no clear ground there".into()));
                }
            } else if r.t > 90.0 {
                done = Some(Err(format!("never finished loading: {:?} at {me:.0?} missing {:?}", *mode, place.missing(round.xy()))));
            }
        }
        Stage::Look => {
            if errands.at(g).is_some() {
                (r.stage, r.t) = (Stage::Beside(0), 0.0);
            } else if r.t > 20.0 {
                done = Some(Err("nothing turned up to use".into()));
            }
        }
        Stage::Beside(n) => {
            let Some(at) = errands.at(g).map(|a| Vec3::new(a.x, terrain.height(a.x, a.y), a.y)) else { return };
            if r.t <= STEP * 1.5 {
                let to = at.xz() + Vec2::from_angle(n as f32 * 0.7) * 1.35;
                put(&mut tr, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y) + 0.05, to.y));
            }
            face(&mut p, tr.translation, at + Vec3::Y * 0.45);
            if r.t > 0.4 {
                if focus.target.as_ref().is_some_and(|t| t.1 == Interact::Errand) {
                    let item = if let Objective::Leave { item, .. } = &o { Some(*item) } else { None };
                    r.before = item.map_or(0, |i| crate::story::carried(&inv, i));
                    (r.stage, r.t) = (Stage::Key, 0.0);
                } else if n > 9 {
                    done = Some(Err(format!("can't get at it from any side, at {at:.0?}")));
                } else {
                    (r.stage, r.t) = (Stage::Beside(n + 1), 0.0);
                }
            }
        }
        Stage::Key => {
            let secs = if let Objective::Leave { secs, .. } | Objective::Work { secs, .. } = &o { *secs } else { 0.0 };
            if finished {
                done = Some(match &o {
                    Objective::Leave { item, count, .. } if r.before - crate::story::carried(&inv, *item) != *count => Err(format!("took {} of {}", r.before - crate::story::carried(&inv, *item), item.counted(*count))),
                    _ => Ok(format!("key held {:.1} s of {secs}, killed {} times on the way", r.t, r.killed)),
                });
            } else if r.t > secs + 6.0 {
                done = Some(Err(format!("held the key {:.0} s and nothing came of it ({:?}, busy: {:?}, killed {} times)", r.t, *mode, errands.busy(), r.killed)));
            } else if r.keys.is_empty() {
                press(Action::Interact, ((secs + 5.0) / STEP) as u32, &mut r.keys, &mut send);
            }
        }
        Stage::Hold => {
            for (e, s, t, _) in scavs.iter().filter(|s| s.3 && !s.1.dead) {
                r.met.insert(e);
                r.nearest = r.nearest.min(t.translation.distance(me));
                _ = s;
            }
            let secs = o.target() as f32;
            if finished {
                done = Some(if r.met.is_empty() { Err("nobody came".into()) } else if r.nearest > 30.0 { Err(format!("{} came, but none nearer than {:.0} m", r.met.len(), r.nearest)) } else { Ok(format!("{} came, one as near as {:.0} m, in {:.0} s", r.met.len(), r.nearest, r.t)) });
            } else if r.t > secs + 30.0 * (1 + r.killed) as f32 {
                done = Some(Err(format!("held {:.0} s and only {} of {secs} counted, killed {} times", r.t, story.progress[g.0][g.1], r.killed)));
            }
        }
        Stage::Count => {
            if let Objective::Kill { count, near, who, .. } = &o {
                for (e, s, t, _) in scavs.iter().filter(|s| !s.1.dead) {
                    if near.as_ref().is_none_or(|n| n.holds(t.translation.xz(), 0.0)) && who.is_none_or(|w| w.is(crate::deeds::foe(s))) {
                        r.met.insert(e);
                    }
                }
                if r.met.len() as u32 >= *count {
                    done = Some(Ok(format!("{} there to be shot, {count} wanted", r.met.len())));
                } else if r.t > 25.0 {
                    // (They come back, and more turn up, so fewer at once is no trouble. None is.)
                    done = Some(if r.met.is_empty() { Err(format!("nobody there to be shot, {count} wanted")) } else { Ok(format!("only {} there at once, {count} wanted", r.met.len())) });
                }
            } else if finished {
                done = Some(Ok("been there".into()));
            } else if r.t > 4.0 {
                done = Some(Err(format!("stood there and it doesn't count, at {me:.0?}")));
            }
        }
        Stage::Pick => {
            let spot = o.spot().unwrap();
            let next = boxes.iter().filter(|b| b.1.kind == Interact::Loot && !r.tried.contains(&b.0) && spot.holds(b.2.translation().xz(), 0.0) && b.5.is_none_or(|l| l.unlocked)).min_by(|a, b| a.2.translation().distance(me).total_cmp(&b.2.translation().distance(me)));
            if finished {
                done = Some(Ok(format!("turned up in cupboard {} ({} couldn't be reached)", r.opened, r.out_of_reach)));
            } else if let Some(b) = next {
                r.tried.insert(b.0);
                (r.stage, r.t) = (Stage::Open(b.0, 0), 0.0);
            } else if r.t > 12.0 {
                done = Some(Err(format!("went through all {} cupboards, {} out of reach", r.opened, r.out_of_reach)));
            }
        }
        Stage::Open(e, n) => {
            let Ok(b) = boxes.get(e) else {
                (r.stage, r.t) = (Stage::Pick, 0.0);
                return;
            };
            let at = b.2.translation();
            if r.t <= STEP * 1.5 {
                let to = at.xz() + Vec2::from_angle(n as f32 * 0.7) * 1.1;
                put(&mut tr, &mut p, Vec3::new(to.x, (at.y - 0.3).max(terrain.height(to.x, to.y)) + 0.05, to.y));
            }
            face(&mut p, tr.translation, at + Vec3::Y * b.1.radius * 0.6);
            if *mode == UiMode::Inventory {
                r.opened += 1;
                (r.stage, r.t) = (Stage::Search(e), 0.0);
            } else if r.t > 0.35 && focus.target.as_ref().is_some_and(|t| t.0 == e) {
                press(Action::Interact, 4, &mut r.keys, &mut send);
            } else if r.t > 0.7 && focus.target.is_none() || r.t > 4.0 {
                if n > 8 {
                    r.out_of_reach += 1;
                    (r.stage, r.t) = (Stage::Pick, 0.0);
                } else {
                    (r.stage, r.t) = (Stage::Open(e, n + 1), 0.0);
                }
            }
        }
        Stage::Search(e) => {
            if let Ok(mut b) = boxes.get_mut(e) {
                if b.3.hidden.is_empty() && r.t > 0.5 && *mode == UiMode::Inventory && r.t < 38.0 {
                    if let Some(s) = b.4 {
                        r.emptied = Some((*s, me));
                    }
                    b.3.grid.items.clear();
                    press(Action::Inventory, 3, &mut r.keys, &mut send);
                }
            }
            if *mode == UiMode::Play && r.t > 0.5 {
                (r.stage, r.t) = (Stage::Pick, 0.0);
            } else if r.t > 45.0 {
                done = Some(Err("the cupboard wouldn't shut again".into()));
            }
        }
        _ => {}
    }
    let Some(d) = done else { return };
    let label = o.text(None);
    match d {
        Ok(s) => info!("DRY ok   {id} \"{label}\": {s}"),
        Err(s) => {
            error!("DRY bad  {id} \"{label}\": {s}");
            r.failed.push(format!("{id} \"{label}\": {s}"));
        }
    }
    for (k, _) in std::mem::take(&mut r.keys) {
        send.set(Held::Key(k), false, w);
    }
    r.n += 1;
    (r.t, r.all, r.nearest, r.opened, r.out_of_reach) = (0.0, 0.0, f32::MAX, 0, 0);
    r.killed = 0;
    r.met.clear();
    r.tried.clear();
    r.stage = if r.n < r.goals.len() { Stage::Go } else { Stage::Save };
    if r.n >= r.goals.len() {
        if let Some((_, at)) = r.emptied {
            put(&mut tr, &mut p, at);
        }
    }
}

/// Walking about in one place, for timing.
#[derive(Resource)]
pub struct Walk {
    at: Vec2,
    t: f32,
    last: Option<std::time::Instant>,
    took: Vec<f32>,
    said: u32,
}

pub fn walk(app: &mut App, at: Vec2) {
    app.insert_resource(Walk { at, t: 0.0, last: None, took: Vec::new(), said: 0 }).add_systems(First, stroll.after(bevy::ecs::message::MessageUpdateSystems));
}

/// What there is the most of.
fn what_there_is(world: &mut World) {
    fn many<F: bevy::ecs::query::QueryFilter>(w: &mut World) -> usize {
        w.query_filtered::<(), F>().iter(w).count()
    }
    let nodes = many::<With<crate::world::ResourceNode>>(world);
    let meshes = many::<With<Mesh3d>>(world);
    let ranged = many::<With<bevy::camera::visibility::VisibilityRange>>(world);
    let bones = many::<With<bevy::animation::AnimatedBy>>(world);
    let (ui, text) = (many::<With<Node>>(world), many::<With<Text>>(world));
    let (use_, lights) = (many::<With<crate::Interactable>>(world), many::<With<PointLight>>(world));
    let bare = many::<(With<Transform>, Without<Mesh3d>, Without<bevy::animation::AnimatedBy>)>(world);
    info!("WALK {nodes} trees and rocks, {meshes} meshes ({ranged} only at some distances), {bones} bones, {ui} pieces of interface ({text} text), {use_} to use, {lights} lamps, {bare} with a place and no mesh");
}

#[allow(clippy::too_many_arguments)]
fn stroll(
    mut commands: Commands,
    mut k: ResMut<Walk>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (binds, mode): (Res<Binds>, Res<UiMode>),
    (mut body, mut vitals): (ResMut<crate::health::Body>, ResMut<Vitals>),
    (terrain, colliders): (Option<Res<Terrain>>, Res<Colliders>),
    all: Query<()>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Ok(w), Ok((mut p, mut tr)), Some(terrain)) = (window.single(), player.single_mut(), terrain) else { return };
    let was = k.t;
    k.t += STEP;
    *body = default();
    *vitals = default();
    if was < 1.0 && k.t >= 1.0 {
        tr.translation = Vec3::new(k.at.x, terrain.height(k.at.x, k.at.y) + 0.5, k.at.y);
        p.vel = Vec3::ZERO;
        send.set(Held::Key(binds.key(Action::Forward)), true, w);
    }
    // Round and round a block or so.
    p.yaw += STEP * 0.09;
    p.pitch = 0.0;
    let now = std::time::Instant::now();
    if let Some(l) = k.last.replace(now)
        && k.t > 15.0
        && *mode == UiMode::Play
    {
        k.took.push(l.elapsed().as_secs_f32() * 1000.0);
    }
    if k.took.len() >= 900 {
        let mut t = std::mem::take(&mut k.took);
        t.sort_by(f32::total_cmp);
        let of = |q: f32| t[((t.len() - 1) as f32 * q) as usize];
        k.said += 1;
        info!("WALK at {:.0}: a frame takes {:.1} ms, 1 in 20 over {:.1}, 1 in 100 over {:.1}, the worst {:.1}; {} things, {:?} solid", tr.translation.xz(), of(0.5), of(0.95), of(0.99), of(1.0), all.iter().len(), colliders.size());
        if k.said == 3 {
            commands.queue(what_there_is);
        }
        if k.said == 4 {
            exit.write(AppExit::Success);
        }
    }
}

/// Every pickup, driven.
#[derive(Resource, Default)]
struct Drive {
    secs: f32,
    n: usize,
    /// Seconds with this one, and since it was last getting anywhere.
    t: f32,
    stuck: f32,
    /// Backing off for this much longer, turning this way.
    back: f32,
    way: f32,
    held: Vec<Action>,
    top: f32,
    far: f32,
    last: Vec2,
    jams: u32,
    failed: Vec<String>,
    /// Where it was saved.
    saved: Option<Vec2>,
    /// How long since you were last up and about.
    idle: f32,
}

pub fn drive(app: &mut App, secs: f32, first: usize) {
    app.insert_resource(Drive { secs, n: first, way: 1.0, ..default() }).add_systems(First, motor.after(bevy::ecs::message::MessageUpdateSystems));
}

/// Whether something as long, as wide and as slow to turn as a pickup can get 60 m from here, going
/// forwards and backwards as it likes; and how far it got.
fn way_out(colliders: &Colliders, terrain: &Terrain, at: Vec2, yaw: f32) -> (f32, bool) {
    const STRIDE: f32 = 0.8;
    const CIRCLE: f32 = 7.0;
    let fits = |at: Vec2, yaw: f32| {
        [-1.68, 0.0, 1.68].iter().all(|z| {
            let c = at - crate::drive::ahead(yaw) * *z;
            colliders.room_at(Vec3::new(c.x, terrain.height(c.x, c.y), c.y), 0.95, 1.7)
        })
    };
    let slot = |at: Vec2, yaw: f32| ((at.x * 2.0).round() as i32, (at.y * 2.0).round() as i32, (yaw.rem_euclid(TAU) / TAU * 36.0).round() as i32 % 36);
    let mut seen = HashSet::new();
    let mut open = std::collections::BinaryHeap::new();
    let mut poses = vec![(at, yaw)];
    seen.insert(slot(at, yaw));
    open.push((0u32, 0usize));
    let mut best = 0.0f32;
    // The farthest out first.
    while let Some((_, n)) = open.pop() {
        let (p, y) = poses[n];
        best = best.max(p.distance(at));
        if best > 60.0 {
            return (best, true);
        }
        for (way, turn) in [(1.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let y2 = y + turn * STRIDE / CIRCLE;
            let p2 = p + crate::drive::ahead((y + y2) / 2.0) * way * STRIDE;
            if seen.insert(slot(p2, y2)) && fits(p2, y2) {
                poses.push((p2, y2));
                open.push(((p2.distance(at) * 100.0) as u32, poses.len() - 1));
            }
        }
    }
    (best, false)
}

#[allow(clippy::too_many_arguments)]
fn motor(
    mut d: ResMut<Drive>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (binds, mut mode, driving, focus): (Res<Binds>, ResMut<UiMode>, Res<crate::drive::Driving>, Res<Focus>),
    (mut body, mut vitals): (ResMut<crate::health::Body>, ResMut<Vitals>),
    mut trucks: ParamSet<(Query<(Entity, &crate::drive::Truck, &Children)>, Query<&mut crate::drive::Truck>)>,
    (things, place, colliders, terrain): (Query<&Interactable>, crate::menu::Place, Res<Colliders>, Res<Terrain>),
    mut exit: MessageWriter<AppExit>,
) {
    let (Ok(w), Ok((mut p, mut tr))) = (window.single(), player.single_mut()) else { return };
    let d = &mut *d;
    let all = crate::drive::doors(&trucks.p0(), &things);
    if all.is_empty() {
        return;
    }
    if *mode != UiMode::Play && d.n < all.len() {
        // Shot at the wheel, most likely: say so, get up and go on to the next.
        d.idle += STEP;
        if d.idle > 5.0 && d.t > 0.0 {
            info!("DRIVE pickup {} stopped after {:.0} m at {:.0}, by {:?}: {:?}", d.n, d.far, d.last, *mode, body.parts.iter().map(|w| w.hp.round()).collect::<Vec<_>>());
            *mode = UiMode::Play;
            (d.n, d.t, d.top, d.far, d.jams, d.back, d.stuck, d.idle) = (d.n + 1, 0.0, 0.0, 0.0, 0, 0.0, 0.0, 0.0);
        }
        return;
    }
    if d.t < 1.0 {
        d.idle = 0.0;
    }
    *body = default();
    *vitals = default();
    let was = d.t;
    d.t += STEP;
    let now = d.t;
    let hits = |at: f32| was < at && now >= at;
    let mut want: Vec<Action> = Vec::new();
    let (e, _, m) = all[d.n % all.len()];
    let done = d.n >= all.len();
    if !done && driving.truck != Some(e) && d.t < 3.5 {
        // To the driver's door, and in.
        let side = Vec2::new(-m.yaw.cos(), m.yaw.sin());
        let fwd = crate::drive::ahead(m.yaw);
        let at = m.at + side * 1.75 + fwd * 0.4;
        if d.t < 2.0 {
            tr.translation = Vec3::new(at.x, m.y + 0.4, at.y);
            p.vel = Vec3::ZERO;
            if !place.ready(at) {
                d.t = 0.0;
            }
        }
        let door = m.at + side * 1.02 + fwd * 0.45;
        let to = Vec3::new(door.x, m.y + 0.85, door.y) - (tr.translation + Vec3::Y * crate::player::STAND_EYE);
        (p.yaw, p.pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.xz().length()));
        if d.t > 3.0 {
            want.push(Action::Interact);
        }
        d.last = m.at;
    } else if !done {
        if hits(4.0) && driving.truck != Some(e) {
            d.failed.push(format!("couldn't get into pickup {} at {:.0}: looking at {:?}", d.n, m.at, focus.target.is_some()));
            d.t = d.secs + 20.0;
        }
        if hits(4.2) && let Ok(mut t) = trucks.p1().get_mut(e) {
            (t.fuel, t.hp) = (60.0, 100.0);
        }
        if hits(4.6) {
            let (far, open) = way_out(&colliders, &terrain, m.at, m.yaw);
            info!("DRIVE pickup {} has a way out: {open} ({far:.0} m)", d.n);
            if !open {
                d.failed.push(format!("pickup {} is boxed in at {:.0}, {far:.0} m at most", d.n, m.at));
            }
        }
        // Towards the next one, as the crow flies.
        let to = all[(d.n + 1) % all.len()].2.at - m.at;
        let off = crate::drive::ahead(m.yaw).perp_dot(to.normalize_or_zero());
        let behind = crate::drive::ahead(m.yaw).dot(to) < 0.0;
        let speed = m.vel.length();
        if !(m.at.is_finite() && m.vel.is_finite() && m.y.is_finite()) {
            d.failed.push(format!("pickup {} has gone to {:?} {}", d.n, m.at, m.y));
            d.t = d.secs + 20.0;
        }
        d.top = d.top.max(speed);
        d.far += m.at.distance(d.last);
        d.last = m.at;
        if d.t > 6.0 && d.t < d.secs + 6.0 {
            d.back -= STEP;
            d.stuck = if speed < 0.6 { d.stuck + STEP } else { 0.0 };
            if d.stuck > 1.6 && d.back < 0.0 {
                (d.stuck, d.back, d.way) = (0.0, 1.8, -d.way);
                d.jams += 1;
            }
            if d.back > 0.0 {
                want.extend([Action::Back, if d.way > 0.0 { Action::Left } else { Action::Right }]);
            } else {
                want.push(Action::Forward);
                if behind || off.abs() > 0.12 {
                    want.push(if off > 0.0 { Action::Right } else { Action::Left });
                }
            }
        } else if d.t < d.secs + 9.0 {
            want.push(Action::Jump);
            // The door only opens once it's slowed right down.
            if d.t > d.secs + 8.5 && speed > 3.0 && d.idle < 15.0 {
                (d.t, d.idle) = (d.t - STEP, d.idle + STEP);
            }
        } else if d.t < d.secs + 9.2 {
            want.push(Action::Interact);
        }
        if hits(d.secs + 10.0) || d.t > d.secs + 20.0 {
            let mut p1 = trucks.p1();
            let t = p1.get_mut(e).unwrap();
            info!("DRIVE pickup {} from {:.0?}: {:.0} m, at best {:.0} km/h, stuck {} times, engine {:.0}%, used {:.1} l, {}", d.n, crate::drive::home(d.n), d.far, d.top * 3.6, d.jams, t.hp, 60.0 - t.fuel, if driving.truck.is_none() { "got out" } else { "STILL IN IT" });
            if driving.truck.is_some() {
                d.failed.push(format!("couldn't get out of pickup {}", d.n));
            }
            // (It steers straight at whatever's in the way, so this is only for one that hardly moves.)
            if d.secs >= 10.0 && d.far < 25.0 {
                d.failed.push(format!("pickup {} only went {:.0} m", d.n, d.far));
            }
            (d.n, d.t, d.top, d.far, d.jams, d.back, d.stuck) = (d.n + 1, 0.0, 0.0, 0.0, 0, 0.0, 0.0);
        }
    } else {
        // In the first again; save at the wheel, drive off, load.
        let m = all[0].2;
        if d.t < 2.0 {
            let side = Vec2::new(-m.yaw.cos(), m.yaw.sin());
            let at = m.at + side * 1.75;
            tr.translation = Vec3::new(at.x, m.y + 0.4, at.y);
            p.vel = Vec3::ZERO;
            if !place.ready(at) {
                d.t = 0.0;
            }
        }
        if d.t < 3.6 && driving.truck.is_none() {
            let to = Vec3::new(m.at.x, m.y + 0.85, m.at.y) + Quat::from_rotation_y(m.yaw) * Vec3::new(-1.02, 0.0, -0.45) - (tr.translation + Vec3::Y * crate::player::STAND_EYE);
            (p.yaw, p.pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.xz().length()));
            if d.t > 3.0 {
                want.push(Action::Interact);
            }
        }
        if (6.0..6.1).contains(&d.t) {
            want.push(Action::QuickSave);
            d.saved = Some(m.at);
        }
        if (7.5..12.0).contains(&d.t) {
            want.push(Action::Forward);
        }
        if (12.5..12.6).contains(&d.t) {
            want.push(Action::QuickLoad);
        }
        if d.t > 20.0 && *mode == UiMode::Play && d.t < 90.0 || d.t > 90.0 {
            let from = d.saved.unwrap_or_default();
            let me = tr.translation.xz();
            info!("DRIVE loaded: the pickup is {:.2} m from where it was saved, you're {:.1} m from it, driving: {}", m.at.distance(from), me.distance(m.at), driving.truck.is_some());
            if m.at.distance(from) > 0.5 || !(1.0..5.0).contains(&me.distance(m.at)) || driving.truck.is_some() {
                d.failed.push("loading didn't put it back".into());
            }
            info!("DRIVE finished: {} failed", d.failed.len());
            for f in &d.failed {
                info!("DRIVE FAILED {f}");
            }
            exit.write(AppExit::Success);
        }
    }
    for a in d.held.iter().filter(|a| !want.contains(a)) {
        send.set(Held::Key(binds.key(*a)), false, w);
    }
    for a in want.iter().filter(|a| !d.held.contains(a)) {
        send.set(Held::Key(binds.key(*a)), true, w);
    }
    d.held = want;
}

/// Your things, put down, picked up, died with and loaded.
#[derive(Resource, Default)]
struct Belongings {
    step: usize,
    t: f32,
    held: Vec<Action>,
    /// What everything weighed to begin with, and with the pack off.
    kg: f32,
    lay: Vec3,
    failed: u32,
    /// Somebody to go through the pockets of.
    body: Option<Entity>,
}

pub fn belongings(app: &mut App) {
    app.init_resource::<Belongings>().add_systems(First, handle.after(bevy::ecs::message::MessageUpdateSystems));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn handle(
    mut b: ResMut<Belongings>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform), Without<crate::drops::Dropped>>,
    (binds, mode, focus): (Res<Binds>, Res<UiMode>, Res<Focus>),
    (mut inv, mut body, terrain): (ResMut<Inventory>, ResMut<crate::health::Body>, Option<Res<Terrain>>),
    mut bags: Query<(&mut Transform, &mut LootBox, &Interactable), With<crate::drops::Dropped>>,
    (mut scavs, faces, mut rng): (Query<(&mut crate::ai::Scav, Option<&mut LootBox>), (Without<crate::drops::Dropped>, Without<Player>)>, Option<Res<crate::ai::ScavAssets>>, ResMut<crate::WorldRng>),
    (mut commands, mut exit): (Commands, MessageWriter<AppExit>),
    (ba, wa, mut colliders, mut slots): (Option<Res<crate::building::BuildAssets>>, Option<Res<crate::world::WorldAssets>>, ResMut<Colliders>, ResMut<crate::building::BaseGrid>),
) {
    let (Ok(w), Ok((mut p, mut tr)), Some(terrain)) = (window.single(), player.single_mut(), terrain) else { return };
    let b = &mut *b;
    // Once you're let out of the loading screen.
    if b.step == 0 && *mode != UiMode::Play || b.step == 5 && *mode == UiMode::Menu {
        return;
    }
    let was = b.t;
    b.t += STEP;
    let now = b.t;
    let at = |s: f32| was < s && now >= s;
    let mut want: Vec<Action> = Vec::new();
    let mut space = false;
    let kg = inv.weight();
    let lying: f32 = bags.iter().map(|x| x.1.grid.items.iter().map(|i| i.item.weight()).sum::<f32>()).sum();
    let mut check = |ok: bool, what: String| {
        info!("DROPS {} {what}", if ok { "ok    " } else { "FAILED" });
        b.failed += !ok as u32;
    };
    // Eyes on the nearest thing lying there.
    let near = bags.iter().min_by(|a, c| a.0.translation.distance(tr.translation).total_cmp(&c.0.translation.distance(tr.translation))).map(|x| x.0.translation);
    // And the nearest to where you fell this time: what you dropped before is still where it was.
    let laid = bags.iter().map(|x| x.0.translation).min_by(|a, c| a.distance(b.lay).total_cmp(&c.distance(b.lay)));
    if let Some(n) = near {
        let to = n + Vec3::Y * 0.3 - (tr.translation + Vec3::Y * p.eye());
        (p.yaw, p.pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.xz().length()));
    }
    let mut next = false;
    match b.step {
        0 => {
            if at(3.0) {
                tr.translation = Vec3::new(0.0, terrain.height(0.0, 14.0) + 0.3, 14.0);
                *inv = crate::level::kit(24);
            }
            if at(4.0) {
                b.kg = kg;
                next = true;
            }
        }
        // The pack, off and on.
        1 => {
            if (0.2..0.3).contains(&b.t) || (0.4..0.5).contains(&b.t) {
                want.push(Action::DropPack);
            }
            if at(1.5) {
                check(inv.backpack.is_none() && bags.iter().len() == 1, format!("pack off: {kg:.1} of {:.1} kg on you, {} lying there", b.kg, bags.iter().len()));
            }
            if (2.0..2.1).contains(&b.t) {
                want.push(Action::Interact);
            }
            if at(4.0) {
                check((kg - b.kg).abs() < 0.01 && bags.is_empty(), format!("pack on again: {kg:.2} of {:.2} kg (looking at {:?})", b.kg, focus.target.as_ref().map(|f| &f.2)));
                next = true;
            }
        }
        // The rifle, down and up again.
        2 => {
            if at(0.2) {
                let gun = inv.slots[0].take().expect("a rifle in the kit");
                inv.hands = None;
                crate::drops::drop_at(&mut commands, tr.translation, vec![gun]);
            }
            if at(1.2) {
                check(bags.iter().len() == 1 && bags.iter().all(|x| x.1.grid.items.len() == 1 && x.0.translation.distance(tr.translation) < 1.6), format!("rifle down: {:?}", bags.iter().map(|x| x.2.label.clone()).collect::<Vec<_>>()));
            }
            if (2.0..2.1).contains(&b.t) {
                want.push(Action::Interact);
            }
            if at(4.0) {
                check((kg - b.kg).abs() < 0.01 && bags.is_empty() && inv.slots[0].is_some(), format!("rifle back: {kg:.2} of {:.2} kg", b.kg));
                next = true;
            }
        }
        // Killed, up again at home, saved.
        3 => {
            if at(0.2) {
                body.part_mut(crate::health::Part::Chest).hp = 0.0;
                b.lay = tr.translation;
            }
            if at(2.0) {
                check(*mode == UiMode::Dead, "killed".into());
            }
            space = (3.0..3.1).contains(&b.t);
            if at(5.0) {
                let pouch: f32 = inv.pouch.items.iter().map(|i| i.item.weight()).sum();
                check(*mode == UiMode::Play && (lying - b.kg).abs() < 0.01 + pouch, format!("got up; {lying:.2} of {:.2} kg is where you fell", b.kg));
            }
            if (6.0..6.1).contains(&b.t) {
                want.push(Action::QuickSave);
            }
            if at(8.0) {
                next = true;
            }
        }
        // Something else goes missing after the save, and comes back with it.
        4 => {
            if at(0.2) {
                for (_, mut l, _) in &mut bags {
                    l.grid.items.clear();
                }
            }
            if at(2.0) {
                check(bags.is_empty(), "the bag goes when it's empty".into());
            }
            if (3.0..3.1).contains(&b.t) {
                want.push(Action::QuickLoad);
            }
            if at(12.0) {
                check(bags.iter().len() == 1 && (lying - b.kg).abs() < 0.5, format!("loaded: {} bag, {lying:.2} of {:.2} kg in it, {:.1} m from where you fell", bags.iter().len(), b.kg, near.map_or(-1.0, |n| n.distance(b.lay))));
                next = true;
            }
        }
        // In a house of your own: killed again on its floor, saved, loaded, and it's all within reach.
        5 => {
            let cell = crate::building::CELL;
            let (i, j) = (12, 8);
            let mid = Vec3::new((i as f32 + 0.5) * cell, 0.0, (j as f32 + 0.5) * cell);
            if at(0.2) {
                let (Some(ba), Some(wa)) = (&ba, &wa) else { return };
                use crate::building::{Make, Piece, Slot};
                let top = (0..9).map(|k| terrain.height(mid.x + (k % 3 - 1) as f32 * cell * 0.5, mid.z + (k / 3 - 1) as f32 * cell * 0.5)).fold(f32::MIN, f32::max) + 0.9;
                for (piece, slot, pos) in [(Piece::Foundation, Slot::Cell(i, j), mid.with_y(top)), (Piece::Floor, Slot::Roof(i, j), mid.with_y(top + crate::building::WALL_H)), (Piece::Wall, Slot::Edge(i, j, 0), Vec3::new(mid.x, top, j as f32 * cell))] {
                    let s = crate::save::StructureSave { piece, pos: pos.to_array(), yaw: 0.0, depth: 2.0, slot, hp: 500.0, make: Make::Wood, fill: 0.0, on: false, storage: None };
                    s.raise(&mut commands, ba, wa, &mut colliders, &mut slots);
                }
                tr.translation = mid.with_y(top + 0.05);
                p.vel = Vec3::ZERO;
                *inv = crate::level::kit(24);
            }
            if at(1.2) {
                b.lay = tr.translation;
                check(tr.translation.y > terrain.height(mid.x, mid.z) + 0.5, format!("standing in your house, {:.2} up", tr.translation.y - terrain.height(mid.x, mid.z)));
                body.part_mut(crate::health::Part::Chest).hp = 0.0;
            }
            space = (3.0..3.1).contains(&b.t);
            if at(2.8) {
                check(*mode == UiMode::Dead, format!("killed there, at {:.1} ({:?}, chest {:.0})", tr.translation, *mode, body.part(crate::health::Part::Chest).hp));
            }
            if at(5.0) {
                check(laid.is_some_and(|n| n.distance(b.lay) < 0.4), format!("your gear is on the floor: {:.2} from where you fell ({:?})", laid.map_or(-1.0, |n| n.distance(b.lay)), bags.iter().map(|x| x.0.translation).collect::<Vec<_>>()));
            }
            if (6.0..6.1).contains(&b.t) {
                want.push(Action::QuickSave);
            }
            if (8.0..8.1).contains(&b.t) {
                want.push(Action::QuickLoad);
            }
            if at(16.0) {
                check(laid.is_some_and(|n| n.distance(b.lay) < 0.4), format!("and after loading: {:.2} from there", laid.map_or(-1.0, |n| n.distance(b.lay))));
                tr.translation = b.lay + Vec3::new(0.0, 0.05, 1.1);
                // As it was in saves from before demo build 31: down in the foundations.
                for mut x in &mut bags {
                    x.0.translation.y = terrain.height(b.lay.x, b.lay.z);
                }
            }
            if at(18.0) {
                check(focus.target.as_ref().is_some_and(|f| f.2.starts_with("Get your gear")), format!("within reach: {:?}", focus.target.as_ref().map(|f| &f.2)));
                next = true;
            }
        }
        // Shot, and everything taken off them.
        6 => {
            if at(0.2) {
                let Some(faces) = &faces else { return };
                let at = tr.translation + Vec3::new(4.0, 0.0, 0.0);
                b.body = Some(crate::ai::spawn_scav(&mut commands, faces, &terrain, at, at, false, &mut rng.0));
            }
            if at(1.0)
                && let Some(mut s) = b.body.and_then(|e| scavs.get_mut(e).ok())
            {
                s.0.hp = 0.0;
            }
            if at(6.0) {
                let on = b.body.and_then(|e| scavs.get_mut(e).ok()).and_then(|s| s.1);
                check(on.as_ref().is_some_and(|b| !b.grid.items.is_empty()), format!("a body with {} things on it", on.as_ref().map_or(0, |b| b.grid.items.len())));
                if let Some(mut on) = on {
                    on.grid.items.truncate(1);
                }
            }
            if at(10.0) {
                let on = b.body.and_then(|e| scavs.get_mut(e).ok()).and_then(|s| s.1);
                check(on.is_some(), "still there with one thing left on it".into());
                if let Some(mut on) = on {
                    on.grid.items.clear();
                }
            }
            if at(14.0) {
                check(b.body.is_some_and(|e| scavs.get(e).is_err()), "gone once it's empty".into());
                next = true;
            }
        }
        _ => {
            info!("DROPS finished: {} failed", b.failed);
            exit.write(AppExit::Success);
        }
    }
    if next {
        (b.step, b.t) = (b.step + 1, 0.0);
    }
    for a in b.held.iter().filter(|a| !want.contains(a)) {
        send.set(Held::Key(binds.key(*a)), false, w);
    }
    for a in want.iter().filter(|a| !b.held.contains(a)) {
        send.set(Held::Key(binds.key(*a)), true, w);
    }
    b.held = want;
    if *mode == UiMode::Dead {
        send.set(Held::Key(KeyCode::Space), space, w);
    }
}

/// What to get up to at the nearest of them to a place.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Try {
    Sleep,
    /// The container with this name.
    Open(&'static str),
}

const TRIES: [(Vec2, Try); 8] = [
    (Vec2::new(0.0, -5.0), Try::Open("Crate")),
    (Vec2::new(0.0, -5.0), Try::Open("Suitcase")),
    (Vec2::new(0.0, -5.0), Try::Open("Toolbox")),
    (Vec2::new(0.0, -5.0), Try::Open("Desk")),
    (Vec2::new(0.0, -5.0), Try::Sleep),
    (Vec2::new(-25.5, 87.7), Try::Sleep),
    (Vec2::new(-7051.8, -6603.8), Try::Sleep),
    (Vec2::new(-6881.1, -6671.5), Try::Sleep),
];

/// The one with somebody living there who'd have to go first.
const OCCUPIED: usize = 5;

/// Beds and boxes (`HOLDOUT_MONKEY=beds`).
#[derive(Resource, Default)]
struct Beds {
    n: usize,
    /// 0 on the way there, 1 finding a side to stand at, 2 doing it.
    stage: u8,
    side: u32,
    t: f32,
    what: Option<Entity>,
    held: Vec<KeyCode>,
    said: Vec<&'static str>,
    /// The last thing the game told you.
    heard: String,
    failed: u32,
}

pub fn beds(app: &mut App) {
    app.init_resource::<Beds>().add_systems(First, turn_in.after(bevy::ecs::message::MessageUpdateSystems));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn turn_in(
    mut b: ResMut<Beds>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (binds, mode, focus): (Res<Binds>, Res<UiMode>, Res<Focus>),
    (mut body, mut vitals, mut clock): (ResMut<crate::health::Body>, ResMut<Vitals>, ResMut<crate::sky::DayClock>),
    (terrain, place): (Option<Res<Terrain>>, crate::menu::Place),
    things: Query<(Entity, &Interactable, &GlobalTransform, Option<&LootBox>)>,
    mut told: MessageReader<crate::Notify>,
    mut scavs: Query<(&mut crate::ai::Scav, &Transform), Without<Player>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Ok(w), Ok((mut p, mut tr)), Some(terrain)) = (window.single(), player.single_mut(), terrain) else { return };
    let b = &mut *b;
    if let Some(n) = told.read().last() {
        b.heard = n.0.clone();
    }
    if b.n == 0 && b.stage == 0 && *mode != UiMode::Play {
        return;
    }
    let Some(&(spot, what)) = TRIES.get(b.n) else {
        info!("BEDS finished: {} failed", b.failed);
        exit.write(AppExit::Success);
        return;
    };
    let was = b.t;
    b.t += STEP;
    let now = b.t;
    let at = |s: f32| was < s && now >= s;
    let during = |s: f32| (s..s + 0.12).contains(&now);
    let mut want: Vec<KeyCode> = Vec::new();
    let mut done: Option<Result<String, String>> = None;
    (*body, *vitals) = default();
    match b.stage {
        0 => {
            if at(STEP * 0.5) {
                tr.translation = Vec3::new(spot.x, terrain.height(spot.x, spot.y) + 0.5, spot.y);
                p.vel = Vec3::ZERO;
                clock.t = 22.0 / 24.0;
            }
            let near = things.iter().filter(|t| match what {
                Try::Sleep => t.1.kind == Interact::Bunk,
                Try::Open(name) => t.3.is_some_and(|l| l.name == name),
            });
            let near = near.map(|t| (t.0, t.2.translation().xz().distance(spot))).filter(|t| t.1 < 60.0).min_by(|a, c| a.1.total_cmp(&c.1));
            if now > 3.0 && place.ready(spot) && let Some((e, _)) = near {
                (b.what, b.stage, b.side, b.t) = (Some(e), 1, 0, 0.0);
            } else if now > 90.0 {
                done = Some(Err("nothing like it there".into()));
            }
        }
        1 => {
            let Some(t) = b.what.and_then(|e| things.get(e).ok()) else {
                (b.stage, b.t) = (0, 0.0);
                return;
            };
            let to = t.2.translation();
            if at(STEP * 0.5) {
                let by = to.xz() + Vec2::from_angle(b.side as f32 * 0.7) * if b.side > 8 { 1.5 } else { 1.1 };
                tr.translation = Vec3::new(by.x, (to.y - 0.3).max(terrain.height(by.x, by.y)) + 0.05, by.y);
                p.vel = Vec3::ZERO;
            }
            let d = to - (tr.translation + Vec3::Y * crate::player::STAND_EYE);
            (p.yaw, p.pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.xz().length()));
            if now > 0.7 {
                if focus.target.as_ref().is_some_and(|f| Some(f.0) == b.what) {
                    (b.stage, b.t) = (2, 0.0);
                    b.said.clear();
                } else if b.side > 17 {
                    done = Some(Err(format!("can't get at it from any side, at {to:.1}")));
                } else {
                    (b.side, b.t) = (b.side + 1, 0.0);
                }
            }
        }
        _ => {
            // Whoever lives here is seen to first, as you'd have to.
            if what == Try::Sleep && b.n == OCCUPIED {
                for (mut s, _) in scavs.iter_mut().filter(|(s, t)| !s.dead && t.translation.distance(tr.translation) < 60.0) {
                    s.dead = true;
                }
            }
            let esc = KeyCode::Escape;
            if during(0.1) {
                want.push(binds.key(Action::Interact));
            }
            let mut check = |ok: bool, what: &'static str| {
                if !ok {
                    b.said.push(what);
                }
            };
            if let Try::Open(_) = what {
                if at(2.5) {
                    check(*mode == UiMode::Inventory, "doesn't open");
                }
                // Escape shuts the box; again, and it's the menu; again, and you're playing.
                if during(3.0) || during(4.5) || during(6.0) {
                    want.push(esc);
                }
                if at(4.2) {
                    check(*mode == UiMode::Play, "Escape doesn't just shut it");
                }
                if at(5.7) {
                    check(*mode == UiMode::Menu, "a second Escape doesn't bring up the menu");
                }
                if at(7.5) {
                    check(*mode == UiMode::Play, "a third Escape doesn't go back to the game");
                    let n = b.what.and_then(|e| things.get(e).ok()).and_then(|t| t.3).map_or(0, |l| l.grid.items.len());
                    done = Some(if b.said.is_empty() { Ok(format!("opened, {n} things in it, and shut with Escape")) } else { Err(b.said.join(", ")) });
                }
            } else {
                if at(1.5) && *mode != UiMode::Asleep {
                    done = Some(Err(format!("won't let you sleep ({:?})", b.heard)));
                }
                if now > 1.6 && *mode == UiMode::Play {
                    let h = clock.t * 24.0;
                    done = Some(if (5.0..8.0).contains(&h) { Ok(format!("slept from 22:00 to {h:.1} in {now:.0} s")) } else { Err(format!("woke at {h:.1}")) });
                } else if now > 60.0 {
                    done = Some(Err("never woke up".into()));
                }
            }
        }
    }
    if let Some(end) = done {
        match end {
            Ok(s) => info!("BEDS ok     {what:?} at {spot:.0}: {s}"),
            Err(s) => {
                b.failed += 1;
                info!("BEDS FAILED {what:?} at {spot:.0}: {s}");
            }
        }
        (b.n, b.stage, b.t) = (b.n + 1, 0, 0.0);
        want.clear();
    }
    for k in b.held.iter().filter(|k| !want.contains(k)) {
        send.set(Held::Key(*k), false, w);
    }
    for k in want.iter().filter(|k| !b.held.contains(k)) {
        send.set(Held::Key(*k), true, w);
    }
    b.held = want;
}

/// Second thoughts (`HOLDOUT_MONKEY=build`).
#[derive(Resource, Default)]
struct Rethink {
    n: usize,
    t: f32,
    held: Vec<Held>,
    /// The middle of the floor, with its y on the ground there.
    mid: Vec3,
    /// What you had to begin with.
    had: Vec<(ItemId, u32)>,
    heard: String,
    stood: usize,
    failed: u32,
}

pub fn rethink(app: &mut App) {
    app.init_resource::<Rethink>().add_systems(First, think_again.after(bevy::ecs::message::MessageUpdateSystems));
}

/// One thing after another: where to look from the middle of the floor, and what to do there.
#[derive(Clone, Copy, Debug)]
enum Work {
    Put(crate::building::Piece),
    Better,
    /// Shut the menu, save, load, and open it again.
    Later,
    Down,
    Hew,
}

const FLOOR: Vec3 = Vec3::new(0.0, 0.0, 1.3);
const EDGE: Vec3 = Vec3::new(0.0, 0.3, 1.45);
const FACE: Vec3 = Vec3::new(0.0, 1.3, 1.5);
const ASIDE: Vec3 = Vec3::new(1.6, 0.1, 3.3);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn think_again(
    mut b: ResMut<Rethink>,
    mut send: Send,
    window: Query<Entity, With<PrimaryWindow>>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (binds, mode, colliders): (Res<Binds>, Res<UiMode>, Res<Colliders>),
    (mut inv, mut body, mut vitals, terrain): (ResMut<Inventory>, ResMut<crate::health::Body>, ResMut<Vitals>, Option<Res<Terrain>>),
    mut build: ResMut<crate::building::BuildState>,
    built: Query<&crate::building::Structure>,
    lying: Query<&LootBox, With<crate::drops::Dropped>>,
    mut told: MessageReader<crate::Notify>,
    mut exit: MessageWriter<AppExit>,
) {
    use crate::building::{PIECES, Piece};
    const WORK: [(Work, Vec3); 22] = [
        (Work::Put(Piece::Foundation), FLOOR),
        (Work::Put(Piece::Doorway), EDGE),
        (Work::Put(Piece::Door), EDGE),
        (Work::Better, FACE),
        (Work::Better, FACE),
        (Work::Put(Piece::Storage), ASIDE),
        (Work::Later, FACE),
        (Work::Down, ASIDE),
        (Work::Down, FACE),
        (Work::Put(Piece::Door), EDGE),
        (Work::Better, FACE),
        // (The floor, and all that stands on it.)
        (Work::Down, Vec3::new(0.0, 0.12, 1.5)),
        (Work::Put(Piece::Foundation), FLOOR),
        (Work::Put(Piece::Wall), EDGE),
        (Work::Better, FACE),
        (Work::Put(Piece::Storage), ASIDE),
        (Work::Later, FACE),
        (Work::Hew, FACE),
        (Work::Hew, Vec3::new(0.0, 0.12, 1.5)),
        (Work::Hew, ASIDE),
        (Work::Put(Piece::Foundation), FLOOR),
        (Work::Down, Vec3::new(0.0, 0.12, 1.5)),
    ];
    let (Ok(w), Ok((mut p, mut tr)), Some(terrain)) = (window.single(), player.single_mut(), terrain) else { return };
    let b = &mut *b;
    for n in told.read() {
        b.heard += &n.0;
        b.heard += ". ";
    }
    if b.n == 0 && *mode != UiMode::Play || *mode == UiMode::Menu {
        return;
    }
    let (was, now) = (b.t, b.t + STEP);
    b.t = now;
    let at = |s: f32| was < s && now >= s;
    let during = |s: f32| (s..s + 0.1).contains(&now);
    let mut want: Vec<Held> = Vec::new();
    let key = |a: Action| Held::Key(binds.key(a));
    let mut done: Option<Result<String, String>> = None;
    (*body, *vitals) = default();
    let yours = built.iter().filter(|s| s.player_built).count();
    if b.n == 0 {
        if at(4.0) {
            // Somewhere level with nothing on it.
            let cell = crate::building::CELL;
            let spots = (-12..12).flat_map(|i| (-12..12).map(move |j| (Vec2::new(i as f32, j as f32) + 0.5) * cell));
            let level = |c: &Vec2| {
                let h: Vec<f32> = (0..25).map(|k| terrain.height(c.x + (k % 5 - 2) as f32 * 1.4, c.y + (k / 5 - 1) as f32 * 1.4)).collect();
                h.iter().cloned().fold(f32::MIN, f32::max) - h.iter().cloned().fold(f32::MAX, f32::min)
            };
            let best = spots.filter(|c| colliders.near(*c, 6.0).is_empty() && crate::folk::ROUND_THE_SHELTER.iter().all(|f| f.1.distance(*c) > 14.0)).min_by(|a, c| level(a).total_cmp(&level(c))).expect("somewhere level");
            b.mid = Vec3::new(best.x, terrain.height(best.x, best.y), best.y);
            info!("BUILD at {:.1}, {:.2} m from level", b.mid, level(&best));
            *inv = Inventory::starter();
            let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
            for r in [crate::items::GridRef::Backpack, crate::items::GridRef::Rig] {
                if let Some(g) = inv.grid_mut(r) {
                    g.items.clear();
                }
            }
            for (id, n) in PIECES.iter().filter(|p| matches!(p, Piece::Foundation | Piece::Doorway | Piece::Door | Piece::Wall | Piece::Storage)).flat_map(|p| p.worth(crate::building::Make::Stone)) {
                let mut n = n as u32 * 2;
                while n > 0 {
                    let some = n.min(id.def().stack.max(1) as u32);
                    if inv.add(Item::new(id, some as u16)).is_some() {
                        info!("BUILD no room for {} {}", some, id.def().name);
                    }
                    n -= some;
                }
            }
            tr.translation = Vec3::new(b.mid.x, terrain.height(b.mid.x, b.mid.z + 2.9) + 0.1, b.mid.z + 2.9);
        }
        if at(4.5) {
            let tally = |id: ItemId| (id, inv.count(id));
            b.had = PIECES.iter().flat_map(|p| p.worth(crate::building::Make::Armour)).map(|c| tally(c.0)).collect();
            b.had.sort_by_key(|c| format!("{:?}", c.0));
            b.had.dedup();
            want.push(key(Action::BuildMode));
        }
        if at(6.0) {
            (b.n, b.t) = (1, 0.0);
        }
    } else if let Some(&(what, look)) = WORK.get(b.n - 1) {
        let mut look = b.mid + look;
        look.y += terrain.height(look.x, look.z) - b.mid.y;
        let to = look - (tr.translation + Vec3::Y * p.eye());
        (p.yaw, p.pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.xz().length()));
        let over = build.over.map(|o| format!("{:?} of {:?}", o.piece, o.make));
        match what {
            Work::Put(piece) => {
                build.sel = PIECES.iter().position(|q| *q == piece).unwrap();
                if during(0.5) {
                    want.push(Held::Mouse(MouseButton::Left));
                }
                if at(0.45) {
                    b.stood = yours;
                }
                if at(1.2) {
                    done = Some(if yours == b.stood + 1 { Ok(format!("{yours} standing")) } else { Err(format!("not put up: {:?} {:?}", build.reason, build.fail)) });
                }
            }
            Work::Better => {
                if during(0.5) {
                    want.push(key(Action::Upgrade));
                }
                if at(1.2) {
                    done = Some(if build.over.is_some_and(|o| o.make != crate::building::Make::Wood) { Ok(over.unwrap()) } else { Err(format!("{over:?} {:?}", build.fail)) });
                }
            }
            Work::Later => {
                if during(0.3) || during(10.0) {
                    want.push(key(Action::BuildMode));
                }
                if during(1.0) {
                    want.push(key(Action::QuickSave));
                }
                if during(3.0) {
                    want.push(key(Action::QuickLoad));
                }
                if at(11.0) {
                    done = Some(if yours > 1 && build.active { Ok(format!("loaded, {yours} standing, looking at {over:?}")) } else { Err(format!("{yours} standing after loading, menu open: {}", build.active)) });
                }
            }
            Work::Down => {
                if during(0.5) {
                    want.push(key(Action::Demolish));
                }
                if at(1.2) {
                    done = Some(if b.heard.contains("taken down") { Ok(b.heard.clone()) } else { Err(format!("looking at {over:?}: {:?} {}", build.fail, b.heard)) });
                }
            }
            Work::Hew => {
                if during(0.1) && build.active {
                    want.push(key(Action::BuildMode));
                }
                if during(0.6) && inv.hands.and_then(|u| inv.find(u)).is_none_or(|i| i.id != ItemId::Hatchet) {
                    want.push(key(Action::Hatchet));
                }
                if now > 2.0 {
                    want.push(Held::Mouse(MouseButton::Left));
                }
                if b.heard.contains("taken down") {
                    done = Some(Ok(format!("{} ({now:.0} s)", b.heard)));
                } else if now > 40.0 {
                    done = Some(Err(format!("still up after {now:.0} s: {:?}", b.heard)));
                }
            }
        }
        if let Some(end) = done {
            match end {
                Ok(s) => info!("BUILD ok     {what:?}: {s}"),
                Err(s) => {
                    b.failed += 1;
                    info!("BUILD FAILED {what:?}: {s}");
                }
            }
            (b.n, b.t, b.heard) = (b.n + 1, 0.0, String::new());
            want.clear();
            // From chopping back to the menu.
            if matches!(what, Work::Hew) && !matches!(WORK.get(b.n - 1), Some((Work::Hew, _))) {
                want.push(key(Action::BuildMode));
            }
        }
    } else if at(1.0) {
        for (id, n) in &b.had {
            let here = inv.count(*id) + lying.iter().map(|l| l.grid.count(*id)).sum::<u32>();
            if here != *n {
                b.failed += 1;
                info!("BUILD FAILED {n} {} to begin with, {here} at the end", id.def().name);
            }
        }
        if yours > 0 {
            b.failed += 1;
            info!("BUILD FAILED {yours} still standing");
        }
        info!("BUILD finished: {} failed, {} kinds of material counted", b.failed, b.had.len());
        exit.write(AppExit::Success);
    }
    for k in b.held.iter().filter(|k| !want.contains(k)) {
        send.set(*k, false, w);
    }
    for k in want.iter().filter(|k| !b.held.contains(k)) {
        send.set(*k, true, w);
    }
    b.held = want;
}
