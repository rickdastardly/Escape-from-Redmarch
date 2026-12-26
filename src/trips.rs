//! Tripwire mines: a frag on a stake and a wire across the way. Setting one takes a few seconds on
//! your knees (health.rs works it, like a dressing), and picking it up again takes the same steady
//! hand as anything else you pick up. Anybody who walks into the wire has about as long as it takes to
//! say so. Yours step over it. You might not.

use crate::{
    Interact, Interactable, Notify,
    ai::Scav,
    audio::{Sfx, SfxKind},
    drive::Use,
    factions::Side,
    grenade::Throw,
    guns::PartArt,
    items::{Inventory, Item, ItemId},
    ledger::Ledger,
    physics::Colliders,
    player::Player,
    terrain::Terrain,
};
use bevy::prelude::*;

/// Half the length of the wire, and how high it is.
const HALF: f32 = 1.35;
const HIGH: f32 = 0.24;
/// Seconds before it minds who walks into it.
const ARMS: f32 = 2.5;
/// How many of yours there can be.
const MOST: usize = 12;

/// You've finished setting one, there and that way round.
#[derive(Message)]
pub struct Set {
    pub at: Vec3,
    pub yaw: f32,
    pub yours: bool,
}

#[derive(Component)]
pub struct Trip {
    a: Vec3,
    b: Vec3,
    yours: bool,
    age: f32,
}

#[derive(Resource)]
struct Kit {
    stake: Handle<Mesh>,
    wire: Handle<Mesh>,
    wood: Handle<StandardMaterial>,
    line: Handle<StandardMaterial>,
}

pub struct TripsPlugin;

impl Plugin for TripsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Set>()
            .add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>| {
                commands.insert_resource(Kit {
                    stake: meshes.add(Cylinder::new(0.014, 0.5)),
                    wire: meshes.add(Cylinder::new(0.0016, 1.0)),
                    wood: mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.23, 0.15), perceptual_roughness: 0.95, ..default() }),
                    line: mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.44, 0.38), perceptual_roughness: 0.4, reflectance: 0.6, ..default() }),
                });
            })
            .add_systems(Update, (again, set, trip, pick_up).chain().run_if(crate::in_play));
    }
}

fn put(commands: &mut Commands, kit: &Kit, art: &PartArt, a: Vec3, b: Vec3, yours: bool) {
    let mid = (a + b) * 0.5;
    let along = b - a;
    let mut e = commands.spawn((Name::new("tripwire"), Trip { a, b, yours, age: 0.0 }, Transform::from_translation(mid), Visibility::default()));
    e.with_children(|c| {
        for p in [a, b] {
            c.spawn((Mesh3d(kit.stake.clone()), MeshMaterial3d(kit.wood.clone()), Transform::from_translation(p - mid - Vec3::Y * 0.06)));
        }
        c.spawn((Mesh3d(kit.wire.clone()), MeshMaterial3d(kit.line.clone()), Transform::from_rotation(Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::X))).with_scale(Vec3::new(1.0, along.length(), 1.0)), bevy::light::NotShadowCaster));
        c.spawn((Transform::from_translation(a - mid + along.normalize_or(Vec3::X) * 0.045 + Vec3::Y * 0.02), Visibility::default())).with_children(|g| {
            for (mesh, mat) in art.pieces("FragGrenade") {
                g.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
            }
        });
    });
    e.insert(Interactable { kind: Interact::Take, label: if yours { "Take up the tripwire" } else { "Disarm the tripwire" }.into(), radius: 0.55 });
}

/// Those a save says were there.
fn again(mut commands: Commands, ledger: Res<Ledger>, kit: Res<Kit>, art: Res<PartArt>, out: Query<Entity, With<Trip>>) {
    if !ledger.again {
        return;
    }
    for e in &out {
        commands.entity(e).despawn();
    }
    for (a, b) in &ledger.trips {
        put(&mut commands, &kit, &art, *a, *b, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn set(mut commands: Commands, mut new: MessageReader<Set>, (kit, art): (Res<Kit>, Res<PartArt>), (terrain, colliders): (Res<Terrain>, Res<Colliders>), mut ledger: ResMut<Ledger>, out: Query<(Entity, &Trip)>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<Sfx>) {
    for s in new.read() {
        let across = Quat::from_rotation_y(s.yaw) * Vec3::X;
        // Each end where there's room for it: a doorway's narrower than a road.
        let end = |way: Vec3| {
            let from = s.at + Vec3::Y * HIGH;
            let far = colliders.raycast(from, way, HALF + 0.1).map_or(HALF, |h| (h.dist - 0.06).max(0.2));
            let p = s.at + way * far;
            let ground = terrain.height(p.x, p.z).max(colliders.floor_under(p, 0.4, 1.2).unwrap_or(f32::MIN));
            p.with_y(ground + HIGH)
        };
        let (a, b) = (end(-across), end(across));
        put(&mut commands, &kit, &art, a, b, s.yours);
        sfx.write(Sfx { kind: SfxKind::ItemPlace, at: Some(a) });
        if s.yours {
            ledger.trips.push((a, b));
            if ledger.trips.len() > MOST {
                let old = ledger.trips.remove(0);
                for (e, t) in &out {
                    if t.a == old.0 {
                        commands.entity(e).despawn();
                    }
                }
            }
            notify.write(Notify("The wire's set. Remember where it is.".into()));
        }
    }
}

/// Whether somebody going from `was` to `now` has walked through it.
fn crossed(t: &Trip, was: Vec3, now: Vec3) -> bool {
    let feet = (now.y - HIGH - 0.9..now.y + 1.3).contains(&(t.a.y - HIGH));
    let (a, b) = (t.a.xz(), t.b.xz());
    let ab = b - a;
    let side = |p: Vec2| ab.perp_dot(p - a);
    let along = |p: Vec2| (p - a).dot(ab) / ab.length_squared().max(1e-4);
    let near = |p: Vec2| (0.0..1.0).contains(&along(p)) && (side(p) / ab.length().max(1e-3)).abs() < 0.16;
    feet && (near(now.xz()) || side(was.xz()) * side(now.xz()) < 0.0 && was.distance(now) < 3.0 && (0.0..1.0).contains(&along(was.xz().lerp(now.xz(), 0.5))))
}

#[allow(clippy::too_many_arguments)]
fn trip(mut commands: Commands, time: Res<Time>, mut trips: Query<(Entity, &mut Trip)>, me: Query<&Transform, With<Player>>, scavs: Query<(Entity, &Scav, &Transform)>, mut ledger: ResMut<Ledger>, mut blow: MessageWriter<Throw>, mut sfx: MessageWriter<Sfx>, mut notify: MessageWriter<Notify>, mut was: Local<(Vec3, bevy::platform::collections::HashMap<Entity, Vec3>)>) {
    let Ok(me) = me.single().map(|t| t.translation) else { return };
    for (e, mut t) in &mut trips {
        t.age += time.delta_secs();
        // (Loaded or put out on top of somebody, it waits for them to get off it.)
        if t.age < ARMS {
            continue;
        }
        let you = crossed(&t, was.0, me);
        let them = || scavs.iter().any(|(e, s, at)| !s.dead && (s.side != Side::Yours && t.yours) && at.translation.distance_squared(t.a) < 40.0 && crossed(&t, was.1.get(&e).copied().unwrap_or(at.translation), at.translation));
        if !you && !them() {
            continue;
        }
        let at = t.a + Vec3::Y * 0.1;
        sfx.write(Sfx { kind: SfxKind::Pin, at: Some(at) });
        blow.write(Throw { kind: ItemId::FragGrenade, from: at, vel: Vec3::new(0.0, 1.2, 0.0), by_player: t.yours, fuse: Some(if you { 0.75 } else { 0.4 }), show: false });
        if you {
            notify.write(Notify("Tripwire!".into()));
        }
        ledger.trips.retain(|x| x.0 != t.a);
        commands.entity(e).despawn();
    }
    was.0 = me;
    was.1 = if trips.is_empty() { default() } else { scavs.iter().map(|(e, _, t)| (e, t.translation)).collect() };
}

fn pick_up(mut commands: Commands, mut used: MessageReader<Use>, trips: Query<&Trip>, mut inv: ResMut<Inventory>, mut ledger: ResMut<Ledger>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<Sfx>) {
    for u in used.read() {
        let Ok(t) = trips.get(u.0) else { continue };
        if inv.stow(Item::new(ItemId::TripMine, 1)).is_some() {
            notify.write(Notify("No room for it".into()));
            continue;
        }
        ledger.trips.retain(|x| x.0 != t.a);
        sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
        notify.write(Notify("You ease the pin back in and roll up the wire".into()));
        commands.entity(u.0).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_off_for_whoever_walks_through_it_and_nobody_else() {
        let t = Trip { a: Vec3::new(-1.0, HIGH, 0.0), b: Vec3::new(1.0, HIGH, 0.0), yours: true, age: 9.0 };
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        assert!(crossed(&t, p(0.0, 0.0, 0.5), p(0.0, 0.0, 0.1)));
        // Fast enough to be over it between one frame and the next.
        assert!(crossed(&t, p(0.2, 0.0, 0.6), p(0.2, 0.0, -0.6)));
        assert!(!crossed(&t, p(1.6, 0.0, 0.6), p(1.6, 0.0, -0.6)), "round the end of it");
        assert!(!crossed(&t, p(0.0, 0.0, 1.0), p(0.0, 0.0, 0.7)), "short of it");
        assert!(!crossed(&t, p(0.0, 3.2, 0.4), p(0.0, 3.2, 0.0)), "on the floor above");
    }
}
