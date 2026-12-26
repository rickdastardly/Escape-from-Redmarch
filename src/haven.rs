//! The country round the old shelter, where everybody starts. Nobody who means you harm sets foot
//! in it: there are no raids on it, nobody hostile lives in it or is sent into it, and whoever
//! chases you to its edge stops there and goes home. People with no quarrel with you come and go.

use bevy::prelude::*;

/// How far round the shelter's bunk that is. (Market Row starts at 95 metres or so, and the nearest
/// camps are further off than that.)
pub const REACH: f32 = 84.0;
/// Nobody raids a base this near it, either: they'd be fighting on the doorstep.
pub const NO_RAIDS: f32 = 160.0;
/// How long somebody you've shot from in here goes on shooting back.
pub const STUNG: f32 = 12.0;

/// Where it is. (Not there at all in tests that want a fight in the middle of the map.)
#[derive(Resource, Clone, Copy)]
pub struct Haven(pub Vec2);

impl Default for Haven {
    fn default() -> Self {
        Haven(crate::shelter::WAKE)
    }
}

impl Haven {
    /// Within it, or within `more` metres of it.
    pub fn holds(&self, p: Vec2, more: f32) -> bool {
        p.distance_squared(self.0) < (REACH + more) * (REACH + more)
    }

    /// Would this step take them into it, or further in? (They can always walk out.)
    pub fn bars(&self, from: Vec2, to: Vec2) -> bool {
        self.holds(to, 0.0) && to.distance_squared(self.0) < from.distance_squared(self.0)
    }

    /// The nearest place well outside it.
    pub fn outside(&self, p: Vec2) -> Vec2 {
        let way = (p - self.0).normalize_or(Vec2::X);
        self.0 + way * (p - self.0).length().max(REACH + 22.0)
    }
}

/// Of all you've built, what they'd raid: the most of it that stands together, well away from the
/// start. Where its middle is, and how many pieces there are.
pub fn worth_raiding(pieces: &[Vec3]) -> Option<(Vec3, usize)> {
    let away = |p: &Vec3| p.xz().distance(crate::shelter::WAKE) > NO_RAIDS;
    let mut lots: Vec<(Vec3, usize)> = Vec::new();
    for p in pieces.iter().filter(|p| away(p)) {
        match lots.iter_mut().find(|(sum, n)| (*sum / *n as f32).xz().distance(p.xz()) < 45.0) {
            Some(l) => *l = (l.0 + *p, l.1 + 1),
            None => lots.push((*p, 1)),
        }
    }
    lots.into_iter().max_by_key(|l| l.1).map(|(sum, n)| (sum / n as f32, n)).filter(|(at, _)| away(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn you_can_leave_but_they_cant_come_in() {
        let h = Haven::default();
        let edge = h.0 + Vec2::X * REACH;
        assert!(h.bars(edge + Vec2::X * 0.1, edge - Vec2::X * 0.1));
        assert!(!h.bars(edge - Vec2::X * 5.0, edge - Vec2::X * 4.0), "walking out");
        assert!(!h.bars(edge + Vec2::X * 5.0, edge + Vec2::X * 4.0), "not there yet");
        assert!(!h.holds(h.outside(h.0 + Vec2::new(3.0, 1.0)), 20.0));
    }

    /// The people you're sent to first are in it, and the places you're sent to fight aren't.
    #[test]
    fn it_covers_the_start_and_no_more() {
        let h = Haven::default();
        for p in [Vec2::new(18.0, -30.0), Vec2::new(26.0, 58.0), Vec2::new(62.0, -48.0)] {
            assert!(h.holds(p, 0.0), "{p} should be safe");
        }
        for p in [Vec2::new(-95.0, 70.0), Vec2::new(112.0, 92.0), Vec2::new(-70.0, -112.0), Vec2::new(-4.0, 96.0)] {
            assert!(!h.holds(p, 8.0), "{p} is a fight");
        }
        for r in &crate::region::REGION.homes {
            assert!(!h.holds(r.at, 0.0), "somebody lives at {}", r.at);
        }
    }

    #[test]
    fn they_only_raid_a_base_you_took_elsewhere() {
        let at = |x: f32, n: usize| (0..n).map(move |i| Vec3::new(x + i as f32, 0.0, 0.0)).collect::<Vec<_>>();
        assert!(worth_raiding(&at(5.0, 40)).is_none(), "the start");
        assert!(worth_raiding(&at(120.0, 9)).is_none(), "next door to it");
        let (mid, n) = worth_raiding(&[at(5.0, 40), at(400.0, 6), at(-900.0, 11)].concat()).unwrap();
        assert!(n == 11 && (mid.x + 895.0).abs() < 1.0, "{mid} {n}");
    }
}
