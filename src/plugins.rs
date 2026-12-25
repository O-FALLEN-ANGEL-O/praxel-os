//! Add-ons: small web apps, each in its own sandboxed frame, with an optional WASM part.
//! A plugin never sees your session. It gets a random address that is good for one
//! plugin, one day, and only the abilities listed in its plugin.json.
use crate::{auth::SessionId, files, notify, people::Me, util::*, Shared};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::{Path as FsPath, PathBuf},
    sync::LazyLock,
};

static BUILT_IN: Dir = include_dir!("$CARGO_MANIFEST_DIR/plugins");
const LIFE: u64 = 86400;
/// sdk.css: the typefaces of the desktop and of its other looks, then the kit's own rules. A typeface loads only when it is used.
static LOOK: LazyLock<String> = LazyLock::new(|| {
    let sheets = [include_str!("../ui/css/base.css"), include_str!("../ui/css/os.css")];
    let faces: String = sheets
        .iter()
        .flat_map(|s| s.lines())
        .filter(|l| l.starts_with("@font-face"))
        .map(|l| l.replace("../fonts/", "fonts/") + "\n")
        .collect();
    faces + include_str!("plugin-sdk.css")
});

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Manifest {
    id: String,
    name: String,
    about: String,
    version: String,
    icon: String,
    /// Two colours for its icon. Left out, the desktop paints it like the others.
    #[serde(default)]
    colors: Vec<String>,
    /// "files": read one folder you choose. "notify": send you messages.
    #[serde(default)]
    needs: Vec<String>,
    /// Folder to suggest for "files".
    #[serde(default)]
    folder: String,
    #[serde(default)]
    wasm: String,
}
pub struct Pass {
    token: String,
    id: String,
    until: u64,
    /// The sign-in that opened it. When that ends, so does this.
    by: String,
    who: String,
}
fn home(app: &Shared) -> PathBuf {
    app.dir.join("plugins")
}
fn manifest(text: &[u8]) -> Res<Manifest> {
    let m: Manifest = serde_json::from_slice(text).map_err(|e| bad(format!("plugin.json: {e}")))?;
    let color = |c: &String| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit());
    let ok = m.id == slug(&m.id)
        && !m.id.is_empty()
        && m.id.len() <= 40
        && !m.name.is_empty()
        && m.name.len() <= 60
        && (m.colors.is_empty() || m.colors.len() == 2)
        && m.colors.iter().all(color)
        && m.needs.iter().all(|n| ["files", "notify"].contains(&n.as_str()));
    if ok {
        Ok(m)
    } else {
        Err(bad("plugin.json needs a lowercase id, a name, no colours or two such as #E3A136, and only known needs"))
    }
}
fn installed(app: &Shared, id: &str) -> Res<Manifest> {
    check_name(id, "-")?;
    let text =
        std::fs::read(home(app).join(id).join("plugin.json")).map_err(|_| not_found("That add-on is not installed"))?;
    manifest(&text)
}
fn settings(app: &Shared, id: &str) -> Value {
    read_json(&home(app).join(format!("{id}.json"))).unwrap_or_else(|| json!({}))
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let mut v: Vec<Value> = vec![];
    for d in BUILT_IN.dirs() {
        if let Some(m) = d.get_file(d.path().join("plugin.json")).and_then(|f| manifest(f.contents()).ok()) {
            let on = installed(&app, &m.id).is_ok();
            let mut x = json!(m);
            (x["installed"], x["built_in"], x["path"]) =
                (json!(on), json!(true), settings(&app, &m.id)["folder"].clone());
            v.push(x);
        }
    }
    for d in std::fs::read_dir(home(&app)).into_iter().flatten().flatten() {
        let id = d.file_name().to_string_lossy().into_owned();
        if let (Ok(m), false) = (installed(&app, &id), v.iter().any(|x| x["id"] == id)) {
            let mut x = json!(m);
            (x["installed"], x["path"]) = (json!(true), settings(&app, &id)["folder"].clone());
            v.push(x);
        }
    }
    Json(json!(v))
}
fn copy_dir(from: &FsPath, to: &FsPath, left: &mut u64) -> Res<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (kind, dest) = (e.file_type()?, to.join(e.file_name()));
        if kind.is_dir() {
            copy_dir(&e.path(), &dest, left)?;
        } else if kind.is_file() {
            // Links are skipped, so an add-on cannot point outside its own folder.
            *left = left.checked_sub(e.metadata()?.len()).ok_or_else(|| bad("An add-on can be 50 MB at most"))?;
            std::fs::copy(e.path(), &dest)?;
        }
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Install {
    #[serde(default)]
    id: String,
    /// A folder on this server that holds plugin.json, for add-ons of your own.
    #[serde(default)]
    path: String,
    /// The folder a "files" add-on may read.
    #[serde(default)]
    folder: String,
}
pub async fn install(State(app): State<Shared>, Json(b): Json<Install>) -> Res<Json<Value>> {
    let tmp = home(&app).join(format!(".new-{}", random_hex(4)));
    std::fs::create_dir_all(&tmp)?;
    let r = (|| {
        if b.path.is_empty() {
            let d = BUILT_IN.get_dir(&b.id).ok_or_else(|| not_found("Unknown add-on"))?;
            for f in d.files() {
                std::fs::write(tmp.join(f.path().file_name().unwrap_or_default()), f.contents())?;
            }
        } else {
            copy_dir(&files::clean(&b.path)?, &tmp, &mut 50_000_000)?;
        }
        let m = manifest(&std::fs::read(tmp.join("plugin.json")).map_err(|_| bad("That folder has no plugin.json"))?)?;
        if !tmp.join("index.html").is_file() {
            return Err(bad("That folder has no index.html"));
        }
        if !b.path.is_empty() && BUILT_IN.get_dir(&m.id).is_some() {
            return Err(conflict("A built-in add-on already uses that id"));
        }
        if m.needs.contains(&"files".into()) {
            let f = files::clean(if b.folder.is_empty() { &m.folder } else { &b.folder })?;
            std::fs::create_dir_all(&f)?;
            // Your keys and PraxelOS's own data are never a media folder.
            if f == FsPath::new("/") || app.dir.starts_with(&f) || f.starts_with(&app.dir) || files::home() == f {
                return Err(bad("Choose a folder made for this, such as ~/Music"));
            }
            // What the add-on saved before stays, so a newer version finds it again.
            change(&home(&app).join(format!("{}.json", m.id)), |all: &mut Value| {
                all["folder"] = json!(f);
                Ok(())
            })?;
        }
        let dest = home(&app).join(&m.id);
        if dest.exists() {
            std::fs::remove_dir_all(&dest)?;
        }
        std::fs::rename(&tmp, &dest)?;
        Ok(m)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    let m = r?;
    app.audit("addon-install", &m.name);
    Ok(Json(json!(m)))
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let m = installed(&app, &id)?;
    std::fs::remove_dir_all(home(&app).join(&id))?;
    app.passes.lock().retain(|p| p.id != id);
    app.audit("addon-remove", &m.name);
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct Again {
    /// The address a frame has already. After a lock the same person goes on with it, so nothing in it is lost.
    was: String,
}
pub async fn open(
    State(app): State<Shared>,
    me: Extension<SessionId>,
    who: Me,
    Path(id): Path<String>,
    again: Option<Json<Again>>,
) -> Res<Json<Value>> {
    installed(&app, &id)?;
    let at = |token: &str| format!("/p/{token}/index.html");
    let (by, until) = (me.0 .0, now() + LIFE);
    let mut all = app.passes.lock();
    all.retain(|p| p.until > now());
    if let Some(Json(Again { was })) = again {
        if let Some(p) = all.iter_mut().find(|p| p.id == id && p.who == who.id && at(&p.token) == was) {
            (p.by, p.until) = (by, until);
            return Ok(Json(json!({ "src": was })));
        }
    }
    let token = random_hex(24);
    let src = at(&token);
    all.push(Pass { token, id, until, by, who: who.id.clone() });
    Ok(Json(json!({ "src": src })))
}

// ---- What the frame itself may ask for ----
fn holder(app: &Shared, token: &str) -> Res<Manifest> {
    let pass = {
        let all = app.passes.lock();
        all.iter().find(|p| p.token == token && p.until > now()).map(|p| (p.id.clone(), p.by.clone()))
    };
    let pass = pass.filter(|p| app.auth.lock().alive(&p.1));
    installed(app, &pass.ok_or_else(|| ApiError(StatusCode::FORBIDDEN, "Open this add-on again".into()))?.0)
}
/// The folder this add-on may read, and a path proven to be inside it after following links.
fn inside(app: &Shared, m: &Manifest, path: &str) -> Res<(PathBuf, PathBuf)> {
    if !m.needs.contains(&"files".into()) {
        return Err(ApiError(StatusCode::FORBIDDEN, "This add-on may not read files".into()));
    }
    let root =
        settings(app, &m.id)["folder"].as_str().map(PathBuf::from).ok_or_else(|| not_found("No folder is chosen"))?;
    let root = root.canonicalize()?;
    let p = root.join(path.trim_start_matches('/')).canonicalize()?;
    if p.starts_with(&root) {
        Ok((root, p))
    } else {
        Err(ApiError(StatusCode::FORBIDDEN, "Outside the chosen folder".into()))
    }
}
const CSP: &str = "sandbox allow-scripts allow-forms allow-pointer-lock; default-src 'self' data: blob:; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline' blob:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'; frame-ancestors 'self'";
/// The frame has no origin of its own, so it needs permission to read the answers.
pub fn frame_headers(h: &mut HeaderMap) {
    for (k, v) in [
        ("content-security-policy", CSP),
        ("x-frame-options", "SAMEORIGIN"),
        ("access-control-allow-origin", "null"),
        ("cross-origin-resource-policy", "cross-origin"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
}
pub async fn file(State(app): State<Shared>, Path((token, path)): Path<(String, String)>) -> Res<Response> {
    let m = holder(&app, &token)?;
    if path == "sdk.js" {
        return Ok(([(header::CONTENT_TYPE, "text/javascript")], include_str!("plugin-sdk.js")).into_response());
    }
    if path == "pages.js" {
        return Ok(([(header::CONTENT_TYPE, "text/javascript")], include_str!("../ui/js/pages.js")).into_response());
    }
    if path == "sdk.css" {
        return Ok(([(header::CONTENT_TYPE, "text/css")], LOOK.as_str()).into_response());
    }
    // The same typefaces as the desktop. They go through the add-on's own address, because its frame has no origin.
    if let Some(f) = path.strip_prefix("fonts/").and_then(|n| crate::page::UI.get_file(format!("fonts/{n}"))) {
        return Ok((
            [(header::CONTENT_TYPE, "font/woff2"), (header::CACHE_CONTROL, "private, max-age=86400")],
            f.contents(),
        )
            .into_response());
    }
    if path.split('/').any(|x| x.is_empty() || x.starts_with('.')) {
        return Err(not_found("No such file"));
    }
    // The add-ons that come with PraxelOS are always the ones of this version.
    let b = match BUILT_IN.get_file(FsPath::new(&m.id).join(&path)) {
        Some(f) => f.contents().to_vec(),
        None => tokio::fs::read(home(&app).join(&m.id).join(&path)).await?,
    };
    let kind = match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "json" => "application/json",
        _ => "application/octet-stream",
    };
    Ok(([(header::CONTENT_TYPE, kind)], b).into_response())
}
#[derive(Deserialize)]
pub struct At {
    #[serde(default)]
    path: String,
}
/// Every file below the folder, up to 5,000, so a library can show itself at once.
pub async fn listing(State(app): State<Shared>, Path(token): Path<String>, Query(q): Query<At>) -> Res<Json<Value>> {
    let m = holder(&app, &token)?;
    let (root, start) = inside(&app, &m, &q.path)?;
    let v = tokio::task::spawn_blocking(move || {
        let (mut stack, mut out) = (vec![start], vec![]);
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let (p, Ok(t)) = (e.path(), e.file_type()) else { continue };
                if e.file_name().to_string_lossy().starts_with('.') || out.len() >= 5000 {
                    continue;
                }
                if t.is_dir() {
                    stack.push(p);
                } else if let (true, Ok(m), Ok(rel)) = (t.is_file(), e.metadata(), p.strip_prefix(&root)) {
                    let when = std::os::unix::fs::MetadataExt::mtime(&m);
                    out.push(json!({ "path": rel, "size": m.len(), "when": when }));
                }
            }
        }
        json!({ "folder": root, "files": out })
    });
    v.await.map(Json).map_err(|e| failed(e.to_string()))
}
pub async fn raw(
    State(app): State<Shared>,
    Path(token): Path<String>,
    Query(q): Query<At>,
    h: HeaderMap,
) -> Res<Response> {
    let m = holder(&app, &token)?;
    files::send(&inside(&app, &m, &q.path)?.1, false, &h).await
}
pub async fn data(State(app): State<Shared>, Path(token): Path<String>) -> Res<Json<Value>> {
    let m = holder(&app, &token)?;
    Ok(Json(settings(&app, &m.id)["data"].clone()))
}
pub async fn data_save(State(app): State<Shared>, Path(token): Path<String>, b: Bytes) -> Res<Json<Value>> {
    let m = holder(&app, &token)?;
    if b.len() > 2_000_000 {
        return Err(bad("An add-on can keep 2 MB at most"));
    }
    let data: Value = serde_json::from_slice(&b).map_err(|e| bad(e.to_string()))?;
    change(&home(&app).join(format!("{}.json", m.id)), |all: &mut Value| {
        all["data"] = data;
        Ok(())
    })?;
    Ok(Json(json!({ "ok": true })))
}
pub async fn message(State(app): State<Shared>, Path(token): Path<String>, b: String) -> Res<Json<Value>> {
    let m = holder(&app, &token)?;
    if !m.needs.contains(&"notify".into()) {
        return Err(ApiError(StatusCode::FORBIDDEN, "This add-on may not send messages".into()));
    }
    notify::send(&app, "info", &m.name, &b.chars().take(500).collect::<String>(), &format!("plugin-{}", m.id));
    Ok(Json(json!({ "ok": true })))
}
/// Runs `handle` of the add-on's WASM part. It can compute and answer, nothing else:
/// no files, no network, no clock, at most 64 MB and a fixed amount of work.
pub async fn call(State(app): State<Shared>, Path(token): Path<String>, b: Bytes) -> Res<Response> {
    let m = holder(&app, &token)?;
    check_name(&m.wasm, "-_.")?;
    let code = tokio::fs::read(home(&app).join(&m.id).join(&m.wasm)).await?;
    // Two at a time, because each may take 64 MB and a whole core.
    static ROOM: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _one = ROOM.acquire().await;
    let out = tokio::task::spawn_blocking(move || wasm(&code, &b)).await.map_err(|e| failed(e.to_string()))?;
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], out.map_err(bad)?).into_response())
}
fn wasm(code: &[u8], input: &[u8]) -> Result<Vec<u8>, String> {
    use wasmi::*;
    let e = |x: &dyn std::fmt::Display| format!("The add-on stopped: {x}");
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, code).map_err(|x| e(&x))?;
    let limits = StoreLimitsBuilder::new().memory_size(64 << 20).instances(1).memories(1).build();
    let mut store = Store::new(&engine, limits);
    store.limiter(|l| l);
    store.set_fuel(500_000_000).map_err(|x| e(&x))?;
    let i = Linker::<StoreLimits>::new(&engine)
        .instantiate(&mut store, &module)
        .map_err(|x| e(&x))?
        .start(&mut store)
        .map_err(|x| e(&x))?;
    let mem = i.get_memory(&store, "memory").ok_or("The add-on exports no memory")?;
    let alloc = i.get_typed_func::<u32, u32>(&store, "alloc").map_err(|x| e(&x))?;
    let handle = i.get_typed_func::<(u32, u32), u64>(&store, "handle").map_err(|x| e(&x))?;
    let at = alloc.call(&mut store, input.len() as u32).map_err(|x| e(&x))?;
    mem.write(&mut store, at as usize, input).map_err(|x| e(&x))?;
    let r = handle.call(&mut store, (at, input.len() as u32)).map_err(|x| e(&x))?;
    let (p, n) = ((r >> 32) as usize, (r & 0xffff_ffff) as usize);
    mem.data(&store)
        .get(p..p.saturating_add(n))
        .map(|b| b.to_vec())
        .ok_or_else(|| "The add-on gave a wrong answer".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn built_in_ones_are_valid() {
        for d in BUILT_IN.dirs() {
            let m = manifest(d.get_file(d.path().join("plugin.json")).unwrap().contents()).unwrap();
            assert_eq!(FsPath::new(&m.id), d.path());
            assert!(d.get_file(d.path().join("index.html")).is_some());
        }
    }
    #[test]
    fn typefaces_of_every_look_reach_the_add_ons() {
        let n = |s: &str| s.matches("@font-face").count();
        assert_eq!(n(&LOOK), n(include_str!("../ui/css/base.css")) + n(include_str!("../ui/css/os.css")));
        assert!(LOOK.contains("OS Segoe") && !LOOK.contains("../fonts"));
    }
    #[test]
    fn wasm_echo_and_endless_loop() {
        // (alloc n) -> 0; (handle p n) -> p<<32|n
        let echo = b"\0asm\x01\0\0\0\x01\x0c\x02\x60\x01\x7f\x01\x7f\x60\x02\x7f\x7f\x01\x7e\x03\x03\x02\0\x01\x05\x03\x01\0\x01\
            \x07\x1b\x03\x06memory\x02\0\x05alloc\0\0\x06handle\0\x01\x0a\x13\x02\x04\0\x41\0\x0b\x0c\0\x20\0\xad\x42\x20\x86\x20\x01\xad\x84\x0b";
        assert_eq!(wasm(echo, b"hello").unwrap(), b"hello");
        let mut spin = echo.to_vec();
        let at = spin.windows(4).position(|w| w == b"\x04\0\x41\0").unwrap();
        // Same export, but alloc never returns: loop; br 0; end; unreachable
        spin.splice(at..at + 5, *b"\x08\0\x03\x40\x0c\0\x0b\0\x0b");
        let size = at - 2;
        spin[size] += 4;
        assert!(wasm(&spin, b"x").unwrap_err().contains("fuel"));
        assert!(wasm(b"junk", b"x").is_err());
    }
}
