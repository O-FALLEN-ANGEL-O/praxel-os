//! Makes any SVG one that can only draw: known shapes, known attributes, and nothing that runs, loads or follows.
//! What is left also tells whether the icon has a single colour. Then it is a sign, and PraxelOS can print it in
//! any ink, on a plate or in a button.
use crate::xml::{number, read, Node};
use serde::Serialize;
use std::collections::HashMap;

const TAGS: [&str; 30] = [
    "svg",
    "g",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "use",
    "symbol",
    "image",
    "pattern",
    "filter",
    "feGaussianBlur",
    "feOffset",
    "feBlend",
    "feColorMatrix",
    "feFlood",
    "feComposite",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feDropShadow",
];
const PLACE: [&str; 49] = [
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "width",
    "height",
    "points",
    "transform",
    "viewBox",
    "preserveAspectRatio",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "offset",
    "clipPathUnits",
    "maskUnits",
    "maskContentUnits",
    "patternUnits",
    "patternContentUnits",
    "patternTransform",
    "filterUnits",
    "primitiveUnits",
    "in",
    "in2",
    "result",
    "stdDeviation",
    "dx",
    "dy",
    "mode",
    "type",
    "values",
    "operator",
    "k1",
    "k2",
    "k3",
    "k4",
    "radius",
    "pathLength",
    "overflow",
    "fr",
];
const PAINT: [&str; 28] = [
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "opacity",
    "clip-path",
    "clip-rule",
    "mask",
    "filter",
    "stop-color",
    "stop-opacity",
    "color",
    "flood-color",
    "flood-opacity",
    "display",
    "visibility",
    "mix-blend-mode",
    "isolation",
    "paint-order",
    "mask-type",
    "color-interpolation-filters",
];
const DRAWN: [&str; 7] = ["path", "rect", "circle", "ellipse", "line", "polyline", "polygon"];
const NODES: usize = 20_000;

pub struct Clean {
    pub svg: String,
    pub ink: bool,
    /// Its one colour, when that is not simply black.
    pub color: Option<Rgb>,
}
pub type Rgb = [u8; 3];
type Props = Vec<(String, String)>;

/// Only the letters and numbers of a path.
pub fn path(d: &str) -> Option<String> {
    let ok = |c: char| "MmLlHhVvCcSsQqTtAaZz0123456789+-.,eE".contains(c) || c.is_ascii_whitespace();
    (d.len() < 400_000 && d.chars().all(ok)).then(|| d.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
}
fn name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(80).collect()
}
/// The id in "url(#id)" or "#id".
fn points_to(v: &str) -> Option<String> {
    let v = v.trim();
    let v = v.strip_prefix("url(").map_or(v, |x| x.split(')').next().unwrap_or("").trim_matches(['"', '\'', ' ']));
    v.strip_prefix('#').map(name)
}
/// A value that means something only to the painter.
fn value(v: &str) -> Option<String> {
    let v = v.trim().trim_end_matches("!important").trim();
    // A named colour of the page it came from. What stands after the comma is meant for everyone else.
    let v = v.strip_prefix("var(").map_or(v, |x| x.trim_end_matches(')').split_once(',').map_or("", |x| x.1.trim()));
    if v.contains("url(") {
        return points_to(v).map(|id| format!("url(#{id})"));
    }
    (!v.is_empty() && v.len() < 400 && v.chars().all(|c| c.is_ascii_alphanumeric() || " #%.,()+-_".contains(c)))
        .then(|| v.to_string())
}
fn styles(s: &str) -> Props {
    s.split(';')
        .filter_map(|x| x.split_once(':'))
        .filter_map(|(k, v)| Some((k.trim().to_ascii_lowercase(), value(v)?)))
        .filter(|x| PAINT.contains(&x.0.as_str()))
        .collect()
}
/// The rules of a style sheet that name one class, one id or one kind of element. Drawing programs write no others.
fn sheet(t: &str) -> Vec<(String, Props)> {
    let (mut v, mut rest) = (vec![], String::new());
    for (i, x) in t.split("/*").enumerate() {
        rest.push_str(if i == 0 { x } else { x.split_once("*/").map_or("", |x| x.1) });
    }
    let mut t = rest.as_str();
    while let Some((who, r)) = t.split_once('{') {
        if who.trim_start().starts_with('@') {
            t = r; // the rules inside count too, and its last bracket is passed over
            continue;
        }
        let (body, r) = r.split_once('}').unwrap_or((r, ""));
        let p = styles(body);
        for w in who.trim_start_matches(['}', ' ', '\n', '\r', '\t']).split(',').map(str::trim) {
            if !w.is_empty() && !w.contains([' ', '>', ':', '[', '+', '~']) && v.len() < 2000 {
                v.push((w.to_string(), p.clone()));
            }
        }
        t = r;
    }
    v
}
struct Work {
    rules: Vec<(String, Props)>,
}
impl Work {
    /// Everything that decides how an element is painted, the strongest last.
    fn props(&self, n: &Node) -> Props {
        let mut p: Props = n
            .attrs
            .iter()
            .filter(|a| PAINT.contains(&a.0.as_str()))
            .filter_map(|a| Some((a.0.clone(), value(&a.1)?)))
            .collect();
        let mut add = |more: Props| {
            for (k, v) in more {
                p.retain(|x| x.0 != k);
                p.push((k, v));
            }
        };
        if !self.rules.is_empty() {
            let class: Vec<String> = n.get("class").unwrap_or("").split_whitespace().map(|c| format!(".{c}")).collect();
            let id = format!("#{}", n.get("id").unwrap_or(""));
            for how in 0..3 {
                for (w, r) in &self.rules {
                    if [
                        w == &n.tag || w == "*",
                        class.contains(w) || class.iter().any(|c| *w == format!("{}{c}", n.tag)),
                        *w == id,
                    ][how]
                    {
                        add(r.clone());
                    }
                }
            }
        }
        add(styles(n.get("style").unwrap_or("")));
        p
    }
    fn write(&self, n: &Node, root: bool, out: &mut String) {
        let tag = match n.tag.as_str() {
            "a" | "switch" => "g",
            t if TAGS.contains(&t) => t,
            _ => return,
        };
        let from = out.len();
        out.push('<');
        out.push_str(tag);
        let mut put = |k: &str, v: &str| {
            for s in [" ", k, "=\"", v, "\""] {
                out.push_str(s);
            }
        };
        if root {
            put("xmlns", "http://www.w3.org/2000/svg");
        }
        let (mut fine, mut drawn) = (true, false);
        for (k, v) in &n.attrs {
            match k.as_str() {
                "d" if tag == "path" => match path(v) {
                    Some(d) => (drawn, _) = (true, put("d", &d)),
                    None => fine = false,
                },
                "id" => put("id", &name(v)),
                // A link around a drawing says where to go. Nobody goes there from an icon.
                "href" if tag != "g" => {
                    let flat: String = v.split_ascii_whitespace().collect();
                    if v.trim().starts_with('#') {
                        put("href", &format!("#{}", points_to(v).unwrap_or_default()));
                    } else if tag == "image" && picture(&flat) {
                        put("href", &flat);
                    } else {
                        fine = false;
                    }
                }
                k if PLACE.contains(&k) && !(root && ["x", "y", "width", "height", "viewBox"].contains(&k)) => {
                    let ok = |c: char| c.is_ascii_alphanumeric() || " #%.,()+-_\n\r\t".contains(c);
                    if v.len() < 60_000 && v.chars().all(ok) {
                        put(k, &v.split_ascii_whitespace().collect::<Vec<_>>().join(" "));
                    }
                }
                _ => {}
            }
        }
        if root {
            put("viewBox", &view(n).map(|v| v.to_string()).join(" "));
        }
        for (k, v) in self.props(n) {
            put(&k, &v);
        }
        if !fine || (tag == "path" && !drawn) {
            out.truncate(from);
            return;
        }
        out.push('>');
        for k in &n.kids {
            self.write(k, false, out);
        }
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
    }
}
fn picture(v: &str) -> bool {
    let b = ["png", "jpeg", "jpg", "webp"].iter().find_map(|k| v.strip_prefix(&format!("data:image/{k};base64,")));
    b.is_some_and(|b| b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
}
fn view(n: &Node) -> [f32; 4] {
    let v: Vec<f32> = n.get("viewBox").unwrap_or("").split([' ', ',', '\n', '\t']).filter_map(number).collect();
    let size = |k| n.num(k).filter(|v| *v > 0.0);
    match v[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => [x, y, w, h],
        _ => [
            0.0,
            0.0,
            size("width").or(size("height")).unwrap_or(24.0),
            size("height").or(size("width")).unwrap_or(24.0),
        ],
    }
}
fn ids<'a>(root: &'a Node) -> HashMap<&'a str, &'a Node> {
    let mut m = HashMap::new();
    root.each(&mut |n| {
        if let Some(i) = n.get("id") {
            m.entry(i).or_insert(n);
        }
    });
    m
}
/// How much there is to draw once every copy is made. A few copies of copies of copies can stop a browser.
fn weigh<'a>(n: &'a Node, all: &HashMap<&str, &'a Node>, deep: usize, left: &mut usize) -> bool {
    if *left == 0 || deep > 80 {
        return false;
    }
    *left -= 1;
    let copy =
        (n.tag == "use").then(|| n.get("href").and_then(|v| all.get(v.trim().trim_start_matches('#')))).flatten();
    copy.is_none_or(|c| weigh(c, all, deep + 1, left)) && n.kids.iter().all(|k| weigh(k, all, deep + 1, left))
}

pub fn clean(text: &str) -> Option<Clean> {
    let root = read(text, NODES).filter(|n| n.tag == "svg")?;
    let mut rules = vec![];
    root.each(&mut |n| {
        if n.tag == "style" {
            rules.extend(sheet(&n.text));
        }
    });
    if !weigh(&root, &ids(&root), 0, &mut 40_000) {
        return None;
    }
    let mut svg = String::with_capacity(text.len().min(1 << 20));
    Work { rules }.write(&root, true, &mut svg);
    let mine = read(&svg, NODES)?;
    let mut look = Look { all: ids(&mine), color: None, many: false, any: false };
    look.see(&mine, ("black", "none"), 0);
    // An empty picture is no icon.
    look.any.then(|| Clean { ink: !look.many, color: look.color.as_deref().filter(|_| !look.many).and_then(rgb), svg })
}
/// The numbers of a colour that `same` has written.
fn rgb(c: &str) -> Option<Rgb> {
    const NAMES: [(&str, u32); 24] = [
        ("red", 0xff0000),
        ("orange", 0xffa500),
        ("yellow", 0xffff00),
        ("green", 0x008000),
        ("blue", 0x0000ff),
        ("purple", 0x800080),
        ("pink", 0xffc0cb),
        ("teal", 0x008080),
        ("navy", 0x000080),
        ("maroon", 0x800000),
        ("lime", 0x00ff00),
        ("cyan", 0x00ffff),
        ("aqua", 0x00ffff),
        ("magenta", 0xff00ff),
        ("fuchsia", 0xff00ff),
        ("olive", 0x808000),
        ("gold", 0xffd700),
        ("crimson", 0xdc143c),
        ("tomato", 0xff6347),
        ("coral", 0xff7f50),
        ("brown", 0xa52a2a),
        ("gray", 0x808080),
        ("grey", 0x808080),
        ("silver", 0xc0c0c0),
    ];
    let n = if let Some(x) = c.strip_prefix('#').filter(|x| x.len() >= 6) {
        u32::from_str_radix(x.get(..6)?, 16).ok()?
    } else if let Some(x) = c.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let v: Vec<u32> = x.split(',').map_while(|x| x.parse().ok()).collect();
        let [r, g, b] = v[..] else { return None };
        r.min(255) << 16 | g.min(255) << 8 | b.min(255)
    } else {
        NAMES.iter().find(|x| x.0 == c)?.1
    };
    (n != 0).then_some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
/// Red or blue, but not grey.
pub fn bright(c: &Rgb) -> bool {
    c.iter().max() > c.iter().min().map(|x| x.saturating_add(39)).as_ref()
}
/// It can be seen on paper and on slate, so it needs no other ink there.
pub fn seen(c: &Rgb) -> bool {
    (64..=224).contains(c.iter().max().unwrap_or(&0)) || bright(c)
}
/// Which colours an icon is painted in.
struct Look<'a> {
    all: HashMap<&'a str, &'a Node>,
    color: Option<String>,
    many: bool,
    any: bool,
}
/// "#fff", "white" and "#FFFFFF" are the same.
fn same(c: &str) -> String {
    let c = c.to_ascii_lowercase().replace(' ', "");
    match c.as_str() {
        "black" | "currentcolor" | "rgb(0,0,0)" => "#000000".into(),
        "white" | "rgb(255,255,255)" => "#ffffff".into(),
        s if s.len() == 4 && s.starts_with('#') => {
            s.chars().flat_map(|c| if c == '#' { vec![c] } else { vec![c, c] }).collect()
        }
        _ => c,
    }
}
impl<'a> Look<'a> {
    fn see(&mut self, n: &'a Node, (fill, stroke): (&'a str, &'a str), deep: usize) {
        if deep > 80 || n.get("display") == Some("none") || n.get("visibility") == Some("hidden") {
            return;
        }
        let (fill, stroke) = (n.get("fill").unwrap_or(fill), n.get("stroke").unwrap_or(stroke));
        match n.tag.as_str() {
            "svg" | "g" | "symbol" => {
                self.many |= n.get("filter").is_some();
                for k in n.kids.iter().filter(|k| k.tag != "symbol") {
                    self.see(k, (fill, stroke), deep + 1);
                }
            }
            "use" => {
                if let Some(t) = n.get("href").and_then(|v| self.all.get(&v[1..])).copied() {
                    self.see(t, (fill, stroke), deep + 1);
                }
            }
            "image" => (self.many, self.any) = (true, true),
            // Nothing is drawn without a line to follow.
            "path" if n.get("d").is_none_or(|d| d.trim().is_empty()) => {}
            t if DRAWN.contains(&t) => {
                for c in [fill, stroke] {
                    if c == "none" || c == "transparent" {
                        continue;
                    }
                    self.any = true;
                    let c = same(c);
                    self.many |= c.starts_with("url(")
                        || n.get("filter").is_some()
                        || self.color.as_ref().is_some_and(|x| *x != c);
                    self.color = Some(c);
                }
            }
            _ => {}
        }
    }
}

// ---- Signs ----
/// One stroke or surface of a sign, in a box of 24 by 24.
#[derive(Serialize, Debug, PartialEq)]
pub struct Shape {
    pub d: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub m: Option<[f32; 6]>,
    /// How dense the ink is, when it is not solid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub o: Option<f32>,
    /// Where it crosses itself there is a hole.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub e: bool,
    /// The width of the line. Without it, it is a surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub j: Option<String>,
}
type Matrix = [f32; 6];
fn times(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
fn matrix(t: &str) -> Option<Matrix> {
    let (mut m, mut rest) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], t.trim());
    while let Some((f, r)) = rest.split_once('(') {
        let (v, r) = r.split_once(')')?;
        let v: Vec<f32> = v.split([' ', ',']).filter(|x| !x.is_empty()).map(number).collect::<Option<_>>()?;
        let turn = |a: f32| {
            let (s, c) = a.to_radians().sin_cos();
            [c, s, -s, c, 0.0, 0.0]
        };
        m = times(
            m,
            match (f.trim_matches([' ', ',']), &v[..]) {
                ("matrix", &[a, b, c, d, e, f]) => [a, b, c, d, e, f],
                ("translate", &[x]) => [1.0, 0.0, 0.0, 1.0, x, 0.0],
                ("translate", &[x, y]) => [1.0, 0.0, 0.0, 1.0, x, y],
                ("scale", &[x]) => [x, 0.0, 0.0, x, 0.0, 0.0],
                ("scale", &[x, y]) => [x, 0.0, 0.0, y, 0.0, 0.0],
                ("rotate", &[a]) => turn(a),
                ("rotate", &[a, x, y]) => {
                    times(times([1.0, 0.0, 0.0, 1.0, x, y], turn(a)), [1.0, 0.0, 0.0, 1.0, -x, -y])
                }
                ("skewX", &[a]) => [1.0, 0.0, a.to_radians().tan(), 1.0, 0.0, 0.0],
                ("skewY", &[a]) => [1.0, a.to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
                _ => return None,
            },
        );
        rest = r.trim_start();
    }
    Some(m)
}
/// Any plain shape as a path.
fn outline(n: &Node) -> Option<String> {
    let v = |k| n.num(k).unwrap_or(0.0);
    let ring = |x: f32, y: f32, a: f32, b: f32| {
        (a > 0.0 && b > 0.0)
            .then(|| format!("M{} {y}a{a} {b} 0 1 0 {} 0a{a} {b} 0 1 0 {} 0z", x - a, 2.0 * a, -2.0 * a))
    };
    match n.tag.as_str() {
        "path" => n.get("d").map(str::to_string),
        "circle" => ring(v("cx"), v("cy"), v("r"), v("r")),
        "ellipse" => ring(v("cx"), v("cy"), v("rx"), v("ry")),
        "line" => Some(format!("M{} {}L{} {}", v("x1"), v("y1"), v("x2"), v("y2"))),
        "polyline" | "polygon" => Some(format!("M{}{}", n.get("points")?, if n.tag == "polygon" { "z" } else { "" })),
        "rect" => {
            let (x, y, w, h) = (v("x"), v("y"), v("width"), v("height"));
            let (rx, ry) = (
                n.num("rx").or(n.num("ry")).unwrap_or(0.0).min(w / 2.0),
                n.num("ry").or(n.num("rx")).unwrap_or(0.0).min(h / 2.0),
            );
            let (a, b) = (w - 2.0 * rx, h - 2.0 * ry);
            if w <= 0.0 || h <= 0.0 {
                None
            } else if rx <= 0.0 || ry <= 0.0 {
                Some(format!("M{x} {y}h{w}v{h}h{}z", -w))
            } else {
                Some(format!("M{} {y}h{a}a{rx} {ry} 0 0 1 {rx} {ry}v{b}a{rx} {ry} 0 0 1 {} {ry}h{}a{rx} {ry} 0 0 1 {} {}v{}a{rx} {ry} 0 0 1 {rx} {}z", x + rx, -rx, -a, -rx, -ry, -b, -ry))
            }
        }
        _ => None,
    }
}
/// The corners of a path made of straight lines.
fn corners(d: &str) -> Option<[f32; 4]> {
    let (mut at, mut b) = ((0f32, 0f32), [f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
    let mut start = at;
    let mut i = 0;
    while i < d.len() {
        let c = d.as_bytes()[i] as char;
        i += 1;
        if c == ' ' || c == ',' {
            continue;
        }
        let end = d[i..].find(|c: char| c.is_ascii_alphabetic()).map_or(d.len(), |e| i + e);
        let v: Vec<f32> = d[i..end]
            .replace('-', " -")
            .split([' ', ','])
            .filter(|x| !x.is_empty())
            .map(number)
            .collect::<Option<_>>()?;
        i = end;
        let (dx, dy) = if c.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        match (c.to_ascii_uppercase(), &v[..]) {
            ('M', &[x, y]) => {
                at = (dx + x, dy + y);
                start = at;
            }
            ('L', &[x, y]) => at = (dx + x, dy + y),
            ('H', &[x]) => at.0 = dx + x,
            ('V', &[y]) => at.1 = dy + y,
            ('Z', &[]) => at = start,
            _ => return None,
        }
        b = [b[0].min(at.0), b[1].min(at.1), b[2].max(at.0), b[3].max(at.1)];
    }
    Some(b)
}
#[derive(Clone)]
struct Pen<'a> {
    m: Matrix,
    fill: &'a str,
    stroke: &'a str,
    width: f32,
    cap: Option<&'a str>,
    join: Option<&'a str>,
    rule: Option<&'a str>,
    fade: [f32; 3],
}
struct Trace<'a> {
    all: HashMap<&'a str, &'a Node>,
    view: [f32; 4],
    out: Vec<Shape>,
}
impl<'a> Trace<'a> {
    /// Whether a mask leaves the whole picture as it is. Many programs put one around every icon.
    fn open(&self, v: Option<&str>) -> bool {
        let Some(v) = v.filter(|v| *v != "none") else { return true };
        let Some(k) = points_to(v)
            .and_then(|i| self.all.get(i.as_str()).copied())
            .filter(|m| m.kids.len() == 1)
            .map(|m| &m.kids[0])
        else {
            return false;
        };
        let [x, y, w, h] = self.view;
        let e = w / 50.0;
        k.get("transform").is_none()
            && outline(k)
                .and_then(|d| corners(&d))
                .is_some_and(|b| b[0] <= x + e && b[1] <= y + e && b[2] >= x + w - e && b[3] >= y + h - e)
    }
    fn go(&mut self, n: &'a Node, mut p: Pen<'a>, deep: usize) -> Option<()> {
        if n.get("display") == Some("none")
            || n.get("visibility") == Some("hidden")
            || ["defs", "clipPath", "mask", "symbol", "linearGradient", "radialGradient"].contains(&n.tag.as_str())
        {
            return Some(());
        }
        if deep > 40 || n.get("filter").is_some() || !self.open(n.get("clip-path")) || !self.open(n.get("mask")) {
            return None;
        }
        p.m = times(p.m, matrix(n.get("transform").unwrap_or(""))?);
        p.fill = n.get("fill").unwrap_or(p.fill);
        p.stroke = n.get("stroke").unwrap_or(p.stroke);
        p.width = n.num("stroke-width").unwrap_or(p.width);
        p.cap = n.get("stroke-linecap").or(p.cap);
        p.join = n.get("stroke-linejoin").or(p.join);
        p.rule = n.get("fill-rule").or(p.rule);
        for (i, k) in ["opacity", "fill-opacity", "stroke-opacity"].iter().enumerate() {
            if let Some(v) = n.num(k) {
                p.fade[i] = if i == 0 { p.fade[0] * v } else { v };
            }
        }
        match n.tag.as_str() {
            "g" | "svg" if n.tag == "g" || deep == 0 => {
                for k in &n.kids {
                    self.go(k, p.clone(), deep + 1)?;
                }
            }
            "use" => {
                let t = n.get("href").and_then(|v| self.all.get(&v[1..])).copied()?;
                p.m = times(p.m, [1.0, 0.0, 0.0, 1.0, n.num("x").unwrap_or(0.0), n.num("y").unwrap_or(0.0)]);
                self.go(t, p, deep + 1)?;
            }
            t if DRAWN.contains(&t) => {
                let on = |c: &str| c != "none" && c != "transparent";
                let r = |v: f32| (v * 10_000.0).round() / 10_000.0;
                for (paint, line) in [(p.fill, false), (p.stroke, true)] {
                    let o = r(p.fade[0] * p.fade[1 + line as usize]);
                    if !on(paint) || o <= 0.0 || (line && p.width <= 0.0) {
                        continue;
                    }
                    let m = p.m.map(r);
                    let word = |v: Option<&str>, plain| {
                        v.filter(|v| line && *v != plain && ["round", "square", "bevel"].contains(v))
                            .map(str::to_string)
                    };
                    self.out.push(Shape {
                        d: outline(n)?,
                        m: (m != [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).then_some(m),
                        o: (o < 1.0).then_some(o),
                        e: !line && p.rule == Some("evenodd"),
                        s: line.then(|| r(p.width)),
                        c: word(p.cap, "butt"),
                        j: word(p.join, "miter"),
                    });
                }
            }
            _ => return None,
        }
        Some(())
    }
}
/// The shapes of a one-colour icon, or nothing when it needs more than plain shapes. Takes what `clean` made.
pub fn sign(svg: &str) -> Option<Vec<Shape>> {
    let n = read(svg, 400)?;
    let [x, y, w, h] = view(&n);
    // Some sets draw to the very edge of their page. They get the margin the others have.
    let edge = if h == 512.0 || h == 640.0 || h == 16.0 { 1.4 } else { 0.0 };
    let k = (24.0 - 2.0 * edge) / w.max(h);
    let m = [k, 0.0, 0.0, k, (24.0 - w * k) / 2.0 - x * k, (24.0 - h * k) / 2.0 - y * k];
    let mut t = Trace { all: ids(&n), view: [x, y, w, h], out: vec![] };
    t.go(
        &n,
        Pen { m, fill: "black", stroke: "none", width: 1.0, cap: None, join: None, rule: None, fade: [1.0; 3] },
        0,
    )?;
    let size: usize = t.out.iter().map(|s| s.d.len()).sum();
    (!t.out.is_empty() && size < 9000).then_some(t.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(s: &str) -> Clean {
        clean(s).unwrap()
    }
    #[test]
    fn nothing_that_runs_or_loads_stays() {
        let s = c(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9" onload="alert(1)"><script>alert(2)</script><style>@import url(http://evil/x.css); path{fill:url(http://evil)}</style>
            <foreignObject><iframe src="javascript:alert(3)"/></foreignObject><image href="http://evil/a.png"/><image href="data:image/svg+xml;base64,PHN2Zz4="/><use href="http://evil/a.svg#b"/>
            <a href="javascript:alert(4)"><path onclick="x()" d="M0 0h9" style="background:url(//evil);fill:#f00"/></a><animate attributeName="href" to="javascript:x"/><set/><path d="M0&quot; onload=&quot;x"/>
            <text>hi</text><path d="M1 1h1" fill="&quot;&gt;&lt;script&gt;"/></svg>"##).svg;
        for no in [
            "script",
            "evil",
            "alert",
            "onload",
            "onclick",
            "javascript",
            "iframe",
            "import",
            "animate",
            "foreign",
            "hi<",
            "svg+xml",
            "&",
        ] {
            assert!(!s.contains(no), "{no} in {s}");
        }
        assert!(s.contains(r##"<g><path d="M0 0h9" fill="#f00"></path></g>"##), "{s}");
        assert!(
            clean("<html><svg/></html>").is_none() && clean("<svg/>").is_none() && clean("<svg><g/></svg>").is_none()
        );
        assert!(
            clean("<svg><path/></svg>").is_none()
                && clean("<svg><path d=' '/></svg>").is_none()
                && clean("<svg><path d='&k;'/></svg>").is_none()
        );
    }
    #[test]
    fn copies_of_copies_are_refused() {
        let mut t = String::from("<svg><defs><g id='a0'><path d='M0 0h1'/></g>");
        for i in 1..12 {
            t += &format!("<g id='a{i}'>{}</g>", format!("<use href='#a{}'/>", i - 1).repeat(10));
        }
        assert!(clean(&(t + "</defs><use href='#a11'/></svg>")).is_none());
        assert!(clean("<svg><g id='a'><path d='M0 0h1'/><use href='#a'/></g></svg>").is_none(), "a copy of itself");
        assert!(clean("<svg><symbol id='s'><path d='M0 0h1'/></symbol><use xlink:href='#s'/></svg>").unwrap().ink);
    }
    #[test]
    fn says_which_colour_it_has() {
        let dark = [
            ("black", None),
            ("currentColor", None),
            ("#000", None),
            ("blurple", None),
            ("#zzzzzz", None),
            ("url(#a)", None),
        ];
        for (fill, is) in dark.into_iter().chain([
            ("#e33", Some([0xee, 0x33, 0x33])),
            ("rgb(1, 2, 300)", Some([1, 2, 255])),
            ("Tomato", Some([255, 99, 71])),
            ("#90a4aeff", Some([0x90, 0xa4, 0xae])),
        ]) {
            assert_eq!(c(&format!("<svg><path d='M0 0h1' fill='{fill}'/></svg>")).color, is, "{fill}");
        }
        assert!(bright(&[0xee, 0x33, 0x33]) && !bright(&[0x90, 0xa4, 0xae]) && !bright(&[255; 3]));
        assert!(seen(&[0x90, 0xa4, 0xae]) && seen(&[255, 230, 0]) && !seen(&[0x21; 3]) && !seen(&[0xfa; 3]));
    }
    #[test]
    fn knows_one_colour_from_many() {
        for one in [
            "<path d='M0 0h1'/>",
            "<path fill='#fff' d='M0 0h1'/><path d='M0 0' fill='white'/>",
            "<path fill='none' stroke='currentColor' d='M0 0h1'/><rect width='24' height='24' fill='none'/>",
            "<style>.a{fill:#123}</style><path class='a b' d='M0 0h1'/><g style='fill:#112233'><circle r='2'/></g>",
            "<path opacity='.3' d='M0 0h1'/><path d='M2 0h1'/>",
        ] {
            assert!(c(&format!("<svg>{one}</svg>")).ink, "{one}");
        }
        for many in [
            "<path d='M0 0h1'/><path fill='red' d='M0 0h1'/>",
            "<path fill='url(#g)' d='M0 0h1'/>",
            "<path d='M0 0h1' stroke='red'/>",
            "<image href='data:image/png;base64,AAAA'/>",
        ] {
            assert!(!c(&format!("<svg>{many}</svg>")).ink, "{many}");
        }
    }
    #[test]
    fn style_sheets_are_followed() {
        let s = c("<svg><style>/* a{ */ .cls-1,.cls-2{fill:#abc; stroke:none} path#x{fill:red} #x{opacity:.5!important} @media print{.cls-1{fill:blue}} .d{fill:var(--c, #0f0)}</style><path id='x' class='cls-1' fill='#000' d='M0 0h1'/><path class='d' d='M0 0h2'/></svg>").svg;
        assert!(s.contains("stroke=\"none\"") && s.contains("opacity=\".5\"") && s.contains("fill=\"#0f0\""), "{s}");
    }
    #[test]
    fn signs_fit_a_box_of_24() {
        // A Material symbol: its page starts above zero.
        let s = sign(&c("<svg height='24px' viewBox='0 -960 960 960' width='24px' fill='#e3e3e3'><path d='M240-200h120v-240'/></svg>").svg).unwrap();
        assert_eq!(
            s,
            [Shape {
                d: "M240-200h120v-240".into(),
                m: Some([0.025, 0.0, 0.0, 0.025, 0.0, 24.0]),
                o: None,
                e: false,
                s: None,
                c: None,
                j: None
            }]
        );
        // Lucide: lines and other shapes.
        let s = sign(&c("<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round'><circle cx='12' cy='12' r='3'/><line x1='1' x2='2' y1='3' y2='4'/></svg>").svg).unwrap();
        assert_eq!(
            (s[0].d.as_str(), s[0].s, s[0].c.as_deref(), s[1].d.as_str()),
            ("M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z", Some(2.0), Some("round"), "M1 3L2 4")
        );
        // A mask over the whole page changes nothing. One over a part does.
        let t = |d: &str| {
            sign(&c(&format!("<svg viewBox='0 0 24 24'><clipPath id='a'><path d='{d}'/></clipPath><g clip-path='url(#a)'><path fill-opacity='.3' fill-rule='evenodd' d='M1 1h2'/></g></svg>")).svg)
        };
        let s = t("M0 0h24v24H0z").unwrap();
        assert!(s[0].e && s[0].o == Some(0.3) && s[0].m.is_none());
        assert!(t("M0 0h12v24H0z").is_none());
        // The outline of a page has no ink, and a narrow sign sits in the middle.
        let s = sign(&c("<svg viewBox='0 0 320 512'><path fill='none' d='M0 0h1'/><path transform='translate(10 20) scale(2)' d='M0 0h1'/></svg>").svg).unwrap();
        assert_eq!(s.len(), 1);
        assert!((s[0].m.unwrap()[0] - 2.0 * 21.2 / 512.0).abs() < 1e-3 && s[0].m.unwrap()[4] > 5.0);
    }
    #[test]
    fn shapes_become_paths() {
        let o = |t: &str| outline(&read(t, 5).unwrap());
        assert_eq!(o("<rect x='1' y='2' width='3' height='4'/>").unwrap(), "M1 2h3v4h-3z");
        assert_eq!(
            o("<rect width='10' height='10' rx='2'/>").unwrap(),
            "M2 0h6a2 2 0 0 1 2 2v6a2 2 0 0 1 -2 2h-6a2 2 0 0 1 -2 -2v-6a2 2 0 0 1 2 -2z"
        );
        assert_eq!(o("<polygon points='1,2 3,4'/>").unwrap(), "M1,2 3,4z");
        assert!(o("<rect/>").is_none());
        let m = matrix("translate(10,20) rotate(90) scale(2 3)").unwrap();
        assert!((m[1] - 2.0).abs() < 1e-4 && (m[2] + 3.0).abs() < 1e-4 && m[4] == 10.0);
        assert!(matrix("spin(3)").is_none());
    }
}
