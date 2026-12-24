//! Spoken lines and subtitles.
//!
//! Every line is voiced offline with Kokoro (Apache 2.0) by `tools/make_voices.py`, which writes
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

#[cfg(test)]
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

pub struct VoicePlugin;

impl Plugin for VoicePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Say>().init_resource::<Speaking>().add_systems(Startup, spawn_subtitle).add_systems(Update, (barks, play, subtitle).chain());
    }
}

fn spawn_subtitle(mut commands: Commands) {
    commands
        .spawn((Node { position_type: PositionType::Absolute, bottom: px(196), width: percent(100), justify_content: JustifyContent::Center, ..default() }, GlobalZIndex(40), Pickable::IGNORE))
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

fn subtitle(speaking: Res<Speaking>, menu: Res<crate::menu::Menu>, mode: Res<crate::UiMode>, mut q: Query<(&mut Text, &mut Visibility, &mut BackgroundColor), With<Subtitle>>) {
    // The intro draws its own subtitles inside the letterbox, and a task on offer has the words in
    // its window.
    let show = speaking.left > 0.0 && *mode != crate::UiMode::Talk && menu.screen != crate::menu::Screen::Intro;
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

/// Scavs call out: when they spot you, lose you, get hit, or see one of their own go down.
/// One callout at a time, so a firefight doesn't turn into a choir.
#[allow(clippy::type_complexity)]
fn barks(
    time: Res<Time>,
    menu: Res<crate::menu::Menu>,
    mut scavs: Query<(Entity, &mut crate::ai::Scav, &GlobalTransform)>,
    mut seen: Local<HashMap<Entity, (crate::ai::Mode, f32, bool)>>,
    mut wait: Local<f32>,
    mut say: MessageWriter<Say>,
) {
    use crate::ai::Mode;
    use rand::Rng;
    if !menu.started {
        return;
    }
    *wait -= time.delta_secs();
    let mut rng = rand::rng();
    let mut pick: Option<(&'static str, usize, Vec3)> = None;
    let mut boss = false;
    let mut fallen = Vec::new();
    for (e, mut s, gt) in &mut scavs {
        let at = gt.translation() + Vec3::Y * 1.6;
        // (Read first, so a scav with nothing to say isn't marked as changed.)
        let shout = if s.shout.is_some() { s.shout.take() } else { None };
        let Some((mode, hp, dead)) = seen.insert(e, (s.mode, s.hp, s.dead)) else { continue };
        let line = if s.dead && !dead {
            fallen.push(at);
            None
        } else if s.dead {
            None
        } else if s.hp < hp {
            Some(("scav_hit", 3))
        } else if s.mode == Mode::Engage && mode != Mode::Engage {
            Some(("scav_spot", 3))
        } else if s.mode == Mode::Search && mode == Mode::Engage {
            Some(("scav_search", 3))
        } else {
            // The Sexton doesn't explain himself.
            shout.filter(|_| s.role != crate::ai::Role::Sexton).map(|l| (l, if matches!(l, "scav_reload" | "scav_rush") { 3 } else { 2 }))
        };
        if let Some((l, n)) = line {
            // Getting hit beats everything else.
            if pick.is_none() || l == "scav_hit" {
                pick = Some((l, n, at));
                boss = s.role == crate::ai::Role::Sexton;
            }
        }
    }
    // Someone nearby shouts when a scav goes down.
    for at in fallen {
        if let Some((_, _, gt)) = scavs.iter().filter(|(_, s, gt)| !s.dead && gt.translation().distance(at) < 45.0).min_by(|a, b| a.2.translation().distance(at).total_cmp(&b.2.translation().distance(at))) {
            pick = Some(("scav_down", 2, gt.translation() + Vec3::Y * 1.6));
            boss = false;
        }
    }
    seen.retain(|e, _| scavs.contains(*e));
    let Some((line, n, at)) = pick else { return };
    // The Sexton has his own things to say.
    let (line, n) = match line {
        "scav_spot" if boss => ("sexton_spot", 2),
        "scav_hit" if boss => ("sexton_hit", 2),
        "scav_search" if boss => ("sexton_search", 2),
        l => (l, n),
    };
    // Being hit and losing a mate are always shouted; the rest wait their turn.
    if *wait > 0.0 && !matches!(line, "scav_hit" | "scav_down" | "sexton_hit" | "sexton_spot") {
        return;
    }
    let id = format!("{line}_{}", rng.random_range(1..=n));
    info!("scav callout {id}");
    say.write(Say { id, who: "", at: Some(at) });
    *wait = 2.5;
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
        assert!(l[0].starts_with("scav_spot_"), "{l:?}");

        // Hit: always heard, even right after another callout.
        app.world_mut().get_mut::<Scav>(a).unwrap().hp -= 30.0;
        app.update();
        let l = said(&mut app);
        assert!(l.len() == 1 && l[0].starts_with("scav_hit_"), "{l:?}");

        // Dies: the one nearby shouts.
        app.world_mut().get_mut::<Scav>(a).unwrap().dead = true;
        app.update();
        let l = said(&mut app);
        assert!(l.len() == 1 && l[0].starts_with("scav_down_"), "{l:?}");
        let _ = b;

        // Every callout the system can pick has a recorded line.
        for (line, n) in [("scav_spot", 3), ("scav_search", 3), ("scav_hit", 3), ("scav_down", 2), ("scav_reload", 3), ("scav_rush", 3), ("scav_flank", 2), ("scav_heal", 2), ("scav_pin", 2)] {
            for i in 1..=n {
                assert!(super::line(&format!("{line}_{i}")).is_some(), "{line}_{i} has no recording");
            }
        }
    }
}
