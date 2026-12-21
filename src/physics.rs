//! Lightweight collision and ray casting against trees, rocks and structures.
//!
//! A spatial hash of simple shapes keeps this fast without pulling in a physics engine.
//! Swap in Avian or Rapier later if you need ragdolls or rigid bodies.

use bevy::prelude::*;
use std::collections::HashMap;

const CELL: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColKind {
    Tree,
    Rock,
    Ore,
    Structure,
    Prop,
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
        let (a, b) = (cell_of(lo), cell_of(hi));
        for x in a.0..=b.0 {
            for z in a.1..=b.1 {
                self.cells.entry((x, z)).or_default().push(id);
            }
        }
        self.by_entity.entry(c.entity).or_default().push(id);
    }

    pub fn remove_entity(&mut self, e: Entity) {
        let Some(ids) = self.by_entity.remove(&e) else { return };
        for id in ids {
            if let Some(c) = self.items[id].take() {
                let (lo, hi) = c.bounds_xz();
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
            for &id in ids {
                if let Some(c) = self.items[id].as_mut() {
                    c.solid = solid;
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

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        let mut visited: Vec<usize> = Vec::new();
        let steps = (max / (CELL * 0.5)).ceil() as i32 + 1;
        for s in 0..=steps {
            let p = origin + dir * (s as f32 * CELL * 0.5).min(max);
            let c0 = cell_of(p.xz());
            for x in c0.0 - 1..=c0.0 + 1 {
                for z in c0.1 - 1..=c0.1 + 1 {
                    let Some(v) = self.cells.get(&(x, z)) else { continue };
                    for &id in v {
                        if visited.contains(&id) {
                            continue;
                        }
                        visited.push(id);
                        let Some(c) = self.items[id] else { continue };
                        if !c.solid {
                            continue;
                        }
                        if let Some((t, n)) = ray_shape(origin, dir, &c) {
                            if t <= max && best.as_ref().is_none_or(|b| t < b.dist) {
                                best = Some(RayHit { dist: t, point: origin + dir * t, normal: n, entity: Some(c.entity), kind: Some(c.kind) });
                            }
                        }
                    }
                }
            }
            if let Some(b) = &best {
                if b.dist < s as f32 * CELL * 0.5 - CELL {
                    break;
                }
            }
        }
        best
    }
}

fn ray_shape(o: Vec3, d: Vec3, c: &Collider) -> Option<(f32, Vec3)> {
    match c.shape {
        Shape::Cyl { r, h } => {
            let oc = o.xz() - c.pos.xz();
            let dd = d.xz();
            let a = dd.length_squared();
            if a < 1e-8 {
                return None;
            }
            let b = oc.dot(dd);
            let cc = oc.length_squared() - r * r;
            let disc = b * b - a * cc;
            if disc < 0.0 {
                return None;
            }
            let t = (-b - disc.sqrt()) / a;
            if t < 0.0 {
                return None;
            }
            let y = o.y + d.y * t;
            if y < c.pos.y || y > c.pos.y + h {
                return None;
            }
            let p = o + d * t;
            let n = Vec3::new(p.x - c.pos.x, 0.0, p.z - c.pos.z).normalize_or(Vec3::Y);
            Some((t, n))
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
            Some((tmin, Quat::from_rotation_y(yaw) * n))
        }
    }
}

/// Ray against a vertical capsule (used for characters). Returns distance and whether it hit the head.
pub fn ray_capsule(o: Vec3, d: Vec3, feet: Vec3, radius: f32, height: f32) -> Option<(f32, bool)> {
    // Head sphere first.
    let head = feet + Vec3::Y * (height - 0.12);
    let head_hit = ray_sphere(o, d, head, 0.13);
    let a = feet + Vec3::Y * radius;
    let b = feet + Vec3::Y * (height - 0.3);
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
