//! Android's compiled files: the table of resources in an app (resources.arsc) and packed XML.
use crate::archive::{u16at, u32at};
use crate::xml::{Node, DEEP};
use std::collections::HashMap;

/// A list of texts inside such a file. Nothing is copied before it is asked for.
#[derive(Default, Clone, Copy)]
struct Pool {
    at: usize,
    count: usize,
    start: usize,
    end: usize,
    narrow: bool,
}
impl Pool {
    fn new(b: &[u8], c: &Chunk) -> Option<Pool> {
        let start = c.at + u32at(b, c.at + 20)? as usize;
        Some(Pool {
            at: c.at + c.head,
            count: u32at(b, c.at + 8)? as usize,
            start,
            end: c.end,
            narrow: u32at(b, c.at + 16)? & 0x100 != 0,
        })
    }
    fn get(&self, b: &[u8], i: u32) -> Option<String> {
        if i as usize >= self.count {
            return None;
        }
        let b = b.get(..self.end)?;
        let mut p = self.start.checked_add(u32at(b, self.at + i as usize * 4)? as usize)?;
        if self.narrow {
            // Its length is there twice, in letters and in bytes, each in one byte or two.
            let mut len = 0;
            for _ in 0..2 {
                len = *b.get(p)? as usize;
                p += 1;
                if len & 0x80 != 0 {
                    len = (len & 0x7f) << 8 | *b.get(p)? as usize;
                    p += 1;
                }
            }
            Some(String::from_utf8_lossy(b.get(p..p + len)?).into_owned())
        } else {
            let mut len = u16at(b, p)? as usize;
            p += 2;
            if len & 0x8000 != 0 {
                len = (len & 0x7fff) << 16 | u16at(b, p)? as usize;
                p += 2;
            }
            let s: Vec<u16> = b
                .get(p..p.checked_add(len.checked_mul(2)?)?)?
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            Some(String::from_utf16_lossy(&s))
        }
    }
}
struct Chunk {
    kind: u16,
    head: usize,
    at: usize,
    end: usize,
}
fn chunk(b: &[u8], at: usize, end: usize) -> Option<Chunk> {
    let (kind, head, size) = (u16at(b, at)?, u16at(b, at + 2)? as usize, u32at(b, at + 4)? as usize);
    let stop = at.checked_add(size)?;
    (head >= 8 && size >= head && stop <= end).then_some(Chunk { kind, head, at, end: stop })
}
fn chunks(b: &[u8], from: usize, end: usize) -> Vec<Chunk> {
    let (mut at, mut v) = (from, vec![]);
    while let Some(c) = chunk(b, at, end.min(b.len())) {
        at = c.end;
        v.push(c);
    }
    v
}
/// A length keeps its unit and its point in the lowest bits.
fn length(v: u32) -> f32 {
    (v & 0xffff_ff00) as i32 as f32 / [256.0, 32_768.0, 8_388_608.0, 2_147_483_648.0][(v >> 4 & 3) as usize]
}
/// A value the way a person would have written it, so packed and plain files read the same. A reference is
/// "@" and its number.
fn show(kind: u8, v: u32, text: impl Fn(u32) -> Option<String>) -> String {
    match kind {
        1 | 7 => format!("@{v:08x}"),
        2 | 8 => format!("?{v:08x}"),
        3 => text(v).unwrap_or_default(),
        4 => f32::from_bits(v).to_string(),
        5 | 6 => length(v).to_string(),
        0x12 => (v != 0).to_string(),
        0x1c..=0x1f => format!("#{v:08x}"),
        _ => (v as i32).to_string(),
    }
}

/// Numbers Android has given these names for good. Some tools remove the names from an app to make it smaller.
const NAMES: &[(u32, &str)] = &[
    (0x0101_0001, "label"),
    (0x0101_0002, "icon"),
    (0x0101_0003, "name"),
    (0x0101_0119, "src"),
    (0x0101_0121, "tint"),
    (0x0101_0155, "height"),
    (0x0101_0159, "width"),
    (0x0101_0199, "drawable"),
    (0x0101_019a, "shape"),
    (0x0101_019d, "startColor"),
    (0x0101_019e, "endColor"),
    (0x0101_01a0, "angle"),
    (0x0101_01a1, "type"),
    (0x0101_01a2, "centerX"),
    (0x0101_01a3, "centerY"),
    (0x0101_01a4, "gradientRadius"),
    (0x0101_01a5, "color"),
    (0x0101_01a8, "radius"),
    (0x0101_01ad, "left"),
    (0x0101_01ae, "top"),
    (0x0101_01af, "right"),
    (0x0101_01b0, "bottom"),
    (0x0101_01b5, "pivotX"),
    (0x0101_01b6, "pivotY"),
    (0x0101_01b7, "insetLeft"),
    (0x0101_01b8, "insetRight"),
    (0x0101_01b9, "insetTop"),
    (0x0101_01ba, "insetBottom"),
    (0x0101_020b, "centerColor"),
    (0x0101_031f, "alpha"),
    (0x0101_0324, "scaleX"),
    (0x0101_0325, "scaleY"),
    (0x0101_0326, "rotation"),
    (0x0101_0402, "viewportWidth"),
    (0x0101_0403, "viewportHeight"),
    (0x0101_0404, "fillColor"),
    (0x0101_0405, "pathData"),
    (0x0101_0406, "strokeColor"),
    (0x0101_0407, "strokeWidth"),
    (0x0101_040b, "strokeLineCap"),
    (0x0101_040c, "strokeLineJoin"),
    (0x0101_040d, "strokeMiterLimit"),
    (0x0101_045a, "translateX"),
    (0x0101_045b, "translateY"),
    (0x0101_04cb, "strokeAlpha"),
    (0x0101_04cc, "fillAlpha"),
    (0x0101_0510, "startX"),
    (0x0101_0511, "startY"),
    (0x0101_0512, "endX"),
    (0x0101_0513, "endY"),
    (0x0101_0514, "offset"),
    (0x0101_051e, "fillType"),
];

/// Packed XML, unpacked.
pub fn xml(b: &[u8], most: usize) -> Option<Node> {
    let all = chunk(b, 0, b.len()).filter(|c| c.kind == 3)?;
    let (mut pool, mut ids) = (Pool::default(), 0..0);
    let mut open = vec![Node::default()];
    let mut n = 0;
    for c in chunks(b, all.at + all.head, all.end) {
        let x = c.at + c.head;
        match c.kind {
            1 => pool = Pool::new(b, &c)?,
            0x180 => ids = x..c.end,
            0x102 => {
                n += 1;
                if n > most || open.len() > DEEP {
                    return None;
                }
                let mut e = Node { tag: pool.get(b, u32at(b, x + 4)?)?, ..Default::default() };
                let (first, size, count) =
                    (x + u16at(b, x + 8)? as usize, u16at(b, x + 10)? as usize, u16at(b, x + 12)? as usize);
                for i in 0..count {
                    let a = first + i * size;
                    if size < 20 || a + 20 > c.end {
                        break;
                    }
                    let k = u32at(b, a + 4)?;
                    let known =
                        ids.start.checked_add(k as usize * 4).filter(|p| p + 4 <= ids.end).and_then(|p| u32at(b, p));
                    let name = known.and_then(|id| NAMES.iter().find(|x| x.0 == id)).map(|x| x.1.to_string());
                    if let Some(name) = name.or_else(|| pool.get(b, k)).filter(|x| !x.is_empty()) {
                        let v = show(*b.get(a + 15)?, u32at(b, a + 16)?, |i| pool.get(b, i));
                        e.attrs.push((name, v));
                    }
                }
                open.push(e);
            }
            0x103 if open.len() > 1 => {
                let e = open.pop()?;
                open.last_mut()?.kids.push(e);
            }
            _ => {}
        }
    }
    while open.len() > 1 {
        let e = open.pop()?;
        open.last_mut()?.kids.push(e);
    }
    open.pop()?.kids.into_iter().next()
}

#[derive(Clone, Copy, Debug)]
struct Value {
    /// Screens this is meant for. 0 and 65534 mean any, 65535 means it is not to be scaled.
    density: u16,
    night: bool,
    kind: u8,
    data: u32,
}
/// The table of resources: which file or colour belongs to a name or a number.
#[derive(Default)]
pub struct Table {
    data: Vec<u8>,
    texts: Pool,
    by_id: HashMap<u32, Vec<Value>>,
    names: HashMap<String, u32>,
}
/// The kinds an icon can need. The rest of the table is passed over.
const KINDS: [&str; 6] = ["drawable", "mipmap", "color", "xml", "string", "raw"];

impl Table {
    pub fn read(data: Vec<u8>) -> Option<Table> {
        let b = &data[..];
        let all = chunk(b, 0, b.len()).filter(|c| c.kind == 2)?;
        let mut t = Table::default();
        for c in chunks(b, all.at + all.head, all.end) {
            match c.kind {
                1 => t.texts = Pool::new(b, &c)?,
                0x200 => t.package(b, &c)?,
                _ => {}
            }
        }
        t.data = data;
        Some(t)
    }
    fn package(&mut self, b: &[u8], p: &Chunk) -> Option<()> {
        let id = u32at(b, p.at + 8)? << 24;
        let pool = |at: usize| Pool::new(b, &chunk(b, p.at + u32at(b, p.at + at)? as usize, p.end)?);
        let (types, keys) = (pool(268)?, pool(276)?);
        for c in chunks(b, p.at + p.head, p.end).iter().filter(|c| c.kind == 0x201) {
            let t = *b.get(c.at + 8)?;
            let Some(kind) = types.get(b, (t as u32).wrapping_sub(1)).filter(|k| KINDS.contains(&k.as_str())) else {
                continue;
            };
            let how = *b.get(c.at + 9)?;
            let (count, start) = (u32at(b, c.at + 12)? as usize, c.at + u32at(b, c.at + 16)? as usize);
            let set = c.at + 20;
            // Only the words of an app are kept in many languages. The first, plain one will do.
            if kind == "string" && u32at(b, set + 8)? != 0 {
                continue;
            }
            let (density, night) = (
                u16at(b, set + 14)?,
                u32at(b, set).is_some_and(|n| n > 29) && b.get(set + 29).is_some_and(|m| m & 0x30 == 0x20),
            );
            let list = c.at + c.head;
            for i in 0..count.min(0x10000) {
                let (i, at) = match how & 3 {
                    1 | 3 => (u16at(b, list + i * 4)? as usize, u16at(b, list + i * 4 + 2)? as usize * 4),
                    2 => match u16at(b, list + i * 2)? {
                        0xffff => continue,
                        o => (i, o as usize * 4),
                    },
                    _ => match u32at(b, list + i * 4)? {
                        0xffff_ffff => continue,
                        o => (i, o as usize),
                    },
                };
                let e = start + at;
                if e + 8 > c.end {
                    continue;
                }
                let flags = u16at(b, e + 2)?;
                let (key, kind_, data) = if flags & 8 != 0 {
                    (u16at(b, e)? as u32, (flags >> 8) as u8, u32at(b, e + 4)?)
                } else if flags & 1 != 0 {
                    continue; // a list of values, such as a style
                } else {
                    let v = e + u16at(b, e)? as usize;
                    let (Some(k), Some(d)) = (b.get(v + 3), u32at(b, v + 4)) else { continue };
                    (u32at(b, e + 4)?, *k, d)
                };
                let full = id | (t as u32) << 16 | i as u32;
                if let std::collections::hash_map::Entry::Vacant(x) = self.by_id.entry(full) {
                    x.insert(vec![]);
                    if let Some(k) = keys.get(b, key) {
                        self.names.insert(format!("{kind}/{k}"), full);
                    }
                }
                self.by_id.get_mut(&full)?.push(Value { density, night, kind: kind_, data });
            }
        }
        Some(())
    }
    /// The number behind "@7f080012", "@drawable/name" or "@com.app:drawable/name".
    pub fn id(&self, r: &str) -> Option<u32> {
        let r = r.strip_prefix('@')?.trim_start_matches('+');
        match self.names.get(r.rsplit(':').next()?) {
            Some(id) => Some(*id),
            None => u32::from_str_radix(r, 16).ok().filter(|_| r.len() == 8),
        }
    }
    pub fn names(&self) -> impl Iterator<Item = (&str, u32)> {
        self.names.iter().map(|(k, v)| (k.as_str(), *v))
    }
    fn values(&self, id: u32, deep: u8) -> Vec<Value> {
        let mut v = vec![];
        for x in self.by_id.get(&id).into_iter().flatten() {
            if x.kind == 1 && deep < 8 {
                v.extend(self.values(x.data, deep + 1));
            } else {
                v.push(*x);
            }
        }
        v
    }
    /// The files kept for a resource, best for an icon first: drawn ones, then the sharpest picture.
    pub fn files(&self, id: u32) -> Vec<String> {
        let mut v = self.values(id, 0);
        v.sort_by_key(|x| (x.night, std::cmp::Reverse(if x.density == 0xffff { 320 } else { x.density })));
        v.iter()
            .filter(|x| x.kind == 3)
            .filter_map(|x| self.texts.get(&self.data, x.data))
            .filter(|p| p.contains('.') || p.contains('/'))
            .collect()
    }
    pub fn color(&self, id: u32) -> Option<String> {
        let v = self.values(id, 0);
        let c = |night| v.iter().find(|x| x.night == night && (0x1c..=0x1f).contains(&x.kind));
        c(false).or(c(true)).map(|x| format!("#{:08x}", x.data))
    }
    pub fn text(&self, id: u32) -> Option<String> {
        self.values(id, 0).iter().find(|x| x.kind == 3).and_then(|x| self.texts.get(&self.data, x.data))
    }
}

/// Builds these files for the tests, as Android's own tools lay them out.
#[cfg(test)]
pub mod make {
    fn chunk(kind: u16, head: &[u8], body: &[u8]) -> Vec<u8> {
        let mut v = kind.to_le_bytes().to_vec();
        v.extend((head.len() as u16 + 8).to_le_bytes());
        v.extend((head.len() as u32 + body.len() as u32 + 8).to_le_bytes());
        [&v, head, body].concat()
    }
    fn n(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }
    pub fn pool(s: &[String], narrow: bool) -> Vec<u8> {
        let (mut at, mut text) = (vec![], vec![]);
        for x in s {
            at.push(text.len() as u32);
            if narrow {
                for l in [x.chars().count(), x.len()] {
                    if l > 127 {
                        text.push(0x80 | (l >> 8) as u8);
                    }
                    text.push(l as u8);
                }
                text.extend(x.as_bytes());
                text.push(0);
            } else {
                let u: Vec<u16> = x.encode_utf16().collect();
                text.extend((u.len() as u16).to_le_bytes());
                text.extend(u.iter().chain(&[0]).flat_map(|c| c.to_le_bytes()));
            }
        }
        text.resize(text.len().div_ceil(4) * 4, 0);
        chunk(
            1,
            &n(&[s.len() as u32, 0, if narrow { 0x100 } else { 0 }, 28 + 4 * s.len() as u32, 0]),
            &[n(&at), text].concat(),
        )
    }
    fn put(s: &mut Vec<String>, x: &str) -> u32 {
        match s.iter().position(|y| y == x) {
            Some(i) => i as u32,
            None => {
                s.push(x.into());
                s.len() as u32 - 1
            }
        }
    }
    /// "@7f020001" becomes a reference, "#ff112233" a colour, "24dp" a length and "2.5" a number.
    fn value(s: &mut Vec<String>, v: &str) -> (u8, u32) {
        if let Some(r) = v.strip_prefix('@').and_then(|r| u32::from_str_radix(r, 16).ok()) {
            (1, r)
        } else if let Some(c) = v.strip_prefix('#').and_then(|c| u32::from_str_radix(c, 16).ok()) {
            (0x1c, c)
        } else if let Some(d) = v.strip_suffix("dp").and_then(|d| d.parse::<u32>().ok()) {
            (5, d << 8 | 1)
        } else if let Ok(f) = v.parse::<f32>() {
            (4, f.to_bits())
        } else {
            (3, put(s, v))
        }
    }
    pub fn xml(root: &crate::xml::Node, narrow: bool) -> Vec<u8> {
        fn walk(e: &crate::xml::Node, s: &mut Vec<String>, out: &mut Vec<u8>) {
            let none = u32::MAX;
            let mut b = n(&[none, put(s, &e.tag)]);
            for x in [20u16, 20, e.attrs.len() as u16, 0, 0, 0] {
                b.extend(x.to_le_bytes());
            }
            for (k, v) in &e.attrs {
                let k = put(s, k);
                let (kind, data) = value(s, v);
                b.extend(n(&[none, k, none]));
                b.extend([8, 0, 0, kind]);
                b.extend(n(&[data]));
            }
            out.extend(chunk(0x102, &n(&[1, none]), &b));
            for k in &e.kids {
                walk(k, s, out);
            }
            let t = put(s, &e.tag);
            out.extend(chunk(0x103, &n(&[1, none]), &n(&[none, t])));
        }
        let (mut s, mut out) = (vec![], vec![]);
        walk(root, &mut s, &mut out);
        chunk(3, &[], &[pool(&s, narrow), out].concat())
    }
    /// One package with these resources: (kind, name, density, value).
    pub fn table(all: &[(&str, &str, u16, &str)]) -> Vec<u8> {
        let (mut texts, mut keys, mut types) = (vec![], vec![], vec![]);
        for (t, ..) in all {
            put(&mut types, t);
        }
        let mut body = vec![];
        for (ti, t) in types.clone().iter().enumerate() {
            let mut names: Vec<&str> = vec![];
            for x in all.iter().filter(|x| x.0 == t) {
                if !names.contains(&x.1) {
                    names.push(x.1);
                }
            }
            let mut sizes: Vec<u16> = all.iter().filter(|x| x.0 == t).map(|x| x.2).collect();
            sizes.sort();
            sizes.dedup();
            for d in sizes {
                let (mut at, mut list) = (vec![], vec![]);
                for k in &names {
                    let Some(x) = all.iter().find(|x| x.0 == t && x.1 == *k && x.2 == d) else {
                        at.push(u32::MAX);
                        continue;
                    };
                    at.push(list.len() as u32);
                    let (kind, data) = value(&mut texts, x.3);
                    list.extend([8, 0, 0, 0]);
                    list.extend(n(&[put(&mut keys, k)]));
                    list.extend([8, 0, 0, kind]);
                    list.extend(n(&[data]));
                }
                let mut set = n(&[64]);
                set.resize(64, 0);
                set[14..16].copy_from_slice(&d.to_le_bytes());
                let mut head = vec![ti as u8 + 1, 0, 0, 0];
                head.extend(n(&[at.len() as u32, 84 + 4 * at.len() as u32]));
                head.extend(set);
                body.extend(chunk(0x201, &head, &[n(&at), list].concat()));
            }
        }
        let (tp, kp) = (pool(&types, false), pool(&keys, true));
        let mut head = n(&[0x7f]);
        head.resize(260, 0);
        head.extend(n(&[288, 0, 288 + tp.len() as u32, 0, 0]));
        let p = chunk(0x200, &head, &[tp, kp, body].concat());
        chunk(2, &n(&[1]), &[pool(&texts, true), p].concat())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_xml_reads_like_the_plain_one() {
        let long = format!("M0 0{}z", " l1 1".repeat(60));
        let t = format!("<vector width='24dp' viewportWidth='24' tint='#ff112233'><path fillColor='@7f020001' pathData='{long}' alpha='0.5'/><group/></vector>");
        for narrow in [true, false] {
            let n = xml(&make::xml(&crate::xml::read(&t, 10).unwrap(), narrow), 10).unwrap();
            assert_eq!((n.tag.as_str(), n.kids.len()), ("vector", 2));
            assert_eq!(
                (n.num("width"), n.num("viewportWidth"), n.get("tint")),
                (Some(24.0), Some(24.0), Some("#ff112233"))
            );
            assert_eq!(
                (n.kids[0].get("fillColor"), n.kids[0].get("pathData"), n.kids[0].num("alpha")),
                (Some("@7f020001"), Some(long.as_str()), Some(0.5))
            );
        }
        assert_eq!(length(24 << 8 | 1), 24.0);
        assert_eq!(length(0x0c00_0011), 24.0 * 256.0, "the point sits elsewhere");
    }
    #[test]
    fn finds_files_colours_and_words_in_the_table() {
        let t = Table::read(make::table(&[
            ("drawable", "mail", 160, "res/a.png"),
            ("drawable", "mail", 640, "res/b.png"),
            ("drawable", "mail", 0xffff, "res/c.png"),
            ("drawable", "also_mail", 0, "@7f010000"),
            ("color", "ink", 0, "#ff102030"),
            ("string", "app_name", 0, "My pack"),
        ]))
        .unwrap();
        let id = t.id("@drawable/mail").unwrap();
        assert_eq!(id, 0x7f01_0000);
        assert_eq!(t.files(id), ["res/b.png", "res/c.png", "res/a.png"]);
        assert_eq!(t.files(t.id("@com.a.b:drawable/also_mail").unwrap()), t.files(id), "follows a reference");
        assert_eq!(t.color(t.id("@color/ink").unwrap()).unwrap(), "#ff102030");
        assert_eq!(t.text(t.id("@7f030000").unwrap()).unwrap(), "My pack");
        assert!(t.id("@drawable/none").is_none() && t.files(5).is_empty());
    }
    #[test]
    fn a_loop_of_references_ends() {
        let t =
            Table::read(make::table(&[("drawable", "a", 0, "@7f010001"), ("drawable", "b", 0, "@7f010000")])).unwrap();
        assert!(t.files(0x7f01_0000).is_empty());
    }
    #[test]
    fn damaged_files_never_break_it() {
        let x = make::xml(
            &crate::xml::read("<vector width='24dp'><path pathData='M0 0'/><a><b c='d'/></a></vector>", 10).unwrap(),
            true,
        );
        let t = make::table(&[
            ("drawable", "a", 0, "res/a.png"),
            ("drawable", "b", 320, "@7f010000"),
            ("string", "s", 0, "text"),
        ]);
        for (b, table) in [(&x, false), (&t, true)] {
            for n in 0..b.len() {
                for v in [0u8, 0xff, 0x7f] {
                    let mut c = b.clone();
                    c[n] = v;
                    for c in [c, b[..n].to_vec()] {
                        if table {
                            if let Some(t) = Table::read(c) {
                                for (_, id) in t.names().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>() {
                                    let _ = (t.files(id), t.color(id), t.text(id));
                                }
                            }
                        } else {
                            let _ = xml(&c, 100);
                        }
                    }
                }
            }
        }
    }
}
