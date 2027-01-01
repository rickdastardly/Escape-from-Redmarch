//! Where the people you trade with do it. Beside each one's fire there's an awning over a table with
//! what they have for sale today laid out on it, the real things out of `trade::stock`, and their
//! boxes and shelves behind.

use crate::{
    arsenal,
    campworks::{fly, timber},
    drops,
    items::{Category, ItemId, LootBox, Item},
    landmarks::{bar, bx, tilted},
    market,
    mason::Builder,
    player::Player,
    region::REGION,
    sky::DayClock,
    stores::{self, Trade},
    story::PEOPLE,
    street::{Kit, Masonry, SHELF_LEVELS, SHELF_W},
    terrain::Terrain,
    town::Spot,
    trade::{deals_in, stock},
    weapons::HandKind,
};
use bevy::{platform::collections::HashMap, prelude::*};
use rand::{Rng, seq::SliceRandom, SeedableRng, rngs::StdRng};
use std::f32::consts::{PI, TAU};

/// The awning, across and deep, and the table under it: how long, how deep, how high, and how far in
/// its middle is.
const COVER: (f32, f32) = (3.3, 2.9);
const TABLE: (f32, f32, f32, f32) = (2.3, 0.92, 0.80, 0.95);
/// How near you are before anything's put out, and how far off before it's taken in.
const NEAR: f32 = 45.0;
const FAR: f32 = 65.0;

/// The front of the awning, in the middle, looking the way the trader does. None if there's no room
/// beside that fire, or it's too steep.
fn pitch(who: usize, high: &dyn Fn(f32, f32) -> f32) -> Option<Spot> {
    let p = &PEOPLE[who];
    let towards = (Vec2::new(0.0, 4.0) - p.at).normalize();
    let yaw = (-towards.x).atan2(-towards.y);
    let rot = Quat::from_rotation_y(yaw);
    // To the right of them, where they stand to that side of the fire, or else to the left.
    const SPOTS: [(f32, f32); 10] = [(3.9, -1.5), (4.3, -0.3), (-4.4, -1.8), (-4.6, -0.8), (4.6, -3.4), (-4.8, -3.6), (5.6, -1.6), (-6.0, -2.0), (3.6, -5.4), (-3.4, -5.6)];
    let all = SPOTS.into_iter().filter_map(|(x, z)| {
        let at = |x: f32, z: f32| p.at + (rot * Vec3::new(x, 0.0, z)).xz();
        let (front, mid) = (at(x, z), at(x, z + COVER.1 * 0.5));
        let y = high(mid.x, mid.y);
        let steep = [(-1.0f32, 0.0f32), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)].iter().map(|(a, b)| {
            let q = at(x + a * COVER.0 * 0.5, z + b * COVER.1);
            (high(q.x, q.y) - y).abs()
        });
        // (The nearest that's level enough, and if none of them is, the best there is.)
        let steep = steep.fold(0.0, f32::max).max(0.42);
        (steep < 0.8 && REGION.free(mid, 2.3)).then_some((steep, Spot { rot, origin: Vec3::new(front.x, y, front.y), yaw }))
    });
    all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
}

/// What stands on shelves behind them, if they sell anything of that kind.
fn shelved(who: usize) -> Option<Trade> {
    let sells = |c| deals_in(who, c);
    if sells(Category::Food) {
        Some(Trade::Grocer)
    } else if sells(Category::Medical) {
        Some(Trade::Chemist)
    } else {
        sells(Category::Tool).then_some(Trade::Motor)
    }
}

/// Everything that's always there.
pub fn build(kit: &Kit, commands: &mut Commands, meshes: &mut Assets<Mesh>, colliders: &mut crate::physics::Colliders, terrain: &Terrain) {
    for who in 0..PEOPLE.len() {
        let Some(o) = pitch(who, &|x, z| terrain.height(x, z)) else {
            info!("no room for {}'s table", PEOPLE[who].name);
            continue;
        };
        let mut b = Builder::new(kit, o.origin, false);
        let rng = &mut StdRng::seed_from_u64(0x9172 ^ who as u64);
        // How high the ground is there, in the pitch's own space.
        let low = |x: f32, z: f32| {
            let q = o.at(x, 0.0, z);
            terrain.height(q.x, q.z) - o.origin.y
        };
        // (Its ridge along the table, or there's a pole between you and them.)
        let along = Spot { rot: o.rot * Quat::from_rotation_y(PI * 0.5), origin: o.at(-COVER.0 * 0.5, 0.0, COVER.1 * 0.5), yaw: o.yaw + PI * 0.5 };
        fly(&mut b, &along, (COVER.1, COVER.0), 2.1, 2.6);
        table(&mut b, &o, who, &low);
        market::slate(&mut b, &o, Vec3::new(-COVER.0 * 0.5 - 0.42, low(-2.0, -0.2) - 0.02, -0.15), rng.random_range(-0.35..0.0));
        if let Some(trade) = shelved(who) {
            let at = o.at(-0.72, low(-0.72, 2.5), 2.5);
            b.decor("shelves", at, Quat::from_rotation_y(o.yaw + PI), 1.0);
            b.block("shelves", at + Vec3::Y, Vec3::new(SHELF_W * 0.5, 1.0, 0.24), o.yaw);
            stores::fill(&mut b, at, o.yaw + PI, &SHELF_LEVELS[..4], &[true; 4], (SHELF_W, 0.45), trade, 0.75);
        } else {
            stack(&mut b, &o, (-0.75, 2.35), &["crate", "crate"], &low, rng);
        }
        let arms = [Category::Weapon, Category::Ammo].into_iter().any(|c| deals_in(who, c));
        stack(&mut b, &o, (0.55, 2.35), if arms { &["weapon_crate", "box"] } else { &["crate", "box"] }, &low, rng);
        // What didn't fit under it.
        for (x, z, turn) in [(COVER.0 * 0.5 + 0.35, 1.0f32, 0.3f32), (COVER.0 * 0.5 + 0.42, 1.55, -0.2)] {
            let name = if arms { "jerrycan" } else { "box" };
            let size = kit.props[name].size;
            b.decor(name, o.at(x, low(x, z), z), o.rot * Quat::from_rotation_y(turn + rng.random_range(-0.3..0.3)), 1.0);
            b.block(name, o.at(x, low(x, z) + size.y * 0.5, z), size * 0.5, o.yaw + turn);
        }
        if deals_in(who, Category::Food) {
            for (x, z, big, full) in [(-1.35f32, 1.75f32, 0.85f32, None), (-1.42, 1.25, 0.72, None)] {
                market::sack(&mut b, &o, [x, low(x, z) - 0.02, z], big, full);
            }
        }
        market::stool(&mut b, &o, Vec3::new(0.25, low(0.25, 1.75), 1.75), rng);
        b.candle(o.at(TABLE.0 * 0.5 - 0.12, TABLE.2, TABLE.3 + 0.28), 0.022, 0.11);
        b.candle(o.at(TABLE.0 * 0.5 - 0.21, TABLE.2, TABLE.3 + 0.34), 0.02, 0.07);
        b.out.raise(commands, meshes, colliders, kit, None, &|_, _, _, _| None);
    }
}

/// Boards on trestles, with a cloth over the front of them.
fn table(b: &mut Builder, o: &Spot, who: usize, low: &dyn Fn(f32, f32) -> f32) {
    let wood = timber(b);
    let (long, deep, high, z) = TABLE;
    for s in [-1.0f32, 1.0] {
        let x = s * (long * 0.5 - 0.28);
        for q in [-1.0f32, 1.0] {
            for e in [-1.0f32, 1.0] {
                let foot = Vec3::new(x + e * 0.17, low(x, z + q * 0.3) - 0.03, z + q * 0.34);
                bar(b, o, foot, Vec3::new(x, high - 0.05, z + q * 0.27), 0.05, &wood);
            }
        }
        bar(b, o, Vec3::new(x, high - 0.065, z - deep * 0.46), Vec3::new(x, high - 0.065, z + deep * 0.46), 0.055, &wood);
    }
    for i in 0..5 {
        let w = deep / 5.0;
        bx(b, o, [0.0, high - 0.02, z - deep * 0.5 + (i as f32 + 0.5) * w], [long, 0.036, w - 0.008], &wood, false);
    }
    // (Three widths of it, each hanging its own way.)
    let cloth = (b.kit.curtains[who % b.kit.curtains.len()].clone(), 0.9);
    for i in 0..3 {
        let w = long / 3.0;
        let drop = [0.36, 0.375, 0.365][(i + who) % 3];
        let x = (i as f32 - 1.0) * w;
        tilted(b, o, [x, high - drop * 0.5 + 0.002, z - deep * 0.5 - 0.012 - 0.004 * (i % 2) as f32], Quat::from_rotation_z([0.012, -0.015, 0.008][i]), [w + 0.02, drop, 0.006], &cloth);
        bx(b, o, [x, high + 0.0005, z - deep * 0.5 + 0.13], [w + 0.01, 0.004, 0.28], &cloth, false);
    }
    b.block("table", o.at(0.0, high * 0.5, z), Vec3::new(long * 0.5, high * 0.5, deep * 0.5), o.yaw);
}

/// One thing on another, not quite straight.
fn stack(b: &mut Builder, o: &Spot, (x, z): (f32, f32), names: &[&'static str], low: &dyn Fn(f32, f32) -> f32, rng: &mut StdRng) {
    let mut y = low(x, z);
    let mut widest = Vec3::ZERO;
    let foot = y;
    for name in names {
        let size = b.kit.props[*name].size;
        // (Its long side along the back.)
        let turn = if size.z > size.x { PI * 0.5 } else { 0.0 } + rng.random_range(-0.1..0.1);
        b.decor(name, o.at(x, y, z), o.rot * Quat::from_rotation_y(turn), 1.0);
        widest = widest.max(Vec3::new(size.x.max(size.z), 0.0, size.x.min(size.z)));
        y += size.y;
    }
    b.block("crates", o.at(x, (foot + y) * 0.5, z), Vec3::new(widest.x * 0.5, (y - foot) * 0.5, widest.z * 0.5), o.yaw);
}

/// Where on the table each of today's things goes: a gun or two along the back, and small things in
/// rows in front of them. Turned about its own middle by the angle.
fn laid(who: usize, day: u32) -> Vec<(ItemId, Vec3, f32)> {
    let (long, deep, high, z) = TABLE;
    let dice = &mut StdRng::seed_from_u64(0x7ab1e ^ who as u64 ^ (day as u64) << 8);
    let has: Vec<ItemId> = stock(who, day).into_iter().map(|o| o.id).collect();
    let mut out = Vec::new();
    let gun = |id: &ItemId| id.def().cat == Category::Weapon && (*id == ItemId::Rifle || arsenal::model(HandKind::from_item(*id)).is_some());
    let long_guns: Vec<_> = has.iter().copied().filter(|i| gun(i) && i.def().w >= 4).take(2).collect();
    for (i, id) in long_guns.iter().enumerate() {
        out.push((*id, Vec3::new(-0.12 + 0.1 * i as f32, high + 0.004, z + deep * 0.5 - 0.13 - 0.25 * i as f32), PI * 0.5 + dice.random_range(-0.05..0.05)));
    }
    // One helmet, in the corner.
    let mut left = -long * 0.5 + 0.12;
    if let Some(id) = has.iter().find(|i| i.def().cat == Category::Helmet && crate::icons::model(**i).is_some()) {
        out.push((*id, Vec3::new(-long * 0.5 + 0.2, high, z - deep * 0.5 + 0.2), PI + 0.3));
        left += 0.32;
    }
    // Packs stand on the ground in front of it.
    for (i, id) in has.iter().filter(|i| i.def().cat == Category::Backpack && crate::icons::model(**i).is_some()).take(2).enumerate() {
        out.push((*id, Vec3::new(long * 0.5 - 0.3 - 0.52 * i as f32, 0.0, z - deep * 0.5 - 0.16), PI + dice.random_range(-0.3..0.3)));
    }
    let mut small: Vec<_> = has.iter().copied().filter(|i| (drops::has_shape(*i) || matches!(i.def().cat, Category::Ammo | Category::Magazine)) && i.def().w <= 2 && i.def().h <= 2).collect();
    small.shuffle(dice);
    // (Rounds and magazines are in plain boxes: a few of those, after what has a look of its own.)
    small.sort_by_key(|i| !drops::has_shape(*i));
    let shapes = small.iter().filter(|i| drops::has_shape(**i)).count();
    small.truncate(shapes + 4);
    let rows = 3 - long_guns.len().min(2);
    let mut n = 0;
    for row in 0..rows {
        let mut x = if row == 0 { left } else { -long * 0.5 + 0.12 };
        while x < long * 0.5 - 0.3 && n < small.len().min(26) {
            let id = small[n];
            n += 1;
            if out.iter().any(|o| o.0 == id) {
                continue;
            }
            // More of one than another.
            for k in 0..dice.random_range(1..=2) {
                out.push((id, Vec3::new(x + dice.random_range(-0.015..0.015), high, z - deep * 0.5 + 0.13 + 0.27 * row as f32 + 0.12 * k as f32), PI + dice.random_range(-0.35..0.35)));
            }
            x += dice.random_range(0.16..0.22);
        }
    }
    out
}

/// What's out on the tables near you: whose, which day's, and all of it.
#[derive(Default)]
struct Out(HashMap<usize, (u32, Entity)>);

fn lay_out(mut commands: Commands, time: Res<Time<Real>>, mut wait: Local<f32>, mut out: Local<Out>, clock: Res<DayClock>, terrain: Res<Terrain>, kit: Option<Res<Masonry>>, players: Query<&Transform, With<Player>>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || kit.is_none() {
        return;
    }
    *wait = 0.7;
    // (By the clock on the wall, so that it's all out by the time a loading screen lifts.)
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    let day = clock.day;
    out.0.retain(|who, (was, e)| {
        let stays = PEOPLE[*who].at.distance(me) < FAR && *was == day;
        if !stays {
            commands.entity(*e).despawn();
        }
        stays
    });
    for (who, p) in PEOPLE.iter().enumerate().filter(|(_, p)| p.at.distance(me) < NEAR) {
        if out.0.contains_key(&who) {
            continue;
        }
        let Some(o) = pitch(who, &|x, z| terrain.height(x, z)) else { continue };
        let root = commands.spawn((Name::new(format!("{}'s table", p.name)), Transform::from_translation(o.origin).with_rotation(o.rot), Visibility::default())).with_children(|c| {
            for (id, mut at, turn) in laid(who, day) {
                if at.y == 0.0 {
                    let q = o.at(at.x, 0.0, at.z);
                    at.y = terrain.height(q.x, q.z) - o.origin.y;
                }
                // (drops.rs gives it its shape. With nothing to press, it can't be walked off with.)
                c.spawn((Name::new("For sale"), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn % TAU)), Visibility::default(), drops::Loose, LootBox::open("For sale", id.def().w, id.def().h, vec![Item::new(id, 1)])));
            }
        }).id();
        out.0.insert(who, (day, root));
    }
}

pub struct PitchesPlugin;

impl Plugin for PitchesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, lay_out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_for_sale_lies_on_the_table() {
        let (long, deep, high, z) = TABLE;
        for who in 0..PEOPLE.len() {
            for day in 1..6 {
                let all = laid(who, day);
                assert!(all.len() >= 4, "{} has {} things out", PEOPLE[who].name, all.len());
                for (id, at, _) in all.into_iter().filter(|a| a.1.y > 0.0) {
                    assert!(at.x.abs() < long * 0.5 && (at.z - z).abs() < deep * 0.5 && at.y >= high, "{id:?} at {at}");
                }
            }
        }
    }

    #[test]
    fn most_of_them_have_room_for_a_table() {
        let flat = (0..PEOPLE.len()).filter(|w| pitch(*w, &|_, _| 0.0).is_some()).count();
        assert!(flat >= PEOPLE.len() * 2 / 3, "only {flat}");
        assert!(pitch(0, &|_, _| 0.0).is_some(), "Mara has none");
    }
}
