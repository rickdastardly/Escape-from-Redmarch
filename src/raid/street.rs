//! What the scavs make of you, from how you carry on when you go in as one of them. It's in
//! hundredths, and it sets how soon the next one's ready, what they've on, and whether the rest
//! leave them be.

use super::after::Kill;

/// As well thought of as anybody can be, and as badly.
pub const MOST: i16 = 600;

/// How it stands after going in as one of them, having killed these.
pub fn after(was: i16, killed: &[Kill], out: bool) -> i16 {
    let of = |k: &Kill| if k.chief { -60 } else if k.scav { -25 } else { 2 };
    let kept = out && !killed.iter().any(|k| k.scav || k.chief);
    let sum: i32 = killed.iter().map(of).sum::<i32>() + if kept { 10 } else { 0 };
    (was as i32 + sum).clamp(-(MOST as i32), MOST as i32) as i16
}

/// How long the next one's to be waited for, as a share of what it'd be.
pub fn rest(street: i16) -> f32 {
    (1.0 - street as f32 / 1000.0).clamp(0.4, 1.6)
}

/// So badly thought of that they shoot whoever you send.
pub fn hated(street: i16) -> bool {
    street <= -200
}

/// What they go in with: 0 for next to nothing, 3 for the best there is.
pub fn trusted(street: i16) -> u8 {
    match street {
        i16::MIN..0 => 0,
        0..150 => 1,
        150..400 => 2,
        _ => 3,
    }
}

/// In words.
pub fn word(street: i16) -> &'static str {
    match street {
        i16::MIN..=-200 => "They shoot you on sight",
        -199..0 => "They don't trust you",
        0..30 => "They don't know you",
        30..150 => "They know your face",
        150..400 => "They look out for you",
        _ => "You're one of theirs",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{health::Part, items::ItemId};

    #[test]
    fn turning_on_them_costs_more_than_a_few_quiet_runs() {
        let k = |scav, chief| Kill { name: "Somebody".into(), scav, chief, with: ItemId::Rifle, part: Part::Chest, far: 10.0, at: 0 };
        let quiet = after(0, &[], true);
        assert!(quiet > 0 && after(quiet, &[k(true, false)], true) < 0);
        assert!(after(0, &[k(false, false)], true) > quiet);
        assert_eq!(after(0, &[], false), 0);
        // It takes a while to get anywhere, and there's an end to it either way.
        let mut n = (0, 0i16);
        while trusted(n.1) < 3 {
            n = (n.0 + 1, after(n.1, &[], true));
        }
        assert!((20..60).contains(&n.0), "{} runs", n.0);
        let worst = (0..99).fold(0, |s, _| after(s, &[k(false, true)], true));
        assert!(worst == -MOST && hated(worst) && !hated(0));
        assert!(rest(MOST) < 0.5 && rest(-MOST) > 1.5 && rest(0) == 1.0);
        assert!([-600, -200, -199, 0, 30, 150, 400, 600].windows(2).all(|w| word(w[0]) != word(w[1]) || w[1] == 600 || w[0] == -600));
    }
}
