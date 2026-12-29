//! Your own game, kept on the server as well as here.
//!
//! When you're logged in the launcher hands over a world on the server that's only yours, and
//! every save goes to it as well as to the file. The file always comes first: with no connection,
//! or no account, you play on from it, and the server hears about it the next time there's a line.
//!
//! On the way in the two are compared, once, before you start (`choose`). Whichever moved on since
//! they last agreed is the one you get. If both did, it's the one that's further along, and the
//! other is put by in the saves folder, so nothing's ever thrown away.

use super::{Kept, Part, SAVE_FILE, SaveFile, VERSION, halves, latest, pack, unpack, write};
use crate::{
    Notify,
    line::{Call, Heard, Line, Say},
    menu::Menu,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, path::Path, time::Instant};

/// How long the menu waits to hear from the server before it lets you play what's here.
const WAIT: f32 = 10.0;

/// What's known about the file here and the game on the server: whose they are, and when they last
/// agreed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Mark {
    who: String,
    /// The save that's known to be in both places. 0 for none yet.
    #[serde(default)]
    agreed: u64,
    /// Sent since, with no word back. They may be there or not.
    #[serde(default)]
    tried: Vec<u64>,
}

impl Mark {
    fn read(path: &str) -> Option<Self> {
        ron::from_str(&std::fs::read_to_string(format!("{path}.sync")).ok()?).ok()
    }

    fn write(&self, path: &str) -> Result<(), String> {
        if let Some(d) = Path::new(path).parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let (at, tmp) = (format!("{path}.sync"), format!("{path}.sync.tmp"));
        std::fs::write(&tmp, ron::to_string(self).map_err(|e| e.to_string())?).and_then(|()| std::fs::rename(&tmp, &at)).map_err(|e| e.to_string())
    }

    /// Whether this is a save that went up from here.
    fn knows(&self, saved: u64) -> bool {
        saved != 0 && (saved == self.agreed || self.tried.contains(&saved))
    }
}

#[derive(Debug, PartialEq)]
enum Choice {
    /// They're the same, or there's nothing in either.
    Same,
    /// What's here goes up. If the other had moved on too, it's put by.
    Here { put_by: bool },
    /// What's there comes down. The same goes for what was here.
    There { put_by: bool },
}

/// (when it was saved, and how far along it is) for each.
fn choose(mark: &Mark, here: Option<(u64, f32)>, there: Option<(u64, f32)>) -> Choice {
    match (here, there) {
        (None, None) => Choice::Same,
        (None, Some(_)) => Choice::There { put_by: false },
        (Some(_), None) => Choice::Here { put_by: false },
        (Some(h), Some(t)) if h.0 == t.0 && h.0 != 0 => Choice::Same,
        (Some(h), Some(_)) if h.0 != 0 && h.0 == mark.agreed => Choice::There { put_by: false },
        (Some(_), Some(t)) if mark.knows(t.0) => Choice::Here { put_by: false },
        (Some(h), Some(t)) if h.1 >= t.1 => Choice::Here { put_by: true },
        _ => Choice::There { put_by: true },
    }
}

fn gist(f: &SaveFile) -> (u64, f32) {
    (f.saved, f.day as f32 + f.time_of_day)
}

/// What came down the line, put together. An error if it's there but can't be read, which most
/// likely means a newer build of the game saved it.
fn read_there(world: &[u8], own: &[u8]) -> Result<Option<SaveFile>, String> {
    if world.is_empty() && own.is_empty() {
        return Ok(None);
    }
    let part = |b: &[u8]| -> Result<Part, String> { unpack(b).ok_or_else(|| "half of it can't be read".into()) };
    let mut all = part(world)?;
    all.extend(part(own)?);
    let f: SaveFile = serde_json::from_value(all.into()).map_err(|e| e.to_string())?;
    if f.version != VERSION { Err(format!("it's version {}", f.version)) } else { Ok(Some(f)) }
}

/// Move a file, but never over another.
fn shift(from: &str, to: &str) -> Result<(), String> {
    if !Path::new(from).exists() {
        return Ok(());
    }
    if Path::new(to).exists() {
        return Err(format!("{to} is in the way"));
    }
    std::fs::rename(from, to).map_err(|e| e.to_string())
}

/// If somebody else was logged in when this computer's game was last played, theirs is put away and
/// yours is got out. A game from before anybody logged in goes to whoever's first.
fn turn_to(path: &str, who: &str) -> Result<Mark, String> {
    let fresh = Mark { who: who.into(), ..default() };
    let Some(mark) = Mark::read(path) else {
        fresh.write(path)?;
        return Ok(fresh);
    };
    if mark.who == who {
        return Ok(mark);
    }
    let of = |who: &str| -> String {
        let name: String = who.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("_{b:02x}") }).collect();
        format!("{}-of-{name}.ron", path.trim_end_matches(".ron"))
    };
    let (theirs, yours) = (of(&mark.who), of(who));
    // (The mark last, so that if it's cut short it's taken up again from there.)
    for end in ["", ".bak", ".sync"] {
        shift(&format!("{path}{end}"), &format!("{theirs}{end}"))?;
    }
    for end in ["", ".bak", ".sync"] {
        shift(&format!("{yours}{end}"), &format!("{path}{end}"))?;
    }
    let mark = Mark::read(path).filter(|m| m.who == who).unwrap_or(fresh);
    mark.write(path)?;
    Ok(mark)
}

/// Keep a game that isn't going to be played on, beside the one that is.
fn put_by(path: &str, f: &SaveFile) -> Result<(), String> {
    let base = path.trim_end_matches(".ron");
    let to = (1..).map(|n| format!("{base}-kept-day{}-{n}.ron", f.day)).find(|p| !Path::new(p).exists()).unwrap_or_default();
    write(&to, f)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    /// Not heard from yet.
    Asking,
    There,
    /// Not to be reached just now.
    Away,
    /// It's not going to be used this time.
    Off,
}

/// There's only one of these when the launcher gave the game somewhere to keep it.
#[derive(Resource)]
pub struct Solo {
    line: Line,
    path: String,
    mark: Mark,
    standing: Standing,
    /// Saves on their way: which, and whether it's the world or you.
    going: VecDeque<(u64, bool)>,
    /// One half of the last was turned down.
    refused: bool,
    since: Option<Instant>,
    told: [bool; 2],
}

impl Solo {
    pub fn asked() -> Option<Self> {
        let (call, who) = Call::solo()?;
        let mark = turn_to(SAVE_FILE, &who).map_err(|e| error!("the game here can't be matched to an account, so it stays here only: {e}")).ok()?;
        Some(Self::new(Line::open(call), SAVE_FILE.into(), mark))
    }

    fn new(line: Line, path: String, mark: Mark) -> Self {
        Self { line, path, mark, standing: Standing::Asking, going: default(), refused: false, since: None, told: [false; 2] }
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    /// Saves are still on their way up.
    pub fn busy(&self) -> bool {
        !self.going.is_empty()
    }

    /// Send a save up, if there's a line. If there isn't, it goes when there is.
    pub(super) fn send(&mut self, f: &SaveFile) {
        if self.standing != Standing::There || f.saved == 0 {
            return;
        }
        let Some((world, own)) = halves(f) else { return };
        let (world, own) = (pack(&world), pack(&own));
        if world.is_empty() || own.is_empty() {
            return;
        }
        // Written down first: if the line drops now, this is how it's known for one of ours.
        self.mark.tried.push(f.saved);
        let extra = self.mark.tried.len().saturating_sub(40);
        self.mark.tried.drain(..extra);
        self.note();
        self.line.say(Say::World(world));
        self.line.say(Say::Own(own));
        self.going.extend([(f.saved, true), (f.saved, false)]);
    }

    fn note(&self) {
        if let Err(e) = self.mark.write(&self.path) {
            warn!("couldn't note what's on the server: {e}");
        }
    }

    fn agree(&mut self, saved: u64) {
        self.mark.agreed = saved;
        self.mark.tried.retain(|t| *t > saved);
        self.note();
    }

    /// The server says a half got there, or didn't. True once a whole save has.
    fn answered(&mut self, ok: bool, world: bool) -> bool {
        while let Some((saved, w)) = self.going.pop_front() {
            if w {
                self.refused = false;
            }
            if w == world {
                self.refused |= !ok;
                if !w && !self.refused {
                    self.agree(saved);
                    return true;
                }
                return false;
            }
            self.refused = true;
        }
        false
    }

    /// The server's game has come down. `begun` if you're already playing, when it's too late to
    /// swap one for the other. Says what to tell you, if anything.
    fn arrived(&mut self, world: &[u8], own: &[u8], begun: bool) -> Result<Option<String>, String> {
        let there = read_there(world, own)?;
        let here = latest(&self.path).ok();
        let choice = choose(&self.mark, here.as_ref().map(gist), there.as_ref().map(gist));
        self.standing = Standing::There;
        match choice {
            Choice::Same => {
                if let Some(h) = here {
                    self.agree(h.saved);
                }
            }
            // Somebody's played it on another computer since. That's sorted out next time you start.
            Choice::There { .. } | Choice::Here { put_by: true } if begun => return Err("you've another game on the server, from another computer".into()),
            Choice::Here { put_by: by } => {
                let said = match there {
                    Some(t) if by => {
                        put_by(&self.path, &t)?;
                        Some(format!("The game on the server was behind this one. It's kept in the saves folder, from day {}.", t.day))
                    }
                    _ => None,
                };
                // (One from an old build goes up once it's been loaded and saved again.)
                if let Some(h) = here.filter(|h| h.wide && !h.practice.is_empty()) {
                    self.send(&h);
                }
                return Ok(said);
            }
            Choice::There { put_by: by } => {
                let Some(t) = there else { return Ok(None) };
                let said = match here {
                    Some(h) if by => {
                        put_by(&self.path, &h)?;
                        Some(format!("Your game on the server is further along. The one that was here is kept in the saves folder, from day {}.", h.day))
                    }
                    _ => None,
                };
                write(&self.path, &t)?;
                self.agree(t.saved);
                return Ok(said);
            }
        }
        Ok(None)
    }
}

/// Everything the server has to say about it.
pub fn attend(solo: Option<ResMut<Solo>>, kept: Res<Kept>, mut menu: ResMut<Menu>, mut notify: MessageWriter<Notify>) {
    let Some(mut solo) = solo else { return };
    let was = solo.standing;
    for h in solo.line.hear() {
        match h {
            _ if solo.standing == Standing::Off => {}
            Heard::In { world, own } => match solo.arrived(&world, &own, kept.playing || menu.under_way()) {
                Ok(said) => {
                    info!("Your game's on the server");
                    if let Some(s) = said {
                        info!("{s}");
                        notify.write(Notify(s));
                    }
                    menu.touch();
                }
                Err(e) => {
                    warn!("the game on the server is left alone: {e}");
                    solo.standing = Standing::Off;
                    notify.write(Notify("Saving on this PC only for now. The game on the server can't be matched to this one.".into()));
                }
            },
            Heard::Saved { ok, world } => {
                if solo.answered(ok, world) {
                    if !std::mem::replace(&mut solo.told[0], true) {
                        notify.write(Notify("Saved on the server".into()));
                    }
                } else if !ok && !std::mem::replace(&mut solo.told[1], true) {
                    warn!("the server wouldn't take a save");
                    notify.write(Notify("The server wouldn't take that save. It's kept on this PC.".into()));
                }
            }
            Heard::Lost => {
                solo.going.clear();
                solo.standing = Standing::Away;
            }
            Heard::Shut(why) => {
                warn!("no more saving on the server: {why}");
                solo.going.clear();
                solo.standing = Standing::Off;
            }
            _ => {}
        }
    }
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
        time::Duration,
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
        fn put_by(&self) -> Vec<u32> {
            let mut d: Vec<u32> = std::fs::read_dir(&self.0).unwrap().filter_map(|e| latest(e.unwrap().path().to_str().filter(|p| p.contains("-kept-"))?).ok()).map(|f| f.day).collect();
            d.sort();
            d
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn whichever_moved_on_is_the_one_you_get() {
        let mark = Mark { who: "Ann".into(), agreed: 10, tried: vec![11, 12] };
        let c = |h, t| choose(&mark, h, t);
        assert_eq!(c(None, None), Choice::Same);
        assert_eq!(c(Some((10, 4.0)), None), Choice::Here { put_by: false });
        assert_eq!(c(None, Some((9, 4.0))), Choice::There { put_by: false });
        assert_eq!(c(Some((10, 4.0)), Some((10, 4.0))), Choice::Same);
        // Played on another computer, and not here.
        assert_eq!(c(Some((10, 4.0)), Some((20, 2.0))), Choice::There { put_by: false });
        // Played here with no connection.
        assert_eq!(c(Some((20, 2.0)), Some((10, 4.0))), Choice::Here { put_by: false });
        // One that got there without word coming back is still one of ours.
        assert_eq!(c(Some((20, 5.0)), Some((12, 4.0))), Choice::Here { put_by: false });
        // Both.
        assert_eq!(c(Some((20, 5.0)), Some((21, 4.0))), Choice::Here { put_by: true });
        assert_eq!(c(Some((20, 4.0)), Some((21, 5.0))), Choice::There { put_by: true });
        // One from before any of this, against one that's newly on the server.
        assert_eq!(choose(&Mark::default(), Some((0, 40.0)), Some((21, 1.0))), Choice::Here { put_by: true });
    }

    #[test]
    fn two_people_on_one_computer_keep_their_own() {
        let f = Folder::new("two");
        let path = f.path();
        write(&path, &game(40, 0)).unwrap();
        assert_eq!(turn_to(&path, "Ann").unwrap().who, "Ann");
        assert_eq!(latest(&path).unwrap().day, 40);
        assert_eq!(turn_to(&path, "B/b").unwrap().agreed, 0);
        assert!(latest(&path).is_err(), "Bob doesn't get Ann's");
        write(&path, &game(2, 5)).unwrap();
        Mark { who: "B/b".into(), agreed: 5, tried: vec![] }.write(&path).unwrap();
        assert_eq!(turn_to(&path, "Ann").unwrap().agreed, 0);
        assert_eq!(latest(&path).unwrap().day, 40);
        assert_eq!(turn_to(&path, "B/b").unwrap().agreed, 5);
        assert_eq!(latest(&path).unwrap().day, 2);
    }

    /// What the server does with a world, as far as this end can tell.
    type Held = Arc<Mutex<(Vec<u8>, Vec<u8>)>>;

    fn server() -> (Call, Held) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let held = Held::default();
        let h = held.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let h = h.clone();
                std::thread::spawn(move || {
                    let mut s = tungstenite::accept(s.unwrap()).unwrap();
                    let (w, o) = h.lock().unwrap().clone();
                    s.send(Message::Binary([vec![10], w].concat().into())).unwrap();
                    s.send(Message::Binary([vec![11], o].concat().into())).unwrap();
                    while let Ok(m) = s.read() {
                        let Message::Binary(b) = m else { continue };
                        match b[0] {
                            10 => h.lock().unwrap().0 = b[1..].to_vec(),
                            _ => h.lock().unwrap().1 = b[1..].to_vec(),
                        }
                        s.send(Message::Text(format!(r#"{{"saved":true,"what":{}}}"#, b[0]).into())).unwrap();
                    }
                });
            }
        });
        (Call::new(format!("ws://{at}/play?world=1"), "secret".into(), "1".into()).unwrap(), held)
    }

    fn app(f: &Folder, call: &Call, playing: bool) -> App {
        let mark = turn_to(&f.path(), "Ann").unwrap();
        let mut menu = Menu::playing();
        if !playing {
            menu.back_out(crate::menu::Screen::Main);
        }
        let mut app = App::new();
        app.add_message::<Notify>().insert_resource(menu).init_resource::<Kept>();
        app.insert_resource(Solo::new(Line::open(call.clone()), f.path(), mark)).add_systems(Update, attend);
        app
    }

    fn until(app: &mut App, what: &str, ok: impl Fn(&Solo) -> bool) {
        for _ in 0..500 {
            app.update();
            if ok(app.world().resource::<Solo>()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never {what}");
    }

    fn up(held: &Held) -> Option<SaveFile> {
        let h = held.lock().unwrap();
        read_there(&h.0, &h.1).unwrap()
    }

    fn save(app: &mut App, f: &Folder, g: &SaveFile) {
        write(&f.path(), g).unwrap();
        app.world_mut().resource_mut::<Solo>().send(g);
    }

    /// One computer, then another, then the first again.
    #[test]
    fn your_game_goes_with_you() {
        let ((call, held), a, b) = (server(), Folder::new("a"), Folder::new("b"));
        // A game from before, which goes up when it's next saved.
        write(&a.path(), &game(7, 0)).unwrap();
        let mut one = app(&a, &call, false);
        until(&mut one, "through", |s| s.standing == Standing::There);
        assert!(up(&held).is_none() && latest(&a.path()).unwrap().day == 7);
        save(&mut one, &a, &game(8, 100));
        until(&mut one, "saved", |s| s.mark.agreed == 100 && !s.busy());
        assert_eq!(up(&held).unwrap().day, 8);
        drop(one);
        // A computer it's never been on.
        let mut two = app(&b, &call, false);
        until(&mut two, "fetched", |s| s.mark.agreed == 100);
        assert_eq!(latest(&b.path()).unwrap().day, 8);
        save(&mut two, &b, &game(9, 200));
        until(&mut two, "saved", |s| s.mark.agreed == 200);
        drop(two);
        let mut one = app(&a, &call, false);
        until(&mut one, "fetched", |s| s.mark.agreed == 200);
        assert_eq!((latest(&a.path()).unwrap().day, a.put_by().len()), (9, 0));
    }

    /// With no line it's saved here, and goes up when there is one.
    #[test]
    fn what_you_did_offline_goes_up_later() {
        let ((call, held), f) = (server(), Folder::new("off"));
        let nowhere = Call::new("ws://127.0.0.1:1/play?world=1".into(), "secret".into(), "1".into()).unwrap();
        let mut off = app(&f, &nowhere, false);
        until(&mut off, "given up on", |s| s.standing == Standing::Away);
        save(&mut off, &f, &game(3, 50));
        assert!(!off.world().resource::<Solo>().busy(), "nothing to wait for on the way out");
        drop(off);
        let mut on = app(&f, &call, false);
        until(&mut on, "saved", |s| s.mark.agreed == 50);
        assert_eq!(up(&held).unwrap().day, 3);
    }

    /// Both moved on: the further one is played, and the other's still there to go back to.
    #[test]
    fn neither_of_two_games_is_lost() {
        let ((call, held), f) = (server(), Folder::new("both"));
        let there = |day, saved| {
            let (w, o) = halves(&game(day, saved)).unwrap();
            *held.lock().unwrap() = (pack(&w), pack(&o));
        };
        there(12, 900);
        write(&f.path(), &game(5, 800)).unwrap();
        let mut a = app(&f, &call, false);
        until(&mut a, "fetched", |s| s.mark.agreed == 900);
        assert_eq!((latest(&f.path()).unwrap().day, f.put_by()), (12, vec![5]));
        drop(a);
        there(13, 1000);
        write(&f.path(), &game(20, 950)).unwrap();
        let mut a = app(&f, &call, false);
        until(&mut a, "sent", |s| s.mark.agreed == 950);
        assert_eq!((up(&held).unwrap().day, f.put_by()), (20, vec![5, 13]));
        drop(a);
        // Too late to swap once you're playing: neither's touched.
        there(30, 1100);
        write(&f.path(), &game(21, 1050)).unwrap();
        let mut a = app(&f, &call, true);
        until(&mut a, "left alone", |s| s.standing == Standing::Off);
        assert_eq!((up(&held).unwrap().day, latest(&f.path()).unwrap().day), (30, 21));
    }

    /// One that can't be read, from a newer build say, is never written over.
    #[test]
    fn a_game_it_cant_read_is_left_alone() {
        let ((call, held), f) = (server(), Folder::new("odd"));
        *held.lock().unwrap() = (b"what's this".to_vec(), b"and this".to_vec());
        write(&f.path(), &game(5, 800)).unwrap();
        let mut a = app(&f, &call, false);
        until(&mut a, "left alone", |s| s.standing == Standing::Off);
        save(&mut a, &f, &game(6, 900));
        assert!(!a.world().resource::<Solo>().busy());
        assert_eq!((held.lock().unwrap().0.as_slice(), latest(&f.path()).unwrap().day), (&b"what's this"[..], 6));
    }
}
