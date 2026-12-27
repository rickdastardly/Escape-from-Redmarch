//! Sparks: steel meeting steel, or a pick skidding off stone. Each is a short bright streak that
//! lies along the way it's going, falls, skips once and goes out.

use crate::{WorldRng, terrain::Terrain};
use bevy::{light::NotShadowCaster, prelude::*};
use rand::Rng;

/// Something struck hard enough to throw a few.
#[derive(Message, Clone, Copy)]
pub struct Sparks {
    pub at: Vec3,
    /// The way most of them go.
    pub out: Vec3,
    pub n: usize,
}

#[derive(Component)]
struct Spark {
    vel: Vec3,
    age: f32,
    life: f32,
}

/// White hot, then orange, then a dull red: a material for each.
#[derive(Resource)]
struct Hot(Handle<Mesh>, [Handle<StandardMaterial>; 3]);

/// How long a streak is for how fast it's going, as long as an eye keeps hold of it.
const TRAIL: f32 = 0.011;
const THICK: f32 = 0.0032;
/// Most of them in the air at once.
const MOST: usize = 70;
/// Further off than this nobody would see one.
const SEEN: f32 = 60.0;

pub struct SparksPlugin;

impl Plugin for SparksPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sparks>()
            .add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>| {
                let mut hot = |r: f32, g: f32, b: f32| {
                    mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(r, g, b), reflectance: 0.0, ..default() })
                };
                let mats = [hot(60.0, 42.0, 20.0), hot(42.0, 17.0, 4.0), hot(12.0, 2.6, 0.4)];
                commands.insert_resource(Hot(meshes.add(Cuboid::from_length(1.0)), mats));
            })
            .add_systems(Update, (strike, fly).chain());
    }
}

/// How far along its life it is, as one of the three heats.
fn heat(k: f32) -> usize {
    if k < 0.3 { 0 } else if k < 0.68 { 1 } else { 2 }
}

/// Lying along the way it's going, longer the faster that is, and thinner as it dies.
fn streak(vel: Vec3, k: f32) -> (Quat, Vec3) {
    let thick = THICK * (1.0 - 0.6 * k);
    (Quat::from_rotation_arc(Vec3::Z, vel.normalize_or(Vec3::Z)), Vec3::new(thick, thick, (vel.length() * TRAIL).max(thick)))
}

fn strike(
    mut commands: Commands,
    mut struck: MessageReader<Sparks>,
    hot: Option<Res<Hot>>,
    flying: Query<(), With<Spark>>,
    eyes: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    mut rng: ResMut<WorldRng>,
) {
    let (Some(hot), Ok(eye)) = (hot, eyes.single()) else { return };
    let (rng, mut room) = (&mut rng.0, MOST.saturating_sub(flying.iter().count()));
    for s in struck.read().filter(|s| s.at.distance(eye.translation()) < SEEN) {
        for _ in 0..s.n.min(room) {
            let any = Vec3::new(rng.random_range(-1.0..1.0), rng.random_range(-0.5..1.0), rng.random_range(-1.0..1.0));
            let vel = (s.out * 0.8 + any * 0.85).normalize_or(Vec3::Y) * rng.random_range(2.2..6.5);
            let (turn, size) = streak(vel, 0.0);
            commands.spawn((
                Mesh3d(hot.0.clone()),
                MeshMaterial3d(hot.1[0].clone()),
                Transform { translation: s.at + s.out * 0.015, rotation: turn, scale: size },
                NotShadowCaster,
                Spark { vel, age: 0.0, life: rng.random_range(0.14..0.5) },
            ));
        }
        room = room.saturating_sub(s.n);
    }
}

fn fly(mut commands: Commands, time: Res<Time>, terrain: Res<Terrain>, hot: Option<Res<Hot>>, mut q: Query<(Entity, &mut Spark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>) {
    let Some(hot) = hot else { return };
    let dt = time.delta_secs().min(0.05);
    for (e, mut s, mut t, mut mat) in &mut q {
        s.age += dt;
        let k = s.age / s.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        // (Next to nothing to them, so the air takes hold at once.)
        let vel = s.vel * (1.0 - 1.8 * dt) - Vec3::Y * 9.81 * dt;
        s.vel = vel;
        t.translation += vel * dt;
        let floor = terrain.height(t.translation.x, t.translation.z) + THICK;
        if t.translation.y < floor {
            t.translation.y = floor;
            s.vel = Vec3::new(vel.x * 0.6, vel.y.abs() * 0.35, vel.z * 0.6);
        }
        (t.rotation, t.scale) = streak(s.vel, k);
        let want = &hot.1[heat(k)];
        if mat.id() != want.id() {
            mat.0 = want.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spark_lies_along_the_way_it_goes_and_cools() {
        let vel = Vec3::new(3.0, 2.0, -1.0);
        let (turn, size) = streak(vel, 0.0);
        assert!((turn * Vec3::Z).dot(vel.normalize()) > 0.999);
        assert!(size.z > size.x * 5.0 && streak(vel, 0.9).1.x < size.x);
        // Straight down as well, where there's no one way to turn.
        assert!((streak(Vec3::NEG_Z, 0.0).0 * Vec3::Z).dot(Vec3::NEG_Z) > 0.999);
        assert_eq!([0.0, 0.5, 0.9].map(heat), [0, 1, 2]);
    }
}
