//! Lightweight collision and ray casting against trees, rocks and structures.
//!
//! A spatial hash of simple shapes keeps this fast without pulling in a physics engine.
//! Swap in Avian or Rapier later if you need ragdolls or rigid bodies.

use bevy::prelude::*;
use std::collections::HashMap;

const CELL: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColKind {
    Tree,
    Rock,
    Ore,
    Structure,
    /// Brick and block walls of the old buildings: nothing goes through them.
    Masonry,
    Prop,
    /// Stone, steel and sandbags that you built: nothing goes through them, but they can be broken.
    Rampart,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Vertical cylinder; `pos` is the centre of its base.
    Cyl { r: f32, h: f32 },
    /// Box rotated about Y; `pos` is its centre.
    Box { half: Vec3, yaw: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Collider {
    pub entity: Entity,
    pub pos: Vec3,
    pub shape: Shape,
    pub kind: ColKind,
    pub solid: bool,
}

impl Collider {
    /// A wall, a floor or a door, which you can't reach through. Furniture you can reach over.
    fn shuts_off(&self) -> bool {
        match (self.kind, self.shape) {
            (ColKind::Masonry, _) => true,
            (ColKind::Structure | ColKind::Rampart, Shape::Box { half, .. }) => half.x.min(half.z) < 0.18 && half.max_element() > 0.4 || half.x.min(half.z) > 1.2,
            _ => false,
        }
    }

    fn bounds_xz(&self) -> (Vec2, Vec2) {
        match self.shape {
            Shape::Cyl { r, .. } => (self.pos.xz() - Vec2::splat(r), self.pos.xz() + Vec2::splat(r)),
            Shape::Box { half, .. } => {
                let r = half.x.hypot(half.z);
                (self.pos.xz() - Vec2::splat(r), self.pos.xz() + Vec2::splat(r))
            }
        }
    }

    pub fn top(&self) -> f32 {
        match self.shape {
            Shape::Cyl { h, .. } => self.pos.y + h,
            Shape::Box { half, .. } => self.pos.y + half.y,
        }
    }
}

#[derive(Resource, Default)]
pub struct Colliders {
    items: Vec<Option<Collider>>,
    free: Vec<usize>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    by_entity: HashMap<Entity, Vec<usize>>,
    /// What the top of a thing is made of, where its kind doesn't say (ground.rs).
    made: HashMap<Entity, crate::ground::Ground>,
    /// Where something solid came, went, opened or shut, in order (nav.rs).
    changes: Vec<(Vec2, Vec2)>,
    /// How many there have been before those.
    past: usize,
}

fn cell_of(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

pub struct RayHit {
    pub dist: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub entity: Option<Entity>,
    pub kind: Option<ColKind>,
    /// How far the ray travels inside the shape before coming out the other side.
    pub thick: f32,
}

impl Colliders {
    pub fn add(&mut self, c: Collider) {
        let id = if let Some(i) = self.free.pop() {
            self.items[i] = Some(c);
            i
        } else {
            self.items.push(Some(c));
            self.items.len() - 1
        };
        let (lo, hi) = c.bounds_xz();
        if c.solid {
            self.changed((lo, hi));
        }
        let (a, b) = (cell_of(lo), cell_of(hi));
        for x in a.0..=b.0 {
            for z in a.1..=b.1 {
                self.cells.entry((x, z)).or_default().push(id);
            }
        }
        self.by_entity.entry(c.entity).or_default().push(id);
    }

    /// How many there are, and how many times something solid has come or gone.
    pub fn size(&self) -> (usize, usize) {
        (self.items.len() - self.free.len(), self.past + self.changes.len())
    }

    /// Everything solid there is.
    #[cfg(test)]
    pub fn all(&self) -> Vec<Collider> {
        self.items.iter().flatten().filter(|c| c.solid).copied().collect()
    }

    /// Everything solid that's come or gone since the first `seen`, or nothing if that's too far
    /// back to say, and how many that makes.
    pub fn changes(&self, seen: usize) -> (Option<&[(Vec2, Vec2)]>, usize) {
        (seen.checked_sub(self.past).and_then(|s| self.changes.get(s..)), self.past + self.changes.len())
    }

    fn changed(&mut self, at: (Vec2, Vec2)) {
        if self.changes.len() > 16_000 {
            self.changes.drain(..8_000);
            self.past += 8_000;
        }
        self.changes.push(at);
    }

    /// Say what something is made of, for feet.
    pub fn paint(&mut self, e: Entity, made: crate::ground::Ground) {
        self.made.insert(e, made);
    }

    pub fn made_of(&self, e: Entity) -> Option<crate::ground::Ground> {
        self.made.get(&e).copied()
    }

    pub fn remove_entity(&mut self, e: Entity) {
        self.made.remove(&e);
        let Some(ids) = self.by_entity.remove(&e) else { return };
        for id in ids {
            if let Some(c) = self.items[id].take() {
                let (lo, hi) = c.bounds_xz();
                if c.solid {
                    self.changed((lo, hi));
                }
                let (a, b) = (cell_of(lo), cell_of(hi));
                for x in a.0..=b.0 {
                    for z in a.1..=b.1 {
                        if let Some(v) = self.cells.get_mut(&(x, z)) {
                            v.retain(|&i| i != id);
                        }
                    }
                }
                self.free.push(id);
            }
        }
    }

    pub fn set_solid(&mut self, e: Entity, solid: bool) {
        if let Some(ids) = self.by_entity.get(&e) {
            for id in ids.clone() {
                let Some(c) = self.items[id].as_mut() else { continue };
                let at = (c.solid != solid).then(|| c.bounds_xz());
                c.solid = solid;
                if let Some(at) = at {
                    self.changed(at);
                }
            }
        }
    }

    pub fn near(&self, p: Vec2, r: f32) -> Vec<Collider> {
        let (a, b) = (cell_of(p - Vec2::splat(r)), cell_of(p + Vec2::splat(r)));
        let mut ids: Vec<usize> = Vec::new();
        for x in a.0..=b.0 {
            for z in a.1..=b.1 {
                if let Some(v) = self.cells.get(&(x, z)) {
                    ids.extend_from_slice(v);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().filter_map(|i| self.items[i]).collect()
    }

    /// Everything solid within `r` of `p`, a line each, for trying things out in a real place
    /// without starting the game (`HOLDOUT_WALLS=<file>` in devview.rs, and the tests in ai.rs).
    pub fn write_down(&self, p: Vec2, r: f32) -> String {
        let line = |c: &Collider| {
            let (n, a, b, d, yaw) = match c.shape {
                Shape::Cyl { r, h } => ("cyl", r, h, 0.0, 0.0),
                Shape::Box { half, yaw } => ("box", half.x, half.y, half.z, yaw),
            };
            format!("{n} {:?} {:.2} {:.2} {:.2} {a:.2} {b:.2} {d:.2} {yaw:.3}\n", c.kind, c.pos.x, c.pos.y, c.pos.z)
        };
        self.near(p, r).iter().filter(|c| c.solid && c.pos.xz().distance(p) < r).map(line).collect()
    }

    #[cfg(test)]
    pub fn read_back(text: &str) -> Self {
        let mut all = Self::default();
        for (n, l) in text.lines().enumerate() {
            let w: Vec<&str> = l.split(' ').collect();
            let f = |i: usize| w[i].parse::<f32>().unwrap();
            let kind = match w[1] {
                "Tree" => ColKind::Tree,
                "Rock" => ColKind::Rock,
                "Ore" => ColKind::Ore,
                "Structure" => ColKind::Structure,
                "Masonry" => ColKind::Masonry,
                "Rampart" => ColKind::Rampart,
                _ => ColKind::Prop,
            };
            let shape = if w[0] == "cyl" { Shape::Cyl { r: f(5), h: f(6) } } else { Shape::Box { half: Vec3::new(f(5), f(6), f(7)), yaw: f(8) } };
            all.add(Collider { entity: Entity::from_raw_u32(n as u32 + 10_000).unwrap(), pos: Vec3::new(f(2), f(3), f(4)), shape, kind, solid: true });
        }
        all
    }

    /// Push a vertical capsule (feet at `pos`) out of solid shapes, in the horizontal plane.
    pub fn resolve(&self, pos: &mut Vec3, radius: f32, height: f32) -> bool {
        let mut hit = false;
        for c in self.near(pos.xz(), radius + 3.0) {
            if !c.solid {
                continue;
            }
            // Ignore things we are standing on or that are above our head.
            let (bottom, top) = match c.shape {
                Shape::Cyl { h, .. } => (c.pos.y, c.pos.y + h),
                Shape::Box { half, .. } => (c.pos.y - half.y, c.pos.y + half.y),
            };
            if top <= pos.y + 0.45 || bottom >= pos.y + height {
                continue;
            }
            match c.shape {
                Shape::Cyl { r, .. } => {
                    let d = pos.xz() - c.pos.xz();
                    let min = r + radius;
                    let len = d.length();
                    if len < min {
                        let n = if len > 1e-4 { d / len } else { Vec2::X };
                        let p = c.pos.xz() + n * min;
                        pos.x = p.x;
                        pos.z = p.y;
                        hit = true;
                    }
                }
                Shape::Box { half, yaw } => {
                    let rot = Quat::from_rotation_y(-yaw);
                    let local = rot * (*pos - c.pos);
                    let closest = Vec2::new(local.x.clamp(-half.x, half.x), local.z.clamp(-half.z, half.z));
                    let d = Vec2::new(local.x, local.z) - closest;
                    let len = d.length();
                    if len < radius {
                        let push = if len > 1e-4 {
                            d / len * (radius - len)
                        } else {
                            // Centre inside the box: push out along the shallowest axis.
                            let px = half.x + radius - local.x.abs();
                            let pz = half.z + radius - local.z.abs();
                            if px < pz { Vec2::new(px * local.x.signum(), 0.0) } else { Vec2::new(0.0, pz * local.z.signum()) }
                        };
                        let world = Quat::from_rotation_y(yaw) * Vec3::new(push.x, 0.0, push.y);
                        *pos += world;
                        hit = true;
                    }
                }
            }
        }
        hit
    }

    /// Highest walkable surface (top of a box) under the feet, within step height.
    pub fn floor_under(&self, pos: Vec3, radius: f32, step: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for c in self.near(pos.xz(), radius + 3.0) {
            if !c.solid {
                continue;
            }
            if let Shape::Box { half, yaw } = c.shape {
                let local = Quat::from_rotation_y(-yaw) * (pos - c.pos);
                if local.x.abs() <= half.x + radius * 0.5 && local.z.abs() <= half.z + radius * 0.5 {
                    let top = c.pos.y + half.y;
                    if top <= pos.y + step && best.is_none_or(|b| top > b) {
                        best = Some(top);
                    }
                }
            }
        }
        best
    }

    /// How high something at `p` has to come up to be out from under a floor: `None` if it isn't in a
    /// foundation, or in the crawl space beneath one.
    pub fn out_from_under(&self, p: Vec3) -> Option<f32> {
        let tops = self.near(p.xz(), 3.0).into_iter().filter_map(|c| {
            let Shape::Box { half, yaw } = c.shape else { return None };
            let local = Quat::from_rotation_y(-yaw) * (p - c.pos);
            let (top, bottom) = (c.pos.y + half.y, c.pos.y - half.y);
            let over = c.solid && half.x.min(half.z) > 0.6 && matches!(c.kind, ColKind::Masonry | ColKind::Structure | ColKind::Rampart) && local.x.abs() <= half.x && local.z.abs() <= half.z;
            (over && top > p.y + 0.04 && (bottom < p.y + 0.05 || bottom < p.y + 0.9 && top < p.y + 1.6)).then_some(top)
        });
        tops.max_by(f32::total_cmp)
    }

    /// Whether a body `height` tall fits standing at `pos`.
    pub fn room_at(&self, pos: Vec3, radius: f32, height: f32) -> bool {
        let mut p = pos;
        !self.resolve(&mut p, radius, height)
    }

    /// The nearest solid thing along a ray. Walks the grid cell by cell and stops as soon as
    /// nothing further on could be nearer.
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        let flat = dir.xz();
        let mut cell = cell_of(origin.xz());
        let last = cell_of((origin + dir * max).xz());
        // Along the ray: how far to the next cell each way, and how far across a whole one.
        let step = (flat.x.signum() as i32, flat.y.signum() as i32);
        let edge = |c: i32, s: i32| (c + (s > 0) as i32) as f32 * CELL;
        let reach = |e: f32, o: f32, d: f32| if d.abs() < 1e-6 { f32::INFINITY } else { (e - o) / d };
        let mut next = Vec2::new(reach(edge(cell.0, step.0), origin.x, flat.x), reach(edge(cell.1, step.1), origin.z, flat.y));
        let across = Vec2::new(reach(CELL, 0.0, flat.x.abs()), reach(CELL, 0.0, flat.y.abs()));
        for _ in 0..=(last.0 - cell.0).abs() + (last.1 - cell.1).abs() + 1 {
            for &id in self.cells.get(&cell).into_iter().flatten() {
                let Some(c) = self.items[id] else { continue };
                if !c.solid {
                    continue;
                }
                // Nowhere near the line, seen from above.
                let r = match c.shape {
                    Shape::Cyl { r, .. } => r,
                    Shape::Box { half, .. } => half.x.hypot(half.z),
                };
                if (c.pos.xz() - origin.xz()).perp_dot(flat).abs() > r * flat.length() + 0.01 && flat.length_squared() > 1e-6 {
                    continue;
                }
                if let Some((t, n, exit)) = ray_shape(origin, dir, &c) {
                    if t <= max && best.as_ref().is_none_or(|b| t < b.dist) {
                        best = Some(RayHit { dist: t, point: origin + dir * t, normal: n, entity: Some(c.entity), kind: Some(c.kind), thick: exit - t });
                    }
                }
            }
            let out = next.min_element();
            if out > max || best.as_ref().is_some_and(|b| b.dist < out) {
                break;
            }
            if next.x < next.y {
                cell.0 += step.0;
                next.x += across.x;
            } else {
                cell.1 += step.1;
                next.y += across.y;
            }
        }
        best
    }

    /// Whether you could put a hand on something at `to` from `from`, or there's a wall in between.
    /// Its own body, `of`, isn't in the way, nor is whatever's within `near` of it.
    pub fn within_reach(&self, from: Vec3, to: Vec3, near: f32, of: Entity) -> bool {
        let way = to - from;
        let far = way.length() - near;
        if far <= 0.0 {
            return true;
        }
        let mut clear = true;
        self.crossings(from, from + way.normalize() * far, |c, _| {
            clear = c.entity == of || !c.shuts_off();
            clear
        });
        clear
    }

    /// Everything solid that the straight line from `a` to `b` goes through, with how thick it is
    /// there, for what gets through it (hearing.rs). `each` says whether to carry on.
    pub fn crossings(&self, a: Vec3, b: Vec3, mut each: impl FnMut(&Collider, f32) -> bool) {
        let far = a.distance(b);
        let dir = (b - a).normalize_or_zero();
        if dir == Vec3::ZERO {
            return;
        }
        let flat = dir.xz();
        let (low, high) = (a.y.min(b.y), a.y.max(b.y));
        // A big thing is in several cells: these are the ones already counted.
        let mut done: [usize; 24] = [usize::MAX; 24];
        let mut n = 0;
        let mut cell = cell_of(a.xz());
        let last = cell_of(b.xz());
        let step = (flat.x.signum() as i32, flat.y.signum() as i32);
        let edge = |c: i32, s: i32| (c + (s > 0) as i32) as f32 * CELL;
        let reach = |e: f32, o: f32, d: f32| if d.abs() < 1e-6 { f32::INFINITY } else { (e - o) / d };
        let mut next = Vec2::new(reach(edge(cell.0, step.0), a.x, flat.x), reach(edge(cell.1, step.1), a.z, flat.y));
        let across = Vec2::new(reach(CELL, 0.0, flat.x.abs()), reach(CELL, 0.0, flat.y.abs()));
        for _ in 0..=(last.0 - cell.0).abs() + (last.1 - cell.1).abs() + 1 {
            for &id in self.cells.get(&cell).into_iter().flatten() {
                let Some(c) = self.items[id].as_ref().filter(|c| c.solid) else { continue };
                // Nowhere near the line: over it, under it, or off to one side.
                let (r, bottom) = match c.shape {
                    Shape::Cyl { r, .. } => (r, c.pos.y),
                    Shape::Box { half, .. } => (half.x.hypot(half.z), c.pos.y - half.y),
                };
                if bottom > high || c.top() < low || (c.pos.xz() - a.xz()).perp_dot(flat).abs() > r * flat.length() + 0.01 && flat.length_squared() > 1e-6 {
                    continue;
                }
                let Some((t, _, exit)) = ray_shape(a, dir, c).filter(|h| h.0 < far) else { continue };
                if done[..n.min(done.len())].contains(&id) {
                    continue;
                }
                done[n % done.len()] = id;
                n += 1;
                if !each(c, exit.min(far) - t) {
                    return;
                }
            }
            if next.min_element() > far {
                break;
            }
            if next.x < next.y {
                cell.0 += step.0;
                next.x += across.x;
            } else {
                cell.1 += step.1;
                next.y += across.y;
            }
        }
    }
}

/// Where a ray enters a shape, the normal there, and where it leaves.
fn ray_shape(o: Vec3, d: Vec3, c: &Collider) -> Option<(f32, Vec3, f32)> {
    match c.shape {
        Shape::Cyl { r, h } => {
            // Through the side, and through the top and bottom: whichever it's past last, it came in by.
            let oc = o.xz() - c.pos.xz();
            let dd = d.xz();
            let a = dd.length_squared();
            let cc = oc.length_squared() - r * r;
            let (side_in, side_out) = if a < 1e-8 {
                if cc > 0.0 {
                    return None;
                }
                (f32::MIN, f32::MAX)
            } else {
                let b = oc.dot(dd);
                let disc = b * b - a * cc;
                if disc < 0.0 {
                    return None;
                }
                ((-b - disc.sqrt()) / a, (-b + disc.sqrt()) / a)
            };
            let (low, high) = (c.pos.y - o.y, c.pos.y + h - o.y);
            let (cap_in, cap_out) = if d.y.abs() < 1e-8 {
                if low > 0.0 || high < 0.0 {
                    return None;
                }
                (f32::MIN, f32::MAX)
            } else {
                ((low / d.y).min(high / d.y), (low / d.y).max(high / d.y))
            };
            let (t, exit) = (side_in.max(cap_in), side_out.min(cap_out));
            if t < 0.0 || t > exit {
                return None;
            }
            let p = o + d * t;
            let n = if cap_in > side_in { Vec3::Y * -d.y.signum() } else { Vec3::new(p.x - c.pos.x, 0.0, p.z - c.pos.z).normalize_or(Vec3::Y) };
            Some((t, n, exit))
        }
        Shape::Box { half, yaw } => {
            let inv = Quat::from_rotation_y(-yaw);
            let lo = inv * (o - c.pos);
            let ld = inv * d;
            let mut tmin = f32::MIN;
            let mut tmax = f32::MAX;
            let mut axis = 0;
            for i in 0..3 {
                let (oi, di, hi) = (lo[i], ld[i], half[i]);
                if di.abs() < 1e-8 {
                    if oi.abs() > hi {
                        return None;
                    }
                } else {
                    let mut t1 = (-hi - oi) / di;
                    let mut t2 = (hi - oi) / di;
                    if t1 > t2 {
                        std::mem::swap(&mut t1, &mut t2);
                    }
                    if t1 > tmin {
                        tmin = t1;
                        axis = i;
                    }
                    tmax = tmax.min(t2);
                    if tmin > tmax {
                        return None;
                    }
                }
            }
            if tmin < 0.0 {
                return None;
            }
            let mut n = Vec3::ZERO;
            n[axis] = -ld[axis].signum();
            Some((tmin, Quat::from_rotation_y(yaw) * n, tmax))
        }
    }
}

/// Ray against a vertical capsule (used for characters). Returns distance and whether it hit the head.
pub fn ray_capsule(o: Vec3, d: Vec3, feet: Vec3, radius: f32, height: f32) -> Option<(f32, bool)> {
    ray_body(o, d, feet, feet + Vec3::Y * (height - 0.12), radius)
}

/// The same for someone whose head isn't straight over their feet: leaning, kneeling, running.
pub fn ray_body(o: Vec3, d: Vec3, feet: Vec3, skull: Vec3, radius: f32) -> Option<(f32, bool)> {
    // Head sphere first.
    let head_hit = ray_sphere(o, d, skull, 0.13);
    let a = feet + Vec3::Y * radius;
    let b = feet.lerp(skull, 0.8).with_y(skull.y - 0.18);
    // Sample the segment as a few spheres; accurate enough for gameplay.
    let mut best: Option<f32> = None;
    for i in 0..=6 {
        let p = a.lerp(b, i as f32 / 6.0);
        if let Some(t) = ray_sphere(o, d, p, radius) {
            if best.is_none_or(|bb| t < bb) {
                best = Some(t);
            }
        }
    }
    match (head_hit, best) {
        (Some(h), Some(bd)) if h <= bd + 0.05 => Some((h, true)),
        (Some(h), None) => Some((h, true)),
        (_, Some(bd)) => Some((bd, false)),
        _ => None,
    }
}

pub fn ray_sphere(o: Vec3, d: Vec3, c: Vec3, r: f32) -> Option<f32> {
    let oc = o - c;
    let b = oc.dot(d);
    let cc = oc.length_squared() - r * r;
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    (t >= 0.0).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{Rng, SeedableRng};

    /// The grid finds what looking at every single thing would.
    /// Swinging a pickaxe down at a rock hits the top of it, and a round over it still goes over.
    #[test]
    fn a_rock_can_be_hit_from_above() {
        let mut c = Colliders::default();
        c.add(Collider { entity: Entity::from_raw_u32(7).unwrap(), pos: Vec3::ZERO, shape: Shape::Cyl { r: 1.0, h: 1.0 }, kind: ColKind::Rock, solid: true });
        let eye = Vec3::new(-1.6, 1.7, 0.0);
        let hit = c.raycast(eye, (Vec3::new(0.0, 0.5, 0.0) - eye).normalize(), 2.3).expect("it went through the top");
        assert!((hit.point.y - 1.0).abs() < 1e-3 && hit.normal == Vec3::Y && hit.thick > 0.0, "{:?} {:?}", hit.point, hit.normal);
        assert!((c.raycast(Vec3::new(0.0, 3.0, 0.0), Vec3::NEG_Y, 5.0).unwrap().dist - 2.0).abs() < 1e-4);
        let side = c.raycast(Vec3::new(-3.0, 0.5, 0.0), Vec3::X, 5.0).unwrap();
        assert!((side.dist - 2.0).abs() < 1e-4 && side.normal.x < -0.99 && (side.thick - 2.0).abs() < 1e-3);
        assert!(c.raycast(Vec3::new(-3.0, 1.1, 0.0), Vec3::X, 9.0).is_none() && c.raycast(eye, Vec3::Y, 9.0).is_none());
    }

    #[test]
    fn rays_hit_what_they_should() {
        let all = Colliders::read_back(include_str!("../tests/market_row.txt"));
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let mut hits = 0;
        for i in 0..4000 {
            let o = Vec3::new(rng.random_range(-70.0..50.0), rng.random_range(0.2..6.0), rng.random_range(75.0..120.0));
            let d = if i % 10 == 0 { Vec3::NEG_Y } else { Vec3::new(rng.random_range(-1.0..1.0f32), rng.random_range(-0.2..0.2f32), rng.random_range(-1.0..1.0f32)).normalize() };
            let max = rng.random_range(1.0..70.0);
            let slow = all.items.iter().flatten().filter_map(|c| ray_shape(o, d, c)).map(|h| h.0).filter(|t| *t <= max).fold(f32::INFINITY, f32::min);
            let quick = all.raycast(o, d, max).map_or(f32::INFINITY, |h| h.dist);
            assert!(slow == quick || (slow - quick).abs() < 1e-3, "{o} {d} {max}: {slow} or {quick}");
            hits += slow.is_finite() as u32;
        }
        assert!(hits > 1000, "{hits}");
    }

    #[test]
    fn a_wall_is_in_the_way_and_a_table_is_not() {
        let e = |n: u32| Entity::from_raw_u32(n).unwrap();
        let mut c = Colliders::default();
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let chest = Vec3::new(0.0, 0.4, 1.6);
        c.add(Collider { entity: e(1), pos: Vec3::new(0.0, 0.3, 1.6), shape: Shape::Box { half: Vec3::new(0.52, 0.3, 0.32), yaw: 0.0 }, kind: ColKind::Structure, solid: true });
        c.add(Collider { entity: e(2), pos: Vec3::new(0.0, 0.45, 0.8), shape: Shape::Box { half: Vec3::new(0.8, 0.45, 0.3), yaw: 0.0 }, kind: ColKind::Prop, solid: true });
        assert!(c.within_reach(eye, chest, 0.2, e(1)));
        // A wall of your own between you and it, however thin.
        c.add(Collider { entity: e(3), pos: Vec3::new(0.0, 1.4, 1.1), shape: Shape::Box { half: Vec3::new(1.5, 1.4, 0.1), yaw: 0.0 }, kind: ColKind::Structure, solid: true });
        assert!(!c.within_reach(eye, chest, 0.2, e(1)));
        assert!(c.within_reach(eye.with_z(1.3), chest, 0.2, e(1)));
    }

    #[test]
    fn what_is_under_a_floor_comes_up_through_it() {
        let e = Entity::from_raw_u32(1).unwrap();
        let slab = |y: f32, h: f32| Collider { entity: e, pos: Vec3::new(0.0, y, 0.0), shape: Shape::Box { half: Vec3::new(1.5, h, 1.5), yaw: 0.0 }, kind: ColKind::Structure, solid: true };
        let mut c = Colliders::default();
        // A foundation two metres deep, and the flat roof over it.
        c.add(slab(1.0, 1.0));
        c.add(slab(4.9, 0.1));
        assert_eq!(c.out_from_under(Vec3::new(0.3, 0.2, 0.3)), Some(2.0));
        assert_eq!(c.out_from_under(Vec3::new(0.3, 2.0, 0.3)), None, "on the floor already");
        assert_eq!(c.out_from_under(Vec3::new(2.3, 0.2, 0.3)), None, "outside");
        // Boards over a gap.
        let mut c = Colliders::default();
        c.add(slab(0.5, 0.05));
        assert_eq!(c.out_from_under(Vec3::ZERO), Some(0.55));
    }
}
