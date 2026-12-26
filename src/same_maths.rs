//! The same sums on every computer.
//!
//! Nobody has a copy of the map: every game works it out for itself, from one seed. Sine, cosine
//! and the like come from whatever Windows or Linux has installed, and they pick a different way
//! of working them out for different processors. The last digit isn't always the same, and one
//! digit is enough to tip a house over a line and move the street behind it. Two friends would
//! then be standing in two different towns, and a base built on one PC could have a wall through
//! it on the next.
//!
//! So the game brings its own. These have the names everything already calls, and what's in the
//! program itself is used before anything outside it.

macro_rules! ours {
    ($($t:ty: $($one:ident)*; $($two:ident)*;)*) => { $(
        $(#[unsafe(no_mangle)]
        extern "C" fn $one(x: $t) -> $t {
            libm::$one(x)
        })*
        $(#[unsafe(no_mangle)]
        extern "C" fn $two(x: $t, y: $t) -> $t {
            libm::$two(x, y)
        })*
    )* };
}

ours! {
    f32: sinf cosf tanf asinf acosf atanf sinhf coshf tanhf asinhf acoshf atanhf expf exp2f expm1f logf log2f log10f log1pf cbrtf; powf atan2f hypotf;
    f64: sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh exp exp2 expm1 log log2 log10 log1p cbrt; pow atan2 hypot;
}

/// Asked for both at once, the compiler asks for them like this.
#[unsafe(no_mangle)]
unsafe extern "C" fn sincosf(x: f32, s: *mut f32, c: *mut f32) {
    let (a, b) = libm::sincosf(x);
    unsafe { (*s, *c) = (a, b) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sincos(x: f64, s: *mut f64, c: *mut f64) {
    let (a, b) = libm::sincos(x);
    unsafe { (*s, *c) = (a, b) }
}

/// A running total of numbers, down to their last digit, for telling two computers' answers apart.
#[cfg(test)]
pub fn tally(all: impl IntoIterator<Item = f32>) -> u64 {
    all.into_iter().fold(0xcbf2_9ce4_8422_2325, |h, v| (h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box as b;

    /// What the game gets when it asks for a sine is ours, not the computer's.
    #[test]
    fn sums_are_our_own() {
        for i in 0..200_000 {
            let x = i as f32 * 0.0137 - 1300.0;
            assert_eq!(b(x).sin().to_bits(), libm::sinf(x).to_bits());
            assert_eq!(b(x).sin_cos(), libm::sincosf(x));
            assert_eq!(b(x).atan2(b(3.7)).to_bits(), libm::atan2f(x, 3.7).to_bits());
            let y = x.abs() * 0.01;
            assert_eq!(b(y).powf(b(1.7)).to_bits(), libm::powf(y, 1.7).to_bits());
            assert_eq!((-b(y)).exp().to_bits(), libm::expf(-y).to_bits());
            assert_eq!(b(x).hypot(b(y)).to_bits(), libm::hypotf(x, y).to_bits());
            assert_eq!(bevy::prelude::Vec2::from_angle(b(x)).y.to_bits(), libm::sinf(x).to_bits());
        }
    }

    /// The whole map, to the last digit, on whichever computer this is run. If you've changed the
    /// map on purpose, put the new number in. If it's only wrong somewhere else, friends there
    /// would be in a different country.
    #[test]
    fn the_map_is_the_same_everywhere() {
        let r = &*crate::region::REGION;
        let ground = crate::terrain::Terrain::generate(crate::terrain::SEED);
        let sites = tally(r.sites.iter().flat_map(|s| [s.at.x, s.at.y, s.yaw]));
        let roads = tally(r.roads.iter().flat_map(|r| r.points.iter().flat_map(|p| [p.x, p.y])));
        let hills = tally((0..250_000).map(|i| ground.height((i % 500) as f32 * 32.7 - 8170.0, (i / 500) as f32 * 32.7 - 8170.0)));
        assert_eq!([sites, roads, hills], [18060466018031434739, 6534026491415868754, 7926511838579581728], "sites, roads, hills");
    }
}
