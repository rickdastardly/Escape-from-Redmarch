//! What you've done online, all added up, and the achievements there are for doing enough of it.
//! The server does the adding.

#![allow(deprecated)]

use super::{
    End, Raids, Result,
    after::{Kill, level},
    after_page::{Page, Tap},
    hideout::{Hideout, Spot},
    jobs::Jobs,
    market::{Dealings, STALLS, TRUST},
};
use crate::{
    fonts,
    health::Part,
    inventory_ui::Scroller,
    items::{Inventory, ItemId},
    menu::{ACCENT, Btn, DIM, INK, big_button},
    skills::{Skill, Skills},
    weapons::HandKind,
};
use bevy::{prelude::*, text::LetterSpacing};
use serde::{Deserialize, Serialize};

const CITIES: usize = 11;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// Seconds in raids.
    pub secs: u64,
    pub killed: u32,
    pub missing: u32,
    /// Out again too soon for it to count.
    pub ran: u32,
    /// Raids as a scav, and how many of those they got out of.
    pub scav: (u32, u32),
    /// Got out of so many one after another: now, and at best.
    pub streak: (u32, u32),
    pub players: u32,
    pub scavs: u32,
    pub heads: u32,
    /// Metres, and what with.
    pub farthest: (f32, Option<ItemId>),
    /// The most kills in one raid.
    pub most: u32,
    /// What's come out that didn't go in, in notes: all of it, and the best raid.
    pub worth: u64,
    pub best: u32,
    /// Kills with each thing.
    pub with: Vec<(ItemId, u32)>,
    /// Ways out of each city.
    pub outs: [u32; CITIES],
    /// Which bosses, by name.
    pub chiefs: Vec<String>,
    /// Achievements they have (`FEATS`), and when they got each.
    pub feats: Vec<(String, u64)>,
}

/// How one raid went, for the adding up.
pub struct Raid<'a> {
    pub end: End,
    pub scav: bool,
    pub ran: bool,
    pub map: u8,
    pub secs: u32,
    pub kills: &'a [Kill],
    /// What they brought out that they didn't take in.
    pub worth: u32,
}

impl Record {
    pub fn add(&mut self, r: &Raid) {
        if r.end == End::Never {
            return;
        }
        self.secs += r.secs as u64;
        let out = r.end == End::Out;
        if r.scav {
            self.scav.0 += 1;
            self.scav.1 += out as u32;
        } else {
            match r.end {
                End::Killed => self.killed += 1,
                End::Missing => self.missing += 1,
                _ => {}
            }
            if !out {
                self.streak.0 = 0;
            } else if r.ran {
                self.ran += 1;
            } else {
                self.streak.0 += 1;
                self.streak.1 = self.streak.1.max(self.streak.0);
                if let Some(n) = self.outs.get_mut(r.map as usize) {
                    *n += 1;
                }
            }
        }
        if out {
            self.worth += r.worth as u64;
            self.best = self.best.max(r.worth);
        }
        self.most = self.most.max(r.kills.len() as u32);
        for k in r.kills {
            if k.chief {
                if !self.chiefs.contains(&k.name) {
                    self.chiefs.push(k.name.clone());
                }
            } else if k.scav {
                self.scavs += 1;
            } else {
                self.players += 1;
            }
            self.heads += (k.part == Part::Head) as u32;
            if k.far > self.farthest.0 {
                self.farthest = (k.far, Some(k.with));
            }
            match self.with.iter_mut().find(|w| w.0 == k.with) {
                Some(w) => w.1 += 1,
                None => self.with.push((k.with, 1)),
            }
        }
    }

    fn with(&self, f: impl Fn(HandKind) -> bool) -> u32 {
        self.with.iter().filter(|w| f(HandKind::from_item(w.0))).map(|w| w.1).sum()
    }

    /// Anything they've done enough for since they last looked. How many are new.
    pub fn settle(&mut self, now: u64, who: &Who) -> usize {
        let new: Vec<_> = FEATS.iter().filter(|f| !self.has(f.id) && { let (n, of) = (f.how)(self, who); n >= of }).map(|f| (f.id.to_string(), now)).collect();
        let n = new.len();
        self.feats.extend(new);
        n
    }

    pub fn has(&self, id: &str) -> bool {
        self.feats.iter().any(|f| f.0 == id)
    }
}

/// The rest of what there is to know about somebody.
pub struct Who<'a> {
    pub out: u32,
    pub level: u32,
    pub hide: &'a Hideout,
    pub deals: &'a Dealings,
    pub jobs: &'a Jobs,
    pub skills: &'a Skills,
    pub guild: bool,
}

/// How many have ever done one, near enough.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rank {
    Common,
    Rare,
    Legend,
}

impl Rank {
    fn look(self) -> (&'static str, Color) {
        match self {
            Rank::Common => ("Common", Color::srgb(0.62, 0.65, 0.60)),
            Rank::Rare => ("Rare", Color::srgb(0.45, 0.63, 0.82)),
            Rank::Legend => ("Legendary", Color::srgb(0.90, 0.66, 0.28)),
        }
    }
}

pub struct Feat {
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    pub rank: Rank,
    /// How far they are with it, and how far there is to go.
    how: fn(&Record, &Who) -> (u32, u32),
}

const fn feat(id: &'static str, name: &'static str, what: &'static str, rank: Rank, how: fn(&Record, &Who) -> (u32, u32)) -> Feat {
    Feat { id, name, what, rank, how }
}

fn trusted(w: &Who) -> u32 {
    STALLS.iter().filter(|s| w.deals.trust(s.who) > TRUST.len()).count() as u32
}

use Rank::*;
pub const FEATS: &[Feat] = &[
    feat("out", "In One Piece", "Get out of a raid", Common, |_, w| (w.out, 1)),
    feat("scavs", "Pest Control", "Kill 25 scavs", Common, |r, _| (r.scavs, 25)),
    feat("player", "Nothing Personal", "Kill a rival", Common, |r, _| (r.players, 1)),
    feat("scav_out", "Nobody Special", "Get out as a scav", Common, |r, _| (r.scav.1, 1)),
    feat("worth", "Worth the Walk", "Bring out 10,000 notes' worth, all told", Common, |r, _| (r.worth.min(10_000) as u32, 10_000)),
    feat("build", "A Roof of Sorts", "Put five things in your hideout", Common, |_, w| (w.hide.up.iter().filter(|u| u.1 > 0).count() as u32, 5)),
    feat("jobs", "Does as Asked", "Finish five tasks for the traders", Common, |_, w| (w.jobs.finished(), 5)),
    feat("guild", "Strength in Numbers", "Join a guild, or start one", Common, |_, w| (w.guild as u32, 1)),
    feat("rowan", "Glutton for Punishment", "Finish one of Rowan's tasks", Common, |_, w| (w.deals.done as u32, 1)),
    feat("outs", "Regular", "Get out of 50 raids", Rare, |_, w| (w.out, 50)),
    feat("streak", "Charmed", "Get out of five raids in a row", Rare, |r, _| (r.streak.1, 5)),
    feat("far", "Long Division", "Kill somebody from 200 metres", Rare, |r, _| (r.farthest.0 as u32, 200)),
    feat("heads", "Above the Collar", "Kill 50 with shots to the head", Rare, |r, _| (r.heads, 50)),
    feat("players", "Occupational Hazard", "Kill 25 rivals", Rare, |r, _| (r.players, 25)),
    feat("chief", "Under New Management", "Kill a boss", Rare, |r, _| (r.chiefs.len() as u32, 1)),
    feat("most", "Busy Afternoon", "Kill eight in one raid", Rare, |r, _| (r.most, 8)),
    feat("best", "Heavy Pockets", "Bring 5,000 notes' worth out of one raid", Rare, |r, _| (r.best, 5_000)),
    feat("cities", "Season Ticket", "Get out of all eleven cities", Rare, |r, _| (r.outs.iter().filter(|n| **n > 0).count() as u32, CITIES as u32)),
    feat("trust", "First-Name Terms", "Have one trader trust you as far as they trust anybody", Rare, |_, w| (trusted(w), 1)),
    feat("skill", "Second Nature", "Take a skill as far as it goes", Rare, |_, w| (Skill::ALL.into_iter().filter(|s| w.skills.topped(*s)).count() as u32, 1)),
    feat("hours", "A Day's Work", "Spend 24 hours in raids", Rare, |r, _| ((r.secs / 3600) as u32, 24)),
    feat("guns", "Broad Tastes", "Kill with 12 different things", Rare, |r, _| (r.with.len() as u32, 12)),
    feat("pistol", "Sidearm", "Kill 20 with pistols", Rare, |r, _| (r.with(|h| h.is_handgun()), 20)),
    feat("blade", "Close Enough", "Kill somebody without firing a shot", Rare, |r, _| (r.with(|h| !h.is_gun()), 1)),
    feat("streak_15", "Untouchable", "Get out of fifteen raids in a row", Legend, |r, _| (r.streak.1, 15)),
    feat("far_400", "Different Postcode", "Kill somebody from 400 metres", Legend, |r, _| (r.farthest.0 as u32, 400)),
    feat("chiefs", "Nobody Left to Fear", "Kill the boss of every city", Legend, |r, _| (r.chiefs.len() as u32, CITIES as u32)),
    feat("palace", "Palace", "Build everything there is in your hideout, as good as it gets", Legend, |_, w| (Spot::ALL.into_iter().filter(|s| w.hide.level(*s) as usize >= s.steps().len()).count() as u32, Spot::ALL.len() as u32)),
    feat("rowan_all", "Rowan's Favourite", "Finish every one of Rowan's tasks", Legend, |_, w| (w.deals.done as u32, super::errands::TASKS.len() as u32)),
    feat("trust_all", "Everybody's Friend", "Have every trader trust you completely", Legend, |_, w| (trusted(w), STALLS.len() as u32)),
    feat("players_250", "Last One Standing", "Kill 250 rivals", Legend, |r, _| (r.players, 250)),
    feat("outs_500", "Part of the Furniture", "Get out of 500 raids", Legend, |_, w| (w.out, 500)),
    feat("million", "Seven Figures", "Bring out a million notes' worth, all told", Legend, |r, _| (r.worth.min(1_000_000) as u32, 1_000_000)),
    feat("level", "Old Hand", "Reach level 40", Legend, |_, w| (w.level, 40)),
];

pub fn name(id: &str) -> Option<&'static str> {
    FEATS.iter().find(|f| f.id == id).map(|f| f.name)
}

// --- the page

const LINE: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

fn text(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s.into()), fonts::regular(size), TextColor(c))
}

fn label(s: &str) -> impl Bundle {
    (Text::new(s.to_uppercase()), fonts::bold(12.0), LetterSpacing::Px(1.5), TextColor(ACCENT))
}

/// 12,345
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn share(n: u32, of: u32) -> String {
    if of == 0 { "-".into() } else { format!("{:.0}%", n as f32 / of as f32 * 100.0) }
}

fn spell(secs: u64) -> String {
    let (h, m) = (secs / 3600, secs / 60 % 60);
    if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}

/// Everything about you in figures, and what you've been given for it.
pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, hide: &Hideout, inv: &Inventory, portrait: Option<&crate::figure::Portrait>, up: Page, down: f32) {
    let r = &raids.record;
    let who = Who { out: raids.tally[1], level: level(raids.xp).0, hide, deals: &raids.deals, jobs: &raids.jobs, skills: &raids.skills, guild: raids.circle.guild.is_some() };
    root.spawn((Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::axes(px(48), px(26)), row_gap: px(14), ..default() }, BackgroundColor(Color::srgba(0.01, 0.012, 0.01, 0.88)))).with_children(|page| {
        page.spawn(Node { column_gap: px(6), flex_shrink: 0.0, align_items: AlignItems::End, ..default() }).with_children(|t| {
            for (to, s) in [(Page::Record(false), "OVERALL".to_string()), (Page::Record(true), format!("ACHIEVEMENTS  {}/{}", r.feats.len(), FEATS.len())), (Page::Table(default()), "EVERYBODY".to_string())] {
                let now = std::mem::discriminant(&to) == std::mem::discriminant(&up) && (to == up || matches!(to, Page::Table(_)));
                t.spawn((Node { border: UiRect::bottom(px(2)), ..default() }, BorderColor::all(if now { ACCENT } else { Color::NONE }))).with_children(|b| {
                    b.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Between(Tap::Open(to)), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE), Node { padding: UiRect::axes(px(20), px(6)), border: UiRect::all(px(1)), ..default() })).with_child((Text::new(s), fonts::title(26.0), LetterSpacing::Px(2.0), TextColor(if now { INK } else { DIM })));
                });
            }
        });
        page.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(28), ..default() }).with_children(|two| {
            match up {
                Page::Table(_) => super::table::page(two, raids),
                Page::Record(true) => all_feats(two, r, &who, raids.now(), down),
                _ => overall(two, raids, r, &who, inv, portrait),
            }
        });
        page.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|b| big_button(b, "BACK", Btn::Between(Tap::Shut)));
    });
}

fn overall(two: &mut ChildSpawnerCommands, raids: &Raids, r: &Record, who: &Who, inv: &Inventory, portrait: Option<&crate::figure::Portrait>) {
    let [went, out, _] = raids.tally;
    two.spawn(Node { width: px(430), flex_shrink: 0.0, position_type: PositionType::Relative, ..default() }).with_children(|p| {
        // (Clear of the tabs above and his name below, at the shape his picture's taken in.)
        p.spawn(Node { position_type: PositionType::Absolute, left: px(24), top: px(0), width: px(381), height: px(610), ..default() }).with_children(|f| crate::figure::show(f, portrait, Some(crate::menu::DARK)));
        p.spawn(Node { position_type: PositionType::Absolute, bottom: px(8), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
            c.spawn((Text::new(raids.name.to_uppercase()), fonts::title(34.0), LetterSpacing::Px(3.0), TextColor(INK)));
            let (l, into, of) = level(raids.xp);
            c.spawn(text(of.map_or(format!("Level {l}"), |of| format!("Level {l}, {} of {} to the next", grouped(into as u64), grouped(of as u64))), 14.0, DIM));
            if let Some(g) = &raids.circle.guild {
                c.spawn(text(format!("[{}] {}", g.tag, g.name), 14.0, ACCENT));
            }
        });
    });
    let mut best: Vec<_> = r.with.iter().collect();
    best.sort_by(|a, b| b.1.cmp(&a.1));
    let deaths = r.killed + r.missing;
    let kills = r.players + r.scavs + r.chiefs.len() as u32;
    let sheets: [(&str, Vec<(&str, String)>); 4] = [
        ("Raids", vec![
            ("Raids", grouped(went as u64)),
            ("Got out", format!("{}  ({})", grouped(out as u64), share(out, went))),
            ("Killed", grouped(r.killed as u64)),
            ("Left behind", grouped(r.missing as u64)),
            ("In and straight out", grouped(r.ran as u64)),
            ("In a row now", r.streak.0.to_string()),
            ("Best in a row", r.streak.1.to_string()),
            ("Time in raids", spell(r.secs)),
            ("On average", if went + r.scav.0 == 0 { "-".into() } else { spell(r.secs / (went + r.scav.0) as u64) }),
        ]),
        ("Fighting", vec![
            ("Rivals killed", grouped(r.players as u64)),
            ("Scavs killed", grouped(r.scavs as u64)),
            ("Bosses killed", format!("{} of {CITIES}", r.chiefs.len())),
            ("Kills to a death", if deaths == 0 { grouped(kills as u64) } else { format!("{:.1}", kills as f32 / deaths as f32) }),
            ("To the head", share(r.heads, kills)),
            ("Farthest", if r.farthest.0 > 0.0 { format!("{:.0} m", r.farthest.0) } else { "-".into() }),
            ("Most in one raid", r.most.to_string()),
        ]),
        ("What it's worth", vec![
            ("Brought out", format!("{} notes", grouped(r.worth))),
            ("Best raid", format!("{} notes", grouped(r.best as u64))),
            ("On you now", format!("{} notes", grouped(crate::raid::after::on_you(inv).iter().map(|i| i.id.value() * i.count as u32).sum::<u32>() as u64))),
            ("Tasks done", (who.jobs.finished() + who.deals.done as u32).to_string()),
        ]),
        ("As a scav", vec![
            ("Raids", grouped(r.scav.0 as u64)),
            ("Got out", format!("{}  ({})", grouped(r.scav.1 as u64), share(r.scav.1, r.scav.0))),
        ]),
    ];
    let [raid, fight, worth, scav] = sheets;
    for pair in [vec![raid, scav], vec![fight, worth]] {
        two.spawn(Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, row_gap: px(16), ..default() }).with_children(|col| {
            for (name, rows) in pair {
                col.spawn((Node { flex_direction: FlexDirection::Column, padding: UiRect::all(px(20)), row_gap: px(4), border: UiRect::all(px(1)), ..default() }, BackgroundColor(Color::srgba(0.03, 0.035, 0.03, 0.80)), BorderColor::all(LINE))).with_children(|p| {
                    p.spawn(label(name));
                    for (what, n) in rows {
                        p.spawn((Node { justify_content: JustifyContent::SpaceBetween, padding: UiRect::vertical(px(3)), border: UiRect::bottom(px(1)), ..default() }, BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.05)))).with_children(|r| {
                            r.spawn(text(what, 15.0, DIM));
                            r.spawn(text(n, 15.0, INK));
                        });
                    }
                    if name == "Fighting" && !best.is_empty() {
                        p.spawn(Node { column_gap: px(12), margin: UiRect::top(px(8)), ..default() }).with_children(|r| {
                            for (id, n) in best.iter().take(3) {
                                r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, flex_grow: 1.0, flex_basis: px(0), ..default() }).with_children(|c| {
                                    if let Some(img) = crate::icons::icon(*id) {
                                        c.spawn((ImageNode::new(img), Node { width: px(76), height: px(76), ..default() }));
                                    }
                                    c.spawn(text(format!("{}  {n}", id.def().short), 13.0, DIM));
                                });
                            }
                        });
                    }
                });
            }
        });
    }
}

fn all_feats(two: &mut ChildSpawnerCommands, r: &Record, who: &Who, now: u64, down: f32) {
    // What you have first, the newest at the top; then what you're nearest to.
    let when = |f: &Feat| r.feats.iter().find(|x| x.0 == f.id).map(|x| x.1);
    let mut all: Vec<(&Feat, Option<u64>, (u32, u32))> = FEATS.iter().map(|f| (f, when(f), (f.how)(r, who))).collect();
    let near = |a: &(u32, u32)| a.0.min(a.1) as f32 / a.1.max(1) as f32;
    all.sort_by(|a, b| b.1.cmp(&a.1).then(near(&b.2).total_cmp(&near(&a.2))));
    two.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { width: percent(100), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: px(10), row_gap: px(10), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| {
        for (f, got, (n, of)) in all {
            let (rank, col) = f.rank.look();
            let lit = got.is_some();
            p.spawn((Node { width: px(484), height: px(104), flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, padding: UiRect::axes(px(16), px(11)), border: UiRect::left(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if lit { 0.065 } else { 0.022 })), BorderColor::all(col.with_alpha(if lit { 1.0 } else { 0.25 })))).with_children(|c| {
                c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                    r.spawn((Text::new(f.name), fonts::with(&fonts::TITLE_MEDIUM, 21.0), LetterSpacing::Px(0.8), TextColor(if lit { INK } else { DIM })));
                    r.spawn(text(rank, 13.0, col.with_alpha(if lit { 1.0 } else { 0.55 })));
                });
                c.spawn(text(f.what, 14.0, DIM));
                match got {
                    Some(t) => _ = c.spawn(text(ago(now.saturating_sub(t)), 13.0, ACCENT)),
                    None => {
                        c.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|r| {
                            r.spawn((Node { flex_grow: 1.0, height: px(4), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)))).with_child((Node { width: percent(near(&(n, of)) * 100.0), height: percent(100), ..default() }, BackgroundColor(col.with_alpha(0.7))));
                            r.spawn(text(format!("{} / {}", grouped(n.min(of) as u64), grouped(of as u64)), 13.0, DIM));
                        });
                    }
                }
            });
        }
    });
}

fn ago(secs: u64) -> String {
    match secs {
        0..3600 => "Just now".into(),
        3600..86_400 => "Today".into(),
        86_400..172_800 => "Yesterday".into(),
        s => format!("{} days ago", s / 86_400),
    }
}

/// What the last raid was worth to it, for the pretend pages.
pub fn pretend(last: &Result) -> Record {
    let mut r = Record::default();
    for i in 0..9u32 {
        r.add(&Raid { end: if i % 4 == 2 { End::Killed } else { End::Out }, scav: i == 7, ran: false, map: (i % 5) as u8, secs: 1200 + i * 90, kills: &last.killed, worth: 1800 * (i + 1) });
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kill(scav: bool, chief: bool, with: ItemId, part: Part, far: f32) -> Kill {
        Kill { with, part, far, at: 9, ..Kill::of("Somebody", scav, chief) }
    }

    #[test]
    fn it_all_adds_up() {
        let mut r = Record::default();
        let kills = [kill(true, false, ItemId::Rifle, Part::Head, 30.0), kill(false, false, ItemId::Pistol, Part::Chest, 210.0), kill(true, true, ItemId::Rifle, Part::Chest, 8.0)];
        let raid = |end, scav, ran| Raid { end, scav, ran, map: 3, secs: 600, kills: &kills, worth: 900 };
        r.add(&raid(End::Never, false, false));
        assert_eq!(r, Record::default(), "a raid that never was doesn't count");
        r.add(&raid(End::Out, false, false));
        r.add(&raid(End::Out, false, false));
        assert!(r.streak == (2, 2) && r.outs[3] == 2 && r.worth == 1800 && r.best == 900 && r.most == 3);
        assert!((r.players, r.scavs, r.chiefs.len(), r.heads) == (2, 2, 1, 2) && r.farthest == (210.0, Some(ItemId::Pistol)));
        r.add(&raid(End::Out, false, true));
        assert!(r.streak == (2, 2) && r.ran == 1, "running straight out doesn't count for a streak, or against one");
        r.add(&raid(End::Killed, true, false));
        assert!(r.streak == (2, 2) && r.scav == (1, 0) && r.killed == 0, "nor does being a scav");
        r.add(&raid(End::Killed, false, false));
        assert!(r.streak == (0, 2) && r.killed == 1 && r.worth == 2700, "what you died with isn't brought out");
        assert_eq!(serde_json::from_str::<Record>(&serde_json::to_string(&r).unwrap()).unwrap(), r);
    }

    #[test]
    fn achievements_come_once_and_stay() {
        let (hide, deals, jobs, skills) = (Hideout::default(), Dealings::default(), Jobs::default(), Skills::default());
        let who = |out| Who { out, level: 1, hide: &hide, deals: &deals, jobs: &jobs, skills: &skills, guild: false };
        let mut r = Record::default();
        assert_eq!(r.settle(5, &who(0)), 0, "{:?}", r.feats);
        assert_eq!(r.settle(6, &who(1)), 1);
        assert!(r.has("out") && r.settle(7, &who(2)) == 0 && r.feats == [("out".to_string(), 6)]);
        r.streak.1 = 5;
        assert!(r.settle(8, &who(2)) == 1 && r.has("streak") && !r.has("streak_15"));
    }

    #[test]
    fn every_achievement_can_be_told_from_the_rest() {
        for (i, f) in FEATS.iter().enumerate() {
            assert!(FEATS[..i].iter().all(|g| g.id != f.id && g.name != f.name), "{}", f.id);
            assert!(name(f.id) == Some(f.name));
        }
        assert!(grouped(1_234_567) == "1,234,567" && grouped(12) == "12");
    }
}
