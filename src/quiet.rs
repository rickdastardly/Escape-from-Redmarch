//! An empty screen in play. The body and its bars, the slots, the gun's name, the task and the clock
//! slide in when they have something to say (you're hurt, thirsty, out of breath; you change guns; the
//! task moves on) and out again a few seconds after. One key shows the lot. A setting leaves them up.

use crate::{
    UiMode,
    health::{Bleed, Body, Medic},
    items::Inventory,
    player::Vitals,
    quick::Quick,
    settings::{Action, Binds, Settings},
    weapons::Hands,
};
use bevy::{prelude::*, ui::UiTransform};

/// A piece of the screen that comes and goes.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
#[require(UiTransform)]
pub enum Comes {
    Vitals,
    Slots,
    Gun,
    Task,
    Clock,
}

const N: usize = 5;
/// How long each stays once there's nothing more to say, in seconds.
const STAYS: [f32; N] = [4.0, 3.0, 4.0, 9.0, 4.0];
/// How long everything stays at the press of the key, and when you start.
const ALL: f32 = 6.0;
const START: f32 = 12.0;
/// Seconds to slide in, and out.
const IN: f32 = 0.16;
const OUT: f32 = 0.45;

impl Comes {
    /// Where it goes when it's away: off the nearest edge, in its own widths and heights.
    fn away(self) -> Val2 {
        match self {
            Comes::Vitals => Val2::percent(-112.0, 0.0),
            Comes::Slots => Val2::percent(0.0, 160.0),
            Comes::Gun | Comes::Task => Val2::percent(112.0, 0.0),
            Comes::Clock => Val2::px(0.0, -44.0),
        }
    }
}

#[derive(Resource, Default)]
pub struct Quiet {
    /// Seconds each has left, and how far in it is, 0 to 1.
    left: [f32; N],
    pub shown: [f32; N],
    /// The line under the gun has something to say (gun_hud.rs).
    pub gun_talks: bool,
    was: Option<Was>,
}

impl Quiet {
    fn wake(&mut self, c: Comes, secs: f32) {
        let l = &mut self.left[c as usize];
        *l = l.max(secs);
    }

    fn step(&mut self, dt: f32, always: bool) {
        for i in 0..N {
            let on = always || self.left[i] > 0.0;
            self.left[i] = (self.left[i] - dt).max(0.0);
            self.shown[i] = if on { (self.shown[i] + dt / IN).min(1.0) } else { (self.shown[i] - dt / OUT).max(0.0) };
        }
    }
}

/// What there was last frame.
#[derive(PartialEq, Clone)]
struct Was {
    hands: Option<u32>,
    auto: bool,
    zero: usize,
    quick: Quick,
    health: f32,
    food: [i32; 2],
    /// How you're standing, and how fast you'd walk.
    stance: [i32; 3],
}

/// Whether how you are is worth showing the whole time.
pub fn unwell(v: &Vitals, b: &Body) -> bool {
    v.health < 60.0 || v.energy < 25.0 || v.hydration < 25.0 || v.stamina < 70.0 || v.arms < 55.0 || b.blood < 85.0 || b.parts.iter().any(|p| p.bleed != Bleed::None || p.broken || p.hp <= 0.0)
}

#[allow(clippy::too_many_arguments)]
fn listen(
    time: Res<Time<Real>>,
    mut q: ResMut<Quiet>,
    (mode, settings, binds, keys): (Res<UiMode>, Res<Settings>, Res<Binds>, Res<ButtonInput<KeyCode>>),
    (v, body, medic): (Res<Vitals>, Res<Body>, Res<Medic>),
    (inv, quick, hands): (Res<Inventory>, Res<Quick>, Res<Hands>),
    me: Query<&crate::player::Player>,
    tasks: Query<(), Added<crate::story::Tracker>>,
    mut menu: Local<bool>,
) {
    let front = matches!(*mode, UiMode::Menu | UiMode::Dead);
    if *mode != UiMode::Play {
        *menu |= front;
        return;
    }
    if std::mem::take(&mut *menu) || q.was.is_none() {
        q.left = [START; N];
    }
    if binds.just_pressed(&keys, Action::Glance) {
        q.left = [ALL; N];
    }
    let now = Was { hands: inv.hands, auto: hands.auto, zero: hands.zero, quick: quick.clone(), health: v.health, food: [v.energy, v.hydration].map(|x| (x / 10.0) as i32), stance: me.single().map_or([0; 3], |p| [p.pace * 20.0, p.crouch * 6.0, p.prone.round()].map(|x| x.round() as i32)) };
    if let Some(was) = q.was.replace(now.clone()) {
        if (was.health - now.health).abs() > 0.05 || was.food != now.food || was.stance != now.stance {
            q.wake(Comes::Vitals, STAYS[0]);
        }
        if was.hands != now.hands || was.quick != now.quick {
            q.wake(Comes::Slots, STAYS[1]);
        }
        if was.hands != now.hands || was.auto != now.auto || was.zero != now.zero {
            q.wake(Comes::Gun, STAYS[2]);
        }
    }
    if unwell(&v, &body) || medic.job.is_some() {
        q.wake(Comes::Vitals, STAYS[0]);
    }
    if medic.job.is_some() {
        q.wake(Comes::Slots, STAYS[1]);
    }
    if q.gun_talks {
        q.wake(Comes::Gun, STAYS[2]);
    }
    if !tasks.is_empty() {
        q.wake(Comes::Task, STAYS[3]);
    }
    // (By the clock on the wall, and no more than a second for a hitch.)
    q.step(time.delta_secs().min(1.0), !settings.quiet_hud);
}

/// (After everything that puts a piece up, so that a new one starts where it should be.)
fn slide(q: Res<Quiet>, mut pieces: Query<(&Comes, &mut UiTransform)>) {
    for (c, mut t) in &mut pieces {
        let x = q.shown[*c as usize];
        // Quick to come, slow to go.
        let off = (1.0 - x) * (1.0 - x);
        let far = c.away();
        let to = Val2::new(far.x * off, far.y * off);
        if t.translation != to {
            t.translation = to;
        }
    }
}

pub struct QuietPlugin;

impl Plugin for QuietPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quiet>().add_systems(PostUpdate, (listen, slide).chain().before(bevy::ui::UiSystems::Layout));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_comes_and_goes() {
        let mut q = Quiet::default();
        q.wake(Comes::Gun, 1.0);
        for _ in 0..30 {
            q.step(1.0 / 60.0, false);
        }
        assert_eq!(q.shown[Comes::Gun as usize], 1.0);
        assert_eq!(q.shown[Comes::Slots as usize], 0.0);
        for _ in 0..90 {
            q.step(1.0 / 60.0, false);
        }
        assert_eq!(q.shown, [0.0; N]);
        // With the setting off they're all up for good.
        for _ in 0..30 {
            q.step(1.0 / 60.0, true);
        }
        assert_eq!(q.shown, [1.0; N]);
    }

    #[test]
    fn you_see_it_when_something_is_wrong() {
        let (v, mut b) = (Vitals::default(), Body::default());
        assert!(!unwell(&v, &b), "well");
        assert!(unwell(&Vitals { hydration: 20.0, ..Vitals::default() }, &b), "thirsty");
        b.parts[3].bleed = Bleed::Light;
        assert!(unwell(&v, &b), "bleeding");
    }
}
