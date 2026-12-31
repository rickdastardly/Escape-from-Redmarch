//! What makes a sound, and when. The sounds themselves are recordings in assets/audio (clips.rs),
//! and what distance, walls and rooms do to them is worked out in hearing.rs.
//!
//! * Footsteps come from what's underfoot (`ground::under`), a little different every time, with
//!   your clothes and kit shifting on every step: more of it the more you carry.
//! * Gunfire gets quieter and duller with distance, arrives late, and is muffled by walls between
//!   you and it or by the room it's fired in. Your own rings in a room and echoes off the trees.
//! * Reloads are the separate sounds of what the hands are doing, in time with them (gun_anim.rs).
//! * Out of doors it's quiet. Rain and gusts of wind come with the weather, and now and then there's a
//!   crow a long way off. Nothing goes on all the time.

use crate::{
    gun_anim::{Doing, moments},
    ai::Scav,
    building::{Piece, Structure},
    clips::{Bank, Knobs, OPEN, Voice},
    ground::{self, Ground},
    hearing::{self, SPEED_OF_SOUND},
    items::Inventory,
    physics::Colliders,
    player::{Player, PlayerCamera},
    settings::Settings,
    sky::DayClock,
    terrain::Terrain,
    weapons::{Gunshot, HandKind, Hands, Surface},
    world::Flame,
};
use bevy::{
    audio::{AddAudioSource, AudioSinkPlayback, GlobalVolume, PlaybackMode, SpatialListener},
    ecs::system::SystemParam,
    platform::collections::HashMap,
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::sync::Arc;

/// How far a sound that repeats strays from its own pitch and loudness each time.
const STRAY: f32 = 0.06;

/// A one-off sound effect requested by gameplay code.
#[derive(Message, Clone, Copy)]
pub struct Sfx {
    pub kind: SfxKind,
    /// World position, or None for sounds that come from the player.
    pub at: Option<Vec3>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SfxKind {
    /// The hammer falling on nothing.
    DryFire,
    /// A switch or a selector.
    Click,
    /// A round pressed into a magazine, or thumbed out of it.
    Press,
    Unpress,
    Hit(Surface),
    Swing,
    Build,
    /// Somebody else's hammer.
    Tap,
    Hurt,
    /// Rummaging through a container while searching it.
    Rummage,
    /// Picking an item up in the inventory, and putting it down.
    ItemPick,
    ItemPlace,
    /// Grenades: the pin coming out, a frag going off, and smoke starting to pour.
    Pin,
    Blast,
    Hiss,
    /// A skill going up, and a whole level.
    Skill,
    Level,
    /// A truck: its door, its starter, petrol going in, running into something, somebody in the
    /// way of it, and a round going into its side.
    DoorOpen,
    DoorShut,
    Starter,
    Pour,
    Crash,
    Thud,
    Clang,
    /// A door in a house: its handle, and meeting its frame.
    Latch,
    Shut,
    /// A tree giving way, coming down, and a rock going to bits.
    TreeCrack,
    TreeFall,
    Rubble,
    /// Thunder: overhead, or rolling about the hills.
    Thunder(bool),
    /// Wind getting up, and dropping again.
    Gust,
    /// A crow somewhere.
    Crow,
    /// One of each sort, for the sliders in the settings.
    Sample(u8),
}

/// Which of the sliders (`Settings::mix`) a folder's sounds answer to.
fn sort_of(folder: &str) -> usize {
    match folder.split('/').next().unwrap_or("") {
        "weapons" if folder.contains("shots") => 0,
        "weapons" | "footsteps" | "gear" | "items" => 1,
        _ => 2,
    }
}

/// What the player's ears are going through.
#[derive(Resource, Default)]
pub struct Ears {
    /// 0 out of doors, 1 in a room.
    pub indoors: f32,
    /// Ringing from a blast: 1 is nothing but a dull roar.
    pub deaf: f32,
    /// How much of a loud noise a headset keeps out.
    pub muffs: f32,
}

impl Ears {
    /// What a blast leaves of the top end.
    fn cutoff(&self) -> f32 {
        OPEN * (450.0 / OPEN).powf(self.deaf.clamp(0.0, 1.0))
    }
}

/// A sound with a place in the world, kept in its true direction and re-muffled as you move.
#[derive(Component)]
struct Placed {
    at: Vec3,
    vol: f32,
    near: f32,
    /// How shut in it is itself.
    shut: f32,
    walls: f32,
    /// Seconds until what's in the way is worked out again.
    due: f32,
    knobs: Arc<Knobs>,
}

#[derive(Component)]
struct Ambience {
    kind: AmbienceKind,
    knobs: Arc<Knobs>,
}

#[derive(Clone, Copy, PartialEq)]
enum AmbienceKind {
    Rain,
    /// It running off roofs and dripping from gutters, which is most of what you hear of it indoors.
    Drips,
}

/// A fire or an engine: goes on as long as what makes it does.
#[derive(Component)]
struct Hum(Entity);

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Sfx>()
            .add_audio_source::<Voice>()
            .insert_resource(Bank::open(&crate::clips::folder()))
            .init_resource::<Ears>()
            .add_systems(Update, (crate::clips::load, add_listener, listen, ambience, outdoors, hums, motors))
            .add_systems(Update, (gunshots, effects, handling, footsteps, scav_footsteps, breathing, elsewhere).after(listen))
            .add_systems(Update, unheard)
            .add_systems(PostUpdate, place.before(TransformSystems::Propagate));
    }
}

/// One sound to be played: which, where, and how.
#[derive(Clone, Copy)]
struct Play<'a> {
    folder: &'a str,
    /// What its name starts with, where a folder holds more than one kind.
    take: &'a str,
    /// Where it is in the world. None for the player's own.
    at: Option<Vec3>,
    vol: f32,
    pitch: f32,
    stray: f32,
    /// How far off it's half as loud, metres.
    near: f32,
    wait: f32,
    room: f32,
    /// Dulled at the source, Hz.
    dull: f32,
}

impl<'a> Play<'a> {
    fn new(folder: &'a str, take: &'a str, vol: f32) -> Self {
        Self { folder, take, at: None, vol, pitch: 1.0, stray: STRAY, near: 8.0, wait: 0.0, room: 0.0, dull: OPEN }
    }
    fn at(self, at: Option<Vec3>, near: f32) -> Self {
        Self { at, near, ..self }
    }
    fn pitch(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }
    fn wait(self, wait: f32) -> Self {
        Self { wait, ..self }
    }
    fn room(self, room: f32) -> Self {
        Self { room, ..self }
    }
    fn dull(self, dull: f32) -> Self {
        Self { dull, ..self }
    }
}

/// Everything it takes to play a sound.
#[derive(SystemParam)]
struct Speaker<'w, 's> {
    commands: Commands<'w, 's>,
    bank: ResMut<'w, Bank>,
    voices: ResMut<'w, Assets<Voice>>,
    ears: ResMut<'w, Ears>,
    ear: Query<'w, 's, &'static GlobalTransform, With<SpatialListener>>,
    terrain: Res<'w, Terrain>,
    colliders: Res<'w, Colliders>,
    playing: Query<'w, 's, (), With<Placed>>,
    settings: Res<'w, Settings>,
    rng: Local<'s, Option<StdRng>>,
}

/// No more sounds in the world at once than this; far more than anyone can pick apart.
const MOST: usize = 48;
/// Quieter than this and it isn't worth playing.
const FAINT: f32 = 0.004;

impl Speaker<'_, '_> {
    fn ear(&self) -> Option<Vec3> {
        self.ear.single().ok().map(|t| t.translation())
    }

    fn play(&mut self, p: Play) {
        let stray = p.stray;
        let rng = self.rng.get_or_insert_with(|| StdRng::seed_from_u64(77));
        let pitch = p.pitch * (1.0 + rng.random_range(-1.0..=1.0f32) * stray);
        let vol = p.vol * self.settings.mix[sort_of(p.folder)] * (1.0 + rng.random_range(-1.0..=1.0f32) * stray);
        let ear = self.ear.single().ok().map(|t| t.translation());
        let mut placed = None;
        let (gain, cutoff) = match (p.at, ear) {
            (Some(at), Some(ear)) => {
                if vol * hearing::fade(at.distance(ear), p.near) < FAINT || self.playing.iter().len() > MOST {
                    return;
                }
                let walls = hearing::between(at, ear, &self.terrain, &self.colliders);
                // A shot let off in a room comes out of it dulled, even through the open door.
                let shut = if at.distance(ear) > 6.0 || walls > 0.3 { hearing::indoors(at, &self.colliders) } else { 0.0 };
                placed = Some((at, ear, walls, shut));
                heard(at, ear, p.near, walls, shut, vol, &self.ears)
            }
            (Some(_), None) => return,
            _ => (vol, self.ears.cutoff()),
        };
        let Some(clip) = self.bank.pick(p.folder, p.take, rng) else { return };
        let knobs = Knobs::new(gain, cutoff.min(p.dull));
        let voice = self.voices.add(Voice { clip, pitch, wait: p.wait, room: p.room, looped: false, knobs: knobs.clone() });
        let settings = PlaybackSettings { mode: PlaybackMode::Despawn, spatial: placed.is_some(), ..default() };
        let mut e = self.commands.spawn((AudioPlayer(voice), settings));
        if let Some((at, ear, walls, shut)) = placed {
            e.insert((Placed { at, vol, near: p.near, shut, walls, due: 0.2, knobs }, Transform::from_translation(towards(at, ear))));
        }
    }
}

/// Bevy's own fall-off with distance is far too steep for gunfire across a valley, so a sound sits
/// a metre from the ear, in its true direction, and `hearing` sets how loud it is.
fn towards(at: Vec3, ear: Vec3) -> Vec3 {
    ear + (at - ear).normalize_or_zero()
}

fn heard(at: Vec3, ear: Vec3, near: f32, walls: f32, shut: f32, vol: f32, ears: &Ears) -> (f32, f32) {
    // Out of one room, or into another.
    let rooms = 0.45 * shut.max(ears.indoors * (walls * 3.0).min(1.0)) * (at.distance(ear) / 8.0).min(1.0);
    let p = hearing::path(at, ear, near, walls + rooms);
    (vol * p.gain, p.cutoff.min(ears.cutoff()))
}

/// Ears on the player's head.
fn add_listener(mut commands: Commands, cam: Query<Entity, Added<PlayerCamera>>) {
    for e in &cam {
        commands.entity(e).insert(SpatialListener::new(0.3));
    }
}

/// Feel out the room you're in, and let the ringing die down.
fn listen(time: Res<Time>, ear: Query<&GlobalTransform, With<SpatialListener>>, colliders: Res<Colliders>, players: Query<&Player>, mut ears: ResMut<Ears>, mut due: Local<f32>, mut want: Local<f32>) {
    let dt = time.delta_secs();
    ears.muffs = if players.single().is_ok_and(|p| p.knack.muffs) { 0.4 } else { 0.0 };
    ears.deaf = (ears.deaf - dt * 0.16).max(0.0);
    *due -= dt;
    if let (true, Ok(ear)) = (*due <= 0.0, ear.single()) {
        *due = 0.25;
        *want = hearing::indoors(ear.translation(), &colliders);
    }
    ears.indoors += (*want - ears.indoors) * (dt * 5.0).min(1.0);
}

/// Keep every placed sound where it is as you turn and move, a few of them re-measured each frame.
fn place(time: Res<Time<Real>>, ears: Res<Ears>, terrain: Res<Terrain>, colliders: Res<Colliders>, ear: Query<&Transform, (With<SpatialListener>, Without<Placed>)>, mut q: Query<(&mut Placed, &mut Transform)>) {
    let Ok(ear) = ear.single().map(|t| t.translation) else { return };
    // (Looking for walls between is by far the dearest part of hearing.)
    let mut budget = 1;
    for (mut p, mut t) in &mut q {
        t.translation = towards(p.at, ear);
        p.due -= time.delta_secs();
        // Nor is it worth asking about what couldn't be heard across an open field.
        if p.due <= 0.0 && budget > 0 && p.vol * hearing::fade(p.at.distance(ear), p.near) > 0.004 {
            budget -= 1;
            // What's far off changes slowly.
            p.due = (p.at.distance(ear) / 120.0).clamp(0.2, 0.8);
            p.walls = hearing::between(p.at, ear, &terrain, &colliders);
        }
        let (gain, cutoff) = heard(p.at, ear, p.near, p.walls, p.shut, p.vol, &ears);
        p.knobs.set(gain, cutoff);
    }
}

// ---------------------------------------------------------------------------------------------
// Gunfire

/// Which recordings a gun uses, and at what pitch.
fn report(gun: HandKind, loud: f32) -> (&'static str, f32) {
    match gun {
        // Anything with a suppressor on it, or built round one.
        k if loud < 50.0 && k.is_handgun() => ("weapons/shots/quiet_pistol", 1.0),
        HandKind::Slr | HandKind::Made(19..=25) if loud < 50.0 => ("weapons/shots/quiet", 0.88),
        _ if loud < 50.0 => ("weapons/shots/quiet", 1.0),
        k if let Some(g) = crate::armoury::of(k) => g.sound,
        HandKind::Ak74m => ("weapons/shots/ak545", 1.0),
        // A longer barrel, a deeper note.
        HandKind::Rpk74 => ("weapons/shots/ak545", 0.92),
        HandKind::Saiga12 => ("weapons/shots/shotgun", 1.06),
        HandKind::Vityaz => ("weapons/shots/p38", 0.93),
        HandKind::L85 => ("weapons/shots/ak545", 0.99),
        HandKind::Stechkin => ("weapons/shots/pm", 1.07),
        // The short barrel's sharper and nastier.
        HandKind::Aks74u => ("weapons/shots/ak545", 1.09),
        HandKind::Slr => ("weapons/shots/l1a1", 1.0),
        HandKind::Mr133 => ("weapons/shots/shotgun", 1.0),
        HandKind::Pistol => ("weapons/shots/p38", 1.0),
        HandKind::Makarov => ("weapons/shots/pm", 1.0),
        _ => ("weapons/shots/akm", 1.0),
    }
}

fn gunshots(mut s: Speaker, mut shots: MessageReader<Gunshot>) {
    for shot in shots.read() {
        // A grenade is a "shot" to whoever hears it, but has its own sound.
        let Some(gun) = shot.gun else {
            if let Some(c) = shot.crack {
                s.play(Play::new("weapons/shots/past", "", 0.75).at(Some(c), 6.0));
            }
            continue;
        };
        let (folder, pitch) = report(gun, shot.loud);
        let quiet = shot.loud < 50.0;
        if shot.by_player {
            let (indoors, open) = (s.ears.indoors, 1.0 - s.ears.muffs);
            s.play(Play { stray: 0.03, ..Play::new(folder, "own", if quiet { 0.6 } else { 0.95 * open }).pitch(pitch).room(indoors * 0.8) });
            if !quiet {
                // Back off the trees and the hill, or a harder knock from the walls.
                s.play(Play::new(folder, "far", 0.16 * (1.0 - indoors)).pitch(pitch * 0.97).wait(0.24).dull(1_800.0));
                s.ears.deaf = s.ears.deaf.max(0.16 * indoors * open);
            }
            continue;
        }
        let Some(ear) = s.ear() else { continue };
        let d = shot.pos.distance(ear);
        // A rifle's half as loud at sixteen metres; a suppressed one at four.
        let near = (shot.loud / 8.0).max(3.0);
        let wait = d / SPEED_OF_SOUND;
        // Close to, the bang; far off, the boom rolling round the valley; both in between.
        let far = ((d - 45.0) / 55.0).clamp(0.0, 1.0);
        let open = 1.0 - s.ears.muffs * (1.0 - d / 60.0).clamp(0.0, 1.0);
        let base = Play { stray: 0.04, ..Play::new(folder, "near", open).pitch(pitch).at(Some(shot.pos), near).wait(wait) };
        if far < 1.0 {
            let take = if quiet { "own" } else { "near" };
            s.play(Play { take, vol: (1.0 - far).sqrt() * open, ..base });
        }
        if far > 0.0 {
            s.play(Play { take: "far", vol: 1.3 * far.sqrt(), ..base });
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Everything asked for by name

fn effects(mut s: Speaker, mut sfx: MessageReader<Sfx>, hands: Res<Hands>) {
    let foley = works(hands.kind);
    for e in sfx.read() {
        let p = match e.kind {
            SfxKind::DryFire => Play::new(foley, "click", 0.7),
            SfxKind::Click => Play::new("weapons/foley/rifle", "selector", 0.6),
            SfxKind::Press => Play::new(foley, "press", 0.5),
            SfxKind::Unpress => Play::new(foley, "unpress", 0.5),
            SfxKind::Hit(what) => Play::new(
                match what {
                    Surface::Wood => "impacts/wood",
                    Surface::Stone => "impacts/stone",
                    Surface::Metal => "impacts/metal",
                    Surface::Dirt => "impacts/dirt",
                    Surface::Flesh => "impacts/flesh",
                },
                "",
                0.9,
            ),
            SfxKind::Swing => Play::new("weapons/foley", "swing", 0.9),
            SfxKind::Build => {
                crate::trailer::log_shot("build");
                s.play(Play::new("impacts/metal", "", 0.25).pitch(1.25).at(e.at, 6.0));
                Play::new("impacts/wood", "", 0.9)
            }
            SfxKind::Tap => Play::new("impacts/wood", "plank", 0.55).pitch(1.3),
            SfxKind::Hurt => Play::new("impacts/flesh", "heavy", 1.0),
            SfxKind::Rummage => {
                crate::trailer::log_shot("rummage");
                s.play(Play::new("gear/rattle", "", 0.5).at(e.at, 5.0));
                Play::new("gear/cloth", "", 0.9)
            }
            SfxKind::ItemPick => Play::new("items", "cloth", 0.55),
            SfxKind::ItemPlace => Play::new("items", "", 0.7),
            SfxKind::Pin => Play::new("weapons/foley/pistol", "bolt_back", 0.7).pitch(1.5),
            SfxKind::Hiss => Play { near: 6.0, ..Play::new("weapons/foley", "hiss", 0.9) },
            SfxKind::Latch => Play::new("weapons/foley/pistol", "bolt_back", 0.45).pitch(0.72),
            SfxKind::Shut => {
                s.play(Play::new("weapons/foley/pistol", "bolt_back", 0.35).pitch(0.62).at(e.at, 4.0));
                Play::new("impacts/wood", "plank", 0.75).pitch(0.62)
            }
            SfxKind::DoorOpen => Play::new("vehicle", "door_open", 0.8),
            SfxKind::DoorShut => Play::new("vehicle", "door_shut", 1.0),
            SfxKind::Starter => Play::new("vehicle", "starter", 0.9),
            SfxKind::Pour => Play::new("vehicle", "pour", 0.8),
            SfxKind::Crash => {
                s.play(Play::new("impacts/metal", "", 0.9).pitch(0.7).at(e.at, 12.0));
                Play { near: 14.0, ..Play::new("vehicle", "crash", 1.0) }
            }
            SfxKind::Thud => {
                s.play(Play::new("impacts/flesh", "heavy", 1.0).at(e.at, 9.0));
                Play::new("vehicle", "crash", 0.45).pitch(0.8)
            }
            SfxKind::TreeCrack => Play { near: 12.0, ..Play::new("world/tree", "crack", 1.0) },
            SfxKind::TreeFall => Play { near: 16.0, ..Play::new("world/tree", "fall", 1.0) },
            SfxKind::Rubble => Play { near: 8.0, ..Play::new("world/tree", "rubble", 0.9) },
            SfxKind::Gust => {
                let shut = s.ears.indoors;
                Play::new("outdoors", "gust", 0.5 * (1.0 - 0.8 * shut)).dull(OPEN * (900.0 / OPEN).powf(shut))
            }
            SfxKind::Crow => Play::new("outdoors", "crow", 0.55).at(e.at, 28.0),
            SfxKind::Thunder(near) => {
                let shut = s.ears.indoors;
                Play::new("thunder", if near { "near" } else { "far" }, if near { 0.95 } else { 0.75 } * (1.0 - 0.35 * shut)).dull(OPEN * (900.0 / OPEN).powf(shut))
            }
            SfxKind::Clang => Play::new("impacts/metal", "", 0.9),
            SfxKind::Skill => Play::new("ui", "skill", 0.8),
            SfxKind::Level => Play::new("ui", "level", 1.0),
            SfxKind::Sample(0) => Play::new("weapons/shots/ak545", "own", 0.95),
            SfxKind::Sample(1) => Play::new("weapons/foley/rifle", "mag_in", 1.0),
            SfxKind::Sample(2) => Play::new("impacts/wood", "", 0.9),
            // (Voices have a file of their own: voice.rs.)
            SfxKind::Sample(_) => continue,
            SfxKind::Blast => {
                let d = e.at.zip(s.ear()).map_or(0.0, |(p, ear)| ear.distance(p));
                let (wait, indoors) = (d / SPEED_OF_SOUND, s.ears.indoors);
                let near = 1.0 - ((d - 60.0) / 80.0).clamp(0.0, 1.0);
                if near > 0.0 {
                    s.play(Play::new("weapons/shots/blast", "near", 1.0 * near).pitch(0.8).at(e.at, 30.0).wait(wait).room(indoors * 0.7));
                }
                s.play(Play::new("weapons/shots/blast", "far", 1.0).pitch(0.85).at(e.at, 40.0).wait(wait + 0.05));
                // Too close, and your ears go.
                s.ears.deaf = s.ears.deaf.max((1.0 - d / 16.0) * (1.0 - s.ears.muffs));
                continue;
            }
        };
        let own = matches!(e.kind, SfxKind::Skill | SfxKind::Level);
        s.play(Play { stray: if own { 0.0 } else { STRAY }, ..p.at(e.at, p.near) });
    }
}

/// Where the sounds of working a gun are kept.
fn works(gun: HandKind) -> &'static str {
    match gun {
        k if k.is_handgun() => "weapons/foley/pistol",
        k if matches!(k.like(), HandKind::Mr133) => "weapons/foley/shotgun",
        _ => "weapons/foley/rifle",
    }
}

/// The sounds of the hands at work, in time with them: stop halfway and the rest never comes.
fn handling(mut s: Speaker, hands: Res<Hands>, players: Query<&Player>, mut was: Local<(Option<Doing>, f32)>) {
    let since = players.single().map_or(10.0, |p| p.since_shot);
    let (doing, u) = crate::gun_anim::doing(&hands);
    // The pump or the bolt after a shot goes by the clock, in seconds.
    let pump = doing == Doing::Nothing && hands.kind.pump() && since < 0.8;
    let round = doing == Doing::Nothing && hands.kind.bolt() && since < 1.2;
    let (key, u) = if pump || round { (None, since) } else { (Some(doing), u) };
    let cues: Vec<(f32, &str, f32)> = if pump {
        vec![(0.27, "bolt_back", 0.75), (0.47, "bolt_home", 0.8)]
    } else if round {
        vec![(0.37, "press", 0.5), (0.48, "bolt_back", 0.7), (0.76, "bolt_home", 0.7), (0.90, "press", 0.55)]
    } else { moments(hands.kind, doing).iter().filter_map(|m| m.sound.map(|(what, vol)| (m.at, what, vol))).collect() };
    let from = if was.0 == key && was.1 <= u { was.1 } else { 0.0 };
    for (_, what, vol) in cues.into_iter().filter(|c| c.0 > from && c.0 <= u) {
        s.play(Play::new(works(hands.kind), what, vol));
        crate::trailer::log_shot(what);
        if what == "mag_out" {
            s.play(Play::new("gear/cloth", "", 0.5));
        }
    }
    *was = (key, u);
}

// ---------------------------------------------------------------------------------------------
// Feet

/// Where a surface's footsteps are kept. A folder of its own beats the one it borrows.
fn tread(g: Ground, bank: &Bank) -> &'static str {
    let (own, like) = match g {
        Ground::Grass => ("footsteps/grass", "footsteps/grass"),
        Ground::Litter => ("footsteps/litter", "footsteps/grass"),
        Ground::Dirt => ("footsteps/dirt", "footsteps/grass"),
        Ground::Mud => ("footsteps/mud", "footsteps/dirt"),
        Ground::Gravel => ("footsteps/gravel", "footsteps/litter"),
        Ground::Rock => ("footsteps/rock", "footsteps/concrete"),
        Ground::Tarmac => ("footsteps/tarmac", "footsteps/concrete"),
        Ground::Concrete => ("footsteps/concrete", "footsteps/concrete"),
        Ground::Tile => ("footsteps/tile", "footsteps/concrete"),
        Ground::Wood => ("footsteps/wood", "footsteps/concrete"),
        Ground::Metal => ("footsteps/metal", "footsteps/concrete"),
        Ground::Water => ("footsteps/water", "footsteps/mud"),
    };
    if bank.has(own) { own } else { like }
}

/// How a load changes a step: heavier is lower and louder. `kg` is all that's worn and carried.
fn tramp(kg: f32) -> (f32, f32) {
    let k = (kg / 45.0).clamp(0.0, 1.0);
    (1.04 - 0.1 * k, 0.85 + 0.35 * k)
}

/// How loud what you're wearing is on a step: cloth always, buckles and metal as it mounts up.
fn foley(kg: f32, hurry: f32) -> (f32, f32) {
    let cloth = (0.16 + 0.5 * (kg / 40.0).min(1.0)) * (0.35 + 0.65 * hurry);
    let rattle = ((kg - 12.0) / 28.0).clamp(0.0, 1.0) * 0.6 * hurry.powf(1.3);
    (cloth, rattle)
}

/// One step, by anyone: the boot on the ground, and what they're wearing.
fn step(s: &mut Speaker, g: Ground, kg: f32, vol: f32, hurry: f32, at: Option<Vec3>) {
    let (pitch, weight) = tramp(kg);
    let folder = tread(g, &s.bank);
    s.play(Play::new(folder, "", vol * weight).pitch(pitch).at(at, 4.5));
    let (cloth, rattle) = foley(kg, hurry);
    let hush = (vol * 1.6).min(1.0);
    s.play(Play::new("gear/cloth", "", cloth * hush).at(at, 2.5));
    if rattle > 0.02 {
        s.play(Play::new("gear/rattle", "", rattle * hush).at(at, 3.0).wait(0.03));
    }
}

#[derive(Default)]
struct Gait {
    step: i64,
    landed: f32,
    /// How far you've shifted since your clothes last rustled.
    shift: f32,
    was: (f32, f32, f32),
}

/// A step each time the head bob passes the bottom of its cycle; and landing, and the rustle of
/// getting down, getting up and turning round.
fn footsteps(mut s: Speaker, q: Query<&Player>, inv: Res<Inventory>, mut gait: Local<Gait>) {
    let Ok(p) = q.single() else { return };
    let kg = inv.weight();
    let hush = p.knack.noise;
    // Down with a bump.
    if p.landed.1 < gait.landed && p.landed.0 > 2.0 {
        let hard = ((p.landed.0 - 2.0) / 6.0).clamp(0.0, 1.0);
        step(&mut s, p.ground, kg + 12.0, 0.5 + 0.6 * hard, 1.0, None);
    }
    gait.landed = p.landed.1;
    let now = (p.crouch, p.prone, p.yaw);
    gait.shift += (now.0 - gait.was.0).abs() + (now.1 - gait.was.1).abs() * 1.5 + (now.2 - gait.was.2).abs().min(0.5) * 0.3;
    gait.was = now;
    if gait.shift > 0.5 {
        gait.shift = 0.0;
        let (cloth, rattle) = foley(kg, 0.6);
        s.play(Play::new("gear/cloth", "", cloth * hush));
        s.play(Play::new("gear/rattle", "", rattle * 0.7 * hush));
    }
    let n = (p.bob / std::f32::consts::PI).floor() as i64;
    if n == gait.step {
        return;
    }
    gait.step = n;
    if !p.grounded || p.moving < 0.1 {
        return;
    }
    let vol = if p.sprinting { 1.0 } else { 0.2 + 0.5 * p.pace };
    let vol = vol * (1.0 - 0.65 * p.crouch.min(1.0)) * (1.0 - 0.6 * p.prone);
    let hurry = if p.sprinting { 1.0 } else { 0.25 + 0.4 * p.pace };
    step(&mut s, p.ground, kg, vol * hush, hurry, None);
}

/// How hard you're breathing, 0 to 1: out of puff, or with your arms burning.
fn puffed(stamina: f32, arms: f32) -> f32 {
    ((42.0 - stamina) / 42.0).max((22.0 - arms) / 44.0).clamp(0.0, 1.0)
}

/// In and out, faster and louder the more you've spent, and one long one when you let go of a breath
/// you've been holding.
#[derive(Default)]
struct Lungs {
    next: f32,
    out: bool,
    held: f32,
}

fn breathing(mut s: Speaker, time: Res<Time>, vitals: Res<crate::player::Vitals>, q: Query<&Player>, mut lungs: Local<Lungs>) {
    let Ok(p) = q.single() else { return };
    let dt = time.delta_secs();
    if p.breath {
        lungs.held += dt;
        lungs.next = 0.5;
        lungs.out = false;
        return;
    }
    if lungs.held > 1.5 {
        s.play(Play::new("gear/breath", "letgo", 0.22 + 0.06 * lungs.held.min(4.0)));
        lungs.next = 1.1;
    }
    lungs.held = 0.0;
    lungs.next -= dt;
    let k = puffed(vitals.stamina, vitals.arms);
    if lungs.next > 0.0 || k <= 0.0 || vitals.health <= 0.0 {
        return;
    }
    let (take, vol) = if lungs.out { ("out", 0.12 + 0.42 * k) } else { ("in", 0.08 + 0.34 * k) };
    s.play(Play::new("gear/breath", take, vol).pitch(0.94 + 0.12 * k));
    lungs.next = if lungs.out { 0.95 - 0.35 * k } else { 0.62 - 0.17 * k };
    lungs.out = !lungs.out;
}

/// Somebody else's trouble: every few minutes, a long way off, a few shots and maybe an answer.
fn elsewhere(mut s: Speaker, time: Res<Time>, mut next: Local<Option<(StdRng, f32)>>) {
    let (rng, wait) = next.get_or_insert_with(|| (StdRng::seed_from_u64(19), 70.0));
    *wait -= time.delta_secs();
    let Some(ear) = s.ear().filter(|_| *wait <= 0.0) else { return };
    *wait = rng.random_range(100.0..320.0);
    const HEARD: [(&str, bool); 6] = [("weapons/shots/akm", true), ("weapons/shots/ak545", true), ("weapons/shots/l1a1", false), ("weapons/shots/shotgun", false), ("weapons/shots/akm", false), ("weapons/shots/ak545", true)];
    let way = rng.random_range(0.0..std::f32::consts::TAU);
    let mut t = 0.0;
    for side in 0..rng.random_range(1..=3) {
        let (gun, auto) = HEARD[rng.random_range(0..HEARD.len())];
        let turn = way + side as f32 * 0.16;
        let at = ear + Vec3::new(turn.cos() * 90.0, 24.0, turn.sin() * 90.0);
        let loud = rng.random_range(0.10..0.20);
        for _ in 0..rng.random_range(1..=if auto { 6 } else { 3 }) {
            s.play(Play::new(gun, "far", loud).at(Some(at), 60.0).wait(t).dull(1_500.0));
            t += if auto { rng.random_range(0.10..0.13) } else { rng.random_range(0.5..1.6) };
        }
        t += rng.random_range(0.6..2.8);
    }
}

/// Scavs' footsteps, placed in the world, so you can hear someone coming through the trees.
fn scav_footsteps(mut s: Speaker, players: Query<&Player>, body: Res<crate::health::Body>, scavs: Query<(Entity, &Transform, &Scav)>, mut last: Local<HashMap<Entity, i64>>) {
    let Some(ear) = s.ear() else { return };
    let hear = players.single().map_or(1.0, |p| p.knack.hear * if body.dosed(crate::items::ItemId::HawkPen) { 1.5 } else { 1.0 });
    for (e, tr, sc) in &scavs {
        if sc.dead {
            last.remove(&e);
            continue;
        }
        // `walk` advances 3.2 per metre: about a step every 0.75 m at a walk.
        let n = (sc.walk / 2.4).floor() as i64;
        let prev = last.insert(e, n);
        if prev.is_none_or(|p| p == n) || sc.speed < 0.3 || ear.distance(tr.translation) > 45.0 * hear.min(1.6) {
            continue;
        }
        let running = sc.speed > 2.6;
        let kg = 11.0 + sc.also.iter().map(|i| i.weight()).sum::<f32>() + sc.vest.map_or(0.0, |v| v.0.weight()) + sc.helmet.map_or(0.0, |v| v.0.weight()) + sc.pack.map_or(0.0, |p| p.weight() + 9.0);
        let at = tr.translation + Vec3::Y * 0.1;
        let g = ground::under(tr.translation, &s.terrain, &s.colliders).map_or(Ground::Dirt, |f| f.kind);
        step(&mut s, g, kg, hear * g.loud().sqrt() * if running { 1.25 } else { 0.8 }, if running { 1.0 } else { 0.45 }, Some(at));
    }
}

// ---------------------------------------------------------------------------------------------
// What goes on and on

/// Rain, and it running off things. Both are out of doors, and sound it from inside.
fn ambience(mut commands: Commands, mut bank: ResMut<Bank>, mut voices: ResMut<Assets<Voice>>, out: Res<crate::weather::Elements>, ears: Res<Ears>, (master, settings): (Res<GlobalVolume>, Res<Settings>), mut q: Query<(&Ambience, Option<&mut AudioSink>)>) {
    if q.is_empty() && bank.ready() {
        let mut rng = StdRng::seed_from_u64(1);
        for (kind, take) in [(AmbienceKind::Rain, "rain"), (AmbienceKind::Drips, "drips")] {
            let Some(clip) = bank.pick("ambience", take, &mut rng) else { continue };
            let knobs = Knobs::new(0.0, OPEN);
            let voice = voices.add(Voice { clip, pitch: 1.0, wait: 0.0, room: 0.0, looped: true, knobs: knobs.clone() });
            commands.spawn((Name::new(take), Ambience { kind, knobs }, AudioPlayer(voice), PlaybackSettings::ONCE));
        }
    }
    for (a, sink) in &mut q {
        let want = match a.kind {
            AmbienceKind::Rain => 1.5 * out.rain.powf(0.6),
            AmbienceKind::Drips => (0.35 + 0.75 * ears.indoors) * out.rain.sqrt().max(0.5 * ((out.wet - 0.6) / 0.4).max(0.0)),
        };
        // (It comes up over a second or two, not at once.)
        let shut = if a.kind == AmbienceKind::Drips { 0.25 * ears.indoors } else { ears.indoors };
        let gain = a.knobs.gain() + (want * settings.mix[2] * (1.0 - 0.6 * shut) - a.knobs.gain()) * 0.02;
        a.knobs.set(gain, (OPEN * (650.0 / OPEN).powf(shut)).min(ears.cutoff()));
        // The volume setting is read when a sound starts, and these started long ago.
        if let Some(mut sink) = sink {
            if master.is_changed() {
                sink.set_volume(master.volume);
            }
        }
    }
}

/// Seconds between one gust and the next, if there are any: it has to be blowing.
fn gusts(wind: f32) -> Option<f32> {
    (wind > 0.68).then(|| 34.0 - 26.0 * ((wind - 0.68) / 0.32).min(1.0))
}

/// The odd thing heard out of doors, with quiet in between: a gust when it's windy, and a crow by day
/// when it isn't raining.
fn outdoors(time: Res<Time>, clock: Res<DayClock>, out: Res<crate::weather::Elements>, ear: Query<&GlobalTransform, With<SpatialListener>>, mut sfx: MessageWriter<Sfx>, mut next: Local<Option<(StdRng, f32, f32)>>) {
    let Ok(ear) = ear.single().map(|e| e.translation()) else { return };
    let (rng, gust, crow) = next.get_or_insert_with(|| (StdRng::seed_from_u64(5), 6.0, 50.0));
    let dt = time.delta_secs();
    *gust -= dt;
    if let (true, Some(every)) = (*gust <= 0.0, gusts(out.wind)) {
        *gust = every * rng.random_range(0.6..1.5);
        sfx.write(Sfx { kind: SfxKind::Gust, at: None });
    }
    *crow -= dt;
    if *crow <= 0.0 {
        *crow = rng.random_range(80.0..260.0);
        if !clock.is_night() && out.rain < 0.05 {
            let (way, far) = (rng.random_range(0.0..std::f32::consts::TAU), rng.random_range(70.0..150.0));
            sfx.write(Sfx { kind: SfxKind::Crow, at: Some(ear + Vec3::new(way.cos() * far, 14.0, way.sin() * far)) });
        }
    }
}

/// Fires crackle and generators run, while they do.
fn hums(
    time: Res<Time>,
    mut commands: Commands,
    mut bank: ResMut<Bank>,
    mut voices: ResMut<Assets<Voice>>,
    ear: Query<&GlobalTransform, With<SpatialListener>>,
    fires: Query<(Entity, &GlobalTransform, &Flame)>,
    engines: Query<(Entity, &GlobalTransform, &Structure)>,
    mut hums: Query<(Entity, &Hum, &mut Placed)>,
    settings: Res<Settings>,
    mut due: Local<f32>,
) {
    *due -= time.delta_secs();
    if *due > 0.0 || !bank.ready() {
        return;
    }
    *due = 0.5;
    let Ok(ear) = ear.single().map(|e| e.translation()) else { return };
    let mut on: Vec<(Entity, Vec3, &str, f32, f32)> = Vec::new();
    on.extend(fires.iter().filter(|(_, t, f)| f.power > 0.3 && t.translation().distance(ear) < 28.0).map(|(e, t, f)| (e, t.translation() + Vec3::Y * 0.3, "world/fire", 0.8 * f.power.min(1.3), 3.0)));
    on.extend(engines.iter().filter(|(_, t, s)| s.piece == Piece::Generator && s.on && s.fill > 0.0 && t.translation().distance(ear) < 90.0).map(|(e, t, _)| (e, t.translation() + Vec3::Y * 0.5, "world/generator", 1.0, 5.0)));
    for (e, h, mut p) in &mut hums {
        match on.iter().find(|o| o.0 == h.0) {
            Some(o) => p.vol = o.3 * settings.mix[2],
            None => commands.entity(e).despawn(),
        }
    }
    let mut rng = StdRng::seed_from_u64(1);
    for (of, at, folder, vol, near) in on {
        let vol = vol * settings.mix[2];
        if hums.iter().any(|(_, h, _)| h.0 == of) {
            continue;
        }
        let Some(clip) = bank.pick(folder, "", &mut rng) else { continue };
        // `place` brings it up from nothing.
        let knobs = Knobs::new(0.0, OPEN);
        let voice = voices.add(Voice { clip, pitch: 1.0, wait: 0.0, room: 0.0, looped: true, knobs: knobs.clone() });
        commands.spawn((Hum(of), AudioPlayer(voice), PlaybackSettings { spatial: true, ..PlaybackSettings::ONCE }, Placed { at, vol, near, shut: 0.0, walls: 0.0, due: 0.0, knobs }, Transform::from_translation(towards(at, ear))));
    }
}

/// A truck's engine and tyres: which, whose, and how fast the recording was turning.
#[derive(Component)]
struct Motor(Entity, Part);

#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// Ticking over, and pulling.
    Idle,
    Pull,
    /// Tyres on the ground, and tyres that have let go of it.
    Tyres,
    Skid,
}

/// The engine turns as the engine turns: two recordings of it, one at rest and one working, run
/// faster and slower and blended by how hard it's being asked.
fn motors(
    mut commands: Commands,
    mut bank: ResMut<Bank>,
    mut voices: ResMut<Assets<Voice>>,
    ear: Query<&GlobalTransform, With<SpatialListener>>,
    trucks: Query<(Entity, &GlobalTransform, &crate::drive::Truck)>,
    driving: Res<crate::drive::Driving>,
    mut on: Query<(Entity, &Motor, &mut Placed)>,
    settings: Res<Settings>,
) {
    if !bank.ready() {
        return;
    }
    let Ok(ear) = ear.single().map(|e| e.translation()) else { return };
    for (e, m, mut p) in &mut on {
        let Ok((_, t, truck)) = trucks.get(m.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let go = &truck.go;
        let speed = go.vel.length();
        let work = (go.load * 0.75 + (go.revs / 4000.0) * 0.35).min(1.0);
        let run = if truck.engine { 1.0 } else { 0.0 };
        let (vol, pitch) = match m.1 {
            Part::Idle => (run * (0.85 - 0.7 * work), go.revs / 800.0),
            Part::Pull => (run * (0.12 + 0.95 * work), go.revs / 2200.0),
            Part::Tyres => ((speed / 22.0).min(1.0) * 0.75, 0.7 + speed / 40.0),
            Part::Skid => ((go.slip - 0.7).clamp(0.0, 2.5) / 2.5 * (speed / 5.0).min(1.0), 0.85 + speed / 90.0),
        };
        if !truck.engine && speed < 0.05 {
            commands.entity(e).despawn();
            continue;
        }
        // From the driver's seat it's through the bulkhead in front of you.
        p.at = t.translation() + t.rotation() * Vec3::new(0.0, 0.8, -1.9);
        p.vol = vol * settings.mix[2] * if driving.truck == Some(m.0) { 0.62 } else { 1.0 };
        p.knobs.turn(pitch.clamp(0.4, 2.6));
    }
    let mut rng = StdRng::seed_from_u64(1);
    for (e, t, truck) in &trucks {
        if !(truck.engine || truck.go.vel.length() > 0.3) || on.iter().any(|(_, m, _)| m.0 == e) || t.translation().distance(ear) > 220.0 {
            continue;
        }
        for (part, take, near) in [(Part::Idle, "idle", 6.0), (Part::Pull, "pull", 9.0), (Part::Tyres, "tyres", 5.0), (Part::Skid, "skid", 8.0)] {
            let Some(clip) = bank.pick("world/truck", take, &mut rng) else { continue };
            let knobs = Knobs::new(0.0, OPEN);
            let voice = voices.add(Voice { clip, pitch: 1.0, wait: 0.0, room: 0.0, looped: true, knobs: knobs.clone() });
            let at = t.translation();
            commands.spawn((Motor(e, part), AudioPlayer(voice), PlaybackSettings { spatial: true, ..PlaybackSettings::ONCE }, Placed { at, vol: 0.0, near, shut: 0.0, walls: 0.0, due: 0.0, knobs }, Transform::from_translation(towards(at, ear))));
        }
    }
}

/// With nothing to play them through (no speakers, or the headphones came out) sounds never start,
/// so they never finish either. Any that have waited ten seconds are let go.
fn unheard(mut commands: Commands, time: Res<Time<Real>>, mut wait: Local<f32>, mut stale: Local<bevy::platform::collections::HashSet<Entity>>, silent: Query<(Entity, &PlaybackSettings), (Without<AudioSink>, Without<SpatialAudioSink>)>) {
    *wait += time.delta_secs();
    if *wait < 10.0 {
        return;
    }
    *wait = 0.0;
    let now: bevy::platform::collections::HashSet<Entity> = silent.iter().filter(|(_, p)| matches!(p.mode, PlaybackMode::Despawn)).map(|(e, _)| e).collect();
    for e in now.intersection(&stale) {
        commands.entity(*e).try_despawn();
    }
    *stale = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(folder: &str, take: &str) -> usize {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio").join(folder);
        std::fs::read_dir(&dir).map_or(0, |d| d.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(take)).count())
    }

    #[test]
    fn you_only_pant_when_you_are_spent() {
        assert_eq!(puffed(100.0, 100.0), 0.0);
        assert_eq!(puffed(60.0, 40.0), 0.0);
        assert!(puffed(5.0, 100.0) > puffed(25.0, 100.0));
        assert!(puffed(100.0, 0.0) > 0.4);
        for take in ["in", "out", "letgo"] {
            assert!(std::fs::read_dir("assets/audio/gear/breath").unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with(take)), "{take}");
        }
    }

    #[test]
    fn a_calm_day_is_quiet() {
        assert_eq!(gusts(0.4), None);
        assert!(gusts(0.7).unwrap() > gusts(1.0).unwrap() && gusts(1.0).unwrap() > 5.0);
        assert!(files("outdoors", "gust") > 1 && files("outdoors", "crow") > 2);
        // Nothing's kept going except what the weather asks for.
        assert_eq!((files("ambience", "wind"), files("ambience", "crickets")), (0, 0));
    }

    #[test]
    fn every_gun_has_its_recordings() {
        for g in crate::items::GUNS.into_iter().map(HandKind::from_item) {
            for loud in [20.0, 130.0] {
                let (folder, _) = report(g, loud);
                assert!(files(folder, "own") > 1, "{folder} own");
                assert!(loud < 50.0 || folder.ends_with("quiet") || files(folder, "near") > 1, "{folder} near");
                assert!(folder.ends_with("pistol") || files(folder, "far") > 1, "{folder} far");
            }
            for doing in [Doing::Swap { dry: true, fast: false }, Doing::Swap { dry: false, fast: true }, Doing::Look, Doing::Chamber, Doing::Out, Doing::Seat, Doing::Rack, Doing::Cycle, Doing::Strip, Doing::Wrench, Doing::Shells(3.0)] {
                if g.loose() != matches!(doing, Doing::Shells(_)) && !matches!(doing, Doing::Look | Doing::Chamber | Doing::Rack) {
                    continue;
                }
                let c = moments(g, doing);
                assert!(!c.is_empty() && c.windows(2).all(|w| w[0].at < w[1].at) && c.iter().all(|c| c.at > 0.0 && c.at < 1.0), "{g:?} {doing:?}: {c:?}");
                for (what, _) in c.iter().filter_map(|m| m.sound) {
                    assert!(files(works(g), what) > 0, "{} has no {what}", works(g));
                }
            }
        }
    }

    #[test]
    fn a_heavy_load_is_heard() {
        let (light, heavy) = (tramp(5.0), tramp(40.0));
        assert!(heavy.0 < light.0 && heavy.1 > light.1);
        let (a, b) = (foley(8.0, 0.5), foley(38.0, 0.5));
        assert!(b.0 > a.0 * 1.5 && a.1 == 0.0 && b.1 > 0.1);
        assert!(foley(38.0, 1.0).1 > b.1 * 1.5);
    }
}
