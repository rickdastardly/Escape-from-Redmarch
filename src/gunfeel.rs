//! What a shot leaves behind: the spent case flying out of the gun, the smoke it throws out in
//! front, the mark where the bullet went in, the dust it knocks loose, and a curl of smoke at the
//! muzzle afterwards.

use crate::{
    WorldRng,
    fire::FireMaterial,
    grenade::{Puff, card},
    items::ItemId,
    physics::{ColKind, Colliders},
    player::Player,
    sky::DayClock,
    terrain::Terrain,
    weapons::{HandKind, Hands, Surface, ViewModel},
    world::WorldAssets,
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility},
    prelude::*,
};
use rand::{Rng, rngs::StdRng};
use std::{
    collections::{HashMap, VecDeque},
    f32::consts::{PI, TAU},
};

/// A bullet meeting something solid.
#[derive(Message, Clone, Copy)]
pub struct Struck {
    pub at: Vec3,
    pub dir: Vec3,
    pub normal: Vec3,
    pub surface: Surface,
    /// What it hit; `None` is the ground.
    pub kind: Option<ColKind>,
}

/// The player's gun throwing out an empty.
#[derive(Message, Clone, Copy)]
pub struct Ejected(pub ItemId);

const MOST_HOLES: usize = 90;
const MOST_CASES: usize = 45;
/// Marks further away than this would only be specks.
const HOLE_REACH: f32 = 45.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Mark {
    Stone,
    Wood,
    Metal,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Case {
    R762,
    R545,
    R556,
    P45,
    R303,
    R939,
    R51,
    P919,
    P918,
    P44,
    P46,
    P25,
    R3006,
    R792,
    R54,
    Shell,
}

const CASES: [Case; 16] = [Case::P44, Case::P46, Case::P25, Case::R3006, Case::R792, Case::R54, Case::R303, Case::R556, Case::P45, Case::R51, Case::R762, Case::R545, Case::R939, Case::P919, Case::P918, Case::Shell];

impl Case {
    fn of(round: ItemId) -> Self {
        match round {
            ItemId::Ammo762 | ItemId::Ammo762Ap => Case::R762,
            ItemId::Ammo545 | ItemId::Ammo545Ap => Case::R545,
            ItemId::Ammo556 | ItemId::Ammo556Ap | ItemId::Ammo556Hp => Case::R556,
            ItemId::Ammo45 | ItemId::Ammo45Ap => Case::P45,
            ItemId::Ammo303 => Case::R303,
            ItemId::Ammo9x39 => Case::R939,
            ItemId::Ammo762x51 | ItemId::Ammo762x51Ap => Case::R51,
            ItemId::Ammo12g | ItemId::Ammo12gSlug | ItemId::Ammo12gFlechette => Case::Shell,
            ItemId::Ammo44 => Case::P44,
            ItemId::Ammo46 => Case::P46,
            ItemId::Ammo762x25 => Case::P25,
            ItemId::Ammo3006 => Case::R3006,
            ItemId::Ammo792 => Case::R792,
            ItemId::Ammo54R | ItemId::Ammo54RAp => Case::R54,
            ItemId::Ammo9x18 => Case::P918,
            _ => Case::P919,
        }
    }

    /// Radius along its length, from the rim, in millimetres, and its colour from there on.
    fn profile(self) -> Vec<(f32, f32, Vec3)> {
        const BRASS: Vec3 = Vec3::new(0.62, 0.42, 0.16);
        // Lacquered steel, as the old eastern rounds were.
        const STEEL: Vec3 = Vec3::new(0.20, 0.19, 0.13);
        const RED: Vec3 = Vec3::new(0.42, 0.028, 0.02);
        let bottle = |r: f32, neck: f32, shoulder: f32, len: f32, c: Vec3| {
            vec![(0.0, r, c), (1.4, r, c), (1.5, r - 0.9, c), (2.6, r - 0.9, c), (3.6, r, c), (shoulder, r * 0.93, c), (shoulder + 2.6, neck, c), (len, neck, c)]
        };
        match self {
            Case::R762 => bottle(5.65, 4.3, 30.0, 38.7, STEEL),
            Case::R545 => bottle(5.0, 3.15, 32.0, 39.8, STEEL),
            Case::R51 => bottle(5.95, 4.3, 39.0, 51.2, BRASS),
            Case::R939 => bottle(5.65, 5.15, 30.0, 38.8, STEEL),
            Case::P919 => bottle(4.95, 4.8, 14.0, 19.1, BRASS),
            Case::R556 => bottle(4.8, 3.2, 36.5, 44.7, BRASS),
            Case::R303 => bottle(5.85, 4.3, 45.0, 56.4, BRASS),
            Case::P45 => bottle(6.05, 6.05, 17.0, 22.8, BRASS),
            Case::P918 => bottle(4.95, 4.95, 13.0, 18.1, BRASS),
            Case::P44 => bottle(6.5, 5.8, 26.0, 32.6, BRASS),
            Case::P46 => bottle(4.0, 2.6, 23.0, 30.5, BRASS),
            Case::P25 => bottle(4.95, 4.2, 18.0, 25.1, BRASS),
            Case::R3006 => bottle(6.0, 4.3, 49.0, 63.3, BRASS),
            Case::R792 => bottle(5.95, 4.5, 46.0, 57.0, BRASS),
            // (With a rim, which none of the others have.)
            Case::R54 => vec![(0.0, 7.2, STEEL), (1.5, 7.2, STEEL), (1.6, 6.2, STEEL), (39.0, 5.8, STEEL), (42.0, 4.3, STEEL), (53.7, 4.3, STEEL)],
            Case::Shell => vec![(0.0, 11.2, BRASS), (1.6, 11.2, BRASS), (1.7, 10.4, BRASS), (16.0, 10.4, BRASS), (16.05, 10.2, RED), (62.0, 10.2, RED), (65.0, 9.8, RED)],
        }
    }

    /// The rest of a round that hasn't been fired: the bullet, from the mouth of the case to its tip.
    fn bullet(self) -> Vec<(f32, f32, Vec3)> {
        const COPPER: Vec3 = Vec3::new(0.50, 0.24, 0.12);
        // How long the whole round is, and how much of the bullet runs straight before it narrows.
        let (whole, straight) = match self {
            Case::R762 => (56.0, 3.0),
            Case::R545 => (57.0, 2.0),
            Case::R51 => (71.0, 4.0),
            Case::R939 => (56.0, 4.0),
            Case::P919 => (29.6, 2.0),
            Case::R556 => (57.4, 2.2),
            Case::P45 => (32.0, 1.0),
            Case::R303 => (78.0, 2.4),
            Case::P918 => (25.0, 1.0),
            Case::P44 => (40.9, 2.0),
            Case::P46 => (38.5, 1.5),
            Case::P25 => (34.9, 1.5),
            Case::R3006 => (84.8, 4.0),
            Case::R792 => (82.0, 4.0),
            Case::R54 => (77.2, 4.0),
            Case::Shell => return vec![(65.2, 9.0, Vec3::new(0.42, 0.028, 0.02)), (65.0, 0.5, Vec3::new(0.36, 0.024, 0.018))],
        };
        let &(len, r, _) = self.profile().last().unwrap();
        let (r, from) = (r - 0.35, len + straight);
        let blunt = if matches!(self, Case::P919 | Case::P918 | Case::P25) { 0.0 } else { 0.25 };
        let mut v = vec![(len, r, COPPER), (from, r, COPPER)];
        for i in 1..=7 {
            let t = i as f32 / 7.0;
            // An arc, longer and finer for a rifle.
            let k = (1.0 - t * t).sqrt() * (1.0 - blunt) + (1.0 - t) * blunt;
            v.push((from + (whole - from) * t, (r * k).max(0.45), COPPER));
        }
        v.push((whole + 0.05, 0.01, COPPER));
        v
    }

    fn radius(self) -> f32 {
        self.profile()[0].1 * 0.001
    }

    /// A little tube with a dark inside, its length along Y, balanced about its middle; or, not
    /// yet fired, with its bullet in it.
    fn mesh(self, live: bool) -> Mesh {
        const N: usize = 12;
        let mut prof = self.profile();
        if live {
            prof.extend(self.bullet());
        }
        let len = prof.last().unwrap().0;
        let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
        let ring = |y: f32, r: f32, n: Vec2, c: Vec3, pos: &mut Vec<[f32; 3]>, nrm: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>| {
            for i in 0..=N {
                let (s, k) = (i as f32 / N as f32 * TAU).sin_cos();
                pos.push([k * r * 0.001, (y - len * 0.5) * 0.001, s * r * 0.001]);
                nrm.push([k * n.x, n.y, s * n.x]);
                col.push([c.x, c.y, c.z, 1.0]);
            }
        };
        let mut band = |a: (f32, f32), b: (f32, f32), c: Vec3| {
            // Facing away from the axis as it goes up from `a` to `b`.
            let n = Vec2::new(b.0 - a.0, a.1 - b.1).normalize_or(Vec2::X);
            let base = pos.len() as u32;
            ring(a.0, a.1, n, c, &mut pos, &mut nrm, &mut col);
            ring(b.0, b.1, n, c, &mut pos, &mut nrm, &mut col);
            for i in 0..N as u32 {
                let (p, q) = (base + i, base + i + N as u32 + 1);
                idx.extend_from_slice(&[p, q, p + 1, p + 1, q, q + 1]);
            }
        };
        let first = prof[0];
        // The base with its primer, the outside, the lip, and down inside.
        band((0.0, 0.001), (0.0, 2.6), first.2 * 1.25);
        band((0.0, 2.6), (0.0, first.1), first.2);
        for w in prof.windows(2) {
            band((w[0].0, w[0].1), (w[1].0, w[1].1), w[1].2);
        }
        if !live {
            let (_, r, c) = *prof.last().unwrap();
            band((len, r), (len, r - 0.6), c);
            band((len, r - 0.6), (len - 9.0, r - 0.7), c * 0.16);
            band((len - 9.0, r - 0.7), (len - 9.0, 0.001), c * 0.05);
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx))
    }
}

#[derive(Resource)]
pub struct Kit {
    quad: Handle<Mesh>,
    marks: HashMap<Mark, Handle<StandardMaterial>>,
    cases: HashMap<Case, Handle<Mesh>>,
    rounds: HashMap<Case, Handle<Mesh>>,
    metal: Handle<StandardMaterial>,
    plastic: Handle<StandardMaterial>,
}

impl Kit {
    /// A shotgun shell, the same as the empty one.
    pub fn shell(&self) -> impl Bundle + use<> {
        (Mesh3d(self.cases[&Case::Shell].clone()), MeshMaterial3d(self.plastic.clone()))
    }

    /// A round that hasn't been fired, along Y with its bullet up, and how long it is.
    pub fn round(&self, id: ItemId) -> (Handle<Mesh>, Handle<StandardMaterial>, f32) {
        let case = Case::of(id);
        let long = case.bullet().iter().map(|b| b.0).fold(0.0, f32::max) * 0.001;
        (self.rounds[&case].clone(), if case == Case::Shell { &self.plastic } else { &self.metal }.clone(), long)
    }
}

/// Holes and spent cases in the order they were made, so the oldest go first.
#[derive(Resource, Default)]
struct Litter {
    holes: VecDeque<Entity>,
    cases: VecDeque<Entity>,
}

/// A case in the air or lying about.
#[derive(Component)]
struct Empty {
    vel: Vec3,
    spin: Vec3,
    radius: f32,
    /// Seconds since it came to rest.
    lying: Option<f32>,
}

pub struct GunfeelPlugin;

impl Plugin for GunfeelPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Struck>()
            .add_message::<Ejected>()
            .init_resource::<Litter>()
            .add_systems(Startup, setup)
            .add_systems(Update, (strikes, eject, tumble, blasts, wisps).run_if(crate::in_play));
    }
}

/// How one kind of mark looks at a point (-1 to 1 each way): colour and cover.
fn mark_at(mark: Mark, x: f32, y: f32) -> [f32; 4] {
    let (r, a) = (x.hypot(y), y.atan2(x));
    let soft = |lo: f32, hi: f32, v: f32| {
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    // A ragged outline, made of a few slow waves so there's nothing gritty in it.
    let ragged = 0.5 * (a * 3.0 + 0.6).sin() + 0.3 * (a * 5.0 + 2.1).sin() + 0.2 * (a * 8.0 + 4.0).sin();
    let (hole, body, cover): (f32, [f32; 3], f32) = match mark {
        // A dark centre in a pale chipped dish.
        Mark::Stone => {
            let edge = 0.66 + 0.16 * ragged;
            let lit = 0.92 + 0.12 * y;
            (1.0 - soft(0.10, 0.30, r), [0.31 * lit, 0.29 * lit, 0.26 * lit], 0.9 * (1.0 - soft(edge - 0.26, edge, r)))
        }
        // Torn fibres along the grain (up the picture).
        Mark::Wood => {
            let rr = (x * 1.75).hypot(y * (1.15 + 0.2 * (x * 14.0).sin()));
            let edge = 0.74 + 0.12 * ragged;
            (1.0 - soft(0.16, 0.36, r), [0.36, 0.25, 0.15], 0.8 * (1.0 - soft(edge - 0.3, edge, rr)))
        }
        // A punched hole with a bright bent lip, in a ring of missing paint.
        Mark::Metal => {
            let lip = 1.0 - soft(0.44, 0.58, r);
            let c = 0.20 + 0.34 * lip;
            (1.0 - soft(0.26, 0.38, r), [c, c, c * 0.98], lip.max(0.42 * (1.0 - soft(0.6, 0.95, r + 0.08 * ragged))))
        }
    };
    let c = body.map(|v| v + (0.012 - v) * hole);
    [c[0], c[1], c[2], cover.max(hole)]
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    const SIZE: u32 = 64;
    let marks = [Mark::Stone, Mark::Wood, Mark::Metal]
        .into_iter()
        .map(|m| {
            let px = (0..SIZE * SIZE)
                .map(|i| {
                    let at = |v: u32| (v as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                    let [r, g, b, a] = mark_at(m, at(i % SIZE), at(i / SIZE));
                    let c = LinearRgba::rgb(r, g, b);
                    let c = Srgba::from(c);
                    [c.red, c.green, c.blue, a].map(|v| (v * 255.0).round() as u8)
                })
                .collect();
            let image = images.add(crate::procgen::image_with_mips(SIZE, px, true));
            let mat = StandardMaterial { base_color_texture: Some(image), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.1, ..default() };
            (m, mats.add(mat))
        })
        .collect();
    let case_mat = |metallic: f32, rough: f32| StandardMaterial { metallic, perceptual_roughness: rough, reflectance: 0.45, ..default() };
    commands.insert_resource(Kit {
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        marks,
        cases: CASES.into_iter().map(|c| (c, meshes.add(c.mesh(false)))).collect(),
        rounds: CASES.into_iter().map(|c| (c, meshes.add(c.mesh(true)))).collect(),
        metal: mats.add(case_mat(0.85, 0.42)),
        plastic: mats.add(case_mat(0.0, 0.5)),
    });
}

/// A hole where the bullet went in, and dust.
#[allow(clippy::too_many_arguments)]
fn strikes(
    mut commands: Commands,
    mut struck: MessageReader<Struck>,
    (kit, world, clock, time): (Res<Kit>, Res<WorldAssets>, Res<DayClock>, Res<Time>),
    mut fires: ResMut<Assets<FireMaterial>>,
    mut litter: ResMut<Litter>,
    mut rng: ResMut<WorldRng>,
    players: Query<&GlobalTransform, With<Player>>,
    placed: Query<&GlobalTransform>,
    unseen: Query<(), With<NotShadowCaster>>,
    mut caster: MeshRayCast,
    mut sparks: MessageWriter<crate::sparks::Sparks>,
) {
    let rng = &mut rng.0;
    let Ok(me) = players.single().map(|p| p.translation()) else { return };
    let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
    // A shotgun's pellets arrive together: a few are enough to work out.
    for s in struck.read().take(8) {
        let off = s.at.distance(me);
        if off > 90.0 {
            continue;
        }
        let throws = rng.random_range(4..9);
        let mut puff = |at: Vec3, vel: Vec3, slow: f32, colour: Vec4, size: (f32, f32), grow: f32, life: f32| {
            let mat = fires.add(FireMaterial::burst(5.0, rng.random_range(0.0..40.0), Vec2::ONE, (colour.truncate() * day).extend(colour.w), time.elapsed_secs_wrapped(), life).soften(0.12));
            card(&mut commands, &world, mat, at, Quat::IDENTITY, Puff { vel, slow, size, grow, age: 0.0, life });
        };
        if s.surface == Surface::Flesh {
            // A mist of it out of the front, and more out of the back.
            let red = Vec3::new(0.20, 0.022, 0.016);
            puff(s.at + s.normal * 0.05, s.normal * 0.9 + Vec3::Y * 0.2, 4.0, red.extend(0.55), (0.05, 0.30), 9.0, 0.45);
            puff(s.at + s.dir * 0.22, s.dir * 2.4, 4.5, red.extend(0.42), (0.06, 0.46), 7.0, 0.6);
            continue;
        }
        let (tint, thick, size): (Vec3, f32, f32) = match (s.kind, s.surface) {
            (None, _) => (Vec3::new(0.33, 0.27, 0.21), 0.45, 0.62),
            (_, Surface::Metal) => (Vec3::new(0.36, 0.35, 0.34), 0.22, 0.24),
            (_, Surface::Stone) => (Vec3::new(0.40, 0.38, 0.35), 0.42, 0.5),
            _ => (Vec3::new(0.50, 0.44, 0.36), 0.26, 0.3),
        };
        let out = (s.normal - s.dir * 0.35).normalize_or(s.normal);
        if s.surface == Surface::Metal {
            // Off steel they skid on the way the bullet was going, more than they come back.
            let on = (s.dir - 1.6 * s.dir.dot(s.normal) * s.normal).normalize_or(s.normal);
            sparks.write(crate::sparks::Sparks { at: s.at, out: on, n: throws });
        }
        // Grit thrown straight back out, and then the dust that hangs about where it was.
        let from = s.at + s.normal * 0.06 - Vec3::Y * 0.05;
        puff(from, out * 3.4 + Vec3::Y * 0.5, 6.0, (tint * 0.8).extend(f32::min(thick * 1.5, 0.8)), (0.05, size * 0.75), 10.0, 0.4);
        puff(from, out * 0.9 + Vec3::Y * 0.28, 2.6, tint.extend(thick * 0.85), (0.10, size * 1.7), 2.6, 1.9);
        // The mark itself, on what you can see rather than on the plainer shape bullets hit.
        let Some(kind) = s.kind else { continue };
        if off > HOLE_REACH {
            continue;
        }
        let ray = Ray3d::new(s.at - s.dir * 0.4, Dir3::new(s.dir).unwrap_or(Dir3::NEG_Z));
        let skip = |e: Entity| !unseen.contains(e);
        let settings = MeshRayCastSettings { visibility: RayCastVisibility::Any, filter: &skip, early_exit_test: &|_| true };
        let seen = caster.cast_ray(ray, &settings).first().filter(|(_, h)| h.distance < 0.9).map(|(e, h)| (*e, h.point, h.triangle.map_or(h.normal, |t| (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(h.normal))));
        let flat = matches!(kind, ColKind::Masonry | ColKind::Structure | ColKind::Rampart);
        let (on, at, n) = match seen {
            Some((e, p, n)) => (Some(e), p, if n.dot(s.dir) > 0.0 { -n } else { n }),
            None if flat => (None, s.at, s.normal),
            None => continue,
        };
        let (mark, size) = match kind {
            _ if s.surface == Surface::Metal => (Mark::Metal, 0.045),
            ColKind::Tree | ColKind::Structure | ColKind::Prop => (Mark::Wood, 0.07),
            _ => (Mark::Stone, 0.105),
        };
        // Wood tears along its grain, which here runs up or across; stone chips any way round.
        let up = if n.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
        let turn = if mark == Mark::Stone { rng.random_range(0.0..TAU) } else if kind == ColKind::Structure { PI * 0.5 } else { 0.0 };
        let pose = Transform::from_translation(at + n * 0.004).looking_to(-n, up) * Transform::from_rotation(Quat::from_rotation_z(turn)).with_scale(Vec3::splat(size * rng.random_range(0.85..1.2)));
        let mut e = commands.spawn((Mesh3d(kit.quad.clone()), MeshMaterial3d(kit.marks[&mark].clone()), NotShadowCaster));
        // It goes where the thing it's in goes: a door swings, a wall comes down.
        match on.and_then(|p| placed.get(p).ok().map(|g| (p, g))) {
            Some((parent, g)) => e.insert((GlobalTransform::from(pose).reparented_to(g), ChildOf(parent))),
            None => e.insert(pose),
        };
        litter.holes.push_back(e.id());
        while litter.holes.len() > MOST_HOLES {
            if let Some(old) = litter.holes.pop_front() {
                commands.entity(old).try_despawn();
            }
        }
    }
}

/// Where the ejection port is on each gun, in its view model, and which way it throws.
fn port(kind: HandKind) -> Option<(Vec3, Vec3)> {
    let model = crate::arsenal::model(kind);
    if let Some(g) = crate::armoury::of(kind) {
        let (at, way) = g.throws();
        return Some((model?.grip() + at, way));
    }
    Some(match kind {
        HandKind::Rifle => (crate::arsenal::RIFLE_GRIP + Vec3::new(0.02, 0.05, -0.10), Vec3::new(2.6, 1.1, -0.9)),
        // The old service pistol really does throw them out to the left.
        HandKind::Pistol => (crate::arsenal::PISTOL_GRIP + Vec3::new(-0.012, 0.045, -0.03), Vec3::new(-1.7, 1.6, 0.5)),
        HandKind::Makarov | HandKind::Stechkin => (model?.grip() + Vec3::new(0.01, 0.025, -0.025), Vec3::new(1.6, 1.7, 0.5)),
        HandKind::Mr133 => (model?.grip() + Vec3::new(0.022, model?.muzzle.y - 0.008, -0.12), Vec3::new(1.9, 0.7, 0.3)),
        HandKind::Vss => (model?.grip() + Vec3::new(0.02, model?.muzzle.y, -0.10), Vec3::new(2.2, 1.0, -0.4)),
        HandKind::Slr => (model?.grip() + Vec3::new(0.02, model?.muzzle.y + 0.012, -0.155), Vec3::new(2.9, 1.2, 0.5)),
        HandKind::L85 => (model?.grip() + Vec3::new(0.02, model?.muzzle.y, 0.11), Vec3::new(2.6, 1.2, -1.1)),
        HandKind::Ak74m | HandKind::Aks74u | HandKind::Rpk74 | HandKind::Saiga12 | HandKind::Vityaz => (model?.grip() + Vec3::new(0.02, model?.muzzle.y, -0.10), Vec3::new(2.7, 1.1, -1.0)),
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn eject(
    mut commands: Commands,
    time: Res<Time>,
    mut fired: MessageReader<Ejected>,
    (kit, hands): (Res<Kit>, Res<Hands>),
    vms: Query<(&ViewModel, &GlobalTransform)>,
    players: Query<&Player>,
    mut litter: ResMut<Litter>,
    mut rng: ResMut<WorldRng>,
    // The pump gun keeps its empty until you work the action.
    mut later: Local<Vec<(f32, ItemId)>>,
) {
    let rng = &mut rng.0;
    for f in fired.read() {
        later.push((if hands.kind.pump() { 0.38 } else if hands.kind.bolt() { 0.56 } else if hands.kind.breaks() { 0.5 } else { 0.0 }, f.0));
    }
    let dt = time.delta_secs();
    let ready: Vec<ItemId> = {
        later.iter_mut().for_each(|l| l.0 -= dt);
        let out = later.iter().filter(|l| l.0 <= 0.0).map(|l| l.1).collect();
        later.retain(|l| l.0 > 0.0);
        out
    };
    let Some((at, throw)) = port(hands.kind) else { return };
    let Some(g) = vms.iter().find(|(v, _)| v.0 == hands.kind).map(|(_, g)| *g) else { return };
    let drift = players.single().map_or(Vec3::ZERO, |p| p.vel);
    for round in ready {
        let case = Case::of(round);
        let wild = |rng: &mut StdRng, k: f32| Vec3::new(rng.random_range(-k..k), rng.random_range(-k..k), rng.random_range(-k..k));
        let vel = g.rotation() * (throw * rng.random_range(0.85..1.15) + wild(rng, 0.22)) + drift;
        // It leaves lying along the barrel.
        let turn = g.rotation() * Quat::from_rotation_x(-PI * 0.5) * Quat::from_euler(EulerRot::XYZ, rng.random_range(-0.3..0.3), 0.0, rng.random_range(-0.3..0.3));
        let spin = wild(rng, 14.0) + Vec3::Y * 16.0;
        let e = commands
            .spawn((
                Mesh3d(kit.cases[&case].clone()),
                MeshMaterial3d(if case == Case::Shell { kit.plastic.clone() } else { kit.metal.clone() }),
                Transform::from_translation(g.transform_point(at)).with_rotation(turn),
                NotShadowCaster,
                Empty { vel, spin, radius: case.radius(), lying: None },
            ))
            .id();
        litter.cases.push_back(e);
        while litter.cases.len() > MOST_CASES {
            if let Some(old) = litter.cases.pop_front() {
                commands.entity(old).try_despawn();
            }
        }
    }
}

/// One moment of a case's flight over a floor at `floor`: true once it has come to rest.
fn fly(e: &mut Empty, tr: &mut Transform, floor: f32, soft: bool, dt: f32) -> bool {
    e.vel.y -= 9.81 * dt;
    tr.translation += e.vel * dt;
    let w = e.spin.length();
    if w > 0.01 {
        tr.rotation = (Quat::from_axis_angle(e.spin / w, w * dt) * tr.rotation).normalize();
    }
    if tr.translation.y > floor + e.radius || e.vel.y > 0.0 {
        return false;
    }
    tr.translation.y = floor + e.radius;
    let (up, along) = if soft { (0.14, 0.3) } else { (0.36, 0.62) };
    e.vel = Vec3::new(e.vel.x * along, -e.vel.y * up, e.vel.z * along);
    e.spin *= -0.6;
    e.vel.y < 0.45
}

fn tumble(mut commands: Commands, time: Res<Time>, (terrain, colliders): (Res<Terrain>, Res<Colliders>), mut q: Query<(Entity, &mut Empty, &mut Transform)>) {
    let mut left = time.delta_secs().min(0.25);
    let whole = left;
    while left > 0.0 {
        let dt = left.min(0.012);
        left -= dt;
        for (_, mut e, mut tr) in &mut q {
            if e.lying.is_some() {
                continue;
            }
            let p = tr.translation;
            // Off a wall it drops with most of its speed gone.
            let step = e.vel * dt;
            if let Some(h) = colliders.raycast(p, step.normalize_or(Vec3::NEG_Y), step.length() + 0.01).filter(|h| h.normal.y < 0.5) {
                let v = e.vel;
                e.vel = (v - 2.0 * v.dot(h.normal) * h.normal) * 0.35;
            }
            let ground = terrain.height(p.x, p.z);
            let floor = colliders.floor_under(p, 0.0, 0.02);
            let on_grass = floor.is_none_or(|f| f <= ground);
            let y = floor.map_or(ground, |f| f.max(ground));
            if fly(&mut e, &mut tr, y, on_grass, dt) {
                e.lying = Some(0.0);
                // On its side, along whichever way it was pointing.
                let up = if on_grass { terrain.normal(p.x, p.z) } else { Vec3::Y };
                let axis = (tr.rotation * Vec3::Y).reject_from(up).normalize_or(up.any_orthonormal_vector());
                tr.rotation = Quat::from_mat3(&Mat3::from_cols(up.cross(axis).normalize(), axis, up.cross(axis).normalize().cross(axis)));
            }
        }
    }
    for (id, mut e, _) in &mut q {
        if let Some(t) = &mut e.lying {
            *t += whole;
            if *t > 40.0 {
                commands.entity(id).try_despawn();
            }
        }
    }
}

/// What comes out of the barrel after the bullet: a quick grey ball of it that's gone in a moment
/// and a thinner cloud that isn't, so you can see where someone's been firing from.
fn blasts(
    mut commands: Commands,
    mut shots: MessageReader<crate::weapons::Gunshot>,
    (world, clock, time, hands): (Res<WorldAssets>, Res<DayClock>, Res<Time>, Res<Hands>),
    mut fires: ResMut<Assets<FireMaterial>>,
    muzzles: Query<(&GlobalTransform, &ChildOf), With<crate::weapons::Muzzle>>,
    vms: Query<&ViewModel>,
    cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
) {
    let Ok(eye) = cam.single() else { return };
    let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
    for s in shots.read().filter(|s| s.gun.is_some()).take(6) {
        let yours = s.by_player;
        // Yours starts at the end of the barrel as you see it. Theirs, a little in front.
        let (at, ahead) = if yours {
            let Some(g) = muzzles.iter().find(|(_, c)| vms.get(c.parent()).is_ok_and(|v| v.0 == hands.kind)).map(|(g, _)| *g) else { continue };
            (g.translation(), *eye.forward())
        } else {
            if s.pos.distance(eye.translation()) > 110.0 {
                continue;
            }
            (s.pos, Vec3::ZERO)
        };
        let seed = (time.elapsed_secs() * 11.7 + s.pos.x) % 40.0;
        // (Right in front of your eye it has to be small and thin, or you'd see nothing else.)
        let (thick, size) = if yours { (0.16, 0.30) } else { (0.24, 0.52) };
        let grey = Vec3::splat(0.62) * day;
        for (vel, slow, thick, size, grow, life) in [(ahead * 2.6, 5.0, thick, (0.04, size * 0.7), 11.0, 0.28), (ahead * 0.9 + Vec3::Y * 0.22, 1.8, thick * 0.55, (0.06, size * 1.5), 2.4, if yours { 0.9 } else { 1.7 })] {
            let mat = fires.add(FireMaterial::burst(5.0, (seed + life * 9.0) % 40.0, Vec2::ONE, grey.extend(thick), time.elapsed_secs_wrapped(), life).soften(0.05));
            card(&mut commands, &world, mat, at + ahead * 0.05, Quat::IDENTITY, Puff { vel, slow, size, grow, age: 0.0, life });
        }
    }
}

/// Smoke curls off the muzzle after a burst.
fn wisps(
    mut commands: Commands,
    (world, clock, time, hands, inv): (Res<WorldAssets>, Res<DayClock>, Res<Time>, Res<Hands>, Res<crate::items::Inventory>),
    mut fires: ResMut<Assets<FireMaterial>>,
    players: Query<&Player>,
    muzzles: Query<(&GlobalTransform, &ChildOf), With<crate::weapons::Muzzle>>,
    vms: Query<&ViewModel>,
    // Rounds fired since the barrel was last quiet, and when the next curl is due.
    mut hot: Local<(f32, f32)>,
) {
    let Ok(p) = players.single() else { return };
    let dt = time.delta_secs();
    // A barrel that's really hot goes on smoking for as long as it stays that way.
    let heat = inv.hands.map_or(0.0, |uid| 13.0 * crate::faults::hot(hands.barrels.of(uid)));
    if p.since_shot < dt * 1.5 {
        hot.0 = (hot.0 + 1.0).min(14.0);
        hot.1 = 0.22;
        return;
    }
    hot.0 = (hot.0 - dt * 3.0).max(heat);
    hot.1 -= dt;
    if hot.0 < 1.5 || hot.1 > 0.0 {
        return;
    }
    hot.1 = 0.22;
    let Some(g) = muzzles.iter().find(|(_, c)| vms.get(c.parent()).is_ok_and(|v| v.0 == hands.kind)).map(|(g, _)| *g) else { return };
    let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
    let smoke = fires.add(FireMaterial::burst(5.0, time.elapsed_secs() * 7.3 % 40.0, Vec2::ONE, Vec4::new(day * 0.8, day * 0.8, day * 0.82, 0.05 + 0.018 * hot.0), time.elapsed_secs_wrapped(), 1.5).soften(0.05));
    card(&mut commands, &world, smoke, g.translation() - Vec3::Y * 0.02, Quat::IDENTITY, Puff { vel: Vec3::Y * 0.32 + g.forward() * 0.12, slow: 0.8, size: (0.03, 0.24), grow: 1.5, age: 0.0, life: 1.5 });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_are_the_right_size_and_the_right_way_out() {
        for (c, live) in CASES.into_iter().flat_map(|c| [(c, false), (c, true)]) {
            let m = c.mesh(live);
            let pos = m.try_attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            let Some(Indices::U32(idx)) = m.try_indices().ok() else { panic!() };
            let v = |i: u32| Vec3::from(pos[i as usize]);
            let vol: f32 = idx.chunks(3).map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2]))) / 6.0).sum();
            assert!(vol > 0.0, "{c:?} is inside out");
            let tall = pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max) * 2.0;
            assert!((0.018..0.086).contains(&tall), "{c:?} is {tall} m long");
        }
    }

    /// A system that borrows the same thing twice stops the game at start-up.
    #[test]
    fn systems_can_all_start() {
        fn starts<M>(system: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(system).initialize(&mut World::new());
        }
        starts(strikes);
        starts(eject);
        starts(tumble);
        starts(blasts);
        starts(wisps);
    }

    #[test]
    fn cases_settle_on_the_floor() {
        for soft in [false, true] {
            let mut e = Empty { vel: Vec3::new(2.0, 1.2, 0.0), spin: Vec3::splat(9.0), radius: 0.005, lying: None };
            let mut tr = Transform::from_xyz(0.0, 1.5, 0.0);
            let mut t = 0.0;
            while !fly(&mut e, &mut tr, 0.0, soft, 0.01) {
                t += 0.01;
                assert!(t < 4.0, "never lands");
            }
            assert!((tr.translation.y - 0.005).abs() < 1e-3);
            assert!((0.8..5.0).contains(&tr.translation.x), "went {} m", tr.translation.x);
        }
    }

    #[test]
    fn marks_fade_out_before_their_edges() {
        for m in [Mark::Stone, Mark::Wood, Mark::Metal] {
            for i in 0..64 {
                let a = i as f32 / 64.0 * TAU;
                let k = 1.0 / a.cos().abs().max(a.sin().abs());
                assert!(mark_at(m, a.cos() * k, a.sin() * k)[3] < 0.02, "{m:?} is cut off");
            }
            assert!(mark_at(m, 0.0, 0.0)[3] > 0.95);
        }
    }
}
