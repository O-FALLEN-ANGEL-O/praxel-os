//! Icon packs for PraxelOS. `Set::make` reads a file nobody has checked, once, and writes three files of its own: the
//! pictures one after another, a list of what they are called, and a few words about the set. Everything later only
//! reads those.
pub mod android;
pub mod archive;
pub mod names;
pub mod svg;
pub mod vector;
pub mod xml;

use android::Table;
use archive::Archive;
use names::{Index, Want};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use vector::Found;

/// The most a set may hold.
const ICONS: usize = 40_000;
const ROOM: u64 = 300 << 20;
/// The largest file for one icon, and for one of the lists in an app.
const ONE: u64 = 1_500_000;
const LIST: u64 = 48 << 20;
/// Small signs or file icons are used when a set has at least this share of them. A few would not match the rest.
const SHARE: f32 = 0.6;
const KINDS: [&str; 4] = ["image/svg+xml", "image/png", "image/webp", "image/jpeg"];

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Icon {
    /// What it shows, in words.
    n: String,
    /// The name of the app it was made for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    t: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    s: String,
    k: u8,
    /// It has one colour, so it can be printed in any ink.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    i: bool,
    a: u64,
    l: u32,
    /// That colour, while the set is being made.
    #[serde(skip)]
    c: Option<svg::Rgb>,
}
/// What an Android pack puts behind and over an app it does not know.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Dress {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub back: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upon: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f32>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct About {
    pub name: String,
    pub count: usize,
    /// How many of them have one colour.
    pub ink: usize,
    pub styles: Vec<(String, usize)>,
    pub size: u64,
    pub when: u64,
    /// Loose files the owner added one by one, all in one set.
    #[serde(default)]
    pub own: bool,
    #[serde(default)]
    pub dress: Dress,
    /// A few icons that show what it looks like: the number, and the shapes when it has one colour.
    #[serde(default)]
    pub show: Vec<Value>,
}
#[derive(Serialize, Deserialize)]
struct List {
    icons: Vec<Icon>,
    /// Which app an icon was made for, by the app's Android name.
    apps: BTreeMap<String, u32>,
}

// ---- Reading a file nobody has checked ----
struct Maker {
    out: BufWriter<File>,
    at: u64,
    icons: Vec<Icon>,
    /// Icons whose style may be a part of their name.
    maybe: Vec<u32>,
    apps: BTreeMap<String, u32>,
    dress: Dress,
    title: Option<String>,
    /// What the archive calls itself, for a file whose own name says nothing.
    hint: Option<String>,
}
type Done<T> = Result<T, String>;
fn say<T>(t: &str) -> Done<T> {
    Err(t.into())
}
fn disk(e: std::io::Error) -> String {
    format!("The server could not store it: {e}")
}
/// A picture made ready to show, its type, whether it has one colour, and which.
type Ready = (Vec<u8>, u8, bool, Option<svg::Rgb>);
fn ready(b: Vec<u8>, name: &str, look: vector::Look) -> Option<Ready> {
    if let Some((kind, w, h)) = vector::picture(&b) {
        let k = KINDS.iter().position(|x| x.ends_with(kind))? as u8;
        // Icons are about as wide as they are high. Banners and photos are something else.
        return (w.max(h) <= 2048 && w >= 8 && h >= 8 && w.max(h) <= 2 * w.min(h)).then_some((b, k, false, None));
    }
    let text = if b.first() == Some(&3) {
        vector::svg(&android::xml(&b, 20_000)?, look)?
    } else {
        let t = xml::words(&b);
        let n = if t.contains("<svg") { None } else { Some(xml::read(&t, 20_000)?) };
        match n {
            Some(n) if name.ends_with(".xml") => vector::svg(&n, look)?,
            _ => t,
        }
    };
    let c = svg::clean(&text)?;
    Some((c.svg.into_bytes(), 0, c.ink, c.color))
}
impl Maker {
    /// Google's newer sets have "home" and "home-fill" side by side in one folder. Those are two styles.
    fn filled_ones(&mut self) {
        for (is, full) in [("outlined", "filled"), ("round", "round-filled"), ("sharp", "sharp-filled")] {
            let names: HashSet<&str> = self.icons.iter().filter(|i| i.s == is).map(|i| i.n.as_str()).collect();
            let some: Vec<usize> = (0..self.icons.len())
                .filter(|&i| {
                    self.icons[i].s == is
                        && self.icons[i]
                            .n
                            .rsplit_once(' ')
                            .is_some_and(|(a, b)| ["fill", "filled"].contains(&b) && names.contains(a))
                })
                .collect();
            if some.len() * 4 > names.len() {
                some.into_iter().for_each(|i| self.icons[i].s = full.into());
            }
        }
    }
    /// Some sets give each icon a colour of its own, such as a red PDF and a blue folder. Those colours stay. When all
    /// have the same colour, or only a few stand out, they are signs for any ink.
    fn keep_colours(&mut self, base: usize, own: bool) {
        let mut seen: HashMap<svg::Rgb, usize> = HashMap::new();
        let all = self.icons[base..]
            .iter()
            .filter(|i| i.i)
            .inspect(|i| {
                if let Some(c) = i.c.filter(svg::bright) {
                    *seen.entry(c).or_default() += 1
                }
            })
            .count();
        let (n, most) = (seen.values().sum::<usize>(), seen.values().max().copied().unwrap_or(0));
        let mixed = n * 3 > all && most * 10 < n * 6;
        for i in self.icons[base..].iter_mut().filter(|i| i.i) {
            i.i = !i.c.is_some_and(|c| if own { svg::bright(&c) } else { mixed && svg::seen(&c) });
        }
    }
    fn put(&mut self, name: String, title: Option<String>, style: &str, (b, k, i, c): Ready) -> Done<Option<u32>> {
        if self.icons.len() >= ICONS || self.at + b.len() as u64 > ROOM {
            return Ok(None);
        }
        self.out.write_all(&b).map_err(disk)?;
        self.icons.push(Icon { n: name, t: title, s: style.into(), k, i, a: self.at, l: b.len() as u32, c });
        self.at += b.len() as u64;
        Ok(Some(self.icons.len() as u32 - 1))
    }
    /// One file on its own, called what its file is called.
    fn single(&mut self, b: Vec<u8>, name: &str) -> Done<()> {
        let is = names::of(name).unwrap_or(names::Name { name: "icon".into(), style: "", maybe: false });
        let Some(p) = ready(b, &name.to_lowercase(), &|_| Found::Nothing) else {
            return say("That file has no icon in it that could be read");
        };
        self.put(is.name, None, "", p)?;
        Ok(())
    }
    /// A zip or tar file full of pictures.
    fn loose(&mut self, a: &Archive) -> Done<()> {
        let by: HashMap<&str, usize> = a.entries.iter().enumerate().map(|(i, e)| (e.name.as_str(), i)).collect();
        let source = a
            .entries
            .iter()
            .any(|e| e.name.contains("/drawable") || e.name.starts_with("drawable") || e.name.contains("android"));
        let mut all: BTreeMap<(String, &'static str, bool), Vec<(i32, usize)>> = BTreeMap::new();
        for (i, e) in a.entries.iter().enumerate() {
            let low = e.name.to_lowercase();
            let parts: Vec<&str> = low.split('/').collect();
            if parts.iter().any(|p| p.starts_with('.') || *p == "__macosx") {
                continue;
            }
            let Some(rank) = rank(&low, source) else { continue };
            // A link is worth following, but the file itself is better.
            let Some(is) = names::of(&e.name) else { continue };
            all.entry((is.name, is.style, is.maybe)).or_default().push((rank - e.link as i32, i));
        }
        // Colours and shapes that one drawing borrows from another, in the source of an Android pack.
        let look = |r: &str| {
            let Some((kind, name)) = r.strip_prefix('@').and_then(|r| r.split_once('/')) else { return Found::Nothing };
            let hit = a.entries.iter().position(|e| {
                e.name.contains(&format!("/{kind}"))
                    && e.name.rsplit('/').next().and_then(|f| f.split('.').next()) == Some(name)
            });
            match hit.and_then(|i| a.read(i, ONE).ok()) {
                Some(b) if vector::picture(&b).is_some() => Found::Picture(b),
                Some(b) => xml::read(&xml::words(&b), 5000).map_or(Found::Nothing, Found::Xml),
                None => Found::Nothing,
            }
        };
        let mut made: HashMap<usize, u32> = HashMap::new();
        for ((name, style, maybe), mut v) in all {
            let from = self.icons.len();
            v.sort_by_key(|x| (-x.0, a.entries[x.1].name.len(), x.1));
            for (_, i) in v.into_iter().take(3) {
                let Some(i) = follow(a, &by, i) else { continue };
                if let Some(&n) = made.get(&i) {
                    // The same picture under another name.
                    if self.icons.len() < ICONS {
                        let same = Icon { n: name, s: style.into(), t: None, ..self.icons[n as usize].clone() };
                        self.icons.push(same);
                    }
                    break;
                }
                let e = &a.entries[i];
                if let Some(p) = a.read(i, ONE).ok().and_then(|b| ready(b, &e.name.to_lowercase(), &look)) {
                    if let Some(n) = self.put(name.clone(), None, style, p)? {
                        made.insert(i, n);
                    }
                    break;
                }
            }
            if maybe && self.icons.len() > from {
                self.maybe.push(from as u32);
            }
        }
        // The list of an Android pack also helps when only its source is there.
        for i in (0..a.entries.len())
            .filter(|&i| ["appfilter.xml", "grayscale_icon_map.xml"].iter().any(|n| a.entries[i].name.ends_with(n)))
            .take(4)
        {
            if let Some(f) = a.read(i, LIST).ok().and_then(|b| filter(&b)) {
                let by: HashMap<String, u32> =
                    self.icons.iter().enumerate().map(|(i, x)| (x.n.replace(' ', ""), i as u32)).collect();
                for x in &f.items {
                    let Some(&n) = names::of(&x.drawable).and_then(|k| by.get(&k.name.replace(' ', ""))) else {
                        continue;
                    };
                    self.apps.entry(x.app.clone()).or_insert(n);
                    self.icons[n as usize].t = self.icons[n as usize].t.take().or(x.name.clone());
                }
                for (kind, name) in &f.dress {
                    if let Some(&n) = names::of(name).and_then(|k| by.get(&k.name.replace(' ', ""))) {
                        self.behind(kind, n);
                    }
                }
                self.dress.scale = self.dress.scale.or(f.scale());
            }
        }
        // Linux themes and npm packages carry their name inside.
        let top = |file: &str| {
            let i = (0..a.entries.len())
                .filter(|&i| a.entries[i].name.rsplit('/').next() == Some(file))
                .min_by_key(|&i| a.entries[i].name.matches('/').count())?;
            a.read(i, 1 << 20).ok()
        };
        let theme = top("index.theme")
            .and_then(|b| xml::words(&b).lines().find_map(|l| l.strip_prefix("Name=").map(|n| n.trim().to_string())));
        self.title = self.title.take().or(theme.filter(|n| !n.is_empty()));
        let npm = top("package.json").and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        self.hint = self.hint.take().or(npm.and_then(|v| Some(title(&v["name"].as_str()?.replace(['@', '/'], " ")))));
        Ok(())
    }
    /// An Android app: an icon pack, or any other app, which gives its own icon.
    fn app(&mut self, all: &[Archive]) -> Done<()> {
        let by: Vec<HashMap<&str, usize>> =
            all.iter().map(|a| a.entries.iter().enumerate().map(|(i, e)| (e.name.as_str(), i)).collect()).collect();
        let file = |path: &str, most: u64| by.iter().zip(all).find_map(|(m, a)| a.read(*m.get(path)?, most).ok());
        let tables: Vec<Table> = by
            .iter()
            .zip(all)
            .filter_map(|(m, a)| Table::read(a.read(*m.get("resources.arsc")?, LIST).ok()?))
            .collect();
        if tables.is_empty() {
            return say("That app is damaged: it has no list of its pictures");
        }
        let id = |r: &str| tables.iter().find_map(|t| t.id(r));
        let load = |id: u32| {
            let mut v: Vec<String> = tables.iter().flat_map(|t| t.files(id)).collect();
            v.dedup();
            v.into_iter().take(4)
        };
        let look = |r: &str| {
            let Some(id) = id(r) else { return Found::Nothing };
            if let Some(c) = tables.iter().find_map(|t| t.color(id)) {
                return Found::Color(c);
            }
            for p in load(id) {
                let Some(b) = file(&p, ONE) else { continue };
                if vector::picture(&b).is_some() {
                    return Found::Picture(b);
                }
                if let Some(n) = android::xml(&b, 20_000) {
                    return Found::Xml(n);
                }
            }
            Found::Nothing
        };
        let draw = |id: u32| load(id).find_map(|p| ready(file(&p, ONE)?, "", &look));
        // What the app says about itself: its name and its own icon.
        let about = file("AndroidManifest.xml", LIST).and_then(|b| android::xml(&b, 100_000));
        let part = about.as_ref().and_then(|m| m.kids.iter().find(|k| k.tag == "application"));
        let pkg = about.as_ref().and_then(|m| m.get("package")).unwrap_or("").to_string();
        self.title = part
            .and_then(|p| p.get("label"))
            .and_then(|l| {
                if l.starts_with('@') {
                    tables.iter().find_map(|t| t.text(t.id(l)?))
                } else {
                    Some(l.to_string())
                }
            })
            .filter(|t| !t.trim().is_empty());

        // The lists of an icon pack stand beside its pictures, or among its packed files.
        let packed = |name: &str| {
            id(&format!("@xml/{name}"))
                .or_else(|| id(&format!("@raw/{name}")))
                .and_then(|i| load(i).next())
                .and_then(|p| file(&p, LIST))
        };
        let mut f = Filter::default();
        for name in ["appfilter", "grayscale_icon_map", "icon_map"] {
            for b in [file(&format!("assets/{name}.xml"), LIST), packed(name)].into_iter().flatten() {
                if let Some(x) = filter(&b) {
                    f.items.extend(x.items);
                    f.dress.extend(x.dress);
                    f.scale = f.scale.or(x.scale);
                }
            }
        }
        if f.items.is_empty() {
            let own = part.and_then(|p| p.get("icon").or(p.get("roundIcon"))).and_then(id);
            let Some(p) = own.and_then(draw) else {
                return say("That app is no icon pack, and its own icon could not be read");
            };
            let name = self.title.clone().unwrap_or_else(|| pkg.rsplit('.').next().unwrap_or("app").into());
            if let Some(n) = self.put(names::words(&name).join(" "), Some(name), "", p)? {
                self.apps.insert(pkg.to_ascii_lowercase(), n);
            }
            return Ok(());
        }
        // The icons it shows in its own list, too. Some belong to no app.
        let shown =
            [file("assets/drawable.xml", LIST), packed("drawable")].into_iter().flatten().find_map(|b| tree(&b));
        let mut more = vec![];
        if let Some(n) = &shown {
            n.each(&mut |k| more.extend(k.get("drawable").filter(|_| k.tag == "item").map(str::to_string)));
        }
        let known: HashMap<String, u32> = tables
            .iter()
            .flat_map(|t| t.names())
            .filter_map(|(k, v)| Some((k.strip_prefix("drawable/").or(k.strip_prefix("mipmap/"))?.to_string(), v)))
            .collect();
        let mut made: HashMap<String, Option<u32>> = HashMap::new();
        for (x, app) in
            f.items.iter().map(|x| (x.drawable.as_str(), Some(x))).chain(more.iter().map(|d| (d.as_str(), None)))
        {
            let n = match made.get(x) {
                Some(n) => *n,
                None => {
                    let is = names::of(x);
                    let n = match known.get(x).and_then(|&i| draw(i)).zip(is) {
                        Some((p, is)) => self.put(is.name, None, "", p)?,
                        None => None,
                    };
                    made.insert(x.to_string(), n);
                    n
                }
            };
            if let (Some(n), Some(app)) = (n, app) {
                self.apps.entry(app.app.clone()).or_insert(n);
                let t = &mut self.icons[n as usize].t;
                *t = t.take().or(app.name.clone());
            }
        }
        for (kind, name) in &f.dress {
            let Some(p) = known.get(name).and_then(|&i| draw(i)) else { continue };
            if let Some(n) = self.put(String::new(), None, "", p)? {
                self.behind(kind, n);
            }
        }
        self.dress.scale = f.scale();
        Ok(())
    }
    /// A picture that a pack puts behind or over the apps it does not know. It is no icon, so it loses its name.
    fn behind(&mut self, kind: &str, n: u32) {
        self.icons[n as usize].n.clear();
        match kind {
            "iconback" if self.dress.back.len() < 12 => self.dress.back.push(n),
            "iconupon" => self.dress.upon = self.dress.upon.or(Some(n)),
            _ => {}
        }
    }
}
/// How good a file is for showing an icon, or nothing when it is none.
fn rank(low: &str, source: bool) -> Option<i32> {
    let (dir, file) = low.rsplit_once('/').unwrap_or(("", low));
    let (stem, ext) = file.rsplit_once('.')?;
    let parts: Vec<&str> = dir.split('/').collect();
    let mut r = match ext {
        "svg" => 3000,
        // Among other things, a project has many XML files that are no drawings.
        "xml"
            if source
                && (parts.iter().any(|p| p.starts_with("drawable") || p.starts_with("mipmap") || *p == "android")
                    || parts.len() < 3) =>
        {
            2900
        }
        "png" | "webp" | "jpg" | "jpeg" => 1000,
        _ => return None,
    };
    // How large it was drawn. A drawing for a larger place has more in it, and a picture is sharper.
    let mut px = 0;
    for p in &parts {
        let n = p.split('@').next().unwrap_or(p);
        let n = n.split_once('x').filter(|(a, b)| a == b).map_or(n, |x| x.0).trim_end_matches("dp");
        px = n.parse::<i32>().ok().filter(|n| (8..=1024).contains(n)).unwrap_or(px);
        for (k, v) in
            [("xxxhdpi", 192), ("xxhdpi", 144), ("xhdpi", 96), ("nodpi", 160), ("hdpi", 72), ("mdpi", 48), ("ldpi", 36)]
        {
            if p.contains(k) {
                px = v;
                break;
            }
        }
    }
    r += if r > 2000 {
        px.min(200)
    } else if px == 0 {
        500
    } else {
        700 - ((px as f32 / 192.0).log2().abs() * if px < 192 { 100.0 } else { 40.0 }) as i32
    };
    for (i, k) in [
        "panel",
        "actions",
        "emblems",
        "status",
        "animations",
        "devices",
        "categories",
        "mimetypes",
        "preferences",
        "places",
        "apps",
    ]
    .iter()
    .enumerate()
    {
        if parts.contains(k) {
            r += i as i32 * 2;
        }
    }
    r -= parts.iter().filter(|p| p.ends_with("-dark") || p.ends_with("-light")).count() as i32 * 30;
    // Google draws each symbol in many weights. The plain one is made for 24.
    for w in names::words(stem) {
        let n = |k| w.strip_prefix(k).and_then(|x| x.parse::<i32>().ok());
        r -= n("wght").map_or(0, |v| (v - 400).abs())
            + n("gradn").or(n("grad")).map_or(0, |v| v.abs())
            + n("opsz").map_or(0, |v| (v - 24).abs());
        r -= w.strip_suffix("px").and_then(|x| x.parse::<i32>().ok()).map_or(0, |v| (v - 24).abs().min(40));
    }
    Some(r)
}
fn follow(a: &Archive, by: &HashMap<&str, usize>, mut i: usize) -> Option<usize> {
    for _ in 0..6 {
        let e = &a.entries[i];
        if !e.link {
            return Some(i);
        }
        let to = String::from_utf8(a.read(i, 500).ok()?).ok()?;
        let mut path: Vec<&str> = e.name.split('/').collect();
        path.pop();
        for p in to.split('/') {
            match p {
                ".." => drop(path.pop()),
                "." | "" => {}
                p => path.push(p),
            }
        }
        i = *by.get(path.join("/").as_str())?;
    }
    None
}
/// A line of an icon pack's list: this picture is for that app.
struct Item {
    app: String,
    drawable: String,
    name: Option<String>,
}
#[derive(Default)]
struct Filter {
    items: Vec<Item>,
    dress: Vec<(String, String)>,
    scale: Option<f32>,
}
impl Filter {
    fn scale(&self) -> Option<f32> {
        self.scale.filter(|s| (0.3..=1.5).contains(s))
    }
}
fn tree(b: &[u8]) -> Option<xml::Node> {
    if b.first() == Some(&3) {
        android::xml(b, 200_000)
    } else {
        xml::read(&xml::words(b), 200_000)
    }
}
fn filter(b: &[u8]) -> Option<Filter> {
    let mut f = Filter::default();
    tree(b)?.each(&mut |n| match n.tag.as_str() {
        "item" | "icon" => {
            let Some(d) = n.get("drawable") else { return };
            // "ComponentInfo{com.whatsapp/com.whatsapp.Main}", or only the name of the app.
            let c = n.get("component").or(n.get("package")).unwrap_or("");
            let app =
                c.trim_start_matches("ComponentInfo{").split(['/', '}']).next().unwrap_or("").to_ascii_lowercase();
            if app.contains('.') && app.len() < 200 {
                let name = n.get("name").map(str::trim).filter(|t| !t.is_empty()).map(|t| t.chars().take(60).collect());
                f.items.push(Item { app, drawable: d.trim_start_matches("@drawable/").into(), name });
            }
        }
        "iconback" | "iconupon" => f.dress.extend(n.attrs.iter().map(|a| (n.tag.clone(), a.1.clone()))),
        "scale" => f.scale = n.num("factor"),
        _ => {}
    });
    (!f.items.is_empty()).then_some(f)
}
/// "Whicons_v23.4.0_apkpure.com.apk" is called "Whicons".
fn title(file: &str) -> String {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let base =
        ["tar.gz", "tar", "tgz", "zip", "apk", "apks", "xapk", "apkm", "svg", "png", "webp", "jpg", "jpeg", "xml"]
            .iter()
            .find_map(|e| base.to_lowercase().strip_suffix(&format!(".{e}")).map(|s| s.len()))
            .and_then(|n| base.get(..n))
            .unwrap_or(base);
    let mut w: Vec<&str> = base
        .split(|c: char| c == '_' || c == '-' || c == ' ' || c == '(' || c == ')' || c == '+')
        .filter(|w| !w.is_empty())
        .collect();
    let junk = |w: &str| {
        let v = w.trim_start_matches(['v', 'V']);
        ["master", "main", "release", "signed", "universal", "svg", "png"].contains(&w.to_lowercase().as_str())
            || w.to_lowercase().ends_with(".com")
            || w.to_lowercase().ends_with(".net")
            || (!v.is_empty()
                && v.starts_with(|c: char| c.is_ascii_digit())
                && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
    };
    while w.len() > 1 && junk(w[w.len() - 1]) {
        w.pop();
    }
    let t = w.join(" ");
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c).take(40).collect()).unwrap_or_else(|| "Icons".into())
}
/// The name of a set: its own, or that of the file unless it is something like "svg-1.2.zip".
fn called(own: Option<&str>, hint: Option<&str>, file: &str) -> String {
    let t = title(file);
    let vague = t.to_lowercase().split(' ').all(|w| {
        [
            "svg", "svgs", "png", "icon", "icons", "set", "pack", "package", "download", "archive", "dist", "files",
            "folder", "new",
        ]
        .contains(&w)
            || w.chars().all(|c| c.is_ascii_digit() || c == '.')
    });
    own.or(hint.filter(|_| vague)).unwrap_or(&t).chars().take(40).collect()
}
/// What a file is not, in words that help.
fn refuse(head: &[u8]) -> &'static str {
    match head {
        [0xfd, b'7', b'z', ..]
        | [b'B', b'Z', b'h', ..]
        | [b'7', b'z', 0xbc, ..]
        | [b'R', b'a', b'r', b'!', ..]
        | [0x28, 0xb5, 0x2f, 0xfd, ..] => {
            "PraxelOS cannot open this kind of archive. Unpack it, then drop the folder here or make a .zip of it"
        }
        [0, 1, 0, 0, ..] | [b'O', b'T', b'T', b'O', ..] | [b'w', b'O', b'F', ..] | [b't', b'r', b'u', b'e', ..] => {
            "That is a font. Get the same icons as SVG files or as an Android pack"
        }
        _ => "That is no icon pack. Use an Android pack (.apk), a .zip with icons, or SVG, PNG and WebP files",
    }
}

fn save<T: Serialize>(dir: &Path, name: &str, v: &T) -> Done<()> {
    let t = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    let new = dir.join("new");
    std::fs::write(&new, t).and_then(|_| std::fs::rename(&new, dir.join(name))).map_err(disk)
}
fn load<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(dir.join(name)).ok()?).ok()
}
/// What a folder says about its set, without opening all of it.
pub fn about(dir: &Path) -> Option<About> {
    load(dir, "about.json")
}
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A set of icons the owner added.
pub struct Set {
    dir: PathBuf,
    about: About,
    list: List,
    index: Index,
}
impl Set {
    /// Reads `file`, which the owner called `name`, into the folder `dir`. When a set is there already, the icons join it.
    /// An archive may take `room` bytes while it is open. Returns what the set is now and the number of the first new icon.
    pub fn make(file: &Path, name: &str, dir: &Path, own: bool, room: u64) -> Done<(About, usize)> {
        std::fs::create_dir_all(dir).map_err(disk)?;
        let old = about(dir).zip(load::<List>(dir, "list.json"));
        let f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("all")).map_err(disk)?;
        let at = f.metadata().map_err(disk)?.len();
        let mut m = Maker {
            out: BufWriter::new(f),
            at,
            icons: vec![],
            maybe: vec![],
            apps: BTreeMap::new(),
            dress: Dress::default(),
            title: None,
            hint: None,
        };
        let (was, base) = match old {
            Some((a, l)) => {
                m.icons = l.icons;
                m.apps = l.apps;
                (Some(a), m.icons.len())
            }
            None => (None, 0),
        };
        let r = m.read(file, name, dir, room);
        let _ = std::fs::remove_file(dir.join("open"));
        r?;
        m.out.flush().map_err(disk)?;
        m.maybe.retain(|i| *i as usize >= base);
        if m.icons.len() == base {
            return say("There are no icons in that file that could be read");
        }
        // A word that a few names end with is no style of the set.
        let few = m.maybe.iter().fold(HashMap::new(), |mut c: HashMap<&str, usize>, &i| {
            *c.entry(&m.icons[i as usize].s).or_default() += 1;
            c
        });
        let few: HashSet<String> =
            few.into_iter().filter(|x| x.1 * 30 < m.icons.len()).map(|x| x.0.to_string()).collect();
        for &i in &m.maybe {
            if own || few.contains(&m.icons[i as usize].s) {
                m.icons[i as usize].s.clear();
            }
        }
        if !own {
            m.filled_ones();
        }
        m.keep_colours(base, own);
        let shown = || m.icons.iter().filter(|i| !i.n.is_empty());
        let mut styles: Vec<(String, usize)> = vec![];
        for i in shown() {
            match styles.iter_mut().find(|s| s.0 == i.s) {
                Some(s) => s.1 += 1,
                None => styles.push((i.s.clone(), 1)),
            }
        }
        // The largest first, and among equals the order of the table.
        styles.sort_by_key(|s| {
            (std::cmp::Reverse(s.1 * 20 / m.icons.len()), names::STYLES.iter().position(|k| k.0 == s.0))
        });
        let about = About {
            name: was.map(|a| a.name).unwrap_or_else(|| {
                if own {
                    "Your own icons".into()
                } else {
                    called(m.title.as_deref(), m.hint.as_deref(), name)
                }
            }),
            count: shown().count(),
            ink: shown().filter(|i| i.i).count(),
            styles,
            size: m.at,
            when: now(),
            own,
            dress: m.dress.clone(),
            show: vec![],
        };
        save(dir, "list.json", &List { icons: m.icons, apps: m.apps })?;
        let mut s = Set::with(dir, about).ok_or("The server could not store it")?;
        s.about.show = s.samples();
        save(dir, "about.json", &s.about)?;
        Ok((s.about, base))
    }
    pub fn open(dir: &Path) -> Option<Set> {
        Set::with(dir, about(dir)?)
    }
    /// Four icons most sets have, and otherwise the first ones.
    fn samples(&self) -> Vec<Value> {
        let style = self.about.styles.first().map_or("", |s| &s.0);
        let known = ["files", "settings", "terminal", "music", "store", "schedule", "domains", "ai"]
            .iter()
            .filter_map(|id| Some(Want { id: id.to_string(), ..Default::default() }.find(&self.index, style)?.0));
        let mut v: Vec<u32> = vec![];
        for n in known.chain((0..self.list.icons.len() as u32).filter(|n| !self.list.icons[*n as usize].n.is_empty())) {
            if v.len() < 4 && !v.contains(&n) {
                v.push(n);
            }
            if v.len() == 4 {
                break;
            }
        }
        v.into_iter().map(|n| json!([n, self.sign(n)])).collect()
    }
    fn with(dir: &Path, about: About) -> Option<Set> {
        let list: List = load(dir, "list.json")?;
        let index = Index::new(
            list.icons.iter().map(|i| (i.n.as_str(), i.t.as_deref(), i.s.as_str())),
            list.apps.iter().map(|(k, v)| (k.as_str(), *v)),
        );
        Some(Set { dir: dir.into(), about, list, index })
    }
    pub fn about(&self) -> &About {
        &self.about
    }
    /// A picture and its type.
    pub fn picture(&self, n: usize) -> Option<(&'static str, Vec<u8>)> {
        let i = self.list.icons.get(n)?;
        let mut f = File::open(self.dir.join("all")).ok()?;
        f.seek(SeekFrom::Start(i.a)).ok()?;
        let mut b = vec![0; i.l as usize];
        f.read_exact(&mut b).ok()?;
        Some((KINDS.get(i.k as usize)?, b))
    }
    /// The shapes of an icon with one colour, for printing it in any ink.
    fn sign(&self, n: u32) -> Option<Value> {
        let i = self.list.icons.get(n as usize).filter(|i| i.i)?;
        debug_assert!(i.k == 0);
        let (_, b) = self.picture(n as usize)?;
        Some(svg::sign(std::str::from_utf8(&b).ok()?).map_or(json!(1), |s| json!(s)))
    }
    /// The same for several icons, with 0 for a drawing in its own colours. Nothing is said about pictures made of dots.
    fn some(&self, all: impl Iterator<Item = u32>) -> Value {
        let drawing = |n: u32| self.list.icons.get(n as usize).filter(|i| i.k == 0).map(|_| json!(0));
        Value::Object(all.filter_map(|n| Some((n.to_string(), self.sign(n).or_else(|| drawing(n))?))).collect())
    }
    /// What this set has for everything in the list. `picks` are icons somebody chose by hand.
    pub fn dress(&self, style: &str, wants: &[Want], picks: &[u32]) -> Value {
        let (mut icons, mut need) = (serde_json::Map::new(), HashSet::new());
        for w in wants.iter().take(500) {
            let hit = w.find(&self.index, style);
            need.extend(hit.map(|x| x.0));
            icons.insert(w.id.clone(), hit.map_or(Value::Null, |(n, own)| json!([n, own as u8])));
        }
        need.extend(picks.iter().take(500));
        let most = |t: &'static [(&'static str, &'static str)], ink: bool, style: &str| {
            let v: Vec<_> = names::all_of(t, &self.index, style)
                .into_iter()
                .filter(|x| self.list.icons[x.1 as usize].i == ink)
                .collect();
            (v.len() as f32 >= t.len() as f32 * SHARE).then_some(v)
        };
        // Desktop themes have coloured icons for apps and plain ones for buttons.
        let signs = most(names::SIGNS, true, style).or_else(|| most(names::SIGNS, true, "symbolic"));
        need.extend(signs.iter().flatten().map(|x| x.1));
        let map = |v: Option<Vec<(&str, u32)>>| {
            v.map(|v| v.into_iter().map(|(k, n)| (k.to_string(), json!(n))).collect::<serde_json::Map<_, _>>())
        };
        json!({ "icons": icons, "signs": map(signs), "files": map(most(names::FILES, false, style)), "shapes": self.some(need.into_iter()), "dress": self.about.dress })
    }
    /// Icons whose name has every one of these words, the closest first.
    pub fn find(&self, text: &str, style: &str, from: usize, most: usize) -> Value {
        let q = names::words(text);
        let whole = q.join(" ");
        let mut v: Vec<(u8, usize, u32)> = vec![];
        for (n, i) in self.list.icons.iter().enumerate() {
            if i.n.is_empty() || (!style.is_empty() && i.s != style) {
                continue;
            }
            let t = i.t.as_deref().unwrap_or("").to_lowercase();
            if q.iter().all(|w| i.n.contains(w.as_str()) || t.contains(w.as_str())) {
                let near = if i.n == whole || t == whole {
                    0
                } else if i.n.starts_with(&whole) {
                    1
                } else if i.n.split(' ').any(|w| w == whole) {
                    2
                } else {
                    3
                };
                v.push((near, if q.is_empty() { 0 } else { i.n.len() }, n as u32));
            }
        }
        v.sort();
        let page: Vec<u32> = v.iter().skip(from).take(most.min(200)).map(|x| x.2).collect();
        let named: Vec<Value> = page
            .iter()
            .map(|&n| {
                let i = &self.list.icons[n as usize];
                json!([n, i.t.as_ref().unwrap_or(&i.n), i.s])
            })
            .collect();
        json!({ "total": v.len(), "icons": named, "shapes": self.some(page.into_iter()) })
    }
}
impl Maker {
    fn read(&mut self, file: &Path, name: &str, dir: &Path, room: u64) -> Done<()> {
        let head = |p: &Path| -> Done<Vec<u8>> {
            let mut b = vec![];
            File::open(p).and_then(|f| f.take(512).read_to_end(&mut b)).map_err(disk)?;
            Ok(b)
        };
        let (mut file, mut h) = (file.to_path_buf(), head(file)?);
        if h.starts_with(&[0x1f, 0x8b]) {
            let to = dir.join("open");
            let mut out = BufWriter::new(File::create(&to).map_err(disk)?);
            let mut unpack = flate2::read::MultiGzDecoder::new(File::open(&file).map_err(disk)?);
            let (mut n, mut b) = (0, vec![0; 64 << 10]);
            loop {
                let got = unpack.read(&mut b).map_err(|_| "That archive is damaged")?;
                if got == 0 {
                    break;
                }
                n += got as u64;
                // Icons take a tenth of their size when packed, zeros a thousandth.
                if n > room.min((64 << 20) + 100 * unpack.get_ref().stream_position().map_err(disk)?) {
                    return say("That archive is too large once it is open");
                }
                out.write_all(&b[..got]).map_err(disk)?;
            }
            out.flush().map_err(disk)?;
            (file, h) = (to.clone(), head(&to)?);
        }
        if h.starts_with(b"PK") || h.get(257..262) == Some(b"ustar") {
            let a = Archive::open(&file).map_err(|_| "That archive is damaged. Download it again")?;
            if a.entries.is_empty() {
                return say(if a.locked {
                    "That archive has a password. Unpack it first"
                } else {
                    "That archive is empty"
                });
            }
            if a.entries.iter().any(|e| e.name == "resources.arsc") {
                return self.app(&[a]);
            }
            self.loose(&a)?;
            // Some stores put an app into another archive, in several parts.
            if self.icons.len() < 20 && a.entries.iter().any(|e| e.name.ends_with(".apk")) {
                let mut all = vec![];
                for (i, _) in a.entries.iter().enumerate().filter(|(_, e)| e.name.ends_with(".apk")).take(12) {
                    let part = dir.join(format!("open{i}"));
                    let r = File::create(&part)
                        .and_then(|mut f| a.copy(i, &mut f, room.min(400 << 20)))
                        .and_then(|_| Archive::open(&part));
                    // The name goes, the file stays readable until it is closed. Windows keeps both.
                    let _ = std::fs::remove_file(&part);
                    all.extend(r);
                }
                self.icons.clear();
                return self.app(&all);
            }
            return Ok(());
        }
        let t = &h[..];
        let text = t.starts_with(&[0xff, 0xfe])
            || t.starts_with(&[0xfe, 0xff])
            || xml::words(t).trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}').starts_with('<');
        if !text
            && vector::picture(t).is_none()
            && !(t.starts_with(&[0xff, 0xd8, 0xff]) || t.starts_with(&[3, 0, 8, 0]))
        {
            return say(refuse(t));
        }
        let mut b = vec![];
        File::open(&file).and_then(|f| f.take(ONE * 4).read_to_end(&mut b)).map_err(disk)?;
        self.single(b, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use android::make;
    use archive::make_zip;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn dir() -> Dir {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "praxel-icons-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    /// A set made of one file.
    fn set(name: &str, b: &[u8]) -> Done<(Dir, Set)> {
        let d = dir();
        let f = d.0.join("up");
        std::fs::write(&f, b).unwrap();
        let to = d.0.join("set");
        Set::make(&f, name, &to, false, 9 << 20)?;
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 3, "nothing else stays behind");
        let s = Set::open(&to).unwrap();
        Ok((d, s))
    }
    fn why(name: &str, b: &[u8]) -> String {
        set(name, b).err().unwrap_or_default()
    }
    fn png(size: u32) -> Vec<u8> {
        [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &size.to_be_bytes(), &size.to_be_bytes(), &[8, 6, 0, 0, 0]].concat()
    }
    fn draw(d: &str) -> Vec<u8> {
        format!("<svg viewBox='0 0 24 24'><path d='{d}'/></svg>").into_bytes()
    }
    fn want(id: &str, name: &str, sign: &str, url: &str) -> Want {
        Want { id: id.into(), name: name.into(), sign: sign.into(), url: url.into() }
    }
    fn path_of(v: &Value, id: &str) -> String {
        v["shapes"][v["icons"][id][0].to_string()][0]["d"].as_str().unwrap_or("none").into()
    }

    #[test]
    fn filled_icons_beside_the_others_are_a_style() {
        let one = |n: u32| draw(&format!("M{n} 1h1z"));
        let (_d, s) = set(
            "svg-400-0.51.0.tgz",
            &make_zip(&[
                ("package/outlined/folder.svg", one(1)),
                ("package/outlined/folder-fill.svg", one(2)),
                ("package/rounded/folder.svg", one(3)),
                ("package/rounded/folder-fill.svg", one(4)),
                ("package/outlined/format-color-fill.svg", one(5)),
                ("package/outlined/format-color-fill-fill.svg", one(6)),
            ]),
        )
        .unwrap();
        assert_eq!(
            s.about().styles,
            [
                ("filled".to_string(), 2),
                ("outlined".to_string(), 2),
                ("round".to_string(), 1),
                ("round-filled".to_string(), 1)
            ]
        );
        for (style, d) in
            [("outlined", "M1 1h1z"), ("filled", "M2 1h1z"), ("round", "M3 1h1z"), ("round-filled", "M4 1h1z")]
        {
            assert_eq!(path_of(&s.dress(style, &[want("files", "Files", "folder", "")], &[]), "files"), d, "{style}");
        }
        // One name of many that ends so is just a name.
        let (_d, s) = set(
            "a.zip",
            &make_zip(&[
                ("round/play_circle.svg", one(1)),
                ("round/play_circle_filled.svg", one(2)),
                ("round/folder.svg", one(3)),
                ("round/cloud.svg", one(4)),
                ("round/home.svg", one(5)),
            ]),
        )
        .unwrap();
        assert_eq!(s.about().styles, [("round".to_string(), 5)]);
    }
    #[test]
    fn a_colour_for_each_icon_stays() {
        let pack = |l: &[(&str, &str)]| {
            let files: Vec<(&str, Vec<u8>)> = l
                .iter()
                .map(|x| {
                    (x.0, format!("<svg viewBox='0 0 24 24'><path d='M1 1h9z' fill='{}'/></svg>", x.1).into_bytes())
                })
                .collect();
            set("a.zip", &make_zip(&files)).unwrap()
        };
        let (_d, s) = pack(&[
            ("folder.svg", "#90a4ae"),
            ("pdf.svg", "#ef5350"),
            ("image.svg", "#26a69a"),
            ("video.svg", "#ff9800"),
            ("audio.svg", "#ef5350"),
            ("zip.svg", "#afb42b"),
            ("table.svg", "#8bc34a"),
            ("code.svg", "#42a5f5"),
            ("document.svg", "#42a5f5"),
            ("trash.svg", "#000"),
        ]);
        let v = s.dress("", &[want("files", "Files", "folder", "")], &[]);
        assert_eq!(s.about().ink, 1, "only the black one is a sign");
        assert!(
            v["files"]["folder"].is_u64()
                && v["files"]["pdf"].is_u64()
                && v["shapes"][v["icons"]["files"][0].to_string()] == json!(0),
            "{v}"
        );
        // One colour for all of them, or a few that stand out, is no palette.
        let names = ["a.svg", "b.svg", "c.svg", "d.svg", "e.svg", "f.svg", "g.svg", "h.svg", "i.svg", "j.svg"];
        assert_eq!(pack(&names.map(|n| (n, "#1e88e5"))).1.about().ink, 10);
        assert_eq!(
            pack(&names.map(|n| (
                n,
                match n {
                    "a.svg" => "red",
                    "b.svg" => "#0a0",
                    "c.svg" => "blue",
                    _ => "#222",
                }
            )))
            .1
            .about()
            .ink,
            10
        );
        // What the owner adds one by one is judged by itself.
        let d = dir();
        for (n, ink) in [("#e91e63", 0), ("#111", 1), ("#90a4ae", 2)] {
            let f = d.0.join("heart.svg");
            std::fs::write(&f, format!("<svg viewBox='0 0 9 9'><path d='M1 1h9z' fill='{n}'/></svg>")).unwrap();
            assert_eq!(Set::make(&f, "heart.svg", &d.0.join("own"), true, 9 << 20).unwrap().0.ink, ink, "{n}");
        }
    }
    #[test]
    fn a_folder_of_material_icons() {
        let z = make_zip(&[
            ("material/filled/folder.svg", draw("M1 1h1z")),
            ("material/outlined/folder.svg", draw("M2 2h1z")),
            ("material/filled/settings.svg", draw("M3 3h1z")),
            ("material/filled/format_bold.svg", draw("M4 4h1z")),
            ("material/outlined/sports_esports.svg", draw("M5 5h1z")),
            ("material/README.md", b"text".to_vec()),
            ("__MACOSX/material/filled/folder.svg", draw("M9 9h1z")),
            ("material/filled/broken.svg", b"<svg".to_vec()),
        ]);
        let (_d, s) = set("material-design-icons-4.0.0.zip", &z).unwrap();
        let a = s.about();
        assert_eq!((a.name.as_str(), a.count, a.ink), ("Material design icons", 5, 5));
        assert_eq!(a.styles, [("filled".to_string(), 3), ("outlined".to_string(), 2)]);
        assert_eq!(
            (a.show.len(), a.show[0][1][0]["d"].as_str(), about(&s.dir).unwrap().count),
            (4, Some("M1 1h1z"), 5)
        );
        let w = [
            want("files", "Files", "folder", ""),
            want("settings", "Settings", "settings", ""),
            want("app-minecraft", "Minecraft", "gamepad-2", ""),
            want("app-gitea", "Gitea", "git-branch", ""),
        ];
        let v = s.dress("outlined", &w, &[2]);
        assert_eq!(
            (path_of(&v, "files"), path_of(&v, "settings"), path_of(&v, "app-minecraft")),
            ("M2 2h1z".into(), "M3 3h1z".into(), "M5 5h1z".into()),
            "{v}"
        );
        assert!(v["icons"]["app-gitea"].is_null() && v["signs"].is_null() && v["shapes"]["2"].is_array());
        let v = s.dress("filled", &w, &[]);
        assert_eq!(path_of(&v, "files"), "M1 1h1z");
        let v = s.find("bold", "", 0, 10);
        assert_eq!((v["total"].as_u64(), v["icons"][0][1].as_str()), (Some(1), Some("format bold")));
        assert_eq!(s.find("", "filled", 1, 1)["icons"].as_array().unwrap().len(), 1);
        let (kind, b) = s.picture(0).unwrap();
        assert!(kind == "image/svg+xml" && b.starts_with(b"<svg") && s.picture(99).is_none());
    }
    #[test]
    fn enough_signs_are_used_and_a_few_are_not() {
        let all: Vec<(String, Vec<u8>)> = names::SIGNS
            .iter()
            .map(|x| (format!("svg/{}.svg", x.1.split(',').next().unwrap().replace(' ', "_")), draw("M1 1h1z")))
            .collect();
        let some = |n: usize| make_zip(&all.iter().take(n).map(|(k, v)| (k.as_str(), v.clone())).collect::<Vec<_>>());
        let (_d, s) = set("signs.zip", &some(200)).unwrap();
        let v = s.dress("", &[], &[]);
        assert!(v["signs"].as_object().unwrap().len() > 120 && v["files"].is_null(), "{}", v["signs"]);
        let (_d, s) = set("signs.zip", &some(30)).unwrap();
        assert!(s.dress("", &[], &[])["signs"].is_null());
    }

    const LIST: &str = r#"<?xml version="1.0"?><resources><iconback img1="back_a" img2="back_b"/><iconupon img1="shine"/><scale factor="0.7"/>
        <item component="ComponentInfo{com.termux/com.termux.app.TermuxActivity}" drawable="console_1" name="Termux"/>
        <item component="ComponentInfo{com.android.settings/com.android.settings.Settings}" drawable="cog_wheel" name="Settings"/>
        <item component="ComponentInfo{org.jellyfin.mobile/.Main}" drawable="jelly"/><item component=":BROWSER" drawable="web"/><item component="ComponentInfo{com.none/x}" drawable="not_there"/></resources>"#;
    fn pack(own: bool) -> Vec<u8> {
        let node = |t: &str| make::xml(&xml::read(t, 100).unwrap(), true);
        let mut t = vec![
            ("drawable", "console_1", 240, "res/a1.png"),
            ("drawable", "console_1", 640, "res/a2.png"),
            ("drawable", "cog_wheel", 0, "res/b.xml"),
            ("drawable", "jelly", 480, "res/c.webp"),
            ("drawable", "back_a", 480, "res/d.png"),
            ("drawable", "back_b", 480, "res/d.png"),
            ("drawable", "shine", 480, "res/d.png"),
            ("drawable", "extra_icon", 480, "res/e.png"),
            ("string", "app_name", 0, "Inky Pack"),
            ("color", "red", 0, "#ffaa0000"),
            ("drawable", "abc_ic_search", 480, "res/e.png"),
        ];
        let mut f = vec![
            ("AndroidManifest.xml", node("<manifest package='com.inky'><application label='@7f020000' icon='@7f010001'/></manifest>")),
            ("res/a1.png", png(72)), ("res/a2.png", png(192)), ("res/b.xml", node("<vector viewportWidth='24' viewportHeight='24'><path pathData='M7 7h1z' fillColor='@7f030000'/><path pathData='M8 8h1z' fillColor='#ff00ff00'/></vector>")),
            ("res/c.webp", b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\xbf\0\0\xbf\0\0".to_vec()), ("res/d.png", png(192)), ("res/e.png", png(192)),
            ("assets/drawable.xml", b"<resources><category title='x'/><item drawable='extra_icon'/><item drawable='console_1'/></resources>".to_vec()),
        ];
        if own {
            t.push(("xml", "appfilter", 0, "res/f.xml"));
            f.push(("res/f.xml", node(LIST)));
        } else {
            f.push(("assets/appfilter.xml", LIST.as_bytes().to_vec()));
        }
        // The kinds are numbered in the order they come: drawable, string, color, xml.
        f.push(("resources.arsc", make::table(&t)));
        make_zip(&f)
    }
    fn check(s: &Set) {
        let a = s.about();
        assert_eq!((a.name.as_str(), a.count, a.ink), ("Inky Pack", 4, 0));
        assert_eq!((a.dress.back.len(), a.dress.upon.is_some(), a.dress.scale), (2, true, Some(0.7)));
        let v = s.dress(
            "",
            &[
                want("terminal", "Terminal", "terminal", ""),
                want("settings", "Settings", "settings", ""),
                want("app-jellyfin", "Films", "clapperboard", ""),
                want("files", "Files", "folder", ""),
            ],
            &[],
        );
        let n = |id: &str| v["icons"][id][0].as_u64().map(|n| s.picture(n as usize).unwrap());
        assert_eq!(n("terminal").unwrap(), ("image/png", png(192)), "the sharpest");
        assert_eq!(n("app-jellyfin").unwrap().0, "image/webp");
        let cog = String::from_utf8(n("settings").unwrap().1).unwrap();
        assert!(cog.contains("fill=\"#aa0000\"") && cog.contains("M8 8h1z"), "{cog}");
        assert!(n("files").is_none());
        assert_eq!(s.find("termux", "", 0, 9)["icons"][0][1], "Termux");
        assert_eq!(
            (
                s.find("extra", "", 0, 9)["total"].as_u64(),
                s.find("search", "", 0, 9)["total"].as_u64(),
                s.find("back", "", 0, 9)["total"].as_u64()
            ),
            (Some(1), Some(0), Some(0))
        );
    }
    #[test]
    fn an_icon_pack_for_android() {
        check(&set("inky.apk", &pack(false)).unwrap().1);
        check(&set("inky.apk", &pack(true)).unwrap().1);
        check(
            &set(
                "Inky_1.2_apkpure.com.xapk",
                &make_zip(&[
                    ("manifest.json", b"{}".to_vec()),
                    ("icon.png", png(64)),
                    ("com.inky.apk", pack(false)),
                    ("config.xhdpi.apk", make_zip(&[("res/z.png", png(9))])),
                ]),
            )
            .unwrap()
            .1,
        );
    }
    /// Not a test. It makes tests/pack.apk, the pack that tests/e2e.mjs sends to a server, from a folder with PNG files
    /// and an appfilter.xml: PICTURES=folder PACK=file cargo test --manifest-path icons/Cargo.toml a_pack_to_send -- --ignored
    #[test]
    #[ignore]
    fn a_pack_to_send() {
        let (from, to) = (std::path::PathBuf::from(std::env::var("PICTURES").unwrap()), std::env::var("PACK").unwrap());
        let mut names: Vec<String> = std::fs::read_dir(&from)
            .unwrap()
            .filter_map(|e| Some(e.ok()?.file_name().to_str()?.strip_suffix(".png")?.to_string()))
            .collect();
        names.sort();
        let files: Vec<String> = (0..names.len()).map(|i| format!("res/{i}.png")).collect();
        let mut t: Vec<_> = names.iter().zip(&files).map(|(n, f)| ("drawable", n.as_str(), 480, f.as_str())).collect();
        t.extend([("string", "app_name", 0, "Round pack"), ("xml", "appfilter", 0, "res/list.xml")]);
        let node = |t: &str| make::xml(&xml::read(t, 1000).unwrap(), true);
        let mut z = vec![
            ("AndroidManifest.xml", node("<manifest package='com.example.round'><application label='@7f020000' icon='@7f010001'/></manifest>")),
            ("resources.arsc", make::table(&t)), ("res/list.xml", node(&std::fs::read_to_string(from.join("appfilter.xml")).unwrap())),
        ];
        z.extend(
            names.iter().zip(&files).map(|(n, f)| (f.as_str(), std::fs::read(from.join(format!("{n}.png"))).unwrap())),
        );
        std::fs::write(to, make_zip(&z)).unwrap();
    }
    #[test]
    fn any_other_app_gives_its_own_icon() {
        let node = |t: &str| make::xml(&xml::read(t, 100).unwrap(), false);
        let t = make::table(&[
            ("mipmap", "ic", 640, "res/i.png"),
            ("mipmap", "ic", 0, "res/i.xml"),
            ("drawable", "front", 0, "res/f.xml"),
        ]);
        let z = make_zip(&[("AndroidManifest.xml", node("<manifest package='org.jellyfin.mobile'><application label='Jellyfin' icon='@7f010000'/></manifest>")), ("resources.arsc", t),
            ("res/i.xml", node("<adaptive-icon><background><color color='#ff101010'/></background><foreground drawable='@7f020000'/></adaptive-icon>")), ("res/f.xml", node("<vector viewportWidth='108' viewportHeight='108'><path pathData='M5 5h9z' fillColor='#ffffffff'/></vector>"))]);
        let (_d, s) = set("base.apk", &z).unwrap();
        assert_eq!((s.about().name.as_str(), s.about().count), ("Jellyfin", 1));
        let v = s.dress("", &[want("app-jellyfin", "Films", "", "")], &[]);
        assert_eq!(v["icons"]["app-jellyfin"], json!([0, 1]));
        assert!(String::from_utf8(s.picture(0).unwrap().1).unwrap().contains("M5 5h9z"));
    }
    #[test]
    fn the_source_of_a_pack() {
        let vector = |d: &str| {
            format!("<vector xmlns:android='x' android:viewportWidth='24' android:viewportHeight='24'><path android:pathData='{d}' android:fillColor='@color/ink'/></vector>").into_bytes()
        };
        let z = make_zip(&[
            ("p/app/src/main/res/drawable/console_1.xml", vector("M1 1h1z")),
            ("p/app/src/main/res/drawable/folder.xml", vector("M2 2h1z")),
            ("p/app/src/main/res/drawable-nodpi/back_a.png", png(96)),
            ("p/app/src/main/res/drawable-nodpi/shine.png", png(97)),
            ("p/app/src/main/res/layout/main.xml", b"<LinearLayout/>".to_vec()),
            ("p/pom.xml", b"<project/>".to_vec()),
            ("p/app/src/main/assets/appfilter.xml", LIST.as_bytes().to_vec()),
        ]);
        let (_d, s) = set("pack-main.zip", &z).unwrap();
        assert_eq!((s.about().name.as_str(), s.about().count, s.about().ink), ("Pack", 2, 2));
        let d = &s.about().dress;
        assert_eq!((d.back.len(), d.upon.is_some(), d.scale), (1, true, Some(0.7)));
        assert_eq!(path_of(&s.dress("", &[want("terminal", "Terminal", "", "")], &[]), "terminal"), "M1 1h1z");
    }
    #[test]
    fn a_linux_theme_with_links() {
        let mut tar = vec![];
        let mut add = |name: &str, link: &str, b: &[u8]| {
            let mut h = vec![0u8; 512];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[124..135].copy_from_slice(format!("{:011o}", b.len()).as_bytes());
            h[156] = if link.is_empty() { b'0' } else { b'2' };
            h[157..157 + link.len()].copy_from_slice(link.as_bytes());
            h[257..262].copy_from_slice(b"ustar");
            h[148..156].fill(b' ');
            let sum: u32 = h.iter().map(|x| *x as u32).sum();
            h[148..154].copy_from_slice(format!("{sum:06o}").as_bytes());
            tar.extend(h);
            tar.extend(b);
            tar.resize(tar.len().div_ceil(512) * 512, 0);
        };
        add("Theme/index.theme", "", b"[Icon Theme]\nName[de]=Hafenlichter\nName=Harbour Lights\n");
        add("Theme/16x16/apps/folder.svg", "", &draw("M1 1h1z"));
        add("Theme/64x64/apps/folder.svg", "", &draw("M2 2h1z"));
        add("Theme/64x64/apps/org.gnome.Settings.svg", "../places/gear.svg", b"");
        add("Theme/64x64/places/gear.svg", "", &draw("M3 3h1z"));
        add("Theme/64x64/apps/loop.svg", "loop.svg", b"");
        add("Theme/64x64/apps/out.svg", "../../../../../etc/passwd", b"");
        tar.extend([0; 1024]);
        let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        z.write_all(&tar).unwrap();
        for b in [tar.clone(), z.finish().unwrap()] {
            let (_d, s) = set("Theme.tar.gz", &b).unwrap();
            let v =
                s.dress("", &[want("files", "Files", "folder", ""), want("settings", "Settings", "settings", "")], &[]);
            assert_eq!(
                (path_of(&v, "files"), path_of(&v, "settings"), s.about().count, s.about().name.as_str()),
                ("M2 2h1z".into(), "M3 3h1z".into(), 3, "Harbour Lights")
            );
        }
    }
    #[test]
    fn loose_icons_join_one_set() {
        let d = dir();
        let (f, to) = (d.0.join("up"), d.0.join("own"));
        for (i, (name, b)) in [
            ("Terminal.PNG", png(128)),
            ("my logo.svg", draw("M1 1h1z")),
            (
                "home.xml",
                b"<vector viewportWidth='9' viewportHeight='9'><path pathData='M2 2h1z' fillColor='#000'/></vector>"
                    .to_vec(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            std::fs::write(&f, b).unwrap();
            let (a, from) = Set::make(&f, name, &to, true, 9 << 20).unwrap();
            assert_eq!((a.name.as_str(), a.count, from, a.own), ("Your own icons", i + 1, i, true));
        }
        std::fs::write(&f, b"nothing").unwrap();
        assert!(Set::make(&f, "x.svg", &to, true, 9 << 20).is_err());
        let s = Set::open(&to).unwrap();
        assert_eq!((s.about().count, s.picture(0).unwrap(), s.picture(3)), (3, ("image/png", png(128)), None));
        assert_eq!(
            s.dress("", &[], &[0, 1, 2])["shapes"],
            json!({ "1": [{ "d": "M1 1h1z" }], "2": s.dress("", &[], &[2])["shapes"]["2"] })
        );
    }
    #[test]
    fn says_what_is_wrong() {
        for (name, b, part) in [
            ("a.ttf", b"\0\x01\0\0abcdef".to_vec(), "font"),
            ("a.7z", b"7z\xbc\xaf\x27\x1c".to_vec(), "Unpack it"),
            ("a.tar.xz", b"\xfd7zXZ\0".to_vec(), "Unpack it"),
            ("a.exe", b"MZ\x90".to_vec(), "no icon pack"),
            ("a.zip", make_zip(&[("readme.txt", b"hello".to_vec())]), "no icons in that file"),
            ("a.apk", make_zip(&[("resources.arsc", b"nonsense".to_vec())]), "damaged"),
            ("a.svg", b"<html></html>".to_vec(), "no icon in it"),
            ("a.zip", b"PK\x03\x04 cut".to_vec(), "damaged"),
            ("a.gz", b"\x1f\x8b nonsense".to_vec(), "damaged"),
            ("a.png", png(4000), "no icon in it"),
            ("a", vec![], "no icon pack"),
        ] {
            let w = why(name, &b);
            assert!(w.contains(part), "{name}: {w}");
        }
    }
    #[test]
    fn damaged_packs_end_quietly() {
        let p = pack(false);
        for n in (0..p.len()).step_by(37) {
            let _ = why("a.apk", &p[..n]);
            let mut c = p.clone();
            c[n] ^= 0x5a;
            let _ = why("a.apk", &c);
        }
    }
    #[test]
    fn titles() {
        for (a, b) in [
            ("Whicons_v23.4.0_apkpure.com.apk", "Whicons"),
            ("material-design-icons-svg-0.14.15.tgz", "Material design icons"),
            ("material-design-icons-master.zip", "Material design icons"),
            ("C:\\x\\my icons (1).tar.gz", "My icons"),
            ("1.2.zip", "1.2"),
            (".zip", "Icons"),
            ("arcticons", "Arcticons"),
        ] {
            assert_eq!(title(a), b);
        }
        let npm = make_zip(&[
            ("package/package.json", br#"{"name":"@material-design-icons/svg"}"#.to_vec()),
            ("package/filled/folder.svg", draw("M1 1h1z")),
            ("package/node_modules/x/package.json", br#"{"name":"x"}"#.to_vec()),
        ]);
        for (file, name) in [
            ("svg-0.14.15.tgz", "Material design icons"),
            ("Icons (1).zip", "Material design icons"),
            ("Nice_set-2.zip", "Nice set"),
        ] {
            assert_eq!(set(file, &npm).unwrap().1.about().name, name, "{file}");
        }
    }
}
