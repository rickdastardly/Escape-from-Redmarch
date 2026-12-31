//! What moves on the gun in your hands: bolts and slides that cycle with each shot, the shotgun's
//! pump, and reloads where the left hand takes the magazine out and brings a new one.
//!
//! Each weapon has one mesh for both arms (tools/pose_hands.py). They don't touch, so once it's
//! loaded it's cut into a right arm that stays on the grip and a left one that moves about.
//! Parts that share a mesh with the rest of their gun are cut out the same way.

use crate::{
    arsenal::{PISTOL_GRIP, RIFLE_GRIP},
    guns::{Fitted, KitArms, PlayerGun, ViewArms},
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
    /// Barrels that tip down to be loaded.
    Break,
    Trigger,
}

/// A piece of the gun that moves, in the gun's own space.
#[derive(Component, Clone, Copy)]
pub struct Moving(pub Role);

/// The left arm of a view model: where its hand is when it's holding the gun.
#[derive(Component)]
pub struct LeftArm {
    pub kind: HandKind,
    pub anchor: Vec3,
    /// Which way the forearm runs back from the hand, as it's posed on this gun.
    pub forearm: Vec3,
    /// Closed round an upright grip, for when there's one fitted.
    pub fist: bool,
}

/// The right arm, and where its hand is on the grip.
#[derive(Component)]
pub struct RightArm {
    kind: HandKind,
    anchor: Vec3,
}

/// Where something small turns, in its own mesh.
#[derive(Component, Clone, Copy)]
pub struct Pivot(Vec3);

/// The shell between your fingers, or the clip.
#[derive(Component)]
pub struct HeldShell;

/// A round you can see on a rifle: the top three in its magazine, and last the one in its chamber.
#[derive(Component)]
pub struct SeenRound {
    kind: HandKind,
    n: usize,
    long: f32,
}

/// A scav's gun whose parts are still to be found, and for how many frames there's been nothing
/// new in it.
#[derive(Component, Default)]
pub struct Theirs(u8);

/// The same as `Moving`, on a scav's gun: limbs.rs says when.
#[derive(Component, Clone, Copy)]
pub struct TheirPart(pub Role);

/// A view model that has the rounds that go with it.
#[derive(Component)]
pub struct Stocked;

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
#[allow(clippy::type_complexity)]
pub fn pieces(mesh: &Mesh) -> Option<(Vec<u32>, Vec<u32>, Vec<(Vec3, Vec3)>, Vec<Vec3>)> {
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
pub fn only(mesh: &Mesh, idx: &[u32], of: &[u32], keep: impl Fn(u32) -> bool) -> Mesh {
    let mut m = mesh.clone();
    let kept = idx.chunks_exact(3).zip(of).filter(|(_, id)| keep(**id)).flat_map(|(t, _)| t.iter().copied()).collect();
    m.insert_indices(Indices::U32(kept));
    m
}

#[allow(clippy::type_complexity)]
fn split_arms(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    arms: Query<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>, &ChildOf, Option<&KitArms>), (With<ViewArms>, Without<Sorted>)>,
    vms: Query<&ViewModel>,
    // Many guns are held the same way: what each pair came apart into, the right one first.
    mut done: Local<HashMap<AssetId<Mesh>, ([Handle<Mesh>; 2], [Vec3; 3])>>,
) {
    for (e, mesh, mat, parent, kit) in &arms {
        let Some(m) = meshes.get(&mesh.0) else { continue };
        commands.entity(e).insert(Sorted);
        let Ok(kind) = vms.get(parent.parent()).map(|v| v.0) else { continue };
        let fist = kit == Some(&KitArms::Fist);
        let mut both = |[r, l]: [Handle<Mesh>; 2], [right_at, left, forearm]: [Vec3; 3]| {
            commands.entity(e).remove::<Mesh3d>().with_children(|p| {
                p.spawn((RightArm { kind, anchor: right_at }, Mesh3d(r), MeshMaterial3d(mat.0.clone()), Transform::default(), NotShadowCaster));
                p.spawn((LeftArm { kind, anchor: left, forearm, fist }, Mesh3d(l), MeshMaterial3d(mat.0.clone()), Transform::default(), NotShadowCaster));
            });
        };
        if let Some((halves, at)) = done.get(&mesh.0.id()) {
            both(halves.clone(), *at);
            continue;
        }
        let Some((of, idx, bounds, pos)) = pieces(m).filter(|p| p.2.len() == 2) else { continue };
        // The right arm comes first in the file.
        let right = of[idx.chunks_exact(3).position(|t| t.contains(&0)).unwrap_or(0)];
        let middle = |id: u32| {
            let front = bounds[id as usize].0.z;
            let hand: Vec<Vec3> = idx.chunks_exact(3).zip(&of).filter(|(_, i)| **i == id).map(|(t, _)| pos[t[0] as usize]).filter(|p| p.z < front + 0.12).collect();
            hand.iter().sum::<Vec3>() / hand.len().max(1) as f32
        };
        let (left, right_at) = (middle(1 - right), middle(right));
        let sleeve: Vec<Vec3> = idx.chunks_exact(3).zip(&of).filter(|(_, i)| **i != right).map(|(t, _)| pos[t[0] as usize]).filter(|p| (0.18..0.32).contains(&p.distance(left))).collect();
        let forearm = (sleeve.iter().sum::<Vec3>() / sleeve.len().max(1) as f32 - left).normalize_or(Vec3::Z);
        let (r, l) = (only(m, &idx, &of, |id| id == right), only(m, &idx, &of, |id| id != right));
        let (halves, at) = ([meshes.add(r), meshes.add(l)], [right_at, left, forearm]);
        both(halves.clone(), at);
        done.insert(mesh.0.id(), (halves, at));
    }
}

/// Whole parts, by the start of their name in the gun files.
const NAMED: [(&str, Role); 11] = [
    ("break/", Role::Break),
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

/// What a mesh comes apart into: its moving parts, and the rest. Everybody's AKM is one mesh, so
/// it's only cut up once.
type Pieces = HashMap<AssetId<Mesh>, Option<(Vec<(Handle<Mesh>, Role)>, Handle<Mesh>)>>;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn find_parts(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut guns: Query<(Entity, Option<&mut Theirs>), Or<(With<PlayerGun>, With<Theirs>)>>,
    children: Query<&Children>,
    drawn: Query<(&Mesh3d, crate::finish::MadeOf, &ChildOf), Without<Sorted>>,
    names: Query<&Name>,
    fitted: Query<&Fitted>,
    steel: Res<Steel>,
    mut cut: Local<Pieces>,
) {
    for (gun, mut theirs) in &mut guns {
        let scavs = theirs.is_some();
        let mark = |commands: &mut Commands, e: Entity, role: Role| {
            let mut e = commands.entity(e);
            if scavs { e.insert((Sorted, TheirPart(role))) } else { e.insert((Sorted, Moving(role))) };
        };
        let mut new = false;
        for e in children.iter_descendants(gun) {
            let Ok((mesh, mat, parent)) = drawn.get(e) else { continue };
            new = true;
            // A bigger magazine moves like the one it covers.
            if fitted.get(parent.parent()).is_ok_and(|f| matches!(f.0, ItemId::VssMag20)) {
                mark(&mut commands, e, Role::Magazine);
                continue;
            }
            let Ok(name) = names.get(parent.parent()).map(|n| n.as_str()) else { continue };
            if let Some((_, role)) = NAMED.iter().find(|(n, _)| name.starts_with(n)) {
                mark(&mut commands, e, *role);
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
            if name == "trigger" && !scavs {
                if let Some(b) = meshes.get(&mesh.0).and_then(pieces).and_then(|p| p.2.into_iter().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))) {
                    commands.entity(e).insert(Pivot(Vec3::new(0.0, b.1.y, (b.0.z + b.1.z) * 0.5)));
                    mark(&mut commands, e, Role::Trigger);
                    continue;
                }
            }
            if !CUT.iter().any(|c| name.starts_with(c.0)) {
                commands.entity(e).insert(Sorted);
                continue;
            }
            let id = mesh.0.id();
            if !cut.contains_key(&id) {
                let Some(m) = meshes.get(id) else { continue };
                let found = come_apart(m, name);
                cut.insert(id, found.map(|(parts, rest)| (parts.into_iter().map(|(m, r)| (meshes.add(m), r)).collect(), meshes.add(rest))));
            }
            commands.entity(e).insert(Sorted);
            let Some(Some((parts, rest))) = cut.get(&id) else { continue };
            commands.entity(e).insert(Mesh3d(rest.clone()));
            for (part, role) in parts {
                let part = commands.spawn((Mesh3d(part.clone()), MeshMaterial3d(mat.plain()), Transform::default(), ChildOf(parent.parent()))).id();
                if !scavs {
                    commands.entity(part).insert(NotShadowCaster);
                }
                mark(&mut commands, part, *role);
            }
        }
        // Once nothing more has turned up for a while, that's all of it.
        if let Some(t) = &mut theirs {
            t.0 = if new { 1 } else if t.0 > 0 { t.0 + 1 } else { 0 };
            if t.0 > 90 {
                commands.entity(gun).remove::<Theirs>();
            }
        }
    }
}

/// Cut the moving parts out of a mesh, if they're in it.
fn come_apart(m: &Mesh, name: &str) -> Option<(Vec<(Mesh, Role)>, Mesh)> {
    let (of, idx, bounds, _) = pieces(m)?;
    let near = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 0.002);
    let found: Vec<(u32, Role)> = CUT
        .iter()
        .filter(|c| name.starts_with(c.0))
        .filter_map(|(_, role, lo, hi)| bounds.iter().position(|b| near(b.0, *lo) && near(b.1, *hi)).map(|i| (i as u32, *role)))
        .collect();
    if found.is_empty() {
        return None;
    }
    let parts = found.iter().map(|(id, role)| (only(m, &idx, &of, |i| i == *id), *role)).collect();
    Some((parts, only(m, &idx, &of, |i| found.iter().all(|f| f.0 != i))))
}

/// How the action is worked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    /// The right hand, off its grip, by a handle on that side.
    Right,
    /// The left hand, by a handle on the left.
    Left,
    /// The left hand, over the top of a slide.
    Over,
}

/// How a gun is worked. Positions are next to its grip.
pub struct Works {
    /// Where the left hand holds the magazine (or the shotgun's loading port).
    pub hold: Vec3,
    /// The front lip a rifle magazine rocks about; pistols' go straight down their grip.
    pub lip: Option<Vec3>,
    /// Which way the magazine leaves.
    pub out: Vec3,
    /// The middle of the magazine's lips, just behind the rounds: where you look to see them.
    pub top: Vec3,
    /// Where the left hand goes to work the action (unless the right does), and how far that runs back.
    pub bolt: Vec3,
    pub travel: f32,
    /// Which hand works it: the handle of most rifles is on the right.
    pub by: By,
    /// The back of a round in the chamber.
    pub breech: Vec3,
    /// How much the magazine has to be rocked in: some go straight up.
    pub rocks: f32,
    /// How far round to the left the magazine is, about the line of the barrel, and what it turns about.
    pub side: Option<(f32, Vec3)>,
    /// How far from where a Kalashnikov's is its handle is, for a right hand going to it.
    pub knob: Vec3,
    /// How high the line is that a bolt turns about, and how far below that its handle's lowered.
    pub about: f32,
    pub low: Vec3,
}

impl Works {
    /// How the left hand is turned on the bolt handle.
    fn on_bolt(&self) -> Quat {
        if self.by == By::Left { sideways() } else { overhand() }
    }

    fn pistol(&self) -> bool {
        self.lip.is_none()
    }

    /// How it's turned on the magazine.
    fn on_mag(&self) -> Quat {
        if self.pistol() { Quat::from_rotation_x(0.35) } else { upright() }
    }
}

/// Where a gun's magazine is, or the way in to it.
pub fn spot(gun: ItemId, mag: bool) -> Vec3 {
    works(HandKind::from_item(gun)).map_or(Vec3::ZERO, |w| if mag { w.hold } else { w.top - Vec3::Y * 0.015 })
}

fn works(kind: HandKind) -> Option<Works> {
    if let Some(g) = crate::armoury::of(kind) {
        return Some(g.works());
    }
    let rifle = Works { hold: Vec3::new(0.0, -0.10, -0.185), lip: Some(Vec3::new(0.0, 0.004, -0.168)), out: Vec3::new(-0.03, -0.30, 0.30), top: Vec3::new(0.0, 0.026, -0.104), bolt: Vec3::new(0.0, 0.075, -0.115), travel: 0.075, by: By::Right, breech: Vec3::new(0.0, 0.050, -0.145), rocks: 1.0, side: None, knob: Vec3::ZERO, about: 0.0, low: Vec3::ZERO };
    let pistol = Works { by: By::Over, hold: Vec3::new(0.0, -0.12, 0.03), lip: None, out: Vec3::new(-0.03, -0.30, 0.22), top: Vec3::new(0.0, -0.020, 0.008), bolt: Vec3::new(0.0, 0.050, 0.002), travel: 0.027, breech: Vec3::ZERO, rocks: 1.0, side: None, knob: Vec3::ZERO, about: 0.0, low: Vec3::ZERO };
    Some(match kind {
        HandKind::Rifle => rifle,
        // (Their magazines are wider or slimmer than the rifle's, but come out the same way.)
        HandKind::Rpk74 | HandKind::Saiga12 => Works { top: Vec3::new(0.0, 0.031, -0.101), hold: Vec3::new(0.0, -0.11, -0.20), ..rifle },
        HandKind::Vityaz => Works { top: Vec3::new(0.0, 0.031, -0.120), hold: Vec3::new(0.0, -0.11, -0.165), ..rifle },
        // (The magazine is behind the trigger, and the hand goes over the top to a handle on the right.)
        HandKind::L85 => Works { hold: Vec3::new(0.0, -0.075, 0.105), lip: Some(Vec3::new(0.0, 0.015, 0.094)), out: Vec3::new(-0.05, -0.30, 0.22), top: Vec3::new(0.0, 0.022, 0.151), bolt: Vec3::new(0.030, 0.072, 0.156), travel: 0.075, by: By::Over, breech: Vec3::new(0.0, 0.042, 0.075), rocks: 0.25, ..rifle },
        HandKind::Ak74m => Works { top: Vec3::new(0.0, 0.031, -0.101), ..rifle },
        HandKind::Aks74u => Works { travel: 0.065, lip: Some(Vec3::new(0.0, -0.012, -0.175)), top: Vec3::new(0.0, 0.002, -0.108), ..rifle },
        HandKind::Vss => Works { hold: Vec3::new(0.0, -0.055, -0.15), lip: Some(Vec3::new(0.0, 0.0, -0.171)), top: Vec3::new(0.0, 0.016, -0.108), bolt: Vec3::new(0.0, 0.055, -0.15), travel: 0.07, ..rifle },
        HandKind::Pistol | HandKind::Makarov | HandKind::Stechkin => pistol,
        HandKind::Mr133 => Works { hold: Vec3::new(0.0, -0.055, -0.15), lip: None, out: Vec3::new(-0.05, -0.30, 0.28), top: Vec3::ZERO, bolt: Vec3::ZERO, travel: 0.085, by: By::Right, breech: Vec3::ZERO, rocks: 1.0, side: None, knob: Vec3::ZERO, about: 0.0, low: Vec3::ZERO },
        HandKind::Slr => Works { hold: Vec3::new(0.0, -0.075, -0.154), lip: Some(Vec3::new(0.0, 0.010, -0.193)), top: Vec3::new(0.0, 0.028, -0.114), bolt: Vec3::new(-0.045, 0.040, -0.200), travel: 0.085, by: By::Left, ..rifle },
        _ => return None,
    })
}

/// What your hands are doing to the gun.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Doing {
    #[default]
    Nothing,
    /// Changing the magazine: with the gun empty (`dry`), and letting the old one drop (`fast`).
    Swap { dry: bool, fast: bool },
    /// Feeding a tube this many shells.
    Shells(f32),
    /// The magazine out, up where you can see into it, and back.
    Look,
    /// The bolt drawn back far enough to see what's in the chamber.
    Chamber,
    /// The gun's own magazine out to have rounds pressed into it, and back in afterwards.
    Out,
    Seat,
    /// Working the action to throw out a bad round.
    Rack,
    /// The same, once.
    Cycle,
    /// The magazine out, the action worked, and the magazine back.
    Strip,
    /// Wrenching at a bolt that won't come, until it does.
    Wrench,
}

/// What's being done at this moment, and how far through it is, from 0 to 1.
pub fn doing(h: &Hands) -> (Doing, f32) {
    let part = |left: f32| (1.0 - left / h.reload_total.max(0.01)).clamp(0.0, 1.0);
    if let Some(t) = h.reload {
        (if h.kind.loose() { Doing::Shells(h.shells) } else { Doing::Swap { dry: h.dry, fast: h.fast } }, part(t))
    } else if let Some(th) = h.thumb {
        (Doing::Out, (th.t / crate::weapons::THUMB_OUT).min(1.0))
    } else if let Some(t) = h.seat {
        (Doing::Seat, part(t))
    } else if let Some(t) = h.check {
        (Doing::Look, part(t))
    } else if let Some(t) = h.chamber {
        (Doing::Chamber, part(t))
    } else if let Some(t) = h.clear {
        (h.fault.cure(), part(t))
    } else {
        (Doing::Nothing, 0.0)
    }
}

/// Where everything is at one moment, next to the gun's grip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The left hand: how far it is from its place on the gun to the spot it's working at, and
    /// what else is added to that.
    pub reach: f32,
    pub at: Vec3,
    pub turn: Quat,
    /// The right hand: how far from its place on the grip, and how it's turned there.
    pub right: Vec3,
    pub right_turn: Quat,
    /// The magazine, and whether there is one to see.
    pub mag: Transform,
    pub mag_there: bool,
    /// Bolt, slide or pump: 0 forward, 1 right back.
    pub back: f32,
    /// How far a bolt that turns is turned up.
    pub twist: f32,
    /// How far barrels that tip are tipped, 0 to 1.
    pub open: f32,
    pub shell: bool,
    /// How the gun itself is brought up and tipped over so you can see what you're at: moved, and
    /// turned about X, Y and Z.
    pub lift: Vec3,
    pub tip: Vec3,
}

impl Pose {
    fn still(hold: Vec3) -> Self {
        Self { reach: 0.0, at: hold, turn: Quat::IDENTITY, right: Vec3::ZERO, right_turn: Quat::IDENTITY, mag: Transform::IDENTITY, mag_there: true, back: 0.0, twist: 0.0, open: 0.0, shell: false, lift: Vec3::ZERO, tip: Vec3::ZERO }
    }

    /// Swing the magazine, and the hand on it, round to the side it goes in.
    fn swing(&mut self, w: &Works) {
        let Some((by, about)) = w.side else { return };
        let r = Quat::from_rotation_z(by);
        let s = Transform::from_translation(about - r * about).with_rotation(r);
        self.at = s.transform_point(self.at) + Vec3::NEG_Y * 0.008;
        // It's held from underneath, palm up, with the forearm coming in low from the left. (Turned
        // round with the magazine, your elbow would be over the gun.)
        let under = Quat::from_rotation_y(-0.95) * Quat::from_rotation_x(0.12);
        self.turn = r * self.turn * w.on_mag().inverse() * r.inverse() * under;
        self.mag = s * self.mag * Transform::from_translation(about - r.inverse() * about).with_rotation(r.inverse());
    }

    /// A hand on the bolt, `on` of the way there from where it was, with the bolt `back` metres.
    /// `off` is how far it has flown on after letting go.
    fn work_bolt(&mut self, w: &Works, on: f32, back: f32, off: f32) {
        if w.by == By::Right {
            // Out round the side of the receiver, and hooked over the handle.
            let to = Vec3::new(0.036, 0.066, -0.105) + w.knob + Vec3::new(0.012, -0.010, 0.040) * off + Vec3::Z * back;
            self.right = to * on + Vec3::new(0.030, -0.005, 0.0) * (on * PI).sin();
            self.right_turn = Quat::IDENTITY.slerp(Quat::from_euler(EulerRot::XYZ, -0.40, 0.15, -0.80), on);
        } else {
            let on_it = if w.pistol() { Vec3::new(0.0, 0.0, 0.035) } else { Vec3::NEG_Y * 0.02 };
            let to = w.bolt + on_it + Vec3::new(0.0, 0.03 * off, (back + 0.04 * off) * 1.15);
            self.at = self.at.lerp(to, on);
            self.turn = self.turn.slerp(w.on_bolt(), on);
        }
    }

    /// The gun's own part in it.
    pub fn held(&self, t: &mut Transform) {
        t.translation += self.lift;
        t.rotation *= Quat::from_euler(EulerRot::XYZ, self.tip.x, self.tip.y, self.tip.z);
    }
}

/// 0 before `a`, 1 after `b`, easing in between.
pub fn ramp(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A way through places at given times. It runs on through each of them, except where it rests or
/// turns back, and never swings past one.
fn path(u: f32, keys: &[(f32, Vec3)]) -> Vec3 {
    let last = keys.len() - 1;
    let i = keys[1..last].iter().take_while(|k| k.0 <= u).count();
    let slope = |i: usize| (keys[i + 1].1 - keys[i].1) / (keys[i + 1].0 - keys[i].0);
    let through = |i: usize| {
        if i == 0 || i == last {
            return Vec3::ZERO;
        }
        // The harmonic mean of the slopes either side, or nothing where they disagree.
        let (a, b) = (slope(i - 1), slope(i));
        let mean = |a: f32, b: f32| if a * b > 0.0 { 2.0 * a * b / (a + b) } else { 0.0 };
        Vec3::new(mean(a.x, b.x), mean(a.y, b.y), mean(a.z, b.z))
    };
    let ((t0, a), (t1, b)) = (keys[i], keys[i + 1]);
    let h = t1 - t0;
    let t = ((u - t0) / h).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + through(i) * h * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + through(i + 1) * h * (t3 - t2)
}

/// The hand turned to take hold of something upright instead of something level.
pub fn upright() -> Quat {
    Quat::from_rotation_x(0.55)
}

/// The hand over the top of a pistol, fingers down the far side of its slide.
fn overhand() -> Quat {
    Quat::from_euler(EulerRot::YXZ, -0.9, 0.4, -1.3)
}

/// The hand turned palm in, to hook a handle on the gun's left side. Your wrist does the turning:
/// the elbow stays low, or your sleeve would go right across your eyes.
pub fn sideways() -> Quat {
    let forearm = Vec3::new(-0.10, -0.27, 0.957).normalize();
    Quat::from_rotation_arc(forearm, Vec3::new(-0.27, -0.56, 0.78).normalize()) * Quat::from_axis_angle(forearm, -0.9)
}

/// How a gun is brought up and tipped over to get at the magazine.
fn tilt(w: &Works, shells: bool) -> (Vec3, Vec3) {
    if shells {
        (Vec3::new(-0.06, 0.12, -0.06), Vec3::new(0.40, 0.0, -0.80))
    } else if w.pistol() {
        (Vec3::new(-0.055, 0.035, 0.085), Vec3::new(0.50, -0.12, -0.78))
    } else if w.side.is_some() {
        // Rolled towards the hand that's coming, so the magazine hangs down to it.
        (Vec3::new(0.02, 0.055, -0.05), Vec3::new(0.14, -0.10, 0.30))
    } else {
        // (A magazine behind the trigger is tucked under your arm: the muzzle goes across as well.)
        let tip = if w.hold.z > 0.0 { Vec3::new(0.42, 0.25, -0.62) } else { Vec3::new(0.38, 0.0, -0.60) };
        (held_up(w.hold, tip, Vec3::new(-0.02, -0.11, -0.44)), tip)
    }
}

/// How far a long gun turned by `tip` has to be moved for a spot on it, next to its grip, to come up
/// to `to` in front of your eyes: so that what your hands are at is always in sight.
fn held_up(spot: Vec3, tip: Vec3, to: Vec3) -> Vec3 {
    let hip = crate::weapons::hip_pose(HandKind::Rifle);
    to - hip.translation - hip.rotation * Quat::from_euler(EulerRot::XYZ, tip.x, tip.y, tip.z) * (spot + RIFLE_GRIP)
}

/// And to get at the bolt: rolled the other way, if its handle is on the right.
fn to_bolt(w: &Works) -> (Vec3, Vec3) {
    if w.pistol() {
        (Vec3::new(-0.07, 0.055, -0.03), Vec3::new(0.22, 0.42, 0.18))
    } else if w.by == By::Left {
        (Vec3::new(-0.05, 0.06, -0.05), Vec3::new(0.24, -0.18, -0.30))
    } else {
        let tip = Vec3::new(0.22, -0.16, 0.42);
        if w.hold.z > 0.0 { (held_up(w.bolt, tip, Vec3::new(0.02, -0.20, -0.52)), tip) } else { (Vec3::new(-0.10, 0.06, -0.055), tip) }
    }
}

/// A magazine tipped by `rock` radians about its front lip and moved by `by`.
fn tipped(lip: Option<Vec3>, rock: f32, by: Vec3) -> Transform {
    let lip = lip.unwrap_or(Vec3::ZERO);
    let r = Quat::from_rotation_x(rock);
    Transform { translation: lip - r * lip + by, rotation: r, ..default() }
}

/// When the old magazine is out of sight, and when the new one comes into it.
const GONE: f32 = 0.38;
const COMES: f32 = 0.46;

/// Changing the magazine, `u` from 0 to 1 and on to 1.25 if the gun was empty and the bolt has to
/// be worked too. With `fast` the old one is let go of instead of being put away.
fn swap(w: &Works, u: f32, empty: bool, fast: bool) -> Pose {
    let mut p = Pose::still(w.hold);
    let end = if empty { 1.25 } else { 1.0 };
    let pistol = w.pistol();
    let v = |x: f32| Vec3::splat(x);
    let (lift, tip) = tilt(w, false);
    p.mag_there = !(GONE..COMES).contains(&u);
    if pistol {
        // It drops clear by itself while the hand fetches the next, which goes straight up the
        // grip and is driven home with the heel of the hand.
        let fall = (u - 0.10).max(0.0);
        let up = path(u, &[(COMES, w.out), (0.56, Vec3::new(-0.006, -0.105, 0.045)), (0.62, Vec3::new(0.0, -0.055, 0.012)), (0.67, Vec3::ZERO), (0.70, Vec3::ZERO)]);
        p.mag = Transform::from_translation(if u < 0.45 { Vec3::new(0.0, -1.0, 0.22) * fall * fall * 7.0 } else { up });
        p.at = p.mag.transform_point(w.hold);
        if u < 0.45 {
            // Off the grip and down to the pouch.
            p.at = w.hold + w.out * ramp(u, 0.06, 0.36);
        }
        p.turn = p.mag.rotation * w.on_mag();
        (p.lift, p.tip) = (
            path(u, &[(0.0, Vec3::ZERO), (0.12, lift), (0.45, lift - Vec3::Y * 0.012), (0.62, lift), (0.67, lift + Vec3::Y * 0.014), (0.74, lift), (end - 0.02, Vec3::ZERO)]),
            path(u, &[(0.0, Vec3::ZERO), (0.12, tip), (0.45, tip + Vec3::new(-0.05, 0.0, 0.10)), (0.62, tip), (0.67, tip + Vec3::X * 0.05), (0.74, tip), (end - 0.02, Vec3::ZERO)]),
        );
        if empty {
            // The slide has been locked back since the last round.
            p.back = 1.0 - ramp(u, 0.80, 0.83);
        }
    } else {
        // Out: the catch, a rock forward, and away. In: hooked on by its front lip, rocked back
        // until it catches, and a slap on the bottom to be sure.
        let rock = path(u, &[(0.13, v(0.0)), (0.17, v(0.08)), (0.215, v(0.40)), (GONE, v(0.55)), (COMES, v(0.62)), (0.60, v(0.40)), (0.635, v(0.36)), (0.69, v(0.0)), (0.72, v(0.0))]).x * w.rocks;
        let low = Vec3::new(-0.016, -0.115, 0.020);
        let by = if u < GONE + 0.04 {
            path(u, &[(0.18, Vec3::ZERO), (0.215, Vec3::new(0.0, -0.014, 0.004)), (0.275, low), (GONE, w.out), (GONE + 0.04, w.out)])
        } else {
            path(u, &[(GONE + 0.04, w.out), (COMES, w.out), (0.55, low), (0.60, Vec3::new(0.0, -0.010, 0.002)), (0.635, Vec3::ZERO), (0.70, Vec3::ZERO)])
        };
        p.mag = tipped(w.lip, rock, by);
        p.at = p.mag.transform_point(w.hold);
        p.turn = p.mag.rotation * w.on_mag();
        if fast && u < GONE + 0.06 {
            // Stripped out and flung down past your elbow, while the hand is off to the next.
            let t = (u - 0.215).max(0.0) * 1.6;
            p.mag.translation += if t > 0.0 { Vec3::new(-0.9 * t, -0.8 * t - 4.9 * t * t, 0.35 * t) + tipped(w.lip, rock, Vec3::ZERO).translation - tipped(w.lip, 0.40, Vec3::ZERO).translation - by } else { Vec3::ZERO };
            p.mag.rotation = Quat::from_euler(EulerRot::XYZ, -5.0 * t, 0.0, 3.0 * t) * p.mag.rotation;
            p.mag_there = u < 0.44;
        }
        let slap = path(u, &[(0.70, Vec3::ZERO), (0.735, Vec3::new(-0.004, -0.050, 0.006)), (0.765, Vec3::new(0.0, -0.008, 0.0)), (0.80, Vec3::new(0.0, -0.008, 0.0))]);
        p.at += slap;
        let on = |dx: f32, dy: f32, x: f32, z: f32| (lift + Vec3::new(dx, dy, 0.0), tip + Vec3::new(x, 0.0, z));
        let mut keys = vec![
            (0.0, (Vec3::ZERO, Vec3::ZERO)),
            (0.12, on(0.0, 0.0, 0.0, 0.0)),
            (0.215, on(0.004, -0.010, 0.05, -0.10)),
            (0.36, on(0.010, -0.018, -0.04, 0.06)),
            (0.50, on(0.004, -0.012, 0.0, 0.02)),
            (0.62, on(0.0, 0.004, 0.05, -0.05)),
            (0.69, on(0.0, 0.010, 0.0, 0.03)),
            (0.765, on(0.0, 0.016, 0.02, 0.0)),
        ];
        if empty {
            let (l, t) = to_bolt(w);
            // Across to the bolt, back, and let it fly.
            keys.extend([(0.90, (l, t)), (1.0, (l + Vec3::new(0.0, -0.006, 0.014), t + Vec3::new(0.05, 0.0, 0.04))), (1.06, (l, t)), (1.235, (Vec3::ZERO, Vec3::ZERO))]);
            let right = w.by == By::Right;
            let on = if right { ramp(u, 0.78, 0.90) * (1.0 - ramp(u, 1.04, 1.21)) } else { ramp(u, 0.77, 0.90) };
            p.back = ramp(u, 0.92, 1.0) * (1.0 - ramp(u, 1.02, 1.045));
            // The hand follows the handle back and flies off it.
            p.work_bolt(w, on, w.travel * ramp(u, 0.92, 1.0), ramp(u, 1.02, 1.08));
        } else {
            keys.push((0.985, (Vec3::ZERO, Vec3::ZERO)));
        }
        p.lift = path(u, &keys.iter().map(|k| (k.0, k.1.0)).collect::<Vec<_>>());
        p.tip = path(u, &keys.iter().map(|k| (k.0, k.1.1)).collect::<Vec<_>>());
    }
    p.swing(w);
    // The left hand goes home, before the right one leaves the grip or after its own work on the bolt.
    let home = if empty && w.by == By::Right { (0.775, 0.93) } else { (end - if empty && !pistol { 0.17 } else { 0.22 }, end - 0.02) };
    p.reach = ramp(u, 0.0, 0.13) * (1.0 - ramp(u, home.0, home.1));
    p
}

/// A moment in one of these movements, `at` from 0 to 1 through it: what's heard, and what it does
/// to the gun. (Metres a second right, up and back; radians a second rolled left and muzzle up.)
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub at: f32,
    pub sound: Option<(&'static str, f32)>,
    pub shove: Vec3,
    pub roll: f32,
    pub nose: f32,
}

/// The moments that make a noise or jolt the gun, in time with the movements above.
pub fn moments(gun: HandKind, doing: Doing) -> Vec<Moment> {
    let m = |at: f32, sound: &'static str, vol: f32, shove: [f32; 3], roll: f32, nose: f32| Moment { at, sound: (!sound.is_empty()).then_some((sound, vol)), shove: Vec3::from(shove), roll, nose };
    let pistol = gun.is_handgun();
    // The same, by how hard the bolt is worked.
    let back = |at: f32, k: f32| m(at, "bolt_back", 0.35 + 0.45 * k, [0.0, -0.05 * k, 0.26 * k], 0.5 * k, 0.12 * k);
    let home = |at: f32, k: f32| m(at, "bolt_home", 0.45 + 0.45 * k, [0.0, 0.02 * k, -0.30 * k], -0.5 * k, -0.22 * k);
    match doing {
        Doing::Nothing => vec![],
        Doing::Shells(n) => {
            // The shares of the time that `feed` uses.
            let (lead, each) = shares(gun, n);
            let mut c: Vec<Moment> = (0..n as usize).map(|i| m(lead + each * (i as f32 + 0.46), "press", 0.6, [0.0, 0.03, -0.10], 0.2, 0.04)).collect();
            if opened(gun) {
                c.insert(0, back(lead * 0.62, 0.8));
                c.push(home(1.0 - lead * 0.42, 0.9));
            }
            c
        }
        // (The same movements as a reload with an empty gun.)
        Doing::Strip => moments(gun, Doing::Swap { dry: true, fast: false }),
        Doing::Swap { dry, .. } if pistol => {
            let mut c = vec![m(0.07, "mag_out", 0.6, [0.0, 0.05, 0.0], -0.3, 0.05), m(0.66, "mag_in", 0.8, [0.0, 0.34, 0.02], 0.5, 0.30)];
            if dry {
                c.push(home(0.80, 1.0));
            }
            stretched(c, if dry { 1.25 } else { 1.0 })
        }
        Doing::Swap { dry, .. } => {
            let mut c = vec![
                m(0.15, "", 0.0, [0.0, -0.05, 0.0], 0.3, 0.0),
                m(0.19, "mag_out", 0.7, [-0.04, -0.20, 0.03], 0.9, -0.12),
                m(0.60, "", 0.0, [0.0, 0.10, -0.06], -0.3, 0.05),
                m(0.68, "mag_in", 0.9, [0.02, 0.24, 0.05], -1.0, 0.16),
                m(0.76, "press", 0.45, [0.0, 0.26, 0.0], 0.3, 0.10),
            ];
            if dry {
                c.extend([back(0.94, 1.0), home(1.02, 1.0)]);
            }
            stretched(c, if dry { 1.25 } else { 1.0 })
        }
        Doing::Look if gun.loose() => vec![back(0.3, 0.2), home(0.7, 0.2)],
        Doing::Look => vec![m(0.13, "mag_out", 0.5, [-0.03, -0.14, 0.02], 0.6, -0.08), m(0.45, "press", 0.35, [0.0; 3], 0.0, 0.0), m(0.86, "mag_in", 0.7, [0.02, 0.22, 0.03], -0.8, 0.12)],
        Doing::Out => vec![m(0.42, "mag_out", 0.5, [-0.03, -0.14, 0.02], 0.6, -0.08)],
        Doing::Seat => vec![m(0.42, "mag_in", 0.8, [0.02, 0.24, 0.05], -1.0, 0.16), m(0.57, "press", 0.45, [0.0, 0.22, 0.0], 0.3, 0.10)],
        Doing::Chamber => vec![back(0.32, 0.25), home(0.70, 0.35)],
        Doing::Rack => vec![back(0.28, 1.0), home(0.42, 1.0), back(0.56, 1.0), home(0.70, 1.0)],
        Doing::Cycle => vec![back(0.40, 1.0), home(0.56, 1.0)],
        Doing::Wrench => vec![back(0.28, 0.45), back(0.44, 0.6), back(0.64, 1.0), home(0.78, 1.0)],
    }
}

fn stretched(mut c: Vec<Moment>, end: f32) -> Vec<Moment> {
    c.iter_mut().for_each(|m| m.at /= end);
    c
}

/// How long getting ready to load one by one takes of the whole (and putting things back after it),
/// and how long each takes: the same shares as in `aim_and_fire`.
fn shares(kind: HandKind, n: f32) -> (f32, f32) {
    let g = crate::weapons::gun(kind);
    let whole = g.reload + g.per_shell * n;
    (g.reload * 0.5 / whole, g.per_shell / whole)
}

/// A gun that has to be open to be loaded: its bolt held back, or its barrels tipped.
fn opened(kind: HandKind) -> bool {
    kind.breaks() || kind.clip() > 1
}

/// Loading by hand: `n` shells, or clips of rounds, one after another.
fn feed(kind: HandKind, w: &Works, u: f32, n: f32) -> Pose {
    let mut p = Pose::still(w.hold);
    let (lead, each) = shares(kind, n);
    let tail = lead;
    let c = ((u - lead) / each).clamp(0.0, n - 0.001).fract();
    let c = if u < lead { 0.0 } else if u > 1.0 - tail { 1.0 } else { c };
    // Up from the pouch, in with the thumb, back down.
    let near = ramp(c, 0.0, 0.34) * (1.0 - ramp(c, 0.60, 1.0));
    let push = ramp(c, 0.36, 0.56) * (1.0 - ramp(c, 0.60, 0.75));
    let clip = kind.clip() > 1;
    let way = if clip { Vec3::new(0.0, -0.034, 0.0) } else if kind.breaks() { Vec3::new(0.0, -0.030, -0.045) } else { Vec3::new(0.0, 0.006, -0.05) };
    p.at = w.hold + w.out * (1.0 - near) + way * push;
    p.turn = if clip { Quat::from_euler(EulerRot::YXZ, -0.5, 0.75, -0.55) } else { Quat::from_rotation_x(0.45) };
    p.shell = u >= lead * 0.8 && u < 1.0 - tail && c < 0.54;
    p.reach = ramp(u, 0.0, lead) * (1.0 - ramp(u, 1.0 - tail, 1.0));
    let (lift, tip) = if clip {
        let tip = Vec3::new(0.30, 0.10, -0.34);
        (held_up(w.hold, tip, Vec3::new(-0.01, -0.115, -0.40)), tip)
    } else if kind.breaks() {
        let tip = Vec3::new(0.30, 0.16, -0.30);
        (held_up(w.hold, tip, Vec3::new(-0.01, -0.125, -0.42)), tip)
    } else {
        tilt(w, true)
    };
    let k = ramp(u, 0.0, 0.14_f32.max(lead * 0.6)) * (1.0 - ramp(u, 1.0 - 0.16_f32.max(tail * 0.6), 1.0));
    // Tipped a little further to each shell as it goes in.
    (p.lift, p.tip) = (lift * k - Vec3::Y * 0.008 * push, (tip + Vec3::Z * 0.05 * push) * k);
    if opened(kind) {
        let end = |x: f32| 1.0 - tail * x;
        p.back = ramp(u, lead * 0.42, lead * 0.75) * (1.0 - ramp(u, end(0.50), end(0.34)));
        if clip {
            // The right hand draws the bolt, goes back to its grip, and comes again to close it.
            p.twist = if kind.bolt() { ramp(u, lead * 0.28, lead * 0.42) * (1.0 - ramp(u, end(0.34), end(0.22))) } else { 0.0 };
            let on = ramp(u, 0.0, lead * 0.30) * (1.0 - ramp(u, lead * 0.80, lead * 1.15)) + ramp(u, end(1.0), end(0.62)) * (1.0 - ramp(u, end(0.22), 1.0));
            p.work_bolt(w, on, w.travel * p.back, 0.0);
            p.right += w.low * on * (1.0 - p.twist);
        }
    }
    p
}

/// Barrels that tip do what a bolt would.
fn hinged(kind: HandKind, mut p: Pose) -> Pose {
    if kind.breaks() {
        (p.open, p.back) = (p.back, 0.0);
    }
    p
}

/// Somebody else's reload, `u` from 0 to 1: they always run the gun dry first.
pub fn by_hand(kind: HandKind, u: f32) -> Option<Pose> {
    let w = works(kind)?;
    let n = if kind.breaks() { 2.0 } else if kind.clip() > 1 { 1.0 } else { 4.0 };
    Some(if kind.loose() { hinged(kind, feed(kind, &w, u, n)) } else { swap(&w, u * 1.25, true, false) })
}

/// Where a part of somebody else's gun is: during a reload (`by_hand`), or `since` their last shot.
pub fn their_part(kind: HandKind, role: Role, reload: Option<&Pose>, since: f32) -> Transform {
    let back = match reload {
        Some(p) => p.back,
        None if kind.pump() => pumped(since),
        None if kind.bolt() => drawn(since),
        None if kind.breaks() => 0.0,
        None => ramp(since, 0.0, 0.025) * (1.0 - ramp(since, 0.03, 0.08)),
    };
    match (role, reload) {
        (Role::Magazine, Some(p)) => magazine(kind, p),
        (Role::Magazine, None) => Transform::IDENTITY,
        (Role::Handle, None) | (Role::Trigger, _) => Transform::IDENTITY,
        (Role::Break, r) => tipped_open(r.map_or(0.0, |p| p.open)),
        _ => works(kind).map_or(Transform::IDENTITY, |w| bolt(kind, &w, back, 0.0)),
    }
}

/// Where a pose puts the magazine, in the space of the gun's own model. (The AKM kit's is its own,
/// which its lip has to be put into.)
fn magazine(kind: HandKind, p: &Pose) -> Transform {
    if !p.mag_there {
        Transform::from_xyz(0.0, -3.0, 0.0)
    } else if matches!(kind, HandKind::Rifle | HandKind::Pistol) {
        // (These two aren't measured from their grips.)
        let off = if kind == HandKind::Pistol { PISTOL_GRIP } else { RIFLE_GRIP - Vec3::Z * crate::guns::AK_NOTCH_Z };
        Transform { translation: off - p.mag.rotation * off + p.mag.translation, ..p.mag }
    } else {
        p.mag
    }
}

/// Where the magazine is held up for a look: in front of you, a little left and low, its lips tipped
/// towards your eyes. Handed back as it is next to the grip of a gun held at `gun`.
fn shown(w: &Works, gun: &Transform, grip: Vec3, turned: f32) -> Transform {
    let (at, r) = if w.pistol() { (Vec3::new(-0.045, -0.085, -0.27), Quat::from_euler(EulerRot::YXZ, 0.55 + turned, 0.62, 0.0)) } else { (Vec3::new(-0.055, -0.085, -0.33), Quat::from_euler(EulerRot::YXZ, 0.62 + turned, 0.60, 0.0)) };
    let back = gun.rotation.inverse();
    let rotation = back * r;
    Transform { translation: back * (at - gun.translation) - grip - rotation * w.top, rotation, ..default() }
}

/// Taking the magazine out for a look at the rounds in it, and putting it back. `hip` is where the
/// gun is held, and `grip` where its grip is on it.
fn look(w: &Works, u: f32, hip: Transform, grip: Vec3) -> Pose {
    let mut p = Pose::still(w.hold);
    let pistol = w.pistol();
    let (lift, tip) = tilt(w, false);
    // The gun sinks out of the way while you're looking.
    let k = ramp(u, 0.0, 0.12) * (1.0 - ramp(u, 0.88, 1.0));
    let aside = ramp(u, 0.20, 0.38) * (1.0 - ramp(u, 0.62, 0.78));
    p.lift = lift * k + Vec3::new(0.035, -0.055, 0.015) * aside;
    p.tip = (tip + Vec3::new(-0.10, -0.10, 0.18) * aside) * k;
    let mut gun = hip;
    p.held(&mut gun);
    // Out by the catch and clear of the well before it's brought up.
    let free = ramp(u, 0.10, 0.17) * (1.0 - ramp(u, 0.80, 0.86));
    let down = ramp(u, 0.15, 0.25) * (1.0 - ramp(u, 0.72, 0.82));
    let seat = tipped(w.lip, if pistol { 0.0 } else { 0.36 * free * w.rocks }, Vec3::new(-0.010, -0.115, if pistol { 0.045 } else { 0.012 }) * down);
    let up = shown(w, &gun, grip, 0.16 * (u * 9.0).sin());
    p.mag = Transform { translation: seat.translation.lerp(up.translation, aside), rotation: seat.rotation.slerp(up.rotation, aside), ..default() };
    p.at = p.mag.transform_point(if pistol { w.hold.lerp(Vec3::new(0.0, -0.085, 0.02), aside) } else { w.hold });
    p.turn = p.mag.rotation * if pistol { w.on_mag().slerp(Quat::from_euler(EulerRot::XYZ, 0.2, 0.3, 0.0), aside) } else { w.on_mag() };
    if aside < 0.5 {
        p.swing(w);
    }
    p.reach = ramp(u, 0.0, 0.11) * (1.0 - ramp(u, 0.89, 1.0));
    p
}

/// Drawing the bolt back a little way, to see whether there's a round in the chamber.
fn peek(w: &Works, u: f32, shells: bool) -> Pose {
    let mut p = Pose::still(w.hold);
    let (lift, tip) = to_bolt(w);
    let k = ramp(u, 0.0, 0.24) * (1.0 - ramp(u, 0.74, 1.0));
    // Leaning in for a look while it's open.
    let see = ramp(u, 0.30, 0.42) * (1.0 - ramp(u, 0.62, 0.72));
    p.lift = lift * k + Vec3::new(-0.02, 0.022, 0.03) * see;
    p.tip = tip * k + Vec3::new(0.0, -0.09, 0.13) * see;
    p.back = ramp(u, 0.28, 0.38) * (1.0 - ramp(u, 0.65, 0.71)) * if shells { 0.35 } else { 0.42 };
    if !shells {
        let on = ramp(u, 0.02, 0.24) * (1.0 - ramp(u, 0.74, 0.98));
        p.reach = if w.by == By::Right { 0.0 } else { on };
        p.work_bolt(w, if w.by == By::Right { on } else { 1.0 }, w.travel * p.back, 0.0);
    }
    p
}

/// Working the action by hand to clear a jam: twice, once, or wrenching at it, as `how` says. The
/// bolt starts from where the jam left it.
fn rack(w: &Works, u: f32, shells: bool, how: Doing, left: f32) -> Pose {
    let mut p = Pose::still(w.hold);
    let pull = |a: f32| ramp(u, a, a + 0.12) * (1.0 - ramp(u, a + 0.15, a + 0.19));
    let both = match how {
        Doing::Cycle => pull(0.38),
        // Two heaves that hardly shift it, and one that does.
        Doing::Wrench => 0.16 * pull(0.24) + 0.34 * pull(0.42) + pull(0.62),
        _ => pull(0.26) + pull(0.54),
    };
    let first = match how { Doing::Cycle => 0.42, Doing::Wrench => 0.68, _ => 0.30 };
    p.back = both.clamp(left * (1.0 - ramp(u, first, first + 0.1)), 1.0);
    let (lift, tip) = to_bolt(w);
    let k = ramp(u, 0.0, 0.20) * (1.0 - ramp(u, 0.78, 1.0));
    p.lift = lift * k + Vec3::new(0.0, -0.006, 0.016) * both;
    // (What the bolt won't give, the gun does.)
    let heave = if how == Doing::Wrench { pull(0.24) + pull(0.42) } else { 0.0 };
    p.lift += Vec3::new(0.0, -0.010, 0.030) * heave;
    p.tip = tip * k + Vec3::new(0.05, 0.0, 0.05) * both + Vec3::new(0.07, 0.02, 0.06) * heave;
    if !shells {
        let on = ramp(u, 0.0, 0.24) * (1.0 - ramp(u, 0.76, 1.0));
        p.reach = if w.by == By::Right { 0.0 } else { on };
        p.work_bolt(w, if w.by == By::Right { on } else { 1.0 }, w.travel * p.back, 0.0);
    }
    p
}

/// Your hands on `kind` at this moment, held from the hip at `hip`.
pub fn pose(h: &Hands, hip: Transform) -> Option<Pose> {
    let kind = h.kind;
    let w = works(kind)?;
    let shells = kind.pump() || kind.breaks();
    let grip = if kind.is_handgun() { PISTOL_GRIP } else { RIFLE_GRIP };
    Some(hinged(kind, match doing(h) {
        (Doing::Nothing, _) => Pose::still(w.hold),
        (Doing::Swap { dry, fast }, u) => swap(&w, u * if dry { 1.25 } else { 1.0 }, dry, fast),
        (Doing::Shells(n), u) => feed(kind, &w, u, n),
        // (There's no magazine to take out of these: you feel for the shells in the tube, or look in the top.)
        (Doing::Look, u) if kind.loose() => peek(&w, u, shells),
        (Doing::Look, u) => look(&w, u, hip, grip),
        (Doing::Chamber, u) => peek(&w, u, shells),
        (Doing::Out, u) => swap(&w, u * GONE, false, false),
        (Doing::Seat, u) => swap(&w, COMES + u * (1.0 - COMES), false, false),
        (Doing::Strip, u) => swap(&w, u * 1.25, true, false),
        (how @ (Doing::Rack | Doing::Cycle | Doing::Wrench), u) => rack(&w, u, shells, how, h.fault.open()),
    }))
}

/// The bolt of a bolt-action turns up before it comes back, and down again once it's home.
pub const LIFT: f32 = 1.13;

/// Your hand going round the bolt, by seconds since the shot.
fn bolted(p: &mut Pose, w: &Works, t: f32) {
    let on = ramp(t, 0.16, 0.36) * (1.0 - ramp(t, 0.98, 1.18));
    p.twist = ramp(t, 0.34, 0.46) * (1.0 - ramp(t, 0.86, 0.97));
    p.back = drawn(t);
    // It starts down by the trigger, and comes up with the knob.
    p.work_bolt(w, on, w.travel * p.back, 0.0);
    p.right += w.low * on * (1.0 - p.twist);
    // The rifle rolls a little to meet it, and rocks with each half.
    p.lift = Vec3::new(-0.012, -0.010, 0.012) * on + Vec3::Z * 0.010 * p.back;
    p.tip = Vec3::new(0.02, -0.02, 0.13) * on + Vec3::new(0.035, 0.0, 0.03) * p.back;
}

/// How far back that bolt is.
fn drawn(t: f32) -> f32 {
    ramp(t, 0.45, 0.60) * (1.0 - ramp(t, 0.68, 0.87))
}

/// Where a bolt is, `back` of the way.
fn bolt(kind: HandKind, w: &Works, back: f32, twist: f32) -> Transform {
    let run = Vec3::Z * w.travel * back;
    if !kind.bolt() {
        return Transform::from_translation(run);
    }
    let about = Vec3::Y * w.about;
    let r = Quat::from_rotation_z(LIFT * twist.max(ramp(back, 0.0, 0.08)));
    Transform::from_translation(about - r * about + run).with_rotation(r)
}

/// Barrels tipped `open` of the way.
fn tipped_open(open: f32) -> Transform {
    let (about, by) = crate::armoury::HINGE;
    let r = Quat::from_rotation_x(by * open);
    Transform { translation: about - r * about, rotation: r, ..default() }
}

/// How far back the pump is, by seconds since the shot.
fn pumped(t: f32) -> f32 {
    ramp(t, 0.24, 0.38) * (1.0 - ramp(t, 0.44, 0.60))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn animate(
    mut commands: Commands,
    hands: Res<Hands>,
    inv: Res<crate::items::Inventory>,
    players: Query<&Player>,
    mut arms: Query<(&LeftArm, &mut Transform), (Without<Moving>, Without<HeldShell>)>,
    mut rights: Query<(&RightArm, &mut Transform), (Without<LeftArm>, Without<Moving>, Without<HeldShell>)>,
    mut parts: Query<(&Moving, &mut Transform, Option<&Pivot>), (Without<LeftArm>, Without<HeldShell>)>,
    mut shells: Query<(&mut Transform, &mut Visibility), With<HeldShell>>,
    mut rounds: Query<(&SeenRound, &mut Transform, &mut Visibility), (Without<LeftArm>, Without<RightArm>, Without<HeldShell>, Without<Moving>)>,
    vms: Query<(Entity, &ViewModel), Without<Stocked>>,
    kit: Option<Res<crate::gunfeel::Kit>>,
) {
    let kind = hands.kind;
    let Some(w) = works(kind) else { return };
    if let Some(kit) = kit {
        for (vm, v) in &vms {
            commands.entity(vm).insert(Stocked);
            let Some(id) = crate::items::GUNS.into_iter().find(|g| HandKind::from_item(*g) == v.0) else { continue };
            let Some(round) = id.rounds().first() else { continue };
            let (mesh, mat, long) = kit.round(*round);
            if v.0.clip() > 1 {
                // A clip of them, one on top of another.
                commands.spawn((HeldShell, Transform::default(), Visibility::Hidden, ChildOf(vm))).with_children(|c| {
                    for i in 0..v.0.clip().min(5) {
                        c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, 0.0, -0.0112 * i as f32), NotShadowCaster));
                    }
                });
            } else if v.0.loose() {
                commands.spawn((HeldShell, kit.shell(), Transform::default(), Visibility::Hidden, NotShadowCaster, ChildOf(vm)));
                continue;
            }
            if !v.0.is_handgun() {
                for n in 0..4 {
                    commands.spawn((SeenRound { kind: v.0, n, long }, Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, ChildOf(vm)));
                }
            }
        }
    }
    let grip = if kind.is_handgun() { PISTOL_GRIP } else { RIFLE_GRIP };
    let since = players.single().map_or(10.0, |p| p.since_shot);
    let loaded = inv.hand_item().map_or(1, |i| i.loaded);
    let (what, _) = doing(&hands);
    let busy = what != Doing::Nothing;
    let small = &hands.small;
    let Some(mut p) = pose(&hands, crate::weapons::hip_pose(kind)) else { return };
    if !busy && small.reach > 0.0 {
        (p.reach, p.at, p.turn) = (small.reach, small.at, small.turn);
    }
    // What firing does to it.
    if !busy {
        p.back = match kind {
            k if k.pump() => pumped(since),
            k if k.bolt() || k.breaks() => 0.0,
            _ => hands.kick.powi(3),
        };
    }
    if kind.bolt() && !busy {
        bolted(&mut p, &w, since);
    }
    if hands.jam && !busy {
        p.back = p.back.max(hands.fault.open());
    } else if kind.is_handgun() && loaded == 0 && !matches!(what, Doing::Swap { .. } | Doing::Rack | Doing::Cycle | Doing::Strip | Doing::Wrench) {
        // The slide stays back on an empty magazine.
        p.back = 1.0;
    }
    for (arm, mut t) in rights.iter_mut().filter(|(a, _)| a.kind == kind) {
        let turn = small.right_turn * p.right_turn;
        t.set_if_neq(Transform { translation: arm.anchor + p.right + small.right - turn * arm.anchor, rotation: turn, ..default() });
    }
    let run = Vec3::Z * w.travel * p.back;
    let rest = hands.fist.unwrap_or(crate::armoury::shift(kind));
    for (arm, mut t) in arms.iter_mut().filter(|(a, _)| a.kind == kind && a.fist == hands.fist.is_some()) {
        let slid = if kind.pump() { run * (1.0 - p.reach) } else { Vec3::ZERO };
        // It swings a little low on its way, clear of the gun.
        let dip = Vec3::new(-0.02, -0.05, 0.02) * (p.reach * PI).sin();
        let to = (arm.anchor + rest + slid).lerp(grip + p.at, p.reach) + dip;
        // Your other hand catches up with a gun on its way up, and takes hold as it levels.
        let to = to + Vec3::new(-0.07, -0.30, 0.17) * (1.0 - crate::terrain::smoothstep(0.30, 0.95, hands.raise));
        let to = to + small.left;
        let turn = small.left_turn * Quat::IDENTITY.slerp(p.turn, p.reach);
        t.set_if_neq(Transform { translation: to - turn * arm.anchor, rotation: turn, ..default() });
    }
    // Guns out of your hands have nothing going on, so every gun can share the pose.
    let pull = 1.0 - ramp(since, 0.03, 0.13);
    for (m, mut t, pivot) in &mut parts {
        let to = match m.0 {
            Role::Break => tipped_open(p.open),
            Role::Trigger => pivot.map_or(Transform::IDENTITY, |v| {
                let r = Quat::from_rotation_x(-0.30 * pull);
                Transform { translation: v.0 - r * v.0, rotation: r, ..default() }
            }),
            Role::Magazine => magazine(kind, &p),
            Role::Handle if !busy => Transform::IDENTITY,
            Role::Bolt | Role::Handle | Role::Slide | Role::Pump => bolt(kind, &w, p.back, p.twist),
        };
        t.set_if_neq(to);
    }
    // Rounds, lying forward, one either side by turns.
    let out = p.mag_there && p.mag != Transform::IDENTITY;
    let in_mag = loaded.saturating_sub(1) as usize;
    for (r, mut t, mut v) in &mut rounds {
        let there = r.kind == kind && if r.n == 3 { what == Doing::Chamber && loaded > 0 } else { out && r.n < in_mag };
        v.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        if !there {
            continue;
        }
        let lie = Quat::from_rotation_x(-PI * 0.5);
        *t = if r.n == 3 {
            // Drawn back with the bolt.
            Transform::from_translation(grip + w.breech + run - Vec3::Z * r.long * 0.5).with_rotation(lie)
        } else {
            let side = if (in_mag - r.n) % 2 == 0 { 0.0032 } else { -0.0032 };
            let at = w.top + Vec3::new(side, -0.0075 - 0.0088 * r.n as f32, -0.003 - r.long * 0.5);
            Transform::from_translation(grip + p.mag.transform_point(at)).with_rotation(p.mag.rotation * lie)
        };
    }
    for (mut t, mut v) in &mut shells {
        v.set_if_neq(if p.shell && kind.loose() { Visibility::Inherited } else { Visibility::Hidden });
        // Lying forward between the fingers, or held up over the way in.
        let (at, tip) = if kind.clip() > 1 { (Vec3::new(0.0, 0.004, -0.01), 0.0) } else if kind.breaks() { (Vec3::new(0.0, 0.010, -0.02), crate::armoury::HINGE.1) } else { (Vec3::new(0.0, 0.026, -0.02), 0.0) };
        *t = Transform::from_translation(grip + p.at + at).with_rotation(Quat::from_rotation_x(-PI * 0.5 + tip + 0.25 * (1.0 - p.reach)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The bolt, the magazine and the rest are found whether they've been given their worn finish
    /// first or not: which it is depends on the frame they loaded in.
    #[test]
    fn moving_parts_are_found_through_their_finish() {
        let mut w = World::new();
        w.insert_resource(Assets::<Mesh>::default());
        w.insert_resource(Steel(default()));
        for finished in [false, true] {
            for (name, role) in NAMED {
                let gun = w.spawn(PlayerGun).id();
                let node = w.spawn((Name::new(name), ChildOf(gun))).id();
                let piece = w.spawn((Mesh3d(default()), ChildOf(node))).id();
                let mut e = w.entity_mut(piece);
                if finished { e.insert(crate::finish::finished()) } else { e.insert(MeshMaterial3d::<StandardMaterial>(default())) };
                w.run_system_once(find_parts).unwrap();
                assert!(w.get::<Moving>(piece).is_some_and(|m| m.0 == role), "{name} never moves (finished: {finished})");
            }
        }
    }


    fn guns() -> Vec<HandKind> {
        crate::items::GUNS.into_iter().map(HandKind::from_item).collect()
    }

    /// Nothing jumps from one moment to the next, and everything ends where it began.
    #[test]
    fn reloads_run_smoothly_and_come_back() {
        for kind in guns() {
            let w = works(kind).unwrap();
            for empty in [false, true] {
                let end = if empty { 1.25 } else { 1.0 };
                let at = |i: i32| if kind.loose() { hinged(kind, feed(kind, &w, i as f32 / 1000.0, if kind.clip() > 1 { 2.0 } else { 4.0 })) } else { swap(&w, i as f32 / 1000.0 * end, empty, false) };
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
            let hip = crate::weapons::hip_pose(kind);
            for (name, last) in [("look", look(&w, 1.0, hip, RIFLE_GRIP)), ("rack", rack(&w, 1.0, false, Doing::Rack, 0.55)), ("cycle", rack(&w, 1.0, false, Doing::Cycle, 0.0)), ("wrench", rack(&w, 1.0, false, Doing::Wrench, 0.1)), ("peek", peek(&w, 1.0, false))] {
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
