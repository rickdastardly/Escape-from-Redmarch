//! Physically based sky and lighting: procedural atmosphere, a sun/moon that crosses the sky,
//! auto exposure tuned for a dim, desaturated military-sim look, and the camera post stack.

use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, SunDisk, atmosphere::ScatteringMedium, light_consts::lux},
    pbr::AtmosphereSettings,
    post_process::{
        bloom::Bloom,
        effect_stack::Vignette,
    },
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
};
use std::f32::consts::{PI, TAU};

/// 0.0 = midnight, 0.25 = 06:00, 0.5 = noon, 0.75 = 18:00.
#[derive(Resource)]
pub struct DayClock {
    pub t: f32,
    pub day: u32,
    /// Real seconds for one full day at normal speed.
    pub day_length: f32,
    pub speed: f32,
}

impl DayClock {
    pub fn is_night(&self) -> bool {
        !(0.24..0.77).contains(&self.t)
    }
    pub fn hhmm(&self) -> (u32, u32) {
        let mins = (self.t * 24.0 * 60.0) as u32;
        (mins / 60, mins % 60)
    }
    /// Sine of the sun's elevation.
    pub fn sun_height(&self) -> f32 {
        ((self.t - 0.25) * TAU).sin()
    }
}

#[derive(Component)]
pub struct Celestial;

#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    High,
    Low,
}

/// Current exposure, so effects like muzzle flashes can scale their brightness to stay visible.
#[derive(Resource, Default)]
pub struct ExposureState {
    pub ev100: f32,
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DayClock { t: 0.31, day: 1, day_length: 32.0 * 60.0, speed: 1.0 })
            .insert_resource(Quality::High)
            .insert_resource(ExposureState { ev100: 13.8 })
            .insert_resource(GlobalAmbientLight::NONE)
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Startup, setup_sky)
            .add_systems(Update, (advance_clock, update_lighting).chain())
            .add_systems(Update, toggle_quality)
            .add_systems(Update, debug_nofog.run_if(|| std::env::var("HOLDOUT_NOFOG").is_ok()));
    }
}

fn setup_sky(mut commands: Commands, mut media: ResMut<Assets<ScatteringMedium>>) {
    commands.spawn((Name::new("Atmosphere"), Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256)))));
    commands.spawn((
        Name::new("Sun"),
        Celestial,
        DirectionalLight { illuminance: lux::RAW_SUNLIGHT, shadow_maps_enabled: true, ..default() },
        SunDisk::EARTH,
        CascadeShadowConfigBuilder { num_cascades: 4, minimum_distance: 0.1, first_cascade_far_bound: 9.0, maximum_distance: 150.0, overlap_proportion: 0.25 }.build(),
        Transform::default(),
    ));
}

/// Everything the main camera needs for the look: HDR, atmosphere, TAA, bloom, grading, vignette.
///
/// Nothing here may add noise to the image (Megan's standing rule: no film grain). That rules
/// out Bevy's SSAO (it samples a different noise pattern every frame and leaves TAA to smooth
/// it, which crawls like grain when you move) and the tonemapper's deband dither.
pub fn camera_components() -> impl Bundle {
    (
        (
            Camera3d::default(),
            Hdr,
            Msaa::Off,
            Projection::from(PerspectiveProjection { fov: 72f32.to_radians(), near: 0.03, ..default() }),
            Exposure { ev100: 13.8 },
            Tonemapping::AgX,
            DebandDither::Disabled,
            AtmosphereSettings::default(),
            AtmosphereEnvironmentMapLight { intensity: 1.8, ..default() },
        ),
        (
            TemporalAntiAliasing::default(),
            Bloom { intensity: 0.08, ..Bloom::NATURAL },
            ColorGrading {
                global: ColorGradingGlobal { post_saturation: 0.82, temperature: -0.04, ..default() },
                shadows: ColorGradingSection { saturation: 0.85, contrast: 1.05, lift: 0.005, ..default() },
                midtones: ColorGradingSection { saturation: 0.9, contrast: 1.08, ..default() },
                highlights: ColorGradingSection { saturation: 0.85, gain: 0.97, ..default() },
            },
            Vignette { intensity: 0.18, radius: 0.95, smoothness: 3.5, ..default() },
            DistanceFog {
                color: Color::NONE,
                directional_light_color: Color::NONE,
                directional_light_exponent: 24.0,
                falloff: FogFalloff::Exponential { density: 0.0055 },
            },
        ),
    )
}

fn advance_clock(time: Res<Time>, mut clock: ResMut<DayClock>) {
    // Nights pass twice as fast so most play happens in daylight.
    let night_boost = if clock.is_night() { 2.0 } else { 1.0 };
    clock.t += time.delta_secs() * clock.speed * night_boost / clock.day_length;
    if clock.t >= 1.0 {
        clock.t -= 1.0;
        clock.day += 1;
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn update_lighting(
    time: Res<Time>,
    settings: Res<crate::settings::Settings>,
    clock: Res<DayClock>,
    mut exposure_state: ResMut<ExposureState>,
    mut light: Query<(&mut DirectionalLight, &mut Transform, &mut SunDisk), With<Celestial>>,
    mut cam: Query<(&mut Exposure, Option<&mut DistanceFog>), With<Camera3d>>,
) {
    let theta = (clock.t - 0.25) * TAU;
    let tilt = 35f32.to_radians();
    let sun_dir = Vec3::new(theta.cos(), theta.sin() * tilt.cos(), -theta.sin() * tilt.sin() - 0.25).normalize();
    let h = sun_dir.y;
    let moon_dir = Vec3::new(-sun_dir.x, -sun_dir.y, sun_dir.z * 0.5 + 0.35).normalize();
    let day = smooth(-0.06, 0.06, h);

    let Ok((mut dl, mut tr, mut disk)) = light.single_mut() else { return };
    if h > -0.02 {
        dl.illuminance = lux::RAW_SUNLIGHT * smooth(-0.02, 0.08, h).max(0.002);
        dl.color = Color::WHITE;
        *tr = Transform::from_translation(sun_dir).looking_at(Vec3::ZERO, Vec3::Y);
        *disk = SunDisk::EARTH;
    } else {
        // Moonlight: cold, dim, from the opposite side of the sky.
        dl.illuminance = 6.0 * smooth(-0.02, -0.15, h);
        dl.color = Color::srgb(0.7, 0.78, 1.0);
        *tr = Transform::from_translation(moon_dir).looking_at(Vec3::ZERO, Vec3::Y);
        *disk = SunDisk { angular_size: 0.009, intensity: 0.6 };
    }

    // Exposure follows the light level, but nights still read as dark.
    // Direct sun wants about EV 14-15 ("sunny 16"); 13.8 keeps the forest shade readable.
    let target = if h > 0.15 {
        13.8
    } else if h > -0.04 {
        8.0 + (h + 0.04) / 0.19 * 5.8
    } else {
        2.4 + smooth(-0.2, -0.04, h) * 5.6
    };
    exposure_state.ev100 += (target - exposure_state.ev100) * (1.0 - (-time.delta_secs() * 1.5).exp());
    if let Ok((mut exp, fog)) = cam.single_mut() {
        exp.ev100 = exposure_state.ev100 - settings.brightness;
        let Some(mut fog) = fog else { return };
        // Bevy mixes fog in after exposure has been applied, so the fog colour is in display
        // units (roughly 0..1), not physical ones. Scale it by how bright the lit scene will
        // look at the current exposure, so dawn, dusk and night fog all sit near the sky colour.
        let exposure_mult = 1.0 / (1.2 * 2f32.powf(exposure_state.ev100));
        let k = (dl.illuminance * exposure_mult * 0.03).clamp(0.004, 0.42);
        let haze = Vec3::new(0.62, 0.67, 0.72).lerp(Vec3::new(0.35, 0.42, 0.6), 1.0 - day);
        fog.color = Color::LinearRgba(LinearRgba::new(haze.x * k, haze.y * k, haze.z * k, 1.0));
        // In-scattering toward the sun is multiplied by the light's colour and the exposure in
        // the shader, so this is only a small warm tint, strongest when the sun is low.
        let warm = (1.0 - smooth(0.05, 0.4, h)) * day;
        fog.directional_light_color = Color::LinearRgba(LinearRgba::new(0.03 * warm, 0.02 * warm, 0.012 * warm, 1.0));
    }
    let _ = PI;
}

fn toggle_quality(
    keys: Res<ButtonInput<KeyCode>>,
    mut q: ResMut<Quality>,
    mut commands: Commands,
    cam: Query<Entity, With<Camera3d>>,
    mut notify: MessageWriter<crate::Notify>,
) {
    if !keys.just_pressed(KeyCode::F7) {
        return;
    }
    let Ok(e) = cam.single() else { return };
    *q = if *q == Quality::High { Quality::Low } else { Quality::High };
    match *q {
        Quality::High => {
            commands.entity(e).remove::<Fxaa>().insert(TemporalAntiAliasing::default());
            notify.write(crate::Notify("Anti-aliasing: TAA (smooth)".into()));
        }
        Quality::Low => {
            commands.entity(e).remove::<TemporalAntiAliasing>().insert(Fxaa::default());
            notify.write(crate::Notify("Anti-aliasing: FXAA (sharper)".into()));
        }
    }
}

fn debug_nofog(mut commands: Commands, cam: Query<Entity, (With<Camera3d>, With<DistanceFog>)>) {
    for e in &cam {
        commands.entity(e).remove::<DistanceFog>();
    }
}
