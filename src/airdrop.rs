//! Supply drops. Every other day an aircraft goes over above the cloud, and a crate comes down
//! under a parachute somewhere near you, marked with orange smoke. What's in it is new and worth
//! having, and scavs can see smoke as well as you can.
//!
//! In a raid online it's the server that says where and when, and what's in it (raid.rs).
//!
//! `HOLDOUT_DROP=x,z` brings one down there as soon as the game starts, to look at.

use crate::{
    Interact, Interactable, Notify, UiMode, WorldRng,
    ai::ScavAssets,
    building::BaseInfo,
    fire::FireMaterial,
    items::{Item, ItemId, LootBox},
    physics::{ColKind, Collider, Colliders, Shape},
    player::Player,
    sky::DayClock,
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};
use rand::Rng;
use std::f32::consts::{PI, TAU};

/// What the crate is called; a task looks for it by name.
pub const NAME: &str = "Supply drop";
/// How high it comes out of the cloud, how far upwind, and how long it takes to come down.
const HIGH: f32 = 96.0;
const DRIFT: f32 = 24.0;
pub const FALL: f32 = 19.0;
/// How far above the crate the middle of the parachute's rim hangs.
const HANG: f32 = 4.9;
/// The smoke burns this long, in seconds.
const SMOKE: f32 = 420.0;
/// The parachute's lines are drawn thicker from further off, so they never break into dots: half
/// their thickness in metres, each good to its place in the list times 800. Past the last they go.
const LINES: [f32; 6] = [0.011, 0.018, 0.028, 0.042, 0.063, 0.095];
const LINES_SEEN: f32 = 76.0;
const HALF: Vec3 = Vec3::new(0.68, 0.36, 0.42);

/// The trailer asks for one here: where, and how many seconds into its fall it already is.
pub static ASK: std::sync::Mutex<Option<(Vec3, f32)>> = std::sync::Mutex::new(None);

#[derive(Component)]
pub struct Drop {
    pub to: Vec3,
    /// Where the wind comes from.
    wind: Vec3,
    yaw: f32,
    /// Seconds since it came out of the cloud.
    t: f32,
    landed: bool,
    day: u32,
}

impl Drop {
    pub fn landed(&self) -> bool {
        self.landed
    }
}

#[derive(Component)]
struct Canopy;
#[derive(Component)]
struct Lines;

/// The smoke by a crate, and how long it has burned.
#[derive(Component)]
struct Marker {
    of: Entity,
    t: f32,
}

/// Where the last one is, for the maps: known once you've been near it, or if a radio hears.
#[derive(Resource, Default)]
pub struct Drops {
    pub known: Option<Vec3>,
    /// One's just come out of the cloud over here, for telling friends (share.rs).
    pub news: Option<Vec3>,
    parts: Option<(Handle<Mesh>, Handle<StandardMaterial>, [Handle<Mesh>; LINES.len()], Handle<StandardMaterial>)>,
}

/// The hour of a day a drop comes, if one does: every other day from the second, in daylight.
pub fn hour(day: u32) -> Option<f32> {
    (day % 2 == 1).then(|| 9.5 + (day.wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 * 6.5)
}

/// What's in one: a gun that has never been fired and rounds for it, something to wear, medicine
/// and parts.
pub fn cargo(rng: &mut impl Rng) -> Vec<Item> {
    use ItemId::*;
    fn one<T: Copy>(of: &[T], rng: &mut impl Rng) -> T {
        of[rng.random_range(0..of.len())]
    }
    let (gun, rounds, n) = one(&[(M4, Ammo556, 60), (L85, Ammo556, 60), (Mp5, Ammo9, 60), (Slr, Ammo762x51, 20), (Ak74m, Ammo545Ap, 30), (Vss, Ammo9x39, 20), (Rifle, Ammo762Ap, 30), (Rpk74, Ammo545Ap, 45), (Saiga12, Ammo12gSlug, 8)], rng);
    let mut out = vec![Item { condition: rng.random_range(0.96..1.0), ..Item::loaded(gun, 0) }];
    out.push(Item::new(one(&[PlateCarrier, ArmorCarrier, AssaultHelmet, CompositeHelmet], rng), 1));
    out.extend([Item::new(rounds, n), Item::new(rounds, n), Item::new(SurgicalKit, 1), Item::new(one(&[SalineDrip, Adrenaline, Medkit], rng), 1)]);
    let mut parts = vec![Suppressor762, Suppressor545, PrismSight, LongScope, RedDot, HoloSight, Brake556, WeaponLight, LaserSight, RailCover, SlrMag30, Mag762x45, Mag545x45];
    for _ in 0..2 {
        out.push(Item::new(parts.swap_remove(rng.random_range(0..parts.len())), 1));
    }
    out.push(Item::new(FragGrenade, 1));
    if rng.random::<f32>() < 0.5 {
        out.push(Item::new(FuelCan, 1));
    }
    if rng.random::<f32>() < 0.4 {
        out.push(Item::new(IntelFolder, 1));
    }
    out
}

/// What makes it something to look through.
pub fn search() -> Interactable {
    Interactable { kind: Interact::Loot, label: "Search supply drop".into(), radius: 0.95 }
}

/// Everything about one follows from where it comes down.
fn seeded(to: Vec3) -> rand::rngs::StdRng {
    rand::SeedableRng::seed_from_u64((to.x.to_bits() as u64) << 32 | to.z.to_bits() as u64)
}

/// Open, level ground that far from you and clear of your base.
pub fn landing(terrain: &Terrain, colliders: &Colliders, me: Vec3, base: Option<Vec3>, far: std::ops::Range<f32>, rng: &mut impl Rng) -> Option<Vec3> {
    (0..90).find_map(|_| {
        let (a, d) = (rng.random_range(0.0..TAU), rng.random_range(far.clone()));
        let at = me.xz() + Vec2::from_angle(a) * d;
        let y = terrain.height(at.x, at.y);
        let level = [(2.5, 0.0), (-2.5, 0.0), (0.0, 2.5), (0.0, -2.5)].iter().all(|(x, z)| (terrain.height(at.x + x, at.y + z) - y).abs() < 0.55);
        let clear = terrain.in_play_area(at.x, at.y) && y > terrain.water_at(at.x, at.y) + 0.4 && base.is_none_or(|b| b.xz().distance(at) > 70.0);
        (level && clear && colliders.near(at, 4.0).is_empty()).then(|| Vec3::new(at.x, y, at.y))
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn schedule(
    mut commands: Commands,
    mode: Res<UiMode>,
    clock: Res<DayClock>,
    (terrain, colliders, base, world): (Res<Terrain>, Res<Colliders>, Res<BaseInfo>, Res<WorldAssets>),
    mut drops: ResMut<Drops>,
    (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    (players, friends, kept): (Query<&Transform, With<Player>>, Res<crate::coop::Friends>, Res<crate::save::Kept>),
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
    mut was: Local<Option<(u32, f32)>>,
    mut shown: Local<bool>,
) {
    let now = (clock.day, clock.t * 24.0);
    let before = was.replace(now);
    let Ok(me) = players.single() else { return };
    let asked = (!*shown).then(|| std::env::var("HOLDOUT_DROP").ok()).flatten().and_then(|v| {
        let (x, z) = v.split_once(',')?;
        let (x, z) = (x.trim().parse().ok()?, z.trim().parse().ok()?);
        Some((Vec3::new(x, terrain.height(x, z), z), 0.0))
    });
    let asked = asked.or_else(|| ASK.lock().ok()?.take());
    *shown = true;
    // It comes as the clock passes the hour; loading a game later in the day doesn't bring one.
    let due = before.is_some_and(|b| b.0 == now.0 && hour(now.0).is_some_and(|h| b.1 < h && now.1 >= h));
    if crate::trailer::active() && asked.is_none() || !matches!(*mode, UiMode::Play | UiMode::Asleep | UiMode::Inventory) && asked.is_none() {
        return;
    }
    let rng = &mut rng.0;
    let due = due && friends.yours() && !kept.online;
    let Some((to, t)) = asked.or_else(|| due.then(|| landing(&terrain, &colliders, me.translation, base.center, 110.0..230.0, rng)).flatten().map(|to| (to, 0.0))) else { return };
    let (cloth_mesh, cloth, line_mesh, cord) = drops
        .parts
        .get_or_insert_with(|| {
            let cloth = mats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.2, double_sided: true, cull_mode: None, ..default() });
            let cord = mats.add(StandardMaterial { base_color: Color::srgb(0.32, 0.31, 0.27), perceptual_roughness: 0.95, ..default() });
            (meshes.add(canopy()), cloth, LINES.map(|r| meshes.add(lines(r))), cord)
        })
        .clone();
    drops.known = None;
    if asked.is_none() {
        drops.news = Some(to);
    }
    // The same one in every game that sees it.
    let rng = &mut seeded(to);
    let wind = Vec3::new(rng.random_range(-1.0..1.0f32), 0.0, rng.random_range(-1.0..1.0f32)).normalize_or(Vec3::X);
    let drop = Drop { to, wind, yaw: rng.random_range(0.0..TAU), t, landed: false, day: clock.day };
    commands.spawn((Name::new(NAME), Transform::from_translation(to + Vec3::Y * HIGH + wind * DRIFT), Visibility::default(), drop)).with_children(|p| {
        p.spawn((Mesh3d(world.mil_crate.clone()), MeshMaterial3d(world.mil_crate_mat.clone()), Transform::from_scale(Vec3::new(1.7, 2.3, 1.9))));
        p.spawn((Canopy, Mesh3d(cloth_mesh), MeshMaterial3d(cloth), Transform::from_xyz(0.0, HANG, 0.0)));
        p.spawn((Lines, Mesh3d(line_mesh[0].clone()), MeshMaterial3d(cord), Transform::default(), Visibility::Hidden, NotShadowCaster));
    });
    notify.write(Notify(format!("An aircraft goes over, above the cloud. Something is coming down to the {}.", crate::power::bearing(to - me.translation))));
}

/// Down on the wind, swinging a little, and then the parachute settles beside it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn fall(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<DayClock>,
    (terrain, power, world): (Res<Terrain>, Res<crate::power::Power>, Res<WorldAssets>),
    mut colliders: ResMut<Colliders>,
    mut smokes: ResMut<Assets<FireMaterial>>,
    mut drops: ResMut<Drops>,
    (scav, friends, kept): (Res<ScavAssets>, Res<crate::coop::Friends>, Res<crate::save::Kept>),
    players: Query<&Transform, (With<Player>, Without<Drop>)>,
    mut crates: Query<(Entity, &mut Drop, &mut Transform, &Children, Option<&LootBox>)>,
    mut cloths: Query<&mut Transform, (With<Canopy>, Without<Drop>, Without<Player>)>,
    mut cords: Query<(&mut Visibility, &mut Mesh3d), With<Lines>>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
) {
    let Ok(me) = players.single().map(|t| t.translation) else { return };
    let rng = &mut rng.0;
    for (e, mut d, mut t, children, loot) in &mut crates {
        d.t += time.delta_secs();
        let near = t.translation.distance(me);
        if !d.landed {
            let k = (d.t / FALL).min(1.0);
            let hang = d.to + (Vec3::Y * HIGH + d.wind * DRIFT) * (1.0 - k) + Vec3::Y * HANG;
            // It swings below the parachute, less as the ground comes up.
            let swing = 0.13 * (1.0 - k * k);
            let turn = Quat::from_rotation_x(swing * (d.t * 1.35).sin()) * Quat::from_rotation_z(swing * 0.7 * (d.t * 1.05 + 1.0).sin()) * Quat::from_rotation_y(d.yaw + 0.5 * (1.0 - k));
            *t = Transform::from_translation(hang - turn * (Vec3::Y * HANG)).with_rotation(turn);
            for c in children {
                if let Ok((mut v, mut m)) = cords.get_mut(*c) {
                    v.set_if_neq(if near < LINES_SEEN { Visibility::Inherited } else { Visibility::Hidden });
                    if let Some((_, _, lines, _)) = &drops.parts {
                        let i = LINES.iter().position(|r| near < r * 800.0).unwrap_or(LINES.len() - 1);
                        m.set_if_neq(Mesh3d(lines[i].clone()));
                    }
                }
            }
            if k < 1.0 {
                continue;
            }
            d.landed = true;
            crate::trailer::log_shot("thud");
            d.t = 0.0;
            *t = Transform::from_translation(d.to).with_rotation(Quat::from_rotation_y(d.yaw));
            if !kept.online {
                commands.entity(e).insert((LootBox::filled(NAME, 6, 8, cargo(&mut seeded(d.to))), search()));
            }
            colliders.add(Collider { entity: e, pos: d.to + Vec3::Y * HALF.y, shape: Shape::Box { half: HALF, yaw: d.yaw }, kind: ColKind::Prop, solid: true });
            let beside = d.to + Quat::from_rotation_y(d.yaw) * Vec3::new(1.05, 0.0, 0.3);
            commands.spawn((
                Marker { of: e, t: 0.0 },
                Mesh3d(world.fire.card.clone()),
                MeshMaterial3d(smokes.add(FireMaterial::column(d.yaw, Vec2::new(11.0, 24.0)))),
                Transform::from_xyz(beside.x, terrain.height(beside.x, beside.z), beside.z),
                crate::fire::reach(26.0),
                bevy::camera::visibility::NoAutoAabb,
                NotShadowCaster,
            ));
            if power.radio {
                drops.known = Some(d.to);
                notify.write(Notify("The radio reads out where the crate came down. It's on your map.".into()));
            }
            // Whoever else saw it, on their way in from the far side.
            let away = (d.to - me).with_y(0.0).normalize_or(Vec3::X);
            let some = if !kept.online && friends.falls_to_you(d.to, me) && !crate::haven::Haven::default().holds(d.to.xz(), 30.0) { 2 + (clock.day as usize / 3).min(2) } else { 0 };
            for i in 0..some {
                let side = Quat::from_rotation_y((i as f32 - 1.0) * 0.16) * away;
                let from = d.to + side * rng.random_range(62.0..80.0);
                if terrain.in_play_area(from.x, from.z) {
                    crate::ai::spawn_scav(&mut commands, &scav, &terrain, from, d.to + side * 3.0, false, rng);
                }
            }
            continue;
        }
        // The parachute folds up as it comes down beside the crate, and lies with the ground.
        let k = (d.t / 3.4).min(1.0);
        if k < 1.0 || d.t < 4.0 {
            let (into, down) = (t.rotation.inverse(), 1.0 - (1.0 - k).powi(2));
            let lies = d.to - d.wind * 3.9;
            let on = Vec3::new(lies.x, terrain.height(lies.x, lies.z) + 0.03, lies.z);
            let flat = into * Quat::from_rotation_arc(Vec3::Y, terrain.normal(lies.x, lies.z));
            for c in children {
                if let Ok(mut c) = cloths.get_mut(*c) {
                    c.translation = (Vec3::Y * HANG).lerp(into * (on - d.to), down);
                    c.rotation = (into * Quat::from_axis_angle(d.wind.cross(Vec3::Y).normalize_or(Vec3::X), 0.9 * (k * PI).sin())).slerp(flat, k * k);
                    c.scale = Vec3::new(1.0 + 0.12 * down, 1.0 - 0.87 * down, 1.0 - 0.18 * down);
                }
                if let Ok((mut v, _)) = cords.get_mut(*c) {
                    v.set_if_neq(Visibility::Hidden);
                }
            }
        }
        if near < 45.0 {
            drops.known = Some(d.to);
        }
        // Gone once it's empty and you've left, or by the next one.
        let empty = loot.is_some_and(|l| l.grid.items.is_empty());
        if near > 70.0 && (empty || clock.day > d.day + 1) {
            if drops.known == Some(d.to) {
                drops.known = None;
            }
            colliders.remove_entity(e);
            commands.entity(e).despawn();
        }
    }
}

/// The smoke is as bright as the sky behind it, and thins as it burns out.
fn smoke(mut commands: Commands, time: Res<Time>, clock: Res<DayClock>, mut mats: ResMut<Assets<FireMaterial>>, crates: Query<(), With<Drop>>, mut q: Query<(Entity, &mut Marker, &MeshMaterial3d<FireMaterial>)>, mut last: Local<(f32, f32)>) {
    for (e, mut m, mat) in &mut q {
        m.t += time.delta_secs();
        if m.t > SMOKE || !crates.contains(m.of) {
            commands.entity(e).despawn();
            continue;
        }
        let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
        let thick = 0.94 * (m.t / 2.5).min(1.0) * ((SMOKE - m.t) / 40.0).min(1.0);
        if (day - last.0).abs() < 0.01 && (thick - last.1).abs() < 0.004 && m.t > 1.0 {
            continue;
        }
        *last = (day, thick);
        if let Some(mut mat) = mats.get_mut(&mat.0) {
            mat.tint(Vec3::new(0.80, 0.23, 0.03) * (0.02 + 0.98 * day), thick);
        }
    }
}

/// A round canopy of sixteen gores, khaki with four in orange, scalloped where the lines pull. Its
/// origin is the middle of the rim.
fn canopy() -> Mesh {
    const GORES: u32 = 16;
    const ACROSS: u32 = 4;
    const DOWN: u32 = 7;
    let (mut pos, mut nor, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let at = |g: u32, u: f32, v: f32| {
        // From a small vent at the top out to the rim, bulging between the seams. Two gores meet
        // on exactly the same points, or the sky would show through as white specks.
        let phi = 0.10 + v * 1.38;
        let full = if u <= 0.0 || u >= 1.0 { 0.0 } else { (u * PI).sin() };
        let bulge = 0.97 + 0.055 * full * phi.sin();
        let a = ((g as f32 + u) % GORES as f32) / GORES as f32 * TAU;
        let lift = 0.10 * full * v.powi(5);
        Vec3::new(a.cos() * phi.sin() * 2.9 * bulge, (phi.cos() - 0.09) * 2.0 * bulge + lift, a.sin() * phi.sin() * 2.9 * bulge)
    };
    for g in 0..GORES {
        let first = pos.len() as u32;
        let c = if g % 4 == 1 { Color::srgb(0.66, 0.27, 0.10) } else { Color::srgb(0.43, 0.41, 0.30) };
        let c = c.to_linear().to_f32_array();
        for j in 0..=DOWN {
            for i in 0..=ACROSS {
                let (u, v) = (i as f32 / ACROSS as f32, j as f32 / DOWN as f32);
                let p = at(g, u, v);
                // (From just inside the seams, so each gore keeps its own bulge.)
                let w = u.clamp(0.01, 0.99);
                let n = (at(g, w + 0.005, v) - at(g, w - 0.005, v)).cross(at(g, w, v + 0.005) - at(g, w, v - 0.005)).normalize_or(Vec3::Y);
                let n = if n.dot(p + Vec3::Y * 0.6) < 0.0 { -n } else { n };
                // A little darker along the seams and the hem.
                let shade = 1.0 - 0.22 * ((u - 0.5).abs() * 2.0).powi(6) - 0.12 * v.powi(12);
                pos.push(p.to_array());
                nor.push(n.to_array());
                col.push([c[0] * shade, c[1] * shade, c[2] * shade, 1.0]);
            }
        }
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let a = first + j * (ACROSS + 1) + i;
                idx.extend([a, a + 1, a + ACROSS + 1, a + 1, a + ACROSS + 2, a + ACROSS + 1]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// The lines from every other seam to the crate's corners, `r` metres in radius.
fn lines(r: f32) -> Mesh {
    let (mut pos, mut nor, mut idx) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 3]>::new(), Vec::<u32>::new());
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let top = Vec3::new(a.cos() * 2.78, HANG + 0.02, a.sin() * 2.78);
        let foot = Vec3::new(HALF.x * 0.85 * a.cos().signum(), HALF.y * 1.9, HALF.z * 0.85 * a.sin().signum());
        let along = (top - foot).normalize();
        let (x, y) = along.any_orthonormal_pair();
        let first = pos.len() as u32;
        for end in [foot, top] {
            for i in 0..5 {
                let round = Vec2::from_angle(i as f32 / 5.0 * TAU);
                let n = x * round.x + y * round.y;
                pos.push((end + n * r).to_array());
                nor.push(n.to_array());
            }
        }
        for i in 0..5 {
            let j = (i + 1) % 5;
            idx.extend([first + i, first + j, first + 5 + i, first + j, first + 5 + j, first + 5 + i]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

pub struct AirdropPlugin;

impl Plugin for AirdropPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drops>().add_systems(Update, (schedule, fall, smoke).chain().run_if(resource_exists::<ScavAssets>.and_then(resource_exists::<WorldAssets>)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn drops_come_every_other_day_in_daylight() {
        assert_eq!(hour(0), None);
        for day in 0..60 {
            assert_eq!(hour(day).is_some(), day % 2 == 1);
            assert!(hour(day).is_none_or(|h| (9.0..16.5).contains(&h)));
        }
        // Not at the same time each time.
        assert!((hour(1).unwrap() - hour(3).unwrap()).abs() > 0.2);
    }

    /// Whatever it rolls, the crate holds all of it.
    #[test]
    fn everything_fits_in_the_crate() {
        let mut rng = StdRng::seed_from_u64(4);
        for _ in 0..300 {
            let cargo = cargo(&mut rng);
            let n = cargo.len();
            let b = LootBox::filled(NAME, 6, 8, cargo);
            // (Two boxes of the same round go into one stack.)
            assert!(b.grid.items.len() >= n - 1, "{} of {n}", b.grid.items.len());
        }
    }

    #[test]
    fn the_parachute_is_whole() {
        let m = canopy();
        let p = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert!(p.iter().all(|p| p[1] > -0.2 && Vec2::new(p[0], p[2]).length() < 3.2));
        let n = m.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
        assert!(n.iter().all(|n| (Vec3::from(*n).length() - 1.0).abs() < 1e-3));
    }
}
