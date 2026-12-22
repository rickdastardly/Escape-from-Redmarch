//! What moves on the gun in your hands: bolts and slides that cycle with each shot, the shotgun's
//! pump, and reloads where the left hand takes the magazine out and brings a new one.
//!
//! Each weapon has one mesh for both arms (tools/pose_hands.py). They don't touch, so once it's
//! loaded it's cut into a right arm that stays on the grip and a left one that moves about.
//! Parts that share a mesh with the rest of their gun are cut out the same way.

use crate::{
    arsenal::{PISTOL_GRIP, RIFLE_GRIP},
    guns::{Fitted, PlayerGun, ViewArms},
    items::ItemId,
    player::Player,
    weapons::{HandKind, Hands, ViewModel},
};
use bevy::{light::NotShadowCaster, mesh::Indices, prelude::*};
use std::{collections::HashMap, f32::consts::PI};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Bolt,
    /// A cocking handle that stays put when the gun fires.
    Handle,
    Slide,
    Magazine,
    Pump,
}

/// A piece of the gun that moves, in the gun's own space.
#[derive(Component, Clone, Copy)]
pub struct Moving(pub Role);

/// The left arm of a view model: where its hand is when it's holding the gun.
#[derive(Component)]
struct LeftArm {
    kind: HandKind,
    anchor: Vec3,
}

/// The shell between your fingers.
#[derive(Component)]
struct HeldShell;

/// Already looked at, for parts and arms.
#[derive(Component)]
struct Sorted;

/// Plain gun steel, for the odd part that has to be made here.
#[derive(Resource)]
struct Steel(Handle<StandardMaterial>);

impl FromWorld for Steel {
    fn from_world(world: &mut World) -> Self {
        let steel = StandardMaterial { base_color: Color::srgb(0.24, 0.24, 0.25), metallic: 0.8, perceptual_roughness: 0.45, ..default() };
        Steel(world.resource_mut::<Assets<StandardMaterial>>().add(steel))
    }
}

pub struct GunAnimPlugin;

impl Plugin for GunAnimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Steel>().add_systems(Update, (split_arms, find_parts, animate).chain());
    }
}

/// The separate pieces a mesh is made of: which one each triangle is in, and each one's bounds.
/// Corners that share a place count as joined, whatever their normals.
fn pieces(mesh: &Mesh) -> Option<(Vec<u32>, Vec<u32>, Vec<(Vec3, Vec3)>, Vec<Vec3>)> {
    let pos: Vec<Vec3> = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()?.as_float3()?.iter().map(|p| Vec3::from(*p)).collect();
    let idx: Vec<u32> = mesh.try_indices().ok()?.iter().map(|i| i as u32).collect();
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let mut up: Vec<u32> = (0..pos.len() as u32).collect();
    let mut at: HashMap<[i32; 3], u32> = HashMap::new();
    for (i, p) in pos.iter().enumerate() {
        let first = *at.entry((*p * 1e5).round().as_ivec3().to_array()).or_insert(i as u32);
        up[i] = first;
    }
    for t in idx.chunks_exact(3) {
        let a = root(&mut up, t[0]);
        for &c in &t[1..] {
            let b = root(&mut up, c);
            up[b as usize] = a;
        }
    }
    let mut ids: HashMap<u32, u32> = HashMap::new();
    let mut bounds: Vec<(Vec3, Vec3)> = Vec::new();
    let of = idx
        .chunks_exact(3)
        .map(|t| {
            let r = root(&mut up, t[0]);
            let id = *ids.entry(r).or_insert_with(|| {
                bounds.push((Vec3::INFINITY, Vec3::NEG_INFINITY));
                bounds.len() as u32 - 1
            });
            let b = &mut bounds[id as usize];
            for &c in t {
                (b.0, b.1) = (b.0.min(pos[c as usize]), b.1.max(pos[c as usize]));
            }
            id
        })
        .collect();
    Some((of, idx, bounds, pos))
}

/// The same mesh with only some of its triangles.
fn only(mesh: &Mesh, idx: &[u32], of: &[u32], keep: impl Fn(u32) -> bool) -> Mesh {
    let mut m = mesh.clone();
    let kept = idx.chunks_exact(3).zip(of).filter(|(_, id)| keep(**id)).flat_map(|(t, _)| t.iter().copied()).collect();
    m.insert_indices(Indices::U32(kept));
    m
}

#[allow(clippy::type_complexity)]
fn split_arms(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    arms: Query<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>, &ChildOf), (With<ViewArms>, Without<Sorted>)>,
    vms: Query<&ViewModel>,
) {
    for (e, mesh, mat, parent) in &arms {
        let Some(m) = meshes.get(&mesh.0) else { continue };
        commands.entity(e).insert(Sorted);
        let Ok(kind) = vms.get(parent.parent()).map(|v| v.0) else { continue };
        let Some((of, idx, bounds, pos)) = pieces(m).filter(|p| p.2.len() == 2) else { continue };
        // The right arm comes first in the file.
        let right = of[idx.chunks_exact(3).position(|t| t.contains(&0)).unwrap_or(0)];
        let front = bounds[1 - right as usize].0.z;
        let hand: Vec<Vec3> = idx.chunks_exact(3).zip(&of).filter(|(_, id)| **id != right).map(|(t, _)| pos[t[0] as usize]).filter(|p| p.z < front + 0.12).collect();
        let anchor = hand.iter().sum::<Vec3>() / hand.len().max(1) as f32;
        let (r, l) = (only(m, &idx, &of, |id| id == right), only(m, &idx, &of, |id| id != right));
        let (r, l) = (meshes.add(r), meshes.add(l));
        commands.entity(e).insert(Mesh3d(r)).with_children(|p| {
            p.spawn((LeftArm { kind, anchor }, Mesh3d(l), MeshMaterial3d(mat.0.clone()), Transform::default(), NotShadowCaster));
        });
    }
}

/// Whole parts, by the start of their name in the gun files.
const NAMED: [(&str, Role); 10] = [
    ("bolt/", Role::Bolt),
    ("handle/", Role::Handle),
    ("Shutter_", Role::Bolt),
    ("bolt carier", Role::Bolt),
    ("Slider1_", Role::Slide),
    ("Magazine_", Role::Magazine),
    ("magazine_", Role::Magazine),
    ("Mag1_", Role::Magazine),
    ("mag/", Role::Magazine),
    ("Object129_", Role::Pump),
];

/// Parts to cut out of a bigger mesh: the mesh's name, and the part's bounds in it.
const CUT: [(&str, Role, Vec3, Vec3); 3] = [
    ("base/akm", Role::Bolt, Vec3::new(-0.0148, -0.0416, -0.3288), Vec3::new(0.0449, 0.0007, 0.0186)),
    ("Object_3", Role::Magazine, Vec3::new(-0.0140, -0.0920, -0.1880), Vec3::new(0.0140, 0.0170, -0.1050)),
    ("Object_3", Role::Bolt, Vec3::new(0.0110, 0.0200, -0.1680), Vec3::new(0.0340, 0.0280, -0.1600)),
];

#[allow(clippy::type_complexity)]
fn find_parts(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    guns: Query<Entity, With<PlayerGun>>,
    children: Query<&Children>,
    drawn: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &ChildOf), Without<Sorted>>,
    names: Query<&Name>,
    fitted: Query<&Fitted>,
    steel: Res<Steel>,
) {
    for gun in &guns {
        for e in children.iter_descendants(gun) {
            let Ok((mesh, mat, parent)) = drawn.get(e) else { continue };
            // A bigger magazine moves like the one it covers.
            if fitted.get(parent.parent()).is_ok_and(|f| f.0 == ItemId::VssMag20) {
                commands.entity(e).insert((Sorted, Moving(Role::Magazine)));
                continue;
            }
            let Ok(name) = names.get(parent.parent()).map(|n| n.as_str()) else { continue };
            if let Some((_, role)) = NAMED.iter().find(|(n, _)| name.starts_with(n)) {
                commands.entity(e).insert((Sorted, Moving(*role)));
                if name.starts_with("Mag1_") {
                    // This pistol's file only has the base of its magazine; the rest never shows
                    // until it drops out.
                    let body = (Mesh3d(meshes.add(Cuboid::new(0.015, 0.068, 0.022))), MeshMaterial3d(steel.0.clone()), Transform::from_xyz(0.0, -0.056, 0.0035).with_rotation(Quat::from_rotation_x(-0.22)), NotShadowCaster, Sorted);
                    commands.entity(e).with_children(|p| {
                        p.spawn(body);
                    });
                }
                continue;
            }
            let cuts: Vec<_> = CUT.iter().filter(|c| name.starts_with(c.0)).collect();
            if cuts.is_empty() {
                commands.entity(e).insert(Sorted);
                continue;
            }
            let Some(m) = meshes.get(&mesh.0) else { continue };
            commands.entity(e).insert(Sorted);
            let Some((of, idx, bounds, _)) = pieces(m) else { continue };
            let near = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 0.002);
            let found: Vec<(u32, Role)> = cuts.iter().filter_map(|(_, role, lo, hi)| bounds.iter().position(|b| near(b.0, *lo) && near(b.1, *hi)).map(|i| (i as u32, *role))).collect();
            if found.is_empty() {
                continue;
            }
            let parts: Vec<_> = found.iter().map(|(id, role)| (only(m, &idx, &of, |i| i == *id), *role)).collect();
            let rest = only(m, &idx, &of, |i| found.iter().all(|f| f.0 != i));
            let rest = meshes.add(rest);
            commands.entity(e).insert(Mesh3d(rest));
            let holder = parent.parent();
            for (part, role) in parts {
                let part = meshes.add(part);
                commands.entity(holder).with_children(|p| {
                    p.spawn((Mesh3d(part), MeshMaterial3d(mat.0.clone()), Transform::default(), NotShadowCaster, Sorted, Moving(role)));
                });
            }
        }
    }
}

/// How a gun is worked. Positions are next to its grip.
struct Works {
    /// Where the left hand holds the magazine (or the shotgun's loading port).
    hold: Vec3,
    /// The front lip a rifle magazine rocks about; pistols' go straight down their grip.
    lip: Option<Vec3>,
    /// Which way the magazine leaves.
    out: Vec3,
    /// Where the left hand goes over the top to the bolt handle, and how far that runs back.
    bolt: Vec3,
    travel: f32,
    /// The bolt handle is on the left, next to the hand.
    left: bool,
}

impl Works {
    /// How the left hand is turned on the bolt handle.
    fn on_bolt(&self) -> Quat {
        if self.left { sideways() } else { overhand() }
    }
}

fn works(kind: HandKind) -> Option<Works> {
    let rifle = Works { hold: Vec3::new(0.0, -0.10, -0.185), lip: Some(Vec3::new(0.0, 0.02, -0.222)), out: Vec3::new(-0.03, -0.30, 0.30), bolt: Vec3::new(0.0, 0.075, -0.115), travel: 0.075, left: false };
    Some(match kind {
        HandKind::Rifle | HandKind::Ak74m => rifle,
        HandKind::Aks74u => Works { travel: 0.065, ..rifle },
        HandKind::Vss => Works { hold: Vec3::new(0.0, -0.055, -0.15), lip: Some(Vec3::new(0.0, 0.017, -0.186)), bolt: Vec3::new(0.0, 0.055, -0.15), travel: 0.07, ..rifle },
        HandKind::Pistol | HandKind::Makarov => Works { hold: Vec3::new(0.0, -0.12, 0.03), lip: None, out: Vec3::new(-0.03, -0.30, 0.22), bolt: Vec3::ZERO, travel: 0.027, left: false },
        HandKind::Mr133 => Works { hold: Vec3::new(0.0, -0.055, -0.15), lip: None, out: Vec3::new(-0.05, -0.30, 0.28), bolt: Vec3::ZERO, travel: 0.085, left: false },
        HandKind::Slr => Works { hold: Vec3::new(0.0, -0.075, -0.154), lip: Some(Vec3::new(0.0, 0.005, -0.196)), bolt: Vec3::new(-0.045, 0.040, -0.200), travel: 0.085, left: true, ..rifle },
        _ => return None,
    })
}

/// Where everything is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    /// The left hand: how far it is from its place on the gun to the spot it's working at, and
    /// what else is added to that.
    reach: f32,
    at: Vec3,
    turn: Quat,
    /// The magazine, and whether there is one to see.
    mag: Transform,
    mag_there: bool,
    /// Bolt, slide or pump: 0 forward, 1 right back.
    back: f32,
    shell: bool,
}

impl Pose {
    fn still(hold: Vec3) -> Self {
        Self { reach: 0.0, at: hold, turn: Quat::IDENTITY, mag: Transform::IDENTITY, mag_there: true, back: 0.0, shell: false }
    }
}

/// 0 before `a`, 1 after `b`, easing in between.
fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The hand turned to take hold of something upright instead of something level.
fn upright() -> Quat {
    Quat::from_rotation_x(0.55)
}

/// The hand rolled over about its forearm and swung in from the left, palm down on top of the gun
/// with the fingers on the bolt handle.
fn overhand() -> Quat {
    let forearm = Vec3::new(-0.18, -0.28, 0.53).normalize();
    Quat::from_rotation_y(-0.7) * Quat::from_rotation_x(0.15) * Quat::from_axis_angle(forearm, 2.4)
}

/// The hand turned palm in, to hook a handle on the gun's left side.
fn sideways() -> Quat {
    Quat::from_rotation_z(-0.9) * Quat::from_rotation_x(0.25)
}

/// How a gun is brought up and tipped over while you work on it: moved, and turned about X, Y, Z.
pub fn tilt(kind: HandKind) -> (Vec3, Vec3) {
    match kind {
        k if k.is_handgun() => (Vec3::new(-0.06, 0.06, -0.05), Vec3::new(0.40, -0.05, -0.70)),
        HandKind::Mr133 => (Vec3::new(-0.06, 0.12, -0.06), Vec3::new(0.40, 0.0, -0.80)),
        _ => (Vec3::new(-0.05, 0.11, -0.06), Vec3::new(0.38, 0.0, -0.60)),
    }
}

/// A magazine tipped by `rock` radians about its front lip and moved by `by`.
fn tipped(lip: Option<Vec3>, rock: f32, by: Vec3) -> Transform {
    let lip = lip.unwrap_or(Vec3::ZERO);
    let r = Quat::from_rotation_x(rock);
    Transform { translation: lip - r * lip + by, rotation: r, ..default() }
}

/// Changing the magazine, `u` from 0 to 1 and on to 1.25 if the gun was empty and the bolt has to
/// be worked too.
fn swap(w: &Works, u: f32, empty: bool) -> Pose {
    let mut p = Pose::still(w.hold);
    let end = if empty { 1.25 } else { 1.0 };
    // Out: rock it forward, pull it away. In: the same backwards.
    let gone = ramp(u, 0.20, 0.38) * (1.0 - ramp(u, 0.48, 0.64));
    let rock = if w.lip.is_some() { 0.42 * ramp(u, 0.13, 0.22) * (1.0 - ramp(u, 0.63, 0.72)) } else { 0.0 };
    let pistol = w.lip.is_none();
    p.mag = tipped(w.lip, rock, w.out * gone);
    if pistol {
        // It drops clear by itself while the hand fetches the next.
        let fall = (u - 0.10).max(0.0);
        p.mag = if u < 0.45 { Transform::from_translation(Vec3::new(0.0, -1.0, 0.22) * fall * fall * 7.0) } else { tipped(None, 0.0, w.out * (1.0 - ramp(u, 0.48, 0.68))) };
    }
    p.mag_there = !(0.38..0.48).contains(&u);
    p.at = p.mag.transform_point(w.hold);
    p.turn = p.mag.rotation * if pistol { Quat::from_rotation_x(0.35) } else { upright() };
    if pistol && u < 0.45 {
        // Off the grip and down to the pouch.
        p.at = w.hold + w.out * ramp(u, 0.06, 0.36);
    }
    p.reach = ramp(u, 0.0, 0.13);
    if empty && !pistol {
        // Across to the bolt, back, and let it fly.
        let over = ramp(u, 0.76, 0.90);
        p.back = ramp(u, 0.92, 1.0) * (1.0 - ramp(u, 1.02, 1.045));
        let bolt = w.bolt + Vec3::new(0.0, -0.02, w.travel * p.back * 1.15);
        p.at = p.at.lerp(bolt, over);
        p.turn = p.turn.slerp(w.on_bolt(), over);
    } else if empty {
        // The slide has been locked back since the last round.
        p.back = 1.0 - ramp(u, 0.80, 0.83);
    }
    p.reach *= 1.0 - ramp(u, end - 0.22, end - 0.03);
    p
}

/// Feeding a tube magazine: `n` shells, one after another.
fn feed(w: &Works, u: f32, n: f32) -> Pose {
    let mut p = Pose::still(w.hold);
    // The same shares of the time as in `aim_and_fire`: 0.4 s and then 0.55 s for each.
    let whole = 0.4 + 0.55 * n;
    let (lead, tail, each) = (0.2 / whole, 0.2 / whole, 0.55 / whole);
    let c = ((u - lead) / each).clamp(0.0, n - 0.001).fract();
    let c = if u < lead { 0.0 } else if u > 1.0 - tail { 1.0 } else { c };
    // Up from the pouch, in with the thumb, back down.
    let near = ramp(c, 0.0, 0.34) * (1.0 - ramp(c, 0.60, 1.0));
    let push = ramp(c, 0.36, 0.56) * (1.0 - ramp(c, 0.60, 0.75));
    p.at = w.hold + w.out * (1.0 - near) + Vec3::new(0.0, 0.006, -0.05) * push;
    p.turn = Quat::from_rotation_x(0.45);
    p.shell = u >= lead * 0.8 && u < 1.0 - tail && c < 0.54;
    p.reach = ramp(u, 0.0, lead) * (1.0 - ramp(u, 1.0 - tail, 1.0));
    p
}

/// Tipping the magazine out far enough to see the rounds in it.
fn look(w: &Works, u: f32) -> Pose {
    let mut p = Pose::still(w.hold);
    let out = ramp(u, 0.16, 0.34) * (1.0 - ramp(u, 0.66, 0.84));
    p.mag = tipped(w.lip, 0.34 * out, w.out.normalize_or_zero() * 0.055 * out);
    p.at = p.mag.transform_point(w.hold);
    p.turn = p.mag.rotation * if w.lip.is_some() { upright() } else { Quat::from_rotation_x(0.35) };
    p.reach = ramp(u, 0.0, 0.16) * (1.0 - ramp(u, 0.84, 1.0));
    p
}

/// Working the action by hand, twice, to throw out a bad round.
fn rack(w: &Works, u: f32) -> Pose {
    let mut p = Pose::still(w.hold);
    let pull = |a: f32| ramp(u, a, a + 0.12) * (1.0 - ramp(u, a + 0.15, a + 0.19));
    p.back = (pull(0.26) + pull(0.54)).clamp(0.35 * (1.0 - ramp(u, 0.3, 0.4)), 1.0);
    if w.lip.is_some() {
        p.at = w.bolt + Vec3::new(0.0, -0.02, w.travel * p.back * 1.15);
        p.turn = w.on_bolt();
        p.reach = ramp(u, 0.0, 0.24) * (1.0 - ramp(u, 0.76, 1.0));
    }
    p
}

/// How far back the pump is, by seconds since the shot.
fn pumped(t: f32) -> f32 {
    ramp(t, 0.24, 0.38) * (1.0 - ramp(t, 0.44, 0.60))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn animate(
    mut commands: Commands,
    hands: Res<Hands>,
    inv: Res<crate::items::Inventory>,
    players: Query<&Player>,
    mut arms: Query<(&LeftArm, &mut Transform), (Without<Moving>, Without<HeldShell>)>,
    mut parts: Query<(&Moving, &mut Transform), (Without<LeftArm>, Without<HeldShell>)>,
    mut shells: Query<(&mut Transform, &mut Visibility), With<HeldShell>>,
    vms: Query<(Entity, &ViewModel)>,
    kit: Option<Res<crate::gunfeel::Kit>>,
) {
    let kind = hands.kind;
    let Some(w) = works(kind) else { return };
    if shells.is_empty() {
        if let (Some(kit), Some((vm, _))) = (kit, vms.iter().find(|(_, v)| v.0 == HandKind::Mr133)) {
            let shell = commands.spawn((HeldShell, kit.shell(), Transform::default(), Visibility::Hidden, NotShadowCaster)).id();
            commands.entity(vm).add_child(shell);
        }
    }
    let grip = if kind.is_handgun() { PISTOL_GRIP } else { RIFLE_GRIP };
    let since = players.single().map_or(10.0, |p| p.since_shot);
    let loaded = inv.hand_item().map_or(1, |i| i.loaded);
    let busy = hands.reload.or(hands.check).or(hands.clear);
    let u = busy.map_or(0.0, |t| (1.0 - t / hands.reload_total.max(0.01)).clamp(0.0, 1.0));
    let mut p = if hands.reload.is_some() {
        if kind == HandKind::Mr133 { feed(&w, u, hands.shells) } else { swap(&w, u * if hands.dry { 1.25 } else { 1.0 }, hands.dry) }
    } else if let Some(th) = hands.thumb {
        // Tipped out in your lap while the rounds go in.
        let mut p = look(&w, (th.t / crate::weapons::THUMB_OUT * 0.5).min(0.5));
        // Each one goes down against the spring, and the last of it with a snap.
        let a = th.along();
        let push = ramp(a, 0.35, 0.9) * (1.0 - ramp(a, 0.92, 1.0));
        let by = Vec3::new(0.0, -0.011, 0.004) * push;
        p.mag.translation += by;
        p.at += by;
        p
    } else if hands.check.is_some() && kind != HandKind::Mr133 {
        look(&w, u)
    } else if hands.clear.is_some() {
        rack(&w, u)
    } else {
        Pose::still(w.hold)
    };
    // What firing does to it.
    if busy.is_none() && hands.thumb.is_none() {
        p.back = match kind {
            HandKind::Mr133 => pumped(since),
            _ => hands.kick.powi(3),
        };
        if hands.jam {
            p.back = p.back.max(0.35);
        } else if kind.is_handgun() && loaded == 0 {
            p.back = 1.0;
        }
    }
    let run = Vec3::Z * w.travel * p.back;
    for (arm, mut t) in arms.iter_mut().filter(|(a, _)| a.kind == kind) {
        let slid = if kind == HandKind::Mr133 { run * (1.0 - p.reach) } else { Vec3::ZERO };
        // It swings a little low on its way, clear of the gun.
        let dip = Vec3::new(-0.02, -0.05, 0.02) * (p.reach * PI).sin();
        let to = (arm.anchor + slid).lerp(grip + p.at, p.reach) + dip;
        let turn = Quat::IDENTITY.slerp(p.turn, p.reach);
        t.set_if_neq(Transform { translation: to - turn * arm.anchor, rotation: turn, ..default() });
    }
    // Guns out of your hands have nothing going on, so every gun can share the pose. The AKM kit
    // is in its own space, which its lip has to be put into.
    for (m, mut t) in &mut parts {
        let to = match m.0 {
            Role::Magazine if !p.mag_there => Transform::from_xyz(0.0, -3.0, 0.0),
            Role::Magazine if kind == HandKind::Rifle => {
                let off = grip - Vec3::Z * crate::guns::AK_NOTCH_Z;
                Transform { translation: off - p.mag.rotation * off + p.mag.translation, ..p.mag }
            }
            Role::Magazine => p.mag,
            Role::Handle if busy.is_none() => Transform::IDENTITY,
            Role::Bolt | Role::Handle | Role::Slide | Role::Pump => Transform::from_translation(run),
        };
        t.set_if_neq(to);
    }
    for (mut t, mut v) in &mut shells {
        v.set_if_neq(if p.shell && kind == HandKind::Mr133 { Visibility::Inherited } else { Visibility::Hidden });
        // Lying forward between the fingers.
        *t = Transform::from_translation(grip + p.at + Vec3::new(0.0, 0.026, -0.02)).with_rotation(Quat::from_rotation_x(-PI * 0.5 + 0.25 * (1.0 - p.reach)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUNS: [HandKind; 8] = [HandKind::Slr, HandKind::Rifle, HandKind::Ak74m, HandKind::Aks74u, HandKind::Vss, HandKind::Mr133, HandKind::Pistol, HandKind::Makarov];

    /// Nothing jumps from one moment to the next, and everything ends where it began.
    #[test]
    fn reloads_run_smoothly_and_come_back() {
        for kind in GUNS {
            let w = works(kind).unwrap();
            for empty in [false, true] {
                let end = if empty { 1.25 } else { 1.0 };
                let at = |i: i32| if kind == HandKind::Mr133 { feed(&w, i as f32 / 1000.0, 4.0) } else { swap(&w, i as f32 / 1000.0 * end, empty) };
                let hand = |p: Pose| Vec3::ZERO.lerp(p.at, p.reach);
                for i in 0..1000 {
                    let (a, b) = (at(i), at(i + 1));
                    assert!(hand(a).distance(hand(b)) < 0.02, "{kind:?}: the hand jumps at {i}: {a:?} {b:?}");
                    if a.mag_there && b.mag_there && !kind.is_handgun() {
                        assert!(a.mag.translation.distance(b.mag.translation) < 0.02, "{kind:?}: the magazine jumps at {i}");
                    }
                }
                let last = at(1000);
                assert!(last.reach < 1e-3 && last.back < 1e-3 && last.mag_there, "{kind:?} ends at {last:?}");
                assert!(last.mag.translation.length() < 1e-3 && last.mag.rotation.angle_between(Quat::IDENTITY) < 1e-3);
            }
            for (name, f) in [("look", look as fn(&Works, f32) -> Pose), ("rack", rack)] {
                let last = f(&w, 1.0);
                assert!(last.reach < 1e-3 && last.back < 1e-3 && last.mag.translation.length() < 1e-3, "{kind:?} {name} ends at {last:?}");
            }
        }
    }

    #[test]
    fn meshes_come_apart_into_their_pieces() {
        let mut m = Mesh::from(Cuboid::new(0.1, 0.1, 0.1));
        m.merge(&Mesh::from(Cuboid::new(0.2, 0.1, 0.1)).translated_by(Vec3::X)).unwrap();
        let (of, idx, bounds, _) = pieces(&m).unwrap();
        assert_eq!(bounds.len(), 2);
        let small = only(&m, &idx, &of, |i| i == 0);
        assert_eq!(small.try_indices().unwrap().len(), 36);
        assert!((bounds[1].1.x - 1.1).abs() < 1e-5);
    }
}
