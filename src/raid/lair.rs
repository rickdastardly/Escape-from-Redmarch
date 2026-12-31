//! The hideout as a place: a bunker you walk round, with every station standing where you put it and
//! looking like the level it's at. Press the key at one and its page comes up (hideout_page.rs).
//! There's a range down one side to try a gun on. Nothing fired there is used up.
//!
//! It isn't anywhere anybody could walk to: it hangs well above the country, with walls all round it
//! and its own light. Coordinates here are from the middle of its floor.

use super::{Raids, hideout::*};
use crate::{
    Interact, Interactable, Looting, Notify, UiMode,
    building::{BuildAssets, Make, Piece},
    campworks::{self, Works},
    carpentry::Stuff,
    computers::Rig,
    gunfeel::Struck,
    household::{self, Joiner},
    items::{Inventory, LootBox},
    landmarks::{self as lm, Finish},
    mason::Builder,
    menu::{Menu, Screen},
    physics::Colliders,
    player::Player,
    sky::{DayClock, ExposureState},
    street::{Kit, Masonry},
    town,
    weapons::Gunshot,
};
use bevy::{light::LightProbe, prelude::*};
use rand::{SeedableRng, rngs::StdRng};
use std::f32::consts::{FRAC_PI_2, PI};

/// The middle of the floor.
pub(super) const AT: Vec3 = Vec3::new(0.0, 700.0, 60.0);
/// Half the main room each way, how high it is, and how thick its walls are.
const W: f32 = 10.5;
const D: f32 = 5.0;
const H: f32 = 3.0;
const T: f32 = 0.3;
/// How far back the rooms behind it go.
const BACK: f32 = -10.4;
/// The ways through the back wall, and into the range: from, to.
const TO_GYM: (f32, f32) = (-4.9, -3.6);
const TO_CARDS: (f32, f32) = (4.3, 5.5);
const LANE: (f32, f32) = (1.5, 4.9);
/// How long the range is, by its level. The nearest boards are where it starts.
const LONG: [f32; 4] = [0.0, 16.0, 26.0, 41.0];
/// Between dusk and dawn, so that what light there is is its own.
const HOUR_IN_HERE: f32 = 0.97;

/// Something in it to use.
#[derive(Component, Clone, Copy)]
pub enum Station {
    /// The way out.
    Door,
    /// What you keep, open in front of you.
    Shelves,
    /// Its page.
    Page(Spot),
}

/// Somebody's used one, or the door (nothing).
#[derive(Message, Clone, Copy)]
pub struct Touched(pub Entity);

/// Something to shoot at that says where you hit it: how far to either side it goes, and how fast.
#[derive(Component, Clone, Copy)]
struct Target {
    home: Vec3,
    sway: f32,
    pace: f32,
}

/// The parts of it that are up, and what they were built from.
#[derive(Resource, Default)]
struct Up {
    /// Frames left of your eyes getting used to it at once: the light takes a couple to catch up.
    blink: u8,
    all: Vec<Entity>,
    of: Option<Look>,
    /// Where you were standing, which way you faced, and what time it was.
    from: Option<(Vec3, f32, f32)>,
}

/// Everything about a hideout that shows.
#[derive(Clone, PartialEq)]
struct Look {
    up: Vec<u8>,
    power: bool,
    cans: u32,
    cards: u8,
    tags: u8,
}

impl Look {
    fn of(h: &Hideout) -> Self {
        Look { up: Spot::ALL.iter().map(|s| h.level(*s)).collect(), power: h.powered(), cans: h.cans().0, cards: h.cards, tags: h.tags }
    }

    fn level(&self, s: Spot) -> u8 {
        Spot::ALL.iter().position(|o| *o == s).map_or(0, |i| self.up[i])
    }
}

/// Where you stand to use each of them, and which way it faces from there.
fn stand(s: Spot) -> (Vec3, f32) {
    let (x, y, z, yaw) = match s {
        Spot::Wash => (-W, 1.0, -2.6, FRAC_PI_2),
        Spot::Air => (-W, 1.3, -0.4, FRAC_PI_2),
        Spot::Heating => (-W, 0.8, 1.6, FRAC_PI_2),
        Spot::Kitchen => (-6.1, 1.0, D, PI),
        Spot::Still => (-W + 0.15, 0.9, 3.8, FRAC_PI_2),
        Spot::Water => (-3.0, 0.8, D, PI),
        Spot::Security => (0.95, 1.4, D, PI),
        Spot::Lighting => (1.45, 1.4, D, PI),
        Spot::Stash => (2.35, 1.4, D, PI),
        Spot::Library => (9.0, 1.2, D, PI),
        Spot::Laboratory => (-7.9, 1.0, -D, 0.0),
        Spot::Rack => (-2.7, 1.1, -D, 0.0),
        Spot::Workbench => (-0.7, 1.0, -D, 0.0),
        Spot::Intel => (2.3, 1.0, -D, 0.0),
        Spot::Generator => (7.6, 0.5, -D + 0.7, 0.0),
        Spot::Solar => (W, 1.4, -2.7, -FRAC_PI_2),
        Spot::Runner => (W, 0.5, -1.2, -FRAC_PI_2),
        Spot::Trophies => (W, 1.6, 0.4, -FRAC_PI_2),
        Spot::Range => (W, 1.2, LANE.0 + 0.2, -FRAC_PI_2),
        Spot::Vents => (-1.7, 1.9, D, PI),
        Spot::Rest => (3.2, 0.6, 0.0, 0.0),
        Spot::Wall => (TO_GYM.1 + 0.25, 1.3, -D, 0.0),
        Spot::Gym => (-4.6, 0.9, -8.0, 0.0),
        Spot::Circle => (-8.4, 0.4, -7.9, 0.0),
        Spot::Cards => (5.0, 1.1, BACK, 0.0),
    };
    (Vec3::new(x, y, z), yaw)
}

/// Where you come in: a step inside the door, facing the room.
const DOORSTEP: Vec3 = Vec3::new(0.0, 0.05, 3.6);

/// One of the lights in here, and how bright it is next to a lantern.
#[derive(Component)]
struct Bulb(f32);

/// They're as bright as they need to be for how far open your eyes are. A flame's never quite still.
fn shine(eye: Res<ExposureState>, time: Res<Time>, mut all: Query<(&Bulb, &mut PointLight, &Transform)>) {
    let k = 3400.0 * 2f32.powf(eye.ev100 - 4.6).clamp(0.35, 26.0);
    for (b, mut l, tr) in &mut all {
        let t = time.elapsed_secs() * 7.0 + tr.translation.x * 7.3;
        let flame = if l.color == WARM { 0.94 + 0.04 * t.sin() + 0.02 * (t * 2.7).sin() } else { 1.0 };
        l.intensity = k * b.0 * flame;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Up>().add_systems(
        Update,
        (tend.after(crate::menu::MenuSet), (touched, for_nothing, moving, scored, shine).run_if(|r: Res<Raids>| r.walking)).run_if(super::online),
    );
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tend(
    mut commands: Commands,
    (mut raids, mut up, mut menu, mut mode): (ResMut<Raids>, ResMut<Up>, ResMut<Menu>, ResMut<UiMode>),
    (kit, works): (Option<Res<Masonry>>, Option<Res<BuildAssets>>),
    (mut meshes, mut mats, mut colliders): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Colliders>),
    (mut clock, mut eye): (ResMut<DayClock>, ResMut<ExposureState>),
    mut you: Query<(&mut Player, &mut Transform)>,
) {
    let (Some(kit), Some(works)) = (kit, works) else {
        // (Nothing to build it from: the page does by itself.)
        raids.walking = false;
        return;
    };
    let Ok((mut p, mut tr)) = you.single_mut() else { return };
    if up.blink > 0 {
        (up.blink, eye.snap) = (up.blink - 1, true);
    }
    // Escape's the way out, as well as the door.
    if raids.walking && menu.screen == Screen::Paused {
        raids.walking = false;
        menu.go(Screen::Online);
    }
    if raids.link != super::Link::Up || raids.inside || raids.waiting {
        raids.walking = false;
    }
    if !raids.walking {
        if let Some((at, yaw, t)) = up.from.take() {
            // (Going into a raid, where you are is up to that.)
            if !raids.inside {
                (tr.translation, p.yaw, clock.t, eye.snap, eye.thinned) = (at, yaw, t, true, 0.0);
                up.blink = 4;
                p.vel = Vec3::ZERO;
            }
            up.of = None;
            for e in std::mem::take(&mut up.all) {
                colliders.remove_entity(e);
                commands.entity(e).despawn();
            }
        }
        return;
    }
    let look = Look::of(&raids.hide.at(raids.now()));
    if up.of.as_ref() != Some(&look) {
        for e in std::mem::take(&mut up.all) {
            colliders.remove_entity(e);
            commands.entity(e).despawn();
        }
        up.all = raise(&mut commands, &kit.0, &works, &mut meshes, &mut mats, &mut colliders, &look);
        up.of = Some(look);
    }
    if up.from.is_none() {
        up.from = Some((tr.translation, p.yaw, clock.t));
        (tr.translation, p.yaw, p.pitch, p.vel) = (AT + DOORSTEP, 0.0, 0.0, Vec3::ZERO);
        (eye.snap, up.blink) = (true, 4);
    }
    // (There's no weather in here.)
    eye.thinned = 0.9;
    clock.t = HOUR_IN_HERE;
    // Shutting the page puts you back where you were standing.
    if menu.screen == Screen::Online && raids.looking.is_none() && raids.at.is_none() {
        menu.go(Screen::None);
        *mode = UiMode::Play;
    }
}

#[allow(clippy::too_many_arguments)]
fn touched(
    mut commands: Commands,
    mut read: MessageReader<Touched>,
    which: Query<&Station>,
    (mut raids, mut menu, mut mode, mut looting): (ResMut<Raids>, ResMut<Menu>, ResMut<UiMode>, ResMut<Looting>),
    you: Query<&Transform, With<Player>>,
) {
    for t in read.read() {
        let Ok(s) = which.get(t.0) else { continue };
        match s {
            Station::Door => {
                raids.walking = false;
                *mode = UiMode::Menu;
                menu.go(Screen::Online);
            }
            Station::Shelves => {
                if super::look_in_stash(&mut commands, &raids, &mut looting, you.single().map_or(AT, |t| t.translation)) {
                    *mode = UiMode::Inventory;
                }
            }
            Station::Page(s) => {
                raids.said = None;
                raids.looking = Some(*s);
                *mode = UiMode::Menu;
                menu.go(Screen::Online);
            }
        }
    }
}

/// What's fired in here goes back in the magazine.
fn for_nothing(mut shots: MessageReader<Gunshot>, mut inv: ResMut<Inventory>) {
    for _ in shots.read().filter(|s| s.by_player && s.crack.is_none()) {
        let Some(uid) = inv.hands else { continue };
        if let Some(i) = inv.slots.iter_mut().flatten().find(|i| i.uid == uid) {
            i.loaded += 1;
        }
    }
}

fn moving(time: Res<Time>, mut all: Query<(&Target, &mut Transform)>) {
    for (t, mut tr) in &mut all {
        tr.translation = t.home + Vec3::Z * t.sway * (time.elapsed_secs() * t.pace).sin();
    }
}

/// Where a round went through one of the paper ones.
fn scored(mut struck: MessageReader<Struck>, targets: Query<(&Target, &Transform)>, mut say: MessageWriter<Notify>) {
    for s in struck.read() {
        for (_, tr) in &targets {
            // Back along the way it came, to where it was as it passed.
            let along = s.dir.dot(Vec3::X);
            if along < 0.2 || s.at.x < tr.translation.x {
                continue;
            }
            let p = s.at - s.dir * ((s.at.x - tr.translation.x) / along) - tr.translation;
            if let Some(how) = ring(Vec2::new(p.z, p.y)) {
                let far = tr.translation.x - AT.x - W;
                say.write(Notify(format!("{how}, at {far:.0} metres")));
            }
        }
    }
}

/// What a hit that far from the middle of its chest is, if it's one at all.
fn ring(p: Vec2) -> Option<String> {
    if p.distance(Vec2::new(0.0, 0.5)) < 0.13 {
        return Some("Head".into());
    }
    if p.x.abs() > 0.23 || p.y.abs() > 0.36 {
        return None;
    }
    Some(match p.length() {
        r if r < 0.045 => "Dead centre".into(),
        r => format!("Chest, {:.0} cm out", r * 100.0),
    })
}

/// Everything going into it.
struct Fit<'a> {
    b: Builder<'a>,
    o: town::Spot,
    works: &'a BuildAssets,
    /// Furniture, and computers, which are made of something else.
    j: Joiner,
    pc: Joiner,
    dice: StdRng,
    /// Lights: where, how strong (1 is a lantern), what colour, and whether it wavers.
    lights: Vec<(Vec3, f32, Color)>,
    /// Painted ones: a wall's mesh has no room for colours of its own.
    painted: Vec<Painted>,
}

const WARM: Color = Color::srgb(1.0, 0.72, 0.42);
const BULB: Color = Color::srgb(1.0, 0.84, 0.62);
const TUBE: Color = Color::srgb(0.93, 0.97, 1.0);

type Painted = (Mesh, Transform, Handle<StandardMaterial>);

impl Fit<'_> {
    fn kit(&self) -> &Kit {
        self.b.kit
    }

    fn bx(&mut self, c: [f32; 3], size: [f32; 3], mat: &Finish, solid: bool) {
        lm::bx(&mut self.b, &self.o, c, size, mat, solid);
    }

    /// One of the things you can build in a base.
    fn piece(&mut self, piece: Piece, at: Vec3, yaw: f32) {
        let rot = Quat::from_rotation_y(yaw);
        let p = AT + at;
        for (stuff, mesh) in crate::carpentry::shape(piece, Make::Wood, 0.0).into_iter().chain(crate::homestead::scanned(piece)) {
            let mat: Handle<StandardMaterial> = self.works.of(stuff);
            let at = Transform::from_translation(p).with_rotation(rot);
            if mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR) {
                self.painted.push((mesh, at, mat));
                continue;
            }
            self.b.piece(&mesh, at, mat, !matches!(stuff, Stuff::Glow | Stuff::Water));
        }
        for (c, half) in crate::carpentry::boxes(piece, 0.0) {
            self.b.solid(p + rot * c, half, yaw);
        }
    }

    fn prop(&mut self, name: &'static str, at: Vec3, yaw: f32) {
        let mut none = StdRng::seed_from_u64(0);
        self.b.place(name, AT + at, yaw, None, &mut none);
    }

    /// Small, and nothing to walk into.
    fn bit(&mut self, name: &'static str, at: Vec3, yaw: f32) {
        self.b.decor(name, AT + at, Quat::from_rotation_y(yaw), 1.0);
    }

    fn solid(&mut self, at: Vec3, half: Vec3, yaw: f32) {
        self.b.solid(AT + at, half, yaw);
    }

    /// A pipe or a bar between two points.
    fn bar(&mut self, a: [f32; 3], b: [f32; 3], thick: f32, mat: &Finish) {
        lm::bar(&mut self.b, &self.o, a.into(), b.into(), thick, mat);
    }

    fn turned(&mut self, at: [f32; 3], outline: &[(f32, f32)], mat: &Finish, solid: Option<(f32, f32)>) {
        lm::turned(&mut self.b, &self.o, at, outline, 18, mat, solid);
    }

    /// Chalk on the floor where something could go.
    fn marked(&mut self, s: Spot, wide: f32, deep: f32) {
        let (at, yaw) = stand(s);
        let mat = lm::plain(&self.kit().chalk.clone());
        let turn = Quat::from_rotation_y(yaw);
        let mid = at.with_y(0.006) + turn * Vec3::Z * (deep * 0.5 + 0.12);
        for (c, size) in [(Vec3::Z * deep * 0.5, [wide, 0.004, 0.045]), (Vec3::NEG_Z * deep * 0.5, [wide, 0.004, 0.045]), (Vec3::X * wide * 0.5, [0.045, 0.004, deep]), (Vec3::NEG_X * wide * 0.5, [0.045, 0.004, deep])] {
            self.b.slab(AT + mid + turn * c, size.into(), yaw, mat.0.clone(), mat.1, false);
        }
    }
}

fn raise(commands: &mut Commands, kit: &Kit, works: &BuildAssets, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, colliders: &mut Colliders, look: &Look) -> Vec<Entity> {
    let (b, lights, painted) = lay_out(kit, works, look);
    let mut all = b.out.raise(commands, meshes, colliders, kit, None, &|_, _, _, _| None);
    for (mesh, at, mat) in painted {
        all.push(commands.spawn((Name::new("Hideout piece"), Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), at)).id());
    }
    // Nothing in here's for searching: what there is to use says so itself.
    for e in &all {
        commands.entity(*e).remove::<(Interactable, LootBox)>();
    }
    for (at, k, color) in &lights {
        let light = PointLight { color: *color, intensity: 0.0, range: 11.0, radius: 0.06, shadow_maps_enabled: false, ..default() };
        all.push(commands.spawn((Name::new("Hideout light"), Bulb(*k), light, Transform::from_translation(AT + *at))).id());
    }
    // What comes off the walls: more of it the better it's lit.
    let lit = lit(look);
    for (c, half) in rooms(look) {
        all.push(
            commands
                .spawn((
                    Name::new("Room light"),
                    LightProbe { falloff: Vec3::splat(0.04) },
                    EnvironmentMapLight { diffuse_map: kit.indoor.clone(), specular_map: kit.indoor.clone(), intensity: [2.0, 3.0, 6.0, 8.0][lit as usize], ..default() },
                    Transform::from_translation(AT + c).with_scale(half * 2.0 + Vec3::splat(0.2)),
                ))
                .id(),
        );
    }
    for s in Spot::ALL {
        let l = look.level(s);
        // (What's behind the wall isn't there until you're through it.)
        if matches!(s, Spot::Gym | Spot::Circle) && look.level(Spot::Wall) < 6 {
            continue;
        }
        let (at, yaw) = stand(s);
        let label = match (s, l) {
            (_, 0) => format!("{} (not built)", s.name()),
            _ => format!("{}, level {l}", s.name()),
        };
        let out = Quat::from_rotation_y(yaw) * Vec3::Z * if matches!(s, Spot::Gym | Spot::Circle | Spot::Rest) { 0.0 } else { 0.3 };
        all.push(station(commands, at + out, Station::Page(s), label, if matches!(s, Spot::Stash | Spot::Security | Spot::Lighting | Spot::Vents | Spot::Wall | Spot::Range) { 0.32 } else { 0.7 }));
    }
    all.push(station(commands, Vec3::new(3.6, 1.0, D - 0.4), Station::Shelves, "Open your stash".into(), 0.8));
    all.push(station(commands, Vec3::new(-0.1, 1.1, D - 0.1), Station::Door, "Leave".into(), 0.45));
    let sheet = |mats: &mut Assets<StandardMaterial>, c: [f32; 3]| mats.add(StandardMaterial { base_color: Color::srgb_from_array(c), perceptual_roughness: 0.95, reflectance: 0.15, ..default() });
    let range = look.level(Spot::Range);
    if range >= 2 {
        let (paper, black) = (sheet(mats, [0.80, 0.77, 0.68]), sheet(mats, [0.05, 0.05, 0.05]));
        let (body, head, dot) = (meshes.add(Cuboid::new(0.02, 0.72, 0.46)), meshes.add(Cuboid::new(0.02, 0.26, 0.2)), meshes.add(Cylinder::new(0.045, 0.006)));
        let lane = (LANE.0 + LANE.1) * 0.5;
        for (n, x) in [7.0, 15.0, 25.0, 38.0].into_iter().enumerate().filter(|(_, x)| *x < LONG[range as usize]) {
            let (sway, pace) = if range >= 3 && n > 0 { (0.9, 0.5 + 0.25 * n as f32) } else { (0.0, 0.0) };
            let home = AT + Vec3::new(W + x, 1.35, lane + [-0.7, 0.75, 0.0, 0.0][n]);
            all.push(
                commands
                    .spawn((Name::new("Paper target"), Target { home, sway: if n == 2 || n == 3 { sway } else { sway * 0.5 }, pace }, Transform::from_translation(home), Visibility::default()))
                    .with_children(|p| {
                        p.spawn((Mesh3d(body.clone()), MeshMaterial3d(paper.clone())));
                        p.spawn((Mesh3d(head.clone()), MeshMaterial3d(paper.clone()), Transform::from_xyz(0.0, 0.5, 0.0)));
                        for y in [0.0, 0.5] {
                            p.spawn((Mesh3d(dot.clone()), MeshMaterial3d(black.clone()), Transform::from_xyz(-0.011, y, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2))));
                        }
                    })
                    .id(),
            );
        }
    }
    all
}

fn station(commands: &mut Commands, at: Vec3, s: Station, label: String, radius: f32) -> Entity {
    commands.spawn((Name::new("Station"), s, Interactable { kind: Interact::Station, label, radius }, Transform::from_translation(AT + at))).id()
}

/// How well lit it is: 0 is a glow from somewhere, 3 is like a shop.
fn lit(look: &Look) -> u8 {
    let l = look.level(Spot::Lighting);
    if look.power { l } else { l.min(1) }
}

/// Each room: its middle, and half its size.
fn rooms(look: &Look) -> Vec<(Vec3, Vec3)> {
    let mut all = vec![(Vec3::new(0.0, H * 0.5, 0.0), Vec3::new(W, H * 0.5, D)), (Vec3::new(4.9, H * 0.5, (BACK - D) * 0.5), Vec3::new(3.0, H * 0.5, (-D - BACK) * 0.5))];
    if look.level(Spot::Wall) >= 6 {
        all.push((Vec3::new((-W - 1.85) * 0.5, H * 0.5, (BACK - D) * 0.5), Vec3::new((W - 1.85) * 0.5, H * 0.5, (-D - BACK) * 0.5)));
    }
    let long = LONG[look.level(Spot::Range) as usize];
    if long > 0.0 {
        all.push((Vec3::new(W + long * 0.5, 1.3, (LANE.0 + LANE.1) * 0.5), Vec3::new(long * 0.5, 1.3, (LANE.1 - LANE.0) * 0.5)));
    }
    all
}

/// Everything that doesn't move, and where the light comes from.
fn lay_out<'a>(kit: &'a Kit, works: &'a BuildAssets, look: &Look) -> (Builder<'a>, Vec<(Vec3, f32, Color)>, Vec<Painted>) {
    let mut b = Builder::new(kit, AT, false);
    b.inside = true;
    b.floor(crate::ground::Ground::Concrete);
    let o = town::Spot { rot: Quat::IDENTITY, origin: AT, yaw: 0.0 };
    let mut f = Fit { b, o, works, j: default(), pc: default(), dice: StdRng::seed_from_u64(0x4ede), lights: Vec::new(), painted: Vec::new() };
    let lv = |s: Spot| look.level(s);
    shell(&mut f, look);
    for s in Spot::ALL {
        put_up(&mut f, s, lv(s), look);
    }
    lighting(&mut f, look);
    let base = Transform::from_translation(AT);
    let (j, pc) = (std::mem::take(&mut f.j), std::mem::take(&mut f.pc));
    household::deliver(&mut f.b, j, base);
    if pc.tris() > 0 {
        let mat = kit.computers.clone();
        f.b.piece(&pc.mesh(), base, mat, true);
    }
    (f.b, f.lights, f.painted)
}

/// Floor, walls and ceiling, with a way through to whatever's been opened up.
fn shell(f: &mut Fit, look: &Look) {
    let kit = f.b.kit;
    let (wall, floor, over) = (kit.renders[1].clone(), kit.floors[3].clone(), kit.renders[5].clone());
    let dado = (kit.paint[3].clone(), 2.5);
    let (t2, mid) = (T * 0.5, (BACK - D) * 0.5);
    let range = look.level(Spot::Range);
    let gym = look.level(Spot::Wall) >= 6;
    // The floor and the ceiling go right across, whatever's walled off.
    let deep = D - BACK;
    f.bx([0.0, -0.2, (D + BACK) * 0.5], [W * 2.0 + 1.0, 0.4, deep + 1.0], &floor, true);
    f.bx([0.0, H + 0.2, (D + BACK) * 0.5], [W * 2.0 + 1.0, 0.4, deep + 1.0], &over, true);
    let along = |f: &mut Fit, x0: f32, x1: f32, z: f32, holes: &[(f32, f32)]| {
        let mid = (x0 + x1) * 0.5;
        let holes: Vec<_> = holes.iter().map(|(a, b)| ((a + b) * 0.5 - mid, b - a, 0.0, 2.2)).collect();
        lm::wall(&mut f.b, &f.o, [mid, 0.0, z], (x1 - x0, H, T), &holes, &wall, true);
    };
    let across = |f: &mut Fit, z0: f32, z1: f32, x: f32, holes: &[(f32, f32)]| {
        let mid = (z0 + z1) * 0.5;
        let holes: Vec<_> = holes.iter().map(|(a, b)| ((a + b) * 0.5 - mid, b - a, 0.0, 2.4)).collect();
        lm::wall_z(&mut f.b, &f.o, [x, 0.0, mid], (z1 - z0, H, T), &holes, &wall, true);
    };
    along(f, -W - T, W + T, D + t2, &[]);
    let mut through = vec![TO_CARDS];
    if gym {
        through.insert(0, TO_GYM);
    }
    along(f, -W - T, W + T, -D - t2, &through);
    along(f, -W - T, W + T, BACK - t2, &[]);
    across(f, BACK, D, -W - t2, &[]);
    across(f, BACK, -D - T, 1.75, &[]);
    across(f, BACK, -D - T, 8.05, &[]);
    across(f, BACK, -D - T, -1.85, &[]);
    across(f, BACK, D, W + t2, if range > 0 { &[LANE][..] } else { &[] });
    // Paint to shoulder height, chipped at the bottom where things get kicked.
    for (c, size) in [([0.0, 0.62, D - 0.006], [W * 2.0, 1.24, 0.012]), ([-W + 0.006, 0.62, 0.0], [0.012, 1.24, D * 2.0])] {
        f.bx(c, size, &dado, false);
    }
    for (x0, x1) in [(-W, TO_GYM.0 - 0.1), (TO_GYM.1 + 0.1, TO_CARDS.0 - 0.1), (TO_CARDS.1 + 0.1, W)] {
        f.bx([(x0 + x1) * 0.5, 0.62, -D + 0.006], [x1 - x0, 1.24, 0.012], &dado, false);
    }
    // Beams, so that it isn't a box.
    for x in [-6.0f32, 0.0, 6.0] {
        f.bx([x, H - 0.13, 0.0], [0.3, 0.26, D * 2.0], &over, false);
        f.bx([x, H - 0.13, mid], [0.3, 0.26, -D - BACK - T], &over, false);
    }
    if range > 0 {
        let long = LONG[range as usize];
        let (x, z, w) = (W + T + long * 0.5, (LANE.0 + LANE.1) * 0.5, LANE.1 - LANE.0);
        f.bx([x, -0.2, z], [long, 0.4, w + T * 2.0], &floor, true);
        f.bx([x, 2.8, z], [long, 0.4, w + T * 2.0], &over, true);
        for s in [-1.0f32, 1.0] {
            f.bx([x, 1.3, z + s * (w * 0.5 + t2)], [long, 2.7, T], &wall, true);
        }
        f.bx([W + T + long + t2, 1.3, z], [T, 2.7, w], &wall, true);
        let o = town::Spot { rot: Quat::from_rotation_y(FRAC_PI_2), origin: AT + Vec3::new(W + 1.0, 0.0, z), yaw: FRAC_PI_2 };
        let (mut one, mut two) = (StdRng::seed_from_u64(9), StdRng::seed_from_u64(9));
        campworks::build(&mut f.b, &o, Works::Range { len: long - 1.4 }, &mut one, &mut two);
    }
    if gym {
        // The edges of the hole, made good.
        let wood = lm::plain(&kit.boards);
        for x in [TO_GYM.0 + 0.05, TO_GYM.1 - 0.05] {
            f.bx([x, 1.1, -D - t2], [0.1, 2.2, T + 0.06], &wood, false);
        }
        f.bx([(TO_GYM.0 + TO_GYM.1) * 0.5, 2.15, -D - t2], [TO_GYM.1 - TO_GYM.0, 0.1, T + 0.06], &wood, false);
    }
}

fn lighting(f: &mut Fit, look: &Look) {
    let l = look.level(Spot::Lighting);
    let on = lit(look);
    let mut spots = vec![Vec3::new(-5.8, H, 0.4), Vec3::new(0.0, H, 0.6), Vec3::new(5.8, H, -0.6), Vec3::new(4.9, H, -7.6)];
    if look.level(Spot::Wall) >= 6 {
        spots.push(Vec3::new(-5.2, H, -7.7));
    }
    // A switch by the door, once there's something for it to switch.
    if l >= 2 {
        let white = lm::plain(&f.kit().upvc.clone());
        f.bx([1.45, 1.35, D - 0.02], [0.09, 0.13, 0.03], &white, false);
        f.bar([1.45, 1.42, D - 0.02], [1.45, H, D - 0.02], 0.02, &white);
    }
    match l {
        0 => {}
        1 => {
            for (x, y, z) in [(-0.35, 0.89, -D + 0.5), (2.9, 0.42, 0.3), (-7.6, 0.96, -D + 0.45), (5.9, 0.9, D - 0.3)] {
                let on_floor = matches!((x, look.level(Spot::Workbench), look.level(Spot::Laboratory)), (-0.35, 0, _) | (-7.6, _, 0)) || x > 0.0;
                let y = if on_floor { 0.0 } else { y };
                f.b.candle(AT + Vec3::new(x, y, z), 0.028, 0.13);
                f.lights.push((Vec3::new(x, y + 0.3, z), 0.45, WARM));
            }
            // (They'd give one light from the middle of them all, and they aren't near each other.)
            f.b.out.candles.clear();
        }
        2 => {
            for p in &spots {
                f.j.put(p.with_y(0.0), 0.0).works_lamp(H, 0.5);
            }
        }
        _ => {
            for p in &spots {
                for s in [-1.0f32, 1.0] {
                    f.b.decor("tube_light", AT + *p + Vec3::new(s * 1.3, -0.1, 0.0), Quat::IDENTITY, 1.0);
                }
            }
        }
    }
    if on >= 2 {
        let (k, c) = if on == 2 { (1.0, BULB) } else { (1.25, TUBE) };
        for p in spots {
            f.lights.push((p - Vec3::Y * 0.85, k, c));
        }
    } else if l != 1 {
        // A lantern on the floor's better than nothing.
        f.piece(Piece::Lantern, Vec3::new(1.2, 0.0, 1.9), 0.4);
        f.lights.push((Vec3::new(1.2, 1.1, 1.9), 0.9, WARM));
    }
    let long = LONG[look.level(Spot::Range) as usize];
    let mut x = 3.0;
    while x < long {
        let at = Vec3::new(W + x, 2.45, (LANE.0 + LANE.1) * 0.5);
        f.bit("tube_light", at + Vec3::Y * 0.12, 0.0);
        if on >= 2 || x < 4.0 {
            f.lights.push((at - Vec3::Y * 0.2, 0.6, if on >= 2 { TUBE } else { WARM }));
        }
        x += 8.0;
    }
}

/// One station, as it is at this level. Everything's put up standing at the wall, front to the room.
fn put_up(f: &mut Fit, s: Spot, level: u8, look: &Look) {
    let kit = f.b.kit;
    let (at, yaw) = stand(s);
    let at = at.with_y(0.0);
    let turn = Quat::from_rotation_y(yaw);
    let on = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
    let arr = |v: Vec3| v.to_array();
    let pipe = lm::plain(&kit.pipe);
    let steel = lm::plain(&kit.steel[3]);
    let olive = lm::plain(&kit.steel[0]);
    let wood = lm::plain(&kit.boards);
    let sheet = kit.sheets[0].clone();
    let white = lm::plain(&kit.upvc);
    let brass = lm::plain(&kit.wares[8]);
    let mut dice = f.dice.clone();
    let dice = &mut dice;
    if level == 0 {
        let (wide, deep) = match s {
            Spot::Security | Spot::Lighting | Spot::Vents | Spot::Range | Spot::Stash | Spot::Wall | Spot::Solar | Spot::Air => (0.0, 0.0),
            Spot::Rest | Spot::Gym | Spot::Circle | Spot::Cards => (2.2, 1.8),
            Spot::Kitchen | Spot::Laboratory => (2.4, 0.8),
            Spot::Workbench | Spot::Intel => (1.8, 0.8),
            _ => (1.0, 0.7),
        };
        let there = !matches!(s, Spot::Gym | Spot::Circle) || look.level(Spot::Wall) >= 6;
        if wide > 0.0 && there {
            f.marked(s, wide, deep);
        }
    }
    match s {
        Spot::Stash => {
            // A shelf more each time, and more on all of them.
            let goods = ["box", "beans", "milk", "tomatoes", "toolbox", "medbox", "jerrycan", "sardines"];
            for n in 0..=level {
                let p = on(-0.75 - n as f32 * 1.02, 0.0, 0.27);
                f.prop("shelves", p, yaw);
                crate::street::stock(&mut f.b, AT + p, yaw, &goods, 0.45 + 0.12 * level as f64, dice);
            }
            if level >= 2 {
                f.prop("weapon_crate", on(-1.6, 0.0, 1.35), yaw + 0.05);
            }
            if level >= 4 {
                f.prop("safe", on(-3.1, 0.0, 1.35), yaw + FRAC_PI_2);
            }
        }
        Spot::Generator if level > 0 => {
            f.piece(Piece::Generator, on(0.0, 0.0, 0.05), 0.0);
            f.bar([at.x + 0.42, 0.6, at.z - 0.1], [at.x + 0.42, H, at.z - 0.1], 0.08, &pipe);
            for n in 0..look.cans.min(6) {
                f.bit("jerrycan", on(-0.95 - 0.2 * (n % 3) as f32, 0.0, -0.4 + 0.42 * (n / 3) as f32), FRAC_PI_2);
            }
            if level >= 2 {
                f.prop("utility", on(1.05, 0.0, -0.42), 0.0);
            }
            if level >= 3 {
                f.prop("barrel", on(0.95, 0.0, 0.45), 0.3);
                f.bar(arr(on(0.95, 0.9, 0.45)), arr(on(0.3, 0.65, 0.1)), 0.03, &pipe);
            }
        }
        Spot::Vents if level > 0 => {
            // One grille, then a duct with a fan in it, then ducts everywhere.
            f.bx(arr(on(0.0, 2.35, 0.03)), [0.55, 0.36, 0.05], &steel, false);
            for i in 0..5 {
                f.bx(arr(on(0.0, 2.22 + 0.065 * i as f32, 0.065)), [0.49, 0.012, 0.03], &pipe, false);
            }
            if level >= 2 {
                f.bx([0.0, H - 0.42, D - 0.55], [W * 2.0 - 0.6, 0.36, 0.46], &sheet, false);
                f.bit("aircon", on(0.75, 1.75, 0.02), yaw);
            }
            if level >= 3 {
                for x in [-7.6f32, 6.9] {
                    f.bx([x, H - 0.42, 0.0], [0.42, 0.32, D * 2.0 - 1.4], &sheet, false);
                }
                f.bx([4.9, H - 0.42, -7.7], [0.42, 0.32, 5.0], &sheet, false);
            }
        }
        Spot::Security => {
            // The way in. Planks, then a steel door, then bolts on it and a box that shows who's outside.
            let (leaf, frame) = if level >= 2 { (&olive, &steel) } else { (&wood, &wood) };
            for x in [-0.62f32, 0.62] {
                f.bx([x, 1.08, D - 0.05], [0.12, 2.16, 0.14], frame, false);
            }
            f.bx([0.0, 2.2, D - 0.05], [1.36, 0.14, 0.14], frame, false);
            if level == 0 {
                for i in 0..6 {
                    f.bx([-0.47 + 0.19 * i as f32, 1.05, D - 0.03], [0.17, 2.0 - 0.07 * (i % 3) as f32, 0.03], leaf, false);
                }
            } else {
                f.bx([0.0, 1.06, D - 0.04], [1.12, 2.1, 0.06], leaf, false);
                f.bx([0.4, 1.02, D - 0.1], [0.05, 0.2, 0.06], &pipe, false);
            }
            if level >= 2 {
                for y in [0.45f32, 1.65] {
                    f.bx([0.0, y, D - 0.1], [1.2, 0.07, 0.05], &steel, false);
                }
                f.turned([0.0, 1.05, D - 0.16], &[(0.15, 0.0), (0.17, 0.02), (0.15, 0.04)], &steel, None);
            }
            if level >= 3 {
                f.pc.put(Vec3::new(0.0, 0.0, 0.0), 0.0);
                f.bx([0.95, 1.62, D - 0.09], [0.36, 0.28, 0.16], &pipe, false);
                let glow = lm::plain(&kit.wares[7]);
                f.bx([1.08, 1.45, D - 0.05], [0.02, 0.02, 0.02], &glow, false);
                f.bit("security_light", Vec3::new(-0.95, 2.3, D - 0.04), PI);
            }
        }
        Spot::Heating if level > 0 => {
            // A drum with a door cut in it, and a pipe out through the roof.
            let black = lm::plain(&kit.plinth);
            let c = on(0.0, 0.0, 0.62);
            for (x, z) in [(-0.2f32, -0.2f32), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                f.bx([c.x + x, 0.09, c.z + z], [0.05, 0.18, 0.05], &black, false);
            }
            f.turned([c.x, 0.18, c.z], &[(0.0, 0.0), (0.31, 0.0), (0.32, 0.04), (0.32, 0.8), (0.29, 0.84), (0.0, 0.85)], &black, Some((0.34, 0.85)));
            let mouth = c + turn * Vec3::new(0.0, 0.42, 0.315);
            let ember = lm::plain(&kit.flame);
            f.b.slab(AT + mouth, Vec3::new(0.2, 0.09, 0.02), yaw, ember.0, 1.0, false);
            f.lights.push((mouth + turn * Vec3::Z * 0.3, 0.4, Color::srgb(1.0, 0.45, 0.16)));
            f.bar([c.x, 0.95, c.z], [c.x, H, c.z], 0.13, &black);
            f.bx(arr(on(0.0, 0.03, 0.62)), [1.2, 0.05, 1.2], &sheet, false);
            if level >= 2 {
                // Radiators under where windows would be.
                for x in [-10.0f32, 6.2] {
                    for i in 0..8 {
                        f.bx([x + 0.09 * i as f32, 0.42, -D + 0.1], [0.06, 0.6, 0.11], &white, false);
                    }
                }
            }
            if level >= 3 {
                f.bar([-W + 0.08, 0.16, -D + 0.3], [-W + 0.08, 0.16, D - 0.3], 0.05, &pipe);
                f.bar([-W + 0.3, 0.12, -D + 0.05], [W - 0.3, 0.12, -D + 0.05], 0.05, &pipe);
                f.bit("gas", on(0.8, 0.0, 0.3), yaw);
            }
        }
        Spot::Water if level > 0 => {
            for n in 0..level.min(2) {
                f.piece(Piece::RainBarrel, on(-0.35 + 0.75 * n as f32, 0.0, 0.42), yaw);
                f.bar(arr(on(-0.35 + 0.75 * n as f32, 0.95, 0.25)), arr(on(-0.35 + 0.75 * n as f32, H, 0.25)), 0.05, &pipe);
            }
            if level >= 3 {
                f.turned(arr(on(0.02, 1.35, 0.2)), &[(0.0, 0.0), (0.08, 0.02), (0.09, 0.05), (0.09, 0.42), (0.05, 0.47), (0.0, 0.48)], &white, None);
                f.bar(arr(on(-0.35, 1.6, 0.25)), arr(on(0.4, 1.6, 0.25)), 0.035, &pipe);
            }
        }
        Spot::Wash if level > 0 => {
            f.j.put(on(-0.35, 0.0, 0.0), yaw).basin();
            f.j.put(on(0.25, 0.0, 0.35), yaw).bucket();
            f.solid(on(-0.35, 0.4, 0.2), Vec3::new(0.24, 0.4, 0.22), yaw);
            if level >= 2 {
                f.j.put(on(0.85, 0.0, 0.0), yaw).toilet();
                f.solid(on(0.85, 0.3, 0.32), Vec3::new(0.22, 0.4, 0.32), yaw);
            }
            if level >= 3 {
                // The machine.
                f.b.slab(AT + on(-1.15, 0.43, 0.32), Vec3::new(0.6, 0.86, 0.6), yaw, white.0.clone(), 1.0, true);
                let dark = kit.plinth.clone();
                f.b.piece(&Mesh::from(Cylinder::new(0.17, 0.03).mesh().resolution(28).build()), Transform::from_translation(AT + on(-1.15, 0.46, 0.625)).with_rotation(turn * Quat::from_rotation_x(FRAC_PI_2)), dark, false);
                f.b.slab(AT + on(-1.15, 0.79, 0.625), Vec3::new(0.52, 0.08, 0.01), yaw, kit.pipe.clone(), 1.0, false);
            }
        }
        Spot::Laboratory if level > 0 => {
            f.j.put(on(0.4, 0.0, 0.3), yaw).counter(1.9, household::PAINTS[1], household::TILE);
            f.solid(on(0.4, 0.47, 0.3), Vec3::new(0.95, 0.47, 0.3), yaw);
            f.bit("medbox", on(0.9, household::COUNTER, 0.25), yaw + 0.2);
            // Glass, and what's in it.
            let glass = [&kit.wares[2], &kit.wares[0], &kit.wares[4]].map(lm::plain);
            for i in 0..(3 + 3 * level) as usize {
                let (r, h) = (0.022 + 0.008 * (i % 3) as f32, 0.09 + 0.03 * (i % 4) as f32);
                f.turned(arr(on(-0.35 + 0.1 * i as f32, household::COUNTER, 0.16 + 0.08 * (i % 2) as f32)), &[(0.0, 0.0), (r, 0.0), (r, h * 0.6), (r * 0.4, h * 0.8), (r * 0.4, h), (0.0, h)], &glass[i % 3], None);
            }
            if level >= 2 {
                f.piece(Piece::MedCabinet, on(-1.0, 0.0, 0.3), yaw);
                f.j.put(on(1.55, 0.0, 0.0), yaw).chart(false);
            }
            if level >= 3 {
                f.pc.put(on(0.35, household::COUNTER, 0.32), yaw).computer(Rig::Counter(1.0), 3);
                f.bit("wall_lamp", on(0.4, 1.9, 0.0), yaw);
                f.b.slab(AT + on(-0.1, 1.62, 0.13), Vec3::new(1.0, 0.03, 0.24), yaw, white.0.clone(), 1.0, false);
            }
        }
        Spot::Kitchen if level > 0 => {
            let n = [0, 3, 4, 5][level as usize];
            f.j.put(on(0.0, 0.0, 0.0), yaw).kitchen(n, household::PAINTS[level as usize % 3], dice);
            f.solid(on(0.0, 0.45, 0.31), Vec3::new(0.3 * n as f32, 0.45, 0.31), yaw);
            if level >= 2 {
                f.piece(Piece::FarmPlot, Vec3::new(-5.6, 0.0, 1.0), 0.0);
                f.b.slab(AT + Vec3::new(-5.6, 2.2, 1.0), Vec3::new(1.5, 0.05, 0.4), 0.0, white.0.clone(), 1.0, false);
                for x in [-6.2f32, -5.0] {
                    f.bar([x, 2.2, 1.0], [x, H, 1.0], 0.012, &pipe);
                }
            }
            if level >= 3 {
                f.j.put(on(1.95, 0.0, 0.0), yaw).fridge(dice);
                f.solid(on(1.95, 0.8, 0.33), Vec3::new(0.32, 0.8, 0.33), yaw);
            }
        }
        Spot::Rest if level > 0 => {
            f.j.put(at, 0.0).rug(0, 2.4, 1.7, dice);
            match level {
                1 => {
                    f.piece(Piece::Bed, at + Vec3::new(0.0, 0.0, -0.4), FRAC_PI_2);
                }
                _ => {
                    f.prop("sofa", at + Vec3::new(0.0, 0.0, -1.0), 0.0);
                    f.prop("low_table", at + Vec3::new(0.0, 0.0, 0.25), 0.05);
                    f.j.put(at + Vec3::new(1.75, 0.0, 0.35), -2.0).armchair(dice);
                    f.solid(at + Vec3::new(1.75, 0.4, 0.35), Vec3::new(0.42, 0.4, 0.42), -2.0);
                }
            }
            if level >= 3 {
                f.piece(Piece::Radio, at + Vec3::new(-1.7, 0.0, -1.1), 0.3);
                f.j.put(at + Vec3::new(1.55, 0.0, -1.1), 0.0).lamp();
                f.lights.push((at + Vec3::new(1.55, 1.7, -0.9), 0.35, BULB));
            }
        }
        Spot::Workbench if level > 0 => {
            f.j.put(on(0.0, 0.0, 0.0), yaw).workbench(dice);
            f.solid(on(0.0, 0.45, 0.33), Vec3::new(0.9, 0.45, 0.33), yaw);
            if level >= 2 {
                f.prop("tool_chest", on(1.35, 0.0, 0.3), yaw);
                f.bit("toolbox", on(0.55, 0.88, 0.42), yaw + 0.3);
            }
            if level >= 3 {
                f.bit("wall_lamp", on(0.0, 2.05, 0.0), yaw);
                f.lights.push((on(0.0, 1.75, 0.45), 0.4, BULB));
                f.bit("gas", on(-0.95, 0.0, 0.85), yaw);
                f.bit("weapon_crate", on(0.1, 0.02, 1.35), yaw + 0.03);
                f.solid(on(0.1, 0.28, 1.35), Vec3::new(0.6, 0.28, 0.31), yaw);
            }
        }
        Spot::Intel if level > 0 => {
            f.prop("desk", on(0.0, 0.0, 0.42), yaw);
            let top = kit.props["desk"].size.y;
            f.j.put(on(0.0, 0.0, 0.0), yaw).map();
            f.j.put(on(0.0, 0.0, 1.15), yaw + PI + 0.3).office_chair(household::CHARCOAL);
            if level == 1 {
                f.j.put(on(0.0, 0.0, 0.42), yaw).desk_top(top, false, dice);
            } else {
                f.pc.put(on(0.0, top, 0.42), yaw).computer(Rig::Office(1.0), 11);
                f.j.put(on(-1.35, 0.0, 0.0), yaw).notices();
            }
            if level >= 3 {
                f.pc.put(on(1.25, 0.0, 0.45), yaw).computer(Rig::Rack, 5);
                f.solid(on(1.25, 0.95, 0.45), Vec3::new(0.3, 0.95, 0.4), yaw);
            }
        }
        Spot::Rack if level > 0 => {
            // (One against the next, over by the way through.)
            f.piece(Piece::GunRack, on(0.0, 0.0, 0.2), yaw);
            if level >= 2 {
                f.piece(Piece::AmmoLocker, on(0.0, 0.0, 0.85), yaw);
            }
        }
        Spot::Wall if level < 6 => {
            // How far you've got with it: a crack, then fewer and fewer bricks.
            let dark = lm::plain(&kit.dark_room);
            let brick = kit.bricks[0].clone();
            let mid = (TO_GYM.0 + TO_GYM.1) * 0.5;
            let hole = [(0.0, 0.0), (0.05, 1.5), (0.09, 1.7), (0.45, 0.6), (0.7, 1.1), (1.05, 1.9)][level as usize];
            if level == 0 {
                f.b.stain(AT + Vec3::new(mid, 1.1, -D + 0.02), Quat::IDENTITY, 1.5, 2.0, 1.5, 0.3, true);
            } else {
                f.bx([mid, 1.15, -D + 0.012], [1.25, 2.1, 0.014], &brick, false);
                f.bx([mid, 0.2 + hole.1 * 0.5, -D + 0.022], [hole.0, hole.1, 0.012], &dark, false);
            }
            if level >= 3 {
                for i in 0..(level as usize * 5) {
                    let (x, z) = (mid - 0.6 + 0.29 * (i % 5) as f32, -D + 0.25 + 0.16 * (i / 5) as f32);
                    f.b.board(Transform::from_translation(AT + Vec3::new(x, 0.035 + 0.06 * (i % 2) as f32, z)).with_rotation(Quat::from_rotation_y(i as f32 * 1.7)), Vec3::new(0.21, 0.065, 0.1), brick.0.clone(), brick.1);
                }
            }
            if level == 2 {
                for x in [-0.45f32, 0.45] {
                    f.bar([mid + x, 0.0, -D + 0.9], [mid + x, 2.0, -D + 0.05], 0.09, &wood);
                }
            }
        }
        Spot::Gym if level > 0 => {
            f.piece(Piece::WeightBench, at + Vec3::new(0.2, 0.0, -0.9), 0.0);
            f.piece(Piece::PunchBag, at + Vec3::new(2.0, 0.0, -1.2), 0.0);
            f.piece(Piece::PullUpBar, at + Vec3::new(1.9, 0.0, 1.5), FRAC_PI_2);
        }
        Spot::Library if level > 0 => {
            for x in [-0.95f32, 0.0, 0.95] {
                f.j.put(on(x, 0.0, 0.0), yaw).bookcase(household::WOOD, dice);
                f.solid(on(x, 1.0, 0.16), Vec3::new(0.46, 1.0, 0.17), yaw);
            }
        }
        Spot::Runner if level > 0 => {
            f.prop("stash", on(0.0, 0.0, 0.42), yaw);
            f.j.put(on(0.0, 0.35, 0.0), yaw).framed(1.35, (0.5, 0.36), 2, 0.03);
        }
        Spot::Cards => {
            // Racks of them, more as they fill, and somewhere to sit and watch it.
            if level > 0 {
                let racks = (look.cards as usize).div_ceil(9).max(1);
                for n in 0..racks {
                    let x = -1.6 + 0.66 * n as f32;
                    f.pc.put(on(x, 0.0, 0.6), yaw).computer(Rig::Rack, 20 + n as u64);
                    f.solid(on(x, 0.95, 0.6), Vec3::new(0.3, 0.95, 0.4), yaw);
                }
                f.bit("aircon", on(-0.3, 2.2, 0.02), yaw);
                if level >= 2 {
                    f.bx(arr(on(0.0, 2.55, 0.6)), [4.6, 0.3, 0.4], &sheet, false);
                }
                if level >= 3 {
                    for x in [-1.9f32, 1.9] {
                        f.bar(arr(on(x, 0.0, 0.2)), arr(on(x, 2.4, 0.2)), 0.07, &pipe);
                    }
                }
            }
        }
        Spot::Solar if level > 0 => {
            f.prop("utility", on(0.0, 0.0, 0.32), yaw);
            f.bar(arr(on(-0.2, 0.6, 0.1)), arr(on(-0.2, H, 0.1)), 0.05, &pipe);
        }
        Spot::Air if level > 0 => {
            for (y, x) in [(0.45f32, 0.0f32), (1.35, 0.0)] {
                f.b.slab(AT + on(x, y, 0.32), Vec3::new(0.8, 0.82, 0.62), yaw, sheet.0.clone(), sheet.1, true);
                for i in 0..7 {
                    f.b.slab(AT + on(x, y - 0.27 + 0.09 * i as f32, 0.635), Vec3::new(0.62, 0.02, 0.02), yaw, kit.pipe.clone(), 1.0, false);
                }
            }
            f.bar(arr(on(0.0, 1.8, 0.3)), arr(on(0.0, H, 0.3)), 0.2, &steel);
        }
        Spot::Still if level > 0 => {
            // A copper on a ring, the worm, and what it drips into.
            f.turned(arr(on(0.0, 0.0, 0.2)), &[(0.0, 0.0), (0.2, 0.0), (0.22, 0.05), (0.22, 0.3), (0.0, 0.31)], &lm::plain(&kit.plinth), Some((0.24, 0.9)));
            f.turned(arr(on(0.0, 0.31, 0.2)), &[(0.0, 0.0), (0.2, 0.01), (0.23, 0.12), (0.22, 0.36), (0.1, 0.5), (0.05, 0.56), (0.045, 0.72), (0.0, 0.73)], &brass, None);
            f.bar(arr(on(0.0, 1.0, 0.2)), arr(on(0.55, 0.92, 0.2)), 0.03, &brass);
            for i in 0..5 {
                f.turned(arr(on(0.62, 0.42 + 0.09 * i as f32, 0.2)), &[(0.11, 0.0), (0.125, 0.015), (0.11, 0.03), (0.095, 0.015), (0.11, 0.0)], &brass, None);
            }
            f.j.put(on(0.62, 0.0, 0.2), yaw).bucket();
        }
        Spot::Trophies if level > 0 => {
            let (wide, high) = [(0.0, 0.0), (0.9, 0.7), (1.2, 0.9), (1.5, 1.1)][level as usize];
            f.b.slab(AT + on(0.0, 1.55, 0.02), Vec3::new(wide, high, 0.03), yaw, kit.boards.clone(), 1.0, false);
            // The tags, in rows, each on its nail.
            let per = (wide / 0.1) as usize - 1;
            for n in 0..look.tags as usize {
                let (x, y) = (-wide * 0.5 + 0.1 * (n % per) as f32 + 0.1, 1.55 + high * 0.5 - 0.1 - 0.15 * (n / per) as f32);
                f.b.slab(AT + on(x, y, 0.042), Vec3::new(0.03, 0.05, 0.004), yaw, steel.0.clone(), 1.0, false);
                f.b.slab(AT + on(x, y + 0.045, 0.04), Vec3::new(0.004, 0.05, 0.004), yaw, brass.0.clone(), 1.0, false);
            }
            if level >= 3 {
                f.j.put(on(0.0, 0.0, 0.0), yaw).framed(2.4, (0.5, 0.4), 5, 0.0);
            }
        }
        Spot::Circle if level > 0 => {
            let stone = kit.stone[0].clone();
            for i in 0..11 {
                let a = i as f32 / 11.0 * std::f32::consts::TAU;
                let (x, z) = (at.x + a.cos() * 0.95, at.z + a.sin() * 0.95);
                f.b.board(Transform::from_translation(AT + Vec3::new(x, 0.09, z)).with_rotation(Quat::from_euler(EulerRot::YXZ, a * 1.9, 0.2, 0.12)), Vec3::new(0.26, 0.2 + 0.05 * (i % 3) as f32, 0.2), stone.0.clone(), stone.1);
                if i % 2 == 0 {
                    f.b.candle(AT + Vec3::new(at.x + a.cos() * 1.25, 0.0, at.z + a.sin() * 1.25), 0.03, 0.06 + 0.03 * (i % 4) as f32);
                }
            }
            f.b.out.candles.clear();
            f.lights.push((at + Vec3::Y * 0.6, 0.4, WARM));
            f.b.emblem(AT + Vec3::new(at.x, 1.6, BACK + 0.03), Quat::IDENTITY, 1.5);
            f.b.emblem(AT + Vec3::new(at.x, 0.008, at.z), Quat::from_rotation_x(-FRAC_PI_2), 1.2);
        }
        _ => {}
    }
    use rand::Rng;
    f.dice = StdRng::seed_from_u64(dice.random::<u64>() ^ s as u64);
}

/// Into it from the menu, or the page by itself if there's nothing to build it from yet.
pub fn walk_in(raids: &mut Raids) {
    (raids.walking, raids.looking, raids.at) = (true, None, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_is_where_it_went() {
        assert_eq!(ring(Vec2::ZERO).as_deref(), Some("Dead centre"));
        assert_eq!(ring(Vec2::new(0.0, 0.5)).as_deref(), Some("Head"));
        assert_eq!(ring(Vec2::new(0.1, 0.0)).as_deref(), Some("Chest, 10 cm out"));
        assert_eq!(ring(Vec2::new(0.4, 0.0)), None);
    }

    /// No two of them are used from the same place, and all of them are inside.
    #[test]
    fn the_stations_have_room() {
        for (i, a) in Spot::ALL.iter().enumerate() {
            let p = stand(*a).0;
            assert!(p.x.abs() <= W && p.z <= D && p.z >= BACK, "{a:?}");
            for b in &Spot::ALL[i + 1..] {
                assert!(p.distance(stand(*b).0) > 0.45, "{a:?} and {b:?}");
            }
        }
    }
}
