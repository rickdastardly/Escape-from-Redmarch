//! The ways out of a raid as you see them: a list on the screen, what stands at each of them, the
//! switches some of them want thrown, and a warning if you're off the edge of the map.
//!
//! The server says how each of them is (rules.rs has what that means). Nothing here decides anything.

use super::{Ask, Raids, Way, ask, ground::{GROUNDS, How}, rules::{As, Stands}};
use crate::{
    UiMode, fonts,
    fire::FireMaterial,
    line::Line,
    menu::{ACCENT, INK},
    player::Player,
    settings::{Action, Binds, key_name},
    sky::DayClock,
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::{light::NotShadowCaster, prelude::*, text::LetterSpacing};

/// How long the list stays up when you've just got in, or asked for it, seconds.
pub(super) const FIRST: f32 = 14.0;
const ASKED: f32 = 6.0;
/// How near a switch you have to be. (The server's a little easier about it.)
const REACH: f32 = 2.6;

const GOOD: Color = Color::srgb(0.62, 0.86, 0.42);
const MAYBE: Color = Color::srgb(0.96, 0.78, 0.36);
const BAD: Color = Color::srgb(0.80, 0.42, 0.34);

/// A few words on how one stands, and the colour to say them in.
pub fn says(how: &How, s: Stands) -> (String, Color) {
    let mins = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    match s {
        Stands::Open => match how {
            How::Open => ("Open".into(), GOOD),
            How::Chance(_) => ("Green smoke: they've come".into(), GOOD),
            How::Fare(n) => (format!("The driver's there. {n} notes"), GOOD),
            How::Switch(_) => ("Power's on".into(), GOOD),
            // (It works, if you have what it wants.)
            _ => (how.about(), MAYBE),
        },
        Stands::Shut => ("Nobody's come".into(), BAD),
        Stands::Dark => ("No power. Find the switch".into(), MAYBE),
        Stands::Until(s) => (format!("Not in for {}", mins(s)), MAYBE),
        Stands::Leaves(s) => (format!("Leaves in {}", mins(s)), GOOD),
        Stands::Gone => ("Gone".into(), BAD),
        Stands::Unsure => (match how { How::Fare(n) => format!("There may be a driver. {n} notes"), _ => "Only if there's green smoke".into() }, MAYBE),
    }
}

#[derive(Component)]
pub(super) struct List;
/// One line of it: its name, how far off, and how it is.
#[derive(Component)]
pub(super) struct Line_(usize, u8);
#[derive(Component)]
pub(super) struct Warning;
#[derive(Component)]
pub(super) struct WarningText;

/// Everything that's been put out for this raid.
#[derive(Component)]
pub(super) struct Put;
/// The smoke or the lamp at a way out.
#[derive(Component)]
pub(super) struct Sign(u8);
/// The lamp on a switch, by the way out it's for.
#[derive(Component)]
pub(super) struct Lamp(u8);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (list, warn, stand_up, signs, switch).chain().run_if(super::online));
}

const MOST: usize = 12;

fn list(mut commands: Commands, time: Res<Time<Real>>, mut raids: ResMut<Raids>, (keys, binds, mode): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<UiMode>), you: Query<&Transform, With<Player>>, mut root: Query<&mut Visibility, With<List>>, mut lines: Query<(&Line_, &mut Text, &mut TextColor)>, mut due: Local<f32>) {
    let Ok(mut v) = root.single_mut() else {
        commands
            .spawn((List, Visibility::Hidden, Node { position_type: PositionType::Absolute, left: px(24), top: px(120), width: px(430), flex_direction: FlexDirection::Column, padding: UiRect::all(px(14)), row_gap: px(5), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.72)), Pickable::IGNORE))
            .with_children(|p| {
                p.spawn((Line_(0, 9), Text::new("WAYS OUT"), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(3.0), TextColor(ACCENT)));
                for n in 0..MOST {
                    p.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                        r.spawn((Line_(n, 0), Text::default(), fonts::bold(14.0), TextColor(INK), Node { width: px(150), flex_shrink: 0.0, ..default() }));
                        r.spawn((Line_(n, 1), Text::default(), fonts::regular(13.0), TextColor(INK), Node { width: px(56), flex_shrink: 0.0, ..default() }));
                        r.spawn((Line_(n, 2), Text::default(), fonts::regular(13.0), TextColor(INK)));
                    });
                }
            });
        return;
    };
    let playing = raids.inside && raids.arrived && !raids.dead && *mode == UiMode::Play;
    let dt = time.delta_secs();
    if playing {
        if binds.just_pressed(&keys, Action::WaysOut) {
            raids.listing = if raids.listing > 0.0 { 0.0 } else { ASKED };
        }
        raids.listing = (raids.listing - dt).max(0.0);
    }
    for w in &mut raids.ways {
        match &mut w.stands {
            Stands::Until(s) | Stands::Leaves(s) => *s = (*s - dt).max(0.0),
            _ => {}
        }
    }
    v.set_if_neq(if playing && raids.listing > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    *due -= dt;
    if !playing || raids.listing <= 0.0 || *due > 0.0 {
        return;
    }
    *due = 0.25;
    let Ok(at) = you.single().map(|t| t.translation.xz()) else { return };
    let mut all: Vec<&Way> = raids.ways.iter().collect();
    all.sort_by(|a, b| a.at().distance(at).total_cmp(&b.at().distance(at)));
    let outs = &raids.ground().outs;
    for (l, mut text, mut colour) in &mut lines {
        if l.1 == 9 {
            continue;
        }
        let (words, c) = match all.get(l.0) {
            None => (String::new(), INK),
            Some(w) => match l.1 {
                0 => (outs[w.n as usize].name.clone(), INK),
                1 => (format!("{:.0} m", (w.at().distance(at) / 10.0).round() * 10.0), INK.with_alpha(0.7)),
                _ => says(&outs[w.n as usize].how, w.stands),
            },
        };
        if text.0 != words {
            text.0 = words;
        }
        colour.set_if_neq(TextColor(c));
    }
}

/// Off the map: how long there is to get back on it.
fn warn(mut commands: Commands, time: Res<Time<Real>>, mut raids: ResMut<Raids>, mut root: Query<&mut Visibility, With<Warning>>, mut text: Query<&mut Text, With<WarningText>>) {
    let (Ok(mut v), Ok(mut t)) = (root.single_mut(), text.single_mut()) else {
        commands.spawn((Warning, Visibility::Hidden, Node { position_type: PositionType::Absolute, top: percent(26), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|p| {
            p.spawn((Text::new("TURN BACK"), fonts::title(44.0), LetterSpacing::Px(6.0), TextColor(BAD)));
            p.spawn((WarningText, Text::default(), fonts::regular(17.0), TextColor(INK)));
        });
        return;
    };
    let dt = time.delta_secs();
    if let Some(s) = &mut raids.stray {
        *s = (*s - dt).max(0.0);
    }
    v.set_if_neq(if raids.inside && !raids.dead && raids.stray.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(s) = raids.stray {
        let words = format!("The Garrison shoots anybody who crosses the line. {:.0} seconds", s.ceil());
        if t.0 != words {
            t.0 = words;
        }
    }
}

/// Put something at every way out and switch: a post with a lamp on it, smoke where there might be
/// some, and a box on a pole to throw.
fn stand_up(mut commands: Commands, raids: Res<Raids>, (terrain, world): (Option<Res<Terrain>>, Res<WorldAssets>), mut meshes: ResMut<Assets<Mesh>>, (mut mats, mut smokes): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<FireMaterial>>), there: Query<Entity, With<Put>>) {
    let Some(terrain) = terrain else { return };
    if !raids.inside {
        for e in &there {
            commands.entity(e).despawn();
        }
        return;
    }
    if !there.is_empty() || raids.ways.is_empty() {
        return;
    }
    let steel = mats.add(StandardMaterial { base_color: Color::srgb(0.20, 0.21, 0.20), perceptual_roughness: 0.6, metallic: 0.5, ..default() });
    let board = mats.add(StandardMaterial { base_color: Color::srgb(0.15, 0.40, 0.21), perceptual_roughness: 0.75, ..default() });
    let yellow = mats.add(StandardMaterial { base_color: Color::srgb(0.78, 0.55, 0.06), perceptual_roughness: 0.7, ..default() });
    let (pole, band, plate, bulb) = (meshes.add(Cylinder::new(0.05, 2.6)), meshes.add(Cylinder::new(0.056, 0.26)), meshes.add(Cuboid::new(1.9, 0.42, 0.04)), meshes.add(Sphere::new(0.09)));
    let on = |p: Vec2| Vec3::new(p.x, terrain.height(p.x, p.y), p.y);
    let mid = raids.ground().round().0;
    for w in &raids.ways {
        let e = &raids.ground().outs[w.n as usize];
        let at = on(w.at());
        // (Facing whoever's coming to it.)
        let turn = Transform::from_translation(at).looking_at(Vec3::new(mid.x, at.y, mid.y), Vec3::Y);
        let lamp = mats.add(StandardMaterial { base_color: Color::BLACK, ..default() });
        commands.spawn((Put, Name::new("Way out"), turn, Visibility::default())).with_children(|p| {
            // Two banded posts with a board across the top, and a lamp on each.
            for x in [-0.95, 0.95] {
                p.spawn((Mesh3d(pole.clone()), MeshMaterial3d(steel.clone()), Transform::from_xyz(x, 1.3, 0.0)));
                for n in 0..4 {
                    p.spawn((Mesh3d(band.clone()), MeshMaterial3d(yellow.clone()), Transform::from_xyz(x, 0.3 + 0.52 * n as f32, 0.0)));
                }
                p.spawn((Sign(w.n), Mesh3d(bulb.clone()), MeshMaterial3d(lamp.clone()), Transform::from_xyz(x, 2.68, 0.0)));
            }
            p.spawn((Mesh3d(plate.clone()), MeshMaterial3d(board.clone()), Transform::from_xyz(0.0, 2.3, -0.06)));
        });
        if matches!(e.how, How::Chance(_)) {
            commands.spawn((
                Put,
                Sign(w.n),
                Mesh3d(world.fire.card.clone()),
                MeshMaterial3d(smokes.add(FireMaterial::column(w.n as f32 * 1.7, Vec2::new(9.0, 22.0)))),
                Transform::from_translation(at + turn.right() * 1.6),
                crate::fire::reach(24.0),
                bevy::camera::visibility::NoAutoAabb,
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
        if let How::Switch(s) = e.how {
            let at = on(s);
            let lamp = mats.add(StandardMaterial { base_color: Color::BLACK, ..default() });
            commands.spawn((Put, Name::new("Switch"), Transform::from_translation(at).looking_at(Vec3::new(mid.x, at.y, mid.y), Vec3::Y), Visibility::default())).with_children(|p| {
                p.spawn((Mesh3d(meshes.add(Cylinder::new(0.05, 1.6))), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.0, 0.8, 0.0)));
                p.spawn((Mesh3d(meshes.add(Cuboid::new(0.46, 0.62, 0.22))), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.0, 1.42, -0.1)));
                p.spawn((Mesh3d(meshes.add(Cuboid::new(0.05, 0.24, 0.05))), MeshMaterial3d(board.clone()), Transform::from_xyz(0.27, 1.45, -0.12)));
                p.spawn((Lamp(w.n), Mesh3d(bulb.clone()), MeshMaterial3d(lamp), Transform::from_xyz(0.0, 1.62, -0.22)));
            });
        }
    }
}

/// Lamps and smoke, as each of them is just now.
#[allow(clippy::type_complexity)]
fn signs(raids: Res<Raids>, clock: Res<DayClock>, (mut mats, mut smokes): (ResMut<Assets<StandardMaterial>>, ResMut<Assets<FireMaterial>>), lamps: Query<(Option<&Sign>, Option<&Lamp>, &MeshMaterial3d<StandardMaterial>)>, mut smoke: Query<(&Sign, &MeshMaterial3d<FireMaterial>, &mut Visibility)>, mut was: Local<Vec<(u8, std::mem::Discriminant<Stands>)>>) {
    let now: Vec<_> = raids.ways.iter().map(|w| (w.n, std::mem::discriminant(&w.stands))).collect();
    let stands = |n: u8| raids.ways.iter().find(|w| w.n == n).map_or(Stands::Gone, |w| w.stands);
    let glow = |s: Stands| match s {
        Stands::Open | Stands::Leaves(_) => LinearRgba::rgb(0.4, 6.0, 0.8),
        Stands::Unsure | Stands::Dark | Stands::Until(_) => LinearRgba::rgb(5.0, 2.4, 0.2),
        Stands::Shut | Stands::Gone => LinearRgba::rgb(4.0, 0.2, 0.1),
    };
    // (They're new the first few frames of every raid, and there's never more than a couple of dozen.)
    let fresh = lamps.iter().any(|(_, _, m)| mats.get(&m.0).is_some_and(|m| m.emissive == LinearRgba::BLACK));
    if *was != now || fresh {
        *was = now;
        for (sign, lamp, m) in &lamps {
            let c = match (sign, lamp) {
                (Some(s), _) => glow(stands(s.0)),
                (_, Some(l)) => if stands(l.0) == Stands::Dark { LinearRgba::rgb(4.0, 0.2, 0.1) } else { LinearRgba::rgb(0.4, 6.0, 0.8) },
                _ => continue,
            };
            if let Some(mut m) = mats.get_mut(&m.0) {
                m.emissive = c;
            }
        }
    }
    let day = (clock.sun_height() * 2.2 + 0.25).clamp(0.0, 1.0);
    for (s, m, mut v) in &mut smoke {
        let show = stands(s.0) == Stands::Open;
        if v.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden }) && show && let Some(mut m) = smokes.get_mut(&m.0) {
            m.tint(Vec3::new(0.10, 0.62, 0.16) * (0.02 + 0.98 * day), 0.92);
        }
    }
}

/// By a switch that hasn't been thrown: say so, and throw it when asked.
fn switch(line: Option<Res<Line>>, (keys, binds, mode): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<UiMode>), mut raids: ResMut<Raids>, you: Query<&Transform, With<Player>>) {
    let at = you.single().map_or(Vec2::MAX, |t| t.translation.xz());
    let near = raids.inside && raids.arrived && !raids.dead && *mode == UiMode::Play && raids.ways.iter().any(|w| w.stands == Stands::Dark && matches!(raids.ground().outs[w.n as usize].how, How::Switch(s) if s.distance(at) < REACH));
    let say = near.then(|| format!("{}: throw the switch", key_name(binds.key(Action::Interact))));
    if raids.prompt != say {
        raids.prompt = say;
    }
    if near && binds.just_pressed(&keys, Action::Interact) && let Some(line) = line {
        ask(&line, &Ask::Throw);
    }
}

/// What to mark on the maps: every way out you've been given, or all of them on a map you're only
/// thinking of going to.
pub fn marks(raids: &Raids) -> Vec<(Vec2, &'static str, Color)> {
    if raids.inside {
        let outs = &raids.ground().outs;
        return raids.ways.iter().map(|w| (w.at(), outs[w.n as usize].name.as_str(), says(&outs[w.n as usize].how, w.stands).1)).collect();
    }
    let Some((map, is)) = raids.choosing else { return Vec::new() };
    GROUNDS[map as usize].outs.iter().filter(|e| e.who.is_none_or(|w| w == is) && (is == As::Yourself || e.who.is_some() || e.how.sure() || e.how == How::Light)).map(|e| (e.at, e.name.as_str(), if e.how.sure() { GOOD } else { MAYBE })).collect()
}
