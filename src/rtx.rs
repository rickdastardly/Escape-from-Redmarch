//! RTX mode: hardware ray-traced lighting through Bevy Solari.
//!
//! Build with `--features rtx` and press F8 in game. On a GPU with ray tracing (NVIDIA RTX,
//! AMD RX 6000 or newer, Intel Arc) Solari replaces shadow maps, ambient occlusion and
//! screen-space reflections with ray-traced direct light, soft shadows and multi-bounce global illumination.
//! Without a denoiser the ray-traced image is a little grainy; DLSS Ray Reconstruction is the
//! planned next step (Bevy supports it behind its `dlss` feature, which needs NVIDIA's SDK).
//!
//! The raster renderer stays the default and the fallback: on a GPU without ray tracing, or a
//! build without the feature, F8 just says so and nothing else changes.
//!
//! How the world is fed to the ray tracer:
//! * Every opaque mesh that casts a shadow gets a `RaytracingMesh3d` pointing at a cleaned-up
//!   copy of its mesh (Solari wants exactly position, normal, UV and tangent, with 32-bit
//!   indices). The visible mesh is untouched, so vertex colours still show on screen.
//! * Grass, view models, ghosts and other non-shadow-casters are left out. That keeps the
//!   acceleration structure small and stops your own rifle shadowing the world.
//! * Solari ignores point lights, so each campfire gets an invisible glowing ember sphere
//!   that only the ray tracer sees.

use crate::Notify;
use bevy::prelude::*;

/// Whether ray tracing is available on this machine, and whether it is on.
#[derive(Resource, Default, Clone, Copy)]
pub struct RtxState {
    /// The `rtx` feature was compiled in and the GPU supports hardware ray queries.
    pub supported: bool,
    pub enabled: bool,
}

/// It's about to look like something else: whatever the ray tracer made of it is out of date.
#[cfg_attr(not(feature = "rtx"), allow(unused_variables))]
pub fn forget(e: &mut EntityCommands) {
    #[cfg(feature = "rtx")]
    e.try_remove::<(bevy::solari::prelude::RaytracingMesh3d, solari::SkipRt)>();
}

/// Marks a light that should be turned into an emissive proxy for the ray tracer.
#[derive(Component)]
pub struct FireLight;

pub struct RtxPlugin;

impl Plugin for RtxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RtxState>()
            // Draw everything opaque to a G-buffer first: screen-space reflections need it, and so
            // does ray tracing, so F8 doesn't have to rebuild every material.
            .insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::deferred())
            .add_systems(Update, toggle_rtx);

        // (It can't be set up without a graphics card, so the automatic players go without.)
        #[cfg(feature = "rtx")]
        if !crate::monkey::blind() {
            app.add_plugins(bevy::solari::prelude::SolariPlugins)
                .init_resource::<solari::RtMeshCache>()
                .add_systems(Update, (solari::tag_raytracing_meshes, solari::tag_surfaces, solari::tag_trees, solari::spawn_fire_proxies).run_if(|s: Res<RtxState>| s.enabled))
                .add_systems(Update, (solari::apply_camera, solari::forget));
        }
    }

    #[cfg(feature = "rtx")]
    fn finish(&self, app: &mut App) {
        use bevy::render::{RenderApp, renderer::RenderDevice};
        let supported = app
            .get_sub_app(RenderApp)
            .and_then(|r| r.world().get_resource::<RenderDevice>())
            .is_some_and(|d| d.features().contains(bevy::solari::SolariPlugins::required_wgpu_features()));
        // Ray tracing starts off (Solari is grainy without a denoiser); F8 or HOLDOUT_RTX=1 turns it on.
        let want = std::env::var("HOLDOUT_RTX").map(|v| v == "1").unwrap_or(false);
        // Solari binds each mesh buffer whole, and many GPUs (and drivers) cap a binding at 128 MiB.
        // Keep the shared vertex buffers under that so the ray tracer never trips the limit.
        if let Some(mut s) = app.get_sub_app_mut(RenderApp).and_then(|r| r.world_mut().get_resource_mut::<bevy::render::mesh::allocator::MeshAllocatorSettings>()) {
            s.max_slab_size = 96 * 1024 * 1024;
            s.large_threshold = 64 * 1024 * 1024;
        }
        app.insert_resource(RtxState { supported, enabled: supported && want });
        info!("RTX mode: {}", if supported { "available" } else { "not supported by this GPU" });
    }
}

fn toggle_rtx(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<RtxState>, mut notify: MessageWriter<Notify>, mut announced: Local<bool>) {
    if !*announced && state.enabled {
        *announced = true;
        notify.write(Notify("Ray-traced lighting on (F8 to switch off)".into()));
    }
    if !keys.just_pressed(KeyCode::F8) {
        return;
    }
    if !cfg!(feature = "rtx") {
        notify.write(Notify("Ray tracing isn't in this build. Rebuild with --features rtx".into()));
        return;
    }
    if !state.supported {
        notify.write(Notify("This graphics card doesn't support hardware ray tracing".into()));
        return;
    }
    state.enabled = !state.enabled;
    notify.write(Notify(if state.enabled { "Ray-traced lighting on".into() } else { "Ray-traced lighting off (raster)".into() }));
}

#[cfg(feature = "rtx")]
mod solari {
    use super::{FireLight, RtxState};
    use crate::{player::PlayerCamera, sky::Celestial, surface::{SurfaceMaterial, Surfaces}, weapons::{ViewModel, ViewRoot}};
    use bevy::{
        asset::AssetId,
        camera::CameraMainTextureUsages,
        core_pipeline::prepass::MotionVectorPrepass,
        light::NotShadowCaster,
        mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
        platform::collections::HashMap,
        prelude::*,
        render::render_resource::TextureUsages,
        solari::prelude::{RaytracingMesh3d, SolariLighting},
    };

    /// Ray-tracing-ready copies of meshes, keyed by the original, so shared meshes are converted once.
    #[derive(Resource, Default)]
    pub struct RtMeshCache {
        map: HashMap<AssetId<Mesh>, Option<Handle<Mesh>>>,
        ember: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    }

    /// Let a copy go once nothing uses the mesh it came from: buildings and woods come and go as
    /// you travel, and every copy is held on the graphics card.
    pub fn forget(mut cache: ResMut<RtMeshCache>, mut gone: MessageReader<AssetEvent<Mesh>>) {
        for e in gone.read() {
            if let AssetEvent::Unused { id } = e {
                cache.map.remove(id);
            }
        }
    }

    /// Strip a mesh down to the exact layout Solari accepts. Returns None for meshes it can't use.
    fn rt_copy(src: &Mesh) -> Option<Mesh> {
        if src.primitive_topology() != PrimitiveTopology::TriangleList {
            return None;
        }
        let mut m = src.clone();
        if !m.contains_attribute(Mesh::ATTRIBUTE_NORMAL) {
            if m.indices().is_some() {
                m.compute_normals();
            } else {
                m.compute_flat_normals();
            }
        }
        let keep = [Mesh::ATTRIBUTE_POSITION.id, Mesh::ATTRIBUTE_NORMAL.id, Mesh::ATTRIBUTE_UV_0.id, Mesh::ATTRIBUTE_TANGENT.id];
        let extra: Vec<_> = m.try_attributes().ok()?.map(|(a, _)| a.id).filter(|id| !keep.contains(id)).collect();
        for id in extra {
            m.remove_attribute(id);
        }
        let n = m.count_vertices();
        let indices = match m.indices() {
            Some(Indices::U32(v)) => v.clone(),
            Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
            None => (0..n as u32).collect(),
        };
        m.insert_indices(Indices::U32(indices));
        if !m.contains_attribute(Mesh::ATTRIBUTE_UV_0) {
            m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; n]);
        }
        if !m.contains_attribute(Mesh::ATTRIBUTE_TANGENT) && m.generate_tangents().is_err() {
            m.insert_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0f32, 0.0, 0.0, 1.0]; n]);
        }
        // Attribute order matters to Solari's compatibility check, so rebuild in the right order.
        let mut out = Mesh::new(PrimitiveTopology::TriangleList, m.asset_usage);
        for attr in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_UV_0, Mesh::ATTRIBUTE_TANGENT] {
            let values: VertexAttributeValues = m.attribute(attr.id)?.clone();
            out.insert_attribute(attr, values);
        }
        out.insert_indices(m.indices()?.clone());
        out.enable_raytracing = true;
        Some(out)
    }

    /// Give every opaque, shadow-casting mesh a ray tracing twin. Runs each frame but only
    /// touches entities that don't have one yet, so it's free once the world is converted.
    #[allow(clippy::type_complexity)]
    pub fn tag_raytracing_meshes(
        mut commands: Commands,
        mut cache: ResMut<RtMeshCache>,
        mut meshes: ResMut<Assets<Mesh>>,
        materials: Res<Assets<StandardMaterial>>,
        q: Query<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>, Has<bevy::mesh::skinning::SkinnedMesh>), (Without<RaytracingMesh3d>, Without<NotShadowCaster>, Without<SkipRt>, Without<crate::FarCopy>)>,
        names: Query<&Name>,
        parents: Query<&ChildOf>,
        places: Query<&GlobalTransform>,
        first_person: Query<(), Or<(With<PlayerCamera>, With<ViewRoot>, With<ViewModel>, With<crate::own_body::OwnBody>)>>,
        mut stats: Local<(usize, usize)>,
    ) {
        let log_stats = std::env::var("HOLDOUT_RT_STATS").is_ok();
        for (e, mesh, mat, skinned) in &q {
            // Your own gun and arms hang off the camera. Glb parts arrive before their shadow
            // flag does, so check the family: in the ray traced scene they'd shade the world.
            if parents.iter_ancestors(e).any(|a| first_person.contains(a)) {
                commands.entity(e).insert(SkipRt);
                continue;
            }
            // Models from the asset server arrive a few frames late; try again once loaded.
            if !skinned && (meshes.get(&mesh.0).is_none() || materials.get(&mat.0).is_none()) {
                continue;
            }
            // Solari can't animate skinned meshes (characters), so they'd sit in the ray traced
            // scene in their bind pose; leave them out.
            let usable = !skinned && materials.get(&mat.0).is_some_and(|m| !m.unlit && matches!(m.alpha_mode, AlphaMode::Opaque));
            let handle = if usable {
                let id = mesh.0.id();
                if !cache.map.contains_key(&id) {
                    let copy = meshes.get(&mesh.0).and_then(rt_copy).map(|m| meshes.add(m));
                    if log_stats && let Some(h) = &copy {
                        let n = meshes.get(h).map_or(0, |m| m.count_vertices());
                        stats.0 += 1;
                        stats.1 += n;
                        if n > 5000 {
                            let mut name = names.get(e).map(|n| n.to_string()).unwrap_or_default();
                            if let Ok(p) = parents.get(e) {
                                name += &format!(" / parent {}", names.get(p.parent()).map(|n| n.to_string()).unwrap_or_default());
                            }
                            let at = places.get(e).map(|t| t.translation()).unwrap_or_default();
                            info!("RT copy {n} verts: '{name}' at {at:.0}");
                        }
                        if stats.0 % 100 == 0 || n > 5000 {
                            info!("RT totals: {} meshes, {} verts", stats.0, stats.1);
                        }
                    }
                    cache.map.insert(id, copy);
                }
                cache.map[&id].clone()
            } else {
                None
            };
            match handle {
                Some(h) => commands.entity(e).insert(RaytracingMesh3d(h)),
                None => commands.entity(e).insert(SkipRt),
            };
        }
    }

    /// Worn town surfaces (surface.rs) use their own shader, which Solari can't read. Give each a
    /// child that only the ray tracer sees, with the same shape and the plain material.
    pub fn tag_surfaces(
        mut commands: Commands,
        mut cache: ResMut<RtMeshCache>,
        mut meshes: ResMut<Assets<Mesh>>,
        surfaces: Res<Surfaces>,
        q: Query<(Entity, &Mesh3d, &MeshMaterial3d<SurfaceMaterial>), (Without<SkipRt>, Without<NotShadowCaster>)>,
    ) {
        for (e, mesh, mat) in &q {
            commands.entity(e).insert(SkipRt);
            let Some(worn) = surfaces.worn.values().find(|w| w.material.id() == mat.id()) else { continue };
            let copy = cache.map.entry(mesh.0.id()).or_insert_with(|| meshes.get(&mesh.0).and_then(rt_copy).map(|m| meshes.add(m)));
            if let Some(copy) = copy.clone() {
                commands.entity(e).with_child((SurfaceProxy, RaytracingMesh3d(copy), MeshMaterial3d(worn.ray_traced.clone()), Transform::default()));
            }
        }
    }

    /// Nor can it read a tree that moves (sway.rs). It gets the trunk, standing still. (Needles are
    /// cut out of pictures, which it can't see through.)
    pub fn tag_trees(
        mut commands: Commands,
        mut cache: ResMut<RtMeshCache>,
        mut meshes: ResMut<Assets<Mesh>>,
        world: Res<crate::world::WorldAssets>,
        q: Query<(Entity, &Mesh3d, &MeshMaterial3d<crate::sway::SwayMaterial>), Without<SkipRt>>,
    ) {
        for (e, mesh, mat) in &q {
            commands.entity(e).insert(SkipRt);
            if mat.id() != world.bark_sway.id() {
                continue;
            }
            let copy = cache.map.entry(mesh.0.id()).or_insert_with(|| meshes.get(&mesh.0).and_then(rt_copy).map(|m| meshes.add(m)));
            if let Some(copy) = copy.clone() {
                commands.entity(e).with_child((SurfaceProxy, RaytracingMesh3d(copy), MeshMaterial3d(world.bark_mat.clone()), Transform::default()));
            }
        }
    }

    /// The ray tracer's stand-in for a worn surface.
    #[derive(Component)]
    pub struct SurfaceProxy;

    /// Entities checked and left out of the ray traced scene.
    #[derive(Component)]
    pub struct SkipRt;

    #[derive(Component)]
    pub struct FireProxy;

    /// Solari only lights the scene with emissive meshes and directional lights, so each
    /// campfire's point light gets a glowing sphere that only the ray tracer can see.
    pub fn spawn_fire_proxies(
        mut commands: Commands,
        mut cache: ResMut<RtMeshCache>,
        mut meshes: ResMut<Assets<Mesh>>,
        mut materials: ResMut<Assets<StandardMaterial>>,
        fires: Query<(Entity, &PointLight), (With<FireLight>, Without<Children>)>,
    ) {
        if fires.is_empty() {
            return;
        }
        let (mesh, mat) = cache
            .ember
            .get_or_insert_with(|| {
                let mesh = rt_copy(&Sphere::new(0.3).mesh().ico(2).unwrap()).expect("sphere is a triangle list");
                // About 9,000 lm leaving a 0.3 m sphere: L = flux / (pi * area).
                let nits = crate::world::CAMPFIRE_LUMENS / (std::f32::consts::PI * 4.0 * std::f32::consts::PI * 0.09);
                let mat = StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(1.0, 0.55, 0.25) * nits, ..default() };
                (meshes.add(mesh), materials.add(mat))
            })
            .clone();
        for (e, _) in &fires {
            commands.entity(e).with_child((FireProxy, RaytracingMesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, -0.2, 0.0)));
        }
    }

    /// Ray tracing settings tuned for a laptop RTX card. Bevy's defaults (8 light samples a
    /// pixel, 3 bounces, 40,000 cache cells a frame) are aimed at a desktop 4080 with DLSS Ray
    /// Reconstruction; that's roughly 4x the rays. ReSTIR reuses samples between neighbouring pixels and
    /// frames, so far fewer rays give a cleaner picture.
    fn lighting() -> SolariLighting {
        SolariLighting {
            restir: true,
            confidence_weight_cap: 12.0,
            primary_di_samples: 2,
            secondary_di_samples: 1,
            max_bounces: 1,
            world_cache_max_temporal_samples: 48.0,
            world_cache_direct_light_sample_count: 8,
            world_cache_max_gi_ray_distance: 30.0,
            world_cache_cell_updates_soft_target: 12_000,
            world_cache_position_base_cell_size: 0.25,
            ..default()
        }
    }

    /// Put Solari on the player camera (or take it off) to match `RtxState`. Switching off also
    /// drops the ray traced scene, so the GPU stops rebuilding it every frame. (`sky::dress_camera`
    /// takes the screen-space effects off while this is on.)
    #[allow(clippy::type_complexity)]
    pub fn apply_camera(
        mut commands: Commands,
        state: Res<RtxState>,
        cam: Query<(Entity, Has<SolariLighting>), With<PlayerCamera>>,
        mut sun: Query<&mut DirectionalLight, With<Celestial>>,
        proxies: Query<Entity, With<SurfaceProxy>>,
        tagged: Query<Entity, (Or<(With<RaytracingMesh3d>, With<SkipRt>)>, Without<SurfaceProxy>)>,
        mut cache: ResMut<RtMeshCache>,
    ) {
        let Ok((e, has)) = cam.single() else { return };
        if has == state.enabled {
            return;
        }
        if state.enabled {
            commands.entity(e).insert((MotionVectorPrepass, lighting(), CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING)));
        } else {
            commands.entity(e).remove::<SolariLighting>();
            for p in &proxies {
                commands.entity(p).despawn();
            }
            for t in &tagged {
                commands.entity(t).remove::<(RaytracingMesh3d, SkipRt)>();
            }
            cache.map.clear();
        }
        // Solari traces its own shadows, so shadow maps would only cost time.
        for mut l in &mut sun {
            l.shadow_maps_enabled = !state.enabled;
        }
    }
}
