//! Draws a skin into a picture with see-through parts.
use crate::data::{days, Data, When};
use crate::skin::{Align, Item, Kind, Skin};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use tiny_skia::*;

pub type History = HashMap<usize, VecDeque<f64>>;

/// Font files are read once and stay for as long as the app runs.
fn font(name: &str) -> &'static [u8] {
    static KEPT: Mutex<Option<HashMap<String, &'static [u8]>>> = Mutex::new(None);
    let file = match name {
        "" | "regular" => "segoeui.ttf",
        "light" => "segoeuil.ttf",
        "semibold" => "seguisb.ttf",
        "bold" => "segoeuib.ttf",
        "icons" => "segmdl2.ttf",
        f => f,
    };
    let mut all = KEPT.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(f) = all.get(file) {
        return f;
    }
    let dir = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
    let b =
        std::fs::read(if file.contains([':', '\\', '/']) { file.to_string() } else { dir + file }).unwrap_or_default();
    let b: &'static [u8] = if ttf_parser::Face::parse(&b, 0).is_ok() || name.is_empty() { Vec::leak(b) } else { &[] };
    all.insert(file.into(), b);
    b
}
struct Pen<'a> {
    b: &'a mut PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}
impl ttf_parser::OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(self.x + x * self.k, self.y - y * self.k)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(self.x + x * self.k, self.y - y * self.k)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.b.quad_to(self.x + a * self.k, self.y - b * self.k, self.x + x * self.k, self.y - y * self.k)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.b.cubic_to(
            self.x + a * self.k,
            self.y - b * self.k,
            self.x + c * self.k,
            self.y - d * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        )
    }
    fn close(&mut self) {
        self.b.close()
    }
}
struct Canvas<'a> {
    map: Pixmap,
    skin: &'a Skin,
    k: f32,
}
impl Canvas<'_> {
    fn paint(&self, c: [u8; 4]) -> Paint<'static> {
        let mut p = Paint { anti_alias: true, ..Default::default() };
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p
    }
    fn fill(&mut self, p: Option<Path>, c: [u8; 4]) {
        if let (Some(p), true) = (p, c[3] > 0) {
            let paint = self.paint(c);
            self.map.fill_path(&p, &paint, FillRule::Winding, Transform::from_scale(self.k, self.k), None);
        }
    }
    fn line(&mut self, p: Option<Path>, c: [u8; 4], width: f32) {
        if let Some(p) = p {
            let (paint, s) = (
                self.paint(c),
                Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() },
            );
            self.map.stroke_path(&p, &paint, &s, Transform::from_scale(self.k, self.k), None);
        }
    }
    fn width(&self, t: &str, name: &str, size: f32) -> f32 {
        self.shape(t, name, size, 0.0, 0.0, None)
    }
    /// Walks over the letters, adding them to `out` when there is one. Gives the width.
    fn shape(&self, t: &str, name: &str, size: f32, x: f32, y: f32, mut out: Option<&mut PathBuilder>) -> f32 {
        let faces: Vec<_> = [name, "seguisym.ttf", "Nirmala.ttf", ""]
            .iter()
            .filter_map(|n| ttf_parser::Face::parse(font(n), 0).ok())
            .collect();
        let mut at = x;
        for c in t.chars() {
            let Some((f, g)) = faces
                .iter()
                .find_map(|f| f.glyph_index(c).map(|g| (f, g)))
                .or(faces.first().map(|f| (f, ttf_parser::GlyphId(0))))
            else {
                continue;
            };
            let k = size / f.units_per_em() as f32;
            if let Some(b) = out.as_deref_mut() {
                f.outline_glyph(g, &mut Pen { b, x: at, y, k });
            }
            at += f.glyph_hor_advance(g).unwrap_or(0) as f32 * k;
        }
        at - x
    }
    /// `y` is the top of the text. With `max` above 0, longer text ends in dots.
    fn text(&mut self, t: &str, name: &str, size: f32, x: f32, y: f32, align: &Align, max: f32, c: [u8; 4]) {
        // No widget shows more than this, and an endless text would hold up the whole program.
        for (i, l) in t.split('\n').take(500).enumerate() {
            let mut l: String = l.chars().take(2000).collect();
            if max > 0.0 && self.width(&l, name, size) > max {
                let cuts: Vec<usize> = l.char_indices().map(|c| c.0).collect();
                let fit = cuts.partition_point(|&n| self.width(&format!("{}…", &l[..n]), name, size) <= max);
                l.truncate(cuts[fit.saturating_sub(1)]);
                l = l.trim_end().to_string() + "…";
            }
            let w = self.width(&l, name, size);
            let left = match align {
                Align::Left => x,
                Align::Center => x - w / 2.0,
                Align::Right => x - w,
            };
            let mut b = PathBuilder::new();
            self.shape(&l, name, size, left, y + size * 0.82 + i as f32 * size * 1.35, Some(&mut b));
            self.fill(b.finish(), c);
        }
    }
}
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r < 0.1 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    let (k, mut b) = (r * 0.4477, PathBuilder::new());
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + k, x + k, y, x + r, y);
    b.close();
    b.finish()
}
fn arc(cx: f32, cy: f32, r: f32, part: f32) -> Option<Path> {
    let n = (part * 72.0).ceil().max(1.0) as usize;
    let mut b = PathBuilder::new();
    for i in 0..=n {
        let a = part * std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            b.move_to(x, y)
        } else {
            b.line_to(x, y)
        }
    }
    b.finish()
}

pub fn render(skin: &Skin, d: &Data, past: &History, k: f32) -> Option<Pixmap> {
    let map = Pixmap::new((skin.width * k).round().max(1.0) as u32, (skin.height * k).round().max(1.0) as u32)?;
    let mut c = Canvas { map, skin, k };
    // A trace of colour everywhere, so the mouse can catch a widget that has no background.
    let mut back = skin.color(&skin.background, "none");
    back[3] = back[3].max(1);
    c.fill(rounded(0.0, 0.0, skin.width, skin.height, skin.radius), back);
    if !skin.border.is_empty() {
        c.line(rounded(0.5, 0.5, skin.width - 1.0, skin.height - 1.0, skin.radius), skin.color(&skin.border, ""), 1.0);
    }
    for (n, i) in skin.items.iter().enumerate() {
        item(&mut c, n, i, d, past);
    }
    Some(c.map)
}
fn item(c: &mut Canvas, n: usize, i: &Item, d: &Data, past: &History) {
    let s = c.skin;
    let size = if i.size > 0.0 { i.size } else { 14.0 };
    let max = if i.max > 0.0 { i.max as f64 } else { 100.0 };
    let v = d.num(&i.value).unwrap_or(0.0);
    let part = (v / max).clamp(0.0, 1.0) as f32;
    let on = if max == 100.0 && v >= 90.0 && i.value != "battery" {
        s.color("danger", "")
    } else {
        s.color(&i.color, "accent")
    };
    match i.r#type {
        Kind::Text => c.text(&d.fill(&i.text), &i.font, size, i.x, i.y, &i.align, i.w, s.color(&i.color, "text")),
        Kind::Box => c.fill(rounded(i.x, i.y, i.w, i.h, i.radius), s.color(&i.color, "track")),
        Kind::Bar => {
            let h = if i.h > 0.0 { i.h } else { 6.0 };
            c.fill(rounded(i.x, i.y, i.w, h, h / 2.0), s.color(&i.track, "track"));
            if part > 0.0 {
                c.fill(rounded(i.x, i.y, (i.w * part).max(h), h, h / 2.0), on);
            }
        }
        Kind::Ring => {
            let t = if i.thick > 0.0 { i.thick } else { 7.0 };
            let r = (i.w - t) / 2.0;
            let (x, y) = (i.x + i.w / 2.0, i.y + i.w / 2.0);
            c.line(arc(x, y, r, 1.0), s.color(&i.track, "track"), t);
            if part > 0.0 {
                c.line(arc(x, y, r, part), on, t);
            }
        }
        Kind::Graph => {
            let Some(p) = past.get(&n).filter(|p| p.len() > 1) else { return };
            let top = if i.max > 0.0 { max } else { p.iter().cloned().fold(1.0, f64::max) };
            // Newest on the right edge, one step for each value it can hold.
            let step = i.w / (POINTS - 1) as f32;
            let first = i.x + i.w - step * (p.len() - 1) as f32;
            let at = |j: usize, v: f64| (first + step * j as f32, i.y + i.h - (v / top).clamp(0.0, 1.0) as f32 * i.h);
            let trace = |b: &mut PathBuilder| {
                for (j, v) in p.iter().enumerate() {
                    let (x, y) = at(j, *v);
                    if j == 0 {
                        b.move_to(x, y)
                    } else {
                        b.line_to(x, y)
                    }
                }
            };
            let mut col = s.color(&i.color, "accent");
            let (mut line, mut area) = (PathBuilder::new(), PathBuilder::new());
            trace(&mut line);
            c.line(line.finish(), col, if i.thick > 0.0 { i.thick } else { 2.0 });
            trace(&mut area);
            area.line_to(i.x + i.w, i.y + i.h);
            area.line_to(first, i.y + i.h);
            area.close();
            col[3] = (col[3] as f32 * 0.18) as u8;
            c.fill(area.finish(), col);
        }
        Kind::List => {
            let rows = d.rows(&i.of);
            if rows.is_empty() {
                return c.text(&i.text, &i.font, size, i.x, i.y, &Align::Left, i.w, s.color("muted", ""));
            }
            for (j, (l, r, bad)) in rows.iter().take(i.rows.max(1)).enumerate() {
                let y = i.y + j as f32 * size * 1.75;
                let w = c.width(r, &i.font, size);
                c.text(l, &i.font, size, i.x, y, &Align::Left, i.w - w - 10.0, s.color(&i.color, "text"));
                c.text(
                    r,
                    &i.font,
                    size,
                    i.x + i.w,
                    y,
                    &Align::Right,
                    0.0,
                    s.color(if *bad { "danger" } else { "muted" }, ""),
                );
            }
        }
        Kind::Image => {
            let p = std::path::Path::new(&i.file);
            if let Ok(m) = Pixmap::load_png(if p.is_absolute() { p.to_path_buf() } else { d.dir.join(p) }) {
                let (w, h) =
                    (if i.w > 0.0 { i.w } else { m.width() as f32 }, if i.h > 0.0 { i.h } else { m.height() as f32 });
                let t = Transform::from_row(
                    w / m.width() as f32 * c.k,
                    0.0,
                    0.0,
                    h / m.height() as f32 * c.k,
                    i.x * c.k,
                    i.y * c.k,
                );
                c.map.draw_pixmap(
                    0,
                    0,
                    m.as_ref(),
                    &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() },
                    t,
                    None,
                );
            }
        }
        Kind::Calendar => {
            let t = When::here();
            let (cw, ch) = (i.w / 7.0, size * 1.9);
            let first = (days(t.year, t.month, 1) + 4).rem_euclid(7);
            let next = if t.month == 12 { days(t.year + 1, 1, 1) } else { days(t.year, t.month + 1, 1) };
            c.text(
                &format!("{} {}", t.month_name(), t.year),
                "semibold",
                size * 1.15,
                i.x + 4.0,
                i.y,
                &Align::Left,
                0.0,
                s.color(&i.color, "text"),
            );
            for (j, l) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                c.text(
                    l,
                    "",
                    size * 0.9,
                    i.x + cw * (j as f32 + 0.5),
                    i.y + ch * 1.15,
                    &Align::Center,
                    0.0,
                    s.color("muted", ""),
                );
            }
            for day in 1..=next - days(t.year, t.month, 1) {
                let p = first + day - 1;
                let (x, y) = (i.x + cw * ((p % 7) as f32 + 0.5), i.y + ch * (2.1 + (p / 7) as f32));
                let today = day == t.day;
                if today {
                    c.fill(PathBuilder::from_circle(x, y + size * 0.52, size * 0.9), s.color("accent", ""));
                }
                c.text(
                    &day.to_string(),
                    if today { "bold" } else { "" },
                    size,
                    x,
                    y,
                    &Align::Center,
                    0.0,
                    s.color(if today { "#1A1206" } else { &i.color }, "text"),
                );
            }
        }
    }
}
/// How many values a graph remembers.
pub const POINTS: usize = 60;
