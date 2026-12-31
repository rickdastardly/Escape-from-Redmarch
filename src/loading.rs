//! Pressing rounds into a magazine, or thumbing them out, while you stand about: the gun hangs at
//! your side, the magazine's in your left hand with its lips towards you, and the right brings the
//! rounds one after another. `mags.rs` and `weapons.rs` decide when each one goes in; this shows it.

use crate::{
    UiMode,
    arsenal::PISTOL_GRIP,
    finish::MadeOf,
    gun_anim::{LeftArm, Moving, Role, upright},
    guns::ARMS,
    items::{Inventory, ItemId},
    mags::Pressing,
    weapons::{HandKind, Hands, THUMB_OUT, ViewModel, ViewRoot},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI};

/// The tip of the thumb in the right hand's file.
const THUMB: Vec3 = Vec3::new(-0.021, 0.063, 0.012);

/// How a magazine lies in its gun's model: whose model, the start of its node's name there, where
/// a hand holds it and the middle of its lips at the back (both in that model), and how much a long
/// one is stretched from the usual.
struct Shape {
    of: HandKind,
    node: &'static str,
    hold: Vec3,
    top: Vec3,
    long: Option<(Vec3, Vec3)>,
}

fn shape(mag: ItemId) -> Option<Shape> {
    // (One of mods.rs: the usual one, stretched.)
    let usual = crate::mods::usual(mag);
    if usual != mag {
        let s = shape(usual)?;
        let gun = crate::armoury::of(s.of).map_or(if s.of == HandKind::Rifle { ItemId::Rifle } else { ItemId::Ak74m }, |g| g.id);
        return Some(Shape { long: crate::mods::stretch(gun, mag), ..s });
    }
    use ItemId::*;
    let long = Vec3::new(1.0, 1.38, 1.15);
    let ak = |node, stretch| Shape { of: HandKind::Rifle, node, hold: Vec3::new(0.0, -0.150, -0.050), top: Vec3::new(0.0, -0.038, 0.017), long: stretch };
    let ak74 = |stretch| Shape { of: HandKind::Ak74m, node: "Magazine_", hold: Vec3::new(0.0, -0.085, -0.170), top: Vec3::new(0.0, 0.031, -0.101), long: stretch };
    let slr = |node| Shape { of: HandKind::Slr, node, hold: Vec3::new(0.0, -0.060, -0.154), top: Vec3::new(0.0, 0.028, -0.114), long: None };
    Some(match mag {
        MagAkm => ak("mag/steel", None),
        PolymerMag => ak("mag/", None),
        Mag762x45 => ak("mag/steel", Some((Vec3::new(0.0, -0.06, -0.05), long))),
        Mag545x30 => ak74(None),
        Mag545x45 => ak74(Some((Vec3::new(0.0, 0.0, -0.13), long))),
        SaigaMag => Shape { of: HandKind::Saiga12, ..ak74(None) },
        VityazMag => Shape { of: HandKind::Vityaz, top: Vec3::new(0.0, 0.031, -0.120), hold: Vec3::new(0.0, -0.085, -0.155), ..ak74(None) },
        StechkinMag => Shape { of: HandKind::Stechkin, node: "", hold: Vec3::new(0.0, -0.060, 0.004), top: Vec3::new(0.0, -0.020, 0.010), long: None },
        SlrMag20 => slr("Magazine_20"),
        SlrMag30 => slr("Magazine_30"),
        VssMag10 | VssMag20 => Shape { of: HandKind::Vss, node: "", hold: Vec3::new(0.0, -0.045, -0.145), top: Vec3::new(0.0, 0.016, -0.108), long: None },
        PistolMag => Shape { of: HandKind::Pistol, node: "", hold: PISTOL_GRIP + Vec3::new(0.0, -0.050, 0.005), top: PISTOL_GRIP + Vec3::new(0.0, 0.004, 0.014), long: None },
        MakarovMag => Shape { of: HandKind::Makarov, node: "", hold: Vec3::new(0.0, -0.055, 0.004), top: Vec3::new(0.0, -0.020, 0.010), long: None },
        _ => {
            use crate::armoury::Feed;
            let g = crate::armoury::magazine_of(mag)?;
            let w = g.works();
            let hold = match g.feed {
                // (It lies on its side.)
                _ if g.id == Sterling => Vec3::new(-0.110, 0.038, -0.125),
                Feed::Grip { low, high } => Vec3::new(0.0, low.0 + 0.4 * (high.0 - low.0), 0.5 * (low.1 + high.1)),
                _ => w.hold,
            };
            Shape { of: g.kind, node: "Magazine_", hold, top: w.top, long: None }
        }
    })
}

/// What's going on this frame.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Work {
    mag: ItemId,
    round: ItemId,
    loaded: u16,
    /// How far along the round now going in (or coming out) is.
    along: f32,
    out: bool,
}

/// Your hands are full of magazine: the gun is down.
pub fn busy(h: &Hands, p: &Pressing, mode: UiMode) -> bool {
    h.thumb.is_some_and(|t| t.t > THUMB_OUT) || p.busy() && mode == UiMode::Play && h.reload.is_none()
}

fn work(h: &Hands, p: &Pressing, inv: &Inventory) -> Option<Work> {
    let (it, along, out) = match (h.thumb, p.jobs.front()) {
        (Some(t), _) => (inv.hand_item()?, t.along(), false),
        (None, Some(j)) => (inv.find(j.mag)?, p.along(), j.out),
        _ => return None,
    };
    let mag = crate::mags::holds(it.id).map(|_| it.id).or_else(|| crate::mags::fitted(it))?;
    let round = it.round().or_else(|| it.id.rounds().first().copied())?;
    // (One of a gun's own rounds is in its chamber.)
    let loaded = if h.thumb.is_some() { it.loaded.saturating_sub(1) } else { it.loaded };
    Some(Work { mag, round, loaded, along, out })
}

/// What's being shown. It stays a moment after you stop, while the hands go down.
#[derive(Resource, Default)]
pub struct Showing {
    now: Option<Work>,
    up: f32,
    built: Option<ItemId>,
}

impl Showing {
    /// Whose magazine it is: its model has to be there to copy it from.
    pub fn gun(&self) -> HandKind {
        self.now.filter(|w| self.built != Some(w.mag)).and_then(|w| shape(w.mag)).map_or(HandKind::Empty, |s| s.of)
    }
}

/// The magazine with the left hand round it, the right hand, and the round it brings.
#[derive(Component)]
pub struct LeftHand;
#[derive(Component)]
struct RightHand;
#[derive(Component)]
struct Brought;
/// The magazine itself, and the top few rounds in it.
#[derive(Component)]
struct Mag;
#[derive(Component)]
struct Top(u16);

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Showing>().add_systems(Update, (furnish, follow, build, show).chain());
    }
}

fn furnish(mut commands: Commands, server: Res<AssetServer>, root: Query<Entity, With<ViewRoot>>, lefts: Query<(&LeftArm, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>, made: Query<(), With<LeftHand>>) {
    let (Ok(root), Some((left, hand, sleeve)), true) = (root.single(), lefts.iter().find(|l| l.0.kind == HandKind::Ak74m && !l.0.fist), made.is_empty()) else { return };
    let right = Mesh3d(server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("{ARMS}/aid_thin.glb"))));
    commands.entity(root).with_children(|r| {
        r.spawn((LeftHand, Transform::default(), Visibility::Hidden)).with_children(|l| {
            // The same hand that holds a magazine when it comes out of a rifle.
            l.spawn((hand.clone(), sleeve.clone(), Transform { translation: -(upright() * left.anchor), rotation: upright(), ..default() }, NotShadowCaster));
            l.spawn((Mag, Transform::default(), Visibility::Inherited));
            for n in 0..3 {
                l.spawn((Top(n), Transform::default(), Visibility::Hidden, NotShadowCaster));
            }
        });
        r.spawn((RightHand, Transform::default(), Visibility::Hidden)).with_child((right, sleeve.clone(), NotShadowCaster));
        r.spawn((Brought, Transform::default(), Visibility::Hidden, NotShadowCaster));
    });
}

fn follow(time: Res<Time>, mode: Res<UiMode>, hands: Res<Hands>, pressing: Res<Pressing>, inv: Res<Inventory>, mut s: ResMut<Showing>) {
    let on = busy(&hands, &pressing, *mode);
    let step = time.delta_secs() / 0.32;
    if let Some(w) = work(&hands, &pressing, &inv).filter(|_| on) {
        s.now = Some(w);
        // (After the gun's gone down.)
        if hands.busy > 0.6 {
            s.up = (s.up + step).min(1.0);
        }
    } else if s.now.is_some() {
        s.up -= step;
        if s.up <= 0.0 || *mode != UiMode::Play {
            (s.now, s.up) = (None, 0.0);
        }
    }
}

/// Puts a copy of the right magazine in the left hand.
#[allow(clippy::type_complexity)]
fn build(
    mut commands: Commands,
    mut s: ResMut<Showing>,
    holder: Query<Entity, With<Mag>>,
    parts: Query<(Entity, &Moving, &Mesh3d, MadeOf, &ChildOf)>,
    bodies: Query<(&Mesh3d, MadeOf, &Transform)>,
    (parents, children, names, vms): (Query<&ChildOf>, Query<&Children>, Query<&Name>, Query<&ViewModel>),
) {
    let (Some(w), Ok(holder)) = (s.now, holder.single()) else { return };
    if s.built == Some(w.mag) {
        return;
    }
    let Some(shape) = shape(w.mag) else { return };
    commands.entity(holder).despawn_children();
    let (about, by) = shape.long.unwrap_or((Vec3::ZERO, Vec3::ONE));
    let base = Transform::from_translation(about - about * by - shape.hold).with_scale(by);
    for (e, role, mesh, mat, up) in &parts {
        let named = || shape.node.is_empty() || names.get(up.parent()).is_ok_and(|n| n.as_str().starts_with(shape.node) && (w.mag != ItemId::PolymerMag || !n.as_str().contains("steel")));
        if role.0 != Role::Magazine || !parents.iter_ancestors(e).any(|a| vms.get(a).is_ok_and(|v| v.0 == shape.of)) || !named() {
            continue;
        }
        mat.put_on(&mut commands.spawn((mesh.clone(), base, NotShadowCaster, ChildOf(holder))));
        for (mesh, mat, t) in children.get(e).into_iter().flatten().filter_map(|c| bodies.get(*c).ok()) {
            mat.put_on(&mut commands.spawn((mesh.clone(), base * *t, NotShadowCaster, ChildOf(holder))));
        }
        s.built = Some(w.mag);
    }
}

fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The forearm's direction in the right hand's file, elbow to wrist, and here.
const REST: Vec3 = Vec3::new(-0.299, 0.418, -0.857);
const REACH: Vec3 = Vec3::new(-0.55, 0.32, -0.70);

/// Where things are: the left hand with the magazine, the right hand, and the round it holds next
/// to the magazine's lips (in the left hand's space). `c` is how far through one round you are.
/// The lips are towards you and the other hand comes in from low on the right, so nothing's ever
/// in front of the round going in. Far enough out that the nearer hand doesn't look twice the size.
fn pose(s: &Shape, c: f32, long: f32, up: f32) -> (Transform, Transform, Transform) {
    let away = 1.0 - ramp(up, 0.0, 1.0);
    // It gives a little under each round, and comes back up.
    let push = ramp(c, 0.50, 0.68) * (1.0 - ramp(c, 0.72, 0.95));
    let small = s.of.is_handgun();
    let left = Transform {
        translation: Vec3::new(-0.030, -0.052, if small { -0.30 } else { -0.35 }) + Vec3::new(-0.12, -0.32, 0.08) * away + Vec3::new(-0.001, -0.007, 0.002) * push,
        rotation: Quat::from_euler(EulerRot::YXZ, 0.40 - 0.02 * push, 0.72 + 0.05 * push, 0.30 + 0.03 * push),
        ..default()
    };
    // Up from the pouch, over the back of the lips, down against the spring and forward under them.
    let lie = Quat::from_rotation_x(-FRAC_PI_2);
    let seat = s.top - s.hold + Vec3::new(0.0, -0.0075, -0.003 - long * 0.5);
    let from = seat + Vec3::new(0.075, -0.045, 0.100);
    let over = seat + Vec3::new(0.002, 0.013, 0.026);
    let at = from.lerp(over, ramp(c, 0.0, 0.46)).lerp(seat, ramp(c, 0.50, 0.72));
    let round = Transform { translation: at, rotation: Quat::from_rotation_y(-0.35 * (1.0 - ramp(c, 0.15, 0.46))) * Quat::from_rotation_x(-0.22 * (1.0 - ramp(c, 0.48, 0.70))) * lie, ..default() };
    // The hand goes with it. Once it's in, the thumb lifts clear of the lips and goes for the next.
    let gone = ramp(c, 0.76, 1.0);
    let held = if c < 0.76 { at } else { seat.lerp(from, gone) + Vec3::Y * 0.030 * (gone * PI).sin() };
    // Thumb on the back of the case, fingers curled under it.
    let turn = Quat::from_axis_angle(REACH.normalize(), 0.25 - 0.10 * push) * Quat::from_rotation_arc(REST.normalize(), REACH.normalize());
    let on = left.transform_point(held + Vec3::new(0.0, 0.008, long * 0.5));
    let right = Transform { translation: on - turn * THUMB + Vec3::new(0.14, -0.30, 0.08) * away, rotation: turn, ..default() };
    (left, right, round)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    s: Res<Showing>,
    kit: Option<Res<crate::gunfeel::Kit>>,
    mut left: Query<(&mut Transform, &mut Visibility), (With<LeftHand>, Without<RightHand>, Without<Brought>, Without<Top>)>,
    mut right: Query<(&mut Transform, &mut Visibility), (With<RightHand>, Without<Brought>, Without<Top>)>,
    mut brought: Query<(Entity, &mut Transform, &mut Visibility), (With<Brought>, Without<Top>)>,
    mut tops: Query<(Entity, &Top, &mut Transform, &mut Visibility)>,
    mut dressed: Local<Option<ItemId>>,
) {
    let (Ok((mut lt, mut lv)), Ok((mut rt, mut rv)), Ok((be, mut bt, mut bv)), Some(kit)) = (left.single_mut(), right.single_mut(), brought.single_mut(), kit) else { return };
    let Some((w, shape)) = s.now.and_then(|w| shape(w.mag).map(|s| (w, s))) else {
        lv.set_if_neq(Visibility::Hidden);
        rv.set_if_neq(Visibility::Hidden);
        bv.set_if_neq(Visibility::Hidden);
        return;
    };
    let (mesh, mat, long) = kit.round(w.round);
    if *dressed != Some(w.round) {
        *dressed = Some(w.round);
        for e in tops.iter().map(|t| t.0).chain([be]) {
            commands.entity(e).insert((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
        }
    }
    let c = if w.out { 1.0 - w.along } else { w.along };
    let (l, r, round) = pose(&shape, c, long, s.up);
    (*lt, *rt, *bt) = (l, r, l * round);
    lv.set_if_neq(Visibility::Inherited);
    rv.set_if_neq(Visibility::Inherited);
    bv.set_if_neq(if c < 0.76 { Visibility::Inherited } else { Visibility::Hidden });
    // What's in it already sinks as the next goes on top.
    let on = ramp(c, 0.52, 0.74);
    let held = w.loaded + (c >= 0.76 && !w.out) as u16;
    for (_, n, mut t, mut v) in &mut tops {
        v.set_if_neq(if n.0 < held.min(3) { Visibility::Inherited } else { Visibility::Hidden });
        let sunk = n.0 as f32 + if c < 0.76 { on } else { 0.0 };
        let side = if (held - n.0.min(held)) % 2 == 0 { 0.0032 } else { -0.0032 };
        let at = shape.top - shape.hold + Vec3::new(side * (0.4 + 0.6 * sunk.min(1.0)), -0.0075 - 0.0088 * sunk, -0.003 - long * 0.5);
        *t = Transform::from_translation(at).with_rotation(Quat::from_rotation_x(-PI * 0.5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_magazine_can_be_held() {
        for g in crate::items::GUNS {
            let Some(m) = crate::mags::factory(g) else { continue };
            assert!(shape(m).is_some(), "{m:?}");
        }
        for m in [ItemId::PolymerMag, ItemId::Mag762x45, ItemId::Mag545x45, ItemId::VssMag20, ItemId::SlrMag30] {
            assert!(shape(m).is_some(), "{m:?}");
        }
    }

    /// Each round comes and goes without a jump, and the next starts where the last left off.
    #[test]
    fn rounds_go_in_smoothly() {
        let s = shape(ItemId::MagAkm).unwrap();
        for i in 0..200 {
            let (a, b) = (pose(&s, i as f32 / 200.0, 0.056, 1.0), pose(&s, (i + 1) as f32 / 200.0, 0.056, 1.0));
            assert!(a.0.translation.distance(b.0.translation) < 0.01 && a.1.translation.distance(b.1.translation) < 0.01, "{i}: {a:?} {b:?}");
            assert!(i > 150 || a.2.translation.distance(b.2.translation) < 0.01, "{i}");
        }
        assert!(pose(&s, 0.0, 0.056, 1.0).1.translation.distance(pose(&s, 1.0, 0.056, 1.0).1.translation) < 0.01);
    }
}
