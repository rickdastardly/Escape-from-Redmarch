//! The bar along the bottom, 1 to 8. The first three are your weapons. The rest are yours to fill:
//! point at something in your bags and press the number to put it there: medicine, food, drink, a
//! grenade, a tool. Nothing goes on by itself. A number remembers the kind of thing, so it works
//! again when you find more.

use crate::{
    Notify, UiMode,
    fonts,
    health::Medic,
    items::{Category, Inventory, ItemId, Slot},
    settings::{Action, Binds, key_name},
};
use bevy::prelude::*;

/// How many you fill yourself, and their keys.
pub const N: usize = 5;
pub const KEYS: [Action; N] = [Action::Quick1, Action::Quick2, Action::Quick3, Action::Quick4, Action::Quick5];
/// The ones before those.
const GUNS: [(Action, Slot); 3] = [(Action::Rifle, Slot::Primary), (Action::Secondary, Slot::Secondary), (Action::Pistol, Slot::Sidearm)];
const WHAT_FITS: &str = "Medicine, food, drink, grenades and tools go on 4 to 8";

#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct Quick(pub [Option<ItemId>; N]);

impl Quick {
    /// Puts something on a number, taking it off any other. Pressing its own again takes it off.
    pub fn put(&mut self, k: usize, id: ItemId) -> bool {
        let same = self.0[k] == Some(id);
        for s in &mut self.0 {
            if *s == Some(id) {
                *s = None;
            }
        }
        if !same {
            self.0[k] = Some(id);
        }
        !same
    }
}

/// The slot a tool is kept in.
fn tool(id: ItemId) -> Option<Slot> {
    [Slot::Axe, Slot::Pick].into_iter().find(|s| s.accepts(id))
}

fn grenade(id: ItemId) -> bool {
    matches!(id, ItemId::FragGrenade | ItemId::SmokeGrenade)
}

/// Whether something can go on a number.
pub fn fits(id: ItemId) -> bool {
    match id.def().cat {
        _ if id == ItemId::TripMine => true,
        Category::Medical => true,
        Category::Food => crate::inventory_ui::effects(id).is_some(),
        _ => grenade(id) || tool(id).is_some(),
    }
}

/// How many you have of something, in your bags or worn.
fn have(inv: &Inventory, id: ItemId) -> u32 {
    inv.count(id) + tool(id).and_then(|s| inv.slot(s)).is_some_and(|i| i.id == id) as u32
}

#[allow(clippy::too_many_arguments)]
fn press(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<Binds>,
    mode: Res<UiMode>,
    build: Res<crate::building::BuildState>,
    mut inv: ResMut<Inventory>,
    ui: Res<crate::inventory_ui::InvUi>,
    mut quick: ResMut<Quick>,
    mut medic: ResMut<Medic>,
    mut notify: MessageWriter<Notify>,
) {
    let Some(k) = KEYS.iter().position(|a| binds.just_pressed(&keys, *a)) else { return };
    let key = key_name(binds.key(KEYS[k]));
    match *mode {
        UiMode::Inventory => {
            let Some(id) = ui.pointed(&inv) else { return };
            let name = id.def().name;
            let say = if !fits(id) {
                WHAT_FITS.into()
            } else if quick.put(k, id) {
                format!("{name} is on {key}")
            } else {
                format!("{name} taken off {key}")
            };
            notify.write(Notify(say));
        }
        UiMode::Play if !build.active => {
            let Some(id) = quick.0[k] else {
                notify.write(Notify(format!("Nothing on {key} yet. Point at something in your bags and press it.")));
                return;
            };
            let name = id.def().name.to_lowercase();
            if grenade(id) {
                // (Held to get it ready, let go to throw: grenade.rs.)
                return;
            }
            if let Some(slot) = tool(id) {
                if !crate::weapons::draw(&mut inv, slot) {
                    notify.write(Notify(format!("No {name} on you")));
                }
                return;
            }
            let Some(uid) = inv.first_of(id) else {
                notify.write(Notify(format!("No {name} left")));
                return;
            };
            if id.def().cat == Category::Food || (id == ItemId::TripMine && medic.job.is_none()) {
                medic.request = Some((uid, None));
            } else if medic.job.take_if(|j| j.id == id).is_some() {
                notify.write(Notify("Stopped".into()));
            } else {
                // A tap sees to the worst of it, and held it's yours to choose (health.rs).
                medic.pick = Some(crate::health::Pick { held: 0.0, line: 0, with: Some(id), key: KEYS[k] });
            }
        }
        _ => {}
    }
}

/// The same five in the inventory, beside your pockets. Click one with something in hand to put it
/// there, or with nothing to empty it.
#[derive(Component)]
struct Holder(usize);

pub fn row(c: &mut ChildSpawnerCommands, quick: &Quick, inv: &Inventory, binds: &Binds) {
    c.spawn((Text::new("QUICK KEYS"), fonts::regular(11.0), TextColor(Color::srgba(0.86, 0.85, 0.78, 0.8)), Node { height: px(17), margin: UiRect::left(px(10)), ..default() }));
    c.spawn(Node { column_gap: px(3), margin: UiRect::left(px(8)), ..default() }).with_children(|r| {
        for k in 0..N {
            let have = quick.0[k].map_or(0, |id| have(inv, id));
            r.spawn((
                Holder(k),
                Node { width: px(36), height: px(48), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), ..default() },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.28)),
                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ))
            .observe(on_holder)
            .with_children(|t| {
                if let Some(pic) = quick.0[k].and_then(crate::icons::icon) {
                    t.spawn((ImageNode { image: pic, color: Color::srgba(1.0, 1.0, 1.0, if have > 0 { 0.95 } else { 0.28 }), ..default() }, Node { max_width: px(36), max_height: px(36), ..default() }, Pickable::IGNORE));
                }
                t.spawn((Text::new(key_name(binds.key(KEYS[k]))), fonts::bold(10.0), TextColor(Color::srgb(0.80, 0.66, 0.36)), crate::hud::shadow(), Node { position_type: PositionType::Absolute, left: px(4), top: px(1), ..default() }, Pickable::IGNORE));
                if have > 0 {
                    t.spawn((Text::new(have.to_string()), fonts::bold(11.0), TextColor(Color::srgb(0.93, 0.92, 0.88)), crate::hud::shadow(), Node { position_type: PositionType::Absolute, right: px(4), bottom: px(1), ..default() }, Pickable::IGNORE));
                }
            });
        }
    });
}

fn on_holder(ev: On<PointerClick>, q: Query<&Holder>, ui: Res<crate::inventory_ui::InvUi>, mut quick: ResMut<Quick>, mut notify: MessageWriter<Notify>) {
    let Ok(h) = q.get(ev.event_target()) else { return };
    match &ui.held {
        Some((it, _)) if fits(it.id) => {
            if quick.0[h.0] != Some(it.id) {
                quick.put(h.0, it.id);
            }
        }
        Some(_) => {
            notify.write(Notify(WHAT_FITS.into()));
        }
        None if quick.0[h.0].is_some() => quick.0[h.0] = None,
        None => {}
    }
}

/// The bar in play.
#[derive(Component)]
struct Strip;

/// A place on it, counted from the left: three guns, then the five you fill. And what's in it.
#[derive(Component)]
struct Tile(usize);
#[derive(Component)]
struct Picture(usize);
#[derive(Component)]
struct Count(usize);
#[derive(Component)]
struct KeyCap(usize);
/// The line under what's in your hands.
#[derive(Component)]
struct Mark(usize);

const PLACES: usize = GUNS.len() + N;
const BRASS: Color = Color::srgb(0.88, 0.74, 0.42);
const PALE: Color = Color::srgb(0.93, 0.92, 0.88);

fn setup(mut commands: Commands) {
    commands
        .spawn((Strip, crate::quiet::Comes::Slots, Node { position_type: PositionType::Absolute, bottom: px(18), width: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::FlexEnd, column_gap: px(4), ..default() }, Pickable::IGNORE, Visibility::Hidden))
        .with_children(|p| {
            for k in 0..PLACES {
                // Long guns need the width; a gap sets the ones you fill apart.
                let wide = [96.0, 96.0, 62.0].get(k).copied().unwrap_or(50.0);
                p.spawn((
                    Tile(k),
                    Node {
                        width: px(wide),
                        height: px(50),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1)),
                        margin: UiRect::left(px(if k == GUNS.len() { 10 } else { 0 })),
                        ..default()
                    },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::srgba(0.045, 0.050, 0.048, 0.58), 0), ColorStop::percent(Color::srgba(0.015, 0.018, 0.017, 0.74), 100)])),
                    BorderColor::all(Color::NONE),
                    Pickable::IGNORE,
                ))
                .with_children(|t| {
                    t.spawn((Picture(k), ImageNode::default(), Node { max_width: px(wide - 12.0), max_height: px(36), margin: UiRect::top(px(5)), ..default() }, Visibility::Hidden, Pickable::IGNORE));
                    t.spawn((KeyCap(k), Text::new(""), fonts::bold(10.5), TextColor(PALE.with_alpha(0.55)), crate::hud::shadow(), Node { position_type: PositionType::Absolute, left: px(5), top: px(1), ..default() }, Pickable::IGNORE));
                    t.spawn((Count(k), Text::new(""), fonts::bold(11.5), TextColor(PALE), crate::hud::shadow(), Node { position_type: PositionType::Absolute, right: px(5), bottom: px(1), ..default() }, Pickable::IGNORE));
                    t.spawn((Mark(k), Node { position_type: PositionType::Absolute, left: px(-1), right: px(-1), bottom: px(-1), height: px(2), ..default() }, BackgroundColor(Color::NONE), Pickable::IGNORE));
                });
            }
        });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn show(
    mode: Res<UiMode>,
    (build, hands, arm): (Res<crate::building::BuildState>, Res<crate::weapons::Hands>, Res<crate::grenade::Arm>),
    binds: Res<Binds>,
    inv: Res<Inventory>,
    quick: Res<Quick>,
    medic: Res<Medic>,
    mut strip: Query<&mut Visibility, With<Strip>>,
    mut tiles: Query<(&Tile, &mut BorderColor)>,
    mut marks: Query<(&Mark, &mut BackgroundColor)>,
    mut pictures: Query<(&Picture, &mut ImageNode, &mut Visibility), Without<Strip>>,
    mut texts: Query<(Option<&Count>, Option<&KeyCap>, &mut Text, &mut TextColor), Or<(With<Count>, With<KeyCap>)>>,
) {
    // (Build mode has its own panel there, and a scope wants the whole view.)
    let on = *mode == UiMode::Play && !build.active && !hands.scoped();
    for mut v in &mut strip {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !on {
        return;
    }
    let gun = |k: usize| GUNS.get(k).map(|g| inv.slot(g.1));
    let thing = |k: usize| gun(k).map_or_else(|| quick.0[k - GUNS.len()], |g| g.map(|i| i.id));
    let has = |k: usize| if k < GUNS.len() { thing(k).is_some() as u32 } else { thing(k).map_or(0, |id| have(&inv, id)) };
    // What's in your hands now, or being used, is lit.
    let lit = |k: usize| match gun(k) {
        Some(g) => g.is_some_and(|i| inv.hands == Some(i.uid)),
        None => thing(k).is_some_and(|id| medic.job.is_some_and(|j| j.id == id) || arm.held.is_some_and(|a| a.0 == id) || tool(id).and_then(|s| inv.slot(s)).is_some_and(|i| i.id == id && inv.hands == Some(i.uid))),
    };
    for (t, mut b) in &mut tiles {
        b.set_if_neq(BorderColor::all(if lit(t.0) { BRASS.with_alpha(0.75) } else { Color::srgba(1.0, 1.0, 1.0, if thing(t.0).is_some() { 0.13 } else { 0.06 }) }));
    }
    for (m, mut b) in &mut marks {
        b.set_if_neq(BackgroundColor(if lit(m.0) { BRASS } else { Color::NONE }));
    }
    for (p, mut img, mut v) in &mut pictures {
        let Some(pic) = thing(p.0).and_then(crate::icons::icon) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        v.set_if_neq(Visibility::Inherited);
        let tint = Color::srgba(1.0, 1.0, 1.0, if has(p.0) == 0 { 0.20 } else if lit(p.0) { 1.0 } else { 0.78 });
        if img.image != pic || img.color != tint {
            (img.image, img.color) = (pic, tint);
        }
    }
    for (c, k, mut t, mut col) in &mut texts {
        let (want, tint) = match (c, k) {
            // (One tool is just a tool.)
            (Some(c), _) if c.0 >= GUNS.len() && has(c.0) > 0 && thing(c.0).and_then(tool).is_none() => (has(c.0).to_string(), PALE),
            (_, Some(k)) => {
                let a = GUNS.get(k.0).map_or_else(|| KEYS[k.0 - GUNS.len()], |g| g.0);
                (key_name(binds.key(a)).to_string(), if lit(k.0) { BRASS } else { PALE.with_alpha(0.55) })
            }
            _ => (String::new(), PALE),
        };
        if t.0 != want {
            t.0 = want;
        }
        if col.0 != tint {
            col.0 = tint;
        }
    }
}

pub struct QuickPlugin;

impl Plugin for QuickPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Quick>().add_systems(Startup, setup).add_systems(Update, (press, show).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_sits_on_one_number_and_its_own_key_takes_it_off() {
        let mut q = Quick::default();
        assert_eq!(q.0, [None; N], "nothing goes on by itself");
        assert!(q.put(3, ItemId::Bandage) && q.put(0, ItemId::Water));
        assert!(q.put(4, ItemId::Bandage));
        assert_eq!(q.0, [Some(ItemId::Water), None, None, None, Some(ItemId::Bandage)]);
        assert!(!q.put(4, ItemId::Bandage));
        assert_eq!(q.0[4], None);
    }

    #[test]
    fn what_fits_on_a_number() {
        for id in [ItemId::Bandage, ItemId::Medkit, ItemId::Water, ItemId::CannedStew, ItemId::Adrenaline, ItemId::FragGrenade, ItemId::SmokeGrenade, ItemId::Hatchet, ItemId::Pickaxe] {
            assert!(fits(id), "{id:?}");
        }
        for id in [ItemId::Rifle, ItemId::Ammo762, ItemId::Wood, ItemId::EmptyBottle] {
            assert!(!fits(id), "{id:?}");
        }
    }

    /// A tool counts from the slot it's worn in, as well as from your bags.
    #[test]
    fn a_worn_tool_counts() {
        let mut inv = crate::items::Inventory::starter();
        inv.slots[Slot::Axe.idx()] = None;
        assert_eq!(have(&inv, ItemId::Hatchet), 0);
        inv.slots[Slot::Axe.idx()] = Some(crate::items::Item::new(ItemId::Hatchet, 1));
        assert_eq!(have(&inv, ItemId::Hatchet), 1);
        assert!(crate::weapons::draw(&mut inv, Slot::Axe) && inv.hand_item().is_some_and(|i| i.id == ItemId::Hatchet));
        assert!(crate::weapons::draw(&mut inv, Slot::Axe) && inv.hands.is_none(), "again puts it away");
        inv.slots[Slot::Pick.idx()] = None;
        assert!(!crate::weapons::draw(&mut inv, Slot::Pick), "nothing to draw");
    }
}
