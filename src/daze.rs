//! What a blast close by, or a round your helmet stopped, does to your head: things swim and
//! double, your ears go, and you're slow to turn. It passes in a few seconds.

use crate::{UiMode, audio::Ears, player::{Player, PlayerCamera}};
use bevy::{post_process::effect_stack::ChromaticAberration, prelude::*};

/// How far off a grenade still leaves you reeling, metres.
const REACH: f32 = 9.0;

/// How dazed a blast `far` metres off leaves you, with nothing between you or with something.
pub fn by_blast(far: f32, seen: bool) -> f32 {
    let near = (1.0 - far / REACH).clamp(0.0, 1.0).sqrt();
    near * if seen { 1.0 } else { 0.45 }
}

/// How dazed a round stopped by your helmet leaves you.
pub fn by_helmet(dmg: f32) -> f32 {
    (0.30 + dmg / 110.0).min(0.8)
}

/// Where your head has got to by itself: (yaw, pitch, roll), radians.
pub fn swim(t: f32, dazed: f32) -> Vec3 {
    let k = dazed * dazed * (3.0 - 2.0 * dazed);
    Vec3::new((t * 1.15).sin() * 0.022, (t * 0.83 + 1.0).sin() * 0.018, (t * 0.97 + 0.4).sin() * 0.045) * k
}

pub struct DazePlugin;

impl Plugin for DazePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, reel);
    }
}

fn reel(mut commands: Commands, time: Res<Time>, mode: Res<UiMode>, mut players: Query<&mut Player>, mut ears: ResMut<Ears>, mut cam: Query<(Entity, Option<&mut ChromaticAberration>), With<PlayerCamera>>) {
    let (Ok(mut p), Ok((cam, split))) = (players.single_mut(), cam.single_mut()) else { return };
    if p.dazed > 0.0 {
        p.dazed = if *mode == UiMode::Dead { 0.0 } else { (p.dazed - time.delta_secs() * 0.17).max(0.0) };
        ears.deaf = ears.deaf.max(0.85 * p.dazed * (1.0 - 0.5 * ears.muffs));
    }
    // Everything has two edges. (Pulsing slowly, as the blood does.)
    let want = 0.034 * p.dazed.powf(1.3) * (0.8 + 0.2 * (time.elapsed_secs() * 5.2).sin());
    match split {
        Some(mut s) if want > 0.0 => s.intensity = want,
        Some(_) => _ = commands.entity(cam).remove::<ChromaticAberration>(),
        None if want > 0.0 => _ = commands.entity(cam).insert(ChromaticAberration { intensity: want, max_samples: 12, ..default() }),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_is_bad_and_a_wall_helps() {
        assert!(by_blast(2.0, true) > 0.85 && by_blast(REACH, true) == 0.0);
        assert!(by_blast(4.0, false) < 0.5 * by_blast(4.0, true));
        assert!(by_helmet(5.0) > 0.3 && by_helmet(500.0) <= 0.8);
        assert_eq!(swim(3.0, 0.0), Vec3::ZERO);
    }
}
