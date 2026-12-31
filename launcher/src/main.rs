//! The launcher: starts the game and keeps it up to date, with the news, the patch notes, the
//! trailer, and your friends once you've logged in with the account you made on the website.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod film;
mod net;
mod paint;
mod pc;
#[allow(dead_code)]
#[path = "../../installer/src/work.rs"]
mod work;

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use net::{Friends, Pass, Trouble};
use paint::{AWAY, BACK, DIM, GREEN, HOT, LINE, PALE, ROAD, RUST, SUN, black, body, bold, button, field, link, marked, pressed, sheet, soot, switch, tall};
use std::{
    path::PathBuf,
    process::Child,
    sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU64, Ordering}},
    time::{Duration, Instant},
};
use work::{Job, Stage, THE_GAME, THE_LAUNCHER};

const SIZE: Vec2 = vec2(1200.0, 720.0);
const TOP: f32 = 58.0;
/// The bar along the bottom with Play in it.
const FOOT: f32 = 624.0;
const EDGE: f32 = 32.0;

fn main() -> eframe::Result {
    let icon = image::load_from_memory(include_bytes!("../../installer/art/icon.png")).unwrap().into_rgba8();
    let icon = egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() };
    let window = egui::ViewportBuilder::default().with_title(work::GAME).with_inner_size(SIZE).with_resizable(false).with_maximize_button(false).with_decorations(false).with_icon(icon);
    eframe::run_native("escape-from-redmarch", eframe::NativeOptions { viewport: window, centered: true, ..Default::default() }, Box::new(|cc| Ok(Box::new(Launcher::new(cc)))))
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Notes,
    Worlds,
    Friends,
    Account,
    Settings,
}

/// What the threads that go and ask have found out.
#[derive(Default)]
struct Known {
    /// None until it's been looked for.
    site: Option<Option<net::Site>>,
    notes: Vec<net::Build>,
    news: Vec<net::News>,
    newest: Option<String>,
    /// The newest launcher, by its number.
    launcher: Option<u32>,
    pass: Option<Pass>,
    /// Which face they picked on the website, if they have.
    look: u32,
    /// Whether it's the owner's account.
    owner: bool,
    friends: Friends,
    worlds: Vec<net::World>,
    /// The one that keeps the game they play on their own.
    alone: Option<i64>,
    /// The site's been asked about the account, or there's nothing to ask, so there's no more to
    /// wait for.
    asked: bool,
    /// One that's just been made, to be opened.
    made: Option<i64>,
    /// It wants the six figures too.
    two: bool,
    /// Something's being asked just now.
    busy: bool,
    trouble: String,
    playing: bool,
}

type Shared = Arc<Mutex<Known>>;

fn look(k: &Shared) -> MutexGuard<'_, Known> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

struct Launcher {
    page: Page,
    dir: PathBuf,
    known: Shared,
    film: Option<film::Film>,
    screen: Option<egui::TextureHandle>,
    quiet: bool,
    game: Option<(Child, Instant)>,
    /// They've pressed Play, and it's waiting to hear where their game's kept.
    wants: Option<Instant>,
    /// Why they can't play just now.
    cant: Option<[String; 2]>,
    /// What to say about how the game ended, if it didn't end well.
    ended: Option<&'static str>,
    job: Option<Arc<Job>>,
    /// Whether it fetches a new build by itself, and the last one it did that for.
    by_itself: bool,
    tried: Option<String>,
    tried_me: u32,
    /// Whether it shrinks out of the way while the game's on.
    aside: bool,
    /// How much room the game takes, once it's been counted.
    size: Arc<AtomicU64>,
    /// It's only the launcher that's being fetched.
    only_me: bool,
    /// A newer launcher has been put in this one's place.
    fresh: Arc<AtomicBool>,
    /// That one's been started, and this one's on its way out.
    leaving: bool,
    /// Which build's notes are open.
    build: usize,
    name: String,
    password: String,
    code: String,
    friend: String,
    /// Which shared world is open, what to call a new one, and one about to be thrown away.
    world: i64,
    title: String,
    sure: bool,
    /// Asked once whether to fetch the whole game again, and whose name was pressed to part with.
    again: bool,
    part: Option<String>,
    /// Where the pointer has pulled the picture to.
    lean: Vec2,
    pictures: paint::Pictures,
}

impl Launcher {
    fn new(cc: &eframe::CreationContext) -> Self {
        paint::dress(&cc.egui_ctx);
        // The launcher sits in the game's own folder.
        let dir = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())).unwrap_or_default();
        #[cfg(feature = "elsewhere")]
        let dir = std::env::var_os("REDMARCH_GAME").map_or(dir, PathBuf::from);
        let known = Shared::default();
        look(&known).notes = net::notes_kept();
        begin(known.clone(), dir.join("launcher").join("address.txt"), cc.egui_ctx.clone());
        // What the last update couldn't clear away because it was still running: this.
        if dir.join("old").is_dir() && (THE_GAME.here(&dir) || THE_LAUNCHER.here(&dir)) {
            _ = std::fs::remove_dir_all(dir.join("old"));
        }
        // The setup sends you here to fetch the game, so there's nothing more to press.
        let get = std::env::args().any(|a| a == "--get") && !THE_GAME.here(&dir);
        let mut me = Self {
            page: Page::Home,
            dir,
            known,
            film: None,
            screen: None,
            quiet: false,
            game: None,
            wants: None,
            cant: None,
            ended: None,
            job: None,
            by_itself: !flagged("update-by-hand"),
            aside: !flagged("stay-in-view"),
            size: Default::default(),
            tried: None,
            tried_me: 0,
            only_me: false,
            fresh: Default::default(),
            leaving: false,
            build: 0,
            name: String::new(),
            password: String::new(),
            code: String::new(),
            friend: String::new(),
            world: 0,
            title: String::new(),
            sure: false,
            again: false,
            part: None,
            lean: Vec2::ZERO,
            pictures: Default::default(),
        };
        if get {
            me.update_game(&cc.egui_ctx);
        }
        me
    }

    fn trailer(&self) -> [PathBuf; 2] {
        ["trailer.ivf", "trailer.ogg"].map(|n| self.dir.join("launcher").join(n))
    }

    fn roll(&mut self) {
        let [picture, sound] = self.trailer();
        self.film = film::Film::open(&picture, &sound, if self.quiet { 0.0 } else { 0.8 });
    }

    /// Play on your own. That game's on the server, so there's nothing to play until it's known
    /// where. (Builds before 35 keep it on the computer.)
    fn play_alone(&mut self, ctx: &egui::Context) {
        self.cant = None;
        let (pass, alone, open, asked) = {
            let k = look(&self.known);
            (k.pass.is_some(), k.alone.is_some(), matches!(k.site, Some(Some(_))), k.asked)
        };
        if !self.at_least(35) || pass && alone {
            self.play(ctx, None);
        } else if pass || !asked {
            self.wants = Some(Instant::now());
            if pass {
                self.ask(ctx, |known| {
                    let Some(pass) = look(known).pass.clone() else { return Ok(()) };
                    let mut w = pass.worlds()?;
                    let a = pass.alone(&mut w)?;
                    let mut k = look(known);
                    (k.worlds, k.alone) = (w, Some(a));
                    Ok(())
                });
            }
            ctx.request_repaint();
        } else if open {
            self.go(Page::Account);
            self.cant = Some(["Log in to play", "Your game is kept on the server, so it's there on any computer."].map(Into::into));
        } else {
            self.cant = Some(AWAY_NOW.map(Into::into));
        }
    }

    /// They've pressed Play and it's finding out where their game is.
    fn waited(&mut self, ctx: &egui::Context) {
        let Some(since) = self.wants else { return };
        let (pass, alone, asked, busy) = {
            let k = look(&self.known);
            (k.pass.is_some(), k.alone.is_some(), k.asked, k.busy)
        };
        if pass && alone {
            self.play(ctx, None);
        } else if asked && !pass {
            self.wants = None;
            self.play_alone(ctx);
        } else if since.elapsed() > Duration::from_secs(25) || asked && !busy {
            // (It may have said why: they've as many worlds as there's room for, say.)
            let why = look(&self.known).trouble.clone();
            let cant = if why.is_empty() { AWAY_NOW.map(Into::into) } else { ["Couldn't get to your game on the server".into(), why] };
            (self.wants, self.cant) = (None, Some(cant));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// On your own, or in a world you share.
    fn play(&mut self, ctx: &egui::Context, world: Option<i64>) {
        self.film = None;
        self.ended = None;
        // (Handed over where nobody else on this computer can read it, and not on the command line.)
        (self.wants, self.cant) = (None, None);
        let (pass, alone, owner, raids) = {
            let k = look(&self.known);
            (k.pass.clone(), k.alone, k.owner, k.site.clone().flatten().map(|s| s.raids).unwrap_or_default())
        };
        let way: Vec<_> = match (&pass, world) {
            (Some(p), Some(w)) => p.way_in(w).into(),
            (Some(p), None) => p.way_out(&raids, owner).into_iter().chain(alone.map(|w| p.way_home(w))).collect(),
            (None, _) => Vec::new(),
        };
        match std::process::Command::new(self.dir.join(work::EXE)).current_dir(&self.dir).envs(way).spawn() {
            Ok(c) => {
                self.game = Some((c, Instant::now()));
                look(&self.known).playing = true;
                if self.aside {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(_) => self.ended = Some("The game wouldn't start. Press Update to put its files back in place."),
        }
    }

    fn working(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !matches!(j.now(), Stage::Done | Stage::Failed(_) | Stage::Stopped))
    }

    /// The build that's out, when it isn't the one that's here. (A copy that doesn't say which it is,
    /// unpacked by hand say, is left to its owner, and so is one that isn't out yet.)
    fn newer(&self) -> Option<String> {
        let newest = look(&self.known).newest.clone()?;
        THE_GAME.build_here(&self.dir).filter(|h| *h != newest && number(h) <= number(&newest)).map(|_| newest)
    }

    /// Whether there's a newer launcher than this. One that was put in place and still isn't the
    /// newer one can't have been packed right, and isn't fetched over and over.
    fn newer_me(&self) -> Option<u32> {
        look(&self.known).launcher.filter(|n| *n > edition() && *n > had())
    }

    /// Fetch what's new without being asked, once for each build. Whoever stopped it meant it.
    fn keep_up(&mut self, ctx: &egui::Context) {
        if !self.by_itself || self.game.is_some() || self.working() {
            return;
        }
        // Itself first: it's small, and it knows best how to fetch the rest. (Not under somebody's
        // hands, though: it has to close and open again.)
        let typing = [&self.name, &self.password, &self.friend, &self.title].iter().any(|t| !t.is_empty());
        if let Some(n) = self.newer_me()
            && self.tried_me != n
            && !typing
            && self.film.is_none()
        {
            self.tried_me = n;
            self.update_me(ctx, n);
            return;
        }
        if look(&self.known).newest == self.tried {
            return;
        }
        if let Some(n) = self.newer() {
            self.tried = Some(n);
            self.update_game(ctx);
        }
    }

    /// Only the launcher. It opens again by itself once the new one's in place.
    fn update_me(&mut self, ctx: &egui::Context, n: u32) {
        (self.film, self.ended, self.only_me) = (None, None, true);
        let job = Arc::new(Job::default());
        self.job = Some(job.clone());
        let (dir, ctx, fresh) = (self.dir.clone(), ctx.clone(), self.fresh.clone());
        std::thread::spawn(move || {
            if job.install(&THE_LAUNCHER, &dir, pc::free) {
                _ = std::fs::create_dir_all(pc::mine()).and_then(|()| std::fs::write(pc::mine().join("launcher-had"), n.to_string()));
                fresh.store(true, Ordering::Relaxed);
            }
            ctx.request_repaint();
        });
    }

    fn update_game(&mut self, ctx: &egui::Context) {
        self.only_me = false;
        // (Its file can't be moved while it's being read.)
        self.film = None;
        self.ended = None;
        let job = Arc::new(Job::default());
        self.job = Some(job.clone());
        let (dir, ctx, fresh) = (self.dir.clone(), ctx.clone(), self.fresh.clone());
        std::thread::spawn(move || {
            // Itself first, if there's a newer one. (Windows lets a running program be moved aside, and
            // the new one takes over when it's all done.)
            let mine = THE_LAUNCHER.build_here(&dir);
            let old = match work::newest_launcher() {
                Some(n) => n > edition(),
                // (A release from before they were numbered.)
                None => mine.is_some() && work::newest().is_some_and(|n| Some(n) != mine),
            };
            if old {
                if !job.install(&THE_LAUNCHER, &dir, pc::free) {
                    ctx.request_repaint();
                    return;
                }
            }
            if job.install(&THE_GAME, &dir, pc::free)
                && let Some(b) = THE_GAME.build_here(&dir)
            {
                pc::updated(&b, work::weight(&dir));
                fresh.store(old, Ordering::Relaxed);
            }
            ctx.request_repaint();
        });
    }

    /// Ask the site something without holding the window up.
    fn ask(&self, ctx: &egui::Context, what: impl FnOnce(&Shared) -> Result<(), Trouble> + Send + 'static) {
        let mut k = look(&self.known);
        if k.busy {
            return;
        }
        (k.busy, k.trouble) = (true, String::new());
        drop(k);
        let (known, ctx) = (self.known.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = what(&known);
            let mut k = look(&known);
            k.busy = false;
            match r {
                Ok(()) => {}
                Err(Trouble::Two(t)) => (k.two, k.trouble) = (true, t),
                Err(Trouble::Said(t)) => k.trouble = t,
                Err(Trouble::Out) => out(&mut k),
            }
            ctx.request_repaint();
        });
    }

    fn log_in(&mut self, ctx: &egui::Context) {
        let (name, code) = (self.name.clone(), self.code.clone());
        let password = self.password.clone();
        self.ask(ctx, move |known| {
            let site = look(known).site.clone().flatten().ok_or(Trouble::Said("Accounts aren't open yet.".into()))?;
            let pass = net::log_in(&site.door, &name, &password, &code)?;
            pass.write(&kept());
            let (friends, worlds, (face, owner)) = (pass.here(false).unwrap_or_default(), pass.worlds(), pass.me().unwrap_or_default());
            // (Only if it's known what's there, or another would be made whenever it didn't answer.)
            let (worlds, alone) = match worlds {
                Ok(mut w) => {
                    let a = pass.alone(&mut w).ok();
                    (w, a)
                }
                Err(_) => Default::default(),
            };
            let mut k = look(known);
            (k.alone, k.owner) = (alone, owner);
            k.asked = true;
            (k.pass, k.friends, k.worlds, k.look, k.two) = (Some(pass), friends, worlds, face, false);
            Ok(())
        });
    }

    fn befriend(&self, ctx: &egui::Context, what: &'static str, name: String) {
        self.ask(ctx, move |known| {
            let Some(pass) = look(known).pass.clone() else { return Ok(()) };
            pass.friend(what, &name)?;
            let f = pass.here(false)?;
            look(known).friends = f;
            Ok(())
        });
    }

    fn change_world(&self, ctx: &egui::Context, what: &'static str, id: i64, name: String) {
        self.ask(ctx, move |known| {
            let Some(pass) = look(known).pass.clone() else { return Ok(()) };
            pass.world(what, id, &name)?;
            let w = pass.worlds()?;
            let mut k = look(known);
            if what == "make" {
                k.made = w.iter().map(|w| w.id).max();
            }
            k.worlds = w;
            Ok(())
        });
    }

    /// Whether this copy of the game is one that can be played with friends.
    fn together(&self) -> bool {
        self.at_least(31)
    }

    fn at_least(&self, build: u32) -> bool {
        THE_GAME.build_here(&self.dir).is_some_and(|b| number(&b) >= build)
    }
}

/// "28.2" is a 28.
fn number(build: &str) -> u32 {
    build.split('.').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

const AWAY_NOW: [&str; 2] = ["The server isn't answering", "Your game is kept there, so there's nothing to play until it's back. Try again in a minute."];

/// Which launcher this is. The number goes up with every one that's released, and the same file goes
/// on the release as `launcher.txt`.
fn edition() -> u32 {
    include_str!("../edition.txt").trim().parse().unwrap_or(0)
}

/// The last one that was put in place on its own.
fn had() -> u32 {
    std::fs::read_to_string(pc::mine().join("launcher-had")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

fn kept() -> PathBuf {
    pc::mine().join("pass")
}

/// A choice that isn't the usual one is a file with its name.
fn flagged(name: &str) -> bool {
    pc::mine().join(name).exists()
}

fn flag(name: &str, on: bool) {
    let at = pc::mine().join(name);
    _ = if on { std::fs::create_dir_all(pc::mine()).and_then(|()| std::fs::write(at, "")) } else { std::fs::remove_file(at) };
}

/// The pass has been called in, or has run out.
fn out(k: &mut Known) {
    _ = std::fs::remove_file(kept());
    (k.pass, k.friends, k.worlds, k.look, k.alone, k.owner) = (None, Friends::default(), Vec::new(), 0, None, false);
    k.trouble = "You've been logged out. Log in again to see your friends.".into();
}

/// Finds everything out, and then keeps an eye on it for as long as the launcher's open.
fn begin(known: Shared, address: PathBuf, ctx: egui::Context) {
    let (k, c) = (known.clone(), ctx.clone());
    std::thread::spawn(move || {
        loop {
            // (One it couldn't ask about is no reason to forget what it knew.)
            let n = work::newest();
            let known = n.is_some();
            if known {
                let me = work::newest_launcher();
                {
                    let mut k = look(&k);
                    (k.newest, k.launcher) = (n, me);
                }
                c.request_repaint();
            }
            std::thread::sleep(Duration::from_secs(60 * if known { 20 } else { 3 }));
        }
    });
    std::thread::spawn(move || {
        let mut round = 0u32;
        loop {
            // The news every half hour, or every few minutes until the site answers. Friends every minute.
            let shut = !matches!(look(&known).site, Some(Some(_)));
            if round.is_multiple_of(if shut { 3 } else { 30 }) {
                let site = net::site(&address);
                // A pass is only any good at the place that gave it out.
                let pass = Pass::read(&kept()).filter(|p| site.as_ref().is_some_and(|s| s.door == p.site));
                {
                    let mut k = look(&known);
                    if round == 0 || site.is_some() {
                        k.site = Some(site.clone());
                    }
                    if k.pass.is_none() {
                        k.pass = pass;
                    }
                }
                ctx.request_repaint();
                if let Some(n) = site.as_ref().and_then(|s| net::notes(&s.door)) {
                    look(&known).notes = n;
                }
                if let Some(n) = site.as_ref().and_then(|s| net::news(&s.door)) {
                    look(&known).news = n;
                }
                ctx.request_repaint();
            }
            round += 1;
            let (pass, playing) = {
                let k = look(&known);
                (k.pass.clone(), k.playing)
            };
            if let Some(p) = pass {
                let f = p.here(playing);
                let mut w = p.worlds();
                // (If it can't be made, it's only asked for again now and then.)
                let had = look(&known).alone.is_some();
                let alone = match &mut w {
                    Ok(w) if w.iter().any(|w| w.alone(&p.name)) || had || round < 4 || round.is_multiple_of(10) => p.alone(w).ok(),
                    _ => None,
                };
                let me = p.me();
                let mut k = look(&known);
                // (Unless they've logged out while it was asking.)
                if k.pass.as_ref() == Some(&p) {
                    match f {
                        Ok(f) => {
                            k.friends = f;
                            if let Ok(w) = w {
                                (k.worlds, k.alone) = (w, alone);
                            }
                            if let Some(me) = me {
                                (k.look, k.owner) = me;
                            }
                        }
                        Err(Trouble::Out) => out(&mut k),
                        Err(_) => {}
                    }
                }
            }
            look(&known).asked = true;
            ctx.request_repaint();
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

/// "Ann", "Ann and Bob", "Ann, Bob and Cat".
fn list(n: &[impl AsRef<str>]) -> String {
    match n {
        [] => String::new(),
        [a] => a.as_ref().into(),
        [all @ .., z] => format!("{} and {}", all.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(", "), z.as_ref()),
    }
}

fn long_ago(t: u64) -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).saturating_sub(t);
    let n = |n: u64, w: &str| if n == 1 { format!("1 {w} ago") } else { format!("{n} {w}s ago") };
    match s {
        0..90 => "just now".into(),
        90..5400 => n((s / 60).max(1), "minute"),
        5400..129_600 => n((s / 3600).max(1), "hour"),
        _ => n((s / 86_400).max(1), "day"),
    }
}

/// How somebody's doing: the order they go in, the colour for it, and what to call it.
fn doing(is: &str) -> (u8, Option<Color32>, &'static str) {
    match is {
        "playing" => (0, Some(HOT), "In Redmarch"),
        "online" => (1, Some(GREEN), "Online"),
        _ => (2, None, "Away"),
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some((c, since)) = &mut self.game {
            match c.try_wait() {
                Ok(None) => ctx.request_repaint_after(Duration::from_millis(500)),
                done => {
                    let bad = !matches!(done, Ok(Some(s)) if s.success());
                    self.ended = bad.then_some(if since.elapsed().as_secs() < 20 { "The game closed as soon as it started." } else { "The game stopped by itself. Your last autosave is safe." });
                    self.game = None;
                    // (Now's the time for one that came out while they played, or that they put off.)
                    self.tried = None;
                    look(&self.known).playing = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
        self.waited(ctx);
        if self.fresh.load(Ordering::Relaxed) && self.game.is_none() && self.job.as_ref().is_some_and(|j| j.now() == Stage::Done) {
            self.fresh.store(false, Ordering::Relaxed);
            if std::process::Command::new(self.dir.join(work::LAUNCHER)).current_dir(&self.dir).spawn().is_ok() {
                self.leaving = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        // (What's left to fetch is the new one's to do, or they'd both be at it.)
        if !self.leaving {
            self.keep_up(ctx);
        }
        if self.working() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BACK)).show(ctx, |ui| self.draw(ui));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(j) = &self.job {
            j.stop.store(true, Ordering::Relaxed);
        }
    }
}

const WHOLE: Rect = Rect { min: Pos2::ZERO, max: pos2(SIZE.x, SIZE.y) };
/// Where a page goes, under the heading.
const SHEET: Rect = Rect { min: pos2(EDGE, TOP + 86.0), max: pos2(SIZE.x - EDGE, FOOT - 20.0) };

impl Launcher {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        if self.page != Page::Home {
            let (art, name) = match self.page {
                Page::Home | Page::Notes => ("notes", "Patch notes"),
                Page::Worlds => ("worlds", "Co-op"),
                Page::Friends => ("friends", "Friends"),
                Page::Account => ("account", "Your account"),
                Page::Settings => ("settings", "Settings"),
            };
            let t = self.pictures.get(&ctx, art);
            let all = Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x, FOOT));
            paint::cover(&p, &t, all, vec2(0.5, 0.3), Color32::WHITE);
            paint::fade(&p, all, soot(0.3), soot(0.72), false);
            p.text(pos2(EDGE - 1.0, TOP + 14.0), Align2::LEFT_TOP, name, tall(52.0), PALE);
        }
        match self.page {
            Page::Home => self.home(ui),
            Page::Notes => self.notes(ui),
            Page::Worlds => self.worlds(ui),
            Page::Friends => self.friends(ui),
            Page::Account => self.account(ui),
            Page::Settings => self.settings(ui),
        }
        self.foot(ui);
        self.top(ui);
        if self.film.is_some() {
            self.theatre(ui);
        }
        p.rect_stroke(WHOLE, CornerRadius::ZERO, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        (self.sure, self.again) = (false, false);
        look(&self.known).trouble.clear();
        if page == Page::Settings {
            let (dir, size) = (self.dir.clone(), self.size.clone());
            std::thread::spawn(move || size.store(work::weight(&dir), Ordering::Relaxed));
        }
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        paint::fade(&p, Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x, TOP + 26.0)), soot(0.92), soot(0.0), false);
        if ui.interact(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x - 100.0, TOP)), ui.id().with("drag"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let badge = self.pictures.get(&ctx, "emblem");
        p.image(badge.id(), Rect::from_min_size(pos2(EDGE, 12.0), vec2(34.0, 34.0)), paint::EVERY, Color32::WHITE);
        p.text(pos2(EDGE + 44.0, 29.0), Align2::LEFT_CENTER, "Redmarch", tall(27.0), PALE);
        let (pass, asks, picked, site) = {
            let k = look(&self.known);
            (k.pass.as_ref().map(|p| p.name.clone()), k.friends.asks.len(), k.look, k.site.clone().flatten())
        };
        let mut x = 186.0;
        let together = self.together();
        for (page, name) in [(Some(Page::Home), "Home"), (Some(Page::Notes), "Patch notes"), (Some(Page::Worlds), "Co-op"), (Some(Page::Friends), "Friends"), (Some(Page::Settings), "Settings"), (None, "Forum")] {
            if page == Some(Page::Worlds) && !together || page.is_none() && site.is_none() {
                continue;
            }
            let g = p.layout_no_wrap(name.into(), bold(15.5), PALE);
            let r = Rect::from_min_size(pos2(x, 0.0), vec2(g.size().x + 26.0, TOP));
            let res = ui.interact(r, ui.id().with(name), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = page == Some(self.page);
            p.galley_with_override_text_color(pos2(x + 13.0, 29.0 - g.size().y / 2.0), g, if on || res.hovered() || res.has_focus() { PALE } else { ROAD.gamma_multiply(0.82) });
            if on {
                p.rect_filled(Rect::from_min_max(pos2(r.min.x + 13.0, TOP - 9.0), pos2(r.max.x - 13.0, TOP - 6.0)), CornerRadius::ZERO, RUST);
            }
            if page == Some(Page::Friends) && asks > 0 {
                let c = pos2(r.max.x - 5.0, 18.0);
                p.circle_filled(c, 8.5, RUST);
                p.text(c, Align2::CENTER_CENTER, asks.to_string(), bold(11.5), PALE);
            }
            if pressed(&res, name) {
                match (page, &site) {
                    (Some(p), _) => self.go(p),
                    (None, Some(s)) => pc::open(&format!("{}/forum", s.web)),
                    _ => {}
                }
            }
            x = r.max.x;
        }
        // Who's here.
        let who = pass.as_deref().unwrap_or("Log in");
        let g = paint::short(&p, who, bold(15.5), PALE, 170.0);
        let edge = SIZE.x - 108.0;
        let r = Rect::from_min_max(pos2(edge - g.size().x - if pass.is_some() { 44.0 } else { 8.0 }, 10.0), pos2(edge, 48.0));
        let res = ui.interact(r, ui.id().with("me"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if let Some(n) = &pass {
            let t = self.pictures.face(&ctx, n, picked);
            p.image(t.id(), Rect::from_min_size(pos2(r.min.x, 13.0), vec2(32.0, 32.0)), paint::EVERY, Color32::WHITE);
        }
        let on = self.page == Page::Account || res.hovered() || res.has_focus();
        p.galley_with_override_text_color(pos2(edge - g.size().x, 29.0 - g.size().y / 2.0), g, if on { SUN } else { PALE });
        if pressed(&res, who) {
            self.go(Page::Account);
        }
        for (i, name) in ["Minimise", "Close"].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(SIZE.x - 91.0 + 45.0 * i as f32, 1.0), vec2(45.0, 34.0));
            let res = ui.interact(r, ui.id().with(name), Sense::click());
            if res.hovered() {
                p.rect_filled(r, CornerRadius::ZERO, if i == 1 { RUST } else { PALE.gamma_multiply(0.12) });
            }
            let (c, pen) = (r.center(), Stroke::new(1.4_f32, PALE));
            if i == 0 {
                p.line_segment([c + vec2(-5.5, 0.0), c + vec2(5.5, 0.0)], pen);
            } else {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], pen);
                p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], pen);
            }
            if pressed(&res, name) {
                ctx.send_viewport_cmd(if i == 0 { egui::ViewportCommand::Minimized(true) } else { egui::ViewportCommand::Close });
            }
        }
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        // The street a long way off, the name nearer, and the three of them nearest: each moves a
        // little as the pointer does, and the nearest moves most.
        let want = ctx.input(|i| i.pointer.latest_pos()).map_or(Vec2::ZERO, |m| (m - WHOLE.center()) / (SIZE * 0.5));
        let off = want - self.lean;
        if off.length() > 0.004 {
            self.lean += off * (1.0 - (-6.0 * ctx.input(|i| i.stable_dt).min(0.05)).exp());
            ctx.request_repaint();
        }
        let l = self.lean;
        const MID: f32 = 412.0;
        let (far, near) = (self.pictures.get(&ctx, "far"), self.pictures.get(&ctx, "near"));
        let at = |mid: Vec2, wide: f32, by: f32| Rect::from_center_size(pos2(MID + mid.x - l.x * by, mid.y - l.y * by * 0.4), vec2(wide, wide * 1067.0 / 2000.0));
        p.image(far.id(), at(vec2(0.0, 300.0), 1640.0, 3.0), paint::EVERY, Color32::WHITE);
        p.text(pos2(MID - l.x * 7.0, 84.0), Align2::CENTER_TOP, "Escape from", tall(30.0), ROAD);
        p.text(pos2(MID - l.x * 7.0, 92.0), Align2::CENTER_TOP, "Redmarch", black(226.0), ROAD);
        p.image(near.id(), at(vec2(0.0, 366.0), 1210.0, 15.0), paint::EVERY, Color32::WHITE);
        paint::fade(&p, Rect::from_min_max(pos2(0.0, 330.0), pos2(SIZE.x, FOOT)), soot(0.0), soot(0.97), false);
        paint::fade(&p, Rect::from_min_max(pos2(790.0, 0.0), pos2(870.0, SIZE.y)), soot(0.0), soot(0.72), true);
        p.rect_filled(Rect::from_min_max(pos2(870.0, 0.0), SIZE.to_pos2()), CornerRadius::ZERO, soot(0.72));

        let (notes, news, site, friends, pass) = {
            let k = look(&self.known);
            (k.notes.clone(), k.news.clone(), k.site.clone().flatten(), k.friends.clone(), k.pass.is_some())
        };
        // What's in the newest build, and the trailer.
        if let Some(n) = notes.first() {
            let y = 484.0;
            p.text(pos2(EDGE, y), Align2::LEFT_TOP, format!("New in build {}", n.build), bold(15.0), SUN);
            let g = paint::short(&p, &n.title, tall(38.0), PALE, 520.0);
            p.galley(pos2(EDGE, y + 18.0), g, PALE);
            if button(ui, Rect::from_min_size(pos2(EDGE, y + 74.0), vec2(142.0, 40.0)), "See what's new", false, true) {
                self.go(Page::Notes);
                self.build = 0;
            }
        }
        if self.trailer().iter().all(|p| p.is_file()) {
            let r = Rect::from_min_size(pos2(612.0, 482.0), vec2(204.0, 115.0));
            let res = ui.interact(r, ui.id().with("trailer"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let hot = ctx.animate_bool(res.id, res.hovered() || res.has_focus());
            let t = self.pictures.get(&ctx, "poster");
            paint::cover(&p, &t, r, vec2(0.5, 0.5), Color32::from_gray(150 + (105.0 * hot) as u8));
            paint::fade(&p, Rect::from_min_max(pos2(r.min.x, r.min.y + 50.0), r.max), soot(0.0), soot(0.85), false);
            p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.5_f32, PALE.gamma_multiply(0.3 + 0.7 * hot)), StrokeKind::Outside);
            let c = pos2(r.min.x + 27.0, r.max.y - 25.0);
            p.circle_filled(c, 15.0, RUST.lerp_to_gamma(HOT, hot));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-4.0, -7.0), c + vec2(8.0, 0.0), c + vec2(-4.0, 7.0)], PALE, Stroke::NONE));
            p.text(c + vec2(26.0, 0.0), Align2::LEFT_CENTER, "Watch the trailer", bold(15.0), PALE);
            if pressed(&res, "Watch the trailer") {
                self.roll();
            }
        }

        // Friends, and then the news.
        let (x, wide) = (884.0, SIZE.x - EDGE - 884.0);
        let mut y = TOP + 22.0;
        let mut to = None;
        if pass {
            let mut all: Vec<_> = friends.friends.iter().filter(|f| f.is != "offline").collect();
            all.sort_by_key(|f| (doing(&f.is).0, f.name.to_lowercase()));
            p.text(pos2(x, y), Align2::LEFT_TOP, "Friends online", tall(26.0), PALE);
            y += 38.0;
            if all.is_empty() {
                p.text(pos2(x, y), Align2::LEFT_TOP, if friends.friends.is_empty() { "Ask somebody on the Friends page." } else { "Nobody just now." }, body(15.0), DIM);
                y += 32.0;
            } else {
                for (i, f) in all.iter().take(5).enumerate() {
                    let r = Rect::from_min_size(pos2(x + 56.0 * i as f32, y), vec2(46.0, 46.0));
                    let t = self.pictures.face(&ctx, &f.name, f.look.face);
                    let (_, c, say) = doing(&f.is);
                    paint::portrait(&p, &t, r, c, true);
                    let res = ui.interact(r, ui.id().with(("face", &f.name)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{}. {say}", f.name));
                    if pressed(&res, &f.name) {
                        to = Some(Go::Friends);
                    }
                }
                y += 64.0;
            }
        }
        p.text(pos2(x, y), Align2::LEFT_TOP, "News", tall(26.0), PALE);
        y += 38.0;
        let inside = Rect::from_min_max(pos2(x, y), pos2(SIZE.x - 14.0, FOOT - 8.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inside), |ui| {
            egui::ScrollArea::vertical().id_salt("news").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut one = |ui: &mut egui::Ui, when: &str, title: &str, say: &str, go: Go| {
                    let at = ui.cursor().min;
                    let (a, b) = (ui.painter().layout(title.into(), bold(16.0), PALE, wide), {
                        let mut j = marked(say, 14.5, wide, DIM);
                        j.wrap.max_rows = 2;
                        ui.painter().layout_job(j)
                    });
                    let tall = 19.0 + a.size().y + if say.is_empty() { 0.0 } else { 3.0 + b.size().y } + 24.0;
                    let (_, res) = ui.allocate_exact_size(vec2(wide, tall), Sense::click());
                    let res = res.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    p.text(at, Align2::LEFT_TOP, when, body(13.5), SUN);
                    let y = at.y + 18.0 + a.size().y;
                    p.galley_with_override_text_color(at + vec2(0.0, 18.0), a, if res.hovered() || res.has_focus() { HOT } else { PALE });
                    if !say.is_empty() {
                        p.galley(pos2(at.x, y + 3.0), b, DIM);
                    }
                    p.hline(at.x..=at.x + wide, at.y + tall - 12.0, Stroke::new(1.0_f32, LINE));
                    if pressed(&res, title) {
                        to = Some(go);
                    }
                };
                for n in &news {
                    one(ui, &long_ago(n.made), &n.title, &n.body, Go::Thread(n.id));
                }
                for (i, n) in notes.iter().enumerate().take(12) {
                    let say = n.sections.first().and_then(|s| s.items.first()).map_or("", |s| s);
                    let when = if n.build.is_empty() { n.date.clone() } else { format!("{}, demo build {}", n.date, n.build) };
                    one(ui, &when, &n.title, say, Go::Notes(i));
                }
            });
        });
        match to {
            Some(Go::Notes(i)) => {
                self.go(Page::Notes);
                self.build = i;
            }
            Some(Go::Thread(i)) => site.iter().for_each(|s| pc::open(&format!("{}/forum/thread/{i}", s.web))),
            Some(Go::Friends) => self.go(Page::Friends),
            None => {}
        }
    }

    /// The trailer, over everything but Play.
    fn theatre(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let room = Rect::from_min_max(Pos2::ZERO, pos2(SIZE.x, FOOT));
        // (Nothing behind it can be pressed while it's on.)
        let behind = ui.interact(room, ui.id().with("behind"), Sense::click());
        p.rect_filled(room, CornerRadius::ZERO, Color32::from_black_alpha(238));
        let r = Rect::from_center_size(room.center() + vec2(0.0, 2.0), vec2(960.0, 540.0));
        let res = ui.interact(r, ui.id().with("picture"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let Some(f) = &mut self.film else { return };
        if let Some(i) = f.due() {
            match &mut self.screen {
                Some(t) => t.set(i, egui::TextureOptions::LINEAR),
                None => self.screen = Some(ctx.load_texture("film", i, egui::TextureOptions::LINEAR)),
            }
        }
        match &self.screen {
            Some(t) => p.image(t.id(), r, paint::EVERY, Color32::WHITE),
            None => p.rect_filled(r, CornerRadius::ZERO, Color32::BLACK),
        };
        let k = (f.at / f.long.max(1.0)).clamp(0.0, 1.0) as f32;
        let bar = Rect::from_min_size(pos2(r.min.x, r.max.y), vec2(r.width(), 4.0));
        p.rect_filled(bar, CornerRadius::ZERO, LINE);
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, 4.0)), CornerRadius::ZERO, HOT);
        if f.playing() || self.screen.is_none() {
            ctx.request_repaint_after(film::TICK);
        } else {
            let c = r.center();
            p.circle_filled(c, 38.0, RUST);
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-10.0, -17.0), c + vec2(19.0, 0.0), c + vec2(-10.0, 17.0)], PALE, Stroke::NONE));
        }
        if pressed(&res, "Trailer") || ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            f.hold();
        }
        let done = f.over;
        if button(ui, Rect::from_min_size(pos2(r.max.x + 14.0, r.min.y), vec2(94.0, 36.0)), "Close", false, true) || behind.clicked() || done || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            (self.film, self.screen) = (None, None);
            return;
        }
        if button(ui, Rect::from_min_size(pos2(r.max.x + 14.0, r.min.y + 46.0), vec2(94.0, 36.0)), if self.quiet { "Sound on" } else { "Sound off" }, false, true) {
            self.quiet = !self.quiet;
            self.film.iter().for_each(|f| f.volume(if self.quiet { 0.0 } else { 0.8 }));
        }
    }

    fn notes(&mut self, ui: &mut egui::Ui) {
        let notes = look(&self.known).notes.clone();
        let p = ui.painter().clone();
        let (left, right) = (Rect::from_min_max(SHEET.min, pos2(EDGE + 272.0, SHEET.max.y)), Rect::from_min_max(pos2(EDGE + 280.0, SHEET.min.y), SHEET.max));
        sheet(&p, left);
        sheet(&p, right);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left), |ui| {
            egui::ScrollArea::vertical().id_salt("builds").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, n) in notes.iter().enumerate() {
                    let (r, res) = ui.allocate_exact_size(vec2(left.width(), 52.0), Sense::click());
                    let res = res.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    row(p, r, i == self.build, res.hovered() || res.has_focus());
                    let head = if n.build.is_empty() { n.title.clone() } else { format!("Build {}", n.build) };
                    p.text(r.min + vec2(18.0, 8.0), Align2::LEFT_TOP, head, bold(16.0), PALE);
                    let g = paint::short(p, &if n.build.is_empty() { n.date.clone() } else { format!("{}: {}", n.date, n.title) }, body(13.5), DIM, left.width() - 34.0);
                    p.galley(r.min + vec2(18.0, 29.0), g, DIM);
                    if pressed(&res, &n.title) {
                        self.build = i;
                    }
                }
            });
        });
        let Some(n) = notes.get(self.build) else { return };
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_max(right.min + vec2(32.0, 0.0), right.max - vec2(4.0, 0.0))), |ui| {
            egui::ScrollArea::vertical().id_salt(("notes", self.build)).auto_shrink(false).show(ui, |ui| {
                let wide = 720.0;
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_space(18.0);
                ui.label(egui::RichText::new(if n.build.is_empty() { n.date.clone() } else { format!("Demo build {}, {}", n.build, n.date) }).font(bold(14.5)).color(SUN));
                ui.add(egui::Label::new(egui::RichText::new(&n.title).font(tall(38.0)).color(PALE)).wrap());
                for s in &n.sections {
                    ui.add_space(10.0);
                    if !s.name.is_empty() {
                        ui.label(egui::RichText::new(&s.name).font(tall(25.0)).color(PALE));
                    }
                    for i in &s.items {
                        let g = ui.painter().layout_job(marked(i, 15.5, wide, DIM));
                        let (r, _) = ui.allocate_exact_size(vec2(wide + 18.0, g.size().y), Sense::hover());
                        if ui.is_rect_visible(r) {
                            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 9.0), vec2(5.0, 5.0)), CornerRadius::ZERO, HOT);
                            ui.painter().galley(r.min + vec2(18.0, 0.0), g, DIM);
                        }
                    }
                }
                ui.add_space(24.0);
            });
        });
    }

    /// Somewhere to say that accounts aren't open, or that they need to log in first. Says whether
    /// there's an account to go on with.
    fn ready(&mut self, ui: &mut egui::Ui) -> bool {
        let (site, pass) = {
            let k = look(&self.known);
            (k.site.clone(), k.pass.is_some())
        };
        if pass {
            return true;
        }
        let p = ui.painter().clone();
        sheet(&p, SHEET);
        let at = SHEET.min + vec2(40.0, 40.0);
        let (head, say) = match site {
            None => ("Looking for the website", ""),
            Some(None) => ("The website isn't answering", "Everything else works without it. This page opens by itself as soon as it's back."),
            Some(Some(_)) if self.page == Page::Worlds => ("Log in to play with friends", "It's the same account as on the website. Up to four of you share a world, and it's kept on the server."),
            Some(Some(_)) => ("Log in to see your friends", "It's the same account as on the website. You'll see who's online and who's playing."),
        };
        p.text(at, Align2::LEFT_TOP, head, tall(38.0), PALE);
        p.galley(at + vec2(0.0, 50.0), p.layout(say.into(), body(16.0), DIM, 520.0), DIM);
        if matches!(site, Some(Some(_))) && button(ui, Rect::from_min_size(at + vec2(0.0, 118.0), vec2(120.0, 42.0)), "Log in", true, true) {
            self.go(Page::Account);
        }
        false
    }

    fn friends(&mut self, ui: &mut egui::Ui) {
        if !self.ready(ui) {
            return;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (f, busy, trouble) = {
            let k = look(&self.known);
            (k.friends.clone(), k.busy, k.trouble.clone())
        };
        let (left, right) = (Rect::from_min_max(SHEET.min, pos2(EDGE + 740.0, SHEET.max.y)), Rect::from_min_max(pos2(EDGE + 748.0, SHEET.min.y), SHEET.max));
        sheet(&p, left);
        sheet(&p, right);
        let online = f.friends.iter().filter(|f| f.is != "offline").count();
        p.text(pos2(left.max.x, left.min.y - 14.0), Align2::RIGHT_BOTTOM, if f.friends.is_empty() { String::new() } else { format!("{online} of {} online", f.friends.len()) }, body(15.0), ROAD);
        let mut act = None;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left), |ui| {
            egui::ScrollArea::vertical().id_salt("friends").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if f.friends.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(left.width(), 90.0), Sense::hover());
                    ui.painter().text(r.min + vec2(24.0, 26.0), Align2::LEFT_TOP, "Nobody yet. Ask somebody by the name on their account.", body(16.0), DIM);
                }
                let mut all = f.friends.clone();
                all.sort_by_key(|f| (doing(&f.is).0, f.name.to_lowercase()));
                for f in &all {
                    let (r, res) = ui.allocate_exact_size(vec2(left.width(), 64.0), Sense::hover());
                    let (_, c, say) = doing(&f.is);
                    let p = ui.painter().clone();
                    row(&p, r, false, res.contains_pointer());
                    let t = self.pictures.face(&ctx, &f.name, f.look.face);
                    paint::portrait(&p, &t, Rect::from_min_size(r.min + vec2(16.0, 8.0), vec2(48.0, 48.0)), c, c.is_some());
                    p.text(r.left_center() + vec2(84.0, -10.0), Align2::LEFT_CENTER, &f.name, bold(17.0), if c.is_some() { PALE } else { DIM });
                    p.text(r.left_center() + vec2(84.0, 12.0), Align2::LEFT_CENTER, say, body(14.5), c.unwrap_or(DIM).lerp_to_gamma(PALE, 0.25));
                    // (Out of the way until it's wanted, and pressed twice.)
                    let sure = self.part.as_deref() == Some(&f.name);
                    if (res.contains_pointer() || sure) && link(ui, r.right_center() - vec2(24.0, 0.0), Align2::RIGHT_CENTER, if sure { "Sure? Press again" } else { "Remove" }, body(14.5)) {
                        if sure {
                            act = Some(("unfriend", f.name.clone()));
                            self.part = None;
                        } else {
                            self.part = Some(f.name.clone());
                        }
                    }
                }
            });
        });
        let at = right.min + vec2(28.0, 24.0);
        let wide = right.width() - 56.0;
        p.text(at, Align2::LEFT_TOP, "Add a friend", tall(28.0), PALE);
        let e = field(ui, Rect::from_min_size(at + vec2(0.0, 68.0), vec2(wide - 82.0, 40.0)), &mut self.friend, "The name on their account", false, 20);
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (button(ui, Rect::from_min_size(at + vec2(wide - 72.0, 68.0), vec2(72.0, 40.0)), "Ask", true, !busy && !self.friend.trim().is_empty()) || enter) && !self.friend.trim().is_empty() {
            act = Some(("friend", std::mem::take(&mut self.friend)));
        }
        p.galley(at + vec2(0.0, 118.0), p.layout(trouble, body(14.5), SUN, wide), SUN);
        let mut y = at.y + 166.0;
        if !f.asks.is_empty() {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "They've asked you", tall(24.0), PALE);
            y += 38.0;
            for n in f.asks.iter().take(3) {
                p.galley(pos2(at.x, y + 7.0), paint::short(&p, n, bold(16.0), PALE, wide - 140.0), PALE);
                if button(ui, Rect::from_min_size(pos2(at.x + wide - 126.0, y), vec2(60.0, 34.0)), "Yes", true, !busy) {
                    act = Some(("friend", n.clone()));
                }
                if button(ui, Rect::from_min_size(pos2(at.x + wide - 58.0, y), vec2(58.0, 34.0)), "No", false, !busy) {
                    act = Some(("unfriend", n.clone()));
                }
                y += 42.0;
            }
            y += 10.0;
        }
        if !f.asked.is_empty() {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "Waiting for an answer", tall(24.0), PALE);
            y += 36.0;
            for n in f.asked.iter().take(((right.max.y - y - 10.0) / 24.0).max(0.0) as usize) {
                p.text(pos2(at.x, y), Align2::LEFT_TOP, n, body(15.0), DIM);
                y += 24.0;
            }
        }
        if let Some((what, name)) = act {
            self.befriend(&ctx, what, name);
        }
    }

    /// The worlds you share: pick one and play, make one, and say who can come in.
    fn worlds(&mut self, ui: &mut egui::Ui) {
        if !self.ready(ui) {
            return;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (worlds, friends, you, picked, busy, trouble) = {
            let k = look(&self.known);
            let who = k.pass.as_ref().map(|p| p.name.as_str()).unwrap_or_default();
            (k.worlds.iter().filter(|w| !w.alone(who)).cloned().collect::<Vec<_>>(), k.friends.friends.clone(), k.pass.as_ref().map(|p| p.name.clone()).unwrap_or_default(), k.look, k.busy, k.trouble.clone())
        };
        if let Some(w) = look(&self.known).made.take() {
            (self.world, self.sure) = (w, false);
        }
        if !worlds.iter().any(|w| w.id == self.world) {
            (self.world, self.sure) = (worlds.first().map_or(0, |w| w.id), false);
        }
        let (left, right) = (Rect::from_min_max(SHEET.min, pos2(EDGE + 440.0, SHEET.max.y)), Rect::from_min_max(pos2(EDGE + 448.0, SHEET.min.y), SHEET.max));
        sheet(&p, left);
        sheet(&p, right);
        let mut act: Option<(&'static str, i64, String)> = None;
        let low = left.max.y - 62.0;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_max(left.min, pos2(left.max.x, low - 34.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("worlds").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if worlds.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(left.width(), 100.0), Sense::hover());
                    let g = ui.painter().layout("No worlds yet. Make one here, then ask a friend in. It's kept on the server, so either of you can start it.".into(), body(15.5), DIM, left.width() - 48.0);
                    ui.painter().galley(r.min + vec2(24.0, 24.0), g, DIM);
                }
                for w in &worlds {
                    let (r, res) = ui.allocate_exact_size(vec2(left.width(), 60.0), Sense::click());
                    let (res, p) = (res.on_hover_cursor(egui::CursorIcon::PointingHand), ui.painter().clone());
                    row(&p, r, w.id == self.world, res.hovered() || res.has_focus());
                    p.galley(r.min + vec2(24.0, 10.0), paint::short(&p, &w.name, bold(17.0), PALE, left.width() - 48.0), PALE);
                    let others: Vec<&str> = w.people.iter().map(String::as_str).filter(|n| *n != you).collect();
                    let (say, c) = if !w.inside.is_empty() { (format!("{} in there now", list(&w.inside)), GREEN) } else if others.is_empty() { ("Only you so far".into(), DIM) } else { (format!("With {}", list(&others)), DIM) };
                    p.galley(r.min + vec2(24.0, 33.0), paint::short(&p, &say, body(14.5), c, left.width() - 48.0), c);
                    if pressed(&res, &w.name) {
                        (self.world, self.sure) = (w.id, false);
                    }
                }
            });
        });
        let at = pos2(left.min.x + 24.0, low);
        let wide = left.width() - 48.0;
        let e = field(ui, Rect::from_min_size(at, vec2(wide - 98.0, 40.0)), &mut self.title, "Name a new world", false, 30);
        let named = !self.title.trim().is_empty();
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (button(ui, Rect::from_min_size(at + vec2(wide - 88.0, 0.0), vec2(88.0, 40.0)), "Make it", worlds.is_empty(), !busy && named) || enter) && named {
            act = Some(("make", 0, std::mem::take(&mut self.title)));
        }

        let at = right.min + vec2(32.0, 24.0);
        let wide = right.width() - 64.0;
        let foot = right.max.y - 26.0;
        p.galley(pos2(at.x, foot - 46.0), p.layout(trouble, body(14.5), SUN, wide), SUN);
        let Some(w) = worlds.iter().find(|w| w.id == self.world) else {
            let g = p.layout("In a shared world you and up to three friends are in the same country at the same time: the same towns, the same base and the same trouble.".into(), body(16.0), DIM, wide.min(480.0));
            p.galley(at, g, DIM);
            if let Some((what, id, name)) = act {
                self.change_world(&ctx, what, id, name);
            }
            return;
        };
        p.galley(at, paint::short(&p, &w.name, tall(40.0), PALE, wide - 170.0), PALE);
        p.text(at + vec2(0.0, 47.0), Align2::LEFT_TOP, if w.mine { "Your world".to_string() } else { format!("{}'s world", w.by) }, body(15.0), DIM);
        let playing = self.game.is_some();
        if button(ui, Rect::from_min_size(at + vec2(wide - 150.0, 4.0), vec2(150.0, 52.0)), if playing { "Playing" } else { "Play here" }, true, !playing && THE_GAME.here(&self.dir)) {
            self.play(&ctx, Some(w.id));
        }
        // Four places, and who's in them.
        let mut y = at.y + 92.0;
        p.text(pos2(at.x, y), Align2::LEFT_TOP, "Who can come in", tall(24.0), PALE);
        y += 36.0;
        let gap = 10.0;
        let one = (wide - gap * 3.0) / 4.0;
        for i in 0..4 {
            let r = Rect::from_min_size(pos2(at.x + (one + gap) * i as f32, y), vec2(one, 104.0));
            let Some(n) = w.people.get(i) else {
                p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
                p.text(r.center(), Align2::CENTER_CENTER, "Free", body(14.5), AWAY);
                continue;
            };
            p.rect_filled(r, CornerRadius::ZERO, PALE.gamma_multiply(0.05));
            let inside = w.inside.contains(n);
            let face = if *n == you { picked } else { friends.iter().find(|f| f.name == *n).map_or(0, |f| f.look.face) };
            let t = self.pictures.face(&ctx, n, face);
            paint::portrait(&p, &t, Rect::from_min_size(r.min + vec2(12.0, 12.0), vec2(48.0, 48.0)), inside.then_some(GREEN), true);
            p.galley(r.min + vec2(12.0, 70.0), paint::short(&p, &if *n == you { "You".to_string() } else { n.clone() }, bold(15.0), PALE, one - 24.0), PALE);
            if w.mine && *n != you && link(ui, r.min + vec2(72.0, 14.0), Align2::LEFT_TOP, "Take off", body(13.5)) {
                act = Some(("out", w.id, n.clone()));
            }
        }
        y += 126.0;
        let more: Vec<&net::Friend> = friends.iter().filter(|f| !w.people.contains(&f.name)).collect();
        if w.mine && w.people.len() < 4 {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "Ask a friend in", tall(24.0), PALE);
            y += 36.0;
            if more.is_empty() {
                p.text(pos2(at.x, y), Align2::LEFT_TOP, if friends.is_empty() { "Add them on the Friends page first." } else { "All your friends are on the list." }, body(15.0), DIM);
            }
            // Two across, as many rows as there's room for.
            let half = (wide - 20.0) / 2.0;
            for (i, f) in more.iter().take((((foot - 40.0 - y) / 40.0).max(1.0) as usize) * 2).enumerate() {
                let q = pos2(at.x + (half + 20.0) * (i % 2) as f32, y + 40.0 * (i / 2) as f32);
                p.galley(q + vec2(0.0, 8.0), paint::short(&p, &f.name, bold(15.5), PALE, half - 70.0), PALE);
                if button(ui, Rect::from_min_size(pos2(q.x + half - 60.0, q.y), vec2(60.0, 34.0)), "Ask", false, !busy) {
                    act = Some(("ask", w.id, f.name.clone()));
                }
            }
        }
        let (what, first, sure) = if w.mine { ("drop", "Delete this world", "Press again to delete it and everything in it, for everybody") } else { ("out", "Leave this world", "Press again to leave. Your character in it is deleted") };
        if link(ui, pos2(at.x, foot), Align2::LEFT_CENTER, if self.sure { sure } else { first }, body(14.5)) && std::mem::replace(&mut self.sure, true) {
            act = Some((what, w.id, String::new()));
            self.sure = false;
        }
        if let Some((what, id, name)) = act {
            self.change_world(&ctx, what, id, name);
        }
    }

    fn account(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (site, pass, picked, busy, trouble, two) = {
            let k = look(&self.known);
            (k.site.clone(), k.pass.clone(), k.look, k.busy, k.trouble.clone(), k.two)
        };
        let Some(Some(site)) = site else {
            self.ready(ui);
            return;
        };
        let r = Rect::from_min_max(SHEET.min, pos2(EDGE + 520.0, SHEET.max.y));
        sheet(&p, r);
        let (at, wide) = (r.min + vec2(40.0, 32.0), r.width() - 80.0);
        if let Some(pass) = pass {
            (self.password, self.code) = (String::new(), String::new());
            let t = self.pictures.face(&ctx, &pass.name, picked);
            p.image(t.id(), Rect::from_min_size(at, vec2(112.0, 112.0)), paint::EVERY, Color32::WHITE);
            p.galley(at + vec2(132.0, 14.0), paint::short(&p, &pass.name, tall(44.0), PALE, wide - 132.0), PALE);
            p.text(at + vec2(132.0, 68.0), Align2::LEFT_TOP, "Logged in", body(15.0), DIM);
            p.galley(at + vec2(0.0, 138.0), p.layout("Pick your face and banner, change your password or hide when you're online on the website.".into(), body(15.5), DIM, wide), DIM);
            if button(ui, Rect::from_min_size(at + vec2(0.0, 202.0), vec2(140.0, 40.0)), "See your profile", false, true) {
                pc::open(&format!("{}/profile/{}", site.web, pass.name));
            }
            if button(ui, Rect::from_min_size(at + vec2(150.0, 202.0), vec2(160.0, 40.0)), "Change your account", false, true) {
                pc::open(&format!("{}/account", site.web));
            }
            if button(ui, Rect::from_min_size(at + vec2(320.0, 202.0), vec2(90.0, 40.0)), "Log out", false, true) {
                _ = std::fs::remove_file(kept());
                let mut k = look(&self.known);
                (k.pass, k.friends, k.worlds, k.look, k.alone, k.owner) = (None, Friends::default(), Vec::new(), 0, None, false);
                drop(k);
                std::thread::spawn(move || pass.leave());
            }
            return;
        }
        p.text(at, Align2::LEFT_TOP, "Log in", tall(38.0), PALE);
        p.text(at + vec2(0.0, 46.0), Align2::LEFT_TOP, "With the account you made on the website.", body(15.5), DIM);
        field(ui, Rect::from_min_size(at + vec2(0.0, 102.0), vec2(wide, 40.0)), &mut self.name, "Username", false, 20);
        let mut last = field(ui, Rect::from_min_size(at + vec2(0.0, 172.0), vec2(wide, 40.0)), &mut self.password, "Password", true, 200);
        let mut y = 230.0;
        if two {
            last = field(ui, Rect::from_min_size(at + vec2(0.0, 242.0), vec2(wide, 40.0)), &mut self.code, "Six figures from your authenticator app", false, 7);
            y = 300.0;
        }
        let ok = !busy && !self.name.trim().is_empty() && !self.password.is_empty() && (!two || !self.code.trim().is_empty());
        let enter = last.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if button(ui, Rect::from_min_size(at + vec2(0.0, y), vec2(130.0, 42.0)), if busy { "One moment" } else { "Log in" }, true, ok) || enter && ok {
            self.log_in(&ctx);
        }
        p.galley(at + vec2(150.0, y + 2.0), p.layout(trouble, body(14.5), SUN, wide - 150.0), SUN);
        let low = r.max.y - 26.0;
        if link(ui, pos2(at.x, low), Align2::LEFT_CENTER, "Make an account", body(15.0)) {
            pc::open(&format!("{}/account", site.web));
        }
        if link(ui, pos2(at.x + wide, low), Align2::RIGHT_CENTER, "Forgotten your password?", body(15.0)) {
            pc::open(&format!("{}/account/reset", site.web));
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (newest, site) = {
            let k = look(&self.known);
            (k.newest.clone(), k.site.clone().flatten())
        };
        let (left, right) = (Rect::from_min_max(SHEET.min, pos2(EDGE + 560.0, SHEET.max.y)), Rect::from_min_max(pos2(EDGE + 568.0, SHEET.min.y), SHEET.max));
        sheet(&p, left);
        sheet(&p, right);
        let (at, wide) = (left.min + vec2(32.0, 28.0), left.width() - 64.0);
        let line = |y: f32| Rect::from_min_size(at + vec2(0.0, y), vec2(wide, 58.0));
        if switch(ui, line(0.0), "Update the game by itself", "It fetches a new build as soon as there's one, and never while you're playing.", self.by_itself) {
            self.by_itself = !self.by_itself;
            flag("update-by-hand", !self.by_itself);
        }
        if switch(ui, line(80.0), "Get out of the way while I play", "The launcher shrinks to the taskbar when the game starts, and comes back afterwards.", self.aside) {
            self.aside = !self.aside;
            flag("stay-in-view", !self.aside);
        }
        p.hline(at.x..=at.x + wide, at.y + 166.0, Stroke::new(1.0_f32, LINE));
        // For when something's gone wrong with it.
        let y = 186.0;
        p.text(at + vec2(0.0, y), Align2::LEFT_TOP, "Mend the game", bold(16.0), PALE);
        p.galley(at + vec2(0.0, y + 24.0), p.layout("Fetches the whole game again (2 GB) and puts every file back as it should be. Your saves and settings stay.".into(), body(14.5), DIM, wide), DIM);
        let can = THE_GAME.here(&self.dir) && self.game.is_none() && !self.working();
        if button(ui, Rect::from_min_size(at + vec2(0.0, y + 76.0), vec2(if self.again { 210.0 } else { 130.0 }, 40.0)), if self.again { "Fetch all 2 GB again?" } else { "Mend it" }, false, can) && std::mem::replace(&mut self.again, true) {
            self.again = false;
            self.update_game(&ctx);
        }

        let (at, wide) = (right.min + vec2(32.0, 28.0), right.width() - 64.0);
        let mut y = at.y;
        let size = self.size.load(Ordering::Relaxed);
        for (a, b) in [
            ("This build", THE_GAME.build_here(&self.dir).map_or(if THE_GAME.here(&self.dir) { "It doesn't say".into() } else { "Not installed".into() }, |b| format!("Demo build {b}"))),
            ("Newest build", newest.map_or("Couldn't find out".into(), |b| format!("Demo build {b}"))),
            ("Room it takes", if size == 0 { "Counting".into() } else { work::size(size) }),
            ("Where it is", self.dir.display().to_string()),
        ] {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, a, body(14.5), DIM);
            let g = p.layout(b, bold(15.0), PALE, wide - 130.0);
            let tall = g.size().y.min(60.0);
            p.galley(pos2(at.x + 130.0, y), g, PALE);
            y += tall + 14.0;
            p.hline(at.x..=at.x + wide, y - 6.0, Stroke::new(1.0_f32, LINE));
            y += 4.0;
        }
        y += 12.0;
        if button(ui, Rect::from_min_size(pos2(at.x, y), vec2(160.0, 40.0)), "Open the folder", false, self.dir.is_dir()) {
            pc::show(&self.dir);
        }
        if let Some(n) = self.newer_me().filter(|_| self.game.is_none() && !self.working())
            && button(ui, Rect::from_min_size(pos2(at.x, y + 52.0), vec2(200.0, 40.0)), "Update the launcher", true, true)
        {
            self.update_me(&ctx, n);
        }
        let crash = self.dir.join("logs").join("crash.txt");
        if crash.is_file() && button(ui, Rect::from_min_size(pos2(at.x + 170.0, y), vec2(170.0, 40.0)), "Open the crash report", false, true) {
            pc::show(&crash);
        }
        if let Some(s) = &site {
            let low = right.max.y - 26.0;
            if link(ui, pos2(at.x, low), Align2::LEFT_CENTER, "Report a bug", body(15.0)) {
                pc::open(&format!("{}/bugs", s.web));
            }
            if link(ui, pos2(at.x + wide, low), Align2::RIGHT_CENTER, "Open the website", body(15.0)) {
                pc::open(&s.web);
            }
        }
    }

    /// Which build it is, how the update's going, and Play.
    fn foot(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(Rect::from_min_max(pos2(0.0, FOOT), SIZE.to_pos2()), CornerRadius::ZERO, soot(1.0));
        p.hline(0.0..=SIZE.x, FOOT, Stroke::new(1.0_f32, LINE));
        let (newest, site) = {
            let k = look(&self.known);
            (k.newest.clone(), k.site.clone().flatten())
        };
        let (there, here) = (THE_GAME.here(&self.dir), THE_GAME.build_here(&self.dir));
        let old = there && self.newer().is_some();
        let mid = (FOOT + SIZE.y) / 2.0;
        let big = Rect::from_min_size(pos2(SIZE.x - EDGE - 236.0, mid - 30.0), vec2(236.0, 60.0));
        let small = Rect::from_min_size(pos2(big.min.x - 124.0, mid - 22.0), vec2(108.0, 44.0));
        let words = |a: &str, b: &str| {
            p.text(pos2(EDGE, mid - 1.0), Align2::LEFT_BOTTOM, a, bold(18.0), PALE);
            p.text(pos2(EDGE, mid + 3.0), Align2::LEFT_TOP, b, body(14.5), DIM);
        };
        let now = self.job.as_ref().map(|j| j.now());
        if let Some(n) = &now
            && !matches!(n, Stage::Done | Stage::Failed(_) | Stage::Stopped)
        {
            let (a, b, k) = match n {
                Stage::Fetching { done, total, a_second } => {
                    let left = if *a_second > 1.0 { format!(", {} to go", work::wait(total.saturating_sub(*done) as f64 / a_second)) } else { String::new() };
                    (if self.only_me { "Updating the launcher" } else if old { "Downloading the update" } else if there { "Downloading the game again" } else { "Downloading the game" }, format!("{} of {} at {:.1} MB a second{left}", work::size(*done), work::size(*total), a_second / 1e6), *done as f32 / (*total).max(1) as f32)
                }
                Stage::Unpacking { done, total } => ("Unpacking it", format!("{} of {}", work::size(*done), work::size(*total)), *done as f32 / (*total).max(1) as f32),
                Stage::Placing => ("Putting it in place", "Your saves and settings stay as they are.".into(), 1.0),
                _ => ("Getting in touch with GitHub", String::new(), 0.0),
            };
            // An evening's play doesn't have to wait for a download: it carries on from there afterwards.
            let first = there && matches!(n, Stage::Fetching { .. });
            let bar = Rect::from_min_max(pos2(EDGE, mid + 9.0), pos2(if first { small.min.x } else { big.min.x } - 36.0, mid + 17.0));
            p.text(pos2(EDGE, mid - 4.0), Align2::LEFT_BOTTOM, a, bold(18.0), PALE);
            p.text(pos2(bar.max.x, mid - 5.0), Align2::RIGHT_BOTTOM, b, body(14.5), DIM);
            p.rect_filled(bar, CornerRadius::ZERO, LINE);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, bar.height())), CornerRadius::ZERO, HOT);
            if first {
                if button(ui, big, "Play first", true, true) {
                    self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
                    self.play_alone(&ctx);
                    return;
                }
                if button(ui, small, "Stop", false, true) {
                    self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
                }
            } else if button(ui, Rect::from_min_size(pos2(big.max.x - 108.0, small.min.y), small.size()), "Stop", false, *n != Stage::Placing) {
                self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
            }
            return;
        }
        let build = here.as_ref().map_or("Escape from Redmarch".into(), |b| format!("Demo build {b}"));
        if self.game.is_some() {
            words(&build, "You're playing now. Updates wait until you're back.");
            button(ui, big, "Playing", true, false);
            return;
        }
        if self.wants.is_some() {
            words(&build, "Finding your game on the server.");
            button(ui, big, "Starting", true, false);
            return;
        }
        match (&now, self.ended) {
            _ if self.cant.is_some() => {
                let [a, b] = self.cant.clone().unwrap_or_default();
                words(&a, &b);
            }
            (_, Some(e)) => {
                words(e, "");
                let x = pos2(EDGE, mid + 14.0);
                if let Some(s) = &site
                    && link(ui, x, Align2::LEFT_CENTER, "Report it", body(14.5))
                {
                    pc::open(&format!("{}/bugs", s.web));
                } else if site.is_none() {
                    p.text(x, Align2::LEFT_CENTER, "If it crashed, what happened is written in logs\\crash.txt in the game's folder.", body(14.5), DIM);
                }
            }
            (Some(Stage::Failed(why)), _) => {
                let g = p.layout(why.clone(), body(14.5), SUN, small.min.x - EDGE - 24.0);
                p.galley(pos2(EDGE, mid - g.size().y / 2.0), g, SUN);
            }
            _ if old => words(&format!("Demo build {} is out", newest.as_deref().unwrap_or_default()), &format!("You have build {}. Your saves and settings stay as they are.", here.as_deref().unwrap_or_default())),
            _ if there => words(&build, if newest.is_some() && here == newest { "You have the newest build." } else { "Ready to play." }),
            _ => words("The game isn't installed yet", "It's about 2 GB to download."),
        }
        if there && old {
            if button(ui, small, "Play", false, true) {
                self.play_alone(&ctx);
            }
            if button(ui, big, "Update", true, true) {
                self.update_game(&ctx);
            }
        } else if there {
            let alone = self.page == Page::Worlds && look(&self.known).pass.is_some();
            if button(ui, big, if alone { "Play alone" } else { "Play" }, !alone, true) {
                self.play_alone(&ctx);
            }
        } else if button(ui, big, "Install", true, true) {
            self.update_game(&ctx);
        }
    }
}

/// One of a list: lit when it's the one that's open, and a little when it's pointed at.
fn row(p: &egui::Painter, r: Rect, open: bool, hot: bool) {
    if open || hot {
        p.rect_filled(r, CornerRadius::ZERO, PALE.gamma_multiply(if open { 0.10 } else { 0.05 }));
    }
    if open {
        p.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), CornerRadius::ZERO, RUST);
    }
    p.hline(r.min.x + 16.0..=r.max.x - 16.0, r.max.y, Stroke::new(1.0_f32, LINE.gamma_multiply(0.7)));
}

enum Go {
    Notes(usize),
    Thread(i64),
    Friends,
}
