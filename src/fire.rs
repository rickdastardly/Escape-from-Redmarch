//! Campfires (and, for grenade.rs, explosions and smoke): flames, sparks, a bed of embers and a thin column of smoke, all drawn by
//! `shaders/fire.wesl` on cards that turn to face you.

use crate::{sky::{DayClock, ExposureState}, world::{CAMPFIRE_LUMENS, Flame}};
use bevy::{
    asset::embedded_asset,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct FireMaterial {
    /// What it draws, a seed, and the card's width and height in metres.
    #[uniform(0)]
    kind: Vec4,
    /// The smoke's colour and thickness.
    #[uniform(0)]
    smoke: Vec4,
    /// When it began and how many seconds it lasts, for the kinds that come and go.
    #[uniform(0)]
    life: Vec4,
}

impl FireMaterial {
    /// One that starts now and is over in `secs`: a fireball (4), a puff (5) or a scorch mark (6).
    pub fn burst(kind: f32, seed: f32, size: Vec2, smoke: Vec4, now: f32, secs: f32) -> Self {
        Self { kind: Vec4::new(kind, seed, size.x, size.y), smoke, life: Vec4::new(now, secs, 0.0, 0.0) }
    }

    /// A column of signal smoke that burns until it's taken away, `size` metres wide and high. It starts
    /// out clear: `tint` gives it a colour.
    pub fn column(seed: f32, size: Vec2) -> Self {
        Self { kind: Vec4::new(7.0, seed, size.x, size.y), smoke: Vec4::ZERO, life: Vec4::ZERO }
    }

    pub fn tint(&mut self, colour: Vec3, thickness: f32) {
        self.smoke = colour.extend(thickness);
    }

    /// How close behind it something can be before it starts to thin out, in metres. Small puffs
    /// need less than the usual 0.8.
    pub fn soften(mut self, over: f32) -> Self {
        self.life.z = over;
        self
    }
}

impl Material for FireMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://holdout/shaders/fire.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/fire.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    /// The shader turns the card itself, so neither side is the back.
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The parts every fire is made of.
pub struct FireParts {
    pub card: Handle<Mesh>,
    flames: Handle<FireMaterial>,
    sparks: Handle<FireMaterial>,
    bed: Handle<FireMaterial>,
    smoke: Handle<FireMaterial>,
}

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/fire.wesl");
        app.add_plugins(MaterialPlugin::<FireMaterial>::default()).add_systems(Update, (flicker, smoke_light));
    }
}

impl FireParts {
    pub fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<FireMaterial>) -> Self {
        // One metre square, standing on its bottom edge; the shader sizes and turns it.
        let card = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, 1.0, 0.0], [-0.5, 1.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]])
            .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let mut part = |kind: f32, seed: f32, w: f32, h: f32| mats.add(FireMaterial { kind: Vec4::new(kind, seed, w, h), smoke: Vec4::new(0.2, 0.2, 0.2, 0.22), life: Vec4::ZERO });
        FireParts {
            card: meshes.add(card),
            flames: part(0.0, 0.0, 1.0, 1.05),
            sparks: part(1.0, 5.0, 1.6, 2.6),
            bed: part(2.0, 0.0, 0.85, 0.85),
            smoke: part(3.0, 0.0, 3.4, 6.5),
        }
    }
}

/// How far the cards can reach from the fire, so they're not culled while a part's still in view.
pub fn reach(r: f32) -> bevy::camera::primitives::Aabb {
    bevy::camera::primitives::Aabb { center: (Vec3::Y * r * 0.5).into(), half_extents: Vec3::splat(r).into() }
}

/// Sets `root`, which stands at `at`, on fire. `size` is next to a campfire's; its light goes with
/// its area. The light is its own entity, because the ray tracer hangs a glowing ball on it.
pub fn burn(commands: &mut Commands, parts: &FireParts, root: Entity, at: Vec3, size: f32) {
    let light = commands
        .spawn((
            PointLight { color: Color::srgb(1.0, 0.62, 0.3), intensity: CAMPFIRE_LUMENS * size * size, range: 28.0 * size, shadow_maps_enabled: false, ..default() },
            crate::rtx::FireLight,
            Transform::from_translation(at + Vec3::Y * 0.7 * size),
        ))
        .id();
    commands.entity(root).with_children(|p| {
        p.spawn((Transform::from_scale(Vec3::splat(size)), Visibility::default(), Flame { light: Some(light), seed: at.x * 0.37, power: size * size })).with_children(|p| {
            let mut card = |mat: &Handle<FireMaterial>, y: f32, r: f32| {
                p.spawn((Mesh3d(parts.card.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, y, 0.0), reach(r), bevy::camera::visibility::NoAutoAabb, NotShadowCaster, NotShadowReceiver));
            };
            card(&parts.bed, 0.09, 1.0);
            card(&parts.smoke, 0.5, 7.0);
            card(&parts.sparks, 0.1, 3.0);
            card(&parts.flames, 0.06, 1.2);
        });
    });
}

/// The light wavers with the flames. A camera set for dusk would hardly see a fire's own light,
/// so it's raised with the exposure: a glow on the grass at sundown, the only light at midnight.
fn flicker(time: Res<Time>, eye: Res<ExposureState>, flames: Query<&Flame>, mut lights: Query<&mut PointLight>) {
    let t = time.elapsed_secs();
    let eye = 2f32.powf(eye.ev100 - 4.6).clamp(0.35, 26.0);
    for f in &flames {
        if let Some(mut l) = f.light.and_then(|e| lights.get_mut(e).ok()) {
            let s = |rate: f32, k: f32| (t * rate + f.seed * k).sin();
            l.intensity = CAMPFIRE_LUMENS * f.power * eye * (0.92 + 0.07 * s(5.3, 1.0) + 0.05 * s(11.7, 3.0) + 0.04 * s(2.1, 7.0));
        }
    }
}

/// Smoke is as bright as the sky behind it.
fn smoke_light(clock: Res<DayClock>, world: Res<crate::world::WorldAssets>, mut mats: ResMut<Assets<FireMaterial>>, mut last: Local<f32>) {
    let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
    if (day - *last).abs() < 0.01 && *last > 0.0 {
        return;
    }
    *last = day.max(0.001);
    if let Some(mut m) = mats.get_mut(&world.fire.smoke) {
        let k = 0.004 + 0.30 * day;
        m.smoke = Vec4::new(k * 0.98, k, k * 1.03, 0.30);
    }
}
