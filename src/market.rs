//! Market places, out on the main roads between the towns: a yard to park in, a row of stalls, and
//! somebody behind each who deals in one kind of thing. Nobody fights there. What each market's
//! short of changes every morning, and they pay well over the odds for it, so what's worth hauling
//! where is worth knowing. (What changes hands, and the screen it does it on, is trade.rs.)

use crate::{
    Interact, Interactable,
    items::Category,
    landmarks::{Finish, bar, bx, tilted},
    mason::Builder,
    player::Player,
    region::{Place, PlaceKind, REGION, SpotKind},
    terrain::Terrain,
    town::Spot,
};
use bevy::prelude::*;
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
            Line::Medicine => matches!(c, Medical | Helmet | Rig),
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
    Vec2::new((i as f32 - 2.0) * 9.6, -1.5 + (i as f32 - 2.0).abs() * -1.1)
}

/// Half a market's size.
pub const HALF: Vec2 = Vec2::new(31.0, 27.0);

/// Somebody behind a stall.
pub struct Holder {
    pub name: String,
    pub line: Line,
    /// Which market, by its place in `markets()`.
    pub market: usize,
    face: &'static str,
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

/// One stall: a counter with goods on it, shelves behind, a canvas roof, and what it sells painted
/// on a board along the front.
pub fn stall(b: &mut Builder, o: &Spot, line: Line, rng: &mut StdRng) {
    let k = b.kit;
    let wood: Finish = (k.boards.clone(), 1.7);
    let canvas: Finish = (k.awnings[line as usize % k.awnings.len()].clone(), 0.9);
    let (w, d) = (4.2f32, 3.4f32);
    // The deck it stands on, and four posts.
    bx(b, o, [0.0, 0.0, d * 0.5], [w + 0.3, 0.16, d + 0.2], &wood, true);
    for sx in [-1.0f32, 1.0] {
        bx(b, o, [sx * w * 0.5, 1.4, 0.05], [0.11, 2.8, 0.11], &wood, true);
        bx(b, o, [sx * w * 0.5, 1.2, d], [0.11, 2.4, 0.11], &wood, true);
        bar(b, o, Vec3::new(sx * w * 0.5, 2.1, 0.05), Vec3::new(sx * (w * 0.5 - 0.6), 2.72, 0.05), 0.07, &wood);
        // Its sides, boarded half way up.
        for q in 0..5 {
            bx(b, o, [sx * w * 0.5, 0.26 + q as f32 * 0.24, d * 0.5 + 0.5], [0.03, 0.22, d - 1.1], &wood, false);
        }
        b.solid(o.at(sx * w * 0.5, 0.7, d * 0.5 + 0.5), Vec3::new(0.05, 0.65, d * 0.5 - 0.55), o.yaw);
    }
    // The canvas, out over whoever's buying.
    let (front, back) = (Vec2::new(-1.05, 2.42), Vec2::new(d + 0.25, 2.62));
    let ridge = Vec2::new(0.9, 3.12);
    for (a, c) in [(front, ridge), (ridge, back)] {
        let (long, tilt) = (a.distance(c), (c.y - a.y).atan2(c.x - a.x));
        tilted(b, o, [0.0, (a.y + c.y) * 0.5, (a.x + c.x) * 0.5], Quat::from_rotation_x(-tilt), [w + 0.7, 0.035, long], &canvas);
    }
    bx(b, o, [0.0, 2.29, -1.06], [w + 0.7, 0.27, 0.02], &canvas, false);
    for sx in [-1.0f32, 1.0] {
        bar(b, o, Vec3::new(sx * w * 0.5, 2.0, 0.0), Vec3::new(sx * w * 0.5, 2.4, -1.0), 0.05, &wood);
    }
    // The counter.
    for q in 0..5 {
        bx(b, o, [0.0, 0.18 + q as f32 * 0.17, 0.2], [w - 0.15, 0.155, 0.04], &wood, false);
    }
    bx(b, o, [0.0, 1.0, 0.45], [w - 0.05, 0.06, 0.78], &wood, false);
    b.solid(o.at(0.0, 0.52, 0.45), Vec3::new(w * 0.5 - 0.03, 0.52, 0.39), o.yaw);
    if b.shell {
        return;
    }
    // The goods. What's on the counter leaves room to lean on it in the middle.
    let (top, behind): (&[&str], &[&'static str]) = match line {
        Line::Guns => (&["toolbox", "box", "crate"], &["box", "toolbox", "crate", "jerrycan"]),
        Line::Food => (&["tomatoes", "beans", "milk", "sardines", "crate"], &["milk", "tomatoes", "beans", "sardines", "crate"]),
        Line::Medicine => (&["medbox", "box", "medbox"], &["medbox", "box", "box"]),
        Line::Scrap => (&["toolbox", "rusty_can", "jerrycan"], &["toolbox", "jerrycan", "gas", "box", "rusty_can"]),
        Line::Curios => (&["suitcase", "box", "till"], &["suitcase", "box", "box"]),
    };
    let small = matches!(line, Line::Food);
    for side in [-1.0f32, 1.0] {
        let mut x = 0.62f32;
        while x < w * 0.5 - 0.3 {
            let name = *top.choose_with(rng);
            let size = k.props[name].size;
            for r in 0..if small && name != "crate" { 4 } else { 1 } {
                for s in 0..if small && name != "crate" { rng.random_range(1..3) } else { 1 } {
                    b.decor(name, o.at(side * (x + size.x * 0.5), 1.032 + s as f32 * size.y, if small && name != "crate" { 0.22 + r as f32 * (size.z + 0.015) } else { 0.45 }), o.rot * Quat::from_rotation_y(rng.random_range(-0.12..0.12)), if size.x.max(size.z) > 0.62 { 0.62 / size.x.max(size.z) } else { 1.0 });
                }
            }
            x += size.x.min(0.62) + rng.random_range(0.03..0.12);
        }
    }
    for side in [-1.0f32, 1.0] {
        let at = o.at(side * 1.02, 0.08, d - 0.3);
        b.place("shelves", at, o.yaw + PI, None, rng);
        crate::street::stock(b, at, o.yaw + PI, behind, 0.95, rng);
    }
    if line == Line::Guns {
        b.place("weapon_crate", o.at(-w * 0.5 - 0.9, 0.0, 1.0), o.yaw + PI * 0.5, None, rng);
    }
    if line == Line::Scrap {
        crate::street::crate_stack(b, o.at(w * 0.5 + 0.9, 0.0, 0.9), o.yaw + 0.2, rng);
        b.place("barrel", o.at(-w * 0.5 - 0.7, 0.0, 0.6), o.yaw, None, rng);
    }
    if let Some(sign) = k.signs.get(match line {
        Line::Guns => "stall_guns",
        Line::Food => "stall_food",
        Line::Medicine => "stall_medicine",
        Line::Scrap => "stall_scrap",
        Line::Curios => "stall_curios",
    }) {
        let board = Transform::from_translation(o.at(0.0, 2.33, -1.125)).with_rotation(o.rot * Quat::from_rotation_y(PI));
        bx(b, o, [0.0, 2.33, -1.095], [4.5, 0.42, 0.045], &wood, false);
        b.piece(&Rectangle::new(4.38, 0.365).mesh().build().with_generated_tangents().expect("a plane has UVs"), board, sign.clone(), false);
    }
}

trait Pick<T> {
    fn choose_with(&self, rng: &mut StdRng) -> &T;
}

impl<T> Pick<T> for [T] {
    fn choose_with(&self, rng: &mut StdRng) -> &T {
        &self[rng.random_range(0..self.len())]
    }
}

// --- the people ---------------------------------------------------------------------------------

pub struct MarketPlugin;

impl Plugin for MarketPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (come_and_go, idle));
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
        commands.spawn((Name::new(h.name.clone()), Stallholder { who: i, rigged: false }, crate::story::Idler, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(h.yaw)), Visibility::default())).with_children(|c| {
            c.spawn((WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", h.face)))), Transform::from_rotation(Quat::from_rotation_y(PI))));
            c.spawn((Counter(i), Transform::from_xyz(0.0, 1.0, -0.35), Visibility::default(), Interactable { kind: Interact::Talk, label: format!("Trade with {} ({})", h.name, h.line.was()), radius: 0.95 }));
        });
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
