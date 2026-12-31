//! Hold the reload key and the magazines you carry for this gun come up by it. The wheel picks one,
//! letting go loads it. A tap still takes the fullest one to hand.

use crate::{UiMode, fonts, hud::shadow, items::{GridRef, Inventory, Item}, mags, weapons::Hands};
use bevy::prelude::*;

/// Held for longer than this, the key asks for the list.
pub const HOLD: f32 = 0.22;

/// The key's down: for how long, and which one it's on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub t: f32,
    pub at: usize,
}

impl Pick {
    pub fn open(&self) -> bool {
        self.t >= HOLD
    }
}

/// The loaded magazines you carry that fit `gun`, those to hand first and the fullest of them first,
/// and whether each is in your pack.
pub fn list<'a>(inv: &'a Inventory, gun: &Item) -> Vec<(&'a Item, bool)> {
    let mut v: Vec<_> = [GridRef::Rig, GridRef::Pockets, GridRef::Backpack]
        .into_iter()
        .filter_map(|r| inv.grid(r).map(|g| (g, r == GridRef::Backpack)))
        .flat_map(|(g, far)| g.items.iter().map(move |p| (&p.item, far)))
        .filter(|(i, _)| i.loaded > 0 && mags::goes_in(gun.id, i.id))
        .collect();
    v.sort_by_key(|(i, far)| (*far, std::cmp::Reverse(i.loaded)));
    v
}

/// The wheel, up for the one above, round from one end to the other.
pub fn turn(at: usize, wheel: f32, n: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let at = at.min(n - 1);
    if wheel > 0.0 { (at + n - 1) % n } else if wheel < 0.0 { (at + 1) % n } else { at }
}

/// What the key comes to this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Says {
    Nothing,
    /// The list's up: your hands wait on it.
    Choosing,
    /// Tapped: the best to hand.
    Best,
    /// That one off the list.
    This(usize),
}

/// The key pressed or `down`, the wheel, and how many there are to choose from.
pub fn step(pick: &mut Option<Pick>, pressed: bool, down: bool, wheel: f32, dt: f32, n: usize) -> Says {
    if n == 0 {
        *pick = None;
        return if pressed { Says::Best } else { Says::Nothing };
    }
    if pressed {
        *pick = Some(Pick { t: 0.0, at: 0 });
    }
    let Some(mut p) = *pick else { return Says::Nothing };
    if down {
        p.t = if wheel != 0.0 { p.t.max(HOLD) } else { p.t + dt };
        p.at = turn(p.at, wheel, n);
        *pick = Some(p);
        return if p.open() { Says::Choosing } else { Says::Nothing };
    }
    *pick = None;
    if p.open() { Says::This(p.at.min(n - 1)) } else { Says::Best }
}

#[derive(Component)]
struct Panel;

pub struct MagPickPlugin;

impl Plugin for MagPickPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(Update, show.after(crate::weapons::aim_and_fire));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Panel,
        Node { position_type: PositionType::Absolute, right: px(32), bottom: px(150), width: px(268), flex_direction: FlexDirection::Column, row_gap: px(2), ..default() },
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

fn show(mut commands: Commands, mode: Res<UiMode>, hands: Res<Hands>, inv: Res<Inventory>, mut panel: Single<(Entity, &mut Visibility), With<Panel>>, mut was: Local<Option<(usize, Vec<(u32, u16)>)>>) {
    let pick = hands.pick.filter(|p| p.open() && *mode == UiMode::Play);
    let rows = pick.and(inv.hand_item()).map(|g| list(&inv, g)).unwrap_or_default();
    let now = pick.map(|p| (p.at, rows.iter().map(|r| (r.0.uid, r.0.loaded)).collect::<Vec<_>>()));
    if *was == now {
        return;
    }
    panel.1.set_if_neq(if now.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let mut list = commands.entity(panel.0);
    list.despawn_children();
    if let Some(p) = pick {
        list.with_children(|c| {
            for (i, (m, far)) in rows.iter().enumerate() {
                row(c, m, *far, i == p.at);
            }
        });
    }
    *was = now;
}

fn row(c: &mut ChildSpawnerCommands, m: &Item, far: bool, on: bool) {
    let cap = mags::holds(m.id).unwrap_or(1);
    let ink = Color::srgba(0.90, 0.89, 0.84, if on { 1.0 } else { 0.6 });
    let full = m.heft(cap);
    c.spawn((
        Node { height: px(38), align_items: AlignItems::Center, column_gap: px(9), padding: UiRect::axes(px(8), px(3)), border: UiRect::left(px(2)), ..default() },
        BackgroundColor(if on { Color::srgba(0.16, 0.165, 0.16, 0.86) } else { Color::srgba(0.02, 0.022, 0.022, 0.62) }),
        BorderColor::all(if on { ink } else { Color::NONE }),
        Pickable::IGNORE,
    ))
    .with_children(|r| {
        r.spawn((ImageNode { image: crate::icons::icon(m.id).unwrap_or_default(), color: Color::WHITE.with_alpha(if on { 1.0 } else { 0.6 }), ..default() }, Node { width: px(16), height: px(32), ..default() }, Pickable::IGNORE));
        r.spawn((Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, row_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|c| {
            let round = m.round().map_or("", |r| r.def().short);
            c.spawn((Text::new(if far { format!("{round}   in your pack") } else { round.to_string() }), fonts::bold(12.5), TextColor(ink), shadow(), Pickable::IGNORE));
            c.spawn((Node { height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.13)), Pickable::IGNORE))
                .with_child((Node { width: percent(full * 100.0), height: percent(100), ..default() }, BackgroundColor(ink), Pickable::IGNORE));
        });
        r.spawn((Text::new(m.rounds_known(cap)), fonts::bold(14.0), TextColor(ink), shadow(), Pickable::IGNORE));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_goes_round_the_list() {
        assert_eq!([turn(0, 1.0, 3), turn(2, -1.0, 3), turn(1, 0.0, 3), turn(9, 0.0, 3), turn(4, 1.0, 0)], [2, 0, 1, 2, 0]);
    }

    #[test]
    fn a_tap_takes_the_best_and_a_hold_chooses() {
        let mut p = None;
        assert_eq!(step(&mut p, true, true, 0.0, 0.016, 3), Says::Nothing);
        assert_eq!(step(&mut p, false, true, 0.0, 0.1, 3), Says::Nothing);
        assert_eq!((step(&mut p, false, false, 0.0, 0.016, 3), p), (Says::Best, None));
        // Pressed and let go within the one frame.
        assert_eq!(step(&mut p, true, false, 0.0, 0.016, 3), Says::Best);
        // Held, and two down.
        step(&mut p, true, true, 0.0, 0.016, 3);
        assert_eq!(step(&mut p, false, true, 0.0, 0.3, 3), Says::Choosing);
        for _ in 0..2 {
            assert_eq!(step(&mut p, false, true, -1.0, 0.016, 3), Says::Choosing);
        }
        assert_eq!(step(&mut p, false, false, 0.0, 0.016, 3), Says::This(2));
        // The wheel brings it up at once.
        step(&mut p, true, true, 0.0, 0.016, 3);
        assert_eq!(step(&mut p, false, true, -1.0, 0.016, 3), Says::Choosing);
        assert_eq!(p.unwrap().at, 1);
        // Nothing to choose from: straight to whatever a reload does without.
        assert_eq!((step(&mut p, true, true, 0.0, 0.016, 0), p), (Says::Best, None));
    }
}
