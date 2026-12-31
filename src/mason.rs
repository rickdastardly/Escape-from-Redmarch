//! Buildings as a list of parts. street.rs, village.rs and town.rs say what a building is made of
//! by calling a [`Builder`], which only writes it down in a [`Recipe`]: that can be done on another
//! thread. [`Recipe::raise`] then puts it up, with all the masonry of one finish in a single mesh,
//! so a whole house is a dozen things to draw instead of two hundred.

use crate::{
    Interact, Interactable,
    computers::Rig,
    dress::Dressed,
    ground::Ground,
    items::{Item, LootBox, LootTable, roll_loot_in, ItemId},
    locks::{Lock, Locked},
    physics::{ColKind, Collider, Colliders, Shape},
    street::{InteriorLight, Kit},
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    platform::collections::HashMap,
    prelude::*,
};
use rand::{SeedableRng, rngs::StdRng};

type Mat = Handle<StandardMaterial>;

/// Triangles being gathered into one mesh, placed round `Recipe::centre`.
#[derive(Default, Clone)]
pub struct Geo {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    tan: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    /// Metres above the ground the building stands on, and below its eaves: walls are dirtiest
    /// at both ends (`surface.wesl`).
    ends: Vec<[f32; 2]>,
    /// How high the eaves of what's being added are, from the same ground.
    top: f32,
    idx: Vec<u32>,
}

/// A box's faces: which way each looks, then its right and up as its picture lies on it.
const FACES: [(Vec3, Vec3, Vec3); 6] =
    [(Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::NEG_Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)];

impl Geo {
    /// A box, `tex` metres to a repeat of its picture. (The same one `building::box_mesh` makes.)
    fn slab(&mut self, at: Vec3, rot: Quat, size: Vec3, tex: f32) {
        self.build(at, rot, size, tex);
        self.weather();
    }

    /// Work out how near the ends of its wall everything added since the last time is.
    fn weather(&mut self) {
        let top = self.top;
        let new = &self.pos[self.ends.len()..];
        self.ends.extend(new.iter().map(|p| [p[1], top - p[1]]));
    }

    fn build(&mut self, at: Vec3, rot: Quat, size: Vec3, tex: f32) {
        for (n, u, v) in FACES {
            let (w, h) = ((u * size).abs().max_element(), (v * size).abs().max_element());
            let (c, hu, hv) = (n * size * 0.5, u * w * 0.5, v * h * 0.5);
            let (nw, tw) = ((rot * n).to_array(), (rot * u).extend(1.0).to_array());
            let first = self.pos.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                self.pos.push((at + rot * (c + hu * su + hv * sv)).to_array());
                self.nrm.push(nw);
                self.tan.push(tw);
                self.uv.push([(su * 0.5 + 0.5) * w / tex, (0.5 - sv * 0.5) * h / tex]);
            }
            self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }

    fn add(&mut self, mesh: &Mesh, tf: &Transform) {
        let read = |a| if let Some(VertexAttributeValues::Float32x3(v)) = mesh.attribute(a) { v.as_slice() } else { &[] };
        let (pos, nrm) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_NORMAL));
        let first = self.pos.len() as u32;
        self.pos.extend(pos.iter().map(|p| tf.transform_point(Vec3::from(*p)).to_array()));
        self.nrm.extend(nrm.iter().map(|n| (tf.rotation * (Vec3::from(*n) / tf.scale)).normalize_or(Vec3::Y).to_array()));
        match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
            Some(VertexAttributeValues::Float32x4(t)) => self.tan.extend(t.iter().map(|t| (tf.rotation * Vec3::new(t[0], t[1], t[2])).extend(t[3]).to_array())),
            // Any way along the surface will do for something with no picture on it.
            _ => self.tan.extend(self.nrm[first as usize..].iter().map(|n| Vec3::from(*n).any_orthonormal_vector().extend(1.0).to_array()).collect::<Vec<_>>()),
        }
        match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(t)) => self.uv.extend(t),
            _ => self.uv.extend(vec![[0.0; 2]; pos.len()]),
        }
        match mesh.indices() {
            Some(i) => self.idx.extend(i.iter().map(|i| first + i as u32)),
            None => self.idx.extend(first..first + pos.len() as u32),
        }
        self.weather();
    }

    /// Everything in `other` too, moved by `by`.
    pub fn join(&mut self, other: &Geo, by: Vec3) {
        let first = self.pos.len() as u32;
        self.pos.extend(other.pos.iter().map(|p| (Vec3::from(*p) + by).to_array()));
        self.nrm.extend(&other.nrm);
        self.tan.extend(&other.tan);
        self.uv.extend(&other.uv);
        self.ends.extend(&other.ends);
        self.idx.extend(other.idx.iter().map(|i| first + i));
    }

    pub fn mesh(self) -> Mesh {
        // (The ray tracer makes its own copy from the one in main memory.)
        let kept = if cfg!(feature = "rtx") { RenderAssetUsages::default() } else { RenderAssetUsages::RENDER_WORLD };
        Mesh::new(PrimitiveTopology::TriangleList, kept)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.ends)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// A scanned prop: as it is close up, and a light copy for further off.
#[derive(Clone)]
pub struct Prop {
    pub close: Handle<Mesh>,
    pub far: Handle<Mesh>,
    pub mat: Mat,
    pub size: Vec3,
}

/// A scanned prop put somewhere, or just something solid if it has no looks of its own.
#[derive(Clone)]
struct Thing {
    prop: Option<Prop>,
    at: Transform,
    name: &'static str,
    loot: Option<Loot>,
    lock: Option<Lock>,
    metal: bool,
    /// The door of a locked room: its size and finish, and which way it opens.
    door: Option<(Vec3, Mat, f32)>,
    /// Which of the building's containers it's counted with, if it's a door.
    nth: u16,
}

#[derive(Clone)]
struct Loot {
    label: String,
    grid: (u8, u8),
    table: LootTable,
    items: Vec<Item>,
    radius: f32,
    /// Which of the building's this is, for remembering what was taken.
    nth: u16,
}

/// Which container of which building this is, for `town::Looted`.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug, serde::Serialize, serde::Deserialize)]
pub struct Stocked {
    pub site: u64,
    pub nth: u16,
}

/// Where the numbers start for what's lying loose in a building, out of the way of its containers'.
pub const LOOSE: u16 = 10_000;
/// And for its computers', which came later than the rest.
const COMPUTERS: u16 = 9_000;

/// Somewhere of your own to keep things: what's in it stays there however long you're gone.
#[derive(Component)]
pub struct Kept;

/// In a building that's always standing (Market Row's, and the middle villages'): what to fill it
/// with again once you've been gone a while.
#[derive(Component)]
pub struct Refills(pub LootTable);

/// What sort of things are kept in it, for filling it some other way than it was built with.
#[derive(Component)]
#[cfg_attr(not(feature = "referee"), allow(dead_code))]
pub struct Holds(pub LootTable);

/// What a finish is, and whether it casts a shadow.
type Finish = (AssetId<StandardMaterial>, bool);

/// Everything it takes to put something up.
#[derive(Default, Clone)]
pub struct Recipe {
    pub centre: Vec3,
    pub parts: HashMap<Finish, (Mat, Geo)>,
    things: Vec<Thing>,
    /// Belonging to one of the things, or to the building itself.
    solids: Vec<(Option<usize>, Vec3, Shape, ColKind)>,
    floor: Option<Ground>,
    rooms: Vec<Transform>,
    /// Beds you could sleep in.
    pub beds: Vec<Vec3>,
    /// The wicks of lit candles.
    pub candles: Vec<Vec3>,
    /// Overhead cables.
    wires: Geo,
    /// Where things might be left lying on something, and what's there.
    loose: Vec<(Transform, LootTable, Vec<Item>)>,
}

/// How far off a prop is still worth drawing, and where its light copy takes over.
fn reach(size: Vec3) -> (f32, f32) {
    let s = size.max_element();
    (3.0 + s * 6.0, 32.0 + s * 48.0)
}

impl Recipe {
    /// The locked rooms: the key each takes, and the bottom of its door and which way it faces.
    pub fn doors(&self) -> impl Iterator<Item = (ItemId, Vec3, f32)> + '_ {
        self.things.iter().filter_map(|t| match (t.lock, &t.door) {
            (Some(Lock::Room(key)), Some((_, _, into))) => Some((key, t.at.translation, (t.at.rotation * Vec3::Z * *into).xz().to_angle())),
            _ => None,
        })
    }

    #[cfg(test)]
    pub fn blocks(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> + '_ {
        self.solids.iter().map(|(_, at, shape, _)| match *shape {
            Shape::Box { half, yaw } => (*at, half, yaw),
            Shape::Cyl { r, h } => (*at + Vec3::Y * h * 0.5, Vec3::new(r, h * 0.5, r), 0.0),
        })
    }

    #[cfg(test)]
    pub fn searchable(&self) -> impl Iterator<Item = (&str, Vec3)> + '_ {
        self.things.iter().filter_map(|t| t.loot.as_ref().map(|l| (l.label.as_str(), t.at.translation)))
    }

    /// The numbers its containers go by.
    #[cfg(test)]
    pub fn numbers(&self) -> impl Iterator<Item = u16> + '_ {
        self.things.iter().filter_map(|t| t.loot.as_ref().map(|l| l.nth).or(t.door.as_ref().map(|_| t.nth)))
    }

    /// How many things in it can be searched.
    pub fn boxes(&self) -> usize {
        self.things.iter().filter(|t| t.loot.is_some()).count()
    }

    /// Everything in it to search: what sort of thing, what it's called, where, and what it's shut with.
    pub fn chests(&self) -> impl Iterator<Item = (LootTable, &str, Vec3, Option<Lock>)> + '_ {
        self.things.iter().filter_map(|t| t.loot.as_ref().map(|l| (l.table, l.label.as_str(), t.at.translation, t.lock)))
    }

    /// Put it up. `site`: which one it is, if what's taken from it is to be remembered, and what
    /// was in a container when it was last seen. Returns everything it's made of.
    pub fn raise(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, colliders: &mut Colliders, kit: &Kit, site: Option<u64>, then: &dyn Fn(Stocked, &str, u8, u8) -> Option<(LootBox, bool)>) -> Vec<Entity> {
        let mut all = Vec::with_capacity(self.parts.len() + self.things.len() * 2 + 1);
        let at = Transform::from_translation(self.centre);
        let body = commands.spawn((Name::new("Building"), at)).id();
        all.push(body);
        if let Some(g) = self.floor {
            colliders.paint(body, g);
        }
        for ((_, shadow), (mat, geo)) in self.parts {
            let mut e = commands.spawn((Mesh3d(meshes.add(geo.mesh())), MeshMaterial3d(mat), at));
            if !shadow {
                e.insert(NotShadowCaster);
            }
            all.push(e.id());
        }
        if !self.wires.idx.is_empty() {
            all.push(commands.spawn((Mesh3d(meshes.add(self.wires.mesh())), MeshMaterial3d(kit.wire.clone()), at, NotShadowCaster)).id());
        }
        let mut ids = Vec::with_capacity(self.things.len());
        for t in self.things {
            let mut e = commands.spawn((t.at, Name::new(t.name)));
            if let Some(p) = &t.prop {
                let (swap, end) = reach(p.size * t.at.scale);
                e.insert(Dressed::new(p.close.clone(), p.far.clone(), p.mat.clone(), swap, end, true));
            }
            if let Some((size, mat, into)) = t.door {
                let id = site.map(|site| Stocked { site, nth: t.nth });
                let was = id.and_then(|id| {
                    e.insert(id);
                    then(id, "Door", 1, 1)
                });
                let open = was.is_some_and(|w| w.1);
                let turn = t.at.rotation;
                let (yaw, half) = (turn.to_euler(EulerRot::YXZ).0, size.x * 0.5);
                e.insert((
                    crate::locks::RoomDoor { hinge: t.at.translation - turn * Vec3::X * half, yaw, into, half, open, swing: default() },
                    LootBox::open("Door", 1, 1, vec![]),
                    Interactable { kind: Interact::Loot, label: "Locked room".into(), radius: 0.75 },
                    Visibility::default(),
                ));
                if let Some(lock) = t.lock {
                    e.insert(Locked { unlocked: open, ..Locked::new(lock) });
                }
                let mut leaf = Geo::default();
                leaf.top = 99.0;
                leaf.slab(Vec3::Y * size.y * 0.5, Quat::IDENTITY, size, 2.0);
                if !t.metal {
                    // Four panels.
                    for (u, v, w, h) in [(-0.21, 0.72, 0.32, 0.42), (0.21, 0.72, 0.32, 0.42), (-0.21, 0.28, 0.32, 0.26), (0.21, 0.28, 0.32, 0.26)] {
                        let (c, w, h) = (Vec3::new(u * size.x, v * size.y, 0.0), w * size.x, h * size.y);
                        for s in [-1.0f32, 1.0] {
                            leaf.slab(c + Vec3::Y * s * h * 0.5, Quat::IDENTITY, Vec3::new(w + 0.024, 0.024, size.z + 0.018), 2.0);
                            leaf.slab(c + Vec3::X * s * w * 0.5, Quat::IDENTITY, Vec3::new(0.024, h, size.z + 0.018), 2.0);
                        }
                    }
                }
                e.with_child((Mesh3d(meshes.add(leaf.mesh())), MeshMaterial3d(mat)));
                if let Some(Lock::Room(key)) = t.lock
                    && crate::goods::is_marked(key)
                {
                    // The stag, on whichever side you come from.
                    e.with_child((Mesh3d(meshes.add(Rectangle::new(0.62, 0.62))), MeshMaterial3d(kit.stag.clone()), Transform::from_xyz(0.0, 1.42, -into * (size.z * 0.5 + 0.004)).with_rotation(Quat::from_rotation_y(if into > 0.0 { std::f32::consts::PI } else { 0.0 })), NotShadowCaster));
                }
            }
            if let Some(l) = t.loot {
                e.insert(Interactable { kind: Interact::Loot, label: format!("Search {}", l.label.to_lowercase()), radius: l.radius });
                let id = site.map(|site| Stocked { site, nth: l.nth });
                let was = id.and_then(|id| {
                    e.insert((id, Holds(l.table)));
                    if id.site < crate::town::ALWAYS {
                        e.insert(Refills(l.table));
                    }
                    then(id, &l.label, l.grid.0, l.grid.1)
                });
                let open = was.as_ref().is_some_and(|w| w.1);
                e.insert(was.map_or_else(|| LootBox::filled(&l.label, l.grid.0, l.grid.1, l.items), |w| w.0));
                if let Some(lock) = t.lock {
                    e.insert(Locked { unlocked: open, ..Locked::new(lock) });
                }
            }
            let id = e.id();
            if t.metal {
                colliders.paint(id, Ground::Metal);
            }
            ids.push(id);
        }
        for (i, (at, table, items)) in self.loose.into_iter().enumerate() {
            let Some(site) = site else { break };
            let id = Stocked { site, nth: LOOSE + i as u16 };
            let was = then(id, "Loose", 4, 4);
            let always = site < crate::town::ALWAYS;
            let b = was.map_or_else(|| LootBox::open("Loose", 4, 4, items), |w| w.0);
            // (One that's always there gets something new now and then.)
            if b.grid.items.is_empty() && !always {
                continue;
            }
            let mut e = commands.spawn((Name::new("Loose"), crate::drops::Loose, id, at, Visibility::default(), b, Holds(table), Interactable { kind: Interact::Take, label: String::new(), radius: 0.16 }));
            if always {
                e.insert(Refills(table));
            }
            all.push(e.id());
        }
        if !self.candles.is_empty() {
            let mid = self.candles.iter().sum::<Vec3>() / self.candles.len() as f32 + Vec3::Y * 0.22;
            let light = PointLight { color: Color::srgb(1.0, 0.66, 0.34), intensity: 0.0, range: 8.0, radius: 0.05, shadow_maps_enabled: false, ..default() };
            all.push(commands.spawn((Name::new("Candles"), crate::building::Lamplight { lit: true, walls: true }, light, Transform::from_translation(mid))).id());
        }
        for at in self.beds {
            let sleep = crate::Interactable { kind: crate::Interact::Bunk, label: "Sleep here".into(), radius: 0.8 };
            all.push(commands.spawn((Name::new("Bed"), Transform::from_translation(at), sleep)).id());
        }
        for (of, pos, shape, kind) in self.solids {
            colliders.add(Collider { entity: of.map_or(body, |i| ids[i]), pos, shape, kind, solid: true });
        }
        for room in self.rooms {
            all.push(commands.spawn((Name::new("Room light"), InteriorLight, LightProbe { falloff: Vec3::new(0.06, 0.06, 0.1) }, EnvironmentMapLight { diffuse_map: kit.indoor.clone(), specular_map: kit.indoor.clone(), intensity: 9000.0, ..default() }, room)).id());
        }
        all.extend(ids);
        all
    }
}

/// Writes a building down. The coordinates it takes are the world's.
pub struct Builder<'a> {
    pub kit: &'a Kit,
    pub out: Recipe,
    /// Only what shows from across town: no small trim, no props, nothing indoors.
    pub shell: bool,
    /// What's being built now is indoors.
    pub inside: bool,
    /// Paint for the window frames.
    pub trim: Mat,
    /// How high its eaves are above the ground, if that's to show on its walls.
    pub top: Option<f32>,
    boxes: u16,
    computers: u16,
    /// Which territory it's in, for whose keys turn up in it.
    pub land: usize,
    /// Which lot of loot this is (`town::batch`).
    pub batch: u32,
}

impl<'a> Builder<'a> {
    pub fn new(kit: &'a Kit, centre: Vec3, shell: bool) -> Self {
        Self { kit, out: Recipe { centre, ..default() }, shell, inside: false, trim: kit.upvc.clone(), top: None, boxes: 0, computers: 0, land: 0, batch: 0 }
    }

    fn part(&mut self, mat: &Mat, shadow: bool) -> &mut Geo {
        let geo = &mut self.out.parts.entry((mat.id(), shadow)).or_insert_with(|| (mat.clone(), Geo::default())).1;
        geo.top = self.top.unwrap_or(99.0);
        geo
    }

    /// Whether something this size is left out.
    fn skipped(&self, size: Vec3) -> bool {
        // Two ways across, the second biggest: a pipe is long, but it's thin.
        let wide = size.x + size.y + size.z - size.max_element() - size.min_element();
        self.shell && (self.inside || wide < 0.11)
    }

    /// A textured box centred at `c`, turned by `yaw`; solid unless `solid` is false.
    pub fn slab(&mut self, c: Vec3, size: Vec3, yaw: f32, mat: Mat, tex_m: f32, solid: bool) {
        if self.skipped(size) {
            return;
        }
        let at = c - self.out.centre;
        self.part(&mat, true).slab(at, Quat::from_rotation_y(yaw), size, tex_m);
        if solid {
            self.out.solids.push((None, c, Shape::Box { half: size * 0.5, yaw }, ColKind::Masonry));
        }
    }

    /// A box at any angle, with nothing solid about it.
    pub fn board(&mut self, at: Transform, size: Vec3, mat: Mat, tex_m: f32) {
        if self.skipped(size) {
            return;
        }
        let c = at.translation - self.out.centre;
        self.part(&mat, true).slab(c, at.rotation, size, tex_m);
    }

    /// Any other shape.
    pub fn piece(&mut self, mesh: &Mesh, at: Transform, mat: Mat, shadow: bool) {
        if self.shell && self.inside {
            return;
        }
        let at = at.with_translation(at.translation - self.out.centre);
        self.part(&mat, shadow).add(mesh, &at);
    }

    /// A manhole cover or a drain, let into the ground.
    pub fn iron(&mut self, name: &'static str, at: Vec3, yaw: f32) {
        let (mesh, mat) = self.kit.ironwork[name].clone();
        self.thing(Thing { prop: Some(Prop { close: mesh.clone(), far: mesh, mat, size: Vec3::splat(0.7) }), at: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), name, loot: None, lock: None, metal: false, door: None, nth: 0 });
    }

    /// A cable hanging between two points.
    pub fn wire(&mut self, a: Vec3, b: Vec3, sag: f32) {
        let c = self.out.centre;
        self.out.wires.add(&crate::scans::cable(a - c, b - c, sag, crate::street::WIRE_R), &Transform::IDENTITY);
    }

    /// Something solid that isn't drawn by itself.
    pub fn solid(&mut self, pos: Vec3, half: Vec3, yaw: f32) {
        self.out.solids.push((None, pos, Shape::Box { half, yaw }, ColKind::Masonry));
    }

    /// Something round to bump into, standing on `pos`. Its top can be stood on.
    pub fn pillar(&mut self, pos: Vec3, r: f32, h: f32) {
        self.out.solids.push((None, pos, Shape::Cyl { r, h }, ColKind::Masonry));
    }

    /// Coloured glass: no shadow, like any other pane.
    pub fn glass(&mut self, c: Vec3, size: Vec3, yaw: f32, mat: &Mat) {
        if !self.shell {
            let at = c - self.out.centre;
            self.part(mat, false).slab(at, Quat::from_rotation_y(yaw), size, 1.0);
        }
    }

    /// A see-through pane: no shadow (sunlight comes through), kept out of the ray tracer.
    pub fn pane(&mut self, c: Vec3, size: Vec3, yaw: f32, solid: bool) {
        if self.shell {
            // From across town it's the sky you see in a window, not the room.
            if !self.inside {
                let (mat, at) = (self.kit.glazed.clone(), c - self.out.centre);
                self.part(&mat, false).slab(at, Quat::from_rotation_y(yaw), size, 1.0);
            }
            return;
        }
        // Which pane of `tools/make_glass.py` it is goes by where it is: mostly only dirty, one in
        // six cracked and one in seven with a hole in it.
        let nth = (c.dot(Vec3::new(7.3, 11.9, 5.1)).abs() * 97.0) as u32;
        let (i, j) = match nth % 42 {
            0..=6 => (0, 1),
            7..=12 => (1, 1),
            n => (n % 2, 0),
        };
        let from = Vec2::new(i as f32, j as f32) * 0.5 + 0.002;
        let mut uv = Rect::from_corners(from, from + 0.496);
        if nth / 42 % 2 == 1 {
            (uv.min.x, uv.max.x) = (uv.max.x, uv.min.x);
        }
        let (across, turn) = if size.x < size.z { (size.z, std::f32::consts::FRAC_PI_2) } else { (size.x, 0.0) };
        let mat = self.kit.glass.clone();
        self.film(&mat, c, Quat::from_rotation_y(yaw + turn), Vec2::new(across, size.y), uv);
        if solid {
            self.solid(c, size * 0.5, yaw);
        }
    }

    /// A weathering stain: a `w` x `h` quad centred at `c`, facing `rot * +Z`, its texture
    /// repeating every `tile` metres along the wall from `u0` (so neighbours don't match).
    #[allow(clippy::too_many_arguments)]
    pub fn stain(&mut self, c: Vec3, rot: Quat, w: f32, h: f32, tile: f32, u0: f32, grime: bool) {
        if self.shell && (w < 2.0 || h < 0.5) {
            return;
        }
        let mat = if grime { self.kit.grime.clone() } else { self.kit.streaks.clone() };
        self.film(&mat, c, rot, Vec2::new(w, h), Rect::new(u0, 0.0, u0 + w / tile, 1.0));
    }

    /// Something pasted or sprayed on a wall: the `nth` thing in `tools/make_notices.py`, posters
    /// first (16 of them, twice as many tall as wide) and then the scrawls. It faces `rot * +Z`.
    pub fn notice(&mut self, c: Vec3, rot: Quat, size: Vec2, nth: usize) {
        if self.shell {
            return;
        }
        let uv = if nth < 16 {
            let at = Vec2::new((nth % 8) as f32 * 256.0, (nth / 8) as f32 * 384.0);
            Rect::from_corners(at, at + Vec2::new(256.0, 384.0))
        } else {
            let n = (nth - 16) % 16;
            let at = Vec2::new((n % 4) as f32 * 512.0, 768.0 + (n / 4) as f32 * 320.0);
            Rect::from_corners(at, at + Vec2::new(512.0, 320.0))
        };
        let mat = self.kit.notices.clone();
        self.film(&mat, c, rot, size, Rect::from_corners(uv.min / 2048.0, uv.max / 2048.0));
    }

    /// What's drifted together on the ground at `at`: the `nth` patch in `tools/make_litter.py`, `size`
    /// across. `against` puts it up against a kerb or a wall instead, on the side `yaw` turns +Z to.
    pub fn litter(&mut self, at: Vec3, yaw: f32, size: f32, nth: usize, against: bool) {
        if self.shell {
            return;
        }
        // (A little in from the patch's edges, so its neighbours don't show when it's small.)
        const IN: f32 = 0.004;
        let min = Vec2::new((nth % 4) as f32, (nth / 4 % 4) as f32) * 0.25;
        let mut uv = Rect::from_corners(min + IN, min + 0.25 - IN);
        let (turn, mut size, mut at) = (Quat::from_rotation_y(yaw), Vec2::splat(size), at);
        if against {
            // Half of it: it's thickest along the middle, and that's where the wall is.
            uv.max.y = min.y + 0.125;
            size.y *= 0.5;
            at -= turn * Vec3::Z * size.y * 0.5;
        }
        let mat = self.kit.litter.clone();
        self.film(&mat, at, turn * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), size, uv);
    }

    /// A length of street nobody has swept: `spot` is a place on it, along, up from the road and
    /// across, and `yaw` the way it runs. It has dice of its own, so that nothing else has moved.
    pub fn unswept(&mut self, spot: impl Fn(f32, f32, f32) -> Vec3, yaw: f32, len: f32, half: f32, walk: f32) {
        use rand::{Rng, SeedableRng};
        use std::f32::consts::{PI, TAU};
        // Leaves mostly, then grit, then what people dropped.
        const DRIFT: [usize; 20] = [0, 1, 2, 4, 0, 1, 2, 4, 3, 5, 6, 7, 5, 6, 15, 15, 14, 1, 7, 13];
        const LOOSE: [usize; 16] = [3, 3, 2, 6, 6, 6, 12, 13, 13, 14, 14, 10, 11, 8, 9, 15];
        if self.shell {
            return;
        }
        let o = spot(0.0, 0.0, 0.0);
        let mut rng = rand::rngs::StdRng::seed_from_u64(((o.x * 8.0) as i64 as u64) << 24 ^ (o.z * 8.0) as i64 as u64 ^ 0x117);
        // Each at a height of its own, by a hair: two may lie across each other.
        let mut n = 0;
        let mut up = |base: f32| {
            n += 1;
            base + 0.0012 * (n % 9) as f32
        };
        for (every, how) in [(1.6, 0), (2.7, 1), (4.0, 2), (6.0, 3)] {
            for _ in 0..(len / every * 2.0) as usize {
                let s = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let size = rng.random_range(1.1..2.6f32);
                let x = rng.random_range(-0.5..0.5) * (len - size);
                let to = yaw + if s > 0.0 { 0.0 } else { PI };
                let drift = DRIFT[rng.random_range(0..DRIFT.len())];
                let loose = LOOSE[rng.random_range(0..LOOSE.len())];
                match how {
                    // Along the gutter, and along the foot of the walls.
                    0 => self.litter(spot(x, up(0.03), s * (half - 0.01)), to, size, drift, true),
                    1 => self.litter(spot(x, up(0.156), s * (half + walk - 0.02)), to, size, drift, true),
                    // Loose on the pavement, and on the road.
                    2 => self.litter(spot(x, up(0.156), s * (half + walk * 0.5 + rng.random_range(-0.25..0.25))), rng.random_range(0.0..TAU), size.min(1.35), loose, false),
                    _ => self.litter(spot(x, up(0.03), rng.random_range(-0.62..0.62) * half), rng.random_range(0.0..TAU), size, loose, false),
                }
            }
        }
    }

    /// A lit candle standing on `at`. They give their light together, from the middle of them.
    pub fn candle(&mut self, at: Vec3, r: f32, h: f32) {
        if self.shell {
            return;
        }
        let (wax, flame, foot) = (self.kit.trim.clone(), self.kit.flame.clone(), at - self.out.centre);
        let round = |r: f32, h: f32| Mesh::from(Cylinder::new(r, h).mesh().resolution(12).build());
        // What's run down it has set in a pool round its foot.
        for (r, h, y) in [(r, h, h * 0.5), (r * 1.9, 0.006, 0.003), (r * 1.25, 0.02, 0.01)] {
            self.part(&wax, false).add(&round(r, h), &Transform::from_translation(foot + Vec3::Y * y));
        }
        let drop = Sphere::new(0.0085).mesh().uv(8, 8);
        self.part(&flame, false).add(&drop, &Transform::from_translation(foot + Vec3::Y * (h + 0.026)).with_scale(Vec3::new(1.0, 2.5, 1.0)));
        self.out.candles.push(at + Vec3::Y * h);
    }

    /// The red stag, `size` across, on something that faces `rot * +Z`.
    pub fn emblem(&mut self, c: Vec3, rot: Quat, size: f32) {
        if !self.shell {
            let mat = self.kit.stag.clone();
            self.film(&mat, c, rot, Vec2::splat(size), Rect::new(0.0, 0.0, 1.0, 1.0));
        }
    }

    /// A flat picture lying on a wall, `size` across, showing `uv` of its texture.
    fn film(&mut self, mat: &Mat, c: Vec3, rot: Quat, size: Vec2, uv: Rect) {
        let half = size * 0.5;
        let at = c - self.out.centre;
        let g = self.part(mat, false);
        let first = g.pos.len() as u32;
        for (p, uv) in [([-half.x, -half.y], [uv.min.x, uv.max.y]), ([half.x, -half.y], [uv.max.x, uv.max.y]), ([half.x, half.y], [uv.max.x, uv.min.y]), ([-half.x, half.y], [uv.min.x, uv.min.y])] {
            g.pos.push((at + rot * Vec3::new(p[0], p[1], 0.0)).to_array());
            g.nrm.push((rot * Vec3::Z).to_array());
            g.tan.push((rot * Vec3::X).extend(1.0).to_array());
            g.uv.push(uv);
        }
        g.weather();
        g.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    fn thing(&mut self, t: Thing) -> usize {
        self.out.things.push(t);
        self.out.things.len() - 1
    }

    /// A small prop with no collider and nothing to search (stock on shelves, light fittings).
    pub fn decor(&mut self, name: &'static str, at: Vec3, rot: Quat, scale: f32) {
        self.decor_as(name, Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(scale)));
    }

    pub fn decor_as(&mut self, name: &'static str, at: Transform) {
        if !self.shell {
            self.thing(Thing { prop: Some(self.kit.props[name].clone()), at, name, loot: None, lock: None, metal: false, door: None, nth: 0 });
        }
    }

    /// Something to bump into that `decor` has already drawn: a heap of tyres, a stack of crates.
    pub fn block(&mut self, name: &'static str, at: Vec3, half: Vec3, yaw: f32) {
        if !self.shell {
            let i = self.thing(Thing { prop: None, at: Transform::from_translation(at - Vec3::Y * half.y), name, loot: None, lock: None, metal: false, door: None, nth: 0 });
            self.out.solids.push((Some(i), at, Shape::Box { half, yaw }, ColKind::Prop));
        }
    }

    /// A scanned prop standing at `at`. `loot` makes it searchable. Gives back which it was, for
    /// `lock`.
    pub fn place(&mut self, name: &'static str, at: Vec3, yaw: f32, loot: Option<(&str, u8, u8, LootTable, f32)>, rng: &mut StdRng) -> usize {
        if self.shell {
            return 0;
        }
        let prop = self.kit.props[name].clone();
        let size = prop.size;
        let loot = loot.map(|(label, w, h, table, radius)| {
            self.boxes += 1;
            Loot { label: label.into(), grid: (w, h), table, items: roll_loot_in(table, Some(self.land), rng), radius, nth: self.boxes - 1 }
        });
        let metal = !matches!(name, "box" | "cupboard" | "desk" | "drawers" | "low_table" | "sideboard" | "sofa" | "suitcase" | "weapon_crate");
        let i = self.thing(Thing { prop: Some(prop), at: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), name, loot, lock: None, metal, door: None, nth: 0 });
        self.out.solids.push((Some(i), at + Vec3::Y * size.y * 0.5, Shape::Box { half: size * 0.5, yaw }, ColKind::Prop));
        i
    }

    /// What's in a computer, standing at `at` (`household::deliver` draws it). It has dice and a
    /// number of its own, so that everything else in the building stays as it was.
    pub fn computer(&mut self, rig: Rig, at: Vec3, yaw: f32) {
        if self.shell {
            return;
        }
        let spot = (at.x.to_bits() as u64) << 32 ^ (at.z.to_bits() as u64) ^ (at.y.to_bits() as u64).rotate_left(23);
        let rng = &mut StdRng::seed_from_u64(spot ^ (self.batch as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        self.computers += 1;
        let (solid, (table, grid)) = (rig.solid(), rig.loot());
        let (turn, (middle, half)) = (Quat::from_rotation_y(yaw), solid[0]);
        let radius = (half.max_element() * 1.2).min(0.8);
        let loot = Loot { label: rig.label().into(), grid, table, items: roll_loot_in(table, Some(self.land), rng), radius, nth: COMPUTERS + self.computers - 1 };
        // (`player::focus` looks for a thing a little above where it is.)
        let from = at + turn * middle - Vec3::Y * radius * 0.6;
        let i = self.thing(Thing { prop: None, at: Transform::from_translation(from).with_rotation(turn), name: "Computer", loot: Some(loot), lock: None, metal: true, door: None, nth: 0 });
        for (c, half) in solid {
            self.out.solids.push((Some(i), at + turn * c, Shape::Box { half, yaw }, ColKind::Prop));
        }
    }

    /// Something to search that's drawn already, its middle at `at`: a fridge, a run of cupboards.
    /// `half`: how big it is, if there's nothing there yet to bump into.
    pub fn store(&mut self, label: &str, at: Vec3, yaw: f32, (w, h, table, radius): (u8, u8, LootTable, f32), half: Option<Vec3>, rng: &mut StdRng) {
        if self.shell {
            return;
        }
        self.boxes += 1;
        let loot = Loot { label: label.into(), grid: (w, h), table, items: roll_loot_in(table, Some(self.land), rng), radius, nth: self.boxes - 1 };
        let i = self.thing(Thing { prop: None, at: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), name: "Cupboards", loot: Some(loot), lock: None, metal: half.is_some(), door: None, nth: 0 });
        if let Some(half) = half {
            self.out.solids.push((Some(i), at, Shape::Box { half, yaw }, ColKind::Prop));
        }
    }

    /// Somewhere a thing might have been left out: on a desk, or a bench. Dice of its own, so that
    /// what's in the cupboards doesn't depend on it.
    pub fn loose(&mut self, at: Vec3, yaw: f32, table: LootTable) {
        if self.shell {
            return;
        }
        let spot = (at.x.to_bits() as u64) << 32 ^ (at.z.to_bits() as u64) ^ (at.y.to_bits() as u64).rotate_left(17);
        let rng = &mut StdRng::seed_from_u64(spot ^ (self.batch as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let items = roll_loot_in(table, Some(self.land), rng);
        let turn = yaw + rand::Rng::random_range(rng, -0.6..0.6);
        self.out.loose.push((Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn)), table, items));
    }

    /// The same, on top of a prop that's standing at `at`.
    pub fn on_top(&mut self, prop: &str, at: Vec3, yaw: f32, table: LootTable) {
        let high = self.kit.props[prop].size.y;
        self.loose(at + Vec3::Y * high, yaw, table);
    }

    /// The locked door of a room, `at` the bottom of its middle, opening towards `into` along its
    /// own z.
    pub fn door(&mut self, at: Vec3, yaw: f32, size: Vec3, into: f32, mat: Mat, key: ItemId) {
        if self.shell {
            return;
        }
        self.boxes += 1;
        let metal = crate::goods::is_marked(key);
        let i = self.out.things.len();
        self.out.things.push(Thing { prop: None, at: Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), name: "Locked door", loot: None, lock: Some(Lock::Room(key)), metal, door: Some((size, mat, into)), nth: self.boxes - 1 });
        self.out.solids.push((Some(i), at + Vec3::Y * size.y * 0.5, Shape::Box { half: size * 0.5, yaw }, ColKind::Masonry));
    }

    pub fn lock(&mut self, thing: usize, lock: Lock) {
        if let Some(t) = self.out.things.get_mut(thing) {
            t.lock = Some(lock);
        }
    }

    /// What the floor sounds like underfoot.
    pub fn floor(&mut self, made: Ground) {
        self.out.floor = Some(made);
    }

    /// A room's own dim light, filling a box (see `street::InteriorLight`).
    pub fn room(&mut self, at: Transform) {
        if !self.shell {
            self.out.rooms.push(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slab_is_the_same_box_as_ever() {
        let size = Vec3::new(3.0, 1.2, 0.25);
        let mut g = Geo::default();
        g.slab(Vec3::ZERO, Quat::IDENTITY, size, 2.0);
        let was = crate::building::box_mesh(size, 2.0);
        let Some(VertexAttributeValues::Float32x3(p)) = was.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(VertexAttributeValues::Float32x2(uv)) = was.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
        let Some(VertexAttributeValues::Float32x4(tan)) = was.attribute(Mesh::ATTRIBUTE_TANGENT) else { panic!() };
        for i in 0..24 {
            assert!(Vec3::from(g.pos[i]).distance(Vec3::from(p[i])) < 1e-4 && Vec2::from(g.uv[i]).distance(Vec2::from(uv[i])) < 1e-4, "corner {i}");
            assert!(Vec4::from(g.tan[i]).distance(Vec4::from(tan[i])) < 1e-3, "tangent {i}: {:?} was {:?}", g.tan[i], tan[i]);
        }
        // Turned as its own mesh, or gathered in turned: the same.
        let tf = Transform::from_xyz(4.0, 1.0, -2.0).with_rotation(Quat::from_rotation_y(0.7));
        let (mut a, mut b) = (Geo::default(), Geo::default());
        a.slab(tf.translation, tf.rotation, size, 2.0);
        b.add(&was, &tf);
        for i in 0..24 {
            assert!(Vec3::from(a.pos[i]).distance(Vec3::from(b.pos[i])) < 1e-3 && Vec3::from(a.nrm[i]).distance(Vec3::from(b.nrm[i])) < 1e-3);
        }
    }
}
