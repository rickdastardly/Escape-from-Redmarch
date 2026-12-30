//! Spoken lines and subtitles.
//!
//! Every line is voiced offline, after recordings of real people (CREDITS.md), by `tools/make_voices.py`, which writes
//! `assets/voices/<id>.ogg` and a manifest (`id|seconds|text`) that is compiled in here for
//! subtitles and timing. The audio loads at runtime from `assets/voices`.
//!
//! `Say` plays a line. Dialogue (people talking to you, the radio, task briefings) takes turns:
//! a new line cuts off the one before and shows its subtitle. Scav callouts play in 3D at the
//! scav, overlap freely, and have no subtitle.

use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};
use std::collections::HashMap;
use std::sync::OnceLock;

const MANIFEST: &str = include_str!("../assets/voices/manifest.txt");

/// (seconds, text) for each line id.
fn manifest() -> &'static HashMap<&'static str, (f32, &'static str)> {
    static M: OnceLock<HashMap<&'static str, (f32, &'static str)>> = OnceLock::new();
    M.get_or_init(|| {
        MANIFEST
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, '|');
                let (id, secs, text) = (p.next()?, p.next()?, p.next()?);
                Some((id, (secs.parse().ok()?, text)))
            })
            .collect()
    })
}

/// How long a line runs, and what it says.
pub fn line(id: &str) -> Option<(f32, &'static str)> {
    manifest().get(id).copied()
}

pub fn exists(id: &str) -> bool {
    manifest().contains_key(id)
}

/// Play a line. `who` is the name shown on the subtitle ("" for the narrator).
#[derive(Message, Clone)]
pub struct Say {
    pub id: String,
    pub who: &'static str,
    /// A scav callout, played in 3D at this point, no subtitle, never cuts dialogue.
    pub at: Option<Vec3>,
}

impl Say {
    pub fn line(id: impl Into<String>, who: &'static str) -> Self {
        Say { id: id.into(), who, at: None }
    }
}

/// The dialogue line playing now.
#[derive(Resource, Default)]
pub struct Speaking {
    pub entity: Option<Entity>,
    pub who: &'static str,
    pub text: &'static str,
    pub left: f32,
}

#[derive(Component)]
struct Subtitle;

/// The strip across the screen it's in the middle of.
#[derive(Component)]
struct SubtitleRow;

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Say>().init_resource::<Speaking>().add_systems(Startup, spawn_subtitle).add_systems(Update, (barks, play, subtitle).chain());
    }
}

fn spawn_subtitle(mut commands: Commands) {
    commands
        .spawn((SubtitleRow, Node { position_type: PositionType::Absolute, bottom: px(196), width: percent(100), justify_content: JustifyContent::Center, ..default() }, GlobalZIndex(40), Pickable::IGNORE))
        .with_children(|p| {
            p.spawn((
                Subtitle,
                Text::new(""),
                crate::hud::font(19.0),
                TextColor(Color::srgb(0.95, 0.93, 0.86)),
                TextLayout::justify(Justify::Center),
                Node { max_width: px(900), padding: UiRect::axes(px(16), px(8)), ..default() },
                BackgroundColor(Color::NONE),
                Visibility::Hidden,
            ));
        });
}

fn play(mut commands: Commands, mut said: MessageReader<Say>, server: Res<AssetServer>, mut speaking: ResMut<Speaking>, time: Res<Time<Real>>, settings: Res<crate::settings::Settings>, ear: Query<&GlobalTransform, With<bevy::audio::SpatialListener>>) {
    speaking.left -= time.delta_secs();
    for s in said.read() {
        let Some((secs, text)) = line(&s.id) else {
            warn!("no voice line {}", s.id);
            continue;
        };
        let clip = server.load(format!("voices/{}.ogg", s.id));
        if let Some(at) = s.at {
            // Like the game's other sounds: placed a metre away in the true direction so it pans,
            // with our own gentle falloff (rodio's inverse square is far too steep).
            let Ok(ear) = ear.single() else { continue };
            let d = at - ear.translation();
            let vol = 1.4 * settings.mix[3] * (1.0 - d.length() / 80.0).clamp(0.12, 1.0);
            let tr = Transform::from_translation(ear.translation() + d.normalize_or_zero());
            commands.spawn((AudioPlayer::new(clip), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(vol), spatial: true, ..default() }, tr));
            continue;
        }
        if let Some(e) = speaking.entity.take() {
            if let Ok(mut ec) = commands.get_entity(e) {
                ec.despawn();
            }
        }
        let e = commands.spawn((AudioPlayer::new(clip), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(settings.mix[3]), ..default() })).id();
        *speaking = Speaking { entity: Some(e), who: s.who, text, left: secs + 0.4 };
    }
}

/// Stop whatever dialogue is playing (skipping a cutscene, leaving a conversation).
pub fn hush(commands: &mut Commands, speaking: &mut Speaking) {
    if let Some(e) = speaking.entity.take() {
        if let Ok(mut ec) = commands.get_entity(e) {
            ec.despawn();
        }
    }
    speaking.left = 0.0;
}

fn subtitle(speaking: Res<Speaking>, menu: Res<crate::menu::Menu>, mode: Res<crate::UiMode>, build: Res<crate::building::BuildState>, mut row: Query<&mut Node, With<SubtitleRow>>, mut q: Query<(&mut Text, &mut Visibility, &mut BackgroundColor), With<Subtitle>>) {
    // The intro draws its own subtitles inside the letterbox, and a task on offer has the words in
    // its window.
    let show = speaking.left > 0.0 && *mode != crate::UiMode::Talk && menu.screen != crate::menu::Screen::Intro;
    // (Clear of the build menu while that's up.)
    let up = px(if build.active { 292.0 } else { 196.0 });
    for mut n in &mut row {
        if n.bottom != up {
            n.bottom = up;
        }
    }
    for (mut t, mut v, mut bg) in &mut q {
        *v = if show { Visibility::Inherited } else { Visibility::Hidden };
        if show {
            let s = if speaking.who.is_empty() { speaking.text.to_string() } else { format!("{}:  {}", speaking.who, speaking.text) };
            if t.0 != s {
                t.0 = s;
            }
            bg.0 = Color::srgba(0.0, 0.0, 0.0, 0.45);
        }
    }
}

/// The eight people who voice everyone that fights (`FIGHTERS` in tools/make_voices.py).
const VOICES: [char; 8] = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];

/// How many ways each of them has of saying each kind of thing (assets/voices/barks.txt), and how
/// much it matters: the last breath of one man isn't talked over by another who's reloading.
fn bark(kind: &str) -> (u32, u8) {
    match kind {
        "die" => (2, 5),
        "hit" => (3, 4),
        "down" => (3, 4),
        "nade" => (2, 4),
        "spot" => (3, 3),
        "search" => (3, 2),
        "throw" | "reload" | "rush" | "flank" | "heal" | "pin" => (2, 2),
        "chat" => (4, 0),
        _ => (0, 0),
    }
}

/// How far off somebody muttering can be heard, and how long a group goes between remarks.
const EARSHOT: f32 = 24.0;
const QUIET: std::ops::Range<f32> = 14.0..38.0;

/// Scavs call out: when they spot you, lose you, get hit, or see one of their own go down. Each has
/// a voice of their own from start to finish. Two can shout over each other, as people do, but no
/// more: a firefight isn't a choir. Left alone, they talk among themselves.
#[allow(clippy::type_complexity)]
fn barks(
    time: Res<Time>,
    menu: Res<crate::menu::Menu>,
    mut scavs: Query<(Entity, &mut crate::ai::Scav, &GlobalTransform)>,
    ear: Query<&GlobalTransform, With<bevy::audio::SpatialListener>>,
    mut seen: Local<HashMap<Entity, (crate::ai::Mode, f32, bool)>>,
    // Until the next one that can wait, until somebody mutters something, and what each voice said
    // last.
    (mut wait, mut idle, mut last): (Local<f32>, Local<f32>, Local<HashMap<(char, &'static str), u32>>),
    mut say: MessageWriter<Say>,
) {
    use crate::ai::Mode;
    use rand::Rng;
    if !menu.started {
        return;
    }
    *wait -= time.delta_secs();
    *idle -= time.delta_secs();
    let mut rng = rand::rng();
    let ear = ear.single().map(|e| e.translation()).ok();
    let mut heard: Vec<(&'static str, Entity, Vec3, bool)> = Vec::new();
    let mut fallen = Vec::new();
    for (e, mut s, gt) in &mut scavs {
        let at = gt.translation() + Vec3::Y * 1.6;
        // (Read first, so a scav with nothing to say isn't marked as changed.)
        let shout = if s.shout.is_some() { s.shout.take() } else { None };
        let Some((mode, hp, dead)) = seen.insert(e, (s.mode, s.hp, s.dead)) else { continue };
        let boss = s.role == crate::ai::Role::Sexton;
        let line = if s.dead && !dead {
            fallen.push(at);
            // Not everyone gets a last word.
            (!boss && hp > 0.0 && rng.random::<f32>() < 0.45).then_some("die")
        } else if s.dead {
            None
        } else if s.hp < hp {
            Some("hit")
        } else if s.mode == Mode::Engage && mode != Mode::Engage {
            Some("spot")
        } else if s.mode == Mode::Search && mode == Mode::Engage {
            Some("search")
        } else {
            // The Sexton doesn't explain himself.
            shout.filter(|_| !boss)
        };
        if let Some(l) = line {
            heard.push((l, e, at, boss));
        }
    }
    // Someone nearby shouts when a scav goes down.
    for at in fallen {
        if let Some((e, _, gt)) = scavs.iter().filter(|(_, s, gt)| !s.dead && s.role != crate::ai::Role::Sexton && gt.translation().distance(at) < 45.0).min_by(|a, b| a.2.translation().distance(at).total_cmp(&b.2.translation().distance(at))) {
            heard.push(("down", e, gt.translation() + Vec3::Y * 1.6, false));
        }
    }
    seen.retain(|e, _| scavs.contains(*e));
    // All quiet: somebody near enough to hear says something to whoever they're with.
    if heard.is_empty() && *idle <= 0.0 {
        let calm = scavs.iter().filter(|(_, s, _)| !s.dead && s.role != crate::ai::Role::Sexton && matches!(s.mode, Mode::Idle | Mode::Patrol));
        if let Some((e, _, gt)) = ear.and_then(|ear| calm.map(|c| (c.2.translation().distance(ear), c)).filter(|c| c.0 < EARSHOT).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)) {
            heard.push(("chat", e, gt.translation() + Vec3::Y * 1.6, false));
        }
        *idle = rng.random_range(QUIET);
    }
    heard.sort_by_key(|h| std::cmp::Reverse(bark(h.0).1));
    for (kind, e, at, boss) in heard.into_iter().take(2) {
        let (n, weight) = bark(kind);
        // Being hit and losing a mate are always shouted; the rest wait their turn.
        if *wait > 0.0 && weight < 4 {
            continue;
        }
        // The Sexton has his own things to say.
        if boss {
            if matches!(kind, "spot" | "hit" | "search") {
                say.write(Say { id: format!("sexton_{kind}_{}", rng.random_range(1..=2)), who: "", at: Some(at) });
                *wait = 2.5;
            }
            continue;
        }
        let who = VOICES[e.index_u32() as usize % VOICES.len()];
        // Never the same words twice running.
        let was = last.get(&(who, kind)).copied().unwrap_or(0);
        let mut take = rng.random_range(1..=n);
        if take == was {
            take = take % n + 1;
        }
        last.insert((who, kind), take);
        say.write(Say { id: format!("bark_{who}_{kind}_{take}"), who: "", at: Some(at) });
        *wait = 1.7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Mode, Scav};

    fn said(app: &mut App) -> Vec<String> {
        app.world_mut().resource_mut::<Messages<Say>>().drain().map(|s| s.id).collect()
    }

    #[test]
    fn scavs_call_out() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_message::<Say>().insert_resource(crate::menu::Menu::playing()).add_systems(Update, barks);
        let a = app.world_mut().spawn((Scav::new(Vec3::ZERO, crate::items::ItemId::Rifle, false), GlobalTransform::default())).id();
        let b = app.world_mut().spawn((Scav::new(Vec3::X * 5.0, crate::items::ItemId::Rifle, false), GlobalTransform::from_translation(Vec3::X * 5.0))).id();
        app.update();
        assert!(said(&mut app).is_empty(), "nothing to say on first sight");

        // Spots you.
        app.world_mut().get_mut::<Scav>(a).unwrap().mode = Mode::Engage;
        app.update();
        let l = said(&mut app);
        assert_eq!(l.len(), 1);
        assert!(l[0].contains("_spot_"), "{l:?}");

        // Hit: always heard, even right after another callout.
        app.world_mut().get_mut::<Scav>(a).unwrap().hp -= 30.0;
        app.update();
        let l = said(&mut app);
        assert!(l.len() == 1 && l[0].contains("_hit_"), "{l:?}");

        // Dies: the one nearby shouts.
        app.world_mut().get_mut::<Scav>(a).unwrap().dead = true;
        app.update();
        let l = said(&mut app);
        assert!(l.iter().any(|l| l.contains("_down_")) && l.len() <= 2, "{l:?}");
        let _ = b;

        // Every callout the system can pick has a recorded line.
        for who in VOICES {
            for kind in ["die", "hit", "down", "nade", "spot", "search", "throw", "reload", "rush", "flank", "heal", "pin", "chat"] {
                for i in 1..=bark(kind).0 {
                    assert!(super::line(&format!("bark_{who}_{kind}_{i}")).is_some(), "bark_{who}_{kind}_{i} has no recording");
                }
            }
        }
    }
}
