//! Playing with friends. Each of you runs your own game; this tells the others what yours is doing
//! and shows you what theirs are (line.rs carries it).
//!
//! You're always run by your own game: where you are, what's in your hands and what's left of you.
//! A friend is a body here that goes where their game says, a tenth of a second or so behind, so
//! that what comes late or out of step still looks smooth. When something in your game hits that
//! body, the blow goes to theirs, and theirs decides what it did.

use crate::{
    felling::Blow,
    grenade::Throw,
    monkey::Held,
    settings::{Action, Binds},
    ai::{Afar, HeldGun, Looks, Pose, Role, Scav, ScavAssets, Undressed, embody, hit_scav, lie},
    ballistics::Bullet,
    factions::Side,
    health::Part,
    homes::Homes,
    items::{Category, Inventory, Item, ItemId, LootBox},
    line::{Call, Heard, Line, Room, Say},
    player::{Damage, Player, PlayerCamera},
    sky::{DayClock, ExposureState},
    weapons::{FxAssets, Gunshot, HandKind, Hands},
    Interact, Interactable, Notify, UiMode, WorldRng,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Goes up whenever the words below change: two games that don't speak the same don't play together.
pub const TALK: u16 = 4;
/// How long a friend has to get you up, and how long it takes them.
const HELD_ON: f32 = 120.0;
const GETTING_UP: f32 = 4.0;
/// Times a second the others hear where you are.
const RATE: f32 = 20.0;
/// How far behind a friend is shown, seconds: enough for a couple of words to go missing.
pub const BEHIND: f64 = 0.16;
/// Times a second they hear about everybody else your game looks after, and how near to a friend
/// somebody has to be to be worth a word.
pub const FOLK_RATE: f32 = 12.0;
const FOLK_NEAR: f32 = 260.0;
/// A friend this near somebody still wants them there when you've gone.
const STAYS: f32 = 200.0;
/// What one of you does for a task counts for the other this near.
const TOGETHER: f32 = 200.0;
/// Friends are only drawn this near (and go again a little further off).
const NEAR: f32 = 420.0;

/// Everything one game says to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Word {
    Hello { talk: u16 },
    Me(Me),
    /// Bullets leaving a gun, to see and hear. What they do is up to the game that fired them.
    Shot(Shot),
    /// Something here has hit whoever's told: them, or somebody their game looks after.
    Hit { who: u32, wound: Wound },
    /// Somebody new that my game looks after, near enough to matter to you.
    New(Soul),
    /// Where they all are.
    Folk { when: f64, them: Vec<(u32, Pose)> },
    /// Down for good, whoever's doing it was, and what's on them (as a save has it, since things
    /// leave out what they haven't got).
    Fell { who: u32, at: [f32; 3], yaw: f32, fall: u8, by: Option<u8>, head: bool, blast: bool, left: String },
    /// The truck I'm driving, and how.
    Drive(crate::drive::Lead),
    /// Too far off to bother with, or put away.
    Gone(u32),
    /// Yours from here, if you're `to`: they're near you and I've gone. What's left of them, and
    /// which camp they belong to.
    Take { who: u32, to: u8, hp: f32, home: Option<u16> },
    /// I run this world and you've just come: whatever you had before, this is how it is. (All of
    /// it follows.)
    Afresh,
    /// How things are now (share.rs).
    Things(Vec<crate::share::Is>),
    /// Something's coming down on a parachute, there.
    Crate([f32; 3]),
    /// Something done towards a task, which counts for whoever's near and at the same one: which
    /// task, which part of it, and how much.
    Helped { id: String, k: u8, n: u32, at: [f32; 3] },
    /// A grenade, on its way.
    Throw { kind: ItemId, from: [f32; 3], vel: [f32; 3], fuse: Option<f32> },
    /// A blow at a tree or a rock.
    Blow { what: crate::land::Planted, at: [f32; 3], normal: [f32; 3], dir: [f32; 3], left: f32 },
    /// I've got you up.
    Up,
    /// What I've open, and nobody else can have till I'm done.
    Using(Option<crate::share::Key>),
    /// The camps with people of mine in them, which nobody else need fill.
    Mine(Vec<u16>),
    /// A camp with nobody left, and the day somebody's back.
    Empty(u16, f32),
    /// What time it is, from whoever runs the world.
    Clock { day: u32, t: f32, speed: f32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Me {
    /// By their own clock, seconds.
    pub when: f64,
    pub pose: Pose,
    pub gun: Option<ItemId>,
    pub mods: Vec<ItemId>,
    pub down: bool,
    /// The truck they're in, and whether somebody else is driving it.
    pub seat: Option<(u16, bool)>,
    pub asleep: bool,
    /// Everything they've got on.
    pub worn: Vec<ItemId>,
    /// The light on their gun's on.
    pub light: bool,
}

/// Everything there is to know of a scav to put one just like them in another game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Soul {
    who: u32,
    looks: Looks,
    gun: ItemId,
    mods: Vec<ItemId>,
    vest: Option<(ItemId, f32)>,
    helmet: Option<(ItemId, f32)>,
    pack: Option<ItemId>,
    also: Vec<ItemId>,
    side: Side,
    role: u8,
    raid: bool,
    pose: Pose,
}

impl Soul {
    pub fn of(who: u32, s: &Scav, at: Vec3) -> Self {
        Self { who, looks: s.looks.clone(), gun: s.weapon, mods: s.mods.clone(), vest: s.vest, helmet: s.helmet, pack: s.pack, also: s.also.clone(), side: s.side, role: s.role.told(), raid: s.raid, pose: s.pose(at) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    /// Whose gun: 0 for the player's own.
    pub who: u32,
    pub from: [f32; 3],
    /// One for each bullet or pellet: which way and how fast.
    pub ways: Vec<[f32; 3]>,
    pub round: ItemId,
    pub gun: ItemId,
    pub loud: f32,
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
    /// Their name again, for the maps, which want it for good.
    label: &'static str,
    name: String,
    /// They speak the same as us.
    known: bool,
    track: Track,
    last: Option<Me>,
    body: Option<Entity>,
    /// The body that sits in a truck for them, and where: the truck's number, and whether they're beside the driver.
    sits: Option<((u16, bool), Entity)>,
    /// Whoever their game looks after that ours has been told of.
    souls: HashMap<u32, (Entity, Track)>,
    camps: Vec<u16>,
    /// The light on their gun, while it's on.
    lit: Option<Entity>,
    /// Seconds since they went down.
    down: f32,
}

impl Friend {
    fn who(&self, id: u32) -> Option<Entity> {
        if id == 0 { self.body } else { self.souls.get(&id).map(|s| s.0) }
    }

    /// How far off they are from somewhere.
    fn away(&self, from: Vec2) -> Option<f32> {
        self.known.then_some(Vec3::from_array(self.last.as_ref()?.pose.at).xz().distance(from))
    }

    fn bodies(&self) -> impl Iterator<Item = Entity> + '_ {
        self.body.into_iter().chain(self.sits.map(|s| s.1)).chain(self.souls.values().map(|s| s.0))
    }
}

/// Who you're playing with. There all the time; empty when you're on your own.
#[derive(Resource, Default)]
pub struct Friends {
    room: Room,
    them: HashMap<u8, Friend>,
    /// Somebody's got you up, just now.
    up: Option<String>,
}

impl Friends {
    /// Whether the world's yours to run: always, on your own.
    pub fn yours(&self) -> bool {
        self.room.you == self.room.runs
    }

    /// Everybody you've been told of, and where they were last heard to be standing.
    pub fn standing(&self) -> Vec<(&str, Option<Vec3>)> {
        self.them.values().map(|f| (f.name.as_str(), f.last.as_ref().map(|m| m.pose.at.into()))).collect()
    }

    /// Whether something that only wants doing once is this game's to do: yours, if you're the
    /// nearest to where it is.
    pub fn falls_to_you(&self, at: Vec3, you: Vec3) -> bool {
        let far = you.xz().distance(at.xz());
        !self.them.iter().filter_map(|(n, f)| Some((*n, f.away(at.xz())?))).any(|(n, d)| (d, n) < (far, self.room.you))
    }

    /// Whether you're the one of those about who sees to what turns up by itself.
    pub fn first_about(&self, you: Vec2) -> bool {
        !self.them.iter().any(|(n, f)| *n < self.room.you && f.away(you).is_some_and(|d| d < 300.0))
    }

    /// Somebody's to be put away, now that you've left them behind. If a friend's still there,
    /// their game has them from here.
    pub fn part(&self, commands: &mut Commands, e: Entity, at: Vec2, home: Option<u16>) {
        match self.them.iter().filter_map(|(n, f)| Some((f.away(at)?, *n))).min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((d, to)) if d < STAYS => _ = commands.entity(e).insert(Parting { to, home }),
            _ => commands.entity(e).despawn(),
        }
    }

    /// Put away everybody their games look after.
    pub fn see_off(&mut self, commands: &mut Commands) {
        for (e, _) in self.them.values_mut().flat_map(|f| f.souls.drain()).map(|s| s.1) {
            commands.entity(e).try_despawn();
        }
    }

    /// Whether anybody's here but you.
    pub fn company(&self) -> bool {
        self.them.values().any(|f| f.known)
    }

    /// Who might still get you up that long after you went down, and how long they've got.
    pub fn can_help(&self, down: f32) -> Option<(&str, f32)> {
        let f = self.them.values().find(|f| f.known && f.last.as_ref().is_some_and(|m| !m.down))?;
        (down < HELD_ON).then(|| (f.name.as_str(), HELD_ON - down))
    }

    pub fn name(&self, n: u8) -> Option<&str> {
        Some(&self.them.get(&n)?.name)
    }

    /// Where they all are, for the maps.
    pub fn places(&self) -> impl Iterator<Item = (Vec2, &'static str)> + '_ {
        // (Somebody with no name is nobody you know.)
        self.them.values().filter(|f| f.known && !f.name.is_empty()).filter_map(|f| Some((Vec3::from_array(f.last.as_ref()?.pose.at).xz(), f.label)))
    }

    /// Somebody who isn't asleep, if anybody isn't.
    pub fn awake(&self) -> Option<&str> {
        self.them.values().find(|f| f.known && f.last.as_ref().is_some_and(|m| !m.asleep)).map(|f| f.name.as_str())
    }

    /// Whether they sat down before you, which settles things nobody else will.
    pub fn before_you(&self, n: u8) -> bool {
        n < self.room.you
    }

    pub fn body(&self, n: u8) -> Option<Entity> {
        self.them.get(&n)?.body
    }
}

/// Being handed over to a friend's game.
#[derive(Component)]
struct Parting {
    to: u8,
    home: Option<u16>,
}

/// A friend's name, over their head.
#[derive(Component)]
pub(crate) struct NameTag(u8);

/// Whether what goes on whoever's where is for this game to see to.
pub fn yours(friends: Res<Friends>) -> bool {
    friends.yours()
}

pub struct CoopPlugin;

impl Plugin for CoopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Friends>().init_resource::<Ours>().init_resource::<Asides>();
        let Some(call) = Call::asked() else { return };
        app.insert_resource(Line::open(call))
            .add_systems(PreUpdate, hear.run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, (show, names).chain().run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, (seat_them, take_lead).chain().before(crate::drive::roll).run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, (help, got_up).run_if(resource_exists::<ScavAssets>))
            .add_systems(Update, show_folk.run_if(resource_exists::<ScavAssets>))
            .add_systems(PostUpdate, (tell, tell_shots, pass_on, tell_folk, tell_tasks, tell_throws));
    }
}

/// What came up the line that isn't about friends, kept for raid.rs.
#[derive(Resource, Default)]
pub struct Asides {
    pub raid: Vec<tungstenite::Bytes>,
    /// The line's up, or down for now, or down for good and why.
    pub up: Option<Result<bool, String>>,
}

/// On a raid everybody else is a stranger: they're shown as friends are, but only what the server
/// lets on, and nobody says who they are.
pub fn raid(app: &mut App) {
    let on = |line: Option<Res<Line>>, assets: Option<Res<ScavAssets>>, kept: Res<crate::save::Kept>| kept.online && line.is_some() && assets.is_some();
    app.add_systems(PreUpdate, hear.run_if(on)).add_systems(Update, (show, show_folk).run_if(on)).add_systems(PostUpdate, (tell, tell_shots).run_if(on));
}

pub fn say(line: &Line, w: &Word, loose: bool) {
    if let Ok(data) = postcard::to_allocvec(w) {
        line.say(Say::All { data, loose });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hear(
    mut commands: Commands,
    line: Res<Line>,
    time: Res<Time<Real>>,
    mut friends: ResMut<Friends>,
    (mut clock, mut rng, fx, exposure): (ResMut<DayClock>, ResMut<WorldRng>, Res<FxAssets>, Res<ExposureState>),
    (mut hurt, mut shots, mut notify): (MessageWriter<Damage>, MessageWriter<Gunshot>, MessageWriter<Notify>),
    (assets, mut homes, mut ours): (Res<ScavAssets>, ResMut<Homes>, ResMut<Ours>),
    (mut shared, mut kept, mut asides): (ResMut<crate::share::Shared>, ResMut<crate::save::Kept>, ResMut<Asides>),
    (land, nodes, mut throws, mut blows): (Option<Res<crate::land::Land>>, Query<&crate::world::ResourceNode>, MessageWriter<Throw>, MessageWriter<Blow>),
    (mut story, yours): (ResMut<crate::story::Story>, Query<&Transform, (With<Player>, Without<Scav>)>),
    mut scavs: Query<(&mut Scav, &mut Transform)>,
) {
    let now = time.elapsed_secs_f64();
    let away = |commands: &mut Commands, f: &Friend| {
        for e in f.bodies() {
            if let Ok(mut c) = commands.get_entity(e) {
                c.despawn();
            }
        }
    };
    let mut greet = kept.begun && !std::mem::replace(&mut ours.begun, kept.begun);
    for h in line.hear() {
        match h {
            // (You're only in once your own game's how it was left.)
            Heard::In { world, own } => {
                kept.arrived(world, own);
                ours.back = kept.begun;
            }
            Heard::Raid(data) => {
                asides.raid.push(data);
            }
            Heard::Room(room) => {
                let here = |n: u8| room.people.iter().any(|p| p.n == n);
                friends.them.retain(|n, f| {
                    if !here(*n) {
                        if !kept.online {
                            notify.write(Notify(format!("{} has left", f.name)));
                        }
                        away(&mut commands, f);
                    }
                    here(*n)
                });
                for p in room.people.iter().filter(|p| p.n != room.you) {
                    if !friends.them.contains_key(&p.n) {
                        if !kept.online {
                            notify.write(Notify(format!("{} is here", p.name)));
                        }
                        friends.them.insert(p.n, Friend { name: p.name.clone(), label: Box::leak(p.name.clone().into_boxed_str()), ..default() });
                        // (They weren't there to hear it the first time.)
                        (ours.again, ours.camps) = (true, Vec::new());
                        greet = true;
                    }
                }
                friends.room = room;
                // (What was saved while the line was down never got there.)
                kept.back |= std::mem::take(&mut ours.back);
                shared.using.retain(|n, _| friends.them.contains_key(n));
                homes.theirs = friends.them.values().flat_map(|f| f.camps.iter().copied()).collect();
            }
            Heard::From(n, data) => {
                let (runs, you) = (friends.room.runs, friends.room.you);
                let Some(f) = friends.them.get_mut(&n) else { continue };
                let Ok(word) = postcard::from_bytes::<Word>(&data) else { continue };
                if let Word::Hello { talk } = word {
                    if talk != TALK && !f.known {
                        notify.write(Notify(format!("{} has another version of the game. You both need the newest one.", f.name)));
                    }
                    // Whoever runs the world tells them all about it.
                    if talk == TALK && !f.known && runs == you {
                        if let Ok(data) = postcard::to_allocvec(&Word::Afresh) {
                            line.say(Say::To(n, data));
                        }
                        for (i, back) in homes.save(clock.now()) {
                            if let Ok(data) = postcard::to_allocvec(&Word::Empty(i, back)) {
                                line.say(Say::To(n, data));
                            }
                        }
                        shared.all = true;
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
                        let Some(owner) = f.who(s.who) else { continue };
                        let from = Vec3::from_array(s.from);
                        if !from.is_finite() {
                            continue;
                        }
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
                    Word::Hit { who, wound: w } => {
                        if !w.amount.is_finite() || !w.pen.is_finite() || w.amount <= 0.0 {
                            continue;
                        }
                        if let Some(e) = ours.told.get(&who) {
                            let Ok((mut s, _)) = scavs.get_mut(*e) else { continue };
                            if !s.dead {
                                hit_scav(&mut s, w.part, w.amount.min(4000.0), w.pen.clamp(0.0, 100.0), w.from.into(), &mut rng.0);
                                // They know who that was, and so do the rest of theirs.
                                (s.by_player, s.by_friend, s.riled, s.foe) = (false, Some(n), 600.0, f.body);
                                let whose = (s.side, *e);
                                ours.riled.push(whose);
                            }
                        } else if who == 0 {
                            hurt.write(Damage { part: w.part, amount: w.amount.clamp(0.0, 400.0), pen: w.pen.clamp(0.0, 100.0), from: w.from.into() });
                        }
                    }
                    Word::New(s) => {
                        let at = Vec3::from_array(s.pose.at);
                        if !at.is_finite() || f.souls.len() > 60 || f.souls.contains_key(&s.who) {
                            continue;
                        }
                        let kitted = !matches!(s.looks, Looks::Body(n) if n > 1);
                        let mut b = Scav::new(at, if s.gun.magazine().is_some() { s.gun } else { ItemId::Pistol }, s.raid);
                        (b.looks, b.mods, b.vest, b.helmet, b.pack, b.also) = (s.looks, s.mods, s.vest, s.helmet, s.pack, s.also);
                        // (Only our own people come from files, and only from the one folder.)
                        if matches!(&b.looks, Looks::Face(f) if !f.starts_with("characters/") || f.contains("..")) {
                            b.looks = Looks::Body(0);
                        }
                        (b.side, b.role, b.afar) = (s.side, Role::heard(s.role), Some(Afar { friend: n, id: s.who }));
                        b.stand(&s.pose);
                        let e = embody(&mut commands, &assets, b, at, kitted);
                        f.souls.insert(s.who, (e, Track::default()));
                    }
                    Word::Folk { when, them } => {
                        for (id, p) in them {
                            if let Some(s) = f.souls.get_mut(&id).filter(|_| p.at.iter().all(|v| v.is_finite()) && p.yaw.is_finite()) {
                                s.1.hear(when, now, p);
                            }
                        }
                    }
                    Word::Fell { who, at, yaw, fall, by, head, blast, left } => {
                        let Some((e, _)) = f.souls.remove(&who) else { continue };
                        let Ok((mut s, mut tr)) = scavs.get_mut(e) else { continue };
                        let at = Vec3::from_array(at);
                        if !at.is_finite() || !yaw.is_finite() {
                            commands.entity(e).despawn();
                            continue;
                        }
                        (tr.translation, tr.rotation) = (at, Quat::from_rotation_y(yaw));
                        (s.dead, s.death_t, s.fall, s.yaw, s.head, s.blast, s.hp) = (true, 0.0, fall, yaw, head, blast, 0.0);
                        s.by_player = by == Some(you);
                        s.afar = None;
                        if kept.online {
                            // (What was on them is lying there for whoever gets to it: raid.rs.)
                            continue;
                        }
                        let boss = s.role == Role::Sexton;
                        let items = serde_json::from_str::<Vec<Item>>(&left).unwrap_or_default().into_iter().map(Item::again).collect();
                        commands.entity(e).insert(crate::share::Fallen(n, who));
                        lie(&mut commands, e, boss.then_some("the Sexton"), LootBox::filled(if boss { "The Sexton" } else { "Scav body" }, 8, 9, items));
                    }
                    Word::Gone(who) => {
                        if let Some((e, _)) = f.souls.remove(&who)
                            && let Ok(mut c) = commands.get_entity(e)
                        {
                            c.despawn();
                        }
                    }
                    Word::Take { who, to, hp, home } => {
                        let Some((e, _)) = f.souls.remove(&who) else { continue };
                        let Ok((mut s, tr)) = scavs.get_mut(e) else { continue };
                        if to != you || !hp.is_finite() {
                            commands.entity(e).despawn();
                            continue;
                        }
                        (s.afar, s.hp, s.home) = (None, hp.clamp(1.0, 1000.0), tr.translation);
                        match home {
                            Some(i) => homes.take_in(i, e),
                            None => _ = commands.entity(e).insert(crate::homes::Walker),
                        }
                    }
                    Word::Drive(l) => {
                        if l.sound() {
                            shared.leads.insert(l.n, l);
                        }
                    }
                    Word::Afresh => shared.afresh = n == runs,
                    Word::Things(all) => shared.heard.extend(all.into_iter().map(|t| (n, t))),
                    Word::Crate(to) => {
                        let to = Vec3::from_array(to);
                        if to.is_finite()
                            && let Ok(mut ask) = crate::airdrop::ASK.lock()
                        {
                            *ask = Some((to, 0.0));
                        }
                    }
                    Word::Helped { id, k, n, at } => {
                        if yours.single().is_ok_and(|t| t.translation.distance(at.into()) < TOGETHER) {
                            story.helped(&id, k as usize, n, &mut notify);
                        }
                    }
                    Word::Throw { kind, from, vel, fuse } => {
                        let (from, vel) = (Vec3::from_array(from), Vec3::from_array(vel));
                        if from.is_finite() && vel.length() < 60.0 && matches!(kind, ItemId::FragGrenade | ItemId::SmokeGrenade) {
                            throws.write(Throw { kind, from, vel, by_player: false, fuse: fuse.map(|f| f.clamp(0.0, 20.0)), show: true });
                        }
                    }
                    Word::Blow { what, at, normal, dir, left } => {
                        let Some(e) = land.as_ref().and_then(|l| l.standing(what)) else { continue };
                        let Ok(n) = nodes.get(e) else { continue };
                        if [at, normal, dir].iter().flatten().all(|v| v.is_finite()) {
                            blows.write(Blow { node: e, kind: n.kind, at: at.into(), normal: normal.into(), dir: dir.into(), left: left.clamp(0.0, 1.0), theirs: true });
                        }
                    }
                    Word::Up => {
                        let who = f.name.clone();
                        friends.up = Some(who);
                    }
                    Word::Using(what) => {
                        match what {
                            Some(k) => shared.using.insert(n, k),
                            None => shared.using.remove(&n),
                        };
                    }
                    Word::Mine(camps) => {
                        // Both got there at once: whoever sat down first has it.
                        for i in camps.iter().filter(|_| n < you) {
                            homes.give_up(&mut commands, *i);
                        }
                        f.camps = camps;
                        homes.theirs = friends.them.values().flat_map(|f| f.camps.iter().copied()).collect();
                    }
                    Word::Empty(i, back) => {
                        if let Some(h) = homes.all.get_mut(i as usize).filter(|_| back.is_finite()) {
                            h.back = back;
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
                kept.sent = kept.sent.saturating_sub(1);
                if !ok {
                    warn!("the server wouldn't take a save");
                    kept.say = Some("NOT SAVED. The server wouldn't take it");
                }
                if let (0, Some(s)) = (kept.sent, kept.say) {
                    notify.write(Notify(s.into()));
                    kept.say = None;
                }
            }
            Heard::Up => asides.up = Some(Ok(true)),
            Heard::Lost => {
                asides.up = Some(Ok(false));
                if !friends.them.is_empty() {
                    notify.write(Notify("Lost touch with the server. Trying again.".into()));
                }
                for (_, f) in friends.them.drain() {
                    away(&mut commands, &f);
                }
                friends.room = default();
            }
            Heard::Shut(why) if kept.online => asides.up = Some(Err(why)),
            Heard::Shut(why) => {
                notify.write(Notify(format!("You're on your own now. {why}")));
            }
        }
    }
    if greet && kept.begun {
        say(&line, &Word::Hello { talk: TALK }, false);
    }
}

fn same(s: &Scav, worn: &[ItemId]) -> bool {
    let has = s.wearing();
    has.len() == worn.len() && worn.iter().all(|id| has.contains(id))
}

/// (What it stops is for their own game to say.)
fn wear(s: &mut Scav, worn: &[ItemId]) {
    (s.helmet, s.vest, s.pack) = (None, None, None);
    s.also.clear();
    for id in worn.iter().take(crate::gear::Outfit::default().len()) {
        match id.def().cat {
            Category::Helmet if s.helmet.is_none() => s.helmet = Some((*id, 1.0)),
            Category::Rig | Category::Armour if s.vest.is_none() && id.armour().is_some() => s.vest = Some((*id, 1.0)),
            Category::Backpack if s.pack.is_none() => s.pack = Some(*id),
            Category::Helmet | Category::Rig | Category::Armour | Category::Headset | Category::Mask | Category::Glasses if !s.also.contains(id) => s.also.push(*id),
            _ => {}
        }
    }
}

/// Friends near enough to see are bodies, moved to where their games say.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    time: Res<Time<Real>>,
    assets: Res<ScavAssets>,
    mut friends: ResMut<Friends>,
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
                let mut b = Scav::new(at, gun.unwrap_or(ItemId::Pistol), false);
                (b.side, b.looks, b.afar) = (Side::Yours, Looks::Body(2), Some(Afar { friend: *n, id: 0 }));
                wear(&mut b, &me.worn);
                b.stand(&p);
                f.body = Some(embody(&mut commands, &assets, b, at, false));
                f.lit = None;
            }
            continue;
        };
        let Ok((mut tr, mut s, held)) = bodies.get_mut(e) else { continue };
        if s.dead {
            f.down += time.delta_secs();
            continue;
        }
        if me.down {
            (s.dead, s.death_t, f.down) = (true, 0.0, 0.0);
            continue;
        }
        (tr.translation, tr.rotation) = (at, Quat::from_rotation_y(p.yaw));
        s.stand(&p);
        (s.hp, s.sat) = (100.0, me.seat.is_some());
        // What's in their hands. A tool or nothing leaves a pistol on their hip.
        let (gun, mods) = gun.map_or((ItemId::Pistol, &[][..]), |g| (g, &me.mods[..]));
        if gun != s.weapon || mods != s.mods {
            (s.weapon, s.mods) = (gun, mods.to_vec());
            commands.entity(held.gun).despawn_related::<Children>().with_children(|g| assets.arm(g, gun, mods));
            f.lit = None;
        }
        if !same(&s, &me.worn) {
            wear(&mut s, &me.worn);
            commands.entity(e).insert(Undressed);
        }
        if me.light != f.lit.is_some() {
            if let Some(l) = f.lit.take() {
                commands.entity(l).try_despawn();
            } else {
                f.lit = Some(commands.spawn((crate::optics::their_lamp(), ChildOf(held.gun))).id());
            }
        }
    }
}

/// Getting a friend up off the ground: stand over them and hold the key.
#[allow(clippy::too_many_arguments)]
fn help(
    mut commands: Commands,
    (time, line, mode): (Res<Time>, Res<Line>, Res<UiMode>),
    (keys, binds, focus): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<crate::player::Focus>),
    friends: Res<Friends>,
    mut reach: ResMut<crate::reach::Reach>,
    mut down: Query<(&Scav, Option<&mut Interactable>)>,
    mut held: Local<f32>,
) {
    let on = focus.target.as_ref().filter(|t| t.1 == Interact::Help && *mode == UiMode::Play && keys.pressed(binds.key(Action::Interact))).map(|t| t.0);
    if on.is_none() {
        *held = 0.0;
    }
    for (n, f) in &friends.them {
        let Some((e, (s, thing))) = f.body.and_then(|e| Some((e, down.get_mut(e).ok()?))) else { continue };
        let can = s.dead && f.down < HELD_ON && f.last.as_ref().is_some_and(|m| m.down);
        let Some(mut thing) = thing else {
            if can {
                commands.entity(e).insert(Interactable { kind: Interact::Help, label: String::new(), radius: 0.9 });
            }
            continue;
        };
        if !can {
            commands.entity(e).remove::<Interactable>();
            continue;
        }
        if on == Some(e) {
            let was = *held;
            *held += time.delta_secs();
            if !reach.on() {
                reach.start(crate::reach::How::Open, None, focus.at.unwrap_or_default());
            }
            if was < GETTING_UP && *held >= GETTING_UP && let Ok(data) = postcard::to_allocvec(&Word::Up) {
                line.say(Say::To(*n, data));
            }
        }
        let label = if on == Some(e) { format!("Getting {} up: {:.0}%", f.name, (*held / GETTING_UP * 100.0).min(100.0)) } else { format!("Hold to get {} up", f.name) };
        if thing.label != label {
            thing.label = label;
        }
    }
}

/// And being got up: where you lay, with all you had, and not much blood in you.
fn got_up(
    mut friends: ResMut<Friends>,
    (mut mode, o): (ResMut<UiMode>, Res<crate::player::Outing>),
    (mut body, mut vitals): (ResMut<crate::health::Body>, ResMut<crate::player::Vitals>),
    mut you: Query<&mut Player>,
    mut notify: MessageWriter<Notify>,
) {
    if friends.up.is_none() {
        return;
    }
    let Some(who) = friends.up.take().filter(|_| *mode == UiMode::Dead && o.over < HELD_ON + 5.0) else { return };
    body.brought_round();
    (vitals.health, vitals.stamina) = (body.overall(), 30.0);
    if let Ok(mut p) = you.single_mut() {
        *p = Player { yaw: p.yaw, pace: p.pace, knack: p.knack, ..default() };
    }
    *mode = UiMode::Play;
    notify.write(Notify(format!("{who} got you up. See to yourself before you do anything else.")));
}

/// What you've done for your tasks, for whoever's at the same ones beside you.
fn tell_tasks(line: Res<Line>, friends: Res<Friends>, mut story: ResMut<crate::story::Story>, you: Query<&Transform, With<Player>>) {
    if story.done.is_empty() {
        return;
    }
    let done = std::mem::take(&mut story.bypass_change_detection().done);
    let (true, Ok(at)) = (friends.company(), you.single()) else { return };
    for (id, k, n) in done {
        say(&line, &Word::Helped { id, k, n, at: at.translation.to_array() }, false);
    }
}

/// Grenades and axe blows, for friends to see and hear.
fn tell_throws(line: Res<Line>, friends: Res<Friends>, mut throws: MessageReader<Throw>, mut blows: MessageReader<Blow>, planted: Query<&crate::land::Planted>) {
    let company = friends.company();
    for t in throws.read().filter(|t| company && !t.show) {
        say(&line, &Word::Throw { kind: t.kind, from: t.from.to_array(), vel: t.vel.to_array(), fuse: t.fuse }, false);
    }
    for b in blows.read().filter(|b| company && !b.theirs) {
        if let Ok(p) = planted.get(b.node) {
            say(&line, &Word::Blow { what: *p, at: b.at.to_array(), normal: b.normal.to_array(), dir: b.dir.to_array(), left: b.left }, true);
        }
    }
}

/// Friends in trucks, sat down in them.
fn seat_them(mut commands: Commands, assets: Res<ScavAssets>, mut friends: ResMut<Friends>, trucks: Query<(Entity, &crate::drive::Truck)>) {
    for f in friends.them.values_mut() {
        let want = f.last.as_ref().filter(|m| !m.down).and_then(|m| m.seat);
        if f.sits.map(|s| s.0) == want {
            continue;
        }
        if let Some((_, e)) = f.sits.take() {
            commands.entity(e).try_despawn();
        }
        let Some((n, beside)) = want else { continue };
        let Some((truck, _)) = trucks.iter().find(|(_, t)| t.n == n as usize) else { continue };
        let e = commands
            .spawn((crate::limbs::AtTheWheel::default(), Transform::default(), Visibility::Hidden, ChildOf(truck)))
            .with_child((WorldAssetRoot(assets.soldier()), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))))
            .id();
        if beside {
            commands.entity(e).insert(crate::limbs::Beside);
        }
        f.sits = Some(((n, beside), e));
    }
}

/// Trucks go where the friends driving them say.
fn take_lead(mut shared: ResMut<crate::share::Shared>, mut trucks: Query<&mut crate::drive::Truck>) {
    if shared.leads.is_empty() {
        return;
    }
    let leads = std::mem::take(&mut shared.leads);
    for mut t in &mut trucks {
        if let Some(l) = leads.get(&(t.n as u16)) {
            t.lead = Some(*l);
        }
    }
}

/// Where you are and what you're holding, twenty times a second. And the time, if it's yours to say.
#[allow(clippy::too_many_arguments)]
fn tell(
    line: Res<Line>,
    time: Res<Time<Real>>,
    (friends, kept): (Res<Friends>, Res<crate::save::Kept>),
    (mode, inv, hands, clock): (Res<UiMode>, Res<Inventory>, Res<Hands>, Res<DayClock>),
    you: Query<(&Transform, &Player)>,
    (driving, trucks): (Res<crate::drive::Driving>, Query<&crate::drive::Truck>),
    fired: Query<&Bullet, Added<Bullet>>,
    (mut next, mut next_clock, mut shots): (Local<f32>, Local<f32>, Local<u32>),
) {
    if fired.iter().any(|b| b.by_player) {
        *shots = shots.wrapping_add(1);
    }
    if friends.them.is_empty() && !kept.online {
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
    let lead = crate::drive::leading(&driving, &trucks);
    if let Some(l) = lead {
        say(&line, &Word::Drive(l), true);
    }
    let seat = driving.truck.and_then(|e| trucks.get(e).ok()).map(|t| (t.n as u16, driving.ride));
    let held = inv.hand_item();
    let gun = held.filter(|i| i.id.magazine().is_some());
    let ready = gun.is_some() && !p.sprinting && (hands.ads > 0.2 || hands.blind.length() > 0.5 || p.since_shot < 2.5);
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
            blind: hands.blind.length() > 0.5,
            ready: false,
            prone: p.prone > 0.5,
            rest: None,
        },
        gun: held.map(|i| i.id),
        mods: gun.map(|i| i.mods.clone()).unwrap_or_default(),
        down: *mode == UiMode::Dead,
        seat,
        asleep: *mode == UiMode::Asleep,
        worn: crate::gear::outfit(&inv).into_iter().flatten().collect(),
        light: held.map(|i| crate::mods::beams(&i.mods)).is_some_and(|(lamp, dot)| lamp && hands.lamp(dot)),
    };
    say(&line, &Word::Me(me), true);
}

fn tell_shots(line: Res<Line>, (friends, kept): (Res<Friends>, Res<crate::save::Kept>), inv: Res<Inventory>, ours: Res<Ours>, mut shots: MessageReader<Gunshot>, fired: Query<&Bullet, Added<Bullet>>, scavs: Query<&Scav>) {
    let heard: Vec<&Gunshot> = shots.read().filter(|s| s.gun.is_some() && s.crack.is_none()).collect();
    if friends.them.is_empty() && !kept.online {
        return;
    }
    let mut all: HashMap<Option<Entity>, Vec<&Bullet>> = HashMap::new();
    for b in fired.iter().filter(|b| b.round.damage > 0.0) {
        all.entry(b.owner).or_default().push(b);
    }
    for (owner, them) in all {
        let (who, gun, round) = match owner {
            None if them[0].by_player => {
                let Some(held) = inv.hand_item() else { continue };
                (0, held.id, held.round())
            }
            None => continue,
            Some(e) => {
                let (Ok(s), Some(id)) = (scavs.get(e), ours.id(e)) else { continue };
                (id, s.weapon, None)
            }
        };
        let round = round.or(gun.rounds().first().copied()).unwrap_or(ItemId::Ammo9);
        let from = them[0].from;
        let loud = heard.iter().filter(|s| s.by_player == (who == 0)).min_by(|a, b| a.pos.distance(from).total_cmp(&b.pos.distance(from))).map_or(120.0, |s| s.loud);
        say(&line, &Word::Shot(Shot { who, from: from.to_array(), ways: them.iter().take(12).map(|b| b.vel.to_array()).collect(), round, gun, loud }), false);
    }
}

/// Everybody this game looks after that friends have been told of, by what we call them.
#[derive(Resource, Default)]
pub struct Ours {
    told: HashMap<u32, Entity>,
    last: u32,
    camps: Vec<u16>,
    /// You've said hello.
    begun: bool,
    /// The line's back up after it dropped.
    back: bool,
    /// Somebody's come who hasn't been told of any of them.
    again: bool,
    /// Sides with something new to hold against you all, and who it was done to.
    riled: Vec<(Side, Entity)>,
}

impl Ours {
    fn id(&self, e: Entity) -> Option<u32> {
        self.told.iter().find(|(_, t)| **t == e).map(|(n, _)| *n)
    }
}

/// Scavs near a friend that are ours to run: who they are, where they are, and when they go.
#[allow(clippy::too_many_arguments)]
fn tell_folk(
    line: Res<Line>,
    time: Res<Time<Real>>,
    friends: Res<Friends>,
    (mut ours, mut homes): (ResMut<Ours>, ResMut<Homes>),
    mut scavs: Query<(Entity, &Transform, &mut Scav, Option<&LootBox>)>,
    parting: Query<(Entity, &Parting)>,
    mut commands: Commands,
    mut next: Local<f32>,
) {
    let emptied = std::mem::take(&mut homes.emptied);
    if !friends.them.values().any(|f| f.known) {
        return;
    }
    for (i, back) in emptied {
        say(&line, &Word::Empty(i, back), false);
    }
    for (side, e) in std::mem::take(&mut ours.riled) {
        let Ok(at) = scavs.get(e).map(|s| s.1.translation) else { continue };
        for (_, t, mut s, _) in &mut scavs {
            if !s.dead && s.afar.is_none() && s.side == side && t.translation.distance(at) < 60.0 {
                s.riled = 600.0;
            }
        }
    }
    *next -= time.delta_secs();
    let near = |p: Vec3, reach: f32| friends.them.values().filter_map(|f| f.last.as_ref()).any(|m| p.distance(m.pose.at.into()) < reach);
    // Down, and what's on them. (Their pockets are turned out the moment they fall.)
    let mut done = Vec::new();
    for (id, e) in &ours.told {
        match scavs.get(*e) {
            Ok((_, t, s, left)) if s.dead => {
                let Some(left) = left else { continue };
                // Friends share what comes of it, if they're about when it happens.
                let by = s.by_friend.or(s.by_player.then_some(friends.room.you));
                let left = serde_json::to_string(&left.grid.items.iter().map(|p| &p.item).collect::<Vec<_>>()).unwrap_or_default();
                say(&line, &Word::Fell { who: *id, at: t.translation.to_array(), yaw: s.yaw, fall: s.fall, by, head: s.head, blast: s.blast, left }, false);
                commands.entity(*e).insert(crate::share::Fallen(friends.room.you, *id));
                done.push(*id);
            }
            Ok((e, _, s, _)) if let Ok((_, p)) = parting.get(e) => {
                say(&line, &Word::Take { who: *id, to: p.to, hp: s.hp, home: p.home }, false);
                commands.entity(e).despawn();
                done.push(*id);
            }
            Ok((_, t, ..)) if near(t.translation, FOLK_NEAR + 40.0) => {}
            _ => {
                say(&line, &Word::Gone(*id), false);
                done.push(*id);
            }
        }
    }
    for id in done {
        ours.told.remove(&id);
    }
    // (Never got as far as being told of.)
    for (e, _) in parting.iter().filter(|(e, _)| ours.id(*e).is_none()) {
        commands.entity(e).try_despawn();
    }
    if *next > 0.0 {
        return;
    }
    *next = (*next + 1.0 / FOLK_RATE).max(0.0);
    let camps = homes.ours();
    if camps != ours.camps {
        say(&line, &Word::Mine(camps.clone()), false);
        ours.camps = camps;
    }
    let mut them = Vec::new();
    let again = std::mem::take(&mut ours.again);
    for (e, t, s, _) in &scavs {
        // (People who are only passing the time of day are everybody's own.)
        if s.dead || s.afar.is_some() || s.side == Side::Yours && !s.follows {
            continue;
        }
        let pose = s.pose(t.translation);
        let soul = |who| Soul::of(who, s, t.translation);
        if let Some(id) = ours.id(e) {
            if again {
                say(&line, &Word::New(soul(id)), false);
            }
            them.push((id, pose));
        } else if near(t.translation, FOLK_NEAR) && ours.told.len() < 60 {
            ours.last += 1;
            let who = ours.last;
            ours.told.insert(who, e);
            say(&line, &Word::New(soul(who)), false);
        }
    }
    if !them.is_empty() {
        say(&line, &Word::Folk { when: time.elapsed_secs_f64(), them }, true);
    }
}

/// Moves whoever friends' games look after to where they say.
fn show_folk(time: Res<Time<Real>>, friends: Res<Friends>, mut bodies: Query<(&mut Transform, &mut Scav)>) {
    let now = time.elapsed_secs_f64();
    for (e, track) in friends.them.values().flat_map(|f| f.souls.values()) {
        let (Some(p), Ok((mut tr, mut s))) = (track.at(now), bodies.get_mut(*e)) else { continue };
        (tr.translation, tr.rotation) = (p.at.into(), Quat::from_rotation_y(p.yaw));
        s.stand(&p);
    }
}

/// Blows that landed on a friend here go to their game to be felt.
fn pass_on(line: Res<Line>, mut bodies: Query<&mut Scav>) {
    for mut s in &mut bodies {
        let Some(who) = s.afar.filter(|_| !s.wounds.is_empty()) else { continue };
        for w in std::mem::take(&mut s.wounds) {
            if w.amount > 0.0 {
                if let Ok(data) = postcard::to_allocvec(&Word::Hit { who: who.id, wound: w }) {
                    line.say(Say::To(who.friend, data));
                }
            }
        }
    }
}

/// Their names over their heads, smaller the further off they are.
pub(crate) fn names(
    mut commands: Commands,
    friends: Res<Friends>,
    mode: Res<UiMode>,
    (cam, view, ui): (Query<(&Camera, &GlobalTransform), With<PlayerCamera>>, Res<crate::smooth::ViewScale>, Res<UiScale>),
    bodies: Query<(&Transform, &Scav)>,
    mut tags: Query<(Entity, &NameTag, &mut Node, &mut Visibility, &mut TextColor)>,
) {
    let Ok((camera, eye)) = cam.single() else { return };
    // (On a raid, only your squad's have one.)
    for (n, f) in friends.them.iter().filter(|f| !f.1.name.is_empty()) {
        if !tags.iter().any(|t| t.1.0 == *n) {
            commands.spawn((NameTag(*n), Text::new(f.name.clone()), crate::hud::font(15.0), TextColor(Color::WHITE), Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden, Pickable::IGNORE));
        }
    }
    for (e, tag, mut node, mut vis, mut color) in &mut tags {
        if !friends.them.contains_key(&tag.0) {
            commands.entity(e).despawn();
            continue;
        }
        let body = friends.body(tag.0).and_then(|b| bodies.get(b).ok());
        let down = body.is_some_and(|b| b.1.dead);
        let at = body.map(|(t, s)| t.translation + if s.dead { Vec3::Y * 0.7 } else { s.skull + Vec3::Y * 0.32 });
        let on = at.filter(|_| *mode == UiMode::Play).and_then(|p| Some((camera.world_to_viewport(eye, p).ok()? / (view.0 * ui.0), p.distance(eye.translation()))));
        vis.set_if_neq(if on.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some((s, far)) = on {
            let wide = friends.them[&tag.0].name.chars().count() as f32 * 7.4;
            (node.left, node.top) = (px(s.x - wide * 0.5), px(s.y - 20.0));
            color.0 = if down { Color::srgb(0.95, 0.36, 0.28) } else { Color::srgba(0.78, 0.9, 0.72, (1.15 - far / 160.0).clamp(0.35, 0.95)) };
        }
    }
}

/// `HOLDOUT_MONKEY=duo,<x>/<z>/<part>`, twice over in the same world, one of them the `guest`:
/// stands there with nothing drawn and writes down who's about and whose they are, which should
/// come to the same in both. The guest shoots somebody of the other's at 40 seconds, and the
/// other goes off at 70.
#[derive(Resource)]
pub struct Trial {
    pub at: Vec2,
    pub guest: bool,
    /// Only to look at how it was left the last time.
    pub again: bool,
    began: Option<std::time::Instant>,
    beat: std::time::Instant,
    said: u32,
    shot: bool,
    rode: bool,
    beats: u32,
}

impl Trial {
    /// Since they met.
    pub fn secs(&self) -> Option<f32> {
        Some(self.began?.elapsed().as_secs_f32())
    }
}

pub fn trial(app: &mut App, how: &str) {
    let how: Vec<&str> = how.split('/').collect();
    let at = Vec2::new(how[0].parse().unwrap(), how[1].parse().unwrap());
    if how.get(3) == Some(&"more") {
        app.insert_resource(More { at, guest: how[2] == "guest", began: None, beat: std::time::Instant::now(), done: 0, said: 0 }).add_systems(First, attend_more.after(bevy::ecs::message::MessageUpdateSystems));
        return;
    }
    app.insert_resource(Trial { at, guest: how.get(2) == Some(&"guest"), again: how.get(3) == Some(&"again"), began: None, beat: std::time::Instant::now(), said: 0, shot: false, rode: false, beats: 0 }).add_systems(First, attend.after(bevy::ecs::message::MessageUpdateSystems)).add_systems(Update, crate::share::trial);
}

#[allow(clippy::too_many_arguments)]
fn attend(
    mut k: ResMut<Trial>,
    (friends, ours, homes): (Res<Friends>, Res<Ours>, Res<Homes>),
    mut player: Query<(&mut Player, &mut Transform), Without<Scav>>,
    (mut body, mut vitals): (ResMut<crate::health::Body>, ResMut<crate::player::Vitals>),
    terrain: Option<Res<crate::terrain::Terrain>>,
    mut scavs: Query<(Entity, &mut Scav, &Transform, Option<&LootBox>)>,
    mut rng: ResMut<WorldRng>,
    window: Query<Entity, With<bevy::window::PrimaryWindow>>,
    (mut send, binds, mut uses, driving): (crate::monkey::Send, Res<Binds>, MessageWriter<crate::drive::Use>, Res<crate::drive::Driving>),
    (trucks, doors): (Query<(Entity, &crate::drive::Truck)>, Query<(Entity, &crate::Interactable, &ChildOf)>),
    (mut kept, mut save, mut inv): (ResMut<crate::save::Kept>, MessageWriter<crate::save::SaveRequest>, ResMut<Inventory>),
) {
    // At the speed of a clock on the wall, or two of them wouldn't be in step.
    let step = std::time::Duration::from_secs_f32(crate::monkey::STEP);
    std::thread::sleep(step.saturating_sub(k.beat.elapsed()));
    k.beat = std::time::Instant::now();
    let (Ok((mut p, mut tr)), Some(terrain)) = (player.single_mut(), terrain) else { return };
    (*body, *vitals) = (default(), default());
    // From when they've met.
    if !friends.them.values().any(|f| f.known) && k.began.is_none() {
        return;
    }
    let first = k.began.is_none();
    let t = k.began.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
    let off = !k.guest && t > 70.0;
    // The other drives off with the guest beside them, from 52 seconds to 66.
    let riding = !k.again && (50.0..68.0).contains(&t);
    if let (true, Ok(w)) = (riding, window.single()) {
        let (gets_in, goes, out) = if k.guest { (54.0, 99.0, 66.5) } else { (52.0, 57.0, 65.0) };
        if !k.rode && t > gets_in
            && let Some((e, truck)) = trucks.iter().find(|t| t.1.n == 0)
            && let Some(door) = doors.iter().find(|(_, i, up)| i.kind == crate::Interact::Drive && up.parent() == e)
        {
            k.rode = true;
            tr.translation = Vec3::new(truck.go.at.x + 2.0, truck.go.y, truck.go.at.y);
            uses.write(crate::drive::Use(door.0, crate::Interact::Drive));
        }
        send.set(Held::Key(binds.key(Action::Forward)), t > goes && t < 62.0, w);
        send.set(Held::Key(binds.key(Action::Jump)), t > 62.0 && !k.guest && t < 65.0, w);
        send.set(Held::Key(binds.key(Action::Interact)), t > out && t < out + 0.3, w);
        if (t * 0.5) as u32 != k.beats {
            k.beats = (t * 0.5) as u32;
            if let Some((_, truck)) = trucks.iter().find(|t| t.1.n == 0) {
                info!("DUO {t:.0} truck {:.1} going {:.1} m/s, engine {}, you at {:.1}, in it {} riding {}", truck.go.at, truck.go.vel.length(), truck.engine, tr.translation.xz(), driving.truck.is_some(), driving.ride);
            }
        }
    }
    let to = k.at + if k.guest { Vec2::ZERO } else if off { Vec2::new(420.0, 0.0) } else { Vec2::new(4.0, 0.0) };
    if driving.truck.is_none() && (first || !riding && tr.translation.xz().distance(to) > 12.0) {
        (tr.translation, p.vel) = (Vec3::new(to.x, terrain.height(to.x, to.y) + 0.3, to.y), Vec3::ZERO);
    }
    let you = friends.room.you;
    let whose = |e: Entity, s: &Scav| s.afar.filter(|a| a.id > 0).map(|a| format!("{}:{}", a.friend, a.id)).or_else(|| Some(format!("{you}:{}", ours.id(e)?)));
    if k.again {
        k.shot = true;
    } else if first {
        // Something each of their own to come back to.
        let _ = inv.add(Item::new(ItemId::GoldChain, if k.guest { 2 } else { 5 }));
    }
    if first {
        info!("DUO has {} gold chains", inv.count(ItemId::GoldChain));
    }
    if k.guest && !k.shot && t > 40.0 {
        let near = scavs.iter().filter(|(_, s, ..)| !s.dead && s.afar.is_some_and(|a| a.id > 0)).min_by(|a, b| a.2.translation.distance(tr.translation).total_cmp(&b.2.translation.distance(tr.translation))).map(|s| s.0);
        if let Some(e) = near {
            let (_, mut s, ..) = scavs.get_mut(e).unwrap();
            info!("DUO {t:.0} shooting {:?}", whose(e, &s));
            hit_scav(&mut s, Part::Head, 900.0, 60.0, tr.translation, &mut rng.0);
        } else {
            warn!("DUO nobody of theirs to shoot");
        }
        k.shot = true;
    }
    if (t / 5.0) as u32 >= k.said {
        k.said += 1;
        let mut all: Vec<String> = scavs
            .iter()
            .map(|(e, s, t, left)| {
                let held = left.map_or(0, |l| l.grid.items.len());
                format!("{} {:?} {:?} {:.1?} hp {:.0}{}", whose(e, s).unwrap_or("-".into()), s.weapon, s.side, t.translation.xz().to_array(), s.hp, if s.dead { format!(" DEAD with {held}, yours {}", s.by_player) } else { String::new() })
            })
            .collect();
        all.sort();
        info!("DUO {t:.0} seat {you}, camps {:?} theirs {:?}:\n  {}", homes.ours(), homes.theirs, all.join("\n  "));
    }
    // The guest a little before the other, who has the world to save.
    if t > if k.guest { 95.0 } else { 100.0 } && kept.leaving.is_none() {
        info!("DUO off, with {} things in your pockets", inv.pockets.items.len());
        save.write(crate::save::SaveRequest::Save { auto: true });
        kept.leaving = Some(0.0);
    }
}

/// `HOLDOUT_MONKEY=duo,x,z/host/more`: the rest of what two of you share. A supply drop, a grenade,
/// how people take to you, a task, and a night's sleep.
#[derive(Resource)]
struct More {
    at: Vec2,
    guest: bool,
    began: Option<std::time::Instant>,
    beat: std::time::Instant,
    done: usize,
    said: u32,
}

#[allow(clippy::too_many_arguments)]
fn attend_more(
    mut k: ResMut<More>,
    (friends, terrain): (Res<Friends>, Option<Res<crate::terrain::Terrain>>),
    mut player: Query<(&mut Player, &mut Transform), Without<Scav>>,
    (mut body, mut vitals): (ResMut<crate::health::Body>, ResMut<crate::player::Vitals>),
    (mut clock, mut mode, mut sleep, dir): (ResMut<DayClock>, ResMut<UiMode>, ResMut<crate::rest::Sleep>, Res<crate::ai::Director>),
    (mut ties, mut story): (ResMut<crate::factions::Ties>, ResMut<crate::story::Story>),
    (mut throws, mut notify): (MessageWriter<Throw>, MessageWriter<Notify>),
    (live, scavs): (Query<&Transform, (With<crate::grenade::Live>, Without<Player>, Without<Scav>)>, Query<&Scav>),
    mut crates: Query<(&crate::airdrop::Drop, Option<&mut LootBox>)>,
    mut kept: ResMut<crate::save::Kept>,
    mut hurt: MessageReader<Damage>,
    (window, mut send, binds, focus): (Query<Entity, With<bevy::window::PrimaryWindow>>, crate::monkey::Send, Res<Binds>, Res<crate::player::Focus>),
) {
    let step = std::time::Duration::from_secs_f32(crate::monkey::STEP);
    std::thread::sleep(step.saturating_sub(k.beat.elapsed()));
    k.beat = std::time::Instant::now();
    let (Ok((mut p, mut tr)), Some(terrain)) = (player.single_mut(), terrain) else { return };
    if *mode != UiMode::Dead {
        (*body, *vitals) = (default(), default());
    }
    if !friends.them.values().any(|f| f.known) && k.began.is_none() {
        return;
    }
    let t = k.began.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
    // The guest goes down at 27 seconds, and the other gets them up.
    let helping = !k.guest && (29.0..36.0).contains(&t);
    if helping && t < 30.0 {
        tr.translation = Vec3::new(k.at.x + 1.3, terrain.height(k.at.x + 1.3, k.at.y) + 0.1, k.at.y);
        (p.yaw, p.pitch) = (std::f32::consts::FRAC_PI_2, -0.8);
    }
    if let Ok(w) = window.single() {
        send.set(Held::Key(binds.key(Action::Interact)), helping && t > 30.5, w);
    }
    let to = k.at + if k.guest { Vec2::ZERO } else { Vec2::new(4.0, 0.0) };
    if tr.translation.xz().distance(to) > 12.0 {
        (tr.translation, p.vel) = (Vec3::new(to.x, terrain.height(to.x, to.y) + 0.3, to.y), Vec3::ZERO);
    }
    for h in hurt.read() {
        info!("DUO {t:.1} hurt for {:.0} from {:.1}", h.amount, h.from);
    }
    let when: &[f32] = if k.guest { &[12.0, 20.0, 40.0, 60.0] } else { &[5.0, 16.0, 50.0, 54.0] };
    if k.guest && (27.0..27.2).contains(&t) && *mode == UiMode::Play {
        body.blood = 0.0;
        *mode = UiMode::Dead;
    }
    if when.get(k.done).is_some_and(|w| t > *w) {
        k.done += 1;
        match (k.guest, k.done) {
            (false, 1) => (clock.day, clock.t) = (1, (crate::airdrop::hour(1).unwrap() - 0.01) / 24.0),
            (false, 2) => _ = ties.shift(Side::Garrison, 15.0),
            (false, 3) => clock.t = 22.5 / 24.0,
            (true, 1) => _ = throws.write(Throw { kind: ItemId::FragGrenade, from: tr.translation + Vec3::Y * 1.5, vel: Vec3::new(4.0, 2.0, 0.0), by_player: true, fuse: None, show: false }),
            (true, 2) => {
                let i = (0..story.defs.len()).find(|i| story.status[*i] == crate::story::Status::Active && !story.progress[*i].is_empty()).unwrap();
                info!("DUO {t:.0} at {}, {:?}", story.defs[i].id, story.defs[i].objectives);
                (0..story.progress[i].len()).for_each(|j| story.advance((i, j), 1, &mut notify));
            }
            (true, 3) => {
                if let Some(mut b) = crates.iter_mut().find_map(|c| c.1) {
                    let it = b.grid.items.pop();
                    info!("DUO {t:.0} took {:?}", it.map(|i| i.item.id));
                }
            }
            _ => {
                sleep.lie(clock.t * 24.0, dir.raided_day);
                *mode = UiMode::Asleep;
            }
        }
    }
    if (t / 2.5) as u32 >= k.said {
        k.said += 1;
        let fell: Vec<_> = crates.iter().map(|(d, l)| (d.to.xz(), l.map(|l| l.grid.items.len()))).collect();
        let busy: Vec<_> = story.progress.iter().enumerate().filter(|(i, p)| story.status[*i] == crate::story::Status::Active && p.iter().any(|n| *n > 0)).map(|(i, p)| (&story.defs[i].id, p)).collect();
        info!(
            "DUO {t:.0} day {} {:.2}h speed {:.1}, {:?} dark {:.1}; drops {fell:.1?}; grenades {:.1?}; garrison {:?}; tasks {busy:?}; friend up {}, scavs {}, blood {:.0}, looking at {:?}",
            clock.day, clock.t * 24.0, clock.speed, *mode, sleep.dark, live.iter().map(|t| t.translation.xz()).collect::<Vec<_>>(), ties.of(Side::Garrison), friends.awake().is_some(), scavs.iter().count(), body.blood, focus.target.as_ref().map(|t| &t.2)
        );
    }
    if t > if k.guest { 100.0 } else { 105.0 } && kept.leaving.is_none() {
        kept.leaving = Some(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32) -> Pose {
        Pose { at: [x, 0.0, 0.0], yaw: 0.0, pitch: 0.0, look: [0.0; 2], speed: 4.0, crouch: false, aiming: false, raised: false, reload: [0.0; 2], shots: 0, blind: false, ready: false, prone: false, rest: None }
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
        let me = Word::Me(Me { when: 1234.5, pose: pose(1.0), gun: Some(ItemId::Ak74m), mods: vec![ItemId::Suppressor545, ItemId::Mag545x45], down: false, seat: None, asleep: false, worn: Vec::new(), light: false });
        let data = postcard::to_allocvec(&me).unwrap();
        assert!(data.len() < 80, "{}", data.len());
        assert_eq!(postcard::from_bytes::<Word>(&data).unwrap(), me);
        assert!(postcard::from_bytes::<Word>(&[200, 1, 2]).is_err() && postcard::from_bytes::<Word>(&data[..20]).is_err());
    }

    /// Somebody to look at: walks, runs and shoots round a spot until it's stopped.
    /// In the nth truck instead, with `TRUCK=n`.
    /// `REDMARCH_LINE=.. REDMARCH_PASS=.. REDMARCH_WORLD=.. AT=x,z cargo test a_friend_to_look_at -- --ignored`
    #[test]
    #[ignore = "a friend to look at, not a check"]
    fn a_friend_to_look_at() {
        let line = Line::open(Call::asked().unwrap());
        let at: Vec<f32> = std::env::var("AT").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
        let ground = crate::terrain::Terrain::generate(crate::terrain::SEED);
        let start = std::time::Instant::now();
        let seat = std::env::var("TRUCK").ok().map(|n| (n.parse().unwrap(), false));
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
            if seat.is_none() && shooting && (t * 20.0) as u32 % 4 == 0 {
                shots += 1;
                say(&line, &Word::Shot(Shot { who: 0, from: [spot[0], spot[1] + 1.45, spot[2] - 0.8], ways: vec![[0.0, 5.0, -850.0]], round: ItemId::Ammo545, gun: ItemId::Ak74m, loud: 150.0 }), false);
            }
            let pose = Pose { at: spot, yaw, pitch: 0.0, look: [0.0; 2], speed: if still { 0.0 } else { 1.5 }, crouch: false, aiming: still, raised: still, reload: [0.0; 2], shots, blind: false, ready: false, prone: false, rest: None };
            say(&line, &Word::Me(Me { when: t, pose, gun: Some(ItemId::Ak74m), mods: vec![ItemId::WeaponLight], down: false, seat, asleep: false, worn: vec![ItemId::AssaultHelmet, ItemId::PlateCarrier, ItemId::RaidPack], light: true }), true);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}
