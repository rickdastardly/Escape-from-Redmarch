//! What's under a pair of feet. A ray goes straight down from the knee, finds the floor, the crate
//! or the earth you're standing on, and says what it's made of. That decides the sound of a step,
//! how far off it's heard, how well your boots hold and how hard the going is.

use crate::{
    region::{Build, REGION, Way},
    physics::{ColKind, Colliders},
    street, village,
    terrain::Terrain,
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Ground {
    #[default]
    Grass,
    /// Needles, leaves and twigs under the trees.
    Litter,
    Dirt,
    Mud,
    Gravel,
    Rock,
    Tarmac,
    Concrete,
    Tile,
    Wood,
    Metal,
    Water,
}

impl Ground {
    /// How far a step on it carries, compared with a pavement.
    pub fn loud(self) -> f32 {
        match self {
            Ground::Grass => 0.8,
            Ground::Dirt => 0.85,
            Ground::Mud => 0.9,
            Ground::Rock => 0.95,
            Ground::Tarmac | Ground::Concrete => 1.0,
            Ground::Tile => 1.1,
            Ground::Wood => 1.15,
            Ground::Litter => 1.2,
            Ground::Gravel => 1.4,
            Ground::Water => 1.45,
            Ground::Metal => 1.5,
        }
    }

    /// How well boots hold: less and you slide further before you stop or turn.
    pub fn grip(self) -> f32 {
        match self {
            Ground::Tarmac | Ground::Concrete => 1.0,
            Ground::Wood | Ground::Rock => 0.94,
            Ground::Tile | Ground::Dirt => 0.9,
            Ground::Grass | Ground::Metal => 0.86,
            Ground::Litter | Ground::Gravel => 0.78,
            Ground::Water => 0.7,
            Ground::Mud => 0.6,
        }
    }

    /// How much of your pace it leaves you.
    pub fn going(self) -> f32 {
        match self {
            Ground::Mud => 0.88,
            Ground::Gravel => 0.96,
            Ground::Litter => 0.97,
            _ => 1.0,
        }
    }
}

/// Where you're standing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footing {
    pub kind: Ground,
    pub height: f32,
}

/// Feel for the ground below `feet`: straight down, then a hand's width to each side if that
/// misses (you can stand on an edge). None in mid-air.
pub fn under(feet: Vec3, terrain: &Terrain, colliders: &Colliders) -> Option<Footing> {
    const KNEE: f32 = 0.4;
    let earth = terrain.height(feet.x, feet.z);
    let mut best: Option<Footing> = None;
    for off in [Vec3::ZERO, Vec3::X * 0.18, Vec3::NEG_X * 0.18, Vec3::Z * 0.18, Vec3::NEG_Z * 0.18] {
        let Some(h) = colliders.raycast(feet + off + Vec3::Y * KNEE, Vec3::NEG_Y, KNEE + 0.25).filter(|h| h.normal.y > 0.7 && h.point.y > earth - 0.02) else { continue };
        let kind = h.entity.and_then(|e| colliders.made_of(e)).unwrap_or_else(|| of_kind(h.kind));
        best = Some(Footing { kind, height: h.point.y });
        break;
    }
    let best = best.or_else(|| (feet.y - earth < 0.3).then(|| Footing { kind: soil(feet.x, feet.z, terrain), height: earth }))?;
    let wet = terrain.water_at(feet.x, feet.z) > best.height + 0.05;
    Some(if wet { Footing { kind: Ground::Water, ..best } } else { best })
}

/// The usual stuff of a kind of thing, where nobody has said.
fn of_kind(kind: Option<ColKind>) -> Ground {
    match kind {
        Some(ColKind::Masonry | ColKind::Rampart) => Ground::Concrete,
        Some(ColKind::Rock | ColKind::Ore) => Ground::Rock,
        _ => Ground::Wood,
    }
}

/// What the open ground is at a spot: the same rules that paint it (terrain.rs, terrain_mat.rs).
pub fn soil(x: f32, z: f32, terrain: &Terrain) -> Ground {
    if street::in_street(x, z, 0.0) {
        return if street::on_road(z) { Ground::Tarmac } else { Ground::Concrete };
    }
    let p = Vec2::new(x, z);
    for s in REGION.sites_near(p) {
        let l = s.local(p);
        match s.build {
            Build::Street { len, .. } if l.x.abs() < len * 0.5 && l.y.abs() < street::ROAD_HALF => return Ground::Tarmac,
            Build::Circus { ref spokes, r } if l.length() < r && spokes.iter().any(|a| {
                let d = Vec2::from_angle(*a);
                l.dot(d) > 0.0 && l.perp_dot(d).abs() < street::ROAD_HALF
            }) => return Ground::Tarmac,
            Build::Junction { .. } if l.abs().max_element() < street::ROAD_HALF + street::WALK => return Ground::Tarmac,
            _ => {}
        }
    }
    if terrain.holes.at(p).is_some() {
        return Ground::Dirt;
    }
    let road = REGION.road(p);
    if let Some((r, d)) = road {
        match r.way {
            Way::Tarmac if d < 3.1 => return Ground::Tarmac,
            Way::Lane if d < 1.7 => return Ground::Gravel,
            _ => {}
        }
    }
    if village::lane_dist(x, z) < 1.7 {
        return Ground::Gravel;
    }
    if terrain.normal(x, z).y < 0.79 {
        return Ground::Rock;
    }
    // The wheel ruts either side of a track's middle hold the wet.
    let track = street::track_dist(x, z).min(village::path_dist(x, z)).min(road.map_or(f32::MAX, |r| r.1));
    if track < 1.7 {
        return if (0.55..1.15).contains(&track) { Ground::Mud } else { Ground::Dirt };
    }
    if terrain.height(x, z) < terrain.water_at(x, z) + 0.7 {
        return Ground::Mud;
    }
    if street::flatten_weight(x, z) > 0.8 {
        return Ground::Dirt;
    }
    if terrain.forest(x, z) > 0.5 { Ground::Litter } else { Ground::Grass }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{Collider, Shape};

    #[test]
    fn a_ray_down_tells_a_floor_from_the_earth() {
        let t = Terrain::flat();
        let y = t.height(0.0, 0.0);
        let mut c = Colliders::default();
        let e = Entity::from_raw_u32(1).unwrap();
        c.add(Collider { entity: e, pos: Vec3::new(0.0, y + 0.1, 0.0), shape: Shape::Box { half: Vec3::new(1.0, 0.1, 1.0), yaw: 0.0 }, kind: ColKind::Structure, solid: true });
        let on = |c: &Colliders, x: f32, up: f32| under(Vec3::new(x, y + up, 0.0), &t, c);
        assert_eq!(on(&c, 0.0, 0.2).unwrap().kind, Ground::Wood);
        // Standing on the very edge still counts.
        assert_eq!(on(&c, 1.1, 0.2).unwrap().kind, Ground::Wood);
        c.paint(e, Ground::Metal);
        assert_eq!(on(&c, 0.0, 0.2).unwrap().kind, Ground::Metal);
        let earth = on(&c, 4.0, 0.0).unwrap();
        assert!(!matches!(earth.kind, Ground::Wood | Ground::Metal) && (earth.height - y).abs() < 1e-3);
        assert_eq!(on(&c, 4.0, 1.5), None, "in the air");
    }

    #[test]
    fn the_street_and_the_woods_sound_different() {
        let t = Terrain::generate(crate::terrain::SEED);
        assert_eq!(soil(0.0, street::ROAD_Z, &t), Ground::Tarmac);
        assert_eq!(soil(0.0, street::ROAD_Z + 6.0, &t), Ground::Concrete);
        let mut seen = std::collections::HashSet::new();
        for i in 0..120 {
            for j in 0..120 {
                let (x, z) = (-1980.0 + i as f32 * 33.0, -1980.0 + j as f32 * 33.0);
                if t.in_play_area(x, z) {
                    seen.insert(soil(x, z, &t));
                }
            }
        }
        for g in [Ground::Grass, Ground::Litter, Ground::Dirt, Ground::Mud, Ground::Rock] {
            assert!(seen.contains(&g), "no {g:?} anywhere");
        }
    }

    #[test]
    fn nothing_is_silent_and_nothing_is_ice() {
        for g in [Ground::Grass, Ground::Litter, Ground::Dirt, Ground::Mud, Ground::Gravel, Ground::Rock, Ground::Tarmac, Ground::Concrete, Ground::Tile, Ground::Wood, Ground::Metal, Ground::Water] {
            assert!((0.7..1.6).contains(&g.loud()) && (0.5..=1.0).contains(&g.grip()) && (0.8..=1.0).contains(&g.going()), "{g:?}");
        }
    }
}
