//! Work off the radio. Every morning Kestrel reads out three jobs, one easy, one not and one worth
//! dying over, and there's a big one that runs for a week. They're near where you are, nobody has
//! to be talked to, and what isn't done when the next lot's read out is somebody else's.
//!
//! They sit in the task list with everything else (story.rs), in places of their own at the end of
//! it. What each one is comes from a number, so the save only has to keep that.

use crate::{
    Notify,
    items::ItemId,
    ledger::Ledger,
    level::Level,
    player::Player,
    region::{PlaceKind, REGION},
    sky::DayClock,
    story::{Kind, Objective as O, Spot, Status, Story, TaskDef, Tool, Who},
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use serde::{Deserialize, Serialize};

/// Three a day, and the week's.
pub const SLOTS: usize = 4;
const WEEK: u32 = 7;
/// Nobody asks a beginner.
const FROM: u32 = 2;

/// What a job was drawn from: enough to draw the same one again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    pub slot: u8,
    pub day: u32,
    pub level: u32,
    /// Somewhere near you when it was read out, and a city.
    pub near: String,
    pub city: String,
}

pub fn blank(k: usize) -> TaskDef {
    TaskDef { id: format!("job_{k}"), title: String::new(), kind: Kind::Daily, giver: "kestrel".into(), requires: Vec::new(), brief: String::new(), objectives: Vec::new(), turn_in: None, done: String::new(), rewards: Vec::new(), level: 0, against: Vec::new(), one_life: false }
}

struct Job {
    title: String,
    brief: String,
    goals: Vec<O>,
    /// What it's worth against the others in its slot.
    worth: f32,
}

fn kill(count: u32, label: impl Into<String>) -> O {
    O::Kill { count, near: None, who: None, with: None, beyond: 0.0, head: false, night: false, label: label.into() }
}

fn job(title: impl Into<String>, brief: impl Into<String>, worth: f32, goals: Vec<O>) -> Job {
    Job { title: title.into(), brief: brief.into(), goals, worth }
}

/// The jobs there might be in a slot today.
fn could_be(d: &Drawn, rng: &mut StdRng) -> Vec<Job> {
    let near = || Some(Spot::In(d.near.clone()));
    let city = || Some(Spot::In(d.city.clone()));
    let (n, c) = (&d.near, &d.city);
    let mut some = |a: u32, b: u32| rng.random_range(a..=b);
    match d.slot {
        0 => {
            let (k, s, w, t, m) = (some(3, 5), some(6, 10), some(6, 10) * 10, some(15, 30), some(8, 14));
            vec![
                job("Thin them out", "There's always somebody. Make it somebody less.", 1.0, vec![kill(k, format!("Kill {k} armed men, anywhere"))]),
                job(format!("What's left in {n}"), format!("People are asking what {n} still has in it. Go through a few cupboards and tell them."), 0.9, vec![O::Search { count: s, near: near(), drop: false, label: format!("Search {s} containers in {n}") }]),
                job("Firewood", "Three fires went out last night for want of anything to put on them.", 0.7, vec![O::Gather { item: ItemId::Wood, count: w }]),
                job("Stone for the well", "It fell in again. They want stone, and they want it today.", 0.7, vec![O::Gather { item: ItemId::Stone, count: w }]),
                job("Keep your hand in", "You're no use to anybody out of breath.", 0.6, vec![O::Train { count: t, label: format!("Do {t} repetitions at the bag, the bench or the bar") }]),
                {
                    use ItemId::*;
                    let lists: [(&str, &str, &[(ItemId, u32)]); 6] = [
                        ("The nurse's list", "Try the hospitals, the chemists, anywhere with a bed in it. She isn't fussy about the labels.", &[(Syringes, 3), (SurgicalSpirit, 1)]),
                        ("Lamps for the winter", "It's dark by five. Whatever burns, and something to light it with.", &[(LampOil, 1), (Matches, 5)]),
                        ("Wash day", "There's a fever going round, and there's nothing like soap.", &[(WashingPowder, 1), (Towel, 2)]),
                        ("Something to read", "The children have had the same four books since the bridges went. Look on the shelves.", &[(Paperback, 3), (WritingPaper, 2)]),
                        ("Mending", "Three doors and a cart, and nothing to hold any of it together. Garages and workshops.", &[(Bolts, 10), (Glue, 2)]),
                        ("A proper tea", "It's somebody's birthday. They're ninety. Do what you can.", &[(TeaTin, 1), (Sugar, 2)]),
                    ];
                    let (title, brief, of) = lists[(d.day as usize * 5 + n.len()) % lists.len()];
                    job(title, brief, 0.95, of.iter().map(|(item, count)| O::Gather { item: *item, count: *count }).collect())
                },
                job("Scrap run", "Cars don't need their doors any more. We do.", 0.9, vec![O::Gather { item: ItemId::MetalParts, count: m }]),
            ]
        }
        1 => {
            let (k, h, b, s, u) = (some(3, 4), some(2, 3), some(5, 8) * 10, some(4, 8) * 200, some(2, 3));
            let (tool, what) = *[(Tool::Pistol, "a pistol"), (Tool::Shotgun, "a shotgun"), (Tool::Blade, "a blade"), (Tool::Marksman, "a marksman's rifle")].choose(&mut *rng).expect("there are four");
            vec![
                job("At arm's length", format!("Somebody has a bet on that it can't be done with {what}. I've got the other side of it."), 1.1, vec![O::Kill { count: k, near: None, who: None, with: Some(tool), beyond: 0.0, head: false, night: false, label: format!("Kill {k} with {what}") }]),
                job("Good eyes", "They've been walking about in the open as if nobody can shoot.", 1.1, vec![O::Kill { count: h, near: None, who: None, with: None, beyond: b as f32, head: false, night: false, label: format!("Kill {h} from {b} metres or further") }]),
                job("Nothing below the neck", "No noise about it afterwards, please.", 1.0, vec![O::Kill { count: h, near: None, who: None, with: None, beyond: 0.0, head: true, night: false, label: format!("Kill {h} with a shot to the head") }]),
                job("After dark", "They sleep better than we do. See to that.", 1.0, vec![O::Kill { count: k, near: None, who: None, with: None, beyond: 0.0, head: false, night: true, label: format!("Kill {k} between dusk and dawn") }]),
                job("Market day", "The stalls are empty and the money's going stale.", 0.9, vec![O::Sell { worth: s, label: format!("Sell {s} notes' worth, to anybody") }]),
                {
                    use ItemId::*;
                    let lists: [(&str, &str, &[(ItemId, u32)]); 4] = [
                        ("The set's gone dead", "I'm reading this off the spare. If the spare goes, that's me quiet. Offices, workshops, anywhere there were wires.", &[(RadioValves, 1), (Fuses, 5), (Relay, 2)]),
                        ("Clean barrels", "There's going to be trouble at the crossing, and half of ours jam. Barracks lockers and gun crates.", &[(GunOil, 2), (CleaningKit, 1)]),
                        ("Heat for the ward", "Eleven beds and one stove. They want the pump going again by tonight.", &[(ElectricMotor, 1), (Hose, 1)]),
                        ("Breathing room", "Something's burning in the works, and it isn't wood.", &[(FilterCartridge, 2), (RubberGloves, 1)]),
                    ];
                    let (title, brief, of) = lists[(d.day as usize * 3 + n.len()) % lists.len()];
                    job(title, brief, 1.1, of.iter().map(|(item, count)| O::Gather { item: *item, count: *count }).collect())
                },
                job("Other people's doors", "Every key's cut for something.", 1.1, vec![O::Unlock { count: u, label: format!("Open {u} locked things with their keys") }]),
                job(format!("{n}, and quickly"), format!("Somebody's set up in {n} who shouldn't have."), 1.0, vec![O::Reach { at: Spot::In(n.clone()), label: format!("Get to {n}") }, O::Kill { count: k, near: near(), who: None, with: None, beyond: 0.0, head: false, night: false, label: format!("Kill {k} armed men in {n}") }]),
            ]
        }
        2 => {
            let (g, k, s, f) = (some(3, 5), some(8, 12), some(12, 18), some(2, 3));
            vec![
                job("Paid in full", "The Garrison took a man off the road yesterday. He had three children.", 1.2, vec![O::Kill { count: g, near: None, who: Some(Who::Garrison), with: None, beyond: 0.0, head: false, night: false, label: format!("Kill {g} of the Garrison") }]),
                job(format!("The streets of {c}"), format!("Nobody will cross {c} until somebody has. That's you."), 1.3, vec![O::Kill { count: k, near: city(), who: None, with: None, beyond: 0.0, head: false, night: false, label: format!("Kill {k} armed men in {c}") }]),
                job(format!("Turn {c} over"), "Whatever's worth having, before the Garrison think of it.", 1.1, vec![O::Search { count: s, near: city(), drop: false, label: format!("Search {s} containers in {c}") }, O::Unlock { count: 1, label: "Open something locked with its key".into() }]),
                job("One breath, one round", "All of them from a long way off, and all of them in the head.", 1.4, vec![O::Kill { count: f, near: None, who: None, with: None, beyond: 70.0, head: true, night: false, label: format!("Kill {f} with a shot to the head from 70 metres or further") }]),
                {
                    use ItemId::*;
                    let lists: [(&str, &str, &[(ItemId, u32)]); 3] = [
                        ("What they wrote down", "The Garrison don't trust the radio either. They put it on paper, and somebody always forgets to burn it.", &[(FlashDrive, 2), (SealedOrders, 1)]),
                        ("The hospital train", "It's going out with forty on it, and they've got aspirin.", &[(Antibiotics, 1), (SalineBottle, 3), (Stethoscope, 1)]),
                        ("The family silver", "They got out with a pram and a dog. They'd like their mother's things back, or something like them.", &[(SilverSpoons, 1), (PearlNecklace, 1)]),
                    ];
                    let (title, brief, of) = lists[(d.day as usize + c.len()) % lists.len()];
                    job(title, brief, 1.25, of.iter().map(|(item, count)| O::Gather { item: *item, count: *count }).collect())
                },
                job("It fell off a plane", "There's a drop coming down somewhere today. There always is.", 1.3, vec![O::Search { count: 1, near: None, drop: true, label: "Open a supply drop".into() }]),
            ]
        }
        _ => {
            let (k, s, l, g) = (some(20, 30), some(30, 40), some(3, 5), some(6, 9));
            vec![
                job("A week's work", "I don't ask for this often. The whole of the south road, there and back, until it's quiet.", 1.0, vec![kill(k, format!("Kill {k} armed men, anywhere")), O::Search { count: s, near: None, drop: false, label: format!("Search {s} containers") }, O::Survive { nights: 3 }]),
                job("Break the line", "They can lose a man. They can't lose these many and still pay anybody.", 1.1, vec![O::Kill { count: g, near: None, who: Some(Who::Garrison), with: None, beyond: 0.0, head: false, night: false, label: format!("Kill {g} of the Garrison") }, O::Unlock { count: l, label: format!("Open {l} locked things with their keys") }]),
                job("A name off the list", "Every city has somebody who thinks it's theirs. Pick one, and prove them wrong.", 1.3, vec![O::Kill { count: 1, near: None, who: Some(Who::Chief), with: None, beyond: 0.0, head: false, night: false, label: "Kill the Sexton, or whoever runs any of the cities".into() }]),
                job(format!("{c} belongs to us"), format!("By the end of the week I want to be able to walk down the middle of {c}. Slowly."), 1.2, vec![O::Kill { count: k / 2, near: city(), who: None, with: None, beyond: 0.0, head: false, night: false, label: format!("Kill {} armed men in {c}", k / 2) }, O::Search { count: s / 2, near: city(), drop: false, label: format!("Search {} containers in {c}", s / 2) }, O::Survive { nights: 2 }]),
            ]
        }
    }
}

/// The job itself. The same every time for the same `Drawn`.
pub fn draw(d: &Drawn) -> TaskDef {
    use ItemId::*;
    let mut rng = StdRng::seed_from_u64(0x00_1a_b0 ^ (d.day as u64) << 8 ^ d.slot as u64 ^ d.near.len() as u64 * 7919);
    let mut all = could_be(d, &mut rng);
    let j = all.swap_remove(rng.random_range(0..all.len()));
    let pay = [160.0, 340.0, 700.0, 2600.0][d.slot.min(3) as usize] * j.worth * (1.0 + d.level.min(40) as f32 * 0.035);
    let extra: &[(ItemId, u32)] = match d.slot {
        0 => &[(Bandage, 2), (CannedStew, 2), (Water, 2), (Nails, 5), (DuctTape, 1), (Painkillers, 1)],
        1 => &[(Medkit, 1), (FragGrenade, 2), (SmokeGrenade, 2), (Foregrip, 1), (RedDot, 1), (ClottingGauze, 2), (FuelCan, 1)],
        2 => &[(SurgicalKit, 1), (HoloSight, 1), (PrismSight, 1), (GoldChain, 2), (Ammo545Ap, 30), (Ammo762Ap, 30), (HighCutHelmet, 1)],
        _ => &[(StrongBox, 1), (WeaponCase, 1), (GraphicsCard, 1), (GoldBar, 1), (LongScope, 1), (SiegeArmour, 1)],
    };
    TaskDef {
        title: j.title,
        brief: j.brief,
        objectives: j.goals,
        done: ["That'll do. Same time tomorrow.", "Good. I'll put the word out.", "Heard. It's been left where you'll find it.", "I knew somebody would."][d.day as usize % 4].into(),
        rewards: vec![(Cash, (pay / 10.0).round() as u32 * 10), *extra.choose(&mut rng).expect("there's always something")],
        ..blank(d.slot as usize)
    }
}

/// How long a job is good for.
fn lasts(slot: usize) -> u32 {
    if slot == SLOTS - 1 { WEEK } else { 1 }
}

/// Words for how long is left of one, for the task list.
pub fn left(d: &TaskDef, started: u32, clock: &DayClock) -> Option<String> {
    if d.kind != Kind::Daily {
        return None;
    }
    let slot = d.id.strip_prefix("job_")?.parse().ok()?;
    let days = (started + lasts(slot)) as f32 - clock.now();
    Some(if days > 1.0 { format!("{} days left", days.ceil()) } else { format!("{} hours left", (days.max(0.0) * 24.0).ceil()) })
}

/// Read out the day's jobs, and put back the ones you're on when a game's loaded.
fn read_out(mut story: ResMut<Story>, mut ledger: ResMut<Ledger>, (clock, level, mode): (Res<DayClock>, Res<Level>, Res<crate::UiMode>), me: Query<&Transform, With<Player>>, menu: Res<crate::menu::Menu>, mut notify: MessageWriter<Notify>) {
    let Ok(me) = me.single().map(|t| t.translation.xz()) else { return };
    let mine: Vec<usize> = (0..SLOTS).filter_map(|k| story.index(&format!("job_{k}"))).collect();
    if ledger.again {
        // The story's been loaded already, on top of blanks; the counts are put in again behind these.
        for d in ledger.jobs.clone() {
            if let Some(i) = mine.get(d.slot as usize) {
                story.put(*i, draw(&d));
            }
        }
    }
    if *mode != crate::UiMode::Play || !menu.started || level.level() < FROM || mine.len() < SLOTS {
        return;
    }
    let mut new = 0;
    for (k, i) in mine.into_iter().enumerate() {
        let was = ledger.jobs.iter().find(|d| d.slot as usize == k);
        if was.is_some_and(|d| clock.day >= d.day && clock.day < d.day + lasts(k)) {
            continue;
        }
        let nearest = |city: bool| {
            let mut all: Vec<_> = REGION.places.iter().filter(|p| if city { p.kind == PlaceKind::City } else { matches!(p.kind, PlaceKind::Village | PlaceKind::Town) }).collect();
            all.sort_by(|a, b| a.frame.at.distance(me).total_cmp(&b.frame.at.distance(me)));
            // One of the nearest three, so it isn't the same place every day.
            all.get((clock.day as usize + k) % all.len().clamp(1, 3)).map_or("Pinewick", |p| p.name).to_string()
        };
        let d = Drawn { slot: k as u8, day: clock.day, level: level.level(), near: nearest(false), city: nearest(true) };
        story.put(i, draw(&d));
        story.status[i] = Status::Active;
        story.start_day[i] = clock.day;
        ledger.jobs.retain(|d| d.slot as usize != k);
        ledger.jobs.push(d);
        new += 1;
    }
    if new > 0 {
        notify.write(Notify(format!("Kestrel's jobs for today are in  ({new} new, J for the task log)")));
    }
}

pub struct JobsPlugin;

impl Plugin for JobsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, read_out.run_if(crate::raid::offline));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_has_work_that_can_be_done() {
        let mut seen = std::collections::HashSet::new();
        for day in 1..120 {
            for slot in 0..SLOTS as u8 {
                let d = Drawn { slot, day, level: day / 3, near: REGION.places.iter().find(|p| p.kind == PlaceKind::Village).unwrap().name.into(), city: REGION.places.iter().find(|p| p.kind == PlaceKind::City).unwrap().name.into() };
                let t = draw(&d);
                assert_eq!(format!("{:?}", t), format!("{:?}", draw(&d)), "the same one comes back out of a save");
                assert!(!t.objectives.is_empty() && !t.title.is_empty() && t.contact().is_none());
                for o in &t.objectives {
                    assert!(o.target() > 0 && o.spot().is_none_or(|s| s.round().is_some()), "{}: {o:?}", t.title);
                }
                let cash = t.rewards[0].1;
                assert!([100..=500, 250..=1000, 700..=2600, 2500..=8000][slot as usize].contains(&cash), "{slot}: {cash}");
                seen.insert(t.title);
            }
        }
        assert!(seen.len() >= 20, "{}", seen.len());
    }
    /// Before the radio's read any out there's nothing to finish, or to be paid for.
    #[test]
    fn a_place_with_no_job_in_it_is_never_done() {
        let mut story = Story::new();
        let i = story.index("job_0").unwrap();
        story.status[i] = Status::Active;
        assert!(!story.ready(i, &crate::items::Inventory::starter(), 1));
    }
}
