//! The towns, villages, farms and everything else that's built beyond the middle of the map, put
//! up round you as you walk. region.rs says what stands where; this says what each of those looks
//! like, with the same kit as Market Row (street.rs), and keeps as much of it standing as you can
//! see:
//!
//! * far off, a 64 m square of town is one mesh for each finish;
//! * nearer, each building is its own, still only its outside;
//! * close by it has its trim, its rooms and whatever's in them.
//!
//! What you've had out of a cupboard stays out of it for a few days (see [`Looted`]).

use crate::{
    landmarks, outposts, works,
    items::{Item, LootBox, LootTable},
    locks::{Lock, Locked},
    mason::{Builder, Geo, Recipe, Refills, Stocked},
    physics::Colliders,
    region::{Build, REGION, Site, SpotKind},
    scans::Scans,
    sky::DayClock,
    street::{DEPTH, Kind, Kit, Look, Masonry, Plot, ROAD_HALF, WALK, building, garden_wall, kerb_mesh, wall_pieces},
    terrain::Terrain,
    world::WorldAssets,
};
use bevy::{
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future::poll_once},
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::{
    f32::consts::{PI, TAU},
    sync::{Arc, LazyLock},
};

const SQUARE: f32 = 64.0;
/// How far off a town still shows through the mist, and where its buildings stand one by one.
const FAR: f32 = 820.0;
const APART: f32 = 170.0;
/// How near a building has its rooms, and a street its cars and kerbs.
const INDOORS: f32 = 72.0;
const STREETS: f32 = 125.0;
/// Sites numbered below this always stand (street.rs puts them up at the start).
pub const ALWAYS: u64 = 1 << 32;
/// Days until a place you've been through is worth another look.
pub const RESTOCK: f32 = 3.0;

// --- what each thing looks like -----------------------------------------------------------------

/// Something that isn't masonry or a scanned prop, put up after the rest.
#[derive(Clone, Debug)]
pub enum Extra {
    Car { id: &'static str, at: Vec3, yaw: f32, nth: u16 },
    /// A lamp post, a power pole or a skip, and how much of it is solid.
    Stand { id: &'static str, at: Vec3, yaw: f32, block: Vec3, nth: Option<u16> },
    Tent { at: Vec3, yaw: f32 },
    Fire { at: Vec3 },
    Drum { at: Vec3 },
}

pub struct Plans {
    recipe: Recipe,
    extras: Vec<Extra>,
}

const CARS: [&str; 10] = ["sedan_a", "sedan_b", "fiat", "bmw", "pirozhok", "pickup", "van", "crashed", "burned_a", "burned_b"];

/// Where a site's own spots are in the world, `y` up from its ground.
pub struct Spot {
    pub rot: Quat,
    pub origin: Vec3,
    pub yaw: f32,
}

impl Spot {
    pub fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + self.rot * Vec3::new(x, y, z)
    }
}

/// What a place builds with, as places in `Kit`'s lists of finishes.
struct Ways {
    bricks: &'static [usize],
    renders: &'static [usize],
    roofs: &'static [usize],
}

/// Every town and village has a few finishes of its own, from what was dug out of the ground near
/// by and what paint the shop had, so you can tell one from another by its walls.
///
/// Bricks: 0 dark mixed red, 1 buff, 2 grey, 3 orange, 4 old red in pale mortar, 5 whitewashed,
/// 6 painted, 7 stone rubble, 8 cut stone, 9 rough stone blocks. Renders: 0 cream, 1 cast concrete, 2 fallen off the brick, 3 sage, 4 stone,
/// 5 streaked concrete, 6 ochre, 7 faded blue, 8 mouldy, 9 buff pink, 10 bare, 11 chalk.
/// Roofs: 0 slate, 1 clay, 2 mossy tile.
fn ways(seed: u64) -> &'static Ways {
    const TOWNS: [Ways; 6] = [
        // Pinewick: red brick and concrete under slate.
        Ways { bricks: &[0, 3, 1, 8, 4, 6], renders: &[1, 0, 5, 7, 2, 11, 4], roofs: &[0, 1] },
        // Kestrel Cross: a warm old market town, clay roofs.
        Ways { bricks: &[4, 3, 1], renders: &[6, 0, 9, 2], roofs: &[1, 1, 2] },
        // Harrow End: quarrymen's grey.
        Ways { bricks: &[2, 7, 5], renders: &[10, 5, 8, 4], roofs: &[0] },
        // Coldwater: whitewash and boathouse colours by the mere.
        Ways { bricks: &[5, 6, 7], renders: &[11, 7, 3, 0], roofs: &[0, 0, 2] },
        // Stagmere: buff brick, cut stone and sage.
        Ways { bricks: &[1, 8, 5], renders: &[3, 4, 9, 11], roofs: &[2, 1] },
        // Dunmoor: a wet moor town in moor stone, everything gone green.
        Ways { bricks: &[7, 2, 9], renders: &[8, 4, 10, 2], roofs: &[2, 0] },
    ];
    const VILLAGES: [Ways; 4] = [
        Ways { bricks: &[5, 7], renders: &[11, 0, 4], roofs: &[0, 2] },
        Ways { bricks: &[7, 9], renders: &[4, 10, 8], roofs: &[0] },
        Ways { bricks: &[4, 3], renders: &[0, 9, 6], roofs: &[1] },
        Ways { bricks: &[1, 7], renders: &[3, 11, 2], roofs: &[1, 2] },
    ];
    // The seven cities further out, in the order of their seeds.
    const CITIES: [Ways; 7] = [
        // Cinderbrook: soot-dark brick terraces under slate, painted where somebody could afford it.
        Ways { bricks: &[0, 4, 0, 6], renders: &[5, 8, 1], roofs: &[0] },
        // Queenswell: cut stone and cream, everything matching because the queen said so.
        Ways { bricks: &[8, 1, 8], renders: &[0, 4, 9, 0], roofs: &[0, 0, 0, 1] },
        // Saint Orrin: old rubble stone, limewash and moss.
        Ways { bricks: &[7, 9, 5, 7], renders: &[11, 4, 6], roofs: &[2, 1, 2] },
        // Fort Aldous: army grey and moor stone.
        Ways { bricks: &[9, 2, 7], renders: &[10, 3, 5], roofs: &[0, 0, 2] },
        // Port Merrow: a different colour every door along the front.
        Ways { bricks: &[5, 6, 3], renders: &[7, 9, 11, 6, 3, 0], roofs: &[1, 0, 1] },
        // Varnholt: what was here before the tower blocks, in grey brick and concrete.
        Ways { bricks: &[2, 1], renders: &[1, 5, 10, 1], roofs: &[0] },
        // Sallowmere: fire-black brick and render coming off it.
        Ways { bricks: &[0, 2, 4], renders: &[2, 8, 10, 5], roofs: &[0, 2] },
    ];
    // And the towns between them.
    const OUTER: [Ways; 13] = [
        // Ironholt: orange pit brick.
        Ways { bricks: &[3, 0, 3, 4], renders: &[6, 2], roofs: &[0, 1] },
        // Slagton: cast concrete and dark brick.
        Ways { bricks: &[0, 2], renders: &[1, 5, 8, 10], roofs: &[0] },
        // Brindle Cross: buff brick and pink wash.
        Ways { bricks: &[1, 4, 8], renders: &[9, 0, 6], roofs: &[1, 1, 0] },
        // Thornwick: stone blocks and sage.
        Ways { bricks: &[9, 8, 7], renders: &[3, 11, 4], roofs: &[2, 0] },
        // Highmoor: whitewash on a bare hill.
        Ways { bricks: &[5, 9, 5], renders: &[11, 4, 10], roofs: &[0, 0, 2] },
        // Stanmoor: old red in pale mortar with blue shops.
        Ways { bricks: &[4, 1, 6], renders: &[7, 0, 2], roofs: &[0, 1] },
        // Gullhaven: painted boards and pastel.
        Ways { bricks: &[6, 5, 1], renders: &[7, 9, 3, 11], roofs: &[1, 2] },
        // Marlow End: orange brick estates.
        Ways { bricks: &[3, 1, 2], renders: &[0, 1, 6], roofs: &[1] },
        // Fenwick Cross: damp grey, green at the foot.
        Ways { bricks: &[2, 7, 0], renders: &[8, 3, 5], roofs: &[2] },
        // Barrowgate: moor stone and slate, the same stuff as the barrows.
        Ways { bricks: &[9, 7, 2, 9], renders: &[4, 10], roofs: &[0, 2] },
        // Harrock: whitewashed against the wind, under slate.
        Ways { bricks: &[7, 5], renders: &[11, 0, 11, 8], roofs: &[0] },
        // Elderholt: warm brick and ochre under clay tiles gone mossy.
        Ways { bricks: &[4, 3, 8], renders: &[6, 9, 2, 3], roofs: &[1, 2] },
        // Grindle: a corn town, buff brick and cream.
        Ways { bricks: &[1, 8, 4], renders: &[0, 9, 7], roofs: &[1, 0] },
    ];
    match (seed >> 32) as usize {
        n @ 11..=16 => &TOWNS[n - 11],
        n @ 201..=207 => &CITIES[n - 201],
        n @ 211..=223 => &OUTER[n - 211],
        n => &VILLAGES[n % VILLAGES.len()],
    }
}

/// How far the yard behind a house in a row goes, from the slabs by its back door to the lane that
/// runs between the two rows.
const YARD: f32 = 2.9;

/// What's behind a house in a row: a fence between it and next door, and what people kept out there.
fn back_yard(b: &mut Builder, o: &Spot, w: f32, kind: Kind, nth: usize, rng: &mut StdRng, loot: &mut StdRng) {
    let z0 = crate::street::DEPTH + 1.0;
    let boards = b.kit.boards.clone();
    // The fence: posts, two rails and upright boards, one or two gone.
    if w > 6.0 {
        let x = w * 0.5;
        let (tall, gone) = (rng.random_range(1.45..1.75f32), rng.random_range(0..18));
        for i in 0..=2 {
            b.slab(o.at(x, tall * 0.5, z0 + YARD * i as f32 / 2.0), Vec3::new(0.09, tall + 0.1, 0.09), o.yaw, boards.clone(), 1.2, false);
        }
        for h in [0.32, tall - 0.28] {
            b.slab(o.at(x + 0.05, h, z0 + YARD * 0.5), Vec3::new(0.035, 0.09, YARD), o.yaw, boards.clone(), 1.2, false);
        }
        for i in (0..19).filter(|i| *i != gone && (nth % 3 != 0 || *i != (gone + 7) % 19)) {
            let z = z0 + 0.10 + (YARD - 0.2) * i as f32 / 18.0;
            let (h, lean) = (tall + rng.random_range(-0.05..0.04), rng.random_range(-0.02..0.02f32));
            b.board(Transform::from_translation(o.at(x + 0.08, h * 0.5 + 0.03, z)).with_rotation(o.rot * Quat::from_rotation_x(lean)), Vec3::new(0.018, h, 0.135), boards.clone(), 1.2);
        }
        b.solid(o.at(x + 0.05, tall * 0.5, z0 + YARD * 0.5), Vec3::new(0.06, tall * 0.5, YARD * 0.5), o.yaw);
    }
    let trade = !matches!(kind, Kind::House | Kind::Flats);
    // A shed at one end, with whatever wouldn't go in it left beside it.
    let mut from = -w * 0.5 + 0.5;
    if w > 8.5 && !trade && rng.random_bool(0.5) {
        let (sw, sd, sh) = (rng.random_range(1.7..2.2f32), 1.6, rng.random_range(1.85..2.05f32));
        let (x, z) = (from + sw * 0.5, z0 + YARD - sd * 0.5 - 0.1);
        let (clad, tex) = b.kit.cladding[nth % b.kit.cladding.len()].clone();
        let (roof, rtex) = b.kit.sheets[(nth / 2) % b.kit.sheets.len()].clone();
        b.slab(o.at(x, sh * 0.5 + 0.02, z), Vec3::new(sw, sh, sd), o.yaw, clad, tex, true);
        b.board(Transform::from_translation(o.at(x, sh + 0.12, z)).with_rotation(o.rot * Quat::from_rotation_x(0.13)), Vec3::new(sw + 0.24, 0.035, sd + 0.34), roof, rtex);
        // Its door, facing the house, with a frame, a hasp and two hinges.
        let face = z - sd * 0.5;
        b.slab(o.at(x, 0.90, face - 0.02), Vec3::new(0.78, 1.72, 0.05), o.yaw, boards.clone(), 0.9, false);
        for (dx, dy, bw, bh) in [(-0.44, 0.92, 0.09, 1.84), (0.44, 0.92, 0.09, 1.84), (0.0, 1.80, 0.97, 0.09)] {
            b.slab(o.at(x + dx, dy, face - 0.03), Vec3::new(bw, bh, 0.05), o.yaw, boards.clone(), 1.6, false);
        }
        for (dx, dy, bw) in [(-0.20, 0.42, 0.34), (-0.20, 1.40, 0.34), (0.33, 0.95, 0.13)] {
            b.slab(o.at(x + dx, dy, face - 0.052), Vec3::new(bw, 0.045, 0.012), o.yaw, b.kit.frame.clone(), 1.0, false);
        }
        from += sw + 0.35;
        if rng.random_bool(0.6) {
            b.place("tool_chest", o.at(from + 0.35, 0.0, z0 + YARD - 0.45), o.yaw + PI + rng.random_range(-0.2..0.2), Some(("Tool chest", 5, 3, LootTable::Tools, 0.6)), loot);
            from += 0.95;
        }
    }
    let room = w * 0.5 - 0.6 - from;
    if trade {
        // Behind a shop: what was delivered and never put away.
        if room > 3.0 {
            crate::street::crate_stack(b, o.at(from + 0.8, 0.0, z0 + YARD - 0.8), o.yaw + rng.random_range(-0.3..0.3), rng);
            b.place("barrel", o.at(from + 1.9, 0.0, z0 + YARD - 0.7), rng.random_range(0.0..TAU), None, loot);
            if rng.random_bool(0.5) {
                b.place("bin", o.at(from + 2.9, 0.0, z0 + YARD - 0.6), o.yaw + rng.random_range(-0.3..0.3), Some(("Bin", 3, 2, LootTable::Bin, 0.6)), loot);
            }
        }
        return;
    }
    if room > 3.6 && rng.random_bool(0.62) {
        // A washing line nobody came back for.
        let (x0, x1, z) = (from + 0.3, w * 0.5 - 0.9, z0 + 1.0);
        for x in [x0, x1] {
            b.slab(o.at(x, 1.0, z), Vec3::new(0.07, 2.1, 0.07), o.yaw, boards.clone(), 1.0, false);
            b.slab(o.at(x, 1.98, z), Vec3::new(0.06, 0.06, 0.62), o.yaw, boards.clone(), 1.0, false);
            b.solid(o.at(x, 1.0, z), Vec3::new(0.05, 1.0, 0.05), o.yaw);
        }
        for dz in [-0.26, 0.26] {
            b.wire(o.at(x0, 2.0, z + dz), o.at(x1, 2.0, z + dz), 0.10);
            // (The line sags a tenth of a metre in the middle.)
            let sag = |x: f32| {
                let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
                0.10 * 4.0 * t * (1.0 - t)
            };
            let mut x = x0 + rng.random_range(0.15..0.7);
            loop {
                let what = crate::washing::Wash::any(rng);
                let wide = what.width();
                if x + wide > x1 - 0.12 {
                    break;
                }
                if rng.random_bool(0.72) {
                    let mid = x + wide * 0.5;
                    let linen = b.kit.linen[rng.random_range(0..b.kit.linen.len())].clone();
                    crate::washing::peg(b, what, o.at(mid, 2.0 - sag(mid), z + dz), o.rot, |by| sag(mid + by) - sag(mid), linen, rng);
                }
                x += wide + rng.random_range(0.06..0.35);
            }
        }
    } else if room > 2.6 {
        // A bed of something, gone over, inside four boards.
        let (bw, bd) = (room.min(3.4) - 0.5, 1.15);
        let (x, z) = (from + 0.25 + bw * 0.5, z0 + YARD - bd * 0.5 - 0.2);
        for s in [-1.0, 1.0] {
            b.slab(o.at(x, 0.11, z + s * bd * 0.5), Vec3::new(bw, 0.26, 0.05), o.yaw, boards.clone(), 1.1, false);
            b.slab(o.at(x + s * bw * 0.5, 0.11, z), Vec3::new(0.05, 0.26, bd), o.yaw, boards.clone(), 1.1, false);
        }
        b.slab(o.at(x, 0.09, z), Vec3::new(bw - 0.05, 0.16, bd - 0.05), o.yaw, b.kit.bark.clone(), 0.8, false);
        for _ in 0..rng.random_range(5..11) {
            let at = o.at(x + rng.random_range(-0.45..0.45) * bw, 0.16, z + rng.random_range(-0.4..0.4) * bd);
            let weed = b.kit.weeds[rng.random_range(0..b.kit.weeds.len())].clone();
            let mat = b.kit.weed_mat.clone();
            b.piece(&weed, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..TAU))).with_scale(Vec3::splat(rng.random_range(1.0..1.8))), mat, false);
        }
    }
}

/// Write down everything a site is made of. `shell`: only what shows from a way off.
pub fn draw(site: &Site, kit: &Kit, t: &Terrain, shell: bool, epoch: u32) -> Plans {
    let y = t.height(site.at.x, site.at.y);
    let o = Spot { rot: Quat::from_rotation_y(site.yaw), origin: Vec3::new(site.at.x, y, site.at.y), yaw: site.yaw };
    let mut b = Builder::new(kit, o.origin, shell);
    b.land = REGION.land_at(site.at);
    b.batch = epoch;
    let mut rng = StdRng::seed_from_u64(site.seed ^ 0x9e37_79b9_7f4a_7c15);
    // What's in the cupboards is another matter from where they stand.
    let mut loot = StdRng::seed_from_u64(site.seed ^ (epoch as u64) << 48 ^ 0x5bd1_e995);
    let mut extras = Vec::new();
    let nth = (site.seed & 0xffff_ffff) as usize;
    match &site.build {
        &Build::House { w, floors, brick, kind, garden } => {
            // Neighbours are numbered one after the other, so going round the finishes in turn
            // never puts two the same side by side.
            let ways = ways(site.seed);
            let pick = |from: &[(Handle<StandardMaterial>, f32)], of: &[usize], n: usize| from[of[n % of.len()] % from.len()].clone();
            let (wall, tex) = if brick { pick(&kit.bricks, ways.bricks, nth) } else { pick(&kit.renders, ways.renders, nth) };
            let pitched = kind == Kind::House || floors < 4 && nth % 5 != 1 && nth % 5 != 3;
            let look = Look {
                wall: wall.clone(),
                tex,
                roof: pitched.then(|| pick(&kit.roofs, ways.roofs, nth * 2 + nth / 3)),
                fascia: kit.fascias[(nth * 5 + 2) % kit.fascias.len()].clone(),
                frame: kit.frames[(nth * 2 + 1) % kit.frames.len()].clone(),
                rollers: nth % 3 == 1,
            };
            building(&mut b, &Plot { x0: 0.0, w, north: true, floors, brick, kind }, (site.at, site.yaw), nth, &look, y, &mut rng, &mut loot);
            if garden {
                garden_wall(&mut b, (site.at, site.yaw), w, y, &wall, tex);
            } else {
                back_yard(&mut b, &o, w, kind, nth, &mut rng, &mut loot);
            }
        }
        &Build::Street { len, busy } => street(&mut b, &mut extras, &o, len, busy, &mut rng, &mut loot),
        Build::Junction { open } => junction(&mut b, &o, *open, &mut rng),
        &Build::Lot { w } => lot(&mut b, &mut extras, &o, w, &mut rng, &mut loot),
        &Build::Wall { len, h } => {
            // (The low ones go round churchyards.)
            let (wall, tex) = if h < 1.5 { kit.stone[(site.seed >> 32) as usize % kit.stone.len()].clone() } else { kit.bricks[ways(site.seed).bricks[0] % kit.bricks.len()].clone() };
            b.slab(o.at(0.0, h * 0.5 - 0.3, 0.0), Vec3::new(len, h + 0.6, 0.24), o.yaw, wall.clone(), tex, true);
            b.slab(o.at(0.0, h + 0.035, 0.0), Vec3::new(len + 0.06, 0.07, 0.34), o.yaw, kit.concrete.clone(), 3.0, false);
            // Piers.
            let n = (len / 4.5).ceil() as usize;
            for i in 0..=n {
                let x = (i as f32 / n as f32 - 0.5) * (len - 0.36);
                b.slab(o.at(x, h * 0.5 - 0.27, 0.0), Vec3::new(0.36, h + 0.66, 0.36), o.yaw, wall.clone(), tex, false);
            }
        }
        &Build::Green { w, d } => {
            // A low wall along the pavements, with a way in at each corner.
            let c = kit.concrete.clone();
            for s in [-1.0, 1.0] {
                b.slab(o.at(0.0, 0.12, s * (d * 0.5 - 0.3)), Vec3::new(w - 7.0, 0.7, 0.3), o.yaw, c.clone(), 3.0, true);
                b.slab(o.at(s * (w * 0.5 - 0.3), 0.12, 0.0), Vec3::new(0.3, 0.7, d - 6.0), o.yaw, c.clone(), 3.0, true);
            }
        }
        &Build::CarPark { w, d } => {
            b.slab(o.at(0.0, -0.09, 0.0), Vec3::new(w, 0.24, d), o.yaw, kit.yard.0.clone(), kit.yard.1, false);
            let bays = (w / 2.6) as usize;
            for side in [-1.0f32, 1.0] {
                for i in 0..=bays {
                    let x = (i as f32 - bays as f32 * 0.5) * 2.6;
                    if !shell {
                        b.slab(o.at(x, 0.032, side * (d * 0.5 - 2.6)), Vec3::new(0.12, 0.006, 4.8), o.yaw, kit.chalk.clone(), 1.0, false);
                    }
                    if i < bays && rng.random_bool(0.2) {
                        let (id, turn) = (CARS[rng.random_range(0..CARS.len())], if rng.random_bool(0.5) { 0.0 } else { PI });
                        extras.push(Extra::Car { id, at: o.at(x + 1.3, 0.03, side * (d * 0.5 - 2.7)), yaw: o.yaw + turn + rng.random_range(-0.06..0.06), nth: 100 + extras.len() as u16 });
                    }
                }
            }
            extras.push(Extra::Stand { id: "pole_lamp", at: o.at(0.0, 0.03, 0.0), yaw: o.yaw, block: Vec3::new(0.34, 6.6, 0.3), nth: None });
        }
        &Build::Shed { w, d, h } => shed(&mut b, &mut extras, &o, (w, d, h), nth + 2 * ((site.seed >> 32) as usize % 60), &mut rng, &mut loot),
        Build::Church => church(&mut b, &o, nth, &mut rng, &mut loot),
        &Build::Graves { w, d } => {
            let rows = (d / 2.3) as usize;
            for r in 0..rows {
                for c in 0..(w / 1.7) as usize {
                    let (skip, tall, lean, turn, dx) = (rng.random_bool(0.22), rng.random_range(0.55..1.05), rng.random_range(-0.13..0.13f32), rng.random_range(-0.12..0.12f32), rng.random_range(-0.2..0.2));
                    if skip {
                        continue;
                    }
                    let (x, z) = ((c as f32 + 0.5) * 1.7 - w * 0.5 + dx, (r as f32 + 0.5) * 2.3 - d * 0.5);
                    let g = o.at(x, 0.0, z);
                    let ground = t.height(g.x, g.z);
                    let tf = Transform::from_translation(g.with_y(ground + tall * 0.5 - 0.12)).with_rotation(o.rot * Quat::from_rotation_y(turn) * Quat::from_rotation_z(lean) * Quat::from_rotation_x(lean * 0.7));
                    b.board(tf, Vec3::new(0.52, tall, 0.12), kit.concrete.clone(), 2.0);
                    if !shell {
                        b.board(Transform::from_translation(g.with_y(ground + 0.03)).with_rotation(tf.rotation), Vec3::new(0.7, 0.12, 0.26), kit.concrete.clone(), 2.0);
                        b.solid(tf.translation, Vec3::new(0.26, tall * 0.5, 0.08), o.yaw);
                    }
                }
            }
        }
        Build::Forecourt => forecourt(&mut b, &mut extras, &o, nth, &mut rng),
        &Build::Logs { n } => logs(&mut b, &o, n, &mut rng),
        &Build::Yard { kind, w, d } => yard(&mut b, &mut extras, site, t, kind, w, d, &mut rng, &mut loot),
        Build::Tent => {
            extras.push(Extra::Tent { at: o.origin, yaw: o.yaw });
            // Whoever sleeps there has a bag beside the bedroll.
            let level = |x: f32, z: f32| {
                let p = o.at(x, 0.0, z);
                p.with_y(t.height(p.x, p.z))
            };
            let (what, label) = if rng.random_bool(0.6) { ("suitcase", "Suitcase") } else { ("toolbox", "Toolbox") };
            b.place(what, level(0.55, 0.45), o.yaw + PI * 0.5 + rng.random_range(-0.3..0.3), Some((label, 4, 3, LootTable::Civilian, 0.6)), &mut loot);
            if !shell {
                b.out.beds.push(level(-0.62, 0.35) + Vec3::Y * 0.2);
            }
        }
        Build::Fire => {
            extras.push(Extra::Fire { at: o.origin });
            crate::outposts::round_the_fire(&mut b, &o, &|x, z| {
                let p = o.at(x, 0.0, z);
                p.with_y(t.height(p.x, p.z))
            });
        }
        &Build::Crates { n } => {
            for i in 0..n {
                let at = o.at(i as f32 * 1.5 - (n - 1) as f32 * 0.75, 0.0, rng.random_range(-0.4..0.4));
                let at = at.with_y(t.height(at.x, at.z));
                let turn = o.yaw + rng.random_range(-0.4..0.4);
                if i % 3 == 2 {
                    b.place("stash", at, turn, Some(("Scav stash", 5, 3, LootTable::Stash, 0.9)), &mut loot);
                } else {
                    b.place("weapon_crate", at, turn, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), &mut loot);
                }
            }
        }
        big => landmark(&mut b, &mut extras, big, &o, t, site.seed, &mut rng, &mut loot),
    }
    if shell {
        extras.retain(|e| matches!(e, Extra::Stand { id, .. } if id.starts_with("pole")));
    }
    Plans { recipe: b.out, extras }
}

/// What only the cities (and the claims) have.
#[allow(clippy::too_many_arguments)]
fn landmark(b: &mut Builder, extras: &mut Vec<Extra>, build: &Build, o: &Spot, t: &Terrain, seed: u64, rng: &mut StdRng, loot: &mut StdRng) {
    let (kit, ways, nth) = (b.kit, ways(seed), (seed & 0xffff_ffff) as usize);
    let of = |from: &[landmarks::Finish], list: &[usize]| from[list[nth % list.len()] % from.len()].clone();
    let pal = landmarks::Palette { brick: of(&kit.bricks, ways.bricks), render: of(&kit.renders, ways.renders), roof: of(&kit.roofs, ways.roofs), nth };
    let ground = |p: Vec3| t.height(p.x, p.z);
    let ground_at = |p: Vec3| p.with_y(ground(p));
    match *build {
        Build::Circus { ref spokes, r } => works::circus(b, o, spokes, r, rng),
        Build::Block { w, d, floors } => landmarks::block(b, o, (w, d, floors), &pal, rng, loot),
        Build::Hall { w, d, floors, of } => landmarks::hall(b, o, (w, d, floors), of, &pal, rng, loot),
        Build::Works { w, d, h } => works::works(b, extras, o, (w, d, h), &pal, rng, loot),
        Build::Tall(what) => works::tall(b, o, what, &pal, rng),
        Build::Rampart { len, h } => works::rampart(b, o, len, h, (seed >> 32) as usize),
        Build::Gatehouse => {
            works::gatehouse(b, o);
            // The watch's own box, at the foot of a tower.
            let i = b.place("weapon_crate", ground_at(o.at(4.5, 0.0, 3.6)), o.yaw + 0.5, Some(("Guard's crate", 6, 4, LootTable::Military, 0.9)), loot);
            b.lock(i, crate::locks::Lock::Crate);
            b.place("stash", ground_at(o.at(-4.4, 0.0, 3.5)), o.yaw - 0.4, Some(("Lookout's stash", 5, 3, LootTable::Stash, 0.9)), loot);
        }
        Build::Quay { len } => works::quay(b, extras, o, len, rng, loot),
        Build::Crane => works::crane(b, o, rng),
        Build::Containers { n } => works::containers(b, o, n, rng, loot),
        Build::Cathedral => landmarks::cathedral(b, o, rng, loot),
        Build::Palace => landmarks::palace(b, o, rng, loot),
        Build::Keep => landmarks::keep(b, o, rng, loot),
        Build::Market { w, d } => works::market(b, o, w, d, rng, loot),
        Build::Monument { kind } => works::monument(b, o, kind),
        Build::Rails { len } => works::rails(b, o, len, rng),
        Build::Carriage { goods } => works::carriage(b, o, goods, nth, rng, loot),
        Build::Platform { len } => works::platform(b, o, len, rng, loot),
        Build::Shell { w, floors } => works::burnt(b, o, w, floors, &pal, rng, loot),
        Build::Stand { len, rows } => works::stand(b, o, len, rows),
        Build::Sandbags { r } => works::sandbags(b, o, r, ground, rng),
        Build::Boulders { n } => works::boulders(b, o, n, ground, rng),
        Build::Palisade { len, made } => outposts::palisade(b, o, len, made, rng),
        Build::Gateway { wide, made } => outposts::gateway(b, o, wide, made, rng),
        Build::Watchtower => outposts::watchtower(b, o, rng, loot),
        Build::Hut => outposts::hut(b, o, rng, loot),
        Build::Life(what) => crate::campworks::build(b, o, what, rng, loot),
        Build::Stall(line) => crate::market::stall(b, o, line, rng),
        _ => {}
    }
}

/// Pavements, kerbs, and what's been left on them. (The road itself is painted on the ground by
/// `shaders/terrain.wesl`.)
fn street(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, len: f32, busy: bool, rng: &mut StdRng, loot: &mut StdRng) {
    let kit = b.kit;
    let (paving, paving_m) = kit.paving.clone();
    for s in [-1.0f32, 1.0] {
        b.slab(o.at(0.0, 0.0, s * (ROAD_HALF + WALK * 0.5)), Vec3::new(len, 0.3, WALK), o.yaw, paving.clone(), paving_m, true);
        if !b.shell {
            let face = o.rot * Quat::from_rotation_y(if s > 0.0 { PI } else { 0.0 });
            b.piece(&kerb_mesh(len, rng), Transform::from_translation(o.at(0.0, 0.156, s * (ROAD_HALF + 0.135))).with_rotation(face), kit.kerb.clone(), false);
        }
    }
    // Lamp posts down one side, and the cables between them.
    let n = if busy { 4 } else { 1 };
    let posts: Vec<f32> = (0..n).map(|i| ((i as f32 + 0.5) / n as f32 - 0.5) * len).collect();
    for (i, x) in posts.iter().enumerate() {
        extras.push(Extra::Stand { id: if i % 2 == 0 { "pole_lamp" } else { "pole" }, at: o.at(*x, 0.15, ROAD_HALF + 0.55), yaw: o.yaw + PI, block: Vec3::new(0.34, 6.6, 0.3), nth: None });
    }
    for (k, w) in posts.windows(2).enumerate() {
        for (i, (h, z)) in crate::scans::WIRES.iter().enumerate() {
            if (k * 5 + i + len as usize) % 7 != 3 {
                let end = |x: f32| o.at(x, 0.15 + h, ROAD_HALF + 0.55 - z);
                b.wire(end(w[0]), end(w[1]), 0.42 + 0.06 * ((k * 3 + i * 2) % 4) as f32);
            }
        }
    }
    // Cars pulled up along the kerbs, and the odd one that never got that far.
    if busy {
        let mut x = -len * 0.5 + rng.random_range(6.0..22.0);
        while x < len * 0.5 - 6.0 {
            let side = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
            let id = CARS[rng.random_range(0..CARS.len())];
            let wreck = id.starts_with("burned") || id == "crashed";
            let (off, turn) = if wreck { (rng.random_range(-1.8..1.8), rng.random_range(-0.8..0.8)) } else { (side * rng.random_range(2.3..2.6), rng.random_range(-0.07..0.07) + if rng.random_bool(0.5) { PI } else { 0.0 }) };
            extras.push(Extra::Car { id, at: o.at(x, 0.02, off), yaw: o.yaw + turn - PI * 0.5, nth: 100 + extras.len() as u16 });
            x += rng.random_range(15.0..44.0);
        }
    }
    if b.shell {
        return;
    }
    // Drains and manholes.
    let mut x = -len * 0.5 + 8.0;
    while x < len * 0.5 - 2.0 {
        let s = if ((x + len) / 15.0) as i32 % 2 == 0 { 1.0 } else { -1.0 };
        b.iron("gully", o.at(x, 0.026, s * (ROAD_HALF - 0.27)), o.yaw + if s > 0.0 { PI } else { 0.0 });
        if rng.random_bool(0.4) {
            b.iron("manhole", o.at(x + 5.0, 0.026, rng.random_range(-1.9..1.9)), rng.random_range(0.0..TAU));
        }
        x += 14.0;
    }
    let along = |rng: &mut StdRng| rng.random_range(-len * 0.5 + 1.0..len * 0.5 - 1.0);
    b.unswept(|x, up, z| o.at(x, up, z), o.yaw, len, ROAD_HALF, WALK);
    // Bins with bags piled round them, and what's blown about.
    for _ in 0..if busy { 3 } else { 1 } {
        let s = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        let (x, z) = (along(rng), s * (ROAD_HALF + WALK - 0.6));
        b.place("bin", o.at(x, 0.15, z), o.yaw + rng.random_range(-0.4..0.4), Some(("Bin", 3, 2, LootTable::Bin, 0.6)), loot);
        for i in 0..rng.random_range(0..4) {
            b.decor("trash_bag", o.at(x + 0.8 + 0.5 * i as f32, 0.15, z + rng.random_range(-0.2..0.3)), Quat::from_rotation_y(rng.random_range(0.0..TAU)), rng.random_range(0.85..1.15));
        }
    }
    for _ in 0..(len * 0.22) as usize {
        let s = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        let rot = Quat::from_rotation_y(rng.random_range(0.0..TAU)) * Quat::from_rotation_z(PI * 0.5);
        b.decor("rusty_can", o.at(along(rng), 0.08, s * rng.random_range(ROAD_HALF - 0.4..ROAD_HALF - 0.1)), rot, 1.0);
    }
    for _ in 0..(len * 0.9) as usize {
        let s = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        let (z, h) = if rng.random_bool(0.55) { (ROAD_HALF + WALK - 0.15, 0.15) } else { (ROAD_HALF + 0.08, 0.02) };
        let weed = &kit.weeds[rng.random_range(0..kit.weeds.len())];
        b.piece(weed, Transform::from_translation(o.at(along(rng), h, s * z)).with_rotation(Quat::from_rotation_y(rng.random_range(0.0..TAU))).with_scale(Vec3::splat(rng.random_range(1.4..2.4))), kit.weed_mat.clone(), false);
    }
    if busy {
        for (name, odds) in [("hydrant", 0.35), ("utility", 0.5)] {
            if rng.random_bool(odds) {
                let s = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let z = if name == "hydrant" { ROAD_HALF + 0.5 } else { ROAD_HALF + WALK - 0.35 };
                b.place(name, o.at(along(rng), 0.15, s * z), o.yaw + if s > 0.0 { PI } else { 0.0 }, None, loot);
            }
        }
        if rng.random_bool(0.2) {
            // An old roadblock.
            let x = along(rng);
            for (z, turn) in [(-2.6, 0.25), (0.4, -0.12), (2.9, 0.1)] {
                b.place("barrier", o.at(x, 0.02, z), o.yaw + PI * 0.5 + turn, None, loot);
            }
            extras.push(Extra::Drum { at: o.at(x + 2.0, 0.02, -0.8) });
        }
    }
}

/// Where two streets meet: the corners, and pavement across any side that goes nowhere.
fn junction(b: &mut Builder, o: &Spot, open: [bool; 4], rng: &mut StdRng) {
    let kit = b.kit;
    let (paving, paving_m) = kit.paving.clone();
    let c = ROAD_HALF + WALK * 0.5;
    let mut kerb = |b: &mut Builder, len: f32, x: f32, z: f32, turn: f32| {
        if !b.shell {
            b.piece(&kerb_mesh(len, rng), Transform::from_translation(o.at(x, 0.156, z)).with_rotation(o.rot * Quat::from_rotation_y(turn)), kit.kerb.clone(), false);
        }
    };
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            b.slab(o.at(sx * c, 0.0, sz * c), Vec3::new(WALK, 0.3, WALK), o.yaw, paving.clone(), paving_m, true);
            // (Not where the pavement carries straight on across.)
            let (shut_x, shut_z) = (!open[if sx < 0.0 { 0 } else { 1 }], !open[if sz < 0.0 { 2 } else { 3 }]);
            if !shut_z {
                kerb(b, WALK, sx * (ROAD_HALF + 0.135), sz * c, if sx > 0.0 { -PI * 0.5 } else { PI * 0.5 });
            }
            if !shut_x {
                kerb(b, WALK, sx * c, sz * (ROAD_HALF + 0.135), if sz > 0.0 { PI } else { 0.0 });
            }
        }
    }
    for (i, (x, z)) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0f32)].into_iter().enumerate() {
        if open[i] {
            continue;
        }
        let along_x = i > 1;
        let size = if along_x { Vec3::new(ROAD_HALF * 2.0, 0.3, WALK) } else { Vec3::new(WALK, 0.3, ROAD_HALF * 2.0) };
        b.slab(o.at(x * c, 0.0, z * c), size, o.yaw, paving.clone(), paving_m, true);
        let turn = [PI * 0.5, -PI * 0.5, 0.0, PI][i];
        kerb(b, ROAD_HALF * 2.0, x * (ROAD_HALF + 0.135), z * (ROAD_HALF + 0.135), turn);
    }
    if !b.shell {
        b.iron("manhole", o.at(rng.random_range(-1.5..1.5), 0.026, rng.random_range(-1.5..1.5)), 0.4);
    }
}

/// Where a building came down: stumps of its walls, and what people have dumped there since.
fn lot(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, w: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let kit = b.kit;
    let (brick, tex) = kit.bricks[rng.random_range(0..kit.bricks.len())].clone();
    b.slab(o.at(0.0, -0.05, DEPTH * 0.5), Vec3::new(w, 0.3, DEPTH), o.yaw, kit.concrete.clone(), 3.0, true);
    // Each wall in lengths of its own height, as it broke.
    for (along, from, to, fixed) in [(true, -w * 0.5, w * 0.5, 0.15), (true, -w * 0.5, w * 0.5, DEPTH - 0.15), (false, 0.3, DEPTH - 0.3, -w * 0.5 + 0.13), (false, 0.3, DEPTH - 0.3, w * 0.5 - 0.13)] {
        let mut x = from;
        while x < to - 0.2 {
            let (l, h) = (rng.random_range(0.6..1.7f32).min(to - x), rng.random_range(0.0..1.0f32).powi(2) * 1.9 + 0.12);
            if h > 0.24 {
                let (c, size) = if along { (o.at(x + l * 0.5, h * 0.5 + 0.05, fixed), Vec3::new(l, h, 0.25)) } else { (o.at(fixed, h * 0.5 + 0.05, x + l * 0.5), Vec3::new(0.25, h, l)) };
                b.slab(c, size, o.yaw, brick.clone(), tex, true);
            }
            x += l;
        }
    }
    // Loose bricks and lumps of wall.
    for _ in 0..if b.shell { 0 } else { 60 } {
        let s = rng.random_range(0.5..1.0f32);
        let size = if rng.random_bool(0.8) { Vec3::new(0.22, 0.07, 0.1) } else { Vec3::new(0.5, 0.25, 0.35) * s };
        let (p, q) = (Vec2::new(rng.random_range(-w * 0.45..w * 0.45), rng.random_range(0.6..DEPTH - 0.6)), rng.random_range(0.0..TAU));
        b.board(Transform::from_translation(o.at(p.x, 0.1 + size.y * 0.4, p.y)).with_rotation(Quat::from_rotation_y(q) * Quat::from_rotation_z(rng.random_range(-0.4..0.4))), size, brick.clone(), tex);
    }
    match rng.random_range(0..3) {
        0 => extras.push(Extra::Stand { id: "dumpster", at: o.at(0.0, 0.1, DEPTH * 0.5), yaw: o.yaw + 0.15, block: Vec3::new(1.95, 1.45, 1.15), nth: Some(90) }),
        1 if w > 9.0 => extras.push(Extra::Car { id: "burned_b", at: o.at(0.0, 0.1, DEPTH * 0.5), yaw: o.yaw + 0.5, nth: 91 }),
        _ => {
            b.place("box", o.at(-1.0, 0.1, 3.0), o.yaw + 0.3, Some(("Box", 3, 2, LootTable::Scav, 0.5)), loot);
            b.place("sofa", o.at(1.2, 0.1, 4.4), o.yaw + 2.6, None, loot);
        }
    }
}

/// A big plain building with a wide doorway in the front: a barn in weathered boards, or a unit in
/// corrugated sheet on a brick footing.
fn shed(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, (w, d, h): (f32, f32, f32), nth: usize, rng: &mut StdRng, loot: &mut StdRng) {
    let kit = b.kit;
    let barn = nth % 2 == 0;
    let clad = if barn { &kit.cladding } else { &kit.sheets };
    let (wall, tex) = clad[nth / 2 % clad.len()].clone();
    let (foot, foot_m) = kit.bricks[nth % 4].clone();
    // (Grey, or gone red. Never the colour of the walls.)
    let (roof, roof_m) = kit.sheets[if barn || nth / 2 % 3 == 0 { 2 * (nth / 4 % 2) } else { 0 } % kit.sheets.len()].clone();
    let t = 0.16;
    b.slab(o.at(0.0, -0.12, d * 0.5), Vec3::new(w, 0.36, d), o.yaw, kit.concrete.clone(), 3.0, true);
    b.floor(crate::ground::Ground::Concrete);
    let base = 0.06;
    let door = (w * 0.42).clamp(3.4, 5.5);
    let front = [(0.0, door, 0.0, h - 0.9)];
    let back = [(w * 0.5 - 1.7, 1.1, 0.0, 2.1)];
    let low = 0.9;
    for (z, holes) in [(t * 0.5, &front), (d - t * 0.5, &back)] {
        for (c, size) in wall_pieces(w, h, holes) {
            b.slab(o.at(c.x, base + c.y, z), Vec3::new(size.x, size.y, t), o.yaw, wall.clone(), tex, true);
        }
        if !barn {
            for (c, size) in wall_pieces(w + 0.06, low, &[(holes[0].0, holes[0].1, 0.0, low)]) {
                b.slab(o.at(c.x, base + c.y, z), Vec3::new(size.x, size.y, t + 0.1), o.yaw, foot.clone(), foot_m, false);
            }
        }
    }
    for s in [-1.0f32, 1.0] {
        b.slab(o.at(s * (w * 0.5 - t * 0.5), base + h * 0.5, d * 0.5), Vec3::new(t, h, d), o.yaw, wall.clone(), tex, true);
        if !barn {
            b.slab(o.at(s * (w * 0.5 - t * 0.5), base + low * 0.5, d * 0.5), Vec3::new(t + 0.1, low, d), o.yaw, foot.clone(), foot_m, false);
        }
    }
    // Two slopes meeting down the middle, and the gables under them.
    let pitch = if barn { 0.5f32 } else { 0.24 };
    let (half, over) = (w * 0.5, 0.35);
    let run = half + over;
    let (long, rise) = (run / pitch.cos(), half * pitch.tan());
    for s in [-1.0f32, 1.0] {
        let tilt = o.rot * Quat::from_rotation_z(-s * pitch);
        let mid = o.at(s * run * 0.5, base + h + rise - run * 0.5 * pitch.tan(), d * 0.5);
        // (Turned, so the ribs run down the slope as they would to shed rain.)
        b.board(Transform::from_translation(mid + tilt * Vec3::Y * 0.05).with_rotation(tilt * Quat::from_rotation_y(PI * 0.5)), Vec3::new(d + over * 2.0, 0.06, long), roof.clone(), roof_m);
    }
    b.board(Transform::from_translation(o.at(0.0, base + h + rise + 0.09, d * 0.5)).with_rotation(o.rot), Vec3::new(0.34, 0.09, d + over * 2.0), kit.pipe.clone(), 2.2);
    let gable = crate::street::gable_mesh(w, rise + 0.02, t, tex);
    for z in [t * 0.5, d - t * 0.5] {
        b.piece(&gable, Transform::from_translation(o.at(0.0, base + h - 0.01, z)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5)), wall.clone(), true);
    }
    // Two tall doors slid or swung back against the front.
    for s in [-1.0f32, 1.0] {
        let leaf = door * 0.5;
        b.slab(o.at(s * (door * 0.5 + leaf * 0.52), base + (h - 0.9) * 0.5, -0.09), Vec3::new(leaf, h - 0.95, 0.07), o.yaw, if barn { wall.clone() } else { kit.sheets[(nth / 2 + 1) % kit.sheets.len()].0.clone() }, tex, false);
    }
    b.slab(o.at(0.0, base + h - 0.82, -0.09), Vec3::new(door * 2.1, 0.09, 0.1), o.yaw, kit.frame.clone(), 1.0, false);
    if b.shell {
        b.slab(o.at(0.0, base + h * 0.45, d * 0.5), Vec3::new(w - 0.6, h * 0.86, d - 0.6), o.yaw, kit.dark_room.clone(), 1.0, false);
        return;
    }
    b.inside = true;
    b.room(Transform::from_translation(o.at(0.0, h * 0.55, d * 0.5)).with_rotation(o.rot).with_scale(Vec3::new(w - 0.4, h * 1.2 + rise, d - 0.4)));
    // The frame: posts down each side and a beam across at each pair.
    let bays = (d / 4.5).round().max(2.0) as usize;
    let timber = if barn { kit.boards.clone() } else { kit.frame.clone() };
    for i in 0..=bays {
        let z = (i as f32 / bays as f32) * (d - 0.8) + 0.4;
        for s in [-1.0f32, 1.0] {
            b.slab(o.at(s * (w * 0.5 - t - 0.11), base + h * 0.5, z), Vec3::new(0.2, h, 0.2), o.yaw, timber.clone(), 2.4, true);
        }
        b.slab(o.at(0.0, base + h - 0.1, z), Vec3::new(w - 0.4, 0.22, 0.16), o.yaw, timber.clone(), 2.4, false);
        if i > 0 && i < bays {
            let mut j = crate::household::Joiner::default();
            j.works_lamp(0.0, 0.35);
            crate::household::deliver(b, j, Transform::from_translation(o.at(0.0, base + h - 0.2, z)).with_rotation(o.rot));
        }
    }
    // Along the walls: shelving, drums, crates, a chest of tools; something bigger in the middle.
    let inner = w * 0.5 - 0.75;
    for s in [-1.0f32, 1.0] {
        let into = o.yaw - s * PI * 0.5;
        let mut z = rng.random_range(1.6..2.6);
        while z < d - 2.4 {
            let at = o.at(s * inner, base, z);
            match rng.random_range(0..9) {
                0 | 1 => {
                    b.place("shelves", at, into, Some(("Shelves", 4, 3, LootTable::Industrial, 0.75)), loot);
                    crate::street::stock(b, at, into, &["toolbox", "jerrycan", "crate", "box"], 0.5, rng);
                }
                2 => {
                    b.place("tool_chest", at, into, Some(("Tool chest", 4, 3, LootTable::Tools, 0.7)), loot);
                }
                3 => {
                    for k in 0..rng.random_range(1..4) {
                        b.place("barrel", o.at(s * inner, base, z + k as f32 * 0.72), rng.random_range(0.0..TAU), None, loot);
                    }
                    z += 1.0;
                }
                4 => {
                    b.place("jerrycan", at, into, Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot);
                    b.place("toolbox", o.at(s * inner, base, z + 0.7), into, Some(("Toolbox", 3, 2, LootTable::Tools, 0.6)), loot);
                }
                5 => crate::street::crate_stack(b, at, into, rng),
                6 => {
                    b.place("stepladder", at, into + rng.random_range(-0.2..0.2), None, loot);
                }
                7 => {
                    let i = b.place("weapon_crate", at, into, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot);
                    if rng.random_bool(0.6) {
                        b.lock(i, Lock::Crate);
                    }
                }
                _ if z < d - 3.2 => {
                    let (dice, mid) = (&mut StdRng::seed_from_u64(rng.random()), z + 0.45);
                    let mut j = crate::household::Joiner::default();
                    j.workbench(dice);
                    let wall = o.at(s * (w * 0.5 - t - 0.02), base, mid);
                    crate::household::deliver(b, j, Transform::from_translation(wall).with_rotation(Quat::from_rotation_y(into)));
                    b.block("workbench", o.at(s * (w * 0.5 - t - 0.35), base + 0.44, mid), Vec3::new(0.9, 0.44, 0.33), into);
                    z += 1.0;
                }
                _ => {}
            }
            z += rng.random_range(1.3..2.6);
        }
    }
    if w > 10.0 && rng.random_bool(0.6) {
        extras.push(Extra::Car { id: ["pickup", "van", "pirozhok"][rng.random_range(0..3)], at: o.at(rng.random_range(-0.6..0.6), base, d * 0.55), yaw: o.yaw + if rng.random_bool(0.5) { PI } else { 0.0 }, nth: 100 });
    } else {
        b.place("stash", o.at(0.6, base, d * 0.6), o.yaw + 0.5, Some(("Scav stash", 5, 3, LootTable::Stash, 0.9)), loot);
    }
    b.inside = false;
}

/// A country church: a square tower with a short spire at the front, a nave behind it.
fn church(b: &mut Builder, o: &Spot, nth: usize, rng: &mut StdRng, loot: &mut StdRng) {
    let kit = b.kit;
    let (stone, tex) = kit.stone[nth % kit.stone.len()].clone();
    let (slate, slate_m) = kit.roofs[0].clone();
    let c = kit.concrete.clone();
    let dark = kit.dark_room.clone();
    let (hw, z0, z1, h, t) = (4.4f32, 0.0f32, 19.0f32, 5.6f32, 0.5f32);
    let d = z1 - z0;
    let floor = 0.12;
    b.slab(o.at(0.0, -0.2, d * 0.5), Vec3::new(hw * 2.0, 0.64, d), o.yaw, c.clone(), 3.0, true);
    b.slab(o.at(0.0, -0.2, -2.4), Vec3::new(5.0, 0.64, 5.0), o.yaw, c.clone(), 3.0, true);
    b.floor(crate::ground::Ground::Tile);
    // The nave's side walls, with tall windows between buttresses.
    let wins: Vec<(f32, f32, f32, f32)> = (0..4).map(|i| ((i as f32 - 1.5) * 4.3, 1.1, 1.5, 4.4)).collect();
    for s in [-1.0f32, 1.0] {
        for (p, size) in wall_pieces(d, h, &wins) {
            b.slab(o.at(s * (hw - t * 0.5), floor + p.y, d * 0.5 + p.x), Vec3::new(t, size.y, size.x), o.yaw, stone.clone(), tex, true);
        }
        for w in &wins {
            let z = d * 0.5 + w.0;
            // A pointed head: the corners filled in on a slant.
            for e in [-1.0f32, 1.0] {
                let tilt = o.rot * Quat::from_rotation_x(e * 0.62);
                b.board(Transform::from_translation(o.at(s * (hw - t * 0.5), floor + 4.22, z + e * 0.47)).with_rotation(tilt), Vec3::new(t - 0.04, 0.75, 0.3), stone.clone(), tex);
            }
            b.slab(o.at(s * (hw + 0.03), floor + 1.45, z), Vec3::new(0.2, 0.12, 1.4), o.yaw, c.clone(), 3.0, false);
            b.slab(o.at(s * (hw - 0.3), floor + 2.95, z), Vec3::new(0.07, 2.9, 0.07), o.yaw, kit.frame.clone(), 1.0, false);
            for y in [2.2, 3.2] {
                b.slab(o.at(s * (hw - 0.3), floor + y, z), Vec3::new(0.05, 0.05, 1.1), o.yaw, kit.frame.clone(), 1.0, false);
            }
            b.pane(o.at(s * (hw - 0.3), floor + 2.95, z), Vec3::new(0.02, 2.9, 1.08), o.yaw, true);
        }
        for i in 0..5 {
            let z = d * 0.5 + (i as f32 - 2.0) * 4.3;
            b.slab(o.at(s * (hw + 0.28), floor + 1.9, z), Vec3::new(0.62, 4.2, 0.55), o.yaw, stone.clone(), tex, true);
            b.board(Transform::from_translation(o.at(s * (hw + 0.26), floor + 4.2, z)).with_rotation(o.rot * Quat::from_rotation_z(-s * 0.7)), Vec3::new(0.8, 0.09, 0.62), c.clone(), 3.0);
        }
    }
    // Ends: the far one with a big window, the near one with the way through to the tower.
    for (z, holes) in [(d - t * 0.5, [(0.0, 2.4, 1.7, 5.0)]), (t * 0.5, [(0.0, 1.8, 0.0, 2.7)])] {
        for (p, size) in wall_pieces(hw * 2.0 - 0.02, h, &holes) {
            b.slab(o.at(p.x, floor + p.y, z), Vec3::new(size.x, size.y, t), o.yaw, stone.clone(), tex, true);
        }
    }
    for x in [-0.6, 0.0, 0.6] {
        b.slab(o.at(x, floor + 3.35, d - 0.3), Vec3::new(0.09, 3.3, 0.12), o.yaw, stone.clone(), tex, false);
    }
    b.pane(o.at(0.0, floor + 3.35, d - 0.3), Vec3::new(2.4, 3.3, 0.02), o.yaw, true);
    // The roof.
    let pitch = 0.86f32;
    let run = hw + 0.35;
    let rise = hw * pitch.tan();
    let long = run / pitch.cos();
    for s in [-1.0f32, 1.0] {
        let tilt = o.rot * Quat::from_rotation_z(-s * pitch);
        let mid = o.at(s * run * 0.5, floor + h + rise - run * 0.5 * pitch.tan(), d * 0.5);
        b.board(Transform::from_translation(mid + tilt * Vec3::Y * 0.06).with_rotation(tilt), Vec3::new(long, 0.1, d + 0.3), slate.clone(), slate_m);
    }
    b.board(Transform::from_translation(o.at(0.0, floor + h + rise + 0.12, d * 0.5)).with_rotation(o.rot), Vec3::new(0.3, 0.16, d + 0.34), c.clone(), 3.0);
    let gable = crate::street::gable_mesh(hw * 2.0, rise + 0.02, t, tex);
    for z in [t * 0.5, d - t * 0.5] {
        b.piece(&gable, Transform::from_translation(o.at(0.0, floor + h - 0.01, z)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5)), stone.clone(), true);
    }
    // The tower.
    let (tw, th, tz) = (2.5f32, 15.5f32, -2.4f32);
    let doorway = [(0.0, 1.7, 0.0, 2.8)];
    for (p, size) in wall_pieces(tw * 2.0, th, &doorway) {
        b.slab(o.at(p.x, floor + p.y, tz - tw + t * 0.5), Vec3::new(size.x, size.y, t), o.yaw, stone.clone(), tex, true);
        b.slab(o.at(p.x, floor + p.y, tz + tw - t * 0.5), Vec3::new(size.x, size.y, t - 0.02), o.yaw, stone.clone(), tex, true);
    }
    for s in [-1.0f32, 1.0] {
        b.slab(o.at(s * (tw - t * 0.5), floor + th * 0.5, tz), Vec3::new(t, th, tw * 2.0 - t * 2.0 + 0.02), o.yaw, stone.clone(), tex, true);
        for e in [-1.0f32, 1.0] {
            b.slab(o.at(s * (tw + 0.02), floor + 5.6, tz + e * (tw + 0.02)), Vec3::new(0.75, 11.2, 0.75), o.yaw, stone.clone(), tex, true);
            b.slab(o.at(s * (tw - 0.12), floor + th + 0.85, tz + e * (tw - 0.12)), Vec3::new(0.42, 1.1, 0.42), o.yaw, stone.clone(), tex, false);
        }
    }
    for y in [5.2, 10.4, th] {
        b.slab(o.at(0.0, floor + y, tz), Vec3::new(tw * 2.0 + 0.3, 0.26, tw * 2.0 + 0.3), o.yaw, c.clone(), 3.0, false);
    }
    for (x, z, turn) in [(0.0, -tw, 0.0), (0.0, tw, 0.0), (-tw, 0.0, PI * 0.5), (tw, 0.0, PI * 0.5f32)] {
        // Louvred openings up by the bells, a slit lower down, a parapet above.
        let out = Vec3::new(x, 0.0, z) * 1.012;
        let face = o.yaw + turn;
        b.slab(o.at(out.x, floor + 12.9, tz + out.z), Vec3::new(1.5, 2.7, 0.05), face, dark.clone(), 1.0, false);
        for k in 0..6 {
            let tilt = Quat::from_rotation_y(face) * Quat::from_rotation_x(if z > 0.0 || x < 0.0 { 0.5 } else { -0.5 });
            b.board(Transform::from_translation(o.at(out.x * 1.01, floor + 11.8 + k as f32 * 0.44, tz + out.z * 1.01)).with_rotation(tilt), Vec3::new(1.5, 0.05, 0.22), kit.boards.clone(), 2.0);
        }
        b.slab(o.at(out.x, floor + 7.6, tz + out.z), Vec3::new(0.34, 1.7, 0.05), face, dark.clone(), 1.0, false);
        b.slab(o.at(x * 0.94, floor + th + 0.45, tz + z * 0.94), Vec3::new(tw * 2.0 - 0.3, 0.7, 0.26), face, stone.clone(), tex, false);
    }
    // The spire: four slates leaning in.
    let spire = spire_mesh(tw - 0.35, 5.2, slate_m);
    b.piece(&spire, Transform::from_translation(o.at(0.0, floor + th + 0.1, tz)).with_rotation(o.rot), slate, true);
    b.slab(o.at(0.0, floor + th + 6.1, tz), Vec3::new(0.08, 1.9, 0.08), o.yaw, kit.frame.clone(), 1.0, false);
    b.slab(o.at(0.0, floor + th + 6.5, tz), Vec3::new(0.7, 0.09, 0.09), o.yaw, kit.frame.clone(), 1.0, false);
    if b.shell {
        b.slab(o.at(0.0, floor + h * 0.5, d * 0.5), Vec3::new(hw * 2.0 - 1.3, h - 0.3, d - 1.3), o.yaw, dark, 1.0, false);
        return;
    }
    // A door on its hinges.
    b.slab(o.at(-1.15, floor + 1.3, tz - tw + 1.1), Vec3::new(0.09, 2.6, 0.85), o.yaw + 0.3, kit.boards.clone(), 2.0, true);
    b.slab(o.at(1.15, floor + 1.3, tz - tw + 1.1), Vec3::new(0.09, 2.6, 0.85), o.yaw - 0.25, kit.boards.clone(), 2.0, true);
    b.inside = true;
    b.room(Transform::from_translation(o.at(0.0, 4.5, d * 0.5)).with_rotation(o.rot).with_scale(Vec3::new(hw * 2.0 - 0.6, 9.4, d - 0.6)));
    b.room(Transform::from_translation(o.at(0.0, 1.9, tz)).with_rotation(o.rot).with_scale(Vec3::new(tw * 2.0 - 0.6, 4.0, tw * 2.0 - 0.6)));
    // Roof trusses, pews, and what's left of the altar.
    for i in 0..5 {
        let z = 2.0 + i as f32 * 3.8;
        b.slab(o.at(0.0, floor + h - 0.05, z), Vec3::new(hw * 2.0 - 0.8, 0.24, 0.2), o.yaw, kit.boards.clone(), 2.4, false);
        for s in [-1.0f32, 1.0] {
            let tilt = o.rot * Quat::from_rotation_z(-s * pitch);
            b.board(Transform::from_translation(o.at(s * run * 0.47, floor + h + rise - run * 0.47 * pitch.tan() - 0.14, z)).with_rotation(tilt), Vec3::new(long * 0.92, 0.16, 0.14), kit.boards.clone(), 2.4);
        }
    }
    for r in 0..7 {
        for s in [-1.0f32, 1.0] {
            let (gone, turn, shove) = (rng.random_bool(0.2), if rng.random_bool(0.25) { rng.random_range(-0.5..0.5f32) } else { 0.0 }, rng.random_range(-0.1..0.1f32));
            if gone {
                continue;
            }
            let (p, yaw) = (o.at(s * 2.35 + shove, floor, 3.0 + r as f32 * 1.35), o.yaw + turn);
            let rot = Quat::from_rotation_y(yaw);
            let mut part = |c: Vec3, size: Vec3, solid: bool| b.slab(p + rot * c, size, yaw, kit.boards.clone(), 2.0, solid);
            part(Vec3::new(0.0, 0.44, 0.0), Vec3::new(2.3, 0.05, 0.4), true);
            part(Vec3::new(0.0, 0.68, -0.21), Vec3::new(2.3, 0.62, 0.05), true);
            for e in [-1.0f32, 1.0] {
                part(Vec3::new(e * 1.13, 0.45, -0.03), Vec3::new(0.06, 0.9, 0.46), false);
            }
        }
    }
    b.slab(o.at(0.0, floor + 0.09, d - 2.4), Vec3::new(hw * 2.0 - 1.0, 0.18, 3.6), o.yaw, c.clone(), 3.0, true);
    b.slab(o.at(0.0, floor + 0.62, d - 1.9), Vec3::new(2.2, 0.9, 0.8), o.yaw, stone, tex, true);
    let up = floor + 0.18;
    b.loose(o.at(0.55, floor + 1.07, d - 2.0), o.yaw + PI, LootTable::OnAltar);
    b.place("sideboard", o.at(-3.2, up, d - 2.6), o.yaw + PI * 0.5, Some(("Vestry sideboard", 5, 3, LootTable::Church, 1.3)), loot);
    b.place("stash", o.at(2.9, up, d - 1.6), o.yaw + 0.3, Some(("Hidden stash", 5, 3, LootTable::Stash, 0.9)), loot);
    if rng.random_bool(0.6) {
        let i = b.place("safe", o.at(3.4, up, d - 3.4), o.yaw - PI * 0.5, Some(("Safe", 4, 3, LootTable::Safe, 0.6)), loot);
        b.lock(i, Lock::Safe);
    }
    b.place("suitcase", o.at(-1.6, floor, 1.9), 0.8, Some(("Suitcase", 4, 3, LootTable::Suitcase, 0.55)), loot);
    b.inside = false;
}

/// Four triangles leaning in to a point, `half` wide and `tall`, standing on the origin.
pub fn spire_mesh(half: f32, tall: f32, tex: f32) -> Mesh {
    let (mut pos, mut nrm, mut uv) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI * 0.5);
        let n = turn * Vec3::new(0.0, half, tall).normalize();
        for (p, t) in [(Vec3::new(-half, 0.0, half), [0.0, tall]), (Vec3::new(half, 0.0, half), [half * 2.0, tall]), (Vec3::new(0.0, tall, 0.0), [half, 0.0])] {
            pos.push((turn * p).to_array());
            nrm.push(n.to_array());
            uv.push([t[0] / tex, t[1] / tex]);
        }
    }
    let mut m = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    let _ = m.generate_tangents();
    m
}

/// A filling station's canopy and pumps, its shop being next door.
fn forecourt(b: &mut Builder, extras: &mut Vec<Extra>, o: &Spot, nth: usize, rng: &mut StdRng) {
    let kit = b.kit;
    let paint = kit.fascias[[2, 3, 5][nth % 3]].clone();
    b.slab(o.at(0.0, -0.09, 0.0), Vec3::new(26.0, 0.24, 15.4), o.yaw, kit.yard.0.clone(), kit.yard.1, false);
    let (h, w, d) = (4.7, 15.0, 7.6);
    b.slab(o.at(0.0, h + 0.3, 0.0), Vec3::new(w, 0.5, d), o.yaw, kit.trim.clone(), 3.0, true);
    for s in [-1.0f32, 1.0] {
        b.slab(o.at(0.0, h + 0.36, s * (d * 0.5 + 0.02)), Vec3::new(w + 0.12, 0.76, 0.08), o.yaw, paint.clone(), 1.0, false);
        b.slab(o.at(s * (w * 0.5 + 0.02), h + 0.36, 0.0), Vec3::new(0.08, 0.76, d + 0.12), o.yaw, paint.clone(), 1.0, false);
        let x = s * 4.2;
        // An island with a post at each end and two pumps between.
        b.slab(o.at(x, 0.1, 0.0), Vec3::new(1.2, 0.2, 5.2), o.yaw, kit.concrete.clone(), 3.0, true);
        for e in [-1.0f32, 1.0] {
            b.slab(o.at(x, h * 0.5 + 0.1, e * 2.15), Vec3::new(0.26, h, 0.26), o.yaw, kit.trim.clone(), 1.0, true);
            let (z, knocked) = (e * 0.85, rng.random_bool(0.2));
            let tilt = o.rot * Quat::from_rotation_z(if knocked { 0.22 } else { 0.0 });
            let foot = o.at(x, 0.2, z);
            let mut part = |c: Vec3, size: Vec3, mat: &Handle<StandardMaterial>| b.board(Transform::from_translation(foot + tilt * c).with_rotation(tilt), size, mat.clone(), 1.0);
            part(Vec3::new(0.0, 0.75, 0.0), Vec3::new(0.5, 1.5, 0.8), &kit.trim);
            part(Vec3::new(0.0, 1.58, 0.0), Vec3::new(0.54, 0.2, 0.86), &paint);
            for f in [-1.0f32, 1.0] {
                part(Vec3::new(f * 0.255, 1.18, 0.0), Vec3::new(0.02, 0.36, 0.56), &kit.dark_room);
                part(Vec3::new(f * 0.27, 0.72, 0.28), Vec3::new(0.09, 0.26, 0.1), &kit.pipe);
                part(Vec3::new(f * 0.3, 0.45, 0.31), Vec3::new(0.045, 0.7, 0.045), &kit.pipe);
            }
            b.solid(foot + Vec3::Y * 0.8, Vec3::new(0.27, 0.8, 0.42), o.yaw);
        }
    }
    // The price board by the road.
    for e in [-0.75f32, 0.75] {
        b.slab(o.at(11.4 + e, 2.0, -6.4), Vec3::new(0.12, 4.0, 0.12), o.yaw, kit.frame.clone(), 1.0, true);
    }
    b.slab(o.at(11.4, 4.3, -6.4), Vec3::new(1.9, 2.4, 0.2), o.yaw, kit.trim.clone(), 1.0, false);
    b.slab(o.at(11.4, 5.2, -6.4), Vec3::new(1.94, 0.62, 0.24), o.yaw, paint, 1.0, false);
    for k in 0..3 {
        b.slab(o.at(11.4, 4.55 - k as f32 * 0.55, -6.4), Vec3::new(1.5, 0.36, 0.23), o.yaw, kit.dark_room.clone(), 1.0, false);
    }
    if rng.random_bool(0.7) {
        extras.push(Extra::Car { id: ["fiat", "sedan_b", "van", "bmw"][rng.random_range(0..4)], at: o.at(1.6, 0.03, 0.4), yaw: o.yaw + 0.05, nth: 100 });
    }
}

/// Felled trunks, stacked.
fn logs(b: &mut Builder, o: &Spot, n: u8, rng: &mut StdRng) {
    let (r, long) = (0.23f32, 5.4f32);
    let log: Mesh = Cylinder::new(r, long).mesh().resolution(if b.shell { 7 } else { 14 }).into();
    let lying = Quat::from_rotation_z(PI * 0.5);
    let n = n as i32 + 2;
    for row in 0..n {
        for k in 0..n - row {
            let z = (k as f32 - (n - row - 1) as f32 * 0.5) * r * 2.04;
            let (dx, spin) = (rng.random_range(-0.35..0.35), rng.random_range(0.0..TAU));
            let at = Transform::from_translation(o.at(dx, r + row as f32 * r * 1.75 - 0.05, z)).with_rotation(o.rot * lying * Quat::from_rotation_y(spin));
            b.piece(&log, at, b.kit.bark.clone(), true);
        }
    }
    let half = Vec3::new(long * 0.5, n as f32 * r * 0.88, n as f32 * r * 0.8);
    b.solid(o.at(0.0, half.y, 0.0), half, o.yaw);
}

/// What's lying about outside a farm, a sawmill, a depot or a filling station.
#[allow(clippy::too_many_arguments)]
fn yard(b: &mut Builder, extras: &mut Vec<Extra>, site: &Site, t: &Terrain, kind: SpotKind, w: f32, d: f32, rng: &mut StdRng, loot: &mut StdRng) {
    let wants: &[&str] = match kind {
        SpotKind::Farm => &["pickup", "barrel", "barrel", "gas", "tyres", "crates", "jerrycan", "bin", "dumpster"],
        SpotKind::Station => &["bin", "tyres", "gas", "sedan_a", "crates", "dumpster"],
        SpotKind::Sawmill => &["pickup", "barrel", "crates", "crates", "tyres", "dumpster", "van", "jerrycan"],
        SpotKind::Depot => &["van", "burned_a", "barrel", "barrel", "crates", "crates", "weapon", "tyres", "barrier", "barrier", "barrier"],
        _ => &["barrel", "crates"],
    };
    let mut put: Vec<(Vec2, f32)> = Vec::new();
    for what in wants {
        let (big, turn) = (if CARS.contains(what) { 2.7 } else if *what == "dumpster" { 1.4 } else { 0.8 }, rng.random_range(0.0..TAU));
        // Somewhere with nothing in the way.
        let Some(p) = (0..20).map(|_| site.spot(Vec2::new(rng.random_range(-0.5..0.5) * w, rng.random_range(-0.5..0.5) * d))).find(|p| {
            REGION.free(*p, big + 0.3) && put.iter().all(|(q, r)| q.distance(*p) > r + big + 0.4)
        }) else {
            continue;
        };
        put.push((p, big));
        let at = Vec3::new(p.x, t.height(p.x, p.y), p.y);
        match *what {
            "dumpster" => extras.push(Extra::Stand { id: "dumpster", at, yaw: turn, block: Vec3::new(1.95, 1.45, 1.15), nth: Some(90) }),
            "crates" => crate::street::crate_stack(b, at, turn, rng),
            "weapon" => {
                b.place("weapon_crate", at, turn, Some(("Weapon crate", 6, 4, LootTable::Military, 0.9)), loot);
            }
            "tyres" => {
                let n = rng.random_range(2..5);
                for i in 0..n {
                    let r = Quat::from_rotation_y(rng.random_range(0.0..TAU)) * Quat::from_rotation_x(PI * 0.5);
                    b.decor("tyre", at + Vec3::Y * (0.08 + 0.16 * i as f32) - r * Vec3::Y * 0.3, r, 1.0);
                }
                b.block("tyres", at + Vec3::Y * 0.08 * n as f32, Vec3::new(0.3, 0.08 * n as f32, 0.3), 0.0);
            }
            "bin" => {
                b.place("bin", at, turn, Some(("Bin", 3, 2, LootTable::Bin, 0.6)), loot);
            }
            "jerrycan" => {
                b.place("jerrycan", at, turn, Some(("Jerrycan", 2, 2, LootTable::Fuel, 0.35)), loot);
            }
            car if CARS.contains(&car) => extras.push(Extra::Car { id: CARS.iter().copied().find(|c| *c == car).unwrap(), at, yaw: turn, nth: 100 + extras.len() as u16 }),
            "barrel" | "gas" | "barrier" => {
                let name = if *what == "barrel" { "barrel" } else if *what == "gas" { "gas" } else { "barrier" };
                b.place(name, at, turn, None, loot);
            }
            _ => {}
        }
    }
}

// --- what's been taken --------------------------------------------------------------------------

/// A container somebody's been into: what it holds now, and when you were last there.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Rummaged {
    pub day: f32,
    pub unlocked: bool,
    pub items: Vec<Item>,
    /// Ones nobody's found yet, by their place in `items`.
    pub hidden: Vec<u16>,
}

/// Every container you've been into, out where nothing's kept standing.
#[derive(Resource, Default)]
pub struct Looted(pub HashMap<Stocked, Rummaged>);

/// Containers in the world that aren't as they were put out, and the day you last had a hand in
/// them.
#[derive(Component)]
pub struct Touched(pub f32);

fn notice(mut commands: Commands, clock: Res<DayClock>, boxes: Query<(Entity, Ref<LootBox>), (With<Stocked>, Changed<LootBox>)>, locks: Query<(Entity, Ref<Locked>), (With<Stocked>, Changed<Locked>)>) {
    for e in boxes.iter().filter(|(_, b)| !b.is_added()).map(|(e, _)| e).chain(locks.iter().filter(|(_, l)| !l.is_added()).map(|(e, _)| e)) {
        commands.entity(e).insert(Touched(clock.now()));
    }
}

/// Which lot of loot is out: it changes when the cupboards are filled again, and no two games have
/// the same ones. (None drawn is a game from before there was any luck in it, or a scripted tour.)
fn batch(luck: u64, day: f32) -> u32 {
    let epoch = (day / RESTOCK) as u32;
    if luck == 0 { epoch } else { mix(luck ^ (epoch as u64) << 32) as u32 }
}

/// (SplitMix64's last step.)
fn mix(n: u64) -> u64 {
    let n = (n ^ n >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let n = (n ^ n >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ n >> 31
}

/// Something for a container that's always standing: loose things aren't hidden in anything.
fn fresh(b: &LootBox, loose: bool, items: Vec<Item>) -> LootBox {
    if loose { LootBox::open(&b.name, b.grid.w, b.grid.h, items) } else { LootBox::filled(&b.name, b.grid.w, b.grid.h, items) }
}

/// What's in the cupboards that are always standing, by this game's luck. (Everyone who's in it has
/// the same, as long as nobody's been into them.)
fn deal(ledger: Res<crate::ledger::Ledger>, mut was: Local<Option<u64>>, mut boxes: Query<(&Stocked, &mut LootBox, &Refills, &GlobalTransform, Has<crate::drops::Loose>, Ref<Refills>), Without<Touched>>) {
    let new = was.replace(ledger.luck) != Some(ledger.luck);
    for (s, mut b, r, at, loose, up) in &mut boxes {
        if new || up.is_added() {
            let rng = &mut StdRng::seed_from_u64(mix(ledger.luck ^ s.site << 16 ^ s.nth as u64));
            let land = REGION.land_at(at.translation().xz());
            let now = fresh(&b, loose, crate::items::roll_loot_in(r.0, Some(land), rng));
            *b.bypass_change_detection() = now;
        }
    }
}

/// Fill the cupboards that are always there again, once you've been gone long enough.
fn refill(clock: Res<DayClock>, time: Res<Time>, mut commands: Commands, mut rng: ResMut<crate::WorldRng>, mut boxes: Query<(Entity, &mut LootBox, &Refills, &Touched, &GlobalTransform, Option<&mut Locked>, Has<crate::drops::Loose>)>, cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>, mut due: Local<f32>) {
    *due -= time.delta_secs();
    let (true, Ok(cam)) = (*due <= 0.0, cam.single()) else { return };
    *due = 7.0;
    for (e, mut b, r, t, at, lock, loose) in &mut boxes {
        // (A day that's gone backwards is an older save.)
        if !(0.0..RESTOCK).contains(&(clock.now() - t.0)) && at.translation().distance(cam.translation()) > 60.0 {
            let land = REGION.land_at(at.translation().xz());
            let now = fresh(&b, loose, crate::items::roll_loot_in(r.0, Some(land), &mut rng.0));
            *b.bypass_change_detection() = now;
            if let Some(mut l) = lock {
                l.bypass_change_detection().unlocked = false;
            }
            commands.entity(e).remove::<Touched>();
        }
    }
}

type Boxes<'w, 's> = Query<'w, 's, (&'static Stocked, &'static LootBox, Option<&'static Locked>, &'static Touched)>;

pub fn note(b: &LootBox, lock: Option<&Locked>, t: &Touched) -> Rummaged {
    let items: Vec<Item> = b.grid.items.iter().map(|p| p.item.clone()).collect();
    let hidden = items.iter().enumerate().filter(|(_, i)| b.hidden.contains(&i.uid)).map(|(n, _)| n as u16).collect();
    Rummaged { day: t.0, unlocked: lock.is_some_and(|l| l.unlocked), items, hidden }
}

impl Rummaged {
    /// The container as you left it.
    pub fn again(&self, name: &str, w: u8, h: u8) -> LootBox {
        let mut b = LootBox::open(name, w, h, self.items.clone());
        b.hidden = self.hidden.iter().filter_map(|n| self.items.get(*n as usize)).map(|i| i.uid).collect();
        b
    }
}

/// What's been taken, for saving and loading.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Shelves<'w, 's> {
    town: ResMut<'w, Town>,
    looted: ResMut<'w, Looted>,
    standing: Boxes<'w, 's>,
}

impl Shelves<'_, '_> {
    /// Everything that's been touched, whether it's standing just now or not.
    pub fn save(&self, day: f32) -> Vec<(Stocked, Rummaged)> {
        let mut all = self.looted.0.clone();
        all.extend(self.standing.iter().map(|(s, b, l, t)| (*s, note(b, l, t))));
        all.into_iter().filter(|(s, r)| s.site == crate::shelter::SITE || day - r.day < RESTOCK).collect()
    }

    pub fn load(&mut self, all: Vec<(Stocked, Rummaged)>) {
        self.looted.0 = all.into_iter().collect();
        self.town.again = true;
    }
}

/// Put back what the save says was in the cupboards that are always standing, and in any others
/// that have just gone up.
fn put_back(mut commands: Commands, looted: Res<Looted>, town: Res<Town>, mut boxes: Query<(Entity, &Stocked, &mut LootBox, Option<&mut Locked>), Or<(With<Refills>, With<crate::mason::Kept>)>>) {
    if !town.again {
        return;
    }
    for (e, s, mut b, lock) in &mut boxes {
        match looted.0.get(s) {
            Some(r) => {
                *b.bypass_change_detection() = r.again(&b.name.clone(), b.grid.w, b.grid.h);
                if let Some(mut l) = lock {
                    l.bypass_change_detection().unlocked = r.unlocked;
                }
                commands.entity(e).insert(Touched(r.day));
            }
            None => {}
        }
    }
}

// --- putting it up and taking it down -----------------------------------------------------------

type Square = (i32, i32);

/// Which sites are in each square.
static SQUARES: LazyLock<HashMap<Square, Vec<u16>>> = LazyLock::new(|| {
    let mut all: HashMap<Square, Vec<u16>> = HashMap::default();
    for (i, s) in REGION.sites.iter().enumerate() {
        let c = (s.round().0 / SQUARE).floor();
        all.entry((c.x as i32, c.y as i32)).or_default().push(i as u16);
    }
    all
});

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Level {
    Shell,
    Full,
}

#[derive(Default)]
struct Standing {
    level: Option<Level>,
    things: Vec<Entity>,
    coming: Option<(Level, Task<Plans>)>,
}

/// A square of town as one mesh for each finish.
#[derive(Default)]
struct Skyline {
    things: Option<Vec<Entity>>,
    coming: Option<Task<HashMap<(AssetId<StandardMaterial>, bool), (Handle<StandardMaterial>, Geo)>>>,
}

/// What's standing just now.
#[derive(Resource, Default)]
pub struct Town {
    sites: HashMap<u16, Standing>,
    squares: HashMap<Square, Skyline>,
    /// A game's been loaded: take it all down and put it up as it was then.
    again: bool,
    /// Nothing is on its way: everything in sight is up, as far as it goes.
    pub resting: bool,
    /// How much further than usual to have everything fitted out, metres: a whole city at once, for
    /// whoever has to know all of it (raid.rs).
    #[cfg_attr(not(feature = "referee"), allow(dead_code))]
    pub wide: f32,
}

impl Town {
    /// Take it all down and put it up again as it was built.
    pub fn afresh(&mut self) {
        self.again = true;
    }

    /// Whether everything near `p` is up.
    pub fn ready(&self, p: Vec2) -> bool {
        self.ready_within(p, 45.0)
    }

    /// Whether every building that comes this close to `p` is there, insides and all.
    pub fn ready_within(&self, p: Vec2, r: f32) -> bool {
        let c = (p / SQUARE).floor().as_ivec2();
        let n = 1.max((r / SQUARE).ceil() as i32);
        (-n..=n).flat_map(|i| (-n..=n).map(move |j| (c.x + i, c.y + j))).filter_map(|s| SQUARES.get(&s)).flatten().all(|&i| near(&REGION.sites[i as usize], p) > r || self.sites.get(&i).is_some_and(|s| s.level == Some(Level::Full)))
    }
}

/// How far `p` is from the edge of something.
fn near(s: &Site, p: Vec2) -> f32 {
    let (at, r) = s.round();
    (at.distance(p) - r).max(0.0)
}

fn away(s: Square, p: Vec2) -> f32 {
    let lo = Vec2::new(s.0 as f32, s.1 as f32) * SQUARE;
    (lo - p).max(p - lo - SQUARE).max(Vec2::ZERO).length()
}

pub struct TownPlugin;

impl Plugin for TownPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Town>().init_resource::<Looted>().add_systems(Update, (notice, put_back, deal, stand, refill).chain().run_if(resource_exists::<Masonry>).run_if(resource_exists::<Scans>));
    }
}

/// How many things there are to search at a site, so a task never asks for more than there are.
pub fn boxes_at(site: &Site, kit: &Kit, t: &Terrain) -> usize {
    let p = draw(site, kit, t, false, 0);
    p.recipe.boxes() + p.extras.iter().filter(|e| matches!(e, Extra::Car { .. })).count()
}

/// What there is to search at a site, where it is and what it's shut with.
pub fn chests_at(site: &Site, kit: &Kit, t: &Terrain) -> Vec<(crate::items::LootTable, String, Vec3, Option<crate::locks::Lock>)> {
    draw(site, kit, t, false, 0).recipe.chests().map(|(table, label, at, lock)| (table, label.to_string(), at, lock)).collect()
}

/// The locked rooms in what stands there.
pub fn doors_at(site: &Site, kit: &Kit, t: &Terrain) -> Vec<(crate::items::ItemId, Vec3, f32)> {
    draw(site, kit, t, false, 0).recipe.doors().collect()
}

#[allow(clippy::too_many_arguments)]
fn stand(
    mut commands: Commands,
    terrain: Res<Terrain>,
    (kit, scans, world): (Res<Masonry>, Res<Scans>, Res<WorldAssets>),
    (clock, ledger): (Res<DayClock>, Res<crate::ledger::Ledger>),
    mut town: ResMut<Town>,
    mut looted: ResMut<Looted>,
    mut colliders: ResMut<Colliders>,
    mut meshes: ResMut<Assets<Mesh>>,
    cam: Query<&GlobalTransform, With<crate::player::PlayerCamera>>,
    boxes: Boxes,
) {
    let Ok(cam) = cam.single() else { return };
    let p = cam.translation().xz();
    let day = clock.now();
    let epoch = batch(ledger.luck, day);
    let hurry = !town.ready_within(p, 45.0 + town.wide);
    let Town { sites, squares, again, resting, wide } = &mut *town;
    let apart = APART + *wide;
    let far = FAR.max(apart + 20.0);
    if std::mem::take(again) {
        for e in sites.drain().flat_map(|(_, s)| s.things) {
            colliders.remove_entity(e);
            commands.entity(e).despawn();
        }
    }
    looted.0.retain(|_, r| day - r.day < RESTOCK);

    // What there ought to be, and how close up.
    let want = |i: u16| {
        let s = &REGION.sites[i as usize];
        // (What a city's known for is seen from right across it, coloured glass and all.)
        let reach = if matches!(s.build, Build::Cathedral | Build::Palace | Build::Keep) {
            apart - 20.0
        } else if s.roofed() || matches!(s.build, Build::Lot { .. } | Build::Shell { .. }) {
            INDOORS + *wide
        } else {
            STREETS + *wide
        };
        let d = near(s, p);
        let full = d < reach || d < reach + 14.0 && sites.get(&i).is_some_and(|s| s.level == Some(Level::Full));
        if full { Level::Full } else { Level::Shell }
    };
    let mut busy = sites.values().filter(|s| s.coming.is_some()).count() + squares.values().filter(|s| s.coming.is_some()).count();
    let mut orders: Vec<(f32, u16, Level)> = Vec::new();
    let mut skylines: Vec<(f32, Square)> = Vec::new();
    let c = (p / SQUARE).floor().as_ivec2();
    let n = (far / SQUARE).ceil() as i32 + 1;
    for s in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (c.x + i, c.y + j))) {
        let (Some(list), d) = (SQUARES.get(&s), away(s, p)) else { continue };
        if d < apart {
            for &i in list {
                let l = want(i);
                let have = sites.get(&i);
                if have.is_none_or(|h| h.level != Some(l) && h.coming.is_none()) {
                    orders.push((near(&REGION.sites[i as usize], p) * if l == Level::Full { 0.5 } else { 1.0 }, i, l));
                }
            }
        } else if d < far && !squares.get(&s).is_some_and(|q| q.things.is_some() || q.coming.is_some()) {
            skylines.push((d, s));
        }
    }

    // Take down what's behind you, but never before what replaces it is up.
    let clear = |commands: &mut Commands, colliders: &mut Colliders, looted: &mut Looted, things: &mut Vec<Entity>| {
        for e in things.drain(..) {
            if let Ok((s, b, l, t)) = boxes.get(e) {
                looted.0.insert(*s, note(b, l, t));
            }
            colliders.remove_entity(e);
            commands.entity(e).despawn();
        }
    };
    sites.retain(|i, s| {
        let (at, _) = REGION.sites[*i as usize].round();
        let sq = (at / SQUARE).floor().as_ivec2();
        let d = away((sq.x, sq.y), p);
        let gone = d > far || d > apart + 20.0 && squares.get(&(sq.x, sq.y)).is_some_and(|q| q.things.is_some());
        if gone {
            clear(&mut commands, &mut colliders, &mut looted, &mut s.things);
        }
        !gone
    });
    squares.retain(|s, q| {
        let d = away(*s, p);
        let gone = d > far + SQUARE || d < apart && SQUARES[s].iter().all(|i| sites.get(i).is_some_and(|s| s.level.is_some()));
        if gone && let Some(mut t) = q.things.take() {
            clear(&mut commands, &mut colliders, &mut looted, &mut t);
        }
        !gone
    });

    // Put up what's been worked out: as many as there's time for, more if you've only just arrived.
    let (began, budget) = (std::time::Instant::now(), std::time::Duration::from_micros(if hurry { 12_000 } else { 1_500 }));
    for (i, s) in sites.iter_mut() {
        if began.elapsed() > budget {
            break;
        }
        let Some((level, task)) = &mut s.coming else { continue };
        let Some(plans) = block_on(poll_once(task)) else { continue };
        clear(&mut commands, &mut colliders, &mut looted, &mut s.things);
        s.level = Some(*level);
        s.coming = None;
        let site = &REGION.sites[*i as usize];
        s.things = raise(plans, site.seed, &mut commands, &mut meshes, &mut colliders, &kit.0, &scans, &world, &terrain, &looted, (REGION.land_at(site.at), epoch));
    }
    for q in squares.values_mut() {
        if began.elapsed() > budget {
            break;
        }
        let Some(task) = &mut q.coming else { continue };
        let Some(parts) = block_on(poll_once(task)) else { continue };
        q.coming = None;
        let made = parts.into_values().map(|(mat, geo)| commands.spawn((Name::new("Skyline"), Mesh3d(meshes.add(geo.mesh())), MeshMaterial3d(mat), Transform::default())).id()).collect();
        q.things = Some(made);
    }

    // Send for the rest, nearest first.
    const HANDS: usize = 10;
    *resting = busy == 0 && orders.is_empty() && skylines.is_empty();
    orders.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, i, level) in orders {
        if busy >= HANDS {
            return;
        }
        busy += 1;
        let (kit, terrain) = (kit.0.clone(), terrain.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move { draw(&REGION.sites[i as usize], &kit, &terrain, level == Level::Shell, epoch) });
        sites.entry(i).or_default().coming = Some((level, task));
    }
    skylines.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, s) in skylines {
        if busy >= HANDS {
            return;
        }
        busy += 1;
        let (kit, terrain) = (kit.0.clone(), terrain.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move { skyline(&SQUARES[&s], &kit, &terrain) });
        squares.entry(s).or_default().coming = Some(task);
    }
}

fn skyline(list: &[u16], kit: &Arc<Kit>, t: &Terrain) -> HashMap<(AssetId<StandardMaterial>, bool), (Handle<StandardMaterial>, Geo)> {
    let mut all: HashMap<_, (Handle<StandardMaterial>, Geo)> = HashMap::default();
    for &i in list {
        let r = draw(&REGION.sites[i as usize], kit, t, true, 0).recipe;
        for (k, (mat, geo)) in r.parts {
            // (Stains and weeds don't show from there.)
            if k.1 {
                all.entry(k).or_insert_with(|| (mat, Geo::default())).1.join(&geo, r.centre);
            }
        }
    }
    all
}

#[allow(clippy::too_many_arguments)]
fn raise(plans: Plans, seed: u64, commands: &mut Commands, meshes: &mut Assets<Mesh>, colliders: &mut Colliders, kit: &Kit, scans: &Scans, world: &WorldAssets, terrain: &Terrain, looted: &Looted, (land, epoch): (usize, u32)) -> Vec<Entity> {
    let remembered = |id: Stocked, name: &str, w: u8, h: u8| {
        looted.0.get(&id).map(|r| (r.again(name, w, h), r.unlocked))
    };
    let mut all = plans.recipe.raise(commands, meshes, colliders, kit, Some(seed), &remembered);
    for (k, x) in plans.extras.into_iter().enumerate() {
        let mut luck = StdRng::seed_from_u64(seed ^ (k as u64 + 1) << 40 ^ (epoch as u64) << 48 ^ 0x5bd1_e995);
        match x {
            Extra::Car { id, at, yaw, nth } => {
                let up = terrain.normal(at.x, at.z);
                let holds = crate::scans::CARS.iter().find(|c| c.id == id).map_or(LootTable::Civilian, |c| c.loot.2);
                let (e, mut b) = scans.car(commands, colliders, id, at, yaw, up, land, &mut luck);
                let key = Stocked { site: seed, nth };
                if let Some((was, _)) = remembered(key, &b.name, b.grid.w, b.grid.h) {
                    b = was;
                }
                commands.entity(e).insert((b, key, crate::mason::Holds(holds)));
                all.push(e);
            }
            Extra::Stand { id, at, yaw, block, nth } => {
                let e = scans.stand(commands, colliders, id, at, yaw, block);
                if let Some(nth) = nth {
                    let key = Stocked { site: seed, nth };
                    let b = remembered(key, "Dumpster", 5, 3).map_or_else(|| LootBox::filled("Dumpster", 5, 3, crate::items::roll_loot_in(LootTable::Bin, Some(land), &mut luck)), |b| b.0);
                    commands.entity(e).insert((b, key, crate::mason::Holds(LootTable::Bin), crate::Interactable { kind: crate::Interact::Loot, label: "Search dumpster".into(), radius: 0.9 }));
                }
                all.push(e);
            }
            Extra::Tent { at, yaw } => all.push(crate::camp::spawn_tent(commands, world, meshes, terrain, at, yaw)),
            Extra::Fire { at } => all.push(crate::world::spawn_campfire(commands, world, at, true)),
            Extra::Drum { at } => {
                let e = commands.spawn((Name::new("Barrel fire"), Transform::from_translation(at + Vec3::Y * kit.props["barrel"].size.y), Visibility::default())).id();
                crate::fire::burn(commands, &world.fire, e, at + Vec3::Y * kit.props["barrel"].size.y, 0.6);
                all.push(e);
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each game has its own loot and each restocking brings something else, but it's the same
    /// however often you ask, and a game from before there was any luck in it keeps to the calendar.
    #[test]
    fn no_two_games_have_the_same_loot() {
        assert_eq!([0.5, RESTOCK + 0.5].map(|d| batch(0, d)), [0, 1]);
        let mut seen = std::collections::HashSet::new();
        for luck in 1..200 {
            for n in 0..5 {
                let lot = batch(luck, RESTOCK * n as f32 + 0.1);
                assert_eq!(lot, batch(luck, RESTOCK * n as f32 + 2.9));
                // (`draw` only has room for the last sixteen bits of it.)
                seen.insert(lot as u16);
            }
        }
        assert!(seen.len() > 950, "{} different lots out of 995", seen.len());
    }
    /// There are computers to open up in offices, and nothing in a building goes by the same number
    /// as something else in it.
    #[test]
    fn offices_have_computers() {
        let (kit, t) = (crate::street::tests::plain_kit(), Terrain::generate(crate::terrain::SEED));
        let (mut offices, mut some, mut all) = (0, 0, 0);
        for s in REGION.sites.iter().filter(|s| matches!(s.build, Build::Hall { .. } | Build::Block { .. } | Build::Palace | Build::Keep)) {
            let r = draw(s, &kit, &t, false, 0).recipe;
            let mut seen = std::collections::HashSet::new();
            assert!(r.numbers().all(|n| seen.insert(n)), "{:?} at {} has two of a number", s.build, s.at);
            let at: Vec<Vec3> = r.searchable().filter(|(l, _)| *l == "Computer").map(|(_, at)| at).collect();
            if r.searchable().any(|(l, _)| l == "Filing cabinet") {
                offices += 1;
                some += !at.is_empty() as usize;
            }
            if let Some(p) = at.first() {
                println!("{} computers in {:?}, one at {p:.1}", at.len(), s.build);
            }
            all += at.len();
        }
        let find = |of: &str, sites: &mut dyn Iterator<Item = &Site>| -> Vec<Vec3> {
            sites.filter_map(|s| draw(s, &kit, &t, false, 0).recipe.searchable().find(|(l, _)| *l == of).map(|(_, at)| at)).collect()
        };
        let racks = find("Server rack", &mut REGION.sites.iter().filter(|s| matches!(s.build, Build::Hall { .. })));
        let games = find("Gaming computer", &mut REGION.sites.iter().filter(|s| matches!(s.build, Build::House { .. })).take(400));
        println!("racks {racks:.1?}, gaming {} {:.0?}", games.len(), games.first());
        assert!(racks.len() > 2 && games.len() > 10, "{} buildings with servers, {} homes with somewhere to play", racks.len(), games.len());
        assert!(some * 10 > offices * 9 && all > 100, "{all} computers, in {some} of {offices} offices");
    }
}
