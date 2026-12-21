//! Modular guns. The AKM is a kit of real-scale, PBR-textured parts (assets/guns/ak_kit.glb,
//! built by tools/build_ak_kit.py from suspensy's AKMN and AKMN ZENITCO, CC-BY-4.0). Every
//! glTF node in the kit is one part named "<slot>/<option>"; a `GunKit` on the scene's root
//! says which option each slot holds, and `apply_kits` shows only those parts.
//!
//! First-person arms are the Rocketbox soldier's own textured sleeves and gloves, posed on
//! each weapon by tools/pose_arms.py and exported in that weapon's view-model space.

use crate::{UiMode, hud::font, weapons::{HandKind, Hands, ViewRoot}};
use bevy::{light::NotShadowCaster, prelude::*};
use rand::Rng;

pub const AK_KIT: &str = "guns/ak_kit.glb";
/// The kit's origin is the rear sight notch; the rifle view model puts it this far in front
/// of its own origin, so the eye sits at a natural cheek weld when aiming.
pub const AK_NOTCH_Z: f32 = 0.07;
/// Muzzle, in kit space.
pub const AK_MUZZLE: Vec3 = Vec3::new(0.0, -0.052, -0.493);
/// Kit space to the scavs' "grip space" (hand at the origin, barrel along -Z).
pub const AK_GRIP_OFFSET: Vec3 = Vec3::new(0.0, 0.117, -0.128);

pub const ARMS_RIFLE: &str = "characters/arms_rifle.glb";
pub const ARMS_PISTOL: &str = "characters/arms_pistol.glb";
pub const ARMS_TOOL: &str = "characters/arms_tool.glb";

pub struct Slot {
    pub id: &'static str,
    pub label: &'static str,
    /// (node option, display name). "none" means the slot is empty.
    pub options: &'static [(&'static str, &'static str)],
    /// The slot only exists with this (slot, option) fitted, e.g. a foregrip needs a railed handguard.
    pub needs: Option<(&'static str, &'static str)>,
}

pub const AK_SLOTS: &[Slot] = &[
    Slot { id: "muzzle", label: "Muzzle", options: &[("slant", "AKM slant compensator"), ("none", "None (bare thread)")], needs: None },
    Slot { id: "handguard", label: "Handguard", options: &[("wood", "AKM wooden handguard"), ("lider", "Zenitco B-10 LIDER (rails)")], needs: None },
    Slot { id: "foregrip", label: "Foregrip", options: &[("none", "None"), ("rk1", "Zenitco RK-1")], needs: Some(("handguard", "lider")) },
    Slot { id: "mount", label: "Top rail", options: &[("none", "None"), ("b13", "B-13 side-mount rail")], needs: None },
    Slot { id: "optic", label: "Sight", options: &[("none", "Iron sights"), ("reddot", "Micro red dot")], needs: Some(("mount", "b13")) },
    Slot { id: "grip", label: "Pistol grip", options: &[("bakelite", "AKM bakelite grip"), ("rk3", "Zenitco RK-3")], needs: None },
    Slot { id: "stock", label: "Stock", options: &[("wood", "AKM wooden stock"), ("pt1", "Zenitco PT-1"), ("none", "None")], needs: None },
    Slot { id: "mag", label: "Magazine", options: &[("steel", "AKM 30-round steel"), ("uspalm", "US Palm 30-round polymer")], needs: None },
];

/// Which option each slot of `AK_SLOTS` holds.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct GunKit {
    pub parts: Vec<usize>,
}

impl GunKit {
    pub fn classic() -> Self {
        GunKit { parts: vec![0; AK_SLOTS.len()] }
    }

    pub fn random(rng: &mut impl Rng) -> Self {
        let mut k = GunKit { parts: AK_SLOTS.iter().map(|s| rng.random_range(0..s.options.len())).collect() };
        // Scavs keep their stocks and muzzle devices.
        k.parts[0] = 0;
        if k.option("stock") == "none" {
            k.set("stock", 0);
        }
        k
    }

    fn index(slot: &str) -> Option<usize> {
        AK_SLOTS.iter().position(|s| s.id == slot)
    }

    pub fn option(&self, slot: &str) -> &'static str {
        Self::index(slot).map(|i| AK_SLOTS[i].options[self.parts[i]].0).unwrap_or("")
    }

    fn set(&mut self, slot: &str, opt: usize) {
        if let Some(i) = Self::index(slot) {
            self.parts[i] = opt;
        }
    }

    /// Whether slot `i` can hold anything with the current parts.
    pub fn available(&self, i: usize) -> bool {
        AK_SLOTS[i].needs.is_none_or(|(s, o)| self.option(s) == o)
    }

    /// Whether the kit node `slot/option` is fitted.
    pub fn shows(&self, slot: &str, option: &str) -> bool {
        if slot == "base" || slot == "dustcover" {
            return true;
        }
        match Self::index(slot) {
            Some(i) => self.available(i) && AK_SLOTS[i].options[self.parts[i]].0 == option,
            None => false,
        }
    }

    /// Whether a red dot is fitted (and so the eye lines up with it when aiming).
    pub fn has_dot(&self) -> bool {
        self.shows("optic", "reddot")
    }

    /// Step slot `i` to its next (or previous) option.
    pub fn cycle(&mut self, i: usize, dir: i32) {
        let n = AK_SLOTS[i].options.len() as i32;
        self.parts[i] = ((self.parts[i] as i32 + dir).rem_euclid(n)) as usize;
    }
}

/// The red dot sits on the B-13 rail: the centre of the rail's top face, in kit space.
pub const RAIL_TOP: Vec3 = Vec3::new(-0.005, 0.032, 0.085);
/// Height of the red dot's sight line above the rail.
pub const DOT_AXIS: f32 = 0.0285;
/// Where the eye looks through the red dot, in kit space.
pub const DOT_LINE: Vec3 = Vec3::new(RAIL_TOP.x, RAIL_TOP.y + DOT_AXIS, 0.0);

/// A part made in code rather than taken from the kit file (the red dot). It is shown and
/// hidden by its "slot/option" name like the kit's own parts.
#[derive(Component)]
pub struct KitExtra;

/// The red dot sight's mounting point on a kit; `build_red_dots` fills it in.
pub fn red_dot_mount() -> impl Bundle {
    (Name::new("optic/reddot"), KitExtra, RedDot, Transform::from_translation(RAIL_TOP), Visibility::Hidden)
}

#[derive(Component)]
struct RedDot;

struct DotParts {
    meshes: Vec<(Handle<Mesh>, usize, Transform)>,
    mats: Vec<Handle<StandardMaterial>>,
}

/// A micro red dot (in the style of the compact tube sights that sit on AK side mounts): a
/// black anodised tube with lens hoods, elevation and windage turrets under caps, a brightness
/// dial, a clamp mount with a cross-bolt, a faintly tinted front lens and an LED dot that is
/// only seen from behind. Built from smooth primitives; matte, no texture noise.
fn build_red_dots(
    mut commands: Commands,
    new: Query<Entity, (With<RedDot>, Without<Children>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut parts: Local<Option<DotParts>>,
) {
    if new.is_empty() {
        return;
    }
    let p = parts.get_or_insert_with(|| {
        let ano = mats.add(StandardMaterial { base_color: Color::srgb(0.028, 0.028, 0.03), perceptual_roughness: 0.48, metallic: 0.25, reflectance: 0.45, ..default() });
        let cap = mats.add(StandardMaterial { base_color: Color::srgb(0.04, 0.04, 0.042), perceptual_roughness: 0.62, metallic: 0.1, reflectance: 0.4, ..default() });
        let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.18, 0.18, 0.19), perceptual_roughness: 0.38, metallic: 0.9, ..default() });
        let lens = mats.add(StandardMaterial {
            base_color: Color::srgba(0.62, 0.7, 0.86, 0.05),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.04,
            reflectance: 0.22,
            ..default()
        });
        // Emissive isn't scaled by exposure, so this is a display brightness: a crisp red dot
        // that holds up against a bright sky.
        let led = mats.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(3.2, 0.1, 0.05), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
        let ax = DOT_AXIS;
        let along_x = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let tube = |r_out: f32, r_in: f32, len: f32| Extrusion::new(Annulus::new(r_in, r_out), len).mesh().resolution(40).build();
        let cyl = |r: f32, h: f32| Cylinder::new(r, h).mesh().resolution(28).build();
        let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
        let list: Vec<(Mesh, usize, Transform)> = vec![
            // Mount: base plate on the rail, a riser, and the clamp jaw with its cross-bolt.
            (Cuboid::new(0.024, 0.008, 0.038).into(), 0, at(0.0, 0.004, 0.0)),
            (Cuboid::new(0.016, 0.008, 0.03).into(), 0, at(0.0, 0.011, 0.0)),
            (Cuboid::new(0.006, 0.015, 0.03).into(), 0, at(0.0135, -0.0035, 0.0)),
            (cyl(0.005, 0.007), 2, at(0.0195, -0.002, 0.0).with_rotation(along_x)),
            (cyl(0.0022, 0.003), 0, at(0.0238, -0.002, 0.0).with_rotation(along_x)),
            // Body tube (the extrusion runs along its own Z) and lens hoods.
            (tube(0.0145, 0.0122, 0.05), 0, at(0.0, ax, 0.0)),
            (tube(0.0156, 0.0126, 0.011), 0, at(0.0, ax, -0.03)),
            (tube(0.0152, 0.0126, 0.008), 0, at(0.0, ax, 0.029)),
            // Elevation turret on top and windage on the right, each under a knurled cap.
            (cyl(0.0078, 0.006), 0, at(0.0, ax + 0.016, 0.0)),
            (cyl(0.0072, 0.004), 1, at(0.0, ax + 0.0205, 0.0)),
            (cyl(0.0078, 0.006), 0, at(0.016, ax, 0.0).with_rotation(along_x)),
            (cyl(0.0072, 0.004), 1, at(0.0205, ax, 0.0).with_rotation(along_x)),
            // Brightness dial on the left.
            (cyl(0.0085, 0.007), 1, at(-0.0175, ax, 0.006).with_rotation(along_x)),
            // Front lens, and the dot just behind it facing the eye.
            (Circle::new(0.0123).mesh().resolution(40).build(), 3, at(0.0, ax, -0.024)),
            (Circle::new(0.0015).mesh().resolution(24).build(), 4, at(0.0, ax, -0.0232)),
        ];
        DotParts { meshes: list.into_iter().map(|(m, k, t)| (meshes.add(m), k, t)).collect(), mats: vec![ano, cap, steel, lens, led] }
    });
    for e in &new {
        commands.entity(e).with_children(|c| {
            for (m, k, t) in &p.meshes {
                c.spawn((Mesh3d(m.clone()), MeshMaterial3d(p.mats[*k].clone()), *t));
            }
        });
    }
}

/// Marks a kit whose parts have been shown or hidden since it last changed.
#[derive(Component)]
struct KitApplied;

/// The arms on a view model, hidden while the gun is out on the modding bench.
#[derive(Component)]
pub struct ViewArms;

/// The player's rifle (the `GunKit` on the first-person AK).
#[derive(Component)]
pub struct PlayerRifle;

#[derive(Resource, Default)]
pub struct ModPanel {
    pub open: bool,
    sel: usize,
}

pub fn panel_closed(p: Res<ModPanel>) -> bool {
    !p.open
}

#[derive(Component)]
pub struct ModText;

pub struct GunsPlugin;

impl Plugin for GunsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ModPanel>()
            .add_systems(Startup, setup_panel)
            .add_systems(Update, (build_red_dots, apply_kits, no_view_shadows, mod_panel, show_arms));
    }
}

fn apply_kits(
    mut commands: Commands,
    kits: Query<(Entity, Ref<GunKit>, Has<KitApplied>)>,
    children: Query<&Children>,
    mut nodes: Query<(&Name, &mut Visibility)>,
    extras: Query<(), With<KitExtra>>,
) {
    for (e, kit, applied) in &kits {
        if applied && !kit.is_changed() {
            continue;
        }
        let mut found = false;
        for d in children.iter_descendants(e) {
            let Ok((name, mut vis)) = nodes.get_mut(d) else { continue };
            let key = name.as_str().split('.').next().unwrap_or("");
            let Some((slot, opt)) = key.split_once('/') else { continue };
            // Parts made in code exist from the start; only the kit file's own parts show
            // that its scene has spawned.
            found |= !extras.contains(d);
            let want = if kit.shows(slot, opt) { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want {
                *vis = want;
            }
        }
        // The scene spawns a few frames after the kit; keep trying until its parts exist.
        if found && !applied {
            commands.entity(e).insert(KitApplied);
        }
    }
}

/// Meshes that spawn from a scene under the first-person view root cast no shadows, like the
/// rest of the view model (they float in front of the camera, not on a body).
fn no_view_shadows(mut commands: Commands, roots: Query<Entity, With<ViewRoot>>, children: Query<&Children>, meshes: Query<(), (With<Mesh3d>, Without<NotShadowCaster>)>) {
    for root in &roots {
        for e in children.iter_descendants(root) {
            if meshes.contains(e) {
                commands.entity(e).insert(NotShadowCaster);
            }
        }
    }
}

fn setup_panel(mut commands: Commands) {
    commands.spawn((
        ModText,
        Text::new(""),
        font(15.0),
        TextColor(Color::srgb(0.85, 0.85, 0.8)),
        BackgroundColor(Color::srgba(0.02, 0.02, 0.02, 0.6)),
        Node { position_type: PositionType::Absolute, right: px(30), top: px(250), padding: UiRect::all(px(14)), ..default() },
        Visibility::Hidden,
    ));
}

/// M with the rifle in hand opens the modding bench: the gun is shown side-on, Up/Down pick a
/// slot and Left/Right swap the part in it.
pub fn mod_panel(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    mode: Res<UiMode>,
    hands: Res<Hands>,
    mut panel: ResMut<ModPanel>,
    mut kits: Query<&mut GunKit, With<PlayerRifle>>,
    mut text: Query<(&mut Text, &mut Visibility), With<ModText>>,
) {
    let holding = hands.kind == HandKind::Rifle && *mode == UiMode::Play;
    if binds.just_pressed(&keys, crate::settings::Action::ModRifle) && holding {
        panel.open = !panel.open;
    }
    if !holding || keys.just_pressed(KeyCode::Escape) {
        panel.open = false;
    }
    let Ok((mut t, mut vis)) = text.single_mut() else { return };
    *vis = if panel.open { Visibility::Inherited } else { Visibility::Hidden };
    let Ok(mut kit) = kits.single_mut() else { return };
    if !panel.open {
        return;
    }
    let n = AK_SLOTS.len();
    let step = |sel: usize, d: i32| ((sel as i32 + d).rem_euclid(n as i32)) as usize;
    if keys.just_pressed(KeyCode::ArrowDown) {
        panel.sel = step(panel.sel, 1);
        while !kit.available(panel.sel) {
            panel.sel = step(panel.sel, 1);
        }
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        panel.sel = step(panel.sel, -1);
        while !kit.available(panel.sel) {
            panel.sel = step(panel.sel, -1);
        }
    }
    if !kit.available(panel.sel) {
        panel.sel = 0;
    }
    for (key, d) in [(KeyCode::ArrowRight, 1), (KeyCode::ArrowLeft, -1)] {
        if keys.just_pressed(key) {
            kit.cycle(panel.sel, d);
        }
    }
    let mut s = String::from("AKM  -  WEAPON MODDING\n\n");
    for (i, slot) in AK_SLOTS.iter().enumerate() {
        if !kit.available(i) {
            continue;
        }
        let cur = if i == panel.sel { ">" } else { " " };
        s += &format!("{cur} {:<12} < {} >\n", slot.label, slot.options[kit.parts[i]].1);
    }
    s += "\nUp/Down slot   Left/Right part   K close";
    if t.0 != s {
        t.0 = s;
    }
}

fn show_arms(panel: Res<ModPanel>, mut arms: Query<&mut Visibility, With<ViewArms>>) {
    if !panel.is_changed() {
        return;
    }
    for mut v in &mut arms {
        *v = if panel.open { Visibility::Hidden } else { Visibility::Inherited };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kit_rules() {
        let mut k = GunKit::classic();
        assert!(k.shows("base", "akm"));
        assert!(k.shows("handguard", "wood") && !k.shows("handguard", "lider"));
        // No foregrip without a railed handguard, even if one is selected.
        k.set("foregrip", 1);
        assert!(!k.shows("foregrip", "rk1"));
        k.set("handguard", 1);
        assert!(k.shows("foregrip", "rk1"));
        // A sight needs the rail.
        k.set("optic", 1);
        assert!(!k.shows("optic", "reddot"));
        k.set("mount", 1);
        assert!(k.shows("optic", "reddot") && k.has_dot());
        k.cycle(GunKit::index("stock").unwrap(), -1);
        assert_eq!(k.option("stock"), "none");
        let mut rng = rand::rng();
        for _ in 0..50 {
            let r = GunKit::random(&mut rng);
            assert_ne!(r.option("stock"), "none");
        }
    }
}
