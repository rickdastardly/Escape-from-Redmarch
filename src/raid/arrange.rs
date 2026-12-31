//! Moving the hideout round: press the building key in it and everything can be picked up. It goes
//! where you point, the wheel turns it, and it shows red where it won't fit. decor.rs says what fits.

use super::{
    Raids, after,
    decor::{self, B, Change, Goes, Own, Plan, Put, T, TURNS, Thing, What},
    decor_page::{Open, Tab},
    lair::{self, AT, Group, Up, Yard},
};
use crate::{
    Notify, UiMode, building::{BuildAssets, BuildState},
    fonts,
    items::{Grid, Inventory},
    line::Line,
    menu::{ACCENT, DIM, INK, Menu, Screen},
    physics::Colliders,
    player::PlayerCamera,
    settings::{Action, Binds},
    street::Masonry,
};
use bevy::{input::mouse::AccumulatedMouseScroll, light::NotShadowCaster, prelude::*, text::LetterSpacing};

/// How far off you can reach something, metres.
const REACH: f32 = 7.0;
/// What it goes in steps of, centimetres.
const STEP: i16 = 5;

#[derive(Resource, Default)]
pub struct Arranging {
    pub on: bool,
    held: Option<Held>,
    over: Option<What>,
    /// The boxes round what you're looking at or holding.
    marks: Vec<Entity>,
    bar: Option<Entity>,
}

/// Something in your hands.
struct Held {
    is: Carried,
    goes: Goes,
    takes: Vec<B>,
    put: Put,
    /// How it's been turned, before a wall has its say.
    turn: u8,
    no: Option<String>,
    /// A new one, that isn't part of the place yet.
    group: Option<Group>,
}

#[derive(Clone, Copy, PartialEq)]
enum Carried {
    It(What),
    New(Own, u8),
}

/// One of the lines in the bar along the bottom.
#[derive(Component, Clone, Copy, PartialEq)]
enum Line3 {
    What,
    How,
    Keys,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Arranging>().add_systems(Update, (arrange, say).chain().after(lair::Built).run_if(super::online));
}

/// Where a line from your eye comes out of the room you're in: on which wall, or the floor.
fn out_of(plan: &Plan, o: Vec3, d: Vec3) -> Option<(Vec3, bool)> {
    let f = plan.floors.iter().find(|f| o.x > f.0 - T && o.x < f.1 + T && o.z > f.2 - T && o.z < f.3 + T)?;
    let mut best = f32::MAX;
    for (from, dir, lo, hi) in [(o.x, d.x, f.0, f.1), (o.z, d.z, f.2, f.3)] {
        if dir.abs() > 1e-4 {
            let t = ((if dir > 0.0 { hi } else { lo }) - from) / dir;
            if t > 0.0 {
                best = best.min(t);
            }
        }
    }
    let floor = if d.y < -1e-3 { -o.y / d.y } else { f32::MAX };
    let t = best.min(floor);
    (t < f32::MAX).then(|| (o + d * t, best <= floor))
}

/// How far along a line something is, by its boxes.
fn hit(o: Vec3, d: Vec3, put: Put, takes: &[B]) -> Option<f32> {
    let turn = Quat::from_rotation_y(-put.yaw());
    let (o, d) = (turn * (o - put.at()), turn * d);
    takes
        .iter()
        .filter_map(|b| {
            let (lo, hi) = (Vec3::new(b.0 as f32, b.2 as f32, b.4 as f32) * 0.01 - 0.02, Vec3::new(b.1 as f32, b.3 as f32, b.5 as f32) * 0.01 + 0.02);
            let (mut near, mut far) = (0.0f32, REACH);
            for i in 0..3 {
                if d[i].abs() < 1e-5 {
                    if o[i] < lo[i] || o[i] > hi[i] {
                        return None;
                    }
                    continue;
                }
                let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
                (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
            }
            (near <= far).then_some(near)
        })
        .min_by(f32::total_cmp)
}

/// Where something would go, if you're pointing from `o` along `d`.
fn aimed(plan: &Plan, o: Vec3, d: Vec3, goes: Goes, takes: &[B], turn: u8) -> Option<Put> {
    let snap = |v: f32| ((v * 100.0 / STEP as f32).round() as i16) * STEP;
    let (at, _) = if goes == Goes::Over && d.y > 0.0 {
        let t = (plan.high - o.y) / d.y;
        let (wall, _) = out_of(plan, o, d.with_y(0.0).normalize_or(Vec3::X))?;
        let p = o + d * t;
        (if p.xz().distance(o.xz()) > wall.xz().distance(o.xz()) { wall } else { p }, false)
    } else if matches!(goes, Goes::Hung | Goes::Back) {
        // (Whatever wall you're facing, even if it's the floor you're looking at.)
        let (wall, _) = out_of(plan, o, d.with_y(d.y.max(if goes == Goes::Back { 0.0 } else { d.y })))?;
        if wall.y <= 0.01 { out_of(plan, o, d.with_y(0.0).normalize_or(Vec3::X))? } else { (wall, true) }
    } else {
        out_of(plan, o, d)?
    };
    let mut put = if matches!(goes, Goes::Hung | Goes::Back) {
        let w = decor::to_wall(at.with_y(0.0), plan)?;
        // (Along the wall in steps, and flat against it.)
        let (x, z) = if w.turn.is_multiple_of(12) { (snap(at.x), w.z) } else { (w.x, snap(at.z)) };
        Put { x, z, y: 0, turn: w.turn }
    } else {
        Put { x: snap(at.x), z: snap(at.z), y: 0, turn }
    };
    if goes == Goes::Hung {
        let (lo, hi) = takes.iter().fold((i16::MAX, i16::MIN), |s, b| (s.0.min(b.2), s.1.max(b.3)));
        let y = snap(at.y) - (lo + hi) / 2;
        put.y = (y / STEP * STEP).clamp(STEP - lo, (plan.high * 100.0) as i16 - STEP - hi);
    }
    // Pushed back in, if it's through a wall: which is how to stand something against one.
    let f = plan.floors.iter().find(|f| at.x > f.0 - T && at.x < f.1 + T && at.z > f.2 - T && at.z < f.3 + T)?;
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for c in takes.iter().flat_map(|b| decor::corners(put, b)) {
        (lo, hi) = (lo.min(c), hi.max(c));
    }
    let into = |lo: f32, hi: f32, from: f32, to: f32| if lo < from { from - lo } else if hi > to { to - hi } else { 0.0 };
    let flat = matches!(goes, Goes::Hung | Goes::Back);
    if !(flat && !put.turn.is_multiple_of(12)) {
        put.x += (into(lo.x, hi.x, f.0, f.1) * 100.0).round() as i16;
    }
    if !(flat && put.turn.is_multiple_of(12)) {
        put.z += (into(lo.y, hi.y, f.2, f.3) * 100.0).round() as i16;
    }
    Some(put)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn arrange(
    mut commands: Commands,
    (mut a, mut raids, mut up, mut build): (ResMut<Arranging>, ResMut<Raids>, ResMut<Up>, ResMut<BuildState>),
    (mut mode, mut menu, line, inv, binds): (ResMut<UiMode>, ResMut<Menu>, Option<Res<Line>>, Res<Inventory>, Res<Binds>),
    (keys, mouse, wheel): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseScroll>),
    (kit, works, server): (Option<Res<Masonry>>, Option<Res<BuildAssets>>, Res<AssetServer>),
    (mut meshes, mut mats, mut colliders, ink): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, ResMut<Colliders>, Option<Res<super::hall::Ink>>),
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut say: MessageWriter<Notify>,
) {
    let (Some(kit), Some(works), Some(ink)) = (kit, works, ink) else { return };
    let here = raids.walking && raids.yours_to_move();
    let play = here && *mode == UiMode::Play && menu.screen == Screen::None;
    if play && binds.just_pressed(&keys, Action::BuildMode) {
        a.on = !a.on;
    }
    // (Something off the page is picked up as soon as you're back in the room.)
    let new = if play { raids.carry.take() } else { None };
    a.on = (a.on || new.is_some()) && here;
    if here || build.active {
        build.active = a.on && here;
    }
    for e in a.marks.drain(..) {
        commands.entity(e).despawn();
    }
    let drop_it = |a: &mut Arranging, up: &mut Up, commands: &mut Commands, colliders: &mut Colliders| {
        if let Some(h) = a.held.take() {
            match (h.is, h.group) {
                (_, Some(g)) => g.down(commands, colliders),
                (Carried::It(w), _) => up.again(w),
                _ => {}
            }
        }
    };
    if !a.on || new.is_some() {
        drop_it(&mut a, &mut up, &mut commands, &mut colliders);
    }
    a.over = None;
    if !a.on || !play {
        return;
    }
    let Ok(eye) = cam.single() else { return };
    let (o, d) = (eye.translation() - AT, eye.forward().as_vec3());
    let look = raids.look();
    let (got, plan) = (look.state.got, look.decor.plan());
    if let Some((what, n)) = new {
        let f = what.is();
        let put = Put { x: 0, z: 0, y: 0, turn: facing(d) };
        let t = Thing { id: raids.decor().next, what, look: n, put, on: Vec::new() };
        let mut yard = Yard { kit: &kit.0, works: &works, ink: &ink, meshes: &mut meshes, mats: &mut mats, colliders: &mut colliders, server: &server };
        let group = lair::in_hand(&mut commands, &mut yard, &t, &look);
        a.held = Some(Held { is: Carried::New(what, n), goes: f.goes, takes: f.takes(), put, turn: put.turn, no: None, group: Some(group) });
    }
    let room = plan.floors.iter().position(|f| o.x > f.0 - T && o.x < f.1 + T && o.z > f.2 - T && o.z < f.3 + T).unwrap_or(0) as u8;
    if binds.just_pressed(&keys, Action::Upgrade) {
        drop_it(&mut a, &mut up, &mut commands, &mut colliders);
        (raids.doing_up, raids.said) = (Some(Open::at(Tab::Side(decor::Side::Walls), room)), None);
        *mode = UiMode::Menu;
        menu.go(Screen::Online);
        return;
    }
    let click = mouse.just_pressed(MouseButton::Left);
    let (green, red, pale) = (Color::srgba(0.35, 0.95, 0.45, 0.13), Color::srgba(1.0, 0.25, 0.18, 0.18), Color::srgba(1.0, 0.86, 0.5, 0.07));
    let Some(held) = &mut a.held else {
        // What you're looking at, if it's nearer than the wall is.
        let far = out_of(plan, o, d).map_or(REACH, |p| p.0.distance(o) + 0.06);
        let decor = &look.decor;
        let near = decor.all(&got).into_iter().filter_map(|w| Some((hit(o, d, decor.place(w)?, &decor.takes(w, &got))?, w))).filter(|h| h.0 < far);
        // (A rug's only what you're after if there's nothing on it.)
        a.over = near.min_by(|x, y| x.0.total_cmp(&y.0)).map(|h| h.1);
        let Some(w) = a.over else { return };
        let (Some(put), Some(goes)) = (decor.place(w), decor.goes(w)) else { return };
        let takes = decor.takes(w, &got);
        a.marks = boxes(&mut commands, &mut meshes, &mut mats, put, &takes, pale);
        if click {
            a.held = Some(Held { is: Carried::It(w), goes, takes, put, turn: put.turn, no: None, group: None });
        } else if binds.just_pressed(&keys, Action::Demolish) {
            let c = match w {
                What::Own(id) => Change::Away(id),
                What::Of(..) => Change::Move { what: w, put: None },
            };
            if let Err(e) = raids.do_up(c, line.as_deref(), &inv) {
                say.write(Notify(e));
            }
        }
        return;
    };
    let steps = wheel.delta.y.signum() as i8 * (wheel.delta.y != 0.0) as i8 + 6 * binds.just_pressed(&keys, Action::BuildRotate) as i8;
    if steps != 0 {
        match held.is {
            // What hangs on a wall can't be turned, so it's the picture that changes.
            Carried::New(w, n) if w.is().goes == Goes::Hung && w.is().looks > 1 => {
                raids.carry = Some((w, (n as i16 + steps.signum() as i16).rem_euclid(w.is().looks as i16) as u8));
            }
            _ => held.turn = (held.turn as i8 + steps).rem_euclid(TURNS as i8) as u8,
        }
    }
    if let Some(p) = aimed(plan, o, d, held.goes, &held.takes, held.turn) {
        held.put = p;
    }
    let level = after::level(raids.xp).0 as u8;
    let empty = Grid::new(1, 1);
    let c = match held.is {
        Carried::It(what) => Change::Move { what, put: Some(held.put) },
        Carried::New(what, look) => Change::New { what, look, put: held.put },
    };
    held.no = raids.decor().may(c, &got, level, &inv, raids.stash.as_ref().unwrap_or(&empty)).err();
    let (put, no) = (held.put, held.no.is_some());
    match (&held.group, held.is) {
        (Some(g), _) => g.held(&mut commands, &mut colliders, put),
        (None, Carried::It(w)) => {
            if let Some(g) = up.piece(w) {
                g.held(&mut commands, &mut colliders, put);
            }
        }
        _ => {}
    }
    let marks = boxes(&mut commands, &mut meshes, &mut mats, put, &held.takes, if no { red } else { green });
    let is = held.is;
    a.marks = marks;
    if mouse.just_pressed(MouseButton::Right) {
        drop_it(&mut a, &mut up, &mut commands, &mut colliders);
    } else if let (Carried::It(What::Own(id)), true) = (is, binds.just_pressed(&keys, Action::Demolish)) {
        drop_it(&mut a, &mut up, &mut commands, &mut colliders);
        if let Err(e) = raids.do_up(Change::Away(id), line.as_deref(), &inv) {
            say.write(Notify(e));
        }
    } else if click {
        match raids.do_up(c, line.as_deref(), &inv) {
            Ok(()) => {
                drop_it(&mut a, &mut up, &mut commands, &mut colliders);
                // With Shift held there's another of them after it.
                if let (Carried::New(w, n), true) = (is, keys.pressed(KeyCode::ShiftLeft)) {
                    raids.carry = Some((w, n));
                }
            }
            Err(e) => _ = say.write(Notify(e)),
        }
    }
}

/// The turn that has something new facing you.
fn facing(d: Vec3) -> u8 {
    (((-d.x).atan2(-d.z) / std::f32::consts::FRAC_PI_2).round() as i8 * 6).rem_euclid(TURNS as i8) as u8
}

fn boxes(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, put: Put, takes: &[B], c: Color) -> Vec<Entity> {
    let mat = mats.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() });
    let base = Transform::from_translation(AT + put.at()).with_rotation(Quat::from_rotation_y(put.yaw()));
    takes
        .iter()
        .map(|b| {
            let cm = |a: i16, b: i16| ((a + b) as f32 * 0.005, (b - a) as f32 * 0.01 + 0.012);
            let ((x, w), (y, h), (z, l)) = (cm(b.0, b.1), cm(b.2, b.3), cm(b.4, b.5));
            let at = base * Transform::from_xyz(x, y + 0.006, z);
            commands.spawn((Name::new("Where it goes"), Mesh3d(meshes.add(Cuboid::new(w, h, l))), MeshMaterial3d(mat.clone()), at, NotShadowCaster)).id()
        })
        .collect()
}

/// The bar along the bottom: what it is, why not, and what the keys do.
fn say(mut commands: Commands, mut a: ResMut<Arranging>, raids: Res<Raids>, mode: Res<UiMode>, binds: Res<Binds>, mut lines: Query<(&Line3, &mut Text, &mut TextColor)>) {
    let show = a.on && raids.walking && *mode == UiMode::Play;
    if !show {
        if let Some(e) = a.bar.take() {
            commands.entity(e).despawn();
        }
        return;
    }
    if a.bar.is_none() {
        let bar = commands
            .spawn((
                Name::new("Arranging"),
                Node { position_type: PositionType::Absolute, bottom: px(46), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
                Pickable::IGNORE,
            ))
            .with_children(|p| {
                let dark = Color::srgba(0.01, 0.012, 0.01, 0.74);
                p.spawn((Node { padding: UiRect::axes(px(26), px(10)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default() }, BackgroundColor(dark))).with_children(|p| {
                    p.spawn((Line3::What, Text::default(), fonts::title(28.0), LetterSpacing::Px(2.5), TextColor(INK)));
                    p.spawn((Line3::How, Text::default(), fonts::regular(17.0), TextColor(DIM)));
                    p.spawn((Line3::Keys, Text::default(), fonts::regular(15.0), TextColor(INK.with_alpha(0.9))));
                });
            })
            .id();
        a.bar = Some(bar);
        return;
    }
    let k = |x: Action| binds.name(x);
    let decor = raids.decor();
    let done = format!("{}  done", k(Action::BuildMode));
    let (what, how, bad, keys) = match (&a.held, a.over) {
        (Some(h), _) => {
            let (name, hung) = match h.is {
                Carried::It(w) => (decor.name(w), false),
                Carried::New(w, _) => (w.is().name, w.is().goes == Goes::Hung && w.is().looks > 1),
            };
            let turn = if hung { "Wheel  another one".to_string() } else if matches!(h.goes, Goes::Hung | Goes::Back) { "Point at a wall".into() } else { format!("Wheel  turn     {}  quarter turn", k(Action::BuildRotate)) };
            let more = match h.is {
                Carried::New(..) => "     Shift + LMB  and another".to_string(),
                Carried::It(What::Own(_)) => format!("     {}  put away", k(Action::Demolish)),
                _ => String::new(),
            };
            (name, h.no.clone().unwrap_or_default(), true, format!("LMB  put down     {turn}{more}     RMB  cancel     {done}"))
        }
        (None, Some(w)) => {
            let take = if matches!(w, What::Own(_)) { "put away" } else { "back where it was" };
            (decor.name(w), String::new(), false, format!("LMB  pick up     {}  {take}     {}  walls and furniture     {done}", k(Action::Demolish), k(Action::Upgrade)))
        }
        _ => ("", "Look at something to pick it up".into(), false, format!("{}  walls and furniture     {done}", k(Action::Upgrade))),
    };
    for (l, mut t, mut c) in &mut lines {
        let (s, col) = match l {
            Line3::What => (what.to_uppercase(), INK),
            Line3::How => (how.clone(), if bad { Color::srgb(1.0, 0.52, 0.42) } else { DIM }),
            Line3::Keys => (keys.clone(), INK.with_alpha(0.9)),
        };
        if t.0 != s {
            t.0 = s;
        }
        c.0 = col;
    }
    let _ = ACCENT;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_where_you_point() {
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let to = |p: Vec3| (p - eye).normalize();
        let chair = Own::Armchair.is().takes();
        let p = aimed(&decor::LAIR, eye, to(Vec3::new(3.0, 0.0, 1.0)), Goes::Down, &chair, 0).unwrap();
        assert_eq!((p.x, p.z), (300, 100));
        // At a wall, it's stood up against it and not through it.
        let p = aimed(&decor::LAIR, eye, to(Vec3::new(-6.0, 1.0, -5.0)), Goes::Down, &chair, 0).unwrap();
        assert_eq!(p.z, -500 + 46);
        // A picture's hung at the height you're looking at.
        let poster = Own::Poster.is().takes();
        let p = aimed(&decor::LAIR, eye, to(Vec3::new(-6.0, 1.8, 5.0)), Goes::Hung, &poster, 0).unwrap();
        assert_eq!((p.z, p.turn), (500, 12));
        assert!((p.y + 159 - 180).abs() <= STEP);
        // And what goes against a wall goes against the one you're facing, wherever on it.
        let bench = decor::takes(super::super::hideout::Spot::Workbench, 0, 1);
        let p = aimed(&decor::LAIR, eye, to(Vec3::new(8.0, 0.0, 0.5)), Goes::Back, &bench, 0).unwrap();
        assert_eq!((p.x, p.turn), (1050, 18));
        // Off the ceiling.
        let lamp = Own::Pendant.is().takes();
        let p = aimed(&decor::LAIR, eye, to(Vec3::new(1.0, 3.0, 1.0)), Goes::Over, &lamp, 0).unwrap();
        assert_eq!((p.x, p.z), (100, 100));
    }

    #[test]
    fn you_pick_up_what_you_are_looking_at() {
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let put = Put { x: 300, z: 0, y: 0, turn: 3 };
        let takes = Own::Drum.is().takes();
        let d = (Vec3::new(3.0, 0.5, 0.0) - eye).normalize();
        assert!(hit(eye, d, put, &takes).is_some_and(|t| (2.4..3.2).contains(&t)));
        assert!(hit(eye, -d, put, &takes).is_none());
        assert_eq!(facing(Vec3::NEG_Z), 0);
        assert_eq!(facing(Vec3::Z), 12);
    }
}
