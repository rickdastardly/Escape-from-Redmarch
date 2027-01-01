//! Friends: who you know, the squad you're going in with, and what's said between you. The server
//! keeps all of it (server/referee/mates.rs). This is what your game's told, and what it can ask for.

use super::{guild::Here, rules::As};
use serde::{Deserialize, Serialize};

/// The most of each: friends, people in a squad, people you're not to hear from.
pub const FRIENDS: usize = 60;
pub const SQUAD: usize = 5;
pub const SHUT: usize = 60;
/// The longest thing anybody can say, and how much of what's been said is kept.
pub const LONGEST: usize = 160;
pub const KEPT: usize = 40;

/// Who's hearing it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum With {
    Squad,
    Guild,
    /// A friend, by name.
    One(String),
}

/// Something asked for. People go by their names.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Do {
    /// Ask somebody to be friends.
    Ask(String),
    /// Yes or no to somebody who's asked you.
    Answer(String, bool),
    /// Not friends any more.
    Drop(String),
    /// Hear nothing from somebody, or hear from them again.
    Shut(String, bool),
    /// Ask somebody into your squad.
    Bring(String),
    /// Yes or no to somebody who's asked you into theirs.
    Join(String, bool),
    Leave,
    Out(String),
    /// Ready to go in when whoever's leading does.
    Ready(bool),
    /// Where you're thinking of taking them, and as whom.
    Where(u8, As),
    Say(With, String),
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Friend {
    pub name: String,
    pub level: u8,
    pub here: Here,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Mate {
    pub name: String,
    pub level: u8,
    pub here: Here,
    pub ready: bool,
}

/// What's known about them here.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub friends: Vec<Friend>,
    /// Who'd like to be, and who you've asked.
    pub asking: Vec<String>,
    pub asked: Vec<String>,
    /// Whoever's in your squad, you too, and whoever's leading it first. Nobody, if you're not in one.
    pub squad: Vec<Mate>,
    /// Where it's going, and as whom, once whoever's leading has picked.
    pub to: Option<(u8, As)>,
    /// Who else has been asked into it, and who's asked you into theirs.
    pub brought: Vec<String>,
    pub invites: Vec<String>,
    pub shut: Vec<String>,
}

/// Something somebody said.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Said {
    pub with: With,
    pub from: String,
    pub words: String,
    pub at: u64,
}

impl Mine {
    /// You're the one who says where it's going, or there's no squad.
    pub fn leads(&self, me: &str) -> bool {
        self.squad.first().is_none_or(|m| m.name == me)
    }

    /// How many of the rest of it are ready, out of how many.
    pub fn ready(&self) -> (usize, usize) {
        let rest = self.squad.iter().skip(1);
        (rest.clone().filter(|m| m.ready).count(), rest.count())
    }

    /// So many people waiting for an answer.
    pub fn waiting(&self) -> usize {
        self.asking.len() + self.invites.len()
    }
}

/// What somebody typed, as it'll be said. Nothing, if that's what it comes to.
pub fn tidy(words: &str) -> Option<String> {
    let s: String = words.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(LONGEST).collect();
    (!s.trim().is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_somebody_says_is_tidied_up() {
        assert_eq!(tidy("  meet   at the\nchurch\u{7}").as_deref(), Some("meet at the church"));
        assert_eq!((tidy(" \n\t"), tidy("\u{0}")), (None, None));
        assert_eq!(tidy(&"é".repeat(500)).unwrap().chars().count(), LONGEST);
    }
}
