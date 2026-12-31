//! What you say to yourself: under your breath as you change a magazine, out loud when you're hit.
//! Two voices to choose between, or none (SETTINGS, SOUND). The lines are assets/voices/yourself.txt,
//! said by `tools/make_yourself.py`. Nobody else hears them.

use crate::{
    ai::Scav,
    audio::{Sfx, SfxKind},
    deeds::Deed,
    grenade::Live,
    health::{Bleed, Body},
    items::{Inventory, LoadTier, Rarity},
    physics::Colliders,
    player::{Player, PlayerCamera, Vitals},
    settings::Settings,
    sky::DayClock,
    terrain::Terrain,
    voice::Speaking,
    weapons::Hands,
};
use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};
use rand::Rng;

/// Something to say: how many ways there are of saying it, how often it's worth saying (seconds at
/// least, and the chance each time), and how much it matters.
struct Line {
    kind: &'static str,
    ways: u32,
    gap: f32,
    odds: f64,
    weight: u8,
}

const fn l(kind: &'static str, ways: u32, gap: f32, odds: f64, weight: u8) -> Line {
    Line { kind, ways, gap, odds, weight }
}

const LINES: [Line; 18] = [
    l("nade", 2, 5.0, 1.0, 9),
    l("bad", 2, 45.0, 1.0, 8),
    l("hit", 3, 9.0, 0.7, 7),
    l("broken", 2, 30.0, 1.0, 7),
    l("bleed", 2, 40.0, 0.8, 6),
    l("jam", 2, 12.0, 0.8, 6),
    l("dry", 2, 12.0, 0.7, 5),
    l("last", 2, 40.0, 1.0, 5),
    l("reload", 3, 14.0, 0.55, 4),
    l("kill", 4, 16.0, 0.6, 4),
    l("spot", 2, 90.0, 0.6, 3),
    l("patched", 2, 60.0, 0.6, 3),
    l("find", 2, 240.0, 0.8, 2),
    l("hungry", 2, 420.0, 1.0, 1),
    l("thirsty", 2, 420.0, 1.0, 1),
    l("heavy", 2, 300.0, 1.0, 1),
    l("dark", 1, 600.0, 0.6, 1),
    l("dawn", 1, 600.0, 0.8, 1),
];

/// Seconds from one thing to the next.
const BREATHER: f32 = 2.2;

#[derive(Default)]
struct Mouth {
    said: [f32; LINES.len()],
    last: [u32; LINES.len()],
    /// Till you've finished, and what you're saying.
    busy: f32,
    weight: u8,
    now: Option<Entity>,
    /// How things were a moment ago.
    was: Option<Was>,
}

#[derive(Clone, PartialEq)]
struct Was {
    reload: bool,
    jam: bool,
    bleeds: bool,
    broken: usize,
    low: bool,
    hungry: bool,
    thirsty: bool,
    heavy: bool,
    dark: bool,
    dawn: bool,
    /// Changing to the last magazine there is with anything in it.
    last: bool,
    /// Somebody in your sights who hasn't been fought yet.
    sighted: bool,
    nades: bool,
    fighting: bool,
}

/// What's worth remarking on in the difference between two moments.
fn remarks(was: &Was, is: &Was) -> impl Iterator<Item = &'static str> {
    [
        (is.nades && !was.nades, "nade"),
        (is.low && !was.low, "bad"),
        (is.broken > was.broken, "broken"),
        (is.bleeds && !was.bleeds, "bleed"),
        (is.jam && !was.jam, "jam"),
        (is.reload && !was.reload && is.fighting, "reload"),
        (is.last && !was.last && is.fighting, "last"),
        (is.sighted && !was.sighted && !is.fighting, "spot"),
        (is.hungry && !was.hungry, "hungry"),
        (is.thirsty && !was.thirsty, "thirsty"),
        (is.heavy && !was.heavy, "heavy"),
        (is.dark && !was.dark, "dark"),
        (is.dawn && !was.dawn, "dawn"),
    ]
    .into_iter()
    .filter_map(|(yes, kind)| yes.then_some(kind))
}

#[allow(clippy::too_many_arguments)]
fn speak(
    mut commands: Commands,
    mut mouth: Local<Mouth>,
    mut deeds: MessageReader<Deed>,
    (time, settings, server, speaking, menu): (Res<Time>, Res<Settings>, Res<AssetServer>, Res<Speaking>, Res<crate::menu::Menu>),
    (hands, body, vitals, inv, clock): (Res<Hands>, Res<Body>, Res<Vitals>, Res<Inventory>, Res<DayClock>),
    (me, eye, scavs): (Query<&Transform, With<Player>>, Query<&GlobalTransform, With<PlayerCamera>>, Query<(&GlobalTransform, &Scav)>),
    (colliders, terrain, mut clicks): (Res<Colliders>, Res<Terrain>, MessageReader<Sfx>),
    nades: Query<(&GlobalTransform, &Live)>,
    mut hot: Local<f32>,
) {
    let dt = time.delta_secs();
    let Ok(at) = me.single().map(|t| t.translation) else { return };
    *hot -= dt;
    mouth.busy -= dt;
    for s in &mut mouth.said {
        *s += dt;
    }
    let mut wants: Vec<&'static str> = Vec::new();
    for d in deeds.read() {
        match d {
            Deed::Shot(_) => *hot = 12.0,
            Deed::Hurt(n) if *n > 6.0 => {
                *hot = 12.0;
                wants.push("hit");
            }
            Deed::Downed { .. } => wants.push("kill"),
            Deed::Treated => wants.push("patched"),
            Deed::Found(Rarity::Rare) => wants.push("find"),
            _ => {}
        }
    }
    let gun = inv.hand_item();
    // (A click with a round stuck is a jam, and says so itself.)
    if clicks.read().any(|s| matches!(s.kind, SfxKind::DryFire)) && !hands.jam && *hot > 0.0 && gun.is_some_and(|g| g.loaded == 0 && crate::guns::capacity(g).is_some()) {
        wants.push("dry");
    }
    let hour = clock.t * 24.0;
    let is = Was {
        reload: hands.reload.is_some(),
        jam: hands.jam,
        bleeds: body.bleeding() != Bleed::None,
        broken: body.parts.iter().filter(|p| p.broken).count(),
        low: body.overall() < 35.0,
        hungry: vitals.energy < 22.0,
        thirsty: vitals.hydration < 22.0,
        heavy: matches!(inv.load().tier(), LoadTier::Overloaded | LoadTier::Critical),
        dark: (20.5..24.0).contains(&hour),
        dawn: (5.5..8.0).contains(&hour),
        // (The one going in is still in your bags as you start.)
        last: hands.new_mag.is_some() && gun.is_some_and(|g| crate::mags::spares(&inv, g).iter().filter(|m| m.0 > 0).count() == 1),
        sighted: hands.ads > 0.8 && eye.single().is_ok_and(|e| in_sights(e, &scavs, &colliders, &terrain)),
        nades: nades.iter().any(|(t, n)| n.kind == crate::items::ItemId::FragGrenade && !n.mine() && t.translation().distance(at) < 11.0),
        fighting: *hot > 0.0,
    };
    // (Loading a save isn't news.)
    if let Some(was) = mouth.was.replace(is.clone()).filter(|_| menu.started) {
        wants.extend(remarks(&was, &is));
    }
    if settings.own_voice == 0 || vitals.health <= 0.0 || !menu.started {
        return;
    }
    // The thing that matters most.
    let mut rng = rand::rng();
    let pick = LINES.iter().enumerate().filter(|(i, l)| wants.contains(&l.kind) && mouth.said[*i] >= l.gap && (mouth.busy <= 0.0 || l.weight > mouth.weight + 1)).max_by_key(|(_, l)| l.weight);
    let Some((i, l)) = pick.filter(|(_, l)| speaking.left <= 0.0 || l.weight >= 7) else { return };
    if !rng.random_bool(l.odds) {
        // Not this time, nor in a moment either.
        mouth.said[i] = l.gap * 0.5;
        return;
    }
    let mut n = rng.random_range(1..=l.ways);
    if n == mouth.last[i] && l.ways > 1 {
        n = n % l.ways + 1;
    }
    let id = id(settings.own_voice, l.kind, n);
    let Some((secs, _)) = crate::voice::line(&id) else { return };
    if let Some(mut e) = mouth.now.take().and_then(|e| commands.get_entity(e).ok()) {
        e.despawn();
    }
    let vol = if l.weight >= 7 { 0.95 } else { 0.6 } * settings.mix[3];
    mouth.now = Some(commands.spawn((AudioPlayer::new(server.load(format!("voices/{id}.ogg"))), PlaybackSettings { mode: PlaybackMode::Once, volume: Volume::Linear(vol), ..default() })).id());
    (mouth.said[i], mouth.last[i], mouth.busy, mouth.weight) = (0.0, n, secs + BREATHER, l.weight);
}

/// Whether there's somebody alive close to the middle of your sights, with nothing in the way.
fn in_sights(eye: &GlobalTransform, scavs: &Query<(&GlobalTransform, &Scav)>, colliders: &Colliders, terrain: &Terrain) -> bool {
    let (from, ahead) = (eye.translation(), eye.forward());
    scavs.iter().filter(|(_, s)| !s.dead && !s.follows && s.keeps.is_none()).any(|(t, _)| {
        let chest = t.translation() + Vec3::Y * 1.2;
        let to = chest - from;
        (12.0..220.0).contains(&to.length()) && ahead.dot(to.normalize_or_zero()) > 0.9985 && crate::ai::line_of_sight(from, chest, colliders, terrain)
    })
}

pub fn id(voice: u8, kind: &str, n: u32) -> String {
    format!("you_{}_{kind}_{n}", if voice == 2 { 'b' } else { 'a' })
}

pub struct YourselfPlugin;

impl Plugin for YourselfPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, speak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theres_a_recording_of_everything_you_might_say() {
        for l in &LINES {
            for v in 1..=2 {
                for n in 1..=l.ways {
                    let id = id(v, l.kind, n);
                    assert!(crate::voice::exists(&id), "no words for {id}");
                    assert!(std::path::Path::new(&format!("assets/voices/{id}.ogg")).exists(), "no recording of {id}");
                }
            }
        }
    }

    #[test]
    fn you_only_remark_on_what_changes() {
        let calm = Was { reload: false, jam: false, bleeds: false, broken: 0, low: false, hungry: false, thirsty: false, heavy: false, dark: false, dawn: false, last: false, sighted: false, nades: false, fighting: false };
        assert_eq!(remarks(&calm, &calm).count(), 0);
        let cut = Was { bleeds: true, ..calm.clone() };
        assert_eq!(remarks(&calm, &cut).collect::<Vec<_>>(), ["bleed"]);
        assert_eq!(remarks(&cut, &cut).count(), 0);
        // Changing a magazine in peace and quiet goes unsaid.
        assert_eq!(remarks(&calm, &Was { reload: true, ..calm.clone() }).count(), 0);
        assert_eq!(remarks(&calm, &Was { reload: true, fighting: true, ..calm.clone() }).collect::<Vec<_>>(), ["reload"]);
        // Somebody in your sights is news until the shooting starts.
        assert_eq!(remarks(&calm, &Was { sighted: true, ..calm.clone() }).collect::<Vec<_>>(), ["spot"]);
        assert_eq!(remarks(&calm, &Was { sighted: true, fighting: true, ..calm.clone() }).count(), 0);
    }
}
