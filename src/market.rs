//! Market places, out on the main roads between the towns: a yard to park in, a row of stalls, and
//! somebody behind each who deals in one kind of thing. Nobody fights there. What each market's
//! short of changes every morning, and they pay well over the odds for it, so what's worth hauling
//! where is worth knowing. (What changes hands, and the screen it does it on, is trade.rs.)

use crate::{
    Interact, Interactable,
    items::Category,
    landmarks::{Finish, bar, bx, plain, tilted, turned},
    mason::Builder,
    player::Player,
    region::{Place, PlaceKind, REGION, SpotKind},
    terrain::Terrain,
    town::Spot,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};
use std::{f32::consts::PI, sync::LazyLock};

/// What a stall deals in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Line {
    Guns,
    Food,
    Medicine,
    Scrap,
    Curios,
}

pub const LINES: [Line; 5] = [Line::Scrap, Line::Food, Line::Guns, Line::Medicine, Line::Curios];

impl Line {
    pub fn deals_in(self, c: Category) -> bool {
        use Category::*;
        match self {
            Line::Guns => matches!(c, Weapon | Ammo | Magazine | Part),
            Line::Food => matches!(c, Food | Backpack | Resource),
            Line::Medicine => matches!(c, Medical | Helmet | Rig | Armour | Headset | Mask | Glasses),
            Line::Scrap => matches!(c, Resource | Tool | Electronics | Part),
            Line::Curios => matches!(c, Valuable | Key | Case | Electronics),
        }
    }

    pub fn was(self) -> &'static str {
        match self {
            Line::Guns => "guns and rounds",
            Line::Food => "provisions",
            Line::Medicine => "medicine and armour",
            Line::Scrap => "scrap and tools",
            Line::Curios => "keys and curios",
        }
    }
}

/// Where the stalls stand in a market's own frame: the middles of their fronts, a row of five.
pub fn stall_at(i: usize) -> Vec2 {
    Vec2::new((i as f32 - 2.0) * 7.4, -1.5 + (i as f32 - 2.0).abs() * -0.45)
}

/// Half a market's size.
pub const HALF: Vec2 = Vec2::new(31.0, 27.0);

/// Somebody behind a stall.
pub struct Holder {
    pub name: String,
    pub line: Line,
    /// Which market, by its place in `markets()`.
    pub market: usize,
    pub face: &'static str,
    at: Vec2,
    yaw: f32,
}

pub fn markets() -> &'static [&'static Place] {
    static ALL: LazyLock<Vec<&'static Place>> = LazyLock::new(|| REGION.places.iter().filter(|p| p.kind == PlaceKind::Spot(SpotKind::Market)).collect());
    &ALL
}

/// Everybody with a stall, market by market.
pub fn holders() -> &'static [Holder] {
    static ALL: LazyLock<Vec<Holder>> = LazyLock::new(|| {
        const FIRST: [&str; 31] = ["Alma", "Bert", "Cass", "Dov", "Edie", "Ferris", "Greta", "Hob", "Ida", "Jory", "Kit", "Lena", "Milo", "Nell", "Oskar", "Pru", "Ralph", "Saskia", "Ted", "Una", "Vic", "Wilf", "Yanna", "Zeke", "Agnes", "Bram", "Connie", "Dunstan", "Effie", "Gus", "Hattie"];
        const LAST: [&str; 29] = ["Arkwright", "Bellows", "Catchpole", "Dray", "Eckersley", "Fairweather", "Garside", "Hurst", "Inkpen", "Jessop", "Kettle", "Loveday", "Marsh", "Nutter", "Orchard", "Pedlar", "Quayle", "Rudge", "Salter", "Tapper", "Underhill", "Varga", "Whitlock", "Yarrow", "Birdsall", "Cope", "Dunnock", "Flint", "Gathercole"];
        const FACES: [&str; 6] = ["folk_porter", "folk_townswoman", "folk_drover", "folk_nurse", "folk_wood", "folk_runner"];
        markets()
            .iter()
            .enumerate()
            .flat_map(|(m, p)| {
                LINES.into_iter().enumerate().map(move |(i, line)| {
                    let n = m * LINES.len() + i;
                    let l = stall_at(i);
                    let face = match line {
                        Line::Medicine => "folk_nurse",
                        Line::Food => ["folk_townswoman", "folk_drover"][m % 2],
                        _ => FACES[(n * 5 + m) % FACES.len()],
                    };
                    // Behind the counter, looking over it.
                    Holder { name: format!("{} {}", FIRST[n * 7 % 31], LAST[(n * 11 + n / 29) % 29]), line, market: m, face, at: p.frame.out(l + Vec2::new(0.35, 1.25)), yaw: p.frame.yaw() }
                })
            })
            .collect()
    });
    &ALL
}

/// What a market's crying out for today, and how much more they pay for it.
pub fn wanted(market: usize, day: u32) -> [(Category, f32); 2] {
    let all = moods(market, day);
    [(all[0], 0.6), (all[1], 0.3)]
}

/// And what it has too much of: that's cheap.
pub fn plenty(market: usize, day: u32) -> Category {
    moods(market, day)[2]
}

fn moods(market: usize, day: u32) -> [Category; 10] {
    use Category::*;
    let mut rng = StdRng::seed_from_u64(0x3a7e_0000 ^ (day as u64) << 8 ^ market as u64);
    let mut all = [Weapon, Food, Medical, Tool, Electronics, Valuable, Ammo, Resource, Part, Rig];
    all.shuffle(&mut rng);
    all
}

/// How much of what it's worth goes on top for this, today.
pub fn premium(market: usize, day: u32, c: Category) -> f32 {
    wanted(market, day).into_iter().find(|w| w.0 == c).map_or(0.0, |w| w.1)
}

pub fn called(c: Category) -> &'static str {
    use Category::*;
    match c {
        Weapon => "guns",
        Ammo => "rounds",
        Magazine => "magazines",
        Part => "gun parts",
        Medical => "medicine",
        Food => "food",
        Helmet => "helmets",
        Rig => "vests",
        Armour => "body armour",
        Headset => "headsets",
        Mask => "masks and scarves",
        Glasses => "eyewear",
        Backpack => "packs",
        Tool => "tools",
        Electronics => "electronics",
        Resource => "materials",
        Key => "keys",
        Case => "cases",
        Valuable => "valuables",
    }
}

/// Is this inside a market's fence, or near enough to it?
pub fn holds(p: Vec2, room: f32) -> bool {
    markets().iter().any(|m| m.holds(p, room))
}

// --- the look of it -----------------------------------------------------------------------------

/// How deep a stall is, and how wide.
const DEEP: f32 = 3.4;
const WIDE: f32 = 4.2;

/// A sheet of cloth: `at` gives where each point of it hangs, from nought to one along and across.
pub(crate) fn cloth(along: usize, across: usize, repeat: Vec2, both: bool, at: impl Fn(f32, f32) -> Vec3) -> Mesh {
    let (mut pos, mut nrm, mut tan, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=across {
        for i in 0..=along {
            let (u, v) = (i as f32 / along as f32, j as f32 / across as f32);
            let (du, dv) = (at((u + 0.01).min(1.0), v) - at((u - 0.01).max(0.0), v), at(u, (v + 0.01).min(1.0)) - at(u, (v - 0.01).max(0.0)));
            let n = du.cross(dv).normalize_or(Vec3::Y);
            pos.push(at(u, v).to_array());
            nrm.push((if n.y < 0.0 { -n } else { n }).to_array());
            tan.push(du.normalize_or(Vec3::X).extend(1.0).to_array());
            uv.push([u * repeat.x, v * repeat.y]);
        }
    }
    let row = along as u32 + 1;
    for j in 0..across as u32 {
        for i in 0..along as u32 {
            let q = j * row + i;
            // Wound to face up, like the normals. (Canvas is seen from both sides anyway.)
            idx.extend([q, q + row, q + 1, q + 1, q + row, q + row + 1]);
            if both {
                idx.extend([q, q + 1, q + row, q + 1, q + row + 1, q + row]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

fn put(b: &mut Builder, o: &Spot, mesh: &Mesh, at: [f32; 3], turn: Quat, mat: &Finish) {
    b.piece(mesh, Transform::from_translation(o.at(at[0], at[1], at[2])).with_rotation(o.rot * turn), mat.0.clone(), true);
}

/// Canvas over poles: slack between the rafters, bellied by old rain, with a scalloped edge along
/// the front.
fn canopy(b: &mut Builder, o: &Spot, canvas: &Finish, stripe: f32) {
    let (half, front, ridge, back) = (WIDE * 0.5 + 0.42, Vec2::new(-1.15, 2.42), Vec2::new(0.9, 3.12), Vec2::new(DEEP + 0.3, 2.56));
    let slack = |u: f32| ((u * 3.0).fract() * PI).sin();
    for (a, c) in [(front, ridge), (ridge, back)] {
        let m = cloth(24, 6, Vec2::new(half * 2.0 / stripe, 1.0), false, |u, v| {
            let p = a.lerp(c, v);
            Vec3::new((u - 0.5) * 2.0 * half, p.y - slack(u) * (v * PI).sin() * 0.075 - slack(u) * 0.018, p.x)
        });
        put(b, o, &m, [0.0; 3], Quat::IDENTITY, canvas);
    }
    let edge = cloth(96, 2, Vec2::new(half * 2.0 / stripe, 0.3), false, |u, v| {
        let scallop = 0.17 + 0.075 * ((u * half * 2.0 / 0.3).fract() * PI).sin();
        Vec3::new((u - 0.5) * 2.0 * half, front.y - slack(u) * 0.018 - v * scallop, front.x - 0.012 - v * 0.025 * (u * 31.0).sin())
    });
    put(b, o, &edge, [0.0; 3], Quat::IDENTITY, canvas);
    // What holds it up.
    let wood = pole(b);
    for x in [-1.0f32, -1.0 / 3.0, 1.0 / 3.0, 1.0] {
        let x = x * (half - 0.03);
        for (a, c) in [(front, ridge), (ridge, back)] {
            bar(b, o, Vec3::new(x, a.y - 0.05, a.x), Vec3::new(x, c.y - 0.05, c.x), 0.045, &wood);
        }
    }
    for p in [front, ridge, back] {
        bar(b, o, Vec3::new(-half, p.y - 0.06, p.x), Vec3::new(half, p.y - 0.06, p.x), 0.05, &wood);
    }
}

fn pole(b: &Builder) -> Finish {
    (b.kit.boards.clone(), 1.7)
}

/// Four posts with a brace at each front corner.
fn posts(b: &mut Builder, o: &Spot, front: f32, back: f32, thick: f32, mat: &Finish) {
    for sx in [-1.0f32, 1.0] {
        let x = sx * WIDE * 0.5;
        bx(b, o, [x, front * 0.5, 0.05], [thick, front, thick], mat, true);
        bx(b, o, [x, back * 0.5, DEEP], [thick, back, thick], mat, true);
        bar(b, o, Vec3::new(x, front - 0.75, 0.05), Vec3::new(x - sx * 0.6, front - 0.1, 0.05), 0.065, mat);
        bar(b, o, Vec3::new(x, front - 0.85, 0.0), Vec3::new(x, front - 0.42, -1.05), 0.055, mat);
    }
}

/// A round of anything turned, no bigger than you'd hold in your hand or carry under an arm.
fn turn(b: &mut Builder, o: &Spot, at: [f32; 3], outline: &[(f32, f32)], sides: usize, mat: usize) {
    let m = plain(&b.kit.wares[mat]);
    turned(b, o, at, outline, sides, &m, None);
}

const RED: usize = 0;
const ORANGE: usize = 1;
const GREEN: usize = 2;
const EARTH: usize = 3;
const PALE: usize = 4;
const SACKING: usize = 5;
const BROWN_GLASS: usize = 6;
const BULB: usize = 7;
const BRASS: usize = 8;
const LEATHER: usize = 9;
const SLATE: usize = 10;

/// An open tray of something grown, tipped towards whoever's buying.
fn tray(b: &mut Builder, o: &Spot, at: Vec3, size: Vec2, tip: f32, what: usize, rng: &mut StdRng) {
    let (wood, rot) = (pole(b), Quat::from_rotation_x(-tip));
    let of = |p: Vec3| at + rot * p;
    let side = |b: &mut Builder, c: Vec3, s: [f32; 3]| tilted(b, o, of(c).to_array(), rot, s, &wood);
    side(b, Vec3::new(0.0, 0.01, 0.0), [size.x, 0.02, size.y]);
    for e in [-1.0f32, 1.0] {
        side(b, Vec3::new(0.0, 0.055, e * size.y * 0.5), [size.x, 0.11, 0.016]);
        side(b, Vec3::new(e * size.x * 0.5, 0.055, 0.0), [0.016, 0.11, size.y]);
    }
    let r = match what {
        RED => 0.036,
        ORANGE => 0.03,
        GREEN => 0.075,
        PALE => 0.033,
        _ => 0.038,
    };
    // Something round, a bit off round, piled two deep.
    let ball = crate::landmarks::lathe(&[(0.0, -0.9 * r), (0.62 * r, -0.72 * r), (r, -0.1 * r), (0.86 * r, 0.52 * r), (0.4 * r, 0.86 * r), (0.0, 0.8 * r)], 9, 1.0);
    let long = crate::landmarks::lathe(&[(0.0, -0.075), (0.012, -0.05), (0.024, 0.05), (0.016, 0.068), (0.0, 0.07)], 7, 1.0);
    let step = r * 1.9;
    let (nx, nz) = (((size.x - 0.03) / step) as i32, ((size.y - 0.03) / step) as i32);
    for deep in 0..2 {
        for i in 0..nx - deep {
            for j in 0..nz - deep {
                if deep == 1 && rng.random_bool(0.35) {
                    continue;
                }
                let k = 0.5 * deep as f32;
                let p = Vec3::new((i as f32 + 0.5 + k - nx as f32 * 0.5) * step, 0.03 + r + deep as f32 * r * 1.35, (j as f32 + 0.5 + k - nz as f32 * 0.5) * step) + Vec3::new(rng.random_range(-0.1..0.1), 0.0, rng.random_range(-0.1..0.1)) * r;
                let spin = Quat::from_euler(EulerRot::XYZ, rng.random_range(-0.7..0.7), rng.random_range(0.0..6.0), rng.random_range(-0.7..0.7));
                let (m, spin) = if what == ORANGE { (&long, Quat::from_rotation_y(rng.random_range(-0.3..0.3)) * Quat::from_rotation_x(PI * 0.5)) } else { (&ball, spin) };
                let s = rng.random_range(0.86..1.1f32);
                let mat = b.kit.wares[what].clone();
                b.piece(m, Transform::from_translation(o.at(of(p).x, of(p).y, of(p).z)).with_rotation(o.rot * rot * spin).with_scale(Vec3::splat(s)), mat, true);
            }
        }
    }
}

/// A sack, slumped and tied, or open with something in the top of it.
pub(crate) fn sack(b: &mut Builder, o: &Spot, at: [f32; 3], big: f32, full: Option<usize>) {
    let s = |v: &[(f32, f32)]| v.iter().map(|p| (p.0 * big, p.1 * big)).collect::<Vec<_>>();
    if let Some(of) = full {
        turn(b, o, at, &s(&[(0.0, 0.0), (0.2, 0.0), (0.25, 0.1), (0.24, 0.3), (0.21, 0.42), (0.235, 0.46), (0.215, 0.475), (0.19, 0.43), (0.19, 0.4)]), 16, SACKING);
        turn(b, o, at, &s(&[(0.2, 0.39), (0.12, 0.45), (0.0, 0.47)]), 14, of);
    } else {
        turn(b, o, at, &s(&[(0.0, 0.0), (0.19, 0.0), (0.25, 0.1), (0.24, 0.32), (0.16, 0.5), (0.05, 0.57), (0.045, 0.6), (0.11, 0.68), (0.0, 0.66)]), 16, SACKING);
    }
}

fn bottle(b: &mut Builder, o: &Spot, at: [f32; 3], h: f32, mat: usize) {
    turn(b, o, at, &[(0.0, 0.0), (0.16 * h, 0.0), (0.17 * h, 0.05 * h), (0.17 * h, 0.58 * h), (0.06 * h, 0.76 * h), (0.055 * h, 0.95 * h), (0.075 * h, 0.95 * h), (0.075 * h, h), (0.0, h)], 12, mat);
}

/// A bulb under an enamel shade, on a flex.
fn lamp(b: &mut Builder, o: &Spot, at: [f32; 3], drop: f32) {
    b.wire(o.at(at[0], at[1], at[2]), o.at(at[0], at[1] - drop, at[2]), 0.0);
    let y = at[1] - drop;
    turn(b, o, [at[0], y - 0.13, at[2]], &[(0.17, 0.0), (0.165, 0.012), (0.06, 0.09), (0.035, 0.14), (0.0, 0.15)], 18, SLATE);
    turn(b, o, [at[0], y - 0.17, at[2]], &[(0.0, 0.0), (0.03, 0.012), (0.036, 0.04), (0.018, 0.08), (0.0, 0.08)], 12, BULB);
}

/// A stool: a dished round seat on three splayed legs, with a ring to put your feet on.
pub(crate) fn stool(b: &mut Builder, o: &Spot, at: Vec3, rng: &mut StdRng) {
    let wood = pole(b);
    let spin = rng.random_range(0.0..6.0f32);
    turned(b, o, [at.x, at.y + 0.43, at.z], &[(0.0, 0.0), (0.15, 0.0), (0.172, 0.014), (0.172, 0.036), (0.155, 0.048), (0.1, 0.04), (0.0, 0.036)], 22, &wood, None);
    let foot = |k: usize, up: f32| {
        let a = spin + k as f32 * PI * 2.0 / 3.0;
        let r = 0.2 - 0.09 * up;
        at + Vec3::new(a.sin() * r, up * 0.44, a.cos() * r)
    };
    for k in 0..3 {
        bar(b, o, foot(k, 0.0), foot(k, 1.0), 0.034, &wood);
        bar(b, o, foot(k, 0.32), foot(k + 1, 0.32), 0.022, &wood);
    }
    b.pillar(o.at(at.x, at.y, at.z), 0.17, 0.47);
}

/// Somewhere to sit with a mug: a round table made from a cable drum, and stools about it.
fn table(b: &mut Builder, o: &Spot, at: Vec3, rng: &mut StdRng) {
    let wood = pole(b);
    turned(b, o, at.to_array(), &[(0.0, 0.0), (0.36, 0.0), (0.38, 0.02), (0.38, 0.05), (0.36, 0.065), (0.17, 0.065), (0.16, 0.66), (0.44, 0.66), (0.46, 0.68), (0.46, 0.715), (0.44, 0.73), (0.0, 0.73)], 24, &wood, Some((0.4, 0.73)));
    for k in 0..3 {
        let a = k as f32 * 2.1 + rng.random_range(-0.2..0.2f32);
        stool(b, o, at + Vec3::new(a.sin(), 0.0, a.cos()) * rng.random_range(0.72..0.86f32), rng);
        let (x, z) = (at.x + (a + 0.3).sin() * 0.27, at.z + (a + 0.3).cos() * 0.27);
        turn(b, o, [x, at.y + 0.73, z], &[(0.0, 0.0), (0.038, 0.0), (0.04, 0.09), (0.036, 0.09), (0.034, 0.01), (0.0, 0.01)], 14, [PALE, SLATE, GREEN][k]);
    }
    bottle(b, o, [at.x + 0.03, at.y + 0.73, at.z - 0.04], 0.27, BROWN_GLASS);
}

/// A slate with today's prices on it, propped on an easel.
pub(crate) fn slate(b: &mut Builder, o: &Spot, at: Vec3, turned_by: f32) {
    let (wood, dark, chalk) = (pole(b), plain(&b.kit.wares[SLATE]), plain(&b.kit.chalk));
    let r = Quat::from_rotation_y(turned_by) * Quat::from_rotation_x(0.2);
    let of = |x: f32, y: f32, z: f32| (at + r * Vec3::new(x, y, z)).to_array();
    tilted(b, o, of(0.0, 0.62, 0.0), r, [0.56, 0.78, 0.02], &dark);
    for e in [-1.0f32, 1.0] {
        tilted(b, o, of(e * 0.29, 0.55, 0.0), r, [0.04, 1.1, 0.035], &wood);
        tilted(b, o, of(0.0, 0.62 + e * 0.4, 0.0), r, [0.6, 0.04, 0.035], &wood);
    }
    // Lines of writing, each ending in a price.
    for (i, long) in [0.34f32, 0.26, 0.3, 0.2, 0.28].into_iter().enumerate() {
        let y = 0.88 - i as f32 * 0.125;
        tilted(b, o, of(0.23 - long * 0.5, y, -0.0115), r, [long, 0.022, 0.002], &chalk);
        tilted(b, o, of(-0.2, y, -0.0115), r, [0.07, 0.03, 0.002], &chalk);
    }
}

/// The row's own ground, and what the stalls share: lights strung over the way, tables to sit at,
/// and somewhere to leave a cart. The one in the middle brings it.
fn way(b: &mut Builder, o: &Spot, rng: &mut StdRng) {
    let (yard, wood) = (b.kit.yard.clone(), pole(b));
    b.slab(o.at(0.0, -0.09, -1.9), Vec3::new(46.0, 0.22, 11.2), o.yaw, yard.0, yard.1, false);
    if b.shell {
        return;
    }
    let mid = stall_at(2);
    let corner = |i: usize, e: f32| {
        let l = stall_at(i) - mid;
        Vec3::new(l.x + e * (WIDE * 0.5 + 0.3), 2.5, l.y - 1.1)
    };
    let poles: Vec<Vec3> = (0..6).map(|i| Vec3::new((i as f32 - 2.5) * 7.4, 3.7, -5.6 - (i as f32 - 2.5).abs() * 0.32)).collect();
    for p in &poles {
        turned(b, o, [p.x, 0.0, p.z], &[(0.07, 0.0), (0.06, 3.8), (0.0, 3.84)], 10, &wood, Some((0.08, 3.8)));
        turned(b, o, [p.x, 0.0, p.z], &[(0.26, 0.0), (0.24, 0.26), (0.0, 0.27)], 14, &plain(&b.kit.stone[0].0.clone()), None);
    }
    let string = |b: &mut Builder, from: Vec3, to: Vec3, sag: f32| {
        b.wire(o.at(from.x, from.y, from.z), o.at(to.x, to.y, to.z), sag);
        let n = (from.distance(to) / 0.8) as usize;
        for k in 1..n {
            let t = k as f32 / n as f32;
            let p = from.lerp(to, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t));
            turn(b, o, [p.x, p.y - 0.1, p.z], &[(0.0, 0.0), (0.026, 0.012), (0.03, 0.036), (0.015, 0.066), (0.015, 0.1), (0.0, 0.1)], 8, BULB);
        }
    };
    for i in 0..5 {
        string(b, corner(i, -1.0), poles[i], 0.28);
        string(b, corner(i, 1.0), poles[i + 1], 0.28);
        string(b, poles[i], poles[i + 1], 0.42);
    }
    for (x, z) in [(-7.4, -4.4), (3.9, -4.1), (11.2, -4.6)] {
        table(b, o, Vec3::new(x, 0.02, z), rng);
    }
    // A handcart, down on its handles.
    let c = Vec3::new(-13.4, 0.02, -5.0);
    let r = Quat::from_rotation_y(0.5) * Quat::from_rotation_x(0.16);
    let of = |x: f32, y: f32, z: f32| (c + r * Vec3::new(x, y, z)).to_array();
    tilted(b, o, of(0.0, 0.62, 0.0), r, [0.95, 0.04, 1.5], &wood);
    for e in [-1.0f32, 1.0] {
        tilted(b, o, of(e * 0.48, 0.76, 0.0), r, [0.03, 0.26, 1.5], &wood);
        tilted(b, o, of(e * 0.36, 0.6, -1.15), r, [0.05, 0.05, 1.3], &wood);
        let wheel = crate::landmarks::lathe(&[(0.3, -0.025), (0.36, -0.025), (0.36, 0.025), (0.3, 0.025), (0.3, -0.025)], 24, 1.0);
        put(b, o, &wheel, of(e * 0.56, 0.36, 0.25), r * Quat::from_rotation_z(PI * 0.5), &wood);
        for q in 0..4 {
            tilted(b, o, of(e * 0.56, 0.36, 0.25), r * Quat::from_rotation_x(q as f32 * PI * 0.25), [0.03, 0.64, 0.03], &wood);
        }
    }
    let at = of(0.0, 0.66, 0.1);
    sack(b, o, [at[0] - 0.1, at[1], at[2] + 0.2], 0.85, None);
    sack(b, o, [at[0] + 0.12, at[1], at[2] - 0.25], 0.8, None);
    b.solid(o.at(c.x, 0.55, c.z), Vec3::new(0.55, 0.45, 0.8), o.yaw + 0.5);
}

/// One stall: a counter with goods on it, shelves behind and a roof over, with what it sells
/// painted on a board along the front. No two trades build theirs the same way.
pub fn stall(b: &mut Builder, o: &Spot, line: Line, rng: &mut StdRng) {
    let k = b.kit;
    if line == Line::Guns {
        way(b, o, rng);
    }
    let wood = pole(b);
    let (w, d) = (WIDE, DEEP);
    let clad: Finish = match line {
        Line::Medicine => k.renders[0].clone(),
        Line::Scrap => k.sheets[2 % k.sheets.len()].clone(),
        Line::Guns => k.cladding[2 % k.cladding.len()].clone(),
        Line::Curios => k.cladding[1 % k.cladding.len()].clone(),
        Line::Food => wood.clone(),
    };
    // The deck it stands on, and what holds the roof up.
    bx(b, o, [0.0, 0.0, d * 0.5], [w + 0.3, 0.16, d + 0.2], &wood, true);
    match line {
        Line::Food | Line::Curios | Line::Medicine => {
            posts(b, o, 2.86, 2.55, 0.1, &wood);
            let n = match line {
                Line::Food => 1,
                Line::Medicine => 4,
                _ => 3,
            };
            canopy(b, o, &(k.awnings[n % k.awnings.len()].clone(), 1.0), if line == Line::Curios { 0.44 } else { 0.6 });
        }
        Line::Guns => {
            // A strong one, with a boarded roof and a shutter to pull down at night.
            posts(b, o, 2.72, 2.4, 0.16, &wood);
            let roof = k.roofs[0].clone();
            let (a, c) = (Vec2::new(-1.1, 2.68), Vec2::new(d + 0.35, 2.42));
            tilted(b, o, [0.0, (a.y + c.y) * 0.5 + 0.09, (a.x + c.x) * 0.5], Quat::from_rotation_x((a.y - c.y).atan2(c.x - a.x)), [w + 0.8, 0.09, a.distance(c)], &roof);
            for q in 0..6 {
                let x = (q as f32 / 5.0 - 0.5) * (w + 0.4);
                bar(b, o, Vec3::new(x, a.y, a.x), Vec3::new(x, c.y, c.x), 0.07, &wood);
            }
            let roll = k.rollers[0].clone();
            let m = crate::landmarks::lathe(&[(0.0, 0.0), (0.11, 0.0), (0.11, w - 0.2), (0.0, w - 0.2)], 14, 0.5);
            put(b, o, &m, [w * 0.5 - 0.1, 2.36, 0.12], Quat::from_rotation_z(PI * 0.5), &roll);
            bx(b, o, [0.0, 2.2, 0.12], [w - 0.24, 0.16, 0.03], &roll, false);
        }
        Line::Scrap => {
            // Whatever was lying about: pipe, and sheet that doesn't quite meet.
            let pipe = plain(&k.pipe);
            for sx in [-1.0f32, 1.0] {
                for (z, h) in [(0.05, 2.62f32), (d, 2.2)] {
                    turned(b, o, [sx * w * 0.5, 0.0, z], &[(0.045, 0.0), (0.045, h), (0.0, h)], 10, &pipe, Some((0.05, h)));
                }
                bar(b, o, Vec3::new(sx * w * 0.5, 2.62, -1.0), Vec3::new(sx * w * 0.5, 2.2, d + 0.2), 0.05, &pipe);
            }
            for (i, (y, lean)) in [(0.0f32, 0.0f32), (0.03, 0.02), (0.01, -0.03), (0.05, 0.015), (0.02, 0.0)].into_iter().enumerate() {
                let tin = k.sheets[[0, 2, 0, 1, 2][i] % k.sheets.len()].clone();
                tilted(b, o, [(i as f32 - 2.0) * 1.0, 2.46 + y, 1.1], Quat::from_rotation_y(lean) * Quat::from_rotation_x(0.098), [1.08, 0.022, d + 1.5 - 0.2 * (i % 2) as f32], &tin);
            }
        }
    }
    // Its sides, half way up, and a back to it on the ones worth robbing.
    for sx in [-1.0f32, 1.0] {
        match line {
            Line::Guns | Line::Medicine => bx(b, o, [sx * w * 0.5, 1.2, d * 0.5 + 0.55], [0.05, 2.2, d - 1.2], &clad, false),
            Line::Scrap => bx(b, o, [sx * w * 0.5, 0.75, d * 0.5 + 0.5], [0.03, 1.3, d - 1.1], &clad, false),
            _ => {
                for q in 0..5 {
                    bx(b, o, [sx * w * 0.5, 0.26 + q as f32 * 0.24, d * 0.5 + 0.5], [0.03, 0.22, d - 1.1], &wood, false);
                }
            }
        }
        b.solid(o.at(sx * w * 0.5, 0.7, d * 0.5 + 0.5), Vec3::new(0.05, 0.65, d * 0.5 - 0.55), o.yaw);
    }
    if matches!(line, Line::Guns | Line::Medicine) {
        bx(b, o, [-0.55, 1.2, d + 0.02], [w - 1.2, 2.2, 0.05], &clad, true);
    }
    // The counter: a top with an overhang, and a panelled front.
    let top = if line == Line::Medicine { plain(&k.trim) } else { wood.clone() };
    if line == Line::Scrap {
        for x in [-1.55f32, 0.0, 1.55] {
            b.decor("barrel", o.at(x, 0.08, 0.47), o.rot * Quat::from_rotation_y(x * 2.0), 0.96);
        }
        bx(b, o, [0.0, 0.62, 0.14], [w - 0.2, 0.62, 0.02], &clad, false);
    } else {
        bx(b, o, [0.0, 0.54, 0.2], [w - 0.15, 0.9, 0.03], &clad, false);
        for x in 0..6 {
            bx(b, o, [(x as f32 / 5.0 - 0.5) * (w - 0.2), 0.54, 0.178], [0.075, 0.9, 0.03], &top, false);
        }
        for y in [0.13, 0.94] {
            bx(b, o, [0.0, y, 0.174], [w - 0.1, 0.08, 0.034], &top, false);
        }
    }
    bx(b, o, [0.0, 1.0, 0.45], [w - 0.02, 0.06, 0.82], &top, false);
    b.solid(o.at(0.0, 0.52, 0.45), Vec3::new(w * 0.5 - 0.03, 0.52, 0.39), o.yaw);
    let name = match line {
        Line::Guns => "stall_guns",
        Line::Food => "stall_food",
        Line::Medicine => "stall_medicine",
        Line::Scrap => "stall_scrap",
        Line::Curios => "stall_curios",
    };
    if let (Some(sign), false) = (k.signs.get(name), b.shell) {
        // Up on the front edge of the roof, leaning out a little.
        let y = if matches!(line, Line::Guns | Line::Scrap) { 2.86 } else { 2.72 };
        let lean = Quat::from_rotation_x(0.1);
        tilted(b, o, [0.0, y, -1.13], lean, [4.0, 0.44, 0.045], &wood);
        let board = Transform::from_translation(o.at(0.0, y - 0.003, -1.159)).with_rotation(o.rot * lean * Quat::from_rotation_y(PI));
        b.piece(&Rectangle::new(3.88, 0.36).mesh().build().with_generated_tangents().expect("a plane has UVs"), board, sign.clone(), false);
        for x in [-1.5f32, 1.5] {
            bar(b, o, Vec3::new(x, y - 0.42, -1.05), Vec3::new(x, y + 0.2, -1.09), 0.045, &wood);
        }
    }
    if b.shell {
        return;
    }
    goods(b, o, line, rng);
}

/// What's on it, behind it and hung up over it. The middle of the counter's kept clear to deal
/// across.
fn goods(b: &mut Builder, o: &Spot, line: Line, rng: &mut StdRng) {
    let k = b.kit;
    let (w, d) = (WIDE, DEEP);
    let (wood, steel) = (pole(b), plain(&k.steel[3 % k.steel.len()]));
    let on = |b: &mut Builder, name: &'static str, x: f32, y: f32, z: f32, turn: f32| b.decor(name, o.at(x, y, z), o.rot * Quat::from_rotation_y(turn), 1.0);
    let behind: &[&'static str] = match line {
        Line::Guns => &["box", "toolbox", "crate", "jerrycan"],
        Line::Food => &["milk", "tomatoes", "beans", "sardines", "crate"],
        Line::Medicine => &["medbox", "box", "medbox"],
        Line::Scrap => &["toolbox", "jerrycan", "gas", "box", "rusty_can"],
        Line::Curios => &["suitcase", "box", "till"],
    };
    // (The gun trader has a wall of guns there instead: see `come_and_go`.)
    for side in if line == Line::Guns { &[1.0f32][..] } else { &[-1.0, 1.0] } {
        let at = o.at(side * 1.02, 0.08, d - 0.3);
        b.place("shelves", at, o.yaw + PI, None, rng);
        crate::street::stock(b, at, o.yaw + PI, behind, 0.95, rng);
    }
    const TOP: f32 = 1.032;
    let under = if matches!(line, Line::Guns | Line::Scrap) { 2.4 } else { 2.56 };
    for x in [-1.05f32, 1.05] {
        lamp(b, o, [x, under, -0.1], 0.3);
    }
    match line {
        Line::Food => {
            // Trays stepped up either side of the scales, and more along the ground in front.
            for (i, what) in [RED, GREEN, EARTH, ORANGE].into_iter().enumerate() {
                let x = [-1.72, -1.12, 1.12, 1.72][i];
                tray(b, o, Vec3::new(x, TOP + 0.05, 0.3), Vec2::new(0.55, 0.42), 0.28, what, rng);
            }
            for (x, what) in [(-1.62f32, ORANGE), (-0.98, PALE), (0.98, RED), (1.62, GREEN)] {
                bx(b, o, [x, 0.2, -0.28], [0.58, 0.4, 0.5], &wood, false);
                tray(b, o, Vec3::new(x, 0.43, -0.28), Vec2::new(0.6, 0.5), 0.35, what, rng);
            }
            b.solid(o.at(0.0, 0.3, -0.25), Vec3::new(1.95, 0.3, 0.28), o.yaw);
            turn(b, o, [0.42, TOP, 0.42], &[(0.0, 0.0), (0.11, 0.0), (0.1, 0.04), (0.03, 0.07), (0.03, 0.16), (0.14, 0.17), (0.16, 0.2), (0.15, 0.2), (0.12, 0.18), (0.0, 0.18)], 18, BRASS);
            for (i, x) in [-0.62f32, 0.62, -1.9].into_iter().enumerate() {
                // Strings of onions and garlic off the front rail.
                b.wire(o.at(x, 2.44, -0.95), o.at(x, 1.72, -0.95), 0.0);
                for q in 0..7 {
                    let r = 0.032 + 0.004 * (q % 3) as f32;
                    turn(b, o, [x + 0.028 * (q as f32 * 2.4).sin(), 1.72 + q as f32 * 0.075, -0.95 + 0.028 * (q as f32 * 2.4).cos()], &[(0.0, 0.0), (r, r * 0.6), (r, r * 1.2), (0.008, r * 2.2), (0.0, r * 2.6)], 9, [EARTH, PALE, ORANGE][i]);
                }
            }
            sack(b, o, [-w * 0.5 - 0.42, 0.02, 0.35], 1.0, Some(EARTH));
            sack(b, o, [-w * 0.5 - 0.45, 0.02, 0.95], 1.0, None);
            sack(b, o, [w * 0.5 + 0.42, 0.02, 0.3], 0.92, Some(PALE));
            for r in 0..2 {
                on(b, "milk", 0.62 + r as f32 * 0.12, TOP, 0.62, 0.1);
            }
        }
        Line::Medicine => {
            for q in 0..9 {
                let x = -1.95 + q as f32 * 0.115;
                bottle(b, o, [x, TOP, 0.32 + 0.05 * (q % 2) as f32], 0.17 + 0.045 * ((q * 7) % 4) as f32, [BROWN_GLASS, PALE, GREEN][q % 3]);
            }
            on(b, "medbox", -1.5, TOP, 0.62, 0.15);
            on(b, "medbox", 1.55, TOP, 0.45, -0.2);
            on(b, "medbox", 0.98, TOP, 0.5, 0.1);
            // Rolled bandage in a pyramid, and a pestle and mortar.
            for (r, n) in [(0, 4), (1, 3), (2, 2)] {
                for q in 0..n {
                    let m = crate::landmarks::lathe(&[(0.0, 0.0), (0.038, 0.0), (0.038, 0.1), (0.0, 0.1)], 14, 1.0);
                    put(b, o, &m, [0.62 + (q as f32 + r as f32 * 0.5) * 0.077 - 0.12, TOP + 0.038 + r as f32 * 0.067, 0.24], Quat::from_rotation_x(PI * 0.5), &plain(&k.wares[PALE]));
                }
            }
            turn(b, o, [-0.72, TOP, 0.5], &[(0.0, 0.0), (0.05, 0.0), (0.045, 0.02), (0.08, 0.09), (0.085, 0.13), (0.07, 0.13), (0.05, 0.04), (0.0, 0.03)], 16, PALE);
            // A cross over the corner, a vest on a stand, and a bench to be seen on.
            let green = plain(&k.wares[GREEN]);
            bx(b, o, [-w * 0.5 - 0.02, 2.25, -0.5], [0.03, 0.62, 0.62], &plain(&k.trim), false);
            for (a, c) in [(0.44, 0.15), (0.15, 0.44)] {
                bx(b, o, [-w * 0.5 - 0.02, 2.25, -0.5], [0.045, a, c], &green, false);
            }
            bx(b, o, [w * 0.5 + 0.75, 0.42, 1.4], [0.62, 0.07, 1.9], &plain(&k.wares[LEATHER]), false);
            for (x, z) in [(-0.24f32, -0.8f32), (0.24, -0.8), (-0.24, 0.8), (0.24, 0.8)] {
                bx(b, o, [w * 0.5 + 0.75 + x, 0.2, 1.4 + z], [0.05, 0.4, 0.05], &steel, false);
            }
            b.solid(o.at(w * 0.5 + 0.75, 0.23, 1.4), Vec3::new(0.31, 0.23, 0.95), o.yaw);
        }
        Line::Guns => {
            // Boards to hang them on, sandbags at the corners, rounds in open boxes.
            for q in 0..7 {
                bx(b, o, [-0.95, 0.75 + q as f32 * 0.22, d - 0.06], [2.0, 0.21, 0.03], &k.cladding[0].clone(), false);
            }
            lamp(b, o, [-0.95, 2.42, 2.45], 0.12);
            on(b, "toolbox", 1.5, TOP, 0.5, 0.2);
            on(b, "box", -1.62, TOP, 0.5, -0.1);
            for (x, z) in [(-0.95f32, 0.33f32), (-0.7, 0.36), (0.75, 0.3), (1.0, 0.33)] {
                bx(b, o, [x, TOP + 0.03, z], [0.19, 0.06, 0.13], &plain(&k.steel[0]), false);
                for q in 0..15 {
                    turn(b, o, [x - 0.075 + (q % 5) as f32 * 0.0375, TOP + 0.055, z - 0.04 + (q / 5) as f32 * 0.04], &[(0.006, 0.0), (0.006, 0.035), (0.0035, 0.04), (0.0, 0.052)], 7, BRASS);
                }
            }
            let bags: Vec<Mesh> = (0..4).map(|i| crate::carpentry::sandbag_mesh(Vec3::new(0.66, 0.2, 0.38), i, 12, 14)).collect();
            for sx in [-1.0f32, 1.0] {
                for r in 0..4 {
                    for q in 0..2 {
                        let m = Transform::from_translation(o.at(sx * (w * 0.5 + 0.42), 0.1 + r as f32 * 0.165, 0.2 + q as f32 * 0.6 + (r % 2) as f32 * 0.28)).with_rotation(o.rot * Quat::from_rotation_y(PI * 0.5));
                        b.piece(&bags[(r + q * 2) % 4], m, k.sacking.clone(), true);
                    }
                }
                b.solid(o.at(sx * (w * 0.5 + 0.42), 0.35, 0.65), Vec3::new(0.19, 0.35, 0.65), o.yaw);
            }
            b.place("weapon_crate", o.at(-w * 0.5 - 0.75, 0.02, 2.4), o.yaw + PI * 0.5, None, rng);
            b.place("weapon_crate", o.at(1.0, 0.08, 2.35), o.yaw + 0.1, None, rng);
        }
        Line::Scrap => {
            on(b, "toolbox", -1.6, TOP, 0.45, 0.2);
            on(b, "rusty_can", -0.95, TOP, 0.35, 0.0);
            on(b, "rusty_can", -0.8, TOP, 0.5, 1.0);
            on(b, "jerrycan", 1.65, TOP, 0.5, 0.4);
            // Cogs, a length of chain, and pans and coils hung from the rail.
            for (x, r) in [(0.62f32, 0.13f32), (0.95, 0.09), (1.2, 0.11)] {
                turn(b, o, [x, TOP, 0.42], &[(r * 0.3, 0.0), (r, 0.0), (r, 0.035), (r * 0.8, 0.035), (r * 0.75, 0.02), (r * 0.4, 0.02), (r * 0.38, 0.05), (r * 0.3, 0.05), (r * 0.3, 0.0)], 20, SLATE);
                for t in 0..12 {
                    let a = t as f32 * PI / 6.0;
                    tilted(b, o, [x + a.sin() * r * 1.04, TOP + 0.0175, 0.42 + a.cos() * r * 1.04], Quat::from_rotation_y(a), [r * 0.26, 0.034, r * 0.22], &plain(&k.wares[SLATE]));
                }
            }
            for (i, x) in [-1.75f32, -1.3, -0.6, 0.55, 1.4, 1.85].into_iter().enumerate() {
                let drop = 0.22 + 0.09 * (i % 3) as f32;
                b.wire(o.at(x, 2.52, -0.7), o.at(x, 2.52 - drop, -0.7), 0.0);
                let r = 0.1 + 0.02 * (i % 3) as f32;
                let ring = crate::landmarks::lathe(&[(r * 0.72, -0.03), (r, -0.03), (r, 0.03), (r * 0.72, 0.03), (r * 0.72, -0.03)], 22, 1.0);
                let pan = crate::landmarks::lathe(&[(0.0, 0.0), (r * 0.8, 0.0), (r, 0.05), (r * 0.96, 0.05), (r * 0.76, 0.01), (0.0, 0.01)], 22, 1.0);
                put(b, o, if i % 2 == 0 { &ring } else { &pan }, [x, 2.52 - drop - r, -0.7], Quat::from_rotation_x(PI * 0.5), &plain(&k.wares[[BRASS, SLATE, EARTH][i % 3]]));
            }
            for q in 0..5 {
                b.decor("tyre", o.at(w * 0.5 + 0.75, 0.02 + q as f32 * k.props["tyre"].size.y.min(k.props["tyre"].size.z), 0.7), o.rot * Quat::from_rotation_y(q as f32), 0.95);
            }
            b.pillar(o.at(w * 0.5 + 0.75, 0.0, 0.7), 0.38, 1.0);
            b.place("barrel", o.at(-w * 0.5 - 0.6, 0.02, 0.5), o.yaw, None, rng);
            crate::street::crate_stack(b, o.at(-w * 0.5 - 0.8, 0.02, 1.7), o.yaw + 0.2, rng);
            for q in 0..6 {
                bar(b, o, Vec3::new(w * 0.5 + 0.2, 0.05, 1.8 + q as f32 * 0.09), Vec3::new(w * 0.5 + 0.08, 1.9 + 0.13 * (q % 3) as f32, 2.0 + q as f32 * 0.09), 0.035, &[wood.clone(), plain(&k.pipe), steel.clone()][q % 3].clone());
            }
        }
        Line::Curios => {
            // Drapes tied back at the front corners, a runner over the counter.
            for sx in [-1.0f32, 1.0] {
                let m = cloth(18, 12, Vec2::new(1.2, 2.0), true, |u, v| {
                    let pull = (v * PI * 0.92).sin().powi(2) * 0.6;
                    let x = sx * (w * 0.5 + 0.02 - u * (0.75 - pull));
                    Vec3::new(x, 2.5 - v * 1.9, -0.06 + 0.055 * (u * 24.0).sin() * (1.0 - 0.4 * pull))
                });
                put(b, o, &m, [0.0; 3], Quat::IDENTITY, &plain(&k.curtains[2 % k.curtains.len()]));
            }
            let rug = cloth(20, 10, Vec2::new(2.0, 1.0), false, |u, v| {
                let z = 0.88 - v * 0.9;
                let over = (0.025 - z).max(0.0);
                Vec3::new((u - 0.5) * 3.1, 1.036 - over * 1.35, z.max(0.03) - 0.012 * (u * 40.0).sin().abs() * (over > 0.0) as u8 as f32)
            });
            put(b, o, &rug, [0.0; 3], Quat::IDENTITY, &(k.awnings[3 % k.awnings.len()].clone(), 1.0));
            on(b, "suitcase", -1.55, TOP + 0.01, 0.5, 0.3);
            on(b, "till", 1.5, TOP + 0.01, 0.5, PI - 0.2);
            // Candlesticks, a bell, a bowl, a clock and a tray of keys.
            for (x, h) in [(-0.95f32, 0.3f32), (-0.8, 0.22), (0.72, 0.26)] {
                turn(b, o, [x, TOP + 0.008, 0.4], &[(0.0, 0.0), (0.055, 0.0), (0.05, 0.02), (0.014, 0.04), (0.02, h * 0.4), (0.012, h * 0.6), (0.03, h * 0.75), (0.03, h * 0.78), (0.0, h * 0.78)], 14, BRASS);
                turn(b, o, [x, TOP + 0.008 + h * 0.78, 0.4], &[(0.011, 0.0), (0.01, 0.09), (0.0, 0.1)], 9, PALE);
            }
            turn(b, o, [0.98, TOP + 0.008, 0.32], &[(0.09, 0.0), (0.085, 0.01), (0.055, 0.07), (0.04, 0.11), (0.0, 0.125), (0.012, 0.13), (0.012, 0.19), (0.0, 0.2)], 18, BRASS);
            crate::landmarks::dial(b, o, [-1.18, TOP + 0.17, 0.2], 0.0, 0.14, 10.2);
            bx(b, o, [0.66, TOP + 0.02, 0.22], [0.34, 0.03, 0.2], &wood, false);
            for q in 0..8 {
                bx(b, o, [0.53 + q as f32 * 0.037, TOP + 0.038, 0.22], [0.01, 0.005, 0.09 + 0.02 * (q % 3) as f32], &plain(&k.wares[[BRASS, SLATE][q % 2]]), false);
            }
            // Lanterns of all sorts off the front rail.
            for (i, x) in [-1.5f32, -0.75, 0.0, 0.75, 1.5].into_iter().enumerate() {
                let drop = 0.12 + 0.1 * ((i * 2) % 3) as f32;
                b.wire(o.at(x, 2.36, -0.92), o.at(x, 2.36 - drop, -0.92), 0.0);
                turn(b, o, [x, 2.13 - drop, -0.92], &[(0.0, 0.0), (0.07, 0.0), (0.07, 0.02), (0.05, 0.03)], 12, BRASS);
                turn(b, o, [x, 2.16 - drop, -0.92], &[(0.045, 0.0), (0.06, 0.05), (0.045, 0.12)], 12, BULB);
                turn(b, o, [x, 2.28 - drop, -0.92], &[(0.065, 0.0), (0.03, 0.05), (0.01, 0.08), (0.0, 0.08)], 12, BRASS);
            }
            on(b, "suitcase", -w * 0.5 - 0.5, 0.02, 0.5, 0.2);
            b.place("drawers", o.at(w * 0.5 + 0.55, 0.02, 1.0), o.yaw + 0.05, None, rng);
        }
    }
    slate(b, o, Vec3::new(if matches!(line, Line::Food | Line::Medicine) { w * 0.5 + 0.45 } else { -w * 0.5 - 0.35 }, 0.02, -0.75), if matches!(line, Line::Food | Line::Medicine) { -0.35 } else { 0.35 });
    // Somewhere to sit while you haggle.
    if line != Line::Food {
        stool(b, o, Vec3::new(0.85, 0.02, -0.62), rng);
    }
}

// --- the people ---------------------------------------------------------------------------------

pub struct MarketPlugin;

impl Plugin for MarketPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (come_and_go, idle, light_up));
    }
}

/// Behind a stall now: which of `holders()`.
#[derive(Component)]
pub struct Stallholder {
    pub who: usize,
    rigged: bool,
}

/// What you look at to talk to them.
#[derive(Component)]
pub struct Counter(pub usize);

fn come_and_go(mut commands: Commands, server: Res<AssetServer>, terrain: Res<Terrain>, mut wait: Local<f32>, time: Res<Time>, players: Query<&Transform, With<Player>>, out: Query<(Entity, &Stallholder)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.6;
    let Ok(me) = players.single().map(|t| t.translation.xz()) else { return };
    for (e, s) in &out {
        if holders()[s.who].at.distance(me) > 210.0 {
            commands.entity(e).despawn();
        }
    }
    for (i, h) in holders().iter().enumerate() {
        if h.at.distance(me) > 170.0 || out.iter().any(|(_, s)| s.who == i) {
            continue;
        }
        let at = Vec3::new(h.at.x, terrain.height(h.at.x, h.at.y) + 0.08, h.at.y);
        commands.spawn((Name::new(h.name.clone()), Stallholder { who: i, rigged: false }, crate::story::Idler, crate::attire::Attire::new(crate::attire::of(h.face), h.face), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(h.yaw)), Visibility::default())).with_children(|c| {
            c.spawn((WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", h.face)))), Transform::from_rotation(Quat::from_rotation_y(PI))));
            if h.line == Line::Guns {
                // Real ones on the wall behind, a different lot at every market.
                use crate::items::ItemId::*;
                const ALL: [crate::items::ItemId; 26] = [Ak74m, No4, M4, M870, Slr, Mosin, Rifle, Mp5, Sks, L85, Mp40, Saiga12, Svd, Coach, Mr133, Ak104, Ppsh, Aug, Garand, Rpk74, Kar98, Thompson, Vss, M16, Sterling, M249];
                for q in 0..4 {
                    let gun = ALL[(h.market * 5 + q * 3) % ALL.len()];
                    let (path, within) = match crate::arsenal::model(crate::weapons::HandKind::from_item(gun)) {
                        Some(m) => (m.path, Transform::default()),
                        None => (crate::guns::AK_KIT, Transform::from_translation(crate::guns::AK_GRIP_OFFSET)),
                    };
                    let turn = Quat::from_rotation_x(-0.05) * Quat::from_rotation_y(PI * 0.5);
                    c.spawn((Transform::from_xyz(-1.12, 0.98 + q as f32 * 0.35, DEEP - 0.12 - 1.25).with_rotation(turn), Visibility::default())).with_children(|g| {
                        g.spawn((crate::guns::GunKit::new(gun, &[]), WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))), within));
                    });
                }
            }
            c.spawn((Lit, PointLight { color: Color::srgb(1.0, 0.74, 0.44), intensity: 0.0, range: 9.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(-0.35, 2.15, -1.7)));
            c.spawn((Counter(i), Transform::from_xyz(0.0, 1.0, -0.35), Visibility::default(), Interactable { kind: Interact::Talk, label: format!("Trade with {} ({})", h.name, h.line.was()), radius: 0.95 }));
        });
    }
}

/// The bulbs over a stall, once it's getting dark.
#[derive(Component)]
struct Lit;

fn light_up(clock: Res<crate::sky::DayClock>, mut lamps: Query<&mut PointLight, With<Lit>>) {
    let dark = 1.0 - crate::terrain::smoothstep(-0.02, 0.22, clock.sun_height());
    for mut l in &mut lamps {
        let want = 26_000.0 * dark;
        if (l.intensity - want).abs() > 50.0 {
            l.intensity = want;
        }
    }
}

/// They shift about where they stand.
fn idle(mut commands: Commands, server: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>, mut made: Local<Vec<(Handle<AnimationGraph>, AnimationNodeIndex)>>, mut people: Query<(Entity, &mut Stallholder)>, kids: Query<&Children>, mut players: Query<&mut AnimationPlayer>) {
    if made.is_empty() {
        for (file, n) in [("characters/mara.glb", 1), ("characters/soldier_05.glb", 3)] {
            let (g, node) = AnimationGraph::from_clip(server.load(GltfAssetLabel::Animation(n).from_asset(file)));
            made.push((graphs.add(g), node));
        }
    }
    for (e, mut s) in people.iter_mut().filter(|(_, s)| !s.rigged) {
        for k in kids.iter_descendants(e) {
            if let Ok(mut p) = players.get_mut(k) {
                let (g, node) = &made[s.who % made.len()];
                p.play(*node).repeat().seek_to(s.who as f32 * 1.7 % 5.0);
                commands.entity(k).insert(AnimationGraphHandle(g.clone()));
                s.rigged = true;
            }
        }
    }
}

/// Going up to the counter.
pub fn greet(who: usize) -> String {
    format!("market_{}_{}", ["a", "b", "c", "d"][who % 4], who / 4 % 3 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_markets_all_over_and_nobody_has_the_same_name() {
        assert!(markets().len() >= 20, "{}", markets().len());
        for l in 0..REGION.lands.len() {
            assert!(markets().iter().any(|m| REGION.land_at(m.frame.at) == l), "no market in {}", REGION.lands[l].name);
        }
        let mut names: Vec<_> = holders().iter().map(|h| h.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), holders().len());
        assert!(holders().iter().all(|h| REGION.road_dist(h.at) < 90.0));
    }

    #[test]
    fn what_they_want_changes_and_the_scrap_man_takes_your_scrap() {
        assert!((0..8).any(|d| wanted(0, d) != wanted(0, d + 1)));
        for m in 0..3 {
            let w = wanted(m, 4);
            assert!(w[0].0 != w[1].0 && premium(m, 4, w[0].0) > premium(m, 4, w[1].0));
            assert!(LINES.iter().any(|l| l.deals_in(w[0].0)));
        }
    }

    /// Level ground by a main road, well away from anything, for two in each territory.
    /// `cargo test market_spots -- --ignored --nocapture`
    #[test]
    #[ignore = "a look round, not a check"]
    fn market_spots() {
        let t = Terrain::generate(crate::terrain::SEED);
        let mut rng = StdRng::seed_from_u64(30);
        let mut taken: Vec<Vec2> = Vec::new();
        let mut points: Vec<(Vec2, Vec2)> = REGION.roads.iter().filter(|r| r.way == crate::region::Way::Tarmac).flat_map(|r| r.points.windows(2).filter(|w| w[0].distance(w[1]) > 0.5).map(|w| (w[0], (w[1] - w[0]).normalize()))).collect();
        points.shuffle(&mut rng);
        for land in 0..REGION.lands.len() {
            let mut found = 0;
            for (p, along) in &points {
                let away = along.perp() * if rng.random_bool(0.5) { 1.0 } else { -1.0 };
                let at = p + away * 47.0;
                if REGION.land_at(at) != land || at.abs().max_element() > crate::terrain::HALF - 200.0 || at.abs().max_element() < 420.0 || taken.iter().any(|q| q.distance(at) < 1300.0) {
                    continue;
                }
                let spots = || (-4..=4).flat_map(move |i| (-4..=4).map(move |j| at + *along * i as f32 * 9.5 + away * (j as f32 * 9.0 + 3.0)));
                let clear = REGION.places.iter().all(|q| !q.holds(at, 72.0))
                    && REGION.homes.iter().all(|h| h.at.distance(at) > 130.0)
                    && crate::story::PEOPLE.iter().all(|q| q.at.distance(at) > 90.0)
                    && (0..crate::folk::PEOPLE.len()).all(|i| crate::folk::home(i).distance(at) > 90.0)
                    && spots().all(|q| REGION.free(q, 5.0) && (REGION.road_dist(q) > 8.0) && t.height(q.x, q.y) > t.water_at(q.x, q.y) + 0.6)
                    && REGION.lakes.iter().all(|l| l.at.distance(at) > l.r * 1.7 + 45.0);
                let (lo, hi) = spots().map(|q| t.height(q.x, q.y)).fold((f32::MAX, f32::MIN), |a, h| (a.0.min(h), a.1.max(h)));
                if clear && hi - lo < 6.0 {
                    println!("MARKET {} ({:.0}, {:.0}) slope {:.1}", REGION.lands[land].name, at.x, at.y, hi - lo);
                    taken.push(at);
                    found += 1;
                    if found == 4 {
                        break;
                    }
                }
            }
        }
    }
}
