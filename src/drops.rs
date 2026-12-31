//! Things put down on the ground: what you drop or have no room for, the pack off your back when
//! you want to fight without it, and everything you had on you when you were killed (all but
//! what's in the pouch). A single thing that has a model lies there as itself; anything else is in a
//! duffel bag, which goes when it's empty. All of it is in the save.

use crate::{
    Interact, Interactable, Notify, UiMode,
    audio::{Sfx, SfxKind},
    guns::GunKit,
    items::{Category, Grid, Inventory, Item, ItemId, LootBox},
    physics::Colliders,
    player::Player,
    settings::{Action, Binds},
    terrain::Terrain,
    weapons::HandKind,
};
use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, mesh::VertexAttributeValues, gltf::{Gltf, GltfAssetLabel, GltfMesh}, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f32::consts::{FRAC_PI_2, PI, TAU}};

/// Things lying about.
#[derive(Component)]
pub struct Dropped;

/// Something left out in a building: on a desk or a workbench (`mason::Builder::loose`). It's
/// remembered with the building's cupboards, not with what you've dropped.
#[derive(Component)]
pub struct Loose;

/// A bag with what you had on you when you were killed.
#[derive(Component)]
pub struct Yours;

/// Out of a save: it knows how high it lay, and the floor it lay on may not be there yet.
#[derive(Component)]
struct Lain;

/// A backpack put down with everything still in it: the pack itself.
#[derive(Component)]
pub struct Pack(Item);

impl Pack {
    pub fn item(&self) -> &Item {
        &self.0
    }
}

/// What can be seen of it, for telling when that changes.
#[derive(Component)]
struct Shown(Look);

#[derive(Clone, PartialEq, Debug)]
enum Look {
    Duffel,
    /// A pack, a vest or a helmet: as it's worn.
    Worn(ItemId),
    Gun(ItemId, Vec<ItemId>),
    /// Something small out of the first aid and food models, by name.
    Aid(&'static str),
    /// Or one of the things that stand about in towns.
    Prop(&'static str),
}

/// The bags as they stand on the ground (tools/build_dropped.py), and first aid and food.
pub const BAGS: &str = "items/ground.glb";
const AID: &str = "items/aid.glb";
/// The rest of the food, field glasses and tripwires (tools/build_snacks.py).
const SNACKS: &str = "items/snacks.glb";
/// What people left in cupboards and garages, called what its picture's called
/// (tools/build_snacks.py), standing as it would be put down.
pub const FINDS: &str = "items/finds.glb";
/// What a hideout's built with (makings.rs).
const MAKINGS: &str = "items/makings.glb";

#[derive(Resource)]
struct Lying([Handle<Gltf>; 5]);

/// How a small thing lies: what it's called in the file, whether it's on its side (about x, or about
/// z) or stands, and how high its middle is then.
fn small(id: ItemId) -> Option<(&'static str, Vec3, f32)> {
    use ItemId::*;
    let (up, about_x, about_z) = (Vec3::ZERO, Vec3::X, Vec3::Z);
    Some(match id {
        Bandage | ClottingGauze => ("Roll", up, 0.024),
        Medkit | SurgicalKit => ("Medkit", about_x, 0.018),
        Tourniquet => ("Tourniquet", about_z, 0.014),
        Splint => ("Splint", about_z, 0.039),
        Painkillers => ("Pills", up, 0.033),
        SalineDrip => ("Saline", about_x, 0.029),
        Adrenaline | CourserPen | OxPen | ClotPen | HawkPen | MendPen => ("Pen", about_z, 0.015),
        Water => ("Water", up, 0.095),
        PineTea => ("Tea", up, 0.095),
        CannedStew => ("Can", up, 0.054),
        Crackers => ("Crackers", about_x, 0.023),
        Chocolate => ("Chocolate", about_x, 0.006),
        Jerky => ("Jerky", about_x, 0.010),
        Peaches => ("Peaches", up, 0.054),
        MilkTin => ("Milk", up, 0.041),
        Honey => ("Honey", up, 0.052),
        Lemonade => ("Lemonade", up, 0.059),
        Potatoes => ("Potato", about_z, 0.032),
        Cabbage => ("Cabbage", up, 0.050),
        Beetroot => ("Beet", about_x, 0.057),
        FieldGlasses => ("Glasses", about_x, 0.032),
        TripMine => ("Mine", about_x, 0.073),
        Spanner => ("Spanner", about_x, 0.012),
        Hammer => ("Hammer", about_x, 0.017),
        Sardines => ("sardines", up, 0.013),
        TomatoSoup => ("souptin", up, 0.054),
        OatBar => ("oatbar", about_x, 0.008),
        AppleJuice => ("juicecarton", up, 0.083),
        BrownAle => ("beer", up, 0.115),
        Gherkins => ("gherkins", up, 0.063),
        RationPack => ("rationpack", about_x, 0.022),
        EnergyDrink => ("energydrink", up, 0.063),
        _ => return crate::icons::file(id).filter(|_| in_finds(id)).map(|f| (f, up, 0.0)),
    })
}

/// Everything from the first of them on is in there, but for what goes on or in a gun (kit.rs).
fn in_finds(id: ItemId) -> bool {
    id as usize >= ItemId::Bolts as usize && crate::kit::trusted(id).is_none()
}

/// Whether it lies there as itself.
pub fn has_shape(id: ItemId) -> bool {
    small(id).is_some()
}

pub struct DropsPlugin;

impl Plugin for DropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |mut commands: Commands, server: Res<AssetServer>| commands.insert_resource(Lying([server.load(BAGS), server.load(AID), server.load(SNACKS), server.load(FINDS), server.load(MAKINGS)])));
        app.add_systems(Update, (put_down, pick_up, settle, come_down, surface, left_out, show, name, clear_empty).chain());
        app.add_systems(Update, by_hand.after(crate::player::focus).before(crate::player::interact));
    }
}

/// Everything that's to go in one, in as few rows as it takes. (Nothing's ever left out.)
pub fn hold_all(items: Vec<Item>) -> Grid {
    let cells: usize = items.iter().map(|i| i.size()).map(|(w, h)| w as usize * h as usize).sum();
    let mut rows = (cells as f32 * 1.35 / 8.0).ceil().clamp(4.0, 60.0) as u8;
    loop {
        let mut g = Grid::new(8, rows);
        if rows > 200 || items.iter().all(|i| g.insert(i.clone()).is_none()) {
            return g;
        }
        rows += 2;
    }
}

fn bag(name: &str, at: Vec3, grid: Grid) -> impl Bundle {
    (Name::new(name.to_string()), Dropped, Transform::from_translation(at), Visibility::default(), LootBox { name: name.into(), grid, hidden: Vec::new(), search_t: 0.0 }, Interactable { kind: Interact::Loot, label: name.into(), radius: 0.6 })
}

/// Something lying there that the raids' server knows about (raid.rs).
pub fn lying(name: &str, at: Vec3, grid: Grid) -> impl Bundle {
    (bag(name, at, grid), Lain)
}

pub const LOOSE: &str = "Dropped items";
const GEAR: &str = "Your gear";
const PACK: &str = "Your pack";

pub fn drop_at(commands: &mut Commands, at: Vec3, items: Vec<Item>) {
    if !items.is_empty() {
        commands.spawn(bag(LOOSE, at, hold_all(items)));
    }
}

/// Everything out of your pockets, off your back and out of your hands.
pub fn empty_out(inv: &mut Inventory) -> Vec<Item> {
    let mut all: Vec<Item> = inv.slots.iter_mut().filter_map(Option::take).collect();
    for (worn, grid) in [inv.rig.take(), inv.backpack.take()].into_iter().flatten() {
        all.push(worn);
        all.extend(grid.items.into_iter().map(|p| p.item));
    }
    all.extend(std::mem::take(&mut inv.pockets.items).into_iter().map(|p| p.item));
    inv.hands = None;
    inv.dirty = true;
    // The biggest first, or they don't all fit.
    all.sort_by_key(|i| std::cmp::Reverse(i.size().0 as u16 * i.size().1 as u16));
    all
}

/// You were killed at `at`: what you had stays there until you come back for it, however many
/// times that takes, and only the pouch comes with you. Each bag is on your map (minimap.rs).
pub fn fall(commands: &mut Commands, inv: &mut Inventory, at: Vec3) {
    let all = empty_out(inv);
    if !all.is_empty() {
        commands.spawn((bag(GEAR, at, hold_all(all)), Yours));
    }
}

/// Somebody's been out for it: down in front of you, and still yours.
pub fn brought(at: Vec3, grid: Grid) -> impl Bundle {
    (bag(GEAR, at, grid), Yours)
}

/// How soon the second press has to come, in seconds.
const AGAIN: f32 = 0.45;

/// The key that slips your pack off your shoulders, pressed twice.
fn put_down(
    (keys, binds, mode): (Res<ButtonInput<KeyCode>>, Res<Binds>, Res<UiMode>),
    driving: Res<crate::drive::Driving>,
    mut inv: ResMut<Inventory>,
    player: Query<&Transform, With<Player>>,
    mut notify: MessageWriter<Notify>,
    mut commands: Commands,
    (time, mut last): (Res<Time<Real>>, Local<f32>),
) {
    if *mode != UiMode::Play || driving.truck.is_some() || !binds.just_pressed(&keys, Action::DropPack) {
        return;
    }
    // (Twice, so that it's never by mistake.)
    let now = time.elapsed_secs();
    if now - std::mem::replace(&mut *last, now) > AGAIN {
        return;
    }
    *last = f32::MIN;
    let Ok(at) = player.single() else { return };
    let Some((pack, grid)) = inv.backpack.take() else {
        notify.write(Notify("You've no pack on".into()));
        return;
    };
    inv.dirty = true;
    notify.write(Notify(format!("You drop your {}", pack.id.def().name.to_lowercase())));
    commands.spawn((bag(PACK, at.translation, grid), Pack(pack)));
}

/// F on a pack that's lying there puts it on; F on a single thing takes it.
fn pick_up(
    mut uses: MessageReader<crate::drive::Use>,
    mut bags: Query<(&mut LootBox, Option<&Pack>, &Transform), Or<(With<Dropped>, With<Loose>)>>,
    mut inv: ResMut<Inventory>,
    (mut looting, mut mode): (ResMut<crate::Looting>, ResMut<UiMode>),
    (mut sfx, mut notify): (MessageWriter<Sfx>, MessageWriter<Notify>),
    mut commands: Commands,
) {
    for crate::drive::Use(e, kind) in uses.read().copied() {
        let Ok((mut b, pack, at)) = bags.get_mut(e) else { continue };
        match (kind, pack) {
            (Interact::Wear, Some(p)) => {
                let on = std::mem::take(&mut b.grid.items);
                // The one you've got on goes down in its place.
                if let Some((was, grid)) = inv.backpack.replace((p.0.clone(), Grid { items: on, ..b.grid.clone() })) {
                    commands.spawn((bag(PACK, at.translation, grid), Pack(was)));
                }
                inv.dirty = true;
                commands.entity(e).despawn();
                sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
            }
            (Interact::Take, _) => {
                let Some(it) = b.grid.items.pop().map(|p| p.item) else { continue };
                let (id, n) = (it.id, it.count as u32);
                match inv.add(it) {
                    None => {
                        sfx.write(Sfx { kind: SfxKind::ItemPick, at: None });
                        notify.write(Notify(format!("Picked up {}", id.counted(n))));
                    }
                    Some(rest) => {
                        // No room: your bags open beside it, to make some.
                        b.grid.insert(rest);
                        notify.write(Notify("No room for it".into()));
                        looting.0 = Some(e);
                        *mode = UiMode::Inventory;
                    }
                }
            }
            _ => {}
        }
    }
}

/// A road is drawn this much higher than the ground it's on, metres: enough to bury a compass.
const ROAD: f32 = 0.02;

/// New ones land a step in front of you, not under your boots, and lie on whatever's there.
fn settle(mut commands: Commands, terrain: Res<Terrain>, colliders: Res<Colliders>, player: Query<(&Transform, &Player), Without<Dropped>>, others: Query<&Transform, (With<Dropped>, With<Shown>)>, mut new: Query<(Entity, &mut Transform, Has<Yours>, Has<Lain>, Has<Pack>), (Added<Dropped>, Without<Shown>)>) {
    for (e, mut t, yours, lain, pack) in &mut new {
        let mut hand = None;
        let mut p = t.translation;
        if let Ok((me, pl)) = player.single()
            && !yours
            && !lain
            && me.translation.xz().distance(p.xz()) < 0.4
        {
            let ahead = Quat::from_rotation_y(pl.yaw) * Vec3::NEG_Z;
            let chest = me.translation + Vec3::Y * 0.7;
            // (A pack slides off your shoulder instead, out to the side.)
            let off = if pack { ahead.cross(Vec3::Y) * 0.36 - Vec3::Y * 0.15 } else { Vec3::ZERO };
            hand = Some(me.translation + Vec3::Y * (pl.eye() - 0.55).max(0.25) + ahead * 0.22 + off);
            let room = colliders.raycast(chest, ahead, 1.2).map_or(1.2, |h| h.dist);
            p = me.translation + ahead * (room - 0.35).clamp(0.0, 0.8);
            // Beside what's there already, not in it.
            for i in 1..9 {
                if others.iter().all(|o| o.translation.distance(p) > 0.38) {
                    break;
                }
                let round = Quat::from_rotation_y(pl.yaw + i as f32 * TAU * 0.382) * Vec3::NEG_Z * (0.3 + 0.05 * i as f32);
                if colliders.raycast(chest, round, 0.6).is_none() {
                    p = me.translation + ahead * (room - 0.35).clamp(0.0, 0.8) + round;
                }
            }
        }
        let ground = terrain.height(p.x, p.z);
        let floor = colliders.floor_under(p + Vec3::Y * 0.5, 0.15, 0.6).filter(|f| *f > ground);
        let kept = (lain && p.y > ground + ROAD + 0.005).then_some(p.y);
        p.y = floor.or(kept).unwrap_or(ground + ROAD);
        let lie = if floor.or(kept).is_some() { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Y, terrain.normal(p.x, p.z)) };
        let to = Transform::from_translation(p).with_rotation(lie * Quat::from_rotation_y((p.x * 12.9 + p.z * 78.2).sin() * 3.0));
        *t = to;
        if let Some(from) = hand.filter(|h| h.y > p.y + 0.1) {
            let f = Falling { from, to, t: 0.0 };
            *t = f.now().0;
            commands.entity(e).insert(f);
        }
    }
}

/// Let go of, and on its way down to where it'll lie.
#[derive(Component, Clone, Copy)]
struct Falling {
    from: Vec3,
    to: Transform,
    t: f32,
}

impl Falling {
    /// Seconds to the ground.
    fn secs(&self) -> f32 {
        (2.0 * (self.from.y - self.to.translation.y).max(0.0) / 9.81).sqrt()
    }

    /// Where it is, and whether it has come to rest. It turns over a little on the way, hits, and hops once.
    fn now(&self) -> (Transform, bool) {
        let down = self.secs().max(0.05);
        let u = self.t / down;
        let hop = 0.13;
        let to = self.to.translation;
        if u < 1.0 {
            let at = self.from.lerp(to, u).with_y(self.from.y + (to.y - self.from.y) * u * u);
            let turn = Quat::from_rotation_x(-0.75 * (1.0 - u)) * Quat::from_rotation_y(0.9 * (1.0 - u));
            return (Transform { translation: at, rotation: turn * self.to.rotation, ..self.to }, false);
        }
        let v = ((self.t - down) / hop).min(1.0);
        let up = 0.028 * 4.0 * v * (1.0 - v);
        let rock = Quat::from_rotation_z(0.07 * (v * PI).sin() * (1.0 - v));
        (Transform { translation: to + Vec3::Y * up, rotation: rock * self.to.rotation, ..self.to }, v >= 1.0)
    }
}

fn come_down(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Falling, &mut Transform, Has<Pack>)>, mut sfx: MessageWriter<Sfx>) {
    for (e, mut f, mut t, pack) in &mut q {
        let was = f.t < f.secs();
        f.t += time.delta_secs();
        let (at, done) = f.now();
        *t = at;
        if pack && was && f.t >= f.secs() {
            sfx.write(Sfx { kind: SfxKind::Thud, at: Some(at.translation) });
        }
        if done {
            commands.entity(e).remove::<Falling>();
        }
    }
}

/// Nothing stays lost under a floor or in the ground: once there's a floor over it, it's on top.
fn surface(time: Res<Time>, mut wait: Local<f32>, terrain: Res<Terrain>, colliders: Res<Colliders>, player: Query<&Transform, (With<Player>, Without<Dropped>)>, mut bags: Query<&mut Transform, (With<Dropped>, Without<Falling>)>) {
    *wait -= time.delta_secs();
    let Ok(me) = player.single() else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = 0.7;
    for mut t in &mut bags {
        let p = t.translation;
        if p.xz().distance(me.translation.xz()) > 60.0 {
            continue;
        }
        let ground = terrain.height(p.x, p.z);
        let up = colliders.out_from_under(p.with_y(p.y.max(ground)));
        if let Some(y) = up.or((p.y < ground - 0.05).then_some(ground)) {
            t.translation.y = y;
            if up.is_some() {
                t.rotation = Quat::from_rotation_y((p.x * 12.9 + p.z * 78.2).sin() * 3.0);
            }
        }
    }
}

fn look(b: &LootBox, pack: Option<&Pack>) -> Look {
    if let Some(p) = pack {
        return Look::Worn(p.0.id);
    }
    match &b.grid.items[..] {
        [one] => match one.item.id {
            id if id == ItemId::Rifle || crate::arsenal::model(HandKind::from_item(id)).is_some() => Look::Gun(id, one.item.mods.clone()),
            id if crate::icons::model(id).is_some() => Look::Worn(id),
            ItemId::FuelCan => Look::Prop("jerrycan"),
            id => match (small(id), id.def().cat) {
                (Some((name, ..)), _) => Look::Aid(name),
                (_, Category::Ammo | Category::Magazine | Category::Part | Category::Valuable) => Look::Prop("box"),
                _ => Look::Duffel,
            },
        },
        _ => Look::Duffel,
    }
}

/// The meshes of one named thing in a file, with what they're made of.
fn named(file: &str, name: &str, g: &Gltf, meshes: &Assets<GltfMesh>, server: &AssetServer) -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
    let Some(m) = g.named_meshes.get(name).and_then(|m| meshes.get(m)) else { return Vec::new() };
    m.primitives.iter().filter_map(|p| Some((p.mesh.clone(), server.load(format!("{file}#{}/std", p.material.as_ref()?.path()?.label()?))))).collect()
}

/// Keeps what's left out in step with what's there: a friend may have had it, or it's been a while
/// and there's something new.
fn left_out(time: Res<Time>, mut wait: Local<f32>, mut all: Query<(Entity, Ref<LootBox>, Option<&Shown>, &mut Visibility), With<Loose>>, mut commands: Commands) {
    *wait -= time.delta_secs();
    let all_of_them = *wait <= 0.0;
    if all_of_them {
        *wait = 0.6;
    }
    for (e, b, shown, mut vis) in &mut all {
        if !all_of_them && !b.is_changed() {
            continue;
        }
        let want = if b.grid.items.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
        vis.set_if_neq(want);
        if want != Visibility::Hidden && shown.is_some_and(|s| s.0 != look(&b, None)) {
            commands.entity(e).remove::<Shown>();
        }
    }
}

/// A thing on a desk is nearer to hand than the desk is: looked at, it's the thing you take, and
/// not the drawers underneath that you go through.
fn by_hand(mode: Res<UiMode>, mut focus: ResMut<crate::player::Focus>, colliders: Res<Colliders>, driving: Option<Res<crate::drive::Driving>>, cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, things: Query<(Entity, &GlobalTransform, &Interactable, &Visibility), With<Loose>>) {
    let (UiMode::Play, true, Ok(cam)) = (*mode, crate::drive::on_foot(driving), cam.single()) else { return };
    let (from, ahead) = (cam.translation(), cam.forward().as_vec3());
    let near = things
        .iter()
        .filter(|t| t.3 != Visibility::Hidden)
        .filter_map(|(e, at, it, _)| {
            let c = at.translation() + Vec3::Y * 0.05;
            let t = (c - from).dot(ahead);
            let off = (c - from - ahead * t).length();
            (t > 0.0 && c.distance(from) < 2.4 && off < 0.13).then_some((off, e, it, c))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, e, it, c)) = near
        && colliders.within_reach(from, c, 0.2, e)
    {
        focus.target = Some((e, it.kind, it.label.clone()));
        focus.at = Some(c);
    }
}

/// A pack with nobody in it: its straps, which go round a chest in the file, hang against its back.
/// (In the chest's space: centimetres, up along +X, out in front along +Y.)
fn straps_down(pack: &Mesh) -> Mesh {
    /// Where the bag stops and the straps start, how flat they fall, and how far their loops sag.
    const BACK: f32 = -11.0;
    const FLAT: f32 = 0.17;
    const SAG: f32 = 9.0;
    let mut m = pack.clone();
    let Some(VertexAttributeValues::Float32x3(at)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { return m };
    let low = at.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let strap: Vec<bool> = at.iter().map(|p| p[1] > BACK).collect();
    for p in at.iter_mut().filter(|p| p[1] > BACK) {
        let out = p[1] - BACK;
        p[0] = (p[0] - SAG * (out / 30.0).min(1.0)).max(low);
        p[1] = BACK + out * FLAT;
    }
    if let Some(VertexAttributeValues::Float32x3(n)) = m.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        for (n, _) in n.iter_mut().zip(strap).filter(|s| s.1) {
            *n = Vec3::new(n[0], n[1] / FLAT, n[2]).normalize_or(Vec3::Y).to_array();
        }
    }
    m
}

/// The thing itself, or a duffel bag.
fn show(
    mut commands: Commands,
    (lying, scavs, props, server): (Res<Lying>, Option<Res<crate::ai::ScavAssets>>, Option<Res<crate::street::Masonry>>, Res<AssetServer>),
    (gltfs, meshes, mut shapes): (Res<Assets<Gltf>>, Res<Assets<GltfMesh>>, ResMut<Assets<Mesh>>),
    mut limp: Local<HashMap<AssetId<Mesh>, Handle<Mesh>>>,
    bags: Query<(Entity, &LootBox, Option<&Pack>, Option<&Shown>, Has<Loose>), (Or<(With<Dropped>, With<Loose>)>, Or<(Changed<LootBox>, Without<Shown>)>)>,
) {
    if bags.is_empty() {
        return;
    }
    let (Some(ground), Some(aid), Some(snacks), Some(finds), Some(makings)) = (gltfs.get(&lying.0[0]), gltfs.get(&lying.0[1]), gltfs.get(&lying.0[2]), gltfs.get(&lying.0[3]), gltfs.get(&lying.0[4])) else { return };
    for (e, b, pack, shown, loose) in &bags {
        if loose && b.grid.items.is_empty() {
            continue;
        }
        let want = look(b, pack);
        if shown.is_some_and(|s| s.0 == want) || (shown.is_some() && b.grid.items.is_empty()) {
            continue;
        }
        let duffel = || (named(BAGS, "Duffel", ground, &meshes, &server), Transform::default());
        // On its side, as deep as half a receiver.
        if let Look::Gun(gun, mods) = &want {
            let (path, within) = match crate::arsenal::model(HandKind::from_item(*gun)) {
                Some(m) => (m.path, Transform::default()),
                None => (crate::guns::AK_KIT, Transform::from_translation(crate::guns::AK_GRIP_OFFSET)),
            };
            commands.entity(e).despawn_children().insert(Shown(want.clone())).with_children(|c| {
                c.spawn((Transform::from_xyz(0.0, 0.03, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)), Visibility::default())).with_children(|g| {
                    g.spawn((GunKit::new(*gun, mods), WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))), within));
                });
            });
            continue;
        }
        let (parts, lies) = match &want {
            Look::Worn(ItemId::DuffelBag) => duffel(),
            Look::Worn(id) => {
                let whole = match id {
                    ItemId::RaidPack => Some("RaidPack"),
                    ItemId::FieldRucksack => Some("FieldRucksack"),
                    _ => None,
                };
                if let Some(name) = whole {
                    (named(BAGS, name, ground, &meshes, &server), Transform::default())
                } else {
                    // One that's worn is in the chest's or head's space: centimetres, up along +X, out
                    // in front along +Y. Packs and helmets stand, a vest lies on its back with nobody in it.
                    let Some(g) = scavs.as_ref().and_then(|s| s.worn(&gltfs)) else { continue };
                    let stands = Quat::from_mat3(&Mat3::from_cols(Vec3::Y, Vec3::NEG_Z, Vec3::NEG_X));
                    let flat = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::Y, Vec3::X));
                    let (y, rotation) = match id {
                        ItemId::HikingPack => (0.392, stands),
                        ItemId::AssaultPack => (0.35, stands),
                        ItemId::SteelHelmet => (-0.115, stands),
                        ItemId::CompositeHelmet => (-0.073, stands),
                        ItemId::AssaultHelmet => (-0.02, stands),
                        ItemId::PlateCarrier => (0.194, flat),
                        ItemId::ArmorCarrier => (0.245, flat),
                        _ => match crate::gear::lies(*id) {
                            Some((low, false)) => (low, stands),
                            Some((back, true)) => (back, flat),
                            None => (0.273, flat),
                        },
                    };
                    let slump = if rotation == flat { 0.55 } else { 1.0 };
                    let mut parts = crate::ai::worn_parts(*id, g, &meshes, &server);
                    if id.def().cat == Category::Backpack {
                        for (mesh, _) in &mut parts {
                            if !limp.contains_key(&mesh.id()) {
                                let Some(m) = shapes.get(&*mesh).map(straps_down) else { continue };
                                limp.insert(mesh.id(), shapes.add(m));
                            }
                            *mesh = limp[&mesh.id()].clone();
                        }
                    }
                    (parts, Transform { translation: Vec3::Y * y * slump, rotation, scale: Vec3::new(0.01, 0.01 * slump, 0.01) })
                }
            }
            Look::Aid(name) => {
                let Some((_, about, lift)) = b.grid.items.first().and_then(|p| small(p.item.id)) else { continue };
                let turn = if about == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_axis_angle(about, FRAC_PI_2) };
                let (file, g) = [(SNACKS, snacks), (FINDS, finds), (MAKINGS, makings)].into_iter().find(|f| f.1.named_nodes.contains_key(*name)).unwrap_or((AID, aid));
                (named(file, name, g, &meshes, &server), Transform::from_xyz(0.0, lift, 0.0).with_rotation(turn))
            }
            Look::Prop(name) => {
                let Some(p) = props.as_ref().and_then(|p| p.0.props.get(name)) else { continue };
                // (A box for something small is a small box.)
                let scale = if *name == "box" { 0.24 / p.size.max_element() } else { 1.0 };
                (vec![(p.close.clone(), p.mat.clone())], Transform::from_scale(Vec3::splat(scale)))
            }
            _ => duffel(),
        };
        let (parts, lies) = if parts.is_empty() { duffel() } else { (parts, lies) };
        commands.entity(e).despawn_children().insert(Shown(want)).with_children(|c| {
            for (mesh, mat) in parts {
                let mut p = c.spawn((Mesh3d(mesh), MeshMaterial3d(mat), lies));
                if loose {
                    // (There's one in every other room, and they're small.)
                    p.insert((VisibilityRange { start_margin: 0.0..0.0, end_margin: 28.0..28.0, use_aabb: false }, NotShadowCaster));
                }
            }
        });
    }
}

/// What it says when you look at it.
fn name(mut bags: Query<(&LootBox, Option<&Pack>, Has<Yours>, &mut Interactable), (Or<(With<Dropped>, With<Loose>)>, Or<(Changed<LootBox>, Without<Shown>)>)>) {
    for (b, pack, yours, mut it) in &mut bags {
        (it.kind, it.label) = match (pack, &b.grid.items[..]) {
            (Some(p), _) => (Interact::Wear, format!("Put your {} back on", p.0.id.def().name.to_lowercase())),
            (_, [one]) if !yours => (Interact::Take, format!("Pick up {}", one.item.id.counted(one.item.count as u32))),
            (_, all) if yours => (Interact::Loot, format!("Get your gear back ({})", all.len())),
            // (What's in it isn't known until it's opened, on a raid.)
            (_, _) if b.name != LOOSE => (Interact::Loot, format!("Search {}", b.name.replacen("The ", "the ", 1).replacen("Body", "body", 1).replacen("Scav", "scav", 1))),
            (_, []) => (Interact::Loot, "Search dropped items".into()),
            (_, all) => (Interact::Loot, format!("Pick up dropped items ({})", all.len())),
        };
    }
}

fn clear_empty(mut commands: Commands, looting: Res<crate::Looting>, bags: Query<(), (With<Dropped>, Changed<LootBox>)>, all: Query<(Entity, &LootBox), (With<Dropped>, Without<Pack>, Without<crate::raid::RaidBag>)>) {
    // (Not from under your hands.)
    if bags.is_empty() && !looting.is_changed() {
        return;
    }
    for (e, b) in &all {
        if b.grid.items.is_empty() && looting.0 != Some(e) {
            commands.entity(e).despawn();
        }
    }
}

/// One of them in the save file.
#[derive(Serialize, Deserialize, Clone)]
pub struct BagSave {
    pub at: Vec3,
    grid: Grid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pack: Option<Item>,
    #[serde(default)]
    yours: bool,
}

impl BagSave {
    /// Put it back where it was.
    pub fn lay(self, commands: &mut Commands) -> Entity {
        let name = if self.yours { GEAR } else if self.pack.is_some() { PACK } else { LOOSE };
        let mut e = commands.spawn((bag(name, self.at, self.grid), Lain));
        if self.yours {
            e.insert(Yours);
        }
        if let Some(p) = self.pack {
            e.insert(Pack(p));
        }
        e.id()
    }

    /// A friend's put it down: nobody's own things but theirs.
    pub fn theirs(self) -> Self {
        Self { grid: self.grid.again(), pack: self.pack.map(Item::again), yours: false, ..self }
    }

    pub fn into_grid(self) -> Grid {
        self.grid
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.grid.items.iter().map(|p| &p.item).chain(&self.pack)
    }
}

/// Everything lying about, for save.rs.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Bags<'w, 's> {
    all: Query<'w, 's, (Entity, &'static Transform, &'static LootBox, Option<&'static Pack>, Has<Yours>), (With<Dropped>, Without<Player>, Without<crate::drive::Truck>, Without<crate::mason::Stocked>)>,
}

impl Bags<'_, '_> {
    pub fn save(&self) -> Vec<BagSave> {
        self.each().map(|b| b.1).collect()
    }

    /// What's lying about now was in the other game.
    pub fn load(&self, saved: Vec<BagSave>, commands: &mut Commands) {
        for (e, ..) in &self.all {
            commands.entity(e).despawn();
        }
        for s in saved {
            s.lay(commands);
        }
    }

    /// Each of them that has anything in it, and which it is.
    pub fn each(&self) -> impl Iterator<Item = (Entity, BagSave)> + '_ {
        self.all.iter().map(|(e, t, b, p, yours)| (e, BagSave { at: t.translation, grid: b.grid.clone(), pack: p.map(|p| p.0.clone()), yours })).filter(|(_, b)| b.pack.is_some() || !b.grid.items.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_you_drop_falls_and_comes_to_rest() {
        let to = Transform::from_xyz(3.0, 0.4, -2.0).with_rotation(Quat::from_rotation_y(1.1));
        let at = |t: f32| Falling { from: Vec3::new(2.6, 1.5, -1.5), to, t }.now();
        assert!(at(0.0).0.translation.distance(Vec3::new(2.6, 1.5, -1.5)) < 1e-4);
        let (end, done) = at(1.0);
        assert!(done && end.translation.distance(to.translation) < 1e-4 && end.rotation.angle_between(to.rotation) < 1e-2);
        for k in 0..240 {
            let (a, b) = (at(k as f32 / 240.0).0, at((k + 1) as f32 / 240.0).0);
            assert!(a.translation.y > 0.399 && a.translation.distance(b.translation) < 0.03 && a.rotation.angle_between(b.rotation) < 0.05);
        }
    }

    #[test]
    fn you_keep_the_pouch_and_nothing_else() {
        let mut inv = crate::level::kit(24);
        assert!(inv.pouch.insert(Item::new(ItemId::Medkit, 1)).is_none());
        let had: usize = inv.slots.iter().flatten().count();
        let kg = inv.weight();
        let all = empty_out(&mut inv);
        assert!(had > 2 && all.len() > had + 5);
        let left = inv.weight();
        assert!((left - Item::new(ItemId::Medkit, 1).weight()).abs() < 1e-3, "{left} kg left");
        let out: f32 = all.iter().map(|i| i.weight()).sum();
        assert!((out + left - kg).abs() < 0.01);
        // And it all goes in the bag.
        let held: f32 = hold_all(all).items.iter().map(|p| p.item.weight()).sum();
        assert!((held - out).abs() < 0.01, "{held} of {out} kg in the bag");
    }

    /// It once went in a box of four by four, which no rifle fits, and was gone.
    #[test]
    fn every_single_thing_can_be_dropped() {
        for id in crate::icons::every_item() {
            assert_eq!(hold_all(vec![Item::new(id, 1)]).count(id), 1, "{id:?} is lost");
        }
        // As can more than anybody could carry.
        let lots: Vec<Item> = (0..40).map(|_| Item::loaded(ItemId::Slr, 0)).collect();
        assert_eq!(hold_all(lots).count(ItemId::Slr), 40);
    }

    #[test]
    fn a_lone_gun_shows_itself_and_a_pack_does_too() {
        let of = |items: Vec<Item>| LootBox { name: String::new(), grid: hold_all(items), hidden: Vec::new(), search_t: 0.0 };
        let mut gun = Item::loaded(ItemId::Ak74m, 0);
        gun.mods = vec![ItemId::PrismSight];
        assert_eq!(look(&of(vec![gun.clone()]), None), Look::Gun(ItemId::Ak74m, vec![ItemId::PrismSight]));
        assert_eq!(look(&of(vec![gun, Item::new(ItemId::Bandage, 1)]), None), Look::Duffel);
        assert_eq!(look(&of(Vec::new()), Some(&Pack(Item::new(ItemId::HikingPack, 1)))), Look::Worn(ItemId::HikingPack));
    }

    /// Every name asked for is in its file, so nothing's a duffel that shouldn't be.
    #[test]
    fn everything_has_a_shape_on_the_ground() {
        let names = |file: &str| {
            let b = std::fs::read(format!("{}/assets/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
            String::from_utf8_lossy(&b[20..20 + n]).into_owned()
        };
        let (bags, aid, worn) = (names(BAGS), names(AID) + &names(SNACKS) + &names(FINDS) + &names(MAKINGS), format!("{} {}", names("characters/worn.glb"), names("characters/gear.glb")));
        let has = |text: &str, name: &str| assert!(text.contains(&format!("\"name\":\"{name}\"")), "no {name}");
        for name in ["Duffel", "RaidPack", "FieldRucksack"] {
            has(&bags, name);
        }
        for id in crate::icons::every_item() {
            let b = LootBox { name: String::new(), grid: hold_all(vec![Item::new(id, 1)]), hidden: Vec::new(), search_t: 0.0 };
            match look(&b, None) {
                Look::Aid(name) => has(&aid, name),
                Look::Worn(id) => has(&worn, crate::icons::model(id).unwrap()),
                _ => {}
            }
        }
    }

    #[test]
    fn whats_lying_about_is_saved_and_there_once() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = World::new();
        let mut c = w.commands();
        drop_at(&mut c, Vec3::X, vec![Item::loaded(ItemId::Slr, 3)]);
        let mut inv = crate::level::kit(24);
        fall(&mut c, &mut inv, Vec3::Z);
        // Killed again on the way back for it: the first bag's still there, and so is the second.
        fall(&mut c, &mut crate::level::kit(3), Vec3::NEG_Z * 40.0);
        let mut pack = Grid::new(5, 5);
        pack.insert(Item::new(ItemId::Wood, 9));
        c.spawn((bag(PACK, Vec3::Y, pack), Pack(Item::new(ItemId::HikingPack, 1))));
        w.flush();
        let text = w.run_system_once(|b: Bags| ron::to_string(&b.save()).unwrap()).unwrap();
        let count = |t: &str| ron::from_str::<Vec<BagSave>>(t).unwrap().iter().map(|b| (b.items().count(), b.yours, b.pack.is_some())).collect::<Vec<_>>();
        assert_eq!(count(&text).len(), 4);
        assert_eq!(count(&text).iter().filter(|b| b.1).count(), 2, "a bag for each time you were killed");
        // Loading puts back what was saved, in place of what's there.
        let saved: Vec<BagSave> = ron::from_str(&text).unwrap();
        w.run_system_once(move |b: Bags, mut c: Commands| b.load(saved.clone(), &mut c)).unwrap();
        w.flush();
        let again = w.run_system_once(|b: Bags| ron::to_string(&b.save()).unwrap()).unwrap();
        let (mut a, mut b) = (count(&text), count(&again));
        a.sort();
        b.sort();
        assert_eq!(a, b);
    }
}
