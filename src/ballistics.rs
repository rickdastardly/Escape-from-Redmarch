//! Bullets that fly. Every shot, yours or a scav's, is a `Bullet` with a speed, a weight of
//! punch and a shape: it drops, slows in the air, takes time to arrive, goes through thin wood,
//! skips off stone at a shallow angle, and meets armour on the way into a body.
//!
//! `round` is the table of what each cartridge does. Guns only add their barrel (muzzle speed).

use crate::{
    ground::Ground,
    WorldRng,
    audio::{Sfx, SfxKind},
    health::Part,
    items::{Inventory, ItemId, Slot},
    physics::{ColKind, Colliders, ray_body, ray_capsule},
    player::{Damage, Player, PlayerCamera},
    terrain::Terrain,
    ai::{Scav, hit_scav},
    gunfeel::Struck,
    weapons::{FxAssets, Gunshot, Surface, spawn_impact},
};
use bevy::{light::{NotShadowCaster, NotShadowReceiver}, prelude::*};
use rand::Rng;

pub const GRAVITY: f32 = 9.81;

/// What a cartridge does. Speeds are from a full-length barrel.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    /// Muzzle speed, m/s.
    pub speed: f32,
    /// How fast air slows it: the share of speed lost per metre.
    pub drag: f32,
    /// Damage to an unarmoured chest at the muzzle (per pellet).
    pub damage: f32,
    /// Penetration, on the same scale as `ItemId::armour`.
    pub pen: f32,
    /// Centimetres of wood it goes through at the muzzle.
    pub wood: f32,
    pub pellets: u32,
    /// Recoil compared to the gun's ordinary round.
    pub kick: f32,
}

pub fn round(id: ItemId) -> Round {
    let r = |speed, drag, damage, pen, wood| Round { speed, drag, damage, pen, wood, pellets: 1, kick: 1.0 };
    match id {
        ItemId::Ammo762 => r(715.0, 0.00105, 46.0, 34.0, 32.0),
        ItemId::Ammo762Ap => Round { kick: 1.08, ..r(730.0, 0.001, 41.0, 50.0, 45.0) },
        // The long 7.62: flat, hard and heavy.
        ItemId::Ammo762x51 => r(838.0, 0.00085, 68.0, 43.0, 48.0),
        ItemId::Ammo545 => r(880.0, 0.0009, 39.0, 31.0, 26.0),
        ItemId::Ammo545Ap => Round { kick: 1.05, ..r(890.0, 0.00085, 35.0, 48.0, 40.0) },
        ItemId::Ammo556 => r(905.0, 0.0010, 40.0, 33.0, 24.0),
        // Big, slow and stopped by almost anything stiff.
        ItemId::Ammo303 => r(745.0, 0.0007, 76.0, 46.0, 26.0),
        ItemId::Ammo45 => r(255.0, 0.0013, 44.0, 12.0, 11.0),
        ItemId::Ammo9x39 => r(290.0, 0.0005, 55.0, 41.0, 30.0),
        ItemId::Ammo12g => Round { pellets: 8, ..r(400.0, 0.006, 21.0, 6.0, 4.0) },
        ItemId::Ammo12gSlug => Round { kick: 1.1, ..r(430.0, 0.0032, 105.0, 20.0, 24.0) },
        ItemId::Ammo9x18 => r(315.0, 0.0016, 27.0, 10.0, 8.0),
        // Lighter and harder, or softer and nastier.
        ItemId::Ammo556Ap => Round { kick: 1.04, ..r(940.0, 0.0010, 36.0, 48.0, 36.0) },
        ItemId::Ammo556Hp => r(880.0, 0.0011, 56.0, 18.0, 15.0),
        ItemId::Ammo762x51Ap => Round { kick: 1.06, ..r(850.0, 0.0008, 62.0, 60.0, 62.0) },
        // The old full-length ones.
        ItemId::Ammo54R => r(830.0, 0.0008, 72.0, 45.0, 46.0),
        ItemId::Ammo54RAp => Round { kick: 1.05, ..r(845.0, 0.00075, 66.0, 62.0, 62.0) },
        ItemId::Ammo792 => r(760.0, 0.00075, 74.0, 46.0, 45.0),
        ItemId::Ammo3006 => r(850.0, 0.0008, 73.0, 45.0, 46.0),
        ItemId::Ammo46 => r(680.0, 0.0014, 29.0, 38.0, 20.0),
        ItemId::Ammo762x25 => r(470.0, 0.0017, 32.0, 23.0, 15.0),
        ItemId::Ammo44 => Round { kick: 1.05, ..r(410.0, 0.0016, 68.0, 24.0, 18.0) },
        ItemId::Ammo45Ap => r(290.0, 0.0013, 36.0, 28.0, 16.0),
        ItemId::Ammo9Ap => Round { kick: 1.05, ..r(400.0, 0.0015, 26.0, 29.0, 17.0) },
        ItemId::Ammo9Hp => r(340.0, 0.0017, 45.0, 7.0, 7.0),
        ItemId::Ammo12gFlechette => Round { pellets: 8, ..r(420.0, 0.0042, 16.0, 26.0, 9.0) },
        // 9x19 and anything unlisted.
        _ => r(355.0, 0.0015, 31.0, 17.0, 11.0),
    }
}

/// One step of flight: gravity and air.
pub fn step(pos: &mut Vec3, vel: &mut Vec3, drag: f32, dt: f32) {
    let v = vel.length();
    *vel += (Vec3::NEG_Y * GRAVITY - *vel * v * drag) * dt;
    *pos += *vel * dt;
}

/// How far a bullet fired level has dropped, and how long it took, by `dist` metres.
pub fn drop_at(r: &Round, speed: f32, dist: f32) -> (f32, f32) {
    let (mut p, mut v, mut t) = (Vec3::ZERO, Vec3::NEG_Z * speed, 0.0);
    let dt = 0.002;
    while -p.z < dist && t < 5.0 {
        step(&mut p, &mut v, r.drag, dt);
        t += dt;
    }
    (-p.y, t)
}

/// How far above the line of sight to point the barrel so the bullet comes back to it at `zero`.
pub fn elevation(r: &Round, speed: f32, zero: f32) -> f32 {
    (drop_at(r, speed, zero).0 / zero).atan()
}

/// Whether a round gets through armour rated `rating` that is `condition` new (1) or shot up (0),
/// as a chance: even when they're level, with worn plates counting for less.
pub fn pen_chance(pen: f32, rating: f32, condition: f32) -> f32 {
    let r = rating * (0.45 + 0.55 * condition.clamp(0.0, 1.0));
    1.0 / (1.0 + (-(pen - r) / 3.5).exp())
}

/// A round meeting armour: how much damage reaches the body, whether it went through, and how
/// much wear the plate takes.
pub fn meet_armour(dmg: f32, pen: f32, rating: f32, condition: f32, luck: f32) -> (f32, bool, f32) {
    let wear = (0.02 + pen / 900.0) * (0.6 + dmg / 90.0);
    if luck < pen_chance(pen, rating, condition) {
        // Through, but robbed of some of its punch by a plate that nearly held.
        (dmg * (0.65 + 0.3 * ((pen - rating) / 20.0).clamp(0.0, 1.0)), true, wear * 0.8)
    } else {
        // Stopped: you still feel it.
        (dmg * 0.14, false, wear)
    }
}

/// A bullet in flight.
#[derive(Component)]
pub struct Bullet {
    pub pos: Vec3,
    pub vel: Vec3,
    pub round: Round,
    /// The speed its damage figures are for.
    pub full: f32,
    pub by_player: bool,
    /// Whoever fired it, so it can't hit them.
    pub owner: Option<Entity>,
    pub life: f32,
    /// Metres flown, and where it began (for scavs to look towards).
    pub from: Vec3,
    pub cracked: bool,
}

impl Bullet {
    pub fn new(pos: Vec3, dir: Vec3, speed: f32, round: Round, by_player: bool, owner: Option<Entity>) -> Self {
        Self { pos, vel: dir * speed, round, full: speed, by_player, owner, life: 2.5, from: pos, cracked: false }
    }

    /// Share of its energy left.
    pub fn punch(&self) -> f32 {
        (self.vel.length() / self.full).clamp(0.0, 1.0).powf(1.5)
    }
}

/// A bullet's streak, starting at the muzzle and closing on the bullet's true path (which starts
/// at the eye) within a few metres.
#[derive(Component)]
pub struct Streak {
    pub offset: Vec3,
}

/// What a solid thing is made of, as far as a bullet's concerned.
/// Steel's told by what it was painted with (ground.rs): cars, drums, gates, plated walls.
pub fn substance(kind: Option<ColKind>, made: Option<Ground>) -> Surface {
    match kind {
        _ if made == Some(Ground::Metal) => Surface::Metal,
        Some(ColKind::Tree | ColKind::Structure | ColKind::Prop) => Surface::Wood,
        _ => Surface::Stone,
    }
}

pub struct BallisticsPlugin;

impl Plugin for BallisticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, fly.run_if(crate::in_play));
    }
}

/// Give a bullet a visible streak. Only some rounds get one, as with real tracers.
pub fn spawn_bullet(commands: &mut Commands, fx: &FxAssets, b: Bullet, muzzle: Vec3, tracer: bool) {
    let dir = b.vel.normalize();
    let offset = muzzle - b.pos;
    let at = b.pos;
    let mut e = commands.spawn(b);
    if tracer {
        let (mesh, mat) = fx.tracer();
        e.insert((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(at + offset).looking_to(dir, Vec3::Y).with_scale(Vec3::new(1.0, 1.0, 0.01)),
            Streak { offset },
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut bullets: Query<(Entity, &mut Bullet, Option<(&Streak, &mut Transform)>), (Without<Scav>, Without<Player>)>,
    mut scavs: Query<(Entity, &Transform, &mut Scav), Without<Player>>,
    players: Query<(&Transform, &Player), Without<Scav>>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    (colliders, terrain, fx): (Res<Colliders>, Res<Terrain>, Res<FxAssets>),
    mut rng: ResMut<WorldRng>,
    (mut struck, mut sfx, mut shots, mut marks): (MessageWriter<Damage>, MessageWriter<Sfx>, MessageWriter<Gunshot>, MessageWriter<Struck>),
) {
    let dt = time.delta_secs().min(0.1);
    let player = players.single().ok();
    let ear = cam.single().map(|c| c.translation()).ok();
    let rng = &mut rng.0;
    for (e, mut b, streak) in &mut bullets {
        b.life -= dt;
        let mut left = dt;
        let mut gone = b.life <= 0.0;
        // Step finely enough for the arc, cast along each step.
        while left > 0.0 && !gone {
            let h = left.min(0.01);
            left -= h;
            let a = b.pos;
            let (mut p, mut v) = (b.pos, b.vel);
            step(&mut p, &mut v, b.round.drag, h);
            let seg = p - a;
            let len = seg.length();
            if len < 1e-4 {
                gone = true;
                break;
            }
            let dir = seg / len;
            // The nearest thing in the way.
            let wall = colliders.raycast(a, dir, len);
            let ground = terrain.raycast(a, dir, len);
            let wall_d = wall.as_ref().map_or(f32::MAX, |w| w.dist).min(ground.as_ref().map_or(f32::MAX, |g| g.0));
            // People.
            let mut victim: Option<(f32, Option<Entity>, Part)> = None;
            let from = b.owner.and_then(|o| scavs.get(o).ok()).map(|(_, _, s)| s.side);
            {
                for (se, tr, s) in &scavs {
                    // (Nobody hits their own.)
                    if s.dead || Some(se) == b.owner || from == Some(s.side) || b.by_player && s.side == crate::factions::Side::Yours {
                        continue;
                    }
                    if let Some((t, head)) = ray_body(a, dir, tr.translation + s.tail, tr.translation + s.skull, if s.tail == Vec3::ZERO { 0.3 } else { 0.2 }) {
                        if t <= len && t < wall_d && victim.is_none_or(|v| t < v.0) {
                            victim = Some((t, Some(se), if s.tail == Vec3::ZERO { part_hit(a + dir * t, dir, tr, s.skull.y + 0.12, head) } else { part_lying(a + dir * t - tr.translation, tr.rotation, s.tail, s.skull, head) }));
                        }
                    }
                }
            }
            if !b.by_player {
                if let Some((tr, pl)) = player.filter(|_| from != Some(crate::factions::Side::Yours)) {
                    let tall = pl.height();
                    let feet = tr.translation + pl.lean_offset(tr.rotation) * 0.7;
                    let body = Transform { translation: feet, ..*tr };
                    if let Some((t, head)) = ray_capsule(a, dir, feet, if pl.prone > 0.5 { 0.26 } else { 0.32 }, tall) {
                        if t <= len && t < wall_d && victim.is_none_or(|v| t < v.0) {
                            victim = Some((t, None, part_hit(a + dir * t, dir, &body, tall, head)));
                        }
                    }
                    // Passing close to your head: the crack.
                    if victim.is_none() && !b.cracked {
                        if let Some(ear) = ear {
                            let along = (ear - a).dot(dir).clamp(0.0, len.min(wall_d));
                            let near = a + dir * along;
                            if along > 0.0 && near.distance(ear) < 2.5 {
                                b.cracked = true;
                                shots.write(Gunshot { pos: b.from, by_player: false, crack: Some(near), loud: 0.0, gun: None });
                            }
                        }
                    }
                }
            } else {
                // Bullets snapping past keep scavs' heads down.
                for (_, tr, mut s) in &mut scavs {
                    if s.dead {
                        continue;
                    }
                    let head = tr.translation + Vec3::Y * 1.4;
                    let along = (head - a).dot(dir);
                    if along > 0.0 && along < len.min(wall_d) && (a + dir * along).distance(head) < 1.6 {
                        s.suppress = (s.suppress + 0.45).min(1.6);
                    }
                }
            }
            if let Some((t, who, part)) = victim {
                let at = a + dir * t;
                let dmg = b.round.damage * b.punch();
                match who {
                    // (A friend's, shown for the look of it. Their game says what it did.)
                    _ if dmg <= 0.0 => {}
                    Some(se) => {
                        if let Ok((_, _, mut s)) = scavs.get_mut(se) {
                            if b.by_player && !s.dead {
                                s.struck = (s.struck.0 + 1, b.from.distance(at));
                            }
                            hit_scav(&mut s, part, dmg, b.round.pen * b.punch().sqrt(), b.from, rng);
                            s.by_player = b.by_player;
                            // They know who that was.
                            s.foe = b.owner.filter(|_| !b.by_player);
                        }
                        sfx.write(Sfx { kind: SfxKind::Hit(Surface::Flesh), at: Some(at) });
                    }
                    None => {
                        struck.write(Damage { part, amount: dmg, pen: b.round.pen * b.punch().sqrt(), from: b.from });
                    }
                }
                spawn_impact(&mut commands, &fx, at, -dir, Surface::Flesh, rng);
                marks.write(Struck { at, dir, normal: -dir, surface: Surface::Flesh, kind: None });
                gone = true;
                break;
            }
            // Walls and the ground.
            let hit = match (wall, ground) {
                (Some(w), g) if g.as_ref().is_none_or(|g| w.dist <= g.0) => Some((w.dist, w.normal, substance(w.kind, w.entity.and_then(|e| colliders.made_of(e))), w.thick, w.kind)),
                (_, Some((d, n))) => Some((d, n, Surface::Dirt, f32::MAX, None)),
                _ => None,
            };
            let Some((d, n, what, thick, kind)) = hit else {
                b.pos = p;
                b.vel = v;
                continue;
            };
            let at = a + dir * d;
            spawn_impact(&mut commands, &fx, at, n, what, rng);
            marks.write(Struck { at, dir, normal: n, surface: what, kind });
            sfx.write(Sfx { kind: SfxKind::Hit(what), at: Some(at) });
            // Through: thin wood costs speed, thick wood stops it. (Sheet steel counts as wood.)
            if substance(kind, None) == Surface::Wood {
                let reach = b.round.wood * 0.01 * b.punch();
                if thick < reach {
                    let keep = (1.0 - thick / reach).sqrt() * 0.95;
                    let out = at + dir * (thick + 0.01);
                    // Knocked a little off course.
                    let jog = Quat::from_euler(EulerRot::YXZ, rng.random_range(-0.02..0.02), rng.random_range(-0.02..0.02), 0.0);
                    b.vel = jog * dir * v.length() * keep;
                    b.pos = out;
                    spawn_impact(&mut commands, &fx, out, dir, what, rng);
                    continue;
                }
            }
            // A shallow strike on stone or hard ground skips off.
            let graze = -dir.dot(n);
            let skips = matches!(what, Surface::Stone | Surface::Metal) && graze < 0.28 || matches!(what, Surface::Dirt) && graze < 0.12;
            if skips && b.round.pellets == 1 && rng.random::<f32>() < 0.55 {
                b.vel = (dir + n * 2.0 * graze + n * rng.random_range(0.0..0.12)).normalize() * v.length() * 0.45;
                b.pos = at + n * 0.03;
                continue;
            }
            gone = true;
        }
        if gone || b.vel.length() < 40.0 {
            commands.entity(e).despawn();
            continue;
        }
        if let Some((s, mut tr)) = streak {
            // The streak covers this frame's flight, never reaching back past the muzzle.
            let flown = b.pos.distance(b.from);
            let dir = b.vel.normalize();
            let len = (b.vel.length() * dt).min(flown * 0.9).clamp(0.5, 9.0);
            let blend = (1.0 - flown / 30.0).clamp(0.0, 1.0);
            let tip = b.pos + s.offset * blend;
            let wide = ear.map_or(1.0, |ear| thickness(tip, dir, len, ear));
            *tr = Transform::from_translation(tip - dir * len * 0.5).looking_to(dir, Vec3::Y).with_scale(Vec3::new(wide, wide, len));
        }
    }
}

/// How thick to draw a streak ending at `tip`, next to its 18 mm mesh: about two pixels wherever
/// it is, so it isn't a glowing bar by your ear or a broken line across the valley.
fn thickness(tip: Vec3, dir: Vec3, len: f32, eye: Vec3) -> f32 {
    let near = tip - dir * (tip - eye).dot(dir).clamp(0.0, len);
    ((0.002 + near.distance(eye) * 0.0018) / 0.018).clamp(0.12, 12.0)
}

/// The part of a body lying down, from `tail` to `skull`, that a bullet struck.
pub fn part_lying(at: Vec3, facing: Quat, tail: Vec3, skull: Vec3, head: bool) -> Part {
    if head {
        return Part::Head;
    }
    let body = skull - tail;
    Part::at(((at - tail).dot(body) / body.length_squared()).clamp(0.0, 0.86), (facing.inverse() * (at - tail.lerp(skull, 0.5))).x)
}

/// The part of a standing body a bullet struck, from where it met the capsule round it.
pub fn part_hit(at: Vec3, dir: Vec3, body: &Transform, tall: f32, head: bool) -> Part {
    if head {
        return Part::Head;
    }
    let local = body.rotation.inverse() * (at - body.translation);
    // How far off the centre line it passes, rather than where it touched the capsule.
    let d = body.rotation.inverse() * dir;
    let flat = Vec2::new(d.x, d.z).normalize_or(Vec2::NEG_Y);
    let side = local.x - flat.x * (local.x * flat.x + local.z * flat.y);
    Part::at((local.y / tall).min(0.86), side)
}

/// Your armour and a round: which part it covers, and what gets through.
pub fn through_armour(inv: &mut Inventory, part: Part, dmg: f32, pen: f32, luck: f32, care: f32) -> (f32, bool, Option<f32>) {
    if part == Part::Head {
        // Your helmet, or what's over your face if that's better.
        let on = |s: Slot| inv.slot(s).filter(|i| i.condition > 0.0).and_then(|i| Some((s, i.id.helmet()?)));
        let Some((s, rating)) = [on(Slot::Head), on(Slot::Face)].into_iter().flatten().max_by(|a, b| a.1.total_cmp(&b.1)) else { return (dmg, true, None) };
        let Some(it) = inv.slots[s.idx()].as_mut() else { return (dmg, true, None) };
        let (left, through, wear) = meet_armour(dmg, pen, rating, it.condition, luck);
        it.condition = (it.condition - wear * care).max(0.0);
        let left_of_it = it.condition;
        inv.dirty = true;
        return (left, through, Some(left_of_it));
    }
    // The plates in your carrier, or the armour under your rig.
    let Some(rig) = inv.rig.as_mut().map(|(r, _)| r).filter(|r| r.id.armour().is_some()).or(inv.slots[Slot::Body.idx()].as_mut()) else { return (dmg, true, None) };
    let Some((rating, belly)) = rig.id.armour() else { return (dmg, true, None) };
    if !(part == Part::Chest || belly && part == Part::Belly) || rig.condition <= 0.0 {
        return (dmg, true, None);
    }
    let (left, through, wear) = meet_armour(dmg, pen, rating, rig.condition, luck);
    rig.condition = (rig.condition - wear * care).max(0.0);
    let left_of_it = rig.condition;
    inv.dirty = true;
    (left, through, Some(left_of_it))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helmet_covers_the_head_and_nothing_else() {
        let mut inv = Inventory::starter();
        assert_eq!(through_armour(&mut inv, Part::Head, 30.0, 10.0, 0.5, 1.0), (30.0, true, None));
        inv.equip(crate::items::Slot::Head, crate::items::Item::new(ItemId::SteelHelmet, 1)).unwrap();
        // A pistol round is turned; a rifle round isn't; the chest is as bare as before.
        let (dmg, through, left) = through_armour(&mut inv, Part::Head, 30.0, round(ItemId::Ammo9).pen, 0.5, 1.0);
        assert!(!through && dmg < 12.0, "{dmg}");
        assert!(left.is_some_and(|c| c < 1.0));
        assert!(through_armour(&mut inv, Part::Head, 46.0, round(ItemId::Ammo762).pen, 0.5, 1.0).1);
        assert_eq!(through_armour(&mut inv, Part::Chest, 30.0, 10.0, 0.5, 1.0), (30.0, true, None));
        // It's gear like any other: it's still there, and worth less for it.
        assert!(inv.slots.iter().flatten().any(|i| i.id == ItemId::SteelHelmet && i.condition < 1.0));
    }

    #[test]
    fn bullets_drop_like_bullets() {
        // Rough real figures: a 7.62x39 fired level falls about 11-14 cm by 100 m and well over
        // half a metre by 200; 5.45 is much flatter; the subsonic 9x39 falls like a stone.
        let akm = round(ItemId::Ammo762);
        let (d100, t100) = drop_at(&akm, akm.speed, 100.0);
        let (d300, _) = drop_at(&akm, akm.speed, 300.0);
        assert!((0.09..0.15).contains(&d100), "{d100}");
        assert!(d300 > 0.9 && d300 < 1.8, "{d300}");
        assert!((0.13..0.18).contains(&t100), "{t100}");
        let ak74 = round(ItemId::Ammo545);
        assert!(drop_at(&ak74, ak74.speed, 300.0).0 < d300 * 0.75);
        let vss = round(ItemId::Ammo9x39);
        assert!(drop_at(&vss, vss.speed, 100.0).0 > 0.5);
    }

    #[test]
    fn zeroed_rifles_hit_where_they_look() {
        for (id, zero) in [(ItemId::Ammo762, 100.0), (ItemId::Ammo545, 200.0), (ItemId::Ammo9x39, 50.0)] {
            let r = round(id);
            let up = elevation(&r, r.speed, zero);
            let (mut p, mut v) = (Vec3::ZERO, Quat::from_rotation_x(up) * Vec3::NEG_Z * r.speed);
            while -p.z < zero {
                step(&mut p, &mut v, r.drag, 0.001);
            }
            assert!(p.y.abs() < 0.03, "{id:?} is {} m off at its zero", p.y);
        }
    }

    #[test]
    fn plates_stop_what_they_should() {
        let plate = ItemId::PlateCarrier.armour().unwrap().0;
        let soft = ItemId::TacticalVest.armour().unwrap().0;
        let p = |a: ItemId, rating, c| pen_chance(round(a).pen, rating, c);
        assert!(p(ItemId::Ammo9, soft, 1.0) < 0.25, "a vest stops pistol rounds");
        assert!(p(ItemId::Ammo762, soft, 1.0) > 0.9, "but not a rifle");
        assert!(p(ItemId::Ammo762, plate, 1.0) < 0.3, "steel mostly stops 7.62");
        assert!(p(ItemId::Ammo762Ap, plate, 1.0) > 0.9, "AP goes through");
        assert!(p(ItemId::Ammo762, plate, 0.3) > 0.7, "shot-up plates don't hold");
        // Stopped rounds still bruise.
        let (d, through, wear) = meet_armour(46.0, 34.0, plate, 1.0, 0.99);
        assert!(!through && d > 3.0 && d < 10.0 && wear > 0.02 && wear < 0.12);
    }

    #[test]
    fn hits_from_any_side_find_the_right_part() {
        let body = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        // Straight at the middle of the chest from the front.
        let from = body.translation + body.rotation * Vec3::new(0.0, 1.35, -10.0);
        let dir = (body.translation + Vec3::Y * 1.35 - from).normalize();
        let (t, head) = ray_capsule(from, dir, body.translation, 0.3, 1.8).unwrap();
        assert_eq!(part_hit(from + dir * t, dir, &body, 1.8, head), Part::Chest);
        // The same height, 25 cm to its right: the right arm, though the capsule is round.
        let from = from + body.rotation * Vec3::X * 0.25;
        let (t, head) = ray_capsule(from, dir, body.translation, 0.3, 1.8).unwrap();
        assert_eq!(part_hit(from + dir * t, dir, &body, 1.8, head), Part::RightArm);
    }
}
