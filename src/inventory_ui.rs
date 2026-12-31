//! Tarkov-style inventory screen: grid containers where items have shapes, click to pick up and
//! place, R to rotate, right-click to use or equip, shift-click to quick-move. Also the loot
//! panel for crates, bodies and storage, and the crafting list.

use crate::{
    Interact, Interactable, Looting, Notify, UiMode,
    building::{Piece, Structure},
    health::{Body, Medic, Part},
    hud::font,
    mags::Press,
    items::{Category, CraftGroup, Grid, GridRef, Inventory, Item, ItemId, LootBox, RECIPES, Slot, Station},
    player::{Player, Vitals},
};
use bevy::prelude::*;

/// One cell, in px.
pub(crate) const CPX: f32 = 50.0;

#[derive(Resource, Default)]
pub struct InvUi {
    pub held: Option<(Item, Option<(GridRef, u8, u8)>)>,
    pub dirty: bool,
    /// Something to be put to use (uses.rs), by its number.
    pub asked: Option<u32>,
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
    held_slot: Option<GearSlot>,
    /// The right-click menu, open on an equipped item.
    slot_menu: Option<(GearSlot, Vec2)>,
    /// Showing your health rather than your bags.
    pub health: bool,
    /// Off to one of the pages there are between raids.
    pub off: Option<crate::raid::after_page::Page>,
    /// Which recipes the crafting panel lists.
    pub group: CraftGroup,
    /// Magazines asked to be filled or emptied (mags.rs does the pressing).
    press: Vec<Press>,
}

impl InvUi {
    fn find(inv: &Inventory, id: ItemId) -> Option<(GridRef, u8, u8, Item)> {
        [GridRef::Pockets, GridRef::Rig, GridRef::Backpack, GridRef::Pouch]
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
    /// Take a gun to the modding screen, or fit a part to the gun in your hands.
    Modify,
    Examine,
    Use,
    Unload,
    Take,
    Discard,
    Equip,
    Unequip,
    /// Press rounds into a magazine, or into every one that takes them.
    Load,
    LoadAll,
    /// Put a magazine in the gun in your hands.
    Insert,
    /// See how many rounds are in it.
    Count,
    /// Look in a case.
    Open,
    /// Off to have it put right (raid/mend.rs).
    Mend,
}

/// How full a magazine feels.
pub fn by_feel(f: f32) -> &'static str {
    if f >= 0.95 { "Feels full" } else if f > 0.6 { "Feels over half full" } else if f > 0.4 { "Feels about half full" } else { "Feels light" }
}

/// The count on a magazine, and the bar that shows how full it is: they follow the rounds going in
/// without the whole screen being drawn again.
#[derive(Component)]
struct RoundsLeft(u32);
#[derive(Component)]
struct RoundsBar(u32);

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

impl InvUi {
    /// What the mouse is over: in your bags, or on you.
    pub fn pointed(&self, inv: &Inventory) -> Option<ItemId> {
        self.hover
            .and_then(|(r, x, y)| inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.id)))
            .or_else(|| self.hover_gear.and_then(|g| gear_item(inv, g)).map(|i| i.id))
    }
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
        app.init_resource::<InvUi>().init_resource::<Scrolls>().init_resource::<Making>().add_systems(Startup, crate::icons::load_icons).add_systems(Update, loot_labels).init_resource::<FreshFind>().add_systems(Update, (toggle, close_if_far, search_loot, rotate_held, drop_dragged, press_asked, make, rebuild, making_bars, rounds_left, held_follow, search_bar, fresh_glow, tooltip, tint_cells, light_tiles).chain()).add_systems(PreUpdate, (fit_screen, wheel));
    }
}

const PANEL: Color = Color::srgba(0.07, 0.075, 0.07, 0.92);
const CELL: Color = Color::srgba(0.075, 0.082, 0.076, 0.9);
const TEXT: Color = Color::srgb(0.82, 0.80, 0.72);
const MUTED: Color = Color::srgb(0.55, 0.55, 0.5);
const ACCENT: Color = Color::srgb(0.78, 0.66, 0.38);
const BRASS: Color = Color::srgb(0.72, 0.56, 0.28);

/// What you can work at from where you stand: any workbench, and any fire (your own, a camp's, or
/// a burning drum).
#[derive(bevy::ecs::system::SystemParam)]
struct Stations<'w, 's> {
    player: Query<'w, 's, &'static Transform, With<Player>>,
    benches: Query<'w, 's, (&'static Structure, &'static GlobalTransform)>,
    fires: Query<'w, 's, &'static GlobalTransform, With<crate::world::Flame>>,
}

impl Stations<'_, '_> {
    fn near(&self) -> Near {
        let Ok(p) = self.player.single() else { return Near::default() };
        let by = |t: &GlobalTransform, r: f32| t.translation().distance(p.translation) < r;
        Near { bench: self.benches.iter().any(|(s, t)| s.piece == Piece::Workbench && by(t, 4.0)), fire: self.fires.iter().any(|t| by(t, 3.2)) }
    }
}

#[derive(Clone, Copy, Default)]
struct Near {
    bench: bool,
    fire: bool,
}

impl Near {
    fn can(self, s: Station) -> bool {
        match s {
            Station::Hand => true,
            Station::Workbench => self.bench,
            Station::Fire => self.fire,
        }
    }
}

/// What a recipe needs that isn't here.
fn needs_station(s: Station) -> &'static str {
    match s {
        Station::Hand => "",
        Station::Workbench => "workbench",
        Station::Fire => "campfire",
    }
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
    driving: Res<crate::drive::Driving>,
    mut scrolls: ResMut<Scrolls>,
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
            // From the driver's seat you can reach the glovebox.
            looting.0 = driving.truck.and(driving.glovebox);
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
        // (The next box you open starts from its top.)
        scrolls.0[4] = 0.0;
        // Put back anything still on the cursor (an equipped item goes back to its empty slot).
        if let Some((item, origin)) = ui.held.take() {
            let mut rest = Some(item);
            if let (Some((r, x, y)), Some(it)) = (origin, rest.take()) {
                let mut lb = looting.0.and_then(|e| loot.get_mut(e).ok());
                rest = grid_in(r, &mut inv, lb.as_deref_mut()).map(|g| g.place(it.clone(), x, y)).unwrap_or(Err(it)).err();
            }
            if let Some(it) = rest.and_then(|it| inv.back_on(it)) {
                if let Some(it) = inv.add(it) {
                    let pos = player.single().map(|t| t.translation).unwrap_or_default();
                    drop_at(&mut commands, pos, vec![it]);
                }
            }
        }
        inv.bypass_change_detection().open = None;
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
    (vitals, body, art, scrolls): (Res<Vitals>, Res<Body>, Res<crate::body_hud::BodyArt>, Res<Scrolls>),
    stations: Stations,
    changed_loot: Query<(), Changed<LootBox>>,
    (fresh, built): (Res<FreshFind>, Query<&crate::building::Structure>),
    (portrait, mut shown): (Option<Res<crate::figure::Portrait>>, Local<Vec<i32>>),
    (binds, quick, level, kept, raids): (Res<crate::settings::Binds>, Res<crate::quick::Quick>, Res<crate::level::Level>, Res<crate::save::Kept>, Res<crate::raid::Raids>),
) {
    if *mode != UiMode::Inventory {
        return;
    }
    let loot_changed = looting.0.is_some_and(|e| changed_loot.get(e).is_ok());
    // What's found in a box is looked at with your bags open.
    if looting.0.is_some() {
        ui.bypass_change_detection().health = false;
    }
    let state = if ui.health { crate::health_page::state(&body, &vitals) } else { Vec::new() };
    if ui.root.is_some() && !ui.dirty && !inv.dirty && !loot_changed && !quick.is_changed() && *shown == state {
        return;
    }
    *shown = state;
    ui.dirty = false;
    inv.dirty = false;
    if let Some(r) = ui.root.take() {
        commands.entity(r).despawn();
    }
    let near = stations.near();
    let lootbox = looting.0.and_then(|e| loot.get(e).ok());
    let load = inv.load();
    let home = kept.online && !raids.inside;
    let root = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, ..default() },
            BackgroundColor(Color::srgba(0.008, 0.009, 0.009, 0.96)),
            GlobalZIndex(10),
            crate::menu::KeepShown,
        ))
        .id();
    commands.entity(root).with_children(|p| {
        header(p, &binds, &vitals, &load, level.level(), ui.health, home);
        p.spawn(Node { flex_grow: 1.0, min_height: px(0), padding: UiRect::axes(px(22), px(16)), column_gap: px(16), ..default() }).with_children(|p| {
            if ui.health {
                crate::health_page::show(p, &body, &vitals, &inv, &art);
                return;
            }
            // The character: you in the middle, with a slot for every place you can wear something
            // round you, and what you fight with underneath.
            column(p, "EQUIPMENT", px(486), 0.0, |_| {}, |c| {
                use crate::settings::Action;
                let key = |a: Action| key_name(&binds, a);
                const SIDE: f32 = 98.0;
                let side = |row: &mut ChildSpawnerCommands, slots: [(Slot, f32, Option<Action>); 4]| {
                    row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|col| {
                        for (s, high, k) in slots {
                            gear_slot(col, GearSlot::Weapon(s), SIDE, high, &inv, k.and_then(key));
                        }
                    });
                };
                c.spawn(Node { column_gap: px(8), ..default() }).with_children(|row| {
                    side(row, [(Slot::Ears, 84.0, None), (Slot::Eyes, 84.0, None), (Slot::Body, 118.0, None), (Slot::Axe, 80.0, Some(Action::Hatchet))]);
                    row.spawn((
                        Node { flex_grow: 1.0, height: px(384), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), justify_content: JustifyContent::Center, ..default() },
                        BackgroundGradient(vec![
                            LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.0), 78.0), ColorStop::percent(Color::srgba(0.0, 0.0, 0.0, 0.55), 100.0)]).into(),
                            RadialGradient {
                                position: UiPosition::CENTER,
                                shape: RadialGradientShape::FarthestCorner,
                                stops: vec![ColorStop::percent(Color::srgba(0.55, 0.58, 0.54, 0.30), 0.0), ColorStop::percent(Color::srgba(0.12, 0.13, 0.12, 0.10), 80.0)],
                                ..default()
                            }
                            .into(),
                        ]),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
                    ))
                    .with_children(|f| crate::figure::show(f, portrait.as_deref(), None));
                    side(row, [(Slot::Head, 84.0, None), (Slot::Face, 84.0, None), (Slot::Sidearm, 118.0, Some(Action::Pistol)), (Slot::Pick, 80.0, Some(Action::Pickaxe))]);
                });
                c.spawn(Node { column_gap: px(8), margin: UiRect::top(px(2)), ..default() }).with_children(|row| {
                    gear_slot(row, GearSlot::Weapon(Slot::Primary), 224.0, 88.0, &inv, key(Action::Rifle));
                    gear_slot(row, GearSlot::Weapon(Slot::Secondary), 224.0, 88.0, &inv, key(Action::Secondary));
                });
                protection(c, &inv);
                condition(c, &body, &art, &inv);
            });
            // What you're carrying: each thing you carry it in, with what's in it.
            column(p, "CARRIED", px(566), 0.0, |_| {}, |c| {
                // (A big rig and a big pack together are taller than the page: it rolls.)
                c.spawn((
                    Scroller(3),
                    ScrollPosition(Vec2::new(0.0, scrolls.0[3])),
                    Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_direction: FlexDirection::Column, row_gap: px(6), overflow: Overflow::scroll_y(), ..default() },
                ))
                .with_children(|c| {
                    worn(c, GearSlot::Rig, inv.rig.as_ref(), GridRef::Rig, "Nothing on your chest. A chest rig can be sewn from cloth.", &inv);
                    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexStart, ..default() }).with_children(|r| {
                        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|c| {
                            container(c, "POCKETS", &inv.pockets, GridRef::Pockets);
                            crate::quick::row(c, &quick, &inv, &binds);
                        });
                        r.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), max_width: px(152), ..default() }).with_children(|c| {
                            container(c, "PRISON POCKET", &inv.pouch, GridRef::Pouch);
                            c.spawn((Text::new("Still yours if you're killed"), font(11.0), TextColor(MUTED)));
                        });
                    });
                    worn(c, GearSlot::Backpack, inv.backpack.as_ref(), GridRef::Backpack, "No backpack. Scavs carry them, and you can sew a hiking pack from cloth.", &inv);
                });
            });
            // Loot or crafting.
            if let Some(lb) = lootbox {
                let found = lb.grid.items.iter().filter(|p| !lb.is_hidden(p.item.uid)).count();
                column(p, &lb.name.to_uppercase(), auto(), 1.0, |t| {
                    t.spawn((Text::new(if lb.hidden.is_empty() { "SEARCHED" } else { "SEARCHING..." }), font(11.0), TextColor(if lb.hidden.is_empty() { MUTED } else { ACCENT })));
                }, |c| {
                    // (What you keep for raids is taller than the page.)
                    c.spawn((Scroller(4), ScrollPosition(Vec2::new(0.0, scrolls.0[4])), Node { min_height: px(0), flex_shrink: 1.0, overflow: Overflow::scroll_y(), ..default() })).with_children(|c| {
                        grid_node_hidden(c, &lb.grid, GridRef::Loot, &lb.hidden, fresh.uid);
                    });
                    c.spawn(Node { column_gap: px(8), margin: UiRect::top(px(8)), ..default() }).with_children(|r| {
                        button(r, if found > 0 { format!("TAKE ALL  ({found})") } else { "TAKE ALL".into() }, found > 0, ()).observe(on_take_all);
                        if lb.hidden.is_empty() {
                            button(r, "SORT".into(), found > 1, TidyButton(GridRef::Loot)).observe(on_tidy);
                        }
                    });
                    // One of your own can be built bigger.
                    let own = looting.0.and_then(|e| built.get(e).ok()).filter(|s| s.player_built);
                    if let Some((next, cost)) = own.and_then(|s| s.piece.upgrade(s.make))
                        && let Some((name, w, h)) = own.and_then(|s| crate::homestead::room(s.piece, next))
                    {
                        let bill: Vec<String> = cost.iter().map(|(id, n)| format!("{} {}/{n}", id.def().name.to_lowercase(), inv.count(*id))).collect();
                        c.spawn(Node { column_gap: px(12), align_items: AlignItems::Center, margin: UiRect::top(px(8)), ..default() }).with_children(|r| {
                            button(r, format!("UPGRADE TO {}  ({w}x{h})", name.to_uppercase()), inv.has_all(cost), ()).observe(|_: On<PointerClick>, looting: Res<Looting>, mut ask: MessageWriter<crate::building::Better>| {
                                if let Some(e) = looting.0 {
                                    ask.write(crate::building::Better(e));
                                }
                            });
                            r.spawn((Text::new(bill.join(",  ")), font(11.0), TextColor(if inv.has_all(cost) { TEXT } else { MUTED })));
                        });
                    }
                });
            } else {
                column(p, "CRAFTING", auto(), 1.0, |t| {
                    t.spawn((Text::new(match (near.bench, near.fire) { (true, true) => "AT THE WORKBENCH, BY A FIRE", (true, false) => "AT THE WORKBENCH", (false, true) => "BY A FIRE", _ => "BY HAND  |  some things need a workbench or a fire" }), font(11.0), TextColor(if near.bench || near.fire { ACCENT } else { MUTED })));
                }, |c| crafting(c, &inv, &ui, scrolls.0[0], near));
            }
        });
        // The bottom line: what the mouse does.
        p.spawn((Node { height: px(30), padding: UiRect::horizontal(px(24)), column_gap: px(26), align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|f| {
            let hints: &[(&str, &str)] = if ui.health { &[("Click a body part", "treat it with the best you have"), ("Click a medicine", "use it where it's needed most")] } else { &[("Click or drag", "move"), ("Ctrl-click", "quick move"), ("Alt-click", "equip"), ("R", "rotate"), ("Right-click", "examine, use, load, modify"), ("Point, 4 to 8", "put it on that number"), ("Click a body part", "treat it"), ("Shift-click a recipe", "make five")] };
            for (k, what) in hints.iter().copied() {
                f.spawn(Node { column_gap: px(6), ..default() }).with_children(|r| {
                    r.spawn((Text::new(k), font(11.0), TextColor(TEXT)));
                    r.spawn((Text::new(what), font(11.0), TextColor(MUTED)));
                });
            }
        });
        // A case, open over whatever's on the right.
        if let Some((g, id)) = seen(GridRef::Case, &inv, lootbox).and_then(|g| Some((g, g.only?))) {
            case_window(p, id, g);
        }
        // Item tooltip, beside the mouse.
        p.spawn((
            Node { position_type: PositionType::Absolute, max_width: px(360), padding: UiRect::axes(px(12), px(8)), flex_direction: FlexDirection::Column, row_gap: px(3), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
            BackgroundColor(Color::srgb(0.03, 0.035, 0.03)),
            BorderColor::all(ACCENT.with_alpha(0.35)),
            BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.6), px(0), px(5), px(0), px(12)),
            Visibility::Hidden,
            GlobalZIndex(28),
            TooltipBox,
            Pickable::IGNORE,
        ))
        .with_children(|t| {
            t.spawn((TooltipTitle, Text::new(""), font(15.0), TextColor(ACCENT), Pickable::IGNORE));
            t.spawn((TooltipBody, Text::new(""), font(12.0), TextColor(TEXT), Pickable::IGNORE));
        });
        // The right-click menu.
        if let Some(m) = ui.menu {
            let g = seen(m.r, &inv, lootbox);
            if let Some(it) = g.and_then(|g| g.at(m.x, m.y).map(|i| g.items[i].item.clone())) {
                let mut acts = menu_actions(&it, if away(m.r, &inv) { GridRef::Loot } else { m.r });
                mendable(&it, home, &mut acts);
                menu_popup(p, &it, m.at, acts);
            }
        }
        // The right-click menu on an equipped item.
        if let Some((s, at)) = ui.slot_menu {
            if let Some(it) = gear_item(&inv, s) {
                let mut acts = slot_actions(&it, inv.hands == Some(it.uid));
                mendable(&it, home, &mut acts);
                menu_popup(p, &it, at, acts);
            }
        }
        // The examine window.
        if let Some((it, r)) = &ui.examine {
            p.spawn((Dismiss, Node { position_type: PositionType::Absolute, left: px(0), top: px(0), right: px(0), bottom: px(0), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), GlobalZIndex(45)))
                .observe(on_dismiss);
            examine_window(p, it, *r, &inv);
        }
        // The item on the cursor.
        if let Some((it, _)) = &ui.held {
            let (w, h) = it.size();
            p.spawn((HeldNode, Node { position_type: PositionType::Absolute, width: px(w as f32 * CPX - 4.0), height: px(h as f32 * CPX - 4.0), ..default() }, GlobalZIndex(30), Pickable::IGNORE))
                .with_children(|t| item_tile(t, it, 0.0, 0.0, None));
        }
    });
    ui.root = Some(root);
}

/// The name of the key an action is on.
fn key_name(binds: &crate::settings::Binds, a: crate::settings::Action) -> Option<String> {
    Some(binds.name(a)).filter(|_| binds.has(a))
}

/// A tab along the top, and where it takes you.
#[derive(Component, Clone, Copy, PartialEq)]
enum Tab {
    Here,
    Health,
    Modify,
    Journal(crate::journal::Tab),
    /// One of the pages there are between raids.
    Off(crate::raid::after_page::Page),
}

/// The top line: the screens you can go to, and how you and your load are doing.
fn header(p: &mut ChildSpawnerCommands, binds: &crate::settings::Binds, vitals: &Vitals, load: &crate::items::Load, level: u32, health: bool, home: bool) {
    use crate::{raid::after_page::Page, settings::Action};
    p.spawn((
        Node { height: px(54), padding: UiRect::horizontal(px(22)), align_items: AlignItems::Stretch, border: UiRect::bottom(px(1)), ..default() },
        BackgroundColor(Color::srgba(0.035, 0.04, 0.036, 0.94)),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.10)),
    ))
    .with_children(|h| {
        for (tab, name, act) in [
            (Tab::Off(Page::Record(false)), "OVERALL", None),
            (Tab::Here, "GEAR", Some(Action::Inventory)),
            (Tab::Health, "HEALTH", None),
            (Tab::Journal(crate::journal::Tab::Skills), "SKILLS", None),
            (Tab::Journal(crate::journal::Tab::Map), "MAP", Some(Action::Map)),
            (Tab::Journal(crate::journal::Tab::Tasks), "TASKS", Some(Action::Tasks)),
            (Tab::Modify, "MODIFY GUN", Some(Action::ModRifle)),
            (Tab::Off(Page::Record(true)), "ACHIEVEMENTS", None),
        ].into_iter().filter(|t| if home { t.0 != Tab::Journal(crate::journal::Tab::Map) } else { !matches!(t.0, Tab::Off(_)) }) {
            let on = tab == if health { Tab::Health } else { Tab::Here };
            h.spawn((
                tab,
                Node { padding: UiRect::horizontal(px(18)), column_gap: px(8), align_items: AlignItems::Center, border: UiRect::bottom(px(3)), ..default() },
                BackgroundColor(if on { Color::srgba(1.0, 1.0, 1.0, 0.05) } else { Color::NONE }),
                BorderColor::all(if on { ACCENT } else { Color::NONE }),
            ))
            .observe(on_tab)
            .observe(|ev: On<PointerOver>, mut q: Query<(&Tab, &mut BackgroundColor)>| {
                if let Ok((_, mut b)) = q.get_mut(ev.event_target()) {
                    b.0 = Color::srgba(1.0, 1.0, 1.0, 0.08);
                }
            })
            .observe(move |ev: On<PointerOut>, mut q: Query<(&Tab, &mut BackgroundColor)>| {
                if let Ok((t, mut b)) = q.get_mut(ev.event_target()) {
                    b.0 = if (*t == Tab::Health && health) || (*t == Tab::Here && !health) { Color::srgba(1.0, 1.0, 1.0, 0.05) } else { Color::NONE };
                }
            })
            .with_children(|t| {
                t.spawn((Text::new(name), font(15.0), TextColor(if on { TEXT } else { MUTED }), Pickable::IGNORE));
                if let Some(k) = act.and_then(|a| key_name(binds, a)) {
                    t.spawn((Text::new(k), font(10.0), TextColor(MUTED.with_alpha(0.7)), Pickable::IGNORE));
                }
            });
        }
        h.spawn(Node { flex_grow: 1.0, ..default() });
        let (badge, name) = crate::level::title(level);
        h.spawn((Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|b| {
            if let Some(img) = crate::icons::skill(&format!("badge{badge}")) {
                b.spawn((ImageNode::new(img), Node { width: px(38), height: px(38), ..default() }));
            }
            b.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                t.spawn((Text::new(format!("LEVEL {level}")), font(13.0), TextColor(TEXT)));
                t.spawn((Text::new(name.to_uppercase()), font(10.0), TextColor(MUTED)));
            });
        });
        for (name, v, col) in [("ENERGY", vitals.energy, Color::srgb(0.86, 0.68, 0.32)), ("HYDRATION", vitals.hydration, Color::srgb(0.46, 0.68, 0.84))] {
            readout(h, name, format!("{v:.0}"), if v < 25.0 { Color::srgb(0.95, 0.45, 0.30) } else { TEXT }, 104.0, |b| {
                b.spawn((Node { width: percent(v.clamp(0.0, 100.0)), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(col)));
            });
        }
        let (tier, col) = load_label(load);
        readout(h, "LOAD", format!("{:.1} / {:.0} kg  {tier}", load.kg, load.comfy).trim_end().to_string(), col, 210.0, |b| {
            let full = load.max * 1.1;
            let pct = |kg: f32| (kg / full * 100.0).clamp(0.0, 100.0);
            b.spawn((Node { width: percent(pct(load.kg)), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(col.with_alpha(0.9))));
            // Marks where each step starts.
            for kg in [load.comfy, load.heavy, load.max] {
                b.spawn((Node { position_type: PositionType::Absolute, left: percent(pct(kg)), width: px(2), height: px(8), top: px(-2), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.5))));
            }
        });
    });
}

/// A figure in the top line, with a bar under it.
fn readout(h: &mut ChildSpawnerCommands, name: &str, v: String, col: Color, w: f32, bar: impl FnOnce(&mut ChildSpawnerCommands)) {
    h.spawn(Node { width: px(w), margin: UiRect::left(px(22)), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, row_gap: px(5), ..default() }).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
            r.spawn((Text::new(name), font(10.0), TextColor(MUTED)));
            r.spawn((Text::new(v), font(13.0), TextColor(col)));
        });
        c.spawn((Node { height: px(4), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09)))).with_children(bar);
    });
}

fn on_tab(ev: On<PointerClick>, tabs: Query<&Tab>, mut mode: ResMut<UiMode>, mut ui: ResMut<InvUi>, mut journal: ResMut<crate::journal::Journal>, inv: Res<Inventory>, mut notify: MessageWriter<Notify>) {
    match tabs.get(ev.event_target()) {
        Ok(t @ (Tab::Here | Tab::Health)) if ui.held.is_none() => {
            (ui.health, ui.dirty) = (*t == Tab::Health, true);
            (ui.menu, ui.slot_menu, ui.hover, ui.hover_gear) = (None, None, None, None);
        }
        Ok(Tab::Modify) if inv.hand_item().is_some_and(|g| !crate::guns::slots(g.id).is_empty()) => *mode = UiMode::Bench,
        Ok(Tab::Modify) => {
            notify.write(Notify("Hold the gun you want to work on".into()));
        }
        Ok(Tab::Off(p)) if ui.held.is_none() => {
            ui.off = Some(*p);
            *mode = UiMode::Play;
        }
        Ok(Tab::Journal(t)) => {
            journal.open_at(*t);
            *mode = UiMode::Journal;
        }
        _ => {}
    }
}

/// A panel with a heading; `extra` goes at the right of the heading.
pub fn column(p: &mut ChildSpawnerCommands, title: &str, width: Val, grow: f32, extra: impl FnOnce(&mut ChildSpawnerCommands), body: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn((
        Node { flex_direction: FlexDirection::Column, width, flex_grow: grow, flex_shrink: if grow > 0.0 { 1.0 } else { 0.0 }, min_width: px(0), padding: UiRect::axes(px(14), px(10)), row_gap: px(6), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(PANEL),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.08)),
    ))
    .with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|t| {
            t.spawn((Text::new(title), font(14.0), TextColor(ACCENT)));
            extra(t);
        });
        c.spawn((Node { height: px(1), margin: UiRect::bottom(px(4)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1))));
        body(c);
    });
}

/// The inside of a case: what it is, what it takes, and what's in it.
fn case_window(p: &mut ChildSpawnerCommands, id: ItemId, g: &Grid) {
    p.spawn((
        Node { position_type: PositionType::Absolute, right: px(40), bottom: px(56), padding: UiRect::all(px(14)), flex_direction: FlexDirection::Column, row_gap: px(6), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
        BackgroundColor(Color::srgb(0.035, 0.042, 0.038)),
        BorderColor::all(ACCENT.with_alpha(0.45)),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.7), px(0), px(8), px(0), px(24)),
        GlobalZIndex(20),
    ))
    .with_children(|w| {
        w.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(18), ..default() }).with_children(|t| {
            t.spawn((Text::new(id.def().name.to_uppercase()), font(15.0), TextColor(ACCENT)));
            button(t, "CLOSE".into(), false, ()).observe(|_: On<PointerClick>, mut inv: ResMut<Inventory>| {
                (inv.open, inv.dirty) = (None, true);
            });
        });
        let holds = match id.def().cat {
            Category::Rig => "Anything that isn't worn",
            Category::Backpack => "Anything but another pack",
            _ => id.def().desc.split(". ").last().unwrap_or("").trim_end_matches('.'),
        };
        container(w, holds, g, GridRef::Case);
        w.spawn((Text::new("Ctrl-click puts things in and takes them out"), font(11.0), TextColor(MUTED)));
    });
}

fn section(c: &mut ChildSpawnerCommands, title: &str) {
    c.spawn((Text::new(title), font(11.0), TextColor(MUTED), Node { margin: UiRect::top(px(6)), ..default() }));
}

/// A bag you're wearing, with its own slot beside what's in it.
fn worn(p: &mut ChildSpawnerCommands, slot: GearSlot, bag: Option<&(Item, Grid)>, r: GridRef, none: &str, inv: &Inventory) {
    p.spawn(Node { column_gap: px(8), align_items: AlignItems::FlexStart, ..default() }).with_children(|row| {
        // Level with the top of the cells.
        row.spawn(Node { margin: UiRect::top(px(8)), flex_shrink: 0.0, ..default() }).with_children(|t| gear_slot(t, slot, 104.0, if slot == GearSlot::Rig { 112.0 } else { 134.0 }, inv, None));
        row.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|c| match bag {
            Some((it, g)) => container(c, it.id.def().name, g, r),
            None => {
                c.spawn((Text::new(none), font(12.0), TextColor(MUTED), Node { margin: UiRect::top(px(20)), max_width: px(260), ..default() }));
            }
        });
    });
}

/// Something you're carrying things in: its name, how full it is, a sort button and its cells.
fn container(c: &mut ChildSpawnerCommands, name: &str, g: &Grid, r: GridRef) {
    let (used, all) = g.used();
    c.spawn(Node { width: px((g.w as f32 * CPX).max(match r { GridRef::Pouch => 0.0, GridRef::Case => 290.0, GridRef::Pockets => 200.0, _ => 230.0 })), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, margin: UiRect::top(px(if r == GridRef::Pockets { 0.0 } else { 8.0 })), padding: UiRect::new(px(7), px(3), px(2), px(2)), border: UiRect::left(px(2)), min_height: px(21), ..default() }).insert((BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.045)), BorderColor::all(ACCENT.with_alpha(0.55)))).with_children(|t| {
        t.spawn((Text::new(name.to_uppercase()), font(11.0), TextColor(TEXT.with_alpha(0.8))));
        t.spawn(Node { column_gap: px(10), align_items: AlignItems::Center, ..default() }).with_children(|t| {
            t.spawn((Text::new(format!("{used} / {all}")), font(11.0), TextColor(if used == all { Color::srgb(0.95, 0.55, 0.25) } else { MUTED })));
            if g.items.len() > 1 {
                t.spawn((TidyButton(r), Node { padding: UiRect::axes(px(7), px(2)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)), BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14))))
                    .observe(on_tidy)
                    .with_children(|b| {
                        b.spawn((Text::new("SORT"), font(10.0), TextColor(MUTED), Pickable::IGNORE));
                    });
            }
        });
    });
    grid_node_hidden(c, g, r, &[], None);
}

#[derive(Component)]
struct TidyButton(GridRef);

fn on_tidy(ev: On<PointerClick>, buttons: Query<&TidyButton>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, looting: Res<Looting>, mut loot: Query<&mut LootBox>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(b) = buttons.get(ev.event_target()) else { return };
    let mut lb = looting.0.and_then(|e| loot.get_mut(e).ok());
    if let Some(g) = grid_in(b.0, &mut inv, lb.as_deref_mut()) {
        g.tidy();
    }
    inv.dirty = true;
    ui.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: None });
}

/// A button that stands out when there's something for it to do.
fn button<'a>(p: &'a mut ChildSpawnerCommands, text: String, live: bool, mark: impl Bundle) -> EntityCommands<'a> {
    let mut e = p.spawn((
        mark,
        Node { padding: UiRect::axes(px(14), px(7)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), align_self: AlignSelf::FlexStart, ..default() },
        BackgroundColor(if live { Color::srgba(0.25, 0.22, 0.12, 0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.03) }),
        BorderColor::all(if live { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.08) }),
    ));
    e.with_children(|b| {
        b.spawn((Text::new(text), font(12.0), TextColor(if live { TEXT } else { MUTED }), Pickable::IGNORE));
    });
    e
}

// ---- Crafting and repairs -----------------------------------------------------------------------

/// Picks which recipes are listed.
#[derive(Component)]
struct GroupButton(CraftGroup);

/// Mend this item.
#[derive(Component)]
struct RepairButton(u32);

/// A list that rolls with the mouse wheel; the number says which place in `Scrolls` it keeps.
#[derive(Component)]
pub struct Scroller(pub usize);

/// How far down each list has been rolled (0 crafting, 1 a trader's goods, 2 yours for sale, 3 what you carry), so
/// it stays put when it's rebuilt.
#[derive(Resource, Default)]
pub struct Scrolls(pub [f32; 8]);

/// The crafting panel: headings to pick from, then a card per recipe, or per worn thing to mend.
fn crafting(c: &mut ChildSpawnerCommands, inv: &Inventory, ui: &InvUi, scroll: f32, near: Near) {
    let repairs = inv.repairs();
    c.spawn(Node { column_gap: px(6), row_gap: px(6), flex_wrap: FlexWrap::Wrap, margin: UiRect::bottom(px(6)), ..default() }).with_children(|r| {
        for g in CraftGroup::ALL {
            let on = ui.group == g;
            // How many of them you could make this minute.
            let n = if g == CraftGroup::Repair { repairs.len() } else { RECIPES.iter().filter(|r| (g == CraftGroup::All || r.group() == g) && near.can(r.station) && inv.has_all(r.needs)).count() };
            r.spawn((
                GroupButton(g),
                Node { padding: UiRect::axes(px(10), px(5)), column_gap: px(6), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
                BackgroundColor(if on { Color::srgba(0.25, 0.22, 0.12, 0.6) } else { Color::srgba(1.0, 1.0, 1.0, 0.03) }),
                BorderColor::all(if on { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.10) }),
            ))
            .observe(|ev: On<PointerClick>, q: Query<&GroupButton>, mut ui: ResMut<InvUi>, mut scrolls: ResMut<Scrolls>| {
                if let Ok(g) = q.get(ev.event_target()) {
                    (ui.group, scrolls.0[0], ui.dirty) = (g.0, 0.0, true);
                }
            })
            .with_children(|b| {
                b.spawn((Text::new(g.label()), font(11.0), TextColor(if on { TEXT } else { MUTED }), Pickable::IGNORE));
                if n > 0 {
                    b.spawn((Text::new(n.to_string()), font(11.0), TextColor(ACCENT), Pickable::IGNORE));
                }
            });
        }
    });
    c.spawn((
        Scroller(0),
        ScrollPosition(Vec2::new(0.0, scroll)),
        Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: px(8), row_gap: px(7), overflow: Overflow::scroll_y(), ..default() },
    ))
    .with_children(|l| {
        if ui.group == CraftGroup::Repair {
            if repairs.is_empty() {
                l.spawn((Text::new("Nothing you're carrying needs mending."), font(12.0), TextColor(MUTED)));
            }
            for (it, cost) in &repairs {
                let ok = near.bench && inv.has_all(cost);
                let how = if it.id.is_armour() { "plates" } else { "condition" };
                card(l, inv, it.id, it.id.def().name.to_string(), &format!("{how} {:.0}%  to  {:.0}%{}", it.condition * 100.0, crate::items::REPAIRED * 100.0, if near.bench { "" } else { "  |  workbench" }), cost, ok, RepairButton(it.uid)).observe(on_repair);
            }
            return;
        }
        // The ones you can make come first.
        let mut list: Vec<(usize, bool)> = RECIPES.iter().enumerate().filter(|(_, r)| ui.group == CraftGroup::All || r.group() == ui.group).map(|(i, r)| (i, near.can(r.station) && inv.has_all(r.needs))).collect();
        list.sort_by_key(|(_, ok)| !ok);
        for (i, ok) in list {
            let r = &RECIPES[i];
            let name = if r.qty > 1 { format!("{}  x{}", r.out.def().name, r.qty) } else { r.out.def().name.to_string() };
            card(l, inv, r.out, name, if near.can(r.station) { "" } else { needs_station(r.station) }, r.needs, ok, CraftButton(i)).observe(on_craft).with_children(|c| {
                c.spawn((MakingBar(i), Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), height: px(3), width: percent(0), ..default() }, BackgroundColor(ACCENT), Pickable::IGNORE));
            });
        }
    });
}

/// One thing to make or mend: its picture, its name, and what it takes (green for what you have).
#[allow(clippy::too_many_arguments)]
fn card<'a>(l: &'a mut ChildSpawnerCommands, inv: &Inventory, id: ItemId, name: String, note: &str, needs: &[(ItemId, u16)], ok: bool, mark: impl Bundle) -> EntityCommands<'a> {
    let mut e = l.spawn((
        mark,
        Node { width: px(210), flex_grow: 1.0, max_width: px(330), min_height: px(62), column_gap: px(10), align_items: AlignItems::Center, padding: UiRect::all(px(6)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if ok { 0.055 } else { 0.015 })),
        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, if ok { 0.22 } else { 0.06 })),
    ));
    e.with_children(|b| {
        let d = id.def();
        let k = (62.0 / d.w as f32).min(46.0 / d.h as f32);
        b.spawn((Node { width: px(66), height: px(48), flex_shrink: 0.0, justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(id.tile_color().with_alpha(if ok { 0.9 } else { 0.45 })), Pickable::IGNORE)).with_children(|f| {
            if let Some(img) = crate::icons::icon(id) {
                f.spawn((ImageNode { image: img, color: Color::srgba(1.0, 1.0, 1.0, if ok { 1.0 } else { 0.55 }), ..default() }, Node { width: px(d.w as f32 * k), height: px(d.h as f32 * k), ..default() }, Pickable::IGNORE));
            }
        });
        b.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), min_width: px(0), ..default() }, Pickable::IGNORE)).with_children(|t| {
            t.spawn((Text::new(name), font(13.0), TextColor(if ok { TEXT } else { MUTED }), Pickable::IGNORE));
            if !note.is_empty() {
                t.spawn((Text::new(note), font(10.0), TextColor(MUTED.with_alpha(0.8)), Pickable::IGNORE));
            }
            t.spawn((Node { column_gap: px(9), row_gap: px(2), flex_wrap: FlexWrap::Wrap, ..default() }, Pickable::IGNORE)).with_children(|r| {
                for (n, want) in needs {
                    let have = inv.count(*n);
                    let col = if have >= *want as u32 { Color::srgb(0.62, 0.78, 0.50) } else { Color::srgb(0.80, 0.50, 0.38) };
                    r.spawn((Text::new(format!("{} {}/{want}", n.def().short, have.min(999))), font(11.0), TextColor(col), Pickable::IGNORE));
                }
            });
        });
    });
    e
}

/// Roll the list under the mouse with the wheel.
fn wheel(mut wheel: MessageReader<bevy::input::mouse::MouseWheel>, mut scrolls: ResMut<Scrolls>, windows: Query<&Window>, mut lists: Query<(&Scroller, &mut ScrollPosition, &ComputedNode, &UiGlobalTransform)>) {
    let d: f32 = wheel.read().map(|w| if w.unit == bevy::input::mouse::MouseScrollUnit::Line { w.y * 46.0 } else { w.y }).sum();
    let Some(mouse) = windows.iter().next().and_then(|w| w.physical_cursor_position()).filter(|_| d != 0.0) else { return };
    for (which, mut at, n, t) in &mut lists {
        let off = (mouse - t.translation).abs() - n.size() * 0.5;
        if off.x > 0.0 || off.y > 0.0 {
            continue;
        }
        let most = ((n.content_size().y - n.size().y) * n.inverse_scale_factor()).max(0.0);
        at.0.y = (at.0.y - d).clamp(0.0, most);
        scrolls.0[which.0] = at.0.y;
    }
}

fn on_repair(ev: On<PointerClick>, buttons: Query<&RepairButton>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, stations: Stations, (mut notify, mut deeds): (MessageWriter<Notify>, MessageWriter<crate::deeds::Deed>), players: Query<&crate::player::Player>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(b) = buttons.get(ev.event_target()) else { return };
    ui.dirty = true;
    if !stations.near().bench {
        notify.write(Notify("Needs a workbench nearby".into()));
        return;
    }
    let Some(cost) = inv.repairs().into_iter().find(|(i, _)| i.uid == b.0).map(|(_, c)| c) else { return };
    if !inv.has_all(&cost) {
        notify.write(Notify("Missing materials".into()));
        return;
    }
    for (id, n) in cost {
        inv.take(id, n as u32);
    }
    if let Some(it) = inv.find_mut(b.0) {
        it.condition = if players.single().is_ok_and(|p| p.knack.top.as_new) { 1.0 } else { crate::items::REPAIRED };
        deeds.write(crate::deeds::Deed::Repaired);
        notify.write(Notify(format!("Mended the {}", it.id.def().name.to_lowercase())));
    }
    inv.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
}

/// Clicking a body part's row treats it.
#[derive(Component)]
pub struct PartRow(pub Part);

/// Your body part by part: the figure, a row for each part, and what ails you.
fn condition(c: &mut ChildSpawnerCommands, body: &Body, art: &crate::body_hud::BodyArt, inv: &Inventory) {
    section(c, "CONDITION");
    // (Two abreast. The Health page has you drawn full length.)
    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(4), ..default() }).with_children(|col| {
        for p in Part::ALL {
            let w = body.part(p);
            let f = body.frac(p);
            let fix = crate::health::remedy(body, inv, p);
            col.spawn((
                PartRow(p),
                Node { width: px(if p == Part::ALL[0] { 452.0 } else { 222.0 }), flex_direction: FlexDirection::Column, row_gap: px(2), padding: UiRect::axes(px(7), px(3)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if fix.is_some() { 0.06 } else { 0.02 })),
                BorderColor::all(if fix.is_some() { ACCENT.with_alpha(0.5) } else { Color::NONE }),
            ))
            .observe(on_part)
            .with_children(|b| {
                let mut state = Vec::new();
                if w.hp <= 0.0 {
                    state.push("ruined");
                }
                match w.bleed {
                    crate::health::Bleed::Heavy => state.push("heavy bleeding"),
                    crate::health::Bleed::Light => state.push("bleeding"),
                    _ => {}
                }
                if w.broken {
                    state.push("broken");
                }
                if w.worn > 0.02 {
                    state.push("healing");
                }
                b.spawn((Node { justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).with_children(|t| {
                    t.spawn((Text::new(p.label()), font(11.5), TextColor(TEXT), Pickable::IGNORE));
                    t.spawn((Text::new(state.join(", ")), font(10.5), TextColor(Color::srgb(0.95, 0.45, 0.30)), Pickable::IGNORE));
                    t.spawn((Text::new(match &fix {
                        Some(id) => format!("{}  {:.0}/{:.0}", id.def().short, w.hp, body.best(p)),
                        None => format!("{:.0}/{:.0}", w.hp, body.best(p)),
                    }), font(11.0), TextColor(if fix.is_some() { ACCENT } else { MUTED }), Pickable::IGNORE));
                });
                b.spawn((Node { height: px(3), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)), Pickable::IGNORE))
                    .with_child((Node { width: percent(f * 100.0), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() }, BackgroundColor(crate::body_hud::part_colour(f)), Pickable::IGNORE));
            });
        }
    });
    let ails = crate::body_hud::ailment_list(body, 100.0, 100.0);
    if !ails.is_empty() {
        c.spawn(Node { column_gap: px(5), row_gap: px(5), flex_wrap: FlexWrap::Wrap, margin: UiRect::top(px(5)), ..default() }).with_children(|r| {
            for (i, col, t) in ails {
                crate::body_hud::chip(r, art, i, col, &t);
            }
        });
    }
}

/// Start on a body part with the best thing you have for it; the work happens once the inventory
/// is closed, so this closes it.
pub fn on_part(ev: On<PointerClick>, rows: Query<&PartRow>, body: Res<Body>, inv: Res<Inventory>, mut medic: ResMut<Medic>, mut mode: ResMut<UiMode>, mut notify: MessageWriter<Notify>) {
    let Ok(r) = rows.get(ev.event_target()) else { return };
    match crate::health::remedy(&body, &inv, r.0).and_then(|id| inv.packed(id)) {
        Some(uid) => {
            medic.request = Some((uid, Some(r.0)));
            *mode = UiMode::Play;
        }
        None => {
            notify.write(Notify(if body.frac(r.0) >= 1.0 { format!("Nothing wrong with your {}", r.0.label().to_lowercase()) } else { "You've nothing that would help".into() }));
        }
    }
}

/// As big as it goes in there without changing shape.
fn fit((w, h): (u8, u8), room: (f32, f32)) -> (f32, f32) {
    let k = (room.0 / w as f32).min(room.1 / h as f32);
    (w as f32 * k, h as f32 * k)
}

/// What to draw the outline of in an empty slot.
fn hint(g: GearSlot) -> Option<ItemId> {
    Some(match g {
        GearSlot::Rig => ItemId::ReconRig,
        GearSlot::Backpack => ItemId::PatrolPack,
        GearSlot::Weapon(s) => match s {
            Slot::Primary => ItemId::Rifle,
            Slot::Secondary => ItemId::Mr133,
            Slot::Sidearm => ItemId::Makarov,
            Slot::Axe => ItemId::Hatchet,
            Slot::Pick => ItemId::Pickaxe,
            Slot::Head => ItemId::HighCutHelmet,
            Slot::Body => ItemId::SlickPlates,
            Slot::Ears => ItemId::PatrolHeadset,
            Slot::Face => ItemId::GasMask,
            Slot::Eyes => ItemId::BallisticGoggles,
        },
    })
}

/// What you're wearing that stops anything, in a line: how much, how worn, and what else it does.
fn protection(c: &mut ChildSpawnerCommands, inv: &Inventory) {
    use crate::gear::Good;
    let best = |head: bool| {
        let on = |s: Slot| inv.slot(s);
        let all = if head { [on(Slot::Head), on(Slot::Face)] } else { [inv.rig.as_ref().map(|r| &r.0), on(Slot::Body)] };
        all.into_iter().flatten().filter_map(|i| Some((i, if head { i.id.helmet()? } else { i.id.armour()?.0 }))).max_by(|a, b| a.1.total_cmp(&b.1))
    };
    let rounds = |rating: f32, cond: f32| {
        let n = AMMO.into_iter().filter(|a| crate::ballistics::pen_chance(crate::ballistics::round(*a).pen, rating, cond) < 0.35).count();
        match n {
            0 => "stops splinters",
            n if n < AMMO.len() / 3 => "stops pistols",
            n if n < AMMO.len() * 3 / 4 => "stops some rifles",
            _ => "stops most rifles",
        }
    };
    let mut lines: Vec<(&str, String, f32)> = Vec::new();
    for (name, head) in [("HEAD", true), ("BODY", false)] {
        lines.push(match best(head) {
            Some((i, r)) => (name, format!("{r:.0}  {}", rounds(r, i.condition)), i.condition),
            None => (name, "nothing on it".into(), 0.0),
        });
    }
    let does: Vec<String> = inv.slots.iter().flatten().filter_map(|i| match crate::gear::find(i.id)?.good {
        Good::Hears(by) => Some(format!("hear {:.0}% more", by * 100.0)),
        Good::Shields(left) => Some(format!("rattled {:.0}% less", (1.0 - left) * 100.0)),
        Good::Hides(by) => Some(format!("noticed {:.0}% slower", by * 100.0)),
        _ => None,
    }).collect();
    c.spawn(Node { column_gap: px(8), margin: UiRect::top(px(2)), ..default() }).with_children(|r| {
        for (name, what, cond) in lines {
            r.spawn((
                Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, row_gap: px(4), padding: UiRect::axes(px(8), px(5)), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.035)),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                b.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|t| {
                    t.spawn((Text::new(name), font(10.0), TextColor(MUTED)));
                    t.spawn((Text::new(what), font(11.0), TextColor(if cond > 0.0 { TEXT } else { MUTED.with_alpha(0.6) })));
                });
                b.spawn((Node { height: px(3), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)))).with_child((Node { width: percent(cond * 100.0), height: percent(100), ..default() }, BackgroundColor(crate::body_hud::part_colour(cond))));
            });
        }
    });
    if !does.is_empty() {
        c.spawn((Text::new(does.join("   ")), font(11.0), TextColor(ACCENT.with_alpha(0.85))));
    }
}

/// One character slot, `w` x `h` px: its name (and key), the item's picture scaled to fit, its
/// name and rounds or grid size, and a gold edge on whatever is in your hands.
fn gear_slot(c: &mut ChildSpawnerCommands, g: GearSlot, w: f32, h: f32, inv: &Inventory, key: Option<String>) {
    let (label, extra) = match g {
        GearSlot::Weapon(s) => (s.label(), None),
        GearSlot::Rig => ("CHEST RIG", inv.rig.as_ref().map(|(_, g)| format!("{}x{}", g.w, g.h))),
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
            // The shape of what goes there, very faint.
            if let Some((img, d)) = hint(g).and_then(|id| Some((crate::icons::icon(id)?, id.def()))) {
                let (iw, ih) = fit((d.w, d.h), (w - 26.0, h - 42.0));
                t.spawn((ImageNode { image: img, color: Color::srgba(0.0, 0.0, 0.0, 0.42), ..default() }, Node { position_type: PositionType::Absolute, left: px((w - 2.0 - iw) * 0.5), top: px(17.0 + (h - 34.0 - ih) * 0.5), width: px(iw), height: px(ih), ..default() }, Pickable::IGNORE));
            }
            return;
        };
        if let Some(img) = crate::icons::icon(it.id) {
            let d = it.id.def();
            let ah = h - 32.0;
            let (iw, ih) = fit((d.w, d.h), (w - 14.0, ah));
            t.spawn((ImageNode::new(img), Node { position_type: PositionType::Absolute, left: px((w - 2.0 - iw) * 0.5), top: px(15.0 + (ah - ih) * 0.5), width: px(iw), height: px(ih), ..default() }, Pickable::IGNORE));
        }
        let shadow = TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.9) };
        let short = it.id.def().short;
        t.spawn((Text::new(if it.mods.is_empty() { short.to_string() } else { format!("{short}  +{}", it.mods.len()) }), font(10.0), TextColor(TEXT.with_alpha(0.85)), shadow, Node { position_type: PositionType::Absolute, left: px(5), bottom: px(4), ..default() }, Pickable::IGNORE));
        let right = match crate::guns::capacity(&it) {
            Some(cap) => Some(it.rounds_known(cap)),
            None => extra,
        };
        wear_bar(t, &it);
        if let Some(r) = right {
            t.spawn((Text::new(r), font(11.0), TextColor(ACCENT), shadow, Node { position_type: PositionType::Absolute, right: px(5), bottom: px(4), ..default() }, Pickable::IGNORE));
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

/// An item in a grid (or under the mouse): which one, where, and its usual edge.
#[derive(Component)]
struct Tile {
    id: ItemId,
    at: Option<(GridRef, u8, u8)>,
    edge: Color,
}

/// How a gun or a set of plates is holding up: a thin bar in green, amber or red. Nothing while
/// it's as good as new.
fn wear_bar(t: &mut ChildSpawnerCommands, it: &Item) {
    if (it.id.magazine().is_some() || it.id.is_armour()) && it.condition < 0.995 {
        t.spawn((Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: px(0), height: px(3), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)), Pickable::IGNORE))
            .with_child((Node { width: percent(it.condition * 100.0), height: percent(100), ..default() }, BackgroundColor(crate::body_hud::part_colour(it.condition)), Pickable::IGNORE));
    }
}

pub(crate) fn item_tile(p: &mut ChildSpawnerCommands, it: &Item, x: f32, y: f32, at: Option<(GridRef, u8, u8)>) {
    let (w, h) = it.size();
    let base = it.id.tile_color().mix(&Color::srgb(0.045, 0.048, 0.050), 0.38);
    let label = if let Some(c) = crate::guns::capacity(it) {
        it.rounds_known(c)
    } else if let Some(c) = crate::mags::holds(it.id) {
        it.rounds_known(c)
    } else if it.count > 1 {
        it.count.to_string()
    } else if let Some((left, max)) = it.charge_left().filter(|(_, m)| *m > 1) {
        format!("{left}/{max}")
    } else {
        String::new()
    };
    // Rare finds get a gold edge. The rest are all the same thin grey one, on a dark tint of their kind.
    let edge = match it.id.rarity() {
        crate::items::Rarity::Rare => ACCENT.with_alpha(0.75),
        crate::items::Rarity::Uncommon => Color::srgb(0.36, 0.37, 0.37),
        crate::items::Rarity::Common => Color::srgb(0.25, 0.26, 0.26),
    };
    let (tw, th) = (w as f32 * CPX - 4.0, h as f32 * CPX - 4.0);
    p.spawn((
        Tile { id: it.id, at, edge },
        Node { position_type: PositionType::Absolute, left: px(x + 1.0), top: px(y + 1.0), width: px(tw), height: px(th), border: UiRect::all(px(1)), ..default() },
        BackgroundColor(base.with_alpha(0.96)),
        BorderColor::all(edge),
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
        // Each on a dark strip of its own, or it's lost against a pale picture.
        let strip = BackgroundColor(Color::srgba(0.02, 0.022, 0.02, 0.62));
        let one_line = || TextLayout::default().with_no_wrap();
        t.spawn((
            Text::new(it.id.def().short),
            one_line(),
            font(9.0),
            TextColor(TEXT.with_alpha(0.95)),
            shadow,
            strip,
            Node { position_type: PositionType::Absolute, right: px(0), top: px(0), padding: UiRect::horizontal(px(3)), ..default() },
            Pickable::IGNORE,
        ));
        let bare = label.is_empty();
        let mut count = t.spawn((Text::new(label), one_line(), font(11.0), TextColor(ACCENT), shadow, if bare { BackgroundColor(Color::NONE) } else { strip }, Node { position_type: PositionType::Absolute, right: px(0), bottom: px(0), padding: UiRect::horizontal(px(3)), ..default() }, Pickable::IGNORE));
        if let Some(cap) = crate::mags::holds(it.id) {
            count.insert(RoundsLeft(it.uid));
            let f = it.heft(cap);
            t.spawn((Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), top: px(0), width: px(4), flex_direction: FlexDirection::ColumnReverse, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), Pickable::IGNORE))
                .with_child((RoundsBar(it.uid), Node { width: percent(100), height: percent(f * 100.0), ..default() }, BackgroundColor(BRASS), Pickable::IGNORE));
        }
        if !it.mods.is_empty() {
            t.spawn((Text::new(format!("+{}", it.mods.len())), font(10.0), TextColor(Color::srgb(0.62, 0.78, 0.50)), shadow, Node { position_type: PositionType::Absolute, left: px(3), bottom: px(2), ..default() }, Pickable::IGNORE));
        }
        if let Some(g) = it.inside.as_ref().filter(|g| !g.items.is_empty()) {
            let (used, all) = g.used();
            t.spawn((Text::new(format!("{used}/{all}")), one_line(), font(10.0), TextColor(ACCENT), shadow, strip, Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), padding: UiRect::horizontal(px(3)), ..default() }, Pickable::IGNORE));
        }
        crate::desk::marked(t, it.id);
        wear_bar(t, it);
    });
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
                        BackgroundColor(CELL),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.018)),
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
            // Each pouch by itself: a seam all round it.
            for (x, y, w, h) in g.split().map(crate::gear::boxes).unwrap_or_default() {
                gn.spawn((
                    Node { position_type: PositionType::Absolute, left: px(x as f32 * CPX - 2.0), top: px(y as f32 * CPX - 2.0), width: px(w as f32 * CPX + 2.0), height: px(h as f32 * CPX + 2.0), border: UiRect::all(px(2)), ..default() },
                    BorderColor::all(Color::srgb(0.47, 0.47, 0.39)),
                    BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.8), px(0), px(0), px(1), px(3)),
                    Pickable::IGNORE,
                ));
            }
            for p in &g.items {
                if hidden.contains(&p.item.uid) {
                    hidden_tile(gn, &p.item, p.x as f32 * CPX, p.y as f32 * CPX, hidden.first() == Some(&p.item.uid));
                } else {
                    item_tile(gn, &p.item, p.x as f32 * CPX, p.y as f32 * CPX, Some((r, p.x, p.y)));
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
    (windows, scale): (Query<&Window>, Res<UiScale>),
    mut boxes: Query<(&mut Visibility, &mut Node), With<TooltipBox>>,
    mut title: Query<&mut Text, (With<TooltipTitle>, Without<TooltipBody>)>,
    mut body: Query<&mut Text, (With<TooltipBody>, Without<TooltipTitle>)>,
) {
    let lb = looting.0.and_then(|e| loot.get(e).ok());
    let item = ui.hover.and_then(|(r, x, y)| {
        let g = seen(r, &inv, lb)?;
        let it = &g.items[g.at(x, y)?].item;
        Some((it.clone(), r == GridRef::Loot && lb.is_some_and(|l| l.is_hidden(it.uid))))
    })
    .or_else(|| ui.hover_gear.and_then(|g| gear_item(&inv, g)).map(|it| (it, false)));
    let quiet = ui.held.is_some() || ui.menu.is_some() || ui.slot_menu.is_some() || ui.examine.is_some();
    for (mut v, mut n) in &mut boxes {
        v.set_if_neq(if item.is_some() && !quiet { Visibility::Inherited } else { Visibility::Hidden });
        // Below and right of the mouse, or on its other side near the edges of the screen.
        if let (Some(at), Some(w)) = (cursor(&windows, &scale), windows.iter().next()) {
            let size = Vec2::new(w.width(), w.height()) / scale.0;
            (n.left, n.right) = if at.x < size.x - 390.0 { (px(at.x + 18.0), auto()) } else { (auto(), px(size.x - at.x + 12.0)) };
            (n.top, n.bottom) = if at.y < size.y - 170.0 { (px(at.y + 18.0), auto()) } else { (auto(), px(size.y - at.y + 12.0)) };
        }
    }
    let Some((it, hidden)) = item else { return };
    let d = it.id.def();
    let (t, b) = if hidden {
        ("Unknown item".to_string(), "Still searching...".to_string())
    } else {
        let cat = format!("{:?}", d.cat).to_uppercase();
        let (w, h) = it.size();
        let mut extra = format!("{cat}  |  {w}x{h}");
        if let Some(cap) = crate::guns::capacity(&it) {
            extra += &format!("  |  {} {}", it.rounds_known(cap), it.round().map_or("", |r| r.def().short));
        } else if let Some(cap) = crate::mags::holds(it.id) {
            extra += &if it.loaded > 0 { format!("  |  {} {}", it.rounds_known(cap), it.round().map_or("", |r| r.def().short)) } else { format!("  |  empty, holds {cap}") };
        } else if d.stack > 1 {
            extra += &format!("  |  {} / {}", it.count, d.stack);
        } else if let Some((left, max)) = it.charge_left().filter(|(_, m)| *m > 1) {
            extra += &format!("  |  {left} / {max} left");
        }
        extra += &format!("  |  {} kg", trim((it.weight() * 100.0).round() / 100.0));
        if it.id.magazine().is_some() || it.id.is_armour() {
            extra += &format!("\nCondition {:.0}%", it.condition * 100.0);
        }
        if let Some(g) = it.inside.as_ref().filter(|g| !g.items.is_empty()) {
            let mut names: Vec<_> = g.items.iter().map(|p| if p.item.count > 1 { format!("{} {}", p.item.count, p.item.id.def().short) } else { p.item.id.def().short.to_string() }).collect();
            let more = names.len().saturating_sub(6);
            names.truncate(6);
            extra += &format!("\nHolds {}{}", names.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() });
        }
        if !it.mods.is_empty() {
            extra += &format!("\nFitted: {}", it.mods.iter().map(|m| m.def().name).collect::<Vec<_>>().join(", "));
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
pub(crate) fn search_loot(time: Res<Time>, mode: Res<UiMode>, looting: Res<Looting>, players: Query<&crate::player::Player>, mut loot: Query<&mut LootBox>, mut sfx: MessageWriter<crate::audio::Sfx>, mut notify: MessageWriter<Notify>, mut fresh: ResMut<FreshFind>, mut last_sound: Local<f32>) {
    if *mode != UiMode::Inventory {
        return;
    }
    let Some(mut lb) = looting.0.and_then(|e| loot.get_mut(e).ok()) else { return };
    // Items taken out by other means drop off the list.
    let uids: Vec<u32> = lb.grid.items.iter().map(|p| p.item.uid).collect();
    if lb.hidden.iter().any(|u| !uids.contains(u)) {
        lb.hidden.retain(|u| uids.contains(u));
    }
    // An old hand knows where the good things are.
    if lb.search_t == 0.0 && players.single().is_ok_and(|p| p.knack.top.rare_first) {
        let rank = |u: &u32| lb.grid.items.iter().find(|p| p.item.uid == *u).map_or(0, |p| p.item.id.rarity() as u8);
        if let Some(best) = (0..lb.hidden.len()).max_by_key(|i| (rank(&lb.hidden[*i]), std::cmp::Reverse(*i))).filter(|i| *i > 0) {
            lb.bypass_change_detection().hidden.swap(0, best);
        }
    }
    let Some(&next) = lb.hidden.first() else { return };
    let need = lb.grid.items.iter().find(|p| p.item.uid == next).map(|p| LootBox::search_time(&p.item)).unwrap_or(0.5);
    // The timer ticks without marking the box changed, so the UI only rebuilds when an item turns up.
    let lb_raw = lb.bypass_change_detection();
    lb_raw.search_t += time.delta_secs() / players.single().map_or(1.0, |p| p.knack.search);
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

/// The whole interface is laid out for a screen 900 px high and scaled to whatever it's shown on,
/// so it's the same size on a small laptop and a big monitor.
fn fit_screen(windows: Query<&Window>, mut scale: ResMut<UiScale>) {
    let Some(w) = windows.iter().next() else { return };
    let k = (w.height() / 900.0).min(w.width() / 1440.0).clamp(0.5, 4.0);
    if (scale.0 - k).abs() > 0.001 {
        scale.0 = k;
    }
}

/// Where the mouse is, in the interface's own px.
fn cursor(windows: &Query<&Window>, scale: &UiScale) -> Option<Vec2> {
    windows.iter().next().and_then(|w| w.cursor_position()).map(|p| p / scale.0)
}

/// With something on the cursor, the cells it would fill show green, or red if it won't go there.
fn tint_cells(ui: Res<InvUi>, inv: Res<Inventory>, looting: Res<Looting>, loot: Query<&LootBox>, mut cells: Query<(&Cell, &mut BackgroundColor)>) {
    let spot = ui.held.as_ref().zip(ui.hover).and_then(|((it, _), (r, x, y))| {
        let g = seen(r, &inv, looting.0.and_then(|e| loot.get(e).ok()))?;
        let (w, h) = it.size();
        let stacks = g.at(x, y).is_some_and(|i| g.items[i].item.id == it.id && it.id.def().stack > 1);
        Some((r, x, y, w, h, stacks || g.fits(w, h, x, y)))
    });
    for (c, mut bg) in &mut cells {
        let col = match spot {
            Some((r, x, y, w, h, ok)) if r == c.grid && c.x >= x && c.x < x + w && c.y >= y && c.y < y + h => {
                if ok { Color::srgba(0.24, 0.40, 0.20, 0.95) } else { Color::srgba(0.45, 0.15, 0.11, 0.95) }
            }
            _ => CELL,
        };
        if bg.0 != col {
            bg.0 = col;
        }
    }
}

/// Do these two go together: rounds or a part and a gun that takes them?
fn goes_with(a: ItemId, b: ItemId) -> bool {
    let one = |gun: ItemId, x: ItemId| gun.rounds().contains(&x) || crate::guns::takes(gun, x);
    one(a, b) || one(b, a)
}

/// The item under the mouse gets a bright edge, and so does everything that goes with it: the
/// rounds and parts for a gun, or the guns that take a part.
fn light_tiles(ui: Res<InvUi>, inv: Res<Inventory>, looting: Res<Looting>, loot: Query<&LootBox>, mut tiles: Query<(&Tile, &mut BorderColor)>) {
    let over = ui.hover.and_then(|(r, x, y)| {
        let g = seen(r, &inv, looting.0.and_then(|e| loot.get(e).ok()))?;
        let p = &g.items[g.at(x, y)?];
        Some((Some((r, p.x, p.y)), p.item.id))
    });
    let over = over.or_else(|| ui.hover_gear.and_then(|g| gear_item(&inv, g)).map(|i| (None, i.id)));
    for (t, mut b) in &mut tiles {
        let col = match over {
            Some((at, _)) if at.is_some() && at == t.at => TEXT,
            Some((_, id)) if goes_with(id, t.id) => Color::srgb(0.55, 0.78, 0.45),
            _ => t.edge,
        };
        let want = BorderColor::all(col);
        if *b != want {
            *b = want;
        }
    }
}

fn held_follow(windows: Query<&Window>, scale: Res<UiScale>, mut q: Query<&mut Node, With<HeldNode>>) {
    let Some(pos) = cursor(&windows, &scale) else { return };
    for mut n in &mut q {
        n.left = px(pos.x - 12.0);
        n.top = px(pos.y - 12.0);
    }
}

/// Apply a consumable. Returns true if it was used up.
pub(crate) fn consume(id: ItemId, v: &mut Vitals, body: &mut Body) -> Option<String> {
    let (e, w) = effects(id)?;
    match id {
        // Straight from the lake: it does the job, and your stomach pays for it.
        ItemId::LakeWater => body.pain = (body.pain + 22.0).min(100.0),
        // Something hot takes the edge off.
        ItemId::HotStew | ItemId::PineTea => body.pain = (body.pain - 18.0).max(0.0),
        _ => {}
    }
    v.energy = (v.energy + e).clamp(0.0, 100.0);
    v.hydration = (v.hydration + w).clamp(0.0, 100.0);
    Some(match id {
        ItemId::LakeWater => "Your stomach cramps. Boil it first next time.".into(),
        ItemId::HotStew | ItemId::PineTea => "Warm all the way down".into(),
        ItemId::Lemonade => "Flat, warm and wonderful".into(),
        _ if w > e => format!("Drank {}", id.def().name.to_lowercase()),
        _ => format!("Ate {}", id.def().name.to_lowercase()),
    })
}

/// Energy and hydration that food and drink give.
pub(crate) fn effects(id: ItemId) -> Option<(f32, f32)> {
    Some(match id {
        ItemId::CannedStew => (45.0, 0.0),
        ItemId::Crackers => (20.0, -5.0),
        ItemId::Water => (0.0, 50.0),
        ItemId::LakeWater => (0.0, 40.0),
        ItemId::HotStew => (70.0, 10.0),
        ItemId::PineTea => (8.0, 45.0),
        _ => return crate::goods::feeds(id),
    })
}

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

/// Put the held item down at (x, y) in grid `r`, swapping with a single item underneath if the
/// held one fits in its place. Leaves it held (and says so) if it doesn't fit.
#[allow(clippy::too_many_arguments)]
fn place_held(ui: &mut InvUi, inv: &mut Inventory, mut loot_box: Option<&mut LootBox>, r: GridRef, x: u8, y: u8, notify: &mut MessageWriter<Notify>, sfx: &mut MessageWriter<crate::audio::Sfx>) {
    let Some((item, origin)) = ui.held.take() else { return };
    let far = away(r, inv);
    let g = grid_in(r, inv, loot_box.as_deref_mut());
    let Some(g) = g else {
        ui.held = Some((item, origin));
        return;
    };
    // Rounds dropped on a magazine go into it, and a magazine dropped on a gun goes in that.
    if let Some(i) = g.at(x, y).filter(|i| g.items[*i].item.uid != item.uid) {
        let under = &mut g.items[i].item;
        if crate::mags::holds(under.id).is_some() && under.id.rounds().contains(&item.id) {
            if far {
                notify.write(Notify("Take the magazine first".into()));
                ui.held = Some((item, origin));
                return;
            }
            ui.press.push(Press { mag: under.uid, with: Some(item.id), out: false });
            // The rounds go back where they were, and are taken from there one by one.
            let back = match origin.and_then(|(o, x, y)| inv.grid_mut(o).map(|g| (g, x, y))) {
                Some((g, x, y)) => g.place(item, x, y).err(),
                None => Some(item),
            };
            ui.held = back.and_then(|it| inv.stow(it)).map(|it| (it, None));
            inv.dirty = true;
            ui.dirty = true;
            return;
        }
        // Dropped on a case it goes inside, if it's something that case is for.
        open_up(under);
        if let Some(case) = under.inside.as_mut().filter(|c| c.takes(item.id)) {
            ui.held = case.insert(item).map(|it| (it, origin));
            if ui.held.is_some() {
                notify.write(Notify("There's no room left in there".into()));
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
            inv.dirty = true;
            ui.dirty = true;
            return;
        }
        if crate::mags::goes_in(under.id, item.id) {
            let mut out = crate::mags::swap(under, item).into_iter();
            ui.held = out.next().map(|it| (it, None));
            for it in out {
                if let Some(it) = inv.stow(it) {
                    let _ = inv.add(it);
                }
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
            inv.dirty = true;
            ui.dirty = true;
            return;
        }
    }
    let placed = match g.place(item, x, y) {
        Ok(()) => true,
        Err(item) => {
            let mut swapped = None;
            if let Some(i) = g.at(x, y) {
                let under = g.items.remove(i);
                let (w, h) = item.size();
                if g.takes(item.id) && g.fits(w, h, x, y) && under.item.id != item.id {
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
                    notify.write(Notify(if g.takes(item.id) { "Doesn't fit there" } else { "That doesn't go in there" }.into()));
                    ui.held = Some((item, origin));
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
    let Some(g) = grid_in(r, &mut inv, loot_box.as_deref_mut()) else { return };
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
                if let Some(s) = ui.held_slot.filter(|s| gear_item(&inv, *s).is_none()) {
                    if let Some((it, _)) = ui.held.take() {
                        let _ = if let GearSlot::Weapon(s) = s { inv.equip(s, it) } else { inv.equip_container(it) };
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
fn loot_labels(mut q: Query<(&LootBox, &mut Interactable), (Changed<LootBox>, Without<crate::drops::Dropped>)>) {
    for (lb, mut it) in &mut q {
        if it.kind != Interact::Loot {
            continue;
        }
        let name = lb.name.to_lowercase();
        let label = if lb.name == crate::drive::TRUCK_BED {
            match lb.grid.items.len() {
                0 => "Access storage: empty".to_string(),
                n => format!("Access storage ({n})"),
            }
        } else if !lb.hidden.is_empty() {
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
    (windows, scale): (Query<&Window>, Res<UiScale>),
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
) {
    let Ok(cell) = cells.get(ev.event_target()) else { return };
    let (r, x, y) = (cell.grid, cell.x, cell.y);
    ui.dirty = true;
    let mut loot_box = looting.0.and_then(|e| loot.get_mut(e).ok());
    macro_rules! grid {
        () => {
            grid_in(r, &mut inv, loot_box.as_deref_mut())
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
            let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::ControlLeft, KeyCode::ControlRight]);
            if r == GridRef::Loot && still_hidden(loot_box.as_deref(), x, y) {
                return;
            }
            // Alt puts it straight on, or in your hands.
            if keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) && r != GridRef::Loot && inv.grid(r).and_then(|g| g.items.get(g.at(x, y)?)).is_some_and(|p| Slot::ALL.into_iter().any(|s| s.accepts(p.item.id))) {
                equip_from(r, x, y, &mut inv, &mut ui, &mut notify);
                sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
                return;
            }
            let Some(g) = grid!() else { return };
            let Some(i) = g.at(x, y) else { return };
            let placed = g.items.remove(i);
            if shift {
                let rest = if matches!(r, GridRef::Loot | GridRef::Case) {
                    inv.add(placed.item)
                } else if let Some(case) = grid_in(GridRef::Case, &mut inv, loot_box.as_deref_mut()).filter(|c| c.takes(placed.item.id)) {
                    case.insert(placed.item)
                } else if let Some(lb) = loot_box.as_mut() {
                    lb.grid.insert(placed.item)
                } else {
                    Some(placed.item)
                };
                if let Some(it) = rest {
                    if let Some(g) = grid!() {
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
            let at = cursor(&windows, &scale).unwrap_or(Vec2::new(400.0, 300.0));
            ui.menu = Some(ItemMenu { at, r, x, y });
        }
        _ => {}
    }
}

/// The grid `r`: one of the player's, or the open container's, or that of a case or a vest in either.
fn grid_in<'a>(r: GridRef, inv: &'a mut Inventory, lb: Option<&'a mut LootBox>) -> Option<&'a mut Grid> {
    match r {
        GridRef::Loot => lb.map(|l| &mut l.grid),
        GridRef::Case if away(r, inv) => lb?.grid.case_mut(inv.open?),
        _ => inv.grid_mut(r),
    }
}

/// The same, only to look at.
fn seen<'a>(r: GridRef, inv: &'a Inventory, lb: Option<&'a LootBox>) -> Option<&'a Grid> {
    match r {
        GridRef::Loot => lb.map(|l| &l.grid),
        GridRef::Case if away(r, inv) => lb?.grid.case(inv.open?),
        _ => inv.grid(r),
    }
}

/// Whether what's in `r` isn't on you: it's in the open container, or in something that is.
fn away(r: GridRef, inv: &Inventory) -> bool {
    r == GridRef::Loot || r == GridRef::Case && inv.grid(GridRef::Case).is_none()
}

/// Vests and packs from before they could be packed with things in them get their room.
fn open_up(it: &mut Item) {
    if it.inside.is_none() {
        it.inside = crate::goods::inside(it.id);
    }
}

/// What the right-click menu offers for an item, best first.
fn menu_actions(it: &Item, r: GridRef) -> Vec<(MenuAct, &'static str)> {
    let mut v = vec![(MenuAct::Examine, "Examine")];
    let in_loot = r == GridRef::Loot;
    match it.id.def().cat {
        Category::Food if matches!(it.id, ItemId::Water | ItemId::LakeWater | ItemId::PineTea | ItemId::Lemonade | ItemId::AppleJuice | ItemId::EnergyDrink | ItemId::BrownAle) => v.push((MenuAct::Use, "Drink")),
        Category::Food => v.push((MenuAct::Use, "Eat")),
        Category::Medical if !in_loot => v.push((MenuAct::Use, "Use")),
        Category::Ammo if matches!(it.id, ItemId::FragGrenade | ItemId::SmokeGrenade) => {}
        Category::Ammo if !in_loot => v.extend([(MenuAct::LoadAll, "Press into magazines"), (MenuAct::Use, "Load into gun in hands")]),
        Category::Magazine if !in_loot => {
            v.push((MenuAct::Load, "Load rounds"));
            v.push((MenuAct::LoadAll, "Load every magazine"));
            v.push((MenuAct::Insert, "Reload with this"));
        }
        Category::Weapon | Category::Tool | Category::Helmet | Category::Armour | Category::Headset | Category::Mask | Category::Glasses if !in_loot => v.push((MenuAct::Equip, "Equip")),
        Category::Backpack | Category::Rig => v.extend([(MenuAct::Open, "Open"), (MenuAct::Use, "Equip")]),
        Category::Case => v.push((MenuAct::Open, "Open")),
        _ if !in_loot => v.extend(crate::uses::verb(it.id).map(|w| (MenuAct::Use, w))),
        _ => {}
    }
    if !in_loot && !crate::guns::slots(it.id).is_empty() {
        v.push((MenuAct::Modify, "Modify"));
    }
    if !in_loot && it.id.def().cat == Category::Part {
        v.push((MenuAct::Modify, "Fit to gun in hands"));
    }
    if !in_loot && it.loaded > 0 && (it.id.magazine().is_some() || crate::mags::holds(it.id).is_some()) {
        v.push((MenuAct::Unload, "Unload rounds"));
    }
    if !in_loot && !it.sure() && (it.id.magazine().is_some() || crate::mags::holds(it.id).is_some()) {
        v.insert(1, (MenuAct::Count, "Count the rounds"));
    }
    v.push(if in_loot { (MenuAct::Take, "Take") } else { (MenuAct::Discard, "Discard") });
    v
}

/// Between raids there are people to have it put right by.
fn mendable(it: &Item, home: bool, acts: &mut Vec<(MenuAct, &'static str)>) {
    if home && crate::raid::mend::worn(it) {
        acts.insert(1, (MenuAct::Mend, "Repair"));
    }
}

/// What the right-click menu offers for an equipped weapon or tool.
fn slot_actions(it: &Item, in_hands: bool) -> Vec<(MenuAct, &'static str)> {
    if matches!(it.id.def().cat, Category::Helmet | Category::Armour | Category::Headset | Category::Mask | Category::Glasses) {
        return vec![(MenuAct::Examine, "Examine"), (MenuAct::Unequip, "Take off"), (MenuAct::Discard, "Discard")];
    }
    if it.id.grid().is_some() {
        return vec![(MenuAct::Examine, "Examine"), (MenuAct::Unequip, "Take off, with what's in it")];
    }
    let mut v = vec![(MenuAct::Examine, "Examine"), (MenuAct::Use, if in_hands { "Put away" } else { "Hold in hands" })];
    if !crate::guns::slots(it.id).is_empty() {
        v.push((MenuAct::Modify, "Modify"));
    }
    if it.id.magazine().is_some() && it.loaded > 0 {
        v.push((MenuAct::Unload, "Unload rounds"));
    }
    if it.id.magazine().is_some() && !it.sure() {
        v.insert(1, (MenuAct::Count, "Check the magazine"));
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
            if let Some(why) = inv.clash(it.id) {
                notify.write(Notify(why.into()));
            }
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
        MenuAct::Count => {
            if let Some(gun) = inv.find_mut(it.uid) {
                gun.known = Some(gun.loaded);
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Press, at: None });
        }
        MenuAct::Unload => {
            let Some(ammo) = it.round() else { return };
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
            drop_at(commands, at, vec![item]);
            notify.write(Notify(format!("Dropped {name}")));
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
        _ => {}
    }
    inv.dirty = true;
}

/// Eat, drink, use, hold or equip the item at (x, y).
#[allow(clippy::too_many_arguments)]
fn use_item(r: GridRef, x: u8, y: u8, inv: &mut Inventory, ui: &mut InvUi, mut lb: Option<&mut LootBox>, vitals: &mut Vitals, body: &mut Body, start: &mut Option<(u32, Option<Part>)>, load: &mut Option<ItemId>, notify: &mut MessageWriter<Notify>) {
    let far = away(r, inv);
    let Some(g) = grid_in(r, inv, lb.as_deref_mut()) else { return };
    let Some(i) = g.at(x, y) else { return };
    let it = g.items[i].item.clone();
    if !far && crate::uses::verb(it.id).is_some() {
        ui.asked = Some(it.uid);
        return;
    }
    match it.id.def().cat {
        Category::Medical => {
            if far {
                notify.write(Notify("Take it first".into()));
                return;
            }
            match crate::health::best_part(it.id, body) {
                Some(p) => *start = Some((it.uid, p)),
                None => {
                    notify.write(Notify("You don't need that right now".into()));
                }
            }
        }
        Category::Ammo => {
            if far {
                notify.write(Notify("Take it first".into()));
                return;
            }
            if matches!(it.id, ItemId::FragGrenade | ItemId::SmokeGrenade) {
                notify.write(Notify("Hold its key in the open, and let go to throw".into()));
                return;
            }
            *load = Some(it.id);
        }
        // From your own gear it takes a moment, with your hands full (see `health::medic`).
        Category::Food if !far => {
            if effects(it.id).is_some() {
                *start = Some((it.uid, None));
            }
        }
        Category::Food => {
            if let Some(msg) = consume(it.id, vitals, body) {
                let p = &mut g.items[i];
                p.item.count -= 1;
                if p.item.count == 0 {
                    g.items.remove(i);
                }
                // The bottle's worth keeping: it can be filled at the lake.
                if matches!(it.id, ItemId::Water | ItemId::LakeWater | ItemId::PineTea) {
                    let _ = g.insert(Item::new(ItemId::EmptyBottle, 1));
                }
                notify.write(Notify(msg));
            }
        }
        Category::Tool if it.id == ItemId::TripMine && !far => *start = Some((it.uid, None)),
        Category::Tool if it.id == ItemId::FieldGlasses => {
            notify.write(Notify("Hold its key to look through them".into()));
        }
        Category::Weapon | Category::Tool => {
            if far {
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
                    let why = inv.clash(back.id).unwrap_or("Your gear won't fit in that");
                    if let Some(g) = grid_in(r, inv, lb.as_deref_mut()) {
                        g.items.push(crate::items::Placed { item: back, x: placed.x, y: placed.y });
                    }
                    notify.write(Notify(why.into()));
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
    (mut vitals, mut body, mut medic, mut hands, mut mode): (ResMut<Vitals>, ResMut<Body>, ResMut<Medic>, ResMut<crate::weapons::Hands>, ResMut<UiMode>),
    mut notify: MessageWriter<Notify>,
    mut sfx: MessageWriter<crate::audio::Sfx>,
    mut commands: Commands,
    player: Query<&Transform, With<Player>>,
) {
    let Ok(&MenuButton(act)) = buttons.get(ev.event_target()) else { return };
    if act == MenuAct::Mend {
        let it = match (ui.slot_menu.take(), ui.menu.take()) {
            (Some((s, _)), _) => gear_item(&inv, s),
            (_, Some(m)) => seen(m.r, &inv, looting.0.and_then(|e| loot.get(e).ok())).and_then(|g| g.at(m.x, m.y).map(|i| g.items[i].item.clone())),
            _ => None,
        };
        (ui.off, ui.dirty) = (it.map(|i| crate::raid::after_page::Page::Mend(Some(i.uid))), true);
        if ui.off.is_some() {
            *mode = UiMode::Play;
        }
        return;
    }
    if let Some((s, _)) = ui.slot_menu.take() {
        ui.dirty = true;
        let GearSlot::Weapon(s) = s else {
            let Some(it) = gear_item(&inv, s) else { return };
            match act {
                MenuAct::Examine => ui.examine = Some((it, GridRef::Pockets)),
                _ => {
                    // Into the box that's open, or the cursor holds it.
                    let Some(it) = inv.take_off(it.id.def().cat) else { return };
                    let mut lb = looting.0.and_then(|e| loot.get_mut(e).ok());
                    let rest = match lb.as_deref_mut() {
                        Some(l) => l.grid.insert(it),
                        None => inv.stow(it),
                    };
                    if let Some(it) = rest {
                        ui.held = Some((it, None));
                        ui.held_slot = Some(s);
                    }
                    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
                }
            }
            return;
        };
        if act == MenuAct::Modify {
            // The bench works on whatever is in your hands.
            inv.hands = inv.slot(s).map(|i| i.uid);
            *mode = UiMode::Bench;
            return;
        }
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
            ui.examine = item.map(|it| (it, if away(r, &inv) { GridRef::Loot } else { r }));
        }
        MenuAct::Use => {
            let (mut start, mut load) = (None, None);
            use_item(r, x, y, &mut inv, &mut ui, lb.as_deref_mut(), &mut vitals, &mut body, &mut start, &mut load, &mut notify);
            if start.is_some() {
                medic.request = start;
                *mode = UiMode::Play;
            }
            if let Some(round) = load {
                if inv.hand_item().is_some_and(|g| g.id.rounds().contains(&round)) {
                    hands.next_round = Some(round);
                    *mode = UiMode::Play;
                } else {
                    notify.write(Notify("Hold a gun that takes these first".into()));
                }
            }
        }
        MenuAct::Equip => equip_from(r, x, y, &mut inv, &mut ui, &mut notify),
        MenuAct::Modify => {
            let Some(it) = inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.clone())) else { return };
            if it.id.def().cat != Category::Part {
                inv.hands = Some(it.uid);
                *mode = UiMode::Bench;
            } else if let Some(uid) = inv.hands.filter(|u| inv.find(*u).is_some_and(|g| crate::guns::takes(g.id, it.id))) {
                let Some(gun) = inv.find_mut(uid) else { return };
                match crate::guns::attach(gun, it.id) {
                    Ok(off) => {
                        inv.use_up(it.uid);
                        notify.write(Notify(format!("Fitted the {}", it.id.def().name.to_lowercase())));
                        let left: Vec<Item> = off.into_iter().filter_map(|o| inv.add(o)).collect();
                        if !left.is_empty() {
                            drop_at(&mut commands, player.single().map(|t| t.translation).unwrap_or_default(), left);
                        }
                        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
                    }
                    Err(why) => {
                        notify.write(Notify(why));
                    }
                }
            } else {
                let fits: Vec<&str> = crate::items::GUNS.into_iter().filter(|g| crate::guns::takes(*g, it.id)).map(|g| g.def().short).collect();
                notify.write(Notify(format!("Hold one of these first: {}", fits.join(", "))));
            }
        }
        MenuAct::Unequip | MenuAct::Mend => {}
        MenuAct::Open => {
            let uid = grid_in(r, &mut inv, lb.as_deref_mut()).and_then(|g| {
                let i = g.at(x, y)?;
                open_up(&mut g.items[i].item);
                Some(g.items[i].item.uid)
            });
            inv.open = uid;
        }
        MenuAct::Load | MenuAct::LoadAll => {
            let Some(it) = inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.clone())) else { return };
            let jobs = if act == MenuAct::Load {
                crate::mags::loose(&inv, &it, None).map(|_| Press { mag: it.uid, with: None, out: false }).into_iter().filter(|_| crate::mags::holds(it.id).is_some_and(|h| it.loaded < h)).collect()
            } else {
                crate::mags::fillable(&inv, (it.id.def().cat == Category::Ammo).then_some(it.id))
            };
            if jobs.is_empty() {
                let full = act == MenuAct::Load && crate::mags::holds(it.id) == Some(it.loaded);
                notify.write(Notify(if full { "It's full" } else if it.id.def().cat == Category::Ammo { "No magazine for these with room in it" } else { "You've no loose rounds for it" }.into()));
            }
            ui.press.extend(jobs);
        }
        MenuAct::Insert => {
            let Some((uid, id)) = inv.grid(r).and_then(|g| g.at(x, y).map(|i| (g.items[i].item.uid, g.items[i].item.id))) else { return };
            if inv.hand_item().is_some_and(|g| crate::mags::goes_in(g.id, id)) {
                hands.next_mag = Some(uid);
                *mode = UiMode::Play;
            } else {
                let fits: Vec<&str> = crate::items::GUNS.into_iter().filter(|g| crate::mags::goes_in(*g, id)).map(|g| g.def().short).collect();
                notify.write(Notify(format!("Hold one of these first: {}", fits.join(", "))));
            }
        }
        MenuAct::Unload if inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.id)).is_some_and(|i| crate::mags::holds(i).is_some()) => {
            let Some(uid) = inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.uid)) else { return };
            ui.press.push(Press { mag: uid, with: None, out: true });
        }
        MenuAct::Count => {
            if let Some(g) = inv.grid_mut(r)
                && let Some(i) = g.at(x, y)
            {
                let it = &mut g.items[i].item;
                it.known = Some(it.loaded);
            }
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Press, at: None });
        }
        MenuAct::Unload => {
            let Some(g) = inv.grid_mut(r) else { return };
            let Some(i) = g.at(x, y) else { return };
            let it = &mut g.items[i].item;
            let Some(ammo) = it.round() else { return };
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
            let Some(g) = grid_in(r, &mut inv, lb.as_deref_mut()) else { return };
            let Some(i) = g.at(x, y) else { return };
            let placed = g.items.remove(i);
            if let Some(rest) = inv.add(placed.item)
                && let Some(g) = grid_in(r, &mut inv, lb.as_deref_mut())
            {
                g.items.push(crate::items::Placed { item: rest, x: placed.x, y: placed.y });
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
            drop_at(&mut commands, pos, vec![it]);
            notify.write(Notify(format!("Dropped {name}")));
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
        }
    }
    inv.dirty = true;
}

/// Hand the magazines you asked to be filled to whoever's pressing (mags.rs).
fn press_asked(mut ui: ResMut<InvUi>, mut pressing: ResMut<crate::mags::Pressing>) {
    if !ui.press.is_empty() {
        for p in std::mem::take(&mut ui.press) {
            pressing.start(p);
        }
    }
}

/// Counts and bars on magazines, as rounds go in and out of them.
fn rounds_left(inv: Res<Inventory>, pressing: Res<crate::mags::Pressing>, mut texts: Query<(&RoundsLeft, &mut Text, &mut TextColor)>, mut bars: Query<(&RoundsBar, &mut Node)>) {
    if !inv.is_changed() && !pressing.is_changed() {
        return;
    }
    let now = |uid: u32| inv.find(uid).and_then(|m| crate::mags::holds(m.id).map(|cap| (m.rounds_known(cap), m.heft(cap))));
    for (l, mut t, mut c) in &mut texts {
        if let Some((words, _)) = now(l.0) {
            t.set_if_neq(Text::new(words));
            c.set_if_neq(TextColor(if pressing.jobs.front().is_some_and(|j| j.mag == l.0) { Color::srgb(0.98, 0.93, 0.78) } else { ACCENT }));
        }
    }
    for (b, mut n) in &mut bars {
        if let Some((_, full)) = now(b.0) {
            let h = percent(full * 100.0);
            if n.height != h {
                n.height = h;
            }
        }
    }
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
fn examine_window(p: &mut ChildSpawnerCommands, it: &Item, r: GridRef, inv: &Inventory) {
    let d = it.id.def();
    let rows = examine_stats(it, r, inv);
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
        let after = crate::trade::wanted_by(it.id);
        if !after.is_empty() {
            w.spawn((Text::new(format!("WANTED BY:  {}", after.join(",  "))), font(11.0), TextColor(ACCENT), Node { margin: UiRect::top(px(4)), ..default() }));
        }
        let uses = used_in(it.id);
        if !uses.is_empty() {
            w.spawn((Text::new(format!("USED IN:  {}", uses.join(",  "))), font(11.0), TextColor(MUTED), Node { margin: UiRect::top(px(4)), ..default() }));
        }
        if !it.mods.is_empty() {
            let parts: Vec<&str> = it.mods.iter().map(|m| m.def().name).collect();
            w.spawn((Text::new(format!("FITTED:  {}", parts.join(",  "))), font(11.0), TextColor(MUTED)));
        }
        w.spawn((Text::new("Esc, or click outside, to close"), font(10.0), TextColor(MUTED.with_alpha(0.7)), Node { align_self: AlignSelf::FlexEnd, ..default() }));
    });
}

/// The facts shown in the examine window.
fn examine_stats(it: &Item, r: GridRef, inv: &Inventory) -> Vec<(String, String)> {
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
    if let Some(g) = crate::weapons::stats_of(it) {
        let ammo = it.round().unwrap_or(ItemId::Ammo9);
        let b = crate::ballistics::round(ammo);
        v.push(("SERIAL".into(), crate::marking::serial(it.id, it.uid).trim_start_matches("SER No ").to_string()));
        v.push(("LOADED WITH".into(), ammo.def().name.trim_end_matches(" rounds").to_string()));
        v.push(("MAGAZINE".into(), it.rounds_known(crate::guns::capacity(it).unwrap_or(0))));
        v.push(("DAMAGE".into(), if b.pellets > 1 { format!("{} x {:.0}", b.pellets, b.damage) } else { format!("{:.0}", b.damage) }));
        v.push(("PENETRATION".into(), format!("{:.0}", b.pen)));
        v.push(("MUZZLE SPEED".into(), format!("{:.0} m/s", b.speed * g.barrel)));
        v.push(("RATE OF FIRE".into(), format!("{:.0} rpm{}", 60.0 / g.interval, if crate::weapons::can_auto(it.id) { ", auto" } else { let k = crate::weapons::HandKind::from_item(it.id); if k.pump() { ", pump" } else if k.bolt() { ", bolt" } else if k.breaks() { ", two barrels" } else { ", semi" } })));
        v.push(("RECOIL".into(), format!("{:.0} up, {:.0} across", g.rise * 100.0, (g.wander + g.drift) * 100.0)));
        v.push(("GROUPS AT 100 M".into(), format!("{:.0} cm", (g.spread.to_radians().tan() * 2.0 * 100.0) * 100.0)));
        v.push(("ERGONOMICS".into(), format!("{:.0} / 100", g.ergo)));
        v.push(("SIGHTS UP IN".into(), format!("{:.2} s", g.ads_time)));
        v.push(("RELOAD".into(), format!("{:.1} s", if g.per_shell > 0.0 { g.reload + g.per_shell * it.id.magazine().map_or(1, |(c, _)| c) as f32 } else { g.reload })));
        v.push(("HEARD FROM".into(), format!("{:.0} m", g.loud)));
        let jam = crate::weapons::jam_chance(it.condition);
        v.push(("CONDITION".into(), if jam > 0.0 { format!("{:.0}%  (jams 1 in {:.0})", it.condition * 100.0, 1.0 / jam) } else { format!("{:.0}%", it.condition * 100.0) }));
    }
    let fits: Vec<ItemId> = crate::items::GUNS.into_iter().filter(|g| g.rounds().contains(&it.id)).collect();
    if !fits.is_empty() {
        let b = crate::ballistics::round(it.id);
        v.push(("FITS".into(), fits.iter().map(|g| g.def().short).collect::<Vec<_>>().join(", ")));
        v.push(("DAMAGE".into(), if b.pellets > 1 { format!("{} x {:.0}", b.pellets, b.damage) } else { format!("{:.0}", b.damage) }));
        v.push(("PENETRATION".into(), format!("{:.0}", b.pen)));
        v.push(("SPEED".into(), format!("{:.0} m/s", b.speed)));
        v.push(("DROP AT 100 M".into(), format!("{:.0} cm", crate::ballistics::drop_at(&b, b.speed, 100.0).0 * 100.0)));
        v.push(("GOES THROUGH".into(), format!("{:.0} cm of wood", b.wood)));
    }
    if let Some(cap) = crate::mags::holds(it.id) {
        v.push(("ROUNDS".into(), if it.sure() { it.rounds_known(cap) } else { format!("{}. Count them to be sure", by_feel(it.heft(cap))) }));
        v.push((if it.loaded > 0 { "LOADED WITH" } else { "TAKES" }.into(), it.round().map_or(String::new(), |r| r.def().name.trim_end_matches(" rounds").to_string())));
        v.push(("TO FILL IT".into(), format!("{:.0} s, before any skill at it", crate::mags::per_round(it.id) * cap as f32)));
    }
    if matches!(d.cat, Category::Part | Category::Magazine) {
        let fits: Vec<&str> = crate::items::GUNS.into_iter().filter(|g| crate::guns::takes(*g, it.id) || crate::mags::goes_in(*g, it.id)).map(|g| g.def().short).collect();
        v.push(("FITS".into(), fits.join(", ")));
        let f = crate::guns::effect(it.id);
        for (k, x) in [("RECOIL", f.rise), ("SIDEWAYS KICK", f.side), ("GROUP SIZE", f.spread), ("HIP SPREAD", f.hip), ("RELOAD TIME", f.reload), ("NOISE", f.loud), ("PATTERN", f.pattern)] {
            if (x - 1.0).abs() > 0.004 {
                v.push((k.into(), format!("{:+.0}%", (x - 1.0) * 100.0)));
            }
        }
        let ergo = crate::weapons::ergo_points(f.handling);
        if ergo.abs() >= 0.5 {
            v.push(("ERGONOMICS".into(), format!("{ergo:+.0}")));
        }
        if f.zoom > 1.0 {
            v.push(("MAGNIFIES".into(), format!("{:.0}x", f.zoom)));
        }
        if f.rested < 1.0 {
            v.push(("KICK LYING DOWN".into(), format!("{:+.0}%", (f.rested - 1.0) * 100.0)));
        }
        if f.length > 0.0 {
            v.push(("LENGTH".into(), format!("+{:.0} cm", f.length * 100.0)));
        }
    }
    if let Some(t) = crate::health::use_time(it.id) {
        v.push(("TAKES".into(), format!("{t} s")));
        if let Some((c, max)) = it.charge_left() {
            v.push((if it.id == ItemId::Medkit { "HEALING LEFT" } else { "USES LEFT" }.into(), format!("{c} / {max}")));
        }
    }
    if let Some((rating, covers)) = it.id.armour().map(|(r, belly)| (r, if belly { "chest and stomach" } else { "chest" })).or(it.id.helmet().map(|r| (r, "head"))) {
        v.push(("ARMOUR".into(), format!("{rating:.0}, {covers}")));
        v.push((if covers == "head" { "SHELL" } else { "PLATES" }.into(), format!("{:.0}%", it.condition * 100.0)));
        let stops: Vec<&str> = AMMO.into_iter().filter(|a| crate::ballistics::pen_chance(crate::ballistics::round(*a).pen, rating, it.condition) < 0.35).map(|a| a.def().short).collect();
        v.push(("MOSTLY STOPS".into(), if stops.is_empty() { "Nothing now".into() } else { stops.join(", ") }));
    }
    if let Some((e, w)) = effects(it.id) {
        for (k, x) in [("ENERGY", e), ("HYDRATION", w)] {
            if x != 0.0 {
                v.push((k.into(), format!("{x:+.0}")));
            }
        }
    }
    if let Some((gw, gh)) = it.id.grid() {
        v.push(("STORAGE".into(), format!("{} spaces", gw as u16 * gh as u16)));
        let mut kinds: Vec<((u8, u8), u32)> = Vec::new();
        for (_, _, w, h) in crate::gear::boxes(it.id) {
            match kinds.iter_mut().find(|k| k.0 == (w, h)) {
                Some(k) => k.1 += 1,
                None => kinds.push(((w, h), 1)),
            }
        }
        if !kinds.is_empty() {
            v.push(("POUCHES".into(), kinds.iter().map(|((w, h), n)| if *n > 1 { format!("{n} of {w}x{h}") } else { format!("{w}x{h}") }).collect::<Vec<_>>().join(", ")));
        }
        let kg = it.id.load_bearing();
        if kg > 0.0 {
            v.push(("TAKES THE WEIGHT OF".into(), format!("{kg:.0} kg")));
        }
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
    if let GearSlot::Weapon(s) = g {
        if let Some(gun) = inv.slots[s as usize].as_mut().filter(|w| crate::mags::goes_in(w.id, item.id)) {
            let mut out = crate::mags::swap(gun, item).into_iter();
            // The old one goes where the new one came from.
            let old = out.next().and_then(|it| match origin.and_then(|(o, x, y)| inv.grid_mut(o).map(|g| (g, x, y))) {
                Some((g, x, y)) => g.place(it, x, y).err(),
                None => Some(it),
            });
            for it in out {
                let _ = inv.stow(it);
            }
            ui.held = old.and_then(|it| inv.stow(it)).map(|it| (it, None));
            sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPlace, at: None });
            return true;
        }
    }
    let res = match g {
        GearSlot::Weapon(s) => inv.equip(s, item).map_err(|it| (it.clone(), inv.clash(it.id).filter(|_| s.accepts(it.id)).map_or_else(|| format!("That doesn't go in the {} slot", s.label().to_lowercase()), String::from))),
        GearSlot::Rig | GearSlot::Backpack => {
            let want = if g == GearSlot::Rig { Category::Rig } else { Category::Backpack };
            if item.id.def().cat != want {
                Err((item, if g == GearSlot::Rig { "That's not a rig".to_string() } else { "That's not a backpack".to_string() }))
            } else {
                inv.equip_container(item).map_err(|it| {
                    let why = inv.clash(it.id).unwrap_or("Your gear won't fit in that").to_string();
                    (it, why)
                })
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
fn pick_from_slot(s: GearSlot, ui: &mut InvUi, inv: &mut Inventory, sfx: &mut MessageWriter<crate::audio::Sfx>) -> bool {
    let off = match s {
        GearSlot::Weapon(s) => inv.unequip(s),
        GearSlot::Rig => inv.take_off(Category::Rig),
        GearSlot::Backpack => inv.take_off(Category::Backpack),
    };
    let Some(it) = off else { return false };
    ui.held = Some((it, None));
    ui.held_slot = Some(s);
    ui.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    true
}

/// Click a character slot: put the held item on it, or pick up what's there. Right-click an
/// equipped weapon or tool for its menu.
#[allow(clippy::too_many_arguments)]
fn on_gear_click(ev: On<PointerClick>, gears: Query<&GearSlot>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, windows: Query<&Window>, scale: Res<UiScale>, mut notify: MessageWriter<Notify>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    let Ok(&g) = gears.get(ev.event_target()) else { return };
    match ev.button {
        PointerButton::Primary => {
            if ui.dragging {
                return;
            }
            if ui.held.is_some() {
                drop_on_gear(g, &mut ui, &mut inv, &mut notify, &mut sfx);
            } else {
                pick_from_slot(g, &mut ui, &mut inv, &mut sfx);
            }
        }
        PointerButton::Secondary => {
            if ui.held.is_none() && gear_item(&inv, g).is_some() {
                let at = cursor(&windows, &scale).unwrap_or(Vec2::new(400.0, 300.0));
                ui.menu = None;
                ui.slot_menu = Some((g, at));
                ui.dirty = true;
            }
        }
        _ => {}
    }
}

/// Dragging from a slot picks the item up; it drops where the button is released.
fn on_gear_drag_start(ev: On<PointerDragStart>, gears: Query<&GearSlot>, mut inv: ResMut<Inventory>, mut ui: ResMut<InvUi>, mut sfx: MessageWriter<crate::audio::Sfx>) {
    if ev.button != PointerButton::Primary || ui.held.is_some() {
        return;
    }
    if let Ok(&s) = gears.get(ev.event_target()) {
        if pick_from_slot(s, &mut ui, &mut inv, &mut sfx) {
            ui.dragging = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn on_craft(
    ev: On<PointerClick>,
    buttons: Query<&CraftButton>,
    inv: Res<Inventory>,
    mut ui: ResMut<InvUi>,
    stations: Stations,
    mut notify: MessageWriter<Notify>,
    (mut making, mut sfx, kept): (ResMut<Making>, MessageWriter<crate::audio::Sfx>, Res<crate::save::Kept>),
    keys: Res<ButtonInput<KeyCode>>,
) {
    let Ok(b) = buttons.get(ev.event_target()) else { return };
    if kept.online {
        notify.write(Notify("There's no making things on a raid".into()));
        return;
    }
    let r = &RECIPES[b.0];
    ui.dirty = true;
    if !stations.near().can(r.station) {
        notify.write(Notify(format!("Needs a {} nearby", needs_station(r.station))));
        return;
    }
    if !inv.has_all(r.needs) {
        notify.write(Notify("Missing materials".into()));
        return;
    }
    let want = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 5 } else { 1 };
    if making.what == Some(b.0) {
        // (Asked for again while it's being made: another after this one.)
        making.left = (making.left + want).min(50);
    } else {
        *making = Making { what: Some(b.0), left: want, made: 0, t: 0.0 };
        sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::Rummage, at: None });
    }
}

/// What you're making, and how far you've got with it. Nothing's used up until it's done.
#[derive(Resource, Default)]
struct Making {
    /// Which of `RECIPES`.
    what: Option<usize>,
    left: u32,
    made: u32,
    t: f32,
}

/// Along the bottom of a recipe's card: how far you've got.
#[derive(Component)]
struct MakingBar(usize);

/// Seconds to make one: more for what takes more, or takes a bench or a fire.
fn takes(r: &crate::items::Recipe) -> f32 {
    (0.6 + 0.3 * r.needs.len() as f32 + if r.station == Station::Hand { 0.0 } else { 0.5 }).min(2.4)
}

/// Works through it for as long as you stay at it with your bags open.
#[allow(clippy::too_many_arguments)]
fn make(
    mut commands: Commands,
    me: Query<&Transform, With<Player>>,
    time: Res<Time>,
    mode: Res<UiMode>,
    mut making: ResMut<Making>,
    mut inv: ResMut<Inventory>,
    mut ui: ResMut<InvUi>,
    stations: Stations,
    (mut notify, mut sfx, mut crafted): (MessageWriter<Notify>, MessageWriter<crate::audio::Sfx>, MessageWriter<crate::story::Crafted>),
    mut rng: ResMut<crate::WorldRng>,
    players: Query<&crate::player::Player>,
) {
    let Some(which) = making.what else { return };
    let r = &RECIPES[which];
    if *mode != UiMode::Inventory || !stations.near().can(r.station) || !inv.has_all(r.needs) {
        *making = Making::default();
        return;
    }
    let (was, all) = (making.t, takes(r));
    making.t += time.delta_secs();
    let noise = if r.station == Station::Workbench { crate::audio::SfxKind::Latch } else { crate::audio::SfxKind::ItemPlace };
    if [0.30, 0.55, 0.80].iter().any(|k| (was..making.t).contains(&(k * all))) {
        sfx.write(crate::audio::Sfx { kind: noise, at: None });
    }
    if making.t < all {
        return;
    }
    for (id, n) in r.needs {
        inv.take(*id, *n as u32);
    }
    let out = if r.out.magazine().is_some() { Item::loaded(r.out, 0) } else { Item::new(r.out, r.qty) };
    crafted.write(crate::story::Crafted(r.out, r.qty as u32));
    (making.t, making.left, making.made) = (0.0, making.left - 1, making.made + 1);
    ui.dirty = true;
    sfx.write(crate::audio::Sfx { kind: crate::audio::SfxKind::ItemPick, at: None });
    let name = r.out.def().name.to_lowercase();
    // Good hands waste less: sometimes there's enough for another.
    if rand::Rng::random::<f32>(&mut rng.0) < players.single().map_or(0.0, |p| p.knack.extra) && r.out.magazine().is_none() && inv.add(Item::new(r.out, r.qty)).is_none() {
        notify.write(Notify(format!("Enough left for one more: {name}")));
    }
    if let Some(rest) = inv.add(out) {
        // (Whatever's on the cursor already goes on the ground sooner than be lost.)
        if ui.held.is_none() {
            ui.held = Some((rest, None));
            notify.write(Notify("No room: item is on your cursor".into()));
        } else {
            drop_at(&mut commands, me.single().map(|t| t.translation).unwrap_or_default(), vec![rest]);
        }
        *making = Making::default();
        return;
    }
    if making.left == 0 || !inv.has_all(r.needs) {
        notify.write(Notify(if making.made > 1 { format!("Crafted {name}, {} times", making.made) } else { format!("Crafted {name}") }));
        *making = Making::default();
    }
}

fn making_bars(making: Res<Making>, mut bars: Query<(&MakingBar, &mut Node)>) {
    for (b, mut n) in &mut bars {
        let to = if making.what == Some(b.0) { percent((making.t / takes(&RECIPES[b.0]) * 100.0).min(100.0)) } else { percent(0) };
        if n.width != to {
            n.width = to;
        }
    }
}

/// Is the item at (x, y) in this container still unfound?
fn still_hidden(lb: Option<&LootBox>, x: u8, y: u8) -> bool {
    let Some(lb) = lb else { return false };
    lb.grid.at(x, y).is_some_and(|i| lb.is_hidden(lb.grid.items[i].item.uid))
}

/// Leave things on the ground, to be picked up again.

pub use crate::drops::drop_at;

/// Every kind of round, for the armour panel.
const AMMO: [ItemId; 27] = [ItemId::Ammo54R, ItemId::Ammo54RAp, ItemId::Ammo792, ItemId::Ammo3006, ItemId::Ammo762x51Ap, ItemId::Ammo556Ap, ItemId::Ammo556Hp, ItemId::Ammo46, ItemId::Ammo762x25, ItemId::Ammo44, ItemId::Ammo45Ap, ItemId::Ammo9Ap, ItemId::Ammo9Hp, ItemId::Ammo12gFlechette, ItemId::Ammo303, ItemId::Ammo556, ItemId::Ammo45, ItemId::Ammo762x51, ItemId::Ammo9x18, ItemId::Ammo9, ItemId::Ammo12g, ItemId::Ammo12gSlug, ItemId::Ammo545, ItemId::Ammo762, ItemId::Ammo9x39, ItemId::Ammo545Ap, ItemId::Ammo762Ap];
