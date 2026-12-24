//! Keeping the frame rate up. The game watches how long frames take while you play, and when
//! they're slower than you asked for (`Settings::keep_fps`) it draws a little more cheaply, one
//! step at a time down `LADDER`; with time to spare it comes back up. The costly things you'd
//! miss least go first. Whatever it settles on is where the next start begins.

use crate::{UiMode, player::PlayerCamera, settings::{Binds, Settings}};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::RenderTarget,
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat, TextureUsages},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
    window::{PrimaryWindow, WindowRef},
};

/// How hard everything's drawn at one step of the ladder.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rung {
    /// Steps through the fog.
    pub fog: u32,
    /// The most a shadow map may measure, and how far shadows go.
    pub shadow_map: usize,
    pub shadow_far: f32,
    /// Directions looked in for shade in corners; 0 leaves it out.
    pub occlusion: u32,
    /// Steps along a reflection; 0 leaves them out.
    pub mirror: u32,
    /// The size the world's drawn at, next to the window.
    pub scale: f32,
}

pub const LADDER: [Rung; 8] = [
    Rung { fog: 56, shadow_map: 4096, shadow_far: 150.0, occlusion: 4, mirror: 192, scale: 1.0 },
    Rung { fog: 40, shadow_map: 4096, shadow_far: 130.0, occlusion: 3, mirror: 128, scale: 1.0 },
    Rung { fog: 32, shadow_map: 2048, shadow_far: 110.0, occlusion: 3, mirror: 96, scale: 1.0 },
    Rung { fog: 32, shadow_map: 2048, shadow_far: 90.0, occlusion: 3, mirror: 96, scale: 0.88 },
    Rung { fog: 32, shadow_map: 2048, shadow_far: 80.0, occlusion: 2, mirror: 64, scale: 0.77 },
    Rung { fog: 24, shadow_map: 2048, shadow_far: 70.0, occlusion: 2, mirror: 0, scale: 0.67 },
    Rung { fog: 0, shadow_map: 1024, shadow_far: 60.0, occlusion: 0, mirror: 0, scale: 0.67 },
    Rung { fog: 0, shadow_map: 1024, shadow_far: 50.0, occlusion: 0, mirror: 0, scale: 0.5 },
];

/// The step it's on.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Rate(pub usize);

impl Rate {
    pub fn rung(&self) -> Rung {
        LADDER[self.0.min(LADDER.len() - 1)]
    }
}

/// What the frame rate's been doing.
#[derive(Resource, Default, Debug)]
struct Watch {
    /// The last frames, in ms.
    frames: Vec<f32>,
    /// Seconds to leave it alone: a new step takes a moment to settle.
    rest: f32,
    /// The step it came down from and how long frames took there, until it's known to have helped.
    before: Option<(usize, f32)>,
    /// Steps down that didn't help, one after another: the graphics card isn't what's slow.
    in_vain: u32,
    /// Seconds with time to spare, and the step that turned out too much.
    spare: f32,
    too_much: Option<usize>,
}

/// Frames looked at before deciding.
const ENOUGH: usize = 150;

impl Watch {
    /// A frame took `ms`. Says which step to go to, if it's time to.
    fn frame(&mut self, ms: f32, at: usize, target_ms: f32) -> Option<usize> {
        if self.rest > 0.0 {
            self.rest -= ms / 1000.0;
            self.frames.clear();
            return None;
        }
        self.frames.push(ms);
        if self.frames.len() < ENOUGH {
            return None;
        }
        let mut f = std::mem::take(&mut self.frames);
        f.sort_by(f32::total_cmp);
        // Three quarters of the frames are at least this quick: a stray slow one doesn't matter.
        let took = f[ENOUGH * 3 / 4];
        if let Some((from, was)) = self.before.take() {
            if took > was * 0.96 {
                self.in_vain += 1;
                if self.in_vain >= 2 {
                    // It isn't the drawing. Back up, and don't try again for a good while.
                    self.rest = 120.0;
                    self.in_vain = 0;
                    return Some(from.saturating_sub(1).min(at));
                }
            } else {
                self.in_vain = 0;
            }
        }
        if took > target_ms * 1.04 && at + 1 < LADDER.len() {
            self.before = Some((at, took));
            (self.rest, self.spare) = (2.5, 0.0);
            self.too_much = Some(at);
            // Miles off: two steps at once.
            return Some((at + if took > target_ms * 1.7 { 2 } else { 1 }).min(LADDER.len() - 1));
        }
        self.spare = if took < target_ms * 0.72 { self.spare + f.iter().sum::<f32>() / 1000.0 } else { 0.0 };
        // The step it had to leave needs longer before it's tried again.
        let wait = if self.too_much == Some(at.wrapping_sub(1)) { 90.0 } else { 12.0 };
        if at > 0 && self.spare > wait {
            (self.rest, self.spare) = (2.5, 0.0);
            return Some(at - 1);
        }
        None
    }
}

pub struct SmoothPlugin;

impl Plugin for SmoothPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/upscale.wesl");
        // (Filming and test pictures are drawn as they're asked for, however long it takes.)
        let start = std::env::var("HOLDOUT_RUNG").ok().and_then(|v| v.parse().ok());
        let start = start.unwrap_or_else(|| if tests() { 0 } else { app.world().get_resource::<Settings>().map_or(0, |s| s.rung as usize) });
        app.insert_resource(Rate(start))
            .init_resource::<Watch>()
            .init_resource::<ViewScale>()
            .add_plugins(Material2dPlugin::<Upscale>::default())
            .add_systems(Update, (watch.run_if(|| !tests()), size_up).chain());
    }
}

fn tests() -> bool {
    std::env::vars_os().any(|(k, _)| k.to_string_lossy().starts_with("HOLDOUT_"))
}

fn watch(time: Res<Time<Real>>, mode: Res<UiMode>, windows: Query<&Window, With<PrimaryWindow>>, monitors: Query<&bevy::window::Monitor>, mut settings: ResMut<Settings>, binds: Res<Binds>, mut w: ResMut<Watch>, mut rate: ResMut<Rate>, mut save: Local<f32>) {
    let dt = time.delta_secs();
    if *save > 0.0 {
        *save -= dt;
        if *save <= 0.0 {
            settings.save(&binds);
        }
    }
    let focused = windows.single().is_ok_and(|w| w.focused);
    if *mode != UiMode::Play || !focused || settings.keep_fps == 0 || settings.rtx {
        // Menus say nothing about the world's cost, and coming back takes a moment.
        w.rest = w.rest.max(2.0);
        if settings.keep_fps == 0 && rate.0 != 0 {
            rate.0 = 0;
        }
        return;
    }
    // Waiting for the screen isn't being slow.
    let mut fps = settings.keep_fps as f32;
    if settings.vsync {
        let refresh = monitors.iter().filter_map(|m| m.refresh_rate_millihertz).max().map_or(60.0, |r| r as f32 / 1000.0);
        fps = fps.min(refresh * 0.97);
    }
    if let Some(to) = w.frame(dt * 1000.0, rate.0, 1000.0 / fps)
        && to != rate.0
    {
        info!("Frame rate: step {} to {to} to keep {fps:.0} a second", rate.0);
        rate.0 = to;
        settings.bypass_change_detection().rung = to as u8;
        *save = 5.0;
    }
}

/// How big the world's drawn, next to the window: what a point on it has to be divided by.
#[derive(Resource, Debug)]
pub struct ViewScale(pub f32);

impl Default for ViewScale {
    fn default() -> Self {
        Self(1.0)
    }
}

/// The world's picture on its way to the window.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Upscale {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
    #[uniform(2)]
    sharpen: Vec4,
}

impl Material2d for Upscale {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/upscale.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Opaque
    }
}

#[derive(Component)]
struct Sheet;

/// Draw the world at the size this step asks for: straight to the window at full size, else to a
/// picture that a second camera spreads over it. The HUD is always drawn at full size.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn size_up(
    mut commands: Commands,
    rate: Res<Rate>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cams: Query<(Entity, &mut RenderTarget), With<PlayerCamera>>,
    mut sheets: Query<(Entity, Option<&mut Transform>), With<Sheet>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<Upscale>>,
    mut view: ResMut<ViewScale>,
    mut now: Local<Option<(UVec2, UVec2)>>,
) {
    let (Ok(w), Ok((_, mut target))) = (windows.single(), cams.single_mut()) else { return };
    let full = w.physical_size();
    if full.x < 64 || full.y < 64 {
        return; // minimised
    }
    let scale = rate.rung().scale;
    let size = ((full.as_vec2() * scale / 2.0).round() * 2.0).as_uvec2().max(UVec2::splat(64));
    if scale > 0.99 {
        if now.take().is_some() {
            *target = RenderTarget::Window(WindowRef::Primary);
            view.0 = 1.0;
            for (e, _) in &sheets {
                commands.entity(e).despawn();
            }
        }
        return;
    }
    if *now == Some((full, size)) {
        return;
    }
    let had = now.replace((full, size)).is_some();
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(extent, TextureDimension::D2, TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    img.sampler = bevy::image::ImageSampler::linear();
    let picture = images.add(img);
    *target = RenderTarget::Image(picture.clone().into());
    view.0 = size.x as f32 / w.width();
    if had {
        for (e, _) in &mut sheets {
            commands.entity(e).despawn();
        }
    }
    let mat = mats.add(Upscale { picture, sharpen: Vec4::new(0.35 * (1.0 - scale) + 0.15, 0.0, 0.0, 0.0) });
    commands.spawn((Sheet, Camera2d, Camera { order: 1, ..default() }, Msaa::Off, Tonemapping::None, IsDefaultUiCamera));
    commands.spawn((Sheet, Mesh2d(meshes.add(Rectangle::new(w.width(), w.height()))), MeshMaterial2d(mat), Transform::default()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play for a while with frames taking `ms(step)`, and see where it ends up.
    fn settle(from: usize, target: f32, secs: f32, ms: impl Fn(usize) -> f32) -> (usize, u32) {
        let (mut w, mut at, mut t, mut changes) = (Watch::default(), from, 0.0, 0);
        while t < secs {
            let took = ms(at);
            t += took / 1000.0;
            if let Some(to) = w.frame(took, at, target) {
                changes += (to != at) as u32;
                at = to;
            }
        }
        (at, changes)
    }

    #[test]
    fn it_finds_the_step_that_keeps_up() {
        // Each step is a sixth quicker than the last, and 100 a second wants 10 ms.
        let card = |i: usize| 17.0 * 0.84f32.powi(i as i32);
        let (at, changes) = settle(0, 10.0, 60.0, card);
        assert!(card(at) <= 10.4 && card(at - 1) > 10.0, "it stopped at {at}");
        assert!(changes <= 5, "{changes} changes in a minute");
        // From too far down, back up, without hunting to and fro.
        let (at, changes) = settle(7, 10.0, 300.0, card);
        assert!((3..=6).contains(&at) && changes < 12, "{at} after {changes}");
        // Quick enough at full quality: left alone.
        assert_eq!(settle(0, 10.0, 60.0, |_| 7.0), (0, 0));
    }

    #[test]
    fn it_gives_up_when_drawing_isnt_the_trouble() {
        let (at, changes) = settle(0, 10.0, 100.0, |_| 14.0);
        assert!(at <= 1 && changes <= 4, "{at} after {changes}: that only made it look worse");
    }

    #[test]
    fn every_step_is_cheaper() {
        for w in LADDER.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(b.fog <= a.fog && b.shadow_map <= a.shadow_map && b.shadow_far < a.shadow_far && b.occlusion <= a.occlusion && b.mirror <= a.mirror && b.scale <= a.scale, "{a:?} {b:?}");
        }
    }
}

/// Most of what runs each frame is hundreds of jobs of a few microseconds. Handing each one to
/// another thread and back takes longer than the job does, so those schedules run straight through
/// on one thread. (The big jobs share themselves out from within, as they always did.)
/// `HOLDOUT_SHARED=<letters>` gives some back to compare: `u`pdate, `p`ost-update, `o`thers.
pub fn fewer_handovers(app: &mut App) {
    use bevy::ecs::schedule::{ScheduleLabel, SingleThreadedExecutor};
    let shared = std::env::var("HOLDOUT_SHARED").unwrap_or_default();
    let mut one = |label: bevy::ecs::schedule::InternedScheduleLabel, which: char| {
        if !shared.contains(which) {
            app.edit_schedule(label, |s| {
                s.set_executor(SingleThreadedExecutor::new());
            });
        }
    };
    one(Update.intern(), 'u');
    one(PostUpdate.intern(), 'p');
    for l in [First.intern(), PreUpdate.intern(), RunFixedMainLoop.intern(), FixedFirst.intern(), FixedPreUpdate.intern(), FixedUpdate.intern(), FixedPostUpdate.intern(), FixedLast.intern(), SpawnScene.intern(), Last.intern()] {
        one(l, 'o');
    }
}
