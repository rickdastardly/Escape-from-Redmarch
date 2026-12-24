//! What small things look like from where you are. A town has thousands of cups, chairs and bins in
//! it, and only the ones a few dozen metres off are ever worth drawing. Each of them is one entity
//! that has its model on while you're near enough to see it: the scan itself close up, a light
//! copy of it further off, and nothing at all beyond that. What has nothing on costs nothing.

use crate::player::PlayerCamera;
use bevy::{camera::primitives::Aabb, light::NotShadowCaster, prelude::*};

/// A thing with a close model and a far one. They swap outright (fading between them would need a
/// dither pattern, which is grain by another name).
#[derive(Component, Clone)]
pub struct Dressed {
    pub close: Handle<Mesh>,
    pub far: Handle<Mesh>,
    pub mat: Handle<StandardMaterial>,
    /// Where one gives way to the other, and where that goes too (metres).
    pub swap: f32,
    pub end: f32,
    /// Casts a shadow.
    pub shade: bool,
    on: On,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum On {
    #[default]
    Nothing,
    Close,
    Far,
}

impl Dressed {
    pub fn new(close: Handle<Mesh>, far: Handle<Mesh>, mat: Handle<StandardMaterial>, swap: f32, end: f32, shade: bool) -> Self {
        Self { close, far, mat, swap, end, shade, on: On::Nothing }
    }

    /// What it should have on from `d` metres. A little slow to change its mind, so nothing
    /// flickers as you sway about on the line.
    fn want(&self, d: f32, traced: bool) -> On {
        let past = |line: f32, inside: bool| d < if inside { line * 1.04 + 0.2 } else { line };
        if !past(self.end, self.on != On::Nothing) {
            On::Nothing
        } else if traced || past(self.swap, self.on == On::Close) {
            // (The ray tracer only wants the real thing.)
            On::Close
        } else {
            On::Far
        }
    }
}

pub struct DressPlugin;

impl Plugin for DressPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dress);
    }
}

/// A share of them is looked at each frame, and anything new straight away.
const SHARE: u32 = 4;

fn dress(mut commands: Commands, cam: Query<&GlobalTransform, With<PlayerCamera>>, rtx: Res<crate::rtx::RtxState>, mut all: Query<(Entity, Ref<Transform>, &mut Dressed), Without<ChildOf>>, mut turn: Local<u32>) {
    let Ok(eye) = cam.single().map(|t| t.translation()) else { return };
    *turn = (*turn + 1) % SHARE;
    for (e, t, mut d) in &mut all {
        if e.index_u32() % SHARE != *turn && !d.is_added() {
            continue;
        }
        let want = d.want(t.translation.distance(eye), rtx.enabled);
        if want == d.on {
            continue;
        }
        d.on = want;
        let mut c = commands.entity(e);
        crate::rtx::forget(&mut c);
        if want == On::Nothing {
            c.try_remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>, Aabb, Visibility, InheritedVisibility, ViewVisibility)>();
            continue;
        }
        let mesh = if want == On::Close { d.close.clone() } else { d.far.clone() };
        // (Its old bounds would be worked out again only if they're gone.)
        c.try_remove::<Aabb>().try_insert((Mesh3d(mesh), MeshMaterial3d(d.mat.clone())));
        if !d.shade {
            c.try_insert(NotShadowCaster);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_has_on_what_can_be_seen() {
        let mut d = Dressed::new(default(), default(), default(), 10.0, 50.0, true);
        assert_eq!([2.0, 9.9, 10.1, 49.0, 51.0].map(|x| d.want(x, false)), [On::Close, On::Close, On::Far, On::Far, On::Nothing]);
        assert_eq!(d.want(49.0, true), On::Close);
        // On the line, it stays as it is.
        d.on = On::Close;
        assert_eq!(d.want(10.1, false), On::Close);
        d.on = On::Far;
        assert_eq!((d.want(10.1, false), d.want(51.0, false), d.want(53.0, false)), (On::Far, On::Far, On::Nothing));
    }
}
