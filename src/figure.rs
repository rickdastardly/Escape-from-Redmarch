//! You, on the character screen: a whole man in a small studio of his own, wearing what you're
//! wearing, with your gun in his hands and the other one across his back. Drag to turn him round.
//!
//! He's the soldier that scavs are made from, moved by the same code (limbs.rs). A second camera
//! draws him into a picture, and he, his lamps and his camera are only there while you're looking.

use crate::{
    UiMode,
    ai::{ScavAssets, worn_parts},
    gear::{Outfit, on_head, outfit},
    items::{Inventory, ItemId, Slot},
    limbs::{self, Cue, HEAD, Hold, Motion, N, SPINE2, Skeleton},
    weapons::HandKind,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr, RenderTarget, visibility::{NoFrustumCulling, RenderLayers}},
    core_pipeline::{prepass::{DeferredPrepass, DepthPrepass, NormalPrepass}, tonemapping::{DebandDither, Tonemapping}},
    image::ImageSampler,
    light::{CascadeShadowConfigBuilder, EnvironmentMapLight, NotShadowCaster},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension},
};
use std::f32::consts::{FRAC_PI_2, PI};

/// Only his own camera and lamps look at this layer.
const STUDIO: usize = 2;
/// Where the studio is. Nothing else is on its layer, so this only has to be somewhere numbers are fine.
const FLOOR: Vec3 = Vec3::new(0.0, 0.0, 0.0);
/// The picture, wide and high for its height in pixels.
const SHAPE: f32 = 0.625;

pub struct FigurePlugin;

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Turned>()
            .init_resource::<Lit>()
            .init_resource::<Dressed>()
            .add_systems(Startup, build.in_set(crate::StartupSet::Late))
            .add_systems(Update, (find_bones, light, (put_on, arm), keep_in, size_up, come_up).chain())
            .add_systems(PostUpdate, pose.before(TransformSystems::Propagate));
    }
}

/// The picture he's drawn into.
#[derive(Resource)]
pub struct Portrait(pub Handle<Image>);

/// Who he's dressed as while there's no game going: whoever's in the save, on the front screens.
#[derive(Resource, Default)]
pub struct Dressed {
    pub up: bool,
    pub inv: Option<Inventory>,
}

/// What he has on.
#[derive(bevy::ecs::system::SystemParam)]
struct Wearing<'w> {
    own: Res<'w, Inventory>,
    other: Res<'w, Dressed>,
}

impl Wearing<'_> {
    fn get(&self) -> &Inventory {
        self.other.inv.as_ref().filter(|_| self.other.up).unwrap_or(&self.own)
    }
}

/// Whether the studio's in use: while you're looking, and for a moment as the game loads, dressed
/// as you are, so that everything it takes to draw him is ready before you first look.
#[derive(Resource, Default)]
struct Lit(bool);

/// Frames of being drawn while the game loads.
const REHEARSAL: u32 = 90;

fn light(mode: Res<UiMode>, figures: Query<&Figure>, inv: Option<Res<Inventory>>, a: Option<Res<ScavAssets>>, mut done: Local<u32>, mut lit: ResMut<Lit>, other: Res<Dressed>) {
    let ready = a.is_some() && inv.is_some() && figures.iter().any(|f| f.bones.is_some());
    let rehearsing = ready && *done < REHEARSAL;
    *done += rehearsing as u32;
    lit.0 = *mode == UiMode::Inventory || rehearsing || other.up;
}

/// Which way he's facing, how fast he's still turning from the last push, and whether he's held.
#[derive(Resource)]
struct Turned {
    yaw: f32,
    spin: f32,
    held: bool,
}

impl Default for Turned {
    fn default() -> Self {
        Self { yaw: PI + 0.42, spin: 0.0, held: false }
    }
}

/// Everything in the studio hangs from this.
#[derive(Component)]
struct Studio;

#[derive(Component, Default)]
struct Figure {
    bones: Option<([Entity; N], Skeleton)>,
    worn: Outfit,
}

#[derive(Component)]
struct Gear;

/// The gun in his hands, and the one on his back.
#[derive(Component)]
struct Arms {
    slung: bool,
    is: Option<(ItemId, Vec<ItemId>)>,
}

/// His picture on a screen, dark until he's there to be seen.
#[derive(Component)]
struct Screen;

fn come_up(figures: Query<&Figure>, time: Res<Time<Real>>, mut up: Local<f32>, mut all: Query<&mut ImageNode, With<Screen>>) {
    if figures.iter().any(|f| f.bones.is_some()) {
        *up = (*up + time.delta_secs().min(0.05) * 1.6).min(1.6);
    }
    let a = (*up - 0.6).max(0.0);
    for mut i in &mut all {
        if i.color.alpha() != a {
            i.color.set_alpha(a);
        }
    }
}

/// The camera that draws him.
#[derive(Component)]
pub struct Eye;

/// For finding the camera that's out in the world, and not this one.
pub type InTheWorld = (With<Camera3d>, Without<Eye>);

fn picture(size: UVec2) -> Image {
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(extent, TextureDimension::D2, TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    img.sampler = ImageSampler::linear();
    img
}

/// The brightest a lamp gets in `soft_boxes`, which can't hold more than 1.
const BRIGHT: f32 = 2.4;

/// What the lamps look like from where he stands, for his gun and his buckles to shine with: a big
/// soft box over him to the left, a narrow one behind to the right, and a dark floor.
fn soft_boxes() -> Image {
    const S: usize = 32;
    let glow = |d: Vec3| {
        let lamp = |at: Vec3, tight: f32| d.dot(at.normalize()).max(0.0).powf(tight);
        let sky = Vec3::new(0.20, 0.215, 0.24) * (0.30 + 0.70 * smooth(-0.35, 0.8, d.y));
        sky + Vec3::new(1.0, 0.94, 0.84) * 1.5 * lamp(Vec3::new(-0.7, 0.9, 0.8), 7.0) + Vec3::new(0.66, 0.80, 1.0) * 1.7 * lamp(Vec3::new(0.9, 0.35, -0.7), 12.0)
    };
    let mut data = Vec::with_capacity(S * S * 6 * 4);
    for face in 0..6 {
        for y in 0..S {
            for x in 0..S {
                let (u, v) = ((x as f32 + 0.5) / S as f32 * 2.0 - 1.0, (y as f32 + 0.5) / S as f32 * 2.0 - 1.0);
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                };
                let c = glow(d.normalize());
                let c = Color::linear_rgb(c.x / BRIGHT, c.y / BRIGHT, c.z / BRIGHT).to_srgba().to_u8_array();
                data.extend_from_slice(&c);
            }
        }
    }
    let mut img = Image::new(Extent3d { width: S as u32, height: S as u32, depth_or_array_layers: 6 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img.sampler = ImageSampler::linear();
    img
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The studio's floor and its back wall, one running into the other in a curve, so there's nothing
/// behind him to see but light falling off.
fn backdrop() -> Mesh {
    const WIDE: f32 = 7.0;
    const BEND: (f32, f32) = (-1.6, 1.7);
    // (out from the wall, up, and which way it faces), from the front to the top.
    let mut line = vec![(3.5, 0.0, 0.0)];
    line.extend((0..=12).map(|i| {
        let a = i as f32 / 12.0 * FRAC_PI_2;
        (BEND.0 - BEND.1 * a.sin(), BEND.1 * (1.0 - a.cos()), a)
    }));
    line.push((BEND.0 - BEND.1, 5.0, FRAC_PI_2));
    let (mut pos, mut nor, mut uv, mut idx) = (vec![], vec![], vec![], vec![]);
    for (i, (z, y, a)) in line.iter().enumerate() {
        for x in [-WIDE, WIDE] {
            pos.push([x, *y, *z]);
            nor.push([0.0, a.cos(), a.sin()]);
            uv.push([x, i as f32]);
        }
        if i > 0 {
            let n = i as u32 * 2;
            idx.extend([n - 2, n - 1, n + 1, n - 2, n + 1, n]);
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
}

fn build(mut commands: Commands, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let own = RenderLayers::layer(STUDIO);
    let portrait = images.add(picture(UVec2::new(592, 800)));
    let cube = images.add(soft_boxes());
    commands
        .spawn((Name::new("Studio"), Studio, Transform::from_translation(FLOOR), Visibility::Hidden))
        .with_children(|s| {
            let cloth = StandardMaterial { base_color: Color::linear_rgb(0.013, 0.0145, 0.0135), perceptual_roughness: 0.92, reflectance: 0.25, ..default() };
            s.spawn((Mesh3d(meshes.add(backdrop())), MeshMaterial3d(mats.add(cloth)), Transform::default(), NotShadowCaster));
            // The models face +Z.
            s.spawn((Figure::default(), Transform::default(), Visibility::Inherited)).with_child((WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset("characters/soldier_05.glb"))), Transform::from_rotation(Quat::from_rotation_y(PI))));
            for slung in [false, true] {
                s.spawn((Arms { slung, is: None }, Transform::default(), Visibility::Inherited));
            }
            // A warm lamp from high on the left, a cool one behind to draw his edges, and a little
            // from low in front so nothing's black.
            for (at, colour, lux, shadows) in [(Vec3::new(-2.4, 3.6, 3.0), Color::srgb(1.0, 0.93, 0.82), 5200.0, true), (Vec3::new(2.6, 2.2, -2.8), Color::srgb(0.70, 0.83, 1.0), 6800.0, false), (Vec3::new(2.2, 0.9, 3.0), Color::srgb(0.84, 0.90, 1.0), 1100.0, false)] {
                s.spawn((
                    DirectionalLight { color: colour, illuminance: lux, shadow_maps_enabled: shadows, ..default() },
                    CascadeShadowConfigBuilder { num_cascades: 1, first_cascade_far_bound: 8.0, maximum_distance: 8.0, ..default() }.build(),
                    Transform::from_translation(at).looking_at(Vec3::Y, Vec3::Y),
                    own.clone(),
                ));
            }
        });
    commands.spawn((
        (Name::new("Portrait camera"), Eye, own),
        (Camera3d::default(), Camera { order: -2, is_active: false, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() }, RenderTarget::Image(portrait.clone().into())),
        (Hdr, Msaa::Off, Tonemapping::AgX, DebandDither::Disabled, Exposure { ev100: 9.6 }),
        (DepthPrepass, NormalPrepass, DeferredPrepass),
        Projection::from(PerspectiveProjection { fov: 21f32.to_radians(), near: 0.1, far: 30.0, ..default() }),
        EnvironmentMapLight { diffuse_map: cube.clone(), specular_map: cube, intensity: 900.0 * BRIGHT, ..default() },
        Transform::from_xyz(0.0, 1.12, 5.25).looking_at(Vec3::new(0.0, 0.93, 0.0), Vec3::Y),
    ));
    commands.insert_resource(Portrait(portrait));
}

fn find_bones(mut figures: Query<(Entity, &mut Figure)>, children: Query<&Children>, names: Query<&Name>, places: Query<(Option<&ChildOf>, &Transform)>) {
    for (e, mut f) in &mut figures {
        if f.bones.is_none() {
            f.bones = limbs::bones_of(e, &children, &names, |b| places.get(b).ok().map(|(p, t)| (p.map(|p| p.parent()), *t)));
        }
    }
}

/// The vest, the pack and the helmet you have on.
fn put_on(mut commands: Commands, lit: Res<Lit>, inv: Wearing, a: Option<Res<ScavAssets>>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, meshes: Res<Assets<bevy::gltf::GltfMesh>>, mut figures: Query<&mut Figure>, children: Query<&Children>, on: Query<(), With<Gear>>) {
    let Some(g) = a.as_ref().filter(|_| lit.0).and_then(|a| a.worn(&gltfs)) else { return };
    for mut f in &mut figures {
        let now = outfit(inv.get());
        let Some((bones, _)) = f.bones.as_ref().filter(|_| f.worn != now) else { continue };
        let (chest, head) = (bones[SPINE2], bones[HEAD]);
        for old in children.iter_descendants(chest).filter(|c| on.contains(*c)) {
            commands.entity(old).despawn();
        }
        for id in now.into_iter().flatten() {
            let bone = if on_head(id) { head } else { chest };
            for (mesh, mat) in worn_parts(id, g, &meshes, &server) {
                commands.spawn((Gear, Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), ChildOf(bone)));
            }
        }
        f.worn = now;
    }
}

/// The gun he's holding, and the one that goes on his back.
fn guns(inv: &Inventory) -> [Option<(ItemId, Vec<ItemId>)>; 2] {
    let gun = |s: Slot| inv.slot(s).filter(|i| HandKind::from_item(i.id).is_gun());
    let all = [gun(Slot::Primary), gun(Slot::Secondary), gun(Slot::Sidearm)];
    let held = all.iter().flatten().find(|i| inv.hands == Some(i.uid)).or(all.iter().flatten().next()).copied();
    let back = all[..2].iter().flatten().find(|i| held.is_none_or(|h| h.uid != i.uid)).copied();
    [held, back].map(|i| i.map(|i| (i.id, i.mods.clone())))
}

fn arm(mut commands: Commands, lit: Res<Lit>, inv: Wearing, a: Option<Res<ScavAssets>>, mut arms: Query<(Entity, &mut Arms)>) {
    let Some(a) = a.filter(|_| lit.0) else { return };
    let want = guns(inv.get());
    for (e, mut g) in &mut arms {
        let want = &want[g.slung as usize];
        if g.is == *want {
            continue;
        }
        commands.entity(e).despawn_children();
        if let Some((id, mods)) = want {
            commands.entity(e).with_children(|c| a.arm(c, *id, mods));
        }
        g.is = want.clone();
    }
}

/// Models arrive a piece at a time: whatever turns up in the studio stays in it.
fn keep_in(mut commands: Commands, lit: Res<Lit>, studios: Query<Entity, With<Studio>>, children: Query<&Children>, stray: Query<(), (With<Mesh3d>, Without<RenderLayers>)>) {
    if !lit.0 {
        return;
    }
    for s in &studios {
        for m in children.iter_descendants(s).filter(|m| stray.contains(*m)) {
            commands.entity(m).insert((RenderLayers::layer(STUDIO), NoFrustumCulling));
        }
    }
}

/// Lights on and camera running while you're looking, at twice the pixels it's shown at.
fn size_up(lit: Res<Lit>, other: Res<Dressed>, windows: Query<&Window>, portrait: Res<Portrait>, mut images: ResMut<Assets<Image>>, mut studios: Query<&mut Visibility, With<Studio>>, mut eyes: Query<&mut Camera, With<Eye>>) {
    let on = lit.0;
    for mut v in &mut studios {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut c in &mut eyes {
        if c.is_active != on {
            c.is_active = on;
        }
    }
    let Some(w) = windows.iter().next().filter(|_| on) else { return };
    // (It's shown at 0.43 of the window's height: twice that; even, so it halves cleanly.)
    // (On the front screens he's most of the height of it.)
    let part = if other.up { 1.1 } else { 0.86 };
    let high = (w.physical_height() as f32 * part / 32.0).round().clamp(12.0, 60.0) as u32 * 32;
    let size = UVec2::new((high as f32 * SHAPE / 2.0).round() as u32 * 2, high);
    if images.get(&portrait.0).is_some_and(|i| i.size() != size) {
        let _ = images.insert(&portrait.0, picture(size));
    }
}

#[allow(clippy::type_complexity)]
fn pose(
    time: Res<Time<Real>>,
    lit: Res<Lit>,
    inv: Wearing,
    mut turned: ResMut<Turned>,
    mut figures: Query<(&Figure, &mut Transform), Without<Arms>>,
    mut arms: Query<(&Arms, &mut Transform), Without<Figure>>,
    mut places: Query<&mut Transform, (Without<Figure>, Without<Arms>)>,
    mut m: Local<Motion>,
) {
    if !lit.0 {
        turned.held = false;
        return;
    }
    let dt = time.delta_secs().min(0.05);
    if !turned.held {
        turned.yaw += turned.spin * dt;
        turned.spin *= (-3.2 * dt).exp();
    }
    let inv = inv.get();
    let [held, _] = guns(inv);
    let kind = held.as_ref().map_or(HandKind::Empty, |(id, _)| HandKind::from_item(*id));
    let t = time.elapsed_secs();
    let c = Cue {
        dt,
        step: true,
        hold: if held.is_some() { Hold::Carry } else { Hold::Holster },
        gun: if held.is_some() { kind } else { HandKind::Rifle },
        // Across the body, muzzle down and to his left, as you'd stand about with one.
        carry: if kind.is_handgun() { (Vec3::new(0.03, -0.30, -0.30), 0.16, -0.62) } else { (Vec3::new(0.13, -0.22, -0.21), 0.72, -0.46) },
        look: Vec2::new((t * 0.31).sin() * 0.16 + (t * 0.13).sin() * 0.12, (t * 0.23).sin() * 0.05),
        ..default()
    };
    let turn = Quat::from_rotation_y(turned.yaw);
    for (f, mut tr) in &mut figures {
        let Some((bones, rest)) = &f.bones else { continue };
        tr.rotation = turn;
        let mut sk = rest.clone();
        let gun = limbs::solve(&mut m, &mut sk, &c, &|_| 0.0);
        for (b, (r, p)) in bones.iter().zip(sk.local) {
            if let Ok(mut t) = places.get_mut(*b) {
                (t.rotation, t.translation) = (r, p);
            }
        }
        for (a, mut t) in &mut arms {
            *t = if a.slung {
                // Muzzle down across his back, clear of a pack if he has one.
                let out = if inv.backpack.is_some() { 0.36 } else { 0.21 };
                let chest = sk.pos(SPINE2);
                let lie = Quat::from_rotation_z(-0.62) * Quat::from_rotation_x(-FRAC_PI_2) * Quat::from_rotation_z(FRAC_PI_2);
                Transform { translation: turn * (chest + Vec3::new(0.02, 0.05, out)), rotation: turn * lie, ..default() }
            } else {
                Transform { translation: turn * gun.1, rotation: turn * gun.0, ..default() }
            };
        }
    }
}

/// His picture, for the character screen. Push him round with the mouse.
pub fn show(p: &mut ChildSpawnerCommands, portrait: Option<&Portrait>, over: Option<Color>) {
    let Some(portrait) = portrait else { return };
    p.spawn((Screen, ImageNode::new(portrait.0.clone()).with_color(Color::WHITE.with_alpha(0.0)), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }))
        .observe(|ev: On<PointerDrag>, mut t: ResMut<Turned>, time: Res<Time>| {
            let by = ev.delta.x * 0.0095;
            t.yaw += by;
            t.spin = t.spin * 0.6 + by / time.delta_secs().max(0.004) * 0.4;
        })
        .observe(|_: On<PointerDragStart>, mut t: ResMut<Turned>| {
            (t.held, t.spin) = (true, 0.0);
        })
        .observe(|_: On<PointerDragEnd>, mut t: ResMut<Turned>| {
            t.held = false;
            t.spin = t.spin.clamp(-6.0, 6.0);
        });
    let all = Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() };
    if let Some(dark) = over {
        // Standing in the dark of the screen itself: the picture has no edges.
        let clear = dark.with_alpha(0.0);
        let stops = |a: f32, b: f32, c: f32, d: f32| vec![ColorStop::percent(dark, a), ColorStop::percent(clear, b), ColorStop::percent(clear, c), ColorStop::percent(dark, d)];
        for fade in [LinearGradient::to_right(stops(1.0, 34.0, 66.0, 99.0)), LinearGradient::to_bottom(stops(1.0, 14.0, 80.0, 99.0))] {
            p.spawn((all.clone(), Pickable::IGNORE, BackgroundGradient::from(fade)));
        }
        return;
    }
    // The light's on him, and falls away to the edges.
    p.spawn((
        all,
        Pickable::IGNORE,
        BackgroundGradient::from(RadialGradient {
            shape: RadialGradientShape::FarthestCorner,
            stops: vec![ColorStop::percent(Color::srgba(0.02, 0.025, 0.022, 0.0), 42.0), ColorStop::percent(Color::srgba(0.02, 0.025, 0.022, 0.86), 100.0)],
            ..default()
        }),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Item;

    #[test]
    fn he_holds_what_you_hold_and_slings_the_other() {
        let mut inv = Inventory::starter();
        inv.slots = Default::default();
        assert_eq!(guns(&inv), [None, None]);
        let _ = inv.equip(Slot::Primary, Item::new(ItemId::Rifle, 1));
        let _ = inv.equip(Slot::Secondary, Item::new(ItemId::Mr133, 1));
        let _ = inv.equip(Slot::Sidearm, Item::new(ItemId::Makarov, 1));
        let ids = |inv: &Inventory| guns(inv).map(|g| g.map(|g| g.0));
        assert_eq!(ids(&inv), [Some(ItemId::Rifle), Some(ItemId::Mr133)]);
        inv.hands = inv.slot(Slot::Secondary).map(|i| i.uid);
        assert_eq!(ids(&inv), [Some(ItemId::Mr133), Some(ItemId::Rifle)]);
        inv.hands = inv.slot(Slot::Sidearm).map(|i| i.uid);
        assert_eq!(ids(&inv), [Some(ItemId::Makarov), Some(ItemId::Rifle)]);
    }
}
