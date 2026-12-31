//! Talks to the game's website: the news, and your account and friends once you've logged in.
//! The patch notes are kept with the launcher too, so they're there with no connection at all.
//!
//! The password goes straight to the site and is never written down. What's kept is a pass the
//! site gives out for it, which can be called in from the account page, and it's only ever shown
//! to the site that gave it out.

use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path, time::Duration};

const KEPT: &str = include_str!("../notes.json");
/// Nothing it asks for is anywhere near this big.
const MOST: u64 = 2 << 20;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Build {
    pub build: String,
    pub date: String,
    pub title: String,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Section {
    pub name: String,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct News {
    pub id: i64,
    pub title: String,
    pub made: u64,
    #[serde(skip)]
    pub body: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Friends {
    pub friends: Vec<Friend>,
    pub asks: Vec<String>,
    pub asked: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Friend {
    pub name: String,
    pub is: String,
    pub look: Look,
}

/// What somebody chose to look like on the website. Nothing, if they haven't.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Look {
    pub face: u32,
}

/// A world to play in with friends, kept on the server.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct World {
    pub id: i64,
    pub name: String,
    pub by: String,
    pub mine: bool,
    pub people: Vec<String>,
    /// Who's in it now.
    pub inside: Vec<String>,
}

/// What the world that keeps somebody's own game is called on the server. It isn't one to share, so
/// it isn't shown with the others.
const ALONE: &str = "Single player";

impl World {
    pub fn alone(&self, who: &str) -> bool {
        self.mine && self.name == ALONE && self.people.iter().all(|p| p == who)
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Worlds {
    worlds: Vec<World>,
}

/// The pass, who it's for, and which site gave it out.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub site: String,
    pub name: String,
    token: String,
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// The six figures from an authenticator app are wanted as well.
    Two(String),
    /// The pass isn't good any more.
    Out,
    /// What to tell them.
    Said(String),
}

fn agent() -> ureq::Agent {
    // (It follows nobody: a pass is for the address it was given to, and nowhere else.)
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("game-launcher/1.0").max_redirects(0).http_status_as_error(false).build().into()
}

fn text(r: ureq::http::Response<ureq::Body>) -> Option<String> {
    let mut s = String::new();
    r.into_body().into_reader().take(MOST).read_to_string(&mut s).ok()?;
    Some(s)
}

fn get(url: &str) -> Option<String> {
    let r = agent().get(url).call().ok()?;
    (r.status() == 200).then(|| text(r))?
}

/// The website, which opens in the browser, the door beside it that the launcher and co-op use, and
/// the raids' own address, which goes to another server and has nothing to do with the other two.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub web: String,
    pub door: String,
    pub raids: String,
}

const SITE: [&str; 3] = ["https://efr.gurista.co.uk", "https://gameserver.gurista.co.uk", "https://raids.gurista.co.uk"];

/// Where it all is, if it's open. A file beside the launcher can say otherwise, a line for each.
pub fn site(at: &Path) -> Option<Site> {
    let told = std::fs::read_to_string(at).unwrap_or_default();
    let mut told = told.lines().filter_map(proper);
    let (web, door, raids) = (told.next(), told.next(), told.next());
    let web = web.unwrap_or(SITE[0].into());
    let door = door.unwrap_or(SITE[1].into());
    let raids = raids.unwrap_or(SITE[2].into());
    #[cfg(feature = "elsewhere")]
    let (web, door, raids) = std::env::var("REDMARCH_SITE").map_or((web, door, raids), |s| (s.clone(), s.clone(), s));
    get(&format!("{door}/api/me")).filter(|t| t.contains("\"name\""))?;
    Some(Site { web, door, raids })
}

/// Only a plain secure address will do: `https://name`, and nothing after it.
fn proper(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/');
    let host = s.strip_prefix("https://")?;
    (host.contains('.') && host.len() < 200 && !host.starts_with(['.', '-']) && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')).then(|| s.to_string())
}

/// The patch notes, as long as there are some. A small build may have no name of its own.
fn read_notes(t: &str) -> Option<Vec<Build>> {
    let mut n: Vec<Build> = serde_json::from_str(t).ok()?;
    for b in n.iter_mut().filter(|b| b.title.is_empty()) {
        b.title = "Fixes and touches".into();
    }
    (!n.is_empty()).then_some(n)
}

pub fn notes_kept() -> Vec<Build> {
    read_notes(KEPT).unwrap_or_default()
}

/// The newest patch notes there are, from the site.
pub fn notes(site: &str) -> Option<Vec<Build>> {
    read_notes(&get(&format!("{site}/notes.json"))?)
}

/// The announcements on the forum, newest first, with the words of the first few.
pub fn news(site: &str) -> Option<Vec<News>> {
    #[derive(Deserialize)]
    struct All {
        threads: Vec<News>,
    }
    #[derive(Deserialize)]
    struct Thread {
        posts: Vec<Post>,
    }
    #[derive(Deserialize)]
    struct Post {
        body: String,
    }
    let mut n = serde_json::from_str::<All>(&get(&format!("{site}/api/threads?board=0"))?).ok()?.threads;
    n.sort_by_key(|n| std::cmp::Reverse(n.made));
    n.truncate(6);
    for n in n.iter_mut().take(3) {
        let t = get(&format!("{site}/api/thread?id={}", n.id)).and_then(|t| serde_json::from_str::<Thread>(&t).ok());
        n.body = t.and_then(|t| t.posts.into_iter().next()).map_or(String::new(), |p| p.body);
    }
    Some(n)
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    error: String,
    two: bool,
    token: String,
    name: String,
}

const NOBODY: &str = "Couldn't get through to the website. Check your connection and try again.";

pub fn log_in(site: &str, name: &str, password: &str, code: &str) -> Result<Pass, Trouble> {
    let body = serde_json::json!({ "name": name.trim(), "password": password, "code": code.trim(), "launcher": true });
    let r = agent().post(format!("{site}/api/login")).content_type("application/json").send(body.to_string()).map_err(|_| Trouble::Said(NOBODY.into()))?;
    let ok = r.status() == 200;
    let a: Answer = text(r).and_then(|t| serde_json::from_str(&t).ok()).ok_or(Trouble::Said(NOBODY.into()))?;
    match a {
        a if ok && !a.token.is_empty() => Ok(Pass { site: site.into(), name: a.name, token: a.token }),
        a if a.two => Err(Trouble::Two(a.error)),
        a if a.error.is_empty() => Err(Trouble::Said(NOBODY.into())),
        a => Err(Trouble::Said(a.error)),
    }
}

impl Pass {
    fn ask(&self, what: &str, say: Option<serde_json::Value>) -> Result<String, Trouble> {
        let (url, pass) = (format!("{}/api/{what}", self.site), format!("Bearer {}", self.token));
        let r = match say {
            Some(s) => agent().post(url).header("authorization", pass).content_type("application/json").send(s.to_string()),
            None => agent().get(url).header("authorization", pass).call(),
        };
        let r = r.map_err(|_| Trouble::Said(NOBODY.into()))?;
        let code = r.status().as_u16();
        let t = text(r).ok_or(Trouble::Said(NOBODY.into()))?;
        match code {
            200 => Ok(t),
            401 => Err(Trouble::Out),
            _ => Err(Trouble::Said(serde_json::from_str::<Answer>(&t).ok().map(|a| a.error).filter(|e| !e.is_empty()).unwrap_or(NOBODY.into()))),
        }
    }

    /// "Still here", and how everybody else is.
    pub fn here(&self, playing: bool) -> Result<Friends, Trouble> {
        self.ask("here", Some(serde_json::json!({ "playing": playing })))?;
        serde_json::from_str(&self.ask("friends", None)?).map_err(|_| Trouble::Said(NOBODY.into()))
    }

    /// The face you picked, and whether you're the owner.
    pub fn me(&self) -> Option<(u32, bool)> {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Me {
            look: Look,
            /// 0 anybody, 1 a moderator, 2 the owner.
            role: u32,
        }
        serde_json::from_str::<Me>(&self.ask("me", None).ok()?).ok().map(|m| (m.look.face, m.role == 2))
    }

    /// Ask to be friends, say yes, say no, or part: "friend" or "unfriend".
    pub fn friend(&self, what: &str, name: &str) -> Result<(), Trouble> {
        self.ask(what, Some(serde_json::json!({ "name": name.trim() }))).map(drop)
    }

    pub fn worlds(&self) -> Result<Vec<World>, Trouble> {
        serde_json::from_str::<Worlds>(&self.ask("worlds", None)?).map(|w| w.worlds).map_err(|_| Trouble::Said(NOBODY.into()))
    }

    /// "make" one, "ask" a friend in, put somebody "out" (or yourself, with no name), or "drop" it.
    pub fn world(&self, what: &str, id: i64, name: &str) -> Result<(), Trouble> {
        self.ask(&format!("world/{what}"), Some(serde_json::json!({ "id": id, "name": name.trim() }))).map(drop)
    }

    /// Somewhere to keep the game they play on their own, made if there isn't one yet. (It's always
    /// the oldest, should there ever be two, so every computer picks the same.)
    pub fn alone(&self, worlds: &mut Vec<World>) -> Result<i64, Trouble> {
        let own = |w: &[World]| w.iter().filter(|w| w.alone(&self.name)).map(|w| w.id).min();
        if let Some(id) = own(worlds) {
            return Ok(id);
        }
        self.world("make", 0, ALONE)?;
        *worlds = self.worlds()?;
        own(worlds).ok_or(Trouble::Said(NOBODY.into()))
    }

    /// Where the game they play on their own is kept. It's the same line as a shared world's.
    pub fn way_home(&self, world: i64) -> (&'static str, String) {
        let [line, ..] = self.way_in(world);
        ("REDMARCH_SOLO", line.1)
    }

    /// Where the game goes to play in a world, and what it shows at the door.
    pub fn way_in(&self, world: i64) -> [(&'static str, String); 3] {
        let door = self.site.replacen("http", "ws", 1);
        [("REDMARCH_LINE", format!("{door}/play?world={world}")), ("REDMARCH_PASS", self.token.clone()), ("REDMARCH_WORLD", world.to_string())]
    }

    /// Where the raids are, for the Online button on the game's menu. Until they're open only the
    /// owner's shown it. (Saying so gets nobody in: the server looks for itself.)
    pub fn way_out(&self, raids: &str, owner: bool) -> [(&'static str, String); 3] {
        [("REDMARCH_OWNER", u8::from(owner).to_string()), ("REDMARCH_RAIDS", format!("{}/raid", raids.replacen("http", "ws", 1))), ("REDMARCH_PASS", self.token.clone())]
    }

    /// Hand the pass back, so that it's no use to anybody.
    pub fn leave(&self) {
        _ = self.ask("logout", Some(serde_json::json!({})));
    }

    pub fn read(at: &Path) -> Option<Self> {
        let kept = std::fs::read(at).ok()?;
        serde_json::from_slice(&crate::pc::unseal(&kept)?).ok()
    }

    /// Kept so that only this person on this computer can read it.
    pub fn write(&self, at: &Path) {
        if let Some(d) = at.parent() {
            _ = std::fs::create_dir_all(d);
        }
        if let Some(b) = serde_json::to_vec(self).ok().and_then(|b| crate::pc::seal(&b)) {
            _ = std::fs::write(at, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_secure_address_will_do() {
        assert_eq!(proper("https://redmarch.example.net/\n").as_deref(), Some("https://redmarch.example.net"));
        for no in ["", "http://redmarch.example.net", "https://", "https://localhost", "https://a.b@c.d", "https://a.b/path", "https://a.b:99", "https://a.b?x", "<html>https://a.b", "https://.a.b", "404: Not Found"] {
            assert_eq!(proper(no), None, "{no}");
        }
    }

    #[test]
    fn the_notes_that_come_with_it_can_be_read() {
        let n = notes_kept();
        assert!(n.len() > 20 && n.iter().all(|b| !b.title.is_empty() && !b.sections.is_empty()));
    }

    #[test]
    fn the_way_into_a_world_is_as_safe_as_the_site() {
        let p = Pass { site: "https://a.b".into(), name: "Somebody".into(), token: "secret".into() };
        let [line, pass, world] = p.way_in(7);
        assert_eq!((line.1.as_str(), pass.1.as_str(), world.1.as_str()), ("wss://a.b/play?world=7", "secret", "7"));
        assert!(!line.1.contains("secret"));
    }

    #[test]
    fn your_own_game_has_a_world_to_itself() {
        let p = Pass { site: "https://a.b".into(), name: "Somebody".into(), token: "secret".into() };
        let w = |id, name: &str, mine, people: &[&str]| World { id, name: name.into(), mine, people: people.iter().map(|p| p.to_string()).collect(), ..Default::default() };
        let mut all = vec![w(9, ALONE, true, &["Somebody"]), w(4, ALONE, true, &["Somebody", "Ann"]), w(3, ALONE, false, &["Ann", "Somebody"]), w(2, "Ours", true, &["Somebody"]), w(7, ALONE, true, &["Somebody"])];
        assert_eq!(p.alone(&mut all), Ok(7));
        assert_eq!(p.way_home(7), ("REDMARCH_SOLO", "wss://a.b/play?world=7".to_string()));
    }

    /// Against the real server, at `REDMARCH_SITE`, with the name and password of an account there.
    /// Says where its game is, for the game's own test (save/solo.rs).
    #[test]
    #[ignore]
    fn the_real_server() {
        let get = |k| std::env::var(k).unwrap();
        let p = log_in(&get("REDMARCH_SITE"), &get("REDMARCH_NAME"), &get("REDMARCH_WORD"), "").unwrap_or_else(|e| panic!("{e:?}"));
        let mut w = p.worlds().unwrap();
        let id = p.alone(&mut w).unwrap();
        assert!(w.iter().any(|w| w.id == id && w.alone(&p.name)));
        assert_eq!(p.alone(&mut p.worlds().unwrap()), Ok(id), "only the one's ever made");
        // Six worlds is all anybody can have. (Older servers count this one.)
        while p.world("make", 0, "Another").is_ok() {}
        let mut others: Vec<World> = p.worlds().unwrap().into_iter().filter(|w| !w.alone(&p.name)).collect();
        assert!(others.len() >= 5);
        others.retain(|w| p.world("drop", w.id, "").is_err());
        assert!(others.is_empty());
        println!("REDMARCH_SOLO={}\nREDMARCH_PASS={}", p.way_home(id).1, p.token);
    }

    #[test]
    fn the_way_to_the_raids_is_as_safe_as_the_site() {
        let p = Pass { site: "https://a.b".into(), name: "Somebody".into(), token: "secret".into() };
        let [owner, raids, pass] = p.way_out("https://raids.b", true);
        assert_eq!((owner.1.as_str(), p.way_out("https://raids.b", false)[0].1.as_str()), ("1", "0"));
        assert_eq!((raids.1.as_str(), pass.1.as_str()), ("wss://raids.b/raid", "secret"));
        // Co-op and the game you play alone go where they always did.
        assert!(p.way_in(7)[0].1.starts_with("wss://a.b/") && p.way_home(7).1.starts_with("wss://a.b/"));
        assert!(SITE.iter().all(|s| proper(s).as_deref() == Some(*s)) && SITE[1] != SITE[2]);
    }

    #[test]
    fn a_pass_is_kept_and_read_back() {
        let at = std::env::temp_dir().join(format!("redmarch-pass-{}", std::process::id()));
        let p = Pass { site: "https://a.b".into(), name: "Somebody".into(), token: "secret".into() };
        p.write(&at);
        assert!(Pass::read(&at) == Some(p));
        std::fs::write(&at, b"rubbish").unwrap();
        assert!(Pass::read(&at).is_none());
        std::fs::remove_file(at).unwrap();
    }
}
