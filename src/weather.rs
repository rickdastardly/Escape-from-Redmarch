//! Weather: showers and downpours on grey days, thunder and lightning in the worst of them, mist
//! some mornings, wind that gets up with the rain, and everything out of doors getting wet and
//! drying again.
//!
//! What it does is worked out from the clock alone (`forecast`), so everybody in a shared world has
//! the same weather, and a save needn't keep it.
//!
//! The rain is one lot of streaks that goes where you go (`shaders/rain.wesl`): a single draw, at
//! any strength. A small map of what's overhead, felt out a few rays a frame, keeps it off
//! anything under a roof and says where the drops land. The ground, roads, roofs and grass read how
//! wet and windy it is from the spare bits of the frame count every shader can see (`tell_shaders`).

use crate::{
    audio::{Sfx, SfxKind},
    carpentry::chance,
    figure::InTheWorld,
    physics::Colliders,
    settings::Settings,
    sky::{DayClock, grey},
    terrain::Terrain,
};
use bevy::{
    anti_alias::taa::temporal_anti_alias,
    asset::embedded_asset,
    core_pipeline::{
        core_3d::CORE_3D_DEPTH_FORMAT,
        schedule::{Core3d, Core3dSystems},
    },
    prelude::*,
    reflect::GetPath,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems,
        camera::ExtractedCamera,
        globals::GlobalsBuffer,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendState, CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction, DepthStencilState, FragmentState, PipelineCache, PrimitiveState, RenderPassDescriptor,
            RenderPipelineDescriptor, ShaderStages, ShaderType, StoreOp, TextureFormat, UniformBuffer, VertexState, binding_types::uniform_buffer,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        view::{ViewDepthStencilTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};
use rand::Rng;

/// What it's doing out there, each 0 to 1.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Elements {
    pub rain: f32,
    pub wind: f32,
    pub mist: f32,
    /// How wet the ground is. It takes hours to dry.
    pub wet: f32,
    /// Lightning, this instant.
    pub flash: f32,
    /// Set for looking at it (devview.rs): rain, wet, mist and wind.
    pub fixed: Option<[f32; 4]>,
}

impl Default for Elements {
    fn default() -> Self {
        Self { rain: 0.0, wind: CALM.wind, mist: 0.0, wet: CALM.wet, flash: 0.0, fixed: None }
    }
}

impl Elements {
    /// How far you can see somebody, as a share of how far you could on a clear day.
    pub fn sight(&self) -> f32 {
        1.0 - 0.45 * self.mist - 0.25 * self.rain
    }
    /// How far a noise carries.
    pub fn carry(&self) -> f32 {
        1.0 - 0.35 * self.rain - 0.08 * self.wind
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sort {
    pub rain: f32,
    pub wind: f32,
    pub mist: f32,
    pub wet: f32,
}

/// A grey day with nothing doing: a breeze, and the ground still damp from the last lot. (What the
/// shaders were drawn for.)
const CALM: Sort = Sort { rain: 0.0, wind: 0.4, mist: 0.0, wet: DAMP };
const DAMP: f32 = 0.35;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Something that wanders between 0 and 1, `often` times a day.
fn wander(now: f32, often: f32, seed: u32) -> f32 {
    let at = now.max(0.0) * often;
    let (i, f) = (at.floor() as u32, at.fract());
    chance(i, seed).lerp(chance(i + 1, seed), f * f * (3.0 - 2.0 * f))
}

/// It takes about this much of a day to clear up before a fine one, and to cloud over after.
const TURN: f32 = 0.05;

fn rain_at(now: f32) -> f32 {
    let (day, t) = (now.max(0.0) as u32, now.max(0.0).fract());
    if !grey(day) {
        return 0.0;
    }
    let mut much = smooth(0.52, 0.92, wander(now, 7.0, 4021));
    if !grey(day.saturating_sub(1)) {
        much *= smooth(0.0, TURN, t);
    }
    if !grey(day + 1) {
        much *= smooth(1.0, 1.0 - TURN, t);
    }
    // Your first morning's a dry one: there's enough to take in.
    much * smooth(1.44, 1.52, now)
}

/// The weather at a time (`DayClock::now`).
pub fn forecast(now: f32) -> Sort {
    let (day, t) = (now.max(0.0) as u32, now.max(0.0).fract());
    let rain = rain_at(now);
    // Wet from whatever's fallen in the last few hours, drying slowly.
    let dry = if grey(day) { DAMP } else { DAMP - 0.25 * smooth(0.25, 0.5, t) };
    let wet = (0..16).map(|k| smooth(0.0, 0.6, rain_at(now - k as f32 * 0.012)) * (1.0 - k as f32 / 16.0)).fold(dry, f32::max);
    // Mist lies in some mornings until the sun gets to it, and a little hangs about after rain.
    let morning = smooth(0.15, 0.24, t) * smooth(0.45, 0.33, t);
    let lies = if day > 1 && chance(day, 733) < 0.38 { 0.45 + 0.55 * chance(day, 91) } else { 0.0 };
    let mist = (morning * lies).max(0.25 * smooth(DAMP, 1.0, wet) * (1.0 - rain));
    let wind = (0.2 + 0.45 * wander(now, 11.0, 57) + 0.45 * rain).min(1.0) * (1.0 - 0.7 * morning * lies);
    Sort { rain, wind, mist, wet }
}

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/rain.wesl");
        app.init_resource::<Elements>()
            .init_resource::<Overhead>()
            .init_resource::<RainNow>()
            .add_systems(Update, (blow, strike).chain())
            .add_systems(PostUpdate, fall.after(TransformSystems::Propagate));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<Told>()
                .add_systems(RenderStartup, set_up)
                .add_systems(ExtractSchedule, (tell, send))
                .add_systems(Render, (tell_shaders, upload).in_set(RenderSystems::PrepareResourcesFlush))
                .add_systems(Core3d, draw.in_set(Core3dSystems::EarlyPostProcess).after(temporal_anti_alias));
        }
    }
}

fn blow(settings: Res<Settings>, clock: Res<DayClock>, mut now: ResMut<Elements>) {
    let is = match now.fixed {
        Some([rain, wet, mist, wind]) => Sort { rain, wet, mist, wind },
        // (Somebody who's picked a sky to keep gets that sky.)
        None if !settings.weather => CALM,
        None => forecast(clock.now()),
    };
    let want = Elements { rain: is.rain, wind: is.wind, mist: is.mist, wet: is.wet, ..*now };
    now.set_if_neq(want);
}

/// Lightning in the heaviest rain, and its thunder as far behind it as it's far off.
fn strike(time: Res<Time>, mut now: ResMut<Elements>, mut sfx: MessageWriter<Sfx>, mut next: Local<f32>, mut bolt: Local<Option<(f32, f32)>>, mut coming: Local<Vec<(f32, bool)>>) {
    let dt = time.delta_secs();
    coming.retain_mut(|(wait, near)| {
        *wait -= dt;
        if *wait <= 0.0 {
            sfx.write(Sfx { kind: SfxKind::Thunder(*near), at: None });
        }
        *wait > 0.0
    });
    if now.rain > 0.72 {
        *next -= dt;
        if *next <= 0.0 {
            let mut rng = rand::rng();
            let far: f32 = rng.random_range(0.0..1.0);
            // The first is a warning.
            *next = rng.random_range(14.0..46.0) * (1.6 - now.rain);
            *bolt = Some((0.0, 1.0 - 0.75 * far));
            coming.push((0.5 + 7.0 * far, far < 0.3));
        }
    } else {
        *next = next.max(6.0);
    }
    let mut lit = 0.0;
    if let Some((t, hard)) = bolt.as_mut() {
        *t += dt;
        // One stroke and a weaker one after it, both dying away: never a strobe.
        let stroke = |at: f32, fade: f32| if *t >= at { (-(*t - at) / fade).exp() } else { 0.0 };
        lit = (stroke(0.0, 0.09) + 0.6 * stroke(0.28, 0.22)).min(1.0) * *hard;
        if *t > 1.6 {
            *bolt = None;
            lit = 0.0;
        }
    }
    if now.flash != lit {
        now.flash = lit;
    }
}

// ---------------------------------------------------------------------------------------------
// The rain itself

/// How many squares across the map of what's overhead is, a metre each. (rain.wesl has the same.)
const ACROSS: i32 = 28;
const SQUARES: usize = (ACROSS * ACROSS) as usize;
/// Streaks at the heaviest, and splashes.
const STREAKS: u32 = 4200;
const SPLASHES: u32 = 1500;
/// Rays a frame spent feeling out what's overhead.
const RAYS: usize = 24;
/// From how far above your head they start.
const ABOVE: f32 = 16.0;

/// What `rain.wesl` needs to know. Nothing's drawn while there's none of it.
#[derive(Resource, ShaderType, Clone)]
struct RainNow {
    /// How far it has all fallen and blown (metres). w: how hard it's raining.
    gone: Vec4,
    /// Which way a drop goes, metres a second. w: the time.
    going: Vec4,
    /// Its colour, in the units of the finished picture.
    colour: Vec4,
    /// The height of whatever's overhead in each square, wrapped round.
    cover: [Vec4; SQUARES / 4],
}

impl Default for RainNow {
    fn default() -> Self {
        Self { gone: Vec4::ZERO, going: Vec4::NEG_Y, colour: Vec4::ZERO, cover: [Vec4::splat(-1e4); SQUARES / 4] }
    }
}

/// What's overhead, square by square: which square of the world each was last felt for, and the top
/// of whatever's there.
#[derive(Resource)]
struct Overhead {
    of: Vec<IVec2>,
    top: Vec<f32>,
    turn: usize,
}

impl Default for Overhead {
    fn default() -> Self {
        Self { of: vec![IVec2::MAX; SQUARES], top: vec![-1e4; SQUARES], turn: 0 }
    }
}

fn place_of(sq: IVec2) -> usize {
    (sq.x.rem_euclid(ACROSS) + sq.y.rem_euclid(ACROSS) * ACROSS) as usize
}

impl Overhead {
    /// Feel out a few squares round `eye`, the ones that have just come into range first.
    fn feel(&mut self, eye: Vec3, rays: usize, top: impl Fn(Vec2) -> f32) {
        let me = eye.xz().floor().as_ivec2();
        let square = |n: usize| me + IVec2::new(n as i32 % ACROSS, n as i32 / ACROSS) - ACROSS / 2;
        let mut left = rays;
        for n in 0..SQUARES {
            if left == 0 {
                return;
            }
            let sq = square(n);
            let k = place_of(sq);
            if self.of[k] != sq {
                (self.of[k], self.top[k]) = (sq, top(sq.as_vec2() + 0.5));
                left -= 1;
            }
        }
        // Then go round them all again, for whatever's been built or knocked down.
        for _ in 0..left.min(rays / 4) {
            self.turn = (self.turn + 1) % SQUARES;
            let sq = square(self.turn);
            self.top[place_of(sq)] = top(sq.as_vec2() + 0.5);
        }
    }
}

/// Metres a second straight down.
const FALL: f32 = 8.5;

#[allow(clippy::type_complexity)]
fn fall(
    time: Res<Time>,
    now: Res<Elements>,
    (terrain, colliders): (Option<Res<Terrain>>, Res<Colliders>),
    cam: Query<(&GlobalTransform, Option<&DistanceFog>), InTheWorld>,
    mut over: ResMut<Overhead>,
    mut shown: ResMut<RainNow>,
    mut gone: Local<Vec3>,
) {
    let (Ok((cam, fog)), Some(terrain), true) = (cam.single(), terrain, now.rain > 0.02) else {
        shown.gone.w = 0.0;
        *gone = Vec3::ZERO;
        return;
    };
    let eye = cam.translation();
    over.feel(eye, RAYS, |at| {
        let ground = terrain.height(at.x, at.y);
        let from = Vec3::new(at.x, eye.y + ABOVE, at.y);
        let down = (from.y - ground).max(0.0);
        colliders.raycast(from, Vec3::NEG_Y, down).map_or(ground, |h| from.y - h.dist).max(ground)
    });
    let blown = 0.6 + 3.6 * now.wind;
    let going = Vec3::new(0.88 * blown, -FALL, 0.47 * blown);
    *gone += going * time.delta_secs();
    // Rain is a little lighter than what's behind it, being full of sky.
    let sky = fog.map_or(Vec3::splat(0.1), |f| f.color.to_linear().to_vec3());
    for (k, top) in over.top.iter().enumerate() {
        shown.cover[k / 4][k % 4] = *top;
    }
    (shown.gone, shown.going, shown.colour) = (gone.extend(now.rain), going.extend(time.elapsed_secs_wrapped()), (sky * (1.35 + 2.0 * now.flash)).extend(1.0));
}

/// The rain on its way to the graphics card. It has a pass of its own because it has to go on after the
/// smoothing from frame to frame (TAA), which takes anything this thin and quick for noise.
#[derive(Resource)]
struct RainPass {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedRenderPipelineId,
    now: UniformBuffer<RainNow>,
}

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

fn set_up(mut commands: Commands, server: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new("rain", &BindGroupLayoutEntries::sequential(ShaderStages::VERTEX_FRAGMENT, (uniform_buffer::<ViewUniform>(true), uniform_buffer::<RainNow>(false))));
    let shader: Handle<Shader> = server.load("embedded://holdout/shaders/rain.wesl");
    let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("rain".into()),
        layout: vec![layout.clone()],
        vertex: VertexState { shader: shader.clone(), entry_point: Some("vertex".into()), ..default() },
        primitive: PrimitiveState { cull_mode: None, ..default() },
        depth_stencil: Some(DepthStencilState {
            format: CORE_3D_DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: default(),
            bias: default(),
        }),
        fragment: Some(FragmentState {
            shader,
            entry_point: Some("fragment".into()),
            targets: vec![Some(ColorTargetState { format: FORMAT, blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(RainPass { layout, pipeline, now: UniformBuffer::from(RainNow::default()) });
}

fn send(shown: Extract<Res<RainNow>>, pass: Option<ResMut<RainPass>>) {
    if let Some(mut pass) = pass {
        if shown.gone.w > 0.0 || pass.now.get().gone.w > 0.0 {
            *pass.now.get_mut() = (**shown).clone();
        }
    }
}

fn upload(pass: Option<ResMut<RainPass>>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    if let Some(mut pass) = pass.filter(|p| p.now.get().gone.w > 0.0) {
        pass.now.write_buffer(&device, &queue);
    }
}

fn draw(view: ViewQuery<(&ExtractedCamera, &ViewTarget, &ViewDepthStencilTexture, &ViewUniformOffset)>, pass: Option<Res<RainPass>>, views: Res<ViewUniforms>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (camera, target, depth, offset) = view.into_inner();
    let Some(pass) = pass.filter(|p| p.now.get().gone.w > 0.0 && target.main_texture_format() == FORMAT) else { return };
    let (Some(pipeline), Some(view), Some(now)) = (cache.get_render_pipeline(pass.pipeline), views.uniforms.binding(), pass.now.binding()) else { return };
    let group = ctx.render_device().create_bind_group("rain", &cache.get_bind_group_layout(&pass.layout), &BindGroupEntries::sequential((view, now)));
    let mut p = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("rain"),
        color_attachments: &[Some(target.get_unsampled_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    p.set_render_pipeline(pipeline);
    p.set_bind_group(0, &group, &[offset.offset]);
    if let Some(viewport) = camera.viewport.as_ref() {
        p.set_camera_viewport(viewport);
    }
    p.draw(0..(STREAKS + SPLASHES) * 6, 0..1);
}

// ---------------------------------------------------------------------------------------------
// Telling the shaders

#[derive(Resource, Default)]
struct Told(u32);

/// Rain, wind and wet as the top three bytes of a number.
fn pack(e: &Elements) -> u32 {
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(e.wet) << 8 | byte(e.wind) << 16 | byte(e.rain) << 24
}

fn tell(now: Extract<Res<Elements>>, mut told: ResMut<Told>) {
    told.0 = pack(&now);
}

/// Every shader can read the frame count, and none of them looks past the lowest six bits of it: the
/// rest carry the weather. That costs nothing, where a uniform for each of several hundred materials
/// would mean writing all of them out again whenever it changes.
fn tell_shaders(told: Res<Told>, mut globals: ResMut<GlobalsBuffer>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    if let Ok(count) = globals.buffer.get_mut().path_mut::<u32>("frame_count") {
        *count = *count & 0xFF | told.0;
        globals.buffer.write_buffer(&device, &queue);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_days_are_wet() {
        let (mut wet, mut hard, mut misty, n) = (0, 0, 0, 40 * 200);
        let mut was = forecast(0.0);
        for i in 1..n {
            let now = i as f32 / 200.0;
            let is = forecast(now);
            for v in [is.rain, is.wind, is.mist, is.wet] {
                assert!((0.0..=1.0).contains(&v), "{now}: {is:?}");
            }
            // It comes on and goes off, and never jumps. (Seven minutes between these.)
            assert!((is.rain - was.rain).abs() < 0.25 && (is.mist - was.mist).abs() < 0.2, "{now}: {was:?} {is:?}");
            assert!(grey(now as u32) || is.rain == 0.0, "rain out of a clear sky at {now}");
            wet += (is.rain > 0.1) as u32;
            hard += (is.rain > 0.72) as u32;
            misty += (is.mist > 0.35) as u32;
            was = is;
        }
        let share = |x: u32| x as f32 / n as f32;
        println!("rain {:.2}, storms {:.2}, mist {:.2}", share(wet), share(hard), share(misty));
        assert!((0.10..0.40).contains(&share(wet)), "{}", share(wet));
        assert!((0.02..0.16).contains(&share(hard)), "{}", share(hard));
        assert!((0.01..0.15).contains(&share(misty)), "{}", share(misty));
        // Dry to begin with.
        assert!((0..45).all(|k| forecast(1.0 + k as f32 / 100.0).rain == 0.0));
    }

    #[test]
    fn feels_out_what_is_overhead() {
        let mut over = Overhead::default();
        // A shed four metres square, three high.
        let top = |at: Vec2| if at.x.abs() < 2.0 && at.y.abs() < 2.0 { 3.0 } else { 0.0 };
        for _ in 0..SQUARES / RAYS + 1 {
            over.feel(Vec3::ZERO, RAYS, top);
        }
        let at = |x: i32, y: i32| over.top[place_of(IVec2::new(x, y))];
        assert_eq!((at(0, 0), at(-2, 1), at(2, 0), at(-13, 13)), (3.0, 3.0, 0.0, 0.0));
        // Walking on brings in new squares, and the old ones are soon put right.
        for k in 0..40 {
            over.feel(Vec3::new(k as f32 * 0.5, 0.0, 0.0), RAYS, top);
        }
        for _ in 0..SQUARES / RAYS {
            over.feel(Vec3::new(20.0, 0.0, 0.0), RAYS, top);
        }
        assert!(over.top.iter().all(|t| *t == 0.0));
    }
}
