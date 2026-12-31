//! The journal: the map of Redmarch (M), the task log (J) and your skills.
//!
//! The map shows the twelve territories, with the one you're in drawn in detail (minimap.rs): roll the
//! wheel to go in, drag to move about, click to put up a mark of your own. The log lists open and finished tasks; click one to follow it on the HUD.

#![allow(deprecated)]

use crate::{
    factions::{Crests, Naming, Ties},
    UiMode, fonts,
    hud::font,
    items::Inventory,
    player::Player,
    settings::{Action, Binds},
    level::Level,
    skills::{self, Group, Skill, Skills},
    sky::DayClock,
    story::{self, Kind, Status, Story},
    terrain::HALF,
};
use bevy::{prelude::*, text::LetterSpacing, ui::RelativeCursorPosition};

const INK: Color = Color::srgb(0.9, 0.88, 0.8);
const DIM: Color = Color::srgba(0.86, 0.84, 0.76, 0.55);
const GOLD: Color = Color::srgb(0.93, 0.76, 0.36);
const DONE: Color = Color::srgb(0.55, 0.78, 0.45);
const MAP: f32 = 690.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Map,
    Tasks,
    Skills,
    Factions,
}

#[derive(Resource, Default)]
pub struct Journal {
    tab: Tab,
    selected: Option<usize>,
    /// The skill being read about.
    skill: Option<Skill>,
    dirty: bool,
    /// What the map shows: the middle, and metres to a pixel. None, all of it.
    view: Option<(Vec2, f32)>,
    /// Where to take it when it next opens.
    jump: Option<(Vec2, f32)>,
}

/// The big map's scale bar, and what the mouse is over.
#[derive(Component)]
struct ScaleBar(bool);
#[derive(Component)]
struct Under;

impl Journal {
    /// Open the map at a place, so many metres to a pixel.
    pub fn show_map(&mut self, view: Option<(Vec2, f32)>) {
        self.jump = view;
        self.open_at(Tab::Map);
    }

    /// Something it shows has changed.
    pub fn stale(&mut self) {
        self.dirty = true;
    }

    /// Have it show `tab` when it next opens.
    pub fn open_at(&mut self, tab: Tab) {
        self.tab = tab;
        self.dirty = true;
    }
}

#[derive(Component)]
struct JournalRoot;

#[derive(Component, Clone, Copy)]
enum JBtn {
    Tab(Tab),
    Task(usize),
    Follow(usize),
    Skill(Skill),
}


pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Journal>().add_systems(Update, (keys, clicks, rebuild, pointed_at).chain()).add_systems(Update, explore.after(rebuild));
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, binds: Res<Binds>, mut mode: ResMut<UiMode>, mut j: ResMut<Journal>, menu: Res<crate::menu::Menu>, (naming, kept, raids): (Res<Naming>, Res<crate::save::Kept>, Res<crate::raid::Raids>)) {
    // (Nor while a name's being typed.)
    if !(menu.started || kept.online && menu.screen == crate::menu::Screen::None) || naming.0.is_some() {
        return;
    }
    // (There's no map of a hideout.)
    let map = binds.just_pressed(&keys, Action::Map) && (!kept.online || raids.inside);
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
            JBtn::Skill(_) => continue,
        }
        j.dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mode: Res<UiMode>,
    mut j: ResMut<Journal>,
    (story, skills, level, kept, raids, scrolls): (Res<Story>, Res<Skills>, Res<Level>, Res<crate::save::Kept>, Res<crate::raid::Raids>, Res<crate::inventory_ui::Scrolls>),
    inv: Res<Inventory>,
    clock: Res<DayClock>,
    player: Query<&Transform, With<Player>>,
    (sheets, mut materials): (Res<crate::minimap::Sheets>, ResMut<Assets<crate::minimap::MapMaterial>>),
    roots: Query<Entity, With<JournalRoot>>,
    (ties, naming, mut images, mut crests): (Res<Ties>, Res<Naming>, ResMut<Assets<Image>>, ResMut<Crests>),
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
    let online = kept.online;
    if online && (j.tab == Tab::Factions || j.tab == Tab::Map && !raids.inside) {
        j.tab = Tab::Tasks;
    }
    let tab = j.tab;
    let me = player.single().map_or(Vec2::ZERO, |t| t.translation.xz());
    let (at, mpp) = j.jump.take().or(j.view).unwrap_or((me, 2.0));
    let pane = crate::minimap::Pane { size: Vec2::splat(MAP), at, mpp, turn: 0.0, round: false, big: true };
    // Default selection: the followed task, else the first open one.
    if j.selected.is_none_or(|s| s >= story.defs.len() || story.status[s] == Status::Locked) {
        j.selected = story.tracked.or_else(|| (0..story.defs.len()).find(|i| story.status[*i] == Status::Active));
    }
    let selected = j.selected;
    // To begin with, whatever you've practised most.
    let chosen = j.skill.or_else(|| Skill::ALL.into_iter().max_by(|a, b| skills.0[*a as usize].total_cmp(&skills.0[*b as usize])).filter(|s| skills.0[*s as usize] > 0.0));
    commands
        .spawn((
            JournalRoot,
            crate::menu::KeepShown,
            GlobalZIndex(35),
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, padding: UiRect::new(px(60), px(60), px(36), px(30)), row_gap: px(18), ..default() },
            BackgroundColor(Color::srgba(0.015, 0.018, 0.015, 0.95)),
        ))
        .with_children(|root| {
            // Header: where you are, the tabs, and how far along the story is.
            root.spawn(Node { align_items: AlignItems::End, column_gap: px(36), ..default() }).with_children(|h| {
                h.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                    t.spawn((Text::new("REDMARCH"), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(5.0), TextColor(GOLD)));
                    let place = if online && !raids.inside { raids.name.as_str() } else { crate::region::REGION.lands[crate::region::REGION.land_at(me)].name };
                    t.spawn((Text::new(place.to_uppercase()), fonts::title(44.0), LetterSpacing::Px(3.0), TextColor(INK)));
                });
                for (label, t) in [("MAP  (M)", Tab::Map), ("TASKS  (J)", Tab::Tasks), ("SKILLS AND LEVEL", Tab::Skills), ("FACTIONS", Tab::Factions)].into_iter().filter(|(_, t)| !online || !(*t == Tab::Factions || *t == Tab::Map && !raids.inside)) {
                    h.spawn((Interaction::default(), bevy::ui::FocusPolicy::Block, JBtn::Tab(t), Node { padding: UiRect::new(px(4), px(4), px(4), px(6)), border: UiRect::bottom(px(2)), margin: UiRect::bottom(px(6)), ..default() }, BorderColor::all(if t == tab { GOLD } else { Color::NONE })))
                        .with_child((Text::new(label), fonts::with(&fonts::TITLE_MEDIUM, 24.0), LetterSpacing::Px(3.0), TextColor(if t == tab { INK } else { DIM })));
                }
                let (md, mt) = story.counts(Kind::Main);
                let (sd, st) = story.counts(Kind::Side);
                h.spawn(Node { flex_grow: 1.0, ..default() });
                let sum = if online { format!("Tasks done  {}", raids.tasks_done()) } else { format!("Main tasks  {md} / {mt}        Side tasks  {sd} / {st}        Day {}", clock.day) };
                h.spawn((Text::new(sum), font(15.0), TextColor(DIM), Node { margin: UiRect::bottom(px(10)), ..default() }));
            });
            match tab {
                Tab::Map => map_tab(root, pane, &sheets, &mut materials, me),
                Tab::Tasks if online => crate::raid::stall_page::mine(root, &raids, scrolls.0[5]),
                Tab::Tasks => tasks_tab(root, &story, &inv, &clock, selected),
                Tab::Skills => skills_tab(root, &skills, &level, chosen),
                Tab::Factions => crate::factions::page(root, &ties, &naming, &mut images, &mut crests, clock.now()),
            }
            let help = if tab == Tab::Map { "Wheel: closer and further.   Drag: move about.   Click: put up a mark, or take one down.   Esc or the same key closes" } else { "Esc or the same key closes" };
            root.spawn((Text::new(help), font(12.0), TextColor(DIM)));
        });
}

/// Zoom, drag and mark the big map.
#[allow(clippy::too_many_arguments)]
fn explore(
    mut j: ResMut<Journal>,
    mut flags: ResMut<crate::minimap::Flags>,
    buttons: Res<ButtonInput<MouseButton>>,
    scroll: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    player: Query<&Transform, With<Player>>,
    mut panes: Query<(&mut crate::minimap::Pane, &RelativeCursorPosition)>,
    mut bars: Query<(&ScaleBar, &mut Node, Option<&mut Text>), Without<Under>>,
    mut under: Query<&mut Text, With<Under>>,
    mut held: Local<Option<(Vec2, Vec2, bool)>>,
) {
    let Ok((mut pane, cursor)) = panes.single_mut() else {
        *held = None;
        return;
    };
    let q = cursor.normalized.map(|n| n * pane.size);
    if let Some(q) = q.filter(|_| cursor.cursor_over()) {
        if scroll.delta.y != 0.0 {
            // What's under the mouse stays under it.
            let was = pane.ground(q);
            let (near, far) = crate::minimap::big_zoom(pane.size.x);
            pane.mpp = (pane.mpp * 1.22f32.powf(-scroll.delta.y.clamp(-3.0, 3.0))).clamp(near, far);
            let now = pane.ground(q);
            pane.at += was - now;
        }
        if buttons.just_pressed(MouseButton::Left) {
            *held = Some((q, pane.at, false));
        }
    }
    if let (Some(h), Some(q)) = (held.as_mut(), q) {
        h.2 |= h.0.distance(q) > 5.0;
        if h.2 {
            pane.at = h.1 - (q - h.0) * pane.mpp;
        } else if buttons.just_released(MouseButton::Left) {
            flags.toggle(pane.ground(q), 13.0 * pane.mpp);
        }
    }
    if !buttons.pressed(MouseButton::Left) {
        *held = None;
    }
    let room = (Vec2::splat(HALF) - pane.size * 0.5 * pane.mpp).max(Vec2::ZERO);
    pane.at = pane.at.clamp(-room, room);
    j.bypass_change_detection().view = Some((pane.at, pane.mpp));
    // The longest round distance that fits.
    let long = [1000.0, 500.0, 200.0, 100.0, 50.0, 20.0, 10.0].into_iter().find(|m| m / pane.mpp < 190.0).unwrap_or(10.0);
    for (bar, mut node, text) in &mut bars {
        if bar.0 {
            node.width = px(long / pane.mpp);
        } else if let Some(mut text) = text {
            let words = format!("{long:.0} m");
            if text.0 != words {
                text.0 = words;
            }
        }
    }
    if let (Ok(mut text), Ok(me)) = (under.single_mut(), player.single()) {
        let words = q.filter(|_| cursor.cursor_over()).map_or(String::new(), |q| {
            let g = pane.ground(q);
            format!("{}, {:.0} m from you", crate::minimap::place_name(g), g.distance(me.translation.xz()))
        });
        if text.0 != words {
            text.0 = words;
        }
    }
}

fn map_tab(root: &mut ChildSpawnerCommands, pane: crate::minimap::Pane, sheets: &crate::minimap::Sheets, materials: &mut Assets<crate::minimap::MapMaterial>, me: Vec2) {
    let (lands, at) = (&crate::region::REGION.lands, crate::region::REGION.land_at(me));
    root.spawn(Node { column_gap: px(40), flex_grow: 1.0, ..default() }).with_children(|row| {
        // Hollow Pines in detail.
        row.spawn(Node { width: px(MAP), height: px(MAP), flex_shrink: 0.0, ..default() }).with_children(|m| {
            crate::minimap::spawn_pane(m, pane, sheets, materials, RelativeCursorPosition::default());
            let shadow = TextShadow { offset: Vec2::new(1.0, 1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.8) };
            m.spawn((Node { position_type: PositionType::Absolute, left: px(14), bottom: px(12), flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }, Pickable::IGNORE)).with_children(|s| {
                s.spawn((ScaleBar(false), Text::new(""), font(12.0), TextColor(INK), shadow, Node::default()));
                s.spawn((ScaleBar(true), Node { height: px(5), border: UiRect::new(px(2), px(2), px(0), px(2)), ..default() }, BorderColor::all(INK)));
            });
            m.spawn((Under, Text::new(""), font(13.0), TextColor(INK), shadow, Node { position_type: PositionType::Absolute, right: px(14), bottom: px(11), ..default() }));
            m.spawn((Text::new("N"), fonts::title(20.0), TextColor(INK), shadow, Node { position_type: PositionType::Absolute, left: px(MAP * 0.5 - 5.0), top: px(6), ..default() }));
        });
        // All of Redmarch.
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(10), ..default() }).with_children(|col| {
            col.spawn((Text::new("THE TWELVE TERRITORIES"), fonts::with(&fonts::TITLE_MEDIUM, 18.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
            col.spawn((Node { width: px(710), height: px(424), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02)))).with_children(|o| {
                // The way west, out to the Respite.
                o.spawn((Text::new("< THE RESPITE"), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(2.0), TextColor(DONE), Node { position_type: PositionType::Absolute, left: px(12), top: px(118), ..default() }));
                for (n, land) in lands.iter().enumerate() {
                    let (here, c, size) = (n == at, Vec2::new(355.0, 212.0) + land.at / HALF * Vec2::new(312.0, 206.0), Vec2::new(150.0, 62.0));
                    o.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(c.x - size.x * 0.5),
                            top: px(c.y - size.y * 0.5),
                            width: px(size.x),
                            height: px(size.y),
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::End,
                            padding: UiRect::axes(px(8), px(5)),
                            border: UiRect::all(px(if here { 2.0 } else { 1.0 })),
                            ..default()
                        },
                        BorderColor::all(if here { GOLD } else { Color::srgba(0.86, 0.84, 0.76, 0.25) }),
                        BackgroundColor(if here { Color::srgba(0.93, 0.76, 0.36, 0.12) } else { Color::srgba(0.0, 0.0, 0.0, 0.35) }),
                    ))
                    .with_children(|t| {
                        t.spawn((Text::new(format!("{}{}", n + 1, if here { "   YOU ARE HERE" } else { "" })), fonts::title(13.0), LetterSpacing::Px(1.0), TextColor(if here { GOLD } else { DIM })));
                        t.spawn((Text::new(land.name.to_uppercase()), fonts::title(17.0), LetterSpacing::Px(1.0), TextColor(if here { INK } else { DIM })));
                    });
                }
            });
            col.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|list| {
                for (n, land) in lands.iter().enumerate() {
                    list.spawn((Text::new(format!("{}  {}: {}", n + 1, land.name, land.about)), font(13.0), TextColor(if n == at { INK } else { DIM })));
                }
            });
        });
    });
}

const LINE: Color = Color::srgba(0.86, 0.84, 0.76, 0.12);

/// Where the skill under the mouse is explained.
#[derive(Component)]
struct Detail;

/// How far you've come down the left: your level, what the next ones open, and the sum of it all.
/// Beside it every skill as a tile, in its group, and the one you point at explained underneath.
fn skills_tab(root: &mut ChildSpawnerCommands, skills: &Skills, level: &Level, chosen: Option<Skill>) {
    root.spawn(Node { column_gap: px(36), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|row| {
        row.spawn(Node { width: px(336), flex_direction: FlexDirection::Column, row_gap: px(9), flex_shrink: 0.0, ..default() }).with_children(|c| you(c, level));
        row.spawn(Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: px(8), ..default() }).with_children(|c| {
            for g in Group::ALL {
                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }).with_children(|c| {
                    c.spawn((Text::new(g.name()), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
                    c.spawn(Node { column_gap: px(7), ..default() }).with_children(|r| {
                        for s in Skill::ALL.into_iter().filter(|s| s.group() == g) {
                            tile(r, s, skills);
                        }
                    });
                });
            }
            c.spawn((Detail, Node { flex_grow: 1.0, column_gap: px(18), padding: UiRect::all(px(14)), border: UiRect::all(px(1)), margin: UiRect::top(px(4)), ..default() }, BorderColor::all(LINE), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02))))
                .with_children(|d| explain(d, skills, chosen.unwrap_or(Skill::Endurance)));
        });
    });
}

/// Ten segments, one a rank; the one you're on fills as you practise.
fn pips(c: &mut ChildSpawnerCommands, skills: &Skills, s: Skill, tall: f32) {
    let r = skills.rank(s);
    c.spawn((Node { column_gap: px(2), height: px(tall), width: percent(100), ..default() }, Pickable::IGNORE)).with_children(|b| {
        for i in 0..skills::TOP {
            let full = if i < r { 1.0 } else if i == r { skills.progress(s) } else { 0.0 };
            b.spawn((Node { flex_grow: 1.0, flex_basis: px(0), ..default() }, BackgroundColor(LINE), Pickable::IGNORE)).with_child((
                Node { width: percent(full * 100.0), height: percent(100), ..default() },
                BackgroundColor(if i < r { GOLD } else { GOLD.with_alpha(0.55) }),
                Pickable::IGNORE,
            ));
        }
    });
}

fn tile(r: &mut ChildSpawnerCommands, s: Skill, skills: &Skills) {
    let rank = skills.rank(s);
    let begun = skills.0[s as usize] > 0.0;
    r.spawn((
        Interaction::default(),
        JBtn::Skill(s),
        Node { width: px(111), height: px(94), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::all(px(6)), border: UiRect::all(px(1)), ..default() },
        BorderColor::all(if rank >= skills::TOP { GOLD.with_alpha(0.7) } else { LINE }),
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.025)),
    ))
    .with_children(|t| {
        if let Some(img) = crate::icons::skill(s.key()) {
            t.spawn((ImageNode::new(img).with_color(Color::WHITE.with_alpha(if begun { 1.0 } else { 0.42 })), Node { width: px(54), height: px(54), ..default() }, Pickable::IGNORE));
        }
        t.spawn((Text::new(short(s)), font(11.0), TextColor(if begun { INK } else { DIM }), Pickable::IGNORE));
        pips(t, skills, s, 4.0);
        t.spawn((Text::new(rank.to_string()), fonts::title(17.0), TextColor(if rank > 0 { GOLD } else { DIM.with_alpha(0.3) }), Node { position_type: PositionType::Absolute, right: px(7), top: px(3), ..default() }, Pickable::IGNORE));
    });
}

/// A name that fits on a tile.
fn short(s: Skill) -> &'static str {
    s.gun().map_or(s.name(), |g| g.def().short)
}

/// The skill you're pointing at: what it's about, what it does for you now, what the next rank and
/// the tenth do, and how to get there.
fn explain(d: &mut ChildSpawnerCommands, skills: &Skills, s: Skill) {
    let r = skills.rank(s);
    let mastered = r >= skills::TOP;
    if let Some(img) = crate::icons::skill(s.key()) {
        d.spawn((ImageNode::new(img), Node { width: px(104), height: px(104), flex_shrink: 0.0, ..default() }));
    }
    d.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(7), flex_grow: 1.0, flex_basis: px(0), ..default() }).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, ..default() }).with_children(|h| {
            h.spawn((Text::new(s.name().to_uppercase()), fonts::title(26.0), LetterSpacing::Px(1.5), TextColor(INK)));
            h.spawn((Text::new(if mastered { "MASTERED".to_string() } else { format!("RANK {r} OF {}", skills::TOP) }), fonts::with(&fonts::TITLE_MEDIUM, 16.0), LetterSpacing::Px(2.0), TextColor(if r > 0 { GOLD } else { DIM })));
        });
        pips(c, skills, s, 6.0);
        c.spawn((Text::new(s.about()), font(13.5), TextColor(INK.with_alpha(0.82))));
        c.spawn(Node { column_gap: px(10), ..default() }).with_children(|row| {
            let now = if r > 0 { s.gives(r) } else { "Nothing yet: the first rank comes quickly".into() };
            let mut cell = |head: String, body: String, lit: bool, gold: bool| {
                let edge = if gold { GOLD.with_alpha(if lit { 0.8 } else { 0.35 }) } else { LINE };
                row.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(3), flex_grow: 1.0, flex_basis: px(0), padding: UiRect::axes(px(10), px(7)), border: UiRect::left(px(3)), ..default() }, BorderColor::all(edge), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if lit { 0.045 } else { 0.015 }))))
                    .with_children(|b| {
                        b.spawn((Text::new(head), fonts::with(&fonts::TITLE_MEDIUM, 12.0), LetterSpacing::Px(2.0), TextColor(if gold { GOLD } else { DIM })));
                        b.spawn((Text::new(body), font(13.5), TextColor(INK.with_alpha(if lit { 1.0 } else { 0.62 }))));
                    });
            };
            cell("NOW".into(), now, r > 0, false);
            if !mastered {
                cell(format!("RANK {}", r + 1), s.gives(r + 1), false, false);
            }
            cell(format!("RANK {}", skills::TOP), if mastered { s.top().into() } else { format!("{}. {}", s.gives(skills::TOP), s.top()) }, mastered, true);
        });
        let (so_far, wanted) = skills.towards(s);
        let how = if mastered { "Nothing left to learn, and you keep it when you die".into() } else { format!("{}.  Practice towards rank {}:  {so_far:.0} of {wanted:.0}", s.how(), r + 1) };
        c.spawn((Text::new(how), font(13.0), TextColor(DIM)));
    });
}

/// Your level, the next things it opens, and your life so far.
fn you(c: &mut ChildSpawnerCommands, level: &Level) {
    let n = level.level();
    let (badge, name) = crate::level::title(n);
    c.spawn(Node { column_gap: px(16), align_items: AlignItems::Center, ..default() }).with_children(|h| {
        if let Some(img) = crate::icons::skill(&format!("badge{badge}")) {
            h.spawn((ImageNode::new(img), Node { width: px(96), height: px(96), ..default() }));
        }
        h.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
            t.spawn((Text::new(format!("LEVEL {n}")), fonts::title(42.0), LetterSpacing::Px(2.0), TextColor(INK)));
            t.spawn((Text::new(name.to_uppercase()), fonts::with(&fonts::TITLE_MEDIUM, 17.0), LetterSpacing::Px(3.0), TextColor(GOLD)));
        });
    });
    let (into, all) = level.progress();
    c.spawn((Node { height: px(8), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(LINE))).with_child((
        Node { width: percent(all.map_or(1.0, |a| into as f32 / a as f32) * 100.0), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() },
        BackgroundColor(GOLD),
    ));
    c.spawn((Text::new(all.map_or(format!("{} experience", level.xp), |a| format!("{into} of {a} to level {}", n + 1))), font(13.0), TextColor(DIM)));
    let head = |c: &mut ChildSpawnerCommands, t: &str| {
        c.spawn((Text::new(t), fonts::with(&fonts::TITLE_MEDIUM, 15.0), LetterSpacing::Px(3.0), TextColor(GOLD), Node { margin: UiRect::top(px(10)), ..default() }));
    };
    let mut at = n;
    let next: Vec<_> = std::iter::from_fn(|| crate::level::ahead(at).inspect(|a| at = a.0)).take(3).collect();
    if !next.is_empty() {
        head(c, "STILL TO COME");
        for (l, what) in next {
            c.spawn(Node { column_gap: px(12), ..default() }).with_children(|r| {
                r.spawn((Text::new(l.to_string()), fonts::title(17.0), TextColor(INK), Node { width: px(24), flex_shrink: 0.0, ..default() }));
                r.spawn((Text::new(what), font(13.0), TextColor(DIM)));
            });
        }
    }
    head(c, "SO FAR");
    let l = &level.life;
    let share = |a: u32, b: u32| if b == 0 { "-".to_string() } else { format!("{:.0}%", a as f32 / b as f32 * 100.0) };
    for (what, v) in [
        ("Scavs put down", l.downed.to_string()),
        ("Headshots", share(l.heads, l.downed)),
        ("Shots that hit", share(l.hits, l.shots)),
        ("Longest shot", if l.longest > 0.0 { format!("{:.0} m", l.longest) } else { "-".into() }),
        ("Close combat", l.blades.to_string()),
        ("Containers searched", l.searched.to_string()),
        ("Rounds pressed", l.pressed.to_string()),
        ("Pieces built", l.built.to_string()),
        ("Tasks done", l.tasks.to_string()),
        ("Raids beaten off", l.raids.to_string()),
        ("Nights lived through", l.days.to_string()),
        ("Times killed", l.deaths.to_string()),
    ] {
        c.spawn((Node { justify_content: JustifyContent::SpaceBetween, border: UiRect::bottom(px(1)), padding: UiRect::bottom(px(3)), ..default() }, BorderColor::all(LINE.with_alpha(0.07)))).with_children(|r| {
            r.spawn((Text::new(what), font(13.0), TextColor(DIM)));
            r.spawn((Text::new(v), font(13.0), TextColor(INK)));
        });
    }
}

/// Point at a skill to read about it.
fn pointed_at(tiles: Query<(&Interaction, &JBtn), Changed<Interaction>>, mut j: ResMut<Journal>, skills: Res<Skills>, details: Query<Entity, With<Detail>>, mut edges: Query<(&JBtn, &mut BackgroundColor)>, mut commands: Commands) {
    let Some(s) = tiles.iter().find_map(|(i, b)| match b {
        JBtn::Skill(s) if *i != Interaction::None => Some(*s),
        _ => None,
    }) else {
        return;
    };
    if j.skill == Some(s) {
        return;
    }
    j.bypass_change_detection().skill = Some(s);
    for e in &details {
        commands.entity(e).despawn_children().with_children(|d| explain(d, &skills, s));
    }
    for (b, mut bg) in &mut edges {
        if let JBtn::Skill(o) = b {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, if *o == s { 0.09 } else { 0.025 });
        }
    }
}

fn tasks_tab(root: &mut ChildSpawnerCommands, story: &Story, inv: &Inventory, clock: &DayClock, selected: Option<usize>) {
    root.spawn(Node { column_gap: px(40), flex_grow: 1.0, min_height: px(0), ..default() }).with_children(|row| {
        // The list.
        row.spawn(Node { width: px(470), flex_direction: FlexDirection::Column, row_gap: px(2), overflow: Overflow::scroll_y(), ..default() }).with_children(|list| {
            let groups: [(&str, Box<dyn Fn(usize) -> bool>); 5] = [
                ("MAIN TASKS", Box::new(|i: usize| story.status[i] == Status::Active && story.defs[i].kind == Kind::Main)),
                ("SIDE TASKS", Box::new(|i: usize| story.status[i] == Status::Active && story.defs[i].kind == Kind::Side)),
                ("TODAY'S JOBS", Box::new(|i: usize| story.status[i] == Status::Active && story.defs[i].kind == Kind::Daily)),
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
            let tag = d.kind.tag();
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
            if let (Some(left), Status::Active) = (crate::jobs::left(d, story.start_day[i], clock), story.status[i]) {
                p.spawn((Text::new(left), font(15.0), TextColor(GOLD)));
            }
            if d.one_life && story.status[i] != Status::Done {
                p.spawn((Text::new(story::ONE_LIFE), font(15.0), TextColor(GOLD)));
            }
            if story.status[i] == Status::Done {
                // What they said when it was done.
                p.spawn((Text::new(format!("\"{}\"", d.done)), fonts::regular(18.0), TextColor(DONE), Node { margin: UiRect::top(px(10)), ..default() }));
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
