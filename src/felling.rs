//! What a hatchet and a pickaxe do to what they hit. A tree shudders at each blow; the last one
//! cracks through, and it leans, gathers speed as anything top-heavy does, comes down along the
//! ground there is, bounces on its branches and lies there. A rock loses its corners blow by blow,
//! and bursts.

use crate::{
    WorldRng,
    ai::{Scav, hit_scav},
    audio::{Sfx, SfxKind},
    fire::FireMaterial,
    grenade::{Puff, card},
    health::Part,
    sky::DayClock,
    terrain::Terrain,
    world::{NodeKind, WorldAssets},
};
use bevy::prelude::*;
use rand::Rng;

/// A blow that landed on something to cut or break (weapons.rs).
#[derive(Message, Clone, Copy)]
pub struct Blow {
    pub node: Entity,
    pub kind: NodeKind,
    pub at: Vec3,
    pub normal: Vec3,
    /// Which way it was swung.
    pub dir: Vec3,
    /// How much of it is left, 0 to 1.
    pub left: f32,
    /// A friend's.
    pub theirs: bool,
}

/// A trunk on its way down, or lying there.
#[derive(Component)]
pub struct Falling {
    pub axis: Vec3,
    pub start: Quat,
    pub tall: f32,
    angle: f32,
    speed: f32,
    /// How far over the ground lets it go.
    rest: f32,
    bounces: u8,
    /// Seconds since the last blow, and since it settled.
    age: f32,
    lying: f32,
}

impl Falling {
    pub fn new(axis: Vec3, start: Quat, tall: f32, foot: Vec3, ground: impl Fn(Vec2) -> f32) -> Self {
        // Along the way it's going, whatever sticks up furthest is what it comes to rest on.
        let way = axis.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = (2..=10)
            .map(|k| {
                let d = tall * k as f32 * 0.09;
                let p = foot + way * d;
                ((ground(p.xz()) + 0.28 - foot.y) / d).atan()
            })
            .fold(-0.5f32, f32::max);
        Falling { axis, start, tall, angle: 0.0, speed: 0.0, rest: std::f32::consts::FRAC_PI_2 - up, bounces: 0, age: 0.0, lying: 0.0 }
    }

    /// Lean it a bit further. True as it hits the ground, each time it does.
    fn step(&mut self, dt: f32) -> bool {
        self.age += dt;
        if self.age < CREAK {
            // Still held by the last of the wood, and going a little at a time.
            let k = self.age / CREAK;
            self.angle = 0.045 * k * k + 0.004 * (self.age * 17.0).sin().max(0.0) * k;
            self.speed = 0.09;
            return false;
        }
        if self.lying > 0.0 {
            self.lying += dt;
            return false;
        }
        // A pole falling about its foot, slowed by the air in its branches.
        self.speed += (1.5 * 9.81 / self.tall * self.angle.sin() - 0.22 * self.speed * self.speed) * dt;
        self.angle += self.speed * dt;
        if self.angle < self.rest {
            return false;
        }
        self.angle = self.rest;
        self.bounces += 1;
        if self.bounces > 3 || self.speed < 0.12 {
            (self.speed, self.lying) = (0.0, dt.max(1e-3));
            return self.bounces <= 1;
        }
        self.speed *= -0.2;
        true
    }

    fn turn(&self) -> Quat {
        Quat::from_axis_angle(self.axis, self.angle) * self.start
    }
}

/// How long it stands and creaks after the last blow.
const CREAK: f32 = 1.15;

/// Seconds it lies there, how many it takes to go after that, and how far down it's gone by then.
const LIES: f32 = 4.0;
const GOES: f32 = 1.6;
const SINKS: f32 = 1.7;

/// Rocking from a blow.
#[derive(Component)]
struct Shudder {
    axis: Vec3,
    base: Quat,
    t: f32,
    hard: f32,
}

/// A rock with bits knocked off: how big it was, and is.
#[derive(Component)]
struct Chipped {
    full: Vec3,
    to: f32,
    now: f32,
}

/// A piece of rock, a splinter or a bit of a car in the air.
#[derive(Component)]
pub struct Chip {
    vel: Vec3,
    spin: Vec3,
    size: Vec3,
    age: f32,
    life: f32,
}

impl Chip {
    pub fn new(vel: Vec3, spin: Vec3, size: Vec3, life: f32) -> Self {
        Self { vel, spin, size, age: 0.0, life }
    }
}

#[derive(Resource)]
struct Splinter(Handle<Mesh>, Handle<StandardMaterial>);

/// The cut in a trunk, a child of the tree: how high up it is, and which way it faces. It opens up
/// with every blow.
#[derive(Component, Clone, Copy)]
struct Notch(f32, f32);

/// The bare wood of a notch, by how far off it is: under so many metres for each (`INTO_BARK`).
#[derive(Resource)]
struct BareWood([Handle<StandardMaterial>; 3]);

/// A cut in a trunk with its bark `r` from the middle (by the angle from the cut's), the way an axe leaves it: straight across the back, nearly flat
/// below and sloping above, bigger the `deep`er it is. It really does go in: `INTO_BARK` has it
/// drawn through the bark that's still there.
fn notch(r: impl Fn(f32) -> f32, deep: f32) -> Mesh {
    use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}};
    const ALONG: usize = 56;
    // From the top edge to the back, and from there to the bottom edge: how far in, and how light.
    const ROWS: [(f32, f32, f32); 11] = [
        (1.0, 0.0, 0.16),
        (1.0, 0.05, 0.42),
        (1.0, 0.09, 1.0),
        (1.0, 0.4, 0.92),
        (1.0, 0.75, 0.7),
        (1.0, 1.0, 0.34),
        (-1.0, 0.8, 0.62),
        (-1.0, 0.45, 0.95),
        (-1.0, 0.1, 1.08),
        (-1.0, 0.05, 0.45),
        (-1.0, 0.0, 0.16),
    ];
    // (Out of true a little, the same each time.)
    let rough = |i: f32, k: f32| ((i * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs() - 0.5;
    let wide = 0.45 + 0.42 * deep;
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=ALONG {
        let u = i as f32 / ALONG as f32 * 2.0 - 1.0;
        let a = u * wide;
        // The back is a straight line from one end to the other, so that far in from the bark.
        let bark = r(a);
        let (l, m) = (Vec2::from_angle(-wide) * r(-wide), Vec2::from_angle(wide) * r(wide));
        let along = Vec2::from_angle(a);
        let back = l.perp_dot(m) / (along.perp_dot(m) + l.perp_dot(along)).max(1e-4);
        let into = (bark - back).max(0.0);
        // Each bite of the axe leaves the slope at its own angle.
        let bite = rough((u * 2.6 + 9.0).floor(), 3.0) * 0.3;
        let fray = rough(i as f32, 1.0) * 0.16;
        for (n, (side, k, light)) in ROWS.into_iter().enumerate() {
            let slope = if side > 0.0 { 1.15 + bite + fray } else { 0.3 + fray * 0.5 };
            let y = side * into * slope * (1.0 - k);
            let out = bark - into * k + 0.002 * (1.0 - k);
            pos.push([out * a.sin(), y, out * a.cos()]);
            // The grain runs up the slope; across the flat of it you see the rings.
            let grain = if side > 0.0 { rough(i as f32, 5.0) * 0.26 + rough((i / 3) as f32, 6.0) * 0.16 } else { rough(n as f32, 7.0) * 0.14 + rough(i as f32, 8.0) * 0.06 };
            let c = light * (1.0 + grain);
            // Inner bark is redder.
            let red = if light < 0.5 && k < 0.5 { 0.72 } else { 0.96 };
            col.push([c, c * red, c * red * red, 1.0]);
        }
        if i > 0 {
            let w = ROWS.len() as u32;
            let b = (i as u32 - 1) * w;
            for k in 0..w - 1 {
                idx.extend([b + k, b + k + 1, b + k + w, b + k + w, b + k + 1, b + k + w + 1]);
            }
        }
    }
    let flat = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    flat.with_computed_smooth_normals()
}

/// How far ahead of where it is a cut is drawn, so that bark in front of it doesn't hide it. A deep
/// one goes in a hand's length: a fifth of the way to your eye when you're at it with an axe, and
/// very little from across a clearing, where more would bring it out in front of the next tree.
/// Up to how many metres, and how much. (From behind the tree its faces are turned away.)
const INTO_BARK: [(f32, f32); 3] = [(2.2, 3_600_000.0), (6.0, 1_600_000.0), (f32::MAX, 600_000.0)];

pub struct FellingPlugin;

impl Plugin for FellingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Blow>().add_systems(Startup, setup).add_systems(Update, (blows, shudder, wear, fall, chips, keep_the_cut, near_or_far).run_if(resource_exists::<WorldAssets>));
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(BareWood(INTO_BARK.map(|(_, depth_bias)| mats.add(StandardMaterial { base_color: Color::srgb(0.80, 0.62, 0.40), perceptual_roughness: 0.88, reflectance: 0.3, depth_bias, ..default() }))));
    commands.insert_resource(Splinter(meshes.add(Cuboid::new(0.026, 0.007, 0.05)), mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.45, 0.26), perceptual_roughness: 0.9, ..default() })));
}

/// What dust is lit by, near enough.
fn daylight(clock: &DayClock) -> f32 {
    (clock.sun_height() * 2.2 + 0.25).clamp(0.05, 1.0)
}

#[allow(clippy::too_many_arguments)]
fn blows(
    mut commands: Commands,
    mut blows: MessageReader<Blow>,
    (world, splinter, clock, time): (Res<WorldAssets>, Res<Splinter>, Res<DayClock>, Res<Time>),
    mut fires: ResMut<Assets<FireMaterial>>,
    mut rng: ResMut<WorldRng>,
    nodes: Query<(&Transform, Option<&Shudder>, Option<&Chipped>, Option<&Children>, Option<&crate::world::TreeLook>), With<crate::world::ResourceNode>>,
    looks: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>), Without<Notch>>,
    (wood, mut meshes, mut cuts): (Res<BareWood>, ResMut<Assets<Mesh>>, Query<(&mut Mesh3d, &Notch)>),
    (mut sfx, mut sparks): (MessageWriter<Sfx>, MessageWriter<crate::sparks::Sparks>),
) {
    let rng = &mut rng.0;
    for b in blows.read() {
        let Ok((tr, shaking, chipped, children, look)) = nodes.get(b.node) else { continue };
        let done = b.left <= 0.0;
        let mut spray = |commands: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, n: usize, size: (f32, f32), kick: f32, life: f32, from: f32| {
            for _ in 0..n {
                let any = Vec3::new(rng.random_range(-1.0..1.0), rng.random_range(-0.3..1.0), rng.random_range(-1.0..1.0));
                let vel = (b.normal * 0.8 + any * 0.75 + Vec3::Y * 0.55) * kick * rng.random_range(0.5..1.2);
                let s = Vec3::new(rng.random_range(0.7..1.2), rng.random_range(0.6..1.0), rng.random_range(0.7..1.3)) * rng.random_range(size.0..size.1);
                let at = b.at + any * from;
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(at).with_rotation(Quat::from_scaled_axis(any * 3.0)).with_scale(s),
                    Chip { vel, spin: any * 9.0, size: s, age: 0.0, life: life * rng.random_range(0.7..1.2) },
                    bevy::light::NotShadowCaster,
                ));
            }
        };
        if b.kind == NodeKind::Tree {
            crate::trailer::log_shot(if done { "crack" } else { "chop" });
            spray(&mut commands, &splinter.0, &splinter.1, if done { 14 } else { 6 }, (0.6, 1.3), 2.6, 3.0, 0.03);
            // The first blow opens a cut, facing you; the rest make it bigger.
            let deep = 0.45 + 0.85 * (1.0 - b.left);
            let shape = |cut: Notch| notch(|a| look.map_or(0.36, |l| l.girth.at(cut.0, cut.1 + a)), deep);
            if let Some((mut m, cut)) = children.into_iter().flat_map(|c| c.iter()).find(|c| cuts.contains(*c)).and_then(|c| cuts.get_mut(c).ok()) {
                m.0 = meshes.add(shape(*cut));
            } else {
                let out = tr.rotation.inverse() * (b.at - tr.translation).with_y(0.0);
                let cut = Notch((b.at.y - tr.translation.y) / tr.scale.y, out.x.atan2(out.z));
                let at = Transform::from_xyz(0.0, cut.0, 0.0).with_rotation(Quat::from_rotation_y(cut.1));
                let cut = commands.spawn((cut, Mesh3d(meshes.add(shape(cut))), MeshMaterial3d(wood.0[0].clone()), bevy::light::NotShadowCaster, at)).id();
                commands.entity(b.node).add_child(cut);
            }
            if done {
                sfx.write(Sfx { kind: SfxKind::TreeCrack, at: Some(b.at) });
            } else {
                let base = shaking.map_or(tr.rotation, |s| s.base);
                let axis = Vec3::Y.cross(b.dir.with_y(0.0)).normalize_or(Vec3::X);
                commands.entity(b.node).insert(Shudder { axis, base, t: 0.0, hard: 1.0 + (1.0 - b.left) * 1.6 });
            }
            continue;
        }
        crate::trailer::log_shot(if done { "rubble" } else { "mine" });
        // A pick that skids strikes a few sparks off it.
        sparks.write(crate::sparks::Sparks { at: b.at, out: b.normal, n: 3 });
        // The same stone as the rock, in small.
        let look = children.into_iter().flat_map(|c| c.iter()).find_map(|c| looks.get(c).ok());
        if let Some((mesh, mat)) = look {
            let s = tr.scale.x;
            spray(&mut commands, &mesh.0, &mat.0, if done { 5 } else { 4 }, (0.022, 0.05), 3.0, 5.0, 0.05);
            if done {
                spray(&mut commands, &mesh.0, &mat.0, 9, (0.10 * s, 0.24 * s), 1.6, 26.0, 0.42 * s);
            }
        }
        if done {
            sfx.write(Sfx { kind: SfxKind::Rubble, at: Some(b.at) });
            commands.entity(b.node).remove::<Chipped>();
            commands.entity(b.node).entry::<Transform>().and_modify({
                let full = chipped.map(|c| c.full);
                move |mut t| {
                    // Whole again for when it's back.
                    if let Some(f) = full {
                        t.scale = f;
                    }
                }
            });
        } else {
            let (full, now) = chipped.map_or((tr.scale, 1.0), |c| (c.full, c.now));
            commands.entity(b.node).insert(Chipped { full, to: 0.74 + 0.26 * b.left, now });
        }
        let day = daylight(&clock);
        for k in 0..if done { 5 } else { 1 } {
            let size = if done { 1.7 } else { 0.55 };
            let dust = fires.add(FireMaterial::burst(5.0, rng.random_range(0.0..40.0), Vec2::ONE, (Vec3::new(0.42, 0.40, 0.37) * day).extend(if done { 0.5 } else { 0.4 }), time.elapsed_secs_wrapped(), 1.6).soften(0.2));
            let out = Vec3::new(rng.random_range(-1.0..1.0), rng.random_range(0.1..0.9), rng.random_range(-1.0..1.0)) * if done { 0.9 } else { 0.4 };
            card(&mut commands, &world, dust, b.at + out * 0.3 * (k > 0) as u8 as f32, Quat::IDENTITY, Puff { vel: out + b.normal * 0.5, slow: 2.4, size: (0.15, size), grow: 3.0, age: 0.0, life: 1.5 });
        }
    }
}

fn near_or_far(wood: Res<BareWood>, eye: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, mut cuts: Query<(&GlobalTransform, &mut MeshMaterial3d<StandardMaterial>), With<Notch>>) {
    let Ok(eye) = eye.single() else { return };
    for (at, mut mat) in &mut cuts {
        let far = eye.translation().distance(at.translation());
        let n = INTO_BARK.iter().position(|b| far < b.0).unwrap_or(2);
        if mat.0 != wood.0[n] {
            mat.0 = wood.0[n].clone();
        }
    }
}

/// The cut goes with the trunk when it goes, and not with the tree that grows back.
fn keep_the_cut(mut commands: Commands, felled: Query<(Entity, &Transform), With<Falling>>, cuts: Query<(Entity, &ChildOf), With<Notch>>, stood: Query<&Transform, With<crate::world::Depleted>>) {
    for (cut, on) in &cuts {
        let Ok(tree) = stood.get(on.parent()) else { continue };
        match felled.iter().find(|(_, t)| t.translation.distance_squared(tree.translation) < 0.01) {
            Some((trunk, _)) => commands.entity(trunk).add_child(cut),
            // (Something took the tree without it falling.)
            None => commands.entity(cut).insert(Visibility::Hidden),
        };
    }
}

/// A trunk rocks and is still again.
fn shudder(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Shudder, &mut Transform)>) {
    for (e, mut s, mut t) in &mut q {
        s.t += time.delta_secs();
        let a = 0.0055 * s.hard * (s.t * 23.0).sin() * (-s.t * 5.5).exp();
        t.rotation = Quat::from_axis_angle(s.axis, a) * s.base;
        if s.t > 0.9 {
            t.rotation = s.base;
            commands.entity(e).remove::<Shudder>();
        }
    }
}

/// A rock gets smaller with each blow, all at once and not by magic: it jumps, and then it's less.
fn wear(time: Res<Time>, mut q: Query<(&mut Chipped, &mut Transform)>) {
    for (mut c, mut t) in &mut q {
        if (c.now - c.to).abs() < 1e-4 {
            continue;
        }
        c.now = c.to + (c.now - c.to) * (-time.delta_secs() * 26.0).exp();
        if (c.now - c.to).abs() < 0.0005 {
            c.now = c.to;
        }
        // Off the top and the sides more than the bottom.
        t.scale = c.full * Vec3::new(c.now, 1.0 - (1.0 - c.now) * 1.25, c.now);
    }
}

#[allow(clippy::too_many_arguments)]
fn fall(
    mut commands: Commands,
    time: Res<Time>,
    (terrain, world, clock): (Res<Terrain>, Res<WorldAssets>, Res<DayClock>),
    mut fires: ResMut<Assets<FireMaterial>>,
    mut q: Query<(Entity, &mut Falling, &mut Transform)>,
    mut scavs: Query<(&mut Scav, &Transform), Without<Falling>>,
    mut rng: ResMut<WorldRng>,
    mut sfx: MessageWriter<Sfx>,
) {
    let rng = &mut rng.0;
    for (e, mut f, mut t) in &mut q {
        // (A long frame doesn't send it through the ground.)
        let mut hit = false;
        let mut left = time.delta_secs().min(0.25);
        while left > 0.0 {
            hit |= f.step(left.min(0.02));
            left -= 0.02;
        }
        t.rotation = f.turn();
        let foot = t.translation;
        let along = t.rotation * Vec3::Y;
        if hit && f.bounces == 1 {
            crate::trailer::log_shot("fall");
            sfx.write(Sfx { kind: SfxKind::TreeFall, at: Some(foot + along * f.tall * 0.5) });
            let day = daylight(&clock);
            for k in 0..9 {
                let d = f.tall * (0.12 + k as f32 * 0.095);
                let side = f.axis * rng.random_range(-1.0..1.0);
                let p = foot + along * d + side * 0.8;
                let p = p.with_y(terrain.height(p.x, p.z) + 0.25);
                let dust = fires.add(FireMaterial::burst(5.0, rng.random_range(0.0..40.0), Vec2::ONE, (Vec3::new(0.34, 0.29, 0.22) * day).extend(0.42), time.elapsed_secs_wrapped(), 2.2).soften(0.4));
                card(&mut commands, &world, dust, p, Quat::IDENTITY, Puff { vel: side * 1.5 + Vec3::Y * 0.55, slow: 1.8, size: (0.4, rng.random_range(1.6..2.9)), grow: 2.2, age: 0.0, life: 2.1 });
            }
            // Anybody under it had their chance to hear it.
            for (mut s, st) in &mut scavs {
                let to = st.translation - foot;
                let d = to.dot(along);
                if !s.dead && d > 0.5 && d < f.tall * 0.8 && (to - along * d).with_y(0.0).length() < 0.8 {
                    hit_scav(&mut s, Part::Chest, 160.0, 10.0, foot, rng);
                    s.by_player = true;
                }
            }
        }
        // It lies there long enough to be looked at, then goes down into the ground.
        if f.lying > LIES {
            t.translation.y -= time.delta_secs() * SINKS * ((f.lying - LIES) / GOES).min(1.0) * 2.0 / GOES;
        }
        if f.lying > LIES + GOES {
            commands.entity(e).despawn();
        }
    }
}

fn chips(mut commands: Commands, time: Res<Time>, terrain: Res<Terrain>, mut q: Query<(Entity, &mut Chip, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut c, mut t) in &mut q {
        c.age += dt;
        if c.age > c.life {
            commands.entity(e).despawn();
            continue;
        }
        if c.vel != Vec3::ZERO {
            c.vel.y -= 9.81 * dt;
            t.translation += c.vel * dt;
            t.rotation = Quat::from_scaled_axis(c.spin * dt) * t.rotation;
            let floor = terrain.height(t.translation.x, t.translation.z) + c.size.y * 0.25;
            if t.translation.y < floor {
                t.translation.y = floor;
                if c.vel.length() < 1.1 {
                    c.vel = Vec3::ZERO;
                } else {
                    c.vel = Vec3::new(c.vel.x * 0.5, -c.vel.y * 0.28, c.vel.z * 0.5);
                    c.spin *= 0.45;
                }
            }
        }
        // The last of it settles into the grass.
        let k = ((c.life - c.age) / 1.2).clamp(0.0, 1.0);
        if k < 1.0 {
            t.scale = c.size * k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ground: impl Fn(Vec2) -> f32) -> (Falling, f32, u32) {
        let mut f = Falling::new(Vec3::Z, Quat::IDENTITY, 12.0, Vec3::ZERO, ground);
        let (mut t, mut hits, mut was) = (0.0, 0, 0.0);
        let mut landed = 0.0;
        while t < 20.0 {
            let hit = f.step(1.0 / 60.0);
            t += 1.0 / 60.0;
            if hit {
                hits += 1;
                if landed == 0.0 {
                    landed = t;
                }
            } else if hits == 0 && t > CREAK {
                assert!(f.angle >= was, "it only goes one way");
            }
            was = f.angle;
        }
        (f, landed, hits)
    }

    /// It takes its time, speeds up, comes down flat and stays down.
    #[test]
    fn a_tree_comes_down_and_stays_down() {
        let (f, landed, hits) = run(|_| 0.0);
        assert!((2.5..6.5).contains(&landed), "{landed}");
        assert!((1..=3).contains(&hits), "{hits}");
        assert!(f.lying > 5.0 && f.angle > 1.4 && f.angle < 1.6, "{}", f.angle);
        // Uphill it stops sooner, downhill it goes further.
        let (up, ..) = run(|p| -p.x * 0.3);
        let (down, ..) = run(|p| p.x * 0.3);
        assert!((up.angle - down.angle).abs() > 0.4, "{} {}", up.angle, down.angle);
    }
}
