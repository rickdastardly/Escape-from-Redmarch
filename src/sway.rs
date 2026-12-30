//! Trees and ferns that move in the wind. The ordinary material with a different way of placing its
//! corners (`shaders/tree.wesl`): a trunk bends from its foot and its branches ride on it, by as
//! much as the weather blows (weather.rs). Nothing here costs the processor anything.
//!
//! What a bullet or an axe hits is where the tree stands when it's still: near the ground, where that
//! matters, it hardly moves.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub type SwayMaterial = ExtendedMaterial<StandardMaterial, Sway>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Sway {
    /// x: metres the top of a ten-metre trunk goes over. y: how far a branch lifts for each metre of
    /// its length. z: how far a metre of frond goes over.
    #[uniform(100)]
    how: Vec4,
}

impl Sway {
    pub const TREE: Self = Self { how: Vec4::new(TOP, 0.034, 0.0, 0.0) };
    pub const FERN: Self = Self { how: Vec4::new(0.0, 0.0, 0.42, 0.0) };
}

/// (Far trees are pictures, and lean as much: `shaders/fartree.wesl`.)
pub const TOP: f32 = 0.34;

/// `plain`, blowing about.
pub fn swaying(plain: &StandardMaterial, how: Sway) -> SwayMaterial {
    ExtendedMaterial { base: plain.clone(), extension: how }
}

const SHADER: &str = "embedded://holdout/shaders/tree.wesl";

impl MaterialExtension for Sway {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn deferred_vertex_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Plain materials that are swapped for ones that move as soon as anything is spawned with them.
#[derive(Resource, Default)]
pub struct Blowing(HashMap<AssetId<StandardMaterial>, Handle<SwayMaterial>>);

impl Blowing {
    pub fn add(&mut self, plain: &Handle<StandardMaterial>, how: Sway, mats: &Assets<StandardMaterial>, sways: &mut Assets<SwayMaterial>) {
        if let Some(m) = mats.get(plain) {
            self.0.insert(plain.id(), sways.add(swaying(m, how)));
        }
    }
}

fn catch(mut commands: Commands, blowing: Res<Blowing>, new: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>) {
    for (e, m) in &new {
        if let Some(s) = blowing.0.get(&m.id()) {
            commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert(MeshMaterial3d(s.clone()));
        }
    }
}

pub struct SwayPlugin;

impl Plugin for SwayPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/tree.wesl");
        app.init_resource::<Blowing>().add_plugins(MaterialPlugin::<SwayMaterial>::default()).add_systems(PostUpdate, catch);
    }
}
