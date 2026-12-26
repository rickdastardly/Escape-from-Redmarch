//! What you've just done, as messages: a shot, a hit, a magazine filled, a wound dressed, a night
//! survived. Skills (skills.rs) take practice from them and levels (level.rs) experience, so
//! neither has to know how anything else works. Whatever a system can say for itself it writes;
//! `witness` watches for the rest.

use crate::{
    UiMode,
    ai::{Role, Scav},
    building::Piece,
    inventory_ui::FreshFind,
    items::{ItemId, LootBox, Rarity},
    player::Player,
    region::REGION,
    story::{Fell, Opened},
    sky::DayClock,
    weapons::{Gunshot, HandKind, Hands},
};
use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foe {
    Scav,
    Raider,
    /// One of the Garrison's own, from a depot or the middle of Pinewick.
    Garrison,
    Guard,
    Sexton,
    /// Whoever runs a city's streets (chiefs.rs).
    Chief,
    /// The Red Tide's, and the Chapter's.
    Tide,
    Chapter,
}

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Shot(HandKind),
    /// A round of yours that hit someone `dist` metres off.
    Hit { with: HandKind, dist: f32, head: bool },
    Downed { who: Foe, with: Blow, dist: f32, head: bool },
    /// A blow with a hatchet or a pickaxe that landed.
    Struck,
    Reloaded(HandKind),
    Checked,
    Cleared,
    /// One round into a magazine, or out of it.
    Pressed(ItemId),
    Threw,
    /// Your armour stopped a round.
    Stopped,
    /// Hurt, by this much.
    Hurt(f32),
    Treated,
    Ate,
    /// Something turned up in a search.
    Found(Rarity),
    /// A container looked into for the first time.
    Searched { drop: bool },
    Unlocked,
    /// Your banner put up, an attack on what you hold seen off, and somebody won over.
    Claimed,
    Held,
    Befriended,
    Built(Piece),
    Mended,
    /// One repetition at the weights, the bag or the bar, and how good it was (gym.rs).
    Trained(Piece, f32),
    Crafted(ItemId, u32),
    /// A gun or piece of armour put right.
    Repaired,
    Fitted,
    /// Banknotes that changed hands.
    Traded(u32),
    /// And what you were paid for something of yours.
    Sold(u32),
    Task { main: bool },
    /// Somewhere you hadn't been.
    Discovered(usize),
    /// A day seen through.
    Lived,
    HeldOff,
}

/// What did it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    Gun(HandKind),
    Blade,
    Blast,
}

/// Places worth finding: name, and where (x, z), and how near counts.
pub static PLACES: LazyLock<Vec<(&'static str, f32, f32, f32)>> = LazyLock::new(|| {
    // (A save knows them by number: add new ones at the end.)
    let mut all = MIDDLE.to_vec();
    for (land, later) in (0..3).flat_map(|n| REGION.lands.iter().map(move |l| (l, n))) {
        all.extend(REGION.places[land.places.clone()].iter().filter(|p| p.later == later).map(|p| (p.name, p.frame.at.x, p.frame.at.y, p.half.min_element().max(14.0))));
        all.extend(REGION.lakes[land.lakes.clone()].iter().filter(|l| l.later as u8 == later && l.at != crate::terrain::LAKE).map(|l| (l.name, l.at.x, l.at.y, l.r + 16.0)));
    }
    all
});
const MIDDLE: &[(&str, f32, f32, f32)] = &[
    ("Mara's camp", 18.0, -30.0, 10.0),
    ("Market Row", -4.0, 96.0, 26.0),
    ("The checkpoint", 30.0, 96.0, 12.0),
    ("Corwin's camp", 26.0, 58.0, 10.0),
    ("Ashcombe", -108.0, -22.0, 28.0),
    ("Thornby", 122.0, 34.0, 30.0),
    ("The west camp", -95.0, 70.0, 20.0),
    ("The east camp", 112.0, 92.0, 20.0),
    ("The north camp", -70.0, -112.0, 20.0),
    ("The far shore", 62.0, -86.0, 13.0),
];

/// Where you've been.
#[derive(Resource, Default, Clone)]
pub struct Been(pub HashSet<usize>);

#[derive(Default)]
struct Seen {
    hits: HashMap<Entity, u32>,
    dead: HashSet<Entity>,
    boxes: HashSet<Entity>,
    /// (Buildings come and go as you move about, so theirs go by which one it is.)
    kept: HashSet<crate::mason::Stocked>,
    found: Option<u32>,
    day: Option<u32>,
    raid: bool,
}

pub(crate) fn foe(s: &Scav) -> Foe {
    match s.role {
        _ if s.chief.is_some() => Foe::Chief,
        Role::Sexton => Foe::Sexton,
        Role::Guard(_) => Foe::Guard,
        _ if s.side == crate::factions::Side::Garrison => Foe::Garrison,
        _ if s.side == crate::factions::Side::Tide => Foe::Tide,
        _ if s.side == crate::factions::Side::Chapter => Foe::Chapter,
        _ if s.raid => Foe::Raider,
        _ => Foe::Scav,
    }
}

#[allow(clippy::too_many_arguments)]
fn witness(
    mode: Res<UiMode>,
    clock: Res<DayClock>,
    hands: Res<Hands>,
    fresh: Res<FreshFind>,
    looting: Res<crate::Looting>,
    scavs: Query<(Entity, &Scav, &Transform)>,
    boxes: Query<(&LootBox, &GlobalTransform, Option<&crate::mason::Stocked>)>,
    players: Query<&Transform, With<Player>>,
    mut shots: MessageReader<Gunshot>,
    (mut built, mut crafted): (MessageReader<crate::story::Built>, MessageReader<crate::story::Crafted>),
    mut been: ResMut<Been>,
    mut seen: Local<Seen>,
    (mut out, mut fell, mut opened): (MessageWriter<Deed>, MessageWriter<Fell>, MessageWriter<Opened>),
) {
    for s in shots.read().filter(|s| s.by_player) {
        if let Some(g) = s.gun {
            out.write(Deed::Shot(g));
        }
    }
    built.read().for_each(|b| _ = out.write(Deed::Built(b.0)));
    crafted.read().for_each(|c| _ = out.write(Deed::Crafted(c.0, c.1)));
    let Ok(at) = players.single().map(|t| t.translation) else { return };
    let mut raiders = false;
    for (e, s, t) in &scavs {
        raiders |= s.raid && !s.dead;
        let blow = if s.blast { Blow::Blast } else if hands.kind.is_gun() { Blow::Gun(hands.kind) } else { Blow::Blade };
        let n = seen.hits.entry(e).or_insert(0);
        if s.struck.0 > *n {
            for _ in *n..s.struck.0 {
                match blow {
                    Blow::Gun(with) => _ = out.write(Deed::Hit { with, dist: s.struck.1, head: s.head }),
                    Blow::Blade => _ = out.write(Deed::Struck),
                    Blow::Blast => {}
                }
            }
            *n = s.struck.0;
        }
        if s.dead && seen.dead.insert(e) && s.by_player {
            let who = foe(s);
            let head = s.head && blow != Blow::Blast;
            out.write(Deed::Downed { who, with: blow, dist: s.struck.1, head });
            fell.write(Fell { who, with: blow, dist: s.struck.1, head, at: t.translation });
        }
    }
    if matches!(*mode, UiMode::Menu | UiMode::Dead) {
        // (A game loaded or lost isn't a night survived.)
        (seen.day, seen.raid) = (None, false);
        return;
    }
    if raiders {
        seen.raid = true;
    } else if std::mem::take(&mut seen.raid) {
        out.write(Deed::HeldOff);
    }
    if let Some(d) = seen.day.replace(clock.day) {
        if clock.day > d {
            out.write(Deed::Lived);
        }
    }
    if let Some(e) = looting.0 {
        if let Ok((b, g, kept)) = boxes.get(e) {
            let new = !matches!(b.name.as_str(), "Dropped items" | "Your gear" | "Your pack" | "Pickup bed" | "Storage box" | "Gun rack") && match kept {
                Some(k) => seen.kept.insert(*k),
                None => seen.boxes.insert(e),
            };
            let drop = b.name == crate::airdrop::NAME;
            if new {
                opened.write(Opened { at: g.translation(), drop, body: matches!(b.name.as_str(), "Scav body" | "The Sexton") || crate::chiefs::CHIEFS.iter().any(|c| c.name == b.name) });
            }
            // (Nobody learns anything from an empty box.)
            if new && !b.grid.items.is_empty() {
                out.write(Deed::Searched { drop });
            }
            if fresh.uid.is_some() && fresh.uid != seen.found {
                if let Some(p) = b.grid.items.iter().find(|p| Some(p.item.uid) == fresh.uid) {
                    out.write(Deed::Found(p.item.id.rarity()));
                }
            }
        }
    }
    seen.found = fresh.uid;
    for (i, (_, x, z, r)) in PLACES.iter().enumerate() {
        if at.xz().distance(Vec2::new(*x, *z)) < *r && !been.0.contains(&i) {
            been.0.insert(i);
            out.write(Deed::Discovered(i));
        }
    }
}

pub struct DeedsPlugin;

impl Plugin for DeedsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Deed>().init_resource::<Been>().add_systems(Update, witness);
    }
}
