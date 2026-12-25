//! Keeps what's in your hands still, however far you are from the middle of the map.
//!
//! Positions are 32-bit numbers, and eight kilometres out they only come in half-millimetre steps.
//! That's nothing on a house, but it's a pixel or two on a gun a hand's breadth from your eye, and
//! its edges crawl as you breathe. The shaders draw everything relative to the eye (see
//! `calm_shaders`), which leaves the rounding of each piece's own place. That's worked out here a
//! second time, starting from the eye instead of the middle of the map, and the difference goes
//! to the shader in the piece's tag.

use bevy::{math::Affine3A, mesh::MeshTag, prelude::*};

use crate::weapons::ViewRoot;

/// Steps of the correction, metres. (The shader has the same number.)
const STEP: f32 = 1.0 / 250_000.0;

pub struct SteadyPlugin;

impl Plugin for SteadyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, steady.after(TransformSystems::Propagate));
    }
}

/// Three ten-bit numbers, each shifted to be positive, under a bit that says they're there. (The
/// tags on people are for something else, and never have that bit: see `skin.rs`.)
fn tag(off: Vec3) -> u32 {
    let n = (off / STEP).round().clamp(Vec3::splat(-511.0), Vec3::splat(511.0)).as_ivec3();
    if n == IVec3::ZERO {
        return 0;
    }
    let part = |v: i32| (v + 512) as u32;
    1 << 30 | part(n.x) << 20 | part(n.y) << 10 | part(n.z)
}

type Piece<'a> = (&'a Transform, &'a GlobalTransform, &'a Visibility, Has<Mesh3d>, Option<&'a mut MeshTag>, Option<&'a Children>);

fn steady(mut commands: Commands, roots: Query<(Entity, &ChildOf), With<ViewRoot>>, eyes: Query<&GlobalTransform>, mut pieces: Query<Piece>) {
    for (root, on) in &roots {
        let Ok(eye) = eyes.get(on.parent()) else { continue };
        let from = eye.translation();
        let turn = Affine3A { translation: Vec3::ZERO.into(), ..eye.affine() };
        let mut todo = vec![(root, turn)];
        while let Some((e, parent)) = todo.pop() {
            let Ok((t, g, shown, is_mesh, old, children)) = pieces.get_mut(e) else { continue };
            if *shown == Visibility::Hidden {
                continue;
            }
            let exact = parent * t.compute_affine();
            if is_mesh {
                let new = tag(Vec3::from(exact.translation) - (g.translation() - from));
                match old {
                    Some(mut o) => {
                        o.set_if_neq(MeshTag::new(new));
                    }
                    None if new != 0 => {
                        commands.entity(e).insert(MeshTag::new(new));
                    }
                    None => {}
                }
            }
            todo.extend(children.into_iter().flatten().map(|c| (*c, exact)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shader makes of a tag.
    fn read(t: u32) -> Vec3 {
        if t == 0 {
            return Vec3::ZERO;
        }
        (Vec3::new((t >> 20 & 1023) as f32, (t >> 10 & 1023) as f32, (t & 1023) as f32) - 512.0) * STEP
    }

    #[test]
    fn a_tag_says_how_far_out_a_piece_is() {
        for off in [Vec3::ZERO, Vec3::new(0.0004, -0.0002, 0.00001), Vec3::new(-0.0009, 0.0011, -0.0005)] {
            assert!(read(tag(off)).distance(off) < 4e-6, "{off} came back as {}", read(tag(off)));
        }
        // More than it can hold is held at the most it can, and never spills into its neighbour.
        assert!((read(tag(Vec3::new(1.0, 0.0, -1.0))) - Vec3::new(0.002, 0.0, -0.002)).length() < 1e-4);
    }
}
