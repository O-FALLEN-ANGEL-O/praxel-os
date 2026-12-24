//! File manager. Works as the account PraxelOS runs under, like an SSH login would.
use crate::{metrics::users, util::*, Shared};
use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    Json,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

const MAX_TEXT: u64 = 2 * 1024 * 1024;

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}
/// Absolute path with `.` and `..` resolved by name, so what is shown is what is used.
pub fn clean(p: &str) -> Res<PathBuf> {
    if p.contains('\0') {
        return Err(bad("Invalid path"));
    }
    let p = if p.is_empty() || p == "~" {
        home()
    } else if let Some(rest) = p.strip_prefix("~/") {
        home().join(rest)
    } else {
        p.into()
    };
    if !p.is_absolute() {
        return Err(bad("Use a full path that starts with /"));
    }
    let mut out = PathBuf::from("/");
    for c in p.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::ParentDir => {
                out.pop();
            }
            _ => {}
        }
    }
    Ok(out)
}
/// Folders the system cannot run without are never deleted or moved from here.
pub fn guard_system(p: &Path) -> Res<()> {
    let depth = p.components().count();
    let top = ["/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/proc", "/sbin", "/sys", "/usr"];
    if depth <= 2 || top.iter().any(|t| p.starts_with(t) && depth <= 3) || p == home() {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            format!("{} is a system folder. Use the Terminal if you really mean it", p.display()),
        ));
    }
    Ok(())
}
pub fn name_ok(n: &str) -> Res<()> {
    if n.is_empty() || n == "." || n == ".." || n.contains('/') || n.contains('\0') || n.len() > 255 {
        return Err(bad("That name cannot be used"));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct At {
    #[serde(default)]
    path: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    dl: Option<String>,
    #[serde(default)]
    replace: Option<String>,
}
#[derive(Serialize)]
struct Entry {
    name: String,
    path: String,
    dir: bool,
    link: bool,
    size: u64,
    mtime: i64,
    mode: String,
    owner: String,
}
fn entry(p: &Path, names: &std::collections::HashMap<u32, String>) -> Option<Entry> {
    let l = std::fs::symlink_metadata(p).ok()?;
    let m = std::fs::metadata(p).unwrap_or_else(|_| l.clone());
    Some(Entry {
        name: p.file_name()?.to_string_lossy().into(),
        path: p.to_string_lossy().into(),
        dir: m.is_dir(),
        link: l.file_type().is_symlink(),
        size: m.len(),
        mtime: m.mtime(),
        mode: format!("{:o}", m.permissions().mode() & 0o7777),
        owner: names.get(&m.uid()).cloned().unwrap_or_else(|| m.uid().to_string()),
    })
}
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| failed(e.to_string()))?
}
fn sort(v: &mut [Entry]) {
    v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
}

pub async fn list(Query(q): Query<At>) -> Res<Json<Value>> {
    let dir = clean(&q.path)?;
    blocking(move || {
        let names = users();
        let mut v: Vec<Entry> = std::fs::read_dir(&dir)?.flatten().filter_map(|e| entry(&e.path(), &names)).collect();
        sort(&mut v);
        Ok(Json(json!({ "path": dir, "home": home(), "entries": v })))
    })
    .await
}
pub async fn search(Query(q): Query<At>) -> Res<Json<Value>> {
    let root = clean(&q.path)?;
    let want = q.q.trim().to_lowercase();
    if want.len() < 2 {
        return Err(bad("Type at least two letters"));
    }
    blocking(move || {
        let names = users();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let (mut stack, mut hits, mut more) = (vec![root], vec![], false);
        'walk: while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if hits.len() >= 200 || std::time::Instant::now() > until {
                    more = true;
                    break 'walk;
                }
                let p = e.path();
                if e.file_name().to_string_lossy().to_lowercase().contains(&want) {
                    hits.extend(entry(&p, &names));
                }
                let real_dir = e.file_type().is_ok_and(|t| t.is_dir());
                if real_dir && !["/proc", "/sys", "/dev"].iter().any(|x| p.starts_with(x)) {
                    stack.push(p);
                }
            }
        }
        sort(&mut hits);
        Ok(Json(json!({ "entries": hits, "more": more })))
    })
    .await
}

/// Only types a browser displays without running code are ever shown inline.
fn mime(p: &Path) -> (&'static str, bool) {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" => ("image/png", true),
        "jpg" | "jpeg" => ("image/jpeg", true),
        "gif" => ("image/gif", true),
        "webp" => ("image/webp", true),
        "avif" => ("image/avif", true),
        "ico" => ("image/x-icon", true),
        "mp4" | "m4v" => ("video/mp4", true),
        "webm" => ("video/webm", true),
        "mp3" => ("audio/mpeg", true),
        "m4a" => ("audio/mp4", true),
        "ogg" | "opus" => ("audio/ogg", true),
        "wav" => ("audio/wav", true),
        "flac" => ("audio/flac", true),
        "pdf" => ("application/pdf", true),
        _ => ("application/octet-stream", false),
    }
}
/// `bytes=a-b`, `bytes=a-` or `bytes=-n`, as an inclusive range inside the file.
fn range(h: &str, len: u64) -> Option<(u64, u64)> {
    let (a, b) = h.strip_prefix("bytes=")?.split_once('-')?;
    let r = match (a.is_empty(), b.is_empty()) {
        (true, false) => (len.saturating_sub(b.parse().ok()?), len.checked_sub(1)?),
        (false, true) => (a.parse().ok()?, len.checked_sub(1)?),
        (false, false) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len.checked_sub(1)?)),
        _ => return None,
    };
    (r.0 <= r.1).then_some(r)
}
fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
pub fn served(p: &Path, dl: bool) -> (&'static str, &'static str, String) {
    let (kind, inline) = mime(p);
    let how = if inline && !dl { "inline" } else { "attachment" };
    (kind, how, percent(&p.file_name().unwrap_or_default().to_string_lossy()))
}
pub async fn raw(Query(q): Query<At>, h: HeaderMap) -> Res<Response> {
    send(&clean(&q.path)?, q.dl.is_some(), &h).await
}
pub async fn send(p: &Path, dl: bool, h: &HeaderMap) -> Res<Response> {
    let mut f = tokio::fs::File::open(p).await?;
    let meta = f.metadata().await?;
    if !meta.is_file() {
        return Err(bad("That is not a regular file"));
    }
    let len = meta.len();
    let (kind, how, name) = served(p, dl);
    let mut res = Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_DISPOSITION, format!("{how}; filename*=UTF-8''{name}"));
    let part = h.get(header::RANGE).and_then(|v| v.to_str().ok()).and_then(|v| range(v, len));
    // Files under /proc report no size: stream them without promising one.
    let body = match part {
        Some((a, b)) => {
            f.seek(std::io::SeekFrom::Start(a)).await?;
            res = res
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {a}-{b}/{len}"))
                .header(header::CONTENT_LENGTH, b - a + 1);
            Body::from_stream(tokio_util::io::ReaderStream::with_capacity(f.take(b - a + 1), 65536))
        }
        None => {
            if len > 0 {
                res = res.header(header::CONTENT_LENGTH, len);
            }
            Body::from_stream(tokio_util::io::ReaderStream::with_capacity(f, 65536))
        }
    };
    res.body(body).map_err(|e| failed(e.to_string()))
}

pub async fn text(Query(q): Query<At>) -> Res<Json<Value>> {
    let p = clean(&q.path)?;
    let f = tokio::fs::File::open(&p).await?;
    let m = f.metadata().await?;
    if !m.is_file() {
        return Err(bad("That is not a regular file"));
    }
    if m.len() > MAX_TEXT {
        return Err(bad("This file is over 2 MB. Download it instead"));
    }
    let mut b = vec![];
    f.take(MAX_TEXT).read_to_end(&mut b).await?;
    let text = String::from_utf8(b).map_err(|_| bad("This is not a text file"))?;
    Ok(Json(json!({ "path": p, "text": text, "stamp": stamp(&m) })))
}
fn stamp(m: &std::fs::Metadata) -> String {
    format!("{}.{}", m.mtime(), m.mtime_nsec())
}
#[derive(Deserialize)]
pub struct Save {
    path: String,
    text: String,
    #[serde(default)]
    stamp: Option<String>,
}
pub async fn save(State(app): State<Shared>, Json(b): Json<Save>) -> Res<Json<Value>> {
    let p = clean(&b.path)?;
    let old = tokio::fs::metadata(&p).await.ok();
    if let (Some(want), Some(m)) = (&b.stamp, &old) {
        if *want != stamp(m) {
            return Err(conflict("This file changed on the server since you opened it"));
        }
    }
    // Written in place: keeps the owner, permissions and links of the original.
    tokio::fs::write(&p, b.text).await?;
    let m = tokio::fs::metadata(&p).await?;
    app.audit("edit", &p.to_string_lossy());
    Ok(Json(json!({ "stamp": stamp(&m) })))
}
pub async fn upload(State(app): State<Shared>, Query(q): Query<At>, body: Body) -> Res<Json<Value>> {
    let mut s = body.into_data_stream();
    let r = receive(&q, &mut s).await;
    if r.is_err() {
        // Browsers only look at the answer once they have sent everything.
        while let Some(Ok(_)) = s.next().await {}
    }
    app.audit("upload", &r?.to_string_lossy());
    Ok(Json(json!({ "ok": true })))
}
/// Uploads that are under way.
static HALF: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// When PraxelOS stops, what is half here goes.
pub fn tidy() {
    HALF.lock().drain(..).for_each(|f| drop(std::fs::remove_file(f)));
}
async fn receive(q: &At, s: &mut axum::body::BodyDataStream) -> Res<PathBuf> {
    let p = clean(&q.path)?;
    let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else { return Err(bad("Invalid path")) };
    if q.replace.is_none() && tokio::fs::try_exists(&p).await? {
        return Err(conflict(format!("{} already exists", name.to_string_lossy())));
    }
    // The guard removes the partial file even if the browser disconnects mid-upload.
    struct Tidy(PathBuf);
    impl Drop for Tidy {
        fn drop(&mut self) {
            HALF.lock().retain(|f| *f != self.0);
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let tmp = Tidy(dir.join(format!(".praxel-upload-{}", random_hex(6))));
    HALF.lock().push(tmp.0.clone());
    let mut f = tokio::fs::File::create_new(&tmp.0).await?;
    while let Some(chunk) = s.next().await {
        f.write_all(&chunk.map_err(|_| bad("The upload was interrupted"))?).await?;
    }
    f.flush().await?;
    tokio::fs::rename(&tmp.0, &p).await?;
    Ok(p)
}

#[derive(Deserialize)]
pub struct Op {
    op: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    to: String,
    #[serde(default)]
    name: String,
}
fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// "photo.jpg" becomes "photo 2.jpg" and so on when the name is taken.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    (2..).map(|n| dir.join(format!("{stem} {n}{ext}"))).find(|p| p.symlink_metadata().is_err()).unwrap()
}
#[derive(Serialize, Deserialize)]
struct Trashed {
    path: PathBuf,
    when: u64,
}
pub async fn op(State(app): State<Shared>, Json(b): Json<Op>) -> Res<Json<Value>> {
    // These two name items in the Trash by id, not by path.
    let ids = matches!(b.op.as_str(), "restore" | "erase");
    let paths = if ids { vec![] } else { b.paths.iter().map(|p| clean(p)).collect::<Res<Vec<_>>>()? };
    let first = || paths.first().ok_or_else(|| bad("Nothing is selected"));
    let mut undo = vec![];
    match b.op.as_str() {
        "mkdir" | "touch" => {
            name_ok(&b.name)?;
            let p = clean(&b.to)?.join(&b.name);
            if b.op == "mkdir" {
                tokio::fs::create_dir(&p).await?;
            } else {
                tokio::fs::File::create_new(&p).await?;
            }
        }
        "rename" => {
            let from = first()?;
            name_ok(&b.name)?;
            guard_system(from)?;
            let to = from.with_file_name(&b.name);
            if to.symlink_metadata().is_ok() {
                return Err(conflict(format!("{} already exists", b.name)));
            }
            tokio::fs::rename(from, to).await?;
        }
        "copy" | "move" => {
            let dir = clean(&b.to)?;
            if !dir.is_dir() {
                return Err(bad("Choose a folder to put this in"));
            }
            for p in &paths {
                if dir.starts_with(p) {
                    return Err(bad("A folder cannot go inside itself"));
                }
                let name = p.file_name().ok_or_else(|| bad("Invalid path"))?.to_string_lossy();
                let to = free_name(&dir, &name);
                if b.op == "copy" {
                    run_ok(&argv("cp", &["-a", "--", &s(p), &s(&to)]), 600).await?;
                } else {
                    guard_system(p)?;
                    if p.parent() != Some(&dir) {
                        run_ok(&argv("mv", &["-n", "--", &s(p), &s(&to)]), 600).await?;
                    }
                }
            }
        }
        "trash" => {
            for p in &paths {
                guard_system(p)?;
                if app.dir.starts_with(p) || p.starts_with(app.dir.join("trash")) {
                    return Err(bad("PraxelOS keeps its own data there"));
                }
                p.symlink_metadata()?;
                let id = random_hex(6);
                let slot = app.dir.join("trash").join(&id);
                tokio::fs::create_dir_all(&slot).await?;
                write_json(&slot.join("info.json"), &Trashed { path: p.clone(), when: now() })?;
                if let Err(e) = run_ok(&argv("mv", &["--", &s(p), &s(&slot.join("item"))]), 600).await {
                    // A half-finished move across disks must not lose what already arrived.
                    if slot.join("item").symlink_metadata().is_err() {
                        let _ = tokio::fs::remove_dir_all(&slot).await;
                    }
                    return Err(e);
                }
                undo.push(id);
            }
        }
        "restore" => {
            for id in &b.paths {
                let slot = trash_slot(&app, id)?;
                let info: Trashed = read_json(&slot.join("info.json")).ok_or_else(|| not_found("Not in the Trash"))?;
                let dir = info.path.parent().unwrap_or(Path::new("/"));
                tokio::fs::create_dir_all(dir).await?;
                let name = info.path.file_name().unwrap_or_default().to_string_lossy();
                let to = free_name(dir, &name);
                run_ok(&argv("mv", &["-n", "--", &s(&slot.join("item")), &s(&to)]), 600).await?;
                tokio::fs::remove_dir_all(&slot).await?;
            }
        }
        "erase" => {
            for id in &b.paths {
                tokio::fs::remove_dir_all(trash_slot(&app, id)?).await?;
            }
        }
        "chmod" => {
            let mode = u32::from_str_radix(&b.name, 8)
                .ok()
                .filter(|m| *m <= 0o7777)
                .ok_or_else(|| bad("Use a number like 644 or 755"))?;
            for p in &paths {
                tokio::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).await?;
            }
        }
        "compress" => {
            name_ok(&b.name)?;
            let dir = first()?.parent().ok_or_else(|| bad("Invalid path"))?.to_path_buf();
            if paths.iter().any(|p| p.parent() != Some(&dir)) {
                return Err(bad("Compress items from one folder at a time"));
            }
            let out = free_name(&dir, &format!("{}.tar.gz", b.name.trim_end_matches(".tar.gz")));
            let mut c = pack(&["-czf", &s(&out), "-C", &s(&dir), "--"]);
            c.extend(paths.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
            if let Err(e) = run_ok(&c, 900).await {
                let _ = tokio::fs::remove_file(&out).await; // half an archive must not look like a whole one
                return Err(e);
            }
        }
        "extract" => {
            let p = first()?;
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            let stem = [".tar.gz", ".tgz", ".tar.xz", ".tar.bz2", ".tar.zst", ".tar", ".zip"]
                .iter()
                .find_map(|x| name.strip_suffix(x))
                .ok_or_else(|| bad("Only zip and tar archives can be extracted"))?;
            // Always into a new folder, so an archive never overwrites your files.
            let out = free_name(p.parent().unwrap_or(Path::new("/")), stem);
            tokio::fs::create_dir(&out).await?;
            let cmd = if name.ends_with(".zip") {
                argv("unzip", &["-q", &s(p), "-d", &s(&out)])
            } else {
                argv("tar", &["-xf", &s(p), "-C", &s(&out), "--no-same-owner"])
            };
            if let Err(e) = run_ok(&cmd, 900).await {
                let _ = tokio::fs::remove_dir(&out).await;
                return Err(e);
            }
        }
        _ => return Err(bad("Unknown action")),
    }
    let what = if b.paths.is_empty() { format!("{}/{}", b.to, b.name) } else { b.paths.join(", ") };
    app.audit(&b.op, &what.chars().take(400).collect::<String>());
    Ok(Json(json!({ "ok": true, "undo": undo })))
}
fn trash_slot(app: &Shared, id: &str) -> Res<PathBuf> {
    check_name(id, "")?;
    Ok(app.dir.join("trash").join(id))
}
pub async fn trash(State(app): State<Shared>) -> Json<Value> {
    let names = users();
    let mut v: Vec<Value> = std::fs::read_dir(app.dir.join("trash"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let i: Trashed = read_json(&e.path().join("info.json"))?;
            let item = entry(&e.path().join("item"), &names)?;
            Some(json!({ "id": e.file_name().to_string_lossy(), "path": i.path, "when": i.when,
                         "name": i.path.file_name().map(|n| n.to_string_lossy()),
                         "dir": item.dir, "size": item.size }))
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x["when"].as_u64()));
    Json(json!(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_resolve() {
        assert_eq!(clean("/a/../b/./c").unwrap(), PathBuf::from("/b/c"));
        assert_eq!(clean("/../../etc").unwrap(), PathBuf::from("/etc"));
        assert!(clean("etc/passwd").is_err());
        assert!(clean("/a\0b").is_err());
    }
    #[test]
    fn system_folders_are_protected() {
        for p in ["/", "/etc", "/usr/bin", "/home", "/var"] {
            assert!(guard_system(Path::new(p)).is_err(), "{p}");
        }
        assert!(guard_system(Path::new("/srv/site/old")).is_ok());
        assert!(guard_system(Path::new("/etc/nginx/sites/x")).is_ok());
    }
    #[test]
    fn ranges() {
        assert_eq!(range("bytes=0-99", 50), Some((0, 49)));
        assert_eq!(range("bytes=10-", 50), Some((10, 49)));
        assert_eq!(range("bytes=-5", 50), Some((45, 49)));
        assert_eq!(range("bytes=60-", 50), None);
        assert_eq!(range("bytes=0-", 0), None);
    }
    #[test]
    fn html_and_svg_never_render() {
        for n in ["x.html", "x.svg", "x.js", "x"] {
            assert!(!mime(Path::new(n)).1, "{n}");
        }
    }
    #[test]
    fn duplicates_get_a_number() {
        let d = std::env::temp_dir().join(random_hex(6));
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("a.txt"), "").unwrap();
        assert_eq!(free_name(&d, "a.txt"), d.join("a 2.txt"));
        assert_eq!(free_name(&d, "b.txt"), d.join("b.txt"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
