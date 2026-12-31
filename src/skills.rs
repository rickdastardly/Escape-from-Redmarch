//! Skills: things you get better at by doing them. There are no points to spend. Run a lot and
//! you tire more slowly; press enough rounds into magazines and your thumbs learn the way. Twenty-three
//! are about you; eight more are what you know of each gun.
//!
//! Every rank is worth a little, and the tenth something of its own. `learn` turns what you do
//! (deeds.rs) into practice; `apply` turns ranks into the numbers the rest of the game reads from
//! `Player::knack` (and `Inventory::back` for what you can carry). Skills are kept when you die.
//! Shown on the journal's Skills tab.

use crate::{
    UiMode,
    ai::Scav,
    audio::{Sfx, SfxKind},
    deeds::{Blow, Deed},
    drive::{Driving, Truck},
    factions::Ties,
    health::{Body, Hardy},
    items::{Inventory, ItemId, Rarity},
    player::Player,
    weapons::{HandKind, Hands},
};
use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Skill {
    Endurance,
    Strength,
    Vitality,
    Grit,
    Metabolism,
    Awareness,
    Felling,
    Marksmanship,
    Recoil,
    Handling,
    Magazines,
    Throwing,
    Melee,
    Armour,
    Leadership,
    Medicine,
    Stealth,
    Scavenging,
    GunCare,
    Building,
    Crafting,
    Bartering,
    Driving,
    Akm,
    Ak74m,
    Aks74u,
    Slr,
    Mr133,
    Vss,
    P38,
    Pm,
}

/// How many there are, guns and all.
pub const N: usize = 31;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Body,
    Combat,
    Fieldcraft,
    Guns,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Body, Group::Combat, Group::Fieldcraft, Group::Guns];

    pub fn name(self) -> &'static str {
        match self {
            Group::Body => "BODY",
            Group::Combat => "COMBAT",
            Group::Fieldcraft => "FIELDCRAFT",
            Group::Guns => "WEAPON MASTERY",
        }
    }
}

use Skill::{Akm, Ak74m, Aks74u, Armour, Awareness, Bartering, Building, Crafting, Driving as Wheel, Endurance, Felling, Grit, GunCare, Handling, Leadership, Magazines, Marksmanship, Medicine, Melee, Metabolism, Mr133, P38, Pm, Recoil, Scavenging, Slr, Stealth, Strength, Throwing, Vitality, Vss};

impl Skill {
    pub const ALL: [Skill; N] = [
        Endurance, Strength, Vitality, Grit, Metabolism, Awareness, Felling, Marksmanship, Recoil, Handling, Magazines, Throwing, Melee, Armour, Leadership, Medicine, Stealth, Scavenging, GunCare, Building, Crafting, Bartering, Wheel, Akm, Ak74m, Aks74u, Slr, Mr133, Vss, P38, Pm,
    ];

    pub fn group(self) -> Group {
        match self as usize {
            0..=6 => Group::Body,
            7..=14 => Group::Combat,
            15..=22 => Group::Fieldcraft,
            _ => Group::Guns,
        }
    }

    /// The gun a mastery is of.
    pub fn gun(self) -> Option<ItemId> {
        Some(match self {
            Akm => ItemId::Rifle,
            Ak74m => ItemId::Ak74m,
            Aks74u => ItemId::Aks74u,
            Slr => ItemId::Slr,
            Mr133 => ItemId::Mr133,
            Vss => ItemId::Vss,
            P38 => ItemId::Pistol,
            Pm => ItemId::Makarov,
            _ => return None,
        })
    }

    /// The mastery of a gun.
    pub fn of(gun: HandKind) -> Option<Skill> {
        // (Guns made of another's parts go by what you know of that one.)
        let gun = match gun.like() {
            HandKind::Rpk74 => HandKind::Ak74m,
            HandKind::Vityaz | HandKind::Mp5 | HandKind::Sterling => HandKind::Aks74u,
            HandKind::M4 | HandKind::L85 => HandKind::Ak74m,
            HandKind::No4 => HandKind::Vss,
            HandKind::M1911 => HandKind::Makarov,
            HandKind::Saiga12 => HandKind::Mr133,
            HandKind::Stechkin => HandKind::Makarov,
            k => k,
        };
        Skill::ALL.into_iter().find(|s| s.gun().is_some_and(|g| HandKind::from_item(g) == gun))
    }

    /// Its picture (assets/icons/skills), and its name in saved games: don't change these.
    pub fn key(self) -> &'static str {
        match self {
            Endurance => "endurance",
            Strength => "strength",
            Vitality => "vitality",
            Grit => "grit",
            Metabolism => "metabolism",
            Awareness => "awareness",
            Felling => "felling",
            Marksmanship => "marksmanship",
            Recoil => "recoil",
            Handling => "handling",
            Magazines => "magazines",
            Throwing => "throwing",
            Melee => "melee",
            Armour => "armour",
            Leadership => "leadership",
            Medicine => "medicine",
            Stealth => "stealth",
            Scavenging => "scavenging",
            GunCare => "guncare",
            Building => "building",
            Crafting => "crafting",
            Bartering => "bartering",
            Wheel => "driving",
            Akm => "m_rifle",
            Ak74m => "m_ak74m",
            Aks74u => "m_aks74u",
            Slr => "m_slr",
            Mr133 => "m_mr133",
            Vss => "m_vss",
            P38 => "m_pistol",
            Pm => "m_makarov",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Endurance => "Endurance",
            Strength => "Strength",
            Vitality => "Vitality",
            Grit => "Grit",
            Metabolism => "Metabolism",
            Awareness => "Awareness",
            Felling => "Axe and pick",
            Marksmanship => "Marksmanship",
            Recoil => "Recoil control",
            Handling => "Weapon handling",
            Magazines => "Magazine drills",
            Throwing => "Throwing",
            Melee => "Close combat",
            Armour => "Armour",
            Leadership => "Leadership",
            Medicine => "Field medicine",
            Stealth => "Quiet movement",
            Scavenging => "Scavenging",
            GunCare => "Weapon care",
            Building => "Building",
            Crafting => "Crafting",
            Bartering => "Bartering",
            Wheel => "Driving",
            gun => gun.gun().map_or("", |g| g.def().name),
        }
    }

    /// How you get better at it.
    pub fn how(self) -> &'static str {
        match self {
            Endurance => "Sprint",
            Strength => "Walk with a heavy pack, chop wood, break rocks",
            Vitality => "Get hurt and live, and mend",
            Grit => "Keep your head with rounds going past it",
            Metabolism => "Eat and drink before you need to",
            Awareness => "Spot scavs before they spot you, and find new places",
            Felling => "Chop trees down, break rocks and ore",
            Marksmanship => "Hit scavs, the further off the better",
            Recoil => "Fire your guns, in bursts most of all",
            Handling => "Reload, bring your sights up, clear jams",
            Magazines => "Press rounds into magazines, and change them",
            Throwing => "Throw grenades",
            Melee => "Hit scavs with a hatchet or a pickaxe",
            Armour => "Walk in armour, and let it do its job",
            Leadership => "Win people over, take ground and hold it, keep friends with you",
            Medicine => "Treat wounds",
            Stealth => "Move slowly, crouched or prone, near scavs most of all",
            Scavenging => "Search containers and bodies",
            GunCare => "Mend guns and fit parts at a workbench",
            Building => "Build, and mend what you've built",
            Crafting => "Craft things",
            Bartering => "Buy and sell",
            Wheel => "Drive. Rough ground teaches you more than road",
            _ => "Fire it, hit with it, reload it",
        }
    }

    /// What it gives you at rank `r`.
    pub fn gives(self, r: u32) -> String {
        let pc = |per: f32| format!("{:.0}%", per * r as f32 * 100.0);
        match self {
            Endurance => format!("Sprinting and climbing tire you {} less", pc(ENDURANCE)),
            Strength => format!("Carry {:.0} kg more before it slows you", STRENGTH * r as f32),
            Vitality => format!("Bleed {} slower and mend {} faster", pc(VITALITY), pc(VITALITY * 2.0)),
            Grit => format!("Pain and near misses shake you {} less", pc(GRIT)),
            Metabolism => format!("Hunger and thirst come on {} slower, food does {} more", pc(METABOLISM), pc(METABOLISM)),
            Awareness => format!("Hear footsteps {} louder", pc(AWARENESS)),
            Felling => format!("{} more wood, stone and ore from every blow", pc(FELLING)),
            Marksmanship => format!("Aim is {} steadier", pc(MARKSMANSHIP)),
            Recoil => format!("Guns kick {} less", pc(RECOIL)),
            Handling => format!("{:.0} more ergonomics with every gun, jams cleared {} quicker", HANDLING * r as f32, pc(JAMS)),
            Magazines => format!("Press rounds {} quicker, change magazines {} quicker", pc(PRESSING), pc(RELOADS)),
            Throwing => format!("Throw {} harder", pc(THROWING)),
            Melee => format!("Blows do {} more and tire your arms {} less", pc(MELEE), pc(MELEE)),
            Armour => format!("Armour wears {} slower", pc(ARMOUR)),
            Leadership => format!("Guards cost {} less, friends who go down are back {} sooner", pc(HIRING), pc(RALLY)),
            Medicine => format!("Treating wounds takes {} less time", pc(MEDICINE)),
            Stealth => format!("Your steps carry {} less far", pc(STEALTH)),
            Scavenging => format!("Searching is {} quicker", pc(SCAVENGING)),
            GunCare => format!("Guns wear and jam {} less", pc(GUNCARE)),
            Building => format!("{} chance a piece costs you nothing", pc(BUILDING)),
            Crafting => format!("{} chance of making one extra", pc(CRAFTING)),
            Bartering => format!("Prices {} better, both ways", pc(BARTERING)),
            Wheel => format!("Trucks burn {} less fuel and take {} less harm when you hit things", pc(THIRST), pc(KNOCKS)),
            _ => format!("Kicks {} less, {:.0} more ergonomics, reloads {} quicker", pc(M_KICK), M_ERGO * r as f32, pc(M_RELOAD)),
        }
    }

    /// What the tenth rank adds.
    pub fn top(self) -> &'static str {
        match self {
            Endurance => "Get your breath back a third faster",
            Strength => "What you wear and hold doesn't count towards your load",
            Vitality => "Small cuts close by themselves",
            Grit => "No crash when adrenaline wears off",
            Metabolism => "Food and drink mend you a little",
            Awareness => "Scavs too far off for the mini map show at its edge",
            Felling => "Trees and rocks give in half the blows",
            Marksmanship => "Hold your breath twice as long",
            Recoil => "Your sights come back down by themselves",
            Handling => "Your gun is up the moment you stop running",
            Magazines => "You always know how many rounds are left",
            Throwing => "Full strength without winding up",
            Melee => "A blow from behind puts anyone down",
            Armour => "No pain when your armour stops a round",
            Leadership => "A third friend can come with you",
            Medicine => "Walk at full pace while treating yourself",
            Stealth => "Crouched, your steps can't be heard at all",
            Scavenging => "Rare things turn up first",
            GunCare => "Mended guns are as good as new",
            Building => "Mending is free",
            Crafting => "The extra one, every other time",
            Bartering => "Another 5% on every price",
            Wheel => "One lot of parts puts an engine completely right",
            _ => "Never jams in your hands",
        }
    }

    /// What it's about: what the upgrades change, and when you'd notice.
    pub fn about(self) -> &'static str {
        match self {
            Endurance => "Sprinting, jumping and climbing all draw on the same breath. Every rank makes each of them cost less of it, so you run further before you slow and get to cover with something left.",
            Strength => "Past a certain weight you walk slower, tire faster and make more noise. Every rank moves that line further off, so you bring more home from each trip.",
            Vitality => "How your body copes with being hurt. Every rank slows bleeding, which buys you time to find a bandage, and closes the wounds you've treated sooner.",
            Grit => "Rounds going past and pain both shake your aim and narrow what you see. Every rank takes the edge off, so you can still shoot back when you're being shot at.",
            Metabolism => "Hunger and thirst never stop. Every rank slows both down and gets more out of each tin and bottle, so you carry less food and more of everything else.",
            Awareness => "What you hear is most of what keeps you alive. Every rank brings other people's footsteps up over the wind and rain, so you know which way to look before they do.",
            Felling => "Wood, stone and ore for everything you build. Every rank gets more out of the same tree or rock, from the first blow to the last.",
            Marksmanship => "Your sights drift while you aim, more when you're tired or hurt. Every rank steadies them, which matters more the further off you're shooting.",
            Recoil => "How far each shot throws your sights off. Every rank keeps the next round closer to the last, with any gun, and adds to what a gun's own mastery gives.",
            Handling => "Ergonomics decide how fast a gun comes up, how long you can hold it there and how it swings. Every rank adds to any gun's, and gets a jam out of it sooner.",
            Magazines => "Loose rounds are no use until they're in a magazine. Every rank presses them in faster and makes the change itself quicker, which is when most people get shot.",
            Throwing => "A grenade you can put through a window from across the road is worth three you can't. Every rank throws further from the same wind-up.",
            Melee => "Hatchet and pickaxe, for when it's quiet or you're out of rounds. Every rank hits harder and leaves your arms fresher for the next swing.",
            Armour => "Plates crack a little with every round they stop. Every rank wears them slower, so one carrier lasts more fights before it needs mending.",
            Leadership => "People follow somebody worth following. Every rank makes guards cheaper for the ground you hold, and gets friends who've been hurt back at your side sooner.",
            Medicine => "Bandages, splints, needles and surgery all take time you may not have. Every rank makes every one of them quicker.",
            Stealth => "Every step can be heard so far and no further. Every rank shortens that, on any ground, so you can get closer or get past.",
            Scavenging => "Going through a drawer or a dead man's pockets leaves you with your head down. Every rank gets you through them faster.",
            GunCare => "Every shot wears a gun, and a worn gun jams. Every rank slows the wear and makes jams rarer, so it stays good further from a workbench.",
            Building => "Walls, floors and doors cost what you've carried home. Every rank gives each piece a better chance of going up without using any of it.",
            Crafting => "Whatever you make, at a bench or by hand. Every rank gives a better chance of a second one out of the same materials.",
            Bartering => "Traders open high and buy low. Every rank narrows that at both ends, on top of whatever they think of you.",
            Wheel => "Fuel's scarce and trucks don't mend themselves. Every rank gets more road out of a tank and takes the sting out of trees, ditches and people.",
            _ => "What you know of this one gun, on top of recoil control and weapon handling. It only counts while it's in your hands.",
        }
    }
}

// What one rank is worth.
const ENDURANCE: f32 = 0.03;
const STRENGTH: f32 = 1.5;
const VITALITY: f32 = 0.04;
const GRIT: f32 = 0.05;
const METABOLISM: f32 = 0.03;
const AWARENESS: f32 = 0.06;
const FELLING: f32 = 0.05;
const HIRING: f32 = 0.04;
const RALLY: f32 = 0.05;
const THIRST: f32 = 0.03;
const KNOCKS: f32 = 0.05;
const MARKSMANSHIP: f32 = 0.03;
const RECOIL: f32 = 0.02;
const HANDLING: f32 = 1.2;
const JAMS: f32 = 0.04;
const PRESSING: f32 = 0.04;
const RELOADS: f32 = 0.02;
const THROWING: f32 = 0.03;
const MELEE: f32 = 0.04;
const ARMOUR: f32 = 0.04;
const MEDICINE: f32 = 0.04;
const STEALTH: f32 = 0.035;
const SCAVENGING: f32 = 0.05;
const GUNCARE: f32 = 0.05;
const BUILDING: f32 = 0.025;
const CRAFTING: f32 = 0.03;
const BARTERING: f32 = 0.01;
const M_KICK: f32 = 0.015;
const M_ERGO: f32 = 1.0;
const M_RELOAD: f32 = 0.02;

pub const TOP: u32 = 10;
/// Practice for rank `r` is this times r squared: the first comes quickly, the last is a career.
const STEP: f32 = 8.0;

/// Practice in each skill, in `Skill::ALL` order.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Skills(pub [f32; N]);

impl Default for Skills {
    fn default() -> Self {
        Self([0.0; N])
    }
}

impl Skills {
    pub fn rank(&self, s: Skill) -> u32 {
        ((self.0[s as usize] / STEP).sqrt() as u32).min(TOP)
    }

    pub fn topped(&self, s: Skill) -> bool {
        self.rank(s) >= TOP
    }

    /// How far to the next rank, 0 to 1 (1 at the top).
    pub fn progress(&self, s: Skill) -> f32 {
        let r = self.rank(s);
        if r >= TOP {
            return 1.0;
        }
        let (a, b) = (STEP * (r * r) as f32, STEP * ((r + 1) * (r + 1)) as f32);
        ((self.0[s as usize] - a) / (b - a)).clamp(0.0, 1.0)
    }

    /// Practice towards the next rank, and what it takes: (so far, wanted).
    pub fn towards(&self, s: Skill) -> (f32, f32) {
        let r = self.rank(s).min(TOP - 1);
        let from = STEP * (r * r) as f32;
        (self.0[s as usize] - from, STEP * ((r + 1) * (r + 1)) as f32 - from)
    }

    /// Add practice. True if that made a new rank.
    pub fn practise(&mut self, s: Skill, much: f32) -> bool {
        let before = self.rank(s);
        self.0[s as usize] = (self.0[s as usize] + much).min(STEP * (TOP * TOP) as f32);
        self.rank(s) > before
    }

    /// By name, for a saved game.
    pub fn to_save(&self) -> BTreeMap<String, f32> {
        Skill::ALL.into_iter().filter(|s| self.0[*s as usize] > 0.0).map(|s| (s.key().to_string(), self.0[s as usize])).collect()
    }

    /// Someone who's been at it a while, for looking at the screen.
    pub fn sample() -> Self {
        let some = [70.0, 33.0, 128.0, 19.0, 50.0, 8.0, 3.0, 800.0, 260.0, 0.0, 41.0, 96.0];
        Self(std::array::from_fn(|i| some[i * 5 % some.len()] * if i % 3 == 0 { 2.2 } else { 1.0 }))
    }

    pub fn from_save(m: &BTreeMap<String, f32>) -> Self {
        let mut s = Self::default();
        for k in Skill::ALL {
            s.0[k as usize] = m.get(k.key()).copied().unwrap_or(0.0).max(0.0);
        }
        s
    }

    /// The eight there were up to demo build 25, in the order those saves have them.
    pub fn from_eight(old: [f32; 8]) -> Self {
        let mut s = Self::default();
        for (k, v) in [Endurance, Strength, Marksmanship, Recoil, Handling, Medicine, Stealth, Scavenging].into_iter().zip(old) {
            s.0[k as usize] = v;
        }
        s
    }
}

/// What your skills are worth, with the gun in your hands. Multipliers are 1 for a beginner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knack {
    pub tire: f32,
    pub sway: f32,
    pub kick: f32,
    pub reload: f32,
    pub clear: f32,
    pub press: f32,
    pub treat: f32,
    pub noise: f32,
    pub search: f32,
    pub bleed: f32,
    pub mend: f32,
    pub shaken: f32,
    pub appetite: f32,
    pub feed: f32,
    pub hear: f32,
    /// How soon people notice you, and whether you've something over your ears (gear.rs).
    pub seen: f32,
    pub muffs: bool,
    pub throw: f32,
    pub blow: f32,
    pub swing: f32,
    pub plate: f32,
    pub wear: f32,
    /// Points on top of a gun's ergonomics.
    pub ergo: f32,
    /// Chances, and shares off a price.
    pub free_piece: f32,
    pub extra: f32,
    pub prices: f32,
    /// What comes off a tree or a rock, what a truck burns, and what a knock does to it.
    pub haul: f32,
    pub thirst: f32,
    pub knocks: f32,
    pub top: Tops,
}

/// What the tenth ranks give.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Tops {
    pub wind: bool,
    pub cuts: bool,
    pub no_crash: bool,
    pub hearty: bool,
    pub radar: bool,
    pub breath: bool,
    pub settle: bool,
    pub quick_up: bool,
    pub count: bool,
    pub throw: bool,
    pub backstab: bool,
    pub no_bruise: bool,
    pub walk: bool,
    pub rare_first: bool,
    pub silent: bool,
    pub as_new: bool,
    pub free_mending: bool,
    pub no_jams: bool,
    pub fell: bool,
    pub mechanic: bool,
}

impl Default for Knack {
    fn default() -> Self {
        Skills::default().knack(HandKind::Empty)
    }
}

impl Skills {
    pub fn knack(&self, held: HandKind) -> Knack {
        let r = |s: Skill| self.rank(s) as f32;
        let less = |s: Skill, per: f32| 1.0 - per * r(s);
        let more = |s: Skill, per: f32| 1.0 + per * r(s);
        let gun = Skill::of(held);
        let m = gun.map_or(0.0, r);
        let top = |s: Skill| self.topped(s);
        Knack {
            tire: less(Endurance, ENDURANCE),
            sway: less(Marksmanship, MARKSMANSHIP),
            kick: less(Recoil, RECOIL) * (1.0 - M_KICK * m),
            reload: less(Magazines, RELOADS) * (1.0 - M_RELOAD * m),
            clear: less(Handling, JAMS),
            press: less(Magazines, PRESSING),
            treat: less(Medicine, MEDICINE),
            noise: less(Stealth, STEALTH),
            search: less(Scavenging, SCAVENGING),
            bleed: less(Vitality, VITALITY),
            mend: more(Vitality, VITALITY * 2.0),
            shaken: less(Grit, GRIT),
            appetite: less(Metabolism, METABOLISM),
            feed: more(Metabolism, METABOLISM),
            hear: more(Awareness, AWARENESS),
            seen: 1.0,
            muffs: false,
            throw: more(Throwing, THROWING),
            blow: more(Melee, MELEE),
            swing: less(Melee, MELEE),
            plate: less(Armour, ARMOUR),
            wear: less(GunCare, GUNCARE),
            ergo: HANDLING * r(Handling) + M_ERGO * m,
            free_piece: BUILDING * r(Building),
            extra: if top(Crafting) { 0.5 } else { CRAFTING * r(Crafting) },
            prices: BARTERING * r(Bartering) + if top(Bartering) { 0.05 } else { 0.0 },
            haul: more(Felling, FELLING),
            thirst: less(Wheel, THIRST),
            knocks: less(Wheel, KNOCKS),
            top: Tops {
                wind: top(Endurance),
                cuts: top(Vitality),
                no_crash: top(Grit),
                hearty: top(Metabolism),
                radar: top(Awareness),
                breath: top(Marksmanship),
                settle: top(Recoil),
                quick_up: top(Handling),
                count: top(Magazines),
                throw: top(Throwing),
                backstab: top(Melee),
                no_bruise: top(Armour),
                walk: top(Medicine),
                rare_first: top(Scavenging),
                silent: top(Stealth),
                as_new: top(GunCare),
                free_mending: top(Building),
                fell: top(Felling),
                mechanic: top(Wheel),
                no_jams: gun.is_some_and(top),
            },
        }
    }
}

impl Knack {
    /// How well a body copes with it.
    pub fn hardy(&self) -> Hardy {
        Hardy { bleed: self.bleed, mend: self.mend, shaken: self.shaken, appetite: self.appetite, cuts: self.top.cuts, no_crash: self.top.no_crash }
    }
}

/// What a guard costs somebody with this rank of leadership, out of `full`, and how long a friend's
/// laid up for, out of `days`.
pub fn hiring(lead: u32, full: u32) -> u32 {
    (full as f32 * (1.0 - HIRING * lead as f32)).round() as u32
}

pub fn laid_up(lead: u32, days: f32) -> f32 {
    days * (1.0 - RALLY * lead as f32)
}

/// A skill has gone up, to this rank.
#[derive(Message, Clone, Copy, Debug)]
pub struct Learned(pub Skill, pub u32);

pub struct SkillsPlugin;

impl Plugin for SkillsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Skills>().add_message::<Learned>().add_systems(Update, (learn.run_if(crate::raid::offline), apply).chain());
    }
}

/// What a deed teaches: which skills, and how much.
pub fn lesson(d: &Deed) -> Vec<(Skill, f32)> {
    let gun = |g: HandKind, much: f32| Skill::of(g).map(|s| (s, much));
    match *d {
        Deed::Shot(g) => [Some((Recoil, 0.1)), gun(g, 0.06)].into_iter().flatten().collect(),
        Deed::Hit { with, dist, head } => {
            let much = 0.4 + dist / 40.0 + if head { 0.6 } else { 0.0 };
            [Some((Marksmanship, much)), gun(with, 0.35)].into_iter().flatten().collect()
        }
        Deed::Downed { with, .. } => match with {
            Blow::Gun(g) => gun(g, 1.6).into_iter().collect(),
            Blow::Blade => vec![(Melee, 3.0)],
            Blow::Blast => vec![(Throwing, 3.0)],
        },
        Deed::Struck => vec![(Melee, 1.2)],
        Deed::Reloaded(g) => [Some((Handling, 0.7)), Some((Magazines, 0.7)), gun(g, 0.25)].into_iter().flatten().collect(),
        Deed::Checked => vec![(Handling, 0.2)],
        Deed::Cleared => vec![(Handling, 2.0)],
        Deed::Pressed(_) => vec![(Magazines, 0.09)],
        Deed::Threw => vec![(Throwing, 1.6)],
        Deed::Stopped => vec![(Armour, 2.0), (Grit, 0.5)],
        Deed::Hurt(n) => vec![(Vitality, (n / 25.0).min(3.0)), (Grit, 0.4)],
        Deed::Treated => vec![(Medicine, 2.0), (Vitality, 0.4)],
        Deed::Ate => vec![(Metabolism, 1.5)],
        Deed::Found(r) => vec![(Scavenging, if r == Rarity::Rare { 3.0 } else { 0.5 })],
        Deed::Searched { .. } => vec![(Scavenging, 0.3)],
        Deed::Unlocked => vec![(Scavenging, 1.5)],
        Deed::Built(_) => vec![(Building, 0.7)],
        Deed::Claimed => vec![(Leadership, 6.0)],
        Deed::Held | Deed::Befriended => vec![(Leadership, 5.0)],
        Deed::Mended => vec![(Building, 1.0)],
        Deed::Trained(what, good) => crate::gym::lesson(what, good),
        Deed::Crafted(..) => vec![(Crafting, 1.0)],
        Deed::Repaired => vec![(GunCare, 3.5)],
        Deed::Fitted => vec![(GunCare, 0.8)],
        Deed::Traded(n) | Deed::Sold(n) => vec![(Bartering, (n as f32 / 90.0).clamp(0.15, 2.0))],
        Deed::Discovered(_) => vec![(Awareness, 3.0)],
        Deed::Task { .. } | Deed::Lived | Deed::HeldOff => vec![],
    }
}

#[allow(clippy::too_many_arguments)]
fn learn(
    time: Res<Time>,
    mode: Res<UiMode>,
    mut skills: ResMut<Skills>,
    (inv, hands, body, ties): (Res<Inventory>, Res<Hands>, Res<Body>, Res<Ties>),
    (driving, trucks, mut chopped): (Option<Res<Driving>>, Query<&Truck>, MessageReader<crate::felling::Blow>),
    players: Query<(&Player, &Transform)>,
    scavs: Query<(&Scav, &Transform)>,
    mut deeds: MessageReader<Deed>,
    (mut raised, mut swung): (Local<bool>, Local<bool>),
    mut out: MessageWriter<Learned>,
    mut sfx: MessageWriter<Sfx>,
) {
    if matches!(*mode, UiMode::Menu | UiMode::Dead) {
        deeds.clear();
        chopped.clear();
        return;
    }
    let Ok((p, at)) = players.single() else { return };
    let dt = time.delta_secs();
    let mut got = [0.0f32; N];
    let mut add = |s: Skill, much: f32| got[s as usize] += much;
    for d in deeds.read() {
        lesson(d).into_iter().for_each(|(s, much)| add(s, much));
    }
    for b in chopped.read().filter(|b| !b.theirs) {
        add(Felling, if b.left <= 0.0 { 2.0 } else { 0.35 });
    }
    if *mode == UiMode::Play {
        // At the wheel, by the metre, and more of it where there's no road under you.
        if let Some(t) = driving.filter(|d| !d.ride).and_then(|d| d.truck).and_then(|e| trucks.get(e).ok()) {
            let rough = 1.0 + (t.go.slip * 0.25).min(1.0);
            add(Skill::Driving, t.go.vel.length() * dt / 220.0 * rough);
        }
        let with = ties.folk.values().filter(|b| b.along && b.waits.is_none()).count();
        add(Leadership, dt * 0.012 * with as f32);
        let nearest = scavs.iter().filter(|(s, _)| !s.dead).map(|(s, t)| (t.translation.distance(at.translation), s.sees || s.awareness > 0.6)).min_by(|a, b| a.0.total_cmp(&b.0));
        // On your feet.
        if p.grounded && p.moving > 0.3 {
            let metres = p.moving * dt;
            if p.sprinting {
                add(Endurance, metres / 30.0);
            }
            let kg = inv.load().kg;
            if kg > 18.0 {
                add(Strength, metres / 40.0 * (kg / 30.0).min(2.0));
            }
            if inv.rig.as_ref().is_some_and(|(r, _)| r.id.armour().is_some()) {
                add(Armour, metres / 160.0);
            }
            if p.noise > 0.0 && p.noise < 8.0 {
                add(Stealth, metres / if nearest.is_some_and(|n| n.0 < 45.0) { 5.0 } else { 20.0 });
            }
        }
        // Someone's near and doesn't know it.
        if nearest.is_some_and(|(d, knows)| d < 55.0 && !knows) {
            add(Awareness, dt * 0.05);
        }
        if p.pinned > 0.15 {
            add(Grit, dt * 0.25);
        }
        if body.bleeding() == crate::health::Bleed::None && body.overall() < 95.0 {
            add(Vitality, dt * 0.006);
        }
    }
    // Sights up, and each swing of a tool.
    let up = hands.ads > 0.9 && hands.kind.is_gun();
    if up && !std::mem::replace(&mut *raised, up) {
        add(Handling, 0.12);
        if let Some(s) = Skill::of(hands.kind) {
            add(s, 0.03);
        }
    }
    *raised = up;
    let swinging = hands.swing.is_some();
    if swinging && !*swung {
        add(Strength, 0.12);
    }
    *swung = swinging;
    for (s, much) in Skill::ALL.into_iter().zip(got) {
        if much > 0.0 && skills.practise(s, much) {
            out.write(Learned(s, skills.rank(s)));
            sfx.write(Sfx { kind: SfxKind::Skill, at: None });
        }
    }
}

fn apply(skills: Res<Skills>, mut ties: ResMut<Ties>, hands: Res<Hands>, mut players: Query<&mut Player>, mut inv: ResMut<Inventory>, mut body: ResMut<Body>, mut last: Local<Option<Knack>>) {
    // The inventory is only touched when something changed, so it doesn't redraw every frame.
    let worn = || inv.slots.iter().flatten().map(|i| i.weight()).sum::<f32>() + inv.rig.as_ref().map_or(0.0, |(r, _)| r.id.weight()) + inv.backpack.as_ref().map_or(0.0, |(b, _)| b.id.weight());
    let back = STRENGTH * skills.rank(Strength) as f32 + if skills.topped(Strength) { worn() } else { 0.0 } + body.lifts();
    if (inv.back - back).abs() > 0.01 {
        inv.back = back;
    }
    let lead = skills.rank(Leadership);
    if ties.lead != lead {
        ties.lead = lead;
    }
    let mut k = skills.knack(hands.kind);
    crate::gear::helps(&inv, &mut k);
    let hardy = k.hardy();
    if body.hardy != hardy {
        body.hardy = hardy;
    }
    if *last != Some(k) || players.iter().any(|p| p.knack != k) {
        for mut p in &mut players {
            p.knack = k;
        }
        *last = Some(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_come_quickly_then_slowly_and_stop_at_the_top() {
        let mut s = Skills::default();
        assert_eq!(s.rank(Medicine), 0);
        assert!(s.practise(Medicine, 8.0), "the first rank takes a few treatments");
        assert!(!s.practise(Medicine, 1.0));
        assert!(s.progress(Medicine) > 0.0 && s.progress(Medicine) < 0.1);
        s.practise(Medicine, 1e6);
        assert_eq!(s.rank(Medicine), TOP);
        assert_eq!(s.progress(Medicine), 1.0);
        assert_eq!(s.rank(Strength), 0, "practice in one is not practice in another");
    }

    #[test]
    fn a_master_is_better_but_not_superhuman() {
        let mut s = Skills::default();
        for g in [HandKind::Rifle, HandKind::Empty] {
            let k = s.knack(g);
            assert!([k.tire, k.sway, k.kick, k.reload, k.press, k.bleed, k.mend, k.hear, k.blow, k.wear].iter().all(|v| *v == 1.0));
            assert_eq!((k.ergo, k.prices, k.top), (0.0, 0.0, Tops::default()));
        }
        for k in Skill::ALL {
            s.practise(k, 1e6);
        }
        let k = s.knack(HandKind::Rifle);
        for v in [k.tire, k.sway, k.kick, k.reload, k.clear, k.press, k.treat, k.noise, k.search, k.bleed, k.shaken, k.appetite, k.swing, k.plate, k.wear] {
            assert!((0.45..0.85).contains(&v), "{v}");
        }
        for v in [k.mend, k.feed, k.hear, k.throw, k.blow] {
            assert!((1.25..1.9).contains(&v), "{v}");
        }
        assert!(k.ergo < 25.0 && k.prices < 0.2 && k.top.no_jams);
        // What you know of one gun is no help with another.
        let mut one = Skills::default();
        one.practise(Akm, 1e6);
        assert!(one.knack(HandKind::Rifle).kick < 0.9 && one.knack(HandKind::Ak74m).kick == 1.0);
    }

    #[test]
    fn every_skill_has_its_words_its_picture_and_a_way_to_learn_it() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons/skills");
        let mut keys: Vec<_> = Skill::ALL.iter().map(|s| s.key()).collect();
        keys.dedup();
        assert_eq!(keys.len(), N);
        for (i, s) in Skill::ALL.into_iter().enumerate() {
            assert_eq!(s as usize, i, "{s:?} is out of order");
            assert!(dir.join(format!("{}.png", s.key())).exists(), "{s:?} has no picture");
            assert!(!s.name().is_empty() && !s.how().is_empty() && s.about().len() > 80 && !s.top().is_empty() && !s.gives(3).is_empty());
        }
        for g in crate::items::GUNS {
            assert!(Skill::of(HandKind::from_item(g)).is_some(), "no mastery of {g:?}");
        }
        assert_eq!(Skill::of(HandKind::Hatchet), None);
    }

    #[test]
    fn saves_keep_them_by_name_and_old_ones_still_load() {
        let mut s = Skills::default();
        s.practise(Magazines, 40.0);
        s.practise(Akm, 12.0);
        assert_eq!(Skills::from_save(&s.to_save()), s);
        let old = Skills::from_eight([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        assert_eq!((old.0[Endurance as usize], old.0[Marksmanship as usize], old.0[Scavenging as usize], old.0[Magazines as usize]), (1.0, 3.0, 8.0, 0.0));
    }
}
