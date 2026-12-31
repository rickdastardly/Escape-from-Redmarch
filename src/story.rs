//! Tasks and the people who give them.
//!
//! Tasks are data, one file per territory in `assets/tasks/` (compiled in). Each has a giver,
//! the tasks it needs done first, objectives, an optional person to hand it in to, a closing line
//! and rewards. Briefings and closing lines are voiced (`task_<id>_brief`, `task_<id>_done`).
//!
//! The narrator's and Kestrel's (radio) tasks start by themselves once the tasks before them are
//! done. Mara's and Corwin's are offered when you talk to them (E). A task with a person as giver
//! or hand-in is handed in by talking to them; the others complete by themselves.

#![allow(deprecated)]

use crate::{
    Interact, Interactable, Notify, UiMode, fonts,
    building::Piece,
    deeds::{Blow, Foe},
    hud::font,
    items::{GridRef, Inventory, Item, ItemId},
    player::{Player, PlayerCamera},
    factions::{Side, Ties},
    sky::DayClock,
    terrain::Terrain,
    voice::{self, Say, Speaking},
    world::WorldAssets,
};
use bevy::{animation::{AnimatedBy, AnimationTargetId}, prelude::*, text::LetterSpacing};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const TERRITORIES: [&str; 12] = [
    include_str!("../assets/tasks/hollow_pines.ron"),
    include_str!("../assets/tasks/cinderlands.ron"),
    include_str!("../assets/tasks/merrow_coast.ron"),
    include_str!("../assets/tasks/orrin_vale.ron"),
    include_str!("../assets/tasks/sallow_fen.ron"),
    include_str!("../assets/tasks/the_marches.ron"),
    include_str!("../assets/tasks/the_wells.ron"),
    include_str!("../assets/tasks/varn_flats.ron"),
    include_str!("../assets/tasks/the_barrows.ron"),
    include_str!("../assets/tasks/high_harrock.ron"),
    include_str!("../assets/tasks/the_weald.ron"),
    include_str!("../assets/tasks/greyfield.ron"),
];

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.6);
const GOLD: Color = Color::srgb(0.93, 0.76, 0.36);
const DONE: Color = Color::srgb(0.55, 0.78, 0.45);

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Main,
    Side,
    /// Off the radio, and gone tomorrow (jobs.rs).
    Daily,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Main => "MAIN TASK",
            Kind::Side => "SIDE TASK",
            Kind::Daily => "TODAY'S JOB",
        }
    }
}

/// Where something has to happen: round a point (x, z, metres), or in a place by its name.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub enum Spot {
    At(f32, f32, f32),
    In(String),
}

impl Spot {
    fn place(name: &str) -> Option<&'static crate::region::Place> {
        crate::region::REGION.places.iter().find(|p| p.name == name)
    }

    /// Its middle, and how far out it goes, as one circle. (Nothing if there's no such place.)
    pub fn round(&self) -> Option<Vec3> {
        match self {
            Spot::At(x, z, r) => Some(Vec3::new(*x, *z, *r)),
            Spot::In(name) => Self::place(name)
                .map(|p| p.frame.at.extend(p.half.max_element()))
                .or_else(|| crate::deeds::PLACES.iter().find(|p| p.0 == name).map(|p| Vec3::new(p.1, p.2, p.3))),
        }
    }

    /// Is `p` there, or within `room` metres of it?
    pub fn holds(&self, p: Vec2, room: f32) -> bool {
        match self {
            Spot::In(name) if let Some(place) = Self::place(name) => place.holds(p, room + 6.0),
            _ => self.round().is_some_and(|r| r.xy().distance(p) <= r.z + room),
        }
    }
}

/// What it has to be done with.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Pistol,
    Shotgun,
    /// Anything that fires a rifle round.
    Rifle,
    /// The battle rifle and the quiet one: aimed fire.
    Marksman,
    Blade,
    Blast,
}

impl Tool {
    fn is(self, b: Blow) -> bool {
        use crate::weapons::HandKind as H;
        match (self, b) {
            (Tool::Pistol, Blow::Gun(k)) => k.is_handgun(),
            // (Newer ones count as whatever they're most like.)
            (Tool::Shotgun, Blow::Gun(k)) => matches!(k.like(), H::Mr133 | H::Saiga12),
            (Tool::Rifle, Blow::Gun(k)) => matches!(k.like(), H::Rifle | H::Ak74m | H::Aks74u | H::Slr | H::Vss | H::Rpk74 | H::M4 | H::L85 | H::No4),
            (Tool::Marksman, Blow::Gun(k)) => matches!(k.like(), H::Slr | H::Vss | H::No4),
            (Tool::Blade, Blow::Blade) | (Tool::Blast, Blow::Blast) => true,
            _ => false,
        }
    }
}

/// Who counts. (`Scav` is anybody who isn't the Garrison's.)
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    Scav,
    Garrison,
    Raider,
    Sexton,
    Tide,
    Chapter,
    Chief,
}

impl Who {
    pub(crate) fn is(self, f: Foe) -> bool {
        match self {
            Who::Scav => !matches!(f, Foe::Garrison | Foe::Chapter),
            Who::Garrison => f == Foe::Garrison,
            Who::Raider => f == Foe::Raider,
            Who::Sexton => f == Foe::Sexton,
            Who::Tide => f == Foe::Tide,
            Who::Chapter => f == Foe::Chapter,
            Who::Chief => matches!(f, Foe::Chief | Foe::Sexton),
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub enum Objective {
    Reach { at: Spot, label: String },
    /// Carry this many (checked live, not taken).
    Have { item: ItemId, count: u32 },
    /// Bring this many to whoever you hand the task in to (taken then).
    Deliver { item: ItemId, count: u32 },
    /// By your own hand, and only the ones that fit: who, where, with what, from at least how far
    /// off, in the head, after dark.
    Kill {
        count: u32,
        #[serde(default)]
        near: Option<Spot>,
        #[serde(default)]
        who: Option<Who>,
        #[serde(default)]
        with: Option<Tool>,
        #[serde(default)]
        beyond: f32,
        #[serde(default)]
        head: bool,
        #[serde(default)]
        night: bool,
        label: String,
    },
    Build { piece: Piece, count: u32 },
    Craft { item: ItemId, count: u32 },
    /// Open containers (crates, cabinets, bodies) you haven't opened before.
    /// (With `drop`, supply drops only.)
    Search { count: u32, #[serde(default)] near: Option<Spot>, #[serde(default)] drop: bool, label: String },
    /// Something that turns up in one of the containers there, if you go through enough of them.
    /// `what` is how it's spoken of: "the pharmacist's ledger".
    Find { near: Spot, what: String, label: String },
    /// Leave this many there, with the key held down for `secs`.
    Leave { item: ItemId, count: u32, at: Spot, #[serde(default = "leaving")] secs: f32, label: String },
    /// Something there to see to. `what` is the words you see when you look at it.
    Work { at: Spot, secs: f32, what: String, label: String },
    /// Stay there for `secs` while `waves` lots of them come at you.
    Hold { at: Spot, secs: u32, waves: u32, #[serde(default)] garrison: bool, #[serde(default)] by: Option<Side>, label: String },
    /// Come to a stop there at the wheel of a pickup, with this much in the back of it (unloaded then).
    Drive { at: Spot, #[serde(default)] load: Vec<(ItemId, u32)>, label: String },
    /// Pick up this many after taking the task (chopping, mining, picking or looting).
    Gather { item: ItemId, count: u32 },
    /// Bring a gun with all of these on it, and maybe more (taken then, parts and all).
    Kit { gun: ItemId, with: Vec<ItemId> },
    /// Sell this many notes' worth, to anybody.
    Sell { worth: u32, label: String },
    /// Open this many things that were locked, with a key.
    Unlock { count: u32, label: String },
    /// Repetitions at the bag, the bench or the bar (gym.rs).
    Train { count: u32, label: String },
    Survive { nights: u32 },
    /// Put your banner up over this many sites, or win this many people over (factions.rs).
    Take { count: u32, label: String },
    Befriend { count: u32, label: String },
    /// Talk to the person you hand the task in to.
    Talk { label: String },
}

fn leaving() -> f32 {
    4.0
}

impl Objective {
    pub(crate) fn target(&self) -> u32 {
        match self {
            Objective::Reach { .. } | Objective::Talk { .. } | Objective::Find { .. } | Objective::Leave { .. } | Objective::Work { .. } | Objective::Drive { .. } | Objective::Kit { .. } => 1,
            Objective::Sell { worth, .. } => *worth,
            Objective::Unlock { count, .. } | Objective::Train { count, .. } => *count,
            Objective::Have { count, .. } | Objective::Deliver { count, .. } | Objective::Kill { count, .. } | Objective::Build { count, .. } => *count,
            Objective::Craft { count, .. } | Objective::Search { count, .. } | Objective::Gather { count, .. } => *count,
            Objective::Survive { nights } => *nights,
            Objective::Take { count, .. } | Objective::Befriend { count, .. } => *count,
            Objective::Hold { secs, .. } => *secs,
        }
    }

    /// Where it has to be done, if that matters.
    pub fn spot(&self) -> Option<&Spot> {
        match self {
            Objective::Reach { at, .. } | Objective::Leave { at, .. } | Objective::Work { at, .. } | Objective::Hold { at, .. } | Objective::Drive { at, .. } => Some(at),
            Objective::Find { near, .. } => Some(near),
            Objective::Kill { near, .. } | Objective::Search { near, .. } => near.as_ref(),
            _ => None,
        }
    }

    pub fn text(&self, contact: Option<&str>) -> String {
        let n = |c: u32, i: &ItemId| i.counted(c);
        match self {
            Objective::Reach { label, .. } | Objective::Kill { label, .. } | Objective::Search { label, .. } | Objective::Talk { label } => label.clone(),
            Objective::Find { label, .. } | Objective::Leave { label, .. } | Objective::Work { label, .. } | Objective::Hold { label, .. } | Objective::Drive { label, .. } | Objective::Take { label, .. } | Objective::Befriend { label, .. } => label.clone(),
            Objective::Sell { label, .. } | Objective::Unlock { label, .. } | Objective::Train { label, .. } => label.clone(),
            Objective::Kit { gun, with } => {
                let parts: Vec<_> = with.iter().map(|p| p.def().name.to_lowercase()).collect();
                format!("Bring {}: {}, fitted with {}", contact.map_or("back", name_of), gun.def().name, parts.join(", "))
            }
            Objective::Have { item: i, count } => format!("Carry {}", n(*count, i)),
            Objective::Deliver { item: i, count } => match contact {
                Some(c) => format!("Bring {} {}", name_of(c), n(*count, i)),
                None => format!("Bring {}", n(*count, i)),
            },
            Objective::Build { piece, count } => if *count == 1 { format!("Build a {}", piece.name().to_lowercase()) } else { format!("Build {count} {}s", piece.name().to_lowercase()) },
            Objective::Craft { item: i, count } => format!("Craft {}", n(*count, i)),
            Objective::Gather { item: i, count } => format!("Gather {}", n(*count, i)),
            Objective::Survive { nights } => if *nights == 1 { "Survive a night".into() } else { format!("Survive {nights} nights") },
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct TaskDef {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub giver: String,
    #[serde(default)]
    pub requires: Vec<String>,
    pub brief: String,
    pub objectives: Vec<Objective>,
    #[serde(default)]
    pub turn_in: Option<String>,
    pub done: String,
    #[serde(default)]
    pub rewards: Vec<(ItemId, u32)>,
    /// Your level has to be at least this before it's offered.
    #[serde(default)]
    pub level: u32,
    /// Who won't thank you for it.
    #[serde(default)]
    pub against: Vec<Side>,
    /// Die, and it's all to do again.
    #[serde(default)]
    pub one_life: bool,
}

/// What's shown under the goals of a task that has to be done in one life.
pub const ONE_LIFE: &str = "All in one life: die, and you start again";

impl TaskDef {
    /// The person it's handed in to, if any.
    pub fn contact(&self) -> Option<&str> {
        let p = self.turn_in.as_deref().unwrap_or(&self.giver);
        PEOPLE.iter().any(|x| x.id == p).then_some(p)
    }
    fn self_starting(&self) -> bool {
        !PEOPLE.iter().any(|x| x.id == self.giver)
    }
}

pub fn parse(src: &str) -> Result<Vec<TaskDef>, ron::error::SpannedError> {
    ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME).from_str(src)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Status {
    #[default]
    Locked,
    Available,
    Active,
    Done,
}

/// One task's state, as saved.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct TaskSave {
    pub id: String,
    pub status: Status,
    pub progress: Vec<u32>,
    pub start_day: u32,
}

/// Someone you can talk to.
pub struct Person {
    pub id: &'static str,
    pub name: &'static str,
    /// Their camp fire.
    pub at: Vec2,
    pub model: &'static str,
    /// Whose side they're on, and what the map calls them.
    pub side: Side,
    pub label: &'static str,
    greet: &'static [&'static str],
    nothing: &'static str,
}

pub static PEOPLE: [Person; 21] = [
    Person { id: "mara", name: "Mara", at: Vec2::new(18.0, -30.0), model: "characters/mara.glb", side: Side::Loose, label: "Mara's camp", greet: &["mara_hello_1", "mara_hello_2", "mara_hello_3"], nothing: "mara_nothing" },
    Person { id: "corwin", name: "Corwin", at: Vec2::new(26.0, 58.0), model: "characters/corwin.glb", side: Side::Loose, label: "Corwin's camp", greet: &["corwin_hello_1", "corwin_hello_2"], nothing: "corwin_nothing" },
    // Outside St Osyth's, by the gate.
    Person { id: "varley", name: "Varley", at: Vec2::new(117.5, 320.5), model: "characters/soldier_05.glb", side: Side::Loose, label: "Varley", greet: &["varley_hello_1", "varley_hello_2", "varley_hello_3"], nothing: "varley_nothing" },
    // One or two for each of the other territories, by a fire of their own.
    Person { id: "magda", name: "Magda", at: Vec2::new(-7433.0, 466.6), model: "characters/folk_townswoman.glb", side: Side::Loose, label: "Magda's fire", greet: &["magda_hello_1", "magda_hello_2"], nothing: "magda_nothing" },
    Person { id: "tallow", name: "Tallow", at: Vec2::new(-6849.8, -5359.0), model: "characters/scav_worker.glb", side: Side::Tide, label: "Tallow's office", greet: &["tallow_hello_1", "tallow_hello_2"], nothing: "tallow_nothing" },
    Person { id: "hester", name: "Captain Rowe", at: Vec2::new(6974.9, 877.0), model: "characters/folk_skipper.glb", side: Side::Union, label: "Captain Rowe", greet: &["hester_hello_1", "hester_hello_2"], nothing: "hester_nothing" },
    Person { id: "quill", name: "Quill", at: Vec2::new(6700.2, -215.8), model: "characters/scav_hoodie.glb", side: Side::Loose, label: "Quill", greet: &["quill_hello_1", "quill_hello_2"], nothing: "quill_nothing" },
    Person { id: "lammas", name: "Provost Lammas", at: Vec2::new(199.2, -6877.5), model: "characters/folk_elder.glb", side: Side::Chapter, label: "Provost Lammas", greet: &["lammas_hello_1", "lammas_hello_2"], nothing: "lammas_nothing" },
    Person { id: "imre", name: "Imre", at: Vec2::new(-306.2, -6397.2), model: "characters/scav_woodsman.glb", side: Side::Loose, label: "Imre's fire", greet: &["imre_hello_1", "imre_hello_2"], nothing: "imre_nothing" },
    Person { id: "sedge", name: "Nan Sedge", at: Vec2::new(-6875.5, 6895.1), model: "characters/folk_jacket.glb", side: Side::Fen, label: "Nan Sedge", greet: &["sedge_hello_1", "sedge_hello_2"], nothing: "sedge_nothing" },
    Person { id: "crispin", name: "Crispin Vole", at: Vec2::new(-1304.0, 6850.0), model: "characters/scav_flannel.glb", side: Side::Loose, label: "Vole's salvage", greet: &["crispin_hello_1", "crispin_hello_2"], nothing: "crispin_nothing" },
    Person { id: "strand", name: "Captain Strand", at: Vec2::new(6696.3, -6026.7), model: "characters/soldier_05.glb", side: Side::Garrison, label: "Captain Strand", greet: &["strand_hello_1", "strand_hello_2"], nothing: "strand_nothing" },
    Person { id: "dessa", name: "Dessa Pike", at: Vec2::new(6671.1, -5287.2), model: "characters/folk_drover.glb", side: Side::Loose, label: "Dessa", greet: &["dessa_hello_1", "dessa_hello_2"], nothing: "dessa_nothing" },
    Person { id: "isolde", name: "Matron Vane", at: Vec2::new(-6895.5, -6462.1), model: "characters/folk_matron.glb", side: Side::Wells, label: "Matron Vane", greet: &["isolde_hello_1", "isolde_hello_2"], nothing: "isolde_nothing" },
    Person { id: "barnaby", name: "Barnaby Loxley", at: Vec2::new(-5782.7, -6798.9), model: "characters/folk_porter.glb", side: Side::Loose, label: "Barnaby", greet: &["barnaby_hello_1", "barnaby_hello_2"], nothing: "barnaby_nothing" },
    Person { id: "katya", name: "Katya Orlen", at: Vec2::new(131.6, 7119.4), model: "characters/folk_fitter.glb", side: Side::Lines, label: "Katya Orlen", greet: &["katya_hello_1", "katya_hello_2"], nothing: "katya_nothing" },
    Person { id: "dez", name: "Dez", at: Vec2::new(2047.3, 6881.3), model: "characters/folk_denim.glb", side: Side::Loose, label: "The Last Station", greet: &["dez_hello_1", "dez_hello_2"], nothing: "dez_nothing" },
    Person { id: "wynn", name: "Professor Wynn", at: Vec2::new(-3668.0, -3428.0), model: "characters/folk_doctor.glb", side: Side::Loose, label: "Professor Wynn", greet: &["wynn_hello_1", "wynn_hello_2"], nothing: "wynn_nothing" },
    Person { id: "tam", name: "Tam Brae", at: Vec2::new(3290.0, -3400.0), model: "characters/folk_wood.glb", side: Side::Loose, label: "Tam Brae", greet: &["tam_hello_1", "tam_hello_2"], nothing: "tam_nothing" },
    Person { id: "rowan", name: "Rowan Hask", at: Vec2::new(3732.0, 3828.0), model: "characters/folk_runner.glb", side: Side::Loose, label: "Rowan Hask", greet: &["rowan_hello_1", "rowan_hello_2"], nothing: "rowan_nothing" },
    Person { id: "posy", name: "Posy Grist", at: Vec2::new(-3710.0, 3500.0), model: "characters/folk_nurse.glb", side: Side::Loose, label: "Posy's bakery", greet: &["posy_hello_1", "posy_hello_2"], nothing: "posy_nothing" },
];

/// Name shown on subtitles and in the log.
pub fn name_of(who: &str) -> &'static str {
    if who == "kestrel" {
        return "Kestrel (radio)";
    }
    PEOPLE.iter().find(|p| p.id == who).map_or("", |p| p.name)
}

#[derive(Resource)]
pub struct Story {
    pub defs: Vec<TaskDef>,
    pub status: Vec<Status>,
    pub progress: Vec<Vec<u32>>,
    pub start_day: Vec<u32>,
    /// The task shown on the HUD.
    pub tracked: Option<usize>,
    /// The task being offered in the talk window.
    pub offer: Option<usize>,
    /// One you said "later" to: the next they've got comes first when you ask again.
    passed: Option<usize>,
    /// What you've just done towards any of them, for friends at the same one (coop.rs).
    pub done: Vec<(String, u8, u32)>,
    /// What tasks just done do for how sides think of you.
    thanks: Vec<(Side, f32)>,
    /// Seconds until the next self-starting task may start (so briefings don't talk over each other).
    wait: f32,
    /// How far on a save says you were with something that isn't here yet.
    said: HashMap<usize, Vec<u32>>,
    /// Bumped on every change, for the UI.
    pub rev: u32,
}

impl Story {
    pub(crate) fn new() -> Self {
        let mut defs = Vec::new();
        for src in TERRITORIES {
            match parse(src) {
                Ok(mut d) => defs.append(&mut d),
                Err(e) => error!("task file: {e}"),
            }
        }
        defs.extend((0..crate::jobs::SLOTS).map(crate::jobs::blank));
        let n = defs.len();
        let progress = defs.iter().map(|d| vec![0; d.objectives.len()]).collect();
        Story { defs, status: vec![Status::Locked; n], progress, start_day: vec![0; n], tracked: None, offer: None, passed: None, done: Vec::new(), thanks: Vec::new(), wait: 4.0, said: HashMap::new(), rev: 0 }
    }

    /// A job of the day in its place, with nothing done of it but what a save said there was.
    pub fn put(&mut self, i: usize, def: TaskDef) {
        let said = self.said.remove(&i).unwrap_or_default();
        self.progress[i] = (0..def.objectives.len()).map(|k| said.get(k).copied().unwrap_or(0)).collect();
        self.defs[i] = def;
        self.rev += 1;
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.defs.iter().position(|d| d.id == id)
    }

    pub fn save(&self) -> Vec<TaskSave> {
        self.defs
            .iter()
            .enumerate()
            .filter(|(i, _)| self.status[*i] != Status::Locked)
            .map(|(i, d)| TaskSave { id: d.id.clone(), status: self.status[i], progress: self.progress[i].clone(), start_day: self.start_day[i] })
            .collect()
    }

    pub fn load(&mut self, saved: &[TaskSave], tracked: Option<&str>) {
        for i in 0..self.defs.len() {
            self.status[i] = Status::Locked;
            self.progress[i].iter_mut().for_each(|p| *p = 0);
        }
        for s in saved {
            if let Some(i) = self.index(&s.id) {
                self.status[i] = s.status;
                self.start_day[i] = s.start_day;
                if self.defs[i].kind == Kind::Daily {
                    self.said.insert(i, s.progress.clone());
                }
                for (k, p) in s.progress.iter().enumerate().take(self.progress[i].len()) {
                    self.progress[i][k] = *p;
                }
            }
        }
        self.tracked = tracked.and_then(|t| self.index(t)).filter(|i| self.status[*i] == Status::Active);
        self.offer = None;
        self.rev += 1;
    }

    pub fn tracked_id(&self) -> Option<String> {
        self.tracked.map(|i| self.defs[i].id.clone())
    }

    /// Is objective `k` of task `i` met right now?
    pub fn met(&self, i: usize, k: usize, inv: &Inventory, day: u32) -> bool {
        let o = &self.defs[i].objectives[k];
        match o {
            Objective::Have { item, count } | Objective::Deliver { item, count } => carried(inv, *item) >= *count,
            Objective::Survive { nights } => day.saturating_sub(self.start_day[i]) >= *nights,
            Objective::Kit { gun, with } => kitted(inv, *gun, with).is_some(),
            _ => self.progress[i][k] >= o.target(),
        }
    }

    /// Progress to show: (have, need).
    pub fn count(&self, i: usize, k: usize, inv: &Inventory, day: u32) -> (u32, u32) {
        let o = &self.defs[i].objectives[k];
        let have = match o {
            Objective::Have { item, .. } | Objective::Deliver { item, .. } => carried(inv, *item),
            Objective::Survive { .. } => day.saturating_sub(self.start_day[i]),
            Objective::Kit { gun, with } => kitted(inv, *gun, with).is_some() as u32,
            _ => self.progress[i][k],
        };
        (have.min(o.target()), o.target())
    }

    /// Everything but talking to the contact is done.
    pub fn ready(&self, i: usize, inv: &Inventory, day: u32) -> bool {
        // (The places kept for the radio's jobs are empty until there are some.)
        self.status[i] == Status::Active && !self.defs[i].objectives.is_empty() && (0..self.defs[i].objectives.len()).all(|k| matches!(self.defs[i].objectives[k], Objective::Talk { .. }) || self.met(i, k, inv, day))
    }

    /// Whether a task you're on has you out to kill whoever's at `p`.
    pub fn after(&self, p: Vec2) -> bool {
        (0..self.defs.len()).filter(|i| self.status[*i] == Status::Active).any(|i| self.defs[i].objectives.iter().zip(&self.progress[i]).any(|(o, n)| matches!(o, Objective::Kill { near: Some(at), .. } if at.holds(p, 0.0)) && *n < o.target()))
    }

    /// Everything in the list before this goal is done. (Ground isn't held, or a thing found, until
    /// you've done what comes first.)
    pub fn earlier_done(&self, (i, k): (usize, usize), inv: &Inventory, day: u32) -> bool {
        (0..k).all(|j| self.met(i, j, inv, day))
    }

    /// `n` more toward a goal.
    pub fn advance(&mut self, (i, k): (usize, usize), n: u32, notify: &mut MessageWriter<Notify>) {
        let target = self.defs[i].objectives[k].target();
        let p = &mut self.progress[i][k];
        if *p < target {
            // (What you make, pick up or see through yourself is yours alone.)
            if self.done.len() < 64 && self.defs[i].kind != Kind::Daily && !matches!(self.defs[i].objectives[k], Objective::Hold { .. } | Objective::Craft { .. } | Objective::Gather { .. }) {
                self.done.push((self.defs[i].id.clone(), k as u8, n));
            }
            *p = p.saturating_add(n).min(target);
            if *p == target {
                notify.write(Notify(format!("Done: {}", self.defs[i].objectives[k].text(self.defs[i].contact()))));
            }
            self.rev += 1;
        }
    }

    /// A friend's done that much of something you're both at.
    pub fn helped(&mut self, id: &str, k: usize, n: u32, notify: &mut MessageWriter<Notify>) {
        let Some(i) = self.index(id).filter(|i| self.status[*i] == Status::Active && k < self.progress[*i].len()) else { return };
        self.advance((i, k), n, notify);
        self.done.pop_if(|d| d.0 == id && d.1 as usize == k);
    }

    /// Back to nothing done of it.
    pub fn set_back(&mut self, (i, k): (usize, usize)) {
        self.progress[i][k] = 0;
        self.rev += 1;
    }

    pub fn counts(&self, kind: Kind) -> (usize, usize) {
        let all = self.defs.iter().filter(|d| d.kind == kind).count();
        let done = self.defs.iter().enumerate().filter(|(i, d)| d.kind == kind && self.status[*i] == Status::Done).count();
        (done, all)
    }
}

/// How many of `id` the player has: in the grids, equipped, or worn.
pub fn carried(inv: &Inventory, id: ItemId) -> u32 {
    let worn = [&inv.rig, &inv.backpack].iter().filter(|w| w.as_ref().is_some_and(|(it, _)| it.id == id)).count() as u32;
    inv.count(id) + inv.slots.iter().flatten().filter(|i| i.id == id).map(|i| i.count as u32).sum::<u32>() + worn
}

/// A gun you're carrying with everything on it that's asked for.
fn kitted(inv: &Inventory, gun: ItemId, with: &[ItemId]) -> Option<u32> {
    let bags = [GridRef::Pockets, GridRef::Rig, GridRef::Backpack].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter().map(|p| &p.item));
    inv.slots.iter().flatten().chain(bags).find(|i| i.id == gun && with.iter().all(|p| i.mods.contains(p))).map(|i| i.uid)
}

/// This very one, out of your hands or your bags.
fn hand_over(inv: &mut Inventory, uid: u32) {
    for s in inv.slots.iter_mut() {
        if s.as_ref().is_some_and(|i| i.uid == uid) {
            *s = None;
        }
    }
    for r in [GridRef::Pockets, GridRef::Rig, GridRef::Backpack] {
        if let Some(g) = inv.grid_mut(r) {
            g.items.retain(|p| p.item.uid != uid);
        }
    }
    inv.dirty = true;
}

/// Selling, unlocking and training, which other parts of the game say you've done.
fn practised(mut deeds: MessageReader<crate::deeds::Deed>, mut story: ResMut<Story>, mut notify: MessageWriter<Notify>) {
    use crate::deeds::Deed;
    for d in deeds.read() {
        for i in 0..story.defs.len() {
            if story.status[i] != Status::Active {
                continue;
            }
            for k in 0..story.defs[i].objectives.len() {
                let add = match (&story.defs[i].objectives[k], d) {
                    (Objective::Sell { .. }, Deed::Sold(n)) => *n,
                    (Objective::Unlock { .. }, Deed::Unlocked) | (Objective::Train { .. }, Deed::Trained(..)) => 1,
                    _ => continue,
                };
                story.advance((i, k), add, &mut notify);
            }
        }
    }
}

/// Take `n` of `id`: from the grids first, then equipped slots, then worn gear (whose contents are
/// left at the player's feet).
pub fn take(inv: &mut Inventory, id: ItemId, n: u32, spill: &mut Vec<Item>) {
    let mut left = n - inv.take_emptied(id, n, spill);
    for s in inv.slots.iter_mut() {
        if left == 0 {
            break;
        }
        if s.as_ref().is_some_and(|i| i.id == id) {
            *s = None;
            left -= 1;
        }
    }
    for w in [&mut inv.rig, &mut inv.backpack] {
        if left > 0 && w.as_ref().is_some_and(|(it, _)| it.id == id) {
            if let Some((_, g)) = w.take() {
                spill.extend(g.items.into_iter().map(|p| p.item));
            }
            left -= 1;
        }
    }
    inv.dirty = true;
}

/// Give `n` of `id`, split into stacks; returns what didn't fit.
pub(crate) fn give(inv: &mut Inventory, id: ItemId, n: u32) -> Vec<Item> {
    let mut rest = Vec::new();
    if id.magazine().is_some() {
        for _ in 0..n {
            rest.extend(inv.add(Item::loaded(id, 0)));
        }
        return rest;
    }
    let stack = id.def().stack.max(1) as u32;
    let mut left = n;
    while left > 0 {
        let k = left.min(stack);
        rest.extend(inv.add(Item::new(id, k as u16)));
        left -= k;
    }
    rest
}

/// A piece the player built.
#[derive(Message, Clone, Copy)]
pub struct Built(pub Piece);

/// Something the player crafted.
#[derive(Message, Clone, Copy)]
pub struct Crafted(pub ItemId, pub u32);

/// Someone you've killed, and how.
#[derive(Message, Clone, Copy, Debug)]
pub struct Fell {
    pub who: Foe,
    pub with: Blow,
    pub dist: f32,
    pub head: bool,
    pub at: Vec3,
}

/// A container or a body you hadn't been into before.
#[derive(Message, Clone, Copy, Debug)]
pub struct Opened {
    pub at: Vec3,
    pub drop: bool,
    pub body: bool,
}

/// The player pressed the key on someone.
#[derive(Message, Clone, Copy)]
pub struct TalkTo(pub Entity);

/// On the talk target (a point at chest height).
#[derive(Component)]
pub struct Npc(pub usize);

/// On the person's model root.
#[derive(Component)]
#[require(Idler)]
struct NpcBody {
    rigged: bool,
}

#[derive(Resource)]
struct NpcAnims {
    graphs: Vec<(Handle<AnimationGraph>, AnimationNodeIndex)>,
}

pub struct StoryPlugin;

impl Plugin for StoryPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Story::new())
            .add_message::<Built>()
            .add_message::<Crafted>()
            .add_message::<Fell>()
            .add_message::<Opened>()
            .add_message::<TalkTo>()
            .add_systems(Startup, (spawn_people.in_set(crate::StartupSet::Late), dev_done))
            .add_systems(Update, (track, practised, company, talk, offer_keys, offer_ui, tracker_ui, markers).chain().run_if(started).run_if(crate::raid::offline))
            .add_systems(Update, (in_sight, string_up, rig_people).chain());
    }
}

/// `HOLDOUT_DEV_TASKS=id,id` marks those tasks done at start (for testing later tasks), or taken on
/// if there's a `+` in front.
fn dev_done(mut story: ResMut<Story>) {
    let ids = std::env::var("HOLDOUT_DEV_TASKS").unwrap_or_default();
    for id in ids.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(i) = id.strip_prefix('+').and_then(|id| story.index(id)) {
            story.status[i] = Status::Active;
            story.tracked = Some(i);
        } else if let Some(i) = story.index(id) {
            story.status[i] = Status::Done;
        }
    }
}

fn started(menu: Res<crate::menu::Menu>) -> bool {
    menu.started
}

fn spawn_people(mut commands: Commands, server: Res<AssetServer>, terrain: Res<Terrain>, assets: Res<WorldAssets>, mut meshes: ResMut<Assets<Mesh>>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    let mut anims = Vec::new();
    for (i, p) in PEOPLE.iter().enumerate() {
        let fire = Vec3::new(p.at.x, terrain.height(p.at.x, p.at.y), p.at.y);
        crate::world::spawn_campfire(&mut commands, &assets, fire, true);
        // Stand beside the fire, facing the way in from the shelter.
        let towards = (Vec2::new(0.0, 4.0) - p.at).normalize();
        let side = Vec2::new(-towards.y, towards.x);
        let stand = p.at + towards * 1.3 + side * 1.4;
        let pos = Vec3::new(stand.x, terrain.height(stand.x, stand.y), stand.y);
        let yaw = (-towards.x).atan2(-towards.y);
        let tent = p.at - towards * 4.2 - side * 1.5;
        crate::camp::spawn_tent(&mut commands, &assets, &mut meshes, &terrain, Vec3::new(tent.x, 0.0, tent.y), yaw + 0.3);
        let seat = p.at - side * 1.7;
        commands.spawn((
            Mesh3d(assets.trunk.clone()),
            MeshMaterial3d(assets.trunk_mat.clone()),
            Transform::from_xyz(seat.x, terrain.height(seat.x, seat.y) + 0.02, seat.y).with_rotation(Quat::from_rotation_y(yaw + std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.62, 1.25, 1.25)),
        ));
        let body = server.load(GltfAssetLabel::Scene(0).from_asset(p.model));
        commands
            .spawn((Name::new(p.name), NpcBody { rigged: false }, Looks { body, up: None }, crate::attire::Attire::new(crate::attire::of(p.id), p.model), Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default()))
            .with_children(|c| {
                c.spawn((Npc(i), Transform::from_xyz(0.0, 1.25, 0.0), Visibility::default(), Interactable { kind: Interact::Talk, label: format!("Talk to {}", p.name), radius: 0.9 }));
            });
        let idle = match p.id {
            "mara" => 1,
            "varley" => 3,
            _ => 0,
        };
        // (Only the first two have moves of their own: everybody shares a skeleton.)
        let from = match p.id {
            "mara" | "corwin" => p.model,
            _ if p.model.contains("folk_") && i % 2 == 0 => "characters/mara.glb",
            _ => "characters/soldier_05.glb",
        };
        let idle = if from.contains("soldier") { 3 } else if from.contains("mara") { 1 } else { idle };
        let clip = server.load(GltfAssetLabel::Animation(idle).from_asset(from));
        let (graph, node) = AnimationGraph::from_clip(clip);
        anims.push((graphs.add(graph), node));
    }
    commands.insert_resource(NpcAnims { graphs: anims });
}

/// What somebody looks like, and the model itself while you're near enough to see it.
#[derive(Component)]
struct Looks {
    body: Handle<WorldAsset>,
    up: Option<Entity>,
}

/// A face with nobody there to see it still has seventy bones to move every frame, and most of
/// these people are kilometres off.
fn in_sight(mut commands: Commands, player: Query<&Transform, With<Player>>, mut people: Query<(Entity, &mut Looks, &mut NpcBody, &Transform), Without<Player>>) {
    let Ok(me) = player.single().map(|t| t.translation.xz()) else { return };
    for (e, mut l, mut b, t) in &mut people {
        let d = t.translation.xz().distance(me);
        match l.up {
            None if d < 230.0 => {
                // The models face +Z.
                let m = commands.spawn((WorldAssetRoot(l.body.clone()), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI)), ChildOf(e))).id();
                l.up = Some(m);
            }
            Some(m) if d > 270.0 => {
                commands.entity(m).despawn();
                (l.up, b.rigged) = (None, false);
            }
            _ => {}
        }
    }
}

/// Somebody who stands about and moves to a clip out of another model's file.
#[derive(Component, Default)]
pub struct Idler;

/// Most of the townspeople's models have no moves of their own, so nothing in them is set up to be
/// moved, and left alone they'd stand with their arms out. Everybody shares a skeleton: this ties
/// its bones to a player by the same names the clips know them by. (The ones you can win over wear
/// these too, and nobody's seen until they're moving: ai.rs.)
fn string_up(mut commands: Commands, hips: Query<(Entity, &Name), (Added<Name>, Without<AnimationPlayer>)>, parents: Query<&ChildOf>, idlers: Query<(), Or<(With<Idler>, With<crate::ai::Scav>)>>, kids: Query<&Children>, names: Query<&Name>) {
    for (top, name) in hips.iter().filter(|(_, n)| n.as_str() == "Bip01") {
        if !parents.iter_ancestors(top).any(|e| idlers.contains(e)) {
            continue;
        }
        commands.entity(top).insert(AnimationPlayer::default());
        let mut todo = vec![(top, vec![name.clone()])];
        while let Some((e, path)) = todo.pop() {
            commands.entity(e).insert((AnimationTargetId::from_names(path.iter()), AnimatedBy(top)));
            for k in kids.get(e).into_iter().flatten() {
                if let Ok(n) = names.get(*k) {
                    todo.push((*k, path.iter().cloned().chain([n.clone()]).collect()));
                }
            }
        }
    }
}

/// Loop each person's idle once their model has loaded.
fn rig_people(
    mut commands: Commands,
    anims: Option<Res<NpcAnims>>,
    mut players: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    mut bodies: Query<(&mut NpcBody, &Children)>,
    npcs: Query<&Npc>,
) {
    let Some(anims) = anims else { return };
    for (pe, mut player) in &mut players {
        let Some(root) = parents.iter_ancestors(pe).find(|e| bodies.contains(*e)) else { continue };
        let Ok((mut body, children)) = bodies.get_mut(root) else { continue };
        let Some(who) = children.iter().find_map(|c| npcs.get(c).ok()).map(|n| n.0) else { continue };
        let (graph, node) = &anims.graphs[who];
        commands.entity(pe).insert(AnimationGraphHandle(graph.clone()));
        player.play(*node).repeat();
        body.rigged = true;
    }
}

/// Ground taken and people won over, and what everybody makes of the tasks you've done.
fn company(mut done: MessageReader<crate::deeds::Deed>, mut story: ResMut<Story>, mut ties: ResMut<Ties>, mut notify: MessageWriter<Notify>) {
    use crate::deeds::Deed;
    for d in done.read() {
        if !matches!(d, Deed::Claimed | Deed::Befriended) {
            continue;
        }
        for i in (0..story.defs.len()).filter(|i| story.status[*i] == Status::Active).collect::<Vec<_>>() {
            for k in 0..story.defs[i].objectives.len() {
                if matches!((&story.defs[i].objectives[k], d), (Objective::Take { .. }, Deed::Claimed) | (Objective::Befriend { .. }, Deed::Befriended)) {
                    story.advance((i, k), 1, &mut notify);
                }
            }
        }
    }
    if !story.thanks.is_empty() {
        for (s, by) in std::mem::take(&mut story.thanks) {
            notify.write_batch(ties.shift(s, by).map(Notify));
        }
    }
}

/// Objective progress, unlocking, self-starting tasks and self-completing ones.
#[allow(clippy::too_many_arguments)]
fn track(
    time: Res<Time>,
    mut story: ResMut<Story>,
    mut inv: ResMut<Inventory>,
    (clock, mode, level): (Res<DayClock>, Res<UiMode>, Res<crate::level::Level>),
    (player, boxes): (Query<&Transform, With<Player>>, Query<(&Interactable, &GlobalTransform, Option<&crate::locks::Locked>)>),
    (mut fell, mut opened): (MessageReader<Fell>, MessageReader<Opened>),
    (mut built, mut crafted): (MessageReader<Built>, MessageReader<Crafted>),
    (mut last, mut tries, mut was_dead): (Local<HashMap<ItemId, u32>>, Local<HashMap<(usize, usize), u32>>, Local<bool>),
    (mut say, mut deeds): (MessageWriter<Say>, MessageWriter<crate::deeds::Deed>),
    mut notify: MessageWriter<Notify>,
    speaking: Res<Speaking>,
    mut rng: ResMut<crate::WorldRng>,
    mut commands: Commands,
) {
    let Ok(ptr) = player.single() else { return };
    let pos = ptr.translation;
    let day = clock.day;
    let night = !(0.23..0.86).contains(&clock.t);
    let near = |n: &Option<Spot>, p: Vec3| n.as_ref().is_none_or(|s| s.holds(p.xz(), 0.0));
    // What happened this frame.
    let kills: Vec<Fell> = fell.read().copied().collect();
    if kills.iter().any(|k| k.who == Foe::Sexton) {
        notify.write(Notify("The Sexton is dead. The Row is quiet, for now.".into()));
    }
    let searched: Vec<Opened> = opened.read().copied().collect();
    let builds: Vec<Piece> = built.read().map(|b| b.0).collect();
    let crafts: Vec<(ItemId, u32)> = crafted.read().map(|c| (c.0, c.1)).collect();
    let mut gained: HashMap<ItemId, u32> = HashMap::new();
    let watched: HashSet<ItemId> = (0..story.defs.len())
        .filter(|i| story.status[*i] == Status::Active)
        .flat_map(|i| story.defs[i].objectives.iter().filter_map(|o| if let Objective::Gather { item, .. } = o { Some(*item) } else { None }))
        .collect();
    for id in &watched {
        let now = carried(&inv, *id);
        if let Some(was) = last.get(id) {
            if now > *was {
                gained.insert(*id, now - *was);
            }
        }
        last.insert(*id, now);
    }
    last.retain(|k, _| watched.contains(k));

    // Some have to be done in one life.
    let dead = *mode == UiMode::Dead;
    if dead && !*was_dead {
        for i in 0..story.defs.len() {
            if story.status[i] == Status::Active && story.defs[i].one_life && story.progress[i].iter().any(|p| *p > 0) {
                story.progress[i].iter_mut().for_each(|p| *p = 0);
                story.rev += 1;
                notify.write(Notify(format!("{}: back to the start", story.defs[i].title)));
            }
        }
    }
    *was_dead = dead;

    let mut changed = false;
    for i in 0..story.defs.len() {
        if story.status[i] != Status::Active {
            continue;
        }
        for k in 0..story.defs[i].objectives.len() {
            let add = match &story.defs[i].objectives[k] {
                Objective::Reach { at, .. } => at.holds(pos.xz(), 0.0) as u32,
                Objective::Kill { near: n, who, with, beyond, head, night: dark, .. } => {
                    let fits = |f: &&Fell| near(n, f.at) && who.is_none_or(|w| w.is(f.who)) && with.is_none_or(|w| w.is(f.with)) && f.dist >= *beyond && (f.head || !head) && (night || !dark);
                    kills.iter().filter(fits).count() as u32
                }
                Objective::Search { near: n, drop, .. } => searched.iter().filter(|o| near(n, o.at) && (o.drop || !drop)).count() as u32,
                Objective::Find { near: n, what, .. } if story.progress[i][k] == 0 && story.earlier_done((i, k), &inv, day) => {
                    // Likelier each time, and there by the fourth, or by the last if there are fewer.
                    let there = boxes.iter().filter(|(b, t, l)| b.kind == Interact::Loot && l.is_none_or(|l| l.unlocked) && n.holds(t.translation().xz(), 0.0)).count();
                    let found = searched.iter().filter(|o| !o.body && n.holds(o.at.xz(), 0.0)).any(|_| {
                        let t = tries.entry((i, k)).or_insert(0);
                        *t += 1;
                        rng.0.random::<f32>() < *t as f32 / there.clamp(1, 4) as f32
                    });
                    if found {
                        tries.remove(&(i, k));
                        notify.write(Notify(format!("In with the rest of it: {what}")));
                    }
                    found as u32
                }
                Objective::Build { piece, .. } => builds.iter().filter(|b| *b == piece).count() as u32,
                Objective::Craft { item, .. } => crafts.iter().filter(|c| c.0 == *item).map(|c| c.1).sum(),
                Objective::Gather { item, .. } => gained.get(item).copied().unwrap_or(0),
                _ => 0,
            };
            if add > 0 {
                let rev = story.rev;
                story.advance((i, k), add, &mut notify);
                changed |= story.rev != rev;
            }
        }
    }

    // Unlock what's now open.
    for i in 0..story.defs.len() {
        if story.status[i] == Status::Locked && !story.defs[i].objectives.is_empty() && level.level() >= story.defs[i].level && story.defs[i].requires.iter().all(|r| story.index(r).is_some_and(|j| story.status[j] == Status::Done)) {
            story.status[i] = Status::Available;
            changed = true;
        }
    }

    // Tasks without a person to hand in to finish by themselves.
    story.wait -= time.delta_secs();
    if story.wait <= 0.0 && speaking.left <= 0.0 {
        if let Some(i) = (0..story.defs.len()).find(|i| story.defs[*i].contact().is_none() && story.ready(*i, &inv, day)) {
            let mut spill = Vec::new();
            finish(&mut story, i, &mut inv, &mut spill, &mut say, &mut notify, &mut deeds);
            drop_spill(&mut commands, pos, spill, &mut notify);
            for id in watched {
                last.insert(id, carried(&inv, id));
            }
            story.wait = 3.0;
            changed = true;
        } else if let Some(i) = (0..story.defs.len()).find(|i| story.status[*i] == Status::Available && story.defs[*i].self_starting()) {
            start(&mut story, i, day);
            let who = story.defs[i].giver.clone();
            // (A day's job is read off a list: nobody makes a speech about it.)
            let job = story.defs[i].kind == Kind::Daily;
            if !job {
                say.write(Say::line(format!("task_{}_brief", story.defs[i].id), name_of(&who)));
            }
            let label = if story.defs[i].kind == Kind::Main { "New task" } else if job { "Off the radio" } else { "New side task" };
            notify.write(Notify(format!("{label}: {}  (J for the task log)", story.defs[i].title)));
            story.wait = if job { 1.5 } else { voice::line(&format!("task_{}_brief", story.defs[i].id)).map(|l| l.0).unwrap_or(4.0) + 2.0 };
            changed = true;
        }
    }
    if changed {
        story.rev += 1;
    }
}

fn start(story: &mut Story, i: usize, day: u32) {
    story.status[i] = Status::Active;
    story.start_day[i] = day;
    story.progress[i].iter_mut().for_each(|p| *p = 0);
    // Follow the newest main task, or this one if nothing is followed.
    if story.tracked.is_none() || story.defs[i].kind == Kind::Main {
        story.tracked = Some(i);
    }
}

/// Hand in task `i`: take deliveries, give rewards, play the closing line.
fn finish(story: &mut Story, i: usize, inv: &mut Inventory, spill: &mut Vec<Item>, say: &mut MessageWriter<Say>, notify: &mut MessageWriter<Notify>, deeds: &mut MessageWriter<crate::deeds::Deed>) {
    let def = story.defs[i].clone();
    for o in &def.objectives {
        if let Objective::Deliver { item, count } = o {
            take(inv, *item, *count, spill);
        }
        if let Objective::Kit { gun, with } = o
            && let Some(uid) = kitted(inv, *gun, with)
        {
            hand_over(inv, uid);
        }
    }
    let mut got = Vec::new();
    for (id, n) in &def.rewards {
        spill.extend(give(inv, *id, *n));
        got.push(if *n == 1 { id.def().name.to_string() } else { format!("{n} x {}", id.def().name) });
    }
    story.status[i] = Status::Done;
    let thanks = PEOPLE.iter().find(|p| p.id == def.giver).map(|p| (p.side, if def.kind == Kind::Main { 10.0 } else { 7.0 }));
    story.thanks.extend(thanks.into_iter().chain(def.against.iter().map(|s| (*s, -5.0))));
    deeds.write(crate::deeds::Deed::Task { main: def.kind == Kind::Main });
    if story.tracked == Some(i) {
        story.tracked = (0..story.defs.len()).filter(|j| story.status[*j] == Status::Active).min_by_key(|j| (story.defs[*j].kind != Kind::Main, *j));
    }
    let who = def.turn_in.clone().unwrap_or(def.giver.clone());
    if def.kind != Kind::Daily {
        if def.kind != Kind::Daily {
            say.write(Say::line(format!("task_{}_done", def.id), name_of(&who)));
        }
    }
    notify.write(Notify(format!("Task complete: {}", def.title)));
    if !got.is_empty() {
        notify.write(Notify(format!("Received: {}", got.join(", "))));
    }
}

pub(crate) fn drop_spill(commands: &mut Commands, at: Vec3, spill: Vec<Item>, notify: &mut MessageWriter<Notify>) {
    if spill.is_empty() {
        return;
    }
    notify.write(Notify("No room for everything: the rest is at your feet".into()));
    crate::drops::drop_at(commands, at + Vec3::Y * 0.1, spill);
}

/// Pressing E on someone: hand in what's done, else offer a new task, else a greeting.
#[allow(clippy::too_many_arguments)]
fn talk(
    mut msgs: MessageReader<TalkTo>,
    npcs: Query<&Npc>,
    mut story: ResMut<Story>,
    mut inv: ResMut<Inventory>,
    clock: Res<DayClock>,
    mut mode: ResMut<UiMode>,
    (mut say, mut deeds): (MessageWriter<Say>, MessageWriter<crate::deeds::Deed>),
    mut notify: MessageWriter<Notify>,
    player: Query<&Transform, With<Player>>,
    mut commands: Commands,
    mut deal: ResMut<crate::trade::Deal>,
) {
    for m in msgs.read() {
        let Ok(npc) = npcs.get(m.0) else { continue };
        let person = &PEOPLE[npc.0];
        let day = clock.day;
        // Talking counts for any task that asks for it.
        for i in 0..story.defs.len() {
            if story.status[i] == Status::Active && story.defs[i].contact() == Some(person.id) {
                for k in 0..story.defs[i].objectives.len() {
                    if matches!(story.defs[i].objectives[k], Objective::Talk { .. }) {
                        story.progress[i][k] = 1;
                    }
                }
            }
        }
        story.rev += 1;
        if let Some(i) = (0..story.defs.len()).find(|i| story.defs[*i].contact() == Some(person.id) && story.ready(*i, &inv, day)) {
            let mut spill = Vec::new();
            finish(&mut story, i, &mut inv, &mut spill, &mut say, &mut notify, &mut deeds);
            let at = player.single().map(|t| t.translation).unwrap_or_default();
            drop_spill(&mut commands, at, spill, &mut notify);
            continue;
        }
        let on_offer: Vec<usize> = (0..story.defs.len()).filter(|i| story.status[*i] == Status::Available && story.defs[*i].giver == person.id).collect();
        if let Some(i) = on_offer.iter().find(|i| story.passed.is_some_and(|p| **i > p)).or(on_offer.first()).copied() {
            story.offer = Some(i);
            *mode = UiMode::Talk;
            say.write(Say::line(format!("task_{}_brief", story.defs[i].id), person.name));
            continue;
        }
        let waiting = (0..story.defs.len()).any(|i| story.status[i] == Status::Active && story.defs[i].contact() == Some(person.id));
        let line = if waiting { person.greet[rand::rng().random_range(0..person.greet.len())] } else { person.nothing };
        say.write(Say::line(line, person.name));
        if waiting {
            if let Some(i) = (0..story.defs.len()).find(|i| story.status[*i] == Status::Active && story.defs[*i].contact() == Some(person.id)) {
                notify.write(Notify(format!("{}: still to do for \"{}\"", person.name, story.defs[i].title)));
            }
        }
        // Nothing new to talk about: down to business.
        deal.with(npc.0);
        *mode = UiMode::Trade;
    }
}

#[derive(Component)]
struct OfferRoot;
#[derive(Component, Clone, Copy)]
enum OfferBtn {
    Accept,
    Later,
    Trade,
}

fn offer_keys(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    btns: Query<(&Interaction, &OfferBtn), Changed<Interaction>>,
    mut story: ResMut<Story>,
    mut mode: ResMut<UiMode>,
    clock: Res<DayClock>,
    mut speaking: ResMut<Speaking>,
    mut commands: Commands,
    mut notify: MessageWriter<Notify>,
    mut armed: Local<Option<usize>>,
    mut deal: ResMut<crate::trade::Deal>,
) {
    let Some(i) = story.offer else {
        *armed = None;
        return;
    };
    if *mode != UiMode::Talk {
        story.offer = None;
        return;
    }
    // The E that opened the window mustn't also accept it.
    if *armed != Some(i) {
        if !binds.pressed(&keys, crate::settings::Action::Interact) {
            *armed = Some(i);
        }
        return;
    }
    let mut choice = None;
    if keys.just_pressed(KeyCode::Enter) || binds.just_pressed(&keys, crate::settings::Action::Interact) {
        choice = Some(OfferBtn::Accept);
    }
    if keys.just_pressed(KeyCode::Escape) {
        choice = Some(OfferBtn::Later);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        choice = Some(OfferBtn::Trade);
    }
    for (int, b) in &btns {
        if *int == Interaction::Pressed {
            choice = Some(*b);
        }
    }
    let Some(c) = choice else { return };
    if let OfferBtn::Accept = c {
        start(&mut story, i, clock.day);
        story.tracked = Some(i);
        notify.write(Notify(format!("Task accepted: {}", story.defs[i].title)));
    } else {
        story.passed = Some(i);
        voice::hush(&mut commands, &mut speaking);
    }
    let who = PEOPLE.iter().position(|p| p.id == story.defs[i].giver);
    story.offer = None;
    story.rev += 1;
    *mode = UiMode::Play;
    if let (OfferBtn::Trade, Some(who)) = (c, who) {
        deal.with(who);
        *mode = UiMode::Trade;
    }
}

/// The talk window: who, the briefing, objectives, rewards, accept or not.
fn offer_ui(mut commands: Commands, story: Res<Story>, binds: Res<crate::settings::Binds>, roots: Query<Entity, With<OfferRoot>>, mut shown: Local<Option<usize>>) {
    if *shown == story.offer {
        return;
    }
    *shown = story.offer;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(i) = story.offer else { return };
    let d = &story.defs[i];
    let person = name_of(&d.giver).to_uppercase();
    commands
        .spawn((
            OfferRoot,
            crate::menu::KeepShown,
            GlobalZIndex(30),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::End, padding: UiRect::bottom(px(90)), ..default() },
            BackgroundGradient::from(LinearGradient::to_top(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.75), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.0), 60.0)])),
        ))
        .with_children(|r| {
            r.spawn((Node { width: px(760), flex_direction: FlexDirection::Column, padding: UiRect::all(px(26)), row_gap: px(8), border: UiRect::left(px(3)), ..default() }, BorderColor::all(GOLD), BackgroundColor(Color::srgba(0.03, 0.035, 0.03, 0.9))))
                .with_children(|p| {
                    let tag = d.kind.tag();
                    p.spawn((Text::new(format!("{person}   /   {tag}")), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
                    p.spawn((Text::new(d.title.to_uppercase()), fonts::title(40.0), LetterSpacing::Px(2.0), TextColor(INK)));
                    p.spawn((Text::new(format!("\"{}\"", d.brief)), fonts::regular(18.0), TextColor(INK.with_alpha(0.9)), Node { margin: UiRect::vertical(px(6)), ..default() }));
                    for o in &d.objectives {
                        p.spawn((Text::new(format!("-  {}", o.text(d.contact()))), font(16.0), TextColor(INK)));
                    }
                    if d.one_life {
                        p.spawn((Text::new(ONE_LIFE), font(14.0), TextColor(GOLD)));
                    }
                    if !d.rewards.is_empty() {
                        let r: Vec<String> = d.rewards.iter().map(|(id, n)| if *n == 1 { id.def().name.to_string() } else { format!("{n} x {}", id.def().name) }).collect();
                        p.spawn((Text::new(format!("Reward:  {}", r.join(",  "))), font(15.0), TextColor(GOLD), Node { margin: UiRect::top(px(6)), ..default() }));
                    }
                    p.spawn(Node { column_gap: px(12), margin: UiRect::top(px(14)), ..default() }).with_children(|b| {
                        for (label, which) in [(format!("ACCEPT  ({})", binds.name(crate::settings::Action::Interact)), OfferBtn::Accept), ("TRADE  (T)".into(), OfferBtn::Trade), ("NOT NOW  (ESC)".into(), OfferBtn::Later)] {
                            b.spawn((
                                Interaction::default(),
                                bevy::ui::FocusPolicy::Block,
                                which,
                                Node { padding: UiRect::axes(px(18), px(8)), border: UiRect::all(px(1)), ..default() },
                                BorderColor::all(if matches!(which, OfferBtn::Accept) { GOLD } else { DIM }),
                                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)),
                            ))
                            .with_child((Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 20.0), LetterSpacing::Px(2.0), TextColor(INK)));
                        }
                    });
                });
        });
}

#[derive(Component)]
pub struct Tracker;

/// Where it sits with nothing over it.
pub const TRACKER_TOP: f32 = 292.0;

/// The followed task, under the mini map.
fn tracker_ui(mut commands: Commands, story: Res<Story>, inv: Res<Inventory>, clock: Res<DayClock>, mode: Res<UiMode>, roots: Query<Entity, With<Tracker>>, mut last: Local<(u32, String)>) {
    let mut key = String::new();
    if let Some(i) = story.tracked {
        let d = &story.defs[i];
        key.push_str(&d.id);
        for k in 0..d.objectives.len() {
            let (a, b) = story.count(i, k, &inv, clock.day);
            key.push_str(&format!("{a}/{b}"));
        }
        key.push_str(&format!("{}", story.ready(i, &inv, clock.day)));
    }
    key.push_str(&format!("{:?}", *mode == UiMode::Play || *mode == UiMode::Inventory));
    if last.0 == story.rev && last.1 == key {
        return;
    }
    *last = (story.rev, key);
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(i) = story.tracked else { return };
    if !(*mode == UiMode::Play || *mode == UiMode::Inventory) {
        return;
    }
    let d = &story.defs[i];
    let ready = story.ready(i, &inv, clock.day);
    commands
        .spawn((
            Tracker,
            crate::quiet::Comes::Task,
            Pickable::IGNORE,
            Node { position_type: PositionType::Absolute, right: px(20), top: px(TRACKER_TOP), width: px(300), flex_direction: FlexDirection::Column, row_gap: px(3), padding: UiRect::all(px(10)), ..default() },
            BackgroundGradient::from(LinearGradient::to_left(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.5), 0.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.0), 100.0)])),
        ))
        .with_children(|p| {
            let tag = d.kind.tag();
            p.spawn((Text::new(tag), fonts::with(&fonts::TITLE_MEDIUM, 13.0), LetterSpacing::Px(2.5), TextColor(GOLD)));
            p.spawn((Text::new(d.title.to_uppercase()), fonts::title(24.0), LetterSpacing::Px(1.0), TextColor(INK)));
            for (k, o) in d.objectives.iter().enumerate() {
                if matches!(o, Objective::Talk { .. }) && !ready {
                    continue;
                }
                let (a, b) = story.count(i, k, &inv, clock.day);
                let done = story.met(i, k, &inv, clock.day) && !matches!(o, Objective::Talk { .. });
                let tail = if b > 1 { format!("  {a}/{b}") } else { String::new() };
                p.spawn((Text::new(format!("{}  {}{tail}", if done { "+" } else { "-" }, o.text(d.contact()))), font(14.0), TextColor(if done { DONE } else { INK.with_alpha(0.92) })));
            }
            if ready {
                if let Some(c) = d.contact() {
                    if !d.objectives.iter().any(|o| matches!(o, Objective::Talk { .. })) {
                        p.spawn((Text::new(format!("-  Go back to {}", name_of(c))), font(14.0), TextColor(GOLD)));
                    }
                }
            }
        });
}

#[derive(Component)]
struct Marker(usize);

/// "!" over someone with a task for you, "?" over someone waiting for a hand-in.
fn markers(
    mut commands: Commands,
    story: Res<Story>,
    inv: Res<Inventory>,
    clock: Res<DayClock>,
    mode: Res<UiMode>,
    npcs: Query<(&Npc, &GlobalTransform)>,
    (cam, view, ui): (Query<(&Camera, &GlobalTransform), With<PlayerCamera>>, Res<crate::smooth::ViewScale>, Res<UiScale>),
    mut marks: Query<(&Marker, &mut Node, &mut Text, &mut TextColor, &mut Visibility)>,
    mut made: Local<bool>,
) {
    if !*made {
        *made = true;
        for i in 0..PEOPLE.len() {
            commands.spawn((Marker(i), Text::new(""), fonts::title(34.0), TextColor(GOLD), Node { position_type: PositionType::Absolute, ..default() }, Visibility::Hidden, Pickable::IGNORE));
        }
        return;
    }
    let Ok((camera, cgt)) = cam.single() else { return };
    for (m, mut node, mut text, mut color, mut vis) in &mut marks {
        let person = &PEOPLE[m.0];
        let hand_in = (0..story.defs.len()).any(|i| story.defs[i].contact() == Some(person.id) && story.ready(i, &inv, clock.day));
        let offer = (0..story.defs.len()).any(|i| story.status[i] == Status::Available && story.defs[i].giver == person.id);
        let sym = if hand_in { "?" } else if offer { "!" } else { "" };
        let at = npcs.iter().find(|(n, _)| n.0 == m.0).map(|(_, g)| g.translation() + Vec3::Y * 0.85);
        let screen = at.filter(|p| cgt.translation().distance(*p) < 60.0).and_then(|p| camera.world_to_viewport(cgt, p).ok()).map(|p| p / (view.0 * ui.0));
        let show = *mode == UiMode::Play && !sym.is_empty() && screen.is_some();
        vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(s) = screen {
            node.left = px(s.x - 6.0);
            node.top = px(s.y - 34.0);
        }
        if text.0 != sym {
            text.0 = sym.to_string();
        }
        color.0 = if hand_in { DONE } else { GOLD };
    }
}

#[cfg(test)]
mod tests {
    use crate::region::REGION;
    use super::*;

    /// Somewhere open and near a road for each of the four towns' people. `cargo test somewhere_to_stand -- --ignored --nocapture`
    #[test]
    #[ignore = "a look round, not a check"]
    fn somewhere_to_stand() {
        for p in PEOPLE.iter().skip(17) {
            let mut best: Vec<(f32, Vec2)> = Vec::new();
            for i in -40..=40 {
                for j in -40..=40 {
                    let q = p.at + Vec2::new(i as f32, j as f32) * 14.0;
                    let road = REGION.road_dist(q);
                    if REGION.free(q, 7.0) && (11.0..26.0).contains(&road) {
                        let near = REGION.places.iter().map(|x| x.frame.at.distance(q) - x.half.length()).fold(f32::MAX, f32::min);
                        best.push((near.abs() + q.distance(p.at) * 0.1, q));
                    }
                }
            }
            best.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{}: {:?}", p.id, &best[..best.len().min(4)]);
        }
    }

    #[test]
    fn people_stand_in_the_open() {
        for p in PEOPLE.iter().skip(17) {
            assert!(REGION.free(p.at, 4.0), "{} is stood in something", p.name);
            assert!(REGION.road_dist(p.at) < 60.0, "{} is nowhere near a road", p.name);
        }
    }

    #[test]
    fn task_files_parse_and_link() {
        let mut all = Vec::new();
        for src in TERRITORIES {
            all.extend(parse(src).expect("task file parses"));
        }
        assert!(all.len() >= 300, "{}", all.len());
        let ids: HashSet<&str> = all.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids.len(), all.len(), "task ids are unique");
        for d in &all {
            for r in &d.requires {
                assert!(ids.contains(r.as_str()), "{} needs unknown task {r}", d.id);
            }
            assert!(!d.objectives.is_empty(), "{} has objectives", d.id);
            for o in &d.objectives {
                if let Objective::Kit { gun, with } = o {
                    // Every part of it has somewhere to go on that gun, and a place of its own.
                    let slots = crate::guns::slots(*gun);
                    let mut used = HashSet::new();
                    for p in with {
                        let at = slots.iter().position(|s| s.takes.contains(p));
                        assert!(at.is_some_and(|k| used.insert(k)), "{}: {p:?} on {gun:?}", d.id);
                    }
                }
                assert!(o.spot().is_none_or(|s| s.round().is_some()), "{}: no such place as {:?}", d.id, o.spot());
            }
            assert!(["narrator", "kestrel"].contains(&d.giver.as_str()) || PEOPLE.iter().any(|p| p.id == d.giver), "{} giver", d.id);
            assert!(voice::exists(&format!("task_{}_brief", d.id)), "{} brief is voiced", d.id);
            assert!(voice::exists(&format!("task_{}_done", d.id)), "{} done is voiced", d.id);
            // Something has to be able to hand in Talk objectives.
            if d.objectives.iter().any(|o| matches!(o, Objective::Talk { .. })) {
                assert!(d.contact().is_some(), "{} has a Talk objective but nobody to talk to", d.id);
            }
        }
        // The first task starts by itself.
        assert!(all.iter().any(|d| d.requires.is_empty() && d.self_starting()));
    }
}
