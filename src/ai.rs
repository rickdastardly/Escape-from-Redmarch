//! Scavs: armed AI that patrol their camps, notice you, fight, search, and raid your base at night.

use crate::{
    Interact, Interactable, Notify, WorldRng,
    building::{BaseInfo, StructureDamage},
    items::{Item, ItemId, LootBox, LootTable, roll_loot},
    physics::{ColKind, Colliders, ray_capsule},
    player::{Damage, Player, PlayerCamera},
    sky::{DayClock, ExposureState},
    terrain::Terrain,
    weapons::{FxAssets, Gunshot, Surface, spawn_flash_light, spawn_impact, spawn_muzzle_flash, spawn_tracer},
    world::Camps,
};
use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Idle,
    Patrol,
    Engage,
    Search,
}

#[derive(Component)]
pub struct Scav {
    pub hp: f32,
    pub dead: bool,
    pub mode: Mode,
    pub home: Vec3,
    pub goal: Vec3,
    pub awareness: f32,
    pub last_seen: Option<Vec3>,
    pub lost_t: f32,
    pub fire_cd: f32,
    pub burst: u8,
    pub weapon: ItemId,
    pub raid: bool,
    pub stuck: f32,
    pub walk: f32,
    pub death_t: f32,
    pub yaw: f32,
    pub think: f32,
    pub sees: bool,
    pub idle_t: f32,
    pub sidestep: f32,
    pub engaged_t: f32,
    /// Ground speed last frame (m/s), drives the walk/run animation.
    pub speed: f32,
    /// In a fight: the spot behind cover it's heading for or holding, and when to move on.
    pub cover: Option<Vec3>,
    pub cover_t: f32,
    /// Crouched behind cover (lower profile, crouched aim pose).
    pub crouch: bool,
    /// Rifle shouldered: standing still in a fight.
    pub aiming: bool,
}

impl Scav {
    pub(crate) fn new(home: Vec3, weapon: ItemId, raid: bool) -> Self {
        Self {
            hp: 100.0,
            dead: false,
            mode: if raid { Mode::Search } else { Mode::Idle },
            home,
            goal: home,
            awareness: 0.0,
            last_seen: if raid { Some(home) } else { None },
            lost_t: 0.0,
            fire_cd: 1.0,
            burst: 0,
            weapon,
            raid,
            stuck: 0.0,
            walk: 0.0,
            death_t: 0.0,
            yaw: 0.0,
            think: 0.0,
            sees: false,
            idle_t: 2.0,
            sidestep: 0.0,
            engaged_t: 0.0,
            speed: 0.0,
            cover: None,
            cover_t: 0.0,
            crouch: false,
            aiming: false,
        }
    }
}

pub fn hit_scav(s: &mut Scav, dmg: f32, from: Vec3) {
    if s.dead {
        return;
    }
    s.hp -= dmg;
    s.awareness = 1.0;
    s.last_seen = Some(from);
    if s.mode != Mode::Engage {
        s.mode = Mode::Search;
    }
}

/// Clips in the soldier glTFs, in the order Blender exported them (alphabetical).
const CLIP_CROUCH: usize = 2;
const CLIP_AIM: usize = 0;
const CLIP_AIM_CROUCH: usize = 1;
const CLIP_IDLE: usize = 3;
/// Rear sight notch relative to the head bone in the aim clips, in the scav's frame (faces -Z).
const AIM_NOTCH_FROM_HEAD: Vec3 = Vec3::new(0.05, 0.01, -0.30);
/// Around the spawn point scavs don't spot you (unless raiding or already fighting).
pub const SAFE_RADIUS: f32 = 45.0;
/// Seconds after starting during which scavs don't spot you anywhere.
const GRACE_SECS: f32 = 120.0;
const CLIP_RUN: usize = 4;
const CLIP_WALK: usize = 5;

#[derive(Resource)]
pub struct ScavAssets {
    /// Scanned-quality soldiers from Microsoft Rocketbox (MIT), converted to glTF with
    /// Rocketbox's own idle, walk, run and crouch motion capture.
    bodies: Vec<Handle<WorldAsset>>,
    graph: Handle<AnimationGraph>,
    clips: Vec<AnimationNodeIndex>,
    /// The modular AKM kit (each scav fits a random set of parts) and textured pistol parts,
    /// both in "grip space" (grip at the origin, barrel along -Z).
    rifle: Handle<WorldAsset>,
    pistol: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
}

/// On the scav: the entity holding its `AnimationPlayer`, once the model has loaded.
#[derive(Component)]
pub struct ScavRig {
    player: Entity,
    clip: usize,
}

/// On the scav: its weapon, a separate entity carried on a sling at the chest. It follows the
/// chest bone so it moves with the walk cycle. (Parenting it to the bone would inherit the
/// skeleton's centimetre scale from the FBX conversion.) Rocketbox has no rifle-holding
/// animations, so the arms swing free; a weapon-holding animation set is the next step.
#[derive(Component)]
struct HeldGun {
    gun: Entity,
    hand: Option<Entity>,
    head: Option<Entity>,
}

#[derive(Resource)]
pub struct Director {
    pub respawn_t: f32,
    pub raided_day: u32,
}

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Director { respawn_t: 120.0, raided_day: 0 })
            .add_systems(Startup, (setup_assets, initial_spawn).chain().in_set(crate::StartupSet::Late))
            .add_systems(Update, (hear_shots, think, act, animate, director).chain())
            .add_systems(Update, (hook_rigs, attach_guns, follow_hands));
    }
}

impl ScavAssets {
    /// Fraction of the soldier and rifle models loaded, for the loading screen.
    pub fn load_progress(&self, server: &AssetServer) -> f32 {
        let ids: Vec<bevy::asset::UntypedAssetId> = self.bodies.iter().map(|h| h.id().untyped()).chain([self.rifle.id().untyped()]).collect();
        ids.iter().filter(|id| server.is_loaded_with_dependencies(**id)).count() as f32 / ids.len().max(1) as f32
    }
}

fn setup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    use crate::models::{GunMaterials, PISTOL_GLB, gun_parts, pistol_place};
    let gm = GunMaterials::new(&mut mats, &mut images);
    let mut parts = |glb: &[u8], place: Mat4| -> Vec<(Handle<Mesh>, Handle<StandardMaterial>)> {
        gun_parts(glb, place, 0.3).into_iter().map(|(k, m)| (meshes.add(m), gm.get(k))).collect()
    };
    let rifle = server.load(GltfAssetLabel::Scene(0).from_asset(crate::guns::AK_KIT));
    let pistol = parts(PISTOL_GLB, Mat4::from_translation(Vec3::Y * 0.078) * pistol_place(-0.159));
    // Three soldiers in ACU and five scav-looking civilians: tracksuit, hoodie, work jacket and
    // wellies, flannel shirt, cap and jeans.
    let files = [
        "characters/soldier_01.glb",
        "characters/soldier_03.glb",
        "characters/soldier_05.glb",
        "characters/scav_tracksuit.glb",
        "characters/scav_hoodie.glb",
        "characters/scav_worker.glb",
        "characters/scav_flannel.glb",
        "characters/scav_woodsman.glb",
    ];
    let bodies = files.iter().map(|f| server.load(GltfAssetLabel::Scene(0).from_asset(*f))).collect();
    // All Rocketbox characters share one skeleton, so one set of clips drives every variant.
    let clips = [CLIP_AIM, CLIP_AIM_CROUCH, CLIP_CROUCH, CLIP_IDLE, CLIP_RUN, CLIP_WALK].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(files[0])));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    commands.insert_resource(ScavAssets {
        bodies,
        graph: graphs.add(graph),
        clips: nodes,
        rifle,
        pistol,
    });
}

pub fn spawn_scav(commands: &mut Commands, a: &ScavAssets, terrain: &Terrain, at: Vec3, home: Vec3, raid: bool, rng: &mut impl Rng) -> Entity {
    let weapon = if rng.random::<f32>() < 0.65 { ItemId::Rifle } else { ItemId::Pistol };
    let y = terrain.height(at.x, at.z);
    let mut s = Scav::new(home, weapon, raid);
    s.yaw = rng.random_range(0.0..6.28);
    let body = a.bodies[rng.random_range(0..a.bodies.len())].clone();
    let kit = crate::guns::GunKit::random(rng);
    let gun = commands
        .spawn((Transform::default(), Visibility::Hidden))
        .with_children(|g| {
            if weapon == ItemId::Rifle {
                g.spawn((kit, WorldAssetRoot(a.rifle.clone()), Transform::from_translation(crate::guns::AK_GRIP_OFFSET))).with_child(crate::guns::red_dot_mount());
            } else {
                for (m, mat) in &a.pistol {
                    g.spawn((Mesh3d(m.clone()), MeshMaterial3d(mat.clone())));
                }
            }
        })
        .id();
    let e = commands
        .spawn((Name::new("Scav"), s, Transform::from_xyz(at.x, y, at.z), Visibility::default(), HeldGun { gun, hand: None, head: None }))
        .with_children(|p| {
            // The models face +Z; scavs walk towards -Z.
            p.spawn((WorldAssetRoot(body), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::PI))));
        })
        .id();
    e
}

/// When a soldier model finishes loading, give its animation player the shared graph and
/// remember it on the scav.
fn hook_rigs(
    mut commands: Commands,
    a: Res<ScavAssets>,
    players: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    scavs: Query<(), With<Scav>>,
) {
    for pe in &players {
        let Some(scav) = parents.iter_ancestors(pe).find(|e| scavs.contains(*e)) else { continue };
        let mut transitions = AnimationTransitions::new();
        commands.entity(pe).insert((AnimationGraphHandle(a.graph.clone()), transitions.clone()));
        let _ = &mut transitions;
        commands.entity(scav).insert(ScavRig { player: pe, clip: usize::MAX });
        debug!("scav {scav} rig ready");
    }
}

/// Find each scav's chest bone once the skeleton exists.
fn attach_guns(bones: Query<(Entity, &Name), Added<Name>>, parents: Query<&ChildOf>, mut scavs: Query<&mut HeldGun>) {
    for (bone, name) in &bones {
        let (chest, head) = (name.as_str() == "Bip01 Spine2", name.as_str() == "Bip01 Head");
        if !chest && !head {
            continue;
        }
        if let Some(scav) = parents.iter_ancestors(bone).find(|e| scavs.contains(*e)) {
            if let Ok(mut held) = scavs.get_mut(scav) {
                if chest {
                    held.hand = Some(bone);
                } else {
                    held.head = Some(bone);
                }
            }
        }
    }
}

fn follow_hands(held: Query<(&HeldGun, &Transform, &Scav)>, bones: Query<&GlobalTransform>, mut guns: Query<(&mut Transform, &mut Visibility), Without<HeldGun>>) {
    for (h, root, scav) in &held {
        let (Some(chest), Ok((mut tr, mut vis))) = (h.hand, guns.get_mut(h.gun)) else { continue };
        // A dead scav's weapon is in their loot, so it isn't drawn on the body (it used to be
        // left hanging in the air by the holster offset as the body fell).
        if scav.dead {
            *vis = Visibility::Hidden;
            continue;
        }
        let Ok(g) = bones.get(chest) else { continue };
        let head = h.head.and_then(|e| bones.get(e).ok());
        let (rot, pos) = if let (true, Some(head)) = (scav.aiming, head) {
            // Shouldered, as in the "aim" clips (tools/scav_aim_pose.py): rear sight in front of
            // the face, hands on grip and handguard. Gun space has the grip at the origin.
            let notch = head.translation() + root.rotation * AIM_NOTCH_FROM_HEAD;
            (root.rotation, notch - root.rotation * crate::guns::AK_GRIP_OFFSET)
        } else if scav.weapon == ItemId::Rifle {
            // Slung across the chest: muzzle forward and down, angled to the left.
            (root.rotation * Quat::from_rotation_y(0.45) * Quat::from_rotation_x(-0.55), g.translation() + root.rotation * Vec3::new(0.06, -0.12, -0.2))
        } else {
            // Pistol in a holster on the right thigh, muzzle down.
            (root.rotation * Quat::from_rotation_x(-1.45), g.translation() + root.rotation * Vec3::new(0.2, -0.5, 0.02))
        };
        *tr = Transform::from_translation(pos).with_rotation(rot);
        *vis = Visibility::Inherited;
    }
}

fn initial_spawn(mut commands: Commands, assets: Res<ScavAssets>, terrain: Res<Terrain>, camps: Res<Camps>) {
    let mut rng = StdRng::seed_from_u64(99);
    for c in &camps.0 {
        for _ in 0..rng.random_range(2..4) {
            let p = *c + Vec3::new(rng.random_range(-6.0..6.0), 0.0, rng.random_range(-6.0..6.0));
            spawn_scav(&mut commands, &assets, &terrain, p, p, false, &mut rng);
        }
    }
    for _ in 0..3 {
        let p = Vec3::new(rng.random_range(-190.0..190.0), 0.0, rng.random_range(-190.0..190.0));
        // Lone wanderers start well out of sight of the spawn clearing.
        if p.length() > SAFE_RADIUS + 120.0 {
            spawn_scav(&mut commands, &assets, &terrain, p, p, false, &mut rng);
        }
    }
}

fn hear_shots(mut shots: MessageReader<Gunshot>, mut scavs: Query<(&Transform, &mut Scav)>) {
    for s in shots.read() {
        if !s.by_player {
            continue;
        }
        for (tr, mut sc) in &mut scavs {
            if sc.dead {
                continue;
            }
            let d = tr.translation.distance(s.pos);
            if d < 110.0 {
                sc.awareness = (sc.awareness + 0.6).min(1.0);
                if sc.mode != Mode::Engage {
                    sc.last_seen = Some(s.pos);
                    sc.mode = Mode::Search;
                }
            }
        }
    }
}

fn line_of_sight(from: Vec3, to: Vec3, colliders: &Colliders, terrain: &Terrain) -> bool {
    let d = to - from;
    let len = d.length();
    let dir = d / len;
    if colliders.raycast(from, dir, len - 0.4).is_some() {
        return false;
    }
    terrain.raycast(from, dir, len - 0.4).is_none()
}

#[allow(clippy::too_many_arguments)]
fn think(
    time: Res<Time>,
    clock: Res<DayClock>,
    colliders: Res<Colliders>,
    terrain: Res<Terrain>,
    players: Query<(&Transform, &Player)>,
    mut scavs: Query<(&Transform, &mut Scav)>,
    mode: Res<crate::UiMode>,
    spawn: Res<crate::player::SpawnPoint>,
) {
    let dt = time.delta_secs();
    let Ok((ptr, player)) = players.single() else { return };
    // Grace period and safe zone: nobody spots you in the first two minutes, or inside the
    // spawn clearing unless they're raiding or already fighting you.
    let in_safe_zone = ptr.translation.with_y(0.0).distance(spawn.0.with_y(0.0)) < SAFE_RADIUS;
    let grace = time.elapsed_secs() < GRACE_SECS;
    let alive = *mode != crate::UiMode::Dead;
    let eye_p = ptr.translation + Vec3::Y * (1.5 - player.crouch * 0.5);
    for (tr, mut s) in &mut scavs {
        if s.dead {
            continue;
        }
        s.think -= dt;
        if s.think <= 0.0 {
            s.think = 0.2;
            let eye = tr.translation + Vec3::Y * 1.6;
            let to = eye_p - eye;
            let dist = to.length();
            let facing = Vec3::new(-s.yaw.sin(), 0.0, -s.yaw.cos());
            let angle = facing.angle_between(to.with_y(0.0).normalize_or_zero());
            let mut range = if clock.is_night() { 30.0 } else { 80.0 };
            range *= 1.0 - player.crouch * 0.35;
            let in_cone = angle < 1.25 || dist < 7.0 || s.mode == Mode::Engage;
            let protected = (grace || in_safe_zone) && !s.raid && s.mode != Mode::Engage;
            s.sees = alive && !protected && dist < range && in_cone && line_of_sight(eye, eye_p, &colliders, &terrain);
        }
        let dist = tr.translation.distance(ptr.translation);
        if s.sees {
            let gain = (2.2 - dist / 45.0).max(0.4);
            s.awareness = (s.awareness + gain * dt).min(1.0);
            if s.awareness >= 1.0 {
                if s.mode != Mode::Engage {
                    s.engaged_t = 0.0;
                }
                s.mode = Mode::Engage;
                s.last_seen = Some(ptr.translation);
                s.lost_t = 0.0;
            }
        } else if s.mode == Mode::Engage {
            s.lost_t += dt;
            if s.lost_t > 4.0 {
                s.mode = Mode::Search;
            }
        } else {
            s.awareness = (s.awareness - dt * 0.08).max(0.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    mut commands: Commands,
    time: Res<Time>,
    colliders: Res<Colliders>,
    terrain: Res<Terrain>,
    base: Res<BaseInfo>,
    players: Query<(&Transform, &Player), Without<Scav>>,
    cam: Query<&GlobalTransform, With<PlayerCamera>>,
    mut scavs: Query<(Entity, &mut Transform, &mut Scav)>,
    fx: Res<FxAssets>,
    exposure: Res<ExposureState>,
    mut rng: ResMut<WorldRng>,
    mut damage: MessageWriter<Damage>,
    (mut structure_damage, mut shots): (MessageWriter<StructureDamage>, MessageWriter<Gunshot>),
) {
    let dt = time.delta_secs();
    let Ok((ptr, player)) = players.single() else { return };
    // Filming the trailer, the camera can be away from the player: scavs aim at the player.
    let pcam = if crate::trailer::active() { ptr.translation + Vec3::Y * 1.6 } else { cam.single().map(|c| c.translation()).unwrap_or(ptr.translation + Vec3::Y * 1.6) };
    let rng = &mut rng.0;
    for (e, mut tr, mut s) in &mut scavs {
        if s.dead {
            continue;
        }
        if s.hp <= 0.0 {
            die(&mut commands, e, &mut s, rng);
            continue;
        }
        let pos = tr.translation;
        let to_player = ptr.translation - pos;
        let dist = to_player.length();
        let mut want = Vec3::ZERO;
        let mut speed = 1.5;
        let mut face: Option<Vec3> = None;
        match s.mode {
            Mode::Idle => {
                s.idle_t -= dt;
                if s.idle_t <= 0.0 {
                    let a = rng.random_range(0.0..6.28f32);
                    let r = if s.raid { 8.0 } else { 22.0 };
                    s.goal = s.home + Vec3::new(a.cos(), 0.0, a.sin()) * rng.random_range(3.0..r);
                    s.mode = Mode::Patrol;
                }
            }
            Mode::Patrol => {
                let d = (s.goal - pos).with_y(0.0);
                if d.length() < 1.0 {
                    s.mode = Mode::Idle;
                    s.idle_t = rng.random_range(2.0..7.0);
                } else {
                    want = d.normalize();
                }
            }
            Mode::Search => {
                speed = 2.6;
                let target = s.last_seen.unwrap_or(s.home);
                let d = (target - pos).with_y(0.0);
                if d.length() < 2.5 {
                    s.last_seen = None;
                    s.mode = Mode::Idle;
                    s.idle_t = 4.0;
                    if s.raid {
                        s.home = base.center.unwrap_or(s.home);
                    }
                } else {
                    want = d.normalize();
                }
            }
            Mode::Engage => {
                s.engaged_t += dt;
                face = Some(to_player);
                speed = 2.8;
                let flat = to_player.with_y(0.0).normalize_or_zero();
                // Fight from cover: pick a tree or rock to put between you and the player, run
                // there, then hold it, crouched or standing, rifle shouldered. Move on now and then.
                s.cover_t -= dt;
                if s.cover_t <= 0.0 || s.cover.is_some_and(|c| c.distance(ptr.translation) < 6.0) {
                    s.cover = find_cover(pos, ptr.translation, &colliders, &terrain);
                    s.cover_t = rng.random_range(6.0..12.0);
                    s.crouch = rng.random::<f32>() < 0.6;
                }
                let mut holding = false;
                if let Some(c) = s.cover {
                    let d = (c - pos).with_y(0.0);
                    if d.length() > 0.6 {
                        want = d.normalize();
                        speed = 3.8;
                        if d.length() > 2.5 {
                            face = None;
                        }
                    } else {
                        holding = true;
                    }
                } else if dist > 35.0 || !s.sees {
                    want = flat;
                } else if dist < 8.0 {
                    want = -flat;
                } else {
                    holding = true;
                }
                if !s.sees && holding && s.engaged_t > 3.0 && s.cover_t < 3.0 {
                    // Lost sight from cover: push forward to find the player again.
                    s.cover = None;
                    want = flat;
                    holding = false;
                }
                s.aiming = holding;
                if !holding {
                    s.crouch = false;
                }
                // Shooting.
                s.fire_cd -= dt;
                if s.sees && s.fire_cd <= 0.0 && (s.aiming || dist < 10.0) {
                    let rifle = s.weapon == ItemId::Rifle;
                    let muzzle = pos + Quat::from_rotation_y(s.yaw) * Vec3::new(0.06, if s.crouch { 1.0 } else { 1.5 }, -0.85);
                    let aim = pcam - Vec3::Y * 0.35;
                    let mut spread = (2.2 + dist * 0.05 + player.moving * 0.4 - (s.engaged_t * 0.4).min(1.4)).max(0.8);
                    if player.crouch > 0.5 {
                        spread += 0.6;
                    }
                    let base_dir = (aim - muzzle).normalize();
                    let jitter = Quat::from_euler(EulerRot::YXZ, rng.random_range(-1.0..1.0f32) * spread.to_radians(), rng.random_range(-1.0..1.0f32) * spread.to_radians(), 0.0);
                    let dir = jitter * base_dir;
                    let pt = ray_capsule(muzzle, dir, ptr.translation, 0.35, 1.8 - player.crouch * 0.6);
                    let wall = colliders.raycast(muzzle, dir, 200.0).map(|h| (h.dist, h.normal, h.kind));
                    let ground = terrain.raycast(muzzle, dir, 200.0);
                    let wall_d = wall.map(|w| w.0).unwrap_or(f32::MAX).min(ground.map(|g| g.0).unwrap_or(f32::MAX));
                    let end;
                    let mut crack = None;
                    match pt {
                        Some((t, head)) if t < wall_d => {
                            let dmg = if rifle { 15.0 } else { 10.0 } * if head { 2.5 } else { 1.0 };
                            damage.write(Damage { amount: dmg, from: muzzle });
                            end = muzzle + dir * t;
                        }
                        _ => {
                            // Near miss: the bullet passes within 2.5 m of your head.
                            let along = (pcam - muzzle).dot(dir);
                            let closest = muzzle + dir * along;
                            if along > 0.0 && along < wall_d && closest.distance(pcam) < 2.5 {
                                crack = Some(closest);
                            }
                            if wall_d < 200.0 {
                                end = muzzle + dir * wall_d;
                                let (n, surf) = match wall {
                                    Some((d, n, k)) if d <= wall_d + 0.01 => (n, if matches!(k, Some(ColKind::Rock) | Some(ColKind::Ore)) { Surface::Stone } else { Surface::Wood }),
                                    _ => (ground.map(|g| g.1).unwrap_or(Vec3::Y), Surface::Dirt),
                                };
                                spawn_impact(&mut commands, &fx, end, n, surf, rng);
                            } else {
                                end = muzzle + dir * 200.0;
                            }
                        }
                    }
                    spawn_tracer(&mut commands, &fx, muzzle, end);
                    spawn_muzzle_flash(&mut commands, &fx, muzzle, dir, rng);
                    crate::trailer::log_shot("scav");
                    spawn_flash_light(&mut commands, muzzle, exposure.ev100);
                    shots.write(Gunshot { pos: muzzle, by_player: false, crack });
                    s.burst += 1;
                    let burst_len = if rifle { rng.random_range(2..5) } else { 2 };
                    if s.burst >= burst_len {
                        s.burst = 0;
                        s.fire_cd = rng.random_range(0.7..1.9);
                    } else {
                        s.fire_cd = if rifle { 0.11 } else { 0.35 };
                    }
                }
            }
        }
        if s.sidestep > 0.0 {
            s.sidestep -= dt;
            let side = Vec3::new(-want.z, 0.0, want.x);
            want = (want * 0.3 + side).normalize_or_zero();
        }
        // Move.
        let step = want * speed * dt;
        let mut next = pos + step;
        colliders.resolve(&mut next, 0.32, 1.8);
        if !terrain.in_play_area(next.x, next.z) || terrain.height(next.x, next.z) < terrain.water_at(next.x, next.z) - 0.6 {
            next = pos;
        }
        next.y = terrain.height(next.x, next.z);
        if let Some(top) = colliders.floor_under(next, 0.3, 0.5) {
            next.y = next.y.max(top);
        }
        let moved = (next - pos).with_y(0.0).length();
        if want.length() > 0.1 && moved < step.length() * 0.3 {
            s.stuck += dt;
            if s.stuck > 0.8 {
                // Raiders break through what blocks them; others walk around.
                let chest = pos + Vec3::Y * 1.1;
                if let Some(h) = colliders.raycast(chest, want, 1.4) {
                    if h.kind == Some(ColKind::Structure) && (s.raid || s.mode == Mode::Engage) {
                        if let Some(target) = h.entity {
                            structure_damage.write(StructureDamage { entity: target, amount: 30.0 * dt });
                        }
                    } else if s.sidestep <= 0.0 {
                        s.sidestep = rng.random_range(0.8..1.6);
                    }
                } else if s.sidestep <= 0.0 {
                    s.sidestep = 1.0;
                }
            }
        } else {
            s.stuck = 0.0;
        }
        s.walk += moved * 3.2;
        s.speed = moved / dt.max(1e-4);
        tr.translation = next;
        let look = face.unwrap_or(want);
        if look.with_y(0.0).length() > 0.01 {
            let target_yaw = (-look.x).atan2(-look.z);
            let mut dyaw = target_yaw - s.yaw;
            while dyaw > std::f32::consts::PI { dyaw -= std::f32::consts::TAU; }
            while dyaw < -std::f32::consts::PI { dyaw += std::f32::consts::TAU; }
            s.yaw += dyaw * (dt * 6.0).min(1.0);
        }
        tr.rotation = Quat::from_rotation_y(s.yaw);
    }
}

/// A spot behind the nearest tree or rock that hides you from `threat`, within 14 m.
fn find_cover(pos: Vec3, threat: Vec3, colliders: &Colliders, terrain: &Terrain) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    for c in colliders.near(pos.xz(), 14.0) {
        if !c.solid || !matches!(c.kind, ColKind::Tree | ColKind::Rock | ColKind::Structure | ColKind::Prop) {
            continue;
        }
        let r = match c.shape {
            crate::physics::Shape::Cyl { r, .. } => r,
            crate::physics::Shape::Box { half, .. } => half.x.max(half.z),
        };
        if r < 0.2 || c.top() - c.pos.y < 0.8 {
            continue;
        }
        let away = (c.pos - threat).with_y(0.0).normalize_or_zero();
        let mut spot = c.pos + away * (r + 0.55);
        spot.y = terrain.height(spot.x, spot.z);
        let to_threat = spot.distance(threat);
        if to_threat < 7.0 || !terrain.in_play_area(spot.x, spot.z) {
            continue;
        }
        // Closer is better; don't run towards the threat to get there.
        let run = spot.distance(pos);
        let toward = (pos.distance(threat) - to_threat).max(0.0);
        let score = run + toward * 2.0;
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, spot));
        }
    }
    best.map(|b| b.1)
}

fn die(commands: &mut Commands, e: Entity, s: &mut Scav, rng: &mut StdRng) {
    s.dead = true;
    s.death_t = 0.0;
    let mut items = roll_loot(LootTable::Scav, rng);
    let (cap, ammo) = s.weapon.magazine().unwrap();
    items.push(Item::loaded(s.weapon, rng.random_range(0..cap)));
    items.push(Item::new(ammo, rng.random_range(8..30)));
    commands.entity(e).insert((
        LootBox::filled("Scav body", 8, 6, items),
        Interactable { kind: Interact::Loot, label: "Search body".into(), radius: 0.9 },
    ));
}

fn animate(
    time: Res<Time>,
    a: Res<ScavAssets>,
    mut scavs: Query<(&mut Scav, &mut Transform, Option<&mut ScavRig>)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (mut s, mut tr, rig) in &mut scavs {
        if s.dead {
            if s.death_t < 1.0 {
                s.death_t += time.delta_secs() * 2.2;
                let k = s.death_t.min(1.0);
                tr.rotation = Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(k * k * 1.5);
                tr.translation.y -= time.delta_secs() * 0.1;
            }
            if let Some(rig) = rig {
                if let Ok((mut p, _)) = players.get_mut(rig.player) {
                    p.pause_all();
                }
            }
            continue;
        }
        let Some(mut rig) = rig else { continue };
        let Ok((mut player, mut transitions)) = players.get_mut(rig.player) else { continue };
        // Walk clip covers about 1.4 m/s, the run about 4.5 m/s.
        let (clip, rate) = if s.aiming {
            (if s.crouch { CLIP_AIM_CROUCH } else { CLIP_AIM }, 1.0)
        } else if s.speed > 2.6 {
            (CLIP_RUN, s.speed / 4.5)
        } else if s.speed > 0.25 {
            (CLIP_WALK, s.speed / 1.4)
        } else {
            (CLIP_IDLE, 1.0)
        };
        let node = a.clips[clip];
        if rig.clip != clip {
            transitions.play(&mut player, node, std::time::Duration::from_millis(250)).repeat();
            rig.clip = clip;
        }
        if let Some(active) = player.animation_mut(node) {
            active.set_speed(rate.clamp(0.5, 1.6));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn director(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<DayClock>,
    base: Res<BaseInfo>,
    camps: Res<Camps>,
    assets: Res<ScavAssets>,
    terrain: Res<Terrain>,
    mut dir: ResMut<Director>,
    scavs: Query<(Entity, &Scav)>,
    players: Query<&Transform, With<Player>>,
    mut rng: ResMut<WorldRng>,
    mut notify: MessageWriter<Notify>,
) {
    let ppos = players.single().map(|t| t.translation).unwrap_or_default();
    let rng = &mut rng.0;
    let alive = scavs.iter().filter(|(_, s)| !s.dead).count();
    dir.respawn_t -= time.delta_secs();
    if dir.respawn_t <= 0.0 {
        dir.respawn_t = 150.0;
        if alive < 9 && !camps.0.is_empty() {
            let c = camps.0[rng.random_range(0..camps.0.len())];
            if c.distance(ppos) > 70.0 {
                spawn_scav(&mut commands, &assets, &terrain, c, c, false, rng);
            }
        }
    }
    // A raid on your base once per night, from the second night on.
    if let Some(center) = base.center {
        let hour = clock.hhmm().0;
        if clock.day >= 1 && hour == 23 && dir.raided_day != clock.day && base.pieces >= 4 {
            dir.raided_day = clock.day;
            notify.write(Notify("You hear voices in the treeline. Raiders are coming.".into()));
            let a = rng.random_range(0.0..6.28f32);
            for k in 0..3 + (clock.day as usize / 2).min(3) {
                let p = center + Vec3::new((a + k as f32 * 0.15).cos(), 0.0, (a + k as f32 * 0.15).sin()) * 95.0;
                if terrain.in_play_area(p.x, p.z) {
                    let e = spawn_scav(&mut commands, &assets, &terrain, p, center, true, rng);
                    commands.entity(e).insert(Name::new("Raider"));
                }
            }
        }
    }
}
