//! What the people you can talk to have on over their clothes: rigs, packs, hats and glasses, the
//! same ones you can wear yourself. `tools/render_portraits.py` reads the table, so their pictures
//! match. (What scavs and your own people wear is in ai.rs.)

use crate::{ai::ScavAssets, items::ItemId, items::ItemId::*, items::Category};
use bevy::{camera::visibility::VisibilityRange, gltf::Gltf, prelude::*};

/// By who they are in story.rs, or for the markets' stallholders by their model.
pub const WEARS: &[(&str, &[ItemId])] = &[
    ("mara", &[MilitiaRig, BallCap]),
    ("corwin", &[Boonie, BeltKit]),
    ("varley", &[ArmorCarrier, ShootingGlasses]),
    ("magda", &[Satchel]),
    ("tallow", &[TacticalVest, Sunglasses]),
    ("hester", &[PoliceVest]),
    ("quill", &[MicroRig, Sunglasses]),
    ("lammas", &[FlakVest]),
    ("imre", &[Bandolier, TrapperPack]),
    ("sedge", &[Beanie, FishingVest]),
    ("crispin", &[WeldGoggles, FishingVest]),
    ("strand", &[AssaultCarrier, RaidHeadset]),
    ("dessa", &[Sunglasses, MicroRig]),
    ("isolde", &[MedicPack]),
    ("barnaby", &[BallCap, DayPack]),
    ("katya", &[BeltKit]),
    ("dez", &[MilitiaCarrier, ShootingGlasses]),
    ("wynn", &[Satchel, ShootingGlasses]),
    ("tam", &[MarksmanRig]),
    ("rowan", &[ScoutVest, DayPack]),
    ("folk_porter", &[FurHat, BeltKit]),
    ("folk_townswoman", &[FishingVest]),
    ("folk_drover", &[Bandolier]),
    ("folk_wood", &[ScoutVest]),
    ("folk_runner", &[MicroRig]),
];

/// The slighter ones: what they wear is taken in to fit. (The same sums are in the portraits' tool.)
const SLIGHT: [&str; 9] = ["mara", "folk_drover", "folk_jacket", "folk_matron", "folk_nurse", "folk_runner", "folk_skipper", "folk_townswoman", "folk_fitter"];
const TAKEN_IN: Transform = Transform { translation: Vec3::new(-1.0, 0.0, 0.0), rotation: Quat::IDENTITY, scale: Vec3::new(0.88, 0.86, 0.84) };

/// What some passer-by has with them.
pub fn passing(n: usize) -> &'static [ItemId] {
    const SOME: [&[ItemId]; 9] = [&[DayPack], &[], &[Satchel], &[SchoolBag], &[BeltKit], &[RollTop], &[Bandolier], &[Drawstring], &[FishingVest, DayPack]];
    SOME[n % SOME.len()]
}

pub fn of(who: &str) -> &'static [ItemId] {
    WEARS.iter().find(|w| w.0 == who).map_or(&[], |w| w.1)
}

/// Put on anybody standing about; it's hung on their bones once those are in.
#[derive(Component)]
pub struct Attire {
    all: &'static [ItemId],
    slight: bool,
}

impl Attire {
    /// `model` is the body's file, with or without its folder.
    pub fn new(all: &'static [ItemId], model: &str) -> Self {
        let name = model.trim_start_matches("characters/").trim_end_matches(".glb");
        Self { all, slight: SLIGHT.contains(&name) }
    }
}

/// A bone with something still to go on it.
#[derive(Component)]
struct Bare {
    all: &'static [ItemId],
    head: bool,
    fit: Transform,
}

fn find_bones(mut commands: Commands, bones: Query<(Entity, &Name), Added<Name>>, parents: Query<&ChildOf>, who: Query<&Attire>) {
    for (bone, name) in &bones {
        let head = match name.as_str() {
            "Bip01 Spine2" => false,
            "Bip01 Head" => true,
            _ => continue,
        };
        if let Some(a) = parents.iter_ancestors(bone).find_map(|e| who.get(e).ok()) {
            commands.entity(bone).insert(Bare { all: a.all, head, fit: if a.slight && !head { TAKEN_IN } else { Transform::IDENTITY } });
        }
    }
}

fn hang(mut commands: Commands, bare: Query<(Entity, &Bare)>, a: Option<Res<ScavAssets>>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, meshes: Res<Assets<bevy::gltf::GltfMesh>>) {
    if bare.is_empty() {
        return;
    }
    let Some(g) = a.as_ref().and_then(|a| a.worn(&gltfs)) else { return };
    for (bone, b) in &bare {
        for id in b.all.iter().copied().filter(|id| crate::gear::on_head(*id) == b.head) {
            for (mesh, mat) in crate::ai::worn_parts(id, g, &meshes, &server) {
                let mut w = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), b.fit, ChildOf(bone)));
                if matches!(id.def().cat, Category::Mask | Category::Glasses | Category::Headset) {
                    w.insert(VisibilityRange { start_margin: 0.0..0.0, end_margin: 90.0..90.0, use_aabb: false });
                }
            }
        }
        commands.entity(bone).remove::<Bare>();
    }
}

pub struct AttirePlugin;

impl Plugin for AttirePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (find_bones, hang).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_picture_and_wears_what_theres_a_model_of() {
        for p in crate::story::PEOPLE.iter() {
            assert!(std::path::Path::new(&format!("assets/portraits/{}.jpg", p.id)).exists(), "no picture of {}", p.id);
        }
        for (who, all) in WEARS {
            assert!(crate::story::PEOPLE.iter().any(|p| p.id == *who) || std::path::Path::new(&format!("assets/characters/{who}.glb")).exists(), "{who} is nobody");
            for id in *all {
                assert!(crate::icons::model(*id).is_some(), "{id:?} can't be worn");
            }
        }
    }
}
