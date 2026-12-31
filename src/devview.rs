//! Moves the live game's camera from a script, for checking lighting and materials without
//! restarting. Does nothing unless `HOLDOUT_LOOK=<file>` is set.
//!
//! The file holds one line: `x,z,yaw,pitch,hour` then any of these words, and the view changes
//! whenever the line does. The clock stands still at the given hour.
//! - `clear` (procedural sky), `nossao`, `nossr`, `nofog`, `rtx`
//! - `hud` shows the HUD, `inv` opens the inventory, `bench=<slot label>` the modding screen
//! - `hold=<weapon>`, `mods=<Part+Part>`, `loaded=<rounds>`, `light`, `ads`
//! - `prone`, `crouch`, `lean=<-1..1>`, `wounds` (hurt in several places), `dead`, `glance=<radians>`
//!   (head turned, gun not)
//! - `give=<Item+Item>` puts things in your bags, `calm` keeps scavs away
//! - `parade` stands four scavs in front of you (`parade=3` nearer), `fell` shoots them dead, `trade=<mara|corwin>` (`page=1` swaps, `2` services),
//!   `laid` has those flat on the ground with their guns up, `over=0.9` climbing over something that high,
//!   `boom`, `fog`, `pin` a grenade going off or lying ahead, `freeze=<s>` stops time after that,
//!   `skills` the journal's Skills tab with some practice put in
//! - `map` the M screen (`map=<x>/<z>/<metres to a pixel>` for a part of it), `zoom=<0..2>` the mini map's
//! - `reach=<handle|open|pick|press|key|dip>/<0..1>` your left hand partway through using something
//! - `reload=<0..1>` holds a reload at that point (`dry` for an empty gun, `fast` in a hurry), `clearjam=`,
//!   `check=` and `chamber=` likewise
//! - `carry=<Item+Item>` swaps your pack or your rig for that one, `open=<case>` opens one with a few
//!   things in it, `bedload` fills the bed of the nearest pickup
//! - `wear=<helmet>` puts one on your head; `HOLDOUT_GEARED=1` dresses every scav in armour
//! - `blind=<over|left|right>` holds the gun out blind, `jam=<dud|stovepipe|doublefeed|stuck>` jams it that way
//!   (with `clearjam=` it's being put right), `hot=<0..1>` heats its barrel, and `dazed=<0..1>` as if by a blast
//! - `pinned=<0..1>` as if rounds were passing close
//! - `inspect=<s>` holds the gun as it is that long into looking it over (0 to 4.4)
//! - `draw=<0..1>` that far through bringing up what's in your hands, `swing=<s>` that long into a
//!   blow with an axe or a pickaxe (`bite` if it's hit something)
//! - `aid=bandage@0.5` holds you halfway through using that (any medical item, food or drink, `tripmine`, `fieldglasses` on their
//!   way up, or the `hammer`)
//! - `burst=<s>` fires the gun for that long, a second after the view changes (with `freeze` a little
//!   over a second later, the cases are caught in the air)
//! - `truck=<n>` puts you at the wheel of the nth pickup (yaw and pitch from straight ahead), with
//!   `do=<forward|back|left|right|jump|light>+...` held down (light is a tap); `bytruck=<n>` stands you where x,z,yaw
//!   say, measured from it. Without either, `do=<forward|back|left|right|jump|sprint>+...` walks you off
//! - `fly=<m>` holds you that far off the ground, with nothing in your hands
//! - `own` puts your banner up over the site nearest to you, `ask` starts a talk with whoever's (or
//!   whichever pole is) nearest, `factions` opens that page, `friends=<n>` has that many with you,
//!   and `clash=<side>/<side>` stands three of each across from one another
//! - `bynode=<Tree|Rock|Ore>` stands you an arm's length from the nearest one, and `chop` swings at it
//! - `who=<Sit|Warm|Work|Cook|Guard>` puts the nearest person at the nearest place to do that, and you
//!   in front of them, `round=<radians>` further round
//! - `press=<KeyF>` holds a key down (`Digit4` with a medkit on it)
//! - `live` leaves the game to itself once you're in place, so that a key does all it would, and `stay`
//!   doesn't put you anywhere. `step=<s>` lets no more time than that go by between pictures
//! - `build=<n>` opens the build menu on its nth piece, `up=<m>` starts you that far off the ground.
//!   `HOLDOUT_YARD=x,z` puts one of everything you can build there, and
//!   `HOLDOUT_ROW=x,z` everything for a home and the gym, in a line
//! - `rain=`, `mist=`, `wet=` and `wind=` (0 to 1) hold the weather there.
//! - `train=<bag|bench|bar>` works out on the nearest of those, `pin=<0 to 1>` holding one moment
//! - `settle=<n>` builds you a cabin on the most level ground near there (the log says where) and moves that many friends in, who build round it at once
//!
//! `HOLDOUT_WALLS=<file>` writes down everything solid within 70 m of the view, for the tests.

use crate::{items::{Inventory, Item, ItemId}, player::Player, rtx::RtxState, settings::Settings, sky::{DayClock, ExposureState}, terrain::Terrain, weapons::Hands};
use bevy::prelude::*;


#[derive(Resource)]
struct LookFile(String);

/// `HOLDOUT_SHADERS=<folder>`: use the shaders in there instead of the ones built in, so that changing one
/// doesn't mean building the game again.
fn other_shaders(built_in: Res<bevy::asset::io::embedded::EmbeddedAssetRegistry>) {
    let Some(dir) = std::env::var_os("HOLDOUT_SHADERS") else { return };
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if let (Ok(text), name) = (std::fs::read(f.path()), f.file_name()) {
            let to = std::path::Path::new("holdout/shaders").join(name);
            built_in.insert_asset(f.path(), &to, text);
        }
    }
}

/// And change with them: save one and the game uses it a second later.
fn fresh_shaders(built_in: Res<bevy::asset::io::embedded::EmbeddedAssetRegistry>, server: Res<AssetServer>, time: Res<Time<Real>>, mut look: Local<f32>, mut last: Local<Option<std::time::SystemTime>>) {
    *look -= time.delta_secs();
    let Some(dir) = std::env::var_os("HOLDOUT_SHADERS").filter(|_| *look <= 0.0) else { return };
    *look = 1.0;
    let mut newest = *last;
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Some(at), name) = (f.metadata().ok().and_then(|m| m.modified().ok()), f.file_name()) else { continue };
        if last.is_some_and(|l| at > l)
            && let Ok(text) = std::fs::read(f.path())
        {
            built_in.insert_asset(f.path(), &std::path::Path::new("holdout/shaders").join(&name), text);
            server.reload(format!("embedded://holdout/shaders/{}", name.to_string_lossy()));
            info!("changed {}", name.to_string_lossy());
        }
        newest = newest.max(Some(at));
    }
    *last = newest;
}

static LAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Everybody's to lie down and aim, to look at them.
pub fn laid() -> bool {
    LAID.load(std::sync::atomic::Ordering::Relaxed)
}

/// An item by its name in the code, any case.
fn item(name: &str) -> Option<ItemId> {
    let all = crate::icons::every_item();
    all.into_iter().find(|i| format!("{i:?}").eq_ignore_ascii_case(name))
}

pub struct DevViewPlugin;

impl Plugin for DevViewPlugin {
    fn build(&self, app: &mut App) {
        if let Ok(path) = std::env::var("HOLDOUT_LOOK") {
            app.add_systems(PreStartup, other_shaders).add_systems(Update, fresh_shaders);
            app.insert_resource(LookFile(path)).add_systems(PostUpdate, fly.before(TransformSystems::Propagate).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)).add_systems(Update, look.after(crate::player::camera_motion).before(crate::weapons::aim_and_fire)).add_systems(Update, (sides, weather, train, settle, bedload, boxes, who)).add_systems(PreUpdate, (truck, chop, press).chain().after(bevy::input::InputSystems));
        }
    }
}

/// `settle=<n>`: a cabin of yours on level ground near the view, and that many friends come to live there, who
/// get through the work as fast as it can be shown. `settle=<n>/<s>` stops them after
/// that long.
#[allow(clippy::too_many_arguments)]
fn settle(
    mut commands: Commands,
    file: Res<LookFile>,
    (a, world, terrain): (Option<Res<crate::building::BuildAssets>>, Option<Res<crate::world::WorldAssets>>, Option<Res<Terrain>>),
    (mut colliders, mut grid, mut ties): (ResMut<crate::physics::Colliders>, ResMut<crate::building::BaseGrid>, ResMut<crate::factions::Ties>),
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut said: Local<f32>,
    scavs: Query<(&crate::ai::Scav, &Transform)>,
    place: crate::menu::Place,
) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let Some(want) = line.split_whitespace().find_map(|w| w.strip_prefix("settle=")) else { return };
    let (Some(a), Some(world), Some(terrain)) = (a, world, terrain) else { return };
    let (n, long) = want.split_once('/').unwrap_or((want, "100000"));
    let (Ok(n), Ok(long)) = (n.parse::<usize>(), long.parse::<f32>()) else { return };
    let began = *since.get_or_insert_with(|| {
        let at: Vec<f32> = line.split([',', ' ']).map_while(|v| v.parse().ok()).collect();
        let cell = |v: f32| (v / crate::building::CELL).floor() as i32;
        let at = crate::settle::level(Vec2::new(at[0], at[1]), &terrain, &colliders);
        info!("settling at {at}");
        for plan in crate::settle::house((cell(at.x), cell(at.y), 0), &terrain) {
            crate::building::spawn_made(&mut commands, &a, &world, &mut colliders, &mut grid, plan, crate::building::Make::Wood, true, None);
        }
        for p in crate::folk::PEOPLE.iter().step_by(3).take(n) {
            ties.folk.insert(p.id.into(), crate::folk::Bond { friend: true, post: Some(crate::settle::HERE.into()), ..default() });
        }
        ties.rev += 1;
        time.elapsed_secs()
    });
    // (After that they're left to do it by hand.)
    ties.camp.rush = time.elapsed_secs() - began < long;
    ties.camp.work = if ties.camp.rush { 900.0 } else { 0.0 };
    *said -= time.delta_secs();
    if *said < 0.0 {
        *said = 1.5;
        let about: Vec<_> = scavs.iter().filter(|(s, _)| s.side == crate::factions::Side::Yours).map(|(s, t)| (t.translation.xz().as_ivec2(), s.mode, s.goal.xz().as_ivec2(), s.post.map(|p| p.act), s.posted, s.taps, s.foe.is_some(), (s.awareness * 100.0) as i32, s.afar.is_some())).collect();
        let to_come = ties.base.map(|b| (place.stands(b.0.xz()), place.missing(b.0.xz())));
        info!("standing room {to_come:?}, {} live here, base {:?}, ring {:?}, about: {about:?}", crate::settle::living_here(&ties), ties.base, ties.camp.ring);
    }
}

/// `rain=0.8`, `mist=0.5`, `wet=1` and `wind=1` hold the weather there.
fn weather(file: Res<LookFile>, mut now: ResMut<crate::weather::Elements>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let val = |k: &str| line.split_whitespace().find_map(|w| w.strip_prefix(k)).and_then(|v| v.parse::<f32>().ok());
    let (rain, wet, mist, wind) = (val("rain="), val("wet="), val("mist="), val("wind="));
    let fixed = [rain, wet, mist, wind].iter().any(Option::is_some).then(|| {
        let r = rain.unwrap_or(0.0);
        [r, wet.unwrap_or(if r > 0.0 { 1.0 } else { 0.35 }), mist.unwrap_or(0.0), wind.unwrap_or(0.4 + 0.4 * r)]
    });
    if now.fixed != fixed {
        now.fixed = fixed;
    }
}

/// `train=<bag|bench|bar>`: working out on the nearest one. `pin=<0 to 1>` holds one moment of it.
fn train(file: Res<LookFile>, pieces: Query<(Entity, &crate::building::Structure)>, me: Query<(&Player, &Transform)>, mut workout: ResMut<crate::gym::Workout>, mut mode: ResMut<crate::UiMode>, mut was: Local<String>) {
    use crate::building::Piece;
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let val = |k: &str| line.split_whitespace().find_map(|w| w.strip_prefix(k));
    let Some(what) = val("train=") else { return };
    let want = match what {
        "bag" => Piece::PunchBag,
        "bench" => Piece::WeightBench,
        _ => Piece::PullUpBar,
    };
    workout.pin = val("pin=").and_then(|p| p.parse().ok());
    if *was != line
        && let Ok((p, t)) = me.single()
        && let Some((e, _)) = pieces.iter().filter(|(_, s)| s.piece == want).min_by(|a, b| a.1.plan.pos.distance(t.translation).total_cmp(&b.1.plan.pos.distance(t.translation)))
    {
        was.clone_from(&line);
        workout.begin(e, want, (t.translation, p.yaw));
    }
    *mode = crate::UiMode::Workout;
}

/// `box=<0 to 2>`: a storage box of each make in a row in front of you, and with `inv` that one
/// open, a full vest in it. `vest` opens the vest too, and `lid` only lifts its lid.
#[allow(clippy::too_many_arguments)]
fn boxes(
    file: Res<LookFile>,
    mut commands: Commands,
    (ba, wa): (Option<Res<crate::building::BuildAssets>>, Option<Res<crate::world::WorldAssets>>),
    (mut colliders, mut grid, terrain): (ResMut<crate::physics::Colliders>, ResMut<crate::building::BaseGrid>, Option<Res<Terrain>>),
    me: Query<(&Player, &Transform)>,
    (mut looting, mut inv): (ResMut<crate::Looting>, ResMut<Inventory>),
    mut made: Local<Vec<(Entity, u32)>>,
) {
    use crate::building::{Make, Piece, Slot};
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let Some(n) = line.split_whitespace().find_map(|w| w.strip_prefix("box=")).and_then(|n| n.parse::<usize>().ok()) else { return };
    let (Ok((p, t)), Some(ba), Some(wa), Some(terrain)) = (me.single(), ba, wa, terrain) else { return };
    if made.is_empty() {
        for (k, make) in [Make::Wood, Make::Stone, Make::Steel].into_iter().enumerate() {
            let at = t.translation + Quat::from_rotation_y(p.yaw) * Vec3::new(k as f32 * 1.3 - 1.3, 0.0, -2.0);
            let mut vest = Item::new(ItemId::ChestRig, 1);
            for id in [ItemId::Bandage, ItemId::Mag545x30, ItemId::Water] {
                vest.inside.as_mut().unwrap().insert(Item::new(id, 1));
            }
            made.push((Entity::PLACEHOLDER, vest.uid));
            let mut g = crate::items::Grid::new(6, 5);
            for it in [vest, Item::new(ItemId::Wood, 30), Item::new(ItemId::MetalParts, 12), Item::new(ItemId::Ammo545, 60), Item::new(ItemId::Medkit, 1)] {
                g.insert(it);
            }
            let s = crate::save::StructureSave { piece: Piece::Storage, pos: at.with_y(terrain.height(at.x, at.z)).to_array(), yaw: p.yaw, depth: 0.0, slot: Slot::Free, hp: Piece::Storage.hp(make), make, fill: 0.0, on: false, storage: Some(g) };
            made[k].0 = s.raise(&mut commands, &ba, &wa, &mut colliders, &mut grid);
        }
    }
    let on = line.split_whitespace().any(|w| w == "inv" || w == "lid");
    looting.0 = on.then(|| made[n.min(2)].0);
    if on && line.split_whitespace().any(|w| w == "vest") && inv.open.is_none() {
        (inv.open, inv.dirty) = (Some(made[n.min(2)].1), true);
    }
}

/// `bedload`: something to sell in the back of the nearest pickup.
fn bedload(file: Res<LookFile>, me: Query<&GlobalTransform, With<Player>>, mut beds: Query<(&GlobalTransform, &mut crate::items::LootBox), With<crate::drive::Bed>>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let Ok(me) = me.single() else { return };
    if !line.split_whitespace().any(|w| w == "bedload") {
        return;
    }
    let Some((_, mut b)) = beds.iter_mut().min_by(|a, b| a.0.translation().distance(me.translation()).total_cmp(&b.0.translation().distance(me.translation()))) else { return };
    if b.grid.items.is_empty() {
        for id in [ItemId::Batteries, ItemId::Mr133, ItemId::CopperWire, ItemId::CannedStew, ItemId::Medkit, ItemId::GoldChain, ItemId::M4] {
            b.grid.insert(Item::new(id, 1));
        }
    }
}

/// `fly=<m>`.
fn fly(file: Res<LookFile>, terrain: Res<Terrain>, mut player: Query<(&mut Player, &mut Transform)>, mut view: Query<&mut Visibility, With<crate::weapons::ViewModel>>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let Some(h) = line.split_whitespace().find_map(|w| w.strip_prefix("fly=")?.parse::<f32>().ok()) else { return };
    let mut at = line.split([',', ' ']).map_while(|v| v.parse::<f32>().ok());
    let (Some(x), Some(z), Ok((mut p, mut t))) = (at.next(), at.next(), player.single_mut()) else { return };
    p.vel = Vec3::ZERO;
    t.translation = Vec3::new(x, terrain.height(x, z) + h, z);
    for mut v in &mut view {
        v.set_if_neq(Visibility::Hidden);
    }
}

/// `truck=`, `bytruck=` and `dropped=`.
#[allow(clippy::too_many_arguments)]
fn truck(
    mut commands: Commands,
    file: Res<LookFile>,
    trucks: Query<(Entity, &crate::drive::Truck, &Children)>,
    things: Query<&crate::Interactable>,
    mut driving: ResMut<crate::drive::Driving>,
    binds: Res<crate::settings::Binds>,
    terrain: Option<Res<Terrain>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut uses: MessageWriter<crate::drive::Use>,
    mut player: Query<(&mut Player, &mut Transform)>,
    mut was: Local<String>,
    mut n: Local<u32>,
) {
    use crate::settings::Action;
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let val = |k: &str| line.split_whitespace().find_map(|w| w.strip_prefix(k)).map(str::to_string);
    let (Ok((mut p, mut tr)), Some(terrain)) = (player.single_mut(), terrain) else { return };
    let v: Vec<f32> = line.split_whitespace().next().unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let &[x, z, yaw, pitch, _] = v.as_slice() else { return };
    // After `look` has had its turn with a new line.
    *n = if *was == line { *n + 1 } else { 0 };
    was.clone_from(&line);
    // `dropped=<id>+<id>`: things lying in a row in front of you, as if you'd put them down.
    if *n == 3 {
        let ids: Vec<_> = val("dropped=").into_iter().flat_map(|d| d.split('+').filter_map(item).collect::<Vec<_>>()).collect();
        for (i, id) in ids.iter().enumerate() {
            let at = tr.translation + Quat::from_rotation_y(yaw) * Vec3::new((i as f32 - (ids.len() as f32 - 1.0) * 0.5) * 0.9, 0.0, -1.9);
            crate::drops::drop_at(&mut commands, at.with_y(terrain.height(at.x, at.z)), vec![Item::new(*id, 1)]);
        }
    }
    let all = crate::drive::doors(&trucks, &things);
    let of = |k: &str| val(k).and_then(|v| v.parse::<usize>().ok()).and_then(|i| all.get(i).copied());
    let live = line.split_whitespace().any(|w| w == "live") && *n > 10;
    if let Some((_, _, m)) = of("bytruck=").filter(|_| !live) {
        if driving.truck.is_some() {
            *driving = default();
        }
        let at = m.at + (Quat::from_rotation_y(m.yaw) * Vec3::new(x, 0.0, z)).xz();
        tr.translation = Vec3::new(at.x, terrain.height(at.x, at.y) + 0.05, at.y);
        (p.yaw, p.pitch) = (m.yaw + yaw, pitch);
    }
    if let Some((e, door, m)) = of("truck=") {
        if *n % 20 == 2 && driving.truck != Some(e) {
            tr.translation = Vec3::new(m.at.x, m.y, m.at.y);
            uses.write(crate::drive::Use(door, crate::Interact::Drive));
        }
        if *n > 1 {
            (p.yaw, p.pitch) = (m.yaw + yaw, pitch);
        }
    }
    if val("bytruck=").is_none() {
        for (name, a) in [("forward", Action::Forward), ("back", Action::Back), ("left", Action::Left), ("right", Action::Right), ("jump", Action::Jump), ("sprint", Action::Sprint), ("light", Action::Light)] {
            let down = val("do=").is_some_and(|d| d.split('+').any(|w| w == name)) && (name != "light" || (8..10).contains(&*n));
            let k = binds.key(a);
            if down && !keys.pressed(k) {
                keys.press(k);
            } else if !down && keys.pressed(k) {
                keys.release(k);
            }
        }
    }
}

/// `press=`.
fn press(file: Res<LookFile>, mut quick: ResMut<crate::quick::Quick>, mut inv: ResMut<Inventory>, mut keys: ResMut<ButtonInput<KeyCode>>, mut down: Local<Option<KeyCode>>, mut was: Local<(String, u32)>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let want = line.split_whitespace().find_map(|w| w.strip_prefix("press="));
    let want = want.and_then(|w| [KeyCode::KeyB, KeyCode::KeyF, KeyCode::KeyR, KeyCode::KeyV, KeyCode::KeyC, KeyCode::KeyX, KeyCode::KeyO, KeyCode::KeyP, KeyCode::KeyN, KeyCode::Tab, KeyCode::Space, KeyCode::Digit4, KeyCode::Digit5].into_iter().find(|k| format!("{k:?}") == w));
    // (Once whatever else the line asks for is done.)
    if line != was.0 {
        *was = (line, 0);
    }
    was.1 += 1;
    let want = want.filter(|_| was.1 > 8);
    if *down != want {
        if let Some(k) = down.take() {
            keys.release(k);
        }
        if let Some(k) = want {
            // (Some magazines to choose from.)
            if let (KeyCode::KeyR, Some(m)) = (k, inv.hand_item().and_then(crate::mags::fitted)) {
                for n in [30, 30, 17, 6] {
                    let _ = inv.add(Item::loaded(m, n.min(crate::mags::holds(m).unwrap_or(1))));
                }
            }
            if k == KeyCode::KeyN {
                inv.slots[crate::items::Slot::Eyes.idx()] = Some(Item::new(crate::items::ItemId::NightGoggles, 1));
            }
            if let Some((n, id)) = [(KeyCode::Digit4, 0, crate::items::ItemId::Medkit), (KeyCode::Digit5, 1, crate::items::ItemId::TripMine), (KeyCode::KeyP, 2, crate::items::ItemId::FieldGlasses)].into_iter().find(|x| x.0 == k).map(|x| (x.1, x.2)) {
                quick.0[n] = (n < 2).then_some(id);
                if inv.count(id) == 0 {
                    let _ = inv.add(Item::new(id, 1));
                }
            }
            keys.press(k);
        }
        *down = want;
    }
}

/// `who=`: somebody passing the time, from close by.
fn who(file: Res<LookFile>, terrain: Option<Res<Terrain>>, mut scavs: Query<(Entity, &mut crate::ai::Scav, &mut Transform), Without<Player>>, mut player: Query<(&mut Player, &mut Transform)>, mut was: Local<(String, Option<Entity>)>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    if line != was.0 {
        *was = (line.clone(), None);
    }
    let val = |w: &str| line.split_whitespace().find_map(|x| x.strip_prefix(w));
    let (Some(act), Ok((mut p, mut me)), Some(terrain)) = (val("who="), player.single_mut(), terrain) else { return };
    let v: Vec<f32> = line.split_whitespace().next().unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let &[x, z, ..] = v.as_slice() else { return };
    let from = Vec2::new(x, z);
    for (_, mut s, _) in &mut scavs {
        (s.awareness, s.last_seen) = (0.0, None);
    }
    if act == "Boss" {
        // A city's own, or one of the guards: `n=` which.
        let n = val("n=").and_then(|n| n.parse().ok()).unwrap_or(0);
        let Some(chief) = scavs.iter().find(|(_, s, _)| s.chief.is_some()).map(|(e, ..)| e) else { return };
        was.1 = std::iter::once(chief).chain(scavs.iter().filter(|(_, s, _)| s.role == crate::ai::Role::Guard(chief)).map(|(e, ..)| e)).nth(n);
    } else if was.1.is_none_or(|e| !scavs.contains(e)) {
        let Some(post) = crate::region::REGION.sites_near(from).flat_map(crate::campworks::posts).filter(|p| format!("{:?}", p.act) == act).min_by(|a, b| a.at.distance(from).total_cmp(&b.at.distance(from))).or_else(|| (act == "Build").then_some(crate::campworks::Post { at: from, yaw: 0.0, act: crate::campworks::Act::Build })) else { return };
        let Some((e, mut s, mut t)) = scavs.iter_mut().filter(|(_, s, _)| !s.dead && s.afar.is_none() && s.perch.is_none()).min_by(|a, b| a.2.translation.xz().distance(from).total_cmp(&b.2.translation.xz().distance(from))) else { return };
        info!("devview: {act} at {} by somebody {:.0} m off", post.at, t.translation.xz().distance(from));
        t.translation = Vec3::new(post.at.x, terrain.height(post.at.x, post.at.y), post.at.y);
        (s.goal, s.home, s.mode, s.idle_t) = (t.translation, t.translation, crate::ai::Mode::Idle, 600.0);
        (s.post, s.posted) = (Some(post), true);
        was.1 = Some(e);
    }
    let Some((_, s, t)) = was.1.and_then(|e| scavs.get(e).ok()) else { return };
    let round = s.yaw + 0.5 + val("round=").and_then(|r| r.parse().ok()).unwrap_or(0.0);
    let at = t.translation.xz() + crate::drive::ahead(round) * 2.3;
    me.translation = Vec3::new(at.x, terrain.height(at.x, at.y).max(t.translation.y - 0.3) + 0.05, at.y);
    (p.yaw, p.pitch) = (round + std::f32::consts::PI, -0.28);
}

/// `bynode=` and `chop`.
fn chop(file: Res<LookFile>, nodes: Query<(&crate::world::ResourceNode, &Transform), Without<Player>>, terrain: Option<Res<Terrain>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut player: Query<(&mut Player, &mut Transform)>, mut was: Local<(String, u32)>, mut there: Local<bool>) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let (Ok((mut p, mut tr)), Some(terrain)) = (player.single_mut(), terrain) else { return };
    let has = |w: &str| line.split_whitespace().any(|x| x == w);
    if line != was.0 {
        (*was, *there) = ((line.clone(), 0), false);
    }
    was.1 += 1;
    let v: Vec<f32> = line.split_whitespace().next().unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    if let (false, Some(kind), &[x, z, yaw, ..]) = (*there || was.1 % 10 != 3, line.split_whitespace().find_map(|w| w.strip_prefix("bynode=")), v.as_slice()) {
        let from = Vec2::new(x, z);
        if let Some((n, t)) = nodes.iter().filter(|(n, _)| format!("{:?}", n.kind) == kind).min_by(|a, b| a.1.translation.xz().distance(from).total_cmp(&b.1.translation.xz().distance(from))) {
            let off = if n.kind == crate::world::NodeKind::Tree { 1.3 } else { 1.0 + 0.9 * t.scale.x };
            *there = true;
            let at = t.translation.xz() - crate::drive::ahead(yaw) * off;
            tr.translation = Vec3::new(at.x, terrain.height(at.x, at.y) + 0.05, at.y);
            (p.yaw, p.pitch) = (yaw, if n.kind == crate::world::NodeKind::Tree { p.pitch } else { -0.5 });
        }
    }
    let down = has("chop") && was.1 > 8;
    if down && !mouse.pressed(MouseButton::Left) {
        mouse.press(MouseButton::Left);
    } else if !down && was.1 < 6 && mouse.pressed(MouseButton::Left) {
        mouse.release(MouseButton::Left);
    }
}

#[allow(clippy::too_many_arguments)]
fn sides(
    mut commands: Commands,
    file: Res<LookFile>,
    (terrain, assets): (Option<Res<Terrain>>, Option<Res<crate::ai::ScavAssets>>),
    mut ties: ResMut<crate::factions::Ties>,
    mut talk: MessageWriter<crate::story::TalkTo>,
    who: Query<(Entity, &crate::Interactable, &GlobalTransform)>,
    player: Query<&Transform, With<Player>>,
    (mut journal, mut mode): (ResMut<crate::journal::Journal>, ResMut<crate::UiMode>),
    mut rng: ResMut<crate::WorldRng>,
    mut was: Local<(String, u32)>,
) {
    use crate::factions::{Held, Side, claims};
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    let (Some(terrain), Some(assets), Ok(me)) = (terrain, assets, player.single()) else { return };
    *was = if was.0 == line { (line.clone(), was.1 + 1) } else { (line.clone(), 0) };
    let has = |w: &str| line.split_whitespace().any(|x| x == w);
    let val = |k: &str| line.split_whitespace().find_map(|w| w.strip_prefix(k));
    if was.1 == 3 {
        if has("own") {
            if let Some(c) = claims().min_by(|a, b| a.frame.at.distance(me.translation.xz()).total_cmp(&b.frame.at.distance(me.translation.xz()))) {
                ties.sites.insert(c.name.into(), Held { by: Side::Yours, guards: 2, since: -5.0, attack: None });
                ties.founded = true;
            }
        }
        if let Some(n) = val("friends=").and_then(|n| n.parse().ok()) {
            for p in crate::folk::PEOPLE.iter().step_by(5).take(n) {
                ties.folk.insert(p.id.into(), crate::folk::Bond { friend: true, along: true, ..default() });
            }
        }
        if let Some((a, b)) = val("clash=").and_then(|c| c.split_once('/')) {
            for (name, off) in [(a, -9.0f32), (b, 9.0)] {
                let Some(side) = Side::ALL.into_iter().chain([Side::Loose, Side::Yours]).find(|s| format!("{s:?}") == name) else { continue };
                for k in 0..3 {
                    let at = me.translation + me.rotation * Vec3::new(off, 0.0, -11.0 - k as f32 * 2.2);
                    let e = crate::ai::spawn_for(&mut commands, &assets, &terrain, at, at, false, crate::ai::Role::Scav, side, None, None, &mut rng.0);
                    commands.entity(e).insert(crate::homes::Walker);
                }
            }
        }
    }
    if was.1 == 4 && has("factions") {
        journal.open_at(crate::journal::Tab::Factions);
        *mode = crate::UiMode::Journal;
    }
    // (They take a moment to turn up.)
    if was.1 > 4 && was.1 % 6 == 0 && has("ask") && *mode == crate::UiMode::Play {
        if let Some((e, ..)) = who.iter().filter(|(_, i, _)| i.kind == crate::Interact::Talk).filter(|a| a.2.translation().distance(me.translation) < 60.0).min_by(|a, b| a.2.translation().distance(me.translation).total_cmp(&b.2.translation().distance(me.translation))) {
            talk.write(crate::story::TalkTo(e));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn look(
    file: Res<LookFile>,
    terrain: Res<Terrain>,
    mut clock: ResMut<DayClock>,
    mut settings: ResMut<Settings>,
    mut rtx: ResMut<RtxState>,
    mut exposure: ResMut<ExposureState>,
    mut player: Query<(&mut Player, &mut Transform)>,
    (mut inv, mut hands, mut body, mut medic): (ResMut<Inventory>, ResMut<Hands>, ResMut<crate::health::Body>, ResMut<crate::health::Medic>),
    (mut mode, mut bench, mut inv_ui): (ResMut<crate::UiMode>, ResMut<crate::bench::Bench>, ResMut<crate::inventory_ui::InvUi>),
    mut scavs: Query<(&mut crate::ai::Scav, &mut Transform), Without<Player>>,
    (mut deal, mut skills, mut journal, mut level, mut news): (ResMut<crate::trade::Deal>, ResMut<crate::skills::Skills>, ResMut<crate::journal::Journal>, ResMut<crate::level::Level>, ResMut<crate::level::News>),
    (mut ui, mut hidden): (Query<(Entity, &mut Visibility), (With<Node>, Without<ChildOf>)>, Local<Vec<(Entity, Visibility)>>),
    (mut last, mut frames): (Local<String>, Local<u32>),
    (mut reach, mut throws, mut vtime, mut stop, mut build): (ResMut<crate::reach::Reach>, MessageWriter<crate::grenade::Throw>, ResMut<Time<Virtual>>, Local<Option<f32>>, ResMut<crate::building::BuildState>),
    (mut buttons, mut burst, mut sleep, colliders, mut lob): (ResMut<ButtonInput<MouseButton>>, Local<Option<(f32, f32)>>, ResMut<crate::rest::Sleep>, Res<crate::physics::Colliders>, ResMut<crate::throw_hand::ThrowHand>),
) {
    let line = std::fs::read_to_string(&file.0).unwrap_or_default();
    if stop.is_some_and(|t| vtime.elapsed_secs() >= t) {
        vtime.pause();
    }
    // Hold the trigger between two moments, pulling it again and again for guns that need it.
    if let Some((from, to)) = *burst {
        let now = vtime.elapsed_secs();
        buttons.release(MouseButton::Left);
        if now >= to {
            *burst = None;
        } else if now >= from {
            buttons.press(MouseButton::Left);
        }
    }
    let mut words = line.split_whitespace();
    let v: Vec<f32> = words.next().unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let words: Vec<&str> = words.collect();
    let (Ok((mut p, mut tr)), &[x, z, yaw, pitch, hour]) = (player.single_mut(), v.as_slice()) else { return };
    clock.t = hour / 24.0;
    let has = |w: &str| words.contains(&w);
    let val = |k: &str| words.iter().find_map(|w| w.strip_prefix(k).and_then(|w| w.strip_prefix('=')));
    // `step=<s>`: no more time than that between one picture and the next, however long it takes to draw.
    vtime.set_max_delta(std::time::Duration::from_secs_f32(val("step").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.25)));
    // `live`: once you're in place, the game's left to itself.
    if has("live") && *last == line && *frames > 3 {
        return;
    }
    if has("hud") || has("map") || val("map").is_some() || val("build").is_some() || has("inv") || has("health") || has("skills") || has("factions") || has("ask") || val("bench").is_some() || has("scope") || val("trade").is_some() {
        for (e, v) in hidden.drain(..) {
            if let Ok((_, mut u)) = ui.get_mut(e) {
                *u = v;
            }
        }
    } else {
        for (e, mut u) in &mut ui {
            if *u != Visibility::Hidden {
                hidden.push((e, *u));
                *u = Visibility::Hidden;
            }
        }
    }
    p.lean = val("lean").and_then(|v| v.parse().ok()).unwrap_or(p.lean);
    if has("calm") {
        for (mut s, mut t) in &mut scavs {
            (s.awareness, s.last_seen) = (0.0, None);
            if t.translation.with_y(0.0).distance(Vec3::new(x, 0.0, z)) < 14.0 && !s.dead && s.afar.is_none() {
                t.translation.x += 60.0;
            }
        }
    }
    build.active = val("build").is_some();
    // `asleep hud`: the screen while you sleep.
    if has("asleep") {
        *mode = crate::UiMode::Asleep;
        sleep.hold();
    }
    let part = |k: &str| val(k).and_then(|v| v.parse::<f32>().ok()).map(|v| 2.0 * (1.0 - v));
    // `reach=<how>/<0..1>`: your left hand that far through using something in front of you.
    if let Some((how, u)) = val("reach").and_then(|v| v.split_once('/')) {
        let ahead = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
        reach.pin(how, u.parse().unwrap_or(0.5), tr.translation + Vec3::Y * 1.62 + ahead);
    }
    if let Some(left) = part("reload") {
        (hands.reload, hands.reload_total, hands.shells) = (Some(left), 2.0, 3.0);
        if let Some(uid) = inv.hand_item().map(|i| i.uid) {
            hands.dry = has("dry");
            if let Some(it) = inv.find_mut(uid).filter(|_| has("dry")) {
                it.loaded = 0;
            }
        }
    }
    {
        use crate::faults::Fault;
        let kind = [Fault::Dud, Fault::Stovepipe, Fault::DoubleFeed, Fault::Stuck].into_iter().find(|f| val("jam").is_some_and(|v| format!("{f:?}").eq_ignore_ascii_case(v)));
        if let Some(f) = kind {
            (hands.jam, hands.fault) = (true, f);
        }
        match val("blind") {
            Some("left") => hands.blind = Vec2::NEG_X,
            Some("right") => hands.blind = Vec2::X,
            Some(_) => hands.blind = Vec2::Y,
            None => {}
        }
        if let (Some(h), Some(uid)) = (val("hot").and_then(|v| v.parse::<f32>().ok()), inv.hands) {
            let now = hands.barrels.of(uid);
            hands.barrels.fired(uid, h - now);
        }
        if let Some(d) = val("dazed").and_then(|v| v.parse().ok()) {
            p.dazed = d;
        }
    }
    if let Some(left) = part("clearjam") {
        (hands.clear, hands.reload_total) = (Some(left), 2.0);
    }
    if let Some(v) = val("draw").and_then(|v| v.parse::<f32>().ok()) {
        (hands.raise, hands.away) = (v, None);
    }
    if let Some(v) = val("swing").and_then(|v| v.parse::<f32>().ok()) {
        (hands.swing, hands.bite) = (Some(((v - vtime.delta_secs()).max(0.0), true)), has("bite"));
    }
    if let Some(v) = val("inspect").and_then(|v| v.parse::<f32>().ok()) {
        hands.inspect = Some(v);
    }
    if let Some(left) = part("check") {
        (hands.check, hands.reload_total) = (Some(left), 2.0);
    }
    if let Some(left) = part("chamber") {
        (hands.chamber, hands.reload_total) = (Some(left), 2.0);
    }
    hands.fast = has("fast");
    // `thumb=<0..1>` a round that far into the magazine in your left hand.
    if let Some(a) = val("thumb").and_then(|v| v.parse::<f32>().ok()) {
        if let Some(it) = inv.hands.and_then(|u| inv.find_mut(u)) {
            it.loaded = 11;
        }
        hands.thumb = Some(crate::weapons::Thumb { t: 1.0, next: 2.0 - a, every: 1.0 });
    } else {
        hands.thumb = None;
    }
    // `lob=hold/<seconds>` a grenade held that long, `lob=thrown/<seconds>` that long after a hard throw.
    lob.pin = val("lob").and_then(|v| v.split_once('/')).and_then(|(how, t)| {
        use crate::throw_hand::Going;
        let t = t.parse().ok()?;
        Some((ItemId::FragGrenade, if how == "hold" { Going::Holding(t) } else { Going::Thrown { ago: t, held: crate::grenade::READY } }))
    });
    if let Some((what, u)) = val("aid").and_then(|v| v.split_once('@')) {
        if let (Some(id), Ok(u)) = (item(what), u.parse::<f32>()) {
            let uid = inv.first_of(id).unwrap_or_else(|| {
                let it = Item::new(id, 1);
                let uid = it.uid;
                inv.add(it);
                uid
            });
            // So long that it barely moves on.
            medic.job = Some(crate::health::Job { uid, id, part: None, t: u * 1000.0, total: 1000.0, on: None });
        }
    } else if val("aid").is_none() && medic.job.is_some_and(|j| j.total == 1000.0) {
        medic.job = None;
    }
    if let Some(i) = val("build").and_then(|i| i.parse().ok()) {
        build.sel = i;
    }
    if let (Some(slot), Some(it), true) = (val("bench"), inv.hand_item(), bench.open) {
        bench.choose(it.id, &slot.replace('_', " "));
        if let Some(z) = val("closer").and_then(|z| z.parse().ok()) {
            bench.close_in(z);
        }
    }
    if *last == line {
        if stop.is_some() && !vtime.is_paused() {
            return;
        }
        *frames += 1;
        if *frames == 3 {
            info!("settled");
            if let (Ok(file), Ok((_, t))) = (std::env::var("HOLDOUT_WALLS"), player.single()) {
                _ = std::fs::write(file, colliders.write_down(t.translation.xz(), 70.0));
            }
        }
        return;
    }
    LAID.store(has("laid"), std::sync::atomic::Ordering::Relaxed);
    if has("parade") || val("parade").is_some() || has("fell") {
        let ahead = Quat::from_rotation_y(yaw);
        let far = val("parade").and_then(|v| v.parse::<f32>().ok()).unwrap_or(5.5);
        // The Sexton and the guards first, if they're about (`HOLDOUT_GANG`). The two soldiers with
        // their kit built in come last: there's least to see on them.
        let mut who: Vec<_> = scavs.iter_mut().filter(|(s, _)| !s.dead && s.afar.is_none()).collect();
        who.sort_by(|a, b| a.1.translation.distance(Vec3::new(x, a.1.translation.y, z)).total_cmp(&b.1.translation.distance(Vec3::new(x, b.1.translation.y, z))));
        who.sort_by_key(|(s, _)| match s.role {
            crate::ai::Role::Guard(_) => 0,
            crate::ai::Role::Sexton => 1,
            _ if s.vest.map(|v| v.0) == Some(ItemId::TacticalVest) && s.helmet.map(|h| h.0) == Some(ItemId::CompositeHelmet) => 3,
            _ => 2,
        });
        // One either side.
        if who.len() > 2 && who[2].0.role == crate::ai::Role::Sexton {
            who.swap(1, 2);
        }
        for (n, (mut s, mut t)) in who.into_iter().take(4).enumerate() {
            let side = n as f32 - 1.5;
            let mut at = Vec3::new(x, 0.0, z) + ahead * Vec3::new(side * 0.27 * far, 0.0, -far);
            at.y = terrain.height(at.x, at.z);
            if !has("fell") {
                (t.translation, s.home, s.goal) = (at, at, at);
                (s.yaw, s.awareness) = (yaw + 2.5 + side * 0.9, 0.0);
                if has("laid") {
                    s.yaw = yaw + 1.9 + side * 0.5;
                }
                if let Some(high) = val("over").and_then(|v| v.parse().ok()) {
                    // From left to right, each a bit further along.
                    t.translation = s.halfway_over(at - ahead * Vec3::X * 0.55, at + ahead * Vec3::X * 0.55, high, 0.2 + 0.2 * n as f32);
                    t.rotation = Quat::from_rotation_y(s.yaw);
                }
            } else {
                s.hp = 0.0;
            }
        }
    }
    if let Some(who) = val("trade") {
        // A number: anybody, the people on the stalls included.
        deal.with(who.parse().unwrap_or((who == "corwin") as usize));
        deal.turn_to(val("page").and_then(|p| p.parse().ok()).unwrap_or(0));
    }
    p.want_prone = has("prone");
    p.prone = has("prone") as u8 as f32;
    // `crouch`, or `crouch=0.5` for halfway.
    p.stance = val("crouch").and_then(|c| c.parse().ok()).or(has("crouch").then_some(1.0));
    p.crouch = p.stance.unwrap_or(0.0);
    hands.light = has("light");
    // `aside=mode:0.45` for one of the small things your hands do (asides.rs), `easy` for a gun let down.
    *crate::asides::HELD.lock().unwrap() = Some((val("aside").and_then(|a| a.split_once(':')).and_then(|(a, u)| Some((crate::asides::named(a)?, u.parse().ok()?))), has("easy") as u8 as f32));
    if val("inspect").is_none() {
        hands.inspect = None;
    }
    inv_ui.bypass_change_detection().health = has("health");
    *mode = if has("inv") || has("health") { crate::UiMode::Inventory } else if val("bench").is_some() { crate::UiMode::Bench } else if val("trade").is_some() { crate::UiMode::Trade } else if val("train").is_some() { crate::UiMode::Workout } else if has("ask") && *mode == crate::UiMode::Talk { crate::UiMode::Talk } else if (has("factions") || has("skills") || has("map") || val("map").is_some()) && *mode == crate::UiMode::Journal { crate::UiMode::Journal } else { crate::UiMode::Play };
    inv_ui.dirty = true;
    for id in val("give").into_iter().flat_map(|g| g.split('+')).filter_map(item) {
        inv.stow(Item::new(id, (id.def().stack / 2).max(1)));
    }
    for id in val("carry").into_iter().flat_map(|g| g.split('+')).filter_map(item) {
        if id.def().cat == crate::items::Category::Rig { inv.rig = None } else { inv.backpack = None }
        let _ = inv.equip_container(Item::new(id, 1));
    }
    inv.open = None;
    if let Some(id) = val("open").and_then(item) {
        let mut case = Item::new(id, 1);
        if let Some(g) = case.inside.as_mut() {
            for i in crate::icons::every_item().into_iter().filter(|i| crate::goods::takes(id, *i)).take(9) {
                g.insert(Item::new(i, (i.def().stack / 2).max(1)));
            }
        }
        let uid = case.uid;
        if inv.add(case).is_none() {
            inv.open = Some(uid);
        }
    }
    for id in val("wear").into_iter().flat_map(|w| w.split('+')).filter_map(item) {
        if let Some(s) = crate::items::Slot::ALL.into_iter().find(|s| s.accepts(id)) {
            let _ = inv.equip(s, Item::new(id, 1));
        }
    }
    (settings.weather, settings.overcast) = (false, !has("clear"));
    settings.ambient_occlusion = !has("nossao");
    settings.reflections = !has("nossr");
    settings.volumetric_fog = !has("nofog");
    hands.force_ads = has("ads");
    if let Some(name) = val("hold") {
        // By its name in the code (`hold=ak74m`), conjured up if need be.
        if let Some(id) = item(name).filter(|i| crate::items::GUNS.contains(i) || matches!(i, ItemId::Hatchet | ItemId::Pickaxe)) {
            if inv.first_of(id).is_none() {
                let _ = inv.equip_container(Item::new(ItemId::RaidPack, 1));
                // (No room for yet another: this one instead of the last.)
                if inv.add(Item::new(id, 1)).is_some() {
                    for r in [crate::items::GridRef::Backpack, crate::items::GridRef::Rig] {
                        if let Some(g) = inv.grid_mut(r) {
                            g.items.clear();
                        }
                    }
                    inv.add(Item::new(id, 1));
                }
            }
            inv.hands = inv.first_of(id);
        }
    }
    if let Some(it) = inv.hands.and_then(|u| inv.find_mut(u)) {
        it.mods = val("mods").into_iter().flat_map(|m| m.split('+')).filter_map(item).collect();
        it.loaded = val("loaded").and_then(|n| n.parse().ok()).unwrap_or_else(|| crate::guns::capacity(it).unwrap_or(0));
    }
    *body = crate::health::Body::default();
    (p.shake, p.kick) = (0.0, Vec2::ZERO);
    if has("wounds") {
        use crate::health::{Bleed, Body, Part};
        *body = Body { blood: 71.0, pain: 46.0, ..default() };
        body.part_mut(Part::LeftArm).hp = 14.0;
        body.part_mut(Part::LeftArm).bleed = Bleed::Heavy;
        body.part_mut(Part::Chest).hp = 52.0;
        body.part_mut(Part::Chest).bleed = Bleed::Light;
        body.part_mut(Part::RightLeg).hp = 0.0;
        body.part_mut(Part::RightLeg).broken = true;
        body.part_mut(Part::Belly).hp = 40.0;
    }
    if has("dead") {
        body.part_mut(crate::health::Part::Chest).hp = 0.0;
    }
    let glance = val("glance").and_then(|g| g.parse().ok());
    p.glance = Vec2::new(glance.unwrap_or(0.0), 0.0);
    p.hold_glance = glance.is_some();
    if let Some(v) = val("pinned").and_then(|v| v.parse::<f32>().ok()) {
        p.pinned = v;
    }
    // `level=9`, and `learned` or `risen` for the cards that say you've gone up.
    if let Some(n) = val("level").and_then(|v| v.parse().ok()) {
        level.xp = crate::level::needs(n) + 700;
        level.life = crate::level::Life { downed: 41, heads: 13, blades: 3, longest: 118.0, shots: 690, hits: 212, days: 6, raids: 2, searched: 87, tasks: 9, pressed: 540, built: 63, deaths: 4 };
    }
    if has("learned") || has("risen") {
        news.sample(has("risen"));
    }
    // `map` opens the M screen, or `map=<x>/<z>/<metres to a pixel>` that much of it. `zoom=<0..2>` sets
    // the mini map's.
    if has("map") || val("map").is_some() {
        let v: Vec<f32> = val("map").unwrap_or_default().split('/').filter_map(|v| v.parse().ok()).collect();
        journal.show_map(if let [x, z, mpp] = v[..] { Some((Vec2::new(x, z), mpp)) } else { None });
        *mode = crate::UiMode::Journal;
    }
    if let Some(n) = val("zoom").and_then(|v| v.parse().ok()) {
        settings.map_zoom = n;
    }
    if has("skills") {
        *skills = crate::skills::Skills::sample();
        journal.open_at(crate::journal::Tab::Skills);
        *mode = crate::UiMode::Journal;
    }
    // `boom` and `fog` set a grenade off eight metres ahead, `pin` leaves one lying there; `freeze=<s>`
    // stops time that much later, so the picture can be taken.
    vtime.unpause();
    let slow = val("freeze").and_then(|f| f.parse::<f32>().ok());
    vtime.set_max_delta(std::time::Duration::from_millis(match slow {
        // Small steps for a flash, big ones for a long wait (frames are slow here).
        Some(f) if f < 2.0 => 60,
        Some(_) => 900,
        None => 250,
    }));
    *stop = slow.map(|f| vtime.elapsed_secs() + f);
    for (word, kind, fuse) in [("boom", ItemId::FragGrenade, 0.05), ("fog", ItemId::SmokeGrenade, 0.05), ("pin", ItemId::FragGrenade, 60.0)] {
        if has(word) {
            let at = Vec3::new(x, 0.0, z) + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * if word == "pin" { 2.0 } else { 8.0 };
            throws.write(crate::grenade::Throw { kind, from: at.with_y(terrain.height(at.x, at.z) + 0.3), vel: Vec3::ZERO, by_player: true, fuse: Some(fuse), show: false });
        }
    }
    // `burst=<s>` fires for that long, once the gun is up.
    *burst = val("burst").and_then(|b| b.parse::<f32>().ok()).map(|b| (vtime.elapsed_secs() + 1.0, vtime.elapsed_secs() + 1.0 + b));
    exposure.snap = true;
    rtx.enabled = has("rtx") && rtx.supported;
    let up = val("up").and_then(|u| u.parse::<f32>().ok()).unwrap_or(0.0);
    // By a pickup, `truck` puts you there.
    if val("bytruck").is_none() && !has("stay") {
        tr.translation = Vec3::new(x, terrain.height(x, z) + 0.1 + up, z);
        tr.rotation = Quat::from_rotation_y(yaw);
        (p.yaw, p.pitch, p.vel) = (yaw, pitch, Vec3::ZERO);
    }
    info!("looking at {}", line.trim());
    (*last, *frames) = (line, 0);
}
