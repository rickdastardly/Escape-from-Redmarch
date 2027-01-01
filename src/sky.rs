//! Physically based sky and lighting: an overcast 4K HDRI sky (or the procedural clear one), a
//! sun/moon that crosses it, exposure tuned for a dim, desaturated military-sim look, and the
//! camera: HDR, AgX, ambient occlusion, screen-space reflections and volumetric fog.

use bevy::{
    anti_alias::{contrast_adaptive_sharpening::ContrastAdaptiveSharpening, fxaa::Fxaa, taa::TemporalAntiAliasing},
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    core_pipeline::prepass::{DeferredPrepass, DepthPrepass, NormalPrepass},
    image::{ImageLoaderSettings, ImageSampler},
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, EnvironmentMapLight, FogVolume, Skybox, SunDisk, VolumetricFog, VolumetricLight,
        atmosphere::ScatteringMedium, light_consts::lux,
    },
    pbr::{AtmosphereSettings, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, ScreenSpaceReflections},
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
    /// Days since the start, and the part of one so far.
    pub fn now(&self) -> f32 {
        self.day as f32 + self.t
    }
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

/// Which way the sun is at a time of day, 0 to 1 from midnight to midnight.
pub fn sun_at(t: f32) -> Vec3 {
    let theta = (t - 0.25) * TAU;
    let tilt = 35f32.to_radians();
    Vec3::new(theta.cos(), theta.sin() * tilt.cos(), -theta.sin() * tilt.sin() - 0.25).normalize()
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
    /// How bright daylight is, as the lux of a clear day's sun that would look the same. Indoor
    /// light follows it.
    pub daylight: f32,
    /// Go straight to the right exposure next frame instead of easing to it.
    pub snap: bool,
    /// How much of the usual mist has been left out (0 to 1), for filming from the air.
    pub thinned: f32,
}

/// The overcast sky (`tools/tex_pipeline`): the picture itself, and its light prefiltered for
/// diffuse and glossy surfaces.
#[derive(Resource)]
struct OvercastSky {
    cube: Handle<Image>,
    diffuse: Handle<Image>,
    specular: Handle<Image>,
}

const OVERCAST_HDRI: &str = "overcast_soil_puresky";
/// The HDRI is in relative units: this makes it about 18,000 lux on open ground at noon, a real
/// overcast day. (Its light on flat ground averages 1.49 units, and 1.49 * pi * 3,800 = 17,800.)
const OVERCAST_NITS: f32 = 3800.0;
/// How light the darkest corner is on the darkest night, before the picture's toned: 1 is white.
const NIGHT_EYES: f32 = 0.17;
/// Share of the sun that comes through the cloud: enough for soft, direction-giving shadows.
const OVERCAST_SUN: f32 = 0.085;
/// Indoor ambient on a cloudy day, as a share of a clear day's.
const OVERCAST_INDOORS: f32 = 0.3;

/// The box of volumetric fog that travels with the player (metres). Beyond it `DistanceFog`
/// carries on. Keeping it short keeps the light shafts finely sliced without any jitter.
const FOG_BOX: Vec3 = Vec3::new(90.0, 40.0, 90.0);

/// What the sky's like today.
#[derive(Resource, Default)]
pub struct Weather {
    pub overcast: bool,
}

/// Grey more often than not, and always on the first morning: it's that sort of place.
pub fn grey(day: u32) -> bool {
    day <= 1 || crate::carpentry::chance(day, 1987) < 0.62
}

/// It turns at midnight, when there's least to see of it. Everybody in a shared world has the same.
fn turn_weather(settings: Res<crate::settings::Settings>, clock: Res<DayClock>, mut weather: ResMut<Weather>) {
    let overcast = if settings.weather { grey(clock.day) } else { settings.overcast };
    if weather.overcast != overcast {
        weather.overcast = overcast;
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DayClock { t: 0.31, day: 1, day_length: 32.0 * 60.0, speed: 1.0 })
            .init_resource::<Weather>()
            .insert_resource(Quality::High)
            .insert_resource(ExposureState { ev100: 13.8, daylight: lux::RAW_SUNLIGHT, ..default() })
            .insert_resource(GlobalAmbientLight::NONE)
            .insert_resource(ClearColor(Color::BLACK))
            .add_systems(Startup, setup_sky)
            .add_systems(Update, (advance_clock, update_lighting).chain())
            .add_systems(Update, (toggle_quality, (turn_weather, dress_camera).chain(), move_fog))
            .add_systems(Last, rest_sky)
            .add_systems(Update, debug_nofog.run_if(|| std::env::var("HOLDOUT_NOFOG").is_ok()));
    }
}

fn setup_sky(mut commands: Commands, mut media: ResMut<Assets<ScatteringMedium>>, server: Res<AssetServer>) {
    let dir = crate::surface::assets_dir().join("textures/sky");
    if ["cube", "diffuse", "specular"].iter().all(|m| dir.join(format!("{OVERCAST_HDRI}_{m}.ktx2")).exists()) {
        let load = |m: &str| {
            server
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| {
                    s.is_srgb = false;
                    s.sampler = ImageSampler::linear();
                    s.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
                })
                .load(format!("textures/sky/{OVERCAST_HDRI}_{m}.ktx2"))
        };
        commands.insert_resource(OvercastSky { cube: load("cube"), diffuse: load("diffuse"), specular: load("specular") });
    }
    commands.spawn((
        Name::new("Ground haze"),
        FogVolume { density_factor: 0.0, absorption: 0.2, scattering: 0.8, scattering_asymmetry: 0.55, ..default() },
        Transform::from_scale(FOG_BOX),
    ));
    // (The planet's own ground shows between the last of the land and the horizon, so it has the
    // colour of far-off woods with a lot of air in front of them.)
    commands.spawn((Name::new("Atmosphere"), Atmosphere { ground_albedo: Vec3::new(0.145, 0.172, 0.200), ..Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256))) }));
    commands.spawn((
        Name::new("Sun"),
        Celestial,
        DirectionalLight { illuminance: lux::RAW_SUNLIGHT, shadow_maps_enabled: true, ..default() },
        SunDisk::EARTH,
        VolumetricLight,
        CascadeShadowConfigBuilder { num_cascades: 4, minimum_distance: 0.1, first_cascade_far_bound: 9.0, maximum_distance: 150.0, overlap_proportion: 0.25 }.build(),
        Transform::default(),
    ));
}

/// The colour grade: muted, like somewhere it's rained on for thirty years, a little cold, with extra contrast (`punch`, 0 to 1) on
/// cloudy days and hardly any at night, so that dark places stay readable. The contrast is a power curve around
/// a mid tone. Bevy's own `contrast` takes the same amount of light off every pixel, which turned
/// everything below 4% grey, such as a shaded plinth, pure black.
///
/// Every tone gets the same treatment: Bevy 0.20 blends the shadow settings into the highlight ones
/// by mistake, which draws hard contours across clouds and walls if the two differ.
///
/// `cold` (0 to 1) turns the light blue for cloudy nights, whose sky is a grey photo. It never quite
/// reaches a neutral 0, because switching the white balance on and off rebuilds the shader. `night` (0 to
/// 1) takes the colour out: there's hardly any to be seen by moonlight, and the blue of it went purple.
fn grading(punch: f32, cold: f32, night: f32) -> ColorGrading {
    const MID: f32 = 0.32;
    let power = 1.0 + 0.40 * punch;
    let gain = MID.powf(1.0 / power - 1.0);
    let all = ColorGradingSection { saturation: 0.97 - 0.22 * punch.min(1.0), gamma: 1.0 / power, gain, ..default() };
    // Shade under a clear sky is lit by nothing but blue, and black steel and tarmac went navy in it.
    // The eye allows for that, so take some of it out, and warm the whole picture a touch: shade comes out
    // grey and sunlight a little yellow (the tint keeps that on the line daylight follows, or it goes pink). (Moonlight stays blue.)
    let shade = ColorGradingSection { saturation: 0.97 - 0.5 * punch.min(1.0), ..all };
    ColorGrading { global: ColorGradingGlobal { post_saturation: (0.96 - 0.13 * punch.min(1.0)) * (1.0 - 0.52 * night), exposure: -0.04 * punch.min(1.0), temperature: -0.0001 + 0.024 * punch.min(1.0) - 0.055 * cold, tint: 0.042 * cold - 0.026 * punch.min(1.0), ..default() }, shadows: shade, midtones: all, highlights: all }
}

/// Everything the main camera needs for the look: HDR, AgX, TAA, bloom, grading, vignette.
/// `dress_camera` adds the sky, ambient occlusion, reflections and fog to suit the settings.
///
/// Nothing here may add noise to the image (standing rule: no film grain). The tonemapper's
/// deband dither stays off, and Bevy's screen-space effects, which normally lean on per-frame
/// noise, run on fixed patterns instead (see `calm_shaders.rs`).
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
            // Everything opaque is drawn to a G-buffer first, which reflections and ray tracing need.
            (DepthPrepass, NormalPrepass, DeferredPrepass),
        ),
        (
            TemporalAntiAliasing::default(),
            Bloom { intensity: 0.08, ..Bloom::NATURAL },
            grading(1.0, 0.0, 0.0),
            // Smoothing from frame to frame takes the edge off fine detail; this gives it back.
            ContrastAdaptiveSharpening { enabled: true, sharpening_strength: 0.35, denoise: false },
            Vignette { intensity: 0.18, radius: 0.95, smoothness: 3.5, ..default() },
            DistanceFog {
                color: Color::NONE,
                directional_light_color: Color::NONE,
                directional_light_exponent: 24.0,
                falloff: FogFalloff::Exponential { density: 0.0042 },
            },
        ),
    )
}

/// Contact shadows in corners, under eaves and around everything that touches the ground.
fn occlusion(ways: u32) -> ScreenSpaceAmbientOcclusion {
    ScreenSpaceAmbientOcclusion {
        // Three steps each way, in up to four directions: with the 3x3 pattern that's 36 of them.
        quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Custom { slice_count: ways, samples_per_slice_side: 3 },
        radius: 0.9,
        constant_object_thickness: 0.35,
    }
}

/// Reflections in puddles, wet tarmac, glass-smooth paint and bare metal. Rougher surfaces use
/// the sky's light alone.
fn reflections(steps: u32) -> ScreenSpaceReflections {
    ScreenSpaceReflections {
        min_perceptual_roughness: 0.0..0.0,
        max_perceptual_roughness: 0.38..0.55,
        thickness: 0.4,
        // Fine steps, because there's no noise to hide coarse ones (they'd leave ragged edges).
        linear_steps: steps,
        bisection_steps: 6,
        edge_fadeout: 0.0..0.0,
        ..default()
    }
}

/// The clear sky's light on everything.
fn sky_light() -> AtmosphereEnvironmentMapLight {
    AtmosphereEnvironmentMapLight { intensity: 2.5, ..default() }
}

/// The clear sky's light is put away while the camera isn't drawing: the window is minimised, say.
/// The renderer carries on lighting from a sky that isn't there otherwise, and fails every frame.
fn rest_sky(mut commands: Commands, cams: Query<(Entity, &Camera, Has<AtmosphereEnvironmentMapLight>), With<AtmosphereSettings>>) {
    for (e, cam, lit) in &cams {
        let drawing = cam.is_active && cam.physical_target_size().is_some_and(|s| s.x > 0 && s.y > 0);
        if lit && !drawing {
            commands.entity(e).remove::<AtmosphereEnvironmentMapLight>();
        } else if drawing && !lit {
            commands.entity(e).insert(sky_light());
        }
    }
}

/// Put the sky, ambient occlusion, reflections and fog on the camera to match the settings. Ray
/// tracing does its own occlusion and reflections, so those come off while it's on.
#[allow(clippy::type_complexity)]
fn dress_camera(
    mut commands: Commands,
    settings: Res<crate::settings::Settings>,
    rtx: Res<crate::rtx::RtxState>,
    calm: Res<crate::calm_shaders::CalmShaders>,
    (overcast, weather): (Option<Res<OvercastSky>>, Res<Weather>),
    rate: Res<crate::smooth::Rate>,
    cams: Query<(Entity, Has<Skybox>, Has<AtmosphereSettings>), crate::figure::InTheWorld>,
    new: Query<(), (Added<Camera3d>, crate::figure::InTheWorld)>,
) {
    let rung = rate.rung();
    if new.is_empty() && !rate.is_changed() && !settings.is_changed() && !weather.is_changed() && !rtx.is_changed() && !calm.is_changed() {
        return;
    }
    for (e, cloudy, clear) in &cams {
        let mut cam = commands.entity(e);
        match overcast.as_ref().filter(|_| weather.overcast) {
            Some(_) if cloudy => {}
            None if clear => {}
            // Dark until `update_lighting` sets it for the time of day.
            Some(sky) => {
                cam.remove::<(AtmosphereSettings, AtmosphereEnvironmentMapLight)>().insert((
                    Skybox { image: Some(sky.cube.clone()), brightness: 0.0, ..default() },
                    EnvironmentMapLight { diffuse_map: sky.diffuse.clone(), specular_map: sky.specular.clone(), intensity: 0.0, ..default() },
                ));
            }
            None => {
                cam.remove::<(Skybox, EnvironmentMapLight)>().insert((AtmosphereSettings::default(), sky_light()));
            }
        }
        if settings.ambient_occlusion && rung.occlusion > 0 && !rtx.enabled && calm.ok("ssao") {
            cam.insert(occlusion(rung.occlusion));
        } else {
            cam.remove::<ScreenSpaceAmbientOcclusion>();
        }
        if settings.reflections && rung.mirror > 0 && std::env::var_os("HOLDOUT_NO_MIRROR").is_none() && !rtx.enabled && calm.ok("ssr") {
            cam.insert(reflections(rung.mirror));
        } else {
            cam.remove::<ScreenSpaceReflections>();
        }
        if settings.volumetric_fog && rung.fog > 0 && calm.ok("volumetric_fog") {
            // No jitter: that's noise. The colour is set by the time of day in `update_lighting`.
            cam.insert(VolumetricFog { ambient_color: Color::BLACK, ambient_intensity: 1.0, jitter: 0.0, step_count: std::env::var("HOLDOUT_FOG_STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(rung.fog) });
        } else {
            cam.remove::<VolumetricFog>();
        }
    }
}

/// Keep the fog box around the camera, sitting on the ground. The fog inside is even, so nothing
/// shows as it moves.
fn move_fog(cam: Query<&GlobalTransform, crate::figure::InTheWorld>, mut fog: Query<&mut Transform, With<FogVolume>>) {
    let (Ok(cam), Ok(mut fog)) = (cam.single(), fog.single_mut()) else { return };
    fog.translation = cam.translation();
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
    (clock, out): (Res<DayClock>, Res<crate::weather::Elements>),
    mut exposure_state: ResMut<ExposureState>,
    mut light: Query<(&mut DirectionalLight, &mut Transform, &mut SunDisk), With<Celestial>>,
    mut cam: Query<(&mut Exposure, &mut ColorGrading, Option<&mut DistanceFog>, Option<&mut VolumetricFog>, Option<(&mut Skybox, &mut EnvironmentMapLight)>), crate::figure::InTheWorld>,
    mut haze_box: Query<&mut FogVolume>,
    mut bounced: ResMut<GlobalAmbientLight>,
) {
    let sun_dir = sun_at(clock.t);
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

    let overcast = matches!(cam.single(), Ok((_, _, _, _, Some(_))));
    // (Indoor light is set from this: under cloud the picture is exposed for a darker day.)
    exposure_state.daylight = if h > -0.02 { dl.illuminance * if overcast { OVERCAST_INDOORS } else { 1.0 } } else { 0.0 };
    // The cloud layer's light: full by mid morning, a deep blue-grey glow at dusk, and at night
    // just enough to tell the sky from the rooftops.
    // (The last of it hangs on after the sun's gone, until the moon is up to take over.)
    let last = smooth(-0.5, -0.1, h);
    let glow = smooth(-0.12, 0.35, h) + 0.00015 + 0.0005 * last;
    if overcast {
        dl.illuminance *= if h > -0.02 { OVERCAST_SUN } else { 0.4 };
        // Through cloud the sun is a broad patch, not a disc: no hot highlights, softer shadows.
        dl.color = Color::srgb(1.0, 0.97, 0.93);
        // Rain clouds are thicker, and there's hardly a shadow under them.
        dl.illuminance *= 1.0 - 0.985 * out.rain;
    }
    // How much darker a downpour makes it, which the eye doesn't quite make up for.
    let gloom = 1.0 - 0.30 * out.rain;
    exposure_state.daylight *= gloom;
    let lit = gloom * (1.0 + 1.9 * out.flash) + out.flash * 0.35 * (1.0 - day);

    // Sunlit walls and ground throw warm light back into the shade, which would be all sky blue
    // without it. (Under cloud there's no such difference.)
    let sunny = if overcast { 0.0 } else { smooth(0.02, 0.35, h) };
    let level = 2400.0 * sunny;
    // And at night eyes get used to the dark: enough of a cold glow in every corner to find your way by,
    // indoors too, however far open they are.
    let dim = NIGHT_EYES * 1.2 * 2f32.powf(exposure_state.ev100) * (1.0 - day);
    let (level, warm) = if level > dim { (level, true) } else { (dim, false) };
    if (bounced.brightness - level).abs() > 0.02 * level {
        *bounced = GlobalAmbientLight { color: if warm { Color::linear_rgb(1.0, 0.76, 0.50) } else { Color::linear_rgb(0.55, 0.74, 1.0) }, brightness: level, ..default() };
    }

    // Exposure follows the light level, but nights still read as dark.
    // Direct sun wants about EV 14-15 ("sunny 16"); 13.3 keeps the forest shade readable.
    // The eye opens as the sun gets low and red, or the best light of the day is a dull one.
    let target = if h > 0.15 {
        12.4 + 0.9 * smooth(0.15, 0.62, h)
    } else if h > -0.04 {
        8.0 + (h + 0.04) / 0.19 * 4.4
    } else {
        2.4 + smooth(-0.2, -0.04, h) * 5.6
    };
    // Under cloud: how bright the picture should be next to midday, so the light really goes at
    // dusk instead of the eye making it all up (which left evenings a flat bright grey).
    let target = if overcast {
        let bright = 0.29 + 0.10 * last * (1.0 - smooth(-0.1, 0.02, h)) + 0.24 * smooth(-0.16, 0.02, h) + 0.47 * smooth(0.02, 0.3, h);
        (12.0 + (glow / bright).log2()).clamp(2.3, 12.0)
    } else {
        if h <= -0.02 {
            // The first moonlight stands in for the last of the sun's, falling as the eye opens
            // up, so there's no black gap between them.
            dl.illuminance = 3.2 * 2f32.powf(target);
        }
        target
    };
    let adapt = if std::mem::take(&mut exposure_state.snap) { 1.0 } else { 1.0 - (-time.delta_secs() * 1.5).exp() };
    exposure_state.ev100 += (target - exposure_state.ev100) * adapt;
    if let Ok((mut exp, mut grade, fog, volumetric, sky)) = cam.single_mut() {
        // Sunlight is contrasty enough by itself.
        *grade = if overcast { grading(day, 1.0 - day, 0.4 * (1.0 - day)) } else { grading(0.90 * day, 0.0, 1.0 - day) };
        exp.ev100 = exposure_state.ev100 - settings.brightness;
        if let Some((mut picture, mut env)) = sky {
            picture.brightness = OVERCAST_NITS * glow * lit;
            env.intensity = OVERCAST_NITS * glow * lit;
        }
        let Some(mut fog) = fog else { return };
        // Bevy mixes fog in after exposure has been applied, so the fog colour is in display
        // units (roughly 0..1), not physical ones. Scale it by how bright the lit scene will
        // look at the current exposure, so dawn, dusk and night fog all sit near the sky colour.
        let exposure_mult = 1.0 / (1.2 * 2f32.powf(exposure_state.ev100));
        // (The HDRI's horizon is 0.73 units; the clear sky's haze is judged from the sun.)
        let k = if overcast { OVERCAST_NITS * 0.73 * glow * exposure_mult } else { dl.illuminance * exposure_mult * 0.03 }.clamp(0.004, 0.42) * gloom * (1.0 + 0.8 * out.flash);
        let haze = Vec3::new(0.62, 0.67, 0.72).lerp(Vec3::new(0.35, 0.42, 0.6), 1.0 - day);
        // Cloud light is close to neutral grey.
        let haze = if overcast { haze.lerp(Vec3::new(0.67, 0.69, 0.71), 0.55 * day) } else { haze };
        fog.color = Color::LinearRgba(LinearRgba::new(haze.x * k, haze.y * k, haze.z * k, 1.0));
        if let Some(mut v) = volumetric {
            v.ambient_color = fog.color;
        }
        // Thicker mist early and late, thinning by mid morning, when you can see right across a town.
        let thick = 1.0 - smooth(0.05, 0.5, h);
        let mist = 1.0 - exposure_state.thinned;
        fog.falloff = FogFalloff::Exponential { density: (0.0027 + 0.0015 * thick + 0.0050 * out.rain + 0.0125 * out.mist) * mist };
        for mut f in &mut haze_box {
            f.density_factor = (0.0016 + 0.005 * thick + 0.002 * out.rain + 0.006 * out.mist) * mist;
            f.light_intensity = if overcast { 1.6 } else { 0.5 };
        }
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
    cam: Query<Entity, crate::figure::InTheWorld>,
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

fn debug_nofog(mut commands: Commands, cam: Query<Entity, (crate::figure::InTheWorld, With<DistanceFog>)>) {
    for e in &cam {
        commands.entity(e).remove::<DistanceFog>();
    }
}
