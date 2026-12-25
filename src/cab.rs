//! What tells one pickup from another: its paint, what's in the cab, what's bolted on outside, how
//! it goes and how much it holds. And the parts of the cab that move while you drive: the needles,
//! the compass and whatever hangs from the mirror.
//!
//! The shapes and pictures come from tools/build_cab.py, which prints the places used here.
use crate::{
    drive::{Driving, Tune, Truck, ahead},
    items::{Item, ItemId},
    spring::Spring,
    surface::SurfaceKit,
};
use bevy::{light::NotShadowCaster, math::Affine2, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// One kind of truck.
pub struct Make {
    pub name: &'static str,
    /// What its pictures are called: `vehicles/{fit,seat,paint}_<id>`.
    id: &'static str,
    /// The inside of the cab where it's painted. None is the red it came in.
    inside: Option<[f32; 3]>,
    leather: [f32; 3],
    hand: [f32; 3],
    lit: [f32; 3],
    hangs: &'static str,
    kit: &'static [&'static str],
    /// The back, and the roof if there's a rack on it, in squares.
    pub bed: (u8, u8),
    pub rack: Option<(u8, u8)>,
    pub tank: f32,
    pub tune: Tune,
    /// How much of a knock gets through to the engine.
    pub soft: f32,
    /// Brighter lamps than it came with.
    pub lamps: f32,
    /// A light underneath, for show.
    pub neon: bool,
}

const PLAIN: Tune = Tune { pull: 1.0, top: 24.0, rough: 1.0 };

pub static MAKES: [Make; 5] = [
    Make {
        name: "Ridgeback pickup",
        id: "pickup",
        inside: None,
        leather: [0.33, 0.17, 0.09],
        hand: [0.88, 0.22, 0.10],
        lit: [1.0, 0.66, 0.26],
        hangs: "dice",
        kit: &[],
        bed: (10, 7),
        rack: None,
        tank: 60.0,
        tune: PLAIN,
        soft: 1.0,
        lamps: 1.0,
        neon: false,
    },
    Make {
        name: "Haymaker farm truck",
        id: "farm",
        inside: Some([0.42, 0.37, 0.27]),
        leather: [0.50, 0.40, 0.27],
        hand: [0.62, 0.05, 0.03],
        lit: [1.0, 0.76, 0.36],
        hangs: "pine",
        kit: &["kit_boards"],
        bed: (10, 12),
        rack: None,
        tank: 70.0,
        tune: Tune { pull: 0.92, top: 21.5, rough: 0.85 },
        soft: 0.9,
        lamps: 1.0,
        neon: false,
    },
    Make {
        name: "Long Range overlander",
        id: "rover",
        inside: Some([0.105, 0.125, 0.075]),
        leather: [0.17, 0.19, 0.12],
        hand: [1.0, 0.30, 0.03],
        lit: [0.20, 1.0, 0.45],
        hangs: "tags",
        kit: &["kit_rack", "kit_bar"],
        bed: (10, 8),
        rack: Some((8, 5)),
        tank: 90.0,
        tune: Tune { pull: 1.05, top: 24.0, rough: 0.5 },
        soft: 0.75,
        lamps: 1.25,
        neon: false,
    },
    Make {
        name: "Red Tide war truck",
        id: "raider",
        inside: Some([0.028, 0.026, 0.028]),
        leather: [0.052, 0.05, 0.055],
        hand: [1.0, 0.85, 0.78],
        lit: [1.0, 0.035, 0.025],
        hangs: "rounds",
        kit: &["kit_plates", "kit_lamps"],
        bed: (10, 7),
        rack: None,
        tank: 60.0,
        tune: Tune { pull: 1.3, top: 29.0, rough: 0.8 },
        soft: 0.4,
        lamps: 1.6,
        neon: true,
    },
    Make {
        name: "Garrison patrol truck",
        id: "patrol",
        inside: Some([0.115, 0.13, 0.07]),
        leather: [0.23, 0.24, 0.17],
        hand: [0.87, 0.55, 0.05],
        lit: [0.55, 1.0, 0.15],
        hangs: "tags",
        kit: &["kit_canvas", "kit_bar"],
        bed: (10, 10),
        rack: None,
        tank: 80.0,
        tune: Tune { pull: 1.1, top: 25.0, rough: 0.7 },
        soft: 0.55,
        lamps: 1.25,
        neon: false,
    },
];

/// Places to put things besides the back: what it says, how big, and where you reach it from.
pub struct Hold {
    pub name: &'static str,
    pub label: &'static str,
    pub size: (u8, u8),
    pub at: Vec3,
    pub near: f32,
}

pub const GLOVEBOX: usize = 0;

impl Make {
    pub fn holds(&self) -> impl Iterator<Item = Hold> + use<> {
        [
            Hold { name: "Glovebox", label: "Open the glovebox", size: (5, 3), at: Vec3::new(1.02, 0.98, -0.80), near: 0.40 },
            Hold { name: "Behind the seats", label: "Look behind the seats", size: (8, 4), at: Vec3::new(1.02, 0.98, 0.05), near: 0.42 },
        ]
        .into_iter()
        .chain(self.rack.map(|size| Hold { name: "Roof rack", label: "Reach up to the roof rack", size, at: Vec3::new(1.0, 1.75, -0.35), near: 0.45 }))
    }

    /// What somebody left in the `n`th one.
    pub fn left_in(&self, n: usize, hold: usize) -> Vec<Item> {
        use ItemId::*;
        let of = |all: &[&[(ItemId, u16)]]| all[n % all.len()].iter().map(|(id, k)| Item::new(*id, *k)).collect();
        match hold {
            GLOVEBOX => of(&[&[(Bandage, 1), (Cash, 40)], &[(Painkillers, 1)], &[(Ammo9, 14), (Cash, 25)], &[(Bandage, 2)], &[(Cash, 110)], &[(Ammo9x18, 16), (Painkillers, 1)], &[]]),
            1 => of(&[&[(MetalParts, 2)], &[(Water, 1), (MetalParts, 1)], &[(FuelCan, 1)], &[(MetalParts, 3), (Bandage, 1)], &[(Water, 1)]]),
            _ => of(&[&[(FuelCan, 1), (Wood, 20)], &[(FuelCan, 1), (Water, 2)]]),
        }
    }
}

/// Everything one kind of truck is drawn with.
pub struct Look {
    pub paint: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    pub seat: Handle<StandardMaterial>,
    pub wheel: Handle<StandardMaterial>,
    fit: Handle<StandardMaterial>,
    hand: Handle<StandardMaterial>,
    meshes: Vec<(Moves, Handle<Mesh>)>,
    kit: Vec<Handle<Mesh>>,
}

/// What a part of the cab does.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Moves {
    No,
    Needle(Shows),
    Compass,
    Hangs,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shows {
    Speed,
    Revs,
    Fuel,
    Engine,
}

/// The dials, from `PLACES`: the middle, and how far across.
const DIALS: [(Shows, Vec3, f32); 4] = [
    (Shows::Speed, Vec3::new(-0.5795, 1.3675, -0.9394), 0.0786),
    (Shows::Revs, Vec3::new(-0.4105, 1.3675, -0.9394), 0.0786),
    (Shows::Fuel, Vec3::new(-0.7029, 1.3675, -0.9394), 0.0406),
    (Shows::Engine, Vec3::new(-0.2871, 1.3675, -0.9394), 0.0406),
];
const LEAN: f32 = -0.30;
const HANG: Vec3 = Vec3::new(0.0, 1.70, -0.985);
const KNOB: Vec3 = Vec3::new(0.0, 1.118, -0.782);
const COMPASS: Vec3 = Vec3::new(0.03, 1.452, -1.03);

/// The inside of a cab, hidden when nobody's near enough to see in.
#[derive(Component)]
pub struct Cab;
/// The light under a truck that has one.
#[derive(Component)]
pub struct Neon;

/// How the needles, the compass and the thing on the mirror are moving.
#[derive(Component, Default)]
struct Swing {
    needles: [f32; 4],
    turn: Spring<f32>,
    hang: Spring<Vec2>,
    vel: Vec2,
}

/// The pictures for each kind of truck, which light up at night.
#[derive(Resource)]
struct Lights([[Handle<StandardMaterial>; 2]; MAKES.len()]);

pub struct CabPlugin;

impl Plugin for CabPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (near, move_parts, light_up));
    }
}

pub fn looks(commands: &mut Commands, kit: &mut SurfaceKit, mats: &mut Assets<StandardMaterial>) -> Vec<Look> {
    let looks: Vec<Look> = MAKES
        .iter()
        .map(|m| {
            let mut paint = kit.scan("vehicles/pickup");
            if m.inside.is_some() {
                paint.base_color_texture = Some(kit.tiling(&format!("vehicles/paint_{}/albedo.ktx2", m.id), true));
            }
            let metal = match m.inside {
                None => kit.unworn(&crate::surface::SHEET_RED).unwrap_or(StandardMaterial { base_color: Color::srgb(0.30, 0.17, 0.13), perceptual_roughness: 0.8, ..default() }),
                Some([r, g, b]) => StandardMaterial { base_color: Color::linear_rgb(r, g, b), base_color_texture: None, metallic: 0.0, uv_transform: Affine2::from_scale(Vec2::splat(1.6)), metallic_roughness_texture: None, perceptual_roughness: 0.55, ..kit.scan("vehicles/cab") },
            };
            // (Eight diamonds to the picture, and they're six centimetres across.)
            let seat = StandardMaterial { uv_transform: Affine2::from_scale(Vec2::splat(2.0)), reflectance: 0.35, ..kit.scan(&format!("vehicles/seat_{}", m.id)) };
            let [r, g, b] = m.leather.map(|c| c * 0.35);
            let wheel = StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: 0.55, reflectance: 0.4, ..default() };
            let glow = kit.tiling(&format!("vehicles/fit_{}/glow.ktx2", m.id), true);
            let fit = StandardMaterial { emissive_texture: Some(glow), ..kit.scan(&format!("vehicles/fit_{}", m.id)) };
            let [r, g, b] = m.hand;
            let hand = StandardMaterial { base_color: Color::linear_rgb(r, g, b), perceptual_roughness: 0.6, ..default() };
            let part = |moves: Moves, name: &str| (moves, kit.mesh(&format!("vehicles/{name}.glb"), 0));
            Look {
                paint: mats.add(paint),
                metal: mats.add(metal),
                seat: mats.add(seat),
                wheel: mats.add(wheel),
                fit: mats.add(fit),
                hand: mats.add(hand),
                meshes: vec![part(Moves::No, "cab_fit"), part(Moves::No, "cab_knob"), part(Moves::Compass, "cab_compass"), part(Moves::Hangs, &format!("cab_hang_{}", m.hangs)), part(Moves::No, "cab_needle"), part(Moves::No, "cab_cap")],
                kit: m.kit.iter().map(|k| kit.mesh(&format!("vehicles/{k}.glb"), 0)).collect(),
            }
        })
        .collect();
    commands.insert_resource(Lights(std::array::from_fn(|i| [looks[i].fit.clone(), looks[i].hand.clone()])));
    looks
}

impl Look {
    /// What's in the cab, all under one thing so that it can be hidden together, and what's bolted on outside.
    pub fn fit_out(&self, t: &mut ChildSpawnerCommands, make: &Make, inside: &[(Handle<Mesh>, Handle<StandardMaterial>)]) {
        t.spawn((Cab, Swing::default(), Transform::default(), Visibility::Hidden)).with_children(|c| {
            for (mesh, mat) in inside {
                c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone())));
            }
            let place = |i: usize| [Vec3::ZERO, KNOB, COMPASS, HANG][i];
            for (i, (moves, mesh)) in self.meshes[..4].iter().enumerate() {
                c.spawn((*moves, Mesh3d(mesh.clone()), MeshMaterial3d(self.fit.clone()), Transform::from_translation(place(i)), NotShadowCaster));
            }
            for (shows, at, r) in DIALS {
                let lean = Quat::from_rotation_x(LEAN);
                c.spawn((Moves::Needle(shows), Mesh3d(self.meshes[4].1.clone()), MeshMaterial3d(self.hand.clone()), Transform::from_translation(at).with_rotation(needle(0.0)).with_scale(Vec3::splat(r * 0.92)), NotShadowCaster));
                c.spawn((Mesh3d(self.meshes[5].1.clone()), MeshMaterial3d(self.fit.clone()), Transform::from_translation(at + lean * Vec3::Z * 0.0005).with_rotation(lean).with_scale(Vec3::splat(r)), NotShadowCaster));
            }
        });
        for mesh in &self.kit {
            t.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(self.fit.clone())));
        }
        if make.neon {
            let [r, g, b] = make.lit;
            t.spawn((Neon, PointLight { color: Color::linear_rgb(r, g, b), intensity: 0.0, range: 3.4, radius: 0.4, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.32, 0.1), Visibility::Hidden));
        }
    }
}

impl Make {
    pub fn lit(&self) -> LinearRgba {
        let [r, g, b] = self.lit;
        LinearRgba::rgb(r, g, b)
    }
}

/// A needle this far round its dial, 0 to 1.
fn needle(k: f32) -> Quat {
    Quat::from_rotation_x(LEAN) * Quat::from_rotation_z((0.5 - k) * 1.5 * PI)
}

/// Cabs are drawn for whoever's close, and trucks for whoever could make one out.
fn near(eye: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, trucks: Query<(Entity, &GlobalTransform), With<Truck>>, cabs: Query<(Entity, &ChildOf), With<Cab>>, mut seen: Query<&mut Visibility>) {
    let Ok(eye) = eye.single().map(|e| e.translation()) else { return };
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (cab, up) in &cabs {
        let Ok((e, t)) = trucks.get(up.parent()) else { continue };
        let far = t.translation().distance(eye);
        for (what, most) in [(cab, 45.0), (e, 800.0)] {
            if let Ok(mut v) = seen.get_mut(what) {
                v.set_if_neq(show(far < most));
            }
        }
    }
}

fn move_parts(time: Res<Time>, driving: Res<Driving>, trucks: Query<(Entity, &Truck, &GlobalTransform)>, mut cabs: Query<(&ChildOf, &mut Swing, &Children, &InheritedVisibility), With<Cab>>, mut parts: Query<(&Moves, &mut Transform)>) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    for (up, mut s, kids, seen) in &mut cabs {
        if !seen.get() {
            continue;
        }
        let Ok((e, t, at)) = trucks.get(up.parent()) else { continue };
        let live = driving.truck == Some(e) || t.engine;
        // Turn the key and they all go round to the end and back.
        let sweep = t.waking().map(|k| (k * PI).sin());
        let go = &t.go;
        for (i, (shows, ..)) in DIALS.iter().enumerate() {
            let k = match shows {
                Shows::Speed => go.vel.length() * 3.6 / 120.0,
                Shows::Revs => go.revs / 6000.0,
                Shows::Fuel => t.fuel / t.make().tank,
                Shows::Engine => t.hp / 100.0,
            };
            let k = if !live { 0.0 } else { sweep.unwrap_or(k).clamp(0.0, 1.0) };
            s.needles[i] += (k - s.needles[i]) * (dt * 9.0).min(1.0);
        }
        // The compass lags behind the turn and overshoots it.
        let to = s.turn.x + (go.yaw - s.turn.x + PI).rem_euclid(TAU) - PI;
        s.turn.step(to, 0.8, 0.35, dt);
        // What hangs from the mirror hangs straight down, whatever the truck does.
        let gone = (go.vel - s.vel) / dt;
        s.vel = go.vel;
        let push = Vec2::new(gone.dot(ahead(go.yaw).perp()), gone.dot(ahead(go.yaw))).clamp_length_max(9.0) / 9.8;
        let shake = if t.engine { Vec2::new((time.elapsed_secs() * 31.0).sin(), (time.elapsed_secs() * 27.0).cos()) * 0.012 } else { Vec2::ZERO };
        s.hang.step(push + shake, 1.25, 0.10, dt);
        s.hang.x = s.hang.x.clamp_length_max(1.0);
        let down = at.rotation().inverse() * Vec3::NEG_Y;
        for kid in kids {
            let Ok((moves, mut tr)) = parts.get_mut(*kid) else { continue };
            match moves {
                Moves::No => {}
                Moves::Needle(shows) => {
                    let i = DIALS.iter().position(|d| d.0 == *shows).unwrap_or(0);
                    tr.rotation = needle(s.needles[i]);
                }
                Moves::Compass => tr.rotation = Quat::from_rotation_y(s.turn.x),
                Moves::Hangs => {
                    // (Speeding up throws it back, and turning right throws it left.)
                    let to = (down + Vec3::new(s.hang.x.x, 0.0, s.hang.x.y)).normalize_or(Vec3::NEG_Y);
                    tr.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, to) * Quat::from_rotation_y(s.hang.x.x * FRAC_PI_2);
                }
            }
        }
    }
}

/// The dials glow when the lamps are on in the truck you're sitting in: hardly at all by day.
fn light_up(eye: Res<crate::sky::ExposureState>, driving: Res<Driving>, trucks: Query<&Truck>, lights: Option<Res<Lights>>, mut mats: ResMut<Assets<StandardMaterial>>, mut was: Local<[f32; MAKES.len()]>) {
    let Some(lights) = lights else { return };
    let night = 1.0 - ((eye.ev100 - 7.5) / 4.0).clamp(0.0, 1.0);
    let mine = driving.truck.and_then(|e| trucks.get(e).ok());
    for (i, make) in MAKES.iter().enumerate() {
        let on = mine.filter(|t| std::ptr::eq(t.make(), make) && t.fuel > 0.0 && (t.engine || t.lights || t.waking().is_some()));
        let level = on.map_or(0.0, |t| if t.lights { 0.18 + 0.85 * night } else { 0.10 + 0.14 * night });
        if (level - was[i]).abs() < 0.01 && (level > 0.0 || was[i] == 0.0) {
            continue;
        }
        was[i] = level;
        if let Some(mut m) = mats.get_mut(&lights.0[i][0]) {
            m.emissive = LinearRgba::gray(level);
        }
        if let Some(mut m) = mats.get_mut(&lights.0[i][1]) {
            let [r, g, b] = make.hand;
            m.emissive = LinearRgba::rgb(r, g, b) * level * 0.8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needles_go_round_the_way_the_numbers_do() {
        // Rest is bottom left, half way is straight up, and the end is bottom right.
        let tip = |k: f32| Quat::from_rotation_x(-LEAN) * (needle(k) * Vec3::Y);
        assert!(tip(0.0).x < -0.6 && tip(0.0).y < -0.6);
        assert!(tip(0.5).distance(Vec3::Y) < 1e-4);
        assert!(tip(1.0).x > 0.6 && tip(1.0).y < -0.6);
    }

    #[test]
    fn everything_a_truck_is_drawn_with_is_there() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/vehicles");
        for m in &MAKES {
            for f in ["albedo", "normal", "orm", "glow"] {
                assert!(dir.join(format!("fit_{}/{f}.ktx2", m.id)).exists(), "{} {f}", m.id);
            }
            assert!(dir.join(format!("seat_{}/albedo.ktx2", m.id)).exists());
            assert!(m.inside.is_none() || dir.join(format!("paint_{}/albedo.ktx2", m.id)).exists());
            for k in m.kit.iter().map(|k| k.to_string()).chain([format!("cab_hang_{}", m.hangs), "cab_fit".into(), "cab_needle".into(), "cab_cap".into(), "cab_knob".into(), "cab_compass".into()]) {
                assert!(dir.join(format!("{k}.glb")).exists(), "{k}");
            }
        }
    }

    #[test]
    fn what_was_left_in_them_fits() {
        for m in &MAKES {
            for (k, h) in m.holds().enumerate() {
                for n in 0..40 {
                    let mut g = crate::items::Grid::new(h.size.0, h.size.1);
                    for it in m.left_in(n, k) {
                        assert!(g.insert(it).is_none(), "{} {}", m.name, h.name);
                    }
                }
            }
        }
    }
}
