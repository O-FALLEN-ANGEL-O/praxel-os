//! Android's own drawings as SVG: vectors, layers, the icons that take a phone's shape, plain shapes and colours.
//! What comes out still goes through `svg::clean`, like any file from outside.
use crate::{svg, xml::Node};
use base64::Engine;
use std::fmt::Write;

/// What a reference in a drawing leads to.
pub enum Found {
    Color(String),
    Xml(Node),
    Picture(Vec<u8>),
    Nothing,
}
pub type Look<'a> = &'a dyn Fn(&str) -> Found;

/// A piece of a drawing and the part of the plane it fills.
#[derive(Debug)]
struct Piece {
    view: [f32; 4],
    body: String,
}
struct Draw<'a> {
    look: Look<'a>,
    defs: u32,
    left: u32,
}
/// An app's icon is drawn on 108 by 108, and a phone shows the middle 72 in its own shape.
const FULL: f32 = 108.0;
const SHAPE: &str = "M54 18c30 0 36 6 36 36s-6 36-36 36-36-6-36-36 6-36 36-36z";

/// The type of a picture by its first bytes, with its size in pixels.
pub fn picture(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    let be = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let le = |i: usize, n: usize| Some(b.get(i..i + n)?.iter().rev().fold(0u32, |a, &c| a << 8 | c as u32));
    match b {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] => Some(("png", be(16)?, be(20)?)),
        [0xff, 0xd8, 0xff, ..] => {
            let mut i = 2;
            while *b.get(i)? == 0xff {
                let (k, l) = (*b.get(i + 1)?, (*b.get(i + 2)? as usize) << 8 | *b.get(i + 3)? as usize);
                if (0xc0..=0xcf).contains(&k) && ![0xc4, 0xc8, 0xcc].contains(&k) {
                    return Some((
                        "jpeg",
                        (*b.get(i + 7)? as u32) << 8 | *b.get(i + 8)? as u32,
                        (*b.get(i + 5)? as u32) << 8 | *b.get(i + 6)? as u32,
                    ));
                }
                i += 2 + l;
            }
            None
        }
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => match b.get(12..16)? {
            b"VP8X" => Some(("webp", le(24, 3)? + 1, le(27, 3)? + 1)),
            b"VP8L" => le(21, 4).map(|v| ("webp", (v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1)),
            b"VP8 " => Some(("webp", le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff)),
            _ => None,
        },
        _ => None,
    }
}
/// "#rgb", "#argb", "#rrggbb" and "#aarrggbb" as a colour and how dense it is.
fn color(s: &str) -> Option<(String, f32)> {
    let h = s.trim().strip_prefix('#')?;
    if !h.is_ascii() || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h: String = if h.len() < 5 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
    let (a, rgb) = match h.len() {
        6 => ("ff", &h[..]),
        8 => h.split_at(2),
        _ => return None,
    };
    Some((format!("#{}", rgb.to_ascii_lowercase()), u8::from_str_radix(a, 16).ok()? as f32 / 255.0))
}
/// Colours every Android has, by name and by number.
fn stock(r: &str) -> Option<(String, f32)> {
    let s = |c: &str, a| Some((c.to_string(), a));
    match r {
        "@android:color/white" | "@0106000b" => s("#ffffff", 1.0),
        "@android:color/transparent" | "@0106000d" => s("#000000", 0.0),
        r if r.starts_with('?') || r.starts_with("@android:") || r.starts_with("@01") => s("#000000", 1.0),
        _ => None,
    }
}
fn frame([x, y, w, h]: [f32; 4], p: &Piece) -> String {
    let v = p.view;
    format!(
        "<svg x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" viewBox=\"{} {} {} {}\">{}</svg>",
        v[0], v[1], v[2], v[3], p.body
    )
}

impl Draw<'_> {
    fn id(&mut self) -> u32 {
        self.defs += 1;
        self.defs
    }
    /// A colour, wherever it is written: here, under a name, or in a list of states, where the last is the calm one.
    fn color(&self, v: &str, deep: u8) -> Option<(String, f32)> {
        if let Some(c) = color(v).or_else(|| stock(v)) {
            return Some(c);
        }
        match (self.look)(v) {
            Found::Color(c) => color(&c),
            Found::Xml(n) if n.tag == "selector" && deep < 6 => {
                let i = n.kids.iter().rev().find(|k| k.get("color").is_some())?;
                let (c, a) = self.color(i.get("color")?, deep + 1)?;
                Some((c, a * i.num("alpha").unwrap_or(1.0)))
            }
            // In a pack's source its colours may be in another file.
            Found::Nothing if v.starts_with("@color/") => Some(("#000000".into(), 1.0)),
            _ => None,
        }
    }
    /// Writes a paint and returns how it is named: a colour, or a place in a list of gradients.
    fn paint(&mut self, n: &Node, key: &str, defs: &mut String) -> Option<(String, f32)> {
        let inside = n
            .kids
            .iter()
            .find(|k| k.tag == "attr" && k.get("name").is_some_and(|x| x.ends_with(key)))
            .and_then(|k| k.kids.first())
            .cloned();
        let Some(v) = n.get(key) else { return self.gradient(&inside?, defs) };
        if let Some(c) = self.color(v, 0) {
            return Some(c);
        }
        match (self.look)(v) {
            Found::Xml(g) if g.tag == "gradient" => self.gradient(&g, defs),
            _ => None,
        }
    }
    fn gradient(&mut self, g: &Node, defs: &mut String) -> Option<(String, f32)> {
        if g.tag != "gradient" {
            return None;
        }
        let mut stops: Vec<(f32, String, f32)> = g
            .kids
            .iter()
            .filter_map(|i| {
                let (c, a) = self.color(i.get("color")?, 0)?;
                Some((i.num("offset").unwrap_or(0.0), c, a))
            })
            .collect();
        if stops.is_empty() {
            for (k, at) in [("startColor", 0.0), ("centerColor", 0.5), ("endColor", 1.0)] {
                if let Some((c, a)) = g.get(k).and_then(|v| self.color(v, 0)) {
                    stops.push((at, c, a));
                }
            }
        }
        let kind = g.get("type").unwrap_or("linear");
        if stops.len() < 2 || kind == "sweep" || kind == "2" {
            return stops.into_iter().nth(0).map(|(_, c, a)| (c, a));
        }
        let (id, v) = (self.id(), |k| g.num(k).unwrap_or(0.0));
        let round = kind == "radial" || kind == "1";
        let _ = if round {
            write!(
                defs,
                "<radialGradient id=\"p{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\">",
                v("centerX"),
                v("centerY"),
                v("gradientRadius")
            )
        } else {
            write!(defs, "<linearGradient id=\"p{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">", v("startX"), v("startY"), v("endX"), v("endY"))
        };
        for (at, c, a) in stops {
            let _ = write!(defs, "<stop offset=\"{at}\" stop-color=\"{c}\" stop-opacity=\"{a}\"/>");
        }
        defs.push_str(if round { "</radialGradient>" } else { "</linearGradient>" });
        Some((format!("url(#p{id})"), 1.0))
    }
    fn paths(&mut self, n: &Node, tint: Option<&str>, out: &mut String, deep: u8) {
        let mut shut = 0;
        for k in &n.kids {
            if self.left == 0 || deep > 20 {
                break;
            }
            self.left -= 1;
            match k.tag.as_str() {
                "group" => {
                    let v = |a, d| k.num(a).unwrap_or(d);
                    let (px, py) = (v("pivotX", 0.0), v("pivotY", 0.0));
                    let mut t = String::new();
                    let _ = write!(t, "translate({} {})", v("translateX", 0.0) + px, v("translateY", 0.0) + py);
                    let _ = write!(
                        t,
                        " rotate({}) scale({} {}) translate({} {})",
                        v("rotation", 0.0),
                        v("scaleX", 1.0),
                        v("scaleY", 1.0),
                        -px,
                        -py
                    );
                    let plain = t == "translate(0 0) rotate(0) scale(1 1) translate(-0 -0)"
                        || t == "translate(0 0) rotate(0) scale(1 1) translate(0 0)";
                    let _ = if plain { write!(out, "<g>") } else { write!(out, "<g transform=\"{t}\">") };
                    self.paths(k, tint, out, deep + 1);
                    out.push_str("</g>");
                }
                // It cuts everything that comes after it in its group.
                "clip-path" => {
                    if let Some(d) = k.get("pathData").and_then(svg::path) {
                        let id = self.id();
                        let _ = write!(
                            out,
                            "<clipPath id=\"c{id}\"><path d=\"{d}\"/></clipPath><g clip-path=\"url(#c{id})\">"
                        );
                        shut += 1;
                    }
                }
                "path" => {
                    let Some(d) = k.get("pathData").and_then(svg::path) else { continue };
                    let (fill, line) = (self.paint(k, "fillColor", out), self.paint(k, "strokeColor", out));
                    let over = |c: Option<(String, f32)>| c.map(|(c, a)| (tint.map_or(c, str::to_string), a));
                    let (fill, line) = (over(fill), over(line));
                    let r = |v: f32| (v * 1000.0).round() / 1000.0;
                    let _ = write!(out, "<path d=\"{d}\"");
                    match fill {
                        Some((c, a)) if a > 0.0 => {
                            let _ = write!(out, " fill=\"{c}\"");
                            let a = r(a * k.num("fillAlpha").unwrap_or(1.0));
                            if a < 1.0 {
                                let _ = write!(out, " fill-opacity=\"{a}\"");
                            }
                            if ["evenOdd", "1"].contains(&k.get("fillType").unwrap_or("")) {
                                out.push_str(" fill-rule=\"evenodd\"");
                            }
                        }
                        _ => out.push_str(" fill=\"none\""),
                    }
                    if let Some((c, a)) = line.filter(|x| x.1 > 0.0) {
                        let _ = write!(out, " stroke=\"{c}\" stroke-width=\"{}\"", k.num("strokeWidth").unwrap_or(0.0));
                        let word = |k: Option<&str>, w: [&str; 3]| {
                            w.iter()
                                .enumerate()
                                .find(|(i, w)| k == Some(w) || k == Some(&i.to_string()))
                                .map(|x| x.1.to_string())
                        };
                        if let Some(w) = word(k.get("strokeLineCap"), ["butt", "round", "square"]) {
                            let _ = write!(out, " stroke-linecap=\"{w}\"");
                        }
                        if let Some(w) = word(k.get("strokeLineJoin"), ["miter", "round", "bevel"]) {
                            let _ = write!(out, " stroke-linejoin=\"{w}\"");
                        }
                        let a = r(a * k.num("strokeAlpha").unwrap_or(1.0));
                        if a < 1.0 {
                            let _ = write!(out, " stroke-opacity=\"{a}\"");
                        }
                    }
                    out.push_str("/>");
                }
                _ => {}
            }
        }
        out.push_str(&"</g>".repeat(shut));
    }
    fn found(&mut self, f: Found, deep: u8) -> Option<Piece> {
        match f {
            Found::Color(c) => self.flat(&c),
            Found::Xml(n) => self.any(&n, deep + 1),
            Found::Picture(b) => {
                let (kind, w, h) = picture(&b).filter(|p| b.len() < 700_000 && p.1 > 0 && p.2 > 0)?;
                let (w, h) = (w as f32, h as f32);
                let data = base64::engine::general_purpose::STANDARD.encode(&b);
                Some(Piece {
                    view: [0.0, 0.0, w, h],
                    body: format!("<image width=\"{w}\" height=\"{h}\" href=\"data:image/{kind};base64,{data}\"/>"),
                })
            }
            Found::Nothing => None,
        }
    }
    fn flat(&mut self, c: &str) -> Option<Piece> {
        let (c, a) = self.color(c, 0)?;
        Some(Piece {
            view: [0.0, 0.0, FULL, FULL],
            body: format!("<rect width=\"{FULL}\" height=\"{FULL}\" fill=\"{c}\" fill-opacity=\"{a}\"/>"),
        })
    }
    /// What an element shows: the drawing it names, or the one inside it.
    fn inner(&mut self, n: &Node, deep: u8) -> Option<Piece> {
        if let Some(r) = n.get("drawable").or(n.get("src")) {
            if r.starts_with('#') || stock(r).is_some() {
                return self.flat(r);
            }
            return self.found((self.look)(r), deep);
        }
        let k = n.kids.iter().find(|k| k.tag != "attr").or_else(|| n.kids.first()?.kids.first())?;
        self.any(k, deep + 1)
    }
    fn any(&mut self, n: &Node, deep: u8) -> Option<Piece> {
        if deep > 8 || self.left == 0 {
            return None;
        }
        self.left -= 1;
        match n.tag.as_str() {
            "vector" => {
                let (w, h) = (n.num("viewportWidth").or(n.num("width"))?, n.num("viewportHeight").or(n.num("height"))?);
                let tint = n.get("tint").and_then(|t| self.color(t, 0)).map(|c| c.0);
                let mut body = String::new();
                self.paths(n, tint.as_deref(), &mut body, 0);
                if let Some(a) = n.num("alpha").filter(|a| *a < 1.0) {
                    body = format!("<g opacity=\"{a}\">{body}</g>");
                }
                (w > 0.0 && h > 0.0).then_some(Piece { view: [0.0, 0.0, w, h], body })
            }
            "adaptive-icon" | "maskable-icon" => {
                let mut body = String::new();
                for k in ["background", "foreground"] {
                    if let Some(p) = n.kids.iter().find(|x| x.tag == k).and_then(|x| self.inner(x, deep)) {
                        body += &frame([0.0, 0.0, FULL, FULL], &p);
                    }
                }
                let id = self.id();
                (!body.is_empty()).then(|| Piece { view: [13.5, 13.5, 81.0, 81.0], body: format!("<clipPath id=\"c{id}\"><path d=\"{SHAPE}\"/></clipPath><g clip-path=\"url(#c{id})\">{body}</g>") })
            }
            "layer-list" => {
                let mut all = vec![];
                for k in n.kids.iter().filter(|k| k.tag == "item").take(30) {
                    if let Some(p) = self.inner(k, deep) {
                        all.push((k, p));
                    }
                }
                // As large as its largest layer with everything around it.
                let own = |k: &Node, a: &str, b: &str, c: &str, size: f32| {
                    k.num(a).unwrap_or(0.0) + k.num(b).unwrap_or(0.0) + k.num(c).unwrap_or(size)
                };
                let w = all.iter().map(|(k, p)| own(k, "left", "right", "width", p.view[2])).fold(0.0, f32::max);
                let h = all.iter().map(|(k, p)| own(k, "top", "bottom", "height", p.view[3])).fold(0.0, f32::max);
                let mut body = String::new();
                for (k, p) in &all {
                    let v = |a| k.num(a).unwrap_or(0.0);
                    let (iw, ih) = (
                        k.num("width").unwrap_or(w - v("left") - v("right")),
                        k.num("height").unwrap_or(h - v("top") - v("bottom")),
                    );
                    let mid = |size: Option<f32>, a: f32, b: f32, all: f32| {
                        if size.is_some() {
                            a + (all - a - b - size.unwrap_or(0.0)) / 2.0
                        } else {
                            a
                        }
                    };
                    body += &frame(
                        [
                            mid(k.num("width"), v("left"), v("right"), w),
                            mid(k.num("height"), v("top"), v("bottom"), h),
                            iw,
                            ih,
                        ],
                        p,
                    );
                }
                (!all.is_empty() && w > 0.0 && h > 0.0).then_some(Piece { view: [0.0, 0.0, w, h], body })
            }
            "inset" => {
                let p = self.inner(n, deep)?;
                let (w, h) = (p.view[2], p.view[3]);
                // A share of the whole ("16%", or a plain part of one), or a length.
                let side = |k: &str, size: f32| match n.get(k).or(n.get("inset")) {
                    Some(v) if v.ends_with('%') => size * v.trim_end_matches('%').parse::<f32>().unwrap_or(0.0) / 100.0,
                    Some(v) => v.trim_end_matches(char::is_alphabetic).parse::<f32>().map_or(0.0, |v| {
                        if v > 0.0 && v < 1.0 {
                            size * v
                        } else {
                            v
                        }
                    }),
                    None => 0.0,
                };
                let (l, t, r, b) =
                    (side("insetLeft", w), side("insetTop", h), side("insetRight", w), side("insetBottom", h));
                let (iw, ih) = (w - l - r, h - t - b);
                (iw > 0.0 && ih > 0.0).then(|| Piece { view: [0.0, 0.0, w, h], body: frame([l, t, iw, ih], &p) })
            }
            "shape" => {
                let (mut defs, mut c) = (String::new(), None);
                for k in &n.kids {
                    match k.tag.as_str() {
                        "solid" => c = c.or(self.color(k.get("color")?, 0)),
                        "gradient" => {
                            let mut g = k.clone();
                            // Here the direction is an angle and the box is the whole shape.
                            let a = -k.num("angle").unwrap_or(0.0).to_radians();
                            let (x, y) = (a.cos() * FULL / 2.0, a.sin() * FULL / 2.0);
                            for (k, v) in [
                                ("startX", 54.0 - x),
                                ("startY", 54.0 - y),
                                ("endX", 54.0 + x),
                                ("endY", 54.0 + y),
                                ("centerX", 54.0),
                                ("centerY", 54.0),
                                ("gradientRadius", 54.0),
                            ] {
                                g.attrs.retain(|x| x.0 != k);
                                g.attrs.push((k.into(), v.to_string()));
                            }
                            c = self.gradient(&g, &mut defs).or(c);
                        }
                        _ => {}
                    }
                }
                let (c, a) = c?;
                let r = if ["oval", "1"].contains(&n.get("shape").unwrap_or("")) {
                    FULL / 2.0
                } else {
                    n.kids
                        .iter()
                        .find(|k| k.tag == "corners")
                        .and_then(|k| k.num("radius"))
                        .unwrap_or(0.0)
                        .min(FULL / 2.0)
                };
                Some(Piece {
                    view: [0.0, 0.0, FULL, FULL],
                    body: format!(
                        "{defs}<rect width=\"{FULL}\" height=\"{FULL}\" rx=\"{r}\" fill=\"{c}\" fill-opacity=\"{a}\"/>"
                    ),
                })
            }
            "color" => self.flat(n.get("color")?),
            "selector" | "level-list" | "transition" | "animation-list" | "ripple" => {
                let calm = n
                    .kids
                    .iter()
                    .rev()
                    .find(|k| k.tag == "item" && !k.attrs.iter().any(|a| a.0.starts_with("state_")))
                    .or(n.kids.first())?;
                self.inner(calm, deep)
            }
            "bitmap" | "animated-vector" | "rotate" | "scale" | "clip" | "item" | "drawable" => self.inner(n, deep),
            _ => None,
        }
    }
}
/// The drawing as an SVG file, or nothing when it is not one Android would show as an icon.
pub fn svg(n: &Node, look: Look) -> Option<String> {
    let mut d = Draw { look, defs: 0, left: 5000 };
    let p = d.any(n, 0)?;
    let v = p.view;
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">{}</svg>",
        v[0], v[1], v[2], v[3], p.body
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::read;
    fn png(w: u32, h: u32) -> Vec<u8> {
        [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &w.to_be_bytes(), &h.to_be_bytes(), &[8, 6, 0, 0, 0]].concat()
    }
    fn look(r: &str) -> Found {
        match r {
            "@color/brand" => Found::Color("#80ff0000".into()),
            "@drawable/front" => Found::Xml(read("<vector viewportWidth='24' viewportHeight='24'><path fillColor='#fff' pathData='M1 1h1'/></vector>", 9).unwrap()),
            "@mipmap/pic" => Found::Picture(png(192, 192)),
            "@color/states" => Found::Xml(read("<selector><item state_pressed='true' color='#111'/><item color='#222' alpha='.5'/></selector>", 9).unwrap()),
            "@drawable/loop" => Found::Xml(read("<layer-list><item drawable='@drawable/loop'/><item drawable='@drawable/loop'/></layer-list>", 9).unwrap()),
            _ => Found::Nothing,
        }
    }
    fn draw(t: &str) -> Option<svg::Clean> {
        svg::clean(&super::svg(&read(t, 1000)?, &look)?)
    }
    #[test]
    fn a_material_icon() {
        let s = draw(r##"<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24" android:tint="?attr/colorControlNormal">
            <path android:fillColor="@android:color/white" android:pathData="M10,20v-6h4v6h5v-8h3L12,3 2,12h3v8z"/></vector>"##).unwrap();
        assert!(s.ink);
        assert_eq!(svg::sign(&s.svg).unwrap()[0].d, "M10,20v-6h4v6h5v-8h3L12,3 2,12h3v8z");
        assert!(s.svg.contains("fill=\"#000000\""), "the tint wins: {}", s.svg);
    }
    #[test]
    fn groups_cuts_and_gradients() {
        let s = draw(r##"<vector width="48dp" height="48dp" viewportWidth="48" viewportHeight="48"><group translateX="1" translateY="2" rotation="90" pivotX="10" pivotY="20" scaleX="2">
            <clip-path pathData="M0 0h9v9h-9z"/><path pathData="M1 1h1" strokeColor="@color/brand" strokeWidth="2" strokeLineCap="1" strokeLineJoin="bevel" fillType="1" fillColor="@color/states"/></group>
            <path pathData="M2 2h1"><aapt:attr name="android:fillColor"><gradient type="linear" startX="1" startY="2" endX="3" endY="4"><item offset="0" color="#ff0000"/><item offset="1" color="#8000ff00"/></gradient></aapt:attr></path>
            <path pathData="M3 3h1;alert" fillColor="#000"/><path pathData="M4 4h1"/></vector>"##).unwrap().svg;
        for yes in [
            "translate(11 22) rotate(90) scale(2 1) translate(-10 -20)",
            "clip-path=\"url(#c1)\"",
            "stroke=\"#ff0000\"",
            "stroke-opacity=\"0.502\"",
            "stroke-linecap=\"round\"",
            "stroke-linejoin=\"bevel\"",
            "fill=\"#222222\"",
            "fill-opacity=\"0.5\"",
            "fill-rule=\"evenodd\"",
            "url(#p2)",
            "stop-color=\"#00ff00\"",
            "M4 4h1\" fill=\"none\"",
        ] {
            assert!(s.contains(yes), "{yes} missing in {s}");
        }
        assert!(!s.contains("alert"));
    }
    #[test]
    fn a_phone_icon_from_two_layers() {
        let s = draw("<adaptive-icon><background android:drawable='@color/brand'/><foreground android:drawable='@drawable/front'/><monochrome/></adaptive-icon>").unwrap();
        assert!(
            s.svg.contains("viewBox=\"13.5 13.5 81 81\"") && s.svg.contains("viewBox=\"0 0 24 24\"") && !s.ink,
            "{}",
            s.svg
        );
        let s = draw("<adaptive-icon><background><color android:color='#123'/></background><foreground><inset android:drawable='@mipmap/pic' android:inset='25%'/></foreground></adaptive-icon>").unwrap().svg;
        assert!(
            s.contains("data:image/png;base64,") && s.contains("x=\"48\" y=\"48\" width=\"96\" height=\"96\""),
            "{s}"
        );
        let s = draw("<layer-list><item android:drawable='@mipmap/pic'/><item android:left='40dp' android:top='40dp' android:right='40dp' android:bottom='40dp'><shape android:shape='oval'><solid android:color='#fff'/></shape></item></layer-list>").unwrap().svg;
        assert!(
            s.contains("viewBox=\"0 0 192 192\"")
                && s.contains("x=\"40\" y=\"40\" width=\"112\"")
                && s.contains("rx=\"54\""),
            "{s}"
        );
    }
    #[test]
    fn loops_and_nonsense_end() {
        assert!(draw("<layer-list><item android:drawable='@drawable/loop'/></layer-list>").is_none());
        assert!(
            draw("<vector/>").is_none()
                && draw("<LinearLayout/>").is_none()
                && draw("<bitmap android:src='@drawable/none'/>").is_none()
        );
    }
    #[test]
    fn sizes_of_pictures() {
        assert_eq!(picture(&png(192, 96)), Some(("png", 192, 96)));
        assert_eq!(
            picture(b"\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x11\x08\x00\x20\x00\x40\x03"),
            Some(("jpeg", 64, 32))
        );
        assert_eq!(picture(b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\xbf\0\0\x5f\0\0"), Some(("webp", 192, 96)));
        assert_eq!(picture(b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f\xbf\xc0\x17\x00"), Some(("webp", 192, 96)));
        for n in 0..40 {
            let _ = picture(&b"\xff\xd8\xff\xe0\x00\x04ab\xff\xc0\x00\x11\x08\x00\x20\x00\x40\x03"[..n.min(18)]);
        }
        assert!(picture(b"GIF89a").is_none() && picture(b"").is_none());
        assert_eq!(color("#f00"), Some(("#ff0000".into(), 1.0)));
        assert_eq!(color("#8fff").unwrap().0, "#ffffff");
        assert!(color("#12").is_none() && color("red").is_none());
    }
}
