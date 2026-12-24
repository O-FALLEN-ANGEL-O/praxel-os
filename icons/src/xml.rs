//! A small, forgiving XML reader for SVG files and Android's text files. It knows no outside entities, so a
//! file cannot make it fetch or repeat anything.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Node {
    /// Without the part before the colon: "android:pathData" is "pathData".
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
    pub text: String,
}
impl Node {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str())
    }
    pub fn num(&self, name: &str) -> Option<f32> {
        number(self.get(name)?)
    }
    /// Every element below this one, in reading order.
    pub fn each<'a>(&'a self, f: &mut dyn FnMut(&'a Node)) {
        for k in &self.kids {
            f(k);
            k.each(f);
        }
    }
}
pub const DEEP: usize = 60;

/// "24dp", "24px" and " 24.5 " are numbers here. A share of something, such as "50%", is not.
pub fn number(s: &str) -> Option<f32> {
    let s = s.trim();
    let n = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    n.parse::<f32>().ok().filter(|v| v.is_finite())
}
/// The words of a file in any of the usual encodings.
pub fn words(b: &[u8]) -> String {
    let wide = |f: fn([u8; 2]) -> u16| {
        String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>())
    };
    match b {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        _ => String::from_utf8_lossy(b).into_owned(),
    }
}
fn plain(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let (mut out, mut rest) = (String::with_capacity(s.len()), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e < 12) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let code = |t: &str, r| u32::from_str_radix(t, r).ok().and_then(char::from_u32).filter(|c| *c >= ' ');
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            n if n.starts_with("#x") => out.extend(code(&n[2..], 16)),
            n if n.starts_with('#') => out.extend(code(&n[1..], 10)),
            // One the file made up. It stands for nothing.
            _ => {}
        }
        rest = &rest[end + 1..];
    }
    out + rest
}
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The first element of the file, with at most `most` elements inside.
pub fn read(text: &str, most: usize) -> Option<Node> {
    let mut open: Vec<Node> = vec![Node::default()];
    let (mut rest, mut n) = (text, 0);
    fn shut(open: &mut Vec<Node>) {
        if let Some(e) = open.pop() {
            if let Some(p) = open.last_mut() {
                p.kids.push(e);
            }
        }
    }
    while let Some(i) = rest.find('<') {
        if open.len() > 1 {
            let t = rest[..i].trim();
            if !t.is_empty() {
                open.last_mut()?.text.push_str(&plain(t));
            }
        }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.split_once("-->").map_or("", |x| x.1);
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let (t, r) = r.split_once("]]>").unwrap_or((r, ""));
            open.last_mut()?.text.push_str(t);
            rest = r;
        } else if rest.starts_with("<!") {
            // A document type may have a list in square brackets.
            let end = rest.find('>').unwrap_or(rest.len());
            let end = match rest[..end].find('[') {
                Some(_) => rest.find("]").and_then(|b| rest[b..].find('>').map(|e| b + e)).unwrap_or(rest.len()),
                None => end,
            };
            rest = rest.get(end + 1..).unwrap_or("");
        } else if rest.starts_with("<?") {
            rest = rest.split_once("?>").map_or("", |x| x.1);
        } else if let Some(r) = rest.strip_prefix("</") {
            let (name, r) = r.split_once('>').unwrap_or((r, ""));
            let name = local(name.trim());
            // Closes the nearest one with this name. A stray end is passed over.
            if let Some(k) = open.iter().rposition(|e| e.tag == name).filter(|&k| k > 0) {
                while open.len() > k {
                    shut(&mut open);
                }
            }
            rest = r;
            if open.len() == 1 && !open[0].kids.is_empty() {
                break;
            }
        } else {
            let (e, empty, r) = start(&rest[1..])?;
            rest = r;
            n += 1;
            if n > most || open.len() > DEEP {
                return None;
            }
            open.push(e);
            if empty {
                shut(&mut open);
                if open.len() == 1 {
                    break;
                }
            }
        }
    }
    while open.len() > 1 {
        shut(&mut open);
    }
    open.pop()?.kids.into_iter().next()
}
/// One start tag: the element, whether it is already closed, and what follows it.
fn start(s: &str) -> Option<(Node, bool, &str)> {
    let end = s.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(s.len());
    let mut e = Node { tag: local(&s[..end]).to_string(), ..Default::default() };
    let mut r = s[end..].trim_start();
    loop {
        if let Some(x) = r.strip_prefix("/>") {
            return Some((e, true, x));
        }
        if let Some(x) = r.strip_prefix('>') {
            return Some((e, false, x));
        }
        if let Some(x) = r.strip_prefix('/') {
            r = x.trim_start();
            continue;
        }
        let eq = r.find(['=', '>'])?;
        if r.as_bytes()[eq] == b'>' {
            r = &r[eq..];
            continue;
        }
        let name = local(r[..eq].trim());
        let v = r[eq + 1..].trim_start();
        let quote = v.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let (v, x) = v[1..].split_once(quote)?;
        if e.attrs.len() < 200 && e.get(name).is_none() {
            e.attrs.push((name.to_string(), plain(v)));
        }
        r = x.trim_start();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_an_svg_from_a_drawing_program() {
        let t = "\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD\" \"x.dtd\" [ <!ENTITY ns \"http://a\"> <!ENTITY b '&ns;&ns;'> ]>\n<!-- a > b --><svg xmlns=\"&ns;\" viewBox='0 0 24 24'><style><![CDATA[.a{fill:#fff}]]></style><g><path d=\"M0 0h1\"/><path xlink:href='#q&amp;&#x41;&b;' d='M1 1'></path></g><title>A &lt;b&gt;</title></svg><svg/>";
        let n = read(&words(t.as_bytes()), 100).unwrap();
        assert_eq!((n.tag.as_str(), n.get("viewBox")), ("svg", Some("0 0 24 24")));
        assert_eq!(n.get("xmlns"), Some(""), "its own entities stand for nothing");
        assert_eq!(n.kids[0].text, ".a{fill:#fff}");
        assert_eq!(n.kids[1].kids[1].get("href"), Some("#q&A"));
        assert_eq!(n.kids[2].text, "A <b>");
        let mut all = 0;
        n.each(&mut |_| all += 1);
        assert_eq!(all, 5);
    }
    #[test]
    fn broken_files_end_quietly() {
        assert!(read("", 10).is_none() && read("<svg a=1>", 10).is_none() && read("no tags", 10).is_none());
        assert!(read(&"<g>".repeat(500), 1000).is_none(), "too deep");
        assert!(read(&format!("<g>{}</g>", "<a/>".repeat(50)), 40).is_none(), "too many");
        let n = read("<svg><g><path d='M0'/></svg> <b>", 10).unwrap();
        assert_eq!(n.kids[0].kids.len(), 1);
        for t in
            ["<", "<svg", "<svg ", "<svg a", "<svg a=", "<svg a='", "<!DOCTYPE [", "<!--", "<svg/", "</", "<svg></"]
        {
            let _ = read(t, 10);
        }
    }
    #[test]
    fn numbers() {
        assert_eq!(number("24dp"), Some(24.0));
        assert_eq!(number(" -1.5e1 "), Some(-15.0));
        assert_eq!(number("108.0dip"), Some(108.0));
        assert!(number("50%").is_none() && number("").is_none() && number("NaN").is_none() && number("inf").is_none());
    }
}
