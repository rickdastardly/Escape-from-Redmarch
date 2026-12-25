//! Your hand throwing a grenade: it comes up into view with the pin out, winds back over your
//! shoulder the longer you hold on, and follows right through when you let go.

use crate::{
    grenade::{Arm, READY},
    guns::{ARMS, PartArt, ViewArms},
    items::ItemId,
    terrain::smoothstep as ramp,
    weapons::ViewRoot,
};
use bevy::{light::NotShadowCaster, prelude::*};

/// What the hand is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Going {
    /// Holding one, for this long.
    Holding(f32),
    /// It left the hand this long ago, after being held for that long.
    Thrown { ago: f32, held: f32 },
    /// The pin went back in this long ago.
    Away { ago: f32, held: f32 },
}

#[derive(Resource, Default)]
pub struct ThrowHand {
    pub now: Option<(ItemId, Going)>,
    /// For looking at one moment of it (`devview`).
    pub pin: Option<(ItemId, Going)>,
}

/// How long the arm takes to come through and drop out of sight.
const THROUGH: f32 = 0.42;
const AWAY: f32 = 0.25;

pub struct ThrowHandPlugin;

impl Plugin for ThrowHandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ThrowHand>().add_systems(Update, (follow, show).chain().after(crate::grenade::GrenadeSet));
    }
}

#[derive(Component)]
struct Palm;
#[derive(Component)]
struct Held(ItemId);

/// Keeps up with the grenade key.
fn follow(time: Res<Time>, arm: Res<Arm>, mut s: ResMut<ThrowHand>) {
    let dt = time.delta_secs();
    if let Some(pin) = s.pin {
        s.now = Some(pin);
    } else if let Some((id, t, _)) = arm.held {
        s.now = Some((id, Going::Holding(t)));
    } else if let Some((id, going)) = s.now {
        let next = match going {
            Going::Holding(held) if arm.threw => Going::Thrown { ago: 0.0, held },
            Going::Holding(held) => Going::Away { ago: 0.0, held },
            Going::Thrown { ago, held } => Going::Thrown { ago: ago + dt, held },
            Going::Away { ago, held } => Going::Away { ago: ago + dt, held },
        };
        let over = matches!(next, Going::Thrown { ago, .. } if ago > THROUGH) || matches!(next, Going::Away { ago, .. } if ago > AWAY);
        s.now = (!over).then_some((id, next));
    }
}

impl ThrowHand {
    /// The gun waits, out of sight, until the hand's nearly gone.
    pub fn busy(&self) -> bool {
        self.pin.is_some() || matches!(self.now, Some((_, Going::Thrown { ago, .. })) if ago < THROUGH - 0.12)
    }
}

/// Where the hand is, as you see it, and whether the grenade is still in it.
fn pose(going: Going) -> (Transform, bool) {
    let below = (Vec3::new(0.20, -0.62, -0.26), Vec3::new(-0.70, 0.10, -0.10));
    let ready = (Vec3::new(0.15, -0.175, -0.40), Vec3::new(0.12, 0.30, -0.12));
    let back = (Vec3::new(0.25, -0.035, -0.30), Vec3::new(0.80, 0.05, -0.42));
    let front = (Vec3::new(0.05, -0.02, -0.54), Vec3::new(-0.34, 0.16, 0.12));
    let done = (Vec3::new(-0.08, -0.64, -0.38), Vec3::new(-0.22, 0.42, 0.40));
    let mix = |a: (Vec3, Vec3), b: (Vec3, Vec3), k: f32| (a.0.lerp(b.0, k), a.1.lerp(b.1, k));
    let held_at = |t: f32| {
        let up = mix(below, ready, ramp(0.0, 0.24, t));
        // The weight goes back as the arm does.
        mix(up, back, ramp(0.20, READY, t))
    };
    let ((at, r), has) = match going {
        Going::Holding(t) => {
            // (It never hangs quite still.)
            let (at, r) = held_at(t);
            ((at + Vec3::new((t * 2.1).sin() * 0.0016, (t * 3.3).sin() * 0.0022, 0.0) * ramp(0.5, 1.2, t), r), true)
        }
        Going::Thrown { ago, held } => {
            let k = (ago / 0.11).min(1.0);
            // Slow to start and fastest as it lets go, then it swings on down by itself.
            let through = mix(held_at(held), front, k * k);
            (mix(through, done, ramp(0.09, THROUGH, ago)), ago < 0.02)
        }
        Going::Away { ago, held } => (mix(held_at(held), below, ramp(0.0, AWAY, ago)), true),
    };
    (Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z)), has)
}

#[allow(clippy::type_complexity)]
fn show(
    s: Res<ThrowHand>,
    mut commands: Commands,
    server: Res<AssetServer>,
    art: Res<PartArt>,
    root: Query<Entity, With<ViewRoot>>,
    sleeves: Query<&MeshMaterial3d<StandardMaterial>, With<ViewArms>>,
    mut palm: Query<(Entity, &mut Transform, &mut Visibility), (With<Palm>, Without<Held>)>,
    mut held: Query<(&Held, &mut Visibility), Without<Palm>>,
    mut made: Local<bool>,
) {
    if !*made {
        // Put away in front of the camera from the start, so nothing loads as you throw.
        let (Ok(root), Some(sleeve)) = (root.single(), sleeves.iter().next()) else { return };
        let kinds = [ItemId::FragGrenade, ItemId::SmokeGrenade];
        if kinds.iter().any(|k| art.pieces(&format!("{k:?}")).is_empty()) {
            return;
        }
        *made = true;
        let arm = server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("{ARMS}/aid_mid.glb")));
        commands.entity(root).with_children(|r| {
            r.spawn((Palm, Transform::default(), Visibility::Hidden)).with_children(|p| {
                p.spawn((Mesh3d(arm), sleeve.clone(), NotShadowCaster));
                for k in kinds {
                    p.spawn((Held(k), Transform::from_xyz(0.010, -0.026, 0.004), Visibility::Hidden)).with_children(|g| {
                        for (mesh, mat) in art.pieces(&format!("{k:?}")) {
                            g.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), NotShadowCaster));
                        }
                    });
                }
            });
        });
        return;
    }
    let Ok((_, mut t, mut v)) = palm.single_mut() else { return };
    let seen = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    v.set_if_neq(seen(s.now.is_some()));
    let Some((id, going)) = s.now else { return };
    let (at, has) = pose(going);
    *t = at;
    for (k, mut v) in &mut held {
        v.set_if_neq(seen(has && k.0 == id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It comes from below the picture and goes back there, and never jumps.
    #[test]
    fn the_arm_never_jumps() {
        let y = |g: Going| pose(g).0.translation;
        assert!(y(Going::Holding(0.0)).y < -0.5);
        for held in [0.25, 0.4, READY, 3.0] {
            assert!(y(Going::Holding(held)).distance(y(Going::Thrown { ago: 0.0, held })) < 0.006, "let go after {held}");
            assert!(y(Going::Thrown { ago: THROUGH, held }).y < -0.5 && y(Going::Away { ago: AWAY, held }).y < -0.5);
            for i in 0..420 {
                let at = |i: i32| y(Going::Thrown { ago: i as f32 / 1000.0, held });
                assert!(at(i).distance(at(i + 1)) < 0.012, "jumps {i} ms after letting go");
            }
        }
        for i in 0..2000 {
            let at = |i: i32| y(Going::Holding(i as f32 / 1000.0));
            assert!(at(i).distance(at(i + 1)) < 0.006, "jumps {i} ms in");
        }
    }
}
