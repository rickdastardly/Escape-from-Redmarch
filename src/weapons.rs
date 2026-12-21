//! Weapons and tools held in first person: view models, ADS, recoil, magazines, reloads,
//! hitscan ballistics, melee harvesting, and the visual effects that go with them.

use crate::{
    audio::{Sfx, SfxKind},
    Notify, UiMode, WorldRng,
    ai::{Scav, hit_scav},
    items::{Inventory, Item, ItemId},
    physics::{ColKind, Colliders, ray_capsule},
    player::{Player, PlayerCamera, Vitals},
    sky::ExposureState,
    terrain::Terrain,
    world::{ResourceNode, WorldAssets, harvest_hit},
};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use rand::Rng;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HandKind {
    Empty,
    /// The modular AKM (guns.rs).
    Rifle,
    /// The P38 service pistol.
    Pistol,
    Hatchet,
    Pickaxe,
    // The downloaded guns (arsenal.rs).
    Ak74m,
    Aks74u,
    Mr133,
    Vss,
    Makarov,
}

impl HandKind {
    pub fn from_item(id: ItemId) -> Self {
        match id {
            ItemId::Rifle => HandKind::Rifle,
            ItemId::Pistol => HandKind::Pistol,
            ItemId::Hatchet => HandKind::Hatchet,
            ItemId::Pickaxe => HandKind::Pickaxe,
            ItemId::Ak74m => HandKind::Ak74m,
            ItemId::Aks74u => HandKind::Aks74u,
            ItemId::Mr133 => HandKind::Mr133,
            ItemId::Vss => HandKind::Vss,
            ItemId::Makarov => HandKind::Makarov,
            _ => HandKind::Empty,
        }
    }
    pub fn is_gun(self) -> bool {
        !matches!(self, HandKind::Empty | HandKind::Hatchet | HandKind::Pickaxe)
    }
    pub fn is_handgun(self) -> bool {
        matches!(self, HandKind::Pistol | HandKind::Makarov)
    }
}

struct GunStats {
    interval: f32,
    /// Per pellet for a shotgun.
    damage: f32,
    spread_hip: f32,
    spread_ads: f32,
    recoil: f32,
    /// A full magazine change, or for a tube-fed shotgun the time to start loading.
    reload: f32,
    ads_fov: f32,
    /// Has a full-auto setting (B switches).
    auto: bool,
    pellets: u32,
    /// Cone of the shot pattern, degrees.
    pellet_spread: f32,
    /// Tube-fed: seconds per shell loaded.
    per_shell: f32,
}

const BASE: GunStats = GunStats { interval: 0.14, damage: 28.0, spread_hip: 1.9, spread_ads: 0.45, recoil: 1.5, reload: 1.8, ads_fov: 60.0, auto: false, pellets: 1, pellet_spread: 0.0, per_shell: 0.0 };

fn gun(kind: HandKind) -> GunStats {
    match kind {
        // AKM, 7.62x39, 600 rpm.
        HandKind::Rifle => GunStats { interval: 0.1, damage: 42.0, spread_hip: 2.6, spread_ads: 0.22, recoil: 0.95, reload: 2.6, ads_fov: 50.0, auto: true, ..BASE },
        // AK-74M, 5.45x39, 650 rpm: less punch than 7.62 but much softer recoil.
        HandKind::Ak74m => GunStats { interval: 0.092, damage: 37.0, spread_hip: 2.4, spread_ads: 0.18, recoil: 0.7, reload: 2.5, ads_fov: 50.0, auto: true, ..BASE },
        // AKS-74U, 700 rpm, short barrel: looser and jumpier, with a red dot.
        HandKind::Aks74u => GunStats { interval: 0.086, damage: 33.0, spread_hip: 2.2, spread_ads: 0.32, recoil: 0.85, reload: 2.3, ads_fov: 54.0, auto: true, ..BASE },
        // VSS, 9x39 subsonic, 900 rpm on auto with a 10-round magazine.
        HandKind::Vss => GunStats { interval: 0.067, damage: 52.0, spread_hip: 2.3, spread_ads: 0.2, recoil: 1.05, reload: 2.2, ads_fov: 48.0, auto: true, ..BASE },
        // MR-133 pump, 8 pellets of 8.5 mm buckshot.
        HandKind::Mr133 => GunStats { interval: 0.85, damage: 17.0, spread_hip: 1.4, spread_ads: 0.4, recoil: 3.4, reload: 0.35, ads_fov: 58.0, pellets: 8, pellet_spread: 2.4, per_shell: 0.5, ..BASE },
        // PM, 9x18.
        HandKind::Makarov => GunStats { interval: 0.15, damage: 25.0, spread_hip: 2.0, spread_ads: 0.5, recoil: 1.6, reload: 1.7, ..BASE },
        // P38 service pistol, 9x19.
        _ => BASE,
    }
}

/// Whether a gun has a full-auto setting.
pub fn can_auto(id: ItemId) -> bool {
    let k = HandKind::from_item(id);
    k.is_gun() && gun(k).auto
}

/// Damage per hit (per shot for a shotgun), rounds per minute, hip and aimed spread (degrees)
/// and reload time (s) of a gun item, for the inventory's examine panel.
pub fn gun_info(id: ItemId) -> Option<(f32, f32, f32, f32, f32)> {
    let kind = HandKind::from_item(id);
    if !kind.is_gun() {
        return None;
    }
    let g = gun(kind);
    let reload = if g.per_shell > 0.0 { g.reload + g.per_shell * id.magazine().map_or(1, |(c, _)| c) as f32 } else { g.reload };
    Some((g.damage * g.pellets as f32, 60.0 / g.interval, g.spread_hip, g.spread_ads, reload))
}

#[derive(Resource)]
pub struct Hands {
    pub kind: HandKind,
    pub auto: bool,
    pub ads: f32,
    pub cooldown: f32,
    pub reload: Option<f32>,
    pub swing: Option<(f32, bool)>,
    pub kick: f32,
    pub sway: Vec2,
    pub raise: f32,
    pub flash: f32,
    pub empty_click: bool,
    /// Lets the showcase camera hold aim without a mouse.
    pub force_ads: bool,
}

impl Default for Hands {
    fn default() -> Self {
        Self { kind: HandKind::Empty, auto: true, ads: 0.0, cooldown: 0.0, reload: None, swing: None, kick: 0.0, sway: Vec2::ZERO, raise: 0.0, flash: 0.0, empty_click: false, force_ads: false }
    }
}

#[derive(Component)]
pub struct ViewRoot;

#[derive(Component)]
pub struct ViewModel(pub HandKind);

#[derive(Component)]
pub struct Muzzle;

/// The pistol's slide, which snaps back when a round goes off.
#[derive(Component)]
pub struct PistolSlide;

#[derive(Component)]
pub struct MuzzleFlash;

#[derive(Component)]
pub struct Tracer {
    pub dir: Vec3,
    pub left: f32,
}

#[derive(Component)]
pub struct Particle {
    pub vel: Vec3,
    pub life: f32,
}

#[derive(Component)]
pub struct ShortLight(pub f32);

#[derive(Message, Clone, Copy)]
pub struct Gunshot {
    pub pos: Vec3,
    pub by_player: bool,
    /// Where a scav's bullet passed close to the player's head without hitting, for the crack.
    pub crack: Option<Vec3>,
}

#[derive(Clone, Copy)]
pub enum Surface {
    Dirt,
    Wood,
    Stone,
    Flesh,
}

#[derive(Resource)]
pub struct FxAssets {
    /// A muzzle flash: a star-burst card across the muzzle and two flame fins along the barrel,
    /// soft-edged, glowing and added onto what's behind.
    flash_face: Handle<Mesh>,
    flash_fin: Handle<Mesh>,
    flash_face_mat: Handle<StandardMaterial>,
    flash_fin_mat: Handle<StandardMaterial>,
    tracer: Handle<Mesh>,
    tracer_mat: Handle<StandardMaterial>,
    chip: Handle<Mesh>,
    dirt: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    flesh: Handle<StandardMaterial>,
}

pub struct WeaponsPlugin;

impl Plugin for WeaponsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hands>()
            .add_message::<Gunshot>()
            .add_systems(Startup, (setup_fx, spawn_view_models).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (select_weapon, aim_and_fire, melee.run_if(not_building)).chain().run_if(crate::in_play).run_if(crate::guns::panel_closed))
            .add_systems(Update, (sync_hands, animate_view_model, update_fx));
    }
}

/// In build mode the left mouse button places pieces and R rotates them, so guns and tools stay
/// lowered and quiet.
fn not_building(b: Res<crate::building::BuildState>) -> bool {
    !b.active
}

/// A soft glow shape for an additive effect card: white, with the shape in alpha (additive
/// blending multiplies colour by alpha).
fn glow_image(size: u32, shape: impl Fn(f32, f32) -> f32) -> Image {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for j in 0..size {
        for i in 0..size {
            let (u, v) = ((i as f32 + 0.5) / size as f32, (j as f32 + 0.5) / size as f32);
            let a = (shape(u, v).clamp(0.0, 1.0) * 255.0) as u8;
            px.extend_from_slice(&[255, 255, 255, a]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        px,
        bevy::render::render_resource::TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

fn setup_fx(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let solid = |c: Color, mats: &mut Assets<StandardMaterial>| mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.9, ..default() });
    // Seen down the barrel: a hot core with five spikes, fading out well inside the card.
    let star = glow_image(64, |u, v| {
        let (x, y) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
        let r = (x * x + y * y).sqrt();
        let a = y.atan2(x);
        let core = (-(r / 0.38).powi(2)).exp();
        let spikes = (0.5 + 0.5 * (a * 5.0 + 0.4).cos()).powf(6.0) * (1.0 - r).max(0.0).powf(1.2);
        (core + spikes * 0.9) * (1.0 - r).clamp(0.0, 1.0).powf(0.5)
    });
    // Side on: a flame tongue, widest just out of the muzzle (u = 0) and tapering to its tip.
    let tongue = glow_image(64, |u, v| {
        let y = (v * 2.0 - 1.0).abs();
        let width = 0.9 * (u * 5.0).min(1.0).sqrt() * (1.0 - u).powf(0.9);
        let edge = 1.0 - ((y - width * 0.35) / (width * 0.65 + 1e-3)).clamp(0.0, 1.0);
        edge * edge * (1.0 - u).powf(1.3) * (u * 12.0).min(1.0)
    });
    let glow = |tex: Image, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>| {
        mats.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::rgb(5.0, 2.7, 0.95)),
            base_color_texture: Some(images.add(tex)),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    commands.insert_resource(FxAssets {
        flash_face: meshes.add(Rectangle::new(0.22, 0.22)),
        flash_fin: meshes.add(Rectangle::new(0.32, 0.13)),
        flash_face_mat: glow(star, &mut mats, &mut images),
        flash_fin_mat: glow(tongue, &mut mats, &mut images),
        tracer: meshes.add(Cuboid::new(0.018, 0.018, 1.0)),
        tracer_mat: mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(9.0, 5.0, 1.6)), unlit: true, ..default() }),
        chip: meshes.add(Cuboid::new(0.035, 0.035, 0.035)),
        dirt: solid(Color::srgb(0.22, 0.17, 0.12), &mut mats),
        wood: solid(Color::srgb(0.55, 0.42, 0.28), &mut mats),
        stone: solid(Color::srgb(0.5, 0.5, 0.48), &mut mats),
        flesh: solid(Color::srgb(0.25, 0.02, 0.02), &mut mats),
    });
}

fn spawn_view_models(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cam: Query<Entity, With<PlayerCamera>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    fx: Res<FxAssets>,
) {
    use crate::guns::{AK_KIT, AK_MUZZLE, AK_NOTCH_Z, ARMS_PISTOL, ARMS_RIFLE, ARMS_TOOL, GunKit, PlayerRifle, ViewArms};
    let Ok(cam) = cam.single() else { return };
    let scene = |path: &'static str| WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path)));

    let root = commands.spawn((ViewRoot, Transform::default(), Visibility::default())).id();
    commands.entity(cam).add_child(root);

    let spawn_flash = |p: &mut ChildSpawnerCommands, at: Vec3| {
        p.spawn((Muzzle, Transform::from_translation(at), Visibility::default())).with_children(|f| {
            for (mesh, mat, t) in flash_parts(&fx) {
                f.spawn((MuzzleFlash, Mesh3d(mesh), MeshMaterial3d(mat), t.with_scale(Vec3::splat(0.9)), Visibility::Hidden, NotShadowCaster, NotShadowReceiver));
            }
        });
    };

    // Assault rifle: the modular AKM kit, sight line along local -Z at y = 0, with the soldier's
    // arms posed on its grip and handguard.
    let rifle = commands.spawn((ViewModel(HandKind::Rifle), Transform::default(), Visibility::Hidden)).id();
    commands.entity(root).add_child(rifle);
    commands.entity(rifle).with_children(|p| {
        p.spawn((PlayerRifle, GunKit::classic(), scene(AK_KIT), Transform::from_xyz(0.0, 0.0, AK_NOTCH_Z))).with_child(crate::guns::red_dot_mount());
        p.spawn((ViewArms, scene(ARMS_RIFLE), Transform::default()));
        spawn_flash(p, AK_MUZZLE + Vec3::Z * AK_NOTCH_Z);
    });

    // Pistol.
    let pistol = commands.spawn((ViewModel(HandKind::Pistol), Transform::default(), Visibility::Hidden)).id();
    commands.entity(root).add_child(pistol);
    // A photo-scanned wartime service pistol: frame, slide (which kicks back when it fires),
    // hammer, trigger and a magazine seated in the grip.
    let pistol_mat = mats.add(crate::models::material(&crate::models::SERVICE_PISTOL.tex, &mut images, Color::srgb(0.62, 0.63, 0.66)));
    let place = crate::models::service_pistol_place(-0.30);
    commands.entity(pistol).with_children(|p| {
        p.spawn((ViewArms, scene(ARMS_PISTOL), Transform::default()));
        for (name, mesh) in crate::models::parts_placed(&crate::models::SERVICE_PISTOL, place, |n| n.ends_with("_a") || n.ends_with("magazine_loaded")) {
            // The magazine sits beside the gun in the file; slide it home into the grip.
            let mesh = if name.ends_with("magazine_loaded") { mesh.translated_by(place.transform_vector3(Vec3::X * 0.1)) } else { mesh };
            let mut e = p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(pistol_mat.clone()), Transform::default(), NotShadowCaster));
            if name.ends_with("slide_a") {
                e.insert(PistolSlide);
            }
        }
        spawn_flash(p, crate::models::service_pistol_muzzle(-0.30));
    });

    // The downloaded guns: each normalised to grip space, placed so its grip lands where the
    // AKM's (or the service pistol's) is, so the same posed arms hold it.
    for m in crate::arsenal::MODELS {
        let vm = commands.spawn((ViewModel(m.kind), Transform::default(), Visibility::Hidden)).id();
        commands.entity(root).add_child(vm);
        let grip = m.grip();
        commands.entity(vm).with_children(|p| {
            p.spawn((scene(m.path), Transform::from_translation(grip)));
            p.spawn((ViewArms, scene(if m.kind.is_handgun() { ARMS_PISTOL } else { ARMS_RIFLE }), Transform::default()));
            spawn_flash(p, grip + m.muzzle);
        });
    }

    // Hatchet and pickaxe share a right hand. Both are photo-scanned; the hand closes on the
    // bottom of the handle (y = -0.08) with the blade or pick facing away (-z).
    let tools = [
        // Hatchet: handle along +y, blade towards +z in the file. A little bigger than the scan
        // (29 cm), which reads as a toy in first person.
        (HandKind::Hatchet, &crate::models::HATCHET, Mat4::from_translation(Vec3::Y * 0.004) * Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_scale(Vec3::splat(1.35))),
        // Pickaxe: head across x in the file; turn it so one point faces forward. Shortened from
        // 1.1 m so the head stays in view.
        (HandKind::Pickaxe, &crate::models::PICKAXE, Mat4::from_translation(Vec3::Y * 0.15) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2) * Mat4::from_scale(Vec3::splat(0.65))),
    ];
    for (kind, src, place) in tools {
        let vm = commands.spawn((ViewModel(kind), Transform::default(), Visibility::Hidden)).id();
        commands.entity(root).add_child(vm);
        let mat = mats.add(crate::models::material(&src.tex, &mut images, Color::WHITE));
        commands.entity(vm).with_children(|p| {
            p.spawn((ViewArms, scene(ARMS_TOOL), Transform::default()));
            for (_, mesh) in crate::models::parts_placed(src, place, |_| true) {
                p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), Transform::default(), NotShadowCaster));
            }
        });
    }
}

fn hip_pose(kind: HandKind) -> Transform {
    match kind {
        HandKind::Rifle | HandKind::Ak74m | HandKind::Aks74u | HandKind::Mr133 | HandKind::Vss => Transform::from_xyz(0.13, -0.11, -0.32).with_rotation(Quat::from_rotation_y(0.04)),
        HandKind::Pistol | HandKind::Makarov => Transform::from_xyz(0.11, -0.10, -0.22),
        HandKind::Hatchet => Transform::from_xyz(0.22, -0.32, -0.42).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.25, 0.25, -0.35)),
        // The pickaxe is long: lean it forward and in towards the middle so the head is in view.
        HandKind::Pickaxe => Transform::from_xyz(0.22, -0.34, -0.40).with_rotation(Quat::from_euler(EulerRot::XYZ, -0.45, 0.3, 0.22)),
        HandKind::Empty => Transform::from_xyz(0.0, -1.0, 0.0),
    }
}

fn ads_pose(kind: HandKind, dot: bool) -> Transform {
    match kind {
        // The kit sits AK_NOTCH_Z behind this frame. Put the rear sight notch 0.46 m in front of
        // the eye, so the eye is over the stock about 12 cm behind the receiver (cheek weld).
        // With a red dot fitted the eye rises to look through it instead.
        HandKind::Rifle if dot => Transform::from_translation(-crate::guns::DOT_LINE + Vec3::Z * (-0.46 - crate::guns::AK_NOTCH_Z)),
        HandKind::Rifle => Transform::from_xyz(0.0, 0.0, -0.46 - crate::guns::AK_NOTCH_Z),
        HandKind::Pistol => Transform::from_xyz(0.0, 0.0, -0.12),
        k => crate::arsenal::model(k).map(|m| m.ads_pose()).unwrap_or_else(|| hip_pose(kind)),
    }
}

/// Keep `Hands` in step with what the inventory says is in your hands.
fn sync_hands(mut hands: ResMut<Hands>, inv: Res<Inventory>, mut vms: Query<(&ViewModel, &mut Visibility)>) {
    let kind = inv.hand_item().map(|i| HandKind::from_item(i.id)).unwrap_or(HandKind::Empty);
    if kind != hands.kind {
        hands.kind = kind;
        hands.raise = 0.0;
        hands.reload = None;
        hands.swing = None;
        hands.ads = 0.0;
    }
    for (vm, mut vis) in &mut vms {
        *vis = if vm.0 == kind { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Number keys draw what's equipped in each slot (pressing again puts it away). An empty slot
/// takes the first thing that fits from your bags first.
fn select_weapon(keys: Res<ButtonInput<KeyCode>>, binds: Res<crate::settings::Binds>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>) {
    use crate::{items::Slot, settings::Action};
    let pick = [(Action::Rifle, Slot::Primary), (Action::Secondary, Slot::Secondary), (Action::Pistol, Slot::Sidearm), (Action::Hatchet, Slot::Axe), (Action::Pickaxe, Slot::Pick)];
    for (k, s) in pick {
        if binds.just_pressed(&keys, k) {
            inv.equip_from_grids(s);
            match inv.slot(s).map(|i| i.uid) {
                Some(uid) => inv.hands = if inv.hands == Some(uid) { None } else { Some(uid) },
                None => {
                    notify.write(Notify(format!("Nothing in your {} slot", s.label().to_lowercase())));
                }
            }
        }
    }
    if binds.just_pressed(&keys, crate::settings::Action::Holster) {
        inv.hands = None;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn aim_and_fire(
    mut commands: Commands,
    time: Res<Time>,
    (mouse, keys): (Res<ButtonInput<MouseButton>>, Res<ButtonInput<KeyCode>>),
    mut hands: ResMut<Hands>,
    mut inv: ResMut<Inventory>,
    mut players: Query<&mut Player>,
    (cam, mut proj): (Query<&GlobalTransform, With<PlayerCamera>>, Query<&mut Projection, With<PlayerCamera>>),
    (muzzles, vms): (Query<(&GlobalTransform, &ChildOf), With<Muzzle>>, Query<&ViewModel>),
    mut scavs: Query<(Entity, &Transform, &mut Scav)>,
    (colliders, terrain, build): (Res<Colliders>, Res<Terrain>, Res<crate::building::BuildState>),
    (fx, exposure, binds, settings): (Res<FxAssets>, Res<ExposureState>, Res<crate::settings::Binds>, Res<crate::settings::Settings>),
    mut rng: ResMut<WorldRng>,
    (mut shots, mut notify, mut sfx): (MessageWriter<Gunshot>, MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let dt = time.delta_secs();
    let Ok(mut player) = players.single_mut() else { return };
    let kind = hands.kind;
    hands.cooldown -= dt;
    hands.raise = (hands.raise + dt * 3.0).min(1.0);
    let ads_want = kind.is_gun() && (mouse.pressed(MouseButton::Right) || hands.force_ads) && hands.reload.is_none() && !player.sprinting && !build.active;
    hands.ads += ((if ads_want { 1.0 } else { 0.0 }) - hands.ads) * (dt * 12.0).min(1.0);
    player.ads = hands.ads;
    if let Ok(mut p) = proj.single_mut() {
        if let Projection::Perspective(pp) = p.as_mut() {
            let base = settings.fov;
            let target = if kind.is_gun() { base + (gun(kind).ads_fov.min(base) - base) * hands.ads } else { base };
            pp.fov = target.to_radians();
        }
    }
    if !kind.is_gun() || build.active {
        return;
    }
    let stats = gun(kind);
    let Some(uid) = inv.hands else { return };
    let (cap, ammo_id) = inv.find(uid).and_then(|i| i.id.magazine()).unwrap_or((0, ItemId::Ammo9));

    if binds.just_pressed(&keys, crate::settings::Action::FireMode) && stats.auto {
        hands.auto = !hands.auto;
        notify.write(Notify(if hands.auto { "Fire mode: auto".into() } else { "Fire mode: single".into() }));
    }
    // Reloading.
    if let Some(t) = hands.reload.as_mut() {
        *t -= dt;
        if *t <= 0.0 {
            hands.reload = None;
            let loaded = inv.find(uid).map(|i| i.loaded).unwrap_or(0);
            let got = inv.take(ammo_id, (cap - loaded) as u32) as u16;
            if let Some(it) = inv.find_mut(uid) {
                it.loaded += got;
            }
        }
        return;
    }
    if binds.just_pressed(&keys, crate::settings::Action::Reload) {
        let loaded = inv.find(uid).map(|i| i.loaded).unwrap_or(0);
        if loaded < cap {
            if inv.count(ammo_id) > 0 {
                // A tube-fed shotgun loads shell by shell; reloading puts in all it can.
                let shells = ((cap - loaded) as u32).min(inv.count(ammo_id)) as f32;
                hands.reload = Some(if stats.per_shell > 0.0 { stats.reload + stats.per_shell * shells } else { stats.reload });
                sfx.write(Sfx { kind: SfxKind::Reload(kind), at: None });
            } else {
                notify.write(Notify(format!("No {} left", ammo_id.def().name)));
            }
        }
        return;
    }
    let trigger = if stats.auto && hands.auto { mouse.pressed(MouseButton::Left) } else { mouse.just_pressed(MouseButton::Left) };
    if !trigger || hands.cooldown > 0.0 || player.sprinting || hands.raise < 0.8 {
        return;
    }
    let loaded = inv.find(uid).map(|i| i.loaded).unwrap_or(0);
    if loaded == 0 {
        if mouse.just_pressed(MouseButton::Left) {
            sfx.write(Sfx { kind: SfxKind::DryFire, at: None });
            notify.write(Notify("Click. Magazine empty (R to reload)".into()));
        }
        hands.cooldown = 0.25;
        return;
    }
    if let Some(it) = inv.find_mut(uid) {
        it.loaded -= 1;
    }
    hands.cooldown = stats.interval;
    hands.kick = 1.0;
    hands.flash = 0.04;
    crate::trailer::log_shot("player");
    let Ok(ct) = cam.single() else { return };
    let rng = &mut rng.0;
    let spread = (stats.spread_ads + (stats.spread_hip - stats.spread_ads) * (1.0 - hands.ads)) * (1.0 + player.moving * 0.15);
    let cone = spread.to_radians();
    let a = rng.random_range(0.0..std::f32::consts::TAU);
    let r = rng.random::<f32>().sqrt() * cone;
    let aim = ct.rotation() * (Quat::from_rotation_x(r * a.sin()) * Quat::from_rotation_y(r * a.cos()));
    let dir = (aim * Vec3::NEG_Z).normalize();
    let origin = ct.translation();

    // Recoil climbs and drifts; Tarkov-style it mostly recovers on its own.
    let kick = stats.recoil.to_radians() * (1.0 - hands.ads * 0.35);
    player.pitch += kick;
    player.recoil_pending += kick * 0.7;
    player.yaw += rng.random_range(-0.45..0.45f32).to_radians() * (1.0 - hands.ads * 0.4);

    let muzzle = muzzles.iter().find(|(_, parent)| vms.get(parent.parent()).is_ok_and(|v| v.0 == kind)).map(|(g, _)| g.translation()).unwrap_or(origin);
    // One bullet, or a shotgun's pattern of pellets round the aim point.
    for n in 0..stats.pellets {
        let dir = if n == 0 && stats.pellets == 1 {
            dir
        } else {
            let pa = rng.random_range(0.0..std::f32::consts::TAU);
            let pr = rng.random::<f32>().sqrt() * stats.pellet_spread.to_radians();
            (aim * Quat::from_rotation_x(pr * pa.sin()) * Quat::from_rotation_y(pr * pa.cos()) * Vec3::NEG_Z).normalize()
        };
        let range = if stats.pellets > 1 { 60.0 } else { 400.0 };
        let hit = cast_shot(origin, dir, range, &colliders, &terrain, &mut scavs);
        let end = hit.as_ref().map(|h| h.point).unwrap_or(origin + dir * range);
        if let Some(h) = &hit {
            match h.target {
                ShotTarget::Scav(e, head) => {
                    // Buckshot loses its punch quickly.
                    let falloff = if stats.pellets > 1 { (1.0 - (h.point.distance(origin) - 8.0).max(0.0) / 40.0).clamp(0.2, 1.0) } else { 1.0 };
                    let dmg = stats.damage * falloff * if head { 2.6 } else { 1.0 };
                    if let Ok((_, _, mut s)) = scavs.get_mut(e) {
                        hit_scav(&mut s, dmg, origin);
                    }
                    spawn_impact(&mut commands, &fx, h.point, -dir, Surface::Flesh, rng);
                }
                ShotTarget::World(surface) => spawn_impact(&mut commands, &fx, h.point, h.normal, surface, rng),
            }
        }
        if n < 3 {
            spawn_tracer(&mut commands, &fx, muzzle, end);
        }
    }
    spawn_flash_light(&mut commands, muzzle + dir * 0.3, exposure.ev100);
    shots.write(Gunshot { pos: origin, by_player: true, crack: None });
}

pub enum ShotTarget {
    Scav(Entity, bool),
    World(Surface),
}

pub struct ShotHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub target: ShotTarget,
}

/// Hitscan against characters, colliders and the ground.
pub fn cast_shot(origin: Vec3, dir: Vec3, max: f32, colliders: &Colliders, terrain: &Terrain, scavs: &mut Query<(Entity, &Transform, &mut Scav)>) -> Option<ShotHit> {
    let mut best: Option<(f32, ShotHit)> = None;
    for (e, tr, s) in scavs.iter() {
        if s.dead {
            continue;
        }
        if let Some((t, head)) = ray_capsule(origin, dir, tr.translation, 0.3, if s.crouch && s.aiming { 1.2 } else { 1.78 }) {
            if t < max && best.as_ref().is_none_or(|b| t < b.0) {
                best = Some((t, ShotHit { point: origin + dir * t, normal: -dir, target: ShotTarget::Scav(e, head) }));
            }
        }
    }
    if let Some(h) = colliders.raycast(origin, dir, max) {
        if best.as_ref().is_none_or(|b| h.dist < b.0) {
            let surface = match h.kind {
                Some(ColKind::Tree) | Some(ColKind::Structure) | Some(ColKind::Prop) => Surface::Wood,
                _ => Surface::Stone,
            };
            best = Some((h.dist, ShotHit { point: h.point, normal: h.normal, target: ShotTarget::World(surface) }));
        }
    }
    if let Some((t, n)) = terrain.raycast(origin, dir, max) {
        if best.as_ref().is_none_or(|b| t < b.0) {
            best = Some((t, ShotHit { point: origin + dir * t, normal: n, target: ShotTarget::World(Surface::Dirt) }));
        }
    }
    best.map(|b| b.1)
}

/// The cards of a muzzle flash, in the muzzle's frame (barrel along -Z): the star across the
/// muzzle and two flame fins at right angles reaching forward from it.
fn flash_parts(fx: &FxAssets) -> [(Handle<Mesh>, Handle<StandardMaterial>, Transform); 3] {
    let fin = |rz: f32| Transform::from_xyz(0.0, 0.0, -0.17).with_rotation(Quat::from_rotation_z(rz) * Quat::from_rotation_y(PI / 2.0));
    [
        (fx.flash_face.clone(), fx.flash_face_mat.clone(), Transform::from_xyz(0.0, 0.0, -0.02)),
        (fx.flash_fin.clone(), fx.flash_fin_mat.clone(), fin(0.0)),
        (fx.flash_fin.clone(), fx.flash_fin_mat.clone(), fin(PI / 2.0)),
    ]
}

/// A muzzle flash that lasts a couple of frames, for guns other than the player's own (whose
/// flash is part of the view model).
#[derive(Component)]
pub struct ShortFx(pub f32);

pub fn spawn_muzzle_flash(commands: &mut Commands, fx: &FxAssets, at: Vec3, dir: Vec3, rng: &mut impl Rng) {
    let rot = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_z(rng.random_range(0.0..PI));
    commands
        .spawn((Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(rng.random_range(1.1..1.6))), Visibility::default(), ShortFx(0.05)))
        .with_children(|f| {
            for (mesh, mat, t) in flash_parts(fx) {
                f.spawn((Mesh3d(mesh), MeshMaterial3d(mat), t, NotShadowCaster, NotShadowReceiver));
            }
        });
}

pub fn spawn_tracer(commands: &mut Commands, fx: &FxAssets, from: Vec3, to: Vec3) {
    let d = to - from;
    let len = d.length();
    if len < 2.0 {
        return;
    }
    let dir = d / len;
    commands.spawn((
        Mesh3d(fx.tracer.clone()),
        MeshMaterial3d(fx.tracer_mat.clone()),
        Transform::from_translation(from + dir * 1.5).looking_to(dir, Vec3::Y).with_scale(Vec3::new(1.0, 1.0, 2.5)),
        Tracer { dir, left: len - 1.5 },
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

pub fn spawn_impact(commands: &mut Commands, fx: &FxAssets, at: Vec3, normal: Vec3, surface: Surface, rng: &mut impl Rng) {
    let mat = match surface {
        Surface::Dirt => fx.dirt.clone(),
        Surface::Wood => fx.wood.clone(),
        Surface::Stone => fx.stone.clone(),
        Surface::Flesh => fx.flesh.clone(),
    };
    for _ in 0..9 {
        let v = (normal + Vec3::new(rng.random_range(-0.8..0.8), rng.random_range(-0.2..0.9), rng.random_range(-0.8..0.8))).normalize() * rng.random_range(1.5..4.5);
        commands.spawn((
            Mesh3d(fx.chip.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(at + normal * 0.03).with_scale(Vec3::splat(rng.random_range(0.4..1.3))),
            Particle { vel: v, life: rng.random_range(0.4..0.9) },
            NotShadowCaster,
        ));
    }
}

pub fn spawn_flash_light(commands: &mut Commands, at: Vec3, ev100: f32) {
    commands.spawn((
        PointLight { color: Color::srgb(1.0, 0.75, 0.45), intensity: (40.0 * 2f32.powf(ev100)).max(600.0), range: 18.0, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(at),
        ShortLight(0.045),
    ));
}

#[allow(clippy::too_many_arguments)]
fn melee(
    mut commands: Commands,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut hands: ResMut<Hands>,
    mut inv: ResMut<Inventory>,
    mut vitals: ResMut<Vitals>,
    mut players: Query<&mut Player>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut colliders: ResMut<Colliders>,
    terrain: Res<Terrain>,
    mut nodes: Query<(&mut ResourceNode, &Transform, &Mesh3d, Option<&crate::world::TreeLook>)>,
    mut scavs: Query<(Entity, &Transform, &mut Scav)>,
    world: Res<WorldAssets>,
    fx: Res<FxAssets>,
    mut rng: ResMut<WorldRng>,
    (mut notify, mut sfx): (MessageWriter<Notify>, MessageWriter<Sfx>),
) {
    let kind = hands.kind;
    if !matches!(kind, HandKind::Hatchet | HandKind::Pickaxe) {
        return;
    }
    let dt = time.delta_secs();
    if hands.swing.is_none() && mouse.pressed(MouseButton::Left) && vitals.stamina > 3.0 && hands.raise > 0.8 {
        hands.swing = Some((0.0, false));
        sfx.write(Sfx { kind: SfxKind::Swing, at: None });
        vitals.stamina -= 3.5;
    }
    let Some((t, done)) = hands.swing.as_mut() else { return };
    *t += dt;
    if *t >= 0.24 && !*done {
        *done = true;
        let Ok(ct) = cam.single() else { return };
        let (o, d) = (ct.translation(), ct.forward().as_vec3());
        let rng = &mut rng.0;
        let tool = if kind == HandKind::Hatchet { ItemId::Hatchet } else { ItemId::Pickaxe };
        let reach = 2.3;
        if let Some(h) = cast_shot(o, d, reach, &colliders, &terrain, &mut scavs) {
            if let Ok(mut p) = players.single_mut() {
                p.shake = 0.35;
            }
            match h.target {
                ShotTarget::Scav(e, head) => {
                    if let Ok((_, _, mut s)) = scavs.get_mut(e) {
                        hit_scav(&mut s, if head { 70.0 } else { 38.0 }, o);
                    }
                    spawn_impact(&mut commands, &fx, h.point, -d, Surface::Flesh, rng);
                    sfx.write(Sfx { kind: SfxKind::Hit(Surface::Flesh), at: Some(h.point) });
                }
                ShotTarget::World(surface) => {
                    spawn_impact(&mut commands, &fx, h.point, h.normal, surface, rng);
                    sfx.write(Sfx { kind: SfxKind::Hit(surface), at: Some(h.point) });
                    if let Some(rh) = colliders.raycast(o, d, reach) {
                        if let Some(e) = rh.entity {
                            if let Ok((mut node, tr, mesh, look)) = nodes.get_mut(e) {
                                match harvest_hit(&mut commands, &mut colliders, e, &mut node, tr, mesh, look, o, tool, &world, rng) {
                                    Ok(yields) => {
                                        for (id, n) in yields {
                                            if inv.add(Item::new(id, n)).is_some() {
                                                notify.write(Notify("Inventory full".into()));
                                            } else {
                                                notify.write(Notify(format!("+{} {}", n, id.def().name.to_lowercase())));
                                            }
                                        }
                                    }
                                    Err(msg) if !msg.is_empty() => {
                                        notify.write(Notify(msg.into()));
                                    }
                                    Err(_) => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if *t >= 0.62 {
        hands.swing = None;
    }
}

fn animate_view_model(
    time: Res<Time>,
    motion: Res<AccumulatedMouseMotion>,
    mode: Res<UiMode>,
    mut hands: ResMut<Hands>,
    players: Query<&Player>,
    mut root: Query<&mut Transform, (With<ViewRoot>, Without<ViewModel>)>,
    mut vms: Query<(&ViewModel, &mut Transform), Without<ViewRoot>>,
    mut flashes: Query<(&mut Visibility, &mut Transform), (With<MuzzleFlash>, Without<ViewRoot>, Without<ViewModel>)>,
    mut rng: ResMut<WorldRng>,
    bench: Res<crate::guns::ModPanel>,
    rifle_kit: Query<&crate::guns::GunKit, With<crate::guns::PlayerRifle>>,
    build: Res<crate::building::BuildState>,
    mut slides: Query<&mut Transform, (With<PistolSlide>, Without<ViewRoot>, Without<ViewModel>, Without<MuzzleFlash>)>,
) {
    let dt = time.delta_secs();
    // The slide runs back with the recoil and returns.
    if hands.kind == HandKind::Pistol {
        for mut t in &mut slides {
            t.translation.z = hands.kick.powi(3) * 0.028;
        }
    }
    let dot = rifle_kit.single().is_ok_and(|k| k.has_dot());
    let p = players.single().ok();
    let (bob, moving, sprint) = p.map(|p| (p.bob, p.moving, p.sprinting)).unwrap_or((0.0, 0.0, false));
    let md = if *mode == UiMode::Play { motion.delta } else { Vec2::ZERO };
    let target_sway = Vec2::new(-md.x, md.y) * 0.00035 * (1.0 - hands.ads * 0.7);
    let sway = hands.sway;
    hands.sway = sway + (target_sway.clamp(Vec2::splat(-0.04), Vec2::splat(0.04)) - sway) * (dt * 8.0).min(1.0);
    hands.kick = (hands.kick - dt * 9.0).max(0.0);
    // Shown on the frame the shot was fired however long that frame is (at low frame rates the
    // flash would otherwise time out before it's ever drawn).
    let on = hands.flash > 0.0;
    hands.flash -= dt;
    let kind = hands.kind;
    for (vm, mut tr) in &mut vms {
        if vm.0 != kind {
            continue;
        }
        let hip = hip_pose(kind);
        let ads = ads_pose(kind, dot);
        let a = hands.ads;
        let mut t = Transform { translation: hip.translation.lerp(ads.translation, a), rotation: hip.rotation.slerp(ads.rotation, a), ..default() };
        let amp = (moving / 5.0).min(1.0) * (1.0 - a * 0.85);
        t.translation += Vec3::new(bob.sin() * 0.012, -(bob * 2.0).sin().abs() * 0.01, 0.0) * amp;
        t.translation += Vec3::new(hands.sway.x, hands.sway.y, 0.0);
        let k = hands.kick * hands.kick;
        let (push, lift) = match kind {
            HandKind::Mr133 => (0.085, 0.14),
            k if k.is_handgun() => (0.035, 0.18),
            _ => (0.05, 0.06),
        };
        t.translation.z += k * push;
        t.rotation *= Quat::from_rotation_x(k * lift);
        if sprint || build.active {
            t.translation += Vec3::new(-0.05, -0.06, 0.04);
            t.rotation *= Quat::from_euler(EulerRot::XYZ, -0.35, 0.6, 0.2);
        }
        if let Some(r) = hands.reload {
            let total = gun(kind).reload;
            let ph = 1.0 - r / total;
            let dip = (ph * PI).sin();
            t.translation += Vec3::new(0.0, -0.08, 0.03) * dip;
            t.rotation *= Quat::from_euler(EulerRot::XYZ, -0.5 * dip, 0.0, 0.7 * dip);
        }
        if let Some((s, _)) = hands.swing {
            // Wind up, strike, recover.
            let ang = if s < 0.16 { -0.9 * (s / 0.16) } else if s < 0.3 { -0.9 + 2.2 * ((s - 0.16) / 0.14) } else { 1.3 * (1.0 - ((s - 0.3) / 0.32).min(1.0)) };
            t.rotation *= Quat::from_rotation_x(-ang) * Quat::from_rotation_z(ang * 0.2);
            t.translation += Vec3::new(-0.08 * ang.max(0.0), 0.05 * ang, -0.05 * ang.max(0.0));
        }
        let lower = 1.0 - hands.raise;
        t.translation.y -= lower * lower * 0.35;
        if kind == HandKind::Rifle && bench.open {
            // On the modding bench: the rifle side-on in front of you, muzzle to the right.
            t = Transform::from_xyz(-0.02, -0.05, -0.78).with_rotation(Quat::from_rotation_y(-PI / 2.0));
        }
        *tr = t;
    }
    if let Ok(mut r) = root.single_mut() {
        *r = Transform::IDENTITY;
    }
    let rng = &mut rng.0;
    for (mut vis, mut t) in &mut flashes {
        *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
        if on {
            // Sized for the view model, a hand's width from the muzzle.
            t.scale = Vec3::splat(0.9 * rng.random_range(0.75..1.35));
        }
    }
}

fn update_fx(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut tracers: Query<(Entity, &mut Tracer, &mut Transform), Without<Particle>>,
    mut parts: Query<(Entity, &mut Particle, &mut Transform), Without<Tracer>>,
    mut lights: Query<(Entity, &mut ShortLight)>,
    mut flashes: Query<(Entity, &mut ShortFx)>,
) {
    let dt = time.delta_secs();
    for (e, mut f) in &mut flashes {
        f.0 -= dt;
        if f.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut tr, mut t) in &mut tracers {
        let step = 420.0 * dt;
        t.translation += tr.dir * step;
        tr.left -= step;
        if tr.left <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut p, mut t) in &mut parts {
        p.life -= dt;
        p.vel.y -= 12.0 * dt;
        t.translation += p.vel * dt;
        let floor = terrain.height(t.translation.x, t.translation.z);
        if t.translation.y < floor {
            t.translation.y = floor;
            p.vel *= 0.3;
        }
        t.scale *= 1.0 - dt * 1.2;
        if p.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut l) in &mut lights {
        l.0 -= dt;
        if l.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}
