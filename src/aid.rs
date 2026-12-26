//! Your hands at work when you see to a wound, eat or drink: what you hold, and the dressing going
//! on round your left arm. `health.rs` decides what happens; this only shows it.
//!
//! The things and dressings come from tools/build_aid.py, the hands from tools/pose_hands.py. A
//! hand's mesh has the middle of whatever it holds at its origin.

use crate::{
    guns::{ARMS, ViewArms},
    health::Medic,
    items::ItemId,
    weapons::ViewRoot,
};
use bevy::{gltf::{GltfMesh, GltfNode}, light::NotShadowCaster, mesh::Indices, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const THINGS: &str = "items/aid.glb";
const WRAPS: &str = "items/wraps.glb";

/// How the right hand is closed.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Grip {
    Thin,
    Mid,
    Wide,
}

/// The forearm's direction in the arm files, elbow to wrist.
const RIGHT_REST: Vec3 = Vec3::new(-0.299, 0.418, -0.857);
const LEFT_REST: Vec3 = Vec3::new(0.299, 0.418, -0.857);
/// The left wrist in its file, and the way from there to the elbow with two directions across it.
const WRIST: Vec3 = Vec3::new(-0.0693, 0.0171, 0.0834);
const ALONG: Vec3 = Vec3::new(-0.2989, -0.4184, 0.8577);
const ACROSS: [Vec3; 2] = [Vec3::new(-0.1377, 0.9083, 0.3951), Vec3::new(-0.9443, 0.0, -0.3291)];
/// Pieces in the wound-on bandage: four turns of four.
const PIECES: f32 = 16.0;

/// Where everything is at one moment.
#[derive(Debug, Clone, Copy)]
struct Act {
    grip: Grip,
    /// What's in the right hand, and how it's turned there.
    held: Option<(&'static str, Quat)>,
    right: Transform,
    left: Option<Transform>,
    /// How many pieces of bandage are on, from 0 to 16, and what else is.
    wound: f32,
    strap: bool,
    braces: u8,
    /// Gauze or a tube stretched between two points: which, and its ends.
    strand: Option<(bool, Vec3, Vec3)>,
}

fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A point `r` off the middle of the left forearm, `s` from the wrist and `a` round it.
fn beside(arm: &Transform, s: f32, a: f32, r: f32) -> Vec3 {
    arm.transform_point(WRIST + ALONG * s + (ACROSS[0] * a.cos() + ACROSS[1] * a.sin()) * r)
}

/// A hand at `at` with its forearm pointing along `dir`, rolled about it.
fn hand(rest: Vec3, at: Vec3, dir: Vec3, roll: f32) -> Transform {
    let dir = dir.normalize();
    Transform::from_translation(at).with_rotation(Quat::from_axis_angle(dir, roll) * Quat::from_rotation_arc(rest.normalize(), dir))
}

/// The picture for an item at `u`, from 0 when you start on it to 1 when it's done.
fn act(id: ItemId, u: f32) -> Option<Act> {
    use ItemId::*;
    let u = u.clamp(0.0, 1.0);
    // The arm you're working on, held out across your view; it waits for the medkit to be put down.
    let late = if id == Medkit { 0.18 } else { 0.0 };
    let up = ramp(u, late, late + 0.13) * (1.0 - ramp(u, 0.88, 1.0));
    let arm = hand(LEFT_REST, Vec3::new(0.15, -0.09, -0.38) + Vec3::new(-0.10, -0.34, 0.05) * (1.0 - up), Vec3::new(0.93, 0.28, -0.22), 0.7);
    // The other comes in from the right, and goes back out of sight down there.
    let away = |k: f32| Vec3::new(0.10, -0.32, 0.05) * (1.0 - k);
    let low = |k: f32| Vec3::new(0.05, -0.34, 0.03) * (1.0 - k);
    // Elbow low, so the forearm doesn't cross in front of what the hand is doing.
    let from_right = Vec3::new(-0.62, 0.62, -0.47);
    let from_below = Vec3::new(-0.35, 0.42, -0.80);
    // Held upright in the fist with the elbow well out, so you can see the point go in.
    let across = Vec3::new(-0.80, 0.60, -0.10);
    let flat = Quat::from_rotation_z(FRAC_PI_2);
    let mut a = Act { grip: Grip::Mid, held: None, right: Transform::default(), left: Some(arm), wound: 0.0, strap: false, braces: 0, strand: None };

    // Winding gauze on: the whole job for a bandage, the end of it for the bigger ones.
    let wind = match id {
        Bandage | ClottingGauze => Some((0.16, 0.86)),
        Medkit if u > 0.32 => Some((0.42, 0.86)),
        Splint | SurgicalKit if u > 0.49 => Some((0.59, 0.86)),
        _ => None,
    };
    if let Some((from, to)) = wind {
        let v = ((u - from) / (to - from)).clamp(0.0, 1.0);
        let turned = v * PIECES / 4.0 * TAU;
        let s = 0.115 + 0.017 * v * 4.0;
        let near = ramp(u, from - 0.10, from) * (1.0 - ramp(u, to, to + 0.11));
        let at = beside(&arm, s, turned, 0.097) + away(near);
        a.held = Some(("Roll", flat));
        a.right = hand(RIGHT_REST, at, from_right, 0.25 * turned.sin());
        a.wound = v * PIECES;
        if near > 0.99 && v < 1.0 {
            a.strand = Some((true, beside(&arm, s, turned - 0.55, 0.047), at));
        }
        if id == Splint {
            a.braces = 2;
        }
        return Some(a);
    }
    match id {
        Medkit => {
            // Out, tipped over to get at what's in it, and away.
            let k = ramp(u, 0.0, 0.10) * (1.0 - ramp(u, 0.20, 0.31));
            // (The right way up for you, not for whoever's opposite.)
            a.held = Some(("Medkit", Quat::from_rotation_z(PI)));
            a.right = hand(RIGHT_REST, Vec3::new(0.05, -0.06, -0.32) + low(k), Vec3::new(-0.50, 0.42, -0.75), -0.35 * ramp(u, 0.08, 0.18));
        }
        Splint => {
            let k = ramp(u, 0.0, 0.14) * (1.0 - ramp(u, 0.42, 0.50));
            a.grip = Grip::Wide;
            a.held = Some(("Splint", flat));
            a.right = hand(RIGHT_REST, beside(&arm, 0.145, 0.2, 0.09) + Vec3::Y * 0.02 * (u * 40.0).sin() * k + away(k), from_right, 0.0);
            a.braces = (u > 0.22) as u8 + (u > 0.34) as u8;
        }
        SurgicalKit => {
            // Small, careful movements back and forth.
            let k = ramp(u, 0.0, 0.12) * (1.0 - ramp(u, 0.40, 0.48));
            a.grip = Grip::Thin;
            a.held = Some(("Scalpel", Quat::from_rotation_x(PI)));
            a.right = hand(RIGHT_REST, beside(&arm, 0.19 + 0.012 * (u * 60.0).sin(), 0.7, 0.100 + 0.004 * (u * 97.0).sin()) + away(k), across, 0.8);
        }
        Tourniquet => {
            // Round the arm, then the rod is twisted tight.
            let k = ramp(u, 0.02, 0.15) * (1.0 - ramp(u, 0.84, 0.96));
            let round = beside(&arm, 0.20, -1.6 + 3.2 * ramp(u, 0.12, 0.32), 0.10);
            let twist = beside(&arm, 0.15, 0.05, 0.075);
            a.strap = u > 0.30;
            if !a.strap {
                a.held = Some(("Tourniquet", flat));
            }
            // The hand changes its hold as it passes behind the strap.
            a.grip = if a.strap { Grip::Thin } else { Grip::Mid };
            let work = ramp(u, 0.40, 0.46) * (1.0 - ramp(u, 0.80, 0.84));
            a.right = hand(RIGHT_REST, round.lerp(twist, ramp(u, 0.32, 0.42)) + away(k), from_right, 0.9 * ((u - 0.42) * 30.0).sin() * work);
        }
        Adrenaline | CourserPen | OxPen | ClotPen | HawkPen | MendPen => {
            let k = ramp(u, 0.0, 0.20) * (1.0 - ramp(u, 0.80, 0.96));
            let jab = ramp(u, 0.34, 0.40) * (1.0 - ramp(u, 0.74, 0.80));
            a.grip = Grip::Thin;
            a.held = Some(("Pen", Quat::IDENTITY));
            a.right = hand(RIGHT_REST, beside(&arm, 0.20, 0.5, 0.096 + 0.05 * (1.0 - jab)) + away(k), across, 0.9);
        }
        SalineDrip => {
            // The bag's held up so it runs down the tube.
            let k = ramp(u, 0.0, 0.12) * (1.0 - ramp(u, 0.88, 1.0));
            let at = Vec3::new(0.17, 0.06 + 0.004 * (u * 25.0).sin(), -0.36) + Vec3::new(0.06, -0.40, 0.03) * (1.0 - k);
            a.grip = Grip::Wide;
            a.held = Some(("Saline", Quat::IDENTITY));
            a.right = hand(RIGHT_REST, at, Vec3::new(-0.35, 0.75, -0.5), 0.0);
            if (0.14..0.88).contains(&u) {
                a.strand = Some((false, beside(&arm, 0.16, 0.9, 0.046), a.right.transform_point(Vec3::Y * -0.10)));
            }
        }
        Painkillers => {
            // Shake a couple out, then down they go.
            let k = ramp(u, 0.0, 0.18) * (1.0 - ramp(u, 0.84, 1.0));
            let m = ramp(u, 0.42, 0.56) * (1.0 - ramp(u, 0.72, 0.84));
            let at = Vec3::new(0.05, -0.085, -0.33).lerp(Vec3::new(0.012, -0.07, -0.19), m) + low(k) + Vec3::Y * 0.008 * (u * 70.0).sin() * (1.0 - m);
            a.held = Some(("Pills", Quat::IDENTITY));
            a.right = hand(RIGHT_REST, at, from_below, 0.0);
            a.right.rotation = Quat::from_rotation_x(1.2 * m) * a.right.rotation;
            a.left = None;
        }
        Water | LakeWater | PineTea | CannedStew | HotStew | Crackers => {
            // Up to your mouth and tipped back, further as it empties.
            let k = ramp(u, 0.0, 0.16) * (1.0 - ramp(u, 0.86, 1.0));
            let m = ramp(u, 0.20, 0.36) * (1.0 - ramp(u, 0.74, 0.86));
            let at = Vec3::new(0.08, -0.10, -0.36).lerp(Vec3::new(0.015, -0.075, -0.20), m) + low(k);
            let (thing, grip) = match id {
                Water | LakeWater => ("Water", Grip::Wide),
                PineTea => ("Tea", Grip::Wide),
                Crackers => ("Crackers", Grip::Mid),
                _ => ("Can", Grip::Wide),
            };
            a.grip = grip;
            a.held = Some((thing, Quat::IDENTITY));
            a.right = hand(RIGHT_REST, at, from_below, 0.0);
            let tip = m * (0.9 + 0.35 * ramp(u, 0.36, 0.70) + 0.05 * (0.5 + 0.5 * (u * 30.0).sin()));
            a.right.rotation = Quat::from_rotation_x(tip) * a.right.rotation;
            a.left = None;
        }
        _ => return None,
    }
    Some(a)
}

/// What's being shown. It stays a moment after a job is dropped, while the hands go down.
#[derive(Resource, Default)]
struct Showing {
    now: Option<(ItemId, f32)>,
    going: f32,
}

#[derive(Resource)]
struct Files([Handle<Gltf>; 2]);

#[derive(Component)]
struct RightHand;

#[derive(Component)]
struct LeftHand;

/// Something the right hand can hold, by its name in the file.
#[derive(Component)]
struct Thing(String);

/// A dressing on the left arm, by its name in the file.
#[derive(Component)]
struct Dressing(String);

/// A strip of gauze (or a drip's tube), one metre long until it's stretched.
#[derive(Component)]
struct Strand(bool);

pub struct AidPlugin;

impl Plugin for AidPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Showing>().add_systems(Startup, load).add_systems(Update, (furnish, follow, show).chain().after(crate::health::medic));
    }
}

fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Files([server.load(THINGS), server.load(WRAPS)]));
}

/// A ribbon along -Z from the origin, seen from both sides.
fn ribbon(width: f32) -> Mesh {
    let w = width * 0.5;
    let pos = vec![[-w, 0.0, 0.0], [w, 0.0, 0.0], [w, 0.0, -1.0], [-w, 0.0, -1.0]];
    let (up, down) = ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]);
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, [pos.clone(), pos].concat())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, [vec![up; 4], vec![down; 4]].concat())
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 6, 5, 4, 7, 6, 4]))
}

/// Puts the hands and everything they can hold in front of the camera, hidden, once it's all in.
#[allow(clippy::too_many_arguments)]
fn furnish(
    mut commands: Commands,
    files: Option<Res<Files>>,
    server: Res<AssetServer>,
    (gltfs, nodes, gltf_meshes): (Res<Assets<Gltf>>, Res<Assets<GltfNode>>, Res<Assets<GltfMesh>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    root: Query<Entity, With<ViewRoot>>,
    sleeves: Query<&MeshMaterial3d<StandardMaterial>, With<ViewArms>>,
) {
    let (Some(files), Ok(root), Some(sleeve)) = (files, root.single(), sleeves.iter().next()) else { return };
    if files.0.iter().any(|f| !server.is_loaded_with_dependencies(f.id())) {
        return;
    }
    let pieces = |file: usize| -> Vec<(String, Vec<(Handle<Mesh>, Handle<StandardMaterial>)>)> {
        let Some(g) = gltfs.get(&files.0[file]) else { return Vec::new() };
        let path = [THINGS, WRAPS][file];
        g.named_nodes
            .iter()
            .filter_map(|(name, node)| {
                let mesh = gltf_meshes.get(nodes.get(node)?.mesh.as_ref()?)?;
                let parts = mesh.primitives.iter().filter_map(|p| Some((p.mesh.clone(), server.load(format!("{path}#{}/std", p.material.as_ref()?.path()?.label()?))))).collect();
                Some((name.to_string(), parts))
            })
            .collect()
    };
    let arm = |name: &str| (Mesh3d(server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("{ARMS}/{name}.glb")))), sleeve.clone(), NotShadowCaster);
    commands.entity(root).with_children(|r| {
        r.spawn((RightHand, Transform::default(), Visibility::Hidden)).with_children(|p| {
            for (g, name) in [(Grip::Thin, "aid_thin"), (Grip::Mid, "aid_mid"), (Grip::Wide, "aid_wide")] {
                p.spawn((g, arm(name), Visibility::Hidden));
            }
            for (name, parts) in pieces(0) {
                p.spawn((Thing(name), Transform::default(), Visibility::Hidden)).with_children(|t| {
                    for (mesh, mat) in parts {
                        t.spawn((Mesh3d(mesh), MeshMaterial3d(mat), NotShadowCaster));
                    }
                });
            }
        });
        r.spawn((LeftHand, Transform::default(), Visibility::Hidden)).with_children(|p| {
            p.spawn(arm("aid_arm"));
            for (name, parts) in pieces(1) {
                p.spawn((Dressing(name), Transform::default(), Visibility::Hidden)).with_children(|t| {
                    for (mesh, mat) in parts {
                        t.spawn((Mesh3d(mesh), MeshMaterial3d(mat), NotShadowCaster));
                    }
                });
            }
        });
        for (gauze, width, c) in [(true, 0.026, Color::linear_rgb(0.50, 0.46, 0.37)), (false, 0.0045, Color::linear_rgb(0.55, 0.62, 0.66))] {
            let mat = mats.add(StandardMaterial { base_color: c, perceptual_roughness: if gauze { 0.95 } else { 0.3 }, ..default() });
            r.spawn((Strand(gauze), Mesh3d(meshes.add(ribbon(width))), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, NotShadowCaster));
        }
    });
    commands.remove_resource::<Files>();
}

/// Keeps up with the job in hand.
fn follow(time: Res<Time>, medic: Res<Medic>, mut s: ResMut<Showing>) {
    if let Some(j) = medic.job {
        (s.now, s.going) = (Some((j.id, j.t / j.total)), 0.0);
    } else if s.now.is_some() {
        s.going += time.delta_secs() * 4.5;
        // Finished jobs end with the hands already down.
        if s.going >= 1.0 || s.now.is_some_and(|(_, u)| u > 0.97) {
            s.now = None;
        }
    }
}

#[allow(clippy::type_complexity)]
fn show(
    s: Res<Showing>,
    mut right: Query<(&mut Transform, &mut Visibility), (With<RightHand>, Without<LeftHand>, Without<Strand>)>,
    mut left: Query<(&mut Transform, &mut Visibility), (With<LeftHand>, Without<Strand>)>,
    mut strands: Query<(&Strand, &mut Transform, &mut Visibility)>,
    mut grips: Query<(&Grip, &mut Visibility), (Without<RightHand>, Without<LeftHand>, Without<Strand>)>,
    mut things: Query<(&Thing, &mut Transform, &mut Visibility), (Without<Grip>, Without<RightHand>, Without<LeftHand>, Without<Strand>)>,
    mut dressings: Query<(&Dressing, &mut Visibility), (Without<Thing>, Without<Grip>, Without<RightHand>, Without<LeftHand>, Without<Strand>)>,
) {
    if !s.is_changed() {
        return;
    }
    let (Ok((mut rt, mut rv)), Ok((mut lt, mut lv))) = (right.single_mut(), left.single_mut()) else { return };
    let seen = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let a = s.now.and_then(|(id, u)| act(id, u));
    let drop = Vec3::Y * -0.4 * s.going * s.going;
    rv.set_if_neq(seen(a.is_some()));
    lv.set_if_neq(seen(a.is_some_and(|a| a.left.is_some())));
    let strand = a.and_then(|a| a.strand).filter(|_| s.going == 0.0);
    for (which, mut t, mut v) in &mut strands {
        let ends = strand.filter(|e| e.0 == which.0);
        v.set_if_neq(seen(ends.is_some()));
        if let (Some((_, from, to)), Some(a)) = (ends, a) {
            // Its flat side faces out from the arm, its width runs along it.
            let arm = a.left.unwrap_or_default();
            let along = (to - from).normalize_or(Vec3::NEG_Z);
            let up = (arm.rotation * ALONG).cross(along).normalize_or(Vec3::Y);
            *t = Transform::from_translation(from).looking_to(along, up).with_scale(Vec3::new(1.0, 1.0, from.distance(to)));
        }
    }
    let Some(a) = a else { return };
    *rt = Transform { translation: a.right.translation + drop, ..a.right };
    if let Some(l) = a.left {
        *lt = Transform { translation: l.translation + drop, ..l };
    }
    for (g, mut v) in &mut grips {
        v.set_if_neq(seen(*g == a.grip));
    }
    for (thing, mut t, mut v) in &mut things {
        let held = a.held.filter(|h| h.0 == thing.0);
        v.set_if_neq(seen(held.is_some()));
        if let Some((_, turn)) = held {
            // The medkit's held by its edge, and turned about its middle.
            let middle = if thing.0 == "Medkit" { Vec3::NEG_X * 0.072 } else { Vec3::ZERO };
            t.set_if_neq(Transform { translation: middle - turn * middle, rotation: turn, ..default() });
        }
    }
    for (d, mut v) in &mut dressings {
        let on = if let Some(n) = d.0.strip_prefix("Wrap") {
            n.parse::<f32>().is_ok_and(|n| n < a.wound)
        } else if let Some(n) = d.0.strip_prefix("Brace") {
            n.parse::<u8>().is_ok_and(|n| n < a.braces)
        } else {
            a.strap
        };
        v.set_if_neq(seen(on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ItemId::*;

    const JOBS: [ItemId; 20] = [CourserPen, OxPen, ClotPen, HawkPen, MendPen, Bandage, ClottingGauze, Medkit, Tourniquet, Splint, SurgicalKit, SalineDrip, Adrenaline, Painkillers, Water, LakeWater, PineTea, CannedStew, HotStew, Crackers];

    /// Hands come from out of sight, move without jumping while you can see them, and leave again.
    #[test]
    fn hands_move_smoothly_and_start_and_end_out_of_sight() {
        for id in JOBS {
            assert!(crate::health::use_time(id).is_some(), "{id:?} can't be used");
            let at = |i: i32| act(id, i as f32 / 2000.0).unwrap();
            // Below the bottom of the picture, for how far off it is.
            let hidden = |t: &Transform| t.translation.y < -0.28;
            for a in [at(0), at(2000)] {
                assert!(hidden(&a.right), "{id:?}: the right hand starts or ends in view, {:?}", a.right.translation);
                assert!(a.left.is_none_or(|l| hidden(&l)), "{id:?}: the left arm starts or ends in view");
            }
            for i in 0..2000 {
                let (a, b) = (at(i), at(i + 1));
                assert!(a.right.translation.distance(b.right.translation) < 0.02 || hidden(&a.right) && hidden(&b.right), "{id:?}: the hand jumps at {i}");
                assert!(a.wound <= b.wound || i == 2000, "{id:?}: the bandage comes off at {i}");
            }
        }
    }

    /// The names used here are all in the files.
    #[test]
    fn everything_held_is_in_the_file() {
        let names = |path: &str| {
            let b = std::fs::read(format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
            String::from_utf8_lossy(&b[20..20 + n]).into_owned()
        };
        let (things, wraps) = (names(THINGS), names(WRAPS));
        for id in JOBS {
            for i in 0..=100 {
                if let Some((name, _)) = act(id, i as f32 / 100.0).unwrap().held {
                    assert!(things.contains(&format!("\"name\":\"{name}\"")), "{name} isn't in {THINGS}");
                }
            }
        }
        for name in ["Wrap00", "Wrap15", "Strap", "StrapPlate", "Brace0", "Brace1"] {
            assert!(wraps.contains(&format!("\"name\":\"{name}\"")), "{name} isn't in {WRAPS}");
        }
    }
}
