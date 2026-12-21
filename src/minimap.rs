//! HUD extras: a mini map (top right) with your position and heading, hostiles and your base,
//! and red markers round the crosshair pointing to whoever just shot you.

use crate::{
    ai::Scav,
    building::BaseInfo,
    player::{Damage, Player},
    terrain::{HALF, Terrain},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::UiTransform,
};

/// Mini map size on screen (px) and how many metres it spans.
const MAP_PX: f32 = 210.0;
const MAP_SPAN: f32 = 170.0;
/// Hostiles further than this aren't shown.
const SHOW_RANGE: f32 = 110.0;
const HIT_MARKERS: usize = 4;

#[derive(Component)]
struct MapImage;
/// The map's frame: hidden while a full-screen panel (inventory, menus) is open.
#[derive(Component)]
pub(crate) struct MapRoot;
#[derive(Component)]
struct PlayerArrow;
#[derive(Component)]
struct HostileDot(usize);
#[derive(Component)]
struct BaseMarker;
#[derive(Component)]
struct HitMarker(usize);

/// Recent hits: where they came from and how long the marker still shows.
#[derive(Resource, Default)]
struct RecentHits(Vec<(Vec3, f32)>);

const MAX_DOTS: usize = 24;

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RecentHits>()
            .add_systems(Startup, setup.in_set(crate::StartupSet::Late))
            .add_systems(Update, (update_map, hit_markers, show_in_play));
    }
}

/// A shaded relief map of the terrain: hillshade, forest, rock and water.
pub fn bake_map(terrain: &Terrain, n: u32) -> Image {
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    let light = Vec3::new(-0.6, 0.7, -0.4).normalize();
    for j in 0..n {
        for i in 0..n {
            let x = -HALF + (i as f32 + 0.5) / n as f32 * HALF * 2.0;
            let z = -HALF + (j as f32 + 0.5) / n as f32 * HALF * 2.0;
            let h = terrain.height(x, z);
            let nn = terrain.normal(x, z);
            let shade = (nn.dot(light) * 0.6 + 0.55).clamp(0.3, 1.1);
            let forest = terrain.forest(x, z);
            let mut c = Vec3::new(0.42, 0.44, 0.30).lerp(Vec3::new(0.20, 0.30, 0.18), (forest * 1.2).clamp(0.0, 1.0));
            if nn.y < 0.8 {
                c = c.lerp(Vec3::new(0.45, 0.43, 0.40), 0.6);
            }
            c *= shade;
            if h < terrain.water_at(x, z) {
                c = Vec3::new(0.12, 0.22, 0.30);
            }
            if let Some(s) = crate::street::map_colour(x, z) {
                c = s * shade.max(0.8);
            }
            if !terrain.in_play_area(x, z) {
                c *= 0.45;
            }
            px.extend_from_slice(&[(c.x.min(1.0) * 255.0) as u8, (c.y.min(1.0) * 255.0) as u8, (c.z.min(1.0) * 255.0) as u8, 255]);
        }
    }
    Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, px, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn setup(mut commands: Commands, terrain: Res<Terrain>, mut images: ResMut<Assets<Image>>) {
    let map = images.add(bake_map(&terrain, 256));
    let full = MAP_PX * (HALF * 2.0) / MAP_SPAN;
    commands
        .spawn((
            MapRoot,
            Node {
                position_type: PositionType::Absolute,
                right: px(20),
                top: px(20),
                width: px(MAP_PX),
                height: px(MAP_PX),
                overflow: Overflow::clip(),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.8, 0.8, 0.7, 0.5)),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
            Pickable::IGNORE,
        ))
        .with_children(|m| {
            m.spawn((MapImage, ImageNode::new(map).with_color(Color::srgba(1.0, 1.0, 1.0, 0.85)), Node { position_type: PositionType::Absolute, width: px(full), height: px(full), ..default() }));
            m.spawn((BaseMarker, Node { position_type: PositionType::Absolute, width: px(9), height: px(9), border: UiRect::all(px(2)), ..default() }, BorderColor::all(Color::srgb(0.35, 0.7, 1.0)), Visibility::Hidden));
            for i in 0..MAX_DOTS {
                m.spawn((HostileDot(i), Node { position_type: PositionType::Absolute, width: px(6), height: px(6), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::srgb(0.9, 0.15, 0.12)), Visibility::Hidden));
            }
            // You: a small triangle-ish arrow (a narrow bar with a dot at the front).
            m.spawn((PlayerArrow, Node { position_type: PositionType::Absolute, left: px(MAP_PX * 0.5 - 4.0), top: px(MAP_PX * 0.5 - 7.0), width: px(8), height: px(14), ..default() }, UiTransform::IDENTITY))
                .with_children(|a| {
                    a.spawn((Node { position_type: PositionType::Absolute, left: px(2), top: px(0), width: px(4), height: px(5), ..default() }, BackgroundColor(Color::WHITE)));
                    a.spawn((Node { position_type: PositionType::Absolute, left: px(0), top: px(5), width: px(8), height: px(8), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::WHITE)));
                });
        });
    // Hit direction markers, around the crosshair.
    for i in 0..HIT_MARKERS {
        commands.spawn((
            HitMarker(i),
            Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(70), height: px(10), margin: UiRect { left: px(-35), top: px(-5), ..default() }, border_radius: BorderRadius::all(px(5)), ..default() },
            BackgroundColor(Color::srgba(0.85, 0.08, 0.05, 0.0)),
            UiTransform::IDENTITY,
            Pickable::IGNORE,
            GlobalZIndex(5),
        ));
    }
}

/// World position to mini map pixels, with the player at the centre.
fn to_map(p: Vec3, centre: Vec3) -> Vec2 {
    let k = MAP_PX / MAP_SPAN;
    Vec2::new(MAP_PX * 0.5 + (p.x - centre.x) * k, MAP_PX * 0.5 + (p.z - centre.z) * k)
}

#[allow(clippy::type_complexity)]
fn show_in_play(mode: Res<crate::UiMode>, mut q: Query<&mut Visibility, With<MapRoot>>) {
    let want = if matches!(*mode, crate::UiMode::Play | crate::UiMode::Dead) { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut q {
        if *v != want {
            *v = want;
        }
    }
}

fn update_map(
    players: Query<(&Transform, &Player)>,
    scavs: Query<(&Transform, &Scav), Without<Player>>,
    base: Option<Res<BaseInfo>>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<MapImage>>,
        Query<(&HostileDot, &mut Node, &mut Visibility)>,
        Query<(&mut Node, &mut Visibility), With<BaseMarker>>,
        Query<&mut UiTransform, With<PlayerArrow>>,
    )>,
) {
    let Ok((ptr, player)) = players.single() else { return };
    let me = ptr.translation;
    let full = MAP_PX * (HALF * 2.0) / MAP_SPAN;
    if let Ok(mut n) = nodes.p0().single_mut() {
        let tl = to_map(Vec3::new(-HALF, 0.0, -HALF), me);
        n.left = px(tl.x);
        n.top = px(tl.y);
        n.width = px(full);
        n.height = px(full);
    }
    let hostiles: Vec<Vec2> = scavs.iter().filter(|(t, s)| !s.dead && t.translation.distance(me) < SHOW_RANGE).map(|(t, _)| to_map(t.translation, me)).collect();
    for (dot, mut n, mut vis) in &mut nodes.p1() {
        match hostiles.get(dot.0) {
            Some(p) if p.x > 0.0 && p.y > 0.0 && p.x < MAP_PX && p.y < MAP_PX => {
                n.left = px(p.x - 3.0);
                n.top = px(p.y - 3.0);
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
    if let Ok((mut n, mut vis)) = nodes.p2().single_mut() {
        match base.as_ref().and_then(|b| b.center) {
            Some(c) => {
                let p = to_map(c, me).clamp(Vec2::splat(5.0), Vec2::splat(MAP_PX - 5.0));
                n.left = px(p.x - 4.5);
                n.top = px(p.y - 4.5);
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
    if let Ok(mut t) = nodes.p3().single_mut() {
        // Yaw 0 faces -Z, which is up on the map; positive yaw turns left.
        t.rotation = Rot2::radians(-player.yaw);
    }
}

fn hit_markers(
    time: Res<Time>,
    mut damage: MessageReader<Damage>,
    mut hits: ResMut<RecentHits>,
    players: Query<(&Transform, &Player)>,
    mut markers: Query<(&HitMarker, &mut BackgroundColor, &mut UiTransform)>,
) {
    for d in damage.read() {
        hits.0.push((d.from, 1.6));
        if hits.0.len() > HIT_MARKERS {
            hits.0.remove(0);
        }
    }
    for h in &mut hits.0 {
        h.1 -= time.delta_secs();
    }
    hits.0.retain(|h| h.1 > 0.0);
    let Ok((ptr, player)) = players.single() else { return };
    let fwd = Vec3::new(-player.yaw.sin(), 0.0, -player.yaw.cos());
    let right = Vec3::new(player.yaw.cos(), 0.0, -player.yaw.sin());
    for (m, mut bg, mut t) in &mut markers {
        match hits.0.get(m.0) {
            Some((from, life)) => {
                let d = (*from - ptr.translation).with_y(0.0);
                let bearing = d.dot(right).atan2(d.dot(fwd));
                let r = 130.0;
                t.translation = Val2::px(bearing.sin() * r, -bearing.cos() * r);
                t.rotation = Rot2::radians(bearing);
                bg.0 = Color::srgba(0.85, 0.08, 0.05, (life / 1.6).min(1.0) * 0.8);
            }
            None => bg.0 = Color::srgba(0.85, 0.08, 0.05, 0.0),
        }
    }
}
