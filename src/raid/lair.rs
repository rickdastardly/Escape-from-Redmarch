//! The hideout as a place: a bunker you walk round, with every station standing where you put it and
//! looking like the level it's at. Press the key at one and its page comes up (hideout_page.rs).
//! There's a range down one side to try a gun on. Nothing fired there is used up.
//!
//! It isn't anywhere anybody could walk to: it hangs well above the country, with walls all round it
//! and its own light. Coordinates here are from the middle of its floor.

use super::{
    Raids,
    decor::{self, BACK, D, Decor, FLOORS, Got, H, LANE, Side, T, TO_CARDS, TO_GYM, W, What, stand},
    guild::{Where, Wing},
    hall::{self, Hall, Ink},
    hideout::*,
    pieces::{self, BULB, Fit, Shown, State, TUBE, WARM},
};
use crate::{
    Interact, Interactable, Looting, Notify, UiMode,
    building::{BuildAssets, Piece},
    campworks::{self, Works},
    gunfeel::Struck,
    guns::GunKit,
    items::{Inventory, ItemId, LootBox},
    landmarks::{self as lm, Finish},
    menu::{Menu, Screen},
    physics::Colliders,
    player::Player,
    sky::{DayClock, ExposureState},
    street::{Kit, Masonry},
    town,
    weapons::{Gunshot, HandKind},
};
use bevy::{light::LightProbe, prelude::*};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::hash::{Hash, Hasher};

/// The middle of the floor.
pub(super) const AT: Vec3 = Vec3::new(0.0, 700.0, 60.0);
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
    /// What's on show on something of yours.
    Show(u16),
    /// The door to the guild's hall.
    Hall,
    /// In there: the door to somebody's hideout, one of the things it's got, the shared stores, and
    /// a page about it all.
    Of(u8),
    Wing(Wing),
    Stores,
    Board(u8),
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
pub struct Up {
    /// Frames left of your eyes getting used to it at once: the light takes a couple to catch up.
    blink: u8,
    groups: HashMap<Key, Group>,
    /// Where you were standing, which way you faced, and what time it was.
    from: Option<(Vec3, f32, f32)>,
    /// Whose it is that's up.
    place: Where,
}

/// What's made all in one go: the place itself, or something in it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Key {
    Place,
    Piece(What),
    /// One of the doors in a guild's hall.
    Door(u8),
}

/// A piece of it, and what it was like when it was made.
pub struct Group {
    root: Entity,
    all: Vec<Entity>,
    of: u64,
    put: decor::Put,
}

impl Group {
    pub fn down(self, commands: &mut Commands, colliders: &mut Colliders) {
        for e in &self.all {
            colliders.remove_entity(*e);
        }
        commands.entity(self.root).despawn();
    }

    /// Held up: it follows where it's going to go, and there's nothing where it was to walk into.
    pub fn held(&self, commands: &mut Commands, colliders: &mut Colliders, put: decor::Put) {
        for e in &self.all {
            colliders.remove_entity(*e);
        }
        let on = |p: decor::Put| Transform::from_translation(AT + p.at()).with_rotation(Quat::from_rotation_y(p.yaw()));
        let (new, old) = (on(put), on(self.put));
        let rot = new.rotation * old.rotation.inverse();
        commands.entity(self.root).insert(Transform::from_translation(new.translation - rot * old.translation).with_rotation(rot));
    }
}

impl Up {
    pub fn piece(&self, w: What) -> Option<&Group> {
        self.groups.get(&Key::Piece(w))
    }

    /// Have it made again, wherever it is by now.
    pub fn again(&mut self, w: What) {
        if let Some(g) = self.groups.get_mut(&Key::Piece(w)) {
            g.of = !g.of;
        }
    }
}

/// Everything about a hideout that shows.
#[derive(Clone, PartialEq)]
pub struct Look {
    pub state: State,
    pub decor: Decor,
    /// How far on the whole place is, 0 (a hole in the ground) to 4.
    pub stage: u8,
    /// It's a guild's hall.
    pub hall: Option<Hall>,
    /// It's somebody else's: look, and don't touch.
    pub guest: bool,
}

impl Look {
    pub fn of(h: &Hideout, flag: Option<(u8, u8)>) -> Self {
        let got = Got::of(h);
        let (up, most) = Spot::ALL.iter().fold((0u32, 0u32), |a, s| (a.0 + got.level(*s) as u32, a.1 + s.steps().len() as u32));
        let share = up as f32 / most.max(1) as f32;
        let stage = [0.08, 0.24, 0.48, 0.76].iter().filter(|s| share >= **s).count() as u8;
        Look { state: State { got, power: h.powered(), cans: h.cans().0, tags: h.tags, flag }, decor: h.decor.clone(), stage, hall: None, guest: false }
    }

    fn level(&self, s: Spot) -> u8 {
        self.state.got.level(s)
    }

    /// What's to be up, and the ones that are only marked out.
    fn wanted(&self) -> Vec<What> {
        let got = &self.state.got;
        if self.hall.is_some() {
            let marked = Wing::ALL.iter().filter_map(|w| w.looks()).filter(|s| got.level(*s) == 0);
            return self.decor.all(got).into_iter().chain(marked.map(|s| What::Of(s, 0))).collect();
        }
        let marked = Spot::ALL.into_iter().filter(|s| got.level(*s) == 0 && !decor::parts(*s).is_empty() && !got.has(*s, 0)).filter(|s| !matches!(s, Spot::Gym | Spot::Circle) || got.level(Spot::Wall) >= 6);
        self.decor.all(got).into_iter().chain(marked.map(|s| What::Of(s, 0))).collect()
    }

    /// What one of them looks like, as a number that changes when it does.
    fn print(&self, k: Key) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        let st = &self.state;
        match k {
            Key::Place => {
                let on = [Spot::Vents, Spot::Security, Spot::Lighting, Spot::Range, Spot::Wall, Spot::Solar, Spot::Heating, Spot::Stash, Spot::Circle, Spot::Cards].map(|s| st.got.level(s));
                (on, st.power, self.stage, self.decor.style, st.flag).hash(&mut h);
                if let Some(hall) = &self.hall {
                    hall.name.hash(&mut h);
                }
                // (What's lying about is only where there's nothing standing.)
                if self.stage < 2 || on[2] < 2 {
                    for w in self.wanted() {
                        (w, self.decor.place(w).map(|p| (p.x, p.z, p.turn))).hash(&mut h);
                    }
                }
            }
            Key::Piece(What::Of(s, n)) => {
                (st.got.level(s), st.power).hash(&mut h);
                match (s, n) {
                    (Spot::Generator, 1) => st.cans.hash(&mut h),
                    (Spot::Trophies, _) => st.tags.hash(&mut h),
                    _ => {}
                }
            }
            Key::Door(n) => {
                if let Some(hall) = &self.hall {
                    (hall.doors.get(n as usize), (n as usize) < hall.room, st.flag).hash(&mut h);
                }
            }
            Key::Piece(What::Own(id)) => {
                st.power.hash(&mut h);
                if self.decor.things.iter().any(|t| t.id == id && t.what == decor::Own::Banner) {
                    st.flag.hash(&mut h);
                }
                if let Some(t) = self.decor.things.iter().find(|t| t.id == id) {
                    (t.what, t.look).hash(&mut h);
                    for (n, i) in &t.on {
                        (n, i.uid, i.id).hash(&mut h);
                    }
                }
            }
        }
        h.finish()
    }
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

/// Everything's standing where it should be.
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Built;

pub fn plugin(app: &mut App) {
    app.init_resource::<Up>().add_systems(
        Update,
        (tend.after(crate::menu::MenuSet).in_set(Built), (touched, for_nothing, moving, scored, shine, dress).run_if(|r: Res<Raids>| r.walking)).run_if(super::online),
    );
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tend(
    mut commands: Commands,
    (mut raids, mut up, mut menu, mut mode): (ResMut<Raids>, ResMut<Up>, ResMut<Menu>, ResMut<UiMode>),
    (kit, works): (Option<Res<Masonry>>, Option<Res<BuildAssets>>),
    (mut meshes, mut mats, mut colliders, server): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Colliders>, Res<AssetServer>),
    (mut images, ink): (ResMut<Assets<Image>>, Option<Res<Ink>>),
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
    // (Put out of the guild while you were standing in its hall.)
    if raids.circle.guild.is_none() && raids.place == Where::Hall {
        raids.place = Where::Home;
    }
    if !raids.walking {
        if let Some((at, yaw, t)) = up.from.take() {
            // (Going into a raid, where you are is up to that.)
            if !raids.inside {
                (tr.translation, p.yaw, clock.t, eye.snap, eye.thinned) = (at, yaw, t, true, 0.0);
                up.blink = 4;
                p.vel = Vec3::ZERO;
            }
            for (_, g) in up.groups.drain() {
                g.down(&mut commands, &mut colliders);
            }
        }
        (up.place, raids.place) = default();
        return;
    }
    let Some(ink) = ink else {
        if let Some(ink) = Ink::mix(&mut images, &mut mats) {
            commands.insert_resource(ink);
        }
        return;
    };
    let look = raids.look();
    // Through a door: all of one down, and all of the other up.
    let through = up.place != raids.place;
    if through {
        for (_, g) in up.groups.drain() {
            g.down(&mut commands, &mut colliders);
        }
    }
    let mut yard = Yard { kit: &kit.0, works: &works, ink: &ink, meshes: &mut meshes, mats: &mut mats, colliders: &mut colliders, server: &server };
    let doors = 0..if look.hall.is_some() { decor::DOORS.len() as u8 } else { 0 };
    let wanted: Vec<Key> = std::iter::once(Key::Place).chain(look.wanted().into_iter().map(Key::Piece)).chain(doors.map(Key::Door)).collect();
    let gone: Vec<Key> = up.groups.keys().filter(|k| !wanted.contains(k)).copied().collect();
    for k in gone {
        if let Some(g) = up.groups.remove(&k) {
            g.down(&mut commands, yard.colliders);
        }
    }
    for k in wanted {
        let put = stood(&look, k);
        let of = look.print(k);
        if up.groups.get(&k).is_some_and(|g| g.of == of && g.put == put) {
            continue;
        }
        if let Some(g) = up.groups.remove(&k) {
            g.down(&mut commands, yard.colliders);
        }
        let g = make(&mut commands, &mut yard, &look, k);
        up.groups.insert(k, g);
    }
    if up.from.is_none() || through {
        if up.from.is_none() {
            up.from = Some((tr.translation, p.yaw, clock.t));
        }
        let (at, yaw) = match (&look.hall, &up.place) {
            (Some(h), Where::Of(who)) => hall::doorstep(h, Some(who)),
            (Some(h), Where::Home) if through => hall::doorstep(h, Some(&raids.name)),
            (Some(h), _) => hall::doorstep(h, None),
            // (Out of the hall, it's that door you've come in by.)
            (None, Where::Hall) => (Vec3::new(decor::WAY.0 - 0.9, 0.05, decor::WAY.1), FRAC_PI_2),
            _ => (DOORSTEP, 0.0),
        };
        (tr.translation, p.yaw, p.pitch, p.vel) = (AT + at, yaw, 0.0, Vec3::ZERO);
        (eye.snap, up.blink) = (true, 4);
        up.place = raids.place.clone();
    }
    // (There's no weather in here.)
    eye.thinned = 0.9;
    clock.t = HOUR_IN_HERE;
    // Shutting the page puts you back where you were standing.
    if menu.screen == Screen::Online && raids.looking.is_none() && raids.at.is_none() && raids.doing_up.is_none() && raids.board.is_none() && raids.pals.is_none() && raids.page.is_none() && raids.choosing.is_none() && !raids.stand.up {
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
            Station::Hall | Station::Of(_) | Station::Wing(_) | Station::Stores | Station::Board(_) => {
                if let Some(page) = raids.through(*s) {
                    if page {
                        *mode = UiMode::Menu;
                        menu.go(Screen::Online);
                    }
                } else if super::look_in_stores(&mut commands, &raids, &mut looting, you.single().map_or(AT, |t| t.translation)) {
                    *mode = UiMode::Inventory;
                }
            }
            Station::Show(id) => {
                raids.said = None;
                raids.doing_up = Some(super::decor_page::Open::at(super::decor_page::Tab::Show(*id), 0));
                *mode = UiMode::Menu;
                menu.go(Screen::Online);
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

/// What it's all made with.
pub struct Yard<'a> {
    pub kit: &'a Kit,
    pub works: &'a BuildAssets,
    pub ink: &'a Ink,
    pub meshes: &'a mut Assets<Mesh>,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub colliders: &'a mut Colliders,
    pub server: &'a AssetServer,
}

/// Something of yours that's worn, on a dummy, until its shape has come.
#[derive(Component)]
struct OnDummy(ItemId);

/// Where one of them stands.
fn stood(look: &Look, k: Key) -> decor::Put {
    match k {
        Key::Place => default(),
        Key::Piece(w) => look.decor.place(w).unwrap_or_default(),
        Key::Door(n) => {
            let (x, z, turn) = decor::DOORS[n as usize % decor::DOORS.len()];
            decor::Put { turn, ..decor::Put::new(Vec3::new(x, 0.0, z), 0.0) }
        }
    }
}

/// Make something, where it goes.
fn make(commands: &mut Commands, y: &mut Yard, look: &Look, k: Key) -> Group {
    let put = stood(look, k);
    let mut f = Fit::new(y.kit, y.works, put, 1);
    (f.high, f.flag, f.ink) = (look.decor.plan().high, look.state.flag, Some(y.ink));
    let mut more = Vec::new();
    match k {
        Key::Door(n) => {
            if let Some(h) = &look.hall {
                hall::door(&mut f, n as usize, h);
                more.push(hall::at_door(commands, n as usize, h));
            }
        }
        Key::Place if look.hall.is_some() => {
            f.b.floor(crate::ground::Ground::Concrete);
            if let Some(h) = &look.hall {
                hall::place(&mut f, look, h);
                more = hall::around(commands, y, look, h);
            }
            puddles(&mut f, look, wet(y.mats));
        }
        Key::Place => {
            f.b.floor(crate::ground::Ground::Concrete);
            the_place(&mut f, look);
            hall::way_in(&mut f);
            puddles(&mut f, look, wet(y.mats));
            more = around(commands, y, look);
        }
        Key::Piece(What::Of(s, n)) => {
            let level = look.level(s);
            f.dice = StdRng::seed_from_u64((s as u64) << 8 | n as u64);
            if look.state.got.has(s, n) {
                if n == 0 {
                    pieces::setting(&mut f, s, level);
                }
                pieces::station(&mut f, s, n, level, &look.state);
            } else {
                pieces::unbuilt(&mut f, s);
            }
            if !look.guest {
                more.push(use_of(commands, look, s, n, put));
            }
        }
        Key::Piece(What::Own(id)) => {
            if let Some(t) = look.decor.things.iter().find(|t| t.id == id) {
                f.dice = StdRng::seed_from_u64(9000 + id as u64);
                pieces::own(&mut f, t, look.state.power);
                if t.what.is().shows.is_some() && !look.guest {
                    more.push(shown_on(commands, t));
                }
            }
        }
    }
    f.done();
    put_down(commands, y, f, more, look.print(k), put)
}

fn wet(mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: Color::srgb(0.035, 0.036, 0.036), perceptual_roughness: 0.08, reflectance: 0.55, alpha_mode: AlphaMode::Blend, ..default() })
}

/// Something that isn't there yet, to be carried about.
pub fn in_hand(commands: &mut Commands, y: &mut Yard, t: &decor::Thing, look: &Look) -> Group {
    let mut f = Fit::new(y.kit, y.works, t.put, 1);
    (f.high, f.flag, f.ink) = (look.decor.plan().high, look.state.flag, Some(y.ink));
    f.dice = StdRng::seed_from_u64(9000 + t.id as u64);
    pieces::own(&mut f, t, look.state.power);
    f.done();
    put_down(commands, y, f, Vec::new(), 0, t.put)
}

fn put_down(commands: &mut Commands, y: &mut Yard, f: Fit, more: Vec<Entity>, of: u64, put: decor::Put) -> Group {
    let world = Transform::from_translation(f.o.origin).with_rotation(f.o.rot);
    let mut all = f.b.out.raise(commands, y.meshes, y.colliders, y.kit, None, &|_, _, _, _| None);
    // Nothing in here's for searching: what there is to use says so itself.
    for e in &all {
        commands.entity(*e).remove::<(Interactable, LootBox)>();
    }
    for (mesh, at, mat) in f.painted {
        all.push(commands.spawn((Name::new("Hideout piece"), Mesh3d(y.meshes.add(mesh)), MeshMaterial3d(mat), at)).id());
    }
    for (at, k, color) in f.lights {
        let light = PointLight { color, intensity: 0.0, range: 11.0, radius: 0.06, shadow_maps_enabled: false, ..default() };
        all.push(commands.spawn((Name::new("Hideout light"), Bulb(k), light, world * Transform::from_translation(at))).id());
    }
    for (at, what) in f.shown {
        let at = world * at;
        all.push(match what {
            Shown::Gun(gun, mods) => {
                let (path, within) = match crate::arsenal::model(HandKind::from_item(gun)) {
                    Some(m) => (m.path, Transform::default()),
                    None => (crate::guns::AK_KIT, Transform::from_translation(crate::guns::AK_GRIP_OFFSET)),
                };
                let scene = y.server.load(GltfAssetLabel::Scene(0).from_asset(path));
                commands.spawn((Name::new("Gun on show"), at, Visibility::default())).with_children(|g| _ = g.spawn((GunKit::new(gun, &mods), WorldAssetRoot(scene), within))).id()
            }
            // (drops.rs gives it its shape.)
            Shown::Thing(i) => commands.spawn((Name::new("On show"), at, Visibility::default(), crate::drops::Loose, LootBox::open("On show", i.id.def().w, i.id.def().h, vec![i]))).id(),
            Shown::Worn(id) => commands.spawn((Name::new("On the dummy"), at, Visibility::default(), OnDummy(id))).id(),
        });
    }
    all.extend(more);
    let root = commands.spawn((Name::new("Part of the hideout"), Transform::default(), Visibility::default())).add_children(&all).id();
    Group { root, all, of, put }
}

/// Up along +X and out in front along +Y, in centimetres, is how everything that's worn is made.
fn dress(mut commands: Commands, todo: Query<(Entity, &OnDummy)>, a: Option<Res<crate::ai::ScavAssets>>, server: Res<AssetServer>, gltfs: Res<Assets<Gltf>>, meshes: Res<Assets<bevy::gltf::GltfMesh>>) {
    if todo.is_empty() {
        return;
    }
    let Some(g) = a.as_ref().and_then(|a| a.worn(&gltfs)) else { return };
    let faces = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::Z, Vec3::X));
    for (e, OnDummy(id)) in &todo {
        let y = if decor::worn(*id) == 2 { HEAD } else { CHEST };
        commands.entity(e).remove::<OnDummy>().with_children(|c| {
            for (mesh, mat) in crate::ai::worn_parts(*id, g, &meshes, &server) {
                c.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform { translation: Vec3::Y * y, rotation: faces, scale: Vec3::splat(0.01) }));
            }
        });
    }
}

/// How high a dummy's head and chest are, where somebody's would turn.
const HEAD: f32 = 1.62;
const CHEST: f32 = 1.27;

/// Somewhere to put your hand on a piece of a station, to use it.
fn use_of(commands: &mut Commands, look: &Look, s: Spot, n: u8, put: decor::Put) -> Entity {
    let l = look.level(s);
    let there = look.state.got.has(s, n);
    let takes = decor::takes(s, n, l.max(1));
    let b = takes.first().copied().unwrap_or(decor::B(-30, 30, 0, 100, 0, 30));
    let cm = |v: i16| v as f32 * 0.01;
    let (up, wide) = (((cm(b.2) + cm(b.3).min(2.0)) * 0.5).clamp(0.3, 1.6), (cm(b.1) - cm(b.0)) * 0.5);
    let mid = put.to((cm(b.0) + cm(b.1)) * 0.5, (cm(b.4) + cm(b.5)) * 0.5 + 0.12);
    let radius = wide.clamp(0.4, 0.75);
    let at = Vec3::new(mid.x, up + cm(put.y) - radius * 0.6, mid.y);
    let wing = look.hall.as_ref().and_then(|_| Wing::ALL.into_iter().find(|w| w.looks() == Some(s)));
    let (what, label) = match s {
        _ if wing.is_some_and(|w| w != Wing::Stores || !there) => {
            let w = wing.unwrap_or(Wing::Mess);
            (Station::Wing(w), if there { format!("{}, level {l}", w.name()) } else { format!("{} (not built)", w.name()) })
        }
        Spot::Stash if wing.is_some() => (Station::Stores, "Open the guild's stores".into()),
        Spot::Stash => (Station::Shelves, "Open your stash".into()),
        _ if !there => (Station::Page(s), format!("{} (not built)", s.name())),
        _ => (Station::Page(s), format!("{}, level {l}", s.name())),
    };
    station(commands, at, what, label, radius)
}

/// And on something that things go on show on.
fn shown_on(commands: &mut Commands, t: &decor::Thing) -> Entity {
    let takes = t.what.is().takes();
    let b = takes[0];
    let mid = t.put.to(0.0, (b.4 + b.5) as f32 * 0.005 + 0.1);
    let up = ((b.2 + b.3) as f32 * 0.5 + t.put.y as f32) * 0.01;
    let radius = ((b.1 - b.0) as f32 * 0.004).clamp(0.3, 0.6);
    station(commands, Vec3::new(mid.x, up - radius * 0.6, mid.y), Station::Show(t.id), t.what.is().name.into(), radius)
}

/// Whatever else there is to the place: its light, what there is to use on its walls, and the
/// targets in the range.
fn around(commands: &mut Commands, y: &mut Yard, look: &Look) -> Vec<Entity> {
    let mut all = Vec::new();
    // What comes off the walls: more of it the better it's lit.
    let lit = lit(look);
    for (n, (c, half)) in rooms(look).into_iter().enumerate() {
        // (Coloured light doesn't come off a white wall.)
        let dim = if n < 3 && look.decor.style[room_of(n)][Side::Light as usize] >= 4 { 0.35 } else { 1.0 };
        all.push(
            commands
                .spawn((
                    Name::new("Room light"),
                    LightProbe { falloff: Vec3::splat(0.04) },
                    EnvironmentMapLight { diffuse_map: y.kit.indoor.clone(), specular_map: y.kit.indoor.clone(), intensity: dim * [2.0, 3.0, 6.0, 8.0][lit as usize], ..default() },
                    Transform::from_translation(AT + c).with_scale(half * 2.0 + Vec3::splat(0.2)),
                ))
                .id(),
        );
    }
    let walls = [Spot::Stash, Spot::Security, Spot::Lighting, Spot::Vents, Spot::Wall, Spot::Range, Spot::Solar];
    for s in walls.into_iter().filter(|_| !look.guest) {
        let (at, yaw) = stand(s);
        let label = match look.level(s) {
            0 if s != Spot::Stash => format!("{} (not built)", s.name()),
            l => format!("{}, level {l}", s.name()),
        };
        all.push(station(commands, at + Quat::from_rotation_y(yaw) * Vec3::Z * 0.3, Station::Page(s), label, if s == Spot::Solar { 0.6 } else { 0.32 }));
    }
    all.push(station(commands, Vec3::new(-0.1, 1.1, D - 0.1), Station::Door, "Leave".into(), 0.45));
    let way = if look.state.flag.is_some() { "To the guild's hall" } else { "To a guild's hall (you're not in one)" };
    all.push(station(commands, Vec3::new(decor::WAY.0 - 0.12, 0.9, decor::WAY.1), Station::Hall, way.into(), 0.45));
    let sheet = |mats: &mut Assets<StandardMaterial>, c: [f32; 3]| mats.add(StandardMaterial { base_color: Color::srgb_from_array(c), perceptual_roughness: 0.95, reflectance: 0.15, ..default() });
    let range = look.level(Spot::Range);
    if range >= 2 {
        let (paper, black) = (sheet(y.mats, [0.80, 0.77, 0.68]), sheet(y.mats, [0.05, 0.05, 0.05]));
        let (body, head, dot) = (y.meshes.add(Cuboid::new(0.02, 0.72, 0.46)), y.meshes.add(Cuboid::new(0.02, 0.26, 0.2)), y.meshes.add(Cylinder::new(0.045, 0.006)));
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

pub(super) fn station(commands: &mut Commands, at: Vec3, s: Station, label: String, radius: f32) -> Entity {
    commands.spawn((Name::new("Station"), s, Interactable { kind: Interact::Station, label, radius }, Transform::from_translation(AT + at))).id()
}

/// How well lit it is: 0 is a glow from somewhere, 3 is like a shop.
fn lit(look: &Look) -> u8 {
    let l = look.level(Spot::Lighting);
    if look.state.power { l } else { l.min(1) }
}

/// Which of `decor::ROOMS` the nth of `rooms` is.
fn room_of(n: usize) -> usize {
    n.min(2)
}

/// Each room: its middle, and half its size.
fn rooms(look: &Look) -> Vec<(Vec3, Vec3)> {
    let mut all: Vec<_> = FLOORS[..if look.level(Spot::Wall) >= 6 { 3 } else { 2 }].iter().map(|f| (Vec3::new((f.0 + f.1) * 0.5, H * 0.5, (f.2 + f.3) * 0.5), Vec3::new((f.1 - f.0) * 0.5, H * 0.5, (f.3 - f.2) * 0.5))).collect();
    let long = LONG[look.level(Spot::Range) as usize];
    if long > 0.0 {
        all.push((Vec3::new(W + long * 0.5, 1.3, (LANE.0 + LANE.1) * 0.5), Vec3::new(long * 0.5, 1.3, (LANE.1 - LANE.0) * 0.5)));
    }
    all
}

/// What a room's done in: walls, lower walls, floor and ceiling. The first of each is however far on
/// the place is.
pub(super) fn walls(kit: &Kit, nth: u8, stage: u8) -> Finish {
    let r = |n: usize| kit.renders[n % kit.renders.len()].clone();
    match nth {
        0 => r([2, 8, 1, 1, 0][stage.min(4) as usize]),
        1 => r(0),
        2 => r(1),
        3 => r(2),
        4 => r(3),
        5 => r(6),
        6 => r(7),
        7 => r(9),
        8 => r(11),
        9 => kit.bricks[0].clone(),
        10 => kit.stone[1 % kit.stone.len()].clone(),
        11 => kit.cladding[2 % kit.cladding.len()].clone(),
        12..=14 => (kit.papers[(nth - 12) as usize % kit.papers.len()].clone(), 1.0),
        _ => kit.sheets[0].clone(),
    }
}

pub(super) fn lower(kit: &Kit, nth: u8, stage: u8) -> Option<Finish> {
    let steel = |n: usize| Some((kit.steel[n % kit.steel.len()].clone(), 1.0));
    match nth {
        0 => [None, None, Some((kit.paint[3].clone(), 2.5)), Some((kit.paint[1].clone(), 2.5)), Some((kit.paint[1].clone(), 2.5))][stage.min(4) as usize].clone(),
        1 => None,
        2 => steel(0),
        3 => steel(1),
        4 => steel(2),
        5 => Some((kit.trim.clone(), 1.0)),
        6 => steel(3),
        7 => Some((kit.boards.clone(), 1.0)),
        _ => Some(kit.sheets[0].clone()),
    }
}

pub(super) fn floor(kit: &Kit, nth: u8, stage: u8) -> Finish {
    match nth {
        0 => match stage {
            0 => kit.yard.clone(),
            1 => (kit.concrete.clone(), 3.0),
            2 | 3 => kit.floors[3].clone(),
            _ => kit.floors[0].clone(),
        },
        1 => kit.floors[3].clone(),
        2 => kit.floors[0].clone(),
        3 => kit.floors[1].clone(),
        4 => kit.floors[4].clone(),
        5 => kit.floors[2].clone(),
        6 => kit.floors[5].clone(),
        7 => (kit.planks.clone(), 2.0),
        _ => kit.sheets[0].clone(),
    }
}

pub(super) fn ceiling(kit: &Kit, nth: u8, stage: u8) -> Finish {
    let r = |n: usize| kit.renders[n % kit.renders.len()].clone();
    match nth {
        0 => r([5, 5, 5, 1, 11][stage.min(4) as usize]),
        1 => r(5),
        2 => r(11),
        3 => (kit.ceiling.clone(), 2.0),
        4 => kit.sheets[0].clone(),
        _ => kit.cladding[2 % kit.cladding.len()].clone(),
    }
}

/// What colour a room's bulbs are, if you've picked one.
pub(super) fn bulbs(nth: u8) -> Option<Color> {
    Some(match nth {
        1 => BULB,
        2 => TUBE,
        3 => Color::srgb(1.0, 0.62, 0.25),
        4 => Color::srgb(1.0, 0.10, 0.06),
        5 => Color::srgb(0.25, 1.0, 0.35),
        6 => Color::srgb(0.25, 0.45, 1.0),
        _ => return None,
    })
}

/// The place itself, and whatever's part of its walls.
fn the_place(f: &mut Fit, look: &Look) {
    shell(f, look);
    wear(f, look);
    for s in [Spot::Vents, Spot::Security, Spot::Heating, Spot::Wall, Spot::Solar, Spot::Cards, Spot::Circle] {
        fixed(f, s, look);
    }
    lighting(f, look);
}

/// What a room's been done in, over whatever it's made of. The holes in its walls are for each side
/// (back, front, left, right): from and to, and how high.
pub(super) fn room(f: &mut Fit, style: &decor::Style, stage: u8, r: (f32, f32, f32, f32), high: f32, holes: [(&[(f32, f32)], f32); 4]) {
    const SKIN: f32 = 0.012;
    let kit = f.kit();
    let (x0, x1, z0, z1) = r;
    let (cx, cz, wide, long) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5, x1 - x0, z1 - z0);
    let skin = walls(kit, style[Side::Walls as usize], stage);
    let low = lower(kit, style[Side::Lower as usize], stage);
    f.bx([cx, -SKIN * 0.5, cz], [wide, SKIN, long], &floor(kit, style[Side::Floor as usize], stage), false);
    f.bx([cx, high + SKIN * 0.5, cz], [wide, SKIN, long], &ceiling(kit, style[Side::Ceiling as usize], stage), false);
    // Each wall: which way it runs, where it is, which way it faces, and the holes in it.
    for ((runs_x, at, out, from, to), (holes, top)) in [(true, z0, 1.0f32, x0, x1), (true, z1, -1.0, x0, x1), (false, x0, 1.0, z0, z1), (false, x1, -1.0, z0, z1)].into_iter().zip(holes) {
        let m = (from + to) * 0.5;
        let layer = |f: &mut Fit, y0: f32, y1: f32, off: f32, thick: f32, mat: &Finish| {
            let cut: Vec<_> = holes.iter().filter(|_| y0 < top).map(|(a, b)| ((a + b) * 0.5 - m, b - a, 0.0, (top - y0).min(y1 - y0))).collect();
            let at = at + out * (off + thick * 0.5);
            if runs_x {
                lm::wall(&mut f.b, &f.o, [m, y0, at], (to - from, y1 - y0, thick), &cut, mat, false);
            } else {
                lm::wall_z(&mut f.b, &f.o, [at, y0, m], (to - from, y1 - y0, thick), &cut, mat, false);
            }
        };
        layer(f, 0.0, high, 0.0, 0.004, &skin);
        // Paint to shoulder height, chipped at the bottom where things get kicked.
        if let Some(low) = &low {
            layer(f, 0.0, 1.2, 0.004, 0.003, low);
        }
        let trim: Finish = (kit.skirting.clone(), 1.0);
        if stage >= 2 {
            layer(f, 0.0, 0.1, 0.004, 0.012, &trim);
        }
        // A rail along the top of the paint, and at the last a cornice.
        if stage >= 3 && low.is_some() {
            layer(f, 1.19, 1.225, 0.004, 0.014, &trim);
        }
        if stage >= 4 {
            layer(f, high - 0.07, high, 0.004, 0.03, &(kit.trim.clone(), 1.0));
        }
    }
}

/// Floor, walls and ceiling, with a way through to whatever's been opened up.
fn shell(f: &mut Fit, look: &Look) {
    let kit = f.kit();
    let stage = look.stage;
    // (Under whatever they've been done with.)
    let bare: Finish = kit.renders[1 % kit.renders.len()].clone();
    let under: Finish = (kit.concrete.clone(), 3.0);
    let (t2, mid) = (T * 0.5, (BACK - D) * 0.5);
    let range = look.level(Spot::Range);
    let gym = look.level(Spot::Wall) >= 6;
    // The floor and the ceiling go right across, whatever's walled off.
    let deep = D - BACK;
    const SKIN: f32 = 0.012;
    f.bx([0.0, -0.2 - SKIN, (D + BACK) * 0.5], [W * 2.0 + 1.0, 0.4, deep + 1.0], &under, true);
    f.bx([0.0, H + 0.2 + SKIN, (D + BACK) * 0.5], [W * 2.0 + 1.0, 0.4, deep + 1.0], &bare, true);
    let along = |f: &mut Fit, x0: f32, x1: f32, z: f32, holes: &[(f32, f32)]| {
        let mid = (x0 + x1) * 0.5;
        let holes: Vec<_> = holes.iter().map(|(a, b)| ((a + b) * 0.5 - mid, b - a, 0.0, 2.2)).collect();
        lm::wall(&mut f.b, &f.o, [mid, 0.0, z], (x1 - x0, H, T), &holes, &bare, true);
    };
    let across = |f: &mut Fit, z0: f32, z1: f32, x: f32, holes: &[(f32, f32)]| {
        let mid = (z0 + z1) * 0.5;
        let holes: Vec<_> = holes.iter().map(|(a, b)| ((a + b) * 0.5 - mid, b - a, 0.0, 2.4)).collect();
        lm::wall_z(&mut f.b, &f.o, [x, 0.0, mid], (z1 - z0, H, T), &holes, &bare, true);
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
    // What each room's been done in, over that.
    let none: &[(f32, f32)] = &[];
    for (n, r) in FLOORS.iter().enumerate() {
        if n == 2 && !gym {
            continue;
        }
        let lane = if range > 0 { &[LANE][..] } else { none };
        let holes = match n {
            0 => [(&through[..], 2.2), (none, 0.0), (none, 0.0), (lane, 2.4)],
            1 => [(none, 0.0), (&[TO_CARDS][..], 2.2), (none, 0.0), (none, 0.0)],
            _ => [(none, 0.0), (&[TO_GYM][..], 2.2), (none, 0.0), (none, 0.0)],
        };
        room(f, &look.decor.style[n], stage, *r, H, holes);
    }
    // Beams, so that it isn't a box.
    let over = ceiling(kit, 1, stage);
    for x in [-6.0f32, 0.0, 6.0] {
        f.bx([x, H - 0.13, 0.0], [0.3, 0.26, D * 2.0], &over, false);
        f.bx([x, H - 0.13, mid], [0.3, 0.26, -D - BACK - T], &over, false);
        // (Boxed in and picked out in white, once somebody's that proud of it.)
        if stage >= 4 {
            f.bx([x, H - 0.135, 0.0], [0.34, 0.03, D * 2.0], &(kit.trim.clone(), 1.0), false);
        }
    }
    if range > 0 {
        let floor: Finish = kit.floors[3].clone();
        let long = LONG[range as usize];
        let (x, z, w) = (W + T + long * 0.5, (LANE.0 + LANE.1) * 0.5, LANE.1 - LANE.0);
        f.bx([x, -0.2, z], [long, 0.4, w + T * 2.0], &floor, true);
        f.bx([x, 2.8, z], [long, 0.4, w + T * 2.0], &over, true);
        for s in [-1.0f32, 1.0] {
            f.bx([x, 1.3, z + s * (w * 0.5 + t2)], [long, 2.7, T], &bare, true);
        }
        f.bx([W + T + long + t2, 1.3, z], [T, 2.7, w], &bare, true);
        f.bx([W + t2, -0.006, z], [T, 0.012, w], &floor, false);
        let o = town::Spot { rot: Quat::from_rotation_y(FRAC_PI_2), origin: AT + Vec3::new(W + 1.0, 0.0, z), yaw: FRAC_PI_2 };
        let (mut one, mut two) = (StdRng::seed_from_u64(9), StdRng::seed_from_u64(9));
        campworks::build(&mut f.b, &o, Works::Range { len: long - 1.4 }, &mut one, &mut two);
    }
    // The edges of the ways through, made good.
    let wood = lm::plain(if stage >= 4 { &kit.trim } else { &kit.boards });
    for (a, b) in if gym { &[TO_GYM, TO_CARDS][..] } else { &[TO_CARDS][..] } {
        f.bx([(a + b) * 0.5, -0.006, -D - t2], [b - a, 0.012, T], &under, false);
        for x in [a + 0.05, b - 0.05] {
            f.bx([x, 1.1, -D - t2], [0.1, 2.2, T + 0.06], &wood, false);
        }
        f.bx([(a + b) * 0.5, 2.15, -D - t2], [b - a, 0.1, T + 0.06], &wood, false);
    }
}

/// What nobody's seen to yet: damp until there's air, puddles until there's heat, and what's come
/// down until enough's been put up. There's less of it with everything you build, and then there's
/// somebody halfway through the work, and then there isn't any.
/// A damp patch that dies away to either side, like a real one, instead of stopping.
pub(super) fn soaked(dice: &mut StdRng, wide: f32, tall: f32, u0: f32) -> Mesh {
    const N: usize = 14;
    let (mut at, mut uv, mut tint, mut sides) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut drift = 0.0f32;
    for i in 0..=N {
        let x = i as f32 / N as f32;
        drift = (drift + dice.random_range(-0.16..0.16f32)).clamp(-0.3, 0.3);
        let edge = (x.min(1.0 - x) * 3.2 + drift * 0.5).clamp(0.0, 1.0) * if i == 0 || i == N { 0.0 } else { 1.0 };
        for y in [0.0, 1.0f32] {
            at.push([(x - 0.5) * wide, (0.5 - y) * tall, 0.0]);
            uv.push([u0 + x * wide / 2.0, y]);
            tint.push([1.0, 1.0, 1.0, edge * edge * (3.0 - 2.0 * edge)]);
        }
        if i < N {
            let a = i as u32 * 2;
            sides.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    film(at, uv, tint, sides)
}

/// Something flat, seen from +Z, with how much of it there is at each corner.
fn film(at: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, tint: Vec<[f32; 4]>, sides: Vec<u32>) -> Mesh {
    let n = at.len();
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tint)
        .with_inserted_indices(bevy::mesh::Indices::U32(sides))
}

/// What's under the drips, until there's a stove to dry the place out.
fn puddles(f: &mut Fit, look: &Look, wet: Handle<StandardMaterial>) {
    let mut dice = StdRng::seed_from_u64(0xd817);
    let (many, wide, deep) = if look.hall.is_some() { ([13usize, 5, 1, 0, 0][look.stage.min(4) as usize], decor::HALL_W, decor::HALL_D) } else { ([9usize, 4, 1, 0][look.level(Spot::Heating).min(3) as usize], W, D) };
    for _ in 0..many {
        const N: usize = 26;
        let p = Vec3::new(dice.random_range(-wide + 1.0..wide - 1.0), 0.005, dice.random_range(-deep + 1.2..deep - 1.2));
        let r = dice.random_range(0.3..0.85f32);
        let (a, b, c) = (dice.random_range(0.0..6.0f32), dice.random_range(0.0..6.0f32), dice.random_range(0.0..6.0f32));
        let (mut at, mut tint, mut sides) = (vec![[0.0f32; 3]], vec![[1.0f32, 1.0, 1.0, 0.78]], Vec::new());
        for ring in 0..2u32 {
            for i in 0..N {
                let t = i as f32 / N as f32 * std::f32::consts::TAU;
                let r = r * (1.0 + 0.24 * (2.0 * t + a).sin() + 0.13 * (3.0 * t + b).sin() + 0.07 * (7.0 * t + c).sin()) * if ring == 0 { 0.8 } else { 1.0 };
                at.push([r * 1.3 * t.cos(), r * t.sin(), 0.0]);
                tint.push([1.0, 1.0, 1.0, if ring == 0 { 0.78 } else { 0.0 }]);
                let (n, on) = (N as u32, (i as u32 + 1) % N as u32);
                if ring == 0 {
                    sides.extend([0, 1 + i as u32, 1 + on]);
                } else {
                    let (i, on) = (1 + i as u32, 1 + on);
                    sides.extend([i, i + n, on, on, i + n, on + n]);
                }
            }
        }
        let n = at.len();
        let turn = Quat::from_rotation_y(a) * Quat::from_rotation_x(-FRAC_PI_2);
        f.painted.push((film(at, vec![[0.0; 2]; n], tint, sides), Transform::from_translation(AT + p).with_rotation(turn), wet.clone()));
    }
}

fn wear(f: &mut Fit, look: &Look) {
    let kit = f.kit();
    let mut dice = StdRng::seed_from_u64(0xbeef);
    let (vents, stage) = (look.level(Spot::Vents), look.stage);
    let up = |s: Spot| look.level(s) as usize;
    let built: usize = Spot::ALL.iter().map(|s| up(*s)).sum();
    // Damp, down from the top, and mould, up from the bottom. Paint hides it no better than you'd think.
    let damp = [34usize, 20, 8, 0][vents.min(3) as usize];
    for i in 0..damp {
        let (x, out) = (dice.random_range(-W + 1.0..W - 1.0), if i % 2 == 0 { 1.0f32 } else { -1.0 });
        let (wide, tall) = (dice.random_range(0.8..2.4), dice.random_range(0.7..2.2));
        let u0 = dice.random_range(0.0..1.0);
        let from_top = i % 3 != 2;
        let y = if from_top { H - tall * 0.5 } else { tall * 0.5 };
        let through = |x: f32| (x > TO_GYM.0 - 0.6 && x < TO_GYM.1 + 0.6) || (x > TO_CARDS.0 - 0.6 && x < TO_CARDS.1 + 0.6);
        let (p, rot) = if i % 5 == 4 {
            let z = dice.random_range(-D + 1.0..1.0);
            (Vec3::new(out * (W - 0.009), y, z), Quat::from_rotation_y(-out * FRAC_PI_2))
        } else {
            if out > 0.0 && through(x) {
                continue;
            }
            (Vec3::new(x, y, -out * (D - 0.009)), Quat::from_rotation_y(if out > 0.0 { 0.0 } else { PI }))
        };
        let mat = if from_top { kit.streaks.clone() } else { kit.grime.clone() };
        f.painted.push((soaked(&mut dice, wide * 1.3, tall, u0), Transform::from_translation(AT + p).with_rotation(rot), mat));
    }
    // What's come down, along the walls and in the corners, and never where something's standing.
    let free = |p: Vec3, r: i16| look.decor.fits(&look.state.got, decor::Goes::Down, &[decor::B(-r, r, 0, 40, -r, r)], decor::Put::new(p, 0.0), None).is_ok();
    let heaps = 14usize.saturating_sub(built * 14 / 26);
    let mut placed = 0;
    for _ in 0..200 {
        if placed >= heaps {
            break;
        }
        let edge = dice.random_range(0.35..0.8);
        let p = match dice.random_range(0..4) {
            0 => Vec3::new(dice.random_range(-W + 0.5..W - 0.5), 0.0, -D + edge),
            1 => Vec3::new(dice.random_range(-W + 0.5..W - 0.5), 0.0, D - edge),
            2 => Vec3::new(-W + edge, 0.0, dice.random_range(-D + 0.5..D - 0.5)),
            _ => Vec3::new(dice.random_range(-7.0..7.0), 0.0, dice.random_range(-2.6..2.6)),
        };
        if !free(p, 38) {
            continue;
        }
        placed += 1;
        let a = dice.random_range(0.0..6.0);
        match placed % 5 {
            0 => f.bit("trash_bag", p, a),
            1 | 3 => pieces::rubble(f, p, 0.5, 22),
            2 => {
                // Boards off the ceiling.
                let wood = lm::plain(&kit.boards);
                for i in 0..4 {
                    f.tilted([p.x + 0.05 * i as f32, 0.03 + 0.035 * i as f32, p.z + 0.04 * i as f32], Quat::from_rotation_y(a + 0.5 * i as f32), [1.1 - 0.15 * i as f32, 0.025, 0.13], &wood);
                }
                pieces::rubble(f, p, 0.4, 8);
            }
            _ => {
                f.bit("tyre", p, a);
                f.bit("rusty_can", p + Vec3::new(0.3, 0.0, 0.1), a);
            }
        }
    }
    // Then there's the work half done: ladders, bags of cement, tins of paint.
    if stage == 1 || stage == 2 {
        let mut jobs = 0;
        for _ in 0..80 {
            let p = Vec3::new(dice.random_range(-8.0..8.0), 0.0, dice.random_range(-3.2..3.2));
            if jobs >= 3 || !free(p, 55) {
                continue;
            }
            let sack = (kit.sacking.clone(), 0.5);
            let a = dice.random_range(0.0..3.0f32);
            match jobs {
                0 => {
                    f.prop("stepladder", p, a);
                    f.j.put(p + Vec3::new(0.45, 0.0, 0.2), a).bucket();
                }
                1 => {
                    for i in 0..5 {
                        f.tilted([p.x + 0.02 * i as f32, 0.07 + 0.12 * i as f32, p.z], Quat::from_rotation_y(a + 0.08 * (i % 2) as f32), [0.62, 0.115, 0.4], &sack);
                    }
                    f.solid(p + Vec3::Y * 0.3, Vec3::new(0.3, 0.3, 0.2), a);
                }
                _ => {
                    let wood = lm::plain(&kit.boards);
                    for i in 0..6 {
                        f.tilted([p.x, 0.02 + 0.03 * i as f32, p.z], Quat::from_rotation_y(a + 0.03 * i as f32), [1.0, 0.026, 0.2 + 0.1 * (i % 2) as f32], &wood);
                    }
                }
            }
            jobs += 1;
        }
    }
    // Wires: hanging out of the ceiling to begin with, then clipped along it, then in a tray.
    let black = lm::plain(&kit.pipe);
    if stage <= 1 {
        for (x, z, drop) in [(-7.4f32, -1.8f32, 0.9f32), (-1.7, 1.4, 0.6), (3.7, -2.2, 1.1), (8.3, 1.1, 0.5), (4.1, -7.4, 0.8)] {
            f.bar([x, H, z], [x + 0.05, H - drop, z + 0.03], 0.014, &black);
            f.bar([x + 0.05, H - drop, z + 0.03], [x + 0.13, H - drop - 0.1, z - 0.02], 0.012, &black);
        }
    } else if up(Spot::Generator) > 0 {
        let z = -D + 0.1;
        for i in 0..(stage as usize + 1) {
            f.bar([-W + 0.2, H - 0.32 - 0.03 * i as f32, z - 0.06], [W - 0.2, H - 0.32 - 0.03 * i as f32, z - 0.06], 0.018, &black);
        }
        if stage >= 3 {
            let steel = lm::plain(&kit.steel[3 % kit.steel.len()]);
            f.bx([0.0, H - 0.46, z], [W * 2.0 - 0.4, 0.012, 0.18], &steel, false);
            f.bx([0.0, H - 0.43, z + 0.09], [W * 2.0 - 0.4, 0.06, 0.008], &steel, false);
        }
    }
}

/// What's part of the place and can't be picked up.
fn fixed(f: &mut Fit, s: Spot, look: &Look) {
    let kit = f.kit();
    let level = look.level(s);
    let (at, yaw) = stand(s);
    let at = at.with_y(0.0);
    let turn = Quat::from_rotation_y(yaw);
    let on = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
    let arr = |v: Vec3| v.to_array();
    let pipe = lm::plain(&kit.pipe);
    let steel = lm::plain(&kit.steel[3 % kit.steel.len()]);
    let olive = lm::plain(&kit.steel[0]);
    let wood = lm::plain(&kit.boards);
    let sheet = kit.sheets[0].clone();
    let white = lm::plain(&kit.upvc);
    match s {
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
                f.bx([0.95, 1.62, D - 0.09], [0.36, 0.28, 0.16], &pipe, false);
                let glow = lm::plain(&kit.wares[7 % kit.wares.len()]);
                f.bx([1.08, 1.45, D - 0.05], [0.02, 0.02, 0.02], &glow, false);
                f.bit("security_light", Vec3::new(-0.95, 2.3, D - 0.04), PI);
            }
        }
        Spot::Heating if level >= 2 => {
            // Radiators under where windows would be.
            for x in [-10.0f32, 6.2] {
                for i in 0..8 {
                    f.bx([x + 0.09 * i as f32, 0.42, -D + 0.1], [0.06, 0.6, 0.11], &white, false);
                }
            }
            if level >= 3 {
                f.bar([-W + 0.08, 0.16, -D + 0.3], [-W + 0.08, 0.16, D - 0.3], 0.05, &pipe);
                f.bar([TO_CARDS.1 + 0.2, 0.12, -D + 0.05], [W - 0.3, 0.12, -D + 0.05], 0.05, &pipe);
                f.bar([TO_GYM.1 + 0.2, 0.12, -D + 0.05], [TO_CARDS.0 - 0.2, 0.12, -D + 0.05], 0.05, &pipe);
                f.bar([-W + 0.3, 0.12, -D + 0.05], [TO_GYM.0 - 0.2, 0.12, -D + 0.05], 0.05, &pipe);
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
                f.bx([mid, 1.15, -D + 0.022], [1.25, 2.1, 0.014], &brick, false);
                f.bx([mid, 0.2 + hole.1 * 0.5, -D + 0.032], [hole.0, hole.1, 0.012], &dark, false);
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
        Spot::Solar if level > 0 => {
            f.prop("utility", on(0.0, 0.0, 0.32), yaw);
            f.bar(arr(on(-0.2, 0.6, 0.1)), arr(on(-0.2, H, 0.1)), 0.05, &pipe);
        }
        Spot::Cards if level > 0 => {
            f.bit("aircon", on(-0.3, 2.2, 0.02), yaw);
            if level >= 2 {
                f.bx(arr(on(0.0, 2.55, 0.6)), [4.6, 0.3, 0.4], &sheet, false);
            }
            if level >= 3 {
                for x in [-1.9f32, 1.9] {
                    f.bar(arr(on(x, 0.0, 0.1)), arr(on(x, 2.4, 0.1)), 0.07, &pipe);
                }
            }
        }
        // (On the wall in there, whatever's been done with the stones.)
        Spot::Circle if level > 0 => f.emblem(Vec3::new(at.x, 1.6, BACK + 0.03), Quat::IDENTITY, 1.5),
        _ => {}
    }
}

fn lighting(f: &mut Fit, look: &Look) {
    let l = look.level(Spot::Lighting);
    let on = lit(look);
    // Which room it's in, and where.
    let mut spots = vec![(0, Vec3::new(-5.8, H, 0.4)), (0, Vec3::new(0.0, H, 0.6)), (0, Vec3::new(5.8, H, -0.6)), (1, Vec3::new(4.9, H, -7.6))];
    if look.level(Spot::Wall) >= 6 {
        spots.push((2, Vec3::new(-5.2, H, -7.7)));
    }
    let picked = |room: usize| bulbs(look.decor.style[room][Side::Light as usize]);
    // A switch by the door, once there's something for it to switch.
    if l >= 2 {
        let white = lm::plain(&f.kit().upvc);
        f.bx([1.45, 1.35, D - 0.02], [0.09, 0.13, 0.03], &white, false);
        f.bar([1.45, 1.42, D - 0.02], [1.45, H, D - 0.02], 0.02, &white);
    }
    // Somewhere on the floor near there that nothing's standing on.
    let near = |p: Vec3| {
        let try_at = |i: usize| p.with_y(0.0) + Vec3::new((i as f32 * 2.4).sin(), 0.0, (i as f32 * 2.4).cos()) * 0.16 * i as f32;
        (0..24).map(try_at).find(|p| look.decor.fits(&look.state.got, decor::Goes::Down, &[decor::B(-16, 16, 0, 40, -16, 16)], decor::Put::new(*p, 0.0), None).is_ok()).unwrap_or(p.with_y(0.0))
    };
    match l {
        0 => {}
        1 => {
            for (_, p) in &spots {
                let p = near(*p);
                for (x, z, h) in [(-0.07f32, 0.03f32, 0.16f32), (0.06, -0.05, 0.1), (0.05, 0.08, 0.13)] {
                    f.candle(p + Vec3::new(x, 0.0, z), 0.028, h);
                }
                f.lights.push((p + Vec3::Y * 0.4, 0.6, WARM));
            }
        }
        2 => {
            for (_, p) in &spots {
                f.bulb(p.with_y(H), 0.5);
            }
        }
        _ => {
            for (_, p) in &spots {
                for s in [-1.0f32, 1.0] {
                    f.strip(*p + Vec3::X * s * 1.3, 0.1);
                }
            }
        }
    }
    if on >= 2 {
        let (k, c) = if on == 2 { (1.0, BULB) } else { (1.25, TUBE) };
        for (room, p) in spots {
            f.lights.push((p - Vec3::Y * 0.85, k, picked(room).unwrap_or(c)));
        }
    } else if l != 1 {
        // A lantern on the floor's better than nothing.
        let p = near(Vec3::new(1.2, 0.0, 1.9));
        f.piece(Piece::Lantern, p, 0.4);
        f.lights.push((p + Vec3::Y * 1.1, 0.9, WARM));
    }
    let long = LONG[look.level(Spot::Range) as usize];
    let mut x = 3.0;
    while x < long {
        let at = Vec3::new(W + x, 2.45, (LANE.0 + LANE.1) * 0.5);
        f.strip(at + Vec3::Y * 0.2, 0.08);
        if on >= 2 || x < 4.0 {
            f.lights.push((at - Vec3::Y * 0.2, 0.6, if on >= 2 { TUBE } else { WARM }));
        }
        x += 8.0;
    }
}

/// Into it from the menu, or the page by itself if there's nothing to build it from yet.
pub fn walk_in(raids: &mut Raids) {
    (raids.walking, raids.looking, raids.at, raids.doing_up) = (true, None, None, None);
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
