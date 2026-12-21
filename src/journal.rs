//! The journal: the map of Redmarch (M) and the task log (J).
//!
//! The map shows the eight territories, with the one you're in drawn in detail: relief, the
//! shelter, camps, Market Row, the people you've met, where your followed task wants you, and
//! you. The log lists open and finished tasks; click one to follow it on the HUD.

#![allow(deprecated)]

use crate::{
    UiMode, fonts,
    hud::font,
    items::Inventory,
    player::Player,
    settings::{Action, Binds},
    sky::DayClock,
    story::{self, Kind, Objective, PEOPLE, Status, Story},
    terrain::{HALF, Terrain},
};
use bevy::{prelude::*, text::LetterSpacing};

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.55);
const GOLD: Color = Color::srgb(0.93, 0.76, 0.36);
const DONE: Color = Color::srgb(0.55, 0.78, 0.45);
const RED: Color = Color::srgb(0.85, 0.25, 0.2);
const MAP: f32 = 600.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Map,
    Tasks,
}

#[derive(Resource, Default)]
struct Journal {
    tab: Tab,
    selected: Option<usize>,
    dirty: bool,
    relief: Option<Handle<Image>>,
}

#[derive(Component)]
struct JournalRoot;

#[derive(Component, Clone, Copy)]
enum JBtn {
    Tab(Tab),
    Task(usize),
    Follow(usize),
}

/// The territories, west to east roughly as the story runs east to west: (name, blurb, centre
/// on the overview in px, size in px).
const TERRITORIES: [(&str, &str, Vec2, Vec2); 8] = [
    ("Hollow Pines", "Forest round the old shelters. Market Row.", Vec2::new(430.0, 300.0), Vec2::new(120.0, 100.0)),
    ("Cinderbrook", "A burned river town and its mill.", Vec2::new(318.0, 360.0), Vec2::new(110.0, 84.0)),
    ("Ironreach Works", "Steelworks, rail yards, slag hills.", Vec2::new(330.0, 220.0), Vec2::new(116.0, 92.0)),
    ("Barrow Fields", "Farmland, grain silos, mass graves.", Vec2::new(200.0, 400.0), Vec2::new(120.0, 84.0)),
    ("Signal Hill", "The old radar station on the ridge.", Vec2::new(214.0, 150.0), Vec2::new(104.0, 92.0)),
    ("Fort Varn", "The Garrison's fortress city.", Vec2::new(186.0, 272.0), Vec2::new(116.0, 96.0)),
    ("Lowmere", "Flooded suburbs and the reservoir.", Vec2::new(80.0, 380.0), Vec2::new(104.0, 92.0)),
    ("Westgate", "The border crossing. Beyond it, the Respite.", Vec2::new(64.0, 210.0), Vec2::new(100.0, 120.0)),
];

pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Journal>().add_systems(Update, (keys, clicks, rebuild).chain());
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, binds: Res<Binds>, mut mode: ResMut<UiMode>, mut j: ResMut<Journal>, menu: Res<crate::menu::Menu>) {
    if !menu.started {
        return;
    }
    let map = binds.just_pressed(&keys, Action::Map);
    let log = binds.just_pressed(&keys, Action::Tasks);
    match *mode {
        UiMode::Play if map || log => {
            *mode = UiMode::Journal;
            j.tab = if map { Tab::Map } else { Tab::Tasks };
            j.dirty = true;
        }
        UiMode::Journal => {
            let want = if map { Some(Tab::Map) } else if log { Some(Tab::Tasks) } else { None };
            if keys.just_pressed(KeyCode::Escape) || want == Some(j.tab) {
                *mode = UiMode::Play;
                j.dirty = true;
            } else if let Some(t) = want {
                j.tab = t;
                j.dirty = true;
            }
        }
        _ => {}
    }
}

fn clicks(q: Query<(&Interaction, &JBtn), Changed<Interaction>>, mut j: ResMut<Journal>, mut story: ResMut<Story>) {
    for (i, b) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        match *b {
            JBtn::Tab(t) => j.tab = t,
            JBtn::Task(k) => j.selected = Some(k),
            JBtn::Follow(k) => {
                story.tracked = Some(k);
                story.rev += 1;
            }
        }
        j.dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mode: Res<UiMode>,
    mut j: ResMut<Journal>,
    story: Res<Story>,
    inv: Res<Inventory>,
    clock: Res<DayClock>,
    terrain: Res<Terrain>,
    mut images: ResMut<Assets<Image>>,
    player: Query<(&Player, &Transform)>,
    roots: Query<Entity, With<JournalRoot>>,
    mut last: Local<(bool, u32)>,
) {
    let open = *mode == UiMode::Journal;
    if !j.dirty && *last == (open, story.rev) {
        return;
    }
    *last = (open, story.rev);
    j.dirty = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    if !open {
        return;
    }
    if j.relief.is_none() {
        j.relief = Some(images.add(crate::minimap::bake_map(&terrain, 512)));
    }
    let relief = j.relief.clone().unwrap_or_default();
    let tab = j.tab;
    let (pos, yaw) = player.single().map(|(p, t)| (t.translation, p.yaw)).unwrap_or((Vec3::ZERO, 0.0));
    // Default selection: the followed task, else the first open one.
    if j.selected.is_none_or(|s| s >= story.defs.len() || story.status[s] == Status::Locked) {
        j.selected = story.tracked.or_else(|| (0..story.defs.len()).find(|i| story.status[*i] == Status::Active));
    }
    let selected = j.selected;
    commands
        .spawn((
            JournalRoot,
            GlobalZIndex(35),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::new(px(60), px(60), px(36), px(30)), row_gap: px(18), ..default() },
            BackgroundColor(Color::srgba(0.015, 0.018, 0.015, 0.95)),
        ))
        .with_children(|root| {
            // Header: where you are, the tabs, and how far along the story is.
            root.spawn(Node { align_items: AlignItems::End, column_gap: px(36), ..default() }).with_children(|h| {
                h.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                    t.spawn((Text::new("REDMARCH"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(5.0), TextColor(GOLD)));
                    t.spawn((Text::new("HOLLOW PINES"), fonts::title(44.0), LetterSpacing::Px(3.0), TextColor(INK)));
                });
                for (label, t) in [("MAP  (M)", Tab::Map), ("TASKS  (J)", Tab::Tasks)] {
                    h.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, JBtn::Tab(t), Node { padding: UiRect::new(px(4), px(4), px(4), px(6)), border: UiRect::bottom(px(2)), margin: UiRect::bottom(px(6)), ..default() }, BorderColor::all(if t == tab { GOLD } else { Color::NONE })))
                        .with_child((Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 24.0), LetterSpacing::Px(3.0), TextColor(if t == tab { INK } else { DIM })));
                }
                let (md, mt) = story.counts(Kind::Main);
                let (sd, st) = story.counts(Kind::Side);
                h.spawn(Node { flex_grow: 1.0, ..default() });
                h.spawn((Text::new(format!("Main tasks  {md} / {mt}        Side tasks  {sd} / {st}        Day {}", clock.day)), font(15.0), TextColor(DIM), Node { margin: UiRect::bottom(px(10)), ..default() }));
            });
            match tab {
                Tab::Map => map_tab(root, &story, &inv, &clock, relief, pos, yaw),
                Tab::Tasks => tasks_tab(root, &story, &inv, &clock, selected),
            }
            root.spawn((Text::new("Esc or the same key closes"), font(12.0), TextColor(DIM)));
        });
}

/// World (x, z) to a point on the detailed map, in px.
fn to_px(x: f32, z: f32) -> Vec2 {
    Vec2::new((x + HALF) / (HALF * 2.0) * MAP, (z + HALF) / (HALF * 2.0) * MAP)
}

fn dot(p: &mut ChildSpawnerCommands, at: Vec2, size: f32, color: Color, round: bool) {
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(at.x - size * 0.5), top: px(at.y - size * 0.5), width: px(size), height: px(size), border_radius: if round { BorderRadius::MAX } else { BorderRadius::ZERO }, border: UiRect::all(px(1)), ..default() },
        BackgroundColor(color),
        BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    ));
}

fn label(p: &mut ChildSpawnerCommands, at: Vec2, text: &str, size: f32, color: Color) {
    p.spawn((Text::new(text), font(size), TextColor(color), TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }, Node { position_type: PositionType::Absolute, left: px(at.x + 8.0), top: px(at.y - size * 0.7), ..default() }));
}

fn map_tab(root: &mut ChildSpawnerCommands, story: &Story, inv: &Inventory, clock: &DayClock, relief: Handle<Image>, pos: Vec3, yaw: f32) {
    root.spawn(Node { column_gap: px(40), flex_grow: 1.0, ..default() }).with_children(|row| {
        // Hollow Pines in detail.
        row.spawn((Node { width: px(MAP), height: px(MAP), border: UiRect::all(px(1)), overflow: Overflow::clip(), ..default() }, BorderColor::all(Color::srgba(0.86, 0.84, 0.76, 0.4))))
            .with_children(|m| {
                m.spawn((ImageNode::new(relief), Node { position_type: PositionType::Absolute, width: px(MAP), height: px(MAP), ..default() }));
                // Places.
                let s = crate::shelter::DOOR;
                dot(m, to_px(s.x, s.y), 10.0, Color::srgb(0.35, 0.7, 1.0), false);
                label(m, to_px(s.x, s.y), "Shelter", 14.0, INK);
                label(m, to_px(crate::street::X0 + 18.0, crate::street::ROAD_Z + 16.0), "MARKET ROW", 15.0, INK);
                for v in crate::village::VILLAGES.iter() {
                    label(m, to_px(v.centre.x - 8.0, v.centre.y - 22.0), v.name, 15.0, INK);
                }
                label(m, to_px(crate::terrain::LAKE.x - 14.0, crate::terrain::LAKE.y - 6.0), "The lake", 14.0, INK.with_alpha(0.8));
                for c in [Vec2::new(-95.0, 70.0), Vec2::new(112.0, 92.0), Vec2::new(-70.0, -112.0)] {
                    dot(m, to_px(c.x, c.y), 9.0, RED, true);
                    label(m, to_px(c.x, c.y), "Scav camp", 13.0, RED);
                }
                for p in PEOPLE.iter() {
                    dot(m, to_px(p.at.x, p.at.y), 11.0, GOLD, true);
                    label(m, to_px(p.at.x, p.at.y), &format!("{}'s camp", p.name), 14.0, GOLD);
                }
                // Where the followed task wants you.
                if let Some(i) = story.tracked {
                    for (k, o) in story.defs[i].objectives.iter().enumerate() {
                        if story.met(i, k, inv, clock.day) {
                            continue;
                        }
                        let target = match o {
                            Objective::Reach { x, z, r, .. } => Some((*x, *z, *r)),
                            Objective::Kill { near: Some(n), .. } | Objective::Search { near: Some(n), .. } => Some(*n),
                            _ => None,
                        };
                        if let Some((x, z, r)) = target {
                            let c = to_px(x, z);
                            let rad = (r / (HALF * 2.0) * MAP).max(9.0);
                            m.spawn((
                                Node { position_type: PositionType::Absolute, left: px(c.x - rad), top: px(c.y - rad), width: px(rad * 2.0), height: px(rad * 2.0), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() },
                                BorderColor::all(GOLD),
                                BackgroundColor(Color::srgba(0.93, 0.76, 0.36, 0.12)),
                            ));
                        }
                    }
                }
                // You.
                let me = to_px(pos.x, pos.z);
                m.spawn((
                    Node { position_type: PositionType::Absolute, left: px(me.x - 6.0), top: px(me.y - 9.0), width: px(12), height: px(18), ..default() },
                    UiTransform::from_rotation(Rot2::radians(-yaw)),
                ))
                .with_children(|a| {
                    a.spawn((Node { position_type: PositionType::Absolute, left: px(4), top: px(0), width: px(4), height: px(8), ..default() }, BackgroundColor(Color::WHITE)));
                    a.spawn((Node { position_type: PositionType::Absolute, left: px(0), top: px(7), width: px(12), height: px(11), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::WHITE)));
                });
                // Name yourself only where it won't sit on a camp's label.
                if PEOPLE.iter().all(|p| p.at.distance(Vec2::new(pos.x, pos.z)) > 24.0) {
                    label(m, me + Vec2::new(-20.0, 24.0), "You", 14.0, Color::WHITE);
                }
                m.spawn((Text::new("N"), fonts::title(20.0), TextColor(INK), Node { position_type: PositionType::Absolute, left: px(MAP * 0.5 - 5.0), top: px(6), ..default() }));
            });
        // All of Redmarch.
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(10), ..default() }).with_children(|col| {
            col.spawn((Text::new("THE EIGHT TERRITORIES"), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
            col.spawn((Node { width: px(520), height: px(470), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(|o| {
                // The way west, out to the Respite.
                o.spawn((Text::new("< THE RESPITE"), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(2.0), TextColor(DONE), Node { position_type: PositionType::Absolute, left: px(2), top: px(130), ..default() }));
                for (n, (name, blurb, c, size)) in TERRITORIES.iter().enumerate() {
                    let here = n == 0;
                    o.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(c.x - size.x * 0.5),
                            top: px(c.y - size.y * 0.5),
                            width: px(size.x),
                            height: px(size.y),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::End,
                            padding: UiRect::all(px(7)),
                            border: UiRect::all(px(if here { 2.0 } else { 1.0 })),
                            ..default()
                        },
                        BorderColor::all(if here { GOLD } else { Color::srgba(0.86, 0.84, 0.76, 0.25) }),
                        BackgroundColor(if here { Color::srgba(0.93, 0.76, 0.36, 0.12) } else { Color::srgba(0.0, 0.0, 0.0, 0.35) }),
                    ))
                    .with_children(|t| {
                        t.spawn((Text::new(format!("{}", n + 1)), fonts::title(14.0), TextColor(if here { GOLD } else { DIM })));
                        t.spawn((Text::new(name.to_uppercase()), fonts::title(17.0), LetterSpacing::Px(1.0), TextColor(if here { INK } else { DIM })));
                        if here {
                            t.spawn((Text::new("YOU ARE HERE"), font(10.0), TextColor(GOLD)));
                        }
                    });
                    let _ = blurb;
                }
            });
            for (n, (name, blurb, ..)) in TERRITORIES.iter().enumerate() {
                let state = if n == 0 { "" } else { "  (not reachable yet)" };
                col.spawn((Text::new(format!("{}  {}: {}{state}", n + 1, name, blurb)), font(13.0), TextColor(if n == 0 { INK } else { DIM })));
            }
        });
    });
}

fn tasks_tab(root: &mut ChildSpawnerCommands, story: &Story, inv: &Inventory, clock: &DayClock, selected: Option<usize>) {
    root.spawn(Node { column_gap: px(40), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|row| {
        // The list.
        row.spawn(Node { width: px(470), flex_direction: FlexDirection::Column, row_gap: px(2), overflow: Overflow::scroll_y(), ..default() }).with_children(|list| {
            let groups: [(&str, Box<dyn Fn(usize) -> bool>); 4] = [
                ("MAIN TASKS", Box::new(|i: usize| story.status[i] == Status::Active && story.defs[i].kind == Kind::Main)),
                ("SIDE TASKS", Box::new(|i: usize| story.status[i] == Status::Active && story.defs[i].kind == Kind::Side)),
                ("OFFERED", Box::new(|i: usize| story.status[i] == Status::Available && !story.defs[i].giver.is_empty())),
                ("FINISHED", Box::new(|i: usize| story.status[i] == Status::Done)),
            ];
            for (title, f) in groups.iter() {
                let items: Vec<usize> = (0..story.defs.len()).filter(|i| f(*i)).collect();
                if items.is_empty() {
                    continue;
                }
                list.spawn((Text::new(*title), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(3.0), TextColor(GOLD), Node { margin: UiRect::new(px(0), px(0), px(12), px(4)), ..default() }));
                for i in items {
                    let d = &story.defs[i];
                    let is_sel = selected == Some(i);
                    let followed = story.tracked == Some(i);
                    let status = story.status[i];
                    let colour = match status {
                        Status::Done => DONE.with_alpha(0.7),
                        Status::Available => DIM,
                        _ if story.ready(i, inv, clock.day) => DONE,
                        _ => INK,
                    };
                    let mut text = d.title.clone();
                    if status == Status::Available {
                        text = format!("{}  (ask {})", d.title, story::name_of(&d.giver));
                    } else if followed {
                        text = format!("{}  [following]", d.title);
                    }
                    list.spawn((
                        Interaction::default(),
                        bevy::ui::FocusPolicy::Block,
                        JBtn::Task(i),
                        Node { padding: UiRect::axes(px(10), px(5)), border: UiRect::left(px(2)), ..default() },
                        BorderColor::all(if is_sel { GOLD } else { Color::NONE }),
                        BackgroundColor(if is_sel { Color::srgba(1.0, 1.0, 1.0, 0.06) } else { Color::NONE }),
                    ))
                    .with_child((Text::new(text), font(16.0), TextColor(colour)));
                }
            }
        });
        // The selected task.
        row.spawn(Node { flex_grow: 1.0, max_width: px(760), flex_direction: FlexDirection::Column, row_gap: px(8), ..default() }).with_children(|p| {
            let Some(i) = selected else {
                p.spawn((Text::new("No open tasks. Talk to the people you find; some of them need help."), font(17.0), TextColor(DIM)));
                return;
            };
            let d = &story.defs[i];
            let tag = if d.kind == Kind::Main { "MAIN TASK" } else { "SIDE TASK" };
            let from = match story::name_of(&d.giver) {
                "" => String::new(),
                n => format!("   /   FROM {}", n.to_uppercase()),
            };
            p.spawn((Text::new(format!("{tag}{from}")), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
            p.spawn((Text::new(d.title.to_uppercase()), fonts::title(46.0), LetterSpacing::Px(2.0), TextColor(INK)));
            p.spawn((Text::new(&d.brief), fonts::regular(18.0), TextColor(INK.with_alpha(0.85)), Node { margin: UiRect::bottom(px(10)), ..default() }));
            for (k, o) in d.objectives.iter().enumerate() {
                let (a, b) = story.count(i, k, inv, clock.day);
                let done = story.status[i] == Status::Done || story.met(i, k, inv, clock.day);
                let tail = if b > 1 && story.status[i] == Status::Active { format!("  {a}/{b}") } else { String::new() };
                p.spawn((Text::new(format!("{}  {}{tail}", if done { "+" } else { "-" }, o.text(d.contact()))), font(17.0), TextColor(if done { DONE } else { INK })));
            }
            if story.status[i] == Status::Active {
                if let Some(c) = d.contact() {
                    if story.ready(i, inv, clock.day) {
                        p.spawn((Text::new(format!("Ready: go back to {}.", story::name_of(c))), font(16.0), TextColor(DONE)));
                    }
                }
            }
            if !d.rewards.is_empty() {
                let r: Vec<String> = d.rewards.iter().map(|(id, n)| if *n == 1 { id.def().name.to_string() } else { format!("{n} x {}", id.def().name) }).collect();
                p.spawn((Text::new(format!("Reward:  {}", r.join(",  "))), font(16.0), TextColor(GOLD), Node { margin: UiRect::top(px(8)), ..default() }));
            }
            if story.status[i] == Status::Active && story.tracked != Some(i) {
                p.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, JBtn::Follow(i), Node { padding: UiRect::axes(px(16), px(7)), border: UiRect::all(px(1)), margin: UiRect::top(px(12)), align_self: AlignSelf::Start, ..default() }, BorderColor::all(GOLD)))
                    .with_child((Text::new("FOLLOW ON HUD"), fonts::with(&fonts::TITLE_MEDIUM, 19.0), LetterSpacing::Px(2.0), TextColor(INK)));
            }
        });
    });
}
