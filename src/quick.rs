//! Quick slots: four keys (6 to 9) for medicine, food and drink, without opening your bags. Point
//! at something in the inventory and press the key to put it there. A slot remembers the kind of
//! thing, so it fills up again when you find more.

use crate::{
    Notify, UiMode,
    fonts,
    health::{Body, Medic, best_part},
    items::{Category, Inventory, ItemId},
    settings::{Action, Binds, key_name},
};
use bevy::prelude::*;

pub const KEYS: [Action; 4] = [Action::Quick1, Action::Quick2, Action::Quick3, Action::Quick4];

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Quick(pub [Option<ItemId>; 4]);

impl Default for Quick {
    fn default() -> Self {
        Quick([Some(ItemId::Bandage), Some(ItemId::Painkillers), Some(ItemId::Water), Some(ItemId::CannedStew)])
    }
}

impl Quick {
    /// Puts something in a slot, taking it out of any other. Pressing its own key again empties it.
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

/// Whether something can go in a quick slot.
pub fn fits(id: ItemId) -> bool {
    match id.def().cat {
        Category::Medical => true,
        Category::Food => crate::inventory_ui::effects(id).is_some(),
        _ => false,
    }
}

fn press(
    keys: Res<ButtonInput<KeyCode>>,
    binds: Res<Binds>,
    mode: Res<UiMode>,
    build: Res<crate::building::BuildState>,
    inv: Res<Inventory>,
    body: Res<Body>,
    ui: Res<crate::inventory_ui::InvUi>,
    mut quick: ResMut<Quick>,
    mut medic: ResMut<Medic>,
    mut notify: MessageWriter<Notify>,
) {
    let Some(k) = KEYS.iter().position(|a| binds.just_pressed(&keys, *a)) else { return };
    let key = key_name(binds.key(KEYS[k]));
    match *mode {
        UiMode::Inventory => {
            let Some(id) = ui.hover.and_then(|(r, x, y)| inv.grid(r).and_then(|g| g.at(x, y).map(|i| g.items[i].item.id))) else { return };
            let name = id.def().name;
            let say = if !fits(id) {
                "Quick slots are for medicine, food and drink".into()
            } else if quick.put(k, id) {
                format!("{name}: press {key} to use it")
            } else {
                format!("{name} taken off {key}")
            };
            notify.write(Notify(say));
        }
        UiMode::Play if !build.active => {
            let Some(id) = quick.0[k] else {
                notify.write(Notify(format!("Nothing on {key}. Point at medicine or food in your bags and press it.")));
                return;
            };
            let name = id.def().name.to_lowercase();
            let Some(uid) = inv.first_of(id) else {
                notify.write(Notify(format!("No {name} left")));
                return;
            };
            if id.def().cat == Category::Food {
                medic.request = Some((uid, None));
            } else if let Some(part) = best_part(id, &body) {
                medic.request = Some((uid, part));
            } else {
                notify.write(Notify(format!("Nothing to use the {name} on right now")));
            }
        }
        _ => {}
    }
}

/// The same four in the inventory, beside your pockets. Click one with something in hand to put it
/// there, or with nothing to empty it.
#[derive(Component)]
struct Holder(usize);

pub fn row(c: &mut ChildSpawnerCommands, quick: &Quick, inv: &Inventory, binds: &Binds) {
    c.spawn((Text::new("QUICK SLOTS"), fonts::regular(11.0), TextColor(Color::srgba(0.86, 0.85, 0.78, 0.8)), Node { height: px(17), ..default() }));
    c.spawn(Node { column_gap: px(4), ..default() }).with_children(|r| {
        for k in 0..4 {
            let have = quick.0[k].map_or(0, |id| inv.count(id));
            r.spawn((
                Holder(k),
                Node { width: px(44), height: px(48), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), ..default() },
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
            notify.write(Notify("Quick slots are for medicine, food and drink".into()));
        }
        None if quick.0[h.0].is_some() => quick.0[h.0] = None,
        None => {}
    }
}

#[derive(Component)]
struct Strip;

/// The tile, picture and count of a slot.
#[derive(Component)]
struct Tile(usize);
#[derive(Component)]
struct Picture(usize);
#[derive(Component)]
struct Count(usize);
#[derive(Component)]
struct KeyCap(usize);

fn setup(mut commands: Commands) {
    commands
        .spawn((Strip, Node { position_type: PositionType::Absolute, bottom: px(18), width: percent(100), justify_content: JustifyContent::Center, column_gap: px(6), ..default() }, Pickable::IGNORE, Visibility::Hidden))
        .with_children(|p| {
            for k in 0..4 {
                p.spawn((
                    Tile(k),
                    Node { width: px(46), height: px(46), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                    BackgroundColor(Color::srgba(0.02, 0.025, 0.02, 0.5)),
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                    Pickable::IGNORE,
                ))
                .with_children(|t| {
                    t.spawn((Picture(k), ImageNode::default(), Node { max_width: px(38), max_height: px(38), ..default() }, Visibility::Hidden, Pickable::IGNORE));
                    t.spawn((KeyCap(k), Text::new(""), fonts::bold(10.0), TextColor(Color::srgba(0.86, 0.85, 0.78, 0.8)), crate::hud::shadow(), Node { position_type: PositionType::Absolute, left: px(4), top: px(1), ..default() }, Pickable::IGNORE));
                    t.spawn((Count(k), Text::new(""), fonts::bold(11.0), TextColor(Color::srgb(0.93, 0.92, 0.88)), crate::hud::shadow(), Node { position_type: PositionType::Absolute, right: px(4), bottom: px(1), ..default() }, Pickable::IGNORE));
                });
            }
        });
}

#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
fn show(
    mode: Res<UiMode>,
    (build, hands): (Res<crate::building::BuildState>, Res<crate::weapons::Hands>),
    binds: Res<Binds>,
    inv: Res<Inventory>,
    quick: Res<Quick>,
    medic: Res<Medic>,
    mut strip: Query<&mut Visibility, With<Strip>>,
    mut tiles: Query<(&Tile, &mut BorderColor)>,
    mut pictures: Query<(&Picture, &mut ImageNode, &mut Visibility), Without<Strip>>,
    mut texts: Query<(Option<&Count>, Option<&KeyCap>, &mut Text), Or<(With<Count>, With<KeyCap>)>>,
) {
    // (Build mode has its own panel there, and a scope wants the whole view.)
    let on = *mode == UiMode::Play && !build.active && !hands.scoped();
    for mut v in &mut strip {
        v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !on {
        return;
    }
    let have = quick.0.map(|s| s.map_or(0, |id| inv.count(id)));
    for (t, mut b) in &mut tiles {
        // The one you're using now stands out.
        let busy = medic.job.is_some_and(|j| Some(j.id) == quick.0[t.0]);
        b.set_if_neq(BorderColor::all(if busy { Color::srgb(0.90, 0.78, 0.42) } else { Color::srgba(1.0, 1.0, 1.0, 0.12) }));
    }
    for (p, mut img, mut v) in &mut pictures {
        let Some(pic) = quick.0[p.0].and_then(crate::icons::icon) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        v.set_if_neq(Visibility::Inherited);
        let tint = Color::srgba(1.0, 1.0, 1.0, if have[p.0] > 0 { 0.95 } else { 0.22 });
        if img.image != pic || img.color != tint {
            (img.image, img.color) = (pic, tint);
        }
    }
    for (c, k, mut t) in &mut texts {
        let want = match (c, k) {
            (Some(c), _) if have[c.0] > 0 => have[c.0].to_string(),
            (_, Some(k)) => key_name(binds.key(KEYS[k.0])).to_string(),
            _ => String::new(),
        };
        if t.0 != want {
            t.0 = want;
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
    fn a_thing_sits_in_one_slot_and_its_own_key_takes_it_out() {
        let mut q = Quick::default();
        assert!(q.put(3, ItemId::Bandage));
        assert_eq!(q.0, [None, Some(ItemId::Painkillers), Some(ItemId::Water), Some(ItemId::Bandage)]);
        assert!(!q.put(3, ItemId::Bandage));
        assert_eq!(q.0[3], None);
    }

    #[test]
    fn only_things_you_use_on_yourself_fit() {
        for id in [ItemId::Bandage, ItemId::Medkit, ItemId::Water, ItemId::CannedStew, ItemId::Adrenaline] {
            assert!(fits(id), "{id:?}");
        }
        for id in [ItemId::Rifle, ItemId::Ammo762, ItemId::Wood, ItemId::EmptyBottle, ItemId::FragGrenade] {
            assert!(!fits(id), "{id:?}");
        }
        assert!(Quick::default().0.into_iter().flatten().all(fits));
    }
}
