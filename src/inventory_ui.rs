//! Tarkov-style inventory screen: grid containers where items have shapes, click to pick up and
//! place, R to rotate, right-click to use or equip, shift-click to quick-move. Also the loot
//! panel for crates, bodies and storage, and the crafting list.

use crate::{
    Interact, Interactable, Looting, Notify, UiMode,
    building::{Piece, Structure},
    hud::font,
    items::{Category, Grid, GridRef, Inventory, Item, ItemId, LootBox, RECIPES, Slot, Station},
    player::{Player, Vitals},
};
use bevy::prelude::*;

const CPX: f32 = 46.0;

#[derive(Resource, Default)]
pub struct InvUi {
    pub held: Option<(Item, Option<(GridRef, u8, u8)>)>,
    pub dirty: bool,
    pub root: Option<Entity>,
    /// The cell under the mouse, for the item tooltip.
    pub hover: Option<(GridRef, u8, u8)>,
    /// The held item was picked up by dragging: it drops where the mouse button is released.
    pub dragging: bool,
    /// The right-click menu, open on an item.
    menu: Option<ItemMenu>,
    /// The item being examined, and where it is.
    examine: Option<(Item, GridRef)>,
    /// The equipment slot under the mouse (for drops and the tooltip).
    hover_gear: Option<GearSlot>,
    /// The slot the held item was taken from, so a fumbled drag puts it back.
    held_slot: Option<Slot>,
    /// The right-click menu, open on an equipped item.
    slot_menu: Option<(Slot, Vec2)>,
}

impl InvUi {
    fn find(inv: &Inventory, id: ItemId) -> Option<(GridRef, u8, u8, Item)> {
        [GridRef::Pockets, GridRef::Rig, GridRef::Backpack]
            .into_iter()
            .find_map(|r| inv.grid(r).and_then(|g| g.items.iter().find(|p| p.item.id == id).map(|p| (r, p.x, p.y, p.item.clone()))))
    }

    /// Open the examine window on the first `id` in the player's gear (for the showcase).
    pub fn examine_first(&mut self, inv: &Inventory, id: ItemId) {
        self.examine = Self::find(inv, id).map(|(r, _, _, it)| (it, r));
        self.menu = None;
        self.dirty = true;
    }

    /// Open the right-click menu on the first `id` in the player's gear (for the showcase).
    pub fn menu_on_first(&mut self, inv: &Inventory, id: ItemId, at: Vec2) {
        self.menu = Self::find(inv, id).map(|(r, x, y, _)| ItemMenu { at, r, x, y });
        self.examine = None;
        self.dirty = true;
    }
}

#[derive(Clone, Copy)]
struct ItemMenu {
    at: Vec2,
    r: GridRef,
    x: u8,
    y: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MenuAct {
    Examine,
    Use,
    Unload,
    Take,
    Discard,
    Equip,
    Unequip,
}

#[derive(Component)]
struct MenuButton(MenuAct);

/// A full-screen catcher behind a popup: clicking it closes the popup.
#[derive(Component)]
struct Dismiss;

#[derive(Component)]
struct Cell {
    grid: GridRef,
    x: u8,
    y: u8,
}

/// A slot on the character: a weapon or tool slot, or the worn rig and backpack.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum GearSlot {
    Weapon(Slot),
    Rig,
    Backpack,
}

/// What's in a character slot.
fn gear_item(inv: &Inventory, g: GearSlot) -> Option<Item> {
    match g {
        GearSlot::Weapon(s) => inv.slot(s).cloned(),
        GearSlot::Rig => inv.rig.as_ref().map(|(i, _)| i.clone()),
        GearSlot::Backpack => inv.backpack.as_ref().map(|(i, _)| i.clone()),
    }
}

#[derive(Component)]
struct CraftButton(usize);

#[derive(Component)]
struct HeldNode;

pub struct InventoryUiPlugin;

impl Plugin for InventoryUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InvUi>().add_systems(Startup, crate::icons::load_icons).add_systems(Update, loot_labels).init_resource::<FreshFind>().add_systems(Update, (toggle, close_if_far, search_loot, rotate_held, drop_dragged, rebuild, held_follow, search_bar, fresh_glow, tooltip).chain());
    }
}

const PANEL: Color = Color::srgba(0.07, 0.075, 0.07, 0.92);
const TEXT: Color = Color::srgb(0.82, 0.80, 0.72);
const MUTED: Color = Color::srgb(0.55, 0.55, 0.5);
const ACCENT: Color = Color::srgb(0.78, 0.66, 0.38);

fn near_bench(player: &Query<&Transform, With<Player>>, benches: &Query<(&Structure, &GlobalTransform)>) -> bool {
    let Ok(p) = player.single() else { return false };
    benches.iter().any(|(s, t)| s.piece == Piece::Workbench && t.translation().distance(p.translation) < 4.0)
}

#[allow(clippy::too_many_arguments)]
fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<crate::settings::Binds>,
    mut mode: ResMut<UiMode>,
    mut ui: ResMut<InvUi>,
    mut looting: ResMut<Looting>,
    mut inv: ResMut<Inventory>,
    mut loot: Query<&mut LootBox>,
    mut commands: Commands,
    player: Query<&Transform, With<Player>>,
) {
    let open = binds.just_pressed(&keys, crate::settings::Action::Inventory);
    // Esc closes an open menu or examine window before the inventory itself.
    if *mode == UiMode::Inventory && keys.just_pressed(KeyCode::Escape) && (ui.menu.is_some() || ui.examine.is_some() || ui.slot_menu.is_some()) {
        ui.menu = None;
        ui.slot_menu = None;
        ui.examine = None;
        ui.dirty = true;
        return;
    }
    let close = open || keys.just_pressed(KeyCode::Escape);
    match *mode {
        UiMode::Play if open => {
            *mode = UiMode::Inventory;
            ui.dirty = true;
        }
        UiMode::Inventory if close => {
            *mode = UiMode::Play;
        }
        _ => {}
    }
    if *mode != UiMode::Inventory {
        ui.menu = None;
        ui.slot_menu = None;
        ui.examine = None;
        ui.hover_gear = None;
        ui.held_slot = None;
        // Put back anything still on the cursor (an equipped item goes back to its empty slot).
        if let Some((item, origin)) = ui.held.take() {
            let mut rest = Some(item);
            if let (Some((r, x, y)), Some(it)) = (origin, rest.take()) {
                let res = if r == GridRef::Loot {
                    looting.0.and_then(|e| loot.get_mut(e).ok()).map(|mut l| l.grid.place(it.clone(), x, y)).unwrap_or(Err(it))
                } else {
                    inv.grid_mut(r).map(|g| g.place(it.clone(), x, y)).unwrap_or(Err(it))
                };
                rest = res.err();
            }
            if let Some(it) = rest {
                if let Some(it) = inv.add(it) {
                    let pos = player.single().map(|t| t.translation).unwrap_or_default();
                    commands.spawn((Name::new("Dropped items"), Transform::from_translation(pos), Visibility::default(), LootBox::open("Dropped items", 4, 4, vec![it]), Interactable { kind: Interact::Loot, label: "Pick up dropped items".into(), radius: 0.6 }));
                }
            }
        }
        looting.0 = None;
        if let Some(r) = ui.root.take() {
            commands.entity(r).despawn();
        }
    }
}

fn close_if_far(mut looting: ResMut<Looting>, mut ui: ResMut<InvUi>, player: Query<&Transform, With<Player>>, boxes: Query<&GlobalTransform, With<LootBox>>) {
    let Some(e) = looting.0 else { return };
    let Ok(p) = player.single() else { return };
    match boxes.get(e) {
        Ok(t) if t.translation().distance(p.translation) < 3.5 => {}
        _ => {
            looting.0 = None;
            ui.dirty = true;
        }
    }
}

fn rotate_held(keys: Res<ButtonInput<KeyCode>>, mode: Res<UiMode>, mut ui: ResMut<InvUi>) {
    if *mode == UiMode::Inventory && keys.just_pressed(KeyCode::KeyR) {
        if let Some((it, _)) = ui.held.as_mut() {
            it.rot = !it.rot;
            ui.dirty = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mode: Res<UiMode>,
    mut ui: ResMut<InvUi>,
    mut inv: ResMut<Inventory>,
    looting: Res<Looting>,
    loot: Query<&LootBox>,
    vitals: Res<Vitals>,
    player: Query<&Transform, With<Player>>,
    benches: Query<(&Structure, &GlobalTransform)>,
    changed_loot: Query<(), Changed<LootBox>>,
    rifle_kit: Query<&crate::guns::GunKit, With<crate::guns::PlayerRifle>>,
    fresh: Res<FreshFind>,
    binds: Res<crate::settings::Binds>,
) {
    if *mode != UiMode::Inventory {
        return;
    }
    let loot_changed = looting.0.is_some_and(|e| changed_loot.get(e).is_ok());
    if ui.root.is_some() && !ui.dirty && !inv.dirty && !loot_changed {
        return;
    }
    ui.dirty = false;
    inv.dirty = false;
    if let Some(r) = ui.root.take() {
        commands.entity(r).despawn();
    }
    let bench = near_bench(&player, &benches);
    let lootbox = looting.0.and_then(|e| loot.get(e).ok());
    let root = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), padding: UiRect::all(px(28)), column_gap: px(26), justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
            GlobalZIndex(10),
        ))
        .id();
    commands.entity(root).with_children(|p| {
        // The character: a picture of you with your equipment slots beside it.
        column(p, "CHARACTER", 470.0, |c| {
            use crate::settings::Action;
            let key = |a: Action| binds.0.iter().find(|(b, _)| *b == a).and_then(|(_, k)| crate::settings::KEYS.iter().find(|(kc, _)| kc == k)).map(|(_, n)| n.to_string());
            c.spawn(Node { column_gap: px(10), ..default() }).with_children(|row| {
                row.spawn((
                    Node { width: px(160), height: px(340), border: UiRect::all(px(1)), ..default() },
                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.025)),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.07)),
                ))
                .with_children(|f| {
                    // The bare character, then each piece of worn gear stacked on top, back to front.
                    let mut layers: Vec<&str> = vec!["base"];
                    let has = |s: Slot| inv.slot(s).is_some();
                    if has(Slot::Secondary) {
                        layers.push("secondary");
                    }
                    if has(Slot::Primary) {
                        layers.push("primary");
                    }
                    if let Some(l) = inv.backpack.as_ref().and_then(|(i, _)| crate::icons::worn_layer(i.id)) {
                        layers.push(l);
                    }
                    if has(Slot::Pick) {
                        layers.push("pickaxe");
                    }
                    if let Some(l) = inv.rig.as_ref().and_then(|(i, _)| crate::icons::worn_layer(i.id)) {
                        layers.push(l);
                    }
                    if has(Slot::Sidearm) {
                        layers.push("sidearm");
                    }
                    if has(Slot::Axe) {
                        layers.push("hatchet");
                    }
                    for l in layers {
                        if let Some(img) = crate::icons::loadout_layer(l) {
                            f.spawn((ImageNode::new(img), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, Pickable::IGNORE));
                        }
                    }
                });
                row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(8), ..default() }).with_children(|col| {
                    gear_slot(col, GearSlot::Weapon(Slot::Primary), 272.0, 84.0, &inv, key(Action::Rifle));
                    gear_slot(col, GearSlot::Weapon(Slot::Secondary), 272.0, 84.0, &inv, key(Action::Secondary));
                    col.spawn(Node { column_gap: px(7), ..default() }).with_children(|r| {
                        gear_slot(r, GearSlot::Weapon(Slot::Sidearm), 86.0, 74.0, &inv, key(Action::Pistol));
                        gear_slot(r, GearSlot::Weapon(Slot::Axe), 86.0, 74.0, &inv, key(Action::Hatchet));
                        gear_slot(r, GearSlot::Weapon(Slot::Pick), 86.0, 74.0, &inv, key(Action::Pickaxe));
                    });
                    col.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                        gear_slot(r, GearSlot::Rig, 132.0, 74.0, &inv, None);
                        gear_slot(r, GearSlot::Backpack, 132.0, 74.0, &inv, None);
                    });
                });
            });
            c.spawn(Node { height: px(8), ..default() });
            let hands = inv.hand_item().map(|i| match i.id.magazine() {
                Some((cap, _)) => format!("{}  ({}/{})", i.id.def().name, i.loaded, cap),
                None => i.id.def().name.to_string(),
            }).unwrap_or("Nothing".into());
            label_row(c, "IN HANDS", &hands);
            c.spawn(Node { height: px(14), ..default() });
            label_row(c, "HEALTH", &format!("{:.0}", vitals.health));
            label_row(c, "ENERGY", &format!("{:.0}", vitals.energy));
            label_row(c, "HYDRATION", &format!("{:.0}", vitals.hydration));
            let load = inv.load();
            let (tier, col) = load_label(&load);
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                r.spawn((Text::new("WEIGHT"), font(11.0), TextColor(MUTED)));
                r.spawn((Text::new(format!("{:.1} / {:.0} kg  {tier}", load.kg, load.comfy)), font(12.0), TextColor(col)));
            });
            load_meter(c, &load);
            c.spawn(Node { height: px(18), ..default() });
            c.spawn((
                Text::new("Click or drag: pick up / place.  R: rotate held item.\nRight-click: item menu (examine, use, equip, unload).\nShift-click: quick move.  Drag weapons and tools onto\nthe slots by your character; the number keys draw them.\nDrop a bigger backpack or rig on its slot to wear it."),
                font(11.0),
                TextColor(MUTED),
            ));
        });
        // Player containers.
        column(p, "INVENTORY", 330.0, |c| {
            section(c, "POCKETS");
            grid_node(c, &inv.pockets, GridRef::Pockets);
            if let Some((_, g)) = &inv.rig {
                section(c, "RIG");
                grid_node(c, g, GridRef::Rig);
            }
            if let Some((_, g)) = &inv.backpack {
                section(c, "BACKPACK");
                grid_node(c, g, GridRef::Backpack);
            }
        });
        // Loot or crafting.
        if let Some(lb) = lootbox {
            let title = if lb.hidden.is_empty() { lb.name.to_uppercase() } else { format!("{}  |  SEARCHING...", lb.name.to_uppercase()) };
            let found = lb.grid.items.iter().filter(|p| !lb.is_hidden(p.item.uid)).count();
            column(p, &title, 330.0, |c| {
                grid_node_hidden(c, &lb.grid, GridRef::Loot, &lb.hidden, fresh.uid);
                let live = found > 0;
                c.spawn((
                    Node { margin: UiRect::top(px(10)), padding: UiRect::axes(px(12), px(6)), border: UiRect::all(px(1)), align_self: AlignSelf::FlexStart, ..default() },
                    BackgroundColor(if live { Color::srgba(0.25, 0.22, 0.12, 0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.03) }),
                    BorderColor::all(if live { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.08) }),
                ))
                .observe(on_take_all)
                .with_children(|b| {
                    b.spawn((Text::new(if live { format!("TAKE ALL  ({found})") } else { "TAKE ALL".into() }), font(12.0), TextColor(if live { TEXT } else { MUTED }), Pickable::IGNORE));
                });
            });
        } else {
            column(p, if bench { "CRAFTING  |  WORKBENCH" } else { "CRAFTING" }, 330.0, |c| {
                for (i, r) in RECIPES.iter().enumerate() {
                    let can_station = r.station == Station::Hand || bench;
                    let ok = can_station && inv.has_all(r.needs);
                    let needs: Vec<String> = r.needs.iter().map(|(id, n)| format!("{} {} ({})", n, id.def().short.to_lowercase(), inv.count(*id))).collect();
                    c.spawn((
                        CraftButton(i),
                        Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(px(8), px(5)), margin: UiRect::bottom(px(4)), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(if ok { Color::srgba(0.25, 0.22, 0.12, 0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.03) }),
                        BorderColor::all(if ok { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.06) }),
                    ))
                    .observe(on_craft)
                    .with_children(|b| {
                        let qty = if r.qty > 1 { format!(" x{}", r.qty) } else { String::new() };
                        let station = if r.station == Station::Workbench { "  |  workbench" } else { "" };
                        b.spawn((Text::new(format!("{}{}{}", r.out.def().name, qty, station)), font(13.0), TextColor(if ok { TEXT } else { MUTED }), Pickable::IGNORE));
                        b.spawn((Text::new(needs.join(", ")), font(11.0), TextColor(MUTED), Pickable::IGNORE));
                    });
                }
            });
        }
        // Item tooltip, bottom centre.
        p.spawn((
            Node { position_type: PositionType::Absolute, bottom: px(26), left: percent(50), width: px(520), margin: UiRect::left(px(-260)), padding: UiRect::axes(px(14), px(9)), flex_direction: FlexDirection::Column, row_gap: px(3), border: UiRect::all(px(1)), ..default() },
            BackgroundColor(Color::srgba(0.04, 0.045, 0.04, 0.95)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.1)),
            Visibility::Hidden,
            TooltipBox,
            Pickable::IGNORE,
        ))
        .with_children(|t| {
            t.spawn((TooltipTitle, Text::new(""), font(15.0), TextColor(ACCENT), Pickable::IGNORE));
            t.spawn((TooltipBody, Text::new(""), font(12.0), TextColor(TEXT), Pickable::IGNORE));
        });
        // The right-click menu.
        if let Some(m) = ui.menu {
            let g = if m.r == GridRef::Loot { lootbox.map(|l| &l.grid) } else { inv.grid(m.r) };
            if let Some(it) = g.and_then(|g| g.at(m.x, m.y).map(|i| g.items[i].item.clone())) {
                let acts = menu_actions(&it, m.r);
                menu_popup(p, &it, m.at, acts);
            }
        }
        // The right-click menu on an equipped item.
        if let Some((s, at)) = ui.slot_menu {
            if let Some(it) = inv.slot(s).cloned() {
                let acts = slot_actions(&it, inv.hands == Some(it.uid));
                menu_popup(p, &it, at, acts);
            }
        }
        // The examine window.
        if let Some((it, r)) = &ui.examine {
            p.spawn((Dismiss, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), right: px(0), bottom: px(0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), GlobalZIndex(45)))
                .observe(on_dismiss);
            let kit = rifle_kit.single().ok().filter(|_| it.id == ItemId::Rifle && inv.hands == Some(it.uid));
            examine_window(p, it, *r, &inv, kit);
        }
        // The item on the cursor.
        if let Some((it, _)) = &ui.held {
            let (w, h) = it.size();
            p.spawn((HeldNode, Node { position_type: PositionType::Absolute, width: px(w as f32 * CPX - 4.0), height: px(h as f32 * CPX - 4.0), ..default() }, GlobalZIndex(30), Pickable::IGNORE))
                .with_children(|t| item_tile(t, it, 0.0, 0.0));
        }
    });
    ui.root = Some(root);
}

fn column(p: &mut ChildSpawnerCommands, title: &str, width: f32, body: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((Node { flex_direction: FlexDirection::Column, width: px(width), padding: UiRect::all(px(14)), row_gap: px(6), border: UiRect::all(px(1)), ..default() }, BackgroundColor(PANEL), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08))))
        .with_children(|c| {
            c.spawn((Text::new(title), font(14.0), TextColor(ACCENT)));
            c.spawn((Node { height: px(1), margin: UiRect::bottom(px(6)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1))));
            body(c);
        });
}

fn section(c: &mut ChildSpawnerCommands, title: &str) {
    c.spawn((Text::new(title), font(11.0), TextColor(MUTED), Node { margin: UiRect::top(px(6)), ..default() }));
}

fn label_row(c: &mut ChildSpawnerCommands, k: &str, v: &str) {
    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
        r.spawn((Text::new(k), font(11.0), TextColor(MUTED)));
        r.spawn((Text::new(v), font(12.0), TextColor(TEXT)));
    });
}

/// One character slot, `w` x `h` px: its name (and key), the item's picture scaled to fit, its
/// name and rounds or grid size, and a gold edge on whatever is in your hands.
fn gear_slot(c: &mut ChildSpawnerCommands, g: GearSlot, w: f32, h: f32, inv: &Inventory, key: Option<String>) {
    let (label, extra) = match g {
        GearSlot::Weapon(s) => (s.label(), None),
        GearSlot::Rig => ("RIG", inv.rig.as_ref().map(|(_, g)| format!("{}x{}", g.w, g.h))),
        GearSlot::Backpack => ("BACKPACK", inv.backpack.as_ref().map(|(_, g)| format!("{}x{}", g.w, g.h))),
    };
    let item = gear_item(inv, g);
    let in_hands = item.as_ref().is_some_and(|i| inv.hands == Some(i.uid));
    c.spawn((
        g,
        Node { width: px(w), height: px(h), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(if item.is_some() { Color::srgba(1.0, 1.0, 1.0, 0.05) } else { Color::srgba(0.0, 0.0, 0.0, 0.28) }),
        BorderColor::all(if in_hands { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.12) }),
    ))
    .observe(on_gear_click)
    .observe(on_gear_drag_start)
    .observe(|ev: On<PointerOver>, gears: Query<&GearSlot>, mut ui: ResMut<InvUi>| {
        if let Ok(g) = gears.get(ev.event_target()) {
            ui.bypass_change_detection().hover_gear = Some(*g);
        }
    })
    .observe(|ev: On<PointerOut>, gears: Query<&GearSlot>, mut ui: ResMut<InvUi>| {
        if let Ok(g) = gears.get(ev.event_target()) {
            if ui.hover_gear == Some(*g) {
                ui.bypass_change_detection().hover_gear = None;
            }
        }
    })
    .with_children(|t| {
        let title = match &key {
            Some(k) => format!("{label}  [{k}]"),
            None => label.to_string(),
        };
        t.spawn((Text::new(title), font(9.0), TextColor(MUTED), Node { position_type: PositionType::Absolute, left: px(5), top: px(3), ..default() }, Pickable::IGNORE));
        let Some(it) = item else {
            t.spawn((Text::new("EMPTY"), font(10.0), TextColor(MUTED.with_alpha(0.35)), Node { position_type: PositionType::Absolute, left: px(5), bottom: px(4), ..default() }, Pickable::IGNORE));
            return;
        };
        if let Some(img) = crate::icons::icon(it.id) {
            let d = it.id.def();
            let (cw, ch) = (d.w as f32, d.h as f32);
            let (aw, ah) = (w - 14.0, h - 32.0);
            let k = (aw / cw).min(ah / ch);
            let (iw, ih) = (cw * k, ch * k);
            t.spawn((ImageNode::new(img), Node { position_type: PositionType::Absolute, left: px((w - 2.0 - iw) * 0.5), top: px(15.0 + (ah - ih) * 0.5), width: px(iw), height: px(ih), ..default() }, Pickable::IGNORE));
        }
        let shadow = TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) };
        t.spawn((Text::new(it.id.def().short), font(10.0), TextColor(TEXT.with_alpha(0.85)), shadow, Node { position_type: PositionType::Absolute, left: px(5), bottom: px(3), ..default() }, Pickable::IGNORE));
        let right = match it.id.magazine() {
            Some((cap, _)) => Some(format!("{}/{}", it.loaded, cap)),
            None => extra,
        };
        if let Some(r) = right {
            t.spawn((Text::new(r), font(11.0), TextColor(ACCENT), shadow, Node { position_type: PositionType::Absolute, right: px(5), bottom: px(3), ..default() }, Pickable::IGNORE));
        }
        if in_hands {
            // A gold strip along the top: fits even the narrow tool slots, unlike a label.
            t.spawn((Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: px(0), height: px(3), ..default() }, BackgroundColor(ACCENT), Pickable::IGNORE));
        }
    });
}

/// A right-click menu at `at`: the item's name, then a button per action.
fn menu_popup(p: &mut ChildSpawnerCommands, it: &Item, at: Vec2, acts: Vec<(MenuAct, &'static str)>) {
    p.spawn((Dismiss, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), right: px(0), bottom: px(0), ..default() }, GlobalZIndex(35))).observe(on_dismiss);
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(at.x + 6.0), top: px(at.y + 6.0), flex_direction: FlexDirection::Column, min_width: px(176), padding: UiRect::all(px(4)), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.045, 0.05, 0.045, 0.97)),
        BorderColor::all(ACCENT.with_alpha(0.45)),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.6), px(0), px(6), px(0), px(14)),
        GlobalZIndex(40),
    ))
    .with_children(|c| {
        c.spawn((Text::new(it.id.def().name.to_uppercase()), font(11.0), TextColor(ACCENT), Node { margin: UiRect::new(px(10), px(10), px(5), px(6)), ..default() }, Pickable::IGNORE));
        for (act, label) in acts {
            c.spawn((MenuButton(act), Node { padding: UiRect::axes(px(10), px(6)), ..default() }, BackgroundColor(Color::NONE)))
                .observe(on_menu)
                .observe(|ev: On<PointerOver>, mut bg: Query<&mut BackgroundColor>| {
                    if let Ok(mut b) = bg.get_mut(ev.event_target()) {
                        b.0 = ACCENT.with_alpha(0.18);
                    }
                })
                .observe(|ev: On<PointerOut>, mut bg: Query<&mut BackgroundColor>| {
                    if let Ok(mut b) = bg.get_mut(ev.event_target()) {
                        b.0 = Color::NONE;
                    }
                })
                .with_children(|b| {
                    b.spawn((Text::new(label), font(13.0), TextColor(TEXT), Pickable::IGNORE));
                });
        }
    });
}

fn item_tile(p: &mut ChildSpawnerCommands, it: &Item, x: f32, y: f32) {
    let (w, h) = it.size();
    let base = it.id.tile_color();
    let label = if it.id.def().cat == Category::Weapon {
        it.id.magazine().map(|(c, _)| format!("{}/{}", it.loaded, c)).unwrap_or_default()
    } else if it.count > 1 {
        it.count.to_string()
    } else {
        String::new()
    };
    let (tw, th) = (w as f32 * CPX - 4.0, h as f32 * CPX - 4.0);
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(x + 1.0), top: px(y + 1.0), width: px(tw), height: px(th), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(base.with_alpha(0.85)),
        // Rare finds get a gold edge, uncommon ones a brighter one.
        BorderColor::all(match it.id.rarity() {
            crate::items::Rarity::Rare => ACCENT,
            crate::items::Rarity::Uncommon => base.lighter(0.25),
            crate::items::Rarity::Common => base.lighter(0.12),
        }),
        Pickable::IGNORE,
    ))
    .with_children(|t| {
        // The item's picture, drawn unrotated and turned 90 degrees when the item is.
        if let Some(img) = crate::icons::icon(it.id) {
            let pad = 3.0;
            let (iw, ih) = if it.rot { (th - pad * 2.0, tw - pad * 2.0) } else { (tw - pad * 2.0, th - pad * 2.0) };
            t.spawn((
                ImageNode::new(img),
                Node { position_type: PositionType::Absolute, left: px((tw - iw) * 0.5 - 1.0), top: px((th - ih) * 0.5 - 1.0), width: px(iw), height: px(ih), ..default() },
                UiTransform { rotation: if it.rot { Rot2::degrees(-90.0) } else { Rot2::IDENTITY }, ..default() },
                Pickable::IGNORE,
            ));
        }
        let shadow = TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) };
        t.spawn((
            Text::new(it.id.def().short),
            font(9.0),
            TextColor(TEXT.with_alpha(0.85)),
            shadow,
            Node { position_type: PositionType::Absolute, right: px(3), top: px(1), ..default() },
            Pickable::IGNORE,
        ));
        t.spawn((Text::new(label), font(11.0), TextColor(ACCENT), shadow, Node { position_type: PositionType::Absolute, right: px(3), bottom: px(1), ..default() }, Pickable::IGNORE));
    });
}

fn grid_node(c: &mut ChildSpawnerCommands, g: &Grid, r: GridRef) {
    grid_node_hidden(c, g, r, &[], None);
}

/// A grid where items still `hidden` (not yet found by searching) show as dark "?" tiles; the
/// one being searched for gets a ring of dots that fills as you search. `fresh` is an item that
/// has just turned up: it gets a flash that fades (see `fresh_glow`).
fn grid_node_hidden(c: &mut ChildSpawnerCommands, g: &Grid, r: GridRef, hidden: &[u32], fresh: Option<u32>) {
    c.spawn((Node { width: px(g.w as f32 * CPX), height: px(g.h as f32 * CPX), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.02))))
        .with_children(|gn| {
            for y in 0..g.h {
                for x in 0..g.w {
                    gn.spawn((
                        Cell { grid: r, x, y },
                        Node { position_type: PositionType::Absolute, left: px(x as f32 * CPX), top: px(y as f32 * CPX), width: px(CPX - 2.0), height: px(CPX - 2.0), border: UiRect::all(px(1)), ..default() },
                        BackgroundColor(Color::srgba(0.1, 0.11, 0.1, 0.9)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.06)),
                    ))
                    .observe(on_cell_click)
                    .observe(on_cell_drag_start)
                    .observe(|ev: On<PointerOver>, cells: Query<&Cell>, mut ui: ResMut<InvUi>| {
                        if let Ok(c) = cells.get(ev.event_target()) {
                            ui.bypass_change_detection().hover = Some((c.grid, c.x, c.y));
                        }
                    })
                    .observe(|ev: On<PointerOut>, cells: Query<&Cell>, mut ui: ResMut<InvUi>| {
                        if let Ok(c) = cells.get(ev.event_target()) {
                            if ui.hover == Some((c.grid, c.x, c.y)) {
                                ui.bypass_change_detection().hover = None;
                            }
                        }
                    });
                }
            }
            for p in &g.items {
                if hidden.contains(&p.item.uid) {
                    hidden_tile(gn, &p.item, p.x as f32 * CPX, p.y as f32 * CPX, hidden.first() == Some(&p.item.uid));
                } else {
                    item_tile(gn, &p.item, p.x as f32 * CPX, p.y as f32 * CPX);
                    if fresh == Some(p.item.uid) {
                        let (w, h) = p.item.size();
                        let col = if p.item.id.rarity() == crate::items::Rarity::Rare { ACCENT } else { Color::srgb(0.95, 0.93, 0.85) };
                        gn.spawn((
                            FreshGlow(col),
                            Node { position_type: PositionType::Absolute, left: px(p.x as f32 * CPX + 1.0), top: px(p.y as f32 * CPX + 1.0), width: px(w as f32 * CPX - 4.0), height: px(h as f32 * CPX - 4.0), border: UiRect::all(px(2)), ..default() },
                            BackgroundColor(col.with_alpha(0.0)),
                            BorderColor::all(col.with_alpha(0.0)),
                            Pickable::IGNORE,
                        ));
                    }
                }
            }
        });
}

fn hidden_tile(p: &mut ChildSpawnerCommands, it: &Item, x: f32, y: f32, current: bool) {
    let (w, h) = it.size();
    p.spawn((
        Node { position_type: PositionType::Absolute, left: px(x + 1.0), top: px(y + 1.0), width: px(w as f32 * CPX - 4.0), height: px(h as f32 * CPX - 4.0), padding: UiRect::all(px(3)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.05, 0.05, 0.05, 0.95)),
        BorderColor::all(if current { ACCENT.with_alpha(0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.08) }),
        Pickable::IGNORE,
    ))
    .with_children(|t| {
        if !current {
            t.spawn((Text::new("?"), font(16.0), TextColor(MUTED.with_alpha(0.5)), Pickable::IGNORE));
            return;
        }
        // The one being searched: a "?" in a ring of dots that light up in turn, like a dial.
        let (tw, th) = (w as f32 * CPX - 6.0, h as f32 * CPX - 6.0);
        let r = (tw.min(th) * 0.5 - 7.0).min(16.0);
        let d = 4.0;
        for i in 0..RING_DOTS {
            let a = i as f32 / RING_DOTS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let (cx, cy) = (tw * 0.5 + r * a.cos(), th * 0.5 + r * a.sin());
            t.spawn((
                SearchDot(i),
                Node { position_type: PositionType::Absolute, left: px(cx - d * 0.5), top: px(cy - d * 0.5), width: px(d), height: px(d), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                Pickable::IGNORE,
            ));
        }
        t.spawn((
            Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: px(tw), height: px(th), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            Pickable::IGNORE,
        ))
        .with_children(|q| {
            q.spawn((Text::new("?"), font(15.0), TextColor(ACCENT), Pickable::IGNORE));
        });
    });
}

#[derive(Component)]
struct SearchBar;

/// One dot of the search ring round the "?" being searched; lights up as the search goes on.
#[derive(Component)]
struct SearchDot(u8);
const RING_DOTS: u8 = 12;

/// The item that just turned up in a search, and how long ago: its tile flashes, then settles.
#[derive(Resource, Default)]
pub struct FreshFind {
    pub uid: Option<u32>,
    pub t: f32,
}

/// The flash laid over a freshly found item's tile (gold for rare finds).
#[derive(Component)]
struct FreshGlow(Color);

#[derive(Component)]
struct TooltipBox;
#[derive(Component)]
struct TooltipTitle;
#[derive(Component)]
struct TooltipBody;

/// Name, type, size, stack and description of the item under the mouse.
fn tooltip(
    ui: Res<InvUi>,
    inv: Res<Inventory>,
    looting: Res<Looting>,
    loot: Query<&LootBox>,
    mut boxes: Query<&mut Visibility, With<TooltipBox>>,
    mut title: Query<&mut Text, (With<TooltipTitle>, Without<TooltipBody>)>,
    mut body: Query<&mut Text, (With<TooltipBody>, Without<TooltipTitle>)>,
) {
    let lb = looting.0.and_then(|e| loot.get(e).ok());
    let item = ui.hover.and_then(|(r, x, y)| {
        let g = if r == GridRef::Loot { lb.map(|l| &l.grid) } else { inv.grid(r) }?;
        let it = &g.items[g.at(x, y)?].item;
        Some((it.clone(), r == GridRef::Loot && lb.is_some_and(|l| l.is_hidden(it.uid))))
    })
    .or_else(|| ui.hover_gear.and_then(|g| gear_item(&inv, g)).map(|it| (it, false)));
    for mut v in &mut boxes {
        *v = if item.is_some() && ui.held.is_none() { Visibility::Inherited } else { Visibility::Hidden };
    }
    let Some((it, hidden)) = item else { return };
    let d = it.id.def();
    let (t, b) = if hidden {
        ("Unknown item".to_string(), "Still searching...".to_string())
    } else {
        let cat = format!("{:?}", d.cat).to_uppercase();
        let (w, h) = it.size();
        let mut extra = format!("{cat}  |  {w}x{h}");
        if let Some((cap, ammo)) = it.id.magazine() {
            extra += &format!("  |  {}/{} {}", it.loaded, cap, ammo.def().short);
        } else if d.stack > 1 {
            extra += &format!("  |  {} / {}", it.count, d.stack);
        }
        (d.name.to_string(), format!("{extra}\n{}", d.desc))
    };
    for mut x in &mut title {
        if x.0 != t {
            x.0 = t.clone();
        }
    }
    for mut x in &mut body {
        if x.0 != b {
            x.0 = b.clone();
        }
    }
}

/// Rummage through the open container: items turn up one at a time.
#[allow(clippy::too_many_arguments)]
pub(crate) fn search_loot(time: Res<Time>, mode: Res<UiMode>, looting: Res<Looting>, mut loot: Query<&mut LootBox>, mut sfx: MessageWriter<crate::audio::Sfx>, mut notify: MessageWriter<Notify>, mut fresh: ResMut<FreshFind>, mut last_sound: Local<f32>) {
    if *mode != UiMode::Inventory {
        return;
    }
    let Some(mut lb) = looting.0.and_then(|e| loot.get_mut(e).ok()) else { return };
    // Items taken out by other means drop off the list.
    let uids: Vec<u32> = lb.grid.items.iter().map(|p| p.item.uid).collect();
    if lb.hidden.iter().any(|u| !uids.contains(u)) {
        lb.hidden.retain(|u| uids.contains(u));
    }
    let Some(&next) = lb.hidden.first() else { return };
    let need = lb.grid.items.iter().find(|p| p.item.uid == next).map(|p| LootBox::search_time(&p.item)).unwrap_or(0.5);
    // The timer ticks without marking the box changed, so the UI only rebuilds when an item turns up.
    let lb_raw = lb.bypass_change_detection();
    lb_raw.search_t += time.delta_secs();
    *last_sound += time.delta_secs();
    if *last_sound > 0.45 {
        *last_sound = 0.0;
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: None });
    }
    if lb_raw.search_t >= need {
        lb.search_t = 0.0;
        lb.hidden.remove(0);
        *fresh = FreshFind { uid: Some(next), t: 0.0 };
        // A rare find gets called out.
        if let Some(p) = lb.grid.items.iter().find(|p| p.item.uid == next) {
            if p.item.id.rarity() == crate::items::Rarity::Rare {
                notify.write(Notify(format!("Rare find: {}", p.item.id.def().name.to_lowercase())));
                sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
            }
        }
    }
}

fn search_bar(looting: Res<Looting>, loot: Query<&LootBox>, mut bars: Query<&mut Node, With<SearchBar>>, mut dots: Query<(&SearchDot, &mut BackgroundColor)>) {
    let Some(lb) = looting.0.and_then(|e| loot.get(e).ok()) else { return };
    let Some(&next) = lb.hidden.first() else { return };
    let need = lb.grid.items.iter().find(|p| p.item.uid == next).map(|p| LootBox::search_time(&p.item)).unwrap_or(0.5);
    let f = (lb.search_t / need).clamp(0.0, 1.0);
    for mut n in &mut bars {
        n.width = percent(f * 100.0);
    }
    // Lit dots up to the progress, the leading one brightest.
    let lit = f * RING_DOTS as f32;
    for (d, mut bg) in &mut dots {
        let i = d.0 as f32;
        let a = if i + 1.0 <= lit { 0.85 } else if i < lit { 0.3 + 0.55 * (lit - i) } else { 0.12 };
        bg.0 = if i < lit { ACCENT.with_alpha(a) } else { Color::srgba(1.0, 1.0, 1.0, a) };
    }
}

/// The flash on a freshly found item: bright at once, fading out over 0.8 s.
fn fresh_glow(time: Res<Time>, mut fresh: ResMut<FreshFind>, mut q: Query<(&FreshGlow, &mut BackgroundColor, &mut BorderColor)>) {
    if fresh.uid.is_none() {
        return;
    }
    fresh.t += time.delta_secs();
    let k = (1.0 - fresh.t / 0.8).clamp(0.0, 1.0);
    for (g, mut bg, mut border) in &mut q {
        bg.0 = g.0.with_alpha(0.32 * k * k);
        *border = BorderColor::all(g.0.with_alpha(0.9 * k));
    }
    if fresh.t > 0.8 {
        fresh.uid = None;
    }
}

fn held_follow(windows: Query<&Window>, mut q: Query<&mut Node, With<HeldNode>>) {
    let Some(pos) = windows.iter().next().and_then(|w| w.cursor_position()) else { return };
    for mut n in &mut q {
        n.left = px(pos.x - 12.0);
        n.top = px(pos.y - 12.0);
    }
}

/// Apply a consumable. Returns true if it was used up.
fn consume(id: ItemId, v: &mut Vitals) -> Option<String> {
    let (h, e, w) = effects(id)?;
    v.health = (v.health + h).min(100.0);
    v.energy = (v.energy + e).clamp(0.0, 100.0);
    v.hydration = (v.hydration + w).clamp(0.0, 100.0);
    Some(format!("Used {}", id.def().name.to_lowercase()))
}

/// Health, energy and hydration a consumable gives.
fn effects(id: ItemId) -> Option<(f32, f32, f32)> {
    Some(match id {
        ItemId::CannedStew => (0.0, 45.0, 0.0),
        ItemId::Crackers => (0.0, 20.0, -5.0),
        ItemId::Water => (0.0, 0.0, 50.0),
        ItemId::Bandage => (15.0, 0.0, 0.0),
        ItemId::Medkit => (55.0, 0.0, 0.0),
        _ => return None,
    })
}

/// Over this many kg you're overweight (shown in red; you move slower).
/// The load's tier as a word and a colour, shared with the HUD.
pub fn load_label(load: &crate::items::Load) -> (&'static str, Color) {
    use crate::items::LoadTier::*;
    match load.tier() {
        Light => ("", TEXT),
        Heavy => ("HEAVY", Color::srgb(0.92, 0.78, 0.4)),
        Overloaded => ("OVERLOADED", Color::srgb(0.95, 0.55, 0.25)),
        Critical => ("TOO HEAVY TO RUN", Color::srgb(0.95, 0.32, 0.25)),
    }
}

/// A bar from 0 to the overloaded limit with marks where each step starts.
fn load_meter(c: &mut ChildSpawnerCommands, load: &crate::items::Load) {
    let full = load.max * 1.1;
    let pct = |kg: f32| (kg / full * 100.0).clamp(0.0, 100.0);
    let col = load_label(load).1;
    c.spawn(Node { height: px(6), margin: UiRect::top(px(5)), border_radius: BorderRadius::all(px(3)), ..default() })
        .insert(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)))
        .with_children(|b| {
            b.spawn((Node { width: percent(pct(load.kg)), height: percent(100), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(col.with_alpha(0.85))));
            for (kg, a) in [(load.comfy, 0.55), (load.heavy, 0.55), (load.max, 0.8)] {
                b.spawn((Node { position_type: PositionType::Absolute, left: percent(pct(kg)), width: px(2), height: px(10), top: px(-2), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, a))));
            }
        });
}

/// Put the held item down at (x, y) in grid `r`, swapping with a single item underneath if the
/// held one fits in its place. Leaves it held (and says so) if it doesn't fit.
#[allow(clippy::too_many_arguments)]
fn place_held(ui: &mut InvUi, inv: &mut Inventory, loot_box: Option<&mut LootBox>, r: GridRef, x: u8, y: u8, notify: &mut MessageWriter<Notify>, sfx: &mut MessageWriter<crate::audio::Sfx>) {
    let Some((item, origin)) = ui.held.take() else { return };
    let g = if r == GridRef::Loot { loot_box.map(|l| &mut l.grid) } else { inv.grid_mut(r) };
    let Some(g) = g else {
        ui.held = Some((item, origin));
        return;
    };
    let placed = match g.place(item, x, y) {
        Ok(()) => true,
        Err(item) => {
            let mut swapped = None;
            if let Some(i) = g.at(x, y) {
                let under = g.items.remove(i);
                let (w, h) = item.size();
                if g.fits(w, h, x, y) && under.item.id != item.id {
                    g.items.push(crate::items::Placed { item: item.clone(), x, y });
                    swapped = Some(under.item);
                } else {
                    g.items.push(under);
                }
            }
            match swapped {
                Some(under) => {
                    ui.held = Some((under, None));
                    true
                }
                None => {
                    ui.held = Some((item, origin));
                    notify.write(Notify("Doesn't fit there".into()));
                    false
                }
            }
        }
    };
    if placed {
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
    }
    inv.dirty = true;
    ui.dirty = true;
}

/// Pressing on an item and moving the mouse picks it up; it drops where the button is released.
#[allow(clippy::too_many_arguments)]
fn on_cell_drag_start(
    ev: On<PointerDragStart>,
    cells: Query<&Cell>,
    mut inv: ResMut<Inventory>,
    mut ui: ResMut<InvUi>,
    looting: Res<Looting>,
    mut loot: Query<&mut LootBox>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    if ev.button != PointerButton::Primary || ui.held.is_some() {
        return;
    }
    let Ok(cell) = cells.get(ev.event_target()) else { return };
    let (r, x, y) = (cell.grid, cell.x, cell.y);
    let mut loot_box = looting.0.and_then(|e| loot.get_mut(e).ok());
    if r == GridRef::Loot && still_hidden(loot_box.as_deref(), x, y) {
        return;
    }
    let g = if r == GridRef::Loot { loot_box.as_mut().map(|l| &mut l.grid) } else { inv.grid_mut(r) };
    let Some(g) = g else { return };
    let Some(i) = g.at(x, y) else { return };
    let placed = g.items.remove(i);
    ui.held = Some((placed.item, Some((r, placed.x, placed.y))));
    ui.dragging = true;
    ui.dirty = true;
    inv.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
}

/// Finish a drag: drop on the cell under the mouse, or put the item back where it came from.
#[allow(clippy::too_many_arguments)]
fn drop_dragged(
    mouse: Res<ButtonInput<MouseButton>>,
    mut ui: ResMut<InvUi>,
    mut inv: ResMut<Inventory>,
    looting: Res<Looting>,
    mut loot: Query<&mut LootBox>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    if !ui.dragging || !mouse.just_released(MouseButton::Left) {
        return;
    }
    ui.dragging = false;
    let Some((dragged, origin)) = ui.held.clone() else { return };
    let mut loot_box = looting.0.and_then(|e| loot.get_mut(e).ok());
    let on_gear = ui.hover_gear;
    let target = ui.hover.or(origin);
    if let Some(g) = on_gear {
        drop_on_gear(g, &mut ui, &mut inv, &mut notify, &mut sfx);
    } else if let Some((r, x, y)) = target {
        place_held(&mut ui, &mut inv, loot_box.as_deref_mut(), r, x, y, &mut notify, &mut sfx);
    }
    // Didn't fit where it was dropped: put it back home, so a fumbled drag doesn't leave it on
    // the cursor. (After a swap the cursor holds a different item, which stays held.)
    let still_held = ui.held.as_ref().is_some_and(|(it, _)| it.uid == dragged.uid);
    if still_held {
        match origin {
            Some((r, x, y)) if on_gear.is_some() || target != origin => place_held(&mut ui, &mut inv, loot_box.as_deref_mut(), r, x, y, &mut notify, &mut sfx),
            None => {
                if let Some(s) = ui.held_slot.filter(|s| inv.slot(*s).is_none()) {
                    if let Some((it, _)) = ui.held.take() {
                        let _ = inv.equip(s, it);
                        ui.dirty = true;
                    }
                }
            }
            _ => {}
        }
    }
    if ui.held.is_none() {
        ui.held_slot = None;
    }
}

/// Take every item that's been found in the open container, as far as it fits.
fn on_take_all(_ev: On<PointerClick>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, looting: Res<Looting>, mut loot: Query<&mut LootBox>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Some(mut lb) = looting.0.and_then(|e| loot.get_mut(e).ok()) else { return };
    let (found, hidden): (Vec<_>, Vec<_>) = std::mem::take(&mut lb.grid.items).into_iter().partition(|p| !lb.is_hidden(p.item.uid));
    lb.grid.items = hidden;
    let mut took = 0;
    for p in found {
        match inv.add(p.item) {
            None => took += 1,
            Some(rest) => lb.grid.items.push(crate::items::Placed { item: rest, x: p.x, y: p.y }),
        }
    }
    if took > 0 {
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    }
    if lb.grid.items.iter().any(|p| !lb.is_hidden(p.item.uid)) {
        notify.write(Notify("No room for the rest".into()));
    }
    inv.dirty = true;
    ui.dirty = true;
}

/// Container prompts say what's left: "Search shelves" until it's been searched, then
/// "Loot shelves", or "Shelves: empty".
fn loot_labels(mut q: Query<(&LootBox, &mut Interactable), Changed<LootBox>>) {
    for (lb, mut it) in &mut q {
        if it.kind != Interact::Loot || lb.name == "Dropped items" {
            continue;
        }
        let name = lb.name.to_lowercase();
        let label = if !lb.hidden.is_empty() {
            format!("Search {name}")
        } else if lb.grid.items.is_empty() {
            format!("{}: empty", lb.name)
        } else {
            format!("Loot {name} ({})", lb.grid.items.len())
        };
        if it.label != label {
            it.label = label;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn on_cell_click(
    ev: On<PointerClick>,
    cells: Query<&Cell>,
    keys: Res<ButtonInput<KeyCode>>,
    mut inv: ResMut<Inventory>,
    mut ui: ResMut<InvUi>,
    looting: Res<Looting>,
    mut loot: Query<&mut LootBox>,
    windows: Query<&Window>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    let Ok(cell) = cells.get(ev.event_target()) else { return };
    let (r, x, y) = (cell.grid, cell.x, cell.y);
    ui.dirty = true;
    let mut loot_box = looting.0.and_then(|e| loot.get_mut(e).ok());
    macro_rules! grid {
        () => {
            if r == GridRef::Loot { loot_box.as_mut().map(|l| &mut l.grid) } else { inv.grid_mut(r) }
        };
    }
    match ev.button {
        PointerButton::Primary => {
            if ui.dragging {
                return;
            }
            if ui.held.is_some() {
                place_held(&mut ui, &mut inv, loot_box.as_deref_mut(), r, x, y, &mut notify, &mut sfx);
                return;
            }
            let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            if r == GridRef::Loot && still_hidden(loot_box.as_deref(), x, y) {
                return;
            }
            let Some(g) = grid!() else { return };
            let Some(i) = g.at(x, y) else { return };
            let placed = g.items.remove(i);
            if shift {
                let rest = if r == GridRef::Loot {
                    inv.add(placed.item)
                } else if let Some(lb) = loot_box.as_mut() {
                    lb.grid.insert(placed.item)
                } else {
                    Some(placed.item)
                };
                if let Some(it) = rest {
                    let g = if r == GridRef::Loot { loot_box.as_mut().map(|l| &mut l.grid) } else { inv.grid_mut(r) };
                    if let Some(g) = g {
                        g.items.push(crate::items::Placed { item: it, x: placed.x, y: placed.y });
                    }
                    notify.write(Notify("No room".into()));
                }
            } else {
                ui.held = Some((placed.item, Some((r, placed.x, placed.y))));
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
            inv.dirty = true;
        }
        PointerButton::Secondary => {
            if ui.held.is_some() || (r == GridRef::Loot && still_hidden(loot_box.as_deref(), x, y)) {
                return;
            }
            let Some(g) = grid!() else { return };
            if g.at(x, y).is_none() {
                return;
            }
            let at = windows.iter().next().and_then(|w| w.cursor_position()).unwrap_or(Vec2::new(400.0, 300.0));
            ui.menu = Some(ItemMenu { at, r, x, y });
        }
        _ => {}
    }
}

/// The grid `r`: one of the player's, or the open container's.
fn grid_in<'a>(r: GridRef, inv: &'a mut Inventory, lb: Option<&'a mut LootBox>) -> Option<&'a mut Grid> {
    if r == GridRef::Loot { lb.map(|l| &mut l.grid) } else { inv.grid_mut(r) }
}

/// What the right-click menu offers for an item, best first.
fn menu_actions(it: &Item, r: GridRef) -> Vec<(MenuAct, &'static str)> {
    let mut v = vec![(MenuAct::Examine, "Examine")];
    let in_loot = r == GridRef::Loot;
    match it.id.def().cat {
        Category::Food if it.id == ItemId::Water => v.push((MenuAct::Use, "Drink")),
        Category::Food => v.push((MenuAct::Use, "Eat")),
        Category::Medical => v.push((MenuAct::Use, "Use")),
        Category::Weapon | Category::Tool if !in_loot => v.push((MenuAct::Equip, "Equip")),
        Category::Backpack | Category::Rig => v.push((MenuAct::Use, "Equip")),
        _ => {}
    }
    if !in_loot && it.id.magazine().is_some() && it.loaded > 0 {
        v.push((MenuAct::Unload, "Unload rounds"));
    }
    v.push(if in_loot { (MenuAct::Take, "Take") } else { (MenuAct::Discard, "Discard") });
    v
}

/// What the right-click menu offers for an equipped weapon or tool.
fn slot_actions(it: &Item, in_hands: bool) -> Vec<(MenuAct, &'static str)> {
    let mut v = vec![(MenuAct::Examine, "Examine"), (MenuAct::Use, if in_hands { "Put away" } else { "Hold in hands" })];
    if it.id.magazine().is_some() && it.loaded > 0 {
        v.push((MenuAct::Unload, "Unload rounds"));
    }
    v.push((MenuAct::Unequip, "Unequip (to your bags)"));
    v.push((MenuAct::Discard, "Discard"));
    v
}

/// Equip the weapon or tool at (x, y) in grid `r`: into an empty slot that takes it, or in
/// place of what's in that slot (which goes where this one was, or into your bags).
fn equip_from(r: GridRef, x: u8, y: u8, inv: &mut Inventory, ui: &mut InvUi, notify: &mut MessageWriter<Notify>) {
    let Some(g) = inv.grid_mut(r) else { return };
    let Some(i) = g.at(x, y) else { return };
    let id = g.items[i].item.id;
    let Some(s) = Slot::ALL.into_iter().find(|s| s.accepts(id) && inv.slot(*s).is_none()).or_else(|| Slot::ALL.into_iter().find(|s| s.accepts(id))) else { return };
    let Some(g) = inv.grid_mut(r) else { return };
    let placed = g.items.remove(i);
    match inv.equip(s, placed.item) {
        Ok(old) => {
            if let Some(old) = old {
                let back = inv.grid_mut(r).map(|g| g.place(old.clone(), placed.x, placed.y)).unwrap_or(Err(old));
                if let Err(old) = back {
                    if let Some(old) = inv.stow(old) {
                        ui.held = Some((old, None));
                    }
                }
            }
            notify.write(Notify(format!("Equipped {} ({})", id.def().name.to_lowercase(), s.label().to_lowercase())));
        }
        Err(it) => {
            if let Some(g) = inv.grid_mut(r) {
                g.items.push(crate::items::Placed { item: it, x: placed.x, y: placed.y });
            }
        }
    }
    inv.dirty = true;
}

/// A menu action on an equipped item.
fn slot_act(s: Slot, act: MenuAct, inv: &mut Inventory, ui: &mut InvUi, notify: &mut MessageWriter<Notify>, sfx: &mut MessageWriter<crate::audio::Sfx>, commands: &mut Commands, at: Vec3) {
    let Some(it) = inv.slot(s).cloned() else { return };
    match act {
        MenuAct::Examine => ui.examine = Some((it, GridRef::Pockets)),
        MenuAct::Use => inv.hands = if inv.hands == Some(it.uid) { None } else { Some(it.uid) },
        MenuAct::Unload => {
            let Some((_, ammo)) = it.id.magazine() else { return };
            let n = it.loaded;
            if let Some(gun) = inv.find_mut(it.uid) {
                gun.loaded = 0;
            }
            if let Some(rest) = inv.add(Item::new(ammo, n)) {
                if let Some(gun) = inv.find_mut(it.uid) {
                    gun.loaded += rest.count;
                }
                notify.write(Notify("No room for all the rounds".into()));
            } else {
                notify.write(Notify(format!("Unloaded {n} rounds")));
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
        MenuAct::Unequip => {
            let Some(item) = inv.unequip(s) else { return };
            if let Some(back) = inv.stow(item) {
                let _ = inv.equip(s, back);
                notify.write(Notify("No room in your bags".into()));
            } else {
                sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
            }
        }
        MenuAct::Discard => {
            let Some(item) = inv.unequip(s) else { return };
            let name = item.id.def().name.to_lowercase();
            commands.spawn((Name::new("Dropped items"), Transform::from_translation(at), Visibility::default(), LootBox::open("Dropped items", 4, 4, vec![item]), Interactable { kind: Interact::Loot, label: "Pick up dropped items".into(), radius: 0.6 }));
            notify.write(Notify(format!("Dropped {name}")));
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
        _ => {}
    }
    inv.dirty = true;
}

/// Eat, drink, use, hold or equip the item at (x, y).
#[allow(clippy::too_many_arguments)]
fn use_item(r: GridRef, x: u8, y: u8, inv: &mut Inventory, ui: &mut InvUi, mut lb: Option<&mut LootBox>, vitals: &mut Vitals, notify: &mut MessageWriter<Notify>) {
    let Some(g) = grid_in(r, inv, lb.as_deref_mut()) else { return };
    let Some(i) = g.at(x, y) else { return };
    let it = g.items[i].item.clone();
    match it.id.def().cat {
        Category::Food | Category::Medical => {
            if let Some(msg) = consume(it.id, vitals) {
                let p = &mut g.items[i];
                p.item.count -= 1;
                if p.item.count == 0 {
                    g.items.remove(i);
                }
                notify.write(Notify(msg));
            }
        }
        Category::Weapon | Category::Tool => {
            if r == GridRef::Loot {
                notify.write(Notify("Take it first".into()));
            } else {
                inv.hands = Some(it.uid);
            }
        }
        Category::Backpack | Category::Rig => {
            let placed = g.items.remove(i);
            match inv.equip_container(placed.item) {
                Ok(old) => {
                    if let Some(old) = old {
                        ui.held = Some((old, None));
                    }
                    notify.write(Notify(format!("Equipped {}", it.id.def().name.to_lowercase())));
                }
                Err(back) => {
                    if let Some(g) = grid_in(r, inv, lb.as_deref_mut()) {
                        g.items.push(crate::items::Placed { item: back, x: placed.x, y: placed.y });
                    }
                    notify.write(Notify("Your gear won't fit in that".into()));
                }
            }
        }
        _ => {}
    }
    inv.dirty = true;
}

#[allow(clippy::too_many_arguments)]
fn on_menu(
    ev: On<PointerClick>,
    buttons: Query<&MenuButton>,
    mut inv: ResMut<Inventory>,
    mut ui: ResMut<InvUi>,
    looting: Res<Looting>,
    mut loot: Query<&mut LootBox>,
    mut vitals: ResMut<Vitals>,
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
    mut commands: Commands,
    player: Query<&Transform, With<Player>>,
) {
    let Ok(&MenuButton(act)) = buttons.get(ev.event_target()) else { return };
    if let Some((s, _)) = ui.slot_menu.take() {
        ui.dirty = true;
        let at = player.single().map(|t| t.translation).unwrap_or_default();
        slot_act(s, act, &mut inv, &mut ui, &mut notify, &mut sfx, &mut commands, at);
        return;
    }
    let Some(m) = ui.menu.take() else { return };
    ui.dirty = true;
    let mut lb = looting.0.and_then(|e| loot.get_mut(e).ok());
    let (r, x, y) = (m.r, m.x, m.y);
    match act {
        MenuAct::Examine => {
            let item = grid_in(r, &mut inv, lb.as_deref_mut()).and_then(|g| g.at(x, y).map(|i| g.items[i].item.clone()));
            ui.examine = item.map(|it| (it, r));
        }
        MenuAct::Use => use_item(r, x, y, &mut inv, &mut ui, lb.as_deref_mut(), &mut vitals, &mut notify),
        MenuAct::Equip => equip_from(r, x, y, &mut inv, &mut ui, &mut notify),
        MenuAct::Unequip => {}
        MenuAct::Unload => {
            let Some(g) = inv.grid_mut(r) else { return };
            let Some(i) = g.at(x, y) else { return };
            let it = &mut g.items[i].item;
            let Some((_, ammo)) = it.id.magazine() else { return };
            let (n, uid) = (it.loaded, it.uid);
            it.loaded = 0;
            if let Some(rest) = inv.add(Item::new(ammo, n)) {
                if let Some(gun) = inv.find_mut(uid) {
                    gun.loaded += rest.count;
                }
                notify.write(Notify("No room for all the rounds".into()));
            } else {
                notify.write(Notify(format!("Unloaded {n} rounds")));
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
        MenuAct::Take => {
            let Some(l) = lb.as_deref_mut() else { return };
            let Some(i) = l.grid.at(x, y) else { return };
            let placed = l.grid.items.remove(i);
            if let Some(rest) = inv.add(placed.item) {
                l.grid.items.push(crate::items::Placed { item: rest, x: placed.x, y: placed.y });
                notify.write(Notify("No room".into()));
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
        }
        MenuAct::Discard => {
            let Some(g) = inv.grid_mut(r) else { return };
            let Some(i) = g.at(x, y) else { return };
            let it = g.items.remove(i).item;
            if inv.hands == Some(it.uid) {
                inv.hands = None;
            }
            let name = it.id.def().name.to_lowercase();
            let pos = player.single().map(|t| t.translation).unwrap_or_default();
            commands.spawn((Name::new("Dropped items"), Transform::from_translation(pos), Visibility::default(), LootBox::open("Dropped items", 4, 4, vec![it]), Interactable { kind: Interact::Loot, label: "Pick up dropped items".into(), radius: 0.6 }));
            notify.write(Notify(format!("Dropped {name}")));
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
    }
    inv.dirty = true;
}

fn on_dismiss(ev: On<PointerClick>, d: Query<(), With<Dismiss>>, mut ui: ResMut<InvUi>) {
    if d.contains(ev.event_target()) {
        ui.menu = None;
        ui.slot_menu = None;
        ui.examine = None;
        ui.dirty = true;
    }
}

/// The examine window: a big picture, what the item is, what it does and what it's for.
fn examine_window(p: &mut ChildSpawnerCommands, it: &Item, r: GridRef, inv: &Inventory, kit: Option<&crate::guns::GunKit>) {
    let d = it.id.def();
    let rows = examine_stats(it, r, inv, kit);
    p.spawn((
        Node { position_type: PositionType::Absolute, top: px(70), left: percent(50), width: px(620), margin: UiRect::left(px(-310)), flex_direction: FlexDirection::Column, padding: UiRect::all(px(18)), row_gap: px(8), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.05, 0.055, 0.05, 0.98)),
        BorderColor::all(ACCENT.with_alpha(0.5)),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.7), px(0), px(10), px(0), px(30)),
        GlobalZIndex(50),
    ))
    .with_children(|w| {
        // Title bar: name and a close button.
        w.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|t| {
            t.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|n| {
                n.spawn((Text::new(d.name.to_uppercase()), font(20.0), TextColor(ACCENT)));
                let cat = format!("{:?}", d.cat).to_uppercase();
                n.spawn((Text::new(format!("{cat}  |  {} x {} cells", d.w, d.h)), font(11.0), TextColor(MUTED)));
            });
            t.spawn((Dismiss, Node { padding: UiRect::axes(px(12), px(5)), border: UiRect::all(px(1)), ..default() }, BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.15)), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04))))
                .observe(on_dismiss)
                .with_children(|b| {
                    b.spawn((Text::new("CLOSE"), font(12.0), TextColor(TEXT), Pickable::IGNORE));
                });
        });
        // The picture, as large as it stays sharp, on a dark backdrop.
        let (cw, ch) = (d.w as f32, d.h as f32);
        let cell = (580.0 / cw).min(220.0 / ch).min(120.0);
        w.spawn((
            Node { width: percent(100), height: px(ch * cell + 24.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(px(1)), ..default() },
            BackgroundColor(it.id.tile_color().with_alpha(0.35)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.07)),
        ))
        .with_children(|b| {
            if let Some(img) = crate::icons::icon(it.id) {
                b.spawn((ImageNode::new(img), Node { width: px(cw * cell), height: px(ch * cell), ..default() }, Pickable::IGNORE));
            }
        });
        w.spawn((Text::new(it.id.lore()), font(13.0), TextColor(TEXT), Node { margin: UiRect::vertical(px(2)), ..default() }));
        w.spawn((Node { height: px(1), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1))));
        // Stats in two columns.
        w.spawn(Node { width: percent(100), flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: px(28), row_gap: px(4), ..default() }).with_children(|g| {
            for (k, v) in rows {
                g.spawn(Node { width: px(270), justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|row| {
                    row.spawn((Text::new(k), font(11.0), TextColor(MUTED)));
                    row.spawn((Text::new(v), font(12.0), TextColor(TEXT)));
                });
            }
        });
        let uses = used_in(it.id);
        if !uses.is_empty() {
            w.spawn((Text::new(format!("USED IN:  {}", uses.join(",  "))), font(11.0), TextColor(MUTED), Node { margin: UiRect::top(px(4)), ..default() }));
        }
        if let Some(k) = kit {
            let parts: Vec<&str> = crate::guns::AK_SLOTS
                .iter()
                .enumerate()
                .filter(|(i, s)| k.available(*i) && s.options[k.parts[*i]].0 != "none")
                .map(|(i, s)| s.options[k.parts[i]].1)
                .collect();
            w.spawn((Text::new(format!("FITTED:  {}", parts.join(",  "))), font(11.0), TextColor(MUTED)));
        }
        w.spawn((Text::new("Esc, or click outside, to close"), font(10.0), TextColor(MUTED.with_alpha(0.7)), Node { align_self: AlignSelf::FlexEnd, ..default() }));
    });
}

/// The facts shown in the examine window.
fn examine_stats(it: &Item, r: GridRef, inv: &Inventory, kit: Option<&crate::guns::GunKit>) -> Vec<(String, String)> {
    let d = it.id.def();
    let mut v: Vec<(String, String)> = Vec::new();
    let kg = it.id.weight();
    v.push(("RARITY".into(), format!("{:?}", it.id.rarity()).to_uppercase()));
    if d.stack > 1 {
        v.push(("STACK".into(), format!("{} / {}", it.count, d.stack)));
        v.push(("WEIGHT".into(), format!("{:.2} kg  ({} kg each)", kg * it.count as f32, trim(kg))));
    } else {
        v.push(("WEIGHT".into(), format!("{} kg", trim(kg))));
    }
    if let Some((dmg, rpm, hip, ads, reload)) = crate::weapons::gun_info(it.id) {
        let (cap, ammo) = it.id.magazine().unwrap_or((0, ItemId::Ammo9));
        v.push(("CALIBRE".into(), ammo.def().name.trim_end_matches(" rounds").to_string()));
        v.push(("MAGAZINE".into(), format!("{} / {}", it.loaded, cap)));
        v.push(("DAMAGE".into(), format!("{dmg:.0} per hit")));
        v.push(("RATE OF FIRE".into(), format!("{rpm:.0} rpm{}", if crate::weapons::can_auto(it.id) { ", auto" } else if it.id == ItemId::Mr133 { ", pump" } else { ", semi" })));
        let ads = if kit.is_some_and(|k| k.has_dot()) { format!("{ads:.2} deg, red dot") } else { format!("{ads:.2} deg") };
        v.push(("SPREAD AIMED".into(), ads));
        v.push(("SPREAD HIP".into(), format!("{hip:.1} deg")));
        v.push(("RELOAD".into(), format!("{reload:.1} s")));
        let spare = inv.count(ammo);
        v.push(("SPARE ROUNDS".into(), spare.to_string()));
    }
    let fits: Vec<ItemId> = crate::items::GUNS.into_iter().filter(|g| g.magazine().is_some_and(|(_, a)| a == it.id)).collect();
    if let Some(&gun) = fits.first() {
        v.push(("FITS".into(), fits.iter().map(|g| g.def().short).collect::<Vec<_>>().join(", ")));
        if let Some((dmg, ..)) = crate::weapons::gun_info(gun) {
            v.push(("DAMAGE".into(), format!("{dmg:.0} per {}", if gun == ItemId::Mr133 { "shell" } else { "hit" })));
        }
    }
    if let Some((h, e, w)) = effects(it.id) {
        for (k, x) in [("HEALTH", h), ("ENERGY", e), ("HYDRATION", w)] {
            if x != 0.0 {
                v.push((k.into(), format!("{x:+.0}")));
            }
        }
    }
    if let Some((gw, gh)) = it.id.grid() {
        v.push(("STORAGE".into(), format!("{gw} x {gh}  ({} cells)", gw as u16 * gh as u16)));
    }
    match it.id {
        ItemId::Hatchet => v.push(("GATHERS".into(), "Wood, from trees".into())),
        ItemId::Pickaxe => v.push(("GATHERS".into(), "Stone and iron ore".into())),
        _ => {}
    }
    if matches!(d.cat, Category::Valuable | Category::Electronics) {
        v.push(("USE".into(), "Barter goods".into()));
    }
    if r == GridRef::Loot {
        v.push(("WHERE".into(), "In the container".into()));
    } else if inv.hands == Some(it.uid) {
        v.push(("WHERE".into(), "In your hands".into()));
    }
    v
}

/// Crafting recipes and building pieces that use `id`.
fn used_in(id: ItemId) -> Vec<String> {
    let mut v: Vec<String> = RECIPES.iter().filter(|r| r.needs.iter().any(|(n, _)| *n == id)).map(|r| r.out.def().name.to_string()).collect();
    for piece in [Piece::Foundation, Piece::Wall, Piece::Floor, Piece::Door, Piece::Campfire, Piece::Storage, Piece::Workbench, Piece::SleepingBag] {
        if piece.cost().iter().any(|(n, _)| *n == id) {
            v.push(piece.name().to_lowercase());
        }
    }
    v.dedup();
    v
}

fn trim(kg: f32) -> String {
    let s = format!("{kg:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Put the held item on a character slot: a weapon or tool in a slot that takes it (what was
/// there comes onto the cursor), or a backpack or rig to wear. Returns whether it went on.
fn drop_on_gear(g: GearSlot, ui: &mut InvUi, inv: &mut Inventory, notify: &mut MessageWriter<Notify>, sfx: &mut MessageWriter<crate::audio::Sfx>) -> bool {
    let Some((item, origin)) = ui.held.take() else { return false };
    ui.dirty = true;
    inv.dirty = true;
    let res = match g {
        GearSlot::Weapon(s) => inv.equip(s, item).map_err(|it| (it, format!("That doesn't go in the {} slot", s.label().to_lowercase()))),
        GearSlot::Rig | GearSlot::Backpack => {
            let want = if g == GearSlot::Rig { Category::Rig } else { Category::Backpack };
            if item.id.def().cat != want {
                Err((item, if g == GearSlot::Rig { "That's not a rig".to_string() } else { "That's not a backpack".to_string() }))
            } else {
                inv.equip_container(item).map_err(|it| (it, "Your gear won't fit in that".to_string()))
            }
        }
    };
    match res {
        Ok(old) => {
            ui.held = old.map(|o| (o, None));
            ui.held_slot = None;
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
            true
        }
        Err((it, why)) => {
            ui.held = Some((it, origin));
            notify.write(Notify(why));
            false
        }
    }
}

/// Take what's equipped in slot `s` onto the cursor.
fn pick_from_slot(s: Slot, ui: &mut InvUi, inv: &mut Inventory, sfx: &mut MessageWriter<crate::audio::Sfx>) -> bool {
    let Some(it) = inv.unequip(s) else { return false };
    ui.held = Some((it, None));
    ui.held_slot = Some(s);
    ui.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    true
}

/// Click a character slot: put the held item on it, or pick up what's there. Right-click an
/// equipped weapon or tool for its menu.
#[allow(clippy::too_many_arguments)]
fn on_gear_click(ev: On<PointerClick>, gears: Query<&GearSlot>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, windows: Query<&Window>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(&g) = gears.get(ev.event_target()) else { return };
    match ev.button {
        PointerButton::Primary => {
            if ui.dragging {
                return;
            }
            if ui.held.is_some() {
                drop_on_gear(g, &mut ui, &mut inv, &mut notify, &mut sfx);
            } else if let GearSlot::Weapon(s) = g {
                pick_from_slot(s, &mut ui, &mut inv, &mut sfx);
            }
        }
        PointerButton::Secondary => {
            if let (GearSlot::Weapon(s), None) = (g, &ui.held) {
                if inv.slot(s).is_some() {
                    let at = windows.iter().next().and_then(|w| w.cursor_position()).unwrap_or(Vec2::new(400.0, 300.0));
                    ui.menu = None;
                    ui.slot_menu = Some((s, at));
                    ui.dirty = true;
                }
            }
        }
        _ => {}
    }
}

/// Dragging from a weapon or tool slot picks the item up; it drops where the button is released.
fn on_gear_drag_start(ev: On<PointerDragStart>, gears: Query<&GearSlot>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    if ev.button != PointerButton::Primary || ui.held.is_some() {
        return;
    }
    if let Ok(&GearSlot::Weapon(s)) = gears.get(ev.event_target()) {
        if pick_from_slot(s, &mut ui, &mut inv, &mut sfx) {
            ui.dragging = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn on_craft(
    ev: On<PointerClick>,
    buttons: Query<&CraftButton>,
    mut inv: ResMut<Inventory>,
    mut ui: ResMut<InvUi>,
    player: Query<&Transform, With<Player>>,
    benches: Query<(&Structure, &GlobalTransform)>,
    mut notify: MessageWriter<Notify>,
    mut crafted: MessageWriter<crate::story::Crafted>,
) {
    let Ok(b) = buttons.get(ev.event_target()) else { return };
    let r = &RECIPES[b.0];
    ui.dirty = true;
    if r.station == Station::Workbench && !near_bench(&player, &benches) {
        notify.write(Notify("Needs a workbench nearby".into()));
        return;
    }
    if !inv.has_all(r.needs) {
        notify.write(Notify("Missing materials".into()));
        return;
    }
    for (id, n) in r.needs {
        inv.take(*id, *n as u32);
    }
    let out = if r.out.magazine().is_some() { Item::loaded(r.out, 0) } else { Item::new(r.out, r.qty) };
    crafted.write(crate::story::Crafted(r.out, r.qty as u32));
    if let Some(rest) = inv.add(out) {
        ui.held = Some((rest, None));
        notify.write(Notify("No room: item is on your cursor".into()));
    } else {
        notify.write(Notify(format!("Crafted {}", r.out.def().name.to_lowercase())));
    }
}

/// Is the item at (x, y) in this container still unfound?
fn still_hidden(lb: Option<&LootBox>, x: u8, y: u8) -> bool {
    let Some(lb) = lb else { return false };
    lb.grid.at(x, y).is_some_and(|i| lb.is_hidden(lb.grid.items[i].item.uid))
}
