//! The ground: a grid of heights, shaped to what stands on it (region.rs), with lakes and roads
//! let in, and mountains round the edge. It's drawn in squares, finer the nearer they are.

use crate::{
    holes::{Dug, Hole, Holes},
    region::{REGION, Way},
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};
use std::sync::{Arc, LazyLock};

/// From the middle of the map to its edge.
pub const HALF: f32 = 8192.0;
pub const LAKE: Vec2 = Vec2::new(62.0, -48.0);
/// How far a lake's surface reaches from its centre, for each metre of its size.
const WATER: f32 = 1.4;

#[derive(Resource, Clone)]
pub struct Terrain {
    heights: Arc<Heights>,
    /// The lake by the shelter.
    pub water: f32,
    /// Every lake's surface, in `REGION.lakes` order.
    waters: Vec<f32>,
    /// Ground level of the high street (see street.rs), flattened at generation.
    pub street_y: f32,
    /// Ground level of each village's shelf, in `village::VILLAGES` order.
    pub village_ys: Vec<f32>,
    forest: Arc<Fbm<Perlin>>,
    /// Potholes and craters.
    pub holes: Arc<Holes>,
}

/// The one map: everything is placed on this ground.
pub const SEED: u32 = 1987;
static MAP: LazyLock<Terrain> = LazyLock::new(|| Terrain::make(SEED));

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far from `a` to `b` the nearest point to `p` is, 0 to 1.
fn along(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    ((p - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0)
}

/// The side of a page of heights, and how far apart its points are: closely where there's a road,
/// a lake or something built, and half as closely in open country, which is most of the map.
const PAGE: f32 = 128.0;
const PAGES: usize = (HALF * 2.0 / PAGE) as usize;
const FINE: f32 = 2.0;
const OPEN: f32 = 4.0;

/// How high the ground is at every point of a grid. (Pages share the points along their edges, so
/// each can be read by itself.)
#[derive(Clone)]
struct Heights {
    /// Where each page starts in `all`, and how far apart its points are.
    pages: Vec<(u32, f32)>,
    all: Vec<f32>,
}

/// How many points there are along the side of a page.
const fn side(step: f32) -> usize {
    (PAGE / step) as usize + 1
}

impl Heights {
    fn blank() -> Self {
        let mut many = 0;
        let pages = (0..PAGES * PAGES)
            .map(|k| {
                let corner = Vec2::new((k % PAGES) as f32, (k / PAGES) as f32) * PAGE - HALF;
                let middle = (corner + PAGE * 0.5).abs().max_element() < crate::region::MIDDLE + PAGE;
                let step = if middle || REGION.anything_in(corner, PAGE) { FINE } else { OPEN };
                let at = many;
                many += side(step) * side(step);
                (at as u32, step)
            })
            .collect();
        Heights { pages, all: vec![0.0; many] }
    }

    fn page(p: Vec2) -> (usize, Vec2) {
        let g = (p + HALF).clamp(Vec2::ZERO, Vec2::splat(HALF * 2.0 - 0.01)) / PAGE;
        let (i, j) = (g.x as usize, g.y as usize);
        (j * PAGES + i, (g - Vec2::new(i as f32, j as f32)) * PAGE)
    }

    /// The height between the points of the grid.
    fn at(&self, p: Vec2) -> f32 {
        let (k, l) = Self::page(p);
        let (start, step) = self.pages[k];
        let (n, start) = (side(step), start as usize);
        let g = l / step;
        let (i, j) = ((g.x as usize).min(n - 2), (g.y as usize).min(n - 2));
        let (tx, tz) = (g.x - i as f32, g.y - j as f32);
        let k = start + j * n + i;
        let a = self.all[k] * (1.0 - tx) + self.all[k + 1] * tx;
        let b = self.all[k + n] * (1.0 - tx) + self.all[k + n + 1] * tx;
        a * (1.0 - tz) + b * tz
    }

    /// Work out every point from where it is and what it was, on all the processors at once.
    fn shape(&mut self, f: impl Fn(Vec2, f32) -> f32 + Sync) {
        let many = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        let mut hands: Vec<Vec<(Vec2, f32, &mut [f32])>> = (0..many).map(|_| Vec::new()).collect();
        let mut rest = &mut self.all[..];
        for (k, &(_, step)) in self.pages.iter().enumerate() {
            let (page, after) = rest.split_at_mut(side(step) * side(step));
            rest = after;
            hands[k % many].push((Vec2::new((k % PAGES) as f32, (k / PAGES) as f32) * PAGE - HALF, step, page));
        }
        std::thread::scope(|s| {
            for hand in hands {
                let f = &f;
                s.spawn(move || {
                    for (corner, step, page) in hand {
                        let n = side(step);
                        for (k, v) in page.iter_mut().enumerate() {
                            *v = f(corner + Vec2::new((k % n) as f32, (k / n) as f32) * step, *v);
                        }
                    }
                });
            }
        });
    }
}

impl Terrain {
    pub fn generate(seed: u32) -> Self {
        if seed == SEED { MAP.clone() } else { Self::make(seed) }
    }

    fn make(seed: u32) -> Self {
        let base = Fbm::<Perlin>::new(seed).set_octaves(5).set_frequency(0.0055);
        let detail = Fbm::<Perlin>::new(seed + 1).set_octaves(3).set_frequency(0.03);
        let forest = Fbm::<Perlin>::new(seed + 2).set_octaves(3).set_frequency(0.012);
        // Hills you can see from one valley to the next.
        let wide = Fbm::<Perlin>::new(seed + 3).set_octaves(3).set_frequency(0.0011);
        let crags = Fbm::<Perlin>::new(seed + 4).set_octaves(4).set_frequency(0.004);
        let r = &*REGION;
        // Where roads leave the map there's a pass through the mountains.
        let passes: Vec<Vec2> = r.roads.iter().filter(|w| w.way == Way::Tarmac).flat_map(|w| w.points.iter().step_by(4)).copied().filter(|p| p.abs().max_element() > HALF - 548.0).collect();
        // (The middle, and the ground just round it, is as it always was.)
        let raw = |p: Vec2| {
            let at = [p.x as f64, p.y as f64];
            let mut h = base.get(at) as f32 * 16.0 + detail.get(at) as f32 * 2.2;
            let from = p.length();
            if from > 230.0 {
                h += smoothstep(230.0, 800.0, from) * wide.get(at) as f32 * 74.0;
            }
            let edge = p.abs().max_element();
            if edge > HALF - 488.0 {
                let c = crags.get(at) as f32;
                let up = smoothstep(HALF - 428.0, HALF - 38.0, edge + c * 90.0);
                if up > 0.0 {
                    let pass = passes.iter().map(|q| q.distance_squared(p)).fold(f32::MAX, f32::min).sqrt();
                    h += up * up * (120.0 + 90.0 * (1.0 - c.abs() * 2.4)) * (0.06 + 0.94 * smoothstep(30.0, 260.0, pass));
                }
            }
            h
        };
        let mut heights = Heights::blank();
        heights.shape(|p, _| raw(p));
        // The high street sits on a level shelf at the average height of the ground under it.
        let mut street_y = 0.0;
        let mut samples = 0.0;
        let (sx, sz) = (crate::street::X1 - crate::street::X0, crate::street::Z1 - crate::street::Z0);
        for a in 0..12 {
            for b in 0..5 {
                street_y += raw(Vec2::new(crate::street::X0 + sx * (a as f32 + 0.5) / 12.0, crate::street::Z0 + sz * (b as f32 + 0.5) / 5.0));
                samples += 1.0;
            }
        }
        let street_y = street_y / samples;
        // Each village's shelf: the average of the ground across it.
        let village_ys: Vec<f32> = crate::village::VILLAGES
            .iter()
            .map(|v| {
                let (mut sum, mut k) = (0.0, 0.0);
                let reach = (v.r / 4.5).ceil() as i32;
                for a in -reach..=reach {
                    for b in -reach..=reach {
                        let q = v.centre + Vec2::new(a as f32, b as f32) * 4.5;
                        if q.distance(v.centre) <= v.r - 3.0 {
                            sum += raw(q);
                            k += 1.0;
                        }
                    }
                }
                sum / k
            })
            .collect();
        // The same for every place beyond the middle, and round each lake.
        let mean = |f: &dyn Fn(Vec2) -> Vec2| (0..144).map(|k| heights.at(f(Vec2::new((k % 12) as f32 + 0.5, (k / 12) as f32 + 0.5) / 6.0 - 1.0))).sum::<f32>() / 144.0;
        let lake_ys: Vec<f32> = r.lakes.iter().map(|l| mean(&|q| l.at + q * l.r * 1.2)).collect();
        // A full lake's surface, this far under the ground round it.
        const BANK: f32 = 5.0;
        let mut shelf_ys: Vec<f32> = Vec::with_capacity(r.shelves.len());
        for (i, s) in r.shelves.iter().enumerate() {
            use crate::region::Base;
            let from = match s.base {
                Base::Own => mean(&|q| s.frame.out(q * s.half)),
                Base::Before => shelf_ys[i - 1],
                Base::Shore => {
                    let near = |l: &crate::region::Lake| l.at.distance(s.frame.at) - l.r;
                    let k = (0..r.lakes.len()).min_by(|a, b| near(&r.lakes[*a]).total_cmp(&near(&r.lakes[*b]))).unwrap();
                    lake_ys[k] - BANK + 1.7
                }
            };
            // Nothing round a full lake is lower than its water.
            let wet = r.lakes.iter().zip(&lake_ys).filter(|(l, _)| l.full && l.at.distance(s.frame.at) < l.r * 2.1).map(|(_, y)| y - BANK + 1.5).fold(f32::MIN, f32::max);
            shelf_ys.push(from.max(wet) + s.lift);
        }
        heights.shape(|p, mut h| {
            let (x, z) = (p.x, p.y);
            // Keep the spawn clearing gentle.
            let spawn = 1.0 - smoothstep(10.0, 34.0, p.length());
            h = h * (1.0 - spawn * 0.7) + spawn * 0.7 * 1.5;
            for &i in r.lakes_near(p) {
                let l = &r.lakes[i as usize];
                let d = l.out(p);
                if i > 0 {
                    h += (lake_ys[i as usize] - h) * (1.0 - smoothstep(1.15, 1.65, d));
                }
                h -= (7.0 + l.r / 30.0) * (1.0 - smoothstep(0.55, 1.5, d));
            }
            if p.abs().max_element() < crate::region::MIDDLE + 20.0 {
                let s = crate::street::flatten_weight(x, z);
                h = h * (1.0 - s) + street_y * s;
                for (v, vy) in crate::village::VILLAGES.iter().zip(&village_ys) {
                    let w = v.weight(x, z);
                    h = h * (1.0 - w) + vy * w;
                }
            }
            for &i in r.shelves_near(p) {
                h += (shelf_ys[i as usize] - h) * r.shelves[i as usize].weight(p);
            }
            h
        });
        // Water sits just below the lowest point of the shoreline so a lake never spills.
        let waters: Vec<f32> = r
            .lakes
            .iter()
            .zip(&lake_ys)
            .map(|(l, y)| {
                if l.full {
                    return y - BANK;
                }
                let rim = (0..96).map(|k| k as f32 / 96.0 * std::f32::consts::TAU).map(|a| heights.at(l.at + Vec2::from_angle(a) * l.r * l.reach(a) * 1.15)).fold(f32::MAX, f32::min);
                (rim - 0.6).min(heights.at(l.at) + 4.0 + l.r / 40.0)
            })
            .collect();
        // And no ground just past the shore is any lower, or it'd be under water that isn't there.
        heights.shape(|p, h| r.lakes_near(p).iter().filter(|i| **i > 0).fold(h, |h, &i| {
            let d = r.lakes[i as usize].out(p);
            if (1.15..1.75).contains(&d) { h.max(waters[i as usize] + 0.7 * smoothstep(1.15, 1.35, d) - 9.0 * smoothstep(1.4, 1.75, d)) } else { h }
        }));
        // Every road's height along its way: long, easy rises over the lie of the land, meeting
        // whatever it runs into.
        let mut grades: Vec<Vec<f32>> = Vec::new();
        for (k, road) in r.roads.iter().enumerate() {
            let mut g: Vec<f32> = road.points.iter().map(|p| heights.at(*p)).collect();
            let last = g.len() - 1;
            // Where it meets or crosses one that's been laid already, they're level with each other.
            let mut set: Vec<Option<f32>> = road.points.iter().enumerate().map(|(i, p)| {
                let end = i == 0 || i == last;
                let near = r.ways_near(*p).iter().filter(|w| (w.0 as usize) < k).map(|&(w, s)| {
                    let (a, b) = (r.roads[w as usize].points[s as usize], r.roads[w as usize].points[s as usize + 1]);
                    let t = along(a, b, *p);
                    (a.lerp(b, t).distance(*p), grades[w as usize][s as usize].lerp(grades[w as usize][s as usize + 1], t))
                });
                near.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|n| n.0 < if end { 9.0 } else if road.way == Way::Tarmac { 6.5 } else { 3.5 }).map(|n| n.1)
            }).collect();
            // Level where somebody's yard is, and out of the water.
            for (i, p) in road.points.iter().enumerate() {
                let own = (i == 0 || i == last || r.on_a_shelf(*p) > 0.95).then(|| heights.at(*p));
                set[i] = set[i].or(own);
            }
            let dry: Vec<f32> = road.points.iter().map(|p| r.lakes_near(*p).iter().filter(|l| r.lakes[**l as usize].at.distance(*p) < r.lakes[**l as usize].r * 1.6).map(|l| waters[*l as usize] + 1.1).fold(f32::MIN, f32::max)).collect();
            // It keeps near enough the level of a yard with a track down to it, for some way each side.
            let mut yards: Vec<(usize, f32, f32)> = Vec::new();
            for side in r.roads.iter().filter(|w| road.way == Way::Tarmac && w.way != Way::Tarmac) {
                let ends = [side.points[0], side.points[side.points.len() - 1]];
                for (to, yard) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                    let long: f32 = side.points.windows(2).map(|w| w[0].distance(w[1])).sum();
                    if long > 160.0 || r.on_a_shelf(yard) < 0.3 {
                        continue;
                    }
                    let near = (0..=last).map(|i| (i, road.points[i].distance(to))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                    if near.1 < 9.0 {
                        yards.push((near.0, heights.at(yard), (long - 12.0).max(0.0) * 0.11));
                    }
                }
            }
            // Nothing a lorry couldn't climb (or a cart, on a track).
            let (most, ease) = if road.way == Way::Tarmac { (0.10, 90) } else { (0.22, 6) };
            let long = |i: usize| road.points[i].distance(road.points[i - 1]) * most;
            let hold = |g: &mut [f32], i: usize| g[i] = set[i].unwrap_or(g[i].max(dry[i]));
            for round in 0..4 {
                for _ in 0..ease {
                    for &(at, y, give) in &yards {
                        for v in &mut g[at.saturating_sub(7)..(at + 8).min(last + 1)] {
                            *v += (v.clamp(y - give, y + give) - *v) * 0.012;
                        }
                    }
                    let was = g.clone();
                    for i in 1..last {
                        g[i] = (was[i - 1] + was[i] * 2.0 + was[i + 1]) / 4.0;
                        hold(&mut g, i);
                    }
                }
                if round == 3 {
                    break;
                }
                for i in 1..=last {
                    g[i] = g[i].clamp(g[i - 1] - long(i), g[i - 1] + long(i));
                    hold(&mut g, i);
                }
                for i in (1..=last).rev() {
                    g[i - 1] = g[i - 1].clamp(g[i] - long(i), g[i] + long(i));
                    hold(&mut g, i - 1);
                }
            }
            grades.push(g);
        }
        heights.shape(|p, h| {
            // The nearest stretch of each road here has a say, by how near it is.
            let mut roads: [(u16, f32, f32, f32); 6] = [(u16::MAX, f32::MAX, 0.0, 0.0); 6];
            for &(w, k) in r.ways_near(p) {
                let (road, k) = (&r.roads[w as usize], k as usize);
                let (a, b) = (road.points[k], road.points[k + 1]);
                let t = along(a, b, p);
                let off = p.distance(a.lerp(b, t)) - road.way.half() - 1.8;
                let Some(mine) = roads.iter_mut().find(|q| q.0 == w || q.0 == u16::MAX) else { continue };
                if off < mine.1 {
                    // (Through its points in a curve, not from one to the next with a kink at each.)
                    let g = &grades[w as usize];
                    let (y0, y1) = (g[k], g[k + 1]);
                    let (d0, d1) = ((y1 - g[k.saturating_sub(1)]) * 0.5, (g[(k + 2).min(g.len() - 1)] - y0) * 0.5);
                    let (t2, t3) = (t * t, t * t * t);
                    let y = y0 * (2.0 * t3 - 3.0 * t2 + 1.0) + d0 * (t3 - 2.0 * t2 + t) + y1 * (3.0 * t2 - 2.0 * t3) + d1 * (t3 - t2);
                    // The deeper the cutting, the further back its sides start.
                    *mine = (w, off, y, 1.0 - smoothstep(0.0, (6.0 + 2.4 * (y - h).abs()).min(48.0), off));
                }
            }
            let (mut most, mut sum, mut total) = (0.0f32, 0.0, 0.0);
            for &(_, off, y, weight) in roads.iter().take_while(|q| q.0 != u16::MAX) {
                let say = weight.powi(2) * (1.0 + 40.0 * smoothstep(1.0, -3.0, off));
                (most, sum, total) = (most.max(weight), sum + y * say, total + say);
            }
            if total <= 0.0 {
                return h;
            }
            // Beside it, a yard keeps its own level.
            let on = roads.iter().map(|q| q.1).fold(f32::MAX, f32::min);
            let yard = r.on_a_shelf(p) * smoothstep(-1.2, 0.6, on);
            h + (sum / total - h) * most * (1.0 - yard)
        });
        let holes = Holes::make(|p| {
            let wet = |i: &u16| r.lakes[*i as usize].out(p) < WATER + 0.2 && waters[*i as usize] > heights.at(p) - 0.9;
            !r.lakes_near(p).iter().any(wet)
        });
        let mut t = Terrain { heights: Arc::new(heights), water: 0.0, waters, street_y, village_ys, forest: Arc::new(forest), holes: Arc::new(holes) };
        t.water = t.waters[0];
        t
    }

    fn at(&self, p: Vec2) -> f32 {
        self.heights.at(p) + self.holes.cut(p)
    }

    /// Level ground at height 0, for tests.
    #[cfg(test)]
    pub fn flat() -> Self {
        let mut t = Self::generate(SEED);
        Arc::make_mut(&mut t.heights).all.fill(0.0);
        t.holes = Arc::new(Holes::none());
        t.waters.fill(-50.0);
        t.water = -50.0;
        t
    }

    /// Water surface height at (x, z), or far below the world away from the lakes. The water only
    /// covers their basins, so low ground elsewhere (like the spawn clearing) is dry.
    pub fn water_at(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let r = &*REGION;
        r.lakes_near(p).iter().find(|i| r.lakes[**i as usize].out(p) < WATER).map_or(f32::MIN / 2.0, |i| self.waters[*i as usize])
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        self.at(Vec2::new(x, z))
    }

    /// Which way the ground faces, but for any hole in it.
    fn lie(&self, p: Vec2) -> Vec3 {
        let e = self.heights.pages[Heights::page(p).0].1 * 0.5;
        let y = |x: f32, z: f32| self.heights.at(p + Vec2::new(x, z));
        Vec3::new(y(-e, 0.0) - y(e, 0.0), 2.0 * e, y(0.0, -e) - y(0.0, e)).normalize()
    }

    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        // (As wide as the ground's own grid there, so its squares don't show, but for in a hole.)
        let p = Vec2::new(x, z);
        let dug = self.holes.near(p).any(|h| h.at.distance_squared(p) < h.shows().powi(2));
        let e = if dug { 0.09 } else { self.heights.pages[Heights::page(p).0].1 * 0.5 };
        Vec3::new(self.height(x - e, z) - self.height(x + e, z), 2.0 * e, self.height(x, z - e) - self.height(x, z + e)).normalize()
    }

    /// 0 = open meadow, 1 = dense forest.
    pub fn forest(&self, x: f32, z: f32) -> f32 {
        let v = self.forest.get([x as f64, z as f64]) as f32;
        let p = Vec2::new(x, z);
        // Out in the country there are great woods and open moors as well as thickets and glades.
        let far = smoothstep(170.0, 420.0, p.length());
        let wide = if far > 0.0 { self.forest.get([x as f64 * 0.16 + 900.0, z as f64 * 0.16]) as f32 * 1.5 * far } else { 0.0 };
        smoothstep(-0.15, 0.35, v + wide) * (1.0 - REGION.levelled(p)) + REGION.grove(p)
    }

    /// What covers the ground at `q`, `y` up and with its normal pointing up by `up`: meadow,
    /// woodland litter, rock and bare earth. The ground's mesh carries these as its vertex colours
    /// (see terrain_mat.rs), and the grass grows by them.
    pub fn cover(&self, q: Vec2, y: f32, up: f32) -> [f32; 4] {
        static PATCH: LazyLock<Fbm<Perlin>> = LazyLock::new(|| Fbm::<Perlin>::new(77).set_octaves(4).set_frequency(0.05));
        let mix = |a: [f32; 4], b: [f32; 4], t: f32| [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t);
        let (grass, needles, rock, mud) = ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        let r = &*REGION;
        let p = PATCH.get([q.x as f64, q.y as f64]) as f32;
        // Grass in the open, forest floor only well under the trees.
        let mut c = mix(grass, needles, smoothstep(0.35, 0.9, self.forest(q.x, q.y) + p * 0.2));
        c = mix(c, mud, smoothstep(0.55, 0.85, p) * 0.4);
        c = mix(c, rock, smoothstep(0.86, 0.72, up));
        // Mud on a lake's shore. (Low ground elsewhere is just low.)
        for &k in r.lakes_near(q) {
            let l = &r.lakes[k as usize];
            let shore = 1.0 - smoothstep(WATER, WATER + 12.0 / l.r, l.out(q));
            let water = self.waters[k as usize];
            c = mix(c, mud, (1.0 - smoothstep(water + 0.2, water + 1.8, y)) * shore);
        }
        // Trampled ground round the street, and worn ground by the cottages. (The shader draws
        // the roads, tracks and lanes.)
        if q.abs().max_element() < crate::region::MIDDLE + 20.0 {
            c = mix(c, mud, crate::street::flatten_weight(q.x, q.y) * 0.62);
            c = mix(c, mud, crate::village::flatten_weight(q.x, q.y) * 0.38);
        }
        // And nothing grows in a crater yet.
        let blown = self.holes.near(q).filter(|h| h.kind == Dug::Mortar).map(|h| 1.0 - smoothstep(1.1, 2.2, h.out(q))).fold(0.0, f32::max);
        mix(mix(c, mud, r.levelled(q) * 0.42), mud, blown)
    }

    pub fn in_play_area(&self, x: f32, z: f32) -> bool {
        x.abs() < HALF - 12.0 && z.abs() < HALF - 12.0
    }

    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Vec3)> {
        let mut t = 0.0;
        let mut prev = t;
        let step = 0.5;
        while t < max {
            let p = o + d * t;
            if p.y < self.height(p.x, p.z) {
                // Refine between prev and t.
                let (mut a, mut b) = (prev, t);
                for _ in 0..10 {
                    let m = (a + b) * 0.5;
                    let q = o + d * m;
                    if q.y < self.height(q.x, q.z) { b = m } else { a = m }
                }
                let q = o + d * b;
                return Some((b, self.normal(q.x, q.z)));
            }
            prev = t;
            t += step * (1.0 + t * 0.02);
        }
        None
    }
}

#[derive(Component)]
pub struct Water;

/// Something that's always there, however far off, but drawn only where there's ground under it:
/// how far out it goes.
#[derive(Component)]
pub struct Reach(pub f32);

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::terrain_mat::TerrainMaterialPlugin).insert_resource(Terrain::generate(SEED)).add_systems(Startup, setup).add_systems(Update, lay_ground);
    }
}

// --- drawing it ---------------------------------------------------------------------------------

/// The side of a square of ground.
const SQUARE: f32 = 128.0;
/// How far apart the points of its mesh are at each level, and out to what distance that's used.
/// Past the last there's only mist.
const LEVELS: [(f32, f32); 4] = [(2.0, 120.0), (4.0, 330.0), (8.0, 700.0), (16.0, 1250.0)];

type Square = (i32, i32);

struct Laid {
    entity: Entity,
    /// For the ray tracer, which can't read the ground's own material.
    twin: Option<Entity>,
    level: Option<usize>,
    coming: Option<(usize, Task<Mesh>)>,
}

/// The ground that's drawn just now.
#[derive(Resource)]
pub struct Ground {
    squares: HashMap<Square, Laid>,
    material: Handle<crate::terrain_mat::TerrainMaterial>,
    plain: Handle<StandardMaterial>,
    /// All of it in sight is there, and none of it is about to be laid finer.
    pub resting: bool,
}

impl Ground {
    /// Everything near `p` is there, as fine as it gets.
    pub fn ready(&self, p: Vec2) -> bool {
        let c = (p / SQUARE).floor();
        self.squares.get(&(c.x as i32, c.y as i32)).is_some_and(|s| s.level == Some(0))
    }
}

/// Keep the ground laid round the camera: as many squares in the works at once as there are hands.
fn lay_ground(mut commands: Commands, terrain: Res<Terrain>, ground: Option<ResMut<Ground>>, mut meshes: ResMut<Assets<Mesh>>, cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, mut far_off: Query<(&Reach, &Transform, &mut Visibility)>) {
    let (Some(mut ground), Ok(cam)) = (ground, cam.single()) else { return };
    let ground = &mut *ground;
    let p = cam.translation().xz();
    for (reach, t, mut seen) in &mut far_off {
        let there = t.translation.xz().distance(p) + reach.0 < LEVELS[LEVELS.len() - 1].1 + SQUARE;
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
    }
    let away = |s: Square| {
        let lo = Vec2::new(s.0 as f32, s.1 as f32) * SQUARE;
        (lo - p).max(p - lo - SQUARE).max(Vec2::ZERO).length()
    };
    let far = LEVELS[LEVELS.len() - 1].1;
    ground.squares.retain(|s, l| {
        let keep = away(*s) < far + SQUARE;
        if !keep {
            for e in [Some(l.entity), l.twin].into_iter().flatten() {
                commands.entity(e).despawn();
            }
        }
        keep
    });
    let mut busy = 0;
    for l in ground.squares.values_mut() {
        let Some((level, task)) = &mut l.coming else { continue };
        let Some(mesh) = block_on(poll_once(task)) else {
            busy += 1;
            continue;
        };
        let level = *level;
        let mesh = meshes.add(mesh);
        // Solari only ray traces StandardMaterial, so the ray tracer gets a hidden twin of the
        // ground with the single forest-floor texture (rtx.rs tags it like any other mesh).
        if let Some(e) = l.twin.take() {
            commands.entity(e).despawn();
        }
        if cfg!(feature = "rtx") && level == 0 {
            l.twin = Some(commands.spawn((Name::new("Terrain (ray tracing)"), Mesh3d(mesh.clone()), MeshMaterial3d(ground.plain.clone()), Transform::default(), Visibility::Hidden)).id());
        }
        let mut e = commands.entity(l.entity);
        e.insert((Mesh3d(mesh), MeshMaterial3d(ground.material.clone())));
        if level > 1 {
            e.insert(NotShadowCaster);
        } else {
            e.remove::<NotShadowCaster>();
        }
        l.level = Some(level);
        l.coming = None;
    }
    const HANDS: usize = 6;
    ground.resting = false;
    if busy >= HANDS {
        return;
    }
    let reach = (far / SQUARE).ceil() as i32;
    let c = (p / SQUARE).floor().as_ivec2();
    let edge = (HALF / SQUARE) as i32;
    let mut wanted: Vec<(f32, Square, usize)> = Vec::new();
    for j in (c.y - reach).max(-edge)..=(c.y + reach).min(edge - 1) {
        for i in (c.x - reach).max(-edge)..=(c.x + reach).min(edge - 1) {
            let d = away((i, j));
            let Some(level) = LEVELS.iter().position(|l| d < l.1) else { continue };
            let now = match ground.squares.get(&(i, j)) {
                Some(l) if l.coming.is_some() => continue,
                Some(l) => l.level,
                None => None,
            };
            // Coarser again only once it's well out of range, so walking to and fro costs nothing.
            let good = now.is_some_and(|n| n == level || n < level && d < LEVELS[n].1 + 40.0);
            if !good {
                // Something there at all comes before something finer.
                wanted.push((d + if now.is_none() { 0.0 } else { 90.0 }, (i, j), level));
            }
        }
    }
    ground.resting = busy == 0 && wanted.is_empty();
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s, level) in wanted.into_iter().take(HANDS - busy) {
        let land = terrain.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move { square(&land, s, LEVELS[level].0) });
        let l = ground.squares.entry(s).or_insert_with(|| Laid {
            entity: commands.spawn((Name::new("Terrain"), Transform::default(), Visibility::default())).id(),
            twin: None,
            level: None,
            coming: None,
        });
        l.coming = Some((level, task));
    }
}

/// One square of ground with a point every `step` metres, and a skirt hanging from its edges so
/// nothing shows between it and a coarser neighbour.
fn square(t: &Terrain, s: Square, step: f32) -> Mesh {
    let n = (SQUARE / step) as i32 + 1;
    let from = Vec2::new(s.0 as f32, s.1 as f32) * SQUARE;
    let many = ((n + 2) * (n + 2)) as usize;
    let (mut pos, mut nrm, mut uv, mut col, mut tan) = (Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many), Vec::with_capacity(many));
    // The pieces with a hole in them are laid much finer (and potholes don't show from far off).
    let mut dug: HashMap<(i32, i32), Hole> = HashMap::default();
    if step <= LEVELS[1].0 {
        for h in t.holes.all().iter().filter(|h| h.kind == Dug::Mortar || step <= LEVELS[0].0) {
            let e = Vec2::splat(h.shows());
            let (lo, hi) = (((h.at - e - from) / step).floor().as_ivec2(), ((h.at + e - from) / step).floor().as_ivec2());
            for b in lo.y.max(0)..=hi.y.min(n - 2) {
                for a in lo.x.max(0)..=hi.x.min(n - 2) {
                    dug.insert((a, b), *h);
                }
            }
        }
    }
    for j in -1..=n {
        for i in -1..=n {
            let (a, b) = (i.clamp(0, n - 1), j.clamp(0, n - 1));
            let q = from + Vec2::new(a as f32, b as f32) * step;
            let (x, z) = (q.x, q.y);
            let y = t.heights.at(q);
            let nn = t.lie(q);
            pos.push([x, if (a, b) == (i, j) { y } else { y - step * 1.2 }, z]);
            nrm.push(nn.to_array());
            let along = (Vec3::X - nn * nn.x).normalize();
            tan.push([along.x, along.y, along.z, 1.0]);
            uv.push([x / 3.0, z / 3.0]);
            col.push(t.cover(q, y, nn.y));
        }
    }
    let w = (n + 2) as u32;
    let mut idx = Vec::with_capacity(((w - 1) * (w - 1) * 6) as usize);
    for j in 0..w - 1 {
        for i in 0..w - 1 {
            if dug.contains_key(&(i as i32 - 1, j as i32 - 1)) {
                continue;
            }
            let a = j * w + i;
            let (b, c, d) = (a + 1, a + w, a + w + 1);
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut hole = vec![[0.0f32; 2]; pos.len()];
    for ((i, j), h) in dug {
        let many = if h.kind == Dug::Pot { 16u32 } else { 10 };
        let corner = from + Vec2::new(i as f32, j as f32) * step;
        let [y00, y10, y01, y11] = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|o| t.heights.at(corner + o * step));
        let [n00, n10, n01, n11] = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(|o| t.lie(corner + o * step));
        let first = pos.len() as u32;
        for b in 0..=many {
            for a in 0..=many {
                let f = Vec2::new(a as f32, b as f32) / many as f32;
                let q = corner + f * step;
                let y = y00.lerp(y10, f.x).lerp(y01.lerp(y11, f.x), f.y) + t.holes.cut(q);
                // The hole's own slopes, on top of the lie of the land.
                let e = 0.03;
                let cut = |x: f32, z: f32| t.holes.cut(q + Vec2::new(x, z));
                let base = n00.lerp(n10, f.x).lerp(n01.lerp(n11, f.x), f.y);
                let nn = (base + Vec3::new(cut(-e, 0.0) - cut(e, 0.0), 0.0, cut(0.0, -e) - cut(0.0, e)) / (2.0 * e)).normalize();
                pos.push([q.x, y, q.y]);
                nrm.push(nn.to_array());
                let along = (Vec3::X - nn * nn.x).normalize();
                tan.push([along.x, along.y, along.z, 1.0]);
                uv.push([q.x / 3.0, q.y / 3.0]);
                col.push(t.cover(q, y, base.y));
                // Where this is in the hole, and in the sixteens which kind it is and its number.
                let o = (q - h.at) / h.r;
                hole.push([o.x + 16.0 * h.kind as u32 as f32, o.y + 16.0 * h.seed as f32]);
            }
        }
        let w = many + 1;
        for b in 0..many {
            for a in 0..many {
                let k = first + b * w + a;
                idx.extend_from_slice(&[k, k + w, k + 1, k + 1, k + w, k + w + 1]);
            }
        }
    }
    let usage = if cfg!(feature = "rtx") { RenderAssetUsages::default() } else { RenderAssetUsages::RENDER_WORLD };
    Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, hole)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// A lake's surface, with how deep it is in the first texture coordinate. It goes just past the
/// shoreline, under the bank.
fn surface(l: &crate::region::Lake, level: f32, t: &Terrain) -> Mesh {
    const ROUND: u32 = 128;
    // Closest together near the shore, where the depth changes the water's colour.
    const RINGS: [f32; 16] = [0.0, 0.25, 0.45, 0.6, 0.7, 0.78, 0.85, 0.9, 0.95, 1.0, 1.05, 1.1, 1.16, 1.23, 1.31, WATER];
    let (mut pos, mut uv) = (Vec::new(), Vec::new());
    for r in RINGS {
        for k in 0..ROUND {
            let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
            let p = Vec2::from_angle(a) * l.r * l.reach(a) * r;
            pos.push([p.x, 0.0, p.y]);
            uv.push([level - t.at(l.at + p), 0.0]);
        }
    }
    let idx = (0..RINGS.len() as u32 - 1)
        .flat_map(|r| {
            (0..ROUND).flat_map(move |k| {
                let (a, b) = (r * ROUND + k, r * ROUND + (k + 1) % ROUND);
                [a, b, a + ROUND, b, b + ROUND, a + ROUND]
            })
        })
        .collect();
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

fn setup(
    mut commands: Commands,
    terrain: Res<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tmats: ResMut<Assets<crate::terrain_mat::TerrainMaterial>>,
    mut waters: ResMut<Assets<crate::terrain_mat::WaterMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut surfaces: crate::surface::SurfaceKit,
) {
    let plain = crate::textures::detail_material(&crate::textures::FOREST_GROUND, crate::textures::FOREST_GROUND_AVERAGE, &mut images, 0.6);
    let material = tmats.add(crate::terrain_mat::terrain_material(&mut surfaces, &mut images));
    commands.insert_resource(Ground { squares: default(), material, plain: mats.add(plain), resting: false });
    let water = waters.add(crate::terrain_mat::WaterMaterial { base: StandardMaterial { reflectance: 0.36, ..default() }, extension: default() });
    for (l, y) in REGION.lakes.iter().zip(&terrain.waters) {
        commands.spawn((
            Name::new(l.name),
            Water,
            Reach(l.r),
            Mesh3d(meshes.add(surface(l, *y, &terrain))),
            MeshMaterial3d(water.clone()),
            Transform::from_xyz(l.at.x, *y, l.at.y),
            NotShadowCaster,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat where something stands, no cliffs on a road, and the lakes hold water.
    #[test]
    fn terrain_suits_what_stands_on_it() {
        let started = std::time::Instant::now();
        let t = Terrain::generate(SEED);
        println!("made in {:?}", started.elapsed());
        let r = &*REGION;
        let mut wrong = Vec::new();
        for s in r.sites.iter().filter(|s| s.plan().is_some()) {
            let (at, size) = s.round();
            let ys = (0..8).map(|k| t.at(at + Vec2::from_angle(k as f32 * 0.785) * size * 0.9));
            let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
            if hi - lo > 0.35 {
                wrong.push(format!("{:?} at {at} stands on a slope of {:.1} m", s.build, hi - lo));
            }
        }
        for road in &r.roads {
            for w in road.points.windows(2) {
                let steep = (t.at(w[0]) - t.at(w[1])).abs() / w[0].distance(w[1]).max(0.5);
                if steep > if road.way == Way::Tarmac { 0.27 } else { 0.42 } {
                    let by: std::collections::BTreeSet<_> = r.ways_near(w[0]).iter().map(|(k, _)| r.roads[*k as usize].name).filter(|n| *n != road.name).collect();
                    wrong.push(format!("{} ({:?}) climbs {steep:.2} at {}, by {by:?}", road.name, road.way, w[0]));
                }
                if t.at(w[0]) < t.water_at(w[0].x, w[0].y) + 0.2 {
                    wrong.push(format!("{} is under water at {}", road.name, w[0]));
                }
            }
        }
        for (l, y) in r.lakes.iter().zip(&t.waters) {
            let deep = y - t.at(l.at);
            println!("{}: {deep:.1} m deep, at {y:.1} m", l.name);
            if deep < 2.0 {
                wrong.push(format!("{} is {deep:.1} m deep", l.name));
            }
        }
        let highest = t.heights.all.iter().copied().fold(f32::MIN, f32::max);
        println!("the highest ground is {highest:.0} m");
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong[..wrong.len().min(40)].join("\n"));
    }
}
