//! What vests, packs and helmets are made of. Each came as one picture of a colour and one of its
//! bumps, so up close a carrier was as smooth as card. `shaders/fabric.wesl` weaves it, in the
//! thing's own space and in millimetres: threads over and under, webbing gone pale where it rubs,
//! dust on what faces up, grease and mud where a body's worn it, and paint chipped off the edges of
//! a helmet. How far gone it is goes with whoever has it on.

use bevy::{
    asset::embedded_asset,
    mesh::MeshTag,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

type FabricMaterial = ExtendedMaterial<StandardMaterial, Fabric>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Fabric {
    /// x: 1 if it's a painted shell, with nothing woven about it.
    #[uniform(100)]
    what: Vec4,
}

impl MaterialExtension for Fabric {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/fabric.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/fabric.wesl".into()
    }
}

/// The better material made from each plain one, so things that look alike still share it.
#[derive(Resource, Default)]
struct Made(HashMap<AssetId<StandardMaterial>, Handle<FabricMaterial>>);

pub struct FabricPlugin;

impl Plugin for FabricPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/fabric.wesl");
        app.init_resource::<Made>().add_plugins(MaterialPlugin::<FabricMaterial>::default()).add_systems(Update, put_on);
    }
}

/// Whether a material out of this file is something you wear, and if so whether it's a hard shell.
fn worn(file: &str, name: &str) -> Option<bool> {
    let one_of = |n: &[usize]| n.iter().any(|n| name == format!("Material{n}/std"));
    if file.ends_with("characters/gear.glb") {
        Some(false)
    } else if file.ends_with("characters/worn.glb") {
        Some(one_of(&SHELLS))
    } else {
        (file.ends_with(crate::drops::BAGS) && one_of(&BAGS)).then_some(false)
    }
}

/// The helmets among what's in worn.glb.
const SHELLS: [usize; 4] = [7, 8, 9, 10];
/// The bags in items/ground.glb that people carry on their backs too.
const BAGS: [usize; 4] = [0, 1, 2, 3];

fn put_on(
    mut commands: Commands,
    new: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&ChildOf>,
    plain: Res<Assets<StandardMaterial>>,
    mut made: ResMut<Made>,
    mut cloths: ResMut<Assets<FabricMaterial>>,
    // Things whose pictures aren't in yet.
    mut waiting: Local<Vec<Entity>>,
    all: Query<&MeshMaterial3d<StandardMaterial>>,
) {
    waiting.extend(new.iter().filter(|(_, m)| m.0.path().is_some_and(|p| worn(&p.path().to_string_lossy(), p.label().unwrap_or_default()).is_some())).map(|n| n.0));
    waiting.retain(|&e| {
        let Ok(m) = all.get(e) else { return false };
        let Some(path) = m.0.path() else { return false };
        let Some(shell) = worn(&path.path().to_string_lossy(), path.label().unwrap_or_default()) else { return false };
        let Some(base) = plain.get(&m.0) else { return true };
        if base.alpha_mode != AlphaMode::Opaque || base.unlit {
            return false;
        }
        let cloth = made.0.entry(m.id()).or_insert_with(|| cloths.add(FabricMaterial { base: base.clone(), extension: Fabric { what: Vec4::new(shell as u8 as f32, 0.0, 0.0, 0.0) } })).clone();
        let who = parents.iter_ancestors(e).last().unwrap_or(e);
        commands.entity(e).try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(cloth), MeshTag::new(who.index_u32().wrapping_mul(2_654_435_761) >> 8)));
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// worn.glb's helmets are where this file thinks they are, and nothing else is.
    #[test]
    fn the_shells_are_the_helmets() {
        let d = std::fs::read(format!("{}/assets/characters/worn.glb", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let n = u32::from_le_bytes(d[12..16].try_into().unwrap()) as usize;
        let j: serde_json::Value = serde_json::from_slice(&d[20..20 + n]).unwrap();
        let mut shells: Vec<usize> = Vec::new();
        for m in j["meshes"].as_array().unwrap().iter().filter(|m| m["name"].as_str().unwrap().ends_with("helmet")) {
            shells.extend(m["primitives"].as_array().unwrap().iter().map(|p| p["material"].as_u64().unwrap() as usize));
        }
        shells.sort();
        assert_eq!(shells, SHELLS);
        assert_eq!(worn("characters/worn.glb", "Material7/std"), Some(true));
        assert_eq!(worn("characters/worn.glb", "Material1/std"), Some(false));
        assert_eq!(worn("items/ground.glb", "Material9/std"), None);
    }
}
