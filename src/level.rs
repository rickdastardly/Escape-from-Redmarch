//! Your level: experience for what you do (deeds.rs), a badge and a name for how far you've come,
//! and what it opens. People you trade with bring out better things for someone they've heard of,
//! and if you're killed you get up with a better kit than the last beginner's. Levels are kept
//! when you die. Nothing in the story waits for one.
//!
//! This file also draws the news of it on the HUD: experience as you earn it, and a card for a
//! skill gone up or a new level.

use crate::{
    UiMode,
    audio::{Sfx, SfxKind},
    deeds::{Blow, Deed, Foe, PLACES},
    fonts,
    items::{Inventory, Item, ItemId, Rarity},
    skills::{Learned, Skill, Skills},
};
use bevy::{prelude::*, text::LetterSpacing};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const TOP: u32 = 50;

/// Experience and the sum of your life so far.
#[derive(Resource, Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Level {
    pub xp: u32,
    pub life: Life,
}

/// Kept for the journal.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Life {
    pub downed: u32,
    pub heads: u32,
    pub blades: u32,
    pub longest: f32,
    pub shots: u32,
    pub hits: u32,
    pub days: u32,
    pub raids: u32,
    pub searched: u32,
    pub tasks: u32,
    pub pressed: u32,
    pub built: u32,
    pub deaths: u32,
}

/// All the experience it takes to be level `n`.
pub fn needs(n: u32) -> u32 {
    (500.0 * (n.max(1) as f32 - 1.0).powf(1.6)).round() as u32
}

impl Level {
    pub fn level(&self) -> u32 {
        (1..=TOP).rev().find(|n| self.xp >= needs(*n)).unwrap_or(1)
    }

    /// Experience into this level, and how much it takes to the next (none at the top).
    pub fn progress(&self) -> (u32, Option<u32>) {
        let n = self.level();
        (self.xp - needs(n), (n < TOP).then(|| needs(n + 1) - needs(n)))
    }
}

/// What people call you, and which badge you wear: from this level, this name.
const TITLES: [(u32, &str); 8] = [(1, "Stray"), (5, "Scrounger"), (10, "Survivor"), (15, "Marcher"), (22, "Veteran"), (30, "Warden"), (40, "Ghost of the March"), (50, "Legend of Redmarch")];

pub fn title(level: u32) -> (usize, &'static str) {
    TITLES.iter().enumerate().rev().find(|(_, t)| level >= t.0).map_or((0, "Stray"), |(i, t)| (i, t.1))
}

/// What reaching a level gets you, for the levels that do.
const OPENS: &[(u32, &str)] = &[
    (2, "Two spare loaded magazines more when you get back up"),
    (4, "Traders bring out rifles, vests and gun parts"),
    (6, "A chest rig when you get back up"),
    (8, "Traders bring out suppressors, plates and big magazines"),
    (11, "A steel helmet and a hiking pack when you get back up"),
    (13, "Traders bring out armour-piercing rounds and the VSS"),
    (16, "A shotgun when you get back up"),
    (20, "Traders keep nothing back"),
    (24, "An AKS-74U and two magazines when you get back up"),
];

pub fn opens(level: u32) -> Option<&'static str> {
    OPENS.iter().find(|o| o.0 == level).map(|o| o.1)
}

/// The next level that opens something, and what.
pub fn ahead(level: u32) -> Option<(u32, &'static str)> {
    OPENS.iter().find(|o| o.0 > level).copied()
}

/// The level a trader wants to have seen before they'll sell you something.
pub fn trusted_with(id: ItemId) -> u32 {
    use ItemId::*;
    match id {
        FieldRucksack | ArmorCarrier | AssaultHelmet | SurgicalKit | AssaultCarrier | SiegeArmour | BunkerHelmet | FramePack => 20,
        RaiderCarrier | SlickPlates | HighCutHelmet | RaidHeadset | MountainPack | AssaultRig | Vss | M4 | L85 | No4 | No4Mag | Ammo303 | M4Mag | Ammo556 | Rpk74 | Ammo762Ap | Ammo545Ap | PrismSight | LongScope | VssMag20 | Adrenaline | HawkPen | MendPen | NightGoggles | ThermalCore | SatPhone | Defibrillator | Processor => 13,
        MilitiaCarrier | PoliceVest | AirborneHelmet | PatrolHeadset | ScoutRaid | RollTop | PatrolPack | MedicPack | MarksmanRig | BreacherRig | BallisticGoggles | Slr | Ak74m | Saiga12 | SaigaMag | PlateCarrier | CompositeHelmet | RaidPack | Suppressor762 | Suppressor545 | SuppressorPistol | Mag762x45 | Mag545x45 | SlrMag30 | RailHandguard | Ammo9x39 | VssMag10 | FragGrenade | SolarPanel | Gunpowder | SignalCable => 8,
        SoftVest | FlakVest | RiotHelmet | ReconRig | ScoutVest | BeltKit | MicroRig | TacSling | TrapperPack | GasMask | FaceGuard | ShootingGlasses | CrewHeadset | Boonie | Rifle | Aks74u | Mp5 | Mp5Mag | Sterling | SterlingMag | M1911 | M1911Mag | Ammo45 | Vityaz | VityazMag | Stechkin | StechkinMag | Mr133 | TacticalVest | AssaultPack | DuffelBag | SteelHelmet | RedDot | HoloSight | Brake556 | Bipod | Foregrip | FoldingStock | LaserSight | WeaponLight | MuzzleBrake | RailCover | BlackFurniture | Ammo762x51 | SlrMag20 | Ammo12gSlug | SalineDrip | ShellTube => 4,
        _ => crate::kit::trusted(id).unwrap_or(1),
    }
}

/// What you get up with after being killed, on top of what everyone does.
pub fn kit(level: u32) -> Inventory {
    let mut inv = Inventory::starter();
    if level >= 11 {
        let _ = inv.equip_container(Item::new(ItemId::HikingPack, 1));
        let _ = inv.equip(crate::items::Slot::Head, Item::new(ItemId::SteelHelmet, 1));
    }
    if level >= 6 {
        let _ = inv.equip_container(Item::new(ItemId::ChestRig, 1));
    }
    let mut more = Vec::new();
    if level >= 2 {
        more.extend([Item::loaded(ItemId::PistolMag, 8).counted(), Item::loaded(ItemId::PistolMag, 8).counted()]);
    }
    if level >= 24 {
        more.extend([Item::loaded(ItemId::Aks74u, 30).counted(), Item::loaded(ItemId::Mag545x30, 30).counted(), Item::loaded(ItemId::Mag545x30, 30).counted()]);
    } else if level >= 16 {
        more.extend([Item::loaded(ItemId::Mr133, 6).counted(), Item::new(ItemId::Ammo12g, 12)]);
    }
    for it in more {
        // (What doesn't fit, you go without.)
        let _ = inv.add(it);
    }
    inv
}

/// What a deed's worth, and what to say about it. Nothing said for the small change.
fn worth(d: &Deed) -> (u32, Option<String>) {
    let say = |n: u32, s: String| (n, Some(s));
    match *d {
        Deed::Downed { who, with, dist, head } => {
            let (base, name) = match who {
                Foe::Scav => (200, "Scav down"),
                Foe::Raider => (250, "Raider down"),
                Foe::Garrison => (350, "Garrison soldier down"),
                Foe::Tide => (300, "Red Tide raider down"),
                Foe::Chapter => (300, "Chapter warden down"),
                Foe::Guard => (400, "Guard down"),
                Foe::Sexton => (1200, "The Sexton is down"),
                Foe::Chief => (1500, "A city chief is down"),
            };
            let far = if matches!(with, Blow::Gun(_)) && dist > 30.0 { dist.round() as u32 } else { 0 };
            let mut s = name.to_string();
            if far > 0 {
                s += &format!("  {far} m");
            }
            if head {
                s += "  headshot";
            }
            if with == Blow::Blade {
                s += "  close combat";
            }
            say(base + far + if head { 100 } else { 0 } + if with == Blow::Blade { 100 } else { 0 }, s)
        }
        Deed::Hit { .. } => (10, None),
        Deed::Found(Rarity::Rare) => say(40, "Rare find".into()),
        Deed::Found(Rarity::Uncommon) => (8, None),
        Deed::Found(_) => (3, None),
        Deed::Searched { drop: true } => say(250, "Supply drop reached".into()),
        Deed::Searched { .. } => say(15, "Searched".into()),
        Deed::Unlocked => say(60, "Lock opened".into()),
        Deed::Task { main } => say(if main { 800 } else { 500 }, "Task complete".into()),
        Deed::Discovered(i) => say(150, format!("Found {}", PLACES.get(i).map_or("somewhere new", |p| p.0))),
        Deed::Lived => say(250, "Survived another day".into()),
        Deed::HeldOff => say(600, "Raid beaten off".into()),
        Deed::Built(_) => say(10, "Built".into()),
        Deed::Claimed => say(400, "Ground taken".into()),
        Deed::Held => say(500, "Ground held".into()),
        Deed::Befriended => say(350, "A friend made".into()),
        Deed::Mended => (5, None),
        Deed::Trained(_, good) => ((good * 2.4) as u32, None),
        Deed::Crafted(..) => say(10, "Crafted".into()),
        Deed::Repaired => say(25, "Repaired".into()),
        Deed::Fitted => (5, None),
        Deed::Treated => say(15, "Wound treated".into()),
        Deed::Cleared => (5, None),
        Deed::Traded(n) | Deed::Sold(n) => ((n / 20).min(40), None),
        _ => (0, None),
    }
}

/// Add up what's been done.
fn earn((mode, kept): (Res<UiMode>, Res<crate::save::Kept>), mut level: ResMut<Level>, mut deeds: MessageReader<Deed>, mut learned: MessageReader<Learned>, mut news: ResMut<News>, skills: Res<Skills>, mut sfx: MessageWriter<Sfx>, mut dead: Local<bool>) {
    let is_dead = *mode == UiMode::Dead;
    if is_dead && !std::mem::replace(&mut *dead, is_dead) {
        level.life.deaths += 1;
    }
    *dead = is_dead;
    let mut got = 0;
    // (Online it's the server that says what anything was worth.)
    if kept.online {
        deeds.clear();
    }
    for d in deeds.read() {
        let l = &mut level.life;
        match *d {
            Deed::Shot(_) => l.shots += 1,
            Deed::Hit { .. } => l.hits += 1,
            Deed::Downed { with, dist, head, .. } => {
                l.downed += 1;
                l.heads += head as u32;
                l.blades += (with == Blow::Blade) as u32;
                if matches!(with, Blow::Gun(_)) {
                    l.longest = l.longest.max(dist);
                }
            }
            Deed::Pressed(_) => l.pressed += 1,
            Deed::Searched { .. } => l.searched += 1,
            Deed::Task { .. } => l.tasks += 1,
            Deed::Lived => l.days += 1,
            Deed::HeldOff => l.raids += 1,
            Deed::Built(_) => l.built += 1,
            _ => {}
        }
        let (n, say) = worth(d);
        got += n;
        if let Some(s) = say {
            news.line(n, s);
        }
    }
    for Learned(s, r) in learned.read() {
        got += 40 * r;
        let what = if skills.topped(*s) { s.top().to_string() } else { s.gives(*r) };
        news.cards.push_back(Card { badge: None, skill: Some(*s), small: format!("RANK {r}"), big: s.name().to_uppercase(), text: what, secs: 3.6 });
    }
    if got == 0 || kept.online {
        return;
    }
    let before = level.level();
    level.xp += got;
    let now = level.level();
    if now > before {
        let (badge, name) = title(now);
        let new_name = title(before).0 != badge;
        let mut text = (before + 1..=now).filter_map(opens).collect::<Vec<_>>().join("\n");
        if new_name {
            text = if text.is_empty() { format!("You're a {} now", name.to_lowercase()) } else { format!("You're a {} now\n{text}", name.to_lowercase()) };
        }
        news.cards.push_front(Card { badge: Some(badge), skill: None, small: "LEVEL".into(), big: now.to_string(), text, secs: 5.5 });
        sfx.write(Sfx { kind: SfxKind::Level, at: None });
    }
}

// ---------------------------------------------------------------------------------------------
// Saying so

struct Line {
    xp: u32,
    text: String,
    age: f32,
}

#[derive(Clone)]
struct Card {
    badge: Option<usize>,
    skill: Option<Skill>,
    small: String,
    big: String,
    text: String,
    secs: f32,
}

/// Waiting to be shown, or being shown.
#[derive(Resource, Default)]
pub struct News {
    lines: Vec<Line>,
    cards: VecDeque<Card>,
    /// The card up now, and for how long it has been.
    up: Option<(Card, f32)>,
    fresh: bool,
}

/// How long a line of experience stays.
const LINE_SECS: f32 = 2.8;

impl News {
    fn line(&mut self, xp: u32, text: String) {
        // Two of the same soon after each other are one bigger one.
        if let Some(l) = self.lines.iter_mut().find(|l| l.text == text && l.age < LINE_SECS * 0.7) {
            l.xp += xp;
            l.age = 0.0;
        } else {
            self.lines.push(Line { xp, text, age: 0.0 });
        }
        if self.lines.len() > 4 {
            self.lines.remove(0);
        }
        self.fresh = true;
    }

    /// For looking at (devview.rs).
    pub fn sample(&mut self, level: bool) {
        self.line(264, "Scav down  64 m".into());
        self.line(40, "Rare find".into());
        self.cards.clear();
        self.up = None;
        self.cards.push_back(if level {
            Card { badge: Some(1), skill: None, small: "LEVEL".into(), big: "6".into(), text: opens(6).unwrap_or_default().into(), secs: 600.0 }
        } else {
            Card { badge: None, skill: Some(Skill::Magazines), small: "RANK 3".into(), big: "MAGAZINE DRILLS".into(), text: Skill::Magazines.gives(3), secs: 600.0 }
        });
        self.lines.iter_mut().for_each(|l| l.age = -600.0);
    }
}

#[derive(Component)]
struct Lines;
#[derive(Component)]
struct Banner;
/// Fades with the card, or with its line.
#[derive(Component)]
struct Fade(Option<usize>, f32);

const INK: Color = Color::srgb(0.93, 0.91, 0.84);
const GOLD: Color = Color::srgb(0.86, 0.71, 0.38);

fn setup(mut commands: Commands) {
    // Below the middle of the screen, where you'll see it without looking away.
    commands.spawn((Lines, GlobalZIndex(20), Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: percent(100), top: percent(63), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(2), ..default() }));
    commands.spawn((Banner, crate::menu::KeepShown, GlobalZIndex(58), Pickable::IGNORE, Node { position_type: PositionType::Absolute, width: percent(100), top: px(74), justify_content: JustifyContent::Center, ..default() }));
}

fn dark() -> TextShadow {
    TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) }
}

#[allow(clippy::type_complexity)]
fn show(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<UiMode>,
    mut news: ResMut<News>,
    (lines, banner, mut place): (Query<Entity, With<Lines>>, Query<Entity, With<Banner>>, Query<&mut Node, With<Banner>>),
    mut fades: Query<(&Fade, Option<&mut TextColor>, Option<&mut ImageNode>, Option<&mut BackgroundColor>, Option<&mut TextShadow>)>,
) {
    let dt = time.delta_secs();
    let hide = matches!(*mode, UiMode::Menu | UiMode::Dead) || crate::trailer::active();
    let n = news.lines.len();
    news.lines.iter_mut().for_each(|l| l.age += dt);
    news.lines.retain(|l| l.age < LINE_SECS && !hide);
    if std::mem::take(&mut news.fresh) || news.lines.len() != n {
        for e in &lines {
            commands.entity(e).despawn_children().with_children(|p| {
                for (i, l) in news.lines.iter().enumerate() {
                    p.spawn((Node { column_gap: px(10), align_items: AlignItems::Baseline, ..default() }, Pickable::IGNORE)).with_children(|r| {
                        r.spawn((Text::new(format!("+{}", l.xp)), fonts::title(21.0), TextColor(GOLD), dark(), Fade(Some(i), 1.0)));
                        r.spawn((Text::new(l.text.clone()), crate::hud::font(14.0), TextColor(INK), dark(), Fade(Some(i), 0.92)));
                    });
                }
            });
        }
    }
    // One card at a time, and not over a menu.
    if let Some((c, t)) = news.up.as_mut() {
        *t += dt;
        if *t > c.secs || hide {
            news.up = None;
            for e in &banner {
                commands.entity(e).despawn_children();
            }
        }
    } else if let (false, Some(c)) = (hide, news.cards.pop_front()) {
        for e in &banner {
            commands.entity(e).despawn_children().with_children(|p| card(p, &c));
        }
        news.up = Some((c, 0.0));
        return;
    }
    let up = news.up.as_ref().map_or(0.0, |(c, t)| (t / 0.25).min((c.secs - t) / 0.6).clamp(0.0, 1.0));
    // Out of the way of your bags, if you're looking in them.
    let low = !matches!(*mode, UiMode::Play | UiMode::Asleep | UiMode::Workout);
    for mut n in &mut place {
        let (top, bottom) = if low { (auto(), px(52)) } else { (px(74), auto()) };
        if n.top != top {
            (n.top, n.bottom) = (top, bottom);
        }
    }
    for (f, text, image, back, shadow) in &mut fades {
        // (Everything drawn has a background, words and pictures too: only the panel's is meant.)
        let back = back.filter(|_| text.is_none() && image.is_none());
        let a = match f.0 {
            Some(i) => news.lines.get(i).map_or(0.0, |l| (l.age / 0.12).abs().min((LINE_SECS - l.age) / 0.8).clamp(0.0, 1.0)),
            None => up,
        } * f.1;
        if let Some(mut t) = text {
            if t.0.alpha() != a {
                t.0.set_alpha(a);
            }
        }
        if let Some(mut s) = shadow {
            s.color.set_alpha(a * a * 0.85);
        }
        if let Some(mut i) = image {
            if i.color.alpha() != a {
                i.color.set_alpha(a);
            }
        }
        if let Some(mut b) = back {
            if b.0.alpha() != a {
                b.0.set_alpha(a);
            }
        }
    }
}

fn card(p: &mut ChildSpawnerCommands, c: &Card) {
    let level = c.badge.is_some();
    p.spawn((
        Node { column_gap: px(18), align_items: AlignItems::Center, padding: UiRect::axes(px(26), px(12)), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.0)),
        Fade(None, 0.80),
        Pickable::IGNORE,
    ))
    .with_children(|r| {
        let size = if level { 92.0 } else { 56.0 };
        let art = c.badge.map(badge).unwrap_or_else(|| c.skill.map_or("endurance", |s| s.key()));
        if let Some(img) = crate::icons::skill(art) {
            r.spawn((ImageNode::new(img).with_color(Color::WHITE.with_alpha(0.0)), Node { width: px(size), height: px(size), ..default() }, Fade(None, 1.0), Pickable::IGNORE));
        }
        r.spawn((Node { flex_direction: FlexDirection::Column, max_width: px(460), ..default() }, Pickable::IGNORE)).with_children(|t| {
            t.spawn(Node { column_gap: px(12), align_items: AlignItems::Baseline, ..default() }).with_children(|h| {
                let (a, b) = if level { (&c.small, &c.big) } else { (&c.big, &c.small) };
                h.spawn((Text::new(a.clone()), fonts::title(if level { 40.0 } else { 24.0 }), LetterSpacing::Px(2.0), TextColor(INK.with_alpha(0.0)), Fade(None, 1.0)));
                h.spawn((Text::new(b.clone()), fonts::title(if level { 40.0 } else { 18.0 }), LetterSpacing::Px(2.0), TextColor(GOLD.with_alpha(0.0)), Fade(None, 1.0)));
            });
            if !c.text.is_empty() {
                t.spawn((Text::new(c.text.clone()), crate::hud::font(14.0), TextColor(INK.with_alpha(0.0)), Fade(None, 0.85)));
            }
        });
    });
}

/// The picture of badge `i`.
pub fn badge(i: usize) -> &'static str {
    ["badge0", "badge1", "badge2", "badge3", "badge4", "badge5", "badge6", "badge7"][i.min(7)]
}

pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Level>().init_resource::<News>().add_systems(Startup, setup).add_systems(Update, (earn, show).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::HandKind;

    #[test]
    fn levels_get_further_apart_and_stop() {
        assert_eq!((needs(1), needs(2)), (0, 500));
        assert!((1..TOP).all(|n| needs(n + 1) > needs(n)));
        assert!((2..TOP).all(|n| needs(n + 1) - needs(n) > needs(n) - needs(n - 1)));
        let at = |xp| Level { xp, ..default() };
        assert_eq!((at(0).level(), at(499).level(), at(500).level(), at(u32::MAX / 2).level()), (1, 1, 2, TOP));
        assert_eq!(at(600).progress(), (100, Some(needs(3) - 500)));
        assert_eq!(at(u32::MAX / 2).progress().1, None);
        assert_eq!((title(1), title(4), title(5), title(50)), ((0, "Stray"), (0, "Stray"), (1, "Scrounger"), (7, "Legend of Redmarch")));
    }

    #[test]
    fn far_shots_and_headshots_are_worth_more() {
        let kill = |who, dist, head| worth(&Deed::Downed { who, with: Blow::Gun(HandKind::Rifle), dist, head }).0;
        assert!(kill(Foe::Scav, 10.0, false) < kill(Foe::Scav, 80.0, false));
        assert!(kill(Foe::Scav, 80.0, false) < kill(Foe::Scav, 80.0, true));
        assert!(kill(Foe::Sexton, 10.0, false) > kill(Foe::Guard, 10.0, false));
        // Two or three fights make the second level.
        assert!((2..=3).contains(&(needs(2).div_ceil(kill(Foe::Scav, 20.0, false)))));
    }

    #[test]
    fn a_better_known_name_gets_up_with_more() {
        // (A shotgun gives way to a lighter rifle at 24: weight isn't the whole of it.)
        for (less, more) in [(1, 2), (2, 6), (6, 11), (11, 16), (11, 24), (24, 50)] {
            assert!(kit(more).weight() >= kit(less).weight(), "{less} and {more}");
        }
        assert_eq!(kit(1).weight(), Inventory::starter().weight());
        assert!(kit(24).first_of(ItemId::Aks74u).is_some() && kit(16).first_of(ItemId::Mr133).is_some());
        // Every tier a trader has is one the list says opens.
        for id in crate::icons::every_item() {
            let n = trusted_with(id);
            assert!(n == 1 || opens(n).is_some_and(|o| o.starts_with("Traders")), "{id:?} at {n}");
        }
    }
}
