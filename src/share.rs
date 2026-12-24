//! One world between friends (coop.rs): what's in the cupboards, on the ground and on the dead,
//! what you've built, and what's been cut down.
//!
//! Everything that can change has a [`Key`] that comes out the same in every game. A few times a
//! second each game looks at what has changed, and says how each of those things is now. Whoever
//! hears that makes theirs the same, and remembers having done so, so it isn't said back. Only one
//! of you can have a container open at a time, so nothing's ever had twice.

use crate::{
    airdrop::{Drop, Drops},
    Interact, Looting, Notify, UiMode,
    ai::Scav,
    building::{BaseGrid, BuildAssets, DoorHinge, Piece, Slot, Structure, destroy},
    coop::{Friends, Word, say},
    drive::{Bed, Stood, Stow, Truck},
    drops::{BagSave, Bags, Dropped},
    factions::Ties,
    items::{Grid, Item, LootBox},
    land::{Land, Planted},
    line::Line,
    locks::Locked,
    mason::Stocked,
    physics::Colliders,
    save::StructureSave,
    sky::DayClock,
    terrain::Terrain,
    town::{Looted, Rummaged, Shelves, Touched, note},
    world::{FiberPlant, ResourceNode, TreeLook, WorldAssets, go_down},
};
use bevy::{ecs::system::SystemParam, platform::collections::{HashMap, HashSet}, prelude::*, time::common_conditions::on_real_timer};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, hash::{DefaultHasher, Hash, Hasher}, time::Duration};

/// How often things are looked over.
const EVERY: Duration = Duration::from_millis(200);
/// The most there is in one word, in bytes. (The server passes on 64 KB, and no more.)
const FULL: usize = 40_000;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Key {
    Shelf(Stocked),
    /// Somebody dead: whose game had them, and what it called them.
    Body(u8, u32),
    /// What it is, where it fits, and where it stands in steps of 5 cm.
    Built(Piece, Slot, [i32; 3]),
    Bag(u64),
    /// A truck, and one of the places in it to keep things: the bed, then the rest.
    Truck(u16),
    Hold(u16, u16),
    /// A crate from the air, by where it came down, in whole metres.
    Crate(i32, i32),
    /// Who thinks what of you all, and what you hold.
    Ties,
    Plant(Planted),
}

/// How something is now, or `None` if it's gone. (Written as the save file has it: things leave
/// out what they haven't got.)
pub type Is = (Key, Option<String>);

/// Somebody dead whom a friend's game knows too.
#[derive(Component)]
pub struct Fallen(pub u8, pub u32);

/// Which one something on the ground is.
#[derive(Component)]
struct Tag(u64);

/// A friend has it open.
#[derive(Component)]
pub struct InUse(pub String);

#[derive(Resource, Default)]
pub struct Shared {
    /// What friends have said, still to be done, and which of them said it.
    pub heard: Vec<(u8, Is)>,
    /// What each friend's looking through.
    pub using: HashMap<u8, Key>,
    /// Trucks friends are driving.
    pub leads: HashMap<u16, crate::drive::Lead>,
    /// Somebody new needs telling everything.
    pub all: bool,
    /// You're the somebody: what you've got is out of date.
    pub afresh: bool,
    /// Whether anybody was here the last time.
    met: bool,
    /// How each thing was when it was last told or heard of.
    known: HashMap<Key, u64>,
    say: VecDeque<Is>,
    /// What you've open, as far as friends know.
    open: Option<Key>,
    /// What there is that could be gone the next time.
    there: HashSet<Key>,
}

pub struct SharePlugin;

impl Plugin for SharePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shared>();
        if crate::line::Call::asked().is_none() {
            return;
        }
        let ready = |land: Option<Res<Land>>, ba: Option<Res<BuildAssets>>, wa: Option<Res<WorldAssets>>| land.is_some() && ba.is_some() && wa.is_some();
        app.add_systems(PreUpdate, (make_same, hands_off).chain().after(crate::coop::hear).run_if(ready))
            .add_systems(PostUpdate, (tag, tell_changes, tell_open).chain().run_if(ready).run_if(on_real_timer(EVERY)));
    }
}

/// For telling whether it's any different, whatever its things are numbered here.
fn print(items: &[Item], rest: impl Hash) -> u64 {
    fn plain(mut i: Item) -> Item {
        i.uid = 0;
        // What you've looked at is your own affair.
        i.known = None;
        for p in i.inside.iter_mut().flat_map(|g| g.items.iter_mut()) {
            p.item = plain(p.item.clone());
        }
        i
    }
    let mut h = DefaultHasher::new();
    let all: Vec<Item> = items.iter().cloned().map(plain).collect();
    serde_json::to_string(&all).unwrap_or_default().hash(&mut h);
    rest.hash(&mut h);
    h.finish()
}

fn things(g: &Grid) -> Vec<Item> {
    g.items.iter().map(|p| p.item.clone()).collect()
}

fn of_shelf(r: &Rummaged) -> u64 {
    print(&r.items, (r.unlocked, &r.hidden))
}

fn of_built(s: &StructureSave, open: bool) -> u64 {
    // (In steps, or a generator would be telling everybody about every drop it burns.)
    print(&s.storage.as_ref().map_or_else(Vec::new, things), (s.make, s.on, open, (s.fill * if s.fill > 30.0 { 0.05 } else { 2.0 }).ceil() as i32, (s.hp * 0.2).ceil() as i32))
}

fn of_bag(b: &BagSave) -> u64 {
    print(&b.items().cloned().collect::<Vec<_>>(), 0)
}

fn built(s: &Structure) -> Key {
    Key::Built(s.piece, s.slot, (s.plan.pos * 20.0).round().as_ivec3().to_array())
}

fn hold(bed: Option<&Bed>, stow: Option<&Stow>) -> Option<Key> {
    bed.map(|b| Key::Hold(b.0 as u16, 0)).or(stow.map(|s| Key::Hold(s.0 as u16, s.1 as u16 + 1)))
}

fn tag(mut commands: Commands, new: Query<Entity, (With<Dropped>, Without<Tag>)>) {
    for e in &new {
        commands.entity(e).insert(Tag(rand::random()));
    }
}

#[derive(SystemParam)]
struct Boxes<'w, 's> {
    keyed: Query<'w, 's, (Option<&'static Stocked>, Option<&'static Fallen>, Option<&'static Structure>, Option<&'static Tag>, Option<&'static Bed>, Option<&'static Stow>, Option<&'static Drop>)>,
}

fn dropped(d: &Drop) -> Key {
    Key::Crate(d.to.x as i32, d.to.z as i32)
}

impl Boxes<'_, '_> {
    fn key(&self, e: Entity) -> Option<Key> {
        match self.keyed.get(e).ok()? {
            (Some(s), ..) => Some(Key::Shelf(*s)),
            (_, Some(f), ..) => Some(Key::Body(f.0, f.1)),
            (_, _, Some(s), ..) if s.player_built => Some(built(s)),
            (_, _, _, Some(t), ..) => Some(Key::Bag(t.0)),
            (.., Some(d)) => Some(dropped(d)),
            (.., bed, stow, _) => hold(bed, stow),
        }
    }
}

/// Say what's different from how friends last had it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tell_changes(
    line: Res<Line>,
    friends: Res<Friends>,
    clock: Res<DayClock>,
    time: Res<Time>,
    mut shared: ResMut<Shared>,
    mut land: ResMut<Land>,
    (crates, mut drops, ties): (Query<(&Drop, &LootBox), Changed<LootBox>>, ResMut<Drops>, Res<Ties>),
    shelves: Shelves,
    touched: Query<(&Stocked, &LootBox, Option<&Locked>, &Touched), Or<(Changed<LootBox>, Changed<Locked>, Added<Touched>)>>,
    (bodies, trucks, holds): (Query<(&Fallen, &LootBox), Changed<LootBox>>, Query<&Truck>, Query<(Option<&Bed>, Option<&Stow>, Ref<LootBox>), Or<(With<Bed>, With<Stow>)>>),
    standing: Query<(&Structure, Option<&LootBox>, Option<&DoorHinge>)>,
    changed: Query<Entity, Or<(Changed<Structure>, Changed<LootBox>, Changed<DoorHinge>)>>,
    all_built: Query<(Entity, &Structure)>,
    bags: Bags,
    tags: Query<&Tag>,
) {
    let shared = &mut *shared;
    let news = std::mem::take(&mut land.news);
    if !friends.company() {
        // Whoever comes is told it all.
        shared.known.clear();
        shared.there.clear();
        shared.say.clear();
        shared.met = false;
        return;
    }
    // Yours goes for nothing if it's somebody else's to say how things are.
    let hush = !std::mem::replace(&mut shared.met, true) && !friends.yours();
    let everything = std::mem::take(&mut shared.all);
    let Shared { known, say: out, there, .. } = shared;
    if everything {
        known.clear();
    }
    let mut tell = |key: Key, print: u64, now: &dyn Fn() -> Option<String>| {
        if known.insert(key, print) != Some(print) {
            // Only how it is now is worth saying.
            out.retain(|(k, _)| *k != key);
            out.push_back((key, now()));
        }
    };

    if everything {
        for (s, r) in shelves.save(clock.now()) {
            tell(Key::Shelf(s), of_shelf(&r), &|| serde_json::to_string(&r).ok());
        }
        for (p, left) in land.save(time.elapsed_secs()) {
            tell(Key::Plant(p), 0, &|| Some(left.to_string()));
        }
    } else {
        for (s, b, l, t) in &touched {
            let r = note(b, l, t);
            tell(Key::Shelf(*s), of_shelf(&r), &|| serde_json::to_string(&r).ok());
        }
    }
    for (p, left) in news {
        tell(Key::Plant(p), (time.elapsed_secs() / 60.0) as u64, &|| Some(left.to_string()));
    }
    for (f, b) in &bodies {
        let r = note(b, None, &Touched(0.0));
        tell(Key::Body(f.0, f.1), of_shelf(&r), &|| serde_json::to_string(&r).ok());
    }

    if let Some(to) = drops.news.take() {
        say(&line, &Word::Crate(to.to_array()), false);
    }
    for (d, b) in &crates {
        let r = note(b, None, &Touched(0.0));
        tell(dropped(d), of_shelf(&r), &|| serde_json::to_string(&r).ok());
    }
    if everything || ties.is_changed() {
        // (Not every bit of a grudge wearing off.)
        let now = serde_json::to_string(&*ties).unwrap_or_default();
        tell(Key::Ties, print(&[], &now), &|| Some(now.clone()));
    }
    for t in trucks.iter().filter(|t| everything || !t.theirs) {
        if let Some(s) = t.stood() {
            tell(Key::Truck(t.n as u16), print(&[], s.print()), &|| serde_json::to_string(&s).ok());
        }
    }
    for (bed, stow, b) in holds.iter().filter(|(.., b)| everything || b.is_changed() && !b.is_added()) {
        if let Some(k) = hold(bed, stow) {
            let r = note(&b, None, &Touched(0.0));
            tell(k, of_shelf(&r), &|| serde_json::to_string(&r).ok());
        }
    }

    let mut now = HashSet::default();
    let mut raised: Vec<(Entity, &Structure)> = all_built.iter().filter(|(_, s)| s.player_built).collect();
    raised.sort_by_key(|(_, s)| StructureSave::rank(&s.slot));
    for (e, s) in raised {
        let key = built(s);
        now.insert(key);
        if (everything || changed.contains(e) || !there.contains(&key))
            && let Ok((s, loot, hinge)) = standing.get(e)
        {
            let open = hinge.is_some_and(|h| h.open);
            let s = StructureSave::of(s, loot);
            tell(key, of_built(&s, open), &|| serde_json::to_string(&(&s, open)).ok());
        }
    }
    for (e, b) in bags.each() {
        let Ok(t) = tags.get(e) else { continue };
        let key = Key::Bag(t.0);
        now.insert(key);
        if everything || changed.contains(e) || !there.contains(&key) {
            tell(key, of_bag(&b), &|| serde_json::to_string(&b).ok());
        }
    }
    for gone in there.difference(&now) {
        // (Unless it was a friend who said it was.)
        if known.remove(gone).is_some() {
            out.retain(|(k, _)| k != gone);
            out.push_back((*gone, None));
        }
    }
    *there = now;
    if hush {
        out.clear();
    }

    // A word's worth at a time.
    let mut some = Vec::new();
    let mut size = 0;
    while let Some((k, s)) = out.front() {
        size += 60 + s.as_ref().map_or(0, String::len);
        if size > FULL && !some.is_empty() {
            break;
        }
        some.push((*k, s.clone()));
        out.pop_front();
    }
    if !some.is_empty() {
        say(&line, &Word::Things(some), false);
    }
}

/// Say what you've opened, and when you've done with it. (After what you did to it.)
fn tell_open(line: Res<Line>, looting: Res<Looting>, mode: Res<UiMode>, boxes: Boxes, mut shared: ResMut<Shared>) {
    let open = looting.0.filter(|_| *mode == UiMode::Inventory).and_then(|e| boxes.key(e));
    if open != shared.open {
        shared.open = open;
        say(&line, &Word::Using(open), false);
    }
}

/// What a friend's looking through is theirs until they've done.
fn hands_off(
    mut commands: Commands,
    friends: Res<Friends>,
    shared: Res<Shared>,
    boxes: Boxes,
    all: Query<Entity, With<LootBox>>,
    held: Query<Entity, With<InUse>>,
    (mut looting, mut mode, mut notify): (ResMut<Looting>, ResMut<UiMode>, MessageWriter<Notify>),
) {
    if !shared.is_changed() || shared.using.is_empty() && held.is_empty() {
        return;
    }
    let mine = looting.0.and_then(|e| boxes.key(e));
    for e in &held {
        if !boxes.key(e).is_some_and(|k| shared.using.values().any(|u| *u == k)) {
            commands.entity(e).remove::<InUse>();
        }
    }
    for (n, k) in &shared.using {
        let name = friends.name(*n).unwrap_or("A friend").to_string();
        // Both at once: it's whoever sat down first.
        if mine == Some(*k) && friends.before_you(*n) {
            (looting.0, *mode) = (None, UiMode::Play);
            notify.write(Notify(format!("{name} got there first")));
        }
        for e in all.iter().filter(|e| !held.contains(*e) && boxes.key(*e) == Some(*k)) {
            commands.entity(e).insert(InUse(name.clone()));
        }
    }
}

/// Make things here as a friend says they are.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn make_same(
    mut commands: Commands,
    mut shared: ResMut<Shared>,
    friends: Res<Friends>,
    (time, terrain, ba, wa): (Res<Time>, Res<Terrain>, Res<BuildAssets>, Res<WorldAssets>),
    (mut colliders, mut grid, mut land, mut looted): (ResMut<Colliders>, ResMut<BaseGrid>, ResMut<Land>, ResMut<Looted>),
    mut shelves: Query<(Entity, &Stocked, &mut LootBox, Option<&mut Locked>), (Without<Structure>, Without<Dropped>, Without<Scav>)>,
    mut bodies: Query<(&Fallen, &mut LootBox), (With<Scav>, Without<Structure>, Without<Dropped>)>,
    mut structures: Query<(Entity, &mut Structure, Option<&mut LootBox>, Option<&mut DoorHinge>), (Without<Dropped>, Without<Scav>)>,
    mut bags: Query<(Entity, &Tag, &mut LootBox), (With<Dropped>, Without<Scav>)>,
    mut ties: ResMut<Ties>,
    (mut trucks, mut holds): (Query<&mut Truck>, Query<(Option<&Bed>, Option<&Stow>, Option<&Drop>, &mut LootBox), (Or<(With<Bed>, With<Stow>, With<Drop>)>, Without<Structure>, Without<Dropped>, Without<Scav>, Without<Stocked>)>),
    mut nodes: Query<(&mut ResourceNode, &Transform, Option<&TreeLook>)>,
    mut picked: Query<(&mut FiberPlant, &mut Visibility)>,
    names: Query<&Transform, Without<ResourceNode>>,
) {
    if std::mem::take(&mut shared.afresh) {
        for (e, s, ..) in structures.iter().filter(|(_, s, ..)| s.player_built) {
            destroy(&mut commands, &mut colliders, &mut grid, e, s);
        }
        for (e, ..) in &bags {
            commands.entity(e).despawn();
        }
        shared.known.clear();
        shared.there.clear();
        shared.say.clear();
        // (The rest once those are out of the way.)
        return;
    }
    if shared.heard.is_empty() {
        return;
    }
    for (from, (key, now)) in std::mem::take(&mut shared.heard) {
        let shared = &mut *shared;
        // What was on its way out about it is out of date.
        shared.say.retain(|(k, _)| *k != key);
        match (key, now) {
            (Key::Shelf(s), Some(now)) => {
                let Ok(mut r) = serde_json::from_str::<Rummaged>(&now) else { continue };
                r.items = r.items.into_iter().map(Item::again).collect();
                shared.known.insert(key, of_shelf(&r));
                if let Some((e, _, mut b, lock)) = shelves.iter_mut().find(|b| *b.1 == s) {
                    *b.bypass_change_detection() = r.again(&b.name.clone(), b.grid.w, b.grid.h);
                    if let Some(mut l) = lock {
                        l.bypass_change_detection().unlocked = r.unlocked;
                    }
                    commands.entity(e).insert(Touched(r.day));
                }
                looted.0.insert(s, r);
            }
            (Key::Body(whose, id), Some(now)) => {
                let Ok(mut r) = serde_json::from_str::<Rummaged>(&now) else { continue };
                r.items = r.items.into_iter().map(Item::again).collect();
                shared.known.insert(key, of_shelf(&r));
                if let Some((_, mut b)) = bodies.iter_mut().find(|(f, _)| (f.0, f.1) == (whose, id)) {
                    *b = r.again(&b.name.clone(), b.grid.w, b.grid.h);
                }
            }
            (Key::Built(..), Some(now)) => {
                let Ok((mut s, open)) = serde_json::from_str::<(StructureSave, bool)>(&now) else { continue };
                if !s.pos.iter().all(|p| p.is_finite()) {
                    continue;
                }
                s.storage = s.storage.map(Grid::again);
                shared.known.insert(key, of_built(&s, open));
                shared.there.insert(key);
                let had = structures.iter_mut().find(|(_, h, ..)| h.player_built && built(h) == key);
                match had {
                    Some((e, mut h, loot, hinge)) if h.make == s.make => {
                        (h.hp, h.fill, h.on) = (s.hp, s.fill, s.on);
                        if let (Some(mut l), Some(g)) = (loot, s.storage) {
                            l.grid = g;
                        }
                        if let Some(mut d) = hinge.filter(|d| d.open != open) {
                            d.open = open;
                            colliders.set_solid(e, !open);
                        }
                    }
                    had => {
                        if let Some((e, h, ..)) = had {
                            destroy(&mut commands, &mut colliders, &mut grid, e, &h);
                        }
                        let yaw = s.yaw;
                        let e = s.raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
                        if open {
                            colliders.set_solid(e, false);
                            commands.entity(e).insert(DoorHinge { open: true, angle: 1.6, base_yaw: yaw });
                        }
                    }
                }
            }
            (Key::Built(..), None) => {
                shared.known.remove(&key);
                if let Some((e, s, ..)) = structures.iter().find(|(_, h, ..)| h.player_built && built(h) == key) {
                    destroy(&mut commands, &mut colliders, &mut grid, e, s);
                }
            }
            (Key::Bag(n), Some(now)) => {
                let Ok(b) = serde_json::from_str::<BagSave>(&now) else { continue };
                if !b.at.is_finite() {
                    continue;
                }
                let b = b.theirs();
                shared.known.insert(key, of_bag(&b));
                shared.there.insert(key);
                match bags.iter_mut().find(|(_, t, _)| t.0 == n) {
                    Some((_, _, mut l)) => l.grid = b.into_grid(),
                    None => {
                        let e = b.lay(&mut commands);
                        commands.entity(e).insert(Tag(n));
                    }
                }
            }
            (Key::Bag(n), None) => {
                shared.known.remove(&key);
                if let Some((e, ..)) = bags.iter().find(|(_, t, _)| t.0 == n) {
                    commands.entity(e).despawn();
                }
            }
            (Key::Truck(n), Some(now)) => {
                let Ok(s) = serde_json::from_str::<Stood>(&now) else { continue };
                shared.known.insert(key, print(&[], s.print()));
                if let Some(mut t) = trucks.iter_mut().find(|t| t.n == n as usize) {
                    t.stand(&s, &terrain);
                }
            }
            (Key::Ties, Some(now)) => {
                let Ok(t) = serde_json::from_str::<Ties>(&now) else { continue };
                let now = ties.bypass_change_detection();
                *now = Ties { base: now.base, lead: now.lead, hot: now.hot, rev: now.rev + 1, ..t };
                shared.known.insert(key, print(&[], serde_json::to_string(&*ties).unwrap_or_default()));
            }
            (Key::Hold(..) | Key::Crate(..), Some(now)) => {
                let Ok(mut r) = serde_json::from_str::<Rummaged>(&now) else { continue };
                r.items = r.items.into_iter().map(Item::again).collect();
                shared.known.insert(key, of_shelf(&r));
                if let Some((.., mut b)) = holds.iter_mut().find(|(b, s, d, _)| d.map(dropped).or(hold(*b, *s)) == Some(key)) {
                    *b = r.again(&b.name.clone(), b.grid.w, b.grid.h);
                }
            }
            (Key::Plant(p), Some(left)) => {
                let left = left.parse::<f32>().unwrap_or(300.0).clamp(0.0, 3000.0);
                let Some(e) = land.had(p, left, time.elapsed_secs()) else { continue };
                if let Ok((mut n, tr, look)) = nodes.get_mut(e) {
                    if n.hp > 0.0 {
                        (n.hp, n.respawn) = (0.0, left);
                        let by = friends.body(from).and_then(|b| names.get(b).ok()).map_or(tr.translation + Vec3::X, |t| t.translation);
                        go_down(&mut commands, &mut colliders, &terrain, e, &n, tr, look, by, &wa);
                    }
                } else if let Ok((mut f, mut vis)) = picked.get_mut(e) {
                    f.bypass_change_detection().respawn = left;
                    *vis = Visibility::Hidden;
                }
            }
            _ => {}
        }
    }
}

/// Whether it's something you can go through, and a friend's hands are in it.
pub fn taken<'a>(kind: Interact, e: Entity, held: &'a Query<&InUse>) -> Option<&'a str> {
    held.get(e).ok().filter(|_| matches!(kind, Interact::Loot | Interact::Wear | Interact::Take)).map(|u| u.0.as_str())
}

/// The other half of `coop::trial`: each does things to the world in turn, and then both write down
/// how it all is.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn trial(
    mut commands: Commands,
    (t, mut done): (Res<crate::coop::Trial>, Local<u32>),
    (ba, wa, land): (Option<Res<BuildAssets>>, Option<Res<WorldAssets>>, Option<Res<Land>>),
    (terrain, time): (Res<Terrain>, Res<Time>),
    (mut colliders, mut grid): (ResMut<Colliders>, ResMut<BaseGrid>),
    mut structures: Query<(Entity, &mut Structure, Option<&mut LootBox>, Option<&DoorHinge>), (Without<Stocked>, Without<Dropped>)>,
    mut shelves: Query<(&Stocked, &mut LootBox, &GlobalTransform), Without<Dropped>>,
    mut nodes: Query<(Entity, &mut ResourceNode, &Transform, Option<&TreeLook>, &Planted), Without<crate::world::Depleted>>,
    (mut trucks, bags): (Query<&mut Truck>, Bags),
    mut toggles: MessageWriter<crate::player::DoorToggle>,
) {
    let (Some(ba), Some(wa), Some(land)) = (ba, wa, land) else { return };
    let Some(secs) = t.secs() else { return };
    let turn = (secs / 5.0) as u32;
    if turn < *done {
        return;
    }
    *done = turn + 1;
    let cell = crate::building::CELL;
    let c = (t.at / cell).round();
    let (i, j) = (c.x as i32 + 3, c.y as i32);
    let at = Vec3::new(i as f32 * cell, 0.0, j as f32 * cell);
    let at = at.with_y(terrain.height(at.x, at.z) + 0.4);
    let put = |piece, slot, pos: Vec3, storage: Option<Grid>| StructureSave { piece, pos: pos.to_array(), yaw: 0.0, depth: 1.0, slot, hp: 80.0, make: crate::building::Make::Wood, fill: 0.0, on: false, storage };
    match (if t.again { 0 } else { turn }, t.guest) {
        (4, false) => {
            let mut g = Grid::new(6, 5);
            for n in 1..4 {
                g.insert(Item::new(crate::items::ItemId::Bandage, n));
            }
            put(Piece::Foundation, Slot::Cell(i, j), at, None).raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
            put(Piece::Doorway, Slot::Edge(i, j, 0), at, None).raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
            put(Piece::Door, Slot::Door(i, j, 0), at, None).raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
            put(Piece::Storage, Slot::Free, at + Vec3::Y * 0.2, Some(g)).raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
            crate::drops::drop_at(&mut commands, at + Vec3::X * 6.0, vec![Item::new(crate::items::ItemId::Water, 2), Item::loaded(crate::items::ItemId::Ak74m, 12)]);
        }
        // Each cuts one down.
        (6, _) => {
            let by = t.at + Vec2::X * if t.guest { 60.0 } else { -60.0 };
            if let Some((e, mut n, tr, look, _)) = nodes.iter_mut().min_by(|a, b| a.2.translation.xz().distance(by).total_cmp(&b.2.translation.xz().distance(by))) {
                (n.hp, n.respawn) = (0.0, 300.0);
                go_down(&mut commands, &mut colliders, &terrain, e, &n, tr, look, tr.translation + Vec3::X, &wa);
            }
        }
        // And has something out of a cupboard, and the guest something of what's been put by.
        (7, _) => {
            let mut all: Vec<_> = shelves.iter_mut().filter(|(_, b, at)| !b.grid.items.is_empty() && at.translation().xz().distance(t.at) < 120.0).collect();
            all.sort_by_key(|(s, ..)| (s.site, s.nth));
            if let Some((_, b, _)) = all.get_mut(t.guest as usize) {
                b.grid.items.remove(0);
            }
            if t.guest {
                for (e, s, loot, _) in &mut structures {
                    if let (Piece::Storage, Some(mut l)) = (s.piece, loot.filter(|_| s.player_built)) {
                        l.grid.items.remove(1);
                    }
                    if s.piece == Piece::Door && s.player_built {
                        toggles.write(crate::player::DoorToggle(e));
                    }
                }
            }
        }
        (9, false) => {
            if let Some(mut t) = trucks.iter_mut().find(|t| t.n == 0) {
                let mut s = t.stood().unwrap_or_default();
                s.at = at.xz() + Vec2::new(0.0, 14.0);
                t.stand(&s, &terrain);
                t.theirs = false;
            }
        }
        (10, true) => {
            for (e, s, ..) in &structures {
                if s.piece == Piece::Storage && s.player_built {
                    destroy(&mut commands, &mut colliders, &mut grid, e, s);
                }
            }
        }
        _ => {}
    }
    let mut all: Vec<String> = Vec::new();
    for (_, s, loot, hinge) in structures.iter().filter(|s| s.1.player_built) {
        all.push(format!("{:?} {:?} {:.1} {:?} open {:?}", s.piece, s.slot, s.hp, loot.map(|l| l.grid.items.iter().map(|p| p.item.count).collect::<Vec<_>>()), hinge.map(|h| h.open)));
    }
    for (_, b) in bags.each() {
        all.push(format!("bag {:.1} {:?}", b.at.xz(), b.items().map(|i| (i.id, i.count, i.loaded)).collect::<Vec<_>>()));
    }
    let mut h: Vec<_> = shelves.iter().filter(|(.., at)| at.translation().xz().distance(t.at) < 120.0).map(|(s, b, _)| (s.site, s.nth, b.grid.items.len())).collect();
    h.sort();
    let mut cut: Vec<String> = land.save(time.elapsed_secs()).iter().map(|p| format!("{:?}", p.0)).collect();
    cut.sort();
    all.push(format!("cupboards {h:?}"));
    all.push(format!("cut {cut:?}"));
    all.extend(trucks.iter().filter(|t| t.n == 0).map(|t| format!("truck {:.1} parked {}", t.go.at, t.stood().is_some())));
    all.sort();
    info!("SHARE {} :\n  {}", turn * 5, all.join("\n  "));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemId;

    #[test]
    fn numbering_things_again_changes_nothing_else() {
        let mut case = Item::new(ItemId::AmmoCase, 1);
        assert!(case.inside.as_mut().unwrap().insert(Item::new(ItemId::Ammo762, 40)).is_none());
        let r = Rummaged { day: 3.0, unlocked: true, items: vec![Item::new(ItemId::Bandage, 2), case], hidden: vec![1] };
        let mut b: Rummaged = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        b.items = b.items.into_iter().map(Item::again).collect();
        assert_eq!(of_shelf(&r), of_shelf(&b));
        assert!(b.items.iter().zip(&r.items).all(|(a, b)| a.uid != b.uid));
        // One bandage fewer is another matter.
        b.items[0].count = 1;
        assert_ne!(of_shelf(&r), of_shelf(&b));
    }

    #[test]
    fn a_key_gets_there_whole() {
        let keys = vec![(Key::Shelf(Stocked { site: u64::MAX - 5, nth: 3 }), Some("{}".to_string())), (Key::Built(Piece::Door, Slot::Door(-3, 4, 1), [-20, 5, 900_000]), None), (Key::Body(1, 7), None)];
        let sent = postcard::to_allocvec(&keys).unwrap();
        assert_eq!(postcard::from_bytes::<Vec<Is>>(&sent).unwrap(), keys);
    }
}
