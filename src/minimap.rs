//! The mini map (top right), the map on the M screen, and the red marks round the crosshair that
//! point at whoever just shot you.
//!
//! Both maps are a `Pane`: the sheet carto.rs draws, shown by `shaders/map.wesl`, with small marks
//! on top. `gather` decides what's worth marking and `pins` puts it on every pane there is. Scavs
//! are only marked once you've seen or heard them (`Contacts`), and only until that's old news.

use crate::{
    ai::{Role, Scav},
    building::{BaseInfo, Structure},
    fonts,
    physics::{ColKind, Colliders},
    player::{Damage, Player, PlayerCamera},
    region::{PlaceKind, REGION, SpotKind, Way},
    settings::{Action, Binds, Settings},
    story::{PEOPLE, Status, Story},
    terrain::{HALF, Terrain},
    weapons::Gunshot,
};
use bevy::{
    asset::embedded_asset,
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    text::LetterSpacing,
    ui::UiTransform,
};

const INK: Color = Color::srgb(0.93, 0.91, 0.83);
const GOLD: Color = Color::srgb(0.96, 0.78, 0.36);
const RED: Color = Color::srgb(0.93, 0.24, 0.18);
const AMBER: Color = Color::srgb(0.98, 0.66, 0.16);
/// The colour of a skull.
const BONE: Color = Color::srgb(0.96, 0.92, 0.82);
const BLUE: Color = Color::srgb(0.42, 0.74, 1.0);
const ORANGE: Color = Color::srgb(1.0, 0.55, 0.20);
const GREEN: Color = Color::srgb(0.62, 0.86, 0.42);

/// Metres across the mini map at each step of its zoom.
pub const ZOOMS: [f32; 3] = [70.0, 130.0, 240.0];
/// How big it is on screen at each setting; the first is off.
pub const SIZES: [f32; 4] = [0.0, 180.0, 226.0, 280.0];
/// The width of the rim with the compass on it.
const RIM: f32 = 15.0;
/// Hostiles further than this aren't shown.
const SHOW_RANGE: f32 = 110.0;
/// Metres to a pixel where the close sheet begins to fade into the one of everything, and where
/// it's gone.
const CLOSE_FROM: Vec2 = Vec2::new(1.0, 1.7);
/// Seconds before somebody you've lost track of is off the map.
const STALE: f32 = 9.0;
/// How much ground the sheet with your base on it covers, and its size in pixels.
const PLAN_SPAN: f32 = 72.0;
const PLAN_PX: u32 = 512;
const HIT_MARKERS: usize = 4;
/// The most marks of your own.
pub const MOST_FLAGS: usize = 5;

// --- What the shader needs ----------------------------------------------------------------------

#[derive(ShaderType, Clone, Copy, Debug, Default)]
struct MapView {
    at: Vec4,
    size: Vec4,
    you: Vec4,
    look: Vec4,
    plan: Vec4,
    close: Vec4,
    spots: [Vec4; 4],
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct MapMaterial {
    #[uniform(0)]
    view: MapView,
    #[texture(1)]
    #[sampler(2)]
    sheet: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    plan: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    close: Handle<Image>,
}

impl UiMaterial for MapMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://holdout/shaders/map.wesl".into()
    }
}

/// The sheets, and the marks' pictures.
#[derive(Resource)]
pub struct Sheets {
    map: Handle<Image>,
    plan: Handle<Image>,
    icons: Handle<Image>,
    /// Everything there is, being drawn out of the way of the game.
    drawing: Option<Task<Image>>,
    begun: bool,
    /// What's round you, how much ground of it is standing when it was drawn, and the next one.
    close: Handle<Image>,
    close_at: Option<(Vec2, f32)>,
    closing: Option<(Vec2, Task<Image>)>,
    /// Where the plan's middle is, and how much was built when it was drawn.
    plan_at: Option<(Vec3, usize)>,
}

// --- A map on the screen ------------------------------------------------------------------------

/// A map: which piece of ground it shows, and how.
#[derive(Component, Clone)]
pub struct Pane {
    pub size: Vec2,
    pub at: Vec2,
    /// Metres to a pixel.
    pub mpp: f32,
    /// How far it's turned: your own yaw to have what's ahead at the top, 0 for north.
    pub turn: f32,
    pub round: bool,
    /// The one on the M screen: with names, and nothing pinned to its edge.
    pub big: bool,
}

impl Pane {
    /// Where on it a place is, in pixels from the middle.
    pub fn place(&self, p: Vec2) -> Vec2 {
        let d = (p - self.at) / self.mpp;
        let (s, c) = self.turn.sin_cos();
        Vec2::new(c * d.x - s * d.y, s * d.x + c * d.y)
    }

    /// What's at a point on it.
    pub fn ground(&self, q: Vec2) -> Vec2 {
        let (s, c) = self.turn.sin_cos();
        self.at + Vec2::new(c * q.x + s * q.y, c * q.y - s * q.x) * self.mpp
    }

    /// The nearest point to `q` that's at least `inset` inside, and whether that's `q` itself.
    pub fn within(&self, q: Vec2, inset: f32) -> (Vec2, bool) {
        let half = self.size * 0.5 - inset;
        let to = if self.round { q.clamp_length_max(half.x) } else { q.clamp(-half, half) };
        (to, to.distance_squared(q) < 0.01)
    }
}

/// The mini map with its rim and the line of text under it: hidden while a full-screen panel
/// (inventory, menus) is open.
#[derive(Component)]
pub(crate) struct MapRoot;
/// The mini map's own pane.
#[derive(Component)]
struct Mini;
/// N, E, S and W on the rim.
#[derive(Component)]
struct Quarter(u8);
/// Where you are, and which way you're facing, under it.
#[derive(Component)]
struct Whereabouts(bool);
#[derive(Component)]
struct Pin(usize);
#[derive(Component)]
struct Tag(usize);
/// One side of the map a raid's on, drawn across a big pane.
#[derive(Component)]
struct Side(usize);
const SIDES: usize = 16;

/// Marks a mini map can show at once, and names or distances with them.
const PINS: usize = 48;
const TAGS: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    You,
    Scav,
    Boss,
    Home,
    Person,
    Task,
    Drop,
    Flag,
    Camp,
    Shot,
    Up,
    Down,
    Shelter,
    Ring,
    Dot,
    Truck,
    Stall,
    /// Where you were killed, with your gear still there.
    Grave,
}

/// Something worth showing.
#[derive(Clone, Debug)]
pub struct Mark {
    icon: Icon,
    at: Vec3,
    tint: Color,
    size: f32,
    /// Which way it faces, in the world.
    yaw: Option<f32>,
    /// On the mini map's edge when it's further off than that shows, with how far under it.
    keep: bool,
    name: &'static str,
}

/// What's marked just now, the most important first, and the places a task wants you.
#[derive(Resource, Default)]
pub struct Marks {
    all: Vec<Mark>,
    spots: Vec<Vec3>,
}

/// Places you've marked yourself on the M screen. Saved with the game.
#[derive(Resource, Default, Clone)]
pub struct Flags(pub Vec<Vec2>);

impl Flags {
    /// A mark there, or off with the one that's there already.
    pub fn toggle(&mut self, at: Vec2, near: f32) {
        if let Some(i) = self.0.iter().position(|f| f.distance(at) < near) {
            self.0.remove(i);
            return;
        }
        if self.0.len() >= MOST_FLAGS {
            self.0.remove(0);
        }
        self.0.push(at);
    }
}

/// What you know of a scav: where, which way they were facing, and how long ago that was.
#[derive(Clone, Copy, Debug)]
struct Contact {
    at: Vec3,
    yaw: f32,
    age: f32,
    boss: bool,
    /// Nobody to worry about.
    calm: bool,
    /// Seen, not only heard: you know which way they're facing.
    seen: bool,
}

#[derive(Resource, Default)]
pub struct Contacts {
    known: HashMap<Entity, Contact>,
    /// Shots you've heard, and how long ago.
    shots: Vec<(Vec3, f32)>,
    /// Seconds to the next look round.
    look: f32,
}

/// Recent hits: where they came from and how long the marker still shows.
#[derive(Resource, Default)]
struct RecentHits(Vec<(Vec3, f32)>);
#[derive(Component)]
struct HitMarker(usize);

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/map.wesl");
        app.add_plugins(UiMaterialPlugin::<MapMaterial>::default())
            .init_resource::<RecentHits>()
            .init_resource::<Marks>()
            .init_resource::<Flags>()
            .init_resource::<Contacts>()
            .add_systems(Startup, (load, setup).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (draw_sheets, contacts, gather, follow, (paint, pins, sides, quarters, whereabouts)).chain())
            .add_systems(Update, (hit_markers, show_in_play));
    }
}

fn load(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let grey = |images: &mut Assets<Image>, p: [u8; 4]| images.add(crate::procgen::image_with_mips(1, vec![p], true));
    // The sheet of icons, with smaller copies of itself so they stay smooth at any size.
    let png = include_bytes!("../assets/icons/map.png");
    let icons = Image::from_buffer(png, bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE, true, bevy::image::ImageSampler::linear(), bevy::asset::RenderAssetUsages::all()).expect("the map's icons");
    let px = icons.data.as_ref().unwrap().chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    let mut icons = crate::procgen::image_with_mips(icons.width(), px, true);
    icons.sampler = bevy::image::ImageSampler::linear();
    let sheets = Sheets { map: grey(&mut images, [86, 88, 70, 255]), plan: grey(&mut images, [0; 4]), icons: images.add(icons), drawing: None, begun: false, close: grey(&mut images, [0; 4]), close_at: None, closing: None, plan_at: None };
    commands.insert_resource(sheets);
}

/// How far from the middle of the close sheet you get before it's drawn again, and how long until
/// it is anyway (trees come down, and town goes up as you come near).
const REDRAW: f32 = 55.0;
const REFRESH: f32 = 40.0;

/// The map of everything is drawn once, what's round you as you go, and what you build is on a
/// sheet of its own.
fn draw_sheets(
    mut sheets: ResMut<Sheets>,
    mut images: ResMut<Assets<Image>>,
    terrain: Res<Terrain>,
    colliders: Res<Colliders>,
    base: Res<BaseInfo>,
    pieces: Query<Entity, With<Structure>>,
    mut wait: Local<f32>,
    time: Res<Time<Real>>,
    (panes, cam, mode): (Query<&Pane>, Query<&GlobalTransform, With<PlayerCamera>>, Res<crate::UiMode>),
) {
    if !sheets.begun {
        sheets.begun = true;
        let land = terrain.clone();
        sheets.drawing = Some(AsyncComputeTaskPool::get().spawn(async move { crate::carto::whole(&land).image() }));
    }
    if let Some(done) = sheets.drawing.as_mut().and_then(|t| block_on(poll_once(t))) {
        sheets.drawing = None;
        sheets.map = images.add(done);
    }
    // Round you, or what you're looking at on the M screen if that's somewhere else.
    if let Some((at, task)) = &mut sheets.closing
        && let Some(done) = block_on(poll_once(task))
    {
        let at = *at;
        sheets.closing = None;
        sheets.close = images.add(done);
        sheets.close_at = Some((at, time.elapsed_secs()));
    }
    let me = cam.single().ok().map(|c| c.translation().xz());
    let looking = panes.iter().find(|p| p.big && p.mpp < CLOSE_FROM.y).map(|p| p.at);
    if let (Some(want), None, false) = (looking.or(me), &sheets.closing, *mode == crate::UiMode::Menu) {
        let far = if looking.is_some() { 90.0 } else { REDRAW };
        let now = time.elapsed_secs();
        if sheets.close_at.is_none_or(|(at, when)| at.distance(want) > far || looking.is_none() && now - when > REFRESH) {
            let (land, all) = (terrain.clone(), colliders.near(want, crate::carto::CLOSE_SPAN * 0.5));
            sheets.closing = Some((want, AsyncComputeTaskPool::get().spawn(async move {
                let solid: Vec<_> = all.into_iter().filter(|c| c.solid).collect();
                crate::carto::close(&land, &solid, want).image()
            })));
        }
    }
    // (Not on every plank of a raid.)
    *wait -= time.delta_secs();
    let now = base.center.map(|c| (c, base.pieces));
    let same = match (now, sheets.plan_at) {
        (Some((a, n)), Some((b, m))) => n == m && a.distance(b) < 0.5,
        (None, None) => true,
        _ => false,
    };
    if same || *wait > 0.0 {
        return;
    }
    *wait = 0.4;
    sheets.plan_at = now;
    if let Some((at, _)) = now {
        let built: Vec<_> = colliders.near(at.xz(), PLAN_SPAN * 0.5).into_iter().filter(|c| c.solid && pieces.contains(c.entity)).collect();
        sheets.plan = images.add(crate::carto::plan(&built, at.y, at.xz(), PLAN_SPAN, PLAN_PX));
    }
}

/// A pane, its pins and its tags.
pub fn spawn_pane(p: &mut ChildSpawnerCommands, pane: Pane, sheets: &Sheets, materials: &mut Assets<MapMaterial>, extra: impl Bundle) {
    let size = pane.size;
    let material = materials.add(MapMaterial { view: MapView::default(), sheet: sheets.map.clone(), plan: sheets.plan.clone(), close: sheets.close.clone() });
    let clip = if pane.big { Overflow::clip() } else { Overflow::visible() };
    let sides = if pane.big { SIDES } else { 0 };
    p.spawn((MaterialNode(material), Node { width: px(size.x), height: px(size.y), flex_shrink: 0.0, overflow: clip, ..default() }, pane, extra)).with_children(|m| {
        for i in 0..sides {
            m.spawn((Side(i), Node { position_type: PositionType::Absolute, height: px(2), ..default() }, BackgroundColor(RED.with_alpha(0.75)), UiTransform::IDENTITY, Visibility::Hidden, Pickable::IGNORE));
        }
        for i in 0..PINS {
            m.spawn((Pin(i), ImageNode { image: sheets.icons.clone(), rect: Some(Rect::new(0.0, 0.0, 64.0, 64.0)), ..default() }, Node { position_type: PositionType::Absolute, ..default() }, UiTransform::IDENTITY, Visibility::Hidden, Pickable::IGNORE));
        }
        for i in 0..TAGS {
            m.spawn((Tag(i), Text::new(""), fonts::with(&fonts::BODY, 11.0), TextColor(INK), TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }, Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden, Pickable::IGNORE));
        }
    });
}

fn setup(mut commands: Commands, sheets: Res<Sheets>, mut materials: ResMut<Assets<MapMaterial>>) {
    commands
        .spawn((
            MapRoot,
            Node { position_type: PositionType::Absolute, right: px(20), top: px(18), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
            Pickable::IGNORE,
        ))
        .with_children(|m| {
            m.spawn((Node::default(), Pickable::IGNORE)).with_children(|m| {
                let pane = Pane { size: Vec2::splat(SIZES[2]), at: Vec2::ZERO, mpp: ZOOMS[1] / SIZES[2], turn: 0.0, round: true, big: false };
                spawn_pane(m, pane, &sheets, &mut materials, Mini);
                for i in 0..4 {
                    m.spawn((Quarter(i), Text::new(["N", "E", "S", "W"][i as usize]), fonts::title(14.0), TextColor(if i == 0 { GOLD } else { INK }), Node { position_type: PositionType::Absolute, width: px(16), justify_content: JustifyContent::Center, ..default() }, TextLayout::justify(Justify::Center), Pickable::IGNORE));
                }
            });
            m.spawn((Node { column_gap: px(10), align_items: AlignItems::Baseline, ..default() }, Pickable::IGNORE)).with_children(|r| {
                let shadow = TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.8) };
                r.spawn((Whereabouts(true), Text::new(""), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(1.5), TextColor(INK), shadow));
                r.spawn((Whereabouts(false), Text::new(""), fonts::with(&fonts::BODY, 12.0), TextColor(INK.with_alpha(0.75)), shadow));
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

// --- What's worth marking -----------------------------------------------------------------------

/// Whether somebody at `to` could be made out from `eye`, looking along `ahead`.
fn in_view(eye: Vec3, ahead: Vec3, to: Vec3, colliders: &Colliders, terrain: &Terrain) -> bool {
    let way = to - eye;
    let d = way.length();
    d < 2.0
        || way.dot(ahead) > d * 0.62
            && colliders.raycast(eye, way / d, d).is_none_or(|h| h.kind == Some(ColKind::Tree) && h.thick < 0.3)
            && terrain.raycast(eye, way / d, d).is_none()
}

/// Keep track of who you've seen and what you've heard.
#[allow(clippy::too_many_arguments)]
fn contacts(
    time: Res<Time>,
    mut known: ResMut<Contacts>,
    mut gunshots: MessageReader<Gunshot>,
    scavs: Query<(Entity, &Transform, &Scav), Without<Player>>,
    players: Query<(&Transform, &Player)>,
    camera: Query<&GlobalTransform, With<PlayerCamera>>,
    (settings, kept): (Res<Settings>, Res<crate::save::Kept>),
    power: Option<Res<crate::power::Power>>,
    (colliders, terrain, ties): (Res<Colliders>, Res<Terrain>, Res<crate::factions::Ties>),
) {
    if kept.online {
        // On a raid it's your own eyes and ears.
        gunshots.clear();
        known.shots.clear();
        known.known.clear();
        return;
    }
    let calm = |s: &Scav| s.riled <= 0.0 && !ties.hostile(s.side);
    let spotter = crate::folk::with_you(&ties, crate::folk::Knack::Lookout);
    let (Ok((me, player)), Ok(cam)) = (players.single(), camera.single()) else {
        gunshots.clear();
        return;
    };
    let me = me.translation;
    let dt = time.delta_secs();
    for s in &mut known.shots {
        s.1 += dt;
    }
    known.shots.retain(|s| s.1 < 2.2);
    for g in gunshots.read().filter(|g| !g.by_player && g.gun.is_some() && g.loud > 0.0) {
        // (A friend's shots aren't trouble.)
        let friend = scavs.iter().any(|(_, t, s)| s.afar.is_some_and(|a| a.id == 0) && t.translation.distance(g.pos) < 3.0);
        if settings.map_scavs > 0 && !friend && g.pos.distance(me) < g.loud {
            // Far off, you only know roughly where.
            let off = (g.pos.distance(me) - 40.0).max(0.0) * 0.08;
            let a = g.pos.x * 12.9 + g.pos.z * 78.2;
            let at = g.pos + Vec3::new(a.sin(), 0.0, a.cos()) * off;
            // One burst, one mark.
            match known.shots.iter_mut().find(|s| s.0.distance(at) < 6.0) {
                Some(s) => *s = (at, 0.0),
                None => known.shots.push((at, 0.0)),
            }
            if let Some((e, t, s)) = scavs.iter().filter(|(_, t, s)| !s.dead && t.translation.distance(g.pos) < 3.0).min_by(|a, b| a.1.translation.distance(g.pos).total_cmp(&b.1.translation.distance(g.pos)))
                && off == 0.0
            {
                let boss = s.role == Role::Sexton || s.chief.is_some();
                let c = known.known.entry(e).or_insert(Contact { at: t.translation, yaw: s.yaw, age: 0.0, boss, calm: calm(s), seen: false });
                (c.at, c.age) = (t.translation, 0.0);
            }
        }
    }
    for c in known.known.values_mut() {
        c.age += dt;
    }
    known.known.retain(|_, c| c.age < STALE);
    known.look -= dt;
    if known.look > 0.0 {
        return;
    }
    known.look = 0.12;
    // A radio with power hears raiders however far off they are. And someone who listens as well as
    // that knows about anyone within earshot.
    let radio = power.is_some_and(|p| p.radio);
    let radar = player.knack.top.radar;
    let (eye, ahead) = (cam.translation(), cam.forward().as_vec3());
    for (e, t, s) in &scavs {
        // (Friends have marks of their own.)
        if s.dead || s.afar.is_some_and(|a| a.id == 0) {
            known.known.remove(&e);
            continue;
        }
        let at = t.translation;
        let d = at.distance(me);
        let told = radio && s.raid || spotter && d < 70.0 || s.side == crate::factions::Side::Yours && d < SHOW_RANGE * 3.0 || radar && d < SHOW_RANGE * 1.8 || settings.map_scavs == 2 && d < SHOW_RANGE;
        let seen = || in_view(eye, ahead, at + Vec3::Y * 1.45, &colliders, &terrain);
        if told || settings.map_scavs > 0 && (d < 9.0 || d < SHOW_RANGE * (1.0 + player.ads * (player.zoom - 1.0).max(0.0)) && seen()) {
            known.known.insert(e, Contact { at, yaw: s.yaw, age: 0.0, boss: s.role == Role::Sexton || s.chief.is_some(), calm: calm(s), seen: true });
        }
    }
}

/// Decide what's marked. The first ones win when there isn't room for a name.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut marks: ResMut<Marks>,
    known: Res<Contacts>,
    flags: Res<Flags>,
    base: Res<BaseInfo>,
    (ties, drops, errands, trucks, driving): (Res<crate::factions::Ties>, Res<crate::airdrop::Drops>, Res<crate::errands::Errands>, Query<&crate::drive::Truck>, Res<crate::drive::Driving>),
    raids: Res<crate::raid::Raids>,
    (friends, fell): (Res<crate::coop::Friends>, Query<&Transform, With<crate::drops::Yours>>),
    (story, inv, clock): (Res<Story>, Res<crate::items::Inventory>, Res<crate::sky::DayClock>),
    mut wait: Local<u32>,
    mut spots: Local<Vec<Vec3>>,
) {
    let marks = &mut *marks;
    marks.all.clear();
    let still = |icon, at: Vec2, tint, size, keep, name| Mark { icon, at: at.extend(0.0).xzy(), tint, size, yaw: None, keep, name };
    if raids.inside || raids.choosing.is_some() {
        // (Nothing of your own world's in there, and nobody's marked: only the ways out.)
        marks.spots.clear();
        marks.all.extend(crate::raid::ways::marks(&raids).into_iter().map(|(at, name, tint)| still(Icon::Flag, at, tint, 19.0, true, name)));
        marks.all.extend(crate::raid::sights::marks(&raids).into_iter().map(|(at, name, tint)| still(Icon::Task, at, tint, 19.0, true, name)));
        marks.all.extend(flags.0.iter().map(|f| still(Icon::Flag, *f, BLUE, 16.0, true, "")));
        return;
    }
    // Where the followed task wants you. (Tasks don't change from one frame to the next.)
    *wait = wait.wrapping_add(1);
    if story.is_changed() || wait.is_multiple_of(20) {
        spots.clear();
        if let Some(i) = story.tracked.filter(|i| story.status[*i] == Status::Active) {
            for (k, o) in story.defs[i].objectives.iter().enumerate() {
                if story.met(i, k, &inv, clock.day) {
                    continue;
                }
                if let Some(r) = o.spot().and_then(|s| s.round()) {
                    // Once you're there and it's in sight, the thing itself.
                    spots.push(errands.at((i, k)).map_or(r, |at| at.extend(4.0)));
                }
            }
        }
    }
    marks.spots.clone_from(&spots);
    for s in spots.iter() {
        marks.all.push(still(Icon::Task, s.xy(), GOLD, 19.0, true, ""));
    }
    for t in &fell {
        marks.all.push(still(Icon::Grave, t.translation.xz(), BONE, 22.0, true, "Your gear"));
    }
    for f in &flags.0 {
        marks.all.push(still(Icon::Flag, *f, GREEN, 18.0, true, ""));
    }
    for (at, name) in friends.places() {
        marks.all.push(still(Icon::Person, at, BLUE, 20.0, true, name));
    }
    if let Some(d) = drops.known {
        marks.all.push(still(Icon::Drop, d.xz(), ORANGE, 21.0, true, "Supply drop"));
    }
    if let Some(c) = base.center {
        marks.all.push(still(Icon::Home, c.xz(), BLUE, 18.0, true, "Your base"));
    }
    // The pickups you've driven, where you left them.
    if driving.truck.is_none() {
        for at in crate::drive::known(trucks.iter()) {
            marks.all.push(still(Icon::Truck, at, BLUE, 20.0, false, "Pickup"));
        }
    }
    for (e, c) in &known.known {
        let a = (1.0 - (c.age - 0.4).max(0.0) / (STALE - 0.4)).clamp(0.0, 1.0);
        let icon = if c.boss { Icon::Boss } else if c.seen { Icon::Scav } else { Icon::Dot };
        let tint = if c.boss { AMBER } else if c.calm { GREEN } else { RED }.with_alpha(0.25 + 0.75 * a);
        let _ = e;
        marks.all.push(Mark { icon, at: c.at, tint, size: if c.boss { 19.0 } else { 14.0 }, yaw: (icon == Icon::Scav).then_some(c.yaw), keep: false, name: "" });
    }
    for (at, age) in &known.shots {
        let k = age / 2.2;
        let tint = |a: f32| RED.with_alpha((1.0 - k) * a);
        marks.all.push(Mark { icon: Icon::Shot, at: *at, tint: tint(1.0), size: 13.0, yaw: None, keep: true, name: "" });
        marks.all.push(Mark { icon: Icon::Ring, at: *at, tint: tint(0.8), size: 14.0 + 28.0 * k, yaw: None, keep: true, name: "" });
    }
    // Ground to hold: whoever's it is, and yours in trouble before anything.
    for c in crate::factions::claims() {
        let h = ties.sites.get(c.name);
        let (tint, size) = match h {
            Some(h) if h.attack.is_some() && h.by == crate::factions::Side::Yours => (RED, 21.0),
            Some(h) if h.by == crate::factions::Side::Yours => (GREEN, 19.0),
            Some(h) if ties.hostile(h.by) => (RED.with_alpha(0.75), 14.0),
            Some(_) => (BLUE.with_alpha(0.8), 14.0),
            None => (Color::srgba(0.86, 0.84, 0.76, 0.6), 13.0),
        };
        marks.all.push(still(Icon::Flag, c.frame.at, tint, size, size > 20.0, c.name));
    }
    for (i, p) in crate::folk::PEOPLE.iter().enumerate() {
        // (The ones round the shelter are on it from the start: you can see their smoke.)
        if ties.folk.get(p.id).map_or(crate::folk::by_the_shelter(p.id), |b| !b.along && b.post.is_none()) {
            marks.all.push(still(Icon::Person, crate::folk::home(i), GREEN, 15.0, false, p.name));
        }
    }
    for p in &PEOPLE {
        marks.all.push(still(Icon::Person, p.at, GOLD, 17.0, false, p.label));
    }
    for m in crate::market::markets() {
        marks.all.push(still(Icon::Stall, m.frame.at, GOLD, 18.0, false, m.name));
    }
    marks.all.push(still(Icon::Shelter, crate::shelter::DOOR, BLUE, 16.0, false, "Shelter"));
    for (at, name) in [(Vec2::new(-95.0, 70.0), "West camp"), (Vec2::new(112.0, 92.0), "East camp"), (Vec2::new(-70.0, -112.0), "North camp")] {
        marks.all.push(still(Icon::Camp, at, RED, 16.0, false, name));
    }
}

// --- Showing it ---------------------------------------------------------------------------------

/// The mini map keeps you in the middle, closer in when you're inside a building.
fn follow(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<Binds>,
    mode: Res<crate::UiMode>,
    mut settings: ResMut<Settings>,
    ears: Option<Res<crate::audio::Ears>>,
    players: Query<(&Transform, &Player)>,
    mut panes: Query<(&mut Pane, &mut Node), With<Mini>>,
) {
    if *mode == crate::UiMode::Play && binds.just_pressed(&keys, Action::MapZoom) {
        let next = (settings.map_zoom + 1) % ZOOMS.len() as u8;
        settings.map_zoom = next;
    }
    let (Ok((tr, player)), Ok((mut pane, mut node))) = (players.single(), panes.single_mut()) else { return };
    let size = SIZES[settings.map_size.min(3) as usize].max(1.0);
    if pane.size.x != size {
        pane.size = Vec2::splat(size);
        (node.width, node.height) = (px(size), px(size));
    }
    let indoors = ears.map_or(0.0, |e| e.indoors);
    let want = ZOOMS[settings.map_zoom.min(2) as usize] * (1.0 - 0.45 * smooth(indoors)) / size;
    let k = 1.0 - (-time.delta_secs() * 7.0).exp();
    pane.mpp += (want - pane.mpp) * k;
    pane.at = tr.translation.xz();
    pane.turn = if settings.map_turns { player.yaw } else { 0.0 };
    pane.round = settings.map_round;
}

fn smooth(t: f32) -> f32 {
    crate::terrain::smoothstep(0.35, 0.85, t)
}

fn paint(
    panes: Query<(&Pane, &MaterialNode<MapMaterial>)>,
    mut materials: ResMut<Assets<MapMaterial>>,
    (sheets, marks, clock): (Res<Sheets>, Res<Marks>, Res<crate::sky::DayClock>),
    players: Query<(&Transform, &Player)>,
) {
    let Ok((tr, player)) = players.single() else { return };
    for (pane, node) in &panes {
        let Some(mut m) = materials.get_mut(&node.0) else { continue };
        let (s, c) = pane.turn.sin_cos();
        let you = pane.place(tr.translation.xz());
        let rim = if pane.big || !pane.round { 0.0 } else { RIM };
        // After dark the paper's dimmer, so it doesn't spoil your eyes.
        let day = crate::terrain::smoothstep(-0.08, 0.2, clock.sun_height());
        let bright = if pane.big { 1.0 } else { 0.55 + 0.42 * day };
        let mut spots = [Vec4::ZERO; 4];
        for (to, s) in spots.iter_mut().zip(&marks.spots) {
            *to = s.extend(1.0);
        }
        m.view = MapView {
            at: Vec4::new(pane.at.x, pane.at.y, s, c),
            size: Vec4::new(pane.size.x, pane.size.y, pane.mpp, if pane.round { 1.0 } else { 0.0 }),
            you: Vec4::new(you.x, you.y, pane.turn - player.yaw, 0.61),
            look: Vec4::new(if pane.big { 90.0 } else { pane.size.x * 0.5 }, bright, if pane.big { 1.0 } else { 0.97 }, rim),
            plan: sheets.plan_at.map_or(Vec4::Z, |(p, _)| Vec4::new(p.x, p.z, PLAN_SPAN, 1.0)),
            close: sheets.close_at.map_or(Vec4::Z, |(p, _)| Vec4::new(p.x, p.y, crate::carto::CLOSE_SPAN, 1.0 - crate::terrain::smoothstep(CLOSE_FROM.x, CLOSE_FROM.y, pane.mpp))),
            spots,
        };
        if m.sheet != sheets.map {
            m.sheet = sheets.map.clone();
        }
        if m.close != sheets.close {
            m.close = sheets.close.clone();
        }
        if m.plan != sheets.plan {
            m.plan = sheets.plan.clone();
        }
    }
}

/// Put the marks on every pane, and names or distances by them where there's room.
#[allow(clippy::type_complexity)]
fn pins(
    panes: Query<(&Pane, &Children)>,
    marks: Res<Marks>,
    been: Res<crate::deeds::Been>,
    players: Query<(&Transform, &Player)>,
    mut nodes: Query<(&Pin, &mut Node, &mut ImageNode, &mut UiTransform, &mut Visibility), Without<Tag>>,
    mut tags: Query<(&Tag, &mut Node, &mut Text, &mut TextColor, &mut TextFont, &mut Visibility), Without<Pin>>,
) {
    let Ok((tr, player)) = players.single() else { return };
    let me = tr.translation;
    // (Kept up while the big map covers it, or it would show old marks for a frame afterwards.)
    for (pane, kids) in &panes {
        let half = pane.size * 0.5;
        let rim = if pane.big { 0.0 } else if pane.round { RIM } else { 2.0 };
        // Icon, where (px from the middle), how big, turned how far, its colour.
        let mut put: Vec<(Icon, Vec2, f32, f32, Color)> = Vec::new();
        let mut say: Vec<(Vec2, String, Color, f32)> = Vec::new();
        // You're on top of everything but drawn last, so go first in line for room.
        let you = pane.place(me.xz());
        let mut full: Vec<Rect> = Vec::new();
        let mut near: Option<(f32, Vec2)> = None;
        for m in &marks.all {
            let q = pane.place(m.at.xz());
            let (to, whole) = pane.within(q, rim + m.size * 0.42);
            if !whole && (!m.keep || pane.big) {
                continue;
            }
            let size = if pane.big { m.size * 1.12 } else if whole { m.size } else { m.size * 0.86 };
            put.push((m.icon, to, size, m.yaw.map_or(0.0, |y| pane.turn - y), m.tint));
            // On a floor above you or below.
            if m.icon == Icon::Scav && (m.at.y - me.y).abs() > 2.2 {
                put.push((if m.at.y > me.y { Icon::Up } else { Icon::Down }, to + Vec2::new(10.0, 0.0), 10.0, 0.0, m.tint));
            }
            if pane.big && !m.name.is_empty() {
                let wide = m.name.len() as f32 * 7.0;
                // (To the left of it, near the right hand edge.)
                let back = to.x + size * 0.6 + wide > pane.size.x * 0.5;
                let x = if back { -size * 0.62 - wide } else { size * 0.62 };
                let r = Rect::from_corners(to + Vec2::new(x.min(-6.0), -9.0), to + Vec2::new((x + wide).max(6.0), 9.0));
                if full.iter().all(|f| f.intersect(r).is_empty()) {
                    full.push(r);
                    say.push((to + Vec2::new(x, -8.0), m.name.into(), m.tint.mix(&INK, 0.35), 13.0));
                }
            } else if !pane.big && m.icon == Icon::Grave {
                // How far there is to go, whatever else is about.
                let at = to - if whole { Vec2::new(0.0, -size * 0.6 - 2.0) } else { to.normalize_or_zero() * 19.0 } + Vec2::new(-15.0, if whole { 0.0 } else { -7.0 });
                say.push((at, format!("{:.0} m", m.at.xz().distance(me.xz())), m.tint, 12.0));
            } else if !pane.big && matches!(m.icon, Icon::Task | Icon::Flag | Icon::Drop) {
                // How far the nearest of those is.
                let d = m.at.xz().distance(me.xz());
                if !whole && near.is_none_or(|n| d < n.0) {
                    near = Some((d, to));
                }
            }
        }
        if let Some((d, to)) = near {
            // Towards the middle from the mark, so it's never off the edge.
            let at = to - to.normalize_or_zero() * 17.0 + Vec2::new(-14.0, -7.0);
            say.push((at, format!("{d:.0} m"), INK, 11.0));
        }
        if pane.big {
            // Towns from any distance, villages and water closer in, and the rest closer still, once
            // you've been there.
            for (i, (name, x, z, r)) in crate::deeds::PLACES.iter().enumerate() {
                let at = Vec2::new(*x, *z);
                let been = been.0.contains(&i);
                let (upto, tall, lake) = match REGION.places.iter().find(|p| p.frame.at == at).map(|p| p.kind) {
                    Some(PlaceKind::City) => (9.0, 20.0, false),
                    Some(PlaceKind::Town) => (9.0, 15.0, false),
                    Some(PlaceKind::Village) => (3.4, 13.0, false),
                    Some(PlaceKind::Spot(SpotKind::Camp)) => (if been { 2.2 } else { 0.0 }, 12.0, false),
                    Some(PlaceKind::Spot(_)) => (if been { 3.0 } else { 1.6 }, 12.0, false),
                    None if REGION.lakes.iter().any(|l| l.at == at) => (3.4, 13.0, true),
                    // The middle's: its camps have marks of their own.
                    None => (if name.contains("camp") { 0.0 } else if *name == "Market Row" { 4.0 } else { 2.2 }, 14.0, false),
                };
                let (q, whole) = pane.within(pane.place(at), 20.0);
                if !whole || pane.mpp > upto {
                    continue;
                }
                let wide = name.len() as f32 * tall * 0.29;
                // Above it when there's a drawing of it to see, in the middle of it when there isn't.
                let up = if lake || r / pane.mpp > 90.0 { 0.0 } else { (r / pane.mpp).min(30.0) + 8.0 };
                let r = Rect::from_center_half_size(q - Vec2::new(0.0, up), Vec2::new(wide + 4.0, tall * 0.7));
                if full.iter().all(|f| f.intersect(r).is_empty()) {
                    full.push(r);
                    let tint = if lake { Color::srgba(0.78, 0.88, 0.92, 0.85) } else if been { INK } else { INK.with_alpha(0.72) };
                    say.push((q - Vec2::new(wide, up + tall * 0.62), if tall > 12.5 && !lake && !name.is_empty() { name.to_uppercase() } else { name.to_string() }, tint, tall));
                }
            }
        }
        put.truncate(PINS - 1);
        put.push((Icon::You, you, if pane.big { 21.0 } else { 19.0 }, pane.turn - player.yaw, Color::WHITE));
        let mut kids_pins = nodes.iter_many_mut(kids);
        while let Some(one) = kids_pins.fetch_next() {
            let Ok((pin, mut node, mut image, mut tf, mut vis)) = one else { continue };
            let Some((icon, at, size, turn, tint)) = put.get(pin.0).copied() else {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            };
            vis.set_if_neq(Visibility::Inherited);
            let k = icon as u32;
            let cell = Vec2::new((k % 8) as f32, (k / 8) as f32) * 64.0;
            let rect = Some(Rect::from_corners(cell, cell + 64.0));
            if image.rect != rect || image.color != tint {
                (image.rect, image.color) = (rect, tint);
            }
            // (The shape fills three quarters of its square.)
            let s = size * 1.3;
            let p = half + at - s * 0.5;
            (node.left, node.top, node.width, node.height) = (px(p.x), px(p.y), px(s), px(s));
            tf.rotation = Rot2::radians(turn);
        }
        let mut kids_tags = tags.iter_many_mut(kids);
        while let Some(one) = kids_tags.fetch_next() {
            let Ok((tag, mut node, mut text, mut colour, mut font, mut vis)) = one else { continue };
            let Some((at, words, tint, size)) = say.get(tag.0) else {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            };
            vis.set_if_neq(Visibility::Inherited);
            if text.0 != *words {
                text.0.clone_from(words);
                *font = if *size > 14.0 { fonts::with(&fonts::TITLE_MEDIUM, *size) } else { fonts::with(&fonts::BODY, *size) };
            }
            colour.set_if_neq(TextColor(*tint));
            (node.left, node.top) = (px(half.x + at.x), px(half.y + at.y));
        }
    }
}

/// The edge of the raid you're on, or thinking of going on.
fn sides(raids: Res<crate::raid::Raids>, panes: Query<(&Pane, &Children)>, mut lines: Query<(&Side, &mut Node, &mut UiTransform, &mut Visibility)>) {
    let edge = raids.edge().unwrap_or_default();
    for (pane, kids) in panes.iter().filter(|p| p.0.big) {
        let mut all = lines.iter_many_mut(kids);
        while let Some(one) = all.fetch_next() {
            let Ok((side, mut node, mut tf, mut vis)) = one else { continue };
            if side.0 >= edge.len() {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            }
            vis.set_if_neq(Visibility::Inherited);
            let (a, b) = (pane.place(edge[side.0]), pane.place(edge[(side.0 + 1) % edge.len()]));
            let (mid, long) = ((a + b) * 0.5 + pane.size * 0.5, a.distance(b));
            (node.left, node.top, node.width) = (px(mid.x - long * 0.5), px(mid.y - 1.0), px(long));
            tf.rotation = Rot2::radians((b - a).to_angle());
        }
    }
}

/// N, E, S and W go round the rim as you turn.
fn quarters(panes: Query<&Pane, With<Mini>>, mut letters: Query<(&Quarter, &mut Node, &mut Visibility)>) {
    let Ok(pane) = panes.single() else { return };
    for (q, mut node, mut vis) in &mut letters {
        let a = q.0 as f32 * std::f32::consts::FRAC_PI_2 + pane.turn;
        let way = Vec2::new(a.sin(), -a.cos());
        // On a square one the letters stand just inside the middle of each side.
        let at = if pane.round { way * (pane.size.x * 0.5 - RIM * 0.5) } else { way / way.abs().max_element() * (pane.size.x * 0.5 - 10.0) };
        (node.left, node.top) = (px(pane.size.x * 0.5 + at.x - 8.0), px(pane.size.y * 0.5 + at.y - 9.5));
        vis.set_if_neq(Visibility::Inherited);
    }
}

/// The name of wherever `p` is.
pub fn place_name(p: Vec2) -> &'static str {
    if crate::street::in_street(p.x, p.y, 3.0) {
        return "Market Row";
    }
    for v in crate::village::VILLAGES.iter() {
        if p.distance(v.centre) < v.r + 4.0 {
            return crate::deeds::PLACES.iter().map(|q| q.0).find(|n| n.eq_ignore_ascii_case(v.name)).unwrap_or(v.name);
        }
    }
    if p.distance(crate::shelter::DOOR) < 12.0 {
        return "The shelter";
    }
    if let Some(q) = crate::deeds::PLACES.iter().find(|q| p.distance(Vec2::new(q.1, q.2)) < q.3 + 4.0) {
        return q.0;
    }
    if let Some(q) = REGION.place(p) {
        return q.name;
    }
    if let Some(l) = REGION.lakes.iter().find(|l| p.distance(l.at) < l.r + 22.0) {
        return l.name;
    }
    if REGION.road(p).is_some_and(|r| r.0.way == Way::Tarmac) { REGION.road(p).unwrap().0.name } else { REGION.lands[REGION.land_at(p)].name }
}

fn whereabouts(players: Query<(&Transform, &Player)>, mut lines: Query<(&Whereabouts, &mut Text)>) {
    let Ok((tr, player)) = players.single() else { return };
    // Yaw 0 looks north, and turning right goes round with the compass.
    let bearing = (-player.yaw.to_degrees()).rem_euclid(360.0);
    let to = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((bearing / 45.0).round() as usize) % 8];
    for (w, mut text) in &mut lines {
        let words = if w.0 { place_name(tr.translation.xz()).to_uppercase() } else { format!("{to} {:03.0}", bearing.floor()) };
        if text.0 != words {
            text.0 = words;
        }
    }
}

fn show_in_play(mode: Res<crate::UiMode>, settings: Res<Settings>, mut q: Query<&mut Visibility, With<MapRoot>>) {
    let want = if settings.map_size > 0 && matches!(*mode, crate::UiMode::Play | crate::UiMode::Dead) { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut q {
        v.set_if_neq(want);
    }
}

/// How far down the screen the mini map and its line of text reach.
pub fn below(settings: &Settings) -> f32 {
    if settings.map_size == 0 { 22.0 } else { SIZES[settings.map_size.min(3) as usize] + 50.0 }
}

/// The furthest out and the closest in the M screen's map goes, metres to a pixel.
pub fn big_zoom(size: f32) -> (f32, f32) {
    (0.12, HALF * 2.0 / size)
}

fn hit_markers(
    time: Res<Time>,
    mut damage: MessageReader<Damage>,
    mut hits: ResMut<RecentHits>,
    players: Query<(&Transform, &Player)>,
    settings: Res<crate::settings::Settings>,
    mut markers: Query<(&HitMarker, &mut BackgroundColor, &mut UiTransform)>,
) {
    for d in damage.read().filter(|_| settings.hit_marks) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(turn: f32) -> Pane {
        Pane { size: Vec2::splat(200.0), at: Vec2::new(10.0, -20.0), mpp: 0.5, turn, round: true, big: false }
    }

    /// The shader has to know how much ground the sheet of everything covers, and it can't look it up.
    #[test]
    fn the_shader_knows_how_wide_the_country_is() {
        let says = include_str!("shaders/map.wesl").lines().find_map(|l| l.strip_prefix("const LAND: f32 = ")?.strip_suffix(';')?.parse::<f32>().ok());
        assert_eq!(says, Some(crate::terrain::HALF * 2.0));
    }

    /// Whichever way it's turned, what's ahead of you is at the top, and a click finds the ground under it.
    #[test]
    fn whats_ahead_is_at_the_top() {
        for yaw in [0.0, 0.7, 2.5, -1.9f32] {
            let p = pane(yaw);
            let ahead = p.at + Vec2::new(-yaw.sin(), -yaw.cos()) * 30.0;
            assert!(p.place(ahead).distance(Vec2::new(0.0, -60.0)) < 0.01, "{yaw}: {}", p.place(ahead));
            assert!(p.ground(p.place(ahead)).distance(ahead) < 0.01);
        }
        let (at, whole) = pane(0.0).within(Vec2::new(300.0, 0.0), 10.0);
        assert!(at.distance(Vec2::new(90.0, 0.0)) < 0.01 && !whole);
    }

    #[test]
    fn a_flag_goes_up_and_comes_down() {
        let mut f = Flags::default();
        f.toggle(Vec2::ZERO, 5.0);
        f.toggle(Vec2::new(50.0, 0.0), 5.0);
        f.toggle(Vec2::new(3.0, 0.0), 5.0);
        assert_eq!(f.0, vec![Vec2::new(50.0, 0.0)]);
        for i in 0..9 {
            f.toggle(Vec2::new(0.0, 20.0 * i as f32), 5.0);
        }
        assert_eq!(f.0.len(), MOST_FLAGS);
    }

    #[test]
    fn everywhere_has_a_name() {
        assert_eq!(place_name(Vec2::new(-20.0, 96.0)), "Market Row");
        assert_eq!(place_name(Vec2::new(-108.0, -22.0)), "Ashcombe");
        assert_eq!(place_name(Vec2::new(150.0, -150.0)), "Hollow Pines");
        assert_eq!(place_name(Vec2::new(800.0, 700.0)), "Pinewick");
        assert_eq!(place_name(Vec2::new(-960.0, -1130.0)), "Coldwater Mere");
    }
}
