//! The launcher: starts the game and keeps it up to date, with the news, the patch notes, the
//! trailer, and your friends once you've logged in with the account you made on the website.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod film;
mod net;
mod pc;
#[allow(dead_code)]
#[path = "../../installer/src/work.rs"]
mod work;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, text::LayoutJob, vec2};
use net::{Friends, Pass, Trouble};
use std::{
    path::PathBuf,
    process::Child,
    sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
use work::{Job, Stage, THE_GAME, THE_LAUNCHER};

const SIZE: Vec2 = vec2(1200.0, 720.0);
const TOP: f32 = 64.0;
/// The bar along the bottom with Play in it.
const FOOT: f32 = 620.0;
const EDGE: f32 = 36.0;
const BACK: Color32 = Color32::from_rgb(17, 17, 16);
const CARD: Color32 = Color32::from_rgb(25, 25, 23);
const LINE: Color32 = Color32::from_rgb(58, 55, 47);
const GOLD: Color32 = Color32::from_rgb(203, 160, 76);
const PALE: Color32 = Color32::from_rgb(234, 226, 205);
const DIM: Color32 = Color32::from_rgb(176, 169, 152);
const RED: Color32 = Color32::from_rgb(178, 62, 38);
const GREEN: Color32 = Color32::from_rgb(126, 170, 92);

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
}

/// What the threads that go and ask have found out.
#[derive(Default)]
struct Known {
    /// None until it's been looked for.
    site: Option<Option<net::Site>>,
    notes: Vec<net::Build>,
    news: Vec<net::News>,
    newest: Option<String>,
    pass: Option<Pass>,
    friends: Friends,
    worlds: Vec<net::World>,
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
    /// What to say about how the game ended, if it didn't end well.
    ended: Option<&'static str>,
    job: Option<Arc<Job>>,
    /// Whether it fetches a new build by itself, and the last one it did that for.
    by_itself: bool,
    tried: Option<String>,
    /// A newer launcher has been put in this one's place.
    fresh: Arc<AtomicBool>,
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
    back: egui::TextureHandle,
    badge: egui::TextureHandle,
}

fn cond(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("cond".into()))
}

fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

impl Launcher {
    fn new(cc: &eframe::CreationContext) -> Self {
        let mut f = egui::FontDefinitions::empty();
        for (n, b) in [
            ("body", &include_bytes!("../../installer/art/Barlow-Regular.ttf")[..]),
            ("semi", &include_bytes!("../../installer/art/Barlow-SemiBold.ttf")[..]),
            ("cond", &include_bytes!("../../installer/art/BarlowCondensed-SemiBold.ttf")[..]),
        ] {
            f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
            f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
        }
        f.families.insert(FontFamily::Proportional, vec!["body".into()]);
        f.families.insert(FontFamily::Monospace, vec!["body".into()]);
        cc.egui_ctx.set_fonts(f);
        let mut v = egui::Visuals::dark();
        v.extreme_bg_color = Color32::from_rgb(12, 12, 11);
        v.selection.bg_fill = Color32::from_rgb(96, 76, 38);
        v.override_text_color = Some(PALE);
        cc.egui_ctx.set_visuals(v);
        let picture = |name: &str, b: &[u8]| {
            let b = image::load_from_memory(b).unwrap().into_rgba8();
            let b = egui::ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], &b);
            cc.egui_ctx.load_texture(name, b, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        };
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
            ended: None,
            job: None,
            by_itself: !by_hand().exists(),
            tried: None,
            fresh: Default::default(),
            build: 0,
            name: String::new(),
            password: String::new(),
            code: String::new(),
            friend: String::new(),
            world: 0,
            title: String::new(),
            sure: false,
            back: picture("back", include_bytes!("../../installer/art/banner.jpg")),
            badge: picture("badge", include_bytes!("../../installer/art/emblem.png")),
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

    /// On your own, or in a world you share.
    fn play(&mut self, ctx: &egui::Context, world: Option<i64>) {
        self.film = None;
        self.ended = None;
        // (Handed over where nobody else on this computer can read it, and not on the command line.)
        let way = world.and_then(|w| Some(look(&self.known).pass.as_ref()?.way_in(w))).into_iter().flatten();
        match std::process::Command::new(self.dir.join(work::EXE)).current_dir(&self.dir).envs(way).spawn() {
            Ok(c) => {
                self.game = Some((c, Instant::now()));
                look(&self.known).playing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Err(_) => self.ended = Some("The game wouldn't start. Press Update to put its files back in place."),
        }
    }

    fn working(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !matches!(j.now(), Stage::Done | Stage::Failed(_) | Stage::Stopped))
    }

    /// The build that's out, when it isn't the one that's here. (A copy that doesn't say which it is,
    /// unpacked by hand say, is left to its owner.)
    fn newer(&self) -> Option<String> {
        let newest = look(&self.known).newest.clone()?;
        THE_GAME.build_here(&self.dir).filter(|h| *h != newest).map(|_| newest)
    }

    /// Fetch what's new without being asked, once for each build. Whoever stopped it meant it.
    fn keep_up(&mut self, ctx: &egui::Context) {
        if !self.by_itself || self.game.is_some() || self.working() || look(&self.known).newest == self.tried {
            return;
        }
        if let Some(n) = self.newer() {
            self.tried = Some(n);
            self.update_game(ctx);
        }
    }

    fn update_game(&mut self, ctx: &egui::Context) {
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
            let old = mine.is_some() && work::newest().is_some_and(|n| Some(n) != mine);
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
            let (friends, worlds) = (pass.here(false).unwrap_or_default(), pass.worlds().unwrap_or_default());
            let mut k = look(known);
            (k.pass, k.friends, k.worlds, k.two) = (Some(pass), friends, worlds, false);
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
        THE_GAME.build_here(&self.dir).and_then(|b| b.split('.').next()?.parse::<u32>().ok()).is_some_and(|b| b >= 31)
    }
}

fn kept() -> PathBuf {
    pc::mine().join("pass")
}

/// There's a file here when they'd rather press Update themselves.
fn by_hand() -> PathBuf {
    pc::mine().join("update-by-hand")
}

/// The pass has been called in, or has run out.
fn out(k: &mut Known) {
    _ = std::fs::remove_file(kept());
    (k.pass, k.friends, k.worlds) = (None, Friends::default(), Vec::new());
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
                look(&k).newest = n;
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
                let w = p.worlds();
                let mut k = look(&known);
                // (Unless they've logged out while it was asking.)
                if k.pass.as_ref() == Some(&p) {
                    match f {
                        Ok(f) => {
                            k.friends = f;
                            if let Ok(w) = w {
                                k.worlds = w;
                            }
                        }
                        Err(Trouble::Out) => out(&mut k),
                        Err(_) => {}
                    }
                }
                drop(k);
                ctx.request_repaint();
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

/// `**This** and that`, with the words between the stars in the heavier letters.
fn marked(t: &str, size: f32, wide: f32, c: Color32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.wrap.max_width = wide;
    for (i, part) in t.split("**").enumerate() {
        let heavy = i % 2 == 1;
        // (The other marks the notes use mean nothing here.)
        j.append(&part.replace('`', ""), 0.0, egui::TextFormat { font_id: if heavy { semi(size) } else { body(size) }, color: if heavy { PALE } else { c }, line_height: Some(size * 1.38), ..Default::default() });
    }
    j
}

fn pressed(res: &egui::Response, label: &str) -> bool {
    res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    res.clicked()
}

fn button(ui: &mut egui::Ui, r: Rect, label: &str, main: bool, on: bool) -> bool {
    let res = ui.interact(r, ui.id().with(("button", label, r.min.x as i32, r.min.y as i32)), if on { Sense::click() } else { Sense::hover() });
    let res = if on { res.on_hover_cursor(egui::CursorIcon::PointingHand) } else { res };
    let hot = ui.ctx().animate_bool(res.id, on && (res.hovered() || res.has_focus()));
    let p = ui.painter();
    let mix = |a: Color32, b: Color32| a.lerp_to_gamma(b, hot);
    let (fill, text) = if main { (mix(GOLD, Color32::from_rgb(232, 194, 112)), BACK) } else { (mix(Color32::from_rgb(30, 29, 26), Color32::from_rgb(52, 50, 45)), PALE) };
    let dull = if on { 1.0 } else { 0.4 };
    p.rect(r, CornerRadius::same(2), fill.gamma_multiply(dull), Stroke::new(1.0_f32, if main { fill } else { mix(Color32::from_rgb(84, 80, 70), GOLD) }.gamma_multiply(dull)), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, label.to_uppercase(), cond((r.height() * 0.44).min(30.0)), text);
    on && pressed(&res, label)
}

/// Words that do something when they're pressed.
fn link(ui: &mut egui::Ui, at: Pos2, align: Align2, label: &str, f: FontId) -> bool {
    let g = ui.painter().layout_no_wrap(label.into(), f, GOLD);
    let r = align.anchor_size(at, g.size());
    let res = ui.interact(r.expand(4.0), ui.id().with(("link", label, at.x as i32, at.y as i32)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().galley_with_override_text_color(r.min, g, if res.hovered() { PALE } else { GOLD });
    if res.hovered() || res.has_focus() {
        ui.painter().hline(r.x_range(), r.max.y, Stroke::new(1.0_f32, GOLD));
    }
    pressed(&res, label)
}

fn card(p: &egui::Painter, r: Rect) {
    p.rect(r, CornerRadius::same(3), CARD.gamma_multiply(0.94), Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
}

fn field(ui: &mut egui::Ui, r: Rect, to: &mut String, label: &str, secret: bool, most: usize) -> egui::Response {
    ui.painter().text(r.min - vec2(0.0, 6.0), Align2::LEFT_BOTTOM, label, body(15.0), DIM);
    let e = ui.put(r, egui::TextEdit::singleline(to).password(secret).char_limit(most).font(body(17.0)).margin(vec2(10.0, 9.0)).id_salt(label));
    ui.painter().rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0_f32, if e.has_focus() { GOLD } else { LINE }), StrokeKind::Outside);
    e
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
        if self.fresh.load(Ordering::Relaxed) && self.game.is_none() && self.job.as_ref().is_some_and(|j| j.now() == Stage::Done) {
            self.fresh.store(false, Ordering::Relaxed);
            if std::process::Command::new(self.dir.join(work::LAUNCHER)).current_dir(&self.dir).spawn().is_ok() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        self.keep_up(ctx);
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

impl Launcher {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let whole = Rect::from_min_size(Pos2::ZERO, SIZE);
        let [w, h] = self.back.size().map(|x| x as f32);
        let u = (SIZE.x / SIZE.y * h / w).min(1.0);
        let v = (w / h * SIZE.y / SIZE.x).min(1.0);
        p.image(self.back.id(), whole, Rect::from_min_size(pos2((1.0 - u) * 0.6, (1.0 - v) * 0.5), vec2(u, v)), Color32::from_gray(58));
        self.top(ui);
        match self.page {
            Page::Home => self.home(ui),
            Page::Notes => self.notes(ui),
            Page::Worlds => self.worlds(ui),
            Page::Friends => self.friends(ui),
            Page::Account => self.account(ui),
        }
        self.foot(ui);
        p.rect_stroke(whole, CornerRadius::ZERO, Stroke::new(1.0_f32, Color32::from_rgb(74, 62, 38)), StrokeKind::Inside);
    }

    fn top(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x, TOP)), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(12, 12, 11, 225));
        p.hline(0.0..=SIZE.x, TOP, Stroke::new(1.0_f32, LINE));
        if ui.interact(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x - 100.0, TOP)), ui.id().with("drag"), Sense::drag()).drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        p.image(self.badge.id(), Rect::from_min_size(pos2(EDGE, 9.0), vec2(46.0, 46.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        p.text(pos2(EDGE + 58.0, 27.0), Align2::LEFT_BOTTOM, "ESCAPE FROM", cond(14.0), GOLD);
        p.text(pos2(EDGE + 57.0, 56.0), Align2::LEFT_BOTTOM, "REDMARCH", cond(31.0), PALE);
        let (pass, asks, site) = {
            let k = look(&self.known);
            (k.pass.as_ref().map(|p| p.name.clone()), k.friends.asks.len(), k.site.clone().flatten())
        };
        let mut x = 270.0;
        let together = self.together();
        for (page, name) in [(Page::Home, "Home"), (Page::Notes, "Patch notes"), (Page::Worlds, "Co-op"), (Page::Friends, "Friends")] {
            if page == Page::Worlds && !together {
                continue;
            }
            let g = p.layout_no_wrap(name.to_uppercase(), cond(21.0), PALE);
            let r = Rect::from_min_size(pos2(x, 0.0), vec2(g.size().x + 32.0, TOP));
            let res = ui.interact(r, ui.id().with(name), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = self.page == page;
            p.galley_with_override_text_color(pos2(x + 16.0, (TOP - g.size().y) / 2.0), g, if on || res.hovered() { PALE } else { DIM });
            if on {
                p.rect_filled(Rect::from_min_max(pos2(r.min.x + 16.0, TOP - 3.0), pos2(r.max.x - 16.0, TOP)), CornerRadius::ZERO, RED);
            }
            if page == Page::Friends && asks > 0 {
                p.circle_filled(pos2(r.max.x - 8.0, 22.0), 9.0, RED);
                p.text(pos2(r.max.x - 8.0, 22.0), Align2::CENTER_CENTER, asks.to_string(), semi(12.0), PALE);
            }
            if pressed(&res, name) {
                self.page = page;
                look(&self.known).trouble.clear();
            }
            x = r.max.x;
        }
        if let Some(s) = &site
            && link(ui, pos2(x + 16.0, TOP / 2.0), Align2::LEFT_CENTER, "Forum", semi(16.0))
        {
            pc::open(&format!("{}/forum.html", s.web));
        }
        let who = pass.clone().unwrap_or("Log in".into());
        if link(ui, pos2(SIZE.x - 116.0, TOP / 2.0), Align2::RIGHT_CENTER, &who, semi(17.0)) {
            self.page = Page::Account;
            look(&self.known).trouble.clear();
        }
        for (i, name) in ["Minimise", "Close"].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(SIZE.x - 92.0 + 46.0 * i as f32, 1.0), vec2(45.0, 34.0));
            let res = ui.interact(r, ui.id().with(name), Sense::click());
            if res.hovered() {
                p.rect_filled(r, CornerRadius::ZERO, if i == 1 { RED } else { Color32::from_rgba_unmultiplied(255, 255, 255, 26) });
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
        let p = ui.painter().clone();
        let screen = Rect::from_min_size(pos2(EDGE, TOP + 28.0), vec2(704.0, 396.0));
        self.theatre(ui, screen);
        // What's in the newest build, under it.
        let (notes, news, site) = {
            let k = look(&self.known);
            (k.notes.clone(), k.news.clone(), k.site.clone().flatten())
        };
        if let Some(n) = notes.first() {
            let y = screen.max.y + 18.0;
            p.text(pos2(EDGE, y), Align2::LEFT_TOP, format!("NEW IN BUILD {}", n.build), cond(15.0), GOLD);
            p.text(pos2(EDGE, y + 18.0), Align2::LEFT_TOP, &n.title, cond(30.0), PALE);
            let first = n.sections.iter().flat_map(|s| &s.items).find(|i| i.starts_with("**"));
            if let Some(f) = first {
                let mut j = marked(f, 15.0, 560.0, DIM);
                j.wrap.max_rows = 2;
                p.galley(pos2(EDGE, y + 54.0), p.layout_job(j), DIM);
            }
            if button(ui, Rect::from_min_size(pos2(screen.max.x - 124.0, y + 26.0), vec2(124.0, 38.0)), "Read it all", false, true) {
                (self.page, self.build) = (Page::Notes, 0);
            }
        }
        let r = Rect::from_min_max(pos2(screen.max.x + 28.0, screen.min.y), pos2(SIZE.x - EDGE, FOOT - 24.0));
        card(&p, r);
        p.text(r.min + vec2(20.0, 16.0), Align2::LEFT_TOP, "NEWS", cond(22.0), PALE);
        let mut go = None;
        let inside = Rect::from_min_max(r.min + vec2(20.0, 50.0), r.max - vec2(6.0, 10.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inside), |ui| {
            egui::ScrollArea::vertical().id_salt("news").auto_shrink(false).show(ui, |ui| {
                let wide = inside.width() - 18.0;
                let mut one = |ui: &mut egui::Ui, when: &str, title: &str, say: &str, to: Go| {
                    let at = ui.cursor().min;
                    let (a, b) = (ui.painter().layout(title.into(), semi(18.0), PALE, wide), {
                        let mut j = marked(say, 15.0, wide, DIM);
                        j.wrap.max_rows = 3;
                        ui.painter().layout_job(j)
                    });
                    let tall = 20.0 + a.size().y + if say.is_empty() { 0.0 } else { 4.0 + b.size().y } + 16.0;
                    let (_, res) = ui.allocate_exact_size(vec2(wide, tall), Sense::click());
                    let res = res.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    p.text(at, Align2::LEFT_TOP, when, semi(13.0), GOLD);
                    let y = at.y + 18.0 + a.size().y;
                    p.galley_with_override_text_color(at + vec2(0.0, 18.0), a, if res.hovered() { GOLD } else { PALE });
                    if !say.is_empty() {
                        p.galley(pos2(at.x, y + 4.0), b, DIM);
                    }
                    p.hline(at.x..=at.x + wide, at.y + tall - 7.0, Stroke::new(1.0_f32, LINE));
                    if pressed(&res, title) {
                        go = Some(to);
                    }
                };
                for n in &news {
                    one(ui, &long_ago(n.made), &n.title, &n.body, Go::Thread(n.id));
                }
                for (i, n) in notes.iter().enumerate().take(12) {
                    let say = n.sections.first().and_then(|s| s.items.first()).map_or("", |s| s);
                    let when = if n.build.is_empty() { n.date.clone() } else { format!("{}  /  Demo build {}", n.date, n.build) };
                    one(ui, &when, &n.title, say, Go::Notes(i));
                }
            });
        });
        match go {
            Some(Go::Notes(i)) => (self.page, self.build) = (Page::Notes, i),
            Some(Go::Thread(i)) => site.iter().for_each(|s| pc::open(&format!("{}/forum.html#thread-{i}", s.web))),
            None => {}
        }
    }

    /// The trailer. It waits to be asked.
    fn theatre(&mut self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().clone();
        let res = ui.interact(r, ui.id().with("trailer"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let here = self.trailer().iter().all(|p| p.is_file());
        let every = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        if let Some(f) = &mut self.film {
            if let Some(i) = f.due() {
                match &mut self.screen {
                    Some(t) => t.set(i, egui::TextureOptions::LINEAR),
                    None => self.screen = Some(ui.ctx().load_texture("film", i, egui::TextureOptions::LINEAR)),
                }
            }
            if f.over {
                (self.film, self.screen) = (None, None);
            }
        }
        match (&self.film, &self.screen) {
            (Some(f), Some(t)) => {
                p.image(t.id(), r, every, Color32::WHITE);
                let k = (f.at / f.long.max(1.0)).clamp(0.0, 1.0) as f32;
                p.rect_filled(Rect::from_min_size(pos2(r.min.x, r.max.y - 3.0), vec2(r.width() * k, 3.0)), CornerRadius::ZERO, RED);
                if f.playing() {
                    ui.ctx().request_repaint_after(film::TICK);
                }
            }
            (Some(_), None) => {
                p.rect_filled(r, CornerRadius::ZERO, Color32::BLACK);
                ui.ctx().request_repaint_after(film::TICK);
            }
            _ => {
                let [w, h] = self.back.size().map(|x| x as f32);
                let (u, v) = ((r.width() / r.height() * h / w).min(1.0), (w / h * r.height() / r.width()).min(1.0));
                p.image(self.back.id(), r, Rect::from_min_size(pos2((1.0 - u) * 0.62, (1.0 - v) * 0.5), vec2(u, v)), Color32::from_gray(225));
            }
        }
        p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0_f32, LINE), StrokeKind::Outside);
        let still = self.film.as_ref().is_none_or(|f| !f.playing());
        if still && here {
            let c = r.center();
            let hot = ui.ctx().animate_bool(res.id, res.hovered());
            p.circle(c, 40.0 + 3.0 * hot, Color32::from_rgba_unmultiplied(12, 12, 11, 205), Stroke::new(2.0_f32, GOLD));
            p.add(egui::Shape::convex_polygon(vec![c + vec2(-11.0, -17.0), c + vec2(19.0, 0.0), c + vec2(-11.0, 17.0)], PALE, Stroke::NONE));
            if self.film.is_none() {
                p.text(c + vec2(0.0, 62.0), Align2::CENTER_CENTER, "WATCH THE TRAILER", cond(19.0), PALE);
            }
        }
        // Sound on or off, while it's on.
        let mut over_it = false;
        if self.film.is_some() {
            let m = Rect::from_min_size(r.max - vec2(110.0, 42.0), vec2(98.0, 28.0));
            over_it = ui.rect_contains_pointer(m);
            if (res.hovered() || over_it || self.quiet) && button(ui, m, if self.quiet { "Sound on" } else { "Sound off" }, false, true) {
                self.quiet = !self.quiet;
                self.film.iter().for_each(|f| f.volume(if self.quiet { 0.0 } else { 0.8 }));
            }
        }
        if pressed(&res, "Trailer") && here && !over_it {
            match &mut self.film {
                Some(f) => f.hold(),
                None => self.roll(),
            }
        }
    }

    fn notes(&mut self, ui: &mut egui::Ui) {
        self.film.iter_mut().filter(|f| f.playing()).for_each(|f| f.hold());
        let notes = look(&self.known).notes.clone();
        let p = ui.painter().clone();
        let (left, right) = (Rect::from_min_max(pos2(EDGE, TOP + 28.0), pos2(EDGE + 280.0, FOOT - 24.0)), Rect::from_min_max(pos2(EDGE + 304.0, TOP + 28.0), pos2(SIZE.x - EDGE, FOOT - 24.0)));
        card(&p, left);
        card(&p, right);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left.shrink2(vec2(2.0, 8.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("builds").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, n) in notes.iter().enumerate() {
                    let (r, res) = ui.allocate_exact_size(vec2(left.width() - 14.0, 54.0), Sense::click());
                    let res = res.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    if i == self.build || res.hovered() {
                        p.rect_filled(r, CornerRadius::ZERO, if i == self.build { Color32::from_rgb(44, 41, 34) } else { Color32::from_rgb(33, 32, 29) });
                    }
                    if i == self.build {
                        p.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), CornerRadius::ZERO, GOLD);
                    }
                    let head = if n.build.is_empty() { n.title.clone() } else { format!("Demo build {}", n.build) };
                    p.text(r.min + vec2(16.0, 8.0), Align2::LEFT_TOP, head, semi(17.0), PALE);
                    let mut j = LayoutJob::simple_singleline(if n.build.is_empty() { n.date.clone() } else { format!("{}: {}", n.date, n.title) }, body(14.0), DIM);
                    j.wrap = egui::text::TextWrapping::truncate_at_width(left.width() - 40.0);
                    p.galley(r.min + vec2(16.0, 30.0), p.layout_job(j), DIM);
                    if pressed(&res, &n.title) {
                        self.build = i;
                    }
                }
            });
        });
        let Some(n) = notes.get(self.build) else { return };
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_max(right.min + vec2(28.0, 8.0), right.max - vec2(4.0, 8.0))), |ui| {
            egui::ScrollArea::vertical().id_salt(("notes", self.build)).auto_shrink(false).show(ui, |ui| {
                let wide = 720.0;
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add_space(10.0);
                ui.label(egui::RichText::new(if n.build.is_empty() { n.date.clone() } else { format!("Demo build {}, {}", n.build, n.date) }).font(semi(15.0)).color(GOLD));
                ui.add(egui::Label::new(egui::RichText::new(&n.title).font(cond(36.0)).color(PALE)).wrap());
                for s in &n.sections {
                    ui.add_space(10.0);
                    if !s.name.is_empty() {
                        ui.label(egui::RichText::new(s.name.to_uppercase()).font(cond(20.0)).color(GOLD));
                    }
                    for i in &s.items {
                        let g = ui.painter().layout_job(marked(i, 16.0, wide, DIM));
                        let (r, _) = ui.allocate_exact_size(vec2(wide + 16.0, g.size().y), Sense::hover());
                        if ui.is_rect_visible(r) {
                            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 9.0), vec2(5.0, 5.0)), CornerRadius::ZERO, RED);
                            ui.painter().galley(r.min + vec2(16.0, 0.0), g, DIM);
                        }
                    }
                }
                ui.add_space(20.0);
            });
        });
    }

    /// Somewhere to say that accounts aren't open, or that they need to log in first. Says whether
    /// there's an account to go on with.
    fn ready(&mut self, ui: &mut egui::Ui, r: Rect) -> bool {
        let (site, pass) = {
            let k = look(&self.known);
            (k.site.clone(), k.pass.is_some())
        };
        if pass {
            return true;
        }
        let p = ui.painter().clone();
        card(&p, r);
        let c = r.center();
        let (head, say) = match site {
            None => ("Looking for the website", ""),
            Some(None) => ("Accounts aren't open yet", "Everything else works without one. This page opens by itself as soon as they are."),
            Some(Some(_)) => ("Log in to see your friends", "It's the account you made on the website. You'll see who's about and who's playing."),
        };
        p.text(c - vec2(0.0, 40.0), Align2::CENTER_CENTER, head, cond(32.0), PALE);
        p.text(c, Align2::CENTER_CENTER, say, body(17.0), DIM);
        if matches!(site, Some(Some(_))) && button(ui, Rect::from_center_size(c + vec2(0.0, 56.0), vec2(180.0, 44.0)), "Log in", true, true) {
            self.page = Page::Account;
        }
        false
    }

    fn friends(&mut self, ui: &mut egui::Ui) {
        self.film.iter_mut().filter(|f| f.playing()).for_each(|f| f.hold());
        let r = Rect::from_min_max(pos2(EDGE, TOP + 28.0), pos2(SIZE.x - EDGE, FOOT - 24.0));
        if !self.ready(ui, r) {
            return;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (f, busy, trouble) = {
            let k = look(&self.known);
            (k.friends.clone(), k.busy, k.trouble.clone())
        };
        let (left, right) = (Rect::from_min_max(r.min, pos2(r.min.x + 700.0, r.max.y)), Rect::from_min_max(pos2(r.min.x + 724.0, r.min.y), r.max));
        card(&p, left);
        card(&p, right);
        let about = f.friends.iter().filter(|f| f.is != "offline").count();
        p.text(left.min + vec2(24.0, 18.0), Align2::LEFT_TOP, "FRIENDS", cond(24.0), PALE);
        p.text(pos2(left.max.x - 24.0, left.min.y + 24.0), Align2::RIGHT_TOP, format!("{about} of {} about", f.friends.len()), body(15.0), DIM);
        let mut act = None;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_max(left.min + vec2(24.0, 58.0), left.max - vec2(6.0, 10.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("friends").auto_shrink(false).show(ui, |ui| {
                if f.friends.is_empty() {
                    ui.label(egui::RichText::new("Nobody yet. Ask somebody by the name on their account.").font(body(16.0)).color(DIM));
                }
                let mut all = f.friends.clone();
                all.sort_by_key(|f| (match f.is.as_str() { "playing" => 0, "online" => 1, _ => 2 }, f.name.to_lowercase()));
                for f in &all {
                    let (r, _) = ui.allocate_exact_size(vec2(652.0, 46.0), Sense::hover());
                    let (c, say) = match f.is.as_str() {
                        "playing" => (GREEN, "In Redmarch"),
                        "online" => (GOLD, "About"),
                        _ => (Color32::from_rgb(92, 88, 78), "Away"),
                    };
                    let p = ui.painter().clone();
                    p.circle_filled(r.left_center() + vec2(7.0, 0.0), 5.0, c);
                    p.text(r.left_center() + vec2(26.0, 0.0), Align2::LEFT_CENTER, &f.name, semi(18.0), PALE);
                    p.text(r.left_center() + vec2(300.0, 0.0), Align2::LEFT_CENTER, say, body(16.0), c.lerp_to_gamma(PALE, 0.25));
                    p.hline(r.x_range(), r.max.y, Stroke::new(1.0_f32, LINE));
                    if link(ui, r.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, "Remove", body(15.0)) {
                        act = Some(("unfriend", f.name.clone()));
                    }
                }
            });
        });
        let at = right.min + vec2(24.0, 18.0);
        p.text(at, Align2::LEFT_TOP, "ASK SOMEBODY", cond(24.0), PALE);
        let wide = right.width() - 48.0;
        let e = field(ui, Rect::from_min_size(at + vec2(0.0, 62.0), vec2(wide - 96.0, 40.0)), &mut self.friend, "The name on their account", false, 20);
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (button(ui, Rect::from_min_size(at + vec2(wide - 84.0, 62.0), vec2(84.0, 40.0)), "Ask", true, !busy && !self.friend.trim().is_empty()) || enter) && !self.friend.trim().is_empty() {
            act = Some(("friend", std::mem::take(&mut self.friend)));
        }
        p.galley(at + vec2(0.0, 114.0), p.layout(trouble, body(15.0), GOLD, wide), GOLD);
        let mut y = at.y + 160.0;
        if !f.asks.is_empty() {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "THEY'VE ASKED YOU", cond(18.0), GOLD);
            y += 30.0;
            for n in f.asks.iter().take(4) {
                p.text(pos2(at.x, y + 16.0), Align2::LEFT_CENTER, n, semi(17.0), PALE);
                if button(ui, Rect::from_min_size(pos2(at.x + wide - 150.0, y), vec2(68.0, 32.0)), "Yes", true, !busy) {
                    act = Some(("friend", n.clone()));
                }
                if button(ui, Rect::from_min_size(pos2(at.x + wide - 74.0, y), vec2(74.0, 32.0)), "No", false, !busy) {
                    act = Some(("unfriend", n.clone()));
                }
                y += 42.0;
            }
            y += 8.0;
        }
        if !f.asked.is_empty() {
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "WAITING FOR AN ANSWER", cond(18.0), GOLD);
            y += 28.0;
            for n in f.asked.iter().take(((right.max.y - y - 10.0) / 26.0) as usize) {
                p.text(pos2(at.x, y), Align2::LEFT_TOP, n, body(16.0), DIM);
                y += 26.0;
            }
        }
        if let Some((what, name)) = act {
            self.befriend(&ctx, what, name);
        }
    }

    /// The worlds you share: pick one and play, make one, and say who can come in.
    fn worlds(&mut self, ui: &mut egui::Ui) {
        self.film.iter_mut().filter(|f| f.playing()).for_each(|f| f.hold());
        let r = Rect::from_min_max(pos2(EDGE, TOP + 28.0), pos2(SIZE.x - EDGE, FOOT - 24.0));
        if !self.ready(ui, r) {
            return;
        }
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (worlds, friends, you, busy, trouble) = {
            let k = look(&self.known);
            (k.worlds.clone(), k.friends.friends.clone(), k.pass.as_ref().map(|p| p.name.clone()).unwrap_or_default(), k.busy, k.trouble.clone())
        };
        if let Some(w) = look(&self.known).made.take() {
            (self.world, self.sure) = (w, false);
        }
        if !worlds.iter().any(|w| w.id == self.world) {
            (self.world, self.sure) = (worlds.first().map_or(0, |w| w.id), false);
        }
        let (left, right) = (Rect::from_min_max(r.min, pos2(r.min.x + 520.0, r.max.y)), Rect::from_min_max(pos2(r.min.x + 544.0, r.min.y), r.max));
        card(&p, left);
        card(&p, right);
        let mut act: Option<(&'static str, i64, String)> = None;
        p.text(left.min + vec2(24.0, 18.0), Align2::LEFT_TOP, "WORLDS YOU SHARE", cond(24.0), PALE);
        let low = left.max.y - 64.0;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(Rect::from_min_max(left.min + vec2(12.0, 58.0), pos2(left.max.x - 12.0, low - 14.0))), |ui| {
            egui::ScrollArea::vertical().id_salt("worlds").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if worlds.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(480.0, 60.0), Sense::hover());
                    let g = ui.painter().layout("None yet. Make one here, then ask a friend in. It's kept on the server, so either of you can start it.".into(), body(16.0), DIM, 460.0);
                    ui.painter().galley(r.min + vec2(12.0, 0.0), g, DIM);
                }
                for w in &worlds {
                    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                    let (res, p) = (res.on_hover_cursor(egui::CursorIcon::PointingHand), ui.painter().clone());
                    if w.id == self.world || res.hovered() {
                        p.rect_filled(r, CornerRadius::ZERO, if w.id == self.world { Color32::from_rgb(48, 46, 38) } else { Color32::from_rgb(34, 33, 28) });
                    }
                    if w.id == self.world {
                        p.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), CornerRadius::ZERO, RED);
                    }
                    p.text(r.min + vec2(16.0, 9.0), Align2::LEFT_TOP, &w.name, semi(19.0), PALE);
                    let others: Vec<&str> = w.people.iter().map(String::as_str).filter(|n| *n != you).collect();
                    let (say, c) = if !w.inside.is_empty() { (format!("{} in there now", list(&w.inside)), GREEN) } else if others.is_empty() { ("Only you so far".into(), DIM) } else { (format!("With {}", list(&others)), DIM) };
                    p.text(r.min + vec2(16.0, 33.0), Align2::LEFT_TOP, say, body(15.0), c);
                    if pressed(&res, &w.name) {
                        (self.world, self.sure) = (w.id, false);
                    }
                }
            });
        });
        let at = pos2(left.min.x + 24.0, low);
        let wide = left.width() - 48.0;
        let e = field(ui, Rect::from_min_size(at, vec2(wide - 104.0, 40.0)), &mut self.title, "Name a new world", false, 30);
        let named = !self.title.trim().is_empty();
        let enter = e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (button(ui, Rect::from_min_size(at + vec2(wide - 92.0, 0.0), vec2(92.0, 40.0)), "Make it", worlds.is_empty(), !busy && named) || enter) && named {
            act = Some(("make", 0, std::mem::take(&mut self.title)));
        }

        let at = right.min + vec2(24.0, 18.0);
        let wide = right.width() - 48.0;
        let foot = right.max.y - 34.0;
        p.galley(pos2(at.x, foot - 24.0 - 26.0), p.layout(trouble, body(15.0), GOLD, wide), GOLD);
        let Some(w) = worlds.iter().find(|w| w.id == self.world) else {
            let g = p.layout("In a shared world you and up to three friends are in the same country at the same time: the same towns, the same base and the same trouble.".into(), body(17.0), DIM, wide);
            p.galley(at, g, DIM);
            if let Some((what, id, name)) = act {
                self.change_world(&ctx, what, id, name);
            }
            return;
        };
        p.text(at, Align2::LEFT_TOP, &w.name, cond(34.0), PALE);
        p.text(at + vec2(0.0, 42.0), Align2::LEFT_TOP, if w.mine { "Yours".to_string() } else { format!("{}'s", w.by) }, body(15.0), DIM);
        let playing = self.game.is_some();
        if button(ui, Rect::from_min_size(at + vec2(wide - 150.0, 2.0), vec2(150.0, 50.0)), if playing { "Playing" } else { "Play here" }, true, !playing && THE_GAME.here(&self.dir)) {
            self.play(&ctx, Some(w.id));
        }
        let mut y = at.y + 84.0;
        p.text(pos2(at.x, y), Align2::LEFT_TOP, "WHO CAN COME IN", cond(18.0), GOLD);
        y += 28.0;
        let line = |y: f32| p.hline(at.x..=at.x + wide, y, Stroke::new(1.0_f32, LINE));
        for n in &w.people {
            let inside = w.inside.contains(n);
            p.circle_filled(pos2(at.x + 6.0, y + 17.0), 5.0, if inside { GREEN } else { Color32::from_rgb(92, 88, 78) });
            p.text(pos2(at.x + 22.0, y + 17.0), Align2::LEFT_CENTER, if *n == you { format!("{n} (you)") } else { n.clone() }, semi(17.0), PALE);
            if w.mine && *n != you && link(ui, pos2(at.x + wide - 4.0, y + 17.0), Align2::RIGHT_CENTER, "Take off", body(15.0)) {
                act = Some(("out", w.id, n.clone()));
            }
            y += 35.0;
            line(y - 1.0);
        }
        let more: Vec<&net::Friend> = friends.iter().filter(|f| !w.people.contains(&f.name)).collect();
        if w.mine && w.people.len() < 4 {
            y += 18.0;
            p.text(pos2(at.x, y), Align2::LEFT_TOP, "ASK A FRIEND IN", cond(18.0), GOLD);
            y += 28.0;
            if more.is_empty() {
                p.text(pos2(at.x, y), Align2::LEFT_TOP, if friends.is_empty() { "Add them on the Friends page first." } else { "All your friends are on the list." }, body(16.0), DIM);
            }
            for f in more.iter().take((((foot - 60.0 - y) / 40.0) as usize).max(1)) {
                p.text(pos2(at.x, y + 17.0), Align2::LEFT_CENTER, &f.name, semi(17.0), PALE);
                if button(ui, Rect::from_min_size(pos2(at.x + wide - 74.0, y + 1.0), vec2(74.0, 32.0)), "Ask", false, !busy) {
                    act = Some(("ask", w.id, f.name.clone()));
                }
                y += 40.0;
            }
        }
        let (what, first, sure) = if w.mine { ("drop", "Delete this world", "Press again to delete it and everything in it, for everybody") } else { ("out", "Leave this world", "Press again to leave. Your character in it is deleted") };
        if link(ui, pos2(at.x, foot), Align2::LEFT_CENTER, if self.sure { sure } else { first }, body(15.0)) {
            if std::mem::replace(&mut self.sure, true) {
                act = Some((what, w.id, String::new()));
                self.sure = false;
            }
        }
        if let Some((what, id, name)) = act {
            self.change_world(&ctx, what, id, name);
        }
    }

    fn account(&mut self, ui: &mut egui::Ui) {
        self.film.iter_mut().filter(|f| f.playing()).for_each(|f| f.hold());
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        let (site, pass, busy, trouble, two) = {
            let k = look(&self.known);
            (k.site.clone(), k.pass.clone(), k.busy, k.trouble.clone(), k.two)
        };
        let whole = Rect::from_min_max(pos2(EDGE, TOP + 28.0), pos2(SIZE.x - EDGE, FOOT - 24.0));
        let Some(Some(site)) = site else {
            self.ready(ui, whole);
            return;
        };
        let r = Rect::from_center_size(whole.center(), vec2(480.0, whole.height()));
        card(&p, r);
        let (at, wide) = (r.min + vec2(48.0, 34.0), r.width() - 96.0);
        if let Some(pass) = pass {
            (self.password, self.code) = (String::new(), String::new());
            p.text(at, Align2::LEFT_TOP, "LOGGED IN AS", cond(16.0), GOLD);
            p.text(at + vec2(0.0, 18.0), Align2::LEFT_TOP, &pass.name, cond(40.0), PALE);
            p.galley(at + vec2(0.0, 78.0), p.layout("Your friends can see when you're about and when you're playing. You can turn that off, change your password or log out everywhere on the website.".into(), body(16.0), DIM, wide), DIM);
            if button(ui, Rect::from_min_size(at + vec2(0.0, 176.0), vec2(wide, 46.0)), "Account on the website", false, true) {
                pc::open(&format!("{}/account.html", site.web));
            }
            if button(ui, Rect::from_min_size(at + vec2(0.0, 234.0), vec2(wide, 46.0)), "Log out", false, true) {
                _ = std::fs::remove_file(kept());
                let mut k = look(&self.known);
                (k.pass, k.friends, k.worlds) = (None, Friends::default(), Vec::new());
                drop(k);
                std::thread::spawn(move || pass.leave());
            }
            return;
        }
        p.text(at, Align2::LEFT_TOP, "LOG IN", cond(38.0), PALE);
        p.text(at + vec2(0.0, 46.0), Align2::LEFT_TOP, "With the account you made on the website.", body(16.0), DIM);
        field(ui, Rect::from_min_size(at + vec2(0.0, 104.0), vec2(wide, 42.0)), &mut self.name, "Name", false, 20);
        let mut last = field(ui, Rect::from_min_size(at + vec2(0.0, 178.0), vec2(wide, 42.0)), &mut self.password, "Password", true, 200);
        let mut y = 238.0;
        if two {
            last = field(ui, Rect::from_min_size(at + vec2(0.0, 252.0), vec2(wide, 42.0)), &mut self.code, "Six figures from your authenticator app", false, 7);
            y = 312.0;
        }
        let ok = !busy && !self.name.trim().is_empty() && !self.password.is_empty() && (!two || !self.code.trim().is_empty());
        let enter = last.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if button(ui, Rect::from_min_size(at + vec2(0.0, y), vec2(wide, 48.0)), if busy { "One moment" } else { "Log in" }, true, ok) || enter && ok {
            self.log_in(&ctx);
        }
        p.galley(at + vec2(0.0, y + 58.0), p.layout(trouble, body(15.0), GOLD, wide), GOLD);
        let low = r.max.y - 30.0;
        if link(ui, pos2(at.x, low), Align2::LEFT_CENTER, "Make an account", semi(16.0)) {
            pc::open(&format!("{}/account.html", site.web));
        }
        if link(ui, pos2(at.x + wide, low), Align2::RIGHT_CENTER, "Forgotten your password?", semi(16.0)) {
            pc::open(&format!("{}/account.html#reset", site.web));
        }
    }

    /// Which build it is, how the update's going, and Play.
    fn foot(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(Rect::from_min_max(pos2(0.0, FOOT), SIZE.to_pos2()), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(12, 12, 11, 236));
        p.hline(0.0..=SIZE.x, FOOT, Stroke::new(1.0_f32, LINE));
        let (newest, site) = {
            let k = look(&self.known);
            (k.newest.clone(), k.site.clone().flatten())
        };
        let (there, here) = (THE_GAME.here(&self.dir), THE_GAME.build_here(&self.dir));
        let old = there && self.newer().is_some();
        let big = Rect::from_min_size(pos2(SIZE.x - EDGE - 250.0, FOOT + 20.0), vec2(250.0, 60.0));
        let mid = FOOT + 50.0;
        let words = |a: &str, b: &str, c: Color32| {
            p.text(pos2(EDGE, mid - 2.0), Align2::LEFT_BOTTOM, a, semi(20.0), c);
            p.text(pos2(EDGE, mid + 2.0), Align2::LEFT_TOP, b, body(15.0), DIM);
        };
        let now = self.job.as_ref().map(|j| j.now());
        if let Some(n) = &now
            && !matches!(n, Stage::Done | Stage::Failed(_) | Stage::Stopped)
        {
            let (a, b, k) = match n {
                Stage::Fetching { done, total, a_second } => {
                    let left = if *a_second > 1.0 { format!(", {} to go", work::wait(total.saturating_sub(*done) as f64 / a_second)) } else { String::new() };
                    (if there { "Downloading the update" } else { "Downloading the game" }, format!("{} of {}  at {:.1} MB a second{left}", work::size(*done), work::size(*total), a_second / 1e6), *done as f32 / (*total).max(1) as f32)
                }
                Stage::Unpacking { done, total } => ("Unpacking it", format!("{} of {}", work::size(*done), work::size(*total)), *done as f32 / (*total).max(1) as f32),
                Stage::Placing => ("Putting it in place", "Your saves and settings stay as they are.".into(), 1.0),
                _ => ("Getting in touch with GitHub", String::new(), 0.0),
            };
            p.text(pos2(EDGE, FOOT + 16.0), Align2::LEFT_TOP, a, semi(18.0), PALE);
            p.text(pos2(big.min.x - 40.0, FOOT + 18.0), Align2::RIGHT_TOP, b, body(15.0), DIM);
            let bar = Rect::from_min_max(pos2(EDGE, FOOT + 50.0), pos2(big.min.x - 40.0, FOOT + 60.0));
            p.rect_filled(bar, CornerRadius::ZERO, Color32::from_rgb(44, 42, 37));
            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * k, bar.height())), CornerRadius::ZERO, GOLD);
            // An evening's play doesn't have to wait for a download: it carries on from there afterwards.
            if there && matches!(n, Stage::Fetching { .. }) {
                let small = |x: f32| Rect::from_min_size(big.min + vec2(x, 0.0), vec2(119.0, 60.0));
                if button(ui, small(0.0), "Play first", true, true) {
                    self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
                    self.play(&ctx, None);
                    return;
                }
                if button(ui, small(131.0), "Stop", false, true) {
                    self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
                }
            } else if button(ui, big, "Stop", false, *n != Stage::Placing) {
                self.job.iter().for_each(|j| j.stop.store(true, Ordering::Relaxed));
            }
            return;
        }
        let build = here.as_ref().map_or("Escape from Redmarch".into(), |b| format!("Demo build {b}"));
        if self.game.is_some() {
            words(&build, "Playing now. The launcher waits here until you're back.", PALE);
            button(ui, big, "Playing", true, false);
            return;
        }
        match (&now, self.ended) {
            (_, Some(e)) => {
                words(e, "", PALE);
                let x = pos2(EDGE, mid + 14.0);
                if let Some(s) = &site
                    && link(ui, x, Align2::LEFT_CENTER, "Report it", semi(15.0))
                {
                    pc::open(&format!("{}/bugs.html", s.web));
                } else if site.is_none() {
                    p.text(x, Align2::LEFT_CENTER, "If it was a crash, what happened is written in logs\\crash.txt in the game's folder.", body(15.0), DIM);
                }
            }
            (Some(Stage::Failed(why)), _) => {
                let g = p.layout(why.clone(), body(15.0), GOLD, big.min.x - EDGE - 180.0);
                p.galley(pos2(EDGE, mid - g.size().y / 2.0), g, GOLD);
            }
            _ if old => words(&format!("Demo build {} is out", newest.as_deref().unwrap_or_default()), &format!("You have build {}. Your saves and settings stay as they are.", here.as_deref().unwrap_or_default()), PALE),
            _ if there => words(&build, if newest.is_some() && here == newest { "You have the newest." } else { "Ready to play." }, PALE),
            _ => words("The game isn't in this folder yet", "It's about 2 GB to download.", PALE),
        }
        // (Bad news needs the room.)
        if there && self.ended.is_none() && !matches!(now, Some(Stage::Failed(_))) {
            let at = pos2(big.min.x - if old { 158.0 } else { 40.0 }, mid);
            if link(ui, at, Align2::RIGHT_CENTER, if self.by_itself { "Updates by itself: on" } else { "Updates by itself: off" }, semi(15.0)) {
                self.by_itself = !self.by_itself;
                _ = if self.by_itself { std::fs::remove_file(by_hand()) } else { std::fs::create_dir_all(pc::mine()).and_then(|()| std::fs::write(by_hand(), "")) };
            }
        }
        if there && old {
            if button(ui, Rect::from_min_size(big.min - vec2(134.0, -8.0), vec2(118.0, 44.0)), "Play", false, true) {
                self.play(&ctx, None);
            }
            if button(ui, big, "Update", true, true) {
                self.update_game(&ctx);
            }
        } else if there {
            let alone = self.page == Page::Worlds;
            if button(ui, big, if alone { "Play alone" } else { "Play" }, !alone, true) {
                self.play(&ctx, None);
            }
        } else if button(ui, big, "Install", true, true) {
            self.update_game(&ctx);
        }
    }
}

enum Go {
    Notes(usize),
    Thread(i64),
}
