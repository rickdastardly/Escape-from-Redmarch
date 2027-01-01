//! What people are made of. The figures came with one colour picture, one of bumps and a single
//! shine for everything, so cloth, skin and leather all looked like the same painted rubber.
//! `shaders/skin.wesl` works out which is which from the picture and gives each its own: folds
//! that hold shadow, weave you can see from arm's length, sweat on a brow, dirt, and a dye of each
//! person's own, so that two in the same jacket don't look like one person twice.

use bevy::{
    asset::embedded_asset,
    gltf::GltfMaterialName,
    mesh::{MeshTag, skinning::SkinnedMesh},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

type SkinMaterial = ExtendedMaterial<StandardMaterial, Skin>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Skin {
    /// x: 1 for a head, 0 for the rest of the body.
    #[uniform(100)]
    what: Vec4,
}

impl MaterialExtension for Skin {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/skin.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/skin.wesl".into()
    }
}

/// The better material made from each plain one, so everyone who looks alike still shares it.
#[derive(Resource, Default)]
struct Made(HashMap<AssetId<StandardMaterial>, Handle<SkinMaterial>>);

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/skin.wesl");
        app.init_resource::<Made>().add_plugins(MaterialPlugin::<SkinMaterial>::default()).add_systems(Update, put_on);
    }
}

/// Skinned meshes with a picture and bumps are people. (Hair is see-through and stays as it is.)
#[allow(clippy::type_complexity)]
fn put_on(
    mut commands: Commands,
    new: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>), (With<SkinnedMesh>, Or<(Added<SkinnedMesh>, Changed<MeshMaterial3d<StandardMaterial>>)>)>,
    parents: Query<&ChildOf>,
    plain: Res<Assets<StandardMaterial>>,
    mut made: ResMut<Made>,
    mut skins: ResMut<Assets<SkinMaterial>>,
) {
    for (e, m, name) in &new {
        let Some(base) = plain.get(&m.0) else { continue };
        if base.base_color_texture.is_none() || base.normal_map_texture.is_none() || base.alpha_mode != AlphaMode::Opaque {
            continue;
        }
        let head = name.is_some_and(|n| n.0.contains("head"));
        let skin = made.0.entry(m.id()).or_insert_with(|| skins.add(SkinMaterial { base: base.clone(), extension: Skin { what: Vec4::new(head as u8 as f32, 0.0, 0.0, 0.0) } })).clone();
        // The same number for a head and its body.
        let who = parents.iter_ancestors(e).last().unwrap_or(e);
        commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(skin), MeshTag::new(who.index_u32().wrapping_mul(2_654_435_761) >> 8)));
    }
}
