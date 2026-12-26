//! How the launcher looks: the website's colours and lettering, and the few things every page is
//! made of.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, text::LayoutJob, vec2};
use std::{collections::HashMap, sync::Arc};

/// Soot, bone and rust, with the emblem's sunset kept for what matters.
pub const BACK: Color32 = Color32::from_rgb(11, 10, 9);
pub const LINE: Color32 = Color32::from_rgb(57, 50, 43);
pub const RUST: Color32 = Color32::from_rgb(179, 58, 28);
pub const HOT: Color32 = Color32::from_rgb(208, 78, 40);
pub const SUN: Color32 = Color32::from_rgb(220, 171, 99);
pub const ROAD: Color32 = Color32::from_rgb(221, 210, 189);
pub const PALE: Color32 = Color32::from_rgb(239, 231, 216);
pub const DIM: Color32 = Color32::from_rgb(179, 168, 149);
pub const GREEN: Color32 = Color32::from_rgb(132, 172, 96);
pub const AWAY: Color32 = Color32::from_rgb(92, 85, 74);
pub const EVERY: Rect = Rect { min: Pos2::ZERO, max: pos2(1.0, 1.0) };

/// Soot you can see through, by this much.
pub fn soot(a: f32) -> Color32 {
    BACK.gamma_multiply(a)
}

fn named(size: f32, n: &str) -> FontId {
    FontId::new(size, FontFamily::Name(n.into()))
}

/// For the name of the game, and Play.
pub fn black(size: f32) -> FontId {
    named(size, "black")
}

/// For headings.
pub fn tall(size: f32) -> FontId {
    named(size, "tall")
}

pub fn bold(size: f32) -> FontId {
    named(size, "bold")
}

pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn dress(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::empty();
    for (n, b) in [
        ("body", &include_bytes!("../art/Sofia-Regular.ttf")[..]),
        ("bold", &include_bytes!("../art/Sofia-Bold.ttf")[..]),
        ("tall", &include_bytes!("../art/Tall-Heavy.ttf")[..]),
        ("black", &include_bytes!("../art/Tall-Black.ttf")[..]),
    ] {
        f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
        f.families.insert(FontFamily::Name(n.into()), vec![n.into()]);
    }
    f.families.insert(FontFamily::Proportional, vec!["body".into()]);
    f.families.insert(FontFamily::Monospace, vec!["body".into()]);
    ctx.set_fonts(f);
    let mut v = egui::Visuals::dark();
    v.extreme_bg_color = Color32::from_rgb(9, 8, 7);
    v.selection.bg_fill = Color32::from_rgb(110, 44, 24);
    v.override_text_color = Some(PALE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 6.0, floating: true, ..egui::style::ScrollStyle::thin() };
        s.interaction.selectable_labels = false;
    });
}

/// Pictures, read the first time they're wanted.
#[derive(Default)]
pub struct Pictures(HashMap<&'static str, egui::TextureHandle>);

impl Pictures {
    pub fn get(&mut self, ctx: &egui::Context, name: &'static str) -> egui::TextureHandle {
        self.0
            .entry(name)
            .or_insert_with(|| {
                let b = image::load_from_memory(file(name)).expect("it's one of ours").into_rgba8();
                let b = egui::ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], &b);
                ctx.load_texture(name, b, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR })
            })
            .clone()
    }

    /// Somebody's portrait: the one they picked, or the one their name comes with.
    pub fn face(&mut self, ctx: &egui::Context, name: &str, picked: u32) -> egui::TextureHandle {
        self.get(ctx, FACES[(if (1..=12).contains(&picked) { picked } else { face_of(name) }) as usize - 1])
    }
}

const FACES: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"];

fn file(name: &str) -> &'static [u8] {
    macro_rules! art {
        ($($n:literal $f:literal),*) => { match name { $($n => include_bytes!(concat!("../art/", $f)),)* _ => include_bytes!("../../installer/art/emblem.png") } };
    }
    art!(
        "far" "key-far.jpg", "near" "key-near.webp", "poster" "poster.jpg", "notes" "art-notes.jpg", "worlds" "art-forum.jpg", "friends" "art-friends.jpg", "account" "art-account.jpg", "settings" "art-bugs.jpg",
        "1" "faces/1.jpg", "2" "faces/2.jpg", "3" "faces/3.jpg", "4" "faces/4.jpg", "5" "faces/5.jpg", "6" "faces/6.jpg", "7" "faces/7.jpg", "8" "faces/8.jpg", "9" "faces/9.jpg", "10" "faces/10.jpg", "11" "faces/11.jpg", "12" "faces/12.jpg"
    )
}

/// The same sum as the website's, so people look the same in both.
fn face_of(name: &str) -> u32 {
    let n = name.to_lowercase().encode_utf16().fold(7u32, |n, c| n.wrapping_mul(31).wrapping_add(c.into()));
    let n = (n ^ (n >> 15)).wrapping_mul(2246822519);
    1 + (n ^ (n >> 13)) % 12
}

/// A picture that fills a space, whatever shape either is. `focus` is what stays in when some has to go.
pub fn cover(p: &egui::Painter, t: &egui::TextureHandle, r: Rect, focus: Vec2, tint: Color32) {
    let [w, h] = t.size().map(|x| x as f32);
    let (u, v) = ((r.width() / r.height() * h / w).min(1.0), (w / h * r.height() / r.width()).min(1.0));
    p.image(t.id(), r, Rect::from_min_size(pos2((1.0 - u) * focus.x, (1.0 - v) * focus.y), vec2(u, v)), tint);
}

/// From one colour to another, down or (`across`) to the right.
pub fn fade(p: &egui::Painter, r: Rect, a: Color32, b: Color32, across: bool) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), if across { b } else { a });
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), if across { a } else { b });
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

pub fn sheet(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, CornerRadius::ZERO, soot(0.88));
}

pub fn portrait(p: &egui::Painter, t: &egui::TextureHandle, r: Rect, now: Option<Color32>, there: bool) {
    p.image(t.id(), r, EVERY, if there { Color32::WHITE } else { Color32::from_gray(105) });
    if let Some(c) = now {
        p.rect_filled(Rect::from_min_max(pos2(r.max.x, r.min.y), r.max + vec2(3.0, 0.0)), CornerRadius::ZERO, c);
    }
}

pub fn pressed(res: &egui::Response, label: &str) -> bool {
    res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    res.clicked()
}

/// `main` is the one thing you most likely came to press.
pub fn button(ui: &mut egui::Ui, r: Rect, label: &str, main: bool, on: bool) -> bool {
    let res = ui.interact(r, ui.id().with(("button", label, r.min.x as i32, r.min.y as i32)), if on { Sense::click() } else { Sense::hover() });
    let res = if on { res.on_hover_cursor(egui::CursorIcon::PointingHand) } else { res };
    let hot = ui.ctx().animate_bool(res.id, on && (res.hovered() || res.has_focus()));
    let p = ui.painter();
    let dull = if on { 1.0 } else { 0.45 };
    if main {
        p.rect_filled(r, CornerRadius::same(2), RUST.lerp_to_gamma(HOT, hot).gamma_multiply(dull));
    } else {
        p.rect(r, CornerRadius::same(2), PALE.gamma_multiply(0.14 * hot), Stroke::new(1.5_f32, PALE.gamma_multiply(dull * (0.55 + 0.45 * hot))), StrokeKind::Inside);
    }
    if res.has_focus() {
        p.rect_stroke(r.expand(3.0), CornerRadius::same(3), Stroke::new(1.5_f32, SUN), StrokeKind::Inside);
    }
    p.text(r.center(), Align2::CENTER_CENTER, label, if r.height() > 50.0 { tall(r.height() * 0.56) } else { bold(15.0) }, PALE.gamma_multiply(dull));
    on && pressed(&res, label)
}

/// Words that do something when they're pressed.
pub fn link(ui: &mut egui::Ui, at: Pos2, align: Align2, label: &str, f: FontId) -> bool {
    let g = ui.painter().layout_no_wrap(label.into(), f, DIM);
    let r = align.anchor_size(at, g.size());
    let res = ui.interact(r.expand(4.0), ui.id().with(("link", label, at.x as i32, at.y as i32)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let c = if res.hovered() || res.has_focus() { PALE } else { DIM };
    ui.painter().galley_with_override_text_color(r.min, g, c);
    ui.painter().hline(r.x_range(), r.max.y, Stroke::new(1.0_f32, c.gamma_multiply(0.6)));
    pressed(&res, label)
}

/// On or off, with what it means beside it. Says whether it was pressed.
pub fn switch(ui: &mut egui::Ui, r: Rect, label: &str, say: &str, on: bool) -> bool {
    let res = ui.interact(r, ui.id().with(("switch", label)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    res.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label));
    let k = ui.ctx().animate_bool(res.id, on);
    let p = ui.painter();
    let s = Rect::from_min_size(r.min + vec2(0.0, 3.0), vec2(42.0, 22.0));
    p.rect(s, CornerRadius::same(11), Color32::from_rgb(44, 40, 35).lerp_to_gamma(RUST, k), Stroke::new(1.5_f32, if res.hovered() || res.has_focus() { SUN } else { Color32::TRANSPARENT }), StrokeKind::Outside);
    p.circle_filled(pos2(s.min.x + 11.0 + 20.0 * k, s.center().y), 7.5, PALE);
    p.text(r.min + vec2(58.0, 3.0), Align2::LEFT_TOP, label, bold(16.0), PALE);
    p.galley(r.min + vec2(58.0, 27.0), p.layout(say.into(), body(14.5), DIM, r.width() - 58.0), DIM);
    res.clicked()
}

pub fn field(ui: &mut egui::Ui, r: Rect, to: &mut String, label: &str, secret: bool, most: usize) -> egui::Response {
    ui.painter().text(r.min - vec2(0.0, 6.0), Align2::LEFT_BOTTOM, label, body(14.5), DIM);
    let e = ui.put(r, egui::TextEdit::singleline(to).password(secret).char_limit(most).font(body(16.0)).margin(vec2(10.0, 9.0)).id_salt(label));
    ui.painter().rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0_f32, if e.has_focus() { SUN } else { AWAY }), StrokeKind::Outside);
    e
}

/// `**This** and that`, with the words between the stars in the heavier letters.
pub fn marked(t: &str, size: f32, wide: f32, c: Color32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.wrap.max_width = wide;
    for (i, part) in t.split("**").enumerate() {
        let heavy = i % 2 == 1;
        // (The other marks the notes use mean nothing here.)
        j.append(&part.replace('`', ""), 0.0, egui::TextFormat { font_id: if heavy { bold(size) } else { body(size) }, color: if heavy { PALE } else { c }, line_height: Some(size * 1.42), ..Default::default() });
    }
    j
}

/// As much of it as there's room for.
pub fn short(p: &egui::Painter, t: &str, f: FontId, c: Color32, wide: f32) -> Arc<egui::Galley> {
    let mut j = LayoutJob::simple_singleline(t.into(), f, c);
    j.wrap = egui::text::TextWrapping::truncate_at_width(wide);
    p.layout_job(j)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_the_face_the_website_gives_them() {
        // (Worked out by the website's own people.js.)
        for (name, face) in FROM_THE_SITE {
            assert_eq!(face_of(name), face, "{name}");
        }
    }

    const FROM_THE_SITE: [(&str, u32); 5] = [("Wren", 8), ("Finch", 1), ("RickDastardly", 2), ("a", 9), ("Somebody_Long_Name20", 8)];

    #[test]
    fn every_picture_opens() {
        for n in FACES.into_iter().chain(["far", "near", "poster", "notes", "worlds", "friends", "account", "settings", "emblem"]) {
            assert!(image::load_from_memory(file(n)).is_ok(), "{n}");
        }
    }
}
