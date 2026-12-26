//! The game's setup program: one small file that downloads the launcher, puts it on the Start menu
//! and opens it. The launcher downloads the game and keeps it up to date.
//! `--uninstall` takes it off.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod pc;
mod work;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::{path::PathBuf, sync::Arc, time::Duration};
use work::{GAME, Job, Stage, THE_GAME, THE_LAUNCHER};

const SIZE: Vec2 = vec2(1000.0, 640.0);
/// The strip along the top that the window's dragged by.
const TOP: f32 = 44.0;
/// Where the words start, and how wide they run.
const LEFT: f32 = 48.0;
const WIDE: f32 = 430.0;
// The launcher's colours: soot, bone and rust, and the emblem's sunset.
const BACK: Color32 = Color32::from_rgb(11, 10, 9);
const LINE: Color32 = Color32::from_rgb(57, 50, 43);
const RUST: Color32 = Color32::from_rgb(179, 58, 28);
const HOT: Color32 = Color32::from_rgb(208, 78, 40);
const SUN: Color32 = Color32::from_rgb(220, 171, 99);
const ROAD: Color32 = Color32::from_rgb(221, 210, 189);
const PALE: Color32 = Color32::from_rgb(239, 231, 216);
const DIM: Color32 = Color32::from_rgb(179, 168, 149);

/// What there is to look forward to.
const INSIDE: [(&str, &str); 4] = [
    ("16 km across", "twelve territories, eight cities, and villages all the way between"),
    ("Seven factions", "to fight, to trade with, or to answer with one of your own"),
    ("Eighteen guns", "stripped, fitted and loaded by hand"),
    ("Your own ground", "build on it, hold it, and drive home to it"),
];

/// Read one at a time while it downloads.
const NOTES: [&str; 8] = [
    "You don't know what's in a magazine until you check it.",
    "A limp costs you more than a bandage would have. Dress it.",
    "Get in good with a faction and their traders drop their prices.",
    "An axe leaves a mark, and a tree goes where the cut points it.",
    "What's in your pouch stays yours, even if you don't make it back.",
    "Fuel's worth more than money on the long roads. Fill up when you can.",
    "Most people out here will talk first. Some of them will come with you.",
    "Smoke covers the way out as well as the way in.",
];

/// How long each picture stays up, and how long one takes to turn into the next.
const STAY: f64 = 9.0;
const TURN: f64 = 1.2;
const VIEWS: [(&str, &[u8]); 5] = [
    ("Saint Orrin, on its hill", include_bytes!("../art/view-orrin.jpg")),
    ("Every truck has room in the back", include_bytes!("../art/view-truck.jpg")),
    ("Queenswell's grand avenue", include_bytes!("../art/view-queenswell.jpg")),
    ("Raise your own colours", include_bytes!("../art/view-banner.jpg")),
    ("Trees come down. Get clear", include_bytes!("../art/view-felling.jpg")),
];

fn main() -> eframe::Result {
    let mut args = std::env::args_os().skip(1);
    // The copy left in the game's folder is called Uninstall, and does that when it's double-clicked too.
    let called = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.eq_ignore_ascii_case("uninstall"))).unwrap_or(false);
    let off = args.next().is_some_and(|a| a == "--uninstall") || called;
    let mut dir = pc::usual_place();
    if off {
        let here = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf()));
        match args.next() {
            Some(d) => dir = PathBuf::from(d),
            None => {
                dir = here.unwrap_or(dir);
                if pc::step_aside(&dir) {
                    return Ok(());
                }
            }
        }
    }
    let icon = image::load_from_memory(include_bytes!("../art/icon.png")).unwrap().into_rgba8();
    let icon = egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() };
    let title = if off { format!("Remove {GAME}") } else { format!("{GAME} Setup") };
    let window = egui::ViewportBuilder::default().with_title(title).with_inner_size(SIZE).with_resizable(false).with_maximize_button(false).with_decorations(false).with_icon(icon);
    eframe::run_native("escape-from-redmarch-setup", eframe::NativeOptions { viewport: window, centered: true, ..Default::default() }, Box::new(move |cc| Ok(Box::new(Setup::new(cc, dir, off)))))
}

#[derive(PartialEq)]
enum Page {
    Start,
    Working,
    Remove,
    Removed(Result<(), String>),
}

struct Setup {
    page: Page,
    dir: String,
    changing: bool,
    desktop: bool,
    keep: bool,
    job: Arc<Job>,
    /// The newest build there is, once GitHub has answered.
    newest: Arc<std::sync::Mutex<Option<String>>>,
    /// Places in the game, turning over while it downloads.
    views: Vec<egui::TextureHandle>,
    /// The launcher's own picture: the street, and the three people in front of it.
    far: egui::TextureHandle,
    near: egui::TextureHandle,
    badge: egui::TextureHandle,
    since: Option<f64>,
}

/// For the name of the game.
fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}

fn tall(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("tall".into()))
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

impl Setup {
    fn new(cc: &eframe::CreationContext, dir: PathBuf, off: bool) -> Self {
        let mut f = egui::FontDefinitions::empty();
        for (n, b) in [
            ("body", &include_bytes!("../../launcher/art/Sofia-Regular.ttf")[..]),
            ("bold", &include_bytes!("../../launcher/art/Sofia-Bold.ttf")[..]),
            ("tall", &include_bytes!("../../launcher/art/Tall-Heavy.ttf")[..]),
            ("black", &include_bytes!("../../launcher/art/Tall-Black.ttf")[..]),
        ] {
            f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
            f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
        }
        f.families.insert(FontFamily::Proportional, vec!["body".into()]);
        f.families.insert(FontFamily::Monospace, vec!["body".into()]);
        cc.egui_ctx.set_fonts(f);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let open = |name: &str, file: &[u8]| {
            let b = image::load_from_memory(file).unwrap().into_rgba8();
            let b = egui::ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], &b);
            cc.egui_ctx.load_texture(name, b, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
        };
        let views = VIEWS.iter().map(|(name, jpg)| open(name, jpg)).collect();
        let badge = open("badge", include_bytes!("../art/emblem.png"));
        let far = open("far", include_bytes!("../../launcher/art/key-far.jpg"));
        let near = open("near", include_bytes!("../../launcher/art/key-near.webp"));
        let newest = Arc::new(std::sync::Mutex::new(None));
        if !off {
            let (n, ctx) = (newest.clone(), cc.egui_ctx.clone());
            std::thread::spawn(move || {
                *n.lock().unwrap() = work::newest();
                ctx.request_repaint();
            });
        }
        Self {
            page: if off { Page::Remove } else { Page::Start },
            dir: dir.display().to_string(),
            changing: false,
            desktop: true,
            keep: true,
            job: Default::default(),
            newest,
            views,
            far,
            near,
            badge,
            since: None,
        }
    }

    fn begin(&mut self, ctx: &egui::Context) {
        let job = Arc::new(Job::default());
        let (dir, desktop) = (PathBuf::from(self.dir.trim()), self.desktop);
        (self.job, self.page, self.changing) = (job.clone(), Page::Working, false);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if job.install(&THE_LAUNCHER, &dir, pc::free) {
                pc::settle_in(&dir, desktop);
            }
            ctx.request_repaint();
        });
    }

    fn play(&self) {
        let dir = PathBuf::from(self.dir.trim());
        _ = std::process::Command::new(work::front(&dir)).arg("--get").current_dir(&dir).spawn();
    }
}

/// The same buttons as the launcher's. The main one is filled in.
fn button(ui: &mut egui::Ui, at: Pos2, wide: f32, label: &str, main: bool) -> bool {
    let r = Rect::from_min_size(at, vec2(wide, 46.0));
    let res = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = ui.ctx().animate_bool(res.id, res.hovered() || res.has_focus());
    let p = ui.painter();
    if main {
        p.rect_filled(r, CornerRadius::same(2), RUST.lerp_to_gamma(HOT, hot));
    } else {
        p.rect(r, CornerRadius::same(2), PALE.gamma_multiply(0.14 * hot), Stroke::new(1.5_f32, PALE.gamma_multiply(0.55 + 0.45 * hot)), StrokeKind::Inside);
    }
    if res.has_focus() {
        p.rect_stroke(r.expand(3.0), CornerRadius::same(3), Stroke::new(1.5_f32, SUN), StrokeKind::Inside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, label, if main { tall(25.0) } else { bold(15.5) }, PALE);
    res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    res.clicked()
}

fn tick(ui: &mut egui::Ui, at: Pos2, on: &mut bool, label: &str) {
    let r = Rect::from_min_size(at, vec2(360.0, 24.0));
    let res = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if res.clicked() {
        *on = !*on;
    }
    let p = ui.painter();
    let b = Rect::from_min_size(at + vec2(0.0, 3.0), vec2(18.0, 18.0));
    p.rect(b, CornerRadius::same(2), if *on { RUST } else { BACK }, Stroke::new(1.0_f32, if res.hovered() || res.has_focus() { SUN } else if *on { RUST } else { Color32::from_rgb(92, 85, 74) }), StrokeKind::Inside);
    if *on {
        p.line(vec![b.min + vec2(4.0, 9.5), b.min + vec2(7.8, 13.2), b.min + vec2(14.2, 5.4)], Stroke::new(2.2_f32, PALE));
    }
    p.text(at + vec2(28.0, 12.0), Align2::LEFT_CENTER, label, FontId::proportional(16.0), PALE);
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BACK)).show(ctx, |ui| self.draw(ui));
        if self.page == Page::Working {
            // (As smooth as it goes while one picture turns into the next.)
            let t = ctx.input(|i| i.time) - self.since.unwrap_or_default();
            ctx.request_repaint_after(Duration::from_millis(if t % STAY > STAY - TURN - 0.1 { 16 } else { 33 }));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Setup {
    /// The pictures behind everything, slowly closing in, with the dark they fade into on the left.
    fn backdrop(&mut self, ui: &egui::Ui) {
        let p = ui.painter();
        let time = ui.input(|i| i.time);
        // While it works the pictures turn over; the first one stays up otherwise.
        let at = if self.page == Page::Working { time - *self.since.get_or_insert(time) } else { 0.0 };
        let (n, into) = ((at / STAY) as usize, ((at % STAY - (STAY - TURN)) / TURN).clamp(0.0, 1.0) as f32);
        let whole = Rect::from_min_size(Pos2::ZERO, SIZE);
        let every = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let show = |n: usize, age: f32, alpha: f32| {
            let v = &self.views[n % self.views.len()];
            let [w, h] = v.size().map(|x| x as f32);
            // The middle of it, as much as fills the window, and a little less as time goes by.
            let k = 1.0 - 0.055 * (age / STAY as f32);
            let (u, t) = ((SIZE.x / SIZE.y * h / w).min(1.0) * k, k);
            let from = pos2((1.0 - u) * 0.62, (1.0 - t) * 0.5);
            p.image(v.id(), whole, Rect::from_min_size(from, vec2(u, t)), Color32::from_gray(225).gamma_multiply(alpha));
        };
        let age = (at % STAY) as f32;
        if self.page == Page::Working {
            show(n, age, 1.0);
            if into > 0.0 {
                show(n + 1, age - STAY as f32, into);
            }
        } else {
            let wide = |x: f32, y: f32, w: f32| Rect::from_center_size(pos2(x, y), vec2(w, w * 1067.0 / 2000.0));
            p.image(self.far.id(), wide(770.0, 290.0, 1560.0), every, Color32::WHITE);
            p.image(self.near.id(), wide(806.0, 372.0, 1130.0), every, Color32::WHITE);
        }
        let dark = |a: u8| Color32::from_rgba_unmultiplied(BACK.r(), BACK.g(), BACK.b(), a);
        let mut shade = egui::Mesh::default();
        let mut strip = |pts: [(Pos2, Color32); 4]| {
            let i = shade.vertices.len() as u32;
            for (at, c) in pts {
                shade.colored_vertex(at, c);
            }
            shade.add_triangle(i, i + 1, i + 2);
            shade.add_triangle(i + 1, i + 3, i + 2);
        };
        let mut across = |x0: f32, x1: f32, a0: u8, a1: u8| strip([(pos2(x0, 0.0), dark(a0)), (pos2(x1, 0.0), dark(a1)), (pos2(x0, SIZE.y), dark(a0)), (pos2(x1, SIZE.y), dark(a1))]);
        across(0.0, 420.0, 250, 228);
        across(420.0, 700.0, 228, 0);
        let mut down = |y0: f32, y1: f32, a0: u8, a1: u8| strip([(pos2(0.0, y0), dark(a0)), (pos2(SIZE.x, y0), dark(a0)), (pos2(0.0, y1), dark(a1)), (pos2(SIZE.x, y1), dark(a1))]);
        down(0.0, 90.0, 190, 0);
        down(SIZE.y - 130.0, SIZE.y, 0, 200);
        p.add(shade);
        // What you're looking at, and how far through the pictures it is.
        let (one, right) = (n % self.views.len(), SIZE.x - 34.0);
        if self.page == Page::Working {
            p.text(pos2(right, SIZE.y - 46.0), Align2::RIGHT_BOTTOM, VIEWS[one].0, bold(15.0), PALE.gamma_multiply(1.0 - into));
            for i in 0..self.views.len() {
                let x = right - 22.0 * (self.views.len() - i) as f32 + 4.0;
                p.rect_filled(Rect::from_min_size(pos2(x, SIZE.y - 36.0), vec2(18.0, 3.0)), CornerRadius::ZERO, if i == one { HOT } else { PALE.gamma_multiply(0.25) });
            }
        }
        p.rect_stroke(whole, CornerRadius::ZERO, Stroke::new(1.0_f32, LINE), StrokeKind::Inside);
    }

    /// The strip along the top: it drags the window, and has the two buttons a window needs.
    fn top(&self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let drag = ui.interact(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x - 100.0, TOP)), ui.id().with("drag"), Sense::drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        for (i, name) in ["Minimise", "Close"].into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(SIZE.x - 92.0 + 46.0 * i as f32, 1.0), vec2(45.0, 34.0));
            let res = ui.interact(r, ui.id().with(name), Sense::click());
            res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            let p = ui.painter();
            if res.hovered() {
                p.rect_filled(r, CornerRadius::ZERO, if i == 1 { RUST } else { Color32::from_rgba_unmultiplied(255, 255, 255, 26) });
            }
            let (c, pen) = (r.center(), Stroke::new(1.4_f32, PALE));
            if i == 0 {
                p.line_segment([c + vec2(-5.5, 0.0), c + vec2(5.5, 0.0)], pen);
            } else {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], pen);
                p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], pen);
            }
            if res.clicked() {
                ctx.send_viewport_cmd(if i == 0 { egui::ViewportCommand::Minimized(true) } else { egui::ViewportCommand::Close });
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        self.backdrop(ui);
        self.top(ui);
        let p = ui.painter().clone();
        let time = ui.input(|i| i.time);
        // The badge and the name.
        p.image(self.badge.id(), Rect::from_min_size(pos2(LEFT, 14.0), vec2(30.0, 30.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        p.text(pos2(LEFT + 1.0, 58.0), Align2::LEFT_TOP, "Escape from", tall(23.0), ROAD);
        p.text(pos2(LEFT - 3.0, 64.0), Align2::LEFT_TOP, "Redmarch", black(112.0), ROAD);

        let line = |y: f32, t: &str, f: FontId, c: Color32| {
            let g = p.layout(t.to_string(), f, c, WIDE);
            p.galley(pos2(LEFT, y), g, c);
        };
        let body = || FontId::proportional(16.0);
        const HEAD: f32 = 194.0;
        const SAY: f32 = 231.0;
        const FOOT: f32 = SIZE.y - 46.0 - 40.0;
        match &self.page {
            Page::Start => {
                let at = PathBuf::from(self.dir.trim());
                let (there, newest) = (THE_LAUNCHER.here(&at), self.newest.lock().unwrap().clone());
                let latest = there && newest.is_some() && THE_LAUNCHER.build_here(&at) == newest;
                let head = if latest {
                    "You have the launcher"
                } else if there {
                    "There's a newer launcher"
                } else if THE_GAME.here(&at) {
                    "The game has a launcher now"
                } else {
                    "Ready to install"
                };
                line(HEAD, head, tall(28.0), PALE);
                line(SAY, if latest { "It keeps the game up to date by itself. If something's wrong with it, you can put it in place again." } else { "This puts the launcher on your Start menu. The launcher downloads the game, about 2 GB, and keeps it up to date. Your saves stay as they are." }, body(), DIM);
                for (i, (what, more)) in INSIDE.iter().enumerate() {
                    let y = 300.0 + 41.0 * i as f32;
                    p.rect_filled(Rect::from_min_size(pos2(LEFT, y + 3.0), vec2(3.0, 32.0)), CornerRadius::ZERO, HOT);
                    p.text(pos2(LEFT + 14.0, y - 1.0), Align2::LEFT_TOP, *what, bold(15.5), PALE);
                    p.text(pos2(LEFT + 14.0, y + 20.0), Align2::LEFT_TOP, *more, FontId::proportional(14.0), DIM);
                }
                p.text(pos2(LEFT, 474.0), Align2::LEFT_TOP, "Where to", bold(14.0), SUN);
                if self.changing {
                    let r = Rect::from_min_size(pos2(LEFT, 490.0), vec2(WIDE - 70.0, 30.0));
                    ui.put(r, egui::TextEdit::singleline(&mut self.dir).font(body()).margin(vec2(8.0, 6.0)));
                } else {
                    // (A long one loses its middle, not its end.)
                    let fits = |t: &str| p.layout_no_wrap(t.to_string(), body(), PALE).size().x < WIDE - 74.0;
                    let mut shown = self.dir.clone();
                    let all: Vec<char> = shown.chars().collect();
                    let mut cut = 1;
                    while !fits(&shown) && cut * 2 + 8 < all.len() {
                        let half = (all.len() - cut) / 2;
                        shown = all[..half].iter().collect::<String>() + "…" + &all[half + cut..].iter().collect::<String>();
                        cut += 1;
                    }
                    p.text(pos2(LEFT, 505.0), Align2::LEFT_CENTER, shown, body(), PALE);
                }
                let r = Rect::from_min_size(pos2(LEFT + WIDE - 60.0, 490.0), vec2(60.0, 30.0));
                let res = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                p.text(r.right_center(), Align2::RIGHT_CENTER, if self.changing { "Done" } else { "Change" }, bold(16.0), if res.hovered() || res.has_focus() { PALE } else { SUN });
                if res.clicked() {
                    self.changing = !self.changing;
                }
                let mut go = false;
                tick(ui, pos2(LEFT, 524.0), &mut self.desktop, "Put a shortcut on the desktop too");
                if button(ui, pos2(LEFT, FOOT + 6.0), 220.0, if latest { "Open it" } else if there { "Update" } else { "Install" }, true) {
                    if latest {
                        self.play();
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        go = true;
                    }
                }
                if latest && button(ui, pos2(LEFT + 234.0, FOOT + 6.0), 170.0, "Install again", false) {
                    go = true;
                }
                if go && !self.dir.trim().is_empty() {
                    let ctx = ui.ctx().clone();
                    self.begin(&ctx);
                }
            }
            Page::Working => {
                let now = self.job.now();
                let mut done_with = 0;
                let head: String;
                let (mut say, mut k) = (String::new(), None);
                match &now {
                    Stage::Asking => head = "Getting in touch with GitHub".into(),
                    Stage::Fetching { done, total, a_second } => {
                        head = "Downloading the launcher".into();
                        let left = if *a_second > 1.0 { format!(", {} to go", work::wait((total - done) as f64 / a_second)) } else { String::new() };
                        say = format!("{} of {}  at {:.1} MB a second{left}", work::size(*done), work::size(*total), a_second / 1e6);
                        k = Some(*done as f32 / (*total).max(1) as f32);
                        done_with = 1;
                    }
                    Stage::Unpacking { done, total } => {
                        head = "Unpacking".into();
                        say = format!("{} of {}", work::size(*done), work::size(*total));
                        k = Some(*done as f32 / (*total).max(1) as f32);
                        done_with = 2;
                    }
                    Stage::Placing => {
                        head = "Putting it in place".into();
                        done_with = 3;
                    }
                    Stage::Done => {
                        head = "The launcher's ready".into();
                        say = "It's on your Start menu. Open it now and it starts downloading the game. You can read the news and watch the trailer while you wait.".into();
                        done_with = 4;
                    }
                    Stage::Failed(e) => {
                        head = "That didn't work".into();
                        say = e.clone();
                    }
                    Stage::Stopped => {
                        head = "Stopped".into();
                        say = "What's been downloaded so far is kept, so it carries on from there next time.".into();
                    }
                }
                line(HEAD, &head, tall(28.0), PALE);
                let wrong = matches!(now, Stage::Failed(_) | Stage::Stopped);
                let over = wrong || now == Stage::Done;
                if over {
                    line(SAY, &say, body(), DIM);
                } else {
                    // How far along, big enough to read from across the room.
                    let big = k.map_or(String::new(), |k| format!("{:.0}%", (k * 100.0).floor()));
                    p.text(pos2(LEFT - 2.0, 230.0), Align2::LEFT_TOP, big, tall(64.0), PALE);
                    let r = Rect::from_min_size(pos2(LEFT, 308.0), vec2(WIDE, 8.0));
                    p.rect_filled(r, CornerRadius::same(1), Color32::from_rgba_unmultiplied(255, 255, 255, 28));
                    let f = match k {
                        Some(k) => Rect::from_min_size(r.min, vec2(r.width() * k.clamp(0.0, 1.0), r.height())),
                        // Nothing to count yet: a piece going to and fro.
                        None => Rect::from_min_size(r.min + vec2(((time as f32 * 1.4).sin() * 0.5 + 0.5) * r.width() * 0.8, 0.0), vec2(r.width() * 0.2, r.height())),
                    };
                    p.rect_filled(f, CornerRadius::same(1), HOT);
                    line(326.0, &say, body(), DIM);
                }
                if !wrong {
                    // The road there, a stop at a time.
                    let pen = |on: bool| Stroke::new(2.0_f32, if on { HOT } else { PALE.gamma_multiply(0.22) });
                    for (i, name) in ["Find the newest launcher", "Download it", "Unpack it", "Put it in place"].into_iter().enumerate() {
                        let c = pos2(LEFT + 9.0, 382.0 + 31.0 * i as f32);
                        if i < 3 {
                            p.line_segment([c + vec2(0.0, 9.0), c + vec2(0.0, 22.0)], pen(i < done_with));
                        }
                        if i < done_with {
                            p.circle_filled(c, 9.0, RUST);
                            p.line(vec![c + vec2(-4.2, 0.2), c + vec2(-1.2, 3.4), c + vec2(4.4, -3.4)], Stroke::new(2.0_f32, PALE));
                        } else {
                            p.circle_stroke(c, 8.0, pen(i == done_with));
                            if i == done_with {
                                p.circle_filled(c, 2.6 + 0.9 * (time as f32 * 3.0).sin(), HOT);
                            }
                        }
                        p.text(c + vec2(22.0, 0.0), Align2::LEFT_CENTER, name, if i == done_with { bold(16.0) } else { body() }, if i <= done_with { PALE } else { DIM.gamma_multiply(0.6) });
                    }
                    if !over {
                        let note = (time / 8.0) as usize % NOTES.len();
                        let seen = ((time % 8.0) / 0.6).min((8.0 - time % 8.0) / 0.6).clamp(0.0, 1.0) as f32;
                        p.text(pos2(LEFT, 507.0), Align2::LEFT_TOP, "Worth knowing", bold(14.0), SUN.gamma_multiply(seen));
                        line(525.0, NOTES[note], FontId::proportional(15.0), PALE.gamma_multiply(seen));
                    }
                }
                let close = |ui: &mut egui::Ui| {
                    if button(ui, pos2(LEFT + 234.0, FOOT + 6.0), 130.0, "Close", false) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                };
                match now {
                    Stage::Done => {
                        if button(ui, pos2(LEFT, FOOT + 6.0), 220.0, "Open the launcher", true) {
                            self.play();
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        close(ui);
                    }
                    Stage::Failed(_) | Stage::Stopped => {
                        if button(ui, pos2(LEFT, FOOT + 6.0), 220.0, "Try again", true) {
                            self.page = Page::Start;
                        }
                        close(ui);
                    }
                    Stage::Placing => {}
                    _ => {
                        if button(ui, pos2(LEFT, FOOT + 6.0), 130.0, "Cancel", false) {
                            self.job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                }
            }
            Page::Remove => {
                line(HEAD, "Remove Escape from Redmarch?", tall(28.0), PALE);
                line(SAY, &format!("It'll be taken out of {}.", self.dir), body(), DIM);
                tick(ui, pos2(LEFT, 524.0), &mut self.keep, "Keep my saves and settings");
                if button(ui, pos2(LEFT, FOOT + 6.0), 170.0, "Remove", true) {
                    let r = work::remove(&PathBuf::from(&self.dir), self.keep).map(|_| pc::move_out());
                    self.page = Page::Removed(r);
                }
                if button(ui, pos2(LEFT + 184.0, FOOT + 6.0), 130.0, "Cancel", false) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Page::Removed(r) => {
                match r {
                    Ok(()) => line(HEAD, "It's been removed", tall(28.0), PALE),
                    Err(e) => {
                        line(HEAD, "That didn't work", tall(28.0), PALE);
                        line(SAY, e, body(), DIM);
                    }
                }
                if button(ui, pos2(LEFT, FOOT + 6.0), 150.0, "Close", true) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}
