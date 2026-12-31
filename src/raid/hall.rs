//! A guild's hall, to walk round: one long room with the guild's colours on the end wall, and a
//! passage behind it with a door for everybody who's in it. It's lair.rs that puts it up and takes
//! it down, the same as anybody's hideout and in the same place; this is what's different about it.

use super::{
    decor::{self, ARCH, ARCHES, DOORS, Got, HALL_D, HALL_H, HALL_W, PASSAGE, PILLARS, Side, T, WAY},
    guild::{COLOURS, Guild, Here, Wing},
    lair::{self, AT, Look, Station, Yard},
    pieces::{self, BULB, Fit, State, TUBE, WARM},
};
use crate::landmarks as lm;
use bevy::{asset::RenderAssetUsages, light::LightProbe, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::f32::consts::{FRAC_PI_2, PI};

/// How high the ways through to the passage are.
const TOP: f32 = 2.7;

/// What there is to know about one to put it up.
#[derive(Clone, PartialEq)]
pub struct Hall {
    pub name: String,
    /// Who's behind each door.
    pub doors: Vec<Option<Behind>>,
    /// How many of them have been dug out.
    pub room: usize,
}

#[derive(Clone, PartialEq, Hash)]
pub struct Behind {
    pub name: String,
    pub here: Here,
    pub you: bool,
}

/// What `you` see of it.
pub fn look(g: &Guild, you: &str) -> Look {
    let share = g.built();
    let stage = [0.04, 0.24, 0.5, 0.8].iter().filter(|s| share >= **s).count() as u8;
    let doors = (0..DOORS.len()).map(|n| g.door(n as u8).map(|m| Behind { name: m.name.clone(), here: m.here, you: m.name == you })).collect();
    Look {
        state: State { got: Got::hall(&g.up), power: stage > 0, cans: 0, tags: 0, flag: Some((g.mark, g.colour)) },
        decor: g.decor.clone(),
        stage,
        hall: Some(Hall { name: g.name.clone(), doors, room: g.room() }),
        guest: false,
    }
}

/// What walls are painted with, and cloth.
#[derive(Resource)]
pub struct Ink {
    letters: [Handle<StandardMaterial>; 2],
    marks: [Handle<StandardMaterial>; 2],
    cloths: [Handle<StandardMaterial>; 8],
    paints: [Handle<StandardMaterial>; 8],
    /// Over a door: in, on a raid, and not here.
    lamps: [Handle<StandardMaterial>; 3],
    /// What's lit: a strip light, and a bulb.
    pub glow: [Handle<StandardMaterial>; 2],
}

impl Ink {
    pub fn mix(images: &mut Assets<Image>, mats: &mut Assets<StandardMaterial>) -> Option<Self> {
        let mut sheet = |png: &[u8]| {
            let p = image::load_from_memory(png).inspect_err(|e| warn!("the guild's paint: {e}")).ok()?.to_rgba8();
            Some(images.add(crate::procgen::image_with_mips(p.width(), p.pixels().map(|p| p.0).collect(), true)))
        };
        let (letters, marks) = (sheet(include_bytes!("../../assets/signs/stencil.png"))?, sheet(include_bytes!("../../assets/signs/marks.png"))?);
        let (pale, dark) = (Color::srgba(0.80, 0.77, 0.68, 0.93), Color::srgba(0.05, 0.05, 0.05, 0.93));
        let mut flat = |c: Color, t: &Handle<Image>| mats.add(StandardMaterial { base_color: c, base_color_texture: Some(t.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.9, reflectance: 0.2, depth_bias: 3.0, cull_mode: None, ..default() });
        let (letters, marks) = ([flat(pale, &letters), flat(dark, &letters)], [flat(pale, &marks), flat(dark, &marks)]);
        let cloths = std::array::from_fn(|i| mats.add(StandardMaterial { base_color: Color::srgb_from_array(COLOURS[i].1.map(|c| c.powf(1.0 / 2.2))), perceptual_roughness: 0.97, reflectance: 0.12, cull_mode: None, double_sided: true, ..default() }));
        let paints = std::array::from_fn(|i| mats.add(StandardMaterial { base_color: Color::srgb_from_array(COLOURS[i].1.map(|c| (c * 0.9).powf(1.0 / 2.2))), perceptual_roughness: 0.55, reflectance: 0.35, ..default() }));
        let lamps = [[1.2, 9.0, 1.8], [10.0, 4.6, 0.6], [0.0; 3]].map(|e: [f32; 3]| mats.add(StandardMaterial { base_color: if e[1] > 0.0 { Color::srgb(0.9, 0.9, 0.8) } else { Color::srgb(0.16, 0.17, 0.16) }, emissive: LinearRgba::rgb(e[0], e[1], e[2]), perceptual_roughness: 0.3, ..default() }));
        let glow = [[2.5f32, 2.75, 2.7], [2.7, 2.0, 1.15]].map(|c| mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::rgb(c[0], c[1], c[2])), unlit: true, ..default() }));
        Some(Ink { letters, marks, cloths, paints, lamps, glow })
    }
}

/// Something flat and see-through, facing +Z, out of a sheet of pictures.
fn cut(quads: &[(Rect, Rect)]) -> Mesh {
    let (mut at, mut uv, mut sides) = (Vec::new(), Vec::new(), Vec::new());
    for (p, u) in quads {
        let first = at.len() as u32;
        at.extend([[p.min.x, p.max.y, 0.0], [p.max.x, p.max.y, 0.0], [p.max.x, p.min.y, 0.0], [p.min.x, p.min.y, 0.0]]);
        uv.extend([[u.min.x, u.min.y], [u.max.x, u.min.y], [u.max.x, u.max.y], [u.min.x, u.max.y]]);
        sides.extend([0, 2, 1, 0, 3, 2].map(|i| first + i));
    }
    let n = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(sides))
}

/// Words, `tall` from the top of one line to the next (a capital's a bit over half of that) or
/// smaller if they'd be more than `wide`.
fn words(s: &str, tall: f32, wide: f32) -> Mesh {
    let n = s.chars().count().max(1) as f32;
    let step = (tall * 0.44).min(wide / n);
    let tall = step / 0.44;
    let quads: Vec<_> = s
        .chars()
        .enumerate()
        .filter(|(_, c)| *c != ' ')
        .map(|(i, c)| {
            let k = (if c.is_ascii_graphic() { c as u32 } else { '?' as u32 }) - 32;
            let (u, v) = ((k % 16) as f32 / 16.0, (k / 16) as f32 / 8.0);
            let x = (i as f32 - (n - 1.0) * 0.5) * step;
            (Rect::new(x - tall * 0.25, -tall * 0.57, x + tall * 0.25, tall * 0.43), Rect::new(u, v, u + 1.0 / 16.0, v + 1.0 / 8.0))
        })
        .collect();
    cut(&quads)
}

/// Where one of the marks is in the picture of them all.
pub fn mark(n: u8) -> Rect {
    let (u, v) = ((n % 4) as f32 * 0.25, (n / 4 % 4) as f32 * 0.25);
    Rect::new(u, v, u + 0.25, v + 0.25)
}

/// How far a hanging cloth is off the wall. It falls in folds that are deeper lower down.
fn fold(x: f32, y: f32, wide: f32, tall: f32) -> f32 {
    let down = 0.35 + 0.65 * (y / tall);
    0.03 + down * (0.017 * (x / wide * 15.0 + 0.6).sin() + 0.009 * (x / wide * 27.0 + y * 1.3).sin())
}

/// Part of a cloth that hangs from (0, 0), and how far in front of it.
fn cloth(wide: f32, tall: f32, part: Rect, uv: Rect, out: f32, tails: bool) -> Mesh {
    const N: usize = 24;
    const M: usize = 12;
    let (mut at, mut nrm, mut uvs, mut sides) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=M {
        for i in 0..=N {
            let (s, t) = (i as f32 / N as f32, j as f32 / M as f32);
            let (x, mut y) = (part.min.x + part.width() * s, part.min.y + part.height() * t);
            if tails {
                // (Cut up into a point in the middle.)
                y -= t * (1.0 - (x / wide * 2.0).abs()) * wide * 0.2;
            }
            let z = |x: f32, y: f32| fold(x, y, wide, tall) + out;
            let e = 0.004;
            let n = Vec3::new(z(x - e, y) - z(x + e, y), z(x, y + e) - z(x, y - e), 2.0 * e).normalize();
            at.push([x, -y, z(x, y)]);
            nrm.push(n.to_array());
            uvs.push([uv.min.x + uv.width() * s, uv.min.y + uv.height() * t]);
            if i < N && j < M {
                let (a, w) = ((j * (N + 1) + i) as u32, N as u32 + 1);
                sides.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs).with_inserted_indices(Indices::U32(sides))
}

/// Something painted on, with its middle at `c`, facing whichever way `turn` turns +Z.
fn painted(f: &mut Fit, m: Mesh, c: Vec3, turn: Quat, mat: &Handle<StandardMaterial>) {
    let at = Transform::from_translation(f.at(c)).with_rotation(f.o.rot * turn);
    f.painted.push((m, at, mat.clone()));
}

/// A banner hung from a pole, its top in the middle at `top`.
pub fn banner(f: &mut Fit, top: Vec3, wide: f32, tall: f32) {
    let Some(ink) = f.ink else { return };
    let kit = f.kit();
    let pole = lm::plain(&kit.boards);
    f.bar([top.x - wide * 0.5 - 0.06, top.y, top.z + 0.03], [top.x + wide * 0.5 + 0.06, top.y, top.z + 0.03], 0.032, &pole);
    let whole = Rect::new(-wide * 0.5, 0.0, wide * 0.5, tall);
    let Some((n, colour)) = f.flag else {
        painted(f, cloth(wide, tall, whole, whole, 0.0, true), top, Quat::IDENTITY, &ink.cloths[0]);
        f.emblem(top + Vec3::new(0.0, -tall * 0.45, 0.062), Quat::IDENTITY, wide * 0.82);
        return;
    };
    let c = colour as usize % 8;
    painted(f, cloth(wide, tall, whole, whole, 0.0, true), top, Quat::IDENTITY, &ink.cloths[c]);
    let half = wide * 0.39;
    let part = Rect::new(-half, tall * 0.43 - half, half, tall * 0.43 + half);
    painted(f, cloth(wide, tall, part, mark(n), 0.004, false), top, Quat::IDENTITY, &ink.marks[(c == 7) as usize]);
}

/// The place itself: floor, walls, ceiling, and what's part of them.
pub fn place(f: &mut Fit, look: &Look, h: &Hall) {
    shell(f, look);
    wear(f, look);
    lights(f, look);
    colours(f, look, h);
}

const THROUGH: [(f32, f32); 2] = [(-ARCHES - ARCH, -ARCHES + ARCH), (ARCHES - ARCH, ARCHES + ARCH)];

fn shell(f: &mut Fit, look: &Look) {
    let kit = f.kit();
    let stage = look.stage;
    let bare: lm::Finish = kit.renders[1 % kit.renders.len()].clone();
    let under: lm::Finish = (kit.concrete.clone(), 3.0);
    let (t2, mid, deep) = (T * 0.5, (HALL_D + PASSAGE) * 0.5, HALL_D - PASSAGE);
    const SKIN: f32 = 0.012;
    f.bx([0.0, -0.2 - SKIN, mid], [HALL_W * 2.0 + 1.0, 0.4, deep + 1.0], &under, true);
    f.bx([0.0, HALL_H + 0.2 + SKIN, mid], [HALL_W * 2.0 + 1.0, 0.4, deep + 1.0], &bare, true);
    for (z, holes) in [(HALL_D + t2, &[][..]), (-HALL_D - t2, &THROUGH[..]), (PASSAGE - t2, &[][..])] {
        let holes: Vec<_> = holes.iter().map(|(a, b)| ((a + b) * 0.5, b - a, 0.0, TOP)).collect();
        lm::wall(&mut f.b, &f.o, [0.0, 0.0, z], ((HALL_W + T) * 2.0, HALL_H, T), &holes, &bare, true);
    }
    for x in [-HALL_W - t2, HALL_W + t2] {
        lm::wall_z(&mut f.b, &f.o, [x, 0.0, mid], (deep, HALL_H, T), &[], &bare, true);
    }
    let none: &[(f32, f32)] = &[];
    for n in 0..2 {
        let holes = if n == 0 { [(&THROUGH[..], TOP), (none, 0.0), (none, 0.0), (none, 0.0)] } else { [(none, 0.0), (&THROUGH[..], TOP), (none, 0.0), (none, 0.0)] };
        lair::room(f, &look.decor.style[n], stage, decor::HALL.floors[n], HALL_H, holes);
    }
    // What holds it up, with a band of the guild's own colour round each.
    let over = lair::ceiling(kit, 1, stage);
    let steel = lm::plain(&kit.steel[3 % kit.steel.len()]);
    for (x, z) in PILLARS {
        f.bx([x, HALL_H * 0.5, z], [0.4, HALL_H, 0.4], &bare, true);
        if stage >= 1
            && let (Some(ink), Some((_, c))) = (f.ink, f.flag)
        {
            f.bx([x, 1.28, z], [0.408, 0.16, 0.408], &(ink.paints[c as usize % 8].clone(), 1.0), false);
        }
        if stage >= 2 {
            f.bx([x, 0.06, z], [0.44, 0.12, 0.44], &steel, false);
        }
    }
    for x in [-11.2f32, -5.6, 0.0, 5.6, 11.2] {
        f.bx([x, HALL_H - 0.15, 0.0], [0.34, 0.3, HALL_D * 2.0], &over, false);
    }
    for z in [-2.9f32, 2.9] {
        f.bx([0.0, HALL_H - 0.1, z], [HALL_W * 2.0, 0.2, 0.26], &over, false);
    }
    // The edges of the ways through.
    let edge = lm::plain(if stage >= 4 { &kit.trim } else { &kit.boards });
    for (a, b) in THROUGH {
        f.bx([(a + b) * 0.5, -0.006, -HALL_D - t2], [b - a, 0.012, T], &under, false);
        for x in [a + 0.06, b - 0.06] {
            f.bx([x, TOP * 0.5, -HALL_D - t2], [0.12, TOP, T + 0.08], &edge, false);
        }
        f.bx([(a + b) * 0.5, TOP - 0.07, -HALL_D - t2], [b - a, 0.14, T + 0.08], &edge, false);
    }
    // The way out, which is a pair of steel doors.
    let olive = lm::plain(&kit.steel[0]);
    let pipe = lm::plain(&kit.pipe);
    for s in [-1.0f32, 1.0] {
        f.bx([s * 0.52, 1.12, HALL_D - 0.05], [1.0, 2.24, 0.06], &olive, false);
        f.bx([s * 1.1, 1.18, HALL_D - 0.06], [0.14, 2.36, 0.16], &steel, false);
        f.bx([s * 0.12, 1.05, HALL_D - 0.11], [0.05, 0.3, 0.06], &pipe, false);
        for y in [0.4f32, 1.75] {
            f.bx([s * 0.52, y, HALL_D - 0.09], [0.94, 0.06, 0.03], &steel, false);
        }
    }
    f.bx([0.0, 2.32, HALL_D - 0.06], [2.34, 0.14, 0.16], &steel, false);
}

/// Damp, rubble and puddles, and less of them the more's been done.
fn wear(f: &mut Fit, look: &Look) {
    let kit = f.kit();
    let mut dice = StdRng::seed_from_u64(0x4a11);
    let stage = look.stage.min(4) as usize;
    for i in 0..[44usize, 24, 9, 0, 0][stage] {
        let (wide, tall) = (dice.random_range(1.0..3.0f32), dice.random_range(0.8..2.6f32));
        let top = i % 3 != 2;
        let y = if top { HALL_H - tall * 0.5 } else { tall * 0.5 };
        let (x, z) = (dice.random_range(-HALL_W + 1.6..HALL_W - 1.6), dice.random_range(-HALL_D + 1.6..HALL_D - 1.6));
        let at = [(Vec3::new(x, y, HALL_D - 0.01), PI), (Vec3::new(x, y, -HALL_D + 0.01), 0.0), (Vec3::new(x, y, PASSAGE + 0.01), 0.0), (Vec3::new(-HALL_W + 0.01, y, z), FRAC_PI_2), (Vec3::new(HALL_W - 0.01, y, z), -FRAC_PI_2)][i % 5];
        let near = |x: f32| (x.abs() - ARCHES).abs() < ARCH + wide * 0.7;
        if i % 5 == 1 && near(x) {
            continue;
        }
        let u0 = dice.random_range(0.0..1.0);
        let mat = if top { kit.streaks.clone() } else { kit.grime.clone() };
        let m = lair::soaked(&mut dice, wide * 1.3, tall, u0);
        painted(f, m, at.0, Quat::from_rotation_y(at.1), &mat);
    }
    let free = |p: Vec3, r: i16| look.decor.fits(&look.state.got, decor::Goes::Down, &[decor::B(-r, r, 0, 40, -r, r)], decor::Put::new(p, 0.0), None).is_ok();
    let mut heaps = [16usize, 7, 2, 0, 0][stage];
    for _ in 0..200 {
        if heaps == 0 {
            break;
        }
        let p = Vec3::new(dice.random_range(-HALL_W + 0.6..HALL_W - 0.6), 0.0, if dice.random_bool(0.6) { [-1.0f32, 1.0][heaps % 2] * dice.random_range(4.6..HALL_D - 0.5) } else { dice.random_range(-4.6..4.6) });
        if !free(p, 45) {
            continue;
        }
        heaps -= 1;
        let a = dice.random_range(0.0..6.0f32);
        match heaps % 4 {
            0 => {
                let wood = lm::plain(&kit.boards);
                for i in 0..5 {
                    f.tilted([p.x + 0.05 * i as f32, 0.03 + 0.035 * i as f32, p.z + 0.04 * i as f32], Quat::from_rotation_y(a + 0.5 * i as f32), [1.2 - 0.15 * i as f32, 0.025, 0.14], &wood);
                }
                pieces::rubble(f, p, 0.4, 8);
            }
            3 if stage > 0 => f.bit("trash_bag", p, a),
            _ => pieces::rubble(f, p, 0.62, 28),
        }
    }
}

/// What there is to see by.
fn lights(f: &mut Fit, look: &Look) {
    let stage = look.stage;
    let picked = |room: usize| lair::bulbs(look.decor.style[room][Side::Light as usize]);
    let mut spots = vec![(1, Vec3::new(-9.6, HALL_H, -8.5)), (1, Vec3::new(0.0, HALL_H, -8.5)), (1, Vec3::new(9.6, HALL_H, -8.5))];
    if stage >= 2 {
        spots.extend([-9.6f32, -2.8, 2.8, 9.6].into_iter().flat_map(|x| [-4.3f32, 4.3].map(|z| (0, Vec3::new(x, HALL_H, z)))));
    } else {
        spots.extend([-8.4f32, 0.0, 8.4].map(|x| (0, Vec3::new(x, HALL_H, 0.2))));
    }
    for (n, (room, p)) in spots.into_iter().enumerate() {
        match stage {
            0 if room == 1 || n % 2 == 1 => {
                // Whatever was to hand, on the floor.
                let p = p.with_y(0.0) + if room == 1 { Vec3::new(1.2, 0.0, 1.35) } else { Vec3::new(0.6, 0.0, 2.4) };
                for (x, z, h) in [(-0.08f32, 0.03f32, 0.17f32), (0.07, -0.05, 0.1), (0.05, 0.1, 0.13)] {
                    f.candle(p + Vec3::new(x, 0.0, z), 0.03, h);
                }
                f.lights.push((p + Vec3::Y * 0.4, 0.6, WARM));
            }
            0 => {}
            1 => {
                f.bulb(p, 0.7);
                f.lights.push((p - Vec3::Y * 1.05, 1.0, picked(room).unwrap_or(BULB)));
            }
            _ => {
                f.strip(p, 0.42);
                f.lights.push((p - Vec3::Y * 1.0, 0.95, picked(room).unwrap_or(TUBE)));
            }
        }
    }
}

/// The guild's own wall: its mark, its name, and what's pinned up beside them.
fn colours(f: &mut Fit, look: &Look, h: &Hall) {
    let Some(ink) = f.ink else { return };
    let z = -HALL_D;
    painted(f, words(&h.name.to_uppercase(), 0.62, 5.0), Vec3::new(0.0, 3.12, z + 0.012), Quat::IDENTITY, &ink.letters[(look.stage >= 3) as usize]);
    if look.stage == 0 {
        let (n, _) = f.flag.unwrap_or_default();
        painted(f, cut(&[(Rect::new(-0.95, -0.95, 0.95, 0.95), mark(n))]), Vec3::new(0.0, 1.7, z + 0.012), Quat::IDENTITY, &ink.marks[0]);
    } else {
        banner(f, Vec3::new(0.0, 2.78, z), 2.1, 2.3);
    }
    f.j.put(Vec3::new(-1.95, 0.0, z), 0.0).notices();
    f.j.put(Vec3::new(1.95, 0.0, z), 0.0).blackboard(1.2);
}

/// The nth door along the passage, or what's there instead. It's stood where `DOORS` says.
pub fn door(f: &mut Fit, n: usize, h: &Hall) {
    let kit = f.kit();
    let Some(ink) = f.ink else { return };
    if n >= h.room {
        // Somewhere there'll be one: an arch that's been bricked up.
        let brick = kit.bricks[0].clone();
        f.bx([0.0, 1.1, 0.02], [1.02, 2.2, 0.03], &brick, false);
        f.bx([0.0, 2.24, 0.03], [1.3, 0.1, 0.06], &(kit.concrete.clone(), 3.0), false);
        painted(f, words(&format!("{}", n + 1), 0.34, 0.5), Vec3::new(0.0, 1.5, 0.045), Quat::from_rotation_z(0.05), &ink.letters[0]);
        return;
    }
    let who = h.doors.get(n).and_then(|d| d.as_ref());
    let colour = f.flag.map_or(0, |c| c.1 as usize % 8);
    let leaf = if who.is_some_and(|w| w.you) { (ink.paints[colour].clone(), 1.0) } else { lm::plain(&kit.steel[[0, 2, 3][n % 3] % kit.steel.len()]) };
    way(f, Vec3::ZERO, 0.0, &leaf, who.map(|w| match w.here { Here::Off => 2, Here::Raid => 1, _ => 0 }));
    // Whose it is.
    let card = lm::plain(&kit.trim);
    if let Some(w) = who {
        f.bx([0.0, 1.62, 0.107], [0.62, 0.15, 0.008], &card, false);
        painted(f, words(&w.name.to_uppercase(), 0.17, 0.56), Vec3::new(0.0, 1.62, 0.113), Quat::IDENTITY, &ink.letters[1]);
    } else {
        // Nobody's, so there's a bar across it.
        let wood = lm::plain(&kit.boards);
        for (y, a) in [(1.45f32, 0.14f32), (0.85, -0.1)] {
            f.tilted([0.0, y, 0.12], Quat::from_rotation_z(a), [1.15, 0.13, 0.03], &wood);
        }
    }
    painted(f, words(&format!("{}", n + 1), 0.3, 0.4), Vec3::new(0.0, 1.95, 0.108), Quat::IDENTITY, &ink.letters[0]);
}

/// A steel door in its frame, with a lamp over it: which one, if there's to be one.
fn way(f: &mut Fit, at: Vec3, yaw: f32, leaf: &lm::Finish, lamp: Option<usize>) {
    let kit = f.kit();
    let (steel, pipe) = (lm::plain(&kit.steel[3 % kit.steel.len()]), lm::plain(&kit.pipe));
    let turn = Quat::from_rotation_y(yaw);
    let q = |f: &mut Fit, c: [f32; 3], size: [f32; 3], m: &lm::Finish| f.tilted((at + turn * Vec3::from(c)).to_array(), turn, size, m);
    for s in [-1.0f32, 1.0] {
        q(f, [s * 0.56, 1.1, 0.055], [0.12, 2.2, 0.15], &steel);
    }
    q(f, [0.0, 2.25, 0.055], [1.24, 0.12, 0.15], &steel);
    q(f, [0.0, 1.09, 0.05], [1.0, 2.18, 0.07], leaf);
    for y in [0.35f32, 1.25] {
        q(f, [0.0, y, 0.092], [0.94, 0.055, 0.02], &steel);
    }
    q(f, [0.38, 1.03, 0.12], [0.04, 0.22, 0.05], &pipe);
    q(f, [0.36, 1.03, 0.095], [0.1, 0.3, 0.02], &steel);
    // The lamp: a plate on the wall, and a glass in a cage.
    if let (Some(n), Some(ink)) = (lamp, f.ink) {
        q(f, [0.0, 2.5, 0.02], [0.24, 0.13, 0.04], &pipe);
        painted(f, Mesh::from(Capsule3d::new(0.036, 0.1).mesh().longitudes(12).latitudes(6).build()), at + turn * Vec3::new(0.0, 2.5, 0.075), turn * Quat::from_rotation_z(FRAC_PI_2), &ink.lamps[n.min(2)]);
        for x in [-0.055f32, 0.0, 0.055] {
            q(f, [x, 2.5, 0.12], [0.007, 0.11, 0.007], &pipe);
        }
        for y in [2.445f32, 2.555] {
            q(f, [0.0, y, 0.08], [0.2, 0.007, 0.085], &pipe);
        }
    }
}

/// The door to it from somebody's hideout. It's got their guild's mark on it, once they're in one.
pub fn way_in(f: &mut Fit) {
    let kit = f.kit();
    let Some(ink) = f.ink else { return };
    let (at, yaw) = (Vec3::new(WAY.0, 0.0, WAY.1), -FRAC_PI_2);
    let turn = Quat::from_rotation_y(yaw);
    let leaf = f.flag.map_or_else(|| lm::plain(&kit.steel[1 % kit.steel.len()]), |c| (ink.paints[c.1 as usize % 8].clone(), 1.0));
    way(f, at, yaw, &leaf, Some(if f.flag.is_some() { 0 } else { 2 }));
    if let Some((n, c)) = f.flag {
        painted(f, cut(&[(Rect::new(-0.27, -0.27, 0.27, 0.27), mark(n))]), at + turn * Vec3::new(0.0, 1.66, 0.09), turn, &ink.marks[(c == 7) as usize]);
    } else {
        // Bolted, from the other side as well.
        let steel = lm::plain(&kit.steel[3 % kit.steel.len()]);
        for y in [0.75f32, 1.6] {
            f.tilted((at + turn * Vec3::new(0.0, y, 0.115)).to_array(), turn, [1.1, 0.09, 0.04], &steel);
        }
    }
}

/// What there is to use in it, and the light that comes off its walls.
pub fn around(commands: &mut Commands, y: &mut Yard, look: &Look, h: &Hall) -> Vec<Entity> {
    let mut all = Vec::new();
    for (n, r) in decor::HALL.floors.iter().enumerate() {
        let dim = if look.decor.style[n][Side::Light as usize] >= 4 { 0.35 } else { 1.0 };
        let (c, half) = (Vec3::new((r.0 + r.1) * 0.5, HALL_H * 0.5, (r.2 + r.3) * 0.5), Vec3::new((r.1 - r.0) * 0.5, HALL_H * 0.5, (r.3 - r.2) * 0.5));
        all.push(
            commands
                .spawn((
                    Name::new("Room light"),
                    LightProbe { falloff: Vec3::splat(0.04) },
                    EnvironmentMapLight { diffuse_map: y.kit.indoor.clone(), specular_map: y.kit.indoor.clone(), intensity: dim * [2.2, 4.0, 6.5, 8.0, 8.0][look.stage.min(4) as usize], ..default() },
                    Transform::from_translation(AT + c).with_scale(half * 2.0 + Vec3::splat(0.2)),
                ))
                .id(),
        );
    }
    all.push(lair::station(commands, Vec3::new(0.0, 1.0, HALL_D - 0.1), Station::Door, "Leave".into(), 0.5));
    all.push(lair::station(commands, Vec3::new(0.0, 1.2, -HALL_D + 0.2), Station::Board(0), h.name.clone(), 0.7));
    all.push(lair::station(commands, Vec3::new(1.95, 1.2, -HALL_D + 0.2), Station::Board(2), "What there is to do this week".into(), 0.45));
    all
}

/// What there is to use about the nth door.
pub fn at_door(commands: &mut Commands, n: usize, h: &Hall) -> Entity {
    let (x, z, turn) = DOORS[n];
    let put = decor::Put { turn, ..decor::Put::new(Vec3::new(x, 0.0, z), 0.0) };
    let at = put.to(0.0, 0.14);
    let (s, label) = match h.doors.get(n).and_then(|d| d.as_ref()) {
        _ if n >= h.room => (Station::Wing(Wing::Passage), "Not dug out yet".into()),
        Some(w) if w.you => (Station::Of(n as u8), "Your hideout".into()),
        Some(w) => (Station::Of(n as u8), format!("{}'s hideout{}", w.name, match w.here { Here::Off => " (away)", Here::Raid => " (on a raid)", _ => "" })),
        None => (Station::Board(0), "Nobody's yet".into()),
    };
    lair::station(commands, Vec3::new(at.x, 0.8, at.y), s, label, 0.45)
}

/// Where you are when you come in: at the front, or out of somebody's door, facing away from it.
pub fn doorstep(h: &Hall, from: Option<&str>) -> (Vec3, f32) {
    let n = from.and_then(|who| h.doors.iter().position(|d| d.as_ref().is_some_and(|d| d.name == who)));
    match n.and_then(|n| DOORS.get(n)) {
        Some((x, z, turn)) => {
            let put = decor::Put { turn: *turn, ..decor::Put::new(Vec3::new(*x, 0.0, *z), 0.0) };
            let at = put.to(0.0, 0.9);
            (Vec3::new(at.x, 0.05, at.y), put.yaw() + PI)
        }
        None => (Vec3::new(0.0, 0.05, 5.0), 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{decor::{Goes, Own, What}, guild::{self, Member}, hideout::Spot};
    use super::*;

    fn full() -> Guild {
        let who = (0..16).map(|n| Member { name: format!("Somebody {n}"), door: n, ..default() }).collect();
        Guild { name: "The Lot".into(), up: Wing::ALL.iter().map(|w| (*w, 3)).collect(), who, decor: guild::bare().clone(), ..default() }
    }

    /// Everything a hall can have in it goes where it starts off, at every level, with what it
    /// begins with standing where that is.
    #[test]
    fn it_all_fits() {
        for l in 0..=3u8 {
            let g = Guild { up: Wing::ALL.iter().filter(|_| l > 0).map(|w| (*w, l)).collect(), ..full() };
            let look = look(&g, "Somebody 1");
            let got = look.state.got;
            assert_eq!(look.decor.all(&got).iter().any(|w| matches!(w, What::Of(..))), l > 0);
            for w in look.decor.all(&got) {
                let (p, goes) = (look.decor.place(w).unwrap(), look.decor.goes(w).unwrap());
                if let Err(e) = look.decor.fits(&got, goes, &look.decor.takes(w, &got), p, Some(w)) {
                    panic!("{w:?} at level {l}: {e}");
                }
            }
        }
    }

    #[test]
    fn nothing_goes_in_front_of_a_door() {
        let g = full();
        let (d, got) = (&g.decor, Got::hall(&g.up));
        for (x, z, turn) in DOORS {
            let put = decor::Put { turn, ..decor::Put::new(Vec3::new(x, 0.0, z), 0.0) };
            assert!(d.fits(&got, Goes::Hung, &Own::Poster.is().takes(), put, None).is_err(), "{x} {z}");
            // Each is on a wall of the passage, and not in a way through.
            assert!(decor::to_wall(put.at(), &decor::HALL).is_some_and(|w| w.turn == turn), "{x} {z}");
            assert!(turn != 12 || THROUGH.iter().all(|t| x + 0.7 < t.0 || x - 0.7 > t.1), "{x}");
        }
        // Between two of them there's room for a picture.
        let put = decor::Put { turn: 0, ..decor::Put::new(Vec3::new(-3.2, 0.0, PASSAGE), 0.0) };
        assert_eq!(d.fits(&got, Goes::Hung, &Own::Poster.is().takes(), put, None), Ok(()));
    }

    #[test]
    fn you_come_out_of_the_right_door() {
        let h = look(&full(), "Somebody 1").hall.unwrap();
        let (at, yaw) = doorstep(&h, Some("Somebody 9"));
        assert!((at.x - 4.8).abs() < 1e-3 && at.z < -HALL_D - T && at.z > PASSAGE, "{at}");
        assert!((yaw.rem_euclid(2.0 * PI) - 0.0).abs() < 1e-3 || (yaw.rem_euclid(2.0 * PI) - 2.0 * PI).abs() < 1e-3, "{yaw}");
        assert_eq!(doorstep(&h, None).0.x, 0.0);
        assert!(h.doors[1].as_ref().unwrap().you && !h.doors[2].as_ref().unwrap().you);
    }

    #[test]
    fn words_are_as_wide_as_they_are_let() {
        let wide = |s: &str, tall, wide| words(s, tall, wide).attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).map(|a| a.iter().map(|p| p[0].abs()).fold(0.0, f32::max) * 2.0).unwrap();
        assert!(wide("AB", 1.0, 9.0) < 1.1);
        assert!(wide("ABCDEFGHIJKLMNOPQRST", 1.0, 5.0) < 5.2);
        let _ = Spot::ALL;
    }
}
