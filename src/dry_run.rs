//! `HOLDOUT_MONKEY=tasks[,<part of an id>]` goes to every place a task sends you, one after the
//! other, and does what's asked there with the same keys a player would use: leaves things, works
//! on things, holds the ground, goes through the cupboards, and counts whoever's there to be shot.
//! Last, it saves in a far town, goes home, loads, and looks whether everything's as it was.
//! `HOLDOUT_MONKEY=walk,<x>/<z>` walks about there for two minutes instead, and says how long the
//! processor takes over a frame.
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
    out_of_reach: u32,
    /// Which cupboard was emptied, and where from.
    emptied: Option<(crate::mason::Stocked, Vec3)>,
    keys: Vec<(KeyCode, u32)>,
    frame: u32,
    failed: Vec<String>,
}

pub fn plugin(app: &mut App, only: &str) {
    app.insert_resource(DryRun { goals: Vec::new(), n: 0, stage: Stage::Go, t: 0.0, all: 0.0, before: 0, met: default(), nearest: f32::MAX, tried: default(), opened: 0, out_of_reach: 0, emptied: None, keys: Vec::new(), frame: 0, failed: Vec::new() })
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
    (binds, mut mode, focus, errands): (Res<Binds>, ResMut<UiMode>, Res<Focus>, Res<Errands>),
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
    }
    if r.goals.is_empty() {
        r.goals = (0..story.defs.len()).filter(|i| only.0.split('+').any(|p| story.defs[*i].id.contains(p))).flat_map(|i| story.defs[i].objectives.iter().enumerate().filter(|(_, o)| o.spot().is_some() && !matches!(o, Objective::Search { .. })).map(move |(k, _)| (i, k)).collect::<Vec<_>>()).collect();
        info!("DRY {} goals to try", r.goals.len());
    }
    let mut press = |a: Action, frames: u32, keys: &mut Vec<(KeyCode, u32)>, send: &mut Send| {
        let k = binds.key(a);
        if !keys.iter().any(|x| x.0 == k) {
            send.set(Held::Key(k), true, w);
            keys.push((k, frame + frames));
        }
    };
    r.t += STEP;
    r.all += STEP;
    let mut put = |tr: &mut Transform, p: &mut Player, at: Vec3| {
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
                let to = if matches!(o, Objective::Kill { .. }) { Vec2::new(round.x, round.y + round.z + 40.0) } else { round.xy() };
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
                    _ => Ok(format!("key held {:.1} s of {secs}", r.t)),
                });
            } else if r.t > secs + 6.0 {
                done = Some(Err(format!("held the key {:.0} s and nothing came of it ({:?}, busy: {:?})", r.t, *mode, errands.busy())));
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
            } else if r.t > secs + 30.0 {
                done = Some(Err(format!("held {:.0} s and only {} of {secs} counted", r.t, story.progress[g.0][g.1])));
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
                if b.3.hidden.is_empty() && r.t > 0.5 && *mode == UiMode::Inventory && r.t < 15.0 {
                    if let Some(s) = b.4 {
                        r.emptied = Some((*s, me));
                    }
                    b.3.grid.items.clear();
                    press(Action::Inventory, 3, &mut r.keys, &mut send);
                }
            }
            if *mode == UiMode::Play && r.t > 0.5 {
                (r.stage, r.t) = (Stage::Pick, 0.0);
            } else if r.t > 30.0 {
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

#[allow(clippy::too_many_arguments)]
fn stroll(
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
        if k.said == 4 {
            exit.write(AppExit::Success);
        }
    }
}
