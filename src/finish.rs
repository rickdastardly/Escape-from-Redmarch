//! What guns are made of. Each came with its own pictures, good from a yard away and smooth as a
//! bar of soap up close. `shaders/finish.wesl` works over them in the gun's own space, so nothing
//! shows at a seam: blasted and parkerised steel with a grain to it, hairline scratches down to
//! bright metal, oil where hands have been, pores and varnish in wood, dirt in the corners, and
//! rust when it's been let go. How much of each follows the condition the gun's in.

use crate::{guns::{GunKit, PlayerGun}, items::Inventory, steady::WORN};
use bevy::{
    asset::embedded_asset,
    ecs::query::QueryData,
    mesh::MeshTag,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

type GunMaterial = ExtendedMaterial<StandardMaterial, Finish>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
struct Finish {
    /// x: how strongly it all shows. y: how readily it rusts. z: 1 if its maker drew a white line
    /// round every edge, which comes off.
    #[uniform(100)]
    how: Vec4,
}

impl MaterialExtension for Finish {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/finish.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/finish.wesl".into()
    }
}

/// The better material made from each plain one, so guns that look alike still share it.
#[derive(Resource, Default)]
struct Made(HashMap<AssetId<StandardMaterial>, Handle<GunMaterial>>);

/// What a piece was made of before it was given a finish.
#[derive(Component, Clone)]
struct Before(Handle<StandardMaterial>);

/// What a piece of a gun is made of, whether or not it's been given its finish yet. Anything that
/// goes looking for parts asks for this: `MeshMaterial3d<StandardMaterial>` is gone once it has.
#[derive(QueryData)]
pub struct MadeOf {
    plain: AnyOf<(&'static MeshMaterial3d<StandardMaterial>, &'static Before)>,
    done: Option<(&'static MeshMaterial3d<GunMaterial>, &'static MeshTag)>,
}

impl MadeOfItem<'_, '_> {
    pub fn plain(&self) -> Handle<StandardMaterial> {
        match self.plain {
            (Some(m), _) => m.0.clone(),
            (_, Some(b)) => b.0.clone(),
            _ => default(),
        }
    }

    /// Make another piece of the same stuff, as worn as this one.
    pub fn put_on(&self, other: &mut EntityCommands) {
        match self.done {
            Some((m, worn)) => other.insert((m.clone(), MeshTag::new(worn.value & WORN))),
            None => other.insert(MeshMaterial3d(self.plain())),
        };
    }
}

/// A piece of one of the guns in your own hands, whose wear follows the real thing.
#[derive(Component)]
struct Mine(Entity);

/// How worn, out of 255, a gun in perfect order looks: it's still been carried.
const FRESH: u32 = 40;

/// That as it goes in a piece's tag. The rest of the tag is `steady.rs`'s.
fn tagged(worn: u32) -> u32 {
    worn.min(255) >> 2 << 24
}

pub struct FinishPlugin;

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/finish.wesl");
        app.init_resource::<Made>().add_plugins(MaterialPlugin::<GunMaterial>::default()).add_systems(Update, (keep_up, put_on, wear).chain());
    }
}

/// A finish that's changed after the gun was made (they're lightened as they load) changes here too.
fn keep_up(mut events: MessageReader<AssetEvent<StandardMaterial>>, plain: Res<Assets<StandardMaterial>>, made: Res<Made>, mut guns: ResMut<Assets<GunMaterial>>) {
    for e in events.read() {
        let AssetEvent::Modified { id } = e else { continue };
        if let (Some(base), Some(h)) = (plain.get(*id), made.0.get(id))
            && let Some(mut m) = guns.get_mut(h)
        {
            m.base = base.clone();
        }
    }
}

/// Lamps, lenses and the dot in a sight stay as they are: only what's solid has a finish.
fn solid(m: &StandardMaterial) -> bool {
    m.alpha_mode == AlphaMode::Opaque && !m.unlit && m.emissive == LinearRgba::BLACK
}

#[allow(clippy::type_complexity)]
fn put_on(
    mut commands: Commands,
    new: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&ChildOf>,
    kits: Query<Has<PlayerGun>, With<GunKit>>,
    plain: Res<Assets<StandardMaterial>>,
    mut made: ResMut<Made>,
    mut guns: ResMut<Assets<GunMaterial>>,
    time: Res<Time>,
    mut due: Local<f32>,
) {
    // One that nothing's made of any more goes, and its pictures with it.
    *due -= time.delta_secs();
    if *due < 0.0 {
        *due = 5.0;
        made.0.retain(|_, h| !matches!(h, Handle::Strong(h) if std::sync::Arc::strong_count(h) == 1));
    }
    for (e, m) in &new {
        let Some((kit, mine)) = parents.iter_ancestors(e).find_map(|a| kits.get(a).ok().map(|mine| (a, mine))) else { continue };
        let Some(base) = plain.get(&m.0).filter(|b| solid(b)) else { continue };
        let gun = made
            .0
            .entry(m.id())
            .or_insert_with(|| {
                // The late ones are alloy and plastic: they scratch, but there's not much to rust.
                let alloy = m.0.path().is_some_and(|p| ["m4.glb", "l85.glb", "attachments.glb", "parts.glb", "hk416.glb", "m16.glb", "aug.glb", "famas.glb", "mp7.glb", "ump.glb", "mp5.glb"].iter().any(|n| p.path().ends_with(n)));
                let lined = m.0.path().is_some_and(|p| ["ak74m.glb", "rpk74.glb", "saiga12.glb", "vityaz.glb"].iter().any(|n| p.path().ends_with(n)));
                guns.add(GunMaterial { base: base.clone(), extension: Finish { how: Vec4::new(1.0, if alloy { 0.15 } else { 1.0 }, lined as u8 as f32, 0.0) } })
            })
            .clone();
        // Other people's have seen some use, no two the same amount.
        let worn = if mine { FRESH } else { 70 + (kit.index_u32().wrapping_mul(2_654_435_761) >> 25) };
        let mut c = commands.entity(e);
        c.try_remove::<MeshMaterial3d<StandardMaterial>>().try_insert((MeshMaterial3d(gun), Before(m.0.clone()), MeshTag::new(tagged(worn))));
        if mine {
            c.try_insert(Mine(kit));
        }
    }
}

/// Yours is as worn as it says in your bag.
fn wear(inv: Res<Inventory>, kits: Query<&GunKit>, mut mine: Query<(&Mine, &mut MeshTag)>, mut last: Local<Option<(u32, u32, usize)>>) {
    let Some(it) = inv.hand_item() else { return };
    let worn = ((1.0 - it.condition.clamp(0.0, 1.0)) * 215.0) as u32 + FRESH;
    // Only when it's another gun, it's got worse, or there's more of it to see.
    let now = Some((it.uid, worn, mine.iter().len()));
    if *last == now {
        return;
    }
    *last = now;
    for (m, mut tag) in &mut mine {
        if kits.get(m.0).is_ok_and(|k| k.gun == it.id) {
            let rest = tag.value & !WORN;
            tag.set_if_neq(MeshTag::new(rest | tagged(worn)));
        }
    }
}

/// A piece that's been given its finish, for trying what looks for parts on.
#[cfg(test)]
pub fn finished() -> impl Bundle {
    (Before(default()), MeshMaterial3d::<GunMaterial>(default()), MeshTag::new(tagged(FRESH)))
}
