//! The Line: the story there is online, told a part at a time. Each is a job like any other (jobs.rs)
//! with somebody's telling of it before and after, and the last can go one of three ways. Its own page
//! has all you've been told so far.

#![allow(deprecated)]

use super::{
    Raids,
    after_page::{Page, Tap, sheet},
    jobs::{CORWIN, CRISPIN, Goal, Goal::*, Job, MAGDA, MARA, STRAND, TALLOW, TAM, Thing, VARLEY, Whom::*, job, kill_in},
    market::ROWAN,
};
use crate::{
    fonts,
    inventory_ui::Scroller,
    items::{ItemId, ItemId::*},
    menu::{ACCENT, Btn, DIM, INK, big_button},
    story::PEOPLE,
    trade,
};
use bevy::{prelude::*, text::LetterSpacing};

/// Among everybody's jobs they've numbers of their own, from here.
pub const FIRST: u8 = 200;
/// The last so many are ways it can end, and there's only one to be had.
const ENDINGS: usize = 3;

pub struct Part {
    pub job: Job,
    /// What's said when it's done.
    pub ends: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn part(who: u8, from: u32, name: &'static str, tells: &'static str, goals: &'static [Goal], ends: &'static str, notes: u32, xp: u32, gift: &'static [(ItemId, u16)]) -> Part {
    Part { job: job(who, from, name, tells, goals, notes, xp, gift), ends }
}

pub const PARTS: &[Part] = &[
    part(MARA, 1, "The name on the door", "Do you know whose place that is you're sleeping in? There's a name under the paint. A. Wray. She was the county surveyor. She came up my steps once with a broken wrist and wouldn't say how she'd got it. If there's anything left of her it'll be at Slagton. She used to leave things in churches.",
        &[See(0, 10), Out { n: 1, map: Some(0) }],
        "So it's empty, and somebody's been through it with a crowbar. Somebody in boots. I'd have left it alone, if they had.", 400, 900, &[(Medkit, 1), (FieldGlasses, 1)]),
    part(VARLEY, 2, "All to herself", "Ada Wray. I read other people's post for a living, once, and I never opened anything duller. She wrote to herself. Every month, care of the church on the harbour at Port Merrow. Nobody ever went to fetch them. Go and fetch them.",
        &[Fetch(1, 4, Thing::Letters)],
        "Eleven letters, and they all say the same thing. A date, a city, and a number in metres. That's not somebody going mad. That's somebody measuring.", 700, 1500, &[(Suppressor762, 1), (Ammo9Ap, 60)]),
    part(CRISPIN, 4, "Round numbers", "They're distances. I've done it on the back of a price list. She stood somewhere high in eleven cities, and drew a line round every one of them. Go and stand where she stood. Cinder Mast, and then the Coast Mast. Take your time. Look at what's inside it.",
        &[See(0, 9), See(1, 7)],
        "And it doesn't follow the walls, or the river, or anything you'd go round. It goes round nothing at all. Nobody draws that by accident.", 1100, 2400, &[(PrismSight, 1), (LongScope, 1)]),
    part(STRAND, 6, "What crosses", "You'll have noticed there's an edge. You go so far, and somebody you never see starts shooting. I gave that order for two years. Shoot what crosses. They told us it was a sickness, and I never met one man who'd had it. The order's still at the Palisade Mill with a seal on it. I'd like to know whose.",
        &[Fetch(3, 4, Thing::Seal)],
        "I've been looking at this for an hour. That isn't a doctor's seal. That's Supply.", 1700, 3600, &[(PlateCarrier, 1), (CompositeHelmet, 1)]),
    part(TALLOW, 8, "One side of the page", "Supply. I've done business with Supply. They don't shoot people over a sickness. They shoot people over stock. They did their sums in the Limewood Mill, up at Queenswell. There'll be a book. There's always a book.",
        &[Fetch(4, 4, Thing::Ledger), Clear(5, Scavs, 4, 4)],
        "Flour. Tinned meat. Penicillin. Ten years of it, for everybody. All of it going in, and not one page of it coming out. I've never seen a ledger with only the one side. It's made me feel quite ill.", 2400, 5000, &[(DocCase, 1), (GoldWatch, 1)]),
    part(MAGDA, 10, "Nights", "Flour goes in lorries. Lorries go through a gate. I did nine years of nights and I never saw one. So it went some other way. The Board Mill at Varnholt hasn't cut a board in years, and there's a recorder there somebody still changes the tape in. Bring me the tape. Leave them another, so they don't fret.",
        &[Fetch(5, 8, Thing::Tape), Leave(5, 8, TapeRecorder)],
        "They've got it marked down as pumps. I know pumps. That's a train. There's a railway under Varnholt, and it's running.", 3200, 6600, &[(ElectricMotor, 1), (GasCylinder, 1), (RaidPack, 1)]),
    part(MARA, 12, "You don't drown a town by accident", "They said Sallowmere was the weather. It had four pumps, and three of them stopped on the same night. You drown a town because there's a door in it. See what's left at the station. Then try the chapel, the one that's under water. She did leave things in churches.",
        &[See(6, 0), Fetch(6, 3, Thing::Photographs)],
        "That's her. That's the wrist, in the sling I put it in. There's a stair behind her, going down, with lights on. She doesn't look frightened. She looks furious.", 4000, 8400, &[(MedicPack, 1), (HawkPen, 2), (MendPen, 2)]),
    part(TAM, 15, "The ground hums", "There's a ring of stones over at Barrowgate. My grandfather wouldn't graze it, because he said the ground hummed. He wasn't a fanciful man. He once called a rainbow excessive. Go and stand in it. Then look in at St Wystan's, since we're all looking in churches.",
        &[See(9, 3), Fetch(9, 1, Thing::Plate)],
        "It's a map, cut in copper, and it's backwards. That's for printing. Eleven circles and a railway. You don't cut a plate if you only want the one copy.", 5000, 10500, &[(M1014, 1), (Ammo12gSlug, 60)]),
    part(ROWAN, 18, "Birches don't grow in lines", "At Charcoal End they do. I thought it was manners. It's warm air, coming up out of the ground, all winter, in rows. And there's a radio on the mast that nobody turned on. Listen to the trees first. They were here before the radio.",
        &[See(7, 5), Fetch(7, 1, Thing::Radio)],
        "It says eleven numbers. All night, over and over. And the last one's a little bit smaller every time. That isn't a message. It's somebody counting tins.", 6000, 12500, &[(PatrolScope, 1), (Ammo762x51Ap, 60)]),
    part(CORWIN, 21, "Something to hold", "I'd a cousin in Grindle. They ate the seed corn. Then they ate the horse. And you're telling me they were stood on top of it. No. Bring me something I can hold in my hand. There's a grating behind the church. Get it out from under there, and don't let anybody tell you not to.",
        &[Fetch(10, 0, Thing::Samples), Clear(6, Scavs, 10, 0)],
        "It's flour. It's perfectly good flour.", 7200, 15000, &[(Rpk, 1), (Mag545x45, 3), (Ammo545Ap, 90)]),
    part(CRISPIN, 24, "One minute, at nine", "There's a light on the tops above Harrock. Every night, at nine, for one minute. It's a surveyor's lamp. I know it is, because I sold it to her. It's at Windle. Knock before you go in.",
        &[Fetch(8, 4, Thing::Drawings), Out { n: 1, map: Some(8) }],
        "Nobody there. The flask was still warm. She's left you every drawing she ever made of it, folded up like the washing, and there's a note. \"I drew it. Somebody else can rub it out.\"", 8600, 18000, &[(NightGoggles, 1), (FarScope, 1)]),
    part(STRAND, 27, "Every door in the country", "There are eleven doors and there's one key that does for all of them. It hangs in St Orrin's Rest, over a grave with nobody in it, and the man who hung it there still commands at Fort Aldous. Get the one. See to the other. I'd do it myself, but I'd stop to talk to him.",
        &[Fetch(2, 4, Thing::Seal), kill_in(1, Bosses, 3)],
        "Right. That's every door in the country, in your coat pocket. Sit down a minute. The rest of us have been talking about what you ought to do, and we don't agree. So it's you.", 10000, 21000, &[(SiegeArmour, 1), (GoldBar, 1)]),
    // One of these.
    part(STRAND, 28, "Open the doors", "There are sixty men in that keep who'd sooner guard a bakery than a secret. Give me the drawings, and I'll give them an order they needn't be ashamed of. It won't be quiet and it won't be clean, but people will eat. I'll need the keep emptied of anybody who disagrees.",
        &[Clear(12, Anybody, 3, 0), kill_in(2, Bosses, 3), Leave(3, 0, Blueprints)],
        "The doors at Fort Aldous opened at ten past four this morning. We lost nine. There's a queue from the keep to the chapel, and nobody's pushing. They asked me who to thank, and I said I'd forgotten. You'll want to sleep.", 20000, 40000, &[(SiegeArmour, 1), (AssaultHelmet, 1), (M249, 1)]),
    part(VARLEY, 28, "Name your price", "You could do the right thing. People do. You can visit them, on Sundays, if you take flowers. Or there's a man who'll give you more than you can carry for a few sheets of paper, and nothing changes at all, except you. Leave them by the fountain. Don't count it there.",
        &[Leave(4, 0, Blueprints), Richer(60_000)],
        "Paid in full. The line's where it was. The queue for bread's where it was. And you'll never have to stand in it again. Don't look at me like that. I only held the door.", 60000, 30000, &[(GoldBar, 8), (TagCase, 1)]),
    part(MARA, 28, "Paste and a brush", "One copy's a secret. Eleven hundred copies is weather. We've the plate, and Tallow's found some ink, and he says he'll want it back. There's a church door in every city. Put it up where they queue. Then it isn't the Captain's and it isn't Varley's. It isn't even ours.",
        &[Leave(0, 10, WritingPaper), Leave(1, 8, WritingPaper), Leave(2, 0, WritingPaper), Leave(5, 7, WritingPaper), Leave(9, 0, WritingPaper), Leave(10, 0, WritingPaper)],
        "They were reading it out loud in Grindle by dinner time. A man in Queenswell's dug up his cellar with a spoon. It's been shot at and painted over and burnt, and every morning there's more of it. Somebody's left a flask on my step. It was still warm.", 24000, 45000, &[(MedCase, 1), (CoolBox, 1), (GoldBar, 3)]),
];

fn ends(n: usize) -> bool {
    n + ENDINGS >= PARTS.len()
}

/// Whether that part's there to be done by somebody who's done all that.
pub fn open(n: usize, done: &[u8]) -> bool {
    let has = |n: usize| done.contains(&(FIRST + n as u8));
    let before = if ends(n) { PARTS.len() - ENDINGS } else { n };
    (before == 0 || has(before - 1)) && !has(n) && !(ends(n) && (0..PARTS.len()).any(|k| ends(k) && has(k)))
}

/// A part by its number among the jobs.
pub fn find(n: u8) -> Option<usize> {
    n.checked_sub(FIRST).map(usize::from).filter(|n| *n < PARTS.len())
}

impl Raids {
    /// Parts of it that are on, by number, with whether they're done and only want seeing to.
    fn on(&self) -> Vec<(usize, bool)> {
        self.jobs.on.iter().filter_map(|o| Some((find(o.n?)?, o.ready()))).collect()
    }

    /// Something's to be had for it.
    pub fn told(&self) -> bool {
        self.on().iter().any(|o| o.1)
    }
}

const LINE: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);

fn text(s: impl Into<String>, size: f32, c: Color) -> impl Bundle {
    (Text::new(s.into()), fonts::regular(size), TextColor(c))
}

/// All of it so far, down the side, and the part that's picked.
pub fn page(root: &mut ChildSpawnerCommands, raids: &Raids, art: &AssetServer, picked: Option<u8>, down: f32) {
    let on = raids.on();
    let done: Vec<usize> = raids.jobs.done.iter().filter_map(|n| find(*n)).collect();
    // (Told in the order they come, and the end they chose last.)
    let mut known: Vec<usize> = done.iter().copied().chain(on.iter().map(|o| o.0)).collect();
    known.sort();
    known.dedup();
    let one = picked.map(usize::from).filter(|n| known.contains(n)).or(on.first().map(|o| o.0)).or(known.last().copied());
    let over = done.iter().any(|n| ends(*n));
    sheet(root, 1240.0, |p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexEnd, flex_shrink: 0.0, ..default() }).with_children(|r| {
            r.spawn((Text::new("THE LINE"), fonts::title(52.0), LetterSpacing::Px(4.0), TextColor(INK)));
            r.spawn(text(if over { "That's all of it. For now.".into() } else { format!("{} of {} parts told", done.len().min(PARTS.len() - ENDINGS), PARTS.len() - ENDINGS + 1) }, 16.0, DIM));
        });
        p.spawn(Node { column_gap: px(28), height: px(560), min_height: px(0), ..default() }).with_children(|r| {
            r.spawn((Node { width: px(330), flex_shrink: 0.0, flex_direction: FlexDirection::Column, row_gap: px(2), border: UiRect::right(px(1)), padding: UiRect::right(px(16)), ..default() }, BorderColor::all(LINE))).with_children(|c| {
                for n in &known {
                    let here = Some(*n) == one;
                    let ready = on.iter().any(|o| o.0 == *n && o.1);
                    let waits = !done.contains(n);
                    c.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, Btn::Between(Tap::Open(Page::Story(Some(*n as u8)))), Node { padding: UiRect::axes(px(12), px(8)), border: UiRect::left(px(3)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(8), ..default() }, crate::menu::Rests::one(here))).with_children(|b| {
                        b.spawn((text(PARTS[*n].job.name.clone().into_owned(), 16.0, if waits { INK } else { DIM }), Node { flex_shrink: 1.0, ..default() }));
                        if waits {
                            b.spawn((Text::new(if ready { "DONE" } else { "NOW" }), fonts::bold(11.0), TextColor(if ready { ACCENT } else { DIM })));
                        }
                    });
                }
                if on.is_empty() && !over {
                    let next = (0..PARTS.len()).find(|n| open(*n, &raids.jobs.done)).map_or(1, |n| PARTS[n].job.from);
                    c.spawn((text(format!("More at level {next}."), 14.0, DIM), Node { margin: UiRect::axes(px(15), px(8)), ..default() }));
                }
            });
            r.spawn((Scroller(5), ScrollPosition(Vec2::new(0.0, down)), Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, row_gap: px(14), overflow: Overflow::scroll_y(), ..default() })).with_children(|c| {
                let Some(n) = one else {
                    c.spawn(text("Nobody's told you anything yet.", 17.0, DIM));
                    return;
                };
                let part = &PARTS[n];
                let mut says = |who: u8, words: &str, small: &str| {
                    c.spawn(Node { column_gap: px(18), flex_shrink: 0.0, ..default() }).with_children(|r| {
                        r.spawn((ImageNode::new(art.load(trade::portrait(who as usize))), Node { width: px(104), height: px(104), flex_shrink: 0.0, ..default() }));
                        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), flex_shrink: 1.0, ..default() }).with_children(|t| {
                            t.spawn((Text::new(format!("{}{small}", PEOPLE[who as usize].name.to_uppercase())), fonts::bold(13.0), LetterSpacing::Px(1.5), TextColor(ACCENT)));
                            t.spawn((Text::new(words.to_string()), fonts::regular(17.0), TextColor(INK), Node { max_width: px(700), ..default() }));
                        });
                    });
                };
                // (What came of the last one's the way into this one.)
                let before = if ends(n) { PARTS.len() - ENDINGS } else { n };
                if let Some(b) = before.checked_sub(1).filter(|_| !done.contains(&n)) {
                    says(PARTS[b].job.who, PARTS[b].ends, "");
                }
                says(part.job.who, &part.job.says, "");
                if done.contains(&n) {
                    says(part.job.who, part.ends, ", AFTERWARDS");
                    return;
                }
                if let Some((i, o)) = raids.jobs.on.iter().enumerate().find(|(_, o)| o.n == Some(FIRST + n as u8)) {
                    let empty = crate::items::Grid::new(1, 1);
                    super::stall_page::wanted(c, i as u8, o, raids, raids.stash.as_ref().unwrap_or(&empty));
                }
                if ends(n) {
                    c.spawn(text("You can only do one of these. The others won't be asked again.", 15.0, DIM));
                }
            });
        });
    }, |p| big_button(p, "BACK", Btn::Between(Tap::Shut)));
}

#[cfg(test)]
mod tests {
    use super::{super::jobs::{Do, Jobs, Went}, *};
    use crate::items::Grid;

    #[test]
    fn its_told_from_one_end_to_one_of_three() {
        const NOW: u64 = 20_000 * 86_400;
        assert!(PARTS.len() + (FIRST as usize) < 256 && PARTS.windows(2).all(|w| w[0].job.from <= w[1].job.from));
        // It goes to every one of them.
        let went: std::collections::HashSet<u8> = PARTS.iter().flat_map(|p| p.job.goals.iter()).filter_map(|g| Some(g.spot()?.0)).collect();
        assert_eq!(went.len(), 11);
        let (mut j, mut stash) = (Jobs::default(), Grid::new(12, 200));
        for n in 0..PARTS.len() - ENDINGS {
            j.settle(NOW, 50, 7);
            let mine: Vec<u8> = j.on.iter().filter_map(|o| o.n.filter(|n| find(*n).is_some())).collect();
            assert_eq!(mine, [FIRST + n as u8], "one at a time");
            let i = j.on.iter().position(|o| o.n == Some(mine[0])).unwrap();
            j.on[i].got = j.on[i].job.goals.iter().map(|g| g.of()).collect();
            assert_eq!(j.collect(i as u8, &mut stash).unwrap().0, PARTS[n].job.who);
        }
        j.settle(NOW, 50, 7);
        let left = |j: &Jobs| j.on.iter().filter(|o| o.n.is_some_and(|n| find(n).is_some())).count();
        assert_eq!(left(&j), ENDINGS);
        let i = j.on.iter().rposition(|o| o.n.is_some_and(|n| find(n).is_some())).unwrap();
        j.on[i].got = j.on[i].job.goals.iter().map(|g| g.of()).collect();
        j.collect(i as u8, &mut stash).unwrap();
        j.settle(NOW, 50, 7);
        assert_eq!(left(&j), 0, "the others aren't asked again");
        assert_eq!(j.finished(), 0, "and none of it counts as a trader's own");
    }

    #[test]
    fn a_raid_gets_you_on_with_it() {
        let mut j = Jobs::default();
        j.settle(86_400, 1, 7);
        let i = j.on.iter().position(|o| o.n == Some(FIRST)).unwrap();
        assert_eq!(j.to_do(0).iter().filter(|g| **g == See(0, 10)).count(), 1);
        j.went(&Went { map: 0, kills: &[], by: Some(0), ran: false, worth: 5, secs: 700, did: &[See(0, 10)] });
        assert!(j.on[i].ready());
        assert!(matches!(Do::Collect(i as u8), Do::Collect(_)));
    }
}
