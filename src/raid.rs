//! Online raids: into a city with what you've got on, out again with what you've found.
//!
//! Unlike a world shared with friends (coop.rs), nobody's game is taken at its word here. The
//! server has its own copy of the city, of you and of everything in it. This asks it for things and
//! shows what it says: where you may be, what a shot did, what's in a cupboard and what's yours. If
//! the two ever differ, it's the server's that counts.

use crate::{
    land::{Land, Planted},
    Interact, Interactable, Looting, Notify, UiMode,
    ai::Scav,
    audio::{Sfx, SfxKind},
    drops::Dropped,
    fonts,
    health::{Body, Part},
    items::{Grid, Inventory, Item, ItemId, LootBox, Slot, reserve_uids_above},
    line::{Call, Line, Say},
    level::Level,
    locks::{Locked, RoomDoor},
    mason::Stocked,
    menu::{Menu, Screen},
    minimap::Flags,
    player::{Damage, Outing, Player, Vitals},
    save::Kept,
    skills::{Learned, Skill, Skills},
    sky::DayClock,
    town::{Looted, Town},
    physics::Colliders,
    terrain::Terrain,
    weapons::{Gunshot, HandKind},
    world::{Depleted, ResourceNode, TreeLook, WorldAssets, go_down},
};
use bevy::{input::InputSystems, platform::collections::HashMap, prelude::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod after;
pub mod after_page;
mod choose;
mod evening;
pub use choose::{Pick, page as choose_page, pressed as chose};
mod arrange;
pub mod bar;
pub mod decor;
pub mod decor_page;
pub mod guild;
pub mod guild_page;
mod hall;
pub mod errands;
pub mod flea;
pub mod flea_page;
pub mod ground;
pub mod hideout;
pub mod hideout_page;
pub mod jobs;
pub mod kits;
pub mod lair;
pub mod market;
pub mod mates;
pub mod mates_page;
pub mod mend;
pub mod record;
pub mod rules;
pub mod stall_page;
pub mod street;
pub mod pieces;
mod trial;
pub mod ways;
pub mod sights;
pub mod table;
pub mod tale;
pub use trial::plugin as trial;

/// Goes up whenever the words below change: the server turns away a game that speaks another.
pub const TALK: u16 = 8;
/// How often what's in your bags is looked over for changes, seconds.
const LOOK_OVER: f32 = 0.1;

/// Somewhere things can be, other than on you.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Place {
    /// A container that came with the city.
    Shelf(Stocked),
    /// Something on the ground.
    Bag(u32),
    /// What you keep out of raids.
    Stash,
    /// What your guild keeps between you.
    Stores,
}

/// What this game asks of the server.
#[derive(Clone, Serialize, Deserialize)]
pub enum Ask {
    Hello { talk: u16 },
    /// Take me in: which map, and as whom.
    Enter { map: u8, is: rules::As },
    /// Never mind, I'm not going after all.
    Stay,
    /// The switch I'm standing at.
    Throw,
    /// The city's up, and I'm standing in it.
    Here,
    /// I've gone back to where you put me, the nth time you did.
    Back(u32),
    Open(Place),
    Shut,
    /// How my things are now, with what I've had open, and what I've put on the ground.
    Swap { inv: Box<Inventory>, boxes: Vec<(Place, Grid)>, left: Vec<Item> },
    /// Medicine, food or drink, used.
    Used { id: ItemId, part: Option<Part> },
    /// A blow at a tree or a rock, with what's in my hands.
    Hew(Planted),
    /// A blow at a lock, with what's in my hands.
    Blow(Stocked),
    Door(Stocked, bool),
    /// Something in the hideout, out of a raid.
    Work(hideout::Work),
    /// Something moved in it, painted, put up or put on show.
    Decorate(decor::Change),
    /// Something about a guild, and where you've gone to out of a raid.
    Guild(guild::Do),
    /// How everybody's doing.
    Table(table::By),
    /// Friends, your squad, and something to say to them.
    Mates(mates::Do),
    Walk(guild::Where),
    /// Something bought or sold.
    Deal(market::Deal),
    /// About how you are, or what's insured.
    About(after::Affair),
    Flea(flea::Flea),
    /// What a trader wants done.
    Job(jobs::Do),
    /// Something you wear, all of it at once (kits.rs).
    Kit(kits::Do),
    /// Getting on with something you were sent to do, where you're standing.
    Errand(jobs::Goal),
}

/// How a raid went for somebody.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum End {
    /// Out by one of the ways out.
    Out,
    Killed,
    /// Still in there when it closed, or gone from the line too long.
    Missing,
    /// The game never finished loading it, so nothing's lost.
    Never,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Result {
    pub end: End,
    pub secs: u32,
    pub kills: u32,
    /// And of the ones who live there.
    pub scavs: u32,
    /// What the things brought out are worth.
    pub worth: u32,
    /// Who, and who it was that got you.
    #[serde(default)]
    pub killed: Vec<after::Kill>,
    #[serde(default)]
    pub by: Option<after::Kill>,
    /// What you learned from it. `ran`: in and straight out again.
    #[serde(default)]
    pub xp: Vec<(after::For, u32)>,
    #[serde(default)]
    pub ran: bool,
    /// Practice you had at things: at what, how much, and the rank that got you to if it was enough.
    #[serde(default)]
    pub better: Vec<(String, f32, Option<u32>)>,
}

/// One of your ways out: which, where, and how it is as far as you'd know.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Way {
    pub n: u8,
    pub at: [f32; 2],
    pub stands: rules::Stands,
}

impl Way {
    pub fn at(&self) -> Vec2 {
        self.at.into()
    }
}

/// What's on, for whoever's choosing where to go.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Now {
    pub map: u8,
    /// It's up, and can be gone into.
    pub ready: bool,
    /// Seconds to go, if there's anybody in it.
    pub left: Option<f32>,
    pub inside: u8,
    /// What time of day it is there, 0 to 1.
    #[serde(default)]
    pub hour: f32,
}

/// What the server says.
#[derive(Clone, Serialize, Deserialize)]
pub enum Tell {
    /// How things stand, out of a raid. `open`: whether there's a raid to be let into.
    Home { name: String, inv: Box<Inventory>, stash: Grid, raids: u32, out: u32, kills: u32, hide: hideout::Hideout, deals: market::Dealings, cond: after::Condition, cover: after::Cover, xp: u32, found: Vec<u32>, jobs: jobs::Jobs, skills: BTreeMap<String, f32>, record: record::Record, now: u64, scav: u64, kits: Vec<kits::Kit> },
    /// What's on the market, of what was asked for.
    Flea(flea::Shown),
    /// How things are with your guild, if you're in one.
    Guild(Box<guild::Mine>),
    Table(Box<table::Shown>),
    /// And with your friends.
    Mates(Box<mates::Mine>),
    /// What's been said: something new, or everything there is.
    Talk { all: bool, said: Vec<mates::Said> },
    /// You're through the door: whose place it is, and how it's done up if it's not yours.
    At { place: guild::Where, theirs: Option<Box<hideout::Hideout>> },
    /// There's somebody come round to yours, or they've all gone again.
    Visit(bool),
    /// Not just now, and why.
    Wait(String),
    /// You'll go in when you can, and what that's waiting for.
    Queue(String),
    On(Vec<Now>),
    Begin { map: u8, is: rules::As, at: [f32; 3], yaw: f32, ways: Vec<Way>, left: f32, time: f32 },
    /// How your ways out are now.
    Ways(Vec<(u8, rules::Stands)>),
    /// Off the map, and seconds to get back on it.
    Stray(Option<f32>),
    /// You can't be there: go back to this, and say you have.
    Back { n: u32, at: [f32; 3] },
    /// What's in something you've opened. `hidden`: which of them, by their place, are still to be found.
    Box { place: Place, grid: Grid, hidden: Vec<u16> },
    /// Somebody else has it open, or you can't get at it.
    No { place: Place, why: String },
    /// What you've really got.
    Inv(Box<Inventory>),
    Body { body: Box<Body>, energy: f32, hydration: f32 },
    Hurt { part: Part, amount: f32, from: [f32; 3], through: bool, wear: Option<(Slot, f32)> },
    /// Something on the ground, and what it is if it's plain to see.
    Bag { n: u32, at: [f32; 3], name: String, grid: Grid },
    Gone(u32),
    /// A supply drop coming down there, and how long ago it came out of the cloud.
    Drop { at: [f32; 3], ago: f32 },
    Door { which: Stocked, open: bool },
    /// What came off something you've been at.
    Got(ItemId, u16),
    /// A tree or a rock's gone, and where whoever did it stood.
    Felled(Planted, [f32; 3]),
    /// A shot by somebody you can't see, more or less where it was.
    Bang { at: [f32; 3], loud: f32, gun: ItemId },
    /// Seconds more to stand at a way out.
    Leaving(Option<f32>),
    /// You're at something you were sent to do, for that many seconds, or you aren't any more. And it's done.
    Errand(Option<f32>),
    Did(jobs::Goal),
    /// What people are saying.
    Word(String),
    /// You're better at one of the skills than you were, and how much practice you've had at it.
    Better(String, f32),
    Dead,
    Over(Result),
}

/// Something on the ground that the server knows by this number.
#[derive(Component, Clone, Copy)]
pub struct RaidBag(pub u32);

/// What you keep (or your guild does, if it says `true`), while you're looking through it.
#[derive(Component, Clone, Copy, PartialEq)]
struct StashBox(bool);

impl StashBox {
    fn place(self) -> Place {
        if self.0 { Place::Stores } else { Place::Stash }
    }
}

#[derive(Component)]
struct Clock;

/// What the clock's on.
#[derive(Component)]
struct Plate;

/// How the line to the raids is.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Link {
    #[default]
    None,
    Calling,
    Up,
    /// It's no use, and why.
    Down(String),
}

/// Going on raids. There all the time; `call` is only there if the launcher said how to get through.
#[derive(Resource, Default)]
pub struct Raids {
    call: Option<Call>,
    pub link: Link,
    pub name: String,
    pub said: Option<String>,
    pub tally: [u32; 3],
    pub last: Option<Result>,
    /// Asked to be let in.
    pub waiting: bool,
    /// Since when, by the server's clock.
    asked: u64,
    /// In one, or on the way.
    pub inside: bool,
    arrived: bool,
    stash: Option<Grid>,
    /// What you've put up at home, the station you're looking at, and how far on the server's clock is.
    hide: hideout::Hideout,
    pub looking: Option<hideout::Spot>,
    /// Doing it up: where that page is open, and something off it to be put somewhere.
    pub doing_up: Option<decor_page::Open>,
    carry: Option<(decor::Own, u8)>,
    /// Your guild and how things are with it, and its page.
    circle: guild::Mine,
    pub board: Option<guild_page::Open>,
    pub table: table::Shown,
    /// Your friends, what's been said between you, whose you've not read yet, and their page.
    pub mates: mates::Mine,
    talk: Vec<mates::Said>,
    unread: Vec<mates::With>,
    pub pals: Option<mates_page::Open>,
    /// Whose place you're walking round, how it's done up if it's somebody else's, and where the server
    /// was last told you were.
    place: guild::Where,
    theirs: Option<(String, hideout::Hideout)>,
    /// Somebody from your guild's in your hideout.
    visited: bool,
    /// Somebody's door you've knocked at.
    knocking: Option<String>,
    whereabouts: guild::Where,
    /// You're walking round it (lair.rs).
    walking: bool,
    /// What you've picked out for the circle, and a go in the gym.
    giving: [u32; hideout::GIFTS],
    lift: Option<hideout_page::Lift>,
    ahead: f64,
    /// What you've bought and sold, and the trader you're with.
    deals: market::Dealings,
    pub at: Option<u8>,
    /// The deal you're putting together with them.
    desk: crate::desk::Desk,
    /// How you are, what's insured, what you've learned, and which of those pages is up.
    cond: after::Condition,
    cover: after::Cover,
    pub xp: u32,
    pub page: Option<after_page::Page>,
    /// The numbers of what you've found in raids and brought out, and the market.
    found: Vec<u32>,
    flea: flea::Shown,
    pub jobs: jobs::Jobs,
    /// Looking at what a trader wants, and not at what they'd give you.
    pub wants: bool,
    /// And which of those.
    pub task: Option<u16>,
    pub kits: Vec<kits::Kit>,
    /// The one of them you're looking at.
    pub kit: Option<u8>,
    pub stand: flea_page::Stand,
    map: u8,
    is: rules::As,
    ways: Vec<Way>,
    /// Seconds the list of them stays up, to get back on the map, and what there is to press here.
    listing: f32,
    stray: Option<f32>,
    prompt: Option<String>,
    /// The same, for something you were sent to do; how long that's still to take, and takes altogether;
    /// and what you've done of it this time.
    nudge: Option<String>,
    busy: Option<(f32, f32)>,
    did: Vec<jobs::Goal>,
    /// What's on just now, and the page for choosing where to go: which map, and as whom.
    pub on: Vec<Now>,
    pub choosing: Option<(u8, rules::As)>,
    /// What you've got good at.
    pub skills: Skills,
    /// Everything you've done, added up.
    pub record: record::Record,
    pub step: choose::Step,
    /// When you can go in as a scav, by the server's clock.
    pub scav_at: u64,
    /// What's in a supply drop that isn't down yet: its number, and where.
    crates: Vec<(u32, Vec3, Grid)>,
    /// Seconds until it closes.
    left: f32,
    leaving: Option<f32>,
    dead: bool,
    /// What's on you and in what's open, as the server last had it.
    told: u64,
    boxes: HashMap<Place, u64>,
    open: Option<Place>,
    /// Your body as the server last had it, to be put right here.
    body: Option<(Body, f32, f32)>,
    blows: HashMap<Stocked, f32>,
    due: f32,
    /// What you had on when you were playing on your own.
    was: Option<Inventory>,
    /// You've been in a city since the game was started.
    pub been: bool,
}

impl Raids {
    /// Walking about a hideout, rather than out on a raid.
    pub fn at_home(&self) -> bool {
        self.walking && !self.inside
    }

    /// There's somebody else could be in here with you: your guild's hall, or one of your hideouts.
    fn company(&self) -> bool {
        self.walking && (self.place != guild::Where::Home || self.visited)
    }

    /// What the place you're in is like.
    fn look(&self) -> lair::Look {
        let g = self.circle.guild.as_ref();
        let flag = g.map(|g| (g.mark, g.colour));
        match (&self.place, g, &self.theirs) {
            (guild::Where::Hall, Some(g), _) => hall::look(g, &self.name),
            (guild::Where::Of(_), _, Some((_, h))) => lair::Look { guest: true, ..lair::Look::of(&h.at(self.now()), flag) },
            _ => lair::Look::of(&self.hide.at(self.now()), flag),
        }
    }

    /// How the place you're in's done up, to change it.
    fn decor(&self) -> &decor::Decor {
        match &self.circle.guild {
            Some(g) if self.place == guild::Where::Hall => &g.decor,
            _ => &self.hide.decor,
        }
    }

    /// Whether it's for you to move things about in here.
    fn yours_to_move(&self) -> bool {
        match &self.place {
            guild::Where::Home => true,
            guild::Where::Hall => self.circle.guild.as_ref().and_then(|g| g.rank(&self.name)) >= Some(guild::Rank::Officer),
            guild::Where::Of(_) => false,
        }
    }

    /// A door, or something else in the hall. Whether there's a page to go up, or nothing if it's
    /// the stores.
    fn through(&mut self, s: lair::Station) -> Option<bool> {
        use guild_page::{Open, Tab};
        use lair::Station;
        self.said = None;
        let page = match s {
            Station::Hall if self.circle.guild.is_some() => {
                self.place = guild::Where::Hall;
                return Some(false);
            }
            Station::Of(n) => {
                let who = self.circle.guild.as_ref().and_then(|g| g.door(n)).map(|m| m.name.clone());
                match who {
                    Some(w) if w == self.name => self.place = guild::Where::Home,
                    w => self.knocking = w,
                }
                return Some(false);
            }
            Station::Stores => return None,
            Station::Wing(w) => Tab::Wing(w),
            Station::Board(2) => Tab::Week,
            _ => Tab::People,
        };
        self.board = Some(Open::at(page));
        Some(true)
    }

    /// Which map you're on, or going to.
    pub fn ground(&self) -> &'static ground::Ground {
        &ground::GROUNDS[self.map as usize % ground::GROUNDS.len()]
    }

    /// The edge of the map you're on or looking at, to draw.
    pub fn edge(&self) -> Option<&'static [Vec2]> {
        let map = if self.inside { self.map } else { self.choosing?.0 };
        Some(&ground::GROUNDS[map as usize % ground::GROUNDS.len()].edge)
    }

    /// Whether there's something to collect for one of Rowan's tasks.
    pub fn owed(&self) -> bool {
        self.deals.owed() || self.jobs.owed()
    }

    /// How many parcels there are, here or on the way.
    pub fn parcels(&self) -> usize {
        self.cover.parcels.len()
    }

    /// Whether there are raids to go on.
    pub fn there(&self) -> bool {
        self.call.is_some()
    }

    /// Everything you've done for anybody.
    pub fn tasks_done(&self) -> usize {
        self.jobs.done.len() + self.deals.done as usize
    }

    /// Out of a raid with nothing else up.
    pub fn at_front(&self) -> bool {
        self.page.is_none() && !self.stand.up && self.choosing.is_none() && self.at.is_none() && self.board.is_none() && self.pals.is_none() && self.doing_up.is_none() && self.looking.is_none()
    }

    /// Whether you're to be seen on what's up, as you'd go in.
    pub fn stands(&self) -> bool {
        self.at_front() || self.page == Some(after_page::Page::Record(false)) || self.page.is_none() && self.choosing.is_some_and(|c| self.waiting && c.1 == rules::As::Yourself || self.step == choose::Step::Who)
    }
}

/// Something's been used up on yourself (health.rs says so).
#[derive(Message, Clone, Copy)]
pub struct Used {
    pub id: ItemId,
    pub part: Option<Part>,
}

/// Whether players can go online. Turn it on when the raid server's up, a raid's been played on it from
/// two real PCs, and at least half of what's planned for online is in. Until then only the owner's
/// account gets in: the launcher says whose this is, which shows them the button, and the raid server
/// asks the accounts server itself, so saying so without being so gets nobody anywhere.
pub const READY: bool = false;
pub const OPEN: bool = READY || cfg!(any(feature = "online", feature = "referee"));

/// The way to the raids, if they're open, or it's the owner. Without one nothing's ever dialled.
fn way(call: Option<Call>, owner: bool) -> Option<Call> {
    call.filter(|_| OPEN || owner)
}

/// Whether the launcher says it's the owner's account that's playing.
pub fn owner() -> bool {
    std::env::var("REDMARCH_OWNER").is_ok_and(|v| v == "1")
}

/// Whether you're playing online just now.
pub fn online(kept: Res<Kept>) -> bool {
    kept.online
}

pub fn offline(kept: Res<Kept>) -> bool {
    !kept.online
}

pub struct RaidPlugin;

impl Plugin for RaidPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Used>().add_message::<lair::Touched>().init_resource::<Gone>();
        let call = way(Call::raids(), owner());
        let there = call.is_some();
        app.insert_resource(Raids { call, ..default() });
        if !there {
            return;
        }
        app.add_systems(PreUpdate, (dead_key.after(InputSystems), (hear.after(crate::coop::hear), mend).chain().run_if(online)))
            .add_systems(Update, (alone, only_whats_here, home_again, clock, hideout_page::tick, choose::waited, flea_page::typing, guild_page::typing, mates_page::typing, whereabouts, after_things, crate::coop::names.run_if(|r: Res<Raids>| r.company() || r.inside)).run_if(online))
            .add_systems(Update, practised)
            .add_systems(PostUpdate, hewing.run_if(online))
            .add_systems(PostUpdate, (crated, doors, tossed, dropped, look_over).chain().run_if(online));
        ways::plugin(app);
        sights::plugin(app);
        lair::plugin(app);
        arrange::plugin(app);
        crate::coop::raid(app);
    }
}

fn ask(line: &Line, a: &Ask) {
    if let Ok(data) = serde_json::to_vec(a) {
        line.say(Say::Ask(data));
    }
}

/// Get through to the raids, from the menu.
pub fn dial(commands: &mut Commands, raids: &mut Raids, kept: &mut Kept, inv: &Inventory) {
    let Some(call) = raids.call.clone() else { return };
    if matches!(raids.link, Link::Up | Link::Calling) {
        return;
    }
    raids.was.get_or_insert_with(|| inv.clone());
    let line = Line::open(call);
    commands.insert_resource(line);
    raids.link = Link::Calling;
    raids.said = None;
    kept.online = true;
}

/// Online, how good you are at things is what the server says. What you'd got to on your own is put
/// by until you're back to it.
pub fn practised(kept: Res<Kept>, raids: Res<Raids>, (mut skills, mut level): (ResMut<Skills>, ResMut<Level>), mut out: MessageWriter<Learned>, mut sfx: MessageWriter<Sfx>, mut was: Local<Option<(Skills, Level)>>, mut last: Local<Option<Skills>>) {
    if !kept.online {
        *last = None;
        if let Some((s, l)) = was.take() {
            (*skills, *level) = (s, l);
        }
        return;
    }
    was.get_or_insert_with(|| (skills.clone(), level.clone()));
    if raids.name.is_empty() {
        return;
    }
    if let Some(last) = last.as_ref().filter(|l| **l != raids.skills) {
        for s in Skill::ALL.into_iter().filter(|s| raids.skills.rank(*s) > last.rank(*s)) {
            out.write(Learned(s, raids.skills.rank(s)));
            sfx.write(Sfx { kind: SfxKind::Skill, at: None });
        }
    }
    if last.as_ref() != Some(&raids.skills) {
        *last = Some(raids.skills.clone());
    }
    // (Whoever you're in as when you're a scav has had no practice at anything.)
    let now = if raids.inside && raids.is == rules::As::Scav { Skills::default() } else { raids.skills.clone() };
    skills.set_if_neq(now);
    if level.xp != raids.xp {
        *level = Level { xp: raids.xp, ..default() };
    }
}

/// Back to playing on your own.
pub fn hang_up(commands: &mut Commands, raids: &mut Raids, kept: &mut Kept, inv: &mut Inventory) {
    commands.remove_resource::<Line>();
    if let Some(was) = raids.was.take() {
        *inv = was;
        inv.dirty = true;
    }
    *raids = Raids { call: raids.call.take(), ..default() };
    kept.online = false;
    crate::desk::after(Vec::new());
}

pub fn enter(line: Option<&Line>, raids: &mut Raids, map: u8, is: rules::As) {
    if let (Some(line), false) = (line, raids.inside || raids.waiting) {
        raids.waiting = true;
        raids.asked = raids.now();
        raids.said = Some("Getting you in...".into());
        ask(line, &Ask::Enter { map, is });
    }
}

/// Put what you keep beside you, open.
pub fn look_in_stash(commands: &mut Commands, raids: &Raids, looting: &mut Looting, you: Vec3) -> bool {
    let Some(g) = &raids.stash else { return false };
    let b = LootBox { name: "Your stash".into(), grid: g.clone(), hidden: Vec::new(), search_t: 0.0 };
    looting.0 = Some(commands.spawn((StashBox(false), b, Transform::from_translation(you), GlobalTransform::from_translation(you))).id());
    true
}

/// The same for what your guild keeps: it's empty until the server says what's in it.
fn look_in_stores(commands: &mut Commands, raids: &Raids, looting: &mut Looting, you: Vec3) -> bool {
    let Some(g) = raids.circle.guild.as_ref().filter(|g| g.rows() > 0) else { return false };
    let b = LootBox { name: "The guild's stores".into(), grid: Grid::new(10, g.rows()), hidden: Vec::new(), search_t: 0.0 };
    looting.0 = Some(commands.spawn((StashBox(true), b, Transform::from_translation(you), GlobalTransform::from_translation(you))).id());
    true
}

/// For telling whether anything's any different. What the server keeps count of itself is left out.
fn print(grids: &[&Grid], inv: Option<&Inventory>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    let hand = inv.and_then(|i| i.hands);
    let mut one = |i: &Item, x: u8, y: u8| {
        let shot = hand == Some(i.uid) && i.id.magazine().is_some();
        (i.uid, i.id, i.count, i.rot, x, y, i.round, i.charge, &i.mods).hash(&mut h);
        // (Every shot takes one, and a little wear. It counts those for itself.)
        if !shot {
            i.loaded.hash(&mut h);
        }
        if let Some(g) = &i.inside {
            serde_json::to_string(g).unwrap_or_default().hash(&mut h);
        }
    };
    let mut all = |g: &Grid| g.items.iter().for_each(|p| one(&p.item, p.x, p.y));
    if let Some(inv) = inv {
        all(&inv.pockets);
        all(&inv.pouch);
        for (_, g) in [&inv.rig, &inv.backpack].into_iter().flatten() {
            all(g);
        }
    }
    grids.iter().for_each(|g| all(g));
    if let Some(inv) = inv {
        inv.hands.hash(&mut h);
        for (n, s) in inv.slots.iter().enumerate() {
            if let Some(i) = s {
                let shot = hand == Some(i.uid) && i.id.magazine().is_some();
                (n, i.uid, i.id, i.round, &i.mods, if shot { 0 } else { i.loaded }).hash(&mut h);
            }
        }
        for (i, _) in [&inv.rig, &inv.backpack].into_iter().flatten() {
            i.uid.hash(&mut h);
        }
    }
    h.finish()
}

pub fn top(inv: &Inventory) -> u32 {
    let grids = [Some(&inv.pockets), Some(&inv.pouch), inv.rig.as_ref().map(|r| &r.1), inv.backpack.as_ref().map(|r| &r.1)];
    let loose = grids.into_iter().flatten().flat_map(|g| g.items.iter().map(|p| p.item.top_uid()));
    let worn = inv.slots.iter().flatten().chain([&inv.rig, &inv.backpack].into_iter().flatten().map(|r| &r.0)).map(Item::top_uid);
    loose.chain(worn).max().unwrap_or(0)
}

/// Where somebody who's opened something has it.
fn place(e: Entity, q: &Query<(Option<&Stocked>, Option<&RaidBag>, Option<&StashBox>)>) -> Option<Place> {
    match q.get(e).ok()? {
        (Some(s), ..) => Some(Place::Shelf(*s)),
        (_, Some(b), _) => Some(Place::Bag(b.0)),
        (.., Some(s)) => Some(s.place()),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn hear(
    mut commands: Commands,
    line: Option<Res<Line>>,
    (mut raids, mut heard): (ResMut<Raids>, ResMut<crate::coop::Asides>),
    (mut menu, mut mode, mut looting, mut ui): (ResMut<Menu>, ResMut<UiMode>, ResMut<Looting>, ResMut<crate::inventory_ui::InvUi>),
    (mut inv, mut flags, mut clock, mut town, mut looted): (ResMut<Inventory>, ResMut<Flags>, ResMut<DayClock>, ResMut<Town>, ResMut<Looted>),
    mut you: Query<(&mut Player, &mut Transform), Without<LootBox>>,
    mut boxes: Query<(Entity, &mut LootBox, Option<&Stocked>, Option<&RaidBag>, Option<&StashBox>)>,
    mut doors: Query<(&Stocked, &mut RoomDoor, &mut Locked)>,
    mut locks: Query<(&Stocked, &mut Locked), Without<RoomDoor>>,
    (mut notify, mut shots, mut hurt): (MessageWriter<Notify>, MessageWriter<Gunshot>, MessageWriter<Damage>),
    (mut outing, mut homes, mut land, mut gone, crates): (ResMut<Outing>, ResMut<crate::homes::Homes>, Option<ResMut<Land>>, ResMut<Gone>, Query<(), With<crate::airdrop::Drop>>),
) {
    let Some(line) = line else { return };
    if let Some(up) = heard.up.take() {
        match up {
            Ok(true) => {
                raids.link = Link::Up;
                ask(&line, &Ask::Hello { talk: TALK });
            }
            Ok(false) => {
                raids.link = Link::Calling;
                raids.waiting = false;
                menu.touch();
            }
            Err(why) => {
                raids.link = Link::Down(why);
                raids.waiting = false;
                if raids.inside {
                    leave(&mut commands, &mut raids, &mut menu, &mut mode, &mut looting, &boxes.iter().map(|b| (b.0, b.3.is_some())).collect::<Vec<_>>());
                }
                menu.touch();
            }
        }
    }
    for data in std::mem::take(&mut heard.raid) {
        let t = match serde_json::from_slice::<Tell>(&data) {
            Ok(t) => t,
            Err(e) => {
                warn!("the raid server said something that makes no sense: {e}");
                continue;
            }
        };
        match t {
            Tell::Home { name, inv: mine, stash, raids: went, out, kills, hide, deals, cond, cover, xp, found, jobs, skills, record, now, scav, kits } => {
                reserve_uids_above(top(&mine).max(stash.items.iter().map(|p| p.item.top_uid()).max().unwrap_or(0)));
                let held = ui.held.take();
                drop(held);
                *inv = *mine;
                inv.dirty = true;
                ui.dirty = true;
                (raids.name, raids.tally, raids.link) = (name, [went, out, kills], Link::Up);
                raids.told = print(&[], Some(&inv));
                raids.boxes.clear();
                raids.boxes.insert(Place::Stash, print(&[&stash], None));
                for (_, mut b, ..) in boxes.iter_mut().filter(|b| b.4 == Some(&StashBox(false))) {
                    b.grid = stash.clone();
                }
                raids.stash = Some(stash);
                (raids.hide, raids.deals, raids.cond, raids.cover, raids.xp, raids.found, raids.jobs) = (hide, deals, cond, cover, xp, found, jobs);
                raids.deals.level = after::level(xp).0;
                raids.skills = Skills::from_save(&skills);
                // (Not when you've only just come online: you've been told about those.)
                if raids.record != default() {
                    for (id, _) in record.feats.iter().filter(|f| !raids.record.has(&f.0)) {
                        notify.write(Notify(format!("Achievement: {}", record::name(id).unwrap_or(id))));
                    }
                }
                raids.record = record;
                raids.set_clock(now);
                raids.scav_at = scav;
                raids.kits = kits;
                // (So you see yourself as hurt as you are, wherever you look.)
                if !raids.inside {
                    let c = raids.cond.at(now, &raids.hide.good());
                    raids.body = Some((c.body(), c.energy, c.water));
                }
                raids.waiting = false;
                if raids.inside && !raids.dead {
                    // (The line was down when it ended.)
                    leave(&mut commands, &mut raids, &mut menu, &mut mode, &mut looting, &boxes.iter().map(|b| (b.0, b.3.is_some())).collect::<Vec<_>>());
                }
                menu.touch();
            }
            Tell::Guild(m) => {
                raids.circle = *m;
                menu.touch();
            }
            Tell::Table(t) => {
                raids.table = *t;
                menu.touch();
            }
            Tell::Mates(m) => {
                for who in m.invites.iter().filter(|w| !raids.mates.invites.contains(w)) {
                    notify.write(Notify(format!("{who} wants you in their squad")));
                }
                for who in m.asking.iter().filter(|w| !raids.mates.asking.contains(w)) {
                    notify.write(Notify(format!("{who} would like to be friends")));
                }
                raids.mates = *m;
                menu.touch();
            }
            Tell::Talk { all, said } => {
                for s in mates_page::heard(&mut raids, all, said) {
                    notify.write(Notify(format!("{}: {}", s.from, s.words)));
                }
                menu.touch();
            }
            Tell::At { place, theirs } => {
                raids.knocking = None;
                if raids.walking && !raids.inside {
                    if let (guild::Where::Of(who), Some(h)) = (&place, theirs) {
                        raids.theirs = Some((who.clone(), *h));
                    }
                    (raids.whereabouts, raids.place) = (place.clone(), place);
                }
            }
            Tell::Flea(f) => {
                raids.flea = f;
                menu.touch();
            }
            Tell::Visit(on) => {
                if on && !raids.visited {
                    notify.write(Notify("There's somebody at your door".into()));
                }
                raids.visited = on;
            }
            Tell::Wait(why) => {
                raids.waiting = false;
                raids.said = Some(why);
                menu.touch();
            }
            Tell::Queue(why) => {
                if !raids.waiting && let Some(to) = raids.mates.to {
                    // (Whoever's leading the squad's going in, and you with them.)
                    bar::clear(&mut raids);
                    (raids.choosing, raids.asked) = (Some(to), raids.now());
                    *mode = UiMode::Menu;
                    menu.go(Screen::Online);
                }
                raids.waiting = true;
                raids.said = Some(why);
                menu.touch();
            }
            Tell::On(now) => {
                raids.on = now;
                if menu.screen == Screen::Online {
                    menu.touch();
                }
            }
            Tell::Ways(now) => {
                for (n, s) in now {
                    if let Some(w) = raids.ways.iter_mut().find(|w| w.n == n) {
                        w.stands = s;
                    }
                }
            }
            Tell::Stray(s) => raids.stray = s,
            Tell::Better(what, much) => {
                if let Some(s) = Skill::ALL.into_iter().find(|s| s.key() == what) {
                    raids.skills.0[s as usize] = much;
                }
            }
            Tell::Begin { map, is, at, yaw, ways, left, time } => {
                let at = Vec3::from_array(at);
                if map as usize >= ground::GROUNDS.len() || ways.iter().any(|w| w.n as usize >= ground::GROUNDS[map as usize].outs.len()) {
                    warn!("the raid server wants us somewhere there isn't");
                    continue;
                }
                (raids.map, raids.is, raids.ways, raids.listing, raids.stray, raids.choosing) = (map, is, ways, ways::FIRST, None, None);
                flags.0.clear();
                (raids.left, raids.leaving, raids.dead, raids.inside, raids.waiting, raids.arrived) = (left, None, false, true, false, false);
                (raids.said, raids.last, raids.open, raids.body, raids.been) = (None, None, None, None, true);
                (raids.busy, raids.nudge) = (None, None);
                raids.did.clear();
                raids.boxes.clear();
                raids.blows.clear();
                for (e, .., bag, stash) in &boxes {
                    if bag.is_some() || stash.is_some() {
                        commands.entity(e).despawn();
                    }
                }
                // Nobody's been in any of it.
                looted.0.clear();
                town.afresh();
                gone.0.clear();
                if let Some(l) = &mut land {
                    l.afresh();
                }
                (clock.day, clock.t) = (1, time);
                looting.0 = None;
                *outing = default();
                for h in &mut homes.all {
                    h.back = f32::MAX;
                }
                *mode = UiMode::Menu;
                menu.drop_in(at, yaw);
            }
            Tell::Back { n, at } => {
                if let Ok((mut p, mut tr)) = you.single_mut() {
                    tr.translation = at.into();
                    (p.vel, p.vault) = (Vec3::ZERO, None);
                }
                ask(&line, &Ask::Back(n));
            }
            Tell::Box { place: at, grid, hidden } => {
                let same = |s: Option<&Stocked>, b: Option<&RaidBag>, stash: Option<&StashBox>| match at {
                    Place::Shelf(x) => s == Some(&x),
                    Place::Bag(x) => b.is_some_and(|b| b.0 == x),
                    Place::Stash | Place::Stores => stash.is_some_and(|s| s.place() == at),
                };
                let Some((_, mut b, ..)) = boxes.iter_mut().find(|b| same(b.2, b.3, b.4)) else { continue };
                let grid = if matches!(at, Place::Stash | Place::Stores) { grid } else { grid.again() };
                if at == Place::Stores {
                    reserve_uids_above(grid.items.iter().map(|p| p.item.top_uid()).max().unwrap_or(0));
                }
                b.hidden = hidden.iter().filter_map(|n| grid.items.get(*n as usize)).map(|p| p.item.uid).collect();
                raids.boxes.insert(at, print(&[&grid], None));
                if at == Place::Stash {
                    raids.stash = Some(grid.clone());
                }
                (b.grid, b.search_t) = (grid, 0.0);
                ui.held = None;
                ui.dirty = true;
            }
            Tell::No { place: at, why } => {
                if raids.open == Some(at) {
                    (raids.open, looting.0) = (None, None);
                    if *mode == UiMode::Inventory {
                        *mode = UiMode::Play;
                    }
                }
                notify.write(Notify(why));
            }
            Tell::Inv(mine) => {
                reserve_uids_above(top(&mine));
                *inv = *mine;
                inv.dirty = true;
                (ui.held, ui.dirty) = (None, true);
                raids.told = print(&[], Some(&inv));
            }
            Tell::Body { body, energy, hydration } => raids.body = Some((*body, energy, hydration)),
            Tell::Hurt { part, amount, from, through, wear } => {
                // What it did is in the body that follows: this is to feel it, and to see where from.
                hurt.write(Damage { part, amount: 0.0, pen: 0.0, from: from.into() });
                if let Some((slot, left)) = wear {
                    let what = if slot == Slot::Body && inv.rig.as_ref().is_some_and(|r| r.0.id.armour().is_some()) { inv.rig.as_mut().map(|r| &mut r.0) } else { inv.slots[slot.idx()].as_mut() };
                    if let Some(i) = what {
                        i.condition = left;
                    }
                    if !through {
                        notify.write(Notify(format!("Your {} stopped it ({:.0}% left)", if part == Part::Head { "helmet" } else { "armour" }, left * 100.0)));
                    }
                }
                if let Ok((mut p, _)) = you.single_mut() {
                    p.shake = (p.shake + amount / 30.0).min(1.2);
                    p.kick += Vec2::new(-amount / 1500.0, amount / 700.0);
                }
            }
            Tell::Bag { n, at, name, grid } => {
                if boxes.iter().any(|b| b.3.is_some_and(|b| b.0 == n)) {
                    continue;
                }
                let grid = grid.again();
                raids.boxes.insert(Place::Bag(n), print(&[&grid], None));
                if name == crate::airdrop::NAME {
                    raids.crates.push((n, at.into(), grid));
                    continue;
                }
                commands.spawn((RaidBag(n), crate::drops::lying(&name, at.into(), grid)));
            }
            Tell::Gone(n) => {
                for (e, ..) in boxes.iter().filter(|b| b.3.is_some_and(|b| b.0 == n)) {
                    if looting.0 == Some(e) {
                        looting.0 = None;
                    }
                    if crates.contains(e) {
                        commands.entity(e).remove::<(RaidBag, LootBox, Interactable)>();
                    } else {
                        commands.entity(e).despawn();
                    }
                }
                raids.crates.retain(|c| c.0 != n);
                raids.boxes.remove(&Place::Bag(n));
            }
            Tell::Drop { at, ago } => {
                if let Ok(mut a) = crate::airdrop::ASK.lock() {
                    *a = Some((at.into(), ago));
                }
            }
            Tell::Door { which, open } => {
                if let Some((_, mut d, mut l)) = doors.iter_mut().find(|d| *d.0 == which) {
                    (d.open, l.unlocked) = (open, true);
                }
                if let Some((_, mut l)) = locks.iter_mut().find(|l| *l.0 == which) {
                    l.unlocked = true;
                }
            }
            Tell::Got(id, n) => {
                notify.write(Notify(format!("+{n} {}", id.def().name.to_lowercase())));
            }
            Tell::Felled(p, from) => gone.0.push((p, from.into())),
            Tell::Bang { at, loud, gun } => {
                shots.write(Gunshot { pos: at.into(), by_player: false, crack: None, loud, gun: Some(HandKind::from_item(gun)) });
            }
            Tell::Leaving(s) => raids.leaving = s,
            Tell::Errand(s) => raids.busy = s.map(|s| (s, s)),
            Tell::Did(g) => {
                if !raids.did.contains(&g) {
                    notify.write(Notify(format!("Done: {}", g.says())));
                    raids.did.push(g);
                }
            }
            Tell::Word(s) => _ = notify.write(Notify(s)),
            Tell::Dead => {
                raids.dead = true;
                looting.0 = None;
                *mode = UiMode::Dead;
            }
            Tell::Over(r) => {
                // (For the last screen: by the server's clock and count.)
                let more = r.secs as f32 - outing.secs;
                outing.secs += more;
                if let Some(h) = &mut outing.hit {
                    h.2 += more;
                }
                outing.downed = r.kills + r.scavs;
                raids.last = Some(r);
                raids.page = Some(after_page::Page::Went(0));
                if !raids.dead {
                    leave(&mut commands, &mut raids, &mut menu, &mut mode, &mut looting, &boxes.iter().map(|b| (b.0, b.3.is_some())).collect::<Vec<_>>());
                }
            }
        }
    }
}

/// Out of the city and back to the Online screen.
fn leave(commands: &mut Commands, raids: &mut Raids, menu: &mut Menu, mode: &mut UiMode, looting: &mut Looting, all: &[(Entity, bool)]) {
    (raids.inside, raids.dead, raids.arrived, raids.waiting) = (false, false, false, false);
    (raids.leaving, raids.open, looting.0) = (None, None, None);
    (raids.stray, raids.prompt, raids.nudge, raids.busy) = (None, None, None, None);
    raids.ways.clear();
    for (e, _) in all.iter().filter(|b| b.1) {
        commands.entity(*e).despawn();
    }
    *mode = UiMode::Menu;
    menu.back_out(Screen::Online);
}

/// Once you've been killed there's nothing to get up from.
fn dead_key(
    kept: Res<Kept>,
    mut commands: Commands,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    (mut raids, mut menu, mut mode, mut looting): (ResMut<Raids>, ResMut<Menu>, ResMut<UiMode>, ResMut<Looting>),
    bags: Query<Entity, With<RaidBag>>,
) {
    if !kept.online || *mode != UiMode::Dead || !keys.just_pressed(KeyCode::Space) {
        return;
    }
    // (Nobody else is to hear of it, or you'd wake up in the shelter.)
    keys.clear_just_pressed(KeyCode::Space);
    if raids.dead {
        leave(&mut commands, &mut raids, &mut menu, &mut mode, &mut looting, &bags.iter().map(|e| (e, true)).collect::<Vec<_>>());
    }
}

/// Your body is as the server says. Here it only carries on from there until the next word.
fn mend(mut raids: ResMut<Raids>, (mut body, mut v): (ResMut<Body>, ResMut<Vitals>), mut mode: ResMut<UiMode>) {
    if let Some((b, energy, hydration)) = raids.body.take() {
        let hardy = body.hardy;
        *body = Body { hardy, ..b };
        (v.energy, v.hydration, v.health) = (energy, hydration, body.overall());
    }
    if raids.dead {
        return;
    }
    // Nobody dies here until they have there.
    if body.dead() || body.blood < 1.0 {
        body.blood = body.blood.max(1.0);
        for p in [Part::Head, Part::Chest, Part::Belly] {
            let w = body.part_mut(p);
            w.hp = w.hp.max(1.0);
        }
    }
    if *mode == UiMode::Dead {
        *mode = UiMode::Play;
    }
}

/// Everybody in the city is run by the server. Nobody turns up that it hasn't told of, and the dead
/// lie there until you've gone.
fn alone(mut commands: Commands, raids: Res<Raids>, mut friends: ResMut<crate::coop::Friends>, mut scavs: Query<(Entity, &mut Scav)>) {
    if !raids.arrived && !raids.company() {
        // (Whoever was about the last time isn't any more.)
        friends.see_off(&mut commands);
    }
    for (e, mut s) in &mut scavs {
        if s.afar.is_none() && !(s.dead && raids.inside) {
            commands.entity(e).despawn();
        } else if !s.wounds.is_empty() {
            // (What your shots do is worked out where they're fired from: the server.)
            s.wounds.clear();
        }
    }
}

/// What the server keeps track of can be used in a raid, and nothing else: no trucks, no plants, no
/// beds. And what's in a cupboard is for it to say.
#[allow(clippy::type_complexity)]
fn only_whats_here(mut commands: Commands, raids: Res<Raids>, new: Query<(Entity, &Interactable, Has<crate::drops::Loose>), Added<Interactable>>, mut boxes: Query<&mut LootBox, (Added<LootBox>, With<Stocked>)>, hard: Query<Entity, Added<crate::salvage::Hulk>>) {
    if !raids.inside {
        return;
    }
    for (e, i, loose) in &new {
        // (What's been left out on a desk is what the server says is lying there.)
        if loose || !matches!(i.kind, Interact::Loot | Interact::Take | Interact::Wear) {
            commands.entity(e).remove::<Interactable>();
        }
    }
    for e in &hard {
        commands.entity(e).remove::<crate::salvage::Hulk>();
    }
    for mut b in &mut boxes {
        let b = b.bypass_change_detection();
        b.grid.items.clear();
        b.hidden.clear();
    }
}

/// Out of a raid there's only the Online screen, and what you keep.
fn home_again(
    mut commands: Commands,
    line: Option<Res<Line>>,
    (mut raids, mut menu, mut mode): (ResMut<Raids>, ResMut<Menu>, ResMut<UiMode>),
    stash: Query<Entity, With<StashBox>>,
    mut ui: ResMut<crate::inventory_ui::InvUi>,
    (mut looting, you, mut aside): (ResMut<Looting>, Query<&Transform, With<Player>>, Local<bool>),
) {
    if raids.inside {
        *aside = false;
        if !raids.arrived && menu.screen == Screen::None && *mode != UiMode::Menu {
            raids.arrived = true;
            if let Some(line) = line {
                ask(&line, &Ask::Here);
            }
        }
        return;
    }
    // (Working on a gun, or reading about yourself: that's from what you have on, and back to it.)
    if menu.screen == Screen::None && matches!(*mode, UiMode::Bench | UiMode::Journal) {
        *aside = !raids.walking;
        return;
    }
    if menu.screen == Screen::None && *mode != UiMode::Inventory && ui.held.is_none() && raids.boxes_told() {
        for e in &stash {
            commands.entity(e).despawn();
        }
        if std::mem::take(&mut *aside) && look_in_stash(&mut commands, &raids, &mut looting, you.single().map_or(Vec3::ZERO, |t| t.translation)) {
            *mode = UiMode::Inventory;
            return;
        }
        raids.open = None;
        let off = ui.off.take();
        if raids.walking && off.is_none() {
            return;
        }
        if off.is_some() {
            raids.page = off;
        }
        *mode = UiMode::Menu;
        menu.go(Screen::Online);
    }
}

impl Raids {
    /// Whether the last look over has been and gone since anything was opened.
    fn boxes_told(&self) -> bool {
        self.due > 0.0
    }
}

/// The server's told where you are when you're not on a raid, so that people who are in the same
/// place see each other. Somebody else's door opens when it says so.
fn whereabouts(line: Option<Res<Line>>, mut raids: ResMut<Raids>) {
    let Some(line) = line.filter(|_| raids.link == Link::Up) else { return };
    if let Some(who) = raids.knocking.take() {
        ask(&line, &Ask::Walk(guild::Where::Of(who)));
    }
    let now = if raids.walking { raids.place.clone() } else { guild::Where::Home };
    if now != raids.whereabouts && !raids.inside {
        ask(&line, &Ask::Walk(now.clone()));
        raids.whereabouts = now;
    }
}

/// What you're after, for marking it wherever it turns up. (Nothing of it's any use on your own.)
fn after_things(raids: Res<Raids>, inv: Res<Inventory>, time: Res<Time<Real>>, mut due: Local<f32>) {
    *due -= time.delta_secs();
    if *due > 0.0 {
        return;
    }
    *due = 1.0;
    let Some(stash) = raids.stash.as_ref() else { return };
    let building = raids.hide.wants(&inv, stash).into_iter().map(|i| (i, false));
    crate::desk::after(raids.flea.wish.iter().map(|i| (*i, true)).chain(building).collect());
}

/// Doors opened and locks struck.
fn doors(line: Option<Res<Line>>, mut raids: ResMut<Raids>, changed: Query<(&Stocked, Ref<RoomDoor>)>, locks: Query<(&Stocked, Ref<Locked>)>, mut was: Local<HashMap<Stocked, bool>>) {
    let Some(line) = line.filter(|_| raids.inside) else {
        was.clear();
        return;
    };
    for (s, d) in changed.iter().filter(|(_, d)| d.is_changed()) {
        if was.insert(*s, d.open).unwrap_or(false) != d.open {
            ask(&line, &Ask::Door(*s, d.open));
        }
    }
    for (s, l) in locks.iter().filter(|(_, l)| l.is_changed() && !l.is_added()) {
        let had = raids.blows.insert(*s, l.holds).unwrap_or(1.0);
        if l.holds < had {
            ask(&line, &Ask::Blow(*s));
        }
    }
}

/// What's in a supply drop goes in the crate once it's down here too, and they're all cleared away after.
fn crated(mut commands: Commands, mut raids: ResMut<Raids>, mut colliders: ResMut<Colliders>, drops: Query<(Entity, &crate::airdrop::Drop, Has<RaidBag>)>, mut here: Local<Vec<Entity>>) {
    if !raids.inside {
        for e in here.drain(..) {
            colliders.remove_entity(e);
            commands.entity(e).try_despawn();
        }
        if !raids.crates.is_empty() {
            raids.crates.clear();
        }
        return;
    }
    for (e, ..) in &drops {
        if !here.contains(&e) {
            here.push(e);
        }
    }
    if raids.crates.is_empty() {
        return;
    }
    raids.crates.retain(|(n, at, grid)| {
        let Some((e, ..)) = drops.iter().find(|(_, d, has)| !has && d.landed() && d.to.distance(*at) < 3.0) else { return true };
        commands.entity(e).insert((RaidBag(*n), LootBox { name: crate::airdrop::NAME.into(), grid: grid.clone(), hidden: Vec::new(), search_t: 0.0 }, crate::airdrop::search()));
        false
    });
}

/// Grenades you've thrown. (Before what's in your bags is looked over, so the server's heard where it went.)
fn tossed(line: Option<Res<Line>>, raids: Res<Raids>, mut throws: MessageReader<crate::grenade::Throw>) {
    let line = line.filter(|_| raids.inside);
    for t in throws.read().filter(|t| t.by_player && t.show) {
        if let Some(line) = &line {
            crate::coop::say(line, &crate::coop::Word::Throw { kind: t.kind, from: t.from.to_array(), vel: t.vel.to_array(), fuse: None }, false);
        }
    }
}

/// Trees and rocks others have had, still to be taken down here.
#[derive(Resource, Default)]
struct Gone(Vec<(Planted, Vec3)>);

/// What you've been chopping, and what anybody's brought down.
fn hewing(
    mut commands: Commands,
    line: Option<Res<Line>>,
    (time, terrain, world, land): (Res<Time>, Option<Res<Terrain>>, Res<WorldAssets>, Option<ResMut<Land>>),
    mut gone: ResMut<Gone>,
    mut blows: MessageReader<crate::felling::Blow>,
    mut colliders: ResMut<Colliders>,
    which: Query<&Planted>,
    nodes: Query<(&ResourceNode, &Transform, Option<&TreeLook>), Without<Depleted>>,
) {
    let (Some(line), Some(terrain), Some(mut land)) = (line, terrain, land) else { return };
    for b in blows.read().filter(|b| !b.theirs) {
        if let Ok(p) = which.get(b.node) {
            ask(&line, &Ask::Hew(*p));
        }
    }
    for (p, from) in std::mem::take(&mut gone.0) {
        if let Some(e) = land.had(p, 1e6, time.elapsed_secs())
            && let Ok((n, tr, look)) = nodes.get(e)
        {
            go_down(&mut commands, &mut colliders, &terrain, e, n, tr, look, from, &world);
        }
    }
}

#[derive(Resource, Default)]
struct Put(Vec<Item>);

/// What you put down is the server's to lay there.
fn dropped(mut commands: Commands, mut raids: ResMut<Raids>, mut inv: ResMut<Inventory>, new: Query<(Entity, &LootBox, Option<&crate::drops::Pack>), (With<Dropped>, Without<RaidBag>)>, put: Option<ResMut<Put>>) {
    let Some(mut put) = put else {
        commands.init_resource::<Put>();
        return;
    };
    for (e, b, pack) in &new {
        // (At home there's nobody to leave it for: it's back in your bags, if there's room.)
        if !raids.inside {
            for i in pack.map(|p| p.item().clone()).into_iter().chain(b.grid.items.iter().map(|p| p.item.clone())) {
                let _ = inv.add(i);
            }
            commands.entity(e).despawn();
            continue;
        }
        put.0.extend(pack.map(|p| p.item().clone()));
        put.0.extend(b.grid.items.iter().map(|p| p.item.clone()));
        commands.entity(e).despawn();
        raids.due = 0.0;
    }
}

/// Tell the server what you've opened, used and moved. In that order, since what you've used isn't
/// there to be moved.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn look_over(
    line: Option<Res<Line>>,
    time: Res<Time<Real>>,
    mut raids: ResMut<Raids>,
    put: Option<ResMut<Put>>,
    (inv, looting, mode, ui): (Res<Inventory>, Res<Looting>, Res<UiMode>, Res<crate::inventory_ui::InvUi>),
    mut used: MessageReader<Used>,
    which: Query<(Option<&Stocked>, Option<&RaidBag>, Option<&StashBox>)>,
    boxes: Query<(Entity, &LootBox)>,
) {
    let (Some(line), Some(mut put)) = (line, put) else { return };
    raids.due -= time.delta_secs();
    // (Nor before it's said what you've got: until then this is what you had on your own.)
    if raids.link != Link::Up || raids.stash.is_none() {
        used.clear();
        put.0.clear();
        return;
    }
    for u in used.read() {
        ask(&line, &Ask::Used { id: u.id, part: u.part });
    }
    let open = looting.0.filter(|_| *mode == UiMode::Inventory).and_then(|e| place(e, &which));
    if open != raids.open && open.is_some() {
        raids.open = open;
        if let Some(p) = open.filter(|p| *p != Place::Stash) {
            // Until it says what's in there, there's nothing in there.
            raids.boxes.remove(&p);
            ask(&line, &Ask::Open(p));
        }
    }
    // (Something on the end of the mouse is neither here nor there.)
    if raids.due > 0.0 || ui.held.is_some() || raids.dead {
        return;
    }
    raids.due = LOOK_OVER;
    let mine = print(&[], Some(&inv));
    let mut moved = Vec::new();
    for (e, b) in &boxes {
        let Some(at) = place(e, &which) else { continue };
        // (One that's gone up again as you came back to it is as empty as it was made.)
        if matches!(at, Place::Shelf(_)) && raids.open != Some(at) {
            continue;
        }
        if let Some(had) = raids.boxes.get_mut(&at) {
            let now = print(&[&b.grid], None);
            if std::mem::replace(had, now) != now {
                moved.push((at, b.grid.clone()));
            }
        }
    }
    let left = std::mem::take(&mut put.0);
    if mine != raids.told || !moved.is_empty() || !left.is_empty() {
        raids.told = mine;
        if let Some((_, g)) = moved.iter().find(|m| m.0 == Place::Stash) {
            raids.stash = Some(g.clone());
        }
        ask(&line, &Ask::Swap { inv: Box::new(inv.clone()), boxes: moved, left });
    }
    if open.is_none() && raids.open.is_some() {
        raids.open = None;
        ask(&line, &Ask::Shut);
    }
}

/// How long there is, and where the ways out are.
fn clock(mut commands: Commands, (time, binds): (Res<Time<Real>>, Res<crate::settings::Binds>), mut raids: ResMut<Raids>, you: Query<&Transform, With<Player>>, mut text: Query<&mut Text, With<Clock>>, mut plate: Query<&mut Visibility, With<Plate>>) {
    let (Ok(mut t), Ok(mut v)) = (text.single_mut(), plate.single_mut()) else {
        commands.spawn((Plate, Visibility::Hidden, Node { position_type: PositionType::Absolute, top: px(16), width: percent(100), justify_content: JustifyContent::Center, ..default() })).with_children(|p| {
            // (Something dark behind it: it's against the sky as often as not.)
            p.spawn((Node { padding: UiRect::axes(px(14), px(6)), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.62)))).with_child((Clock, Text::default(), fonts::regular(16.0), TextColor(Color::srgb(0.92, 0.90, 0.83))));
        });
        return;
    };
    v.set_if_neq(if raids.inside && raids.arrived && !raids.dead { Visibility::Inherited } else { Visibility::Hidden });
    if !raids.inside {
        return;
    }
    let dt = time.delta_secs();
    raids.left = (raids.left - dt).max(0.0);
    if let Some(l) = &mut raids.leaving {
        *l = (*l - dt).max(0.0);
    }
    let Ok(at) = you.single().map(|t| t.translation.xz()) else { return };
    // (The nearest that'll have you as things are.)
    let near = raids.ways.iter().filter(|w| matches!(w.stands, rules::Stands::Open | rules::Stands::Leaves(_) | rules::Stands::Unsure)).map(|w| w.at().distance(at)).min_by(f32::total_cmp);
    let left = raids.left as u32;
    let line = match (raids.leaving, near) {
        (None, _) if raids.prompt.is_some() || raids.nudge.is_some() => raids.prompt.clone().or(raids.nudge.clone()).unwrap_or_default(),
        (Some(s), _) => format!("Getting out in {:.0}", s.ceil()),
        (None, Some(d)) => format!("{}:{:02}   nearest way out {:.0} m   {} lists them", left / 60, left % 60, (d / 10.0).round() * 10.0, binds.name(crate::settings::Action::WaysOut)),
        _ => format!("{}:{:02}", left / 60, left % 60),
    };
    if t.0 != line {
        t.0 = line;
    }
}

/// How the last one went, in a line or two.
pub fn how_it_went(r: &Result) -> (&'static str, String) {
    let many = |n: u32, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let killed = match (r.kills, r.scavs) {
        (0, 0) => "Nobody".into(),
        (0, n) => many(n, "scav"),
        (n, 0) => many(n, "rival"),
        (a, b) => format!("{} and {}", many(a, "rival"), many(b, "scav")),
    };
    let time = format!("{} min {} s in there. {killed} killed.", r.secs / 60, r.secs % 60);
    match r.end {
        End::Out => ("YOU GOT OUT", format!("{time} What you brought out is worth {}.", r.worth)),
        End::Killed => ("KILLED", format!("{time} All you have left is what was in your prison pocket.")),
        End::Missing => ("NEVER CAME BACK", format!("{time} It closed with you in there, and all you have left is what was in your prison pocket.")),
        End::Never => ("YOU NEVER GOT IN", "It took too long to load. You still have everything you were taking in.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the launcher says about where the raids are gets nobody in before they're ready.
    #[test]
    fn nobody_goes_online_until_its_ready() {
        let call = Call::new("wss://somewhere/raid".into(), "pass".into(), "raids".into());
        assert!(call.is_some());
        assert_eq!(way(call.clone(), false).is_some(), OPEN);
        // The owner can have a look round first, if there's anywhere to go.
        assert!(way(call.clone(), true).is_some() && way(None, true).is_none());
        if cfg!(not(any(feature = "online", feature = "referee"))) {
            assert_eq!(OPEN, READY);
        }
        // And with no way there, dialling does nothing.
        let mut world = World::new();
        let (mut raids, mut kept) = (Raids::default(), Kept::default());
        dial(&mut world.commands(), &mut raids, &mut kept, &Inventory::starter());
        world.flush();
        assert!(!kept.online && raids.link == Link::None && !world.contains_resource::<Line>());
    }

    #[test]
    fn words_come_through_as_they_went() {
        let inv = Inventory::starter();
        let asks = [
            Ask::Swap { inv: Box::new(inv.clone()), boxes: vec![(Place::Shelf(Stocked { site: 9, nth: 2 }), Grid::new(4, 3))], left: vec![Item::new(ItemId::Bandage, 2)] },
            Ask::Used { id: ItemId::Medkit, part: Some(Part::Chest) },
            Ask::Enter { map: 2, is: rules::As::Scav },
        ];
        for a in &asks {
            let s = serde_json::to_string(a).unwrap();
            assert_eq!(serde_json::to_string(&serde_json::from_str::<Ask>(&s).unwrap()).unwrap(), s);
        }
        let t = Tell::Home { name: "A".into(), inv: Box::new(inv), stash: Grid::new(10, 30), raids: 1, out: 1, kills: 0, hide: default(), deals: default(), cond: default(), cover: default(), xp: 0, found: vec![3], jobs: default(), now: 7, skills: [("endurance".to_string(), 9.5)].into(), record: default(), scav: 9, kits: Vec::new() };
        let s = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::to_string(&serde_json::from_str::<Tell>(&s).unwrap()).unwrap(), s);
        // Nobody can say that something is "not a number" of anything.
        assert!(serde_json::from_str::<Tell>(r#"{"Back":{"n":1,"at":[null,0,0]}}"#).is_err());
    }

    #[test]
    fn a_shot_isnt_a_change_but_a_reload_is() {
        let mut inv = Inventory::starter();
        let gun = inv.hands.unwrap();
        let was = print(&[], Some(&inv));
        inv.find_mut(gun).unwrap().loaded -= 1;
        inv.find_mut(gun).unwrap().condition -= 0.001;
        assert_eq!(print(&[], Some(&inv)), was);
        let mag = inv.first_of(ItemId::PistolMag).unwrap();
        let _ = crate::mags::change(&mut inv, gun, mag, true);
        assert_ne!(print(&[], Some(&inv)), was);
    }
}
