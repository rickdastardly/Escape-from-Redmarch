//! Who lives where. Every camp, crossroads and farmyard with somebody in it is a home: its people
//! turn up while you're still some way off, are put away again once you've left them well behind,
//! and stay dead for a day or so if you kill them. Only so many are about at once, however big the
//! place, and there's always the odd one out walking the woods.

use crate::{
    WorldRng,
    ai::{Mode, Role, Scav, ScavAssets, spawn_for},
    factions::{Side, Ties},
    items::ItemId,
    physics::Colliders,
    player::Player,
    region::REGION,
    sky::DayClock,
    terrain::Terrain,
    world::Camps,
};
use bevy::prelude::*;
use rand::Rng;

/// Where they turn up: near enough to matter, too far to see it happen.
const FROM: f32 = 108.0;
const TO: f32 = 168.0;
/// How far behind you they're put away, and how far if somebody nearer wants the room.
const GONE: f32 = 240.0;
const SPARE: f32 = 185.0;
/// Nobody turns up closer to you than this, even if you've just woken up in their yard.
const CLEAR: f32 = 26.0;
/// The most there are at once, raiders and the Sexton's lot aside.
const MOST: usize = 13;

pub struct Home {
    pub at: Vec2,
    many: (u8, u8),
    pub side: Side,
    /// How many are left of those who live here, if they've been met.
    left: Option<u8>,
    /// The day somebody moves back in after they've all been killed.
    pub back: f32,
    here: Vec<Entity>,
}

#[derive(Resource, Default)]
pub struct Homes {
    pub all: Vec<Home>,
    next: f32,
    walkers: f32,
    was: Option<Vec2>,
    /// You've just turned up somewhere, and the place is still going up round you.
    fresh: bool,
    /// The ones a friend's game is looking after (coop.rs).
    pub theirs: std::collections::HashSet<u16>,
    /// Emptied since anybody asked, for telling friends.
    pub emptied: Vec<(u16, f32)>,
}

pub struct HomesPlugin;

impl Plugin for HomesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Homes>().init_resource::<crate::haven::Haven>().add_systems(Startup, settle.in_set(crate::StartupSet::Late)).add_systems(Update, (rouse, walk_off).run_if(resource_exists::<ScavAssets>).run_if(crate::raid::offline)).add_observer(drop_gun);
    }
}

impl Homes {
    /// The ones with nobody left, and when somebody's back.
    pub fn save(&self, day: f32) -> Vec<(u16, f32)> {
        self.all.iter().enumerate().filter(|(_, h)| h.back > day).map(|(i, h)| (i as u16, h.back)).collect()
    }

    /// The ones with people of ours in them.
    pub fn ours(&self) -> Vec<u16> {
        self.all.iter().enumerate().filter(|(_, h)| !h.here.is_empty()).map(|(i, _)| i as u16).collect()
    }

    /// Somebody a friend's game was looking after is ours to look after now.
    pub fn take_in(&mut self, i: u16, e: Entity) {
        if let Some(h) = self.all.get_mut(i as usize) {
            h.here.push(e);
        }
    }

    /// A friend's game had somebody there first: ours are never mind.
    pub fn give_up(&mut self, commands: &mut Commands, i: u16) {
        for e in self.all.get_mut(i as usize).into_iter().flat_map(|h| h.here.drain(..)) {
            if let Ok(mut c) = commands.get_entity(e) {
                c.despawn();
            }
        }
    }

    pub fn load(&mut self, empty: &[(u16, f32)]) {
        for h in &mut self.all {
            (h.left, h.back) = (None, 0.0);
            h.here.clear();
        }
        for (i, back) in empty {
            if let Some(h) = self.all.get_mut(*i as usize) {
                h.back = *back;
            }
        }
        self.was = None;
    }
}

/// The middle's camps first, in the order they were made, then the region's: a save tells them
/// apart by where they are in this list.
fn settle(mut homes: ResMut<Homes>, camps: Res<Camps>, story: Res<crate::story::Story>) {
    move_in(&mut homes, &camps.0, &story.defs);
}

fn move_in(homes: &mut Homes, camps: &[Vec3], tasks: &[crate::story::TaskDef]) {
    let home = |at, many, hard| Home { at, many, side: crate::factions::of_home(at, hard), left: None, back: 0.0, here: Vec::new() };
    homes.all = camps.iter().map(|c| home(c.xz(), (2, 3), false)).chain(REGION.homes.iter().filter(|h| crate::story::PEOPLE.iter().all(|p| p.at.distance(h.at) > 60.0) && (0..crate::folk::PEOPLE.len()).all(|i| crate::folk::home(i).distance(h.at) > 45.0)).map(|h| home(h.at, h.many, h.hard))).collect();
    // Where a task sends you to clear them out there are enough of them for it.
    for o in tasks.iter().flat_map(|d| &d.objectives) {
        let crate::story::Objective::Kill { near: Some(at), count, who, .. } = o else { continue };
        // Whose it says, or anybody's.
        let suits = |s: Side| match who {
            Some(crate::story::Who::Garrison) => s == Side::Garrison,
            Some(crate::story::Who::Tide) => s == Side::Tide,
            Some(crate::story::Who::Chapter) => s == Side::Chapter,
            Some(_) => s == Side::Loose,
            // (Anybody but the ones who'd have you in for tea.)
            None => !matches!(s, Side::Union | Side::Fen | Side::Wells | Side::Lines | Side::Yours),
        };
        // Nobody of that sort lives there yet: they've moved in on whoever did.
        if !homes.all.iter().any(|h| at.holds(h.at, 0.0)) {
            // (Or nobody at all: they've only just found the place themselves.)
            if let Some(r) = at.round() {
                homes.all.push(home(r.truncate(), (2, 4), false));
            }
        }
        if !homes.all.iter().any(|h| at.holds(h.at, 0.0) && suits(h.side)) {
            let to = match who {
                Some(crate::story::Who::Tide) => Side::Tide,
                Some(crate::story::Who::Chapter) => Side::Chapter,
                Some(crate::story::Who::Garrison) => Side::Garrison,
                _ => Side::Loose,
            };
            homes.all.iter_mut().filter(|h| at.holds(h.at, 0.0)).for_each(|h| h.side = to);
        }
        let mut there: Vec<&mut Home> = homes.all.iter_mut().filter(|h| at.holds(h.at, 0.0) && suits(h.side)).collect();
        while !there.is_empty() && there.iter().map(|h| h.many.0 as u32).sum::<u32>() < (*count).min(MOST as u32 - 2) {
            let least = there.iter_mut().min_by_key(|h| h.many.0).unwrap();
            least.many.0 += 1;
            least.many.1 = least.many.1.max(least.many.0);
        }
    }
    homes.walkers = 90.0;
}

/// Somewhere near `at` with room to stand, not right by `clear_of`.
pub(crate) fn room(at: Vec2, reach: f32, clear_of: Vec2, terrain: &Terrain, colliders: &Colliders, rng: &mut impl Rng) -> Option<Vec3> {
    (0..12).find_map(|_| {
        let p = at + Vec2::new(rng.random_range(-reach..reach), rng.random_range(-reach..reach));
        if p.distance(clear_of) < CLEAR {
            return None;
        }
        let h = terrain.height(p.x, p.y);
        if !terrain.in_play_area(p.x, p.y) || h < terrain.water_at(p.x, p.y) + 0.1 {
            return None;
        }
        let feet = Vec3::new(p.x, h, p.y);
        let feet = feet.with_y(colliders.floor_under(feet, 0.3, 0.5).map_or(h, |f| f.max(h)));
        colliders.room_at(feet + Vec3::Y * 0.05, 0.4, 1.7).then_some(feet)
    })
}

#[allow(clippy::too_many_arguments)]
fn rouse(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<DayClock>,
    (assets, terrain, colliders): (Res<ScavAssets>, Res<Terrain>, Res<Colliders>),
    mut homes: ResMut<Homes>,
    mut rng: ResMut<WorldRng>,
    mode: Res<crate::UiMode>,
    (place, story, ties, friends): (crate::menu::Place, Res<crate::story::Story>, Res<Ties>, Res<crate::coop::Friends>),
    haven: Res<crate::haven::Haven>,
    players: Query<&Transform, With<Player>>,
    scavs: Query<(Entity, &Scav, &Transform)>,
) {
    let Ok(me) = players.single() else { return };
    let homes = &mut *homes;
    homes.next -= time.delta_secs();
    // (Nobody's put out behind the menu: that would be before you're anywhere.)
    if homes.next > 0.0 || crate::trailer::active() || *mode == crate::UiMode::Menu {
        return;
    }
    homes.next = 0.4;
    let (p, day, rng) = (me.translation.xz(), clock.day as f32 + clock.t, &mut rng.0);
    // Just woken up here, or loaded a game: whoever is about is about already.
    // (Once there are walls and floors to put them between.)
    homes.fresh |= homes.was.replace(p).is_none_or(|w| w.distance(p) > 60.0);
    if homes.fresh && !place.ready(p) {
        return;
    }
    let fresh = std::mem::take(&mut homes.fresh);

    let mut alive = scavs.iter().filter(|(_, s, _)| !s.dead && !s.raid && s.side != Side::Yours && matches!(s.role, Role::Scav | Role::Garrison)).count();
    let far = |e: &Entity| scavs.get(*e).map_or(f32::MAX, |(_, _, t)| t.translation.xz().distance(p));
    let live = |e: &Entity| scavs.get(*e).is_ok_and(|(_, s, _)| !s.dead);
    let away = |commands: &mut Commands, i: usize, h: &mut Home| {
        let left = h.here.iter().filter(|e| live(e)).count();
        // (The dead are cleared away by the director, a few at a time.)
        for e in h.here.drain(..).filter(|e| live(e)) {
            friends.part(commands, e, scavs.get(e).map_or(h.at, |s| s.2.translation.xz()), Some(i as u16));
        }
        h.left = Some(left as u8);
        left
    };
    for (i, h) in homes.all.iter_mut().enumerate().filter(|(_, h)| !h.here.is_empty()) {
        if !h.here.iter().any(live) {
            h.here.clear();
            (h.left, h.back) = (None, day + rng.random_range(0.8..1.6));
            homes.emptied.push((i as u16, h.back));
        } else if h.here.iter().map(far).fold(h.at.distance(p), f32::min) > GONE {
            alive -= away(&mut commands, i, h).min(alive);
        }
    }

    // Nearest first.
    let from = if fresh { 0.0 } else { FROM };
    let mut near: Vec<(f32, usize)> = homes.all.iter().enumerate().filter(|(i, h)| h.here.is_empty() && !haven.holds(h.at, 6.0) && day >= h.back && !homes.theirs.contains(&(*i as u16)) && (h.at.distance(p) > TO || !ties.keeps_out(h.at))).map(|(i, h)| (h.at.distance(p), i)).filter(|(d, _)| (from..TO).contains(d)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // One a time, or it shows as a hitch.
    for (_, i) in near.into_iter().take(if fresh { 5 } else { 1 }) {
        let n = homes.all[i].left.unwrap_or_else(|| rng.random_range(homes.all[i].many.0..=homes.all[i].many.1)) as usize;
        // (There's always room for the ones you've been sent after.)
        let most = if story.after(homes.all[i].at) { MOST + 5 } else { MOST };
        while alive + n > most {
            let spare = homes.all.iter_mut().enumerate().filter(|(_, h)| h.here.iter().any(live)).map(|(i, h)| (h.here.iter().map(far).fold(f32::MAX, f32::min), i, h)).max_by(|a, b| a.0.total_cmp(&b.0));
            match spare {
                Some((d, i, h)) if d > SPARE => alive -= away(&mut commands, i, h).min(alive),
                _ => break,
            }
        }
        if alive + n > most {
            continue;
        }
        let h = &mut homes.all[i];
        let role = if h.side == Side::Garrison { Role::Garrison } else { Role::Scav };
        let reach = if h.at.distance(p) < CLEAR + 8.0 { 40.0 } else { 6.0 };
        for k in 0..n {
            // One of a camp with a tower is up it.
            let up = crate::campworks::lookout(h.at, 22.0).filter(|_| k == 0 && n > 1);
            if let Some((at, yaw)) = up {
                let at = Vec3::new(at.x, terrain.height(at.x, at.y), at.y);
                let floor = at + Vec3::Y * crate::campworks::LOOKOUT;
                let e = spawn_for(&mut commands, &assets, &terrain, at, at, false, role, h.side, None, Some(ItemId::Ak74m), rng);
                commands.entity(e).queue(move |mut who: EntityWorldMut| {
                    if let Some(mut s) = who.get_mut::<Scav>() {
                        (s.perch, s.yaw, s.goal, s.home) = (Some(floor), yaw, floor, floor);
                    }
                    if let Some(mut t) = who.get_mut::<Transform>() {
                        t.translation = floor;
                    }
                });
                h.here.push(e);
                alive += 1;
                continue;
            }
            if let Some(at) = room(h.at, reach, p, &terrain, &colliders, rng) {
                h.here.push(spawn_for(&mut commands, &assets, &terrain, at, at, false, role, h.side, None, None, rng));
                alive += 1;
            }
        }
    }

    // Somebody on their way somewhere, once in a while.
    homes.walkers -= 0.4;
    if homes.walkers <= 0.0 && friends.first_about(p) && alive + 2 <= MOST && !crate::market::holds(p, 140.0) {
        homes.walkers = rng.random_range(80.0..200.0);
        let at = p + Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU)) * rng.random_range(130.0..160.0);
        if let Some(at) = room(at, 12.0, p, &terrain, &colliders, rng).filter(|at| !haven.holds(at.xz(), 15.0)) {
            // They'll wander about somewhere on your side of where they came from, but not round
            // the shelter.
            let to = room(at.xz().lerp(p, 0.55), 20.0, p, &terrain, &colliders, rng).filter(|to| !haven.holds(to.xz(), 25.0)).unwrap_or(at);
            let own = crate::factions::of_home(at.xz(), rng.random::<f32>() < 0.55);
            for _ in 0..rng.random_range(1..=2) {
                let e = spawn_for(&mut commands, &assets, &terrain, at, to, false, Role::Scav, own, None, None, rng);
                commands.entity(e).insert(Walker);
            }
            // And now and then somebody they can't stand is coming the other way.
            let foes: Vec<Side> = Side::ALL.into_iter().chain([Side::Loose]).filter(|s| s.feuds(own)).collect();
            if !foes.is_empty() && alive + 4 <= MOST && rng.random::<f32>() < 0.4 {
                let foe = foes[rng.random_range(0..foes.len())];
                let across = Vec2::from_angle(rng.random_range(-0.5..0.5)).rotate(at.xz() - p);
                if let Some(from) = room(p + across * 0.6 + across.perp() * 0.35, 12.0, p, &terrain, &colliders, rng).filter(|f| !haven.holds(f.xz(), 15.0)) {
                    for _ in 0..rng.random_range(1..=2) {
                        let e = spawn_for(&mut commands, &assets, &terrain, from, to, false, Role::Scav, foe, None, None, rng);
                        commands.entity(e).insert(Walker);
                    }
                }
            }
        }
    }
}

impl Homes {
    /// Where people live within a place, and whose they are.
    pub(crate) fn within<'a>(&'a self, at: &'a crate::story::Spot) -> impl Iterator<Item = (Vec2, Side)> + 'a {
        self.all.iter().filter(|h| at.holds(h.at, 0.0)).map(|h| (h.at, h.side))
    }
}

/// Belongs to no home, so nothing keeps count of them.
#[derive(Component)]
pub struct Walker;

/// They walk off for good once they're far enough behind.
fn walk_off(mut commands: Commands, friends: Res<crate::coop::Friends>, walkers: Query<(Entity, &Scav, &Transform), With<Walker>>, players: Query<&Transform, With<Player>>) {
    let Ok(me) = players.single() else { return };
    for (e, s, t) in &walkers {
        if !s.dead && s.mode != Mode::Engage && t.translation.distance(me.translation) > GONE {
            friends.part(&mut commands, e, t.translation.xz(), None);
        }
    }
}

/// Take their gun with them when they go.
pub fn drop_gun(gone: On<Remove<crate::ai::HeldGun>>, held: Query<&crate::ai::HeldGun>, mut commands: Commands) {
    if let Ok(h) = held.get(gone.entity) {
        commands.entity(h.gun).try_despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_home_has_room_for_the_people_in_it() {
        let t = Terrain::generate(crate::terrain::SEED);
        let c = Colliders::default();
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(4);
        for h in &REGION.homes {
            assert!(room(h.at, 6.0, Vec2::INFINITY, &t, &c, &mut rng).is_some(), "nowhere to stand at {}", h.at);
        }
    }

    /// Wherever a task sends you to clear people out, there are people to clear out, and of the
    /// right sort.
    #[test]
    fn there_is_somebody_to_find() {
        use crate::story::{Objective, TERRITORIES, Who, parse};
        let tasks: Vec<_> = TERRITORIES.iter().flat_map(|t| parse(t).unwrap()).collect();
        let mut homes = Homes::default();
        move_in(&mut homes, &[], &tasks);
        let mut wrong = Vec::new();
        for d in &tasks {
            for o in &d.objectives {
                let Objective::Kill { near: Some(at), who, count, .. } = o else { continue };
                // (The middle's own camps aren't in this.)
                if at.round().is_some_and(|r| r.xy().length() < 260.0) {
                    continue;
                }
                let fits = |s: Side| match who {
                    Some(Who::Garrison) => s == Side::Garrison,
                    Some(Who::Tide) => s == Side::Tide,
                    Some(Who::Chapter) => s == Side::Chapter,
                    _ => !matches!(s, Side::Union | Side::Fen | Side::Wells | Side::Lines),
                };
                let n: u32 = homes.all.iter().filter(|h| at.holds(h.at, 0.0) && fits(h.side)).map(|h| h.many.0 as u32).sum();
                if n < (*count).min(5) {
                    wrong.push(format!("{}: {n} of {count} at {at:?}", d.id));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
