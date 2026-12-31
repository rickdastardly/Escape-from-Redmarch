//! What sights, lights and lasers do on screen: the view through the magnifying sights with drop
//! marks for the round loaded, the weapon light's beam and the laser's dot.

use crate::{UiMode, hud::font, items::Inventory, physics::Colliders, settings::{Action, Binds}, terrain::Terrain, weapons::Hands};
use bevy::{asset::RenderAssetUsages, light::{NotShadowCaster, NotShadowReceiver}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};

/// The field of view through a magnifying sight, degrees top to bottom: `zoom` times closer than
/// a 60 degree view, whatever the player's own setting.
pub fn scope_fov(zoom: f32) -> f32 {
    2.0 * (30f32.to_radians().tan() / zoom.max(1.0)).atan().to_degrees()
}
/// The low power of a sight that has two. (The rest are fixed.)
pub fn low_power(zoom: f32) -> Option<f32> {
    match zoom {
        z if z >= 11.0 => Some(4.0),
        z if z >= 7.0 => Some(3.0),
        z if z >= 5.9 => Some(2.5),
        // (As good as none at all.)
        z if z >= 4.9 => Some(1.2),
        z if z > 1.0 && z < 3.9 => Some(1.5),
        _ => None,
    }
}
/// How much of the window's height the round picture fills.
const PICTURE: f32 = 0.94;
/// Drop marks below the aiming point, metres.
const MARKS: [f32; 4] = [200.0, 300.0, 400.0, 500.0];

#[derive(Component)]
struct ScopeRoot;

/// The disc you see through, which moves with the gun.
#[derive(Component)]
struct ScopeDisc;

#[derive(Component)]
struct DropMark(usize);

#[derive(Component)]
struct LaserDot;

/// What it's drawn with: the red one and the green one.
#[derive(Resource)]
struct Dots([Handle<StandardMaterial>; 2]);

/// The weapon light's lamp, on the part itself.
#[derive(Component)]
pub struct Lamp;

pub struct OpticsPlugin;

impl Plugin for OpticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup.in_set(crate::StartupSet::Late)).add_systems(Update, (switch_light, lamps, laser, scope));
    }
}

/// The lamp for a weapon light: a tight hot spot in a wide soft spill.
pub fn lamp() -> impl Bundle {
    (
        Lamp,
        SpotLight { color: Color::srgb(1.0, 0.97, 0.9), intensity: 260_000.0, range: 70.0, radius: 0.012, inner_angle: 0.07, outer_angle: 0.42, shadow_maps_enabled: true, ..default() },
        Transform::from_translation(crate::guns::LAMP - Vec3::Z * 0.01),
        Visibility::Hidden,
    )
}

/// A friend's (coop.rs). It throws no shadows: yours is the one you look along.
pub fn their_lamp() -> impl Bundle {
    (
        SpotLight { color: Color::srgb(1.0, 0.97, 0.9), intensity: 260_000.0, range: 60.0, radius: 0.012, inner_angle: 0.07, outer_angle: 0.42, ..default() },
        Transform::from_translation(crate::guns::LAMP - Vec3::Z * 0.01),
    )
}

fn picture(size: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Image {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for j in 0..size {
        for i in 0..size {
            let c = f((i as f32 + 0.5) / size as f32 * 2.0 - 1.0, (j as f32 + 0.5) / size as f32 * 2.0 - 1.0);
            px.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    // The eyepiece: clear in the middle, shading off into the black of the tube.
    let ring = images.add(picture(1024, |x, y| {
        let r = (x * x + y * y).sqrt();
        let shade = 0.55 * smooth(0.72, 0.965, r).powf(1.6);
        [0.0, 0.0, 0.0, shade.max(smooth(0.962, 0.972, r))]
    }));
    // A small red chevron, its tip on the point of aim (the middle of the picture).
    let chevron = images.add(picture(96, |x, y| {
        // Distance to two strokes running down from the tip.
        let (ax, down) = (x.abs(), y);
        let (dx, dy) = (0.62f32, 0.78f32);
        let along = (ax * dx + down * dy).clamp(0.0, 0.95);
        let d = ((ax - along * dx).powi(2) + (down - along * dy).powi(2)).sqrt();
        let a = 1.0 - smooth(0.085, 0.13, d);
        [0.95, 0.12, 0.07, a]
    }));
    let abs = |n: Node| Node { position_type: PositionType::Absolute, ..n };
    commands.spawn((ScopeRoot, abs(Node { width: percent(100), height: percent(100), ..default() }), Visibility::Hidden, GlobalZIndex(-5), Pickable::IGNORE)).with_children(|p| {
        p.spawn((ScopeDisc, abs(Node { ..default() }))).with_children(|d| {
            // Everything round the picture is black, however wide the window.
            d.spawn((abs(Node { left: px(-3000), right: px(-3000), top: px(-3000), bottom: px(-3000), border: UiRect::all(px(3004)), ..default() }), BorderColor::all(Color::BLACK)));
            let line = Color::srgba(0.01, 0.01, 0.01, 0.92);
            d.spawn((ImageNode::new(ring), abs(Node { width: percent(100), height: percent(100), ..default() })));
            // Heavy posts from the edges, fine lines near the middle.
            for (l, t, w, h) in [(3.0, 49.75, 27.0, 0.5), (70.0, 49.75, 27.0, 0.5), (30.0, 49.94, 14.0, 0.12), (56.0, 49.94, 14.0, 0.12)] {
                d.spawn((abs(Node { left: percent(l), top: percent(t), width: percent(w), height: percent(h), min_height: px(1), ..default() }), BackgroundColor(line)));
            }
            d.spawn((ImageNode::new(chevron), abs(Node { left: percent(48.6), top: percent(48.6), width: percent(2.8), height: percent(2.8), ..default() })));
            for (i, m) in MARKS.iter().enumerate() {
                d.spawn((DropMark(i), abs(Node { left: percent(50.0 - 2.2 + i as f32 * 0.4), width: percent(4.4 - i as f32 * 0.8), height: px(2), ..default() }), BackgroundColor(line))).with_children(|b| {
                    b.spawn((Text::new(format!("{:.0}", m / 100.0)), font(13.0), TextColor(line), abs(Node { left: percent(100), top: px(-9), margin: UiRect::left(px(6)), ..default() })));
                });
            }
            d.spawn((abs(Node { left: percent(49.94), top: percent(51.6), width: percent(0.12), min_width: px(1), height: percent(20), ..default() }), BackgroundColor(line)));
        });
    });
    let dots = [LinearRgba::rgb(7.0, 0.12, 0.08), LinearRgba::rgb(0.25, 7.0, 0.5)].map(|c| mats.add(StandardMaterial { base_color: Color::LinearRgba(c), unlit: true, alpha_mode: AlphaMode::Add, ..default() }));
    commands.insert_resource(Dots(dots.clone()));
    commands.spawn((
        LaserDot,
        Mesh3d(meshes.add(Circle::new(1.0).mesh().resolution(20).build())),
        MeshMaterial3d(dots[0].clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// Where the round picture goes, in the interface's own pixels, which are `ui` of the window's: its
/// middle is `off` from the middle of the window.
fn disc_at(window: Vec2, off: Vec2, ui: f32) -> Rect {
    Rect::from_center_size((window * 0.5 + off) / ui, Vec2::splat(window.y * PICTURE / ui))
}

/// Whether there's a light on the gun in your hands, and a laser.
fn beams(inv: &Inventory) -> (bool, bool) {
    inv.hand_item().map_or((false, false), |i| crate::mods::beams(&i.mods))
}

fn switch_light(keys: Res<ButtonInput<KeyCode>>, binds: Res<Binds>, mode: Res<UiMode>, inv: Res<Inventory>, mut hands: ResMut<Hands>, mut notify: MessageWriter<crate::Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    if *mode != UiMode::Play {
        return;
    }
    if binds.just_pressed(&keys, Action::LampMode) {
        if beams(&inv) == (true, true) {
            hands.beam = (hands.beam + 1) % 3;
            hands.light = true;
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Click, at: None });
            notify.write(crate::Notify(["Light and laser", "Light only", "Laser only"][hands.beam as usize].into()));
        } else {
            notify.write(crate::Notify("It takes a light and a laser to choose between them".into()));
        }
        return;
    }
    if !binds.just_pressed(&keys, Action::Light) {
        return;
    }
    if beams(&inv) != (false, false) {
        hands.light = !hands.light;
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Click, at: None });
    } else {
        notify.write(crate::Notify("No light or laser on this gun".into()));
    }
}

fn lamps(hands: Res<Hands>, mode: Res<UiMode>, inv: Res<Inventory>, mut lamps: Query<&mut Visibility, With<Lamp>>) {
    let on = beams(&inv).0 && hands.lamp(beams(&inv).1) && !matches!(*mode, UiMode::Bench | UiMode::Menu | UiMode::Dead);
    for mut v in &mut lamps {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// The laser's dot, where the barrel is pointing.
fn laser(hands: Res<Hands>, mode: Res<UiMode>, inv: Res<Inventory>, colliders: Res<Colliders>, terrain: Res<Terrain>, scavs: Query<(&Transform, &crate::ai::Scav), Without<LaserDot>>, cam: Query<&GlobalTransform, With<crate::weapons::ViewRoot>>, mut dot: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<LaserDot>>, looks: Res<Dots>) {
    let (Ok(ct), Ok((mut t, mut v, mut look))) = (cam.single(), dot.single_mut()) else { return };
    let on = hands.dot(beams(&inv).0) && *mode == UiMode::Play && beams(&inv).1 && hands.run < 0.4 && hands.busy < 0.3 && hands.wall < 0.4 && hands.reload.is_none();
    let rot = ct.rotation() * Quat::from_rotation_y(hands.point.x) * Quat::from_rotation_x(hands.point.y);
    // From beside the barrel, meeting the line of fire at 25 m.
    let from = ct.translation() + rot * Vec3::new(0.09, -0.12, -0.5);
    let dir = (ct.translation() + rot * Vec3::NEG_Z * 25.0 - from).normalize();
    let hit = on.then(|| {
        let mut near: Option<(f32, Vec3)> = colliders.raycast(from, dir, 150.0).map(|h| (h.dist, h.normal));
        if let Some((d, n)) = terrain.raycast(from, dir, 150.0).filter(|(d, _)| near.is_none_or(|b| *d < b.0)) {
            near = Some((d, n));
        }
        for (tr, s) in &scavs {
            if let Some((d, _)) = crate::physics::ray_body(from, dir, tr.translation + s.tail, tr.translation + s.skull, if s.tail == Vec3::ZERO { 0.3 } else { 0.2 }).filter(|(d, _)| !s.dead && near.is_none_or(|b| *d < b.0)) {
                near = Some((d, -dir));
            }
        }
        near
    });
    let Some(Some((d, n))) = hit else {
        v.set_if_neq(Visibility::Hidden);
        return;
    };
    let at = from + dir * d;
    let want = &looks.0[inv.hand_item().is_some_and(|i| i.mods.iter().any(|m| crate::mods::green(*m))) as usize];
    if look.0 != *want {
        look.0 = want.clone();
    }
    // Never smaller than a couple of pixels, so it doesn't sparkle.
    *t = Transform::from_translation(at + n * 0.012 - dir * 0.01).with_rotation(Quat::from_rotation_arc(Vec3::Z, -dir)).with_scale(Vec3::splat((d * 0.0022).clamp(0.005, 0.2)));
    v.set_if_neq(Visibility::Inherited);
}

fn scope(
    hands: Res<Hands>,
    mode: Res<UiMode>,
    inv: Res<Inventory>,
    windows: Query<&Window>,
    ui: Res<UiScale>,
    mut root: Query<&mut Visibility, With<ScopeRoot>>,
    mut disc: Query<&mut Node, (With<ScopeDisc>, Without<DropMark>)>,
    mut marks: Query<(&DropMark, &mut Node), Without<ScopeDisc>>,
) {
    let (Ok(mut v), Ok(mut d), Some(w)) = (root.single_mut(), disc.single_mut(), windows.iter().next()) else { return };
    let on = hands.scoped() && *mode == UiMode::Play;
    v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let size = w.height() * PICTURE;
    // Pixels per unit of tangent.
    let scale = w.height() * 0.5 / (scope_fov(hands.zoom).to_radians() * 0.5).tan();
    let (ox, oy) = (-hands.point.x.tan() * scale, -hands.point.y.tan() * scale);
    let at = disc_at(w.size(), Vec2::new(ox, oy), ui.0);
    (d.width, d.height, d.left, d.top) = (px(at.width()), px(at.height()), px(at.min.x), px(at.min.y));
    let Some((it, g)) = inv.hand_item().and_then(|i| crate::weapons::stats_of(i).map(|g| (i, g))) else { return };
    let Some(round) = it.round().map(crate::ballistics::round) else { return };
    let speed = round.speed * g.barrel;
    let zero = crate::ballistics::elevation(&round, speed, hands.zeroed());
    for (m, mut n) in &mut marks {
        let below = (crate::ballistics::elevation(&round, speed, MARKS[m.0]) - zero).tan() * scale / size * 100.0;
        // Marks nearer than the sight setting, or past the edge of the picture, aren't shown.
        n.display = if below > 0.8 && below < 44.0 { Display::Flex } else { Display::None };
        n.top = percent(50.0 + below);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_centred_on_any_screen() {
        for (w, ui) in [(Vec2::new(1280.0, 720.0), 0.8), (Vec2::new(1920.0, 1080.0), 1.2), (Vec2::new(3440.0, 1440.0), 1.6)] {
            let r = disc_at(w, Vec2::ZERO, ui);
            assert!((r.center() * ui - w * 0.5).length() < 0.01, "{w}: {r:?}");
            assert!((r.height() * ui - w.y * PICTURE).abs() < 0.01);
            assert!(((disc_at(w, Vec2::X * 30.0, ui).center() - r.center()) * ui - Vec2::X * 30.0).length() < 0.01);
        }
    }

    #[test]
    fn two_powers() {
        assert_eq!([3.4, 4.0, 5.0, 6.0, 8.0, 12.0, 1.0].map(low_power), [Some(1.5), None, Some(1.2), Some(2.5), Some(3.0), Some(4.0), None]);
    }
}
