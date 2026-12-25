//! Clouds, on days with a clear sky: heaps of white ones low down and thin streaks high above
//! them, drifting. They're two pictures on a wide, shallow dome that goes where you go, painted
//! here when the game starts.

use crate::{
    figure::InTheWorld,
    procgen::image_with_mips,
    sky::{DayClock, Weather},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::{NotShadowCaster, NotShadowReceiver},
    math::Affine2,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

pub struct CloudsPlugin;

impl Plugin for CloudsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang).add_systems(PostUpdate, drift.before(TransformSystems::Propagate));
    }
}

/// One layer: how high, how far it reaches, how many metres its picture covers and how fast it goes.
#[derive(Component, Clone, Copy)]
struct Layer {
    up: f32,
    across: f32,
    metres: f32,
    wind: Vec2,
    thick: f32,
}

const LAYERS: [Layer; 2] = [
    Layer { up: 2600.0, across: 26000.0, metres: 17000.0, wind: Vec2::new(5.0, 2.0), thick: 0.55 },
    Layer { up: 1150.0, across: 14000.0, metres: 9000.0, wind: Vec2::new(8.0, 3.5), thick: 1.0 },
];

/// Smooth noise that meets itself at the edges: `n` lumps from one side to the other.
fn lumps(u: Vec2, n: i32, seed: u32) -> f32 {
    long_lumps(u, n, n, seed)
}

/// The same with `n` lumps one way and `m` the other, so each can be longer than it's wide.
fn long_lumps(u: Vec2, n: i32, m: i32, seed: u32) -> f32 {
    let g = u * Vec2::new(n as f32, m as f32);
    let i = g.floor();
    let f = g - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let at = |x: i32, y: i32| {
        let (a, b) = ((i.x as i32 + x).rem_euclid(n) as u32, (i.y as i32 + y).rem_euclid(m) as u32);
        let turn = crate::carpentry::chance(a.wrapping_mul(193).wrapping_add(b.wrapping_mul(7919)), seed + n as u32) * std::f32::consts::TAU;
        Vec2::from_angle(turn).dot(f - Vec2::new(x as f32, y as f32))
    };
    at(0, 0).lerp(at(1, 0), s.x).lerp(at(0, 1).lerp(at(1, 1), s.x), s.y)
}

/// How thick the cloud is there: heaps, with smaller heaps on their edges.
fn heaps(u: Vec2) -> f32 {
    let bent = u + Vec2::new(lumps(u, 5, 11), lumps(u, 5, 23)) * 0.035;
    let (mut v, mut k) = (0.0, 1.0);
    for o in 0..6 {
        let n = lumps(bent, 5 << o, 40 + o as u32);
        // Billows: round on top and creased between.
        v += k * if o < 2 { n * 1.1 } else { 0.32 - n.abs() * 1.3 };
        k *= 0.5;
    }
    v + 0.55 * lumps(u, 2, 77)
}

/// Long thin streaks combed out by the wind.
fn streaks(u: Vec2) -> f32 {
    let bent = u + Vec2::new(0.0, lumps(u, 3, 5) * 0.09);
    (0..5).map(|o| long_lumps(bent, 3 << o, 12 << o, 60 + o as u32) * 0.55f32.powi(o)).sum::<f32>() + 0.6 * lumps(u, 2, 9)
}

const SIZE: u32 = 1024;

fn paint(low: bool) -> Image {
    let ease = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let rows = |from: u32, to: u32| {
        (from * SIZE..to * SIZE).map(|i| {
            let u = Vec2::new((i % SIZE) as f32, (i / SIZE) as f32) / SIZE as f32;
            if !low {
                let v = streaks(u);
                return [255, 255, 255, (ease(-0.05, 0.75, v) * 170.0) as u8];
            }
            let v = heaps(u);
            // The side towards the light is thin and white, the bottom of a thick one is grey.
            let lit = heaps(u - Vec2::new(0.010, 0.006));
            let shade = (0.98 - 0.30 * ease(0.32, 0.95, v) - 0.55 * (lit - v).clamp(-0.12, 0.30)).clamp(0.45, 1.0);
            let c = |tint: f32| (255.0 * (shade * tint).min(1.0)) as u8;
            // (Grey with a little blue in it, from the sky underneath.)
            [c(0.96 + 0.04 * shade), c(0.975 + 0.025 * shade), (255.0 * (shade * 0.93 + 0.07)) as u8, (ease(0.16, 0.42, v) * 250.0) as u8]
        }).collect::<Vec<[u8; 4]>>()
    };
    let hands = 8;
    let px = std::thread::scope(|s| {
        let all: Vec<_> = (0..hands).map(|h| s.spawn(move || rows(SIZE / hands * h, SIZE / hands * (h + 1)))).collect();
        all.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    let mut image = image_with_mips(SIZE, px, true);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// A shallow dome that comes down to the horizon, thinning out before it gets there.
fn dome(l: &Layer) -> Mesh {
    const ROUND: u32 = 48;
    const RINGS: u32 = 20;
    let (mut pos, mut uv, mut col) = (Vec::new(), Vec::new(), Vec::new());
    for r in 0..=RINGS {
        let k = (r as f32 / RINGS as f32).powf(1.5);
        for a in 0..ROUND {
            let p = Vec2::from_angle(a as f32 / ROUND as f32 * std::f32::consts::TAU) * k * l.across;
            pos.push([p.x, l.up * (1.0 - 0.93 * k * k), p.y]);
            uv.push([p.x / l.metres, p.y / l.metres]);
            let fade = ((1.0 - k) / 0.45).clamp(0.0, 1.0);
            col.push([1.0, 1.0, 1.0, fade * fade * (3.0 - 2.0 * fade)]);
        }
    }
    let idx = (0..RINGS).flat_map(|r| (0..ROUND).flat_map(move |a| {
        let (p, q) = (r * ROUND + a, r * ROUND + (a + 1) % ROUND);
        [p, q, p + ROUND, q, q + ROUND, p + ROUND]
    })).collect();
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, -1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

fn hang(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    for (i, l) in LAYERS.into_iter().enumerate() {
        commands.spawn((
            Name::new("Clouds"),
            l,
            Mesh3d(meshes.add(dome(&l))),
            MeshMaterial3d(mats.add(StandardMaterial {
                base_color_texture: Some(images.add(paint(i == 1))),
                unlit: true,
                fog_enabled: false,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                double_sided: true,
                // (The high ones are drawn first.)
                depth_bias: if i == 0 { -2.0e5 } else { -1.0e5 },
                ..default()
            })),
            Visibility::Hidden,
            (NotShadowCaster, NotShadowReceiver, NoFrustumCulling),
        ));
    }
}

fn drift(
    (clock, weather): (Res<DayClock>, Res<Weather>),
    cam: Query<&GlobalTransform, (InTheWorld, With<crate::player::PlayerCamera>)>,
    mut layers: Query<(&Layer, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(at) = cam.single().map(|g| g.translation()) else { return };
    let h = clock.sun_height();
    let ease = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    // White by day, gold and then red as the sun goes, and only just there at night. (Unlit things
    // are in the picture's own units, whatever the exposure.)
    let (day, low) = (ease(-0.10, 0.10, h), 1.0 - ease(0.02, 0.42, h));
    let sun = Vec3::new(1.0, 0.97, 0.93).lerp(Vec3::new(1.0, 0.72, 0.50), low);
    let c = Vec3::new(0.010, 0.013, 0.022).lerp(sun * (0.92 - 0.14 * low), day);
    let show = if weather.overcast { Visibility::Hidden } else { Visibility::Visible };
    for (l, mut t, mut seen, mat) in &mut layers {
        seen.set_if_neq(show);
        if weather.overcast {
            continue;
        }
        t.translation = at;
        let Some(mut m) = mats.get_mut(&mat.0) else { continue };
        // They stay where they are over the land as you go along under them, and drift with the day.
        let gone = clock.now() * clock.day_length;
        let off = (at.xz() + l.wind * gone) / l.metres;
        m.uv_transform = Affine2::from_translation(off.fract());
        m.base_color = Color::LinearRgba(LinearRgba::new(c.x, c.y, c.z, l.thick));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `HOLDOUT_CLOUDS=<folder>` keeps the pictures to look at.
    #[test]
    fn they_meet_at_the_edges_and_leave_most_of_the_sky_blue() {
        for low in [false, true] {
            let i = paint(low);
            let px = &i.data.as_ref().unwrap()[..(SIZE * SIZE * 4) as usize];
            let a = |x: u32, y: u32| px[((y * SIZE + x) * 4 + 3) as usize] as f32 / 255.0;
            let cover = (0..SIZE * SIZE).map(|k| a(k % SIZE, k / SIZE)).sum::<f32>() / (SIZE * SIZE) as f32;
            let seam = (0..SIZE).map(|k| (a(0, k) - a(SIZE - 1, k)).abs()).sum::<f32>() / SIZE as f32;
            println!("cover {cover:.2}, seam {seam:.3}");
            if let Ok(to) = std::env::var("HOLDOUT_CLOUDS") {
                std::fs::write(format!("{to}/{low}.rgba"), px).unwrap();
            }
            assert!((0.10..0.55).contains(&cover) && seam < 0.05, "cover {cover}, seam {seam}");
        }
    }
}
