//! Sleeping. Your own sleeping bag, or any bed you come across, takes you to the morning, or through three hours in the daytime,
//! while the world runs on: you mend faster than on your feet, you wake hungry and thirsty, and
//! raiders or footsteps near the bag get you up early.

use crate::{
    Interact, Interactable, Notify, UiMode,
    fonts,
    health::{self, Bleed, Body},
    player::{Focus, Player, PlayerCamera, SpawnPoint, Vitals},
    save::SaveRequest,
    settings::{Action, Binds, key_name},
    sky::DayClock,
    weapons::ViewRoot,
};
use bevy::prelude::*;

/// Hours that pass in a second once you're under.
const HOURS_A_SECOND: f32 = 1.1;
/// Going under and coming round, seconds.
const FADE: f32 = 1.3;
/// Seconds it takes to sit down and lie back, and to get up. Your eyes close once you're nearly there.
const LIE: f32 = 1.7;
const RISE: f32 = 1.2;
const HEAVY: f32 = 1.15;
/// Anyone after you this close keeps you up, or gets you up.
const TOO_CLOSE: f32 = 45.0;
const WAKES_YOU: f32 = 26.0;
/// An enemy who has no idea you're there counts as this much further off: 20 m, and 11.
const UNAWARE: f32 = 2.25;
/// When a night's sleep ends.
const MORNING: f32 = 6.5;

#[derive(Resource, Default)]
pub struct Sleep {
    /// Hours still to sleep, while asleep.
    left: f32,
    /// How dark it is behind your eyelids, 0 to 1.
    pub dark: f32,
    t: f32,
    /// Hours slept so far.
    slept: f32,
    /// Till the morning, and not just for a few hours.
    night: bool,
    /// In a bed, with a mattress: worth half as much sleep again.
    bed: bool,
    /// The day of the last raid when you lay down, to notice a new one.
    raid: u32,
    /// Where your eyes are with your head on the pillow, and which way your feet are (as a yaw).
    pillow: Option<(Vec3, f32)>,
    /// How far down you are: 0 on your feet, 1 on your back.
    lay: f32,
}

impl Sleep {
    /// Fast asleep for as long as this is called, for a look at the screen (devview.rs).
    pub fn hold(&mut self) {
        (self.left, self.dark, self.t) = (8.0, 1.0, 2.0);
    }
}

impl Sleep {
    /// Lying down for the monkey (coop.rs), wherever it is.
    pub fn lie(&mut self, hour: f32, raid: u32) {
        *self = Sleep { left: hours_from(hour), night: is_late(hour), raid, ..default() };
    }
}

/// How long you'd sleep if you lay down at `hour`.
pub fn hours_from(hour: f32) -> f32 {
    if is_late(hour) { (MORNING - hour).rem_euclid(24.0) } else { 3.0 }
}

/// Whether lying down now is for the night.
fn is_late(hour: f32) -> bool {
    !(MORNING - 1.0..18.0).contains(&hour)
}

/// What stops you from sleeping, if anything does.
fn restless(body: &Body, v: &Vitals, nearest: f32) -> Option<&'static str> {
    if body.bleeding() != Bleed::None {
        Some("You're bleeding. See to that first.")
    } else if nearest < TOO_CLOSE {
        Some("There's an enemy too close to sleep")
    } else if v.hydration < 12.0 {
        Some("You're too thirsty to sleep")
    } else if v.energy < 10.0 {
        Some("You're too hungry to sleep")
    } else {
        None
    }
}

/// Whether this is the bag you'd wake up in if you were killed.
pub fn is_yours(spawn: &SpawnPoint, bag: Vec3) -> bool {
    spawn.0.distance(bag + Vec3::Y * 0.3) < 0.4
}

fn labels(clock: Res<DayClock>, spawn: Res<SpawnPoint>, mut q: Query<(&GlobalTransform, &mut Interactable)>) {
    for (at, mut it) in &mut q {
        if !matches!(it.kind, Interact::SleepingBag | Interact::Bunk) {
            continue;
        }
        let want = if it.kind == Interact::SleepingBag && !is_yours(&spawn, at.translation()) {
            "Make this your bed (you wake here if you're killed)"
        } else if hours_from(clock.t * 24.0) > 3.0 {
            "Sleep until morning"
        } else {
            "Rest for three hours"
        };
        if it.label != want {
            it.label = want.into();
        }
    }
}

/// How much of a worry somebody is: their distance, or more than that for the ones who don't know
/// you're here. The ones who don't mind you are none at all.
fn worry(s: &crate::ai::Scav, minds: bool, far: f32) -> f32 {
    if s.dead || !minds {
        f32::MAX
    } else if s.raid || matches!(s.mode, crate::ai::Mode::Engage | crate::ai::Mode::Search) {
        far
    } else {
        far * UNAWARE
    }
}

fn nearest_scav(scavs: &Query<(&Transform, &crate::ai::Scav), Without<Player>>, ties: &crate::factions::Ties, me: Vec3) -> f32 {
    scavs.iter().map(|(t, s)| worry(s, s.riled > 0.0 || ties.hostile(s.side), t.translation.distance(me))).fold(f32::MAX, f32::min)
}

/// Lying down: E on your own bag.
pub fn lie_down(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<Binds>,
    focus: Res<Focus>,
    clock: Res<DayClock>,
    spawn: Res<SpawnPoint>,
    (dir, ties): (Res<crate::ai::Director>, Res<crate::factions::Ties>),
    (body, v): (Res<Body>, Res<Vitals>),
    at: Query<(&GlobalTransform, Option<&crate::building::Structure>)>,
    me: Query<&Transform, With<Player>>,
    scavs: Query<(&Transform, &crate::ai::Scav), Without<Player>>,
    mut mode: ResMut<UiMode>,
    mut sleep: ResMut<Sleep>,
    mut notify: MessageWriter<Notify>,
) {
    if *mode != UiMode::Play || !binds.just_pressed(&keys, Action::Interact) {
        return;
    }
    let Some((e, kind @ (Interact::SleepingBag | Interact::Bunk), _)) = &focus.target else { return };
    let (Ok((bag, built)), Ok(me)) = (at.get(*e), me.single()) else { return };
    let bunk = *kind == Interact::Bunk;
    if !bunk && !is_yours(&spawn, bag.translation()) {
        return;
    }
    if let Some(why) = restless(&body, &v, nearest_scav(&scavs, &ties, me.translation)) {
        notify.write(Notify(why.into()));
        return;
    }
    let bed = bag.compute_transform();
    let pillow = pillow(&bed, built.map(|s| s.piece), me.translation);
    *sleep = Sleep { pillow: Some(pillow), lay: 0.0, left: hours_from(clock.t * 24.0), dark: 0.0, t: 0.0, slept: 0.0, night: is_late(clock.t * 24.0), bed: bunk || built.is_some_and(|s| s.piece == crate::building::Piece::Bed), raid: dir.raided_day };
    *mode = UiMode::Asleep;
}

fn asleep(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<Binds>,
    (dir, friends, ties): (Res<crate::ai::Director>, Res<crate::coop::Friends>, Res<crate::factions::Ties>),
    me: Query<&Transform, With<Player>>,
    scavs: Query<(&Transform, &crate::ai::Scav), Without<Player>>,
    mut mode: ResMut<UiMode>,
    mut clock: ResMut<DayClock>,
    mut sleep: ResMut<Sleep>,
    (mut body, mut v): (ResMut<Body>, ResMut<Vitals>),
    mut notify: MessageWriter<Notify>,
    mut save: MessageWriter<SaveRequest>,
    mut was: Local<bool>,
) {
    let dt = time.delta_secs().min(0.25);
    if *mode != UiMode::Asleep {
        // Shot dead in your sleep, or a game loaded: the clock mustn't stay fast.
        if std::mem::take(&mut *was) {
            clock.speed = 1.0;
        }
        sleep.dark = (sleep.dark - dt / FADE).max(0.0);
        return;
    }
    *was = true;
    sleep.t += dt;
    let under = sleep.dark >= 1.0;
    if sleep.t > HEAVY {
        sleep.dark = (sleep.dark + dt / FADE).min(1.0);
    }
    // The night only goes by when everybody's asleep.
    let up_yet = friends.awake();
    if let (false, true, Some(who)) = (under, sleep.dark >= 1.0, up_yet) {
        notify.write(Notify(format!("The night goes by once {who} lies down too")));
    }
    if sleep.night {
        // Till the same morning as whoever else is asleep, however late you lay down, and whoever's
        // clock it goes by.
        let hours = (MORNING - clock.t * 24.0).rem_euclid(24.0);
        sleep.left = if hours > 13.0 { 0.0 } else { hours };
    } else if up_yet.is_some() && sleep.slept > 2.0 {
        sleep.left = 0.0;
    }
    let hours = if sleep.dark >= 1.0 && up_yet.is_none() { (HOURS_A_SECOND * dt).min(sleep.left) } else { 0.0 };
    sleep.left -= hours;
    sleep.slept += hours;
    // In real seconds, an hour takes half as long at night.
    let hour = clock.day_length / 24.0 / if clock.is_night() { 2.0 } else { 1.0 };
    clock.speed = if hours > 0.0 { hours * hour / time.delta_secs().max(1e-4) } else { 1.0 };
    // What the body does with those hours. In pain it does less.
    let secs = hours * hour;
    if secs > 0.0 {
        let fed = v.energy > 15.0 && v.hydration > 15.0;
        health::passing(secs, &mut body, &mut v, false);
        let rest = if body.pain > 40.0 && !body.numb() { 0.5 } else { 2.0 } * if sleep.bed { 1.5 } else { 1.0 };
        body.tick(secs * rest, fed);
    }
    let me = me.single().map(|t| t.translation).unwrap_or_default();
    let up = if v.hurt > 0.0 {
        Some("You're hit!")
    } else if dir.raided_day != sleep.raid {
        // (The raid says so itself.)
        Some("")
    } else if nearest_scav(&scavs, &ties, me) < WAKES_YOU {
        Some("Footsteps outside. You're wide awake.")
    } else if sleep.left <= 1e-3 && sleep.dark >= 1.0 {
        save.write(SaveRequest::Save { auto: true });
        Some(if v.energy < 30.0 || v.hydration < 30.0 { "You wake up stiff, hungry and thirsty" } else { "You wake up rested" })
    } else if sleep.t > 0.6 && (binds.just_pressed(&keys, Action::Interact) || keys.just_pressed(KeyCode::Space)) {
        Some("You get up")
    } else {
        None
    };
    if let Some(say) = up {
        if !say.is_empty() {
            notify.write(Notify(say.into()));
        }
        clock.speed = 1.0;
        *was = false;
        *mode = UiMode::Play;
    }
}

/// Where your eyes end up on this bed, and the way your feet go, given where you're standing.
fn pillow(bed: &Transform, piece: Option<crate::building::Piece>, me: Vec3) -> (Vec3, f32) {
    use crate::building::Piece;
    let at = match piece {
        Some(Piece::SleepingBag) => Vec3::new(0.0, 0.32, -0.72),
        Some(Piece::Bed) => Vec3::new(0.0, 0.80, -0.70),
        // (Somebody else's: there's only its middle to go by, so you lie facing the way you came.)
        _ => {
            let d = me - bed.translation;
            return (bed.translation + Vec3::Y * 0.28, (-d.x).atan2(-d.z));
        }
    };
    let feet = bed.rotation * Vec3::Z;
    (bed.transform_point(at), (-feet.x).atan2(-feet.z))
}

/// Your view on the way down: you sit first, then swing round and lie back.
fn lying(standing: &Transform, down: &Transform, lay: f32) -> Transform {
    let ease = |a: f32, b: f32| {
        let t = ((lay - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (sink, back) = (ease(0.0, 0.72), ease(0.22, 1.0));
    let mut at = standing.translation.lerp(down.translation, back);
    at.y = standing.translation.y + (down.translation.y - standing.translation.y) * sink;
    Transform { translation: at, rotation: crate::player::look_round(standing.rotation, down.rotation, back), ..*standing }
}

/// Lies you down as your eyes close, and gets you up again.
fn recline(
    time: Res<Time>,
    mode: Res<UiMode>,
    mut sleep: ResMut<Sleep>,
    me: Query<&Transform, (With<Player>, Without<PlayerCamera>, Without<ViewRoot>)>,
    mut cam: Query<&mut Transform, (With<PlayerCamera>, Without<ViewRoot>)>,
    mut gun: Query<&mut Transform, With<ViewRoot>>,
    mut up: Local<Option<Transform>>,
) {
    let Some((at, feet)) = sleep.pillow else { return };
    let (Ok(me), Ok(mut ct)) = (me.single(), cam.single_mut()) else { return };
    let dt = time.delta_secs().min(0.1);
    let down = *mode == UiMode::Asleep;
    sleep.lay = (sleep.lay + if down { dt / LIE } else { -dt / RISE }).clamp(0.0, 1.0);
    if !matches!(*mode, UiMode::Asleep | UiMode::Play) || !down && sleep.lay <= 0.0 {
        (sleep.pillow, sleep.lay, *up) = (None, 0.0, None);
        return;
    }
    // (On your feet the view's set afresh every frame; asleep it's left where it was.)
    let standing = if down { *up.get_or_insert(*ct) } else { *ct };
    let back = me.rotation.inverse();
    let flat = Transform { translation: back * (at - me.translation), rotation: back * Quat::from_rotation_y(feet) * Quat::from_rotation_x(1.12), ..default() };
    *ct = lying(&standing, &flat, sleep.lay);
    for mut g in &mut gun {
        g.translation.y -= 1.3 * (sleep.lay * 2.6).min(1.0).powi(2);
    }
}

#[derive(Component)]
struct Lids;
#[derive(Component)]
struct Line(u8);

fn setup(mut commands: Commands) {
    commands
        .spawn((
            Lids,
            crate::menu::KeepShown,
            GlobalZIndex(40),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(6), ..default() },
            BackgroundColor(Color::NONE),
            Pickable::IGNORE,
            Visibility::Hidden,
        ))
        .with_children(|p| {
            for (k, size) in [(0, 46.0), (1, 15.0), (2, 13.0)] {
                p.spawn((Line(k), Text::new(""), if k == 0 { fonts::with(&fonts::TITLE_MEDIUM, size) } else { fonts::regular(size) }, TextColor(Color::NONE), Pickable::IGNORE));
            }
        });
}

fn lids(mode: Res<UiMode>, clock: Res<DayClock>, binds: Res<Binds>, sleep: Res<Sleep>, mut q: Query<(&mut Visibility, &mut BackgroundColor), With<Lids>>, mut lines: Query<(&Line, &mut Text, &mut TextColor)>) {
    let k = sleep.dark;
    let show = k > 0.0 && !matches!(*mode, UiMode::Menu | UiMode::Dead);
    for (mut v, mut bg) in &mut q {
        v.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            bg.0 = Color::srgba(0.004, 0.004, 0.006, k * k * (3.0 - 2.0 * k));
        }
    }
    if !show {
        return;
    }
    // The words come once it's nearly dark, and go before the light comes back.
    let a = ((k - 0.75) / 0.25).clamp(0.0, 1.0);
    let (h, m) = clock.hhmm();
    for (l, mut t, mut c) in &mut lines {
        let (want, col) = match l.0 {
            0 => (format!("{h:02}:{:02}", m / 10 * 10), Color::srgb(0.86, 0.84, 0.78)),
            1 => (format!("Day {}", clock.day), Color::srgb(0.62, 0.60, 0.55)),
            _ => (format!("{} to get up", key_name(binds.key(Action::Interact))), Color::srgb(0.45, 0.44, 0.41)),
        };
        c.0 = col.with_alpha(a);
        if t.0 != want {
            t.0 = want;
        }
    }
}

pub struct RestPlugin;

impl Plugin for RestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sleep>().add_systems(Startup, setup).add_systems(Update, (labels, lie_down.before(crate::player::interact), asleep, lids).chain()).add_systems(PostUpdate, recline.before(TransformSystems::Propagate));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn you_lie_back_with_your_head_on_the_pillow() {
        use crate::building::Piece;
        for yaw in [0.0f32, 0.8, 2.5, -1.9] {
            let bed = Transform::from_xyz(10.0, 3.0, -4.0).with_rotation(Quat::from_rotation_y(yaw));
            let (at, feet) = pillow(&bed, Some(Piece::Bed), Vec3::ZERO);
            // Down the bed from the pillow is where your feet are.
            let foot = bed.transform_point(Vec3::new(0.0, 0.8, 0.9));
            assert!((at + Quat::from_rotation_y(feet) * Vec3::NEG_Z * 1.6).distance(foot) < 0.01);
            let standing = Transform::from_xyz(0.0, 1.62, 0.0).with_rotation(Quat::from_rotation_x(-0.6));
            let flat = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(feet) * Quat::from_rotation_x(1.12));
            let all: Vec<_> = (0..=100).map(|k| lying(&standing, &flat, k as f32 / 100.0)).collect();
            assert!(all[0].translation.distance(standing.translation) < 1e-4 && all[100].translation.distance(at) < 1e-4);
            assert!((all[100].rotation * Vec3::NEG_Z).y > 0.85, "looking up");
            let far = standing.translation.distance(at);
            assert!(all.windows(2).all(|w| w[0].translation.distance(w[1].translation) < far * 0.04 && w[0].rotation.angle_between(w[1].rotation) < 0.09));
        }
    }

    use crate::health::Part;

    #[test]
    fn you_sleep_to_the_morning_or_take_three_hours() {
        assert_eq!(hours_from(22.0), 8.5);
        assert_eq!(hours_from(2.0), 4.5);
        assert_eq!(hours_from(13.0), 3.0);
        // Close to morning already: a rest, not a minute's sleep.
        assert_eq!(hours_from(6.4), 3.0);
        for h in 0..24 {
            assert!((1.0..=12.5).contains(&hours_from(h as f32)));
        }
    }

    #[test]
    fn wounds_scavs_and_thirst_keep_you_up() {
        let (mut body, mut v) = (Body::default(), Vitals::default());
        assert_eq!(restless(&body, &v, 200.0), None);
        assert!(restless(&body, &v, 20.0).is_some());
        v.hydration = 5.0;
        assert!(restless(&body, &v, 200.0).is_some());
        v.hydration = 80.0;
        body.part_mut(Part::LeftLeg).bleed = Bleed::Light;
        assert!(restless(&body, &v, 200.0).is_some());
    }

    #[test]
    fn only_enemies_keep_you_up_and_most_of_all_the_ones_after_you() {
        use crate::ai::{Mode, Scav};
        let mut s = Scav::new(Vec3::ZERO, crate::items::ItemId::Rifle, false);
        s.mode = Mode::Patrol;
        assert_eq!(worry(&s, false, 3.0), f32::MAX, "a neighbour");
        assert!(worry(&s, true, 25.0) > TOO_CLOSE, "over the road, none the wiser");
        assert!(worry(&s, true, 15.0) < TOO_CLOSE, "next door");
        s.mode = Mode::Search;
        assert!(worry(&s, true, 40.0) < TOO_CLOSE, "looking for you");
        s.dead = true;
        assert_eq!(worry(&s, true, 3.0), f32::MAX);
    }

    #[test]
    fn a_night_mends_more_than_standing_about_but_does_not_replace_a_medkit() {
        let mut body = Body::default();
        body.hurt(Part::LeftLeg, 50.0);
        let mut v = Vitals::default();
        let before = (body.part(Part::LeftLeg).hp, v.hydration);
        // Eight and a half night hours of forty seconds each.
        let secs = 8.5 * 40.0;
        health::passing(secs, &mut body, &mut v, false);
        body.tick(secs * 2.0, true);
        let got = body.part(Part::LeftLeg).hp - before.0;
        assert!((20.0..45.0).contains(&got), "mended {got}");
        assert!(before.1 - v.hydration > 10.0);
    }
}
