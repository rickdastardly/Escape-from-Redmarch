//! Power for a base: a petrol generator, the floodlights and the radio set that run off it, and a
//! string of tin cans that needs none. Fuel comes from jerrycans, and scavs can hear the engine.

use crate::{
    Interactable, Notify,
    building::{BuildAssets, Piece, Structure},
    carpentry::FLOODS,
    health::Finished,
    items::{Inventory, ItemId},
};
use bevy::prelude::*;

/// Seconds a jerrycan runs a generator for (a night and a bit), and how much the tank holds.
pub const CAN: f32 = 720.0;
pub const TANK: f32 = CAN * 2.0;
/// How far a generator's cables reach, metres.
pub const REACH: f32 = 26.0;

/// What's running, worked out every frame.
#[derive(Resource, Default)]
pub struct Power {
    pub engines: Vec<Vec3>,
    /// A radio set with power.
    pub radio: bool,
}

impl Power {
    pub fn live(&self, at: Vec3) -> bool {
        self.engines.iter().any(|e| e.distance(at) < REACH)
    }
}

/// What pressing the use key on a generator does.
#[derive(Debug, PartialEq)]
pub enum Turn {
    Poured,
    Started,
    Stopped,
    Dry,
}

/// The can that would go in: one does when most of it fits.
pub fn takes_a_can(s: &Structure, inv: &Inventory) -> Option<u32> {
    inv.first_of(ItemId::FuelCan).filter(|_| s.fill < TANK - CAN * 0.6)
}

/// A can's been emptied into one.
fn poured(mut finished: MessageReader<Finished>, mut inv: ResMut<Inventory>, mut q: Query<&mut Structure>, mut notify: MessageWriter<Notify>) {
    for f in finished.read().filter(|f| f.id == ItemId::FuelCan) {
        if let Ok(mut s) = q.get_mut(f.on)
            && s.piece == Piece::Generator
            && use_generator(&mut s, &mut inv) == Turn::Poured
        {
            notify.write(Notify("The generator's tank takes the lot".into()));
        }
    }
}

pub fn use_generator(s: &mut Structure, inv: &mut Inventory) -> Turn {
    if takes_a_can(s, inv).is_some() {
        inv.take(ItemId::FuelCan, 1);
        s.fill = (s.fill + CAN).min(TANK);
        return Turn::Poured;
    }
    if s.on {
        s.on = false;
        Turn::Stopped
    } else if s.fill > 0.0 {
        s.on = true;
        Turn::Started
    } else {
        Turn::Dry
    }
}

fn run(time: Res<Time>, clock: Res<crate::sky::DayClock>, inv: Res<Inventory>, mut power: ResMut<Power>, mut q: Query<(&mut Structure, &Transform, Option<&mut Interactable>)>, mut notify: MessageWriter<Notify>) {
    // (The clock runs fast while you sleep.)
    let dt = time.delta_secs() * clock.speed.max(1.0);
    let mut engines = Vec::new();
    for (mut s, t, it) in q.iter_mut().filter(|(s, ..)| s.piece == Piece::Generator) {
        if s.on {
            s.fill -= dt;
            if s.fill <= 0.0 {
                (s.fill, s.on) = (0.0, false);
                notify.write(Notify("The generator coughs and stops. It's out of fuel.".into()));
            } else {
                engines.push(t.translation);
            }
        }
        let left = (s.fill / TANK * 100.0).ceil();
        let label = if inv.count(ItemId::FuelCan) > 0 && s.fill < TANK - CAN * 0.6 {
            format!("Fill the generator from a jerrycan (tank {left:.0}%)")
        } else if s.on {
            format!("Stop the generator (tank {left:.0}%)")
        } else if s.fill > 0.0 {
            format!("Start the generator (tank {left:.0}%)")
        } else {
            "Generator: out of fuel".into()
        };
        if let Some(mut it) = it {
            if it.label != label {
                it.label = label;
            }
        }
    }
    power.engines = engines;
    power.radio = q.iter().any(|(s, t, _)| s.piece == Piece::Radio && power.live(t.translation));
    let radio = power.radio;
    for (s, t, it) in &mut q {
        let label = match s.piece {
            Piece::Floodlight if !power.live(t.translation) => "Floodlights: no power",
            Piece::Floodlight if s.on => "Turn the floodlights off",
            Piece::Floodlight => "Turn the floodlights on",
            Piece::Radio if radio => "Radio: listening. It'll warn you before a raid.",
            Piece::Radio => "Radio: no power",
            _ => continue,
        };
        if let Some(mut it) = it {
            if it.label != label {
                it.label = label.into();
            }
        }
    }
}

/// On the pair of lights a floodlight post throws, pointing back to the post.
#[derive(Component)]
pub struct Beam(pub Entity);

/// How bright a pair of floodlights is, before the eye gets used to it.
const FLOOD_LUMENS: f32 = 95_000.0;

/// Spawns the light of a floodlight post.
pub fn beam(commands: &mut Commands, post: Entity, pos: Vec3, rot: Quat) {
    let aim = rot * Quat::from_rotation_x(-0.24);
    commands.spawn((
        Beam(post),
        SpotLight { color: Color::srgb(1.0, 0.95, 0.86), intensity: 0.0, range: 48.0, radius: 0.12, inner_angle: 0.55, outer_angle: 0.95, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(pos + rot * (FLOODS + Vec3::NEG_Z * 0.12)).with_rotation(aim),
    ));
}

/// The glow round a pair of floodlights, for the lights they belong to.
#[derive(Component)]
struct Halo(Entity);

/// A pair of lights that has its glow.
#[derive(Component)]
struct Haloed;

/// Floodlights glare when you look towards them, more so in the dark.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn halos(
    mut commands: Commands,
    eye: Res<crate::sky::ExposureState>,
    cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    lights: Query<(Entity, &SpotLight, &Transform, Has<Haloed>), With<Beam>>,
    mut halos: Query<(Entity, &Halo, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), Without<Beam>>,
    (mut meshes, mut mats, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Assets<Image>>),
    mut card: Local<Option<(Handle<Mesh>, Handle<Image>)>>,
) {
    let Ok(cam) = cam.single() else { return };
    for (e, _, _, has) in &lights {
        if has {
            continue;
        }
        let (mesh, tex) = card
            .get_or_insert_with(|| {
                let glow = crate::weapons::glow_image(128, |u, v| {
                    let r = ((u * 2.0 - 1.0).powi(2) + (v * 2.0 - 1.0).powi(2)).sqrt();
                    let fade = (1.0 - r).clamp(0.0, 1.0);
                    0.75 * (-(r / 0.12).powi(2)).exp() + 0.40 * fade.powf(4.2)
                });
                (meshes.add(Rectangle::new(1.0, 1.0)), images.add(glow))
            })
            .clone();
        let mat = mats.add(StandardMaterial { base_color: Color::BLACK, base_color_texture: Some(tex), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
        commands.spawn((Halo(e), Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, bevy::light::NotShadowCaster));
        commands.entity(e).insert(Haloed);
    }
    for (e, h, mut t, mut vis, mat) in &mut halos {
        let Ok((_, l, at, _)) = lights.get(h.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let to = cam.translation() - at.translation;
        let away = to.length().max(0.01);
        let facing = (at.forward().dot(to / away) * 1.15 - 0.15).clamp(0.0, 1.0);
        let dark = ((10.0 - eye.ev100) / 5.0).clamp(0.15, 1.0);
        let glare = if l.intensity > 0.0 { facing * facing * dark } else { 0.0 };
        vis.set_if_neq(if glare > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
        if glare > 0.01 {
            // Held a little in front of the lamps, and never smaller than a glint from far off.
            t.translation = at.translation + to / away * 0.3f32.min(away * 0.3);
            t.rotation = cam.rotation();
            t.scale = Vec3::new(1.35, 1.0, 1.0) * (2.8 + away * 0.07);
            if let Some(mut m) = mats.get_mut(&mat.0) {
                m.base_color = Color::LinearRgba(LinearRgba::rgb(1.0, 0.93, 0.80) * (2.0 * glare));
            }
        }
    }
}

/// The lights follow the switch and the power. Only the nearest two cast shadows.
fn beams(
    mut commands: Commands,
    power: Res<Power>,
    eye: Res<crate::sky::ExposureState>,
    posts: Query<(&Structure, &Transform)>,
    mut lights: Query<(Entity, &Beam, &mut SpotLight, &GlobalTransform)>,
    (player, time): (Query<&Transform, With<crate::player::Player>>, Res<Time>),
) {
    let me = player.single().map(|t| t.translation).unwrap_or_default();
    let k = 1.0 - (-time.delta_secs() * 6.0).exp();
    let mut near: Vec<(f32, Entity)> = lights.iter().map(|(e, _, _, t)| (t.translation().distance(me), e)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (e, b, mut l, _) in &mut lights {
        let Ok((s, t)) = posts.get(b.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let lit = s.on && power.live(t.translation);
        // As lanterns and fires do: about as bright to look at whatever the eye is set to.
        // (They come up and die away: big lamps are slow.)
        let (want, was) = (if lit { FLOOD_LUMENS * 2f32.powf(eye.ev100 - 4.6).clamp(0.35, 26.0) } else { 0.0 }, l.intensity);
        l.intensity = if (want - was).abs() < 1.0 { want } else { was + (want - was) * k };
        let shadows = lit && near.iter().take(2).any(|n| n.1 == e && n.0 < 45.0);
        if l.shadow_maps_enabled != shadows {
            l.shadow_maps_enabled = shadows;
        }
    }
}

/// Which way something is, for a warning: "to the north-east".
pub fn bearing(d: Vec3) -> &'static str {
    // North is -Z on the map.
    let a = d.x.atan2(-d.z).rem_euclid(std::f32::consts::TAU) / std::f32::consts::FRAC_PI_4;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][a.round() as usize % 8]
}

/// Tin cans on a string: they rattle when somebody walks into them.
fn cans(time: Res<Time>, mut quiet: Local<std::collections::HashMap<Entity, f32>>, q: Query<(Entity, &Structure, &Transform), Without<crate::ai::Scav>>, scavs: Query<(&Transform, &crate::ai::Scav)>, player: Query<&Transform, With<crate::player::Player>>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(me) = player.single() else { return };
    quiet.retain(|_, t| {
        *t -= time.delta_secs();
        *t > 0.0
    });
    for (e, _, t) in q.iter().filter(|(_, s, _)| s.piece == Piece::Cans && s.player_built) {
        if quiet.contains_key(&e) {
            continue;
        }
        let hit = scavs.iter().any(|(st, scav)| {
            let d = t.rotation.inverse() * (st.translation - t.translation);
            !scav.dead && d.x.abs() < 1.35 && d.z.abs() < 0.45 && d.y.abs() < 1.2
        });
        if hit {
            quiet.insert(e, 12.0);
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: Some(t.translation) });
            let to = t.translation - me.translation;
            // Heard from about as far as you'd hear a footstep twice over.
            if to.length() < 90.0 {
                notify.write(Notify(if to.length() < 6.0 { "Cans rattle right beside you".into() } else { format!("Cans rattle to the {}, about {:.0} metres off", bearing(to), (to.length() / 5.0).round() * 5.0) }));
            }
        }
    }
}

pub struct PowerPlugin;

impl Plugin for PowerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Power>().add_systems(Update, (poured, run, beams, halos, cans).chain().run_if(resource_exists::<BuildAssets>));
    }
}

/// Whether the lamp on this piece should glow.
pub fn lit(s: &Structure, at: Vec3, power: &Power) -> bool {
    match s.piece {
        Piece::Floodlight => s.on && power.live(at),
        _ => s.fill > 0.5,
    }
}


/// A piece that isn't anywhere.
#[cfg(test)]
pub fn piece(p: Piece) -> Structure {
    use crate::building::{Make, Plan, Slot};
    Structure { piece: p, make: Make::Wood, hp: 200.0, fill: 0.0, on: false, slot: Slot::Free, player_built: true, plan: Plan { piece: p, pos: Vec3::ZERO, yaw: 0.0, depth: 0.0, slot: Slot::Free } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Item;

    #[test]
    fn a_generator_needs_fuel_and_takes_two_cans() {
        let (mut g, mut inv) = (piece(Piece::Generator), Inventory::starter());
        assert_eq!(use_generator(&mut g, &mut inv), Turn::Dry);
        inv.equip_container(Item::new(ItemId::RaidPack, 1)).unwrap();
        for _ in 0..3 {
            assert!(inv.add(Item::new(ItemId::FuelCan, 1)).is_none());
        }
        assert_eq!(use_generator(&mut g, &mut inv), Turn::Poured);
        assert_eq!(use_generator(&mut g, &mut inv), Turn::Poured);
        // Full: the third can stays in the bag, and the key starts it.
        assert_eq!(use_generator(&mut g, &mut inv), Turn::Started);
        assert_eq!((g.fill, inv.count(ItemId::FuelCan)), (TANK, 1));
        assert_eq!(use_generator(&mut g, &mut inv), Turn::Stopped);
    }

    #[test]
    fn power_reaches_the_yard_and_no_further() {
        let p = Power { engines: vec![Vec3::ZERO], radio: false };
        assert!(p.live(Vec3::X * 20.0) && !p.live(Vec3::X * 40.0));
        let mut f = piece(Piece::Floodlight);
        assert!(!lit(&f, Vec3::ZERO, &p));
        f.on = true;
        assert!(lit(&f, Vec3::ZERO, &p) && !lit(&f, Vec3::X * 40.0, &p));
    }

    #[test]
    fn bearings_match_the_map() {
        assert_eq!(bearing(Vec3::NEG_Z), "north");
        assert_eq!(bearing(Vec3::X), "east");
        assert_eq!(bearing(Vec3::new(-1.0, 0.0, 1.0)), "south-west");
    }
}
