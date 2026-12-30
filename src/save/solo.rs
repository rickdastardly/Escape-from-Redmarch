//! Your own game, which is kept on the server and nowhere else.
//!
//! The launcher hands over a world on the server that's only yours. The game comes down from there
//! before you start, and every save goes back up. If the line drops while you're playing you play
//! on, and the last save goes up when it's back. With no account, or no way through, there's no
//! game to play, and the menu says why.
//!
//! Up to demo build 34 it was a file, `saves/holdout.ron`. The first time there's a line that's
//! sent up, and the file goes once the server has it. If there's a game up there already, the one
//! that's further along is the one you play, and the other's put in `saves/older`.

use super::{Held, Kept, Part, SaveFile, VERSION, clear, latest, now, unpack};
use crate::{
    Notify,
    line::{Call, Heard, Line, Say},
    menu::Menu,
};
use bevy::prelude::*;
use std::{
    collections::VecDeque,
    path::Path,
    time::{Duration, Instant},
};

/// How long the menu says it's asking before it says it can't get through.
const WAIT: f32 = 10.0;
/// The server turns down a save that comes less than four seconds after the last, so there's this
/// long between them, from when it answered. One it turned down is tried again after longer.
pub(super) const APART: f32 = 4.2;
const AGAIN: f32 = 15.0;

/// What came down the line, put together. An error if it's there but can't be read, which most
/// likely means a newer build of the game saved it.
pub(super) fn read_there(world: &[u8], own: &[u8]) -> Result<Option<SaveFile>, String> {
    if world.is_empty() && own.is_empty() {
        return Ok(None);
    }
    let part = |b: &[u8]| -> Result<Part, String> { unpack(b).ok_or_else(|| "half of it can't be read".into()) };
    let mut all = part(world)?;
    all.extend(part(own)?);
    let f: SaveFile = serde_json::from_value(all.into()).map_err(|e| e.to_string())?;
    if f.version != VERSION { Err(format!("it's version {}", f.version)) } else { Ok(Some(f)) }
}

fn far(f: &SaveFile) -> f32 {
    f.day as f32 + f.time_of_day
}

/// Somewhere for a game that isn't going to be played on.
fn aside(path: &str, day: u32) -> Result<String, String> {
    let dir = Path::new(path).with_file_name("older");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    (1..).map(|n| dir.join(format!("day{day}-{n}.ron"))).find(|p| !p.exists()).map(|p| p.to_string_lossy().into_owned()).ok_or("nowhere to put it".into())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Standing {
    /// Not heard from yet.
    Asking,
    There,
    /// Not to be reached just now. It's still trying.
    Away,
    /// It's no use trying, and why.
    Off(String),
}

const ODD: &str = "Your game on the server was saved by another version of Escape from Redmarch. Update the game to play it.";
const ELSEWHERE: &str = "Your game's been played on another computer since, so nothing's being saved here. Quit and start again to pick it up.";
const TAKEN: &str = "You're playing on another computer now, so nothing's being saved here. Quit and start again to come back to it.";
const STUCK: &str = "Two different games were found, and one couldn't be put by. There may be no room on the disk.";

/// There's only one of these when the launcher said where your game is.
#[derive(Resource)]
pub struct Solo {
    line: Line,
    /// Where it was kept before.
    path: String,
    standing: Standing,
    /// Which save the server has, as far as is known.
    agreed: u64,
    /// Sent since, with no word back. They may be there or not.
    tried: Vec<u64>,
    /// Saves on their way: which, and whether it's the world or you.
    going: VecDeque<(u64, bool)>,
    /// One half of the last was turned down.
    refused: bool,
    /// Not to send another before this.
    next: Option<Instant>,
    since: Option<Instant>,
}

impl Solo {
    pub fn asked() -> Option<Self> {
        Some(Self::new(Line::open(Call::solo()?), super::SAVE_FILE.into()))
    }

    fn new(line: Line, path: String) -> Self {
        Self { line, path, standing: Standing::Asking, agreed: 0, tried: Vec::new(), going: default(), refused: false, next: None, since: None }
    }

    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    /// Whether a save's yet to get there.
    pub(super) fn owes(&self, last: Option<&Held>) -> bool {
        last.is_some_and(|h| h.saved != 0 && h.saved != self.agreed)
    }

    /// Send the last save up, if it isn't there, there's a line, and it's not too soon.
    fn send(&mut self, last: Option<&Held>) {
        let Some(h) = last.filter(|h| self.owes(Some(h))) else { return };
        if self.standing != Standing::There || self.busy() || self.next.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let Some((world, own)) = h.halves() else { return };
        self.tried.push(h.saved);
        self.line.say(Say::World(world.clone()));
        self.line.say(Say::Own(own.clone()));
        self.going.extend([(h.saved, true), (h.saved, false)]);
    }

    fn busy(&self) -> bool {
        !self.going.is_empty()
    }

    /// The server says a half got there, or didn't. Once it's answered for both, whether the whole
    /// of it did.
    fn answered(&mut self, ok: bool, world: bool) -> Option<bool> {
        while let Some((saved, w)) = self.going.pop_front() {
            if w {
                self.refused = false;
            }
            if w == world {
                self.refused |= !ok;
                if w {
                    return None;
                }
                self.next = Some(Instant::now() + Duration::from_secs_f32(if self.refused { AGAIN } else { APART }));
                if self.refused {
                    return Some(false);
                }
                self.agreed = saved;
                self.tried.retain(|t| *t > saved);
                // It's safe up there, so there's no more use for the one that was here.
                clear(&self.path);
                return Some(true);
            }
            self.refused = true;
        }
        None
    }

    /// The server's game has come down. `begun` if you're already playing, when it's too late to
    /// swap one for the other. Says what to tell you, if anything.
    fn arrived(&mut self, world: Vec<u8>, own: Vec<u8>, begun: bool, last: &mut Option<Held>) -> Result<Option<String>, &'static str> {
        let there = read_there(&world, &own).map_err(|e| {
            warn!("the game on the server can't be read: {e}");
            ODD
        })?;
        let saved = there.as_ref().map(|t| t.saved);
        self.standing = Standing::There;
        self.going.clear();
        // (It counts afresh for each line.)
        self.next = None;
        if begun {
            // The line's back. Unless it's been played somewhere else, what's here is newer.
            if saved.is_some_and(|s| s != self.agreed && !self.tried.contains(&s)) {
                return Err(ELSEWHERE);
            }
            self.agreed = saved.unwrap_or(0);
            return Ok(None);
        }
        self.agreed = saved.unwrap_or(0);
        let here = latest(&self.path).ok();
        let (said, ours) = match (&here, &there) {
            (Some(h), Some(t)) if far(h) > far(t) => {
                let put = aside(&self.path, t.day).and_then(|to| std::fs::write(to, ron::to_string(t).map_err(|e| e.to_string())?).map_err(|e| e.to_string()));
                put.map_err(|e| {
                    warn!("couldn't put the server's game by: {e}");
                    STUCK
                })?;
                (Some("The game on this PC was further along than the one on the server, so that's the one you'll play. The other is in the saves folder, under older."), true)
            }
            (Some(h), Some(t)) if far(h) < far(t) => {
                let from = if Path::new(&self.path).exists() && super::read(&self.path).is_ok() { self.path.clone() } else { format!("{}.bak", self.path) };
                match aside(&self.path, h.day).and_then(|to| std::fs::rename(from, to).map_err(|e| e.to_string())) {
                    Ok(()) => clear(&self.path),
                    Err(e) => warn!("couldn't put the old game by: {e}"),
                }
                (Some("Your game on the server is further along than the one on this PC, so that's the one you'll play. The other is in the saves folder, under older."), false)
            }
            (Some(_), Some(_)) => {
                clear(&self.path);
                (None, false)
            }
            (h, _) => (None, h.is_some()),
        };
        if let (true, Some(mut h)) = (ours, here) {
            // One from an old build has to be loaded and saved again before it can go up.
            let modern = h.wide && !h.practice.is_empty();
            h.saved = if modern { now() } else { 0 };
            let held = if modern { Held::pack(&h) } else { Held::old(&h) };
            match held {
                Ok(held) => *last = Some(held),
                Err(e) => {
                    warn!("the game on this PC can't be sent: {e}");
                    return Err(ODD);
                }
            }
        } else {
            *last = there.map(|t| Held { saved: t.saved, data: super::Data::Packed(world, own) });
        }
        Ok(said.map(Into::into))
    }
}

/// Everything the server has to say about it.
pub fn attend(solo: Option<ResMut<Solo>>, mut kept: ResMut<Kept>, mut menu: ResMut<Menu>, mut notify: MessageWriter<Notify>) {
    let Some(mut solo) = solo else { return };
    let was = solo.standing.clone();
    for h in solo.line.hear() {
        match h {
            _ if matches!(solo.standing, Standing::Off(_)) => {}
            Heard::In { world, own } => match solo.arrived(world, own, kept.playing || menu.under_way(), &mut kept.last) {
                Ok(said) => {
                    if let Some(s) = said {
                        info!("{s}");
                        notify.write(Notify(s));
                    }
                    menu.touch();
                }
                Err(e) => {
                    solo.standing = Standing::Off(e.into());
                    notify.write(Notify(e.into()));
                }
            },
            Heard::Saved { ok, world } => match solo.answered(ok, world) {
                // (Not if there's been another since.)
                Some(true) if !solo.owes(kept.last.as_ref()) => {
                    if let Some(s) = kept.say.take() {
                        notify.write(Notify(s.into()));
                    }
                }
                Some(false) => {
                    warn!("the server wouldn't take a save");
                    notify.write(Notify("NOT SAVED YET. The server wouldn't take it. Trying again".into()));
                }
                _ => {}
            },
            Heard::Lost => {
                solo.going.clear();
                if solo.standing == Standing::There && kept.playing {
                    notify.write(Notify("Lost touch with the server. Nothing's saved until it's back".into()));
                }
                // (Until it's had its chance, the menu still says it's asking.)
                if solo.standing != Standing::Asking {
                    solo.standing = Standing::Away;
                }
            }
            Heard::Shut(why) => {
                warn!("no more saving on the server: {why}");
                solo.going.clear();
                // What the server says to one that's been taken over from.
                let why = if why.starts_with("You've left") { TAKEN.into() } else { why };
                notify.write(Notify(why.clone()));
                solo.standing = Standing::Off(why);
            }
            _ => {}
        }
    }
    solo.send(kept.last.as_ref());
    if solo.standing == Standing::Asking && solo.since.get_or_insert_with(Instant::now).elapsed().as_secs_f32() > WAIT {
        solo.standing = Standing::Away;
    }
    if solo.standing != was {
        menu.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        net::TcpListener,
        sync::{Arc, Mutex},
    };
    use tungstenite::Message;

    fn game(day: u32, saved: u64) -> SaveFile {
        let text = r#"(version: 1, day: 4, time_of_day: 0.5, wide: true, practice: {"Endurance": 1.0},
            player: (pos: (1.0, 2.0, 3.0), yaw: 0.5, pitch: 0.0, health: 64.0, energy: 50.0, hydration: 40.0),
            spawn: (0.0, 5.0, 4.0), inventory: (pockets: (w: 4, h: 1, items: []), rig: None, backpack: None, hands: None), structures: [], tasks: [], tracked: None)"#;
        SaveFile { day, saved, ..ron::from_str(text).unwrap() }
    }

    struct Folder(std::path::PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let d = std::env::temp_dir().join(format!("redmarch-solo-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Self(d)
        }
        fn path(&self) -> String {
            self.0.join("holdout.ron").to_string_lossy().into_owned()
        }
        /// A game as demo build 34 left it, spare and all.
        fn old(&self, f: &SaveFile) {
            for end in ["", ".bak"] {
                std::fs::write(self.path() + end, ron::to_string(f).unwrap()).unwrap();
            }
        }
        fn files(&self) -> Vec<String> {
            let mut all: Vec<String> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        }
        fn older(&self) -> Vec<u32> {
            std::fs::read_dir(self.0.join("older")).map_or(vec![], |d| d.map(|e| super::super::read(e.unwrap().path().to_str().unwrap()).unwrap().day).collect())
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A stand-in for the server: what it holds, whether it's answering, and who's connected.
    #[derive(Clone, Default)]
    struct Server(Arc<Mutex<(Vec<u8>, Vec<u8>, bool, Vec<std::net::TcpStream>)>>);

    impl Server {
        fn open() -> (Call, Self) {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let at = l.local_addr().unwrap();
            let me = Self::default();
            let h = me.clone();
            std::thread::spawn(move || {
                for s in l.incoming() {
                    let (h, s) = (h.clone(), s.unwrap());
                    if h.0.lock().unwrap().2 {
                        continue;
                    }
                    h.0.lock().unwrap().3.push(s.try_clone().unwrap());
                    std::thread::spawn(move || {
                        let Ok(mut s) = tungstenite::accept(s) else { return };
                        let (w, o) = { let k = h.0.lock().unwrap(); (k.0.clone(), k.1.clone()) };
                        _ = s.send(Message::Binary([vec![10], w].concat().into()));
                        _ = s.send(Message::Binary([vec![11], o].concat().into()));
                        let mut wrote = [None::<Instant>; 2];
                        while let Ok(m) = s.read() {
                            let Message::Binary(b) = m else { continue };
                            // As the real one does.
                            let w = &mut wrote[usize::from(b[0] - 10)];
                            if w.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
                                _ = s.send(Message::Text(format!(r#"{{"saved":false,"what":{}}}"#, b[0]).into()));
                                continue;
                            }
                            *w = Some(Instant::now());
                            match b[0] {
                                10 => h.0.lock().unwrap().0 = b[1..].to_vec(),
                                _ => h.0.lock().unwrap().1 = b[1..].to_vec(),
                            }
                            _ = s.send(Message::Text(format!(r#"{{"saved":true,"what":{}}}"#, b[0]).into()));
                        }
                    });
                }
            });
            (Call::new(format!("ws://{at}/play?world=1"), "secret".into(), "1".into()).unwrap(), me)
        }
        fn down(&self, down: bool) {
            let mut k = self.0.lock().unwrap();
            k.2 = down;
            k.3.drain(..).for_each(|s| _ = s.shutdown(std::net::Shutdown::Both));
        }
        fn put(&self, f: &SaveFile) {
            let h = Held::pack(f).unwrap();
            let (w, o) = h.halves().unwrap();
            let mut k = self.0.lock().unwrap();
            (k.0, k.1) = (w.clone(), o.clone());
        }
        fn day(&self) -> Option<u32> {
            let k = self.0.lock().unwrap();
            read_there(&k.0, &k.1).unwrap().map(|f| f.day)
        }
    }

    fn app(f: &Folder, call: &Call) -> App {
        let mut menu = Menu::playing();
        menu.back_out(crate::menu::Screen::Main);
        let mut app = App::new();
        app.add_message::<Notify>().insert_resource(menu).init_resource::<Kept>();
        app.insert_resource(Solo::new(Line::open(call.clone()), f.path())).add_systems(Update, attend);
        app
    }

    fn until(app: &mut App, what: &str, ok: impl Fn(&Solo) -> bool) {
        for _ in 0..1500 {
            app.update();
            if ok(app.world().resource::<Solo>()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never {what}");
    }

    fn day(app: &App) -> Option<u32> {
        app.world().resource::<Kept>().last.as_ref().map(|h| h.open().unwrap().day)
    }

    fn save(app: &mut App, f: &SaveFile) {
        app.world_mut().resource_scope(|_, mut kept: Mut<Kept>| {
            kept.playing = true;
            kept.last = Some(Held::pack(f).unwrap());
        });
    }

    /// One computer, then another, and nothing left behind on either.
    #[test]
    fn your_game_goes_with_you() {
        let ((call, server), a, b) = (Server::open(), Folder::new("a"), Folder::new("b"));
        let mut one = app(&a, &call);
        until(&mut one, "through", |s| s.standing == Standing::There);
        assert_eq!(day(&one), None);
        save(&mut one, &game(8, 100));
        until(&mut one, "saved", |s| s.agreed == 100);
        drop(one);
        let mut two = app(&b, &call);
        until(&mut two, "fetched", |s| s.agreed == 100);
        assert_eq!((day(&two), server.day()), (Some(8), Some(8)));
        assert!(a.files().is_empty() && b.files().is_empty());
    }

    /// The file from before goes, but not until the server has what was in it.
    #[test]
    fn the_old_file_goes_once_its_safe() {
        let ((call, server), f) = (Server::open(), Folder::new("old"));
        f.old(&game(40, 0));
        server.down(true);
        let mut a = app(&f, &call);
        until(&mut a, "given up on", |s| s.standing == Standing::Away);
        assert_eq!(f.files(), ["holdout.ron", "holdout.ron.bak"]);
        server.down(false);
        until(&mut a, "saved", |s| s.agreed != 0);
        assert_eq!((day(&a), server.day(), f.files().len()), (Some(40), Some(40), 0));
        // One from before skills had names has to be played first.
        let ((call, server), f) = (Server::open(), Folder::new("older"));
        f.old(&SaveFile { practice: default(), ..game(5, 0) });
        let mut a = app(&f, &call);
        until(&mut a, "through", |s| s.standing == Standing::There);
        assert_eq!((day(&a), server.day(), f.files().len()), (Some(5), None, 2));
        save(&mut a, &game(6, 70));
        until(&mut a, "saved", |s| s.agreed == 70);
        assert_eq!((server.day(), f.files().len()), (Some(6), 0));
    }

    /// One here and one there: the further one is played, and the other's put by.
    #[test]
    fn neither_of_two_games_is_lost() {
        for (here, there) in [(5, 12), (12, 5)] {
            let ((call, server), f) = (Server::open(), Folder::new(&format!("both{here}")));
            f.old(&game(here, 0));
            server.put(&game(there, 900));
            let mut a = app(&f, &call);
            until(&mut a, "settled", |s| s.standing == Standing::There && s.going.is_empty() && s.agreed != 0);
            assert_eq!((day(&a), server.day(), f.older(), f.files()), (Some(12), Some(12), vec![5], vec!["older".to_string()]));
        }
    }

    /// Saves closer together than the server will have them: the last one still gets there.
    #[test]
    fn saves_in_a_hurry_all_count() {
        let ((call, server), f) = (Server::open(), Folder::new("hurry"));
        let mut a = app(&f, &call);
        until(&mut a, "through", |s| s.standing == Standing::There);
        for n in 1..=3 {
            save(&mut a, &game(n, n as u64 * 10));
            a.update();
        }
        until(&mut a, "saved", |s| s.agreed == 30);
        assert_eq!((server.day(), a.world().resource::<Solo>().refused), (Some(3), false));
    }

    /// The same against the real server: `REDMARCH_SOLO` and `REDMARCH_PASS` say where, as they do
    /// for the game. It has to be a world with nothing in it.
    #[test]
    #[ignore]
    fn the_real_server() {
        let (call, a, b) = (Call::solo().unwrap(), Folder::new("real-a"), Folder::new("real-b"));
        a.old(&game(40, 0));
        let mut one = app(&a, &call);
        until(&mut one, "moved up", |s| s.agreed != 0);
        assert!(a.files().is_empty());
        save(&mut one, &game(41, 100));
        one.update();
        save(&mut one, &game(42, 200));
        until(&mut one, "saved", |s| s.agreed == 200);
        assert!(!one.world().resource::<Solo>().refused);
        // Another computer, while the first's still in it.
        let mut two = app(&b, &call);
        until(&mut two, "fetched", |s| s.agreed == 200);
        assert_eq!(day(&two), Some(42));
        until(&mut one, "put out", |s| s.standing == Standing::Off(TAKEN.into()));
        save(&mut two, &game(43, 300));
        until(&mut two, "saved", |s| s.agreed == 300);
        drop(two);
        let mut one = app(&a, &call);
        until(&mut one, "fetched", |s| s.agreed == 300);
        assert_eq!((day(&one), a.files().len() + b.files().len()), (Some(43), 0));
    }

    /// The line drops while you're playing: the last save goes up when it's back.
    #[test]
    fn what_you_did_while_it_was_down_goes_up_after() {
        let ((call, server), f) = (Server::open(), Folder::new("down"));
        let mut a = app(&f, &call);
        until(&mut a, "through", |s| s.standing == Standing::There);
        save(&mut a, &game(2, 10));
        until(&mut a, "saved", |s| s.agreed == 10);
        server.down(true);
        until(&mut a, "lost", |s| s.standing == Standing::Away);
        save(&mut a, &game(3, 20));
        assert!(a.world().resource::<Solo>().owes(a.world().resource::<Kept>().last.as_ref()));
        server.down(false);
        until(&mut a, "saved", |s| s.agreed == 20);
        assert_eq!((server.day(), f.files().len()), (Some(3), 0));
        // Played on another computer in the meantime: that one's left as it is.
        server.down(true);
        until(&mut a, "lost", |s| s.standing == Standing::Away);
        server.put(&game(9, 500));
        save(&mut a, &game(4, 600));
        server.down(false);
        until(&mut a, "left alone", |s| s.standing == Standing::Off(ELSEWHERE.into()));
        assert_eq!(server.day(), Some(9));
    }

    /// One that can't be read, from a newer build say, is never written over.
    #[test]
    fn a_game_it_cant_read_is_left_alone() {
        let ((call, server), f) = (Server::open(), Folder::new("odd"));
        {
            let mut k = server.0.lock().unwrap();
            (k.0, k.1) = (b"what's this".to_vec(), b"and this".to_vec());
        }
        f.old(&game(5, 0));
        let mut a = app(&f, &call);
        until(&mut a, "left alone", |s| s.standing == Standing::Off(ODD.into()));
        save(&mut a, &game(6, 900));
        assert_eq!((server.0.lock().unwrap().0.as_slice(), f.files().len()), (&b"what's this"[..], 2));
    }
}
