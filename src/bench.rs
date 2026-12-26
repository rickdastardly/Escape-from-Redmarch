//! The modding screen (K with a gun in hand, or Modify in the inventory): the gun side-on in
//! front of you, its slots down the left, what it does on the right, and the parts that fit the
//! chosen slot along the bottom. Hover a part to see what it would change, click to fit it.

use crate::{
    Notify, UiMode,
    audio::{Sfx, SfxKind},
    guns::{in_slot, slots},
    hud::font,
    items::{GridRef, Inventory, Item, ItemId},
    settings::{Action, Binds},
    weapons::{Hands, stats_of},
};
use bevy::{light::{NotShadowCaster, NotShadowReceiver}, prelude::*};

const TEXT: Color = Color::srgb(0.86, 0.85, 0.79);
const MUTED: Color = Color::srgb(0.56, 0.56, 0.52);
const ACCENT: Color = Color::srgb(0.86, 0.71, 0.38);
const GOOD: Color = Color::srgb(0.55, 0.80, 0.42);
const BAD: Color = Color::srgb(0.90, 0.40, 0.30);
const PANEL: Color = Color::srgba(0.055, 0.06, 0.06, 0.94);
const EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.09);

#[derive(Resource, Default)]
pub struct Bench {
    pub open: bool,
    /// The chosen slot.
    slot: usize,
    /// The part under the mouse: `Some(None)` is the factory one.
    hover: Option<Option<ItemId>>,
    /// How far the gun has been turned by dragging (yaw, pitch).
    pub spin: Vec2,
    /// Turning by itself towards this, to show the chosen slot.
    aim: Option<Vec2>,
    dirty: bool,
    root: Option<Entity>,
}

impl Bench {
    /// Choose a slot by its label, for screenshots.
    pub fn choose(&mut self, gun: ItemId, label: &str) {
        if let Some(i) = slots(gun).iter().position(|s| s.label == label).filter(|i| *i != self.slot) {
            self.slot = i;
            self.dirty = true;
            self.aim = Some(facing(label));
        }
    }

    /// Where the gun's view model goes: side-on, its middle in front of you, muzzle right.
    /// `mid` is the middle of the gun in view-model space and `len` its length.
    pub fn pose(&self, mid: Vec3, len: f32) -> Transform {
        let turn = Quat::from_rotation_x(self.spin.y) * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 + self.spin.x);
        let far = (len * 0.84).max(0.34);
        // Turned, its near end looks longer than its far one: move it over so it stays between the
        // panels.
        let (near, across) = (len * 0.5 * self.spin.x.sin(), len * 0.5 * self.spin.x.cos());
        let over = far * 0.5 * (across / (far - near) - across / (far + near));
        Transform { translation: (Vec3::new(over, far * 0.055, -far) - turn * mid) * SMALL, rotation: turn, scale: Vec3::splat(SMALL) }
    }
}

/// How far to turn the gun to show a slot: lights are on its left, muzzle devices show best a
/// little from the front, stocks from behind.
fn facing(label: &str) -> Vec2 {
    match label {
        "Tactical" => Vec2::new(0.22 - std::f32::consts::PI, 0.12),
        "Muzzle" => Vec2::new(-0.26, 0.08),
        "Tube" | "Handguard" => Vec2::new(-0.22, 0.05),
        "Stock" => Vec2::new(0.45, 0.1),
        "Sight" | "Mount" => Vec2::new(0.35, 0.22),
        _ => Vec2::ZERO,
    }
}

fn turn(time: Res<Time>, mut bench: ResMut<Bench>) {
    let Some(to) = bench.aim else { return };
    let left = to - bench.spin;
    bench.spin += left * (1.0 - (-7.0 * time.delta_secs()).exp());
    if left.length() < 0.002 {
        bench.aim = None;
    }
}

pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bench>()
            .add_systems(Startup, backdrop.after(crate::StartupSet::Player).in_set(crate::StartupSet::Late))
            .add_systems(Update, (toggle, turn, rebuild, stat_bars, show_backdrop).chain());
    }
}

/// The gun, its backdrop and lamps are a small model held right up to the eye. It looks the same as
/// a full-size one further off, but no wall you're facing or ground you're lying on gets in the way.
const SMALL: f32 = 0.2;

/// Everything of the bench's own that stands behind and lights the gun.
#[derive(Component)]
struct Backdrop;

#[derive(Component)]
struct BenchLamp(f32);

fn backdrop(mut commands: Commands, cam: Query<Entity, With<crate::player::PlayerCamera>>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let Ok(cam) = cam.single() else { return };
    commands.entity(cam).with_children(|c| {
        c.spawn((
            Backdrop,
            Mesh3d(meshes.add(Rectangle::new(9.0, 6.0))),
            MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::srgb(0.085, 0.09, 0.092), unlit: true, ..default() })),
            Transform::from_xyz(0.0, 0.0, -1.55 * SMALL).with_scale(Vec3::splat(SMALL)),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
        for (at, k) in [(Vec3::new(-0.55, 0.75, 0.0), 95.0), (Vec3::new(0.9, 0.25, -0.35), 44.0), (Vec3::new(0.25, 0.55, -1.25), 50.0)] {
            c.spawn((Backdrop, BenchLamp(k), PointLight { color: Color::srgb(1.0, 0.97, 0.92), intensity: 0.0, range: 4.0 * SMALL, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at * SMALL), Visibility::Hidden));
        }
    });
}

fn show_backdrop(bench: Res<Bench>, exposure: Res<crate::sky::ExposureState>, mut parts: Query<(&mut Visibility, Option<&BenchLamp>, Option<&mut PointLight>), With<Backdrop>>) {
    for (mut v, lamp, light) in &mut parts {
        v.set_if_neq(if bench.open { Visibility::Inherited } else { Visibility::Hidden });
        if let (true, Some(k), Some(mut l)) = (bench.open, lamp, light) {
            // As bright as the rest of the picture, day or night.
            l.intensity = k.0 * 0.62 * SMALL * SMALL * 2f32.powf(exposure.ev100);
        }
    }
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, binds: Res<Binds>, mut mode: ResMut<UiMode>, mut bench: ResMut<Bench>, mut hands: ResMut<Hands>, inv: Res<Inventory>, mut notify: MessageWriter<Notify>, mut commands: Commands) {
    let key = binds.just_pressed(&keys, Action::ModRifle);
    let gun = inv.hand_item().filter(|i| !slots(i.id).is_empty());
    match *mode {
        UiMode::Play if key => {
            if gun.is_some() {
                *mode = UiMode::Bench;
            } else {
                notify.write(Notify("Hold the gun you want to work on".into()));
            }
        }
        UiMode::Bench if key || keys.just_pressed(KeyCode::Escape) || gun.is_none() => *mode = UiMode::Play,
        _ => {}
    }
    let open = *mode == UiMode::Bench;
    if open != bench.open {
        bench.open = open;
        bench.dirty = open;
        bench.hover = None;
        bench.slot = 0;
        (bench.spin, bench.aim) = (Vec2::ZERO, None);
        if open {
            // Hands off whatever they were doing.
            hands.leave_off();
            (hands.ads, hands.clear) = (0.0, None);
        } else if let Some(r) = bench.root.take() {
            commands.entity(r).despawn();
        }
    }
}

// ---- Figures ----------------------------------------------------------------------------------

/// One line of the figures on the right.
struct Figure {
    label: &'static str,
    text: String,
    /// 0 to 1 along the bar.
    bar: f32,
    /// Whether more is better.
    up: bool,
}

fn figures(it: &Item) -> Vec<Figure> {
    let Some(g) = stats_of(it) else { return Vec::new() };
    let f = |label, text: String, bar: f32, up| Figure { label, text, bar: bar.clamp(0.02, 1.0), up };
    let group = g.spread.to_radians().tan() * 2.0 * 100.0 * 100.0;
    let kick = if g.pellet_spread > 0.0 { 5.0 } else { 1.5 };
    let mut v = vec![
        f("Ergonomics", format!("{:.0}", g.ergo), g.ergo / 100.0, true),
        f("Recoil", format!("{:.0}", g.rise * 100.0), g.rise / kick, false),
        f("Sideways kick", format!("{:.0}", (g.wander + g.drift) * 100.0), (g.wander + g.drift) / (kick * 0.35), false),
        f("Sights up in", format!("{:.2} s", g.ads_time), g.ads_time / 0.45, false),
        f("From the hip", format!("{:.1}\u{b0}", g.spread_hip), g.spread_hip / 3.0, false),
    ];
    if g.pellet_spread > 0.0 {
        v.push(f("Pattern at 25 m", format!("{:.0} cm", g.pellet_spread.to_radians().tan() * 2.0 * 2500.0), g.pellet_spread / 3.0, false));
    } else {
        v.push(f("Groups at 100 m", format!("{group:.0} cm"), group / 80.0, false));
    }
    v.push(f("Heard from", format!("{:.0} m", g.loud), g.loud / 150.0, false));
    v.push(f("Reload", format!("{:.1} s", if g.per_shell > 0.0 { g.reload + g.per_shell * crate::guns::capacity(it).unwrap_or(1) as f32 } else { g.reload }), if g.per_shell > 0.0 { g.per_shell } else { g.reload } / 3.6, false));
    v.push(f("Rounds", format!("{}", crate::guns::capacity(it).unwrap_or(0)), crate::guns::capacity(it).unwrap_or(0) as f32 / 45.0, true));
    let empty = Item { loaded: 0, ..it.clone() };
    v.push(f("Weight", format!("{:.2} kg", empty.weight()), empty.weight() / 6.0, false));
    v
}

/// The gun as it would be with `part` (or the factory part) in slot `i`.
fn with_part(it: &Item, i: usize, part: Option<ItemId>) -> Item {
    let mut t = it.clone();
    if let Some(old) = in_slot(&t, i) {
        crate::guns::detach(&mut t, old);
    }
    if let Some(p) = part {
        let _ = crate::guns::attach(&mut t, p);
    }
    t
}

#[derive(Component)]
struct FigureBar(usize);

#[derive(Component)]
struct FigureText(usize);

/// The bars show the gun as it is, or as it would be with the part under the mouse: the text
/// goes green for better and red for worse.
fn stat_bars(bench: Res<Bench>, inv: Res<Inventory>, mut bars: Query<(&FigureBar, &mut Node, &mut BackgroundColor)>, mut texts: Query<(&FigureText, &mut Text, &mut TextColor)>) {
    if !bench.open {
        return;
    }
    let Some(it) = inv.hand_item() else { return };
    let now = figures(it);
    let then = bench.hover.map(|p| figures(&with_part(it, bench.slot, p)));
    let look = |i: usize| -> Option<(&Figure, Color)> {
        let n = now.get(i)?;
        let Some(t) = then.as_ref().and_then(|t| t.get(i)) else { return Some((n, TEXT)) };
        let d = t.bar - n.bar;
        Some((t, if d.abs() < 0.002 && t.text == n.text { TEXT } else if (d > 0.0) == n.up { GOOD } else { BAD }))
    };
    for (b, mut n, mut c) in &mut bars {
        if let Some((f, col)) = look(b.0) {
            n.width = percent(f.bar * 100.0);
            c.set_if_neq(BackgroundColor(if col == TEXT { ACCENT.with_alpha(0.75) } else { col }));
        }
    }
    for (t, mut text, mut c) in &mut texts {
        if let Some((f, col)) = look(t.0) {
            let s = match (col == TEXT, now.get(t.0)) {
                (false, Some(n)) if n.text != f.text => format!("{}  >  {}", n.text, f.text),
                _ => f.text.clone(),
            };
            if text.0 != s {
                text.0 = s;
            }
            c.set_if_neq(TextColor(col));
        }
    }
}

// ---- The screen -------------------------------------------------------------------------------

/// Marks the bench's own screen, which stays up while the rest of the HUD is hidden.
#[derive(Component)]
pub struct BenchUi;

#[derive(Component)]
struct SlotButton(usize);

/// A part on offer for the chosen slot; None is the factory part.
#[derive(Component)]
struct PartButton(Option<ItemId>);

fn icon_box(p: &mut ChildSpawnerCommands, id: Option<ItemId>, size: f32, dim: bool) {
    p.spawn((Node { width: px(size), height: px(size), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), flex_shrink: 0.0, ..default() }, BackgroundColor(Color::srgba(0.16, 0.17, 0.18, 0.9)), BorderColor::all(EDGE), Pickable::IGNORE)).with_children(|b| {
        if let Some((id, img)) = id.and_then(|i| crate::icons::icon(i).map(|h| (i, h))) {
            let d = id.def();
            let k = (size - 8.0) / d.w.max(d.h) as f32;
            b.spawn((ImageNode { color: Color::WHITE.with_alpha(if dim { 0.3 } else { 1.0 }), ..ImageNode::new(img) }, Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
        }
    });
}

fn rebuild(mut commands: Commands, mut bench: ResMut<Bench>, inv: Res<Inventory>, binds: Res<Binds>) {
    if !bench.open || !bench.dirty {
        return;
    }
    bench.dirty = false;
    if let Some(r) = bench.root.take() {
        commands.entity(r).despawn();
    }
    let Some(it) = inv.hand_item() else { return };
    let list = slots(it.id);
    let sel = bench.slot.min(list.len().saturating_sub(1));
    let abs = |n: Node| Node { position_type: PositionType::Absolute, ..n };
    let root = commands
        .spawn((BenchUi, crate::menu::KeepShown, abs(Node { width: percent(100), height: percent(100), ..default() }), GlobalZIndex(20)))
        .observe(|ev: On<PointerDrag>, mut bench: ResMut<Bench>| {
            bench.aim = None;
            bench.spin.x += ev.delta.x * 0.006;
            bench.spin.y = (bench.spin.y + ev.delta.y * 0.006).clamp(-1.2, 1.2);
        })
        .with_children(|p| {
            // Title.
            p.spawn((abs(Node { left: px(44), top: px(32), flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }), Pickable::IGNORE)).with_children(|t| {
                t.spawn((Text::new("MODIFY"), crate::fonts::bold(13.0), TextColor(ACCENT), Pickable::IGNORE));
                t.spawn((Text::new(it.id.def().name.to_uppercase()), crate::fonts::title(40.0), TextColor(TEXT), Pickable::IGNORE));
                let round = it.round().map(|r| r.def().name.trim_end_matches(" rounds").to_string()).unwrap_or_default();
                t.spawn((Text::new(format!("{round}   |   condition {:.0}%", it.condition * 100.0)), font(14.0), TextColor(MUTED), Pickable::IGNORE));
            });
            // Slots, down the left.
            p.spawn(abs(Node { left: px(44), top: px(150), width: px(300), flex_direction: FlexDirection::Column, row_gap: px(6), ..default() })).with_children(|c| {
                for (i, s) in list.iter().enumerate() {
                    let on = in_slot(it, i);
                    let locked = s.needs.filter(|n| !it.mods.contains(n));
                    let chosen = i == sel;
                    c.spawn((
                        SlotButton(i),
                        Node { height: px(56), align_items: AlignItems::Center, column_gap: px(12), padding: UiRect::axes(px(5), px(4)), border: UiRect { left: px(3), ..UiRect::all(px(1)) }, ..default() },
                        BackgroundColor(if chosen { Color::srgba(0.17, 0.155, 0.11, 0.95) } else { PANEL }),
                        BorderColor::all(if chosen { ACCENT } else { EDGE }),
                    ))
                    .observe(|ev: On<PointerClick>, b: Query<&SlotButton>, inv: Res<Inventory>, mut bench: ResMut<Bench>| {
                        if let Ok(b) = b.get(ev.event_target()) {
                            bench.slot = b.0;
                            // Back to where a whole turn by hand would leave it, the short way round.
                            let full = std::f32::consts::TAU;
                            bench.spin.x -= ((bench.spin.x + 1.3) / full).round() * full;
                            bench.aim = inv.hand_item().and_then(|i| slots(i.id).get(b.0)).map(|s| facing(s.label));
                            bench.hover = None;
                            bench.dirty = true;
                        }
                    })
                    .with_children(|r| {
                        icon_box(r, on, 46.0, false);
                        r.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(1), ..default() }, Pickable::IGNORE)).with_children(|t| {
                            t.spawn((Text::new(s.label.to_uppercase()), font(11.0), TextColor(MUTED), Pickable::IGNORE));
                            let (name, col) = match (on, locked) {
                                (Some(p), _) => (p.def().name.to_string(), TEXT),
                                (None, Some(n)) => (format!("needs a {}", n.def().name.to_lowercase()), MUTED.with_alpha(0.7)),
                                (None, None) => (s.factory.to_string(), TEXT.with_alpha(0.65)),
                            };
                            t.spawn((Text::new(name), font(15.0), TextColor(col), Pickable::IGNORE));
                        });
                    });
                }
            });
            // Figures, down the right.
            p.spawn((abs(Node { right: px(44), top: px(150), width: px(310), flex_direction: FlexDirection::Column, row_gap: px(11), padding: UiRect::all(px(18)), border: UiRect::all(px(1)), ..default() }), BackgroundColor(PANEL), BorderColor::all(EDGE), Pickable::IGNORE)).with_children(|c| {
                for (i, f) in figures(it).into_iter().enumerate() {
                    c.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }, Pickable::IGNORE)).with_children(|r| {
                        r.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|t| {
                            t.spawn((Text::new(f.label), font(14.0), TextColor(MUTED), Pickable::IGNORE));
                            t.spawn((FigureText(i), Text::new(f.text), font(14.0), TextColor(TEXT), Pickable::IGNORE));
                        });
                        r.spawn((Node { height: px(4), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)), Pickable::IGNORE)).with_children(|b| {
                            b.spawn((FigureBar(i), Node { width: percent(f.bar * 100.0), height: percent(100), ..default() }, BackgroundColor(ACCENT.with_alpha(0.75)), Pickable::IGNORE));
                        });
                    });
                }
            });
            // Parts for the chosen slot, along the bottom.
            let Some(s) = list.get(sel) else { return };
            let on = in_slot(it, sel);
            p.spawn((abs(Node { bottom: px(34), left: px(0), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(10), ..default() }), Pickable::IGNORE)).with_children(|c| {
                c.spawn((Text::new(s.label.to_uppercase()), crate::fonts::title(20.0), TextColor(ACCENT), Pickable::IGNORE));
                c.spawn((Node { column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|r| {
                    for part in std::iter::once(None).chain(s.takes.iter().map(|p| Some(*p))) {
                        // (The magazine it was made with is a thing you have or haven't, like the rest.)
                        let mag = s.label == "Magazine";
                        let have = part.or(crate::mags::factory(it.id).filter(|_| mag)).map_or(1, |p| inv.count(p));
                        let fitted = on == part;
                        let usable = fitted || have > 0;
                        r.spawn((
                            PartButton(part),
                            Node { width: px(214), height: px(84), align_items: AlignItems::Center, column_gap: px(10), padding: UiRect::all(px(6)), border: UiRect::all(px(1)), ..default() },
                            BackgroundColor(if fitted { Color::srgba(0.17, 0.155, 0.11, 0.95) } else { PANEL }),
                            BorderColor::all(if fitted { ACCENT } else { EDGE }),
                        ))
                        .observe(|ev: On<PointerOver>, b: Query<&PartButton>, mut bench: ResMut<Bench>| {
                            if let Ok(b) = b.get(ev.event_target()) {
                                bench.hover = Some(b.0);
                            }
                        })
                        .observe(|_: On<PointerOut>, mut bench: ResMut<Bench>| bench.hover = None)
                        .observe(on_part)
                        .with_children(|t| {
                            icon_box(t, part, 70.0, !usable);
                            t.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(3), width: px(118), ..default() }, Pickable::IGNORE)).with_children(|x| {
                                x.spawn((Text::new(part.map_or(s.factory.to_string(), |p| p.def().name.to_string())), font(14.0), TextColor(if usable { TEXT } else { MUTED }), Pickable::IGNORE));
                                let (note, col) = if fitted {
                                    ("fitted".to_string(), ACCENT)
                                } else if part.is_none() && !mag {
                                    ("factory".to_string(), MUTED)
                                } else if have > 0 {
                                    (format!("{have} in your bags"), GOOD)
                                } else {
                                    ("not found yet".to_string(), MUTED.with_alpha(0.7))
                                };
                                x.spawn((Text::new(note), font(12.0), TextColor(col), Pickable::IGNORE));
                            });
                        });
                    }
                });
                c.spawn((Text::new(format!("Drag to turn the gun   |   click a part to fit it   |   {} or Esc closes", crate::settings::key_name(binds.key(Action::ModRifle)))), font(12.0), TextColor(MUTED.with_alpha(0.8)), Pickable::IGNORE));
            });
        })
        .id();
    bench.root = Some(root);
}

/// Fit the part clicked, putting what comes off in the bags (or on the ground if they're full).
#[allow(clippy::too_many_arguments)]
fn on_part(ev: On<PointerClick>, b: Query<&PartButton>, mut bench: ResMut<Bench>, mut inv: ResMut<Inventory>, mut notify: MessageWriter<Notify>, (mut sfx, mut deeds): (MessageWriter<Sfx>, MessageWriter<crate::deeds::Deed>), player: Query<&Transform, With<crate::player::Player>>, mut commands: Commands) {
    let Ok(&PartButton(part)) = b.get(ev.event_target()) else { return };
    let (i, Some(uid)) = (bench.slot, inv.hands) else { return };
    let Some((gun_id, on)) = inv.find(uid).map(|it| (it.id, in_slot(it, i))) else { return };
    if on == part {
        return;
    }
    // A magazine is changed for another you're carrying, rounds and all: the fullest of that kind.
    if crate::guns::slots(gun_id).get(i).is_some_and(|s| s.label == "Magazine") {
        let Some(want) = part.or(crate::mags::factory(gun_id)) else { return };
        let best = [GridRef::Rig, GridRef::Pockets, GridRef::Backpack].into_iter().filter_map(|r| inv.grid(r)).flat_map(|g| g.items.iter()).map(|p| &p.item).filter(|m| m.id == want).max_by_key(|m| m.loaded).map(|m| m.uid);
        let Some(mag) = best else {
            notify.write(Notify(format!("You haven't got a {}", want.def().name.to_lowercase())));
            return;
        };
        let left = crate::mags::change(&mut inv, uid, mag, true);
        if !left.is_empty() {
            let at = player.single().map(|t| t.translation).unwrap_or_default();
            notify.write(Notify("No room in your bags: it's on the ground".into()));
            crate::inventory_ui::drop_at(&mut commands, at, left);
        }
        deeds.write(crate::deeds::Deed::Fitted);
        bench.hover = None;
        bench.dirty = true;
        sfx.write(Sfx { kind: SfxKind::ItemPlace, at: None });
        return;
    }
    if let Some(p) = part.filter(|p| inv.count(*p) == 0) {
        notify.write(Notify(format!("You haven't got a {}", p.def().name.to_lowercase())));
        return;
    }
    let Some(gun) = inv.find_mut(uid) else { return };
    let off = match part {
        Some(p) => match crate::guns::attach(gun, p) {
            Ok(off) => {
                inv.take(p, 1);
                deeds.write(crate::deeds::Deed::Fitted);
                off
            }
            Err(why) => {
                notify.write(Notify(why));
                return;
            }
        },
        None => on.map(|o| crate::guns::detach(gun, o)).unwrap_or_default(),
    };
    let left: Vec<Item> = off.into_iter().filter_map(|o| inv.add(o)).collect();
    if !left.is_empty() {
        let at = player.single().map(|t| t.translation).unwrap_or_default();
        notify.write(Notify("No room in your bags: it's on the ground".into()));
        crate::inventory_ui::drop_at(&mut commands, at, left);
    }
    inv.dirty = true;
    bench.hover = None;
    bench.dirty = true;
    sfx.write(Sfx { kind: SfxKind::ItemPlace, at: None });
}

