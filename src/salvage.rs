//! Metal out of cars. A pickaxe goes through a door or a bonnet and every blow gets you something:
//! metal parts, mostly, and now and then a bit of wire, a plug or the battery. A hatchet does it
//! too, badly. The windows go first, then whatever still hangs off it, and when there's nothing
//! left worth having the shell's down on its sills with the paint gone. It makes a row, and people
//! hear it.

use crate::{
    Notify, WorldRng,
    audio::{Sfx, SfxKind},
    felling::Chip,
    items::{Inventory, Item, ItemId},
    ledger::Ledger,
    mason::Stocked,
    player::Player,
    sky::DayClock,
};
use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

/// A car's metal, in blows of a pickaxe.
#[derive(Component, Clone, Copy, Debug)]
pub struct Hulk {
    left: f32,
    full: f32,
    /// Seconds since it was last hit, and which way it was pushed.
    since: f32,
    push: Vec3,
    at: Option<Transform>,
}

/// Something on a car that comes off before the metal does: glass, wheels.
#[derive(Component)]
pub struct Trim;

/// A blow that landed on something, whatever it is.
#[derive(Message, Clone, Copy)]
pub struct Hacked {
    pub car: Entity,
    pub at: Vec3,
    pub normal: Vec3,
    pub dir: Vec3,
    pub tool: ItemId,
}

/// Days before there's something to be had from it again: people leave cars about.
const BACK: f32 = 6.0;
/// How far a shell settles once its wheels are gone.
const DOWN: f32 = 0.09;
/// How far off people hear it.
const ROW: f32 = 55.0;

impl Hulk {
    pub fn new(id: &str) -> Self {
        let full = match id {
            "van" => 13.0,
            "pickup" | "pirozhok" => 11.0,
            "burned_a" | "burned_b" => 6.0,
            _ => 9.0,
        };
        Self { left: full, full, since: 9.0, push: Vec3::ZERO, at: None }
    }

    /// One blow: what comes off.
    fn hit(&mut self, tool: ItemId, haul: f32, rng: &mut impl Rng) -> Vec<(ItemId, u16)> {
        if self.left <= 0.0 {
            return Vec::new();
        }
        let pick = tool == ItemId::Pickaxe;
        let was = self.left;
        self.left = (self.left - if pick { 1.0 } else { 0.5 }).max(0.0);
        let mut got = Vec::new();
        // A hatchet gets something every other time.
        if pick || was.ceil() != self.left.ceil() || self.left == 0.0 {
            let some = rng.random_range(1.0..2.6) * haul;
            got.push((ItemId::MetalParts, some.round().max(1.0) as u16));
        }
        let mut odd = |id, chance: f64| {
            if rng.random_bool(if pick { chance } else { chance * 0.5 }) {
                got.push((id, 1));
            }
        };
        odd(ItemId::Screws, 0.12);
        odd(ItemId::CopperWire, 0.10);
        odd(ItemId::SparkPlugs, 0.05);
        // The battery's what you find when you're nearly through.
        if was > self.full * 0.35 && self.left <= self.full * 0.35 && self.full > 6.0 {
            odd(ItemId::CarBattery, 0.3);
        }
        got
    }
}

#[derive(Resource, Default)]
struct Bare(HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>);

#[derive(Resource)]
struct Bits(Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>);

pub struct SalvagePlugin;

impl Plugin for SalvagePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hacked>()
            .init_resource::<Bare>()
            .add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>| {
                let steel = StandardMaterial { base_color: Color::srgb(0.34, 0.33, 0.31), metallic: 0.7, perceptual_roughness: 0.55, ..default() };
                let glass = StandardMaterial { base_color: Color::srgb(0.55, 0.66, 0.62), perceptual_roughness: 0.12, reflectance: 0.6, ..default() };
                commands.insert_resource(Bits(meshes.add(Cuboid::new(1.0, 0.12, 0.7)), mats.add(steel), mats.add(glass)));
            })
            .add_systems(Update, (hack, rock, remember).chain());
    }
}

#[allow(clippy::too_many_arguments)]
fn hack(
    mut commands: Commands,
    mut blows: MessageReader<Hacked>,
    mut cars: Query<(&mut Hulk, Option<&Stocked>, Option<&Children>)>,
    trim: Query<(), With<Trim>>,
    (clock, bits): (Res<DayClock>, Option<Res<Bits>>),
    mut players: Query<&mut Player>,
    mut inv: ResMut<Inventory>,
    mut ledger: ResMut<Ledger>,
    mut rng: ResMut<WorldRng>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let rng = &mut rng.0;
    for b in blows.read() {
        let (Ok((mut h, site, children)), Some(bits)) = (cars.get_mut(b.car), bits.as_ref()) else { continue };
        if h.left <= 0.0 {
            notify.write(Notify("There's nothing left in it but rust".into()));
            continue;
        }
        let haul = players.single_mut().map_or(1.0, |mut p| {
            p.clatter = p.clatter.max(ROW);
            p.knack.haul
        });
        let got = h.hit(b.tool, haul, rng);
        (h.since, h.push) = (0.0, b.dir);
        sfx.write(Sfx { kind: SfxKind::Clang, at: Some(b.at) });
        let trims: Vec<Entity> = children.into_iter().flat_map(|c| c.iter()).filter(|c| trim.contains(*c)).collect();
        let broke = !trims.is_empty();
        for t in trims {
            commands.entity(t).despawn();
        }
        let mut fling = |mat: &Handle<StandardMaterial>, n: usize, size: std::ops::Range<f32>, kick: f32| {
            for _ in 0..n {
                let any = Vec3::new(rng.random_range(-1.0..1.0), rng.random_range(-0.2..1.0), rng.random_range(-1.0..1.0));
                let s = Vec3::splat(rng.random_range(size.clone())) * Vec3::new(rng.random_range(0.6..1.3), 1.0, rng.random_range(0.6..1.3));
                let vel = (b.normal * 0.9 + any * 0.7 + Vec3::Y * 0.5) * kick * rng.random_range(0.5..1.2);
                commands.spawn((
                    Mesh3d(bits.0.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(b.at + any * 0.05).with_rotation(Quat::from_scaled_axis(any * 3.0)).with_scale(s),
                    Chip::new(vel, any * 11.0, s, rng.random_range(2.0..3.6)),
                    bevy::light::NotShadowCaster,
                ));
            }
        };
        fling(&bits.1, if h.left > 0.0 { 5 } else { 14 }, 0.02..0.075, 2.6);
        if broke {
            fling(&bits.2, 22, 0.012..0.035, 2.2);
        }
        for (id, n) in got {
            let left = inv.stow(Item::new(id, n));
            notify.write(Notify(match left {
                Some(_) => "Inventory full".into(),
                None => format!("+{n} {}", id.def().name.to_lowercase()),
            }));
        }
        if h.left <= 0.0 {
            sfx.write(Sfx { kind: SfxKind::Crash, at: Some(b.at) });
            notify.write(Notify("Stripped to the shell".into()));
        }
        if let Some(s) = site {
            let now = (*s, h.left, clock.now());
            match ledger.stripped.iter_mut().find(|x| x.0 == *s) {
                Some(x) => *x = now,
                None => ledger.stripped.push(now),
            }
        }
    }
}

/// A car rocks on its springs when it's hit, and goes down on its sills when it's done for.
fn rock(mut commands: Commands, time: Res<Time>, mut bare: ResMut<Bare>, mut mats: ResMut<Assets<StandardMaterial>>, mut cars: Query<(Entity, &mut Hulk, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (e, mut h, mut t, mut mat) in &mut cars {
        if h.since > 1.4 {
            continue;
        }
        let was = *h.at.get_or_insert(*t);
        h.since += time.delta_secs();
        let k = h.since;
        let axis = Vec3::Y.cross(h.push.with_y(0.0)).normalize_or(Vec3::X);
        t.rotation = Quat::from_axis_angle(axis, 0.013 * (k * 15.0).sin() * (-k * 4.0).exp()) * was.rotation;
        if h.left <= 0.0 {
            t.translation.y = was.translation.y - DOWN * (k * 5.0).min(1.0).powi(2);
            if !bare.0.values().any(|b| b.id() == mat.id())
                && let Some(m) = mats.get(&mat.0).cloned()
            {
                let new = bare.0.entry(mat.id()).or_insert_with(|| mats.add(stripped(m))).clone();
                commands.entity(e).insert(MeshMaterial3d(new.clone()));
                mat.0 = new;
            }
        }
        if h.since > 1.4 {
            t.rotation = was.rotation;
        }
    }
}

/// The same car with its paint gone and the weather let in.
fn stripped(mut m: StandardMaterial) -> StandardMaterial {
    // (Over what was painted on, which is dark enough already.)
    m.base_color = Color::linear_rgb(1.55, 0.95, 0.62);
    m.perceptual_roughness = 1.0;
    m.metallic = 0.0;
    m.reflectance = 0.25;
    m
}

/// A car you've been at is as you left it when you come back to it.
fn remember(mut commands: Commands, mut ledger: ResMut<Ledger>, clock: Res<DayClock>, mut cars: Query<(Entity, &Stocked, &mut Hulk, Option<&Children>, Ref<Stocked>)>, trim: Query<(), With<Trim>>) {
    if !ledger.stripped.is_empty() && ledger.stripped.iter().any(|x| !(0.0..BACK).contains(&(clock.now() - x.2))) {
        ledger.stripped.retain(|x| (0.0..BACK).contains(&(clock.now() - x.2)));
    }
    for (_, s, mut h, children, new) in &mut cars {
        if !new.is_added() && !ledger.again {
            continue;
        }
        let Some(x) = ledger.stripped.iter().find(|x| x.0 == *s) else { continue };
        h.left = x.1;
        for c in children.into_iter().flat_map(|c| c.iter()).filter(|c| trim.contains(*c)) {
            commands.entity(c).despawn();
        }
        if h.left <= 0.0 {
            // Straight to how it ends up.
            h.since = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn a_car_is_worth_a_few_minutes_and_no_more() {
        let mut rng = StdRng::seed_from_u64(4);
        for (id, few, many) in [("van", 16, 32), ("bmw", 11, 23), ("burned_a", 6, 16)] {
            let mut h = Hulk::new(id);
            let (mut blows, mut metal) = (0, 0);
            while h.left > 0.0 {
                blows += 1;
                metal += h.hit(ItemId::Pickaxe, 1.0, &mut rng).iter().filter(|g| g.0 == ItemId::MetalParts).map(|g| g.1).sum::<u16>();
            }
            assert!(blows <= 13 && (few..=many).contains(&metal), "{id}: {metal} in {blows}");
            assert!(h.hit(ItemId::Pickaxe, 1.0, &mut rng).is_empty());
            // With a hatchet it's twice the work.
            let mut h = Hulk::new(id);
            let mut n = 0;
            while h.left > 0.0 {
                n += 1;
                h.hit(ItemId::Hatchet, 1.0, &mut rng);
            }
            assert_eq!(n, blows * 2);
        }
    }
}
