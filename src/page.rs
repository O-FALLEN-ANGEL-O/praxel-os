//! What the browser gets: the files of the desktop, a clear page for whatever goes wrong, and safe headers.
use crate::{plugins, util::*};
use axum::{
    body::{to_bytes, Body, Bytes, HttpBody},
    extract::Request,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use flate2::{write::GzEncoder, Compression};
use futures_util::FutureExt;
use include_dir::{include_dir, Dir, DirEntry};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Write,
    panic::AssertUnwindSafe,
    path::PathBuf,
    sync::{Arc, LazyLock},
};

pub static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/ui");
/// Names this version of the desktop. Its files are also served under /v/<build>/, which the browser
/// keeps for good, so opening the page again asks for one file instead of thirty.
pub static BUILD: LazyLock<String> = LazyLock::new(|| {
    fn add(d: &Dir, h: &mut Sha256) {
        for e in d.entries() {
            match e {
                DirEntry::Dir(d) => add(d, h),
                DirEntry::File(f) => {
                    h.update(f.path().to_string_lossy().as_bytes());
                    h.update(f.contents());
                }
            }
        }
    }
    let mut h = Sha256::new();
    h.update(env!("CARGO_PKG_VERSION"));
    add(&UI, &mut h);
    hex(&h.finalize())[..12].to_string()
});
struct File {
    kind: &'static str,
    tag: String,
    data: Bytes,
    small: Option<Bytes>,
}
static FILES: LazyLock<Mutex<HashMap<String, Arc<File>>>> = LazyLock::new(Mutex::default);

/// The type of a file, and whether it is text that gets smaller when packed.
fn kind(path: &str) -> (&'static str, bool) {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => ("text/html; charset=utf-8", true),
        "js" => ("text/javascript; charset=utf-8", true),
        "css" => ("text/css; charset=utf-8", true),
        "svg" => ("image/svg+xml", true),
        "json" => ("application/json", true),
        "webmanifest" => ("application/manifest+json", true),
        "woff2" => ("font/woff2", false),
        "png" => ("image/png", false),
        "webp" => ("image/webp", false),
        "jpg" => ("image/jpeg", false),
        _ => ("text/plain; charset=utf-8", true),
    }
}
fn gzip(b: &[u8], how: Compression) -> Bytes {
    let mut z = GzEncoder::new(Vec::with_capacity(b.len() / 3), how);
    // Writing to memory cannot fail.
    let _ = z.write_all(b);
    z.finish().unwrap_or_default().into()
}
fn pack(path: &str, data: Bytes) -> Arc<File> {
    let (kind, text) = kind(path);
    let small = (text && data.len() > 600).then(|| gzip(&data, Compression::best()));
    // Weak, because the packed and the plain file share it.
    let tag = format!("W/\"{}\"", &hex(&Sha256::digest(&data))[..16]);
    Arc::new(File { kind, tag, data, small })
}
/// Set PRAXEL_UI_DIR while developing to edit the interface without rebuilding.
fn dev() -> Option<PathBuf> {
    std::env::var_os("PRAXEL_UI_DIR").map(PathBuf::from)
}
fn file(path: &str) -> Option<Arc<File>> {
    // A template, not a page.
    if path == "notice.html" || path.split('/').any(|x| x.starts_with('.')) {
        return None;
    }
    if let Some(d) = dev() {
        return Some(pack(path, std::fs::read(d.join(path)).ok()?.into()));
    }
    if let Some(f) = FILES.lock().get(path) {
        return Some(f.clone());
    }
    let text = |p: &str| UI.get_file(p).and_then(|f| f.contents_utf8());
    let data = match path {
        "index.html" => first_page(text(path)?).into(),
        STYLE => sheets(text("index.html")?).filter_map(text).collect::<Vec<_>>().join("\n").into(),
        _ => Bytes::from_static(UI.get_file(path)?.contents()),
    };
    let f = pack(path, data);
    FILES.lock().insert(path.into(), f.clone());
    Some(f)
}
/// All style sheets of the page as one file, in the order in which the page names them. Each file is a trip to the
/// server, and nothing shows before the last sheet is there.
const STYLE: &str = "css/all.css";
const SHEET: &str = "<link rel=\"stylesheet\" href=\"/";
fn sheets(html: &str) -> impl Iterator<Item = &str> {
    html.split(SHEET).skip(1).filter_map(|x| x.split('"').next())
}
/// This script and all it needs. What it loads later, with import(), is not among them.
fn scripts(p: &str, all: &mut Vec<String>) {
    if all.iter().any(|x| x == p) {
        return;
    }
    all.push(p.into());
    let t = UI.get_file(p).and_then(|f| f.contents_utf8()).unwrap_or("");
    for n in t.split(" from '").skip(1).chain(t.split("import '").skip(1)).filter_map(|x| x.split('\'').next()) {
        if n.starts_with('.') && n.ends_with(".js") {
            let mut to: Vec<&str> = p.split('/').collect();
            to.pop();
            for x in n.split('/') {
                match x {
                    "." => {}
                    ".." => drop(to.pop()),
                    x => to.push(x),
                }
            }
            scripts(&to.join("/"), all);
        }
    }
}
/// The page itself: its files carry the build in their address, and the browser hears of every script
/// at once. It would otherwise find them one inside the other, which costs two more trips to the server.
/// Those of the sign-in page come first, those of the desktop after them.
fn first_page(html: &str) -> String {
    let v = format!("=\"/v/{}/", *BUILD);
    let mut t = String::with_capacity(4 * html.len());
    for l in html.lines() {
        if !l.starts_with(SHEET) {
            t += l;
            t.push('\n');
        } else if !t.contains(SHEET) {
            t += &format!("{SHEET}{STYLE}\">\n");
        }
    }
    for d in ["js", "css", "fonts"] {
        t = t.replace(&format!("=\"/{d}/"), &format!("{v}{d}/"));
    }
    let (mut more, mut door) = (String::new(), vec![]);
    scripts("js/main.js", &mut door);
    for f in ["js", "js/apps", "js/art"].iter().filter_map(|d| UI.get_dir(d)).flat_map(|d| d.files()) {
        let p = f.path().to_string_lossy().replace('\\', "/");
        // The marks of the store's apps come later, when one is drawn.
        if !t.contains(&p) && !p.ends_with("/brands.js") {
            let later = if door.contains(&p) { "" } else { " fetchpriority=\"low\"" };
            more += &format!("<link rel=\"modulepreload\" href{v}{p}\"{later}>\n");
        }
    }
    t.replace("</head>", &format!("{more}</head>"))
}
fn takes_gzip(h: &HeaderMap) -> bool {
    h.get(header::ACCEPT_ENCODING).and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("gzip"))
}
pub async fn ui(req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        return not_found("There is no such call").into_response();
    }
    let (path, fixed) = match path.strip_prefix("v/").and_then(|p| p.split_once('/')) {
        Some((v, p)) => (p, v == *BUILD),
        None => (path, false),
    };
    if path == "offline.html" {
        return away().into_response();
    }
    let name = match path {
        "" => "index.html",
        // Browsers ask for it on their own.
        "favicon.ico" => "icon-512.png",
        p => p,
    };
    let Some(f) = file(name) else {
        return (
            StatusCode::NOT_FOUND,
            notice("lost", LOST, "The link may be old, or a letter in it is missing.", HOME, ""),
        )
            .into_response();
    };
    let keep = if fixed { "public, max-age=31536000, immutable" } else { "no-cache" };
    let head = [
        (header::CONTENT_TYPE, f.kind),
        (header::ETAG, &f.tag),
        (header::CACHE_CONTROL, keep),
        (header::VARY, "accept-encoding"),
    ];
    let known = req.headers().get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok());
    if known.is_some_and(|v| v.split(',').any(|t| t.trim() == f.tag)) {
        return (StatusCode::NOT_MODIFIED, head).into_response();
    }
    match &f.small {
        Some(b) if takes_gzip(req.headers()) => (head, [(header::CONTENT_ENCODING, "gzip")], b.clone()).into_response(),
        _ => (head, f.data.clone()).into_response(),
    }
}

// ---- Pages for what goes wrong ----
const LOST: &str = "There is nothing at this address";
const HOME: &str = "<a href=\"/\">Go to the desktop</a>";
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Fills in ui/notice.html. `link` and `again` are markup of our own; the words are escaped.
fn notice(kind: &str, title: &str, text: &str, link: &str, again: &str) -> Response {
    let t = match dev() {
        Some(d) => std::fs::read_to_string(d.join("notice.html")).unwrap_or_default(),
        None => UI.get_file("notice.html").and_then(|f| f.contents_utf8()).unwrap_or("{{title}}. {{text}}").into(),
    };
    // The words go in last, so nothing inside them is ever filled in.
    let t = t.replace("{{kind}}", kind).replace("{{link}}", link).replace("{{again}}", again);
    let t = t.replace("{{title}}", &escape(title)).replace("{{text}}", &escape(text));
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], t).into_response()
}
/// Kept by the service worker for when the server cannot be reached.
fn away() -> Response {
    notice("offline", "Your server is not answering",
        "Either this device is offline or the server is. Nothing you did is lost. This page tries again every 20 seconds.",
        "<a href=\"/\">Try now</a>", "<meta http-equiv=\"refresh\" content=\"20;url=/\">")
}
fn wrong(code: StatusCode, text: &str, addon: bool) -> Response {
    let r = match code {
        _ if addon && code == StatusCode::FORBIDDEN => {
            notice("broken", "This add-on's pass ran out", "Close its window and open it again.", "", "")
        }
        StatusCode::UNAUTHORIZED => notice(
            "lost",
            "Sign in to open this",
            "It belongs to your server, so only you may see it.",
            "<a href=\"/\">Sign in</a>",
            "",
        ),
        StatusCode::NOT_FOUND => notice("lost", LOST, text, if addon { "" } else { HOME }, ""),
        _ => notice("broken", "That did not work", text, if addon { "" } else { HOME }, ""),
    };
    (code, r).into_response()
}
/// Words for answers that come from the framework and not from us.
fn plain(code: StatusCode) -> String {
    match code.as_u16() {
        400 | 415 | 422 => "Part of that request is missing or wrong".into(),
        404 => "There is no such call".into(),
        405 => "That cannot be done here".into(),
        408 => "That took too long".into(),
        413 => "That is too large".into(),
        n => format!("The server answered with error {n}"),
    }
}
fn is(h: &HeaderMap, kind: &str) -> bool {
    h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with(kind))
}
/// Every answer passes here last: mistakes get plain words, long lists travel packed,
/// and one request that goes wrong never takes the server down.
pub async fn finish(req: Request, next: Next) -> Response {
    let (path, h) = (req.uri().path(), req.headers());
    let (api, addon, zip) = (path.starts_with("/api/"), path.starts_with("/p/"), takes_gzip(h));
    let https = h.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let icon = path.starts_with("/api/icons/");
    let whole = h.get("sec-fetch-dest").is_some_and(|v| v == "document" || v == "iframe");
    let r = AssertUnwindSafe(next.run(req)).catch_unwind().await;
    let mut r = r.unwrap_or_else(|_| {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, "PraxelOS made a mistake. The server's log says more".into())
            .into_response()
    });
    let code = r.status();
    if (code.is_client_error() || code.is_server_error()) && !is(r.headers(), "text/html") && (api || addon) {
        let ours = is(r.headers(), "application/json");
        if whole || !ours {
            let (head, body) = r.into_parts();
            let said = match to_bytes(body, 65536).await {
                Ok(b) if ours => {
                    serde_json::from_slice::<Value>(&b).ok().and_then(|v| Some(v["error"].as_str()?.to_string()))
                }
                _ => None,
            };
            let said = said.unwrap_or_else(|| plain(code));
            r = if whole { wrong(code, &said, addon) } else { (code, Json(json!({ "error": said }))).into_response() };
            for (k, v) in head.headers.iter().filter(|x| x.0 == header::ALLOW || x.0 == header::RETRY_AFTER) {
                r.headers_mut().insert(k, v.clone());
            }
            r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        }
    }
    let svg = is(r.headers(), "image/svg+xml");
    let long = (is(r.headers(), "application/json") || (icon && svg))
        && r.body().size_hint().exact().is_some_and(|n| n > 1400);
    if zip && long && !r.headers().contains_key(header::CONTENT_ENCODING) {
        let (mut head, body) = r.into_parts();
        let b = to_bytes(body, usize::MAX).await.unwrap_or_default();
        head.headers.remove(header::CONTENT_LENGTH);
        head.headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        head.headers.insert(header::VARY, HeaderValue::from_static("accept-encoding"));
        r = Response::from_parts(head, Body::from(tokio::task::block_in_place(|| gzip(&b, Compression::fast()))));
    }
    let h = r.headers_mut();
    for (k, v) in SAFE {
        h.insert(k, HeaderValue::from_static(v));
    }
    if https {
        h.insert("strict-transport-security", HeaderValue::from_static("max-age=31536000"));
    }
    if addon {
        plugins::frame_headers(h);
    } else if api && svg {
        // Someone who opens a drawing at its own address gets a drawing, whatever is in the file.
        h.insert(
            "content-security-policy",
            HeaderValue::from_static(
                "default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'none'; sandbox",
            ),
        );
    }
    r
}
const SAFE: [(&str, &str); 8] = [
    (
        "content-security-policy",
        "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
        media-src 'self' blob:; connect-src 'self'; frame-src http: https:; object-src 'none'; \
        base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    ),
    ("x-content-type-options", "nosniff"),
    ("x-frame-options", "DENY"),
    ("referrer-policy", "no-referrer"),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
    ("permissions-policy", "camera=(), microphone=(), geolocation=()"),
    ("x-robots-tag", "noindex, nofollow"),
];

#[cfg(test)]
mod tests {
    use super::*;
    async fn text(r: Response) -> String {
        String::from_utf8(to_bytes(r.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap()
    }
    #[tokio::test]
    async fn words_on_a_page_are_only_words() {
        let t = text(wrong(StatusCode::BAD_REQUEST, "<img src=x onerror=alert(1)> {{link}} \"&", false)).await;
        assert!(t.contains("&lt;img src=x onerror=alert(1)&gt; {{link}} &quot;&amp;"));
        assert!(!t.contains("<img") && t.contains("class=\"broken\""));
        assert!(!text(away()).await.contains("{{"));
    }
    #[test]
    fn the_start_page_points_at_this_build() {
        let f = file("index.html").unwrap();
        let t = String::from_utf8(f.data.to_vec()).unwrap();
        assert!(t.contains(&format!("/v/{}/js/main.js", *BUILD)) && !t.contains("=\"/js/") && !t.contains("=\"/css/"));
        for x in t.split("=\"/v/").skip(1) {
            let p = x.split_once('/').unwrap().1.split('"').next().unwrap();
            assert!(file(p).is_some(), "{p} is missing");
        }
        // One style sheet, and every one of ours is in it.
        assert_eq!(t.matches(SHEET).count(), 1);
        let all = String::from_utf8(file(STYLE).unwrap().data.to_vec()).unwrap();
        for f in UI.get_dir("css").unwrap().files() {
            assert!(all.contains(f.contents_utf8().unwrap()), "{:?} is not in the page", f.path());
        }
        // Every script of the start is named, and only once.
        for f in ["js", "js/apps", "js/art"].iter().flat_map(|d| UI.get_dir(d).unwrap().files()) {
            let p = f.path().to_string_lossy().replace('\\', "/");
            assert_eq!(t.matches(&format!("/{p}\"")).count(), !p.ends_with("/brands.js") as usize, "{p}");
        }
        // The sign-in page does not wait for the desktop.
        let first = |p: &str| !t.lines().find(|l| l.contains(p)).unwrap().contains("fetchpriority");
        assert!(
            first("/js/core.js") && first("/js/art/things.js") && !first("/js/shell.js") && !first("/js/apps/files.js")
        );
    }
    #[test]
    fn nothing_else_is_served() {
        for no in ["notice.html", "../Cargo.toml", "js/../../src/main.rs", ".env", "js", ""] {
            assert!(file(no).is_none(), "{no}");
        }
    }
    #[test]
    fn packed_files_open_again() {
        use std::io::Read;
        let f = file("js/core.js").unwrap();
        let mut s = vec![];
        flate2::read::GzDecoder::new(&f.small.as_ref().unwrap()[..]).read_to_end(&mut s).unwrap();
        assert_eq!(s, f.data);
        assert!(file("icon-512.png").unwrap().small.is_none());
    }
}
