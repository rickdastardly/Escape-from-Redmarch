//! Your body: seven parts that are wounded, bleed, break and are treated one by one, plus the
//! blood in it and the pain it's in. `Body` is the truth; `Vitals::health` is only its overall
//! condition for the bar, the save file and anything that just wants one number.
//!
//! What kills you is a ruined head or chest, or running out of blood. Everything else slows you
//! down: legs stop you sprinting, arms spoil your aim, the belly burns food and water.
//!
//! Medicine takes time and both hands. `Medic` holds the treatment under way; the F key picks
//! the most urgent wound you have something for. Hold it and you choose: a list of what's hurt, with
//! what you'd use on each, the wheel to go up and down it, and let go to start.
//!
//! An operation saves a limb but it's never quite what it was: it takes less until time, or a doctor,
//! puts it right.

use crate::{
    Notify, UiMode, WorldRng,
    items::{Inventory, Item, ItemId},
    player::{Player, Vitals},
    weapons::Hands,
};
use bevy::prelude::*;
use rand::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Part {
    Head,
    Chest,
    Belly,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Part {
    pub const ALL: [Part; 7] = [Part::Head, Part::Chest, Part::Belly, Part::LeftArm, Part::RightArm, Part::LeftLeg, Part::RightLeg];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Part::Head => "Head",
            Part::Chest => "Chest",
            Part::Belly => "Stomach",
            Part::LeftArm => "Left arm",
            Part::RightArm => "Right arm",
            Part::LeftLeg => "Left leg",
            Part::RightLeg => "Right leg",
        }
    }

    pub fn max(self) -> f32 {
        match self {
            Part::Head => 30.0,
            Part::Chest => 80.0,
            Part::Belly => 65.0,
            Part::LeftArm | Part::RightArm => 50.0,
            Part::LeftLeg | Part::RightLeg => 60.0,
        }
    }

    pub fn is_arm(self) -> bool {
        matches!(self, Part::LeftArm | Part::RightArm)
    }

    pub fn is_leg(self) -> bool {
        matches!(self, Part::LeftLeg | Part::RightLeg)
    }

    pub fn is_limb(self) -> bool {
        self.is_arm() || self.is_leg()
    }

    /// Losing it kills you.
    pub fn is_vital(self) -> bool {
        matches!(self, Part::Head | Part::Chest)
    }

    /// Which part a hit lands on, from where it struck: `up` is the height as a fraction of the
    /// target's height, `side` metres to the target's right of its centre line.
    pub fn at(up: f32, side: f32) -> Part {
        if up > 0.87 {
            Part::Head
        } else if up > 0.45 && side.abs() > 0.2 {
            if side > 0.0 { Part::RightArm } else { Part::LeftArm }
        } else if up > 0.64 {
            Part::Chest
        } else if up > 0.5 {
            Part::Belly
        } else if side > 0.0 {
            Part::RightLeg
        } else {
            Part::LeftLeg
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Bleed {
    #[default]
    None,
    Light,
    Heavy,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Wound {
    pub hp: f32,
    pub bleed: Bleed,
    pub broken: bool,
    /// The share of its best that an operation has cost it, for now.
    #[serde(default)]
    pub worn: f32,
}

#[derive(Resource, Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub parts: [Wound; 7],
    /// Percent of a full 5 litres.
    pub blood: f32,
    /// 0 to 100, fading with time.
    pub pain: f32,
    /// Seconds of painkiller left.
    pub relief: f32,
    /// Seconds of adrenaline left, then seconds of paying for it.
    pub rush: f32,
    pub crash: f32,
    /// Seconds of each injector left, or of paying for it (pens.rs).
    #[serde(default)]
    pub doses: [f32; crate::pens::N],
    /// What your skills do for it (set by skills.rs).
    #[serde(skip)]
    pub hardy: Hardy,
    #[serde(skip)]
    pub clot: f32,
}

/// How well a body copes: 1 for a beginner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hardy {
    pub bleed: f32,
    pub mend: f32,
    pub shaken: f32,
    pub appetite: f32,
    /// Small cuts close by themselves.
    pub cuts: bool,
    /// Adrenaline has no comedown.
    pub no_crash: bool,
}

impl Default for Hardy {
    fn default() -> Self {
        Self { bleed: 1.0, mend: 1.0, shaken: 1.0, appetite: 1.0, cuts: false, no_crash: false }
    }
}

impl Default for Body {
    fn default() -> Self {
        Self { parts: Part::ALL.map(|p| Wound { hp: p.max(), bleed: Bleed::None, broken: false, worn: 0.0 }), blood: 100.0, pain: 0.0, relief: 0.0, rush: 0.0, crash: 0.0, doses: [0.0; crate::pens::N], hardy: Hardy::default(), clot: 0.0 }
    }
}

impl Body {
    pub fn part(&self, p: Part) -> &Wound {
        &self.parts[p.idx()]
    }

    pub fn part_mut(&mut self, p: Part) -> &mut Wound {
        &mut self.parts[p.idx()]
    }

    /// The best a part can be just now.
    pub fn best(&self, p: Part) -> f32 {
        p.max() * (1.0 - self.part(p).worn)
    }

    /// 0 (ruined) to 1.
    pub fn frac(&self, p: Part) -> f32 {
        self.part(p).hp / p.max()
    }

    /// No use until it's been operated on.
    pub fn ruined(&self, p: Part) -> bool {
        self.part(p).hp <= 0.0
    }

    /// Up off the ground with a friend's help, and only just.
    pub fn brought_round(&mut self) {
        for p in Part::ALL {
            let w = &mut self.parts[p.idx()];
            w.hp = w.hp.max(p.max() * if p.is_vital() { 0.35 } else { 0.1 });
            w.bleed = default();
        }
        (self.blood, self.pain) = (self.blood.max(48.0), self.pain.max(55.0));
    }

    pub fn dead(&self) -> bool {
        self.blood <= 0.0 || Part::ALL.into_iter().any(|p| p.is_vital() && self.ruined(p))
    }

    /// One number for the whole body, 0 to 100, for the bar.
    pub fn overall(&self) -> f32 {
        if self.dead() {
            return 0.0;
        }
        let (hp, max) = Part::ALL.into_iter().fold((0.0, 0.0), |(h, m), p| (h + self.part(p).hp, m + p.max()));
        (hp / max * 100.0).max(1.0)
    }

    /// Set every part to the same share of its best (old saves only kept the one number).
    pub fn set_overall(&mut self, pct: f32) {
        for p in Part::ALL {
            self.part_mut(p).hp = p.max() * (pct / 100.0).clamp(0.05, 1.0);
        }
    }

    /// Whether pain is being felt: painkillers and adrenaline hide it.
    pub fn numb(&self) -> bool {
        self.relief > 0.0 || self.rush > 0.0
    }

    /// Damage to a part. What a ruined part can't absorb carries on into the rest of you.
    pub fn hurt(&mut self, p: Part, dmg: f32) {
        let w = self.part_mut(p);
        let taken = dmg.min(w.hp);
        w.hp -= taken;
        let over = dmg - taken;
        self.pain = (self.pain + dmg * 0.9).min(100.0);
        if over > 0.0 && !p.is_vital() {
            // Spread over what's left, by size: a shot into a ruined leg still counts.
            let rest: Vec<Part> = Part::ALL.into_iter().filter(|q| !self.ruined(*q)).collect();
            let total: f32 = rest.iter().map(|q| q.max()).sum();
            for q in rest {
                let w = self.part_mut(q);
                w.hp = (w.hp - over * 0.75 * q.max() / total).max(0.0);
            }
        }
    }

    /// A bullet or a blade that got through: damage, and perhaps bleeding or a broken bone.
    pub fn wound(&mut self, p: Part, dmg: f32, rng: &mut impl Rng) {
        self.hurt(p, dmg);
        let severity = (dmg / 30.0).clamp(0.2, 1.4);
        let r: f32 = rng.random();
        let bleed = if r < 0.16 * severity { Bleed::Heavy } else if r < 0.62 * severity { Bleed::Light } else { Bleed::None };
        let bone = p.is_limb() && rng.random::<f32>() < 0.2 * severity;
        let w = self.part_mut(p);
        w.bleed = w.bleed.max(bleed);
        w.broken |= bone;
    }

    /// Landing after a fall at `speed` m/s downwards. True if it did any harm.
    pub fn fall(&mut self, speed: f32) -> bool {
        let over = speed - 9.5;
        if over <= 0.0 {
            return false;
        }
        for p in [Part::LeftLeg, Part::RightLeg] {
            self.hurt(p, over * 9.0);
            if over > 3.0 {
                self.part_mut(p).broken = true;
            }
        }
        if over > 6.0 {
            self.hurt(Part::Chest, (over - 6.0) * 20.0);
        }
        true
    }

    pub fn bleeding(&self) -> Bleed {
        self.parts.iter().map(|w| w.bleed).max().unwrap_or_default()
    }

    /// Percent of your blood lost each second.
    pub fn blood_loss(&self) -> f32 {
        self.parts.iter().map(|w| match w.bleed {
            Bleed::None => 0.0,
            Bleed::Light => 0.16,
            Bleed::Heavy => 0.95,
        }).sum::<f32>() * self.hardy.bleed
    }

    /// Legs that won't take your weight. Painkillers get you moving on a broken one.
    pub fn limping(&self) -> bool {
        !self.numb() && [Part::LeftLeg, Part::RightLeg].into_iter().any(|p| self.ruined(p) || self.part(p).broken)
    }

    /// Movement speed multiplier.
    pub fn speed(&self) -> f32 {
        let legs = [Part::LeftLeg, Part::RightLeg].into_iter().filter(|p| self.ruined(*p) || self.part(*p).broken).count() as f32;
        let hurt = if self.numb() { 0.07 } else { 0.24 };
        (1.0 - legs * hurt) * if self.blood < 45.0 { 0.85 } else { 1.0 } * if self.dosed(ItemId::CourserPen) { 1.12 } else { 1.0 }
    }

    /// How unsteady your hands are: 1 is healthy, more is worse.
    pub fn shakes(&self) -> f32 {
        let arms = [Part::LeftArm, Part::RightArm].into_iter().map(|p| if self.ruined(p) { 1.0 } else if self.part(p).broken { 0.8 } else { (0.5 - self.frac(p)).max(0.0) }).sum::<f32>();
        let arms = arms * if self.numb() { 0.5 } else { 1.0 };
        let pain = if self.numb() { 0.0 } else { (self.pain - 25.0).max(0.0) / 75.0 };
        let faint = (70.0 - self.blood).max(0.0) / 70.0;
        let paying = [ItemId::OxPen, ItemId::HawkPen].into_iter().filter(|i| self.paying(*i)).count() as f32 * 0.5;
        (1.0 + arms + (pain * 0.9 + faint * 1.2 + paying + if self.crash > 0.0 { 0.4 } else { 0.0 }) * self.hardy.shaken) * if self.dosed(ItemId::HawkPen) { 0.45 } else { 1.0 }
    }

    /// How long reloads and other handwork take: 1 is healthy.
    pub fn clumsy(&self) -> f32 {
        1.0 + [Part::LeftArm, Part::RightArm].into_iter().map(|p| if self.ruined(p) { 0.45 } else if self.part(p).broken { 0.3 } else { 0.0 }).sum::<f32>()
    }

    /// How much stamina comes back each second, as a multiplier.
    pub fn wind(&self) -> f32 {
        let rush = if self.rush > 0.0 { 2.2 } else if self.crash > 0.0 { 0.55 } else { 1.0 };
        let pens = if self.dosed(ItemId::CourserPen) { 2.0 } else { 1.0 } * if self.paying(ItemId::ClotPen) { 0.6 } else { 1.0 };
        rush * pens * if self.blood < 70.0 { 0.45 + 0.55 * self.blood / 70.0 } else { 1.0 }
    }

    /// How much faster food and water go: a holed belly doubles it and more.
    pub fn appetite(&self) -> f32 {
        self.hardy.appetite * if self.ruined(Part::Belly) { 3.0 } else if self.frac(Part::Belly) < 0.4 { 1.6 } else { 1.0 }
    }

    /// Everything that happens on its own with time. `fed` is whether you've enough food and
    /// water to mend.
    pub fn tick(&mut self, dt: f32, fed: bool) {
        self.blood = (self.blood - self.blood_loss() * dt).max(0.0);
        let mut cut = false;
        for p in Part::ALL {
            let loss = match self.part(p).bleed {
                Bleed::None => 0.0,
                Bleed::Light => 0.12,
                Bleed::Heavy => 0.45,
            };
            // Bleeding wears a part down but never ruins it by itself: it's the blood that kills.
            let (bleed, cuts) = (self.hardy.bleed, self.hardy.cuts);
            let w = self.part_mut(p);
            if w.hp > 3.0 {
                w.hp = (w.hp - loss * bleed * dt).max(3.0);
            }
            cut |= cuts && w.bleed == Bleed::Light;
        }
        // Twenty seconds or so for a small cut to close by itself, for someone who heals that well.
        self.clot = if cut { self.clot + dt } else { 0.0 };
        if self.clot > 20.0 {
            self.clot = 0.0;
            if let Some(w) = self.parts.iter_mut().find(|w| w.bleed == Bleed::Light) {
                w.bleed = Bleed::None;
            }
        }
        if fed && self.bleeding() == Bleed::None {
            let mend = self.hardy.mend;
            self.blood = (self.blood + 0.09 * mend * dt).min(100.0);
            for p in Part::ALL {
                let best = self.best(p);
                let w = self.part_mut(p);
                if w.hp > 0.0 && !w.broken {
                    w.hp = (w.hp + 0.035 * mend * dt).min(best.max(w.hp));
                    w.worn = (w.worn - 0.00015 * mend * dt).max(0.0);
                }
            }
        }
        // Pain settles to what your injuries keep it at.
        let floor = self.parts.iter().map(|w| if w.broken { 45.0 } else if w.hp <= 0.0 { 55.0 } else { 0.0 }).fold(0.0, f32::max);
        self.pain = if self.pain > floor { (self.pain - 1.6 * dt).max(floor) } else { (self.pain + 6.0 * dt).min(floor) };
        self.relief = (self.relief - dt).max(0.0);
        if self.rush > 0.0 {
            self.rush = (self.rush - dt).max(0.0);
            if self.rush == 0.0 && !self.hardy.no_crash {
                self.crash = 45.0;
            }
        }
        self.crash = (self.crash - dt).max(0.0);
        self.wear_off(dt);
    }

    /// Every part that isn't ruined or broken, a little better.
    pub fn mend_all(&mut self, hp: f32) {
        for p in Part::ALL {
            let best = self.best(p);
            let w = self.part_mut(p);
            if w.hp > 0.0 && !w.broken {
                w.hp = (w.hp + hp).min(best.max(w.hp));
            }
        }
    }

    /// Starving or dehydrated: everything wears down slowly.
    pub fn waste(&mut self, amount: f32) {
        for p in Part::ALL {
            let w = self.part_mut(p);
            w.hp = (w.hp - amount * p.max() / 100.0).max(0.0);
        }
    }
}

/// How long a treatment takes, in seconds. None if the item isn't medicine.
pub fn use_time(id: ItemId) -> Option<f32> {
    Some(match id {
        ItemId::Bandage => 2.5,
        ItemId::Tourniquet => 3.0,
        ItemId::ClottingGauze => 4.0,
        ItemId::Medkit => 4.0,
        ItemId::Splint => 6.0,
        ItemId::Painkillers => 2.0,
        ItemId::SurgicalKit => 14.0,
        ItemId::SalineDrip => 8.0,
        ItemId::Adrenaline => 1.5,
        _ if crate::pens::which(id).is_some() => 1.5,
        // (Not medicine, but done the same way: kneeling over it with both hands.)
        ItemId::TripMine => 3.5,
        // Emptying a can into something, and spannering an engine back together.
        ItemId::FuelCan => 4.6,
        ItemId::Spanner => 5.2,
        ItemId::Water | ItemId::LakeWater | ItemId::PineTea => 2.8,
        ItemId::CannedStew | ItemId::HotStew => 3.6,
        ItemId::Crackers | ItemId::Chocolate | ItemId::Jerky => 2.6,
        ItemId::Lemonade | ItemId::AppleJuice | ItemId::EnergyDrink | ItemId::BrownAle | ItemId::Moonshine | ItemId::Cordial => 2.8,
        ItemId::OatBar | ItemId::Noodles => 2.6,
        ItemId::Sardines | ItemId::TomatoSoup | ItemId::Gherkins | ItemId::PeaTin | ItemId::JamJar | ItemId::SausageRing | ItemId::RyeLoaf | ItemId::FarmCheese => 3.4,
        ItemId::RationPack => 5.0,
        ItemId::Honey | ItemId::Peaches | ItemId::MilkTin => 3.4,
        ItemId::Potatoes | ItemId::Cabbage | ItemId::Beetroot => 3.0,
        _ => return None,
    })
}

/// Things that go down in one go, however badly hurt your arms are.
fn swallowed(id: ItemId) -> bool {
    matches!(id, ItemId::Painkillers | ItemId::TripMine | ItemId::FuelCan | ItemId::Spanner) || crate::inventory_ui::effects(id).is_some()
}

/// Whether `id` does anything for `p` right now.
pub fn helps(id: ItemId, body: &Body, p: Part) -> bool {
    let w = body.part(p);
    match id {
        ItemId::Bandage => w.bleed == Bleed::Light,
        ItemId::Tourniquet => w.bleed == Bleed::Heavy && p.is_limb(),
        ItemId::ClottingGauze => w.bleed != Bleed::None,
        ItemId::Medkit => w.bleed == Bleed::Light || (w.hp > 0.0 && w.hp < body.best(p) - 1.0 && w.bleed != Bleed::Heavy),
        ItemId::Splint => w.broken && w.hp > 0.0,
        ItemId::SurgicalKit => w.hp <= 0.0 && !p.is_vital(),
        _ => false,
    }
}

/// Where `id` is best used, if it's any use at all. None for whole-body medicine that isn't
/// needed, or a dressing with nothing to dress.
pub fn best_part(id: ItemId, body: &Body) -> Option<Option<Part>> {
    match id {
        ItemId::Painkillers => return (body.relief < 30.0).then_some(None),
        ItemId::SalineDrip => return (body.blood < 97.0).then_some(None),
        ItemId::Adrenaline => return (body.rush <= 0.0).then_some(None),
        ItemId::TripMine => return Some(None),
        _ if let Some(k) = crate::pens::which(id) => return (body.doses[k] <= 0.0).then_some(None),
        _ => {}
    }
    Part::ALL
        .into_iter()
        .filter(|p| helps(id, body, *p))
        .max_by(|a, b| urgency(body, *a).total_cmp(&urgency(body, *b)))
        .map(Some)
}

/// How badly a part needs seeing to.
fn urgency(body: &Body, p: Part) -> f32 {
    let w = body.part(p);
    let bleed = match w.bleed {
        Bleed::None => 0.0,
        Bleed::Light => 1.0,
        Bleed::Heavy => 5.0,
    };
    bleed + (1.0 - body.frac(p)) * if p.is_vital() { 3.0 } else { 1.0 }
}

/// Apply `id` to the body once it's been worked on for long enough. Returns the charge used.
pub fn treat(id: ItemId, body: &mut Body, p: Option<Part>, charge: u16) -> u16 {
    match (id, p) {
        (ItemId::Painkillers, _) => {
            body.relief = 240.0;
            1
        }
        (ItemId::SalineDrip, _) => {
            body.blood = (body.blood + 45.0).min(100.0);
            0
        }
        _ if let Some(k) = crate::pens::which(id) => {
            body.inject(k);
            0
        }
        (ItemId::Adrenaline, _) => {
            body.rush = 60.0;
            body.crash = 0.0;
            0
        }
        (ItemId::Medkit, Some(p)) => {
            let mut used = 0.0;
            let best = body.best(p);
            let w = body.part_mut(p);
            if w.bleed == Bleed::Light {
                w.bleed = Bleed::None;
                used += 10.0;
            }
            let heal = (best - w.hp).clamp(0.0, 45.0).min((charge as f32 - used).max(0.0));
            w.hp += heal;
            ((used + heal).ceil() as u16).clamp(1, charge)
        }
        (ItemId::SurgicalKit, Some(p)) => {
            let w = body.part_mut(p);
            w.worn = (w.worn + 0.25).min(0.55);
            w.hp = p.max() * 0.35;
            w.broken = false;
            w.bleed = Bleed::None;
            body.pain = (body.pain + 25.0).min(100.0);
            1
        }
        (ItemId::Splint, Some(p)) => {
            body.part_mut(p).broken = false;
            0
        }
        (_, Some(p)) => {
            body.part_mut(p).bleed = Bleed::None;
            0
        }
        _ => 0,
    }
}

/// The treatment under way.
#[derive(Resource, Default)]
pub struct Medic {
    pub job: Option<Job>,
    /// Set by the inventory: start this item (by uid) on this part when the inventory closes.
    pub request: Option<(u32, Option<Part>)>,
    /// A key for it is down.
    pub pick: Option<Pick>,
    /// Set by whatever's to be worked on (a truck, a generator): do it with this, which uses up
    /// the item with that uid. `Finished` says when it's done.
    pub work: Option<(ItemId, u32, Entity)>,
}

/// A job on something other than yourself has been seen through.
#[derive(Message, Clone, Copy)]
pub struct Finished {
    pub id: ItemId,
    pub on: Entity,
}

/// Choosing what to treat, while the key's held.
#[derive(Clone, Copy, Debug)]
pub struct Pick {
    /// Seconds it's been down.
    pub held: f32,
    /// Which line of the list you're on.
    pub line: usize,
    /// With this and nothing else: it's the number you've put it on.
    pub with: Option<ItemId>,
    pub key: crate::settings::Action,
}

/// Held longer than this, it's to choose.
const HOLD: f32 = 0.22;

impl Medic {
    /// Which line, while the list's up.
    pub fn choosing(&self) -> Option<Pick> {
        self.pick.filter(|p| p.held >= HOLD)
    }
}

/// Everything you could see to with what you've got, worst first: a part or the whole of you, and what with.
pub fn choices(body: &Body, inv: &Inventory) -> Vec<(ItemId, Option<Part>)> {
    let mut parts: Vec<Part> = Part::ALL.into_iter().filter(|p| body.part(*p).hp < body.best(*p) - 1.0 || body.part(*p).broken || body.part(*p).bleed != Bleed::None).collect();
    parts.sort_by(|a, b| urgency(body, *b).total_cmp(&urgency(body, *a)));
    let mut out: Vec<_> = parts.into_iter().filter_map(|p| remedy(body, inv, p).map(|id| (id, Some(p)))).collect();
    let whole = [(ItemId::SalineDrip, body.blood < 97.0), (ItemId::Painkillers, body.pain > 5.0 && body.relief < 30.0), (ItemId::Adrenaline, body.rush <= 0.0)];
    let pens = crate::pens::PENS.iter().enumerate().map(|(k, p)| (p.id, crate::pens::wants(body, k)));
    out.extend(whole.into_iter().chain(pens).filter(|(id, useful)| *useful && inv.count(*id) > 0).map(|(id, _)| (id, None)));
    out
}

/// The same with one kind of thing: everywhere it would do some good.
pub fn choices_with(with: Option<ItemId>, body: &Body, inv: &Inventory) -> Vec<(ItemId, Option<Part>)> {
    let Some(id) = with else { return choices(body, inv) };
    match best_part(id, body) {
        None => Vec::new(),
        Some(None) => vec![(id, None)],
        Some(_) => {
            let mut parts: Vec<Part> = Part::ALL.into_iter().filter(|p| helps(id, body, *p)).collect();
            parts.sort_by(|a, b| urgency(body, *b).total_cmp(&urgency(body, *a)));
            parts.into_iter().map(|p| (id, Some(p))).collect()
        }
    }
}

#[derive(Clone, Copy)]
pub struct Job {
    pub uid: u32,
    pub id: ItemId,
    pub part: Option<Part>,
    pub t: f32,
    pub total: f32,
    /// What it's being done to, if that isn't you, and where you stood when you began.
    pub on: Option<(Entity, Vec3)>,
}

impl Job {
    pub fn text(&self) -> String {
        let on = self.part.map(|p| p.label().to_lowercase()).unwrap_or_default();
        match self.id {
            ItemId::Bandage => format!("Bandaging {on}"),
            ItemId::Tourniquet => format!("Tightening tourniquet, {on}"),
            ItemId::ClottingGauze => format!("Packing wound, {on}"),
            ItemId::Medkit => format!("Treating {on}"),
            ItemId::Splint => format!("Splinting {on}"),
            ItemId::SurgicalKit => format!("Operating on {on}"),
            ItemId::Painkillers => "Taking painkillers".into(),
            ItemId::SalineDrip => "Running a saline drip".into(),
            ItemId::Adrenaline => "Injecting adrenaline".into(),
            _ if let Some(k) = crate::pens::which(self.id) => format!("Injecting {}", crate::pens::PENS[k].on.0.to_lowercase()),
            ItemId::Water | ItemId::LakeWater | ItemId::PineTea => "Drinking".into(),
            ItemId::CannedStew | ItemId::HotStew | ItemId::Crackers => "Eating".into(),
            ItemId::TripMine => "Setting a tripwire".into(),
            ItemId::FuelCan => "Emptying the jerrycan".into(),
            ItemId::Spanner => "Mending the engine".into(),
            _ => "Working".into(),
        }
    }
}

/// The most urgent thing you can do something about with what's in your bags.
pub fn triage(body: &Body, inv: &Inventory) -> Option<(ItemId, Option<Part>)> {
    use ItemId::*;
    let have = |id: ItemId| inv.count(id) > 0;
    // Worst first; for each, the item kept least in reserve first.
    let order: [&[ItemId]; 3] = [&[Tourniquet, ClottingGauze], &[Bandage], &[Splint, SurgicalKit]];
    for (step, ids) in order.iter().enumerate() {
        for &id in ids.iter() {
            if !have(id) {
                continue;
            }
            if let Some(p) = Part::ALL.into_iter().filter(|p| helps(id, body, *p) && (step > 0 || body.part(*p).bleed == Bleed::Heavy)).max_by(|a, b| urgency(body, *a).total_cmp(&urgency(body, *b))) {
                return Some((id, Some(p)));
            }
        }
    }
    if body.blood < 55.0 && have(SalineDrip) {
        return Some((SalineDrip, None));
    }
    if have(Medkit) {
        if let Some(p) = Part::ALL.into_iter().filter(|p| helps(Medkit, body, *p) && (body.frac(*p) < 0.85 || body.part(*p).bleed == Bleed::Light)).max_by(|a, b| urgency(body, *a).total_cmp(&urgency(body, *b))) {
            return Some((Medkit, Some(p)));
        }
    }
    if body.pain > 35.0 && !body.numb() && have(Painkillers) {
        return Some((Painkillers, None));
    }
    if body.blood < 85.0 && have(SalineDrip) {
        return Some((SalineDrip, None));
    }
    None
}

/// The best thing you're carrying for one part.
pub fn remedy(body: &Body, inv: &Inventory, p: Part) -> Option<ItemId> {
    use ItemId::*;
    let order: &[ItemId] = match body.part(p).bleed {
        Bleed::Heavy => &[Tourniquet, ClottingGauze],
        Bleed::Light => &[Bandage, Medkit, ClottingGauze],
        Bleed::None => &[SurgicalKit, Splint, Medkit],
    };
    // A bleed you can't stop still leaves the rest.
    order.iter().chain(&[SurgicalKit, Splint, Medkit]).copied().find(|id| inv.count(*id) > 0 && helps(*id, body, p))
}

/// What's wrong, in words, for when there's nothing to treat it with.
fn complaint(body: &Body) -> &'static str {
    if body.bleeding() == Bleed::Heavy {
        "Heavy bleeding: you need a tourniquet or clotting gauze"
    } else if body.bleeding() == Bleed::Light {
        "Bleeding: you need a bandage"
    } else if body.parts.iter().any(|w| w.broken) {
        "Broken bone: you need a splint"
    } else if body.parts.iter().any(|w| w.hp <= 0.0) {
        "A ruined limb needs a surgical kit"
    } else if body.overall() < 90.0 {
        "You need a medkit"
    } else {
        "Nothing needs treating"
    }
}

pub struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Body>().init_resource::<Medic>().add_message::<Finished>().add_systems(Update, medic);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn medic(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    (mouse, scroll): (Res<ButtonInput<MouseButton>>, Res<bevy::input::mouse::AccumulatedMouseScroll>),
    binds: Res<crate::settings::Binds>,
    mode: Res<UiMode>,
    mut medic: ResMut<Medic>,
    mut body: ResMut<Body>,
    mut inv: ResMut<Inventory>,
    (mut hands, mut vitals): (ResMut<Hands>, ResMut<Vitals>),
    players: Query<&Player>,
    (place, mut wires, mut finished): (Query<&GlobalTransform, With<Player>>, MessageWriter<crate::trips::Set>, MessageWriter<Finished>),
    (mut notify, mut sfx, mut deeds, mut told): (MessageWriter<Notify>, MessageWriter<crate::audio::Sfx>, MessageWriter<crate::deeds::Deed>, MessageWriter<crate::raid::Used>),
) {
    use crate::settings::Action;
    if *mode == UiMode::Dead {
        *medic = Medic::default();
        return;
    }
    if *mode != UiMode::Play {
        medic.pick = None;
        return;
    }
    let mut start = medic.request.take().and_then(|(uid, p)| inv.find(uid).map(|i| (i.id, uid, p)));
    if binds.just_pressed(&keys, Action::Treat) {
        if medic.job.take().is_some() {
            notify.write(Notify("Stopped".into()));
            return;
        }
        medic.pick = Some(Pick { held: 0.0, line: 0, with: None, key: Action::Treat });
    }
    if let Some(Pick { held, line, with, key }) = medic.pick {
        let all = choices_with(with, &body, &inv);
        let wrong = |body: &Body| with.map_or_else(|| complaint(body).to_string(), |id| format!("Nothing to use the {} on right now", id.def().name.to_lowercase()));
        let line = line.min(all.len().saturating_sub(1));
        if binds.pressed(&keys, key) {
            let step = if scroll.delta.y < 0.0 { 1 } else if scroll.delta.y > 0.0 { all.len().max(1) - 1 } else { 0 };
            medic.pick = Some(Pick { held: held + time.delta_secs(), line: (line + step) % all.len().max(1), with, key });
            if held < HOLD && held + time.delta_secs() >= HOLD && all.is_empty() {
                notify.write(Notify(wrong(&body)));
            }
        } else {
            medic.pick = None;
            // A tap sees to the worst of it.
            match if held >= HOLD { all.get(line).copied() } else if with.is_some() { all.first().copied() } else { triage(&body, &inv) } {
                Some((id, p)) => start = inv.first_of(id).map(|uid| (id, uid, p)),
                None if held < HOLD => {
                    notify.write(Notify(wrong(&body)));
                }
                None => {}
            }
        }
    }
    if let Some((id, uid, part)) = start {
        if let Some(t) = use_time(id) {
            let total = t * players.single().map_or(1.0, |p| p.knack.treat) * if swallowed(id) || id == ItemId::Adrenaline || crate::pens::which(id).is_some() { 1.0 } else { body.clumsy() };
            medic.job = Some(Job { uid, id, part, t: 0.0, total, on: None });
            hands.leave_off();
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: None });
        }
    }
    let me = place.single().map(|t| t.translation()).unwrap_or_default();
    if let Some((id, uid, on)) = medic.work.take()
        && medic.job.is_none_or(|j| j.on.is_none())
    {
        medic.job = Some(Job { uid, id, part: None, t: 0.0, total: use_time(id).unwrap_or(3.0), on: Some((on, me)) });
        hands.leave_off();
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: None });
    }
    let Some(mut job) = medic.job else { return };
    // Firing, reloading or breaking into a run drops what you're doing.
    let ran = players.single().is_ok_and(|p| p.sprinting);
    let left = job.on.is_some_and(|(_, from)| from.distance(me) > 0.9);
    if ran || left || mouse.just_pressed(MouseButton::Left) || binds.just_pressed(&keys, Action::Reload) || inv.find(job.uid).is_none() {
        medic.job = None;
        notify.write(Notify(if crate::inventory_ui::effects(job.id).is_some() { "Put away" } else if job.on.is_some() { "You leave it for now" } else { "Treatment interrupted" }.into()));
        return;
    }
    let was = job.t / job.total;
    job.t += time.delta_secs();
    medic.job = Some(job);
    for (at, kind) in crate::aid::sounds(job.id) {
        if (was..job.t / job.total).contains(at) {
            sfx.write(crate::audio::Sfx { kind: *kind, at: None });
        }
    }
    if job.t < job.total {
        return;
    }
    medic.job = None;
    if let Some((on, _)) = job.on {
        finished.write(Finished { id: job.id, on });
        return;
    }
    if job.id == ItemId::TripMine {
        if let (Ok(me), Ok(p)) = (place.single(), players.single()) {
            wires.write(crate::trips::Set { at: me.translation() + Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z * 1.3, yaw: p.yaw, yours: true });
            inv.use_up(job.uid);
        }
        return;
    }
    // Food and drink.
    let was = (vitals.energy, vitals.hydration);
    if let Some(msg) = crate::inventory_ui::consume(job.id, &mut vitals, &mut body) {
        if let Ok(p) = players.single() {
            // A good stomach gets more out of it.
            vitals.energy = (vitals.energy + (vitals.energy - was.0).max(0.0) * (p.knack.feed - 1.0)).min(100.0);
            vitals.hydration = (vitals.hydration + (vitals.hydration - was.1).max(0.0) * (p.knack.feed - 1.0)).min(100.0);
            if p.knack.top.hearty {
                body.mend_all(6.0);
            }
        }
        deeds.write(crate::deeds::Deed::Ate);
        told.write(crate::raid::Used { id: job.id, part: None });
        inv.use_up(job.uid);
        // The bottle's worth keeping: it can be filled at the lake.
        if matches!(job.id, ItemId::Water | ItemId::LakeWater | ItemId::PineTea) {
            let _ = inv.add(Item::new(ItemId::EmptyBottle, 1));
        }
        notify.write(Notify(msg));
        return;
    }
    // The wound may have changed while you worked: aim at what's worst now if it's gone.
    let part = match job.part {
        Some(p) if helps(job.id, &body, p) => Some(p),
        Some(_) => best_part(job.id, &body).flatten(),
        None => None,
    };
    if job.part.is_some() && part.is_none() {
        return;
    }
    let left = inv.find(job.uid).and_then(|i| i.charge_left());
    told.write(crate::raid::Used { id: job.id, part });
    let used = treat(job.id, &mut body, part, left.map_or(1, |(c, _)| c));
    match left {
        Some((c, _)) if c > used => {
            if let Some(it) = inv.find_mut(job.uid) {
                it.charge = c - used;
            }
        }
        _ => inv.use_up(job.uid),
    }
    inv.dirty = true;
    deeds.write(crate::deeds::Deed::Treated);
    let what = job.id.def().name;
    notify.write(Notify(match (job.id, part) {
        (ItemId::Painkillers, _) => "The pain dulls".into(),
        (ItemId::Adrenaline, _) => "Your heart hammers".into(),
        (id, _) if let Some(k) = crate::pens::which(id) => crate::pens::PENS[k].feels.into(),
        (ItemId::SalineDrip, _) => "You feel steadier".into(),
        (ItemId::Medkit, Some(p)) => match left {
            Some((c, _)) if c > used => format!("{}: treated ({} left in the medkit)", p.label(), c - used),
            _ => format!("{}: treated (medkit empty)", p.label()),
        },
        (_, Some(p)) => format!("{}: {} on", p.label(), what.to_lowercase()),
        _ => what.into(),
    }));
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// Time passing for the body, and the one-number copy of it in `Vitals`.
pub fn passing(dt: f32, body: &mut Body, v: &mut Vitals, sprinting: bool) {
    let thirst = if sprinting { 2.0 } else { 1.0 } * body.appetite();
    let (hungry, dry) = body.starved();
    v.energy = (v.energy - dt * 0.03 * thirst * hungry).max(0.0);
    v.hydration = (v.hydration - dt * 0.05 * thirst * dry).max(0.0);
    let starving = v.energy <= 0.0 || v.hydration <= 0.0;
    body.tick(dt, !starving && v.energy > 30.0 && v.hydration > 30.0 && v.hurt <= 0.0);
    if starving {
        body.waste(dt * 0.4);
    }
    v.health = body.overall();
}

/// A bullet from `ballistics`: hits you on `part` with this much left after any armour.
pub fn shot(body: &mut Body, part: Part, dmg: f32, through: bool, rng: &mut WorldRng) {
    if through {
        body.wound(part, dmg, &mut rng.0);
    } else {
        body.hurt(part, dmg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Item;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn hits_land_where_they_look() {
        assert_eq!(Part::at(0.95, 0.0), Part::Head);
        assert_eq!(Part::at(0.75, 0.05), Part::Chest);
        assert_eq!(Part::at(0.7, 0.28), Part::RightArm);
        assert_eq!(Part::at(0.55, 0.0), Part::Belly);
        assert_eq!(Part::at(0.2, -0.1), Part::LeftLeg);
    }

    #[test]
    fn limbs_dont_kill_but_the_chest_does() {
        let mut b = Body::default();
        b.hurt(Part::LeftLeg, 60.0);
        assert!(b.ruined(Part::LeftLeg) && !b.dead() && b.limping());
        assert!(b.speed() < 0.8);
        // More into the same leg spreads through the rest of you, at a discount.
        let chest = b.part(Part::Chest).hp;
        b.hurt(Part::LeftLeg, 40.0);
        assert!(b.part(Part::Chest).hp < chest && b.part(Part::Chest).hp > chest - 40.0);
        b.hurt(Part::Chest, 80.0);
        assert!(b.dead());
        assert_eq!(b.overall(), 0.0);
    }

    #[test]
    fn heavy_bleeding_kills_unless_stopped() {
        let mut b = Body::default();
        b.part_mut(Part::RightLeg).bleed = Bleed::Heavy;
        let mut secs = 0;
        while !b.dead() && secs < 1000 {
            b.tick(1.0, true);
            secs += 1;
        }
        assert!((60..180).contains(&secs), "{secs} s to bleed out");
        // A bandage won't hold it; a tourniquet will, but not on the belly.
        let mut b = Body::default();
        b.part_mut(Part::RightLeg).bleed = Bleed::Heavy;
        assert!(!helps(ItemId::Bandage, &b, Part::RightLeg));
        assert!(helps(ItemId::Tourniquet, &b, Part::RightLeg));
        b.part_mut(Part::Belly).bleed = Bleed::Heavy;
        assert!(!helps(ItemId::Tourniquet, &b, Part::Belly) && helps(ItemId::ClottingGauze, &b, Part::Belly));
        treat(ItemId::Tourniquet, &mut b, Some(Part::RightLeg), 1);
        assert_eq!(b.part(Part::RightLeg).bleed, Bleed::None);
    }

    #[test]
    fn a_light_bleed_gives_you_time() {
        let mut b = Body::default();
        b.part_mut(Part::LeftArm).bleed = Bleed::Light;
        for _ in 0..300 {
            b.tick(1.0, true);
        }
        assert!(!b.dead() && b.blood > 45.0, "five minutes: {}", b.blood);
    }

    #[test]
    fn medkits_run_out() {
        let mut b = Body::default();
        b.hurt(Part::Chest, 60.0);
        let mut kit = Item::new(ItemId::Medkit, 1);
        assert_eq!(kit.charge_left(), Some((120, 120)));
        let used = treat(ItemId::Medkit, &mut b, Some(Part::Chest), 120);
        assert_eq!(used, 45);
        kit.charge -= used;
        assert_eq!(kit.charge_left(), Some((75, 120)));
        let used = treat(ItemId::Medkit, &mut b, Some(Part::Chest), 75);
        assert_eq!(used, 15);
        assert_eq!(b.part(Part::Chest).hp, Part::Chest.max());
    }

    #[test]
    fn triage_sees_to_the_worst_first() {
        let mut inv = Inventory::starter();
        let mut b = Body::default();
        assert!(triage(&b, &inv).is_none());
        b.part_mut(Part::LeftArm).bleed = Bleed::Light;
        assert_eq!(triage(&b, &inv), Some((ItemId::Bandage, Some(Part::LeftArm))));
        b.part_mut(Part::RightLeg).bleed = Bleed::Heavy;
        assert_eq!(triage(&b, &inv), Some((ItemId::Tourniquet, Some(Part::RightLeg))));
        // Nothing for a heavy chest bleed in the starting kit; the light one still gets seen to.
        b.part_mut(Part::RightLeg).bleed = Bleed::None;
        b.part_mut(Part::Chest).bleed = Bleed::Heavy;
        assert_eq!(triage(&b, &inv), Some((ItemId::Bandage, Some(Part::LeftArm))));
        inv.add(Item::new(ItemId::ClottingGauze, 1));
        assert_eq!(triage(&b, &inv), Some((ItemId::ClottingGauze, Some(Part::Chest))));
    }

    #[test]
    fn surgery_brings_a_limb_back_and_painkillers_let_you_run() {
        let mut b = Body::default();
        b.hurt(Part::LeftLeg, 60.0);
        assert!(b.limping());
        treat(ItemId::Painkillers, &mut b, None, 4);
        assert!(!b.limping());
        assert!(helps(ItemId::SurgicalKit, &b, Part::LeftLeg) && !helps(ItemId::Medkit, &b, Part::LeftLeg));
        treat(ItemId::SurgicalKit, &mut b, Some(Part::LeftLeg), 3);
        assert!(!b.ruined(Part::LeftLeg) && helps(ItemId::Medkit, &b, Part::LeftLeg));
    }

    #[test]
    fn falls_hurt_legs() {
        let mut b = Body::default();
        assert!(!b.fall(7.0), "a jump is free");
        assert!(b.fall(11.0) && !b.part(Part::LeftLeg).broken);
        assert!(b.fall(14.0) && b.part(Part::LeftLeg).broken && !b.dead());
        let mut b = Body::default();
        b.fall(24.0);
        assert!(b.dead());
    }

    #[test]
    fn wounds_vary() {
        let mut rng = StdRng::seed_from_u64(3);
        let (mut heavy, mut light, mut broken) = (0, 0, 0);
        for _ in 0..400 {
            let mut b = Body::default();
            b.wound(Part::LeftLeg, 30.0, &mut rng);
            match b.part(Part::LeftLeg).bleed {
                Bleed::Heavy => heavy += 1,
                Bleed::Light => light += 1,
                Bleed::None => {}
            }
            broken += b.part(Part::LeftLeg).broken as i32;
        }
        assert!((30..110).contains(&heavy) && light > heavy && (40..130).contains(&broken), "{heavy} {light} {broken}");
    }

    #[test]
    fn an_operation_leaves_its_mark_and_the_list_is_worst_first() {
        let mut b = Body::default();
        let mut inv = Inventory::starter();
        assert!(choices(&b, &inv).iter().all(|c| c.1.is_none()));
        for id in [ItemId::SurgicalKit, ItemId::Medkit, ItemId::Tourniquet, ItemId::Bandage] {
            let _ = inv.add(Item::new(id, 1));
        }
        b.part_mut(Part::LeftArm).hp -= 10.0;
        b.part_mut(Part::RightLeg).bleed = Bleed::Heavy;
        let all = choices(&b, &inv);
        assert_eq!(all[0], (ItemId::Tourniquet, Some(Part::RightLeg)));
        assert!(all.contains(&(ItemId::Medkit, Some(Part::LeftArm))));
        // Held on its own number, it's only what that would do good to.
        assert_eq!(choices_with(Some(ItemId::Tourniquet), &b, &inv), [(ItemId::Tourniquet, Some(Part::RightLeg))]);
        assert!(choices_with(Some(ItemId::Splint), &b, &inv).is_empty());
        let p = Part::LeftLeg;
        b.part_mut(p).hp = 0.0;
        treat(ItemId::SurgicalKit, &mut b, Some(p), 1);
        assert!(b.part(p).hp > 0.0 && b.best(p) < p.max());
        b.mend_all(500.0);
        assert_eq!(b.part(p).hp, b.best(p));
        assert!(!helps(ItemId::Medkit, &b, p));
        b.parts[Part::RightLeg.idx()].bleed = Bleed::None;
        (0..4000).for_each(|_| b.tick(1.0, true));
        assert_eq!(b.part(p).hp, p.max(), "good as new in the end");
    }

    #[test]
    fn old_saves_and_the_bar() {
        let mut b = Body::default();
        assert_eq!(b.overall(), 100.0);
        b.set_overall(40.0);
        assert!((b.overall() - 40.0).abs() < 0.5 && !b.dead());
    }
}
