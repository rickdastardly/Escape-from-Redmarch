//! `HOLDOUT_MONKEY=raid,runner` or `raid,hunter`: two games that go on raids by themselves, against
//! a real server. The first time in, the runner looks through a cupboard, cuts down a
//! tree and gets out with what that came to. The second, the hunter's waiting for them.
//! `raid,scavs` is one that goes after whoever lives there, and through their pockets.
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
    Done,
}

#[derive(Resource)]
struct Trial {
    hunter: bool,
    /// After scavs, not people.
    scavs: bool,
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
}

pub fn plugin(app: &mut App, how: &str) {
    if let (true, Ok(file)) = (how == "see", std::env::var("HOLDOUT_HIDEOUT")) {
        app.add_systems(First, at_home(file));
        return;
    }
    if how == "see" {
        app.add_systems(First, see.after(bevy::ecs::message::MessageUpdateSystems));
        return;
    }
    let now = std::time::Instant::now();
    app.insert_resource(Trial { hunter: how != "runner", scavs: how == "scavs", doing: Doing::Dialling, since: now, beat: now, said: 0.0, raids: 0, route: default(), dull: Vec::new(), aim: None, opened: 0.0, had: Vec::new(), shots: 0, from: Vec3::ZERO })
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
    (mut inv, body): (ResMut<Inventory>, Res<Body>),
    mut you: Query<(&mut Player, &Transform), Without<Scav>>,
    others: Query<(Entity, &Scav, &Transform)>,
    mut boxes: Query<(Entity, &mut LootBox, &GlobalTransform, Option<&Stocked>, Option<&RaidBag>, Has<Locked>, Has<StashBox>)>,
    (terrain, colliders, mut nav): (Option<Res<Terrain>>, Res<Colliders>, ResMut<Nav>),
    (window, trees): (Query<Entity, With<bevy::window::PrimaryWindow>>, Query<(Entity, &ResourceNode, &Transform), (With<Planted>, Without<Depleted>)>),
    (mut send, binds): (Send, Res<Binds>),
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
    if t > k.said {
        k.said = t + 5.0;
        info!("RAID {:?} {t:.0} s, at {:.1?}, health {:.0}, {} things, line {:?}, them {:.1?}, {:?} {:?}", k.doing, at.to_array(), body.overall(), inv.pockets.items.len(), raids.link, friend.map(|f| f.1.to_array()), *mode, menu.screen);
    }
    if t > 600.0 {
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
    if !raids.inside && matches!(k.doing, Doing::Looting | Doing::Cutting | Doing::Hunting | Doing::Robbing) {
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
                k.go(if k.hunter { Doing::Hunting } else if k.raids == 1 { Doing::Looting } else { Doing::Leaving });
            } else if !raids.inside && !raids.waiting && t > k.opened {
                k.opened = t + 5.0;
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
            let Some(to) = raids.ways.iter().filter(|w| w.stands == rules::Stands::Open).map(|w| w.at()).min_by(|a, b| a.distance(at.xz()).total_cmp(&b.distance(at.xz()))) else { return };
            walk(&mut send, k, &mut p, Vec3::new(to.x, terrain.height(to.x, to.y), to.y), 2.0);
        }
        Doing::Hunting => {
            // (With one down, there's no waiting about for the rest.)
            let down = k.scavs && boxes.iter().any(|b| b.4.is_some() && b.1.name != crate::drops::LOOSE);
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
                    walk(&mut send, k, &mut p, at, 1.0);
                }
                return;
            };
            // (Time for them to have had a look round.)
            if !k.scavs && t < 20.0 && k.shots == 0 {
                walk(&mut send, k, &mut p, at, 1.0);
                return;
            }
            let eye = at + Vec3::Y * 1.6;
            let to = them + Vec3::Y * 1.2 - eye;
            let clear = colliders.raycast(eye, to.normalize(), to.length() - 0.6).is_none();
            if !clear || to.length() > if k.scavs { 45.0 } else { 18.0 } {
                walk(&mut send, k, &mut p, them, 6.0);
                return;
            }
            walk(&mut send, k, &mut p, at, 1.0);
            p.yaw = (-to.x).atan2(-to.z);
            p.pitch = to.y.atan2(to.xz().length());
            let empty = inv.hand_item().is_some_and(|i| i.loaded == 0);
            send.set(Held::Key(binds.key(Action::Reload)), empty && t.fract() < 0.2, w);
            let pull = !empty && (t * 2.0).fract() < 0.3;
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
            raids.name = "Sam".into();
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
        (raids.page, raids.at, raids.stand) = default();
        if !had.1.is_empty() && words.get(5).is_some_and(|w| pretend(&mut raids, w)) {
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

/// Put one of the pages between raids up, with something made up to show on it.
fn pretend(raids: &mut Raids, what: &str) -> bool {
    use after::{Condition, For, Kill, Parcel};
    use after_page::Page;
    let now = raids.now();
    let kill = |name: &str, scav, chief, with, part, far, at| Kill { name: name.into(), scav, chief, with, part, far, at };
    raids.xp = 60_000;
    raids.tally = [14, 8, 11];
    let mut stash = Grid::new(9, 28);
    for (id, n) in [(ItemId::Cash, 4200), (ItemId::Rifle, 1), (ItemId::GoldWatch, 1), (ItemId::Medkit, 1), (ItemId::Splint, 1), (ItemId::CannedStew, 2), (ItemId::Aks74u, 1), (ItemId::Nails, 1), (ItemId::Ammo9, 30)] {
        stash.insert(Item::new(id, n));
    }
    raids.found = stash.items.iter().map(|p| p.item.uid).collect();
    raids.cond = Condition { since: now, ..Condition::killed(60.0, 45.0, now) };
    raids.cond.broken[5] = true;
    raids.cover.parcels = vec![
        Parcel { who: 2, at: now - 60, until: now + 200_000, items: vec![Item::new(ItemId::Rifle, 1), Item::new(ItemId::SteelHelmet, 1)] },
        Parcel { who: 0, at: now + 50_000, until: now + 500_000, items: vec![Item::new(ItemId::ChestRig, 1)] },
    ];
    raids.jobs = default();
    raids.jobs.settle(now, 11, 7);
    let mut lots = flea::theirs(20_833);
    (raids.flea.lots, raids.flea.of) = flea::find(lots.drain(..), &default());
    for l in &mut raids.flea.lots {
        l.until = now + 40_000;
    }
    raids.stash = Some(stash);
    let went = |end, by| Result {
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
    match what {
        "won" | "kills" | "learned" | "hurt" => {
            raids.last = Some(went(End::Out, None));
            raids.page = Some(Page::Went(["won", "kills", "learned", "hurt"].iter().position(|w| *w == what).unwrap_or(0) as u8));
        }
        "lost" => {
            raids.last = Some(went(End::Killed, Some(kill("Wick", false, false, ItemId::Mp5, Part::Head, 31.0, 1544))));
            raids.page = Some(Page::Went(0));
        }
        "health" => raids.page = Some(Page::Health),
        "insure" => raids.page = Some(Page::Insure(0, rules::As::Yourself)),
        "parcels" => raids.page = Some(Page::Parcels),
        "market" => raids.stand.up = true,
        "jobs" => (raids.at, raids.wants) = (Some(1), true),
        _ => return false,
    }
    true
}
