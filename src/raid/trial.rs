//! `HOLDOUT_MONKEY=raid,runner` or `raid,hunter`: two games that go on raids by themselves, against
//! a real server. The first time in, the runner looks through a cupboard, cuts down a
//! tree and gets out with what that came to. The second, the hunter's waiting for them.
//! `raid,scavs` is one that goes after whoever lives there, and through their pockets.
//! `raid,ann` and `raid,bo` stay out of them: they trade, build, start a guild and call on each other
//! (evening.rs).
//! `raid,doer` does whatever it's been sent there to do (sights.rs) and then leaves by the way out in
//! HOLDOUT_WAY, by its number, switch and all.
//! `raid,see` is drawn, for having a look: the page for choosing, going in, the nearest way out, the map.

use super::*;
use crate::{monkey::{Held, Send}, nav::{Nav, Route}, physics::Colliders, settings::{Action, Binds}, terrain::Terrain};

#[derive(PartialEq, Clone, Copy, Debug)]
enum Doing {
    Dialling,
    Home,
    Entering,
    Looting,
    Cutting,
    Leaving,
    Hunting,
    Robbing,
    /// Only there to see what goes on.
    Sitting,
    /// What the traders want.
    Errands,
    /// Off to the switch for the way out.
    Switching,
    Done,
}

#[derive(Resource)]
struct Trial {
    hunter: bool,
    /// After scavs, not people.
    scavs: bool,
    /// Going in to stand about.
    sits: bool,
    /// Going in for the traders, and out by this one.
    does: bool,
    way: Option<u8>,
    /// In a squad with somebody, and whether it's them who's leading (`HOLDOUT_SQUAD=lead:bo`, `with:ann`).
    pal: Option<(bool, String)>,
    doing: Doing,
    since: std::time::Instant,
    beat: std::time::Instant,
    said: f32,
    raids: u32,
    route: Route,
    /// What's been tried and couldn't be got at.
    dull: Vec<Entity>,
    aim: Option<Entity>,
    opened: f32,
    had: Vec<ItemId>,
    shots: u32,
    /// Where they came in.
    from: Vec3,
    /// Where whoever's hunted was last seen.
    seen: Option<Vec3>,
}

pub fn plugin(app: &mut App, how: &str) {
    if let (true, Ok(file)) = (how == "see", std::env::var("HOLDOUT_HIDEOUT")) {
        app.add_systems(First, at_home(file));
        return;
    }
    if let "ann" | "bo" = how {
        return super::evening::plugin(app, how == "ann");
    }
    if how == "see" {
        app.add_systems(First, see.after(bevy::ecs::message::MessageUpdateSystems));
        return;
    }
    let now = std::time::Instant::now();
    app.insert_resource(Trial { hunter: how != "runner", scavs: how == "scavs", sits: how == "sit", does: how == "doer", way: std::env::var("HOLDOUT_WAY").ok().and_then(|v| v.parse().ok()), pal: std::env::var("HOLDOUT_SQUAD").ok().and_then(|v| v.split_once(':').map(|(how, who)| (how == "lead", who.to_string()))), doing: Doing::Dialling, since: now, beat: now, said: 0.0, raids: 0, route: default(), dull: Vec::new(), aim: None, opened: 0.0, had: Vec::new(), shots: 0, from: Vec3::ZERO, seen: None })
        .add_systems(First, attend.after(bevy::ecs::message::MessageUpdateSystems));
}

fn pick(g: &mut Grid, uid: u32) -> Option<Item> {
    let n = g.items.iter().position(|p| p.item.uid == uid)?;
    Some(g.items.remove(n).item)
}

/// One of those out of your bags.
fn unpack(inv: &mut Inventory, id: ItemId) -> Option<Item> {
    let uid = inv.first_of(id)?;
    let bags = [inv.rig.as_mut(), inv.backpack.as_mut()].into_iter().flatten().map(|r| &mut r.1);
    [&mut inv.pockets].into_iter().chain(bags).find_map(|g| pick(g, uid))
}

impl Trial {
    fn go(&mut self, d: Doing) {
        info!("RAID {:?} after {:.0} s: now {d:?}", self.doing, self.since.elapsed().as_secs_f32());
        (self.doing, self.since, self.aim, self.opened, self.said) = (d, std::time::Instant::now(), None, 0.0, 0.0);
        self.route = default();
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn attend(
    mut commands: Commands,
    mut k: ResMut<Trial>,
    line: Option<Res<Line>>,
    (mut raids, mut kept, mut menu, mut mode, mut looting): (ResMut<Raids>, ResMut<Kept>, ResMut<Menu>, ResMut<UiMode>, ResMut<Looting>),
    (mut inv, body, pals): (ResMut<Inventory>, Res<Body>, Res<crate::coop::Friends>),
    mut you: Query<(&mut Player, &Transform), Without<Scav>>,
    others: Query<(Entity, &Scav, &Transform)>,
    mut boxes: Query<(Entity, &mut LootBox, &GlobalTransform, Option<&Stocked>, Option<&RaidBag>, Has<Locked>, Has<StashBox>)>,
    (terrain, colliders, mut nav): (Option<Res<Terrain>>, Res<Colliders>, ResMut<Nav>),
    (window, trees): (Query<Entity, With<bevy::window::PrimaryWindow>>, Query<(Entity, &ResourceNode, &Transform), (With<Planted>, Without<Depleted>)>),
    (mut send, binds, mut arm, hands): (Send, Res<Binds>, ResMut<crate::grenade::Arm>, Res<crate::weapons::Hands>),
    mut end: MessageWriter<AppExit>,
) {
    // No faster than somebody with a screen would see it.
    let step = std::time::Duration::from_secs_f32(1.0 / 60.0);
    std::thread::sleep(step.saturating_sub(k.beat.elapsed()));
    let dt = k.beat.elapsed().as_secs_f32().min(0.1);
    k.beat = std::time::Instant::now();
    let (Ok((mut p, tr)), Ok(w), Some(terrain)) = (you.single_mut(), window.single(), terrain) else { return };
    let t = k.since.elapsed().as_secs_f32();
    let at = tr.translation;
    let forward = Held::Key(binds.key(Action::Forward));
    let k = &mut *k;
    let friend = others.iter().filter(|(_, s, t)| s.afar.is_some_and(|a| (a.id != 0) == k.scavs) && !s.dead && t.translation.y > -1000.0).min_by(|a, b| a.2.translation.distance(at).total_cmp(&b.2.translation.distance(at))).map(|o| (o.0, o.2.translation));
    // A supply drop's worth leaving off for.
    if matches!(k.doing, Doing::Looting | Doing::Cutting) && boxes.iter().any(|b| b.4.is_some() && b.1.name == crate::airdrop::NAME) {
        info!("RAID a crate's come down");
        k.go(Doing::Robbing);
    }
    if t > k.said {
        k.said = t + 5.0;
        info!("RAID {:?} {t:.0} s, at {:.1?}, health {:.0}, {} things, line {:?}, them {:.1?}, with {:.0?}, {:?} {:?}", k.doing, at.to_array(), body.overall(), inv.pockets.items.len(), raids.link, friend.map(|f| f.1.to_array()), pals.standing().iter().filter(|s| !s.0.is_empty()).map(|s| (s.0, s.1.map(|a| a.distance(at)))).collect::<Vec<_>>(), *mode, menu.screen);
    }
    if t > if matches!(k.doing, Doing::Sitting | Doing::Leaving) { 3600.0 } else { 600.0 } {
        error!("RAID stuck {:?}", k.doing);
        end.write(AppExit::error());
        return;
    }
    // Walk that way by whatever way round there is. True once there.
    let mut walk = |send: &mut Send, k: &mut Trial, p: &mut Player, to: Vec3, near: f32| {
        let there = at.xz().distance(to.xz()) < near;
        let way = k.route.steer(at, to, dt, &mut nav, (&colliders, &terrain)).unwrap_or(to - at);
        p.yaw = (-way.x).atan2(-way.z);
        p.pitch = 0.0;
        send.set(forward, !there, w);
        there
    };
    if raids.dead {
        if *mode == UiMode::Dead && t > 1.0 {
            info!("RAID killed: {:?}", raids.last);
            walk(&mut send, k, &mut p, at, 1.0);
            send.set(Held::Key(KeyCode::Space), ((t * 4.0) as u32).is_multiple_of(2), w);
        }
        return;
    }
    if !raids.inside && matches!(k.doing, Doing::Looting | Doing::Cutting | Doing::Hunting | Doing::Robbing | Doing::Sitting | Doing::Errands | Doing::Switching) {
        info!("RAID over: {:?}", raids.last);
        k.had.clear();
        k.go(Doing::Home);
        return;
    }
    match k.doing {
        Doing::Dialling => {
            if raids.link == Link::None && t > 2.0 {
                dial(&mut commands, &mut raids, &mut kept, &inv);
                menu.go(Screen::Online);
            } else if raids.stash.is_some() {
                info!("RAID through as {}, stash of {}, been {:?}", raids.name, raids.stash.as_ref().map_or(0, |s| s.items.len()), raids.tally);
                k.go(Doing::Home);
            } else if let Link::Down(why) = &raids.link {
                error!("RAID turned away: {why}");
                end.write(AppExit::error());
            }
        }
        Doing::Home => {
            // Put away what was brought out, and see it's there.
            if t < 1.0 {
                return;
            }
            if !k.had.is_empty() && menu.screen != Screen::None && looting.0.is_none() {
                let kept_it = k.had.iter().filter(|id| inv.count(**id) > 0).count();
                info!("RAID brought out {kept_it} of {:?}", k.had);
                look_in_stash(&mut commands, &raids, &mut looting, at);
                menu.go(Screen::None);
                *mode = UiMode::Inventory;
            } else if !k.had.is_empty() && let Some(mut b) = looting.0.and_then(|e| boxes.get_mut(e).ok()).filter(|b| b.6).map(|b| b.1) {
                for id in std::mem::take(&mut k.had) {
                    if let Some(i) = unpack(&mut inv, id) {
                        let left = b.grid.insert(i);
                        info!("RAID put {id:?} away, {} over", left.is_some());
                    }
                }
                inv.dirty = true;
            } else if t > 4.0 && *mode == UiMode::Inventory {
                *mode = UiMode::Play;
                looting.0 = None;
            } else if t > 6.0 {
                if k.raids >= if k.hunter { 1 } else { 2 } {
                    info!("RAID all done: {:?}, stash of {}, last {:?}", raids.tally, raids.stash.as_ref().map_or(0, |s| s.items.len()), raids.last);
                    k.go(Doing::Done);
                } else {
                    k.go(Doing::Entering);
                }
            }
        }
        Doing::Entering => {
            if raids.arrived {
                k.raids += 1;
                k.from = at;
                info!("RAID in {}, ways out {:?}, {} things to search about", raids.ground().name, raids.ways, boxes.iter().filter(|b| b.3.is_some()).count());
                k.go(if k.sits { Doing::Sitting } else if k.does { Doing::Errands } else if k.hunter { Doing::Hunting } else if k.raids == 1 { Doing::Looting } else { Doing::Leaving });
            } else if !raids.inside && !raids.waiting && t > k.opened {
                k.opened = t + 5.0;
                if let Some((leads, who)) = &k.pal
                    && !together(&mut raids, line.as_deref(), *leads, who)
                {
                    return;
                }
                if let Some(s) = &raids.said {
                    info!("RAID told: {s}");
                }
                let map = std::env::var("HOLDOUT_RAID_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                let is = if std::env::var_os("HOLDOUT_RAID_SCAV").is_some() { rules::As::Scav } else { rules::As::Yourself };
                enter(line.as_deref(), &mut raids, map, is);
            }
        }
        Doing::Looting => {
            if let Some((e, mut b)) = looting.0.and_then(|e| Some((e, boxes.get_mut(e).ok()?.1))) {
                k.opened += dt;
                let found = b.grid.items.iter().find(|p| !b.hidden.contains(&p.item.uid)).map(|p| p.item.uid);
                if let Some(i) = found.filter(|_| k.opened > 1.0).and_then(|u| pick(&mut b.grid, u)) {
                    let id = i.id;
                    match inv.add(i) {
                        None => k.had.push(id),
                        Some(back) => {
                            let _ = b.grid.insert(back);
                        }
                    }
                    inv.dirty = true;
                }
                if k.opened > 8.0 || b.grid.items.is_empty() && k.opened > 2.0 {
                    info!("RAID out of {} got {:?}, leaving {} there", b.name, k.had, b.grid.items.len());
                    looting.0 = None;
                    *mode = UiMode::Play;
                    k.dull.push(e);
                    (k.aim, k.opened) = (None, 0.0);
                    if !k.had.is_empty() {
                        k.go(Doing::Cutting);
                    }
                }
                return;
            }
            if k.aim.is_none() {
                k.aim = boxes.iter().filter(|b| b.3.is_some() && !b.5 && !k.dull.contains(&b.0) && b.2.translation().distance(at) < 250.0).min_by(|a, b| a.2.translation().distance(at).total_cmp(&b.2.translation().distance(at))).map(|b| b.0);
                k.opened = t + 25.0;
            }
            let Some((e, _, to, ..)) = k.aim.and_then(|e| boxes.get(e).ok()) else {
                // Out in the fields: in towards the middle, until there's something about.
                k.aim = None;
                let to = raids.ground().round().0;
                walk(&mut send, k, &mut p, Vec3::new(to.x, at.y, to.y), 5.0);
                return;
            };
            let to = to.translation();
            if walk(&mut send, k, &mut p, to, 1.4) {
                looting.0 = Some(e);
                *mode = UiMode::Inventory;
                k.opened = 0.0;
            } else if t > k.opened {
                info!("RAID can't get to the one at {to:.1}");
                k.dull.push(e);
                k.aim = None;
            }
        }
        Doing::Cutting => {
            // Out with the hatchet, up to a tree, and at it until it's down.
            send.set(Held::Key(binds.key(Action::Hatchet)), (0.5..0.7).contains(&t), w);
            if k.aim.is_none() && t < 1.0 {
                k.aim = trees.iter().filter(|n| n.1.kind == crate::world::NodeKind::Tree).min_by(|a, b| a.2.translation.distance(at).total_cmp(&b.2.translation.distance(at))).map(|n| n.0);
            }
            let up = k.aim.and_then(|e| trees.get(e).ok());
            let Some((_, n, to)) = up.filter(|_| t < 90.0) else {
                send.set(Held::Mouse(MouseButton::Left), false, w);
                if t > 1.0 {
                    info!("RAID the tree's {}, {} wood", if up.is_none() { "down" } else { "still up" }, inv.count(ItemId::Wood));
                    if inv.count(ItemId::Wood) > 0 {
                        k.had.push(ItemId::Wood);
                    }
                    k.go(Doing::Leaving);
                }
                return;
            };
            let near = walk(&mut send, k, &mut p, to.translation, 1.6);
            if near {
                let way = to.translation - at;
                (p.yaw, p.pitch) = ((-way.x).atan2(-way.z), -0.15);
            }
            send.set(Held::Mouse(MouseButton::Left), near && t > 1.5, w);
            if near && t > k.opened {
                k.opened = t + 3.0;
                info!("RAID at the tree, {:.0} of {:.0} left in it, {} wood, {:?} in hand", n.hp, n.max, inv.count(ItemId::Wood), inv.hand_item().map(|i| i.id));
            }
        }
        Doing::Leaving => {
            if !raids.inside {
                info!("RAID over: {:?}", raids.last);
                k.go(Doing::Home);
                return;
            }
            // (The second time, they're waited for.)
            if !k.hunter && k.raids == 2 && t < 60.0 {
                return;
            }
            if t % 20.0 < dt {
                info!("RAID ways out {:?}", raids.ways);
            }
            let Some(to) = raids.ways.iter().filter(|w| k.way.map_or(w.stands == rules::Stands::Open, |n| w.n == n)).map(|w| w.at()).min_by(|a, b| a.distance(at.xz()).total_cmp(&b.distance(at.xz()))) else { return };
            walk(&mut send, k, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y), to.y), 2.0);
        }
        Doing::Sitting => {
            // Back a few steps from whoever they came with, and a look at them.
            if let (Some((false, _)), Some((_, them))) = (&k.pal, friend) {
                let way = (them - at).with_y(0.0);
                if t > 3.0 && !walk(&mut send, k, &mut p, them - way.normalize_or(Vec3::X) * 4.0, 1.2) {
                    return;
                }
                (p.yaw, p.pitch) = ((-way.x).atan2(-way.z), -0.05);
            }
            if t % 20.0 < dt {
                let them: Vec<_> = others.iter().filter(|(_, s, t)| s.afar.is_some_and(|a| a.id != 0) && !s.dead && t.translation.y > -1000.0).map(|(_, s, t)| (s.side, t.translation.distance(at) as u32, s.weapon, s.speed as u32)).collect();
                info!("RAID {} about: {them:?}", them.len());
            }
        }
        Doing::Errands => {
            // (Not all the way across the city.)
            let all = raids.errands();
            let near = all.iter().filter(|e| e.1.distance(at.xz()) < 400.0).min_by(|a, b| a.1.distance(at.xz()).total_cmp(&b.1.distance(at.xz())));
            let key = Held::Key(binds.key(Action::Interact));
            let Some((g, to)) = near.copied() else {
                info!("RAID done {:?}, left {:?}", raids.did, all.iter().map(|a| a.0).collect::<Vec<_>>());
                send.set(key, false, w);
                k.go(if k.way.is_some_and(|n| raids.ground().switch(n as usize).is_some()) { Doing::Switching } else { Doing::Leaving });
                return;
            };
            let there = walk(&mut send, k, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y), to.y), 1.3);
            if t % 5.0 < dt {
                info!("RAID off to {:?}, {:.0} m: {:?}, busy {:?}", g, to.distance(at.xz()), raids.nudge, raids.busy);
            }
            send.set(key, there && raids.busy.is_none() && t.fract() < 0.3, w);
        }
        Doing::Switching => {
            let Some(to) = k.way.and_then(|n| raids.ground().switch(n as usize)) else { return };
            let there = walk(&mut send, k, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y), to.y), 1.5);
            send.set(Held::Key(binds.key(Action::Interact)), there && t.fract() < 0.3, w);
            if there && raids.ways.iter().any(|w| Some(w.n) == k.way && w.stands == rules::Stands::Open) {
                info!("RAID it's on");
                k.go(Doing::Leaving);
            }
        }
        Doing::Hunting => {
            // (With one down, there's no waiting about for the rest.)
            let down = k.scavs && std::env::var_os("HOLDOUT_MAD").is_none() && boxes.iter().any(|b| b.4.is_some() && b.1.name != crate::drops::LOOSE && b.1.name != crate::airdrop::NAME);
            let Some((_, them)) = friend.filter(|_| !down) else {
                if k.shots > 0 && (down || t > 5.0) && boxes.iter().any(|b| b.4.is_some() && b.1.name != crate::drops::LOOSE) {
                    k.go(Doing::Robbing);
                } else if k.scavs {
                    // Nobody in sight: off to have a look somewhere else.
                    let all: Vec<Vec3> = boxes.iter().filter(|b| b.3.is_some() && (25.0..90.0).contains(&b.2.translation().distance(k.from))).map(|b| b.2.translation()).collect();
                    let to = all.get((t / 20.0) as usize * 37 % all.len().max(1)).copied().unwrap_or(at);
                    if walk(&mut send, k, &mut p, to, 4.0) {
                        p.yaw += t * 0.8;
                    }
                } else {
                    let to = k.seen.unwrap_or(at);
                    walk(&mut send, k, &mut p, to, 3.0);
                    send.set(Held::Key(binds.key(Action::Sprint)), true, w);
                }
                return;
            };
            k.seen = Some(them);
            send.set(Held::Key(binds.key(Action::Sprint)), them.distance(at) > 25.0, w);
            let eye = at + Vec3::Y * 1.6;
            // (Plates stop most of what's aimed lower, and a boss has the best there are.)
            let to = them + Vec3::Y * if std::env::var_os("HOLDOUT_MAD").is_some() { 1.7 } else { 1.2 } - eye;
            let clear = colliders.raycast(eye, to.normalize(), to.length() - 0.6).is_none();
            // Anything to throw goes first, from far enough off.
            let beat = t % 3.0;
            if clear && beat < 0.4 && (12.0..24.0).contains(&to.length()) && inv.count(ItemId::FragGrenade) > 0 {
                walk(&mut send, k, &mut p, them, 100.0);
                (p.yaw, p.pitch) = ((-to.x).atan2(-to.z), (to.length() - 17.0) * 0.012);
                if beat > 0.25 && arm.held.is_none() {
                    info!("RAID throwing one from {:.0} m", to.length());
                    arm.held = Some((ItemId::FragGrenade, 5.0, KeyCode::F24));
                }
                return;
            }
            if !clear || to.length() > if k.scavs { 45.0 } else { 18.0 } {
                // (Round the corner after them, if that's where they are.)
                walk(&mut send, k, &mut p, them, if clear { 6.0 } else { 0.8 });
                return;
            }
            walk(&mut send, k, &mut p, at, 1.0);
            p.yaw = (-to.x).atan2(-to.z);
            p.pitch = to.y.atan2(to.xz().length());
            let empty = inv.hand_item().is_some_and(|i| i.loaded == 0);
            if t % 5.0 < dt {
                info!("RAID shooting at {:.0} m with {:?}, {:?} in it, jammed {}", to.length(), inv.hand_item().map(|i| i.id), inv.hand_item().map(|i| i.loaded), hands.jam);
            }
            send.set(Held::Key(binds.key(Action::Reload)), (empty || hands.jam) && t.fract() < 0.2, w);
            let pull = !empty && !hands.jam && (t * 2.0).fract() < 0.3;
            if pull && k.opened == 0.0 {
                k.shots += 1;
            }
            k.opened = if pull { 1.0 } else { 0.0 };
            send.set(Held::Mouse(MouseButton::Left), pull, w);
        }
        Doing::Robbing => {
            send.set(Held::Mouse(MouseButton::Left), false, w);
            if let Some(mut b) = looting.0.and_then(|e| boxes.get_mut(e).ok()).map(|b| b.1) {
                k.opened += dt;
                if let Some(i) = b.grid.items.first().map(|p| p.item.uid).filter(|_| k.opened > 1.0 && k.had.is_empty()).and_then(|u| pick(&mut b.grid, u)) {
                    k.had.push(i.id);
                    if let Some(back) = inv.add(i) {
                        let _ = b.grid.insert(back);
                        k.had.clear();
                    }
                    inv.dirty = true;
                }
                if k.opened > 3.0 {
                    info!("RAID took {:?} off the body, leaving {}", k.had, b.grid.items.len());
                    looting.0 = None;
                    *mode = UiMode::Play;
                    k.go(Doing::Leaving);
                }
                return;
            }
            let Some((e, _, to, ..)) = boxes.iter().filter(|b| b.4.is_some() && b.1.name != crate::drops::LOOSE).min_by(|a, b| a.2.translation().distance(at).total_cmp(&b.2.translation().distance(at))) else { return };
            let to = to.translation();
            if walk(&mut send, k, &mut p, to, 1.4) {
                looting.0 = Some(e);
                *mode = UiMode::Inventory;
                k.opened = 0.0;
            }
        }
        Doing::Done => {
            if t > 2.0 {
                end.write(AppExit::Success);
            }
        }
    }
}

/// The page for choosing, then in, facing the nearest way out, up to it, and the map. It says in the
/// log what there is to see.
#[allow(clippy::too_many_arguments)]
fn see(
    mut commands: Commands,
    line: Option<Res<Line>>,
    (mut raids, mut kept, mut menu): (ResMut<Raids>, ResMut<Kept>, ResMut<Menu>),
    inv: Res<Inventory>,
    mut you: Query<(&mut Player, &Transform), Without<Scav>>,
    window: Query<Entity, With<bevy::window::PrimaryWindow>>,
    (mut send, binds, mut settings): (Send, Res<Binds>, ResMut<crate::settings::Settings>),
    (time, mut stage, mut since, mut dialled): (Res<Time<Real>>, Local<u32>, Local<f32>, Local<bool>),
) {
    let (Ok((mut p, tr)), Ok(w)) = (you.single_mut(), window.single()) else { return };
    // (A window nobody's at sees the mouse jump about.)
    settings.bypass_change_detection().sensitivity = 0.0;
    *since += time.delta_secs();
    let t = *since;
    let map = std::env::var("HOLDOUT_RAID_MAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut next = |stage: &mut u32, what: &str| {
        info!("SEE {what}");
        *stage += 1;
        *since = 0.0;
    };
    let near = raids.ways.iter().map(|w| w.at()).min_by(|a, b| a.distance(tr.translation.xz()).total_cmp(&b.distance(tr.translation.xz())));
    match *stage {
        0 if t > 10.0 && !*dialled => {
            *dialled = true;
            dial(&mut commands, &mut raids, &mut kept, &inv);
            menu.go(Screen::Online);
        }
        0 if raids.stash.is_some() => next(&mut stage, "online"),
        1 if t > 25.0 => {
            choose::pressed(choose::Pick::Map(map), line.as_deref(), &mut raids);
            raids.step = choose::Step::Where;
            menu.dirty = true;
            next(&mut stage, "choosing");
        }
        2 if t > 20.0 => {
            choose::pressed(choose::Pick::Go(rules::As::Yourself), line.as_deref(), &mut raids);
            menu.dirty = true;
            next(&mut stage, "going in");
        }
        3 if raids.arrived => next(&mut stage, "in"),
        4..=6 => {
            raids.listing = 900.0;
            let Some(to) = near else { return };
            let way = to - tr.translation.xz();
            (p.yaw, p.pitch) = ((-way.x).atan2(-way.y), 0.0);
            let go = Held::Key(binds.key(Action::Forward));
            match *stage {
                4 if t > 60.0 => next(&mut stage, "walking up to the way out"),
                5 => {
                    send.set(go, way.length() > 9.0, w);
                    if way.length() <= 9.0 || t > 240.0 {
                        send.set(go, false, w);
                        next(&mut stage, "at the way out");
                    }
                }
                6 if t > 60.0 => {
                    send.set(Held::Key(binds.key(Action::Map)), true, w);
                    next(&mut stage, "the map");
                }
                _ => {}
            }
        }
        7 if t > 1.0 => send.set(Held::Key(binds.key(Action::Map)), false, w),
        _ => {}
    }
}

/// `HOLDOUT_HIDEOUT=<file>` with `raid,see`: a hideout with no server behind it, to look at. The
/// file has `level,x,z,yaw,pitch` in it and then, if it's a page that's wanted, which station's.
/// It's read again whenever it changes. Nothing done in it goes anywhere.
#[allow(clippy::type_complexity)]
fn at_home(file: String) -> impl FnMut(ResMut<Raids>, ResMut<Kept>, ResMut<Menu>, ResMut<UiMode>, Query<(&mut Player, &mut Transform)>, Res<Time<Real>>, Local<(f32, String)>) {
    move |mut raids, mut kept, mut menu, mut mode, mut you, time, mut had| {
        had.0 += time.delta_secs();
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        if had.0 < 8.0 || had.1 == text {
            return;
        }
        let words: Vec<&str> = text.trim().split(',').collect();
        let n = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
        if !kept.online {
            kept.online = true;
            raids.set_clock(1_800_000_000);
            raids.name = "Wren".into();
            raids.link = Link::Up;
            raids.stash = Some(Grid::new(9, 28));
            menu.go(Screen::Online);
        }
        let level = n(0) as u8;
        let now = raids.now();
        let hide = &mut raids.hide;
        *hide = hideout::Hideout { since: now, ..default() };
        hide.up = hideout::Spot::ALL.iter().map(|s| (*s, if level >= 3 { s.steps().len() as u8 } else { level.min(s.steps().len() as u8) })).filter(|u| u.1 > 0).collect();
        if level > 0 {
            hide.fill(hideout::Spot::Generator);
            hide.on = true;
            (hide.cards, hide.tags) = (level * 9, level * 11);
        }
        (raids.page, raids.at, raids.stand, raids.choosing) = default();
        (raids.doing_up, raids.carry, raids.xp) = (None, None, 900_000);
        // `@file` anywhere in it is how it's been done up, and `do:` something on the page for that.
        if let Some(d) = words.iter().find_map(|w| w.strip_prefix('@')).and_then(|f| std::fs::read_to_string(f).ok()) {
            match serde_json::from_str(&d) {
                Ok(d) => raids.hide.decor = d,
                Err(e) => warn!("that's no way to do a room up: {e}"),
            }
        }
        if let Some(w) = words.iter().find_map(|w| w.strip_prefix("hold:")) {
            raids.carry = decor::FURNISHINGS.iter().find(|f| format!("{:?}", f.id) == w).map(|f| (f.id, 0));
        }
        // `guild:` how far on it is and how many are in it, `hall` to be in there, `board:` a tab of
        // its page, and `visit` for somebody else's.
        let find = |s: &str| words.iter().find_map(|w| w.strip_prefix(s));
        raids.circle.guild = find("guild:").map(|w| {
            let (l, n) = w.split_once('x').and_then(|(l, n)| Some((l.parse().ok()?, n.parse().ok()?))).unwrap_or((1, 5));
            some_guild(l, n, now)
        });
        raids.place = if words.contains(&"hall") { guild::Where::Hall } else if words.contains(&"visit") { guild::Where::Of("Wick".into()) } else { guild::Where::Home };
        raids.theirs = Some(("Wick".into(), raids.hide.clone()));
        raids.board = None;
        if let Some(w) = find("board:") {
            use guild_page::{Open, Tab};
            let wing = guild::Wing::ALL.into_iter().find(|x| format!("{x:?}") == w).map(Tab::Wing);
            raids.board = Some(Open::at(wing.unwrap_or(match w { "week" => Tab::Week, "colours" => Tab::Colours, "log" => Tab::Log, _ => Tab::People })));
            (raids.walking, *mode) = (false, UiMode::Menu);
            menu.go(Screen::Online);
            menu.touch();
            had.1 = text;
        } else if !had.1.is_empty() && words.get(5).is_some_and(|w| pretend(&mut raids, w)) {
            (raids.walking, *mode) = (false, UiMode::Menu);
            menu.go(Screen::Online);
            menu.touch();
            had.1 = text;
        } else if had.1.is_empty() || !raids.walking {
            lair::walk_in(&mut raids);
        } else {
            if let Some(s) = words.get(5).and_then(|w| hideout::Spot::ALL.into_iter().find(|s| format!("{s:?}") == **w)) {
                raids.looking = Some(s);
                *mode = UiMode::Menu;
                menu.go(Screen::Online);
            } else if let Some(w) = words.iter().find_map(|w| w.strip_prefix("do:")) {
                use decor_page::{Open, Tab};
                let side = decor::Side::ALL.iter().find(|s| format!("{:?}", s.0) == w).map(|s| Tab::Side(s.0));
                let kind = decor::Kind::ALL.iter().find(|k| format!("{:?}", k.0) == w).map(|k| Tab::Kind(k.0));
                let show = w.parse().ok().map(Tab::Show);
                raids.looking = None;
                raids.doing_up = side.or(kind).or(show).map(|t| Open::at(t, 0));
                *mode = UiMode::Menu;
                menu.go(Screen::Online);
            } else {
                raids.looking = None;
            }
            if let Ok((mut p, mut tr)) = you.single_mut() {
                (tr.translation, p.yaw, p.pitch) = (lair::AT + Vec3::new(n(1), 0.05, n(2)), n(3), n(4));
            }
            had.1 = text;
        }
        if had.1.is_empty() {
            had.1 = " ".into();
        }
    }
}

/// Make friends with somebody, and get the two of you into a squad and ready. True when it's for this
/// one to take them in.
fn together(raids: &mut Raids, line: Option<&Line>, leads: bool, who: &str) -> bool {
    use mates::{Do, With};
    let Some(line) = line else { return false };
    let m = &raids.mates;
    let is = |n: &str| n.eq_ignore_ascii_case(who);
    let friends = m.friends.iter().any(|f| is(&f.name));
    let ready = m.squad.iter().skip(1).any(|s| s.ready);
    let all = match (leads, friends) {
        (true, false) => vec![Do::Ask(who.into())],
        (true, true) if m.squad.len() < 2 => vec![Do::Bring(who.into())],
        (true, true) if !ready => vec![Do::Say(With::Squad, "ready?".into())],
        (true, true) => return true,
        (false, false) => m.asking.iter().filter(|n| is(n)).map(|n| Do::Answer(n.clone(), true)).collect(),
        (false, true) if m.squad.is_empty() => m.invites.iter().filter(|n| is(n)).map(|n| Do::Join(n.clone(), true)).collect(),
        (false, true) if !ready => vec![Do::Ready(true), Do::Say(With::Squad, "right behind you".into())],
        _ => Vec::new(),
    };
    info!("RAID squad of {}, {:?}, off to {:?}: {all:?}", m.squad.len(), raids.talk.iter().map(|s| (s.from.as_str(), s.words.as_str())).collect::<Vec<_>>(), m.to);
    for d in all {
        ask(line, &Ask::Mates(d));
    }
    false
}

/// People you know, some of them in your squad, and what they've been saying.
fn some_friends(raids: &mut Raids, now: u64) {
    use guild::Here;
    use mates::{Friend, Mate, Said, With};
    let one = |name: &str, level, here| Friend { name: name.into(), level, here };
    raids.mates = mates::Mine {
        friends: vec![one("Wick", 14, Here::In), one("Tolley", 22, Here::In), one("Marram", 9, Here::Raid), one("Dunmarrow", 31, Here::Off), one("Hesk", 5, Here::Off)],
        asking: vec!["Pell".into()],
        asked: vec!["Orrick".into()],
        squad: [(raids.name.as_str(), 11, false), ("Wick", 14, true), ("Tolley", 22, false)].map(|(n, level, ready)| Mate { name: n.into(), level, here: Here::In, ready }).into(),
        to: Some((2, rules::As::Yourself)),
        brought: vec!["Marram".into()],
        invites: vec!["Hesk".into()],
        shut: Vec::new(),
    };
    let me = raids.name.clone();
    let said = |with: With, from: &str, words: &str, ago: u64| Said { with, from: from.into(), words: words.into(), at: now - ago };
    let wick = || With::One("Wick".into());
    raids.talk = vec![
        said(wick(), "Wick", "you about tonight?", 2600),
        said(wick(), &me, "give me ten minutes, I'm still mending", 2500),
        said(wick(), "Wick", "Saint Orrin then. I've to leave something at the cathedral and I'd sooner not go on my own, there were three of them up on the walls last time.", 900),
        said(wick(), "Wick", "bring a helmet", 890),
        said(With::Squad, "Wick", "everybody got water?", 200),
        said(With::Squad, "Tolley", "two bottles", 150),
        said(With::Squad, &me, "ready when you are", 40),
        said(With::Guild, "Tolley", "we're four short on the relay", 5000),
    ];
    raids.unread = vec![With::Guild];
}

/// A guild that's so far on, with so many in it. You're the first.
fn some_guild(level: u8, many: u8, now: u64) -> guild::Guild {
    use guild::{Here, Member, Rank, Wing};
    let names = ["Wren", "Wick", "Ada Finch", "Joss", "Little Mo", "Harrow", "Tench", "Cobb", "Vesper", "Pike", "Ros", "Dunmore", "Sefton", "Marl", "Quill", "Brandt"];
    let who = names.iter().zip(0..many).map(|(n, i)| Member {
        name: n.to_string(),
        rank: [Rank::Head, Rank::Officer, Rank::Officer, Rank::Member][i.min(3) as usize],
        level: 31 - i,
        door: i,
        gave: 61_200 / (i as u32 + 1),
        here: [Here::Hall, Here::Hall, Here::Raid, Here::In, Here::Off][i as usize % 5],
        ..default()
    });
    let mut g = guild::Guild {
        id: 7,
        name: "Kestrel Row".into(),
        tag: "KRW".into(),
        mark: 2,
        colour: 1,
        who: who.collect(),
        xp: [3_100, 31_000, 160_000, 900_000][level.min(3) as usize],
        up: Wing::ALL.iter().filter(|_| level > 0).map(|w| (*w, level.min(3))).collect(),
        decor: guild::bare().clone(),
        asking: vec!["Lowther".into()],
        given: vec![(Wing::Stores, vec![(ItemId::Nails, 7), (ItemId::Wood, 200)]), (Wing::Workshop, vec![(ItemId::Cash, 7_500), (ItemId::ToolRoll, 1)])],
        log: [(90_000, "Joss joined"), (50_000, "Ada Finch handed in 200 wood for the stores"), (4_000, "Wick took a P38 out of the stores"), (400, "The mess is finished")].map(|(t, s)| (now - t, s.to_string())).to_vec(),
        ..default()
    };
    g.settle(now);
    for (n, by) in [(0, ("Wick", 31)), (0, ("Wren", 12)), (1, ("Joss", 9)), (2, ("Ada Finch", 6))] {
        g.jobs[n].help(by.0, by.1);
    }
    g
}

/// Put one of the pages between raids up, with something made up to show on it.
fn pretend(raids: &mut Raids, what: &str) -> bool {
    use after::{Condition, For, Kill, Parcel};
    use after_page::Page;
    let now = raids.now();
    let kill = |name: &str, scav, chief, with, part, far, at| Kill { with, part, far, at, ..Kill::of(name, scav, chief) };
    raids.xp = 60_000;
    raids.tally = [14, 8, 11];
    let mut stash = Grid::new(9, 28);
    for (id, n) in [(ItemId::Cash, 4200), (ItemId::Rifle, 1), (ItemId::GoldWatch, 1), (ItemId::Medkit, 1), (ItemId::Splint, 1), (ItemId::CannedStew, 2), (ItemId::Aks74u, 1), (ItemId::Nails, 1), (ItemId::Ammo9, 30), (ItemId::SpringSet, 1), (ItemId::SpringSet, 1), (ItemId::SpringSet, 1), (ItemId::GunBits, 1), (ItemId::GunBits, 1), (ItemId::PlateCarrier, 1), (ItemId::BrassStag, 1), (ItemId::CleaningKit, 1), (ItemId::DogTag, 9), (ItemId::LaptopComputer, 1), (ItemId::Decanter, 1), (ItemId::OldWhisky, 1), (ItemId::CopperWire, 2), (ItemId::JunkBox, 1)] {
        stash.insert(Item::new(id, n));
    }
    raids.found = stash.items.iter().map(|p| p.item.uid).collect();
    raids.cond = Condition { since: now, ..Condition::killed(60.0, 45.0, now) };
    raids.cond.broken[5] = true;
    raids.cover.parcels = vec![
        Parcel { who: 2, at: now - 60, until: now + 200_000, items: vec![Item::new(ItemId::Rifle, 1), Item::new(ItemId::SteelHelmet, 1)] },
        Parcel { who: 0, at: now + 50_000, until: now + 500_000, items: vec![Item::new(ItemId::ChestRig, 1)] },
    ];
    (raids.deals.level, raids.deals.standing) = (11, vec![(0, 21), (1, 13), (2, 5), (3, 8), (4, 5), (18, 13)]);
    raids.deals.done = 4;
    raids.jobs = default();
    raids.jobs.settle(now, 11, 7);
    let lots = flea::theirs(20_833).into_iter().chain(flea::stalls(&raids.deals, 0, now));
    raids.flea.wish = vec![ItemId::GraphicsCard, ItemId::Salt, ItemId::CopperWire];
    (raids.flea.lots, raids.flea.of, raids.flea.tally) = flea::find(lots, &raids.stand.find, &raids.flea.wish);
    raids.flea.stars = 134;
    for l in &mut raids.flea.lots {
        l.until = now + 40_000;
    }
    raids.stash = Some(stash);
    let better = vec![("endurance".to_string(), 3.4, None), ("recoil".to_string(), 2.1, Some(2)), ("m_rifle".to_string(), 1.6, None), ("scavenging".to_string(), 2.7, Some(1)), ("strength".to_string(), 1.2, None)];
    let went = |end, by| Result {
        better: better.clone(),
        end,
        secs: 1544,
        kills: 2,
        scavs: 3,
        worth: 5210,
        killed: vec![
            kill("Ada Finch", false, false, ItemId::Rifle, Part::Head, 87.0, 340),
            kill("Joss", true, false, ItemId::Rifle, Part::Chest, 22.0, 610),
            kill("The Stoker", true, true, ItemId::Rifle, Part::Head, 14.0, 1190),
        ],
        by,
        xp: vec![(For::Kills, 1920), (For::Heads, 160), (For::Looking, 228), (For::Found, 651), (For::Time, 257), (For::Out, 1104)],
        ran: false,
    };
    raids.record = super::record::pretend(&went(End::Out, None));
    for f in ["out", "scavs", "scav_out", "worth", "streak"] {
        raids.record.feats.push((f.into(), now - 90_000 * raids.record.feats.len() as u64));
    }
    // (One thing up at a time.)
    (raids.page, raids.at, raids.board, raids.pals, raids.choosing, raids.waiting, raids.stand.up) = (None, None, None, None, None, false, false);
    raids.mates = default();
    match what {
        "front" => raids.last = None,
        "front-squad" => {
            raids.last = None;
            some_friends(raids, now);
        }
        "won" | "kills" | "learned" | "hurt" => {
            raids.last = Some(went(End::Out, None));
            raids.page = Some(Page::Went(["won", "kills", "learned", "hurt"].iter().position(|w| *w == what).unwrap_or(0) as u8));
        }
        "lost" => {
            raids.last = Some(went(End::Killed, Some(kill("Wick", false, false, ItemId::Mp5, Part::Head, 31.0, 1544))));
            raids.page = Some(Page::Went(0));
        }
        "health" => raids.page = Some(Page::Health),
        "who" | "scav" | "where" | "insure" | "ready" | "finding" => {
            (raids.page, raids.waiting) = (None, what == "finding");
            raids.choosing = Some((2, if what == "scav" { rules::As::Scav } else { rules::As::Yourself }));
            if what == "ready" {
                some_friends(raids, now);
                let mut on = Inventory::starter();
                raids.kits = vec![kits::Kit::of(&on)];
                let _ = on.equip(crate::items::Slot::Primary, Item::new(ItemId::M4, 1));
                let _ = on.equip(crate::items::Slot::Head, Item::new(ItemId::SteelHelmet, 1));
                raids.kits.push(kits::Kit::of(&on));
                raids.kit = Some(1);
            }
            raids.step = match what { "where" => choose::Step::Where, "insure" => choose::Step::Insure, "ready" => choose::Step::Ready, _ => choose::Step::Who };
        }
        "overall" | "feats" => raids.page = Some(Page::Record(what == "feats")),
        "everybody" => {
            use table::{By, Row};
            let names = ["Oldcastle", "Marram", "Wick", "Tolley", "Dunmarrow", "Hesk", "Pell", "Orrick", "Reave", "Sallow", "Bracken", "Fenn", "Garrod", "Ember", "Thistle", "Corbel", "Lapwing", "Moss"];
            let mut all: Vec<Row> = names.iter().zip(1u32..).map(|(n, i)| Row { name: n.to_string(), tag: ["KRW", "", "SBN"][i as usize % 3].into(), xp: 900_000 / (i * i), raids: 300 / i + 3, out: 170 / i + 1, kills: 700 / i, streak: 1 + 15 / i, worth: 2_600_000 / (i as u64 * 2) }).collect();
            all.push(Row { name: raids.name.clone(), xp: 1500, raids: 14, out: 8, kills: 11, streak: 3, worth: 5210, ..default() });
            raids.table = table::shown(all.iter(), By::Level, &raids.name.clone());
            raids.page = Some(Page::Table(By::Level));
        }
        "repairs" => {
            for (i, k) in [0.62, 0.41, 0.88].into_iter().enumerate() {
                let at = [ItemId::Rifle, ItemId::PlateCarrier, ItemId::Aks74u][i];
                if let Some(p) = raids.stash.as_mut().and_then(|s| s.items.iter_mut().find(|p| p.item.id == at)) {
                    p.item.condition = k;
                }
            }
            raids.page = Some(Page::Mend(None));
        }
        "parcels" => raids.page = Some(Page::Parcels),
        "market" => raids.stand.up = true,
        // `market-guns`, `market-one`, `market-mine`, `market-buy`
        w if w.starts_with("market-") => {
            use flea_page::Tap;
            raids.stand.up = true;
            let (scrolls, uid) = (&mut default(), raids.stash.as_ref().map_or(0, |s| s.items[2].item.uid));
            let (n, id) = (raids.flea.lots[1].n, raids.flea.lots[0].item.id);
            let taps = match &w[7..] {
                "guns" => vec![Tap::Shelf(Some(flea::Shelf::Guns))],
                "one" => vec![Tap::Only(Some(id))],
                "buy" => vec![Tap::Take(n)],
                _ => vec![Tap::Selling(true), Tap::Pick(uid)],
            };
            for t in taps {
                flea_page::pressed(t, None, raids, scrolls);
            }
            let lots = flea::theirs(20_833).into_iter().chain(flea::stalls(&raids.deals, 0, now));
            (raids.flea.lots, raids.flea.of, raids.flea.tally) = flea::find(lots, &raids.stand.find, &raids.flea.wish);
            raids.flea.usual = Some((id, (id.value() as f32 * 1.35).ceil() as u32));
            raids.flea.mine = raids.flea.lots.iter().filter(|l| l.stall.is_none()).take(2).cloned().collect();
            raids.flea.lots.iter_mut().for_each(|l| l.until = l.until.max(now + 40_000));
        }
        "friends" | "squad" | "guildchat" => {
            some_friends(raids, now);
            let with = match what { "friends" => mates::With::One("Wick".into()), "squad" => mates::With::Squad, _ => mates::With::Guild };
            raids.pals = Some(mates_page::Open::to(with, "by the gate in five"));
        }
        "jobs" => (raids.at, raids.wants) = (Some(1), true),
        // `story`, or `story-N` for having been told N parts of it, and `story-15`: how it ended.
        w if w == "story" || w.starts_with("story-") => {
            let n = w.split_once('-').and_then(|(_, n)| n.parse::<u8>().ok()).unwrap_or(5);
            raids.jobs.on.retain(|o| o.n.and_then(tale::find).is_none());
            raids.jobs.done.retain(|n| tale::find(*n).is_none());
            raids.jobs.done.extend((0..n).filter(|k| n < 13 || *k < 12 || *k == 14).map(|k| tale::FIRST + k));
            raids.jobs.settle(now, 40, 7);
            raids.page = Some(Page::Story(None));
        }
        "traders" => raids.at = Some(stall_page::ALL),
        // `trade-1-b3-m2-s0`: with somebody, and then what's pressed: theirs, more of it, yours.
        w if w.starts_with("trade-") => {
            let (inv, scrolls) = (Inventory::starter(), &mut default());
            for w in w.split('-').skip(1) {
                let (k, n) = w.split_at(w.find(|c: char| c.is_ascii_digit()).unwrap_or(w.len()));
                let n: u16 = n.parse().unwrap_or(0);
                let uid = raids.stash.as_ref().and_then(|s| s.items.get(n as usize)).map_or(0, |i| i.item.uid);
                use crate::desk::Tap;
                match k {
                    "" => stall_page::turn_to(n as u8, raids, scrolls),
                    "b" => stall_page::pressed(Tap::Ware(n), None, raids, &inv, scrolls),
                    "m" => stall_page::pressed(Tap::More(n as i16), None, raids, &inv, scrolls),
                    "s" => stall_page::pressed(Tap::Mine(uid), None, raids, &inv, scrolls),
                    _ => {}
                }
            }
        }
        _ => return false,
    }
    true
}
