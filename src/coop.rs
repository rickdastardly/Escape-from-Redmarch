//! Playing with friends. Each of you runs your own game; this tells the others what yours is doing
//! and shows you what theirs are (line.rs carries it).
//!
//! You're always run by your own game: where you are, what's in your hands and what's left of you.
//! A friend is a body here that goes where their game says, a tenth of a second or so behind, so
//! that what comes late or out of step still looks smooth. When something in your game hits that
//! body, the blow goes to theirs, and theirs decides what it did.

use crate::{
    ai::{Afar, HeldGun, Pose, Role, Scav, ScavAssets, spawn_for},
    ballistics::Bullet,
    factions::Side,
    health::Part,
    items::{Inventory, ItemId},
    line::{Call, Heard, Line, Room, Say},
    player::{Damage, Player, PlayerCamera},
    sky::{DayClock, ExposureState},
    terrain::Terrain,
    weapons::{FxAssets, Gunshot, HandKind, Hands},
    Notify, UiMode, WorldRng,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Goes up whenever the words below change: two games that don't speak the same don't play together.
const TALK: u16 = 1;
/// Times a second the others hear where you are.
const RATE: f32 = 20.0;
/// How far behind a friend is shown, seconds: enough for a couple of words to go missing.
const BEHIND: f64 = 0.16;
/// Friends are only drawn this near (and go again a little further off).
const NEAR: f32 = 420.0;

/// Everything one game says to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Word {
    Hello { talk: u16 },
    Me(Me),
    /// Bullets leaving a gun, to see and hear. What they do is up to the game that fired them.
    Shot(Shot),
    /// Something here has hit whoever's told.
    Hit(Wound),
    /// What time it is, from whoever runs the world.
    Clock { day: u32, t: f32, speed: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Me {
    /// By their own clock, seconds.
    when: f64,
    pose: Pose,
    gun: Option<ItemId>,
    mods: Vec<ItemId>,
    down: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    from: [f32; 3],
    /// One for each bullet or pellet: which way and how fast.
    ways: Vec<[f32; 3]>,
    round: ItemId,
    gun: ItemId,
    loud: f32,
}

/// A blow, before whoever it lands on has had their armour take its share.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wound {
    pub part: Part,
    pub amount: f32,
    pub pen: f32,
    pub from: [f32; 3],
}

/// Where somebody's been lately, to show them moving evenly however their words arrive.
#[derive(Default)]
struct Track {
    been: VecDeque<(f64, Pose)>,
    /// Our clock less theirs, going by the quickest words to arrive.
    ahead: Option<f64>,
}

impl Track {
    fn hear(&mut self, when: f64, now: f64, p: Pose) {
        let off = now - when;
        let ahead = self.ahead.get_or_insert(off);
        // (Their clock was started again, or ours has been stopped.)
        if (off - *ahead).abs() > 2.0 {
            *ahead = off;
            self.been.clear();
        }
        *ahead = if off < *ahead { off } else { *ahead + (off - *ahead) * 0.004 };
        if self.been.back().is_some_and(|b| b.0 >= when) {
            return;
        }
        self.been.push_back((when, p));
        while self.been.len() > 30 {
            self.been.pop_front();
        }
    }

    fn at(&self, now: f64) -> Option<Pose> {
        let when = now - self.ahead? - BEHIND;
        let next = self.been.iter().position(|b| b.0 > when);
        let (a, b) = match next {
            Some(0) => return Some(self.been[0].1),
            Some(i) => (&self.been[i - 1], &self.been[i]),
            // Nothing newer yet: on the way they were going, for a moment.
            None if self.been.len() > 1 => (&self.been[self.been.len() - 2], &self.been[self.been.len() - 1]),
            None => return self.been.back().map(|b| b.1),
        };
        let gap = (b.0 - a.0).max(1e-3);
        // A jump, not a stride: they've been put somewhere else.
        if Vec3::from_array(a.1.at).distance(b.1.at.into()) > 30.0 * gap as f32 + 3.0 {
            return Some(b.1);
        }
        let u = ((when - a.0) / gap).min(1.0 + 0.1 / gap) as f32;
        Some(a.1.towards(&b.1, u))
    }
}

#[derive(Default)]
struct Friend {
    name: String,
    /// They speak the same as us.
    known: bool,
    track: Track,
    last: Option<Me>,
    body: Option<Entity>,
}

/// Who you're playing with. There all the time; empty when you're on your own.
#[derive(Resource, Default)]
pub struct Friends {
    room: Room,
    them: HashMap<u8, Friend>,
}

impl Friends {
    /// Whether the world's yours to run: always, on your own.
    pub fn yours(&self) -> bool {
        self.room.you == self.room.runs
    }

    fn body(&self, n: u8) -> Option<Entity> {
        self.them.get(&n)?.body
    }
}

/// A friend's name, over their head.
#[derive(Component)]
struct NameTag(u8);

pub struct CoopPlugin;

impl Plugin for CoopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Friends>();
        let Some(call) = Call::asked() else { return };
        app.insert_resource(Line::open(call))
            .add_systems(PreUpdate, hear.run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, (show, names).chain().run_if(resource_exists::<ScavAssets>))
            .add_systems(PostUpdate, (tell, tell_shots, pass_on));
    }
}

fn say(line: &Line, w: &Word, loose: bool) {
    if let Ok(data) = postcard::to_allocvec(w) {
        line.say(Say::All { data, loose });
    }
}

#[allow(clippy::too_many_arguments)]
fn hear(
    mut commands: Commands,
    line: Res<Line>,
    time: Res<Time<Real>>,
    mut friends: ResMut<Friends>,
    (mut clock, mut rng, fx, exposure): (ResMut<DayClock>, ResMut<WorldRng>, Res<FxAssets>, Res<ExposureState>),
    (mut hurt, mut shots, mut notify): (MessageWriter<Damage>, MessageWriter<Gunshot>, MessageWriter<Notify>),
) {
    let now = time.elapsed_secs_f64();
    for h in line.hear() {
        match h {
            Heard::In { .. } => say(&line, &Word::Hello { talk: TALK }, false),
            Heard::Room(room) => {
                let here = |n: u8| room.people.iter().any(|p| p.n == n);
                friends.them.retain(|n, f| {
                    if !here(*n) {
                        notify.write(Notify(format!("{} has left", f.name)));
                        if let Some(e) = f.body {
                            commands.entity(e).despawn();
                        }
                    }
                    here(*n)
                });
                for p in room.people.iter().filter(|p| p.n != room.you) {
                    if !friends.them.contains_key(&p.n) {
                        notify.write(Notify(format!("{} is here", p.name)));
                        friends.them.insert(p.n, Friend { name: p.name.clone(), ..default() });
                        // (They weren't there to hear it the first time.)
                        say(&line, &Word::Hello { talk: TALK }, false);
                    }
                }
                friends.room = room;
            }
            Heard::From(n, data) => {
                let runs = friends.room.runs;
                let Some(f) = friends.them.get_mut(&n) else { continue };
                let Ok(word) = postcard::from_bytes::<Word>(&data) else { continue };
                if let Word::Hello { talk } = word {
                    if talk != TALK && !f.known {
                        notify.write(Notify(format!("{} has another version of the game. You both need the newest one.", f.name)));
                    }
                    f.known = talk == TALK;
                    continue;
                }
                if !f.known {
                    continue;
                }
                match word {
                    Word::Hello { .. } => {}
                    Word::Me(me) => {
                        if me.pose.at.iter().all(|v| v.is_finite()) && me.pose.yaw.is_finite() {
                            f.track.hear(me.when, now, me.pose);
                            f.last = Some(me);
                        }
                    }
                    Word::Shot(s) => {
                        let Some(owner) = f.body else { continue };
                        let from = Vec3::from_array(s.from);
                        // To see, not to feel: their own game says what these hit.
                        let round = crate::ballistics::Round { damage: 0.0, ..crate::ballistics::round(s.round) };
                        for (i, w) in s.ways.iter().take(12).enumerate() {
                            let v = Vec3::from_array(*w);
                            let speed = v.length();
                            if speed.is_finite() && speed > 1.0 {
                                crate::ballistics::spawn_bullet(&mut commands, &fx, Bullet::new(from, v / speed, speed, round, false, Some(owner)), from, i < 3);
                            }
                        }
                        if s.loud >= 50.0 {
                            let way = s.ways.first().map_or(Vec3::NEG_Z, |w| Vec3::from_array(*w).normalize_or(Vec3::NEG_Z));
                            crate::weapons::spawn_muzzle_flash(&mut commands, &fx, from, way, &mut rng.0);
                            crate::weapons::spawn_flash_light(&mut commands, from, exposure.ev100);
                        }
                        shots.write(Gunshot { pos: from, by_player: false, crack: None, loud: s.loud.clamp(0.0, 400.0), gun: Some(HandKind::from_item(s.gun)) });
                    }
                    Word::Hit(w) => {
                        if w.amount.is_finite() && w.pen.is_finite() {
                            hurt.write(Damage { part: w.part, amount: w.amount.clamp(0.0, 400.0), pen: w.pen.clamp(0.0, 100.0), from: w.from.into() });
                        }
                    }
                    Word::Clock { day, t, speed } => {
                        if n == runs && t.is_finite() && (0.0..1.0).contains(&t) {
                            // A little out is put right a little at a time, so the sun never jumps.
                            let off = (day as f32 - clock.day as f32) + (t - clock.t);
                            if off.abs() > 0.004 {
                                (clock.day, clock.t) = (day, t);
                            } else {
                                clock.t = (clock.t + off * 0.2).clamp(0.0, 0.99999);
                            }
                            clock.speed = speed.clamp(0.0, 1000.0);
                        }
                    }
                }
            }
            Heard::Saved { ok, .. } => {
                if !ok {
                    warn!("the server wouldn't take a save");
                }
            }
            Heard::Lost => {
                if !friends.them.is_empty() {
                    notify.write(Notify("Lost touch with the server. Trying again.".into()));
                }
                for (_, f) in friends.them.drain() {
                    if let Some(e) = f.body {
                        commands.entity(e).despawn();
                    }
                }
                friends.room = default();
            }
            Heard::Shut(why) => {
                notify.write(Notify(format!("You're on your own now. {why}")));
            }
        }
    }
}

/// Friends near enough to see are bodies, moved to where their games say.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<ScavAssets>,
    terrain: Res<Terrain>,
    mut friends: ResMut<Friends>,
    mut rng: ResMut<WorldRng>,
    you: Query<&Transform, (With<Player>, Without<Scav>)>,
    mut bodies: Query<(&mut Transform, &mut Scav, &HeldGun)>,
) {
    let now = time.elapsed_secs_f64();
    let Ok(you) = you.single() else { return };
    for (n, f) in friends.them.iter_mut() {
        let (Some(p), Some(me)) = (f.track.at(now), &f.last) else { continue };
        let at = Vec3::from_array(p.at);
        let far = you.translation.distance(at);
        // Down in one place and up in another is somebody new, as far as the body goes.
        let up_again = !me.down && f.body.and_then(|e| bodies.get(e).ok()).is_some_and(|b| b.1.dead);
        if let Some(e) = f.body.filter(|e| far > NEAR + 40.0 || up_again || bodies.get(*e).is_err()) {
            if let Ok(mut c) = commands.get_entity(e) {
                c.despawn();
            }
            f.body = None;
        }
        let gun = me.gun.filter(|g| g.magazine().is_some());
        let Some(e) = f.body else {
            if far < NEAR && !me.down {
                let e = spawn_for(&mut commands, &assets, &terrain, at, at, false, Role::Scav, Side::Yours, Some(assets.soldier()), Some(gun.unwrap_or(ItemId::Pistol)), &mut rng.0);
                let friend = *n;
                commands.queue(move |w: &mut World| {
                    if let Some(mut s) = w.get_mut::<Scav>(e) {
                        (s.afar, s.mods) = (Some(Afar { friend, id: 0 }), Vec::new());
                    }
                });
                f.body = Some(e);
            }
            continue;
        };
        let Ok((mut tr, mut s, held)) = bodies.get_mut(e) else { continue };
        if s.dead {
            continue;
        }
        if me.down {
            (s.dead, s.death_t) = (true, 0.0);
            continue;
        }
        (tr.translation, tr.rotation) = (at, Quat::from_rotation_y(p.yaw));
        s.stand(&p);
        s.hp = 100.0;
        // What's in their hands. A tool or nothing leaves a pistol on their hip.
        let (gun, mods) = gun.map_or((ItemId::Pistol, &[][..]), |g| (g, &me.mods[..]));
        if gun != s.weapon || mods != s.mods {
            (s.weapon, s.mods) = (gun, mods.to_vec());
            commands.entity(held.gun).despawn_related::<Children>().with_children(|g| assets.arm(g, gun, mods));
        }
        // What's been done to them here goes to their own game to be felt.
    }
}

/// Where you are and what you're holding, twenty times a second. And the time, if it's yours to say.
#[allow(clippy::too_many_arguments)]
fn tell(
    line: Res<Line>,
    time: Res<Time<Real>>,
    friends: Res<Friends>,
    (mode, inv, hands, clock): (Res<UiMode>, Res<Inventory>, Res<Hands>, Res<DayClock>),
    you: Query<(&Transform, &Player)>,
    fired: Query<&Bullet, Added<Bullet>>,
    (mut next, mut next_clock, mut shots): (Local<f32>, Local<f32>, Local<u32>),
) {
    if fired.iter().any(|b| b.by_player) {
        *shots = shots.wrapping_add(1);
    }
    if friends.them.is_empty() {
        return;
    }
    *next -= time.delta_secs();
    *next_clock -= time.delta_secs();
    if *next_clock <= 0.0 && friends.yours() {
        *next_clock = 3.0;
        say(&line, &Word::Clock { day: clock.day, t: clock.t, speed: clock.speed }, true);
    }
    let Ok((tr, p)) = you.single() else { return };
    if *next > 0.0 {
        return;
    }
    *next = (*next + 1.0 / RATE).max(0.0);
    let held = inv.hand_item();
    let gun = held.filter(|i| i.id.magazine().is_some());
    let ready = gun.is_some() && !p.sprinting && (hands.ads > 0.2 || p.since_shot < 2.5);
    let me = Me {
        when: time.elapsed_secs_f64(),
        pose: Pose {
            at: tr.translation.to_array(),
            yaw: p.yaw,
            pitch: if ready { p.pitch } else { 0.0 },
            look: [p.glance.x, if ready { 0.0 } else { p.pitch }],
            speed: p.vel.xz().length(),
            crouch: p.crouch > 0.5 || p.prone > 0.5,
            aiming: ready,
            raised: ready,
            reload: [hands.reload.unwrap_or(0.0), hands.reload_total],
            shots: *shots,
        },
        gun: held.map(|i| i.id),
        mods: gun.map(|i| i.mods.clone()).unwrap_or_default(),
        down: *mode == UiMode::Dead,
    };
    say(&line, &Word::Me(me), true);
}

fn tell_shots(line: Res<Line>, friends: Res<Friends>, inv: Res<Inventory>, mut shots: MessageReader<Gunshot>, fired: Query<&Bullet, Added<Bullet>>) {
    let heard: Vec<&Gunshot> = shots.read().filter(|s| s.by_player && s.gun.is_some()).collect();
    if friends.them.is_empty() {
        return;
    }
    let mine: Vec<&Bullet> = fired.iter().filter(|b| b.by_player).collect();
    let (Some(s), Some(b), Some(held)) = (heard.first(), mine.first(), inv.hand_item()) else { return };
    let round = held.round().or(held.id.rounds().first().copied()).unwrap_or(ItemId::Ammo9);
    say(&line, &Word::Shot(Shot { from: b.pos.to_array(), ways: mine.iter().take(12).map(|b| b.vel.to_array()).collect(), round, gun: held.id, loud: s.loud }), false);
}

/// Blows that landed on a friend here go to their game to be felt.
fn pass_on(line: Res<Line>, mut bodies: Query<&mut Scav>) {
    for mut s in &mut bodies {
        let Some(who) = s.afar.filter(|_| !s.wounds.is_empty()) else { continue };
        for w in std::mem::take(&mut s.wounds) {
            // (A friend's own bullets are only for show here, and do nothing.)
            if who.id == 0 && w.amount > 0.0 {
                if let Ok(data) = postcard::to_allocvec(&Word::Hit(w)) {
                    line.say(Say::To(who.friend, data));
                }
            }
        }
    }
}

/// Their names over their heads, smaller the further off they are.
fn names(
    mut commands: Commands,
    friends: Res<Friends>,
    mode: Res<UiMode>,
    (cam, view): (Query<(&Camera, &GlobalTransform), With<PlayerCamera>>, Res<crate::smooth::ViewScale>),
    bodies: Query<(&Transform, &Scav)>,
    mut tags: Query<(Entity, &NameTag, &mut Node, &mut Visibility, &mut TextColor)>,
) {
    let Ok((camera, eye)) = cam.single() else { return };
    for (n, f) in &friends.them {
        if !tags.iter().any(|t| t.1.0 == *n) {
            commands.spawn((NameTag(*n), Text::new(f.name.clone()), crate::hud::font(15.0), TextColor(Color::WHITE), Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden, Pickable::IGNORE));
        }
    }
    for (e, tag, mut node, mut vis, mut color) in &mut tags {
        if !friends.them.contains_key(&tag.0) {
            commands.entity(e).despawn();
            continue;
        }
        let at = friends.body(tag.0).and_then(|b| bodies.get(b).ok()).filter(|(_, s)| !s.dead).map(|(t, s)| t.translation + s.skull + Vec3::Y * 0.32);
        let on = at.filter(|_| *mode == UiMode::Play).and_then(|p| Some((camera.world_to_viewport(eye, p).ok()? / view.0, p.distance(eye.translation()))));
        vis.set_if_neq(if on.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((s, far)) = on {
            let wide = friends.them[&tag.0].name.chars().count() as f32 * 7.4;
            (node.left, node.top) = (px(s.x - wide * 0.5), px(s.y - 20.0));
            color.0 = Color::srgba(0.78, 0.9, 0.72, (1.15 - far / 160.0).clamp(0.35, 0.95));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32) -> Pose {
        Pose { at: [x, 0.0, 0.0], yaw: 0.0, pitch: 0.0, look: [0.0; 2], speed: 4.0, crouch: false, aiming: false, raised: false, reload: [0.0; 2], shots: 0 }
    }

    /// Words late by up to 80 ms, a fifth of them lost and some out of order: a friend running
    /// still moves evenly, and never backwards.
    #[test]
    fn a_friend_runs_smoothly_on_a_poor_line() {
        use rand::{Rng, SeedableRng};
        let mut rng = rand::rngs::StdRng::seed_from_u64(5);
        let mut words: Vec<(f64, f64)> = (0..400).map(|i| i as f64 / 20.0).filter_map(|t| (rng.random::<f32>() > 0.2).then(|| (t + 1000.04 + rng.random_range(0.0..0.08), t))).collect();
        words.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut track, mut words, mut last) = (Track::default(), words.into_iter().peekable(), None);
        let mut worst = 0.0f32;
        for f in 0..1100 {
            let now = 1000.5 + f as f64 / 60.0;
            while let Some((_, t)) = words.next_if(|w| w.0 <= now) {
                track.hear(t, now, pose(t as f32 * 4.0));
            }
            let x = track.at(now).unwrap().at[0];
            if let Some(was) = last.replace(x).filter(|_| f > 60) {
                assert!(x >= was - 0.02, "backwards at {f}: {was} to {x}");
                worst = worst.max(((x - was) - 4.0 / 60.0).abs());
            }
            // And not far from where they really are.
            assert!((now as f32 - 1000.0) * 4.0 - x < 1.3, "{f} {x}");
        }
        assert!(worst < 0.09, "{worst}");
    }

    #[test]
    fn turning_goes_the_short_way() {
        let (a, b) = (Pose { yaw: 3.0, ..pose(0.0) }, Pose { yaw: -3.0, ..pose(0.0) });
        assert!((a.towards(&b, 0.5).yaw - std::f32::consts::PI).abs() < 0.01);
    }

    /// What's said twenty times a second is small.
    #[test]
    fn words_are_short_and_rubbish_is_not_a_word() {
        let me = Word::Me(Me { when: 1234.5, pose: pose(1.0), gun: Some(ItemId::Ak74m), mods: vec![ItemId::Suppressor545, ItemId::Mag545x45], down: false });
        let data = postcard::to_allocvec(&me).unwrap();
        assert!(data.len() < 80, "{}", data.len());
        assert_eq!(postcard::from_bytes::<Word>(&data).unwrap(), me);
        assert!(postcard::from_bytes::<Word>(&[200, 1, 2]).is_err() && postcard::from_bytes::<Word>(&data[..20]).is_err());
    }

    /// Somebody to look at: walks, runs and shoots round a spot until it's stopped.
    /// `REDMARCH_LINE=.. REDMARCH_PASS=.. REDMARCH_WORLD=.. AT=x,z cargo test a_friend_to_look_at -- --ignored`
    #[test]
    #[ignore = "a friend to look at, not a check"]
    fn a_friend_to_look_at() {
        let line = Line::open(Call::asked().unwrap());
        let at: Vec<f32> = std::env::var("AT").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
        let ground = crate::terrain::Terrain::generate(crate::terrain::SEED);
        let start = std::time::Instant::now();
        let mut shots = 0;
        while start.elapsed().as_secs() < 900 {
            for h in line.hear() {
                match h {
                    Heard::In { .. } => say(&line, &Word::Hello { talk: TALK }, false),
                    Heard::Room(r) => {
                        println!("{r:?}");
                        say(&line, &Word::Hello { talk: TALK }, false);
                    }
                    Heard::From(n, d) => match postcard::from_bytes::<Word>(&d) {
                        Ok(Word::Me(_)) => {}
                        w => println!("{n}: {w:?}"),
                    },
                    h => println!("{h:?}"),
                }
            }
            let t = start.elapsed().as_secs_f64();
            let a = t as f32 * 0.5;
            let (still, shooting) = (t % 12.0 > 7.0, t % 12.0 > 9.0);
            let yaw = if still { 0.0 } else { std::f32::consts::PI - a };
            let hold = if still { ((t / 12.0).floor() * 12.0 + 7.0) as f32 * 0.5 } else { a };
            let (x, z) = (at[0] + hold.cos() * 3.0, at[1] + hold.sin() * 3.0);
            let spot = [x, ground.height(x, z), z];
            if shooting && (t * 20.0) as u32 % 4 == 0 {
                shots += 1;
                say(&line, &Word::Shot(Shot { from: [spot[0], spot[1] + 1.45, spot[2] - 0.8], ways: vec![[0.0, 5.0, -850.0]], round: ItemId::Ammo545, gun: ItemId::Ak74m, loud: 150.0 }), false);
            }
            let pose = Pose { at: spot, yaw, pitch: 0.0, look: [0.0; 2], speed: if still { 0.0 } else { 1.5 }, crouch: false, aiming: still, raised: still, reload: [0.0; 2], shots };
            say(&line, &Word::Me(Me { when: t, pose, gun: Some(ItemId::Ak74m), mods: vec![], down: false }), true);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}
