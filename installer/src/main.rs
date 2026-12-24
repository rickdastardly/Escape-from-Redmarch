//! The game's setup program: one small file that downloads all of the game, unpacks it, puts it
//! on the Start menu and starts it. Run again, it updates the game and leaves your saves alone.
//! `--uninstall` takes it off.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod pc;
mod work;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::{path::PathBuf, sync::Arc, time::Duration};
use work::{GAME, Job, Stage};

const SIZE: Vec2 = vec2(860.0, 600.0);
const BANNER: f32 = 360.0;
const BACK: Color32 = Color32::from_rgb(17, 17, 16);
const GOLD: Color32 = Color32::from_rgb(203, 160, 76);
const PALE: Color32 = Color32::from_rgb(234, 226, 205);
const DIM: Color32 = Color32::from_rgb(152, 146, 132);

/// How long each picture stays up, and how long one takes to turn into the next.
const STAY: f64 = 9.0;
const TURN: f64 = 1.2;
const VIEWS: [(&str, &[u8]); 6] = [
    ("", include_bytes!("../art/banner.jpg")),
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
    let window = egui::ViewportBuilder::default().with_title(title).with_inner_size(SIZE).with_resizable(false).with_maximize_button(false).with_icon(icon);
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
    since: Option<f64>,
}

fn cond(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("cond".into()))
}

fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

impl Setup {
    fn new(cc: &eframe::CreationContext, dir: PathBuf, off: bool) -> Self {
        let mut f = egui::FontDefinitions::empty();
        for (n, b) in [("body", &include_bytes!("../art/Barlow-Regular.ttf")[..]), ("semi", &include_bytes!("../art/Barlow-SemiBold.ttf")[..]), ("cond", &include_bytes!("../art/BarlowCondensed-SemiBold.ttf")[..])] {
            f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
            f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
        }
        f.families.insert(FontFamily::Proportional, vec!["body".into()]);
        f.families.insert(FontFamily::Monospace, vec!["body".into()]);
        cc.egui_ctx.set_fonts(f);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let views = VIEWS.iter().map(|(name, jpg)| {
            let b = image::load_from_memory(jpg).unwrap().into_rgba8();
            let b = egui::ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], &b);
            cc.egui_ctx.load_texture(*name, b, egui::TextureOptions::LINEAR)
        });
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
            views: views.collect(),
            since: None,
        }
    }

    fn begin(&mut self, ctx: &egui::Context) {
        let job = Arc::new(Job::default());
        let (dir, desktop) = (PathBuf::from(self.dir.trim()), self.desktop);
        (self.job, self.page, self.changing) = (job.clone(), Page::Working, false);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if job.install(&dir, pc::free) {
                pc::settle_in(&dir, desktop);
            }
            ctx.request_repaint();
        });
    }

    fn play(&self) {
        let dir = PathBuf::from(self.dir.trim());
        _ = std::process::Command::new(dir.join(work::EXE)).current_dir(&dir).spawn();
    }
}

/// A button the way the game's menus have them. The main one is filled in.
fn button(ui: &mut egui::Ui, right: Pos2, wide: f32, label: &str, main: bool) -> bool {
    let r = Rect::from_min_size(pos2(right.x - wide, right.y), vec2(wide, 44.0));
    let res = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = res.hovered() || res.has_focus();
    let p = ui.painter();
    let (fill, text) = if main { (if hot { Color32::from_rgb(224, 182, 96) } else { GOLD }, BACK) } else { (if hot { Color32::from_rgb(44, 43, 40) } else { Color32::from_rgb(28, 28, 26) }, PALE) };
    p.rect(r, CornerRadius::same(2), fill, Stroke::new(1.0_f32, if main { fill } else { Color32::from_rgb(70, 67, 60) }), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, label.to_uppercase(), cond(19.0), text);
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
    p.rect(b, CornerRadius::same(2), if *on { GOLD } else { Color32::from_rgb(28, 28, 26) }, Stroke::new(1.0_f32, if *on || res.hovered() { GOLD } else { Color32::from_rgb(90, 86, 76) }), StrokeKind::Inside);
    if *on {
        p.line(vec![b.min + vec2(4.0, 9.5), b.min + vec2(7.8, 13.2), b.min + vec2(14.2, 5.4)], Stroke::new(2.2_f32, BACK));
    }
    p.text(at + vec2(28.0, 12.0), Align2::LEFT_CENTER, label, FontId::proportional(16.0), PALE);
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BACK)).show(ctx, |ui| self.draw(ui));
        if self.page == Page::Working {
            // (Smoothly while one picture turns into the next.)
            let t = ctx.input(|i| i.time) - self.since.unwrap_or_default();
            ctx.request_repaint_after(Duration::from_millis(if t % STAY > STAY - TURN - 0.1 { 16 } else { 100 }));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Setup {
    fn draw(&mut self, ui: &mut egui::Ui) {
        let top = Rect::from_min_size(Pos2::ZERO, vec2(SIZE.x, BANNER));
        let p = ui.painter().clone();
        // While it works the pictures turn over; the first one stays up otherwise.
        let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let time = ui.input(|i| i.time);
        let at = if self.page == Page::Working { time - *self.since.get_or_insert(time) } else { 0.0 };
        let (n, into) = ((at / STAY) as usize, ((at % STAY - (STAY - TURN)) / TURN).clamp(0.0, 1.0) as f32);
        let (one, next) = (n % self.views.len(), (n + 1) % self.views.len());
        p.image(self.views[one].id(), top, whole, Color32::from_gray(205));
        if into > 0.0 {
            p.image(self.views[next].id(), top, whole, Color32::from_rgba_unmultiplied(205, 205, 205, (into * 255.0) as u8));
        }
        // Down into the dark.
        let mut shade = egui::Mesh::default();
        for (y, a) in [(BANNER * 0.35, 0), (BANNER * 0.75, 170), (BANNER, 255)] {
            for x in [0.0, SIZE.x] {
                shade.colored_vertex(pos2(x, y), Color32::from_rgba_unmultiplied(BACK.r(), BACK.g(), BACK.b(), a));
            }
        }
        for i in [0, 2] {
            shade.add_triangle(i, i + 1, i + 2);
            shade.add_triangle(i + 1, i + 3, i + 2);
        }
        p.add(shade);
        p.text(pos2(40.0, BANNER - 94.0), Align2::LEFT_BOTTOM, "ESCAPE FROM", cond(26.0), GOLD);
        p.text(pos2(38.0, BANNER - 22.0), Align2::LEFT_BOTTOM, "REDMARCH", cond(74.0), PALE);
        p.text(pos2(SIZE.x - 40.0, BANNER - 26.0), Align2::RIGHT_BOTTOM, VIEWS[one].0, semi(15.0), PALE.gamma_multiply(1.0 - into));

        let (left, right) = (40.0, SIZE.x - 40.0);
        let line = |y: f32, t: &str, f: FontId, c: Color32| {
            let g = p.layout(t.to_string(), f, c, SIZE.x - 80.0);
            p.galley(pos2(left, y), g, c);
        };
        let foot = SIZE.y - 40.0 - 44.0;
        let bar = |done: Option<f32>| {
            let r = Rect::from_min_size(pos2(left, BANNER + 74.0), vec2(right - left, 10.0));
            p.rect_filled(r, CornerRadius::same(2), Color32::from_rgb(40, 39, 36));
            let f = match done {
                Some(k) => Rect::from_min_size(r.min, vec2(r.width() * k.clamp(0.0, 1.0), r.height())),
                None => {
                    // Nothing to count yet: a piece going to and fro.
                    let t = ui.input(|i| i.time) as f32;
                    Rect::from_min_size(r.min + vec2((t.sin() * 0.5 + 0.5) * r.width() * 0.8, 0.0), vec2(r.width() * 0.2, r.height()))
                }
            };
            p.rect_filled(f, CornerRadius::same(2), GOLD);
        };
        match &self.page {
            Page::Start => {
                let at = PathBuf::from(self.dir.trim());
                let (there, here, newest) = (work::installed(&at), work::build_here(&at), self.newest.lock().unwrap().clone());
                let latest = there && here.is_some() && here == newest;
                let head = match (&here, &newest) {
                    _ if latest => format!("You have the newest: demo build {}", here.as_deref().unwrap_or_default()),
                    (Some(h), Some(n)) => format!("Demo build {n} is out. You have {h}"),
                    (_, Some(n)) if there => format!("Update to demo build {n}"),
                    (_, Some(n)) => format!("Ready to install demo build {n}"),
                    _ if there => "Get the newest version".into(),
                    _ => "Ready to install".into(),
                };
                line(BANNER + 12.0, &head, semi(22.0), PALE);
                line(BANNER + 44.0, if latest { "There's nothing to update. If something's wrong with it, you can put it all in place again: your saves and settings stay as they are." } else if there { "Downloads the whole game again and swaps it for the version you have. Your saves and settings stay as they are." } else { "Downloads the whole game, about 2 GB, and puts it on your Start menu. You don't need anything else." }, FontId::proportional(16.0), DIM);
                line(BANNER + 88.0, "Where to", semi(14.0), DIM);
                if self.changing {
                    let r = Rect::from_min_size(pos2(left, BANNER + 106.0), vec2(right - left - 90.0, 30.0));
                    ui.put(r, egui::TextEdit::singleline(&mut self.dir).font(FontId::proportional(16.0)).margin(vec2(8.0, 6.0)));
                } else {
                    p.text(pos2(left, BANNER + 121.0), Align2::LEFT_CENTER, &self.dir, FontId::proportional(16.0), PALE);
                }
                let r = Rect::from_min_size(pos2(right - 76.0, BANNER + 106.0), vec2(76.0, 30.0));
                let res = ui.allocate_rect(r, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                p.text(r.right_center(), Align2::RIGHT_CENTER, if self.changing { "Done" } else { "Change" }, semi(16.0), if res.hovered() { PALE } else { GOLD });
                if res.clicked() {
                    self.changing = !self.changing;
                }
                let mut go = false;
                tick(ui, pos2(left, foot + 10.0), &mut self.desktop, "Put a shortcut on the desktop too");
                if button(ui, pos2(right, foot), 190.0, if latest { "Play" } else if there { "Update" } else { "Install" }, true) {
                    if latest {
                        self.play();
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        go = true;
                    }
                }
                if latest && button(ui, pos2(right - 206.0, foot), 170.0, "Install again", false) {
                    go = true;
                }
                if go && !self.dir.trim().is_empty() {
                    let ctx = ui.ctx().clone();
                    self.begin(&ctx);
                }
            }
            Page::Working => {
                let now = self.job.now();
                let head: String;
                let (mut say, mut k) = (String::new(), None);
                match &now {
                    Stage::Asking => head = "Getting in touch with GitHub".into(),
                    Stage::Fetching { done, total, a_second } => {
                        head = "Downloading the game".into();
                        let left = if *a_second > 1.0 { format!(", {} to go", work::wait((total - done) as f64 / a_second)) } else { String::new() };
                        say = format!("{} of {}  at {:.1} MB a second{left}", work::size(*done), work::size(*total), a_second / 1e6);
                        k = Some(*done as f32 / *total as f32);
                    }
                    Stage::Unpacking { done, total } => {
                        head = "Unpacking".into();
                        say = format!("{} of {}", work::size(*done), work::size(*total));
                        k = Some(*done as f32 / (*total).max(1) as f32);
                    }
                    Stage::Placing => head = "Putting it in place".into(),
                    Stage::Done => {
                        head = "It's ready".into();
                        say = "Escape from Redmarch is on your Start menu. The first start takes a few minutes while your graphics card gets ready; after that it's quick.".into();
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
                line(BANNER + 12.0, &head, semi(22.0), PALE);
                let over = matches!(now, Stage::Done | Stage::Failed(_) | Stage::Stopped);
                line(if over { BANNER + 46.0 } else { BANNER + 96.0 }, &say, FontId::proportional(16.0), DIM);
                if !over {
                    bar(k);
                }
                match now {
                    Stage::Done => {
                        if button(ui, pos2(right, foot), 190.0, "Play", true) {
                            self.play();
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if button(ui, pos2(right - 206.0, foot), 130.0, "Close", false) {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Stage::Failed(_) | Stage::Stopped => {
                        if button(ui, pos2(right, foot), 190.0, "Try again", true) {
                            self.page = Page::Start;
                        }
                        if button(ui, pos2(right - 206.0, foot), 130.0, "Close", false) {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    Stage::Placing => {}
                    _ => {
                        if button(ui, pos2(right, foot), 130.0, "Cancel", false) {
                            self.job.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                }
            }
            Page::Remove => {
                line(BANNER + 12.0, "Remove Escape from Redmarch?", semi(22.0), PALE);
                line(BANNER + 46.0, &format!("It'll be taken out of {}.", self.dir), FontId::proportional(16.0), DIM);
                tick(ui, pos2(left, foot + 10.0), &mut self.keep, "Keep my saves and settings");
                if button(ui, pos2(right, foot), 150.0, "Remove", true) {
                    let r = work::remove(&PathBuf::from(&self.dir), self.keep).map(|_| pc::move_out());
                    self.page = Page::Removed(r);
                }
                if button(ui, pos2(right - 166.0, foot), 130.0, "Cancel", false) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Page::Removed(r) => {
                match r {
                    Ok(()) => line(BANNER + 12.0, "It's been removed", semi(22.0), PALE),
                    Err(e) => {
                        line(BANNER + 12.0, "That didn't work", semi(22.0), PALE);
                        line(BANNER + 46.0, e, FontId::proportional(16.0), DIM);
                    }
                }
                if button(ui, pos2(right, foot), 150.0, "Close", true) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
}
