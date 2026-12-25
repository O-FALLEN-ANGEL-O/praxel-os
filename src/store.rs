//! App Store. Each app is a folder with `app.json` (what people see) and
//! `compose.yaml` (what Docker runs). Built-in apps ship inside the binary;
//! your own go in `<data>/catalog/<id>/` and appear in the store the same way.
use crate::{
    docker,
    jobs::{self, Step},
    people::Me,
    util::*,
    Shared,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, net::IpAddr, path::PathBuf};

static CATALOG: Dir = include_dir!("$CARGO_MANIFEST_DIR/catalog");

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Field {
    pub key: String,
    pub label: String,
    /// text, password, path or check
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub help: String,
    /// Fill with a strong random value when left empty.
    #[serde(default)]
    pub generate: bool,
    #[serde(default)]
    pub required: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub category: String,
    pub icon: String,
    pub colors: [String; 2],
    /// One of the drawings of PraxelOS to stand for it, such as "typewriter". Without it the app gets a box with its mark.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub like: String,
    /// Suggested port on this server. 0 means the app has no page to open.
    #[serde(default)]
    pub port: u16,
    #[serde(default = "both")]
    pub arch: Vec<String>,
    #[serde(default)]
    pub ram_mb: u32,
    #[serde(default)]
    pub site: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub fields: Vec<Field>,
}
fn both() -> Vec<String> {
    vec!["x86_64".into(), "aarch64".into()]
}
#[derive(Serialize, Deserialize, Clone)]
struct Installed {
    manifest: Manifest,
    port: u16,
    bind: String,
    /// Address to open, such as https://notes.example.com. Empty uses the port.
    #[serde(default)]
    url: String,
    installed: u64,
    #[serde(default)]
    custom: bool,
    /// Uninstalled, but its data and passwords were kept.
    #[serde(default)]
    kept: bool,
}

fn catalog(app: &Shared) -> Vec<(Manifest, String)> {
    let mut v: Vec<(Manifest, String)> = CATALOG
        .dirs()
        .filter_map(|d| {
            let id = d.path().file_name()?.to_str()?;
            let text = |n: &str| d.get_file(d.path().join(n))?.contents_utf8();
            let mut m: Manifest = serde_json::from_str(text("app.json")?).ok()?;
            m.id = id.into();
            Some((m, text("compose.yaml")?.to_string()))
        })
        .collect();
    for e in std::fs::read_dir(app.dir.join("catalog")).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        let compose = std::fs::read_to_string(e.path().join("compose.yaml"));
        if let (Some(mut m), Ok(c), true) =
            (read_json::<Manifest>(&e.path().join("app.json")), compose, slug(&id) == id)
        {
            m.id = id;
            v.retain(|x| x.0.id != m.id);
            v.push((m, c));
        }
    }
    v.sort_by_key(|x| x.0.name.to_lowercase());
    v
}
fn dir(app: &Shared, id: &str) -> Res<PathBuf> {
    if id.is_empty() || slug(id) != id || id.len() > 60 {
        return Err(bad("Unknown app"));
    }
    Ok(app.dir.join("apps").join(id))
}
fn installed(app: &Shared) -> Vec<(String, Installed)> {
    let mut v: Vec<(String, Installed)> = std::fs::read_dir(app.dir.join("apps"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().into(), read_json(&e.path().join("app.json"))?)))
        .collect();
    v.sort_by_key(|x| x.1.manifest.name.to_lowercase());
    v
}
pub fn any(app: &Shared) -> bool {
    installed(app).iter().any(|x| !x.1.kept)
}
fn load(app: &Shared, id: &str) -> Res<Installed> {
    read_json(&dir(app, id)?.join("app.json")).ok_or_else(|| not_found("That app is not installed"))
}
fn project(id: &str) -> String {
    format!("praxel-{id}")
}
fn compose(app: &Shared, id: &str, args: &[&str]) -> Res<Vec<String>> {
    let d = dir(app, id)?;
    let (file, env) = (d.join("compose.yaml"), d.join(".env"));
    let (d, f, e, p) = (d.to_string_lossy(), file.to_string_lossy(), env.to_string_lossy(), project(id));
    let mut v = vec!["compose", "-p", &p, "--project-directory", &d, "-f", &f, "--env-file", &e];
    v.extend(args);
    Ok(docker::cmd(&v))
}

// ---- Settings files (.env). Single quotes keep every value literal. ----
type Env = BTreeMap<String, String>;
fn env_text(env: &Env) -> Res<String> {
    env.iter()
        .map(|(k, v)| {
            if v.contains(['\'', '\n', '\r', '\0']) {
                return Err(bad(format!("{k} cannot contain a single quote or a new line")));
            }
            Ok(format!("{k}='{v}'\n"))
        })
        .collect()
}
fn env_parse(s: &str) -> Env {
    s.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().into(), v.trim().trim_matches('\'').trim_matches('"').into()))
        .collect()
}
fn check_place(app: &Shared, id: &str, port: u16, bind: &str, probe: bool) -> Res<()> {
    bind.parse::<IpAddr>().map_err(|_| bad("Choose who can reach this app"))?;
    if port == 0 {
        return Ok(());
    }
    if let Some((_, x)) = installed(app).into_iter().find(|(i, x)| i != id && !x.kept && x.port == port) {
        return Err(conflict(format!("Port {port} is already used by {}", x.manifest.name)));
    }
    if port < 1024 {
        return Err(bad("Use a port from 1024 to 65535"));
    }
    if probe && std::net::TcpListener::bind(("0.0.0.0", port)).is_err() {
        return Err(conflict(format!("Port {port} is already in use. Pick another one")));
    }
    Ok(())
}

pub async fn store(State(app): State<Shared>) -> Json<Value> {
    let have: BTreeMap<_, _> = installed(&app).into_iter().map(|(i, x)| (i, x.kept)).collect();
    let arch = std::env::consts::ARCH;
    Json(
        catalog(&app)
            .into_iter()
            .map(|(m, _)| {
                let ok = m.arch.iter().any(|a| a == arch);
                let mut v = json!(m);
                v["fits"] = json!(ok);
                v["installed"] = json!(have.get(&m.id) == Some(&false));
                v["kept"] = json!(have.get(&m.id) == Some(&true));
                v
            })
            .collect(),
    )
}
#[derive(Deserialize)]
pub struct Ask {
    last: Option<String>,
}
/// With `?last` the answer comes at once, with the containers as they were a moment ago. A desktop that opens asks this way, and once more when it stands.
pub async fn list(State(app): State<Shared>, who: Me, Query(q): Query<Ask>) -> Json<Value> {
    let containers = match q.last.and_then(|_| docker::last()) {
        Some(l) => Ok(l),
        None => docker::containers().await,
    };
    let error = containers.as_ref().err().map(|e| e.1.clone());
    let containers = containers.unwrap_or_default();
    let busy: Vec<(String, String)> = app
        .jobs
        .lock()
        .iter()
        .filter(|j| j.status() == jobs::Status::Running)
        .filter_map(|j| Some((j.app.clone()?, j.id.clone())))
        .collect();
    let apps: Vec<Value> = installed(&app)
        .into_iter()
        .filter(|x| !x.1.kept && (!who.guest() || who.apps.contains(&x.0)))
        .map(|(id, a)| {
            let p = project(&id);
            let states: Vec<&str> = containers
                .iter()
                .filter(|c| docker::label(c, "com.docker.compose.project") == Some(&p))
                .filter_map(|c| c["State"].as_str())
                .collect();
            let up = states.iter().filter(|s| **s == "running").count();
            let state = match (up, states.len()) {
                _ if error.is_some() => "unknown",
                (_, 0) => "missing",
                (0, _) => "stopped",
                (a, b) if a == b => "running",
                _ => "partial",
            };
            // Guests need no more than what opens the app.
            if who.guest() {
                return json!({ "id": id, "name": a.manifest.name, "icon": a.manifest.icon, "colors": a.manifest.colors,
                               "like": a.manifest.like, "port": a.port, "bind": a.bind, "url": a.url,
                               "custom": a.custom, "state": state });
            }
            let job = busy.iter().find(|b| b.0 == id).map(|b| &b.1);
            json!({ "id": id, "name": a.manifest.name, "icon": a.manifest.icon, "colors": a.manifest.colors,
                    "like": a.manifest.like, "notes": a.manifest.notes, "site": a.manifest.site, "port": a.port, "bind": a.bind,
                    "url": a.url, "custom": a.custom, "installed": a.installed, "state": state, "job": job })
        })
        .collect();
    Json(json!({ "apps": apps, "error": error }))
}

#[derive(Deserialize)]
pub struct Install {
    id: String,
    port: u16,
    bind: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    values: Env,
}
fn check_url(u: &str) -> Res<()> {
    if u.is_empty() || ((u.starts_with("https://") || u.starts_with("http://")) && u.len() < 300) {
        return Ok(());
    }
    Err(bad("Use a web address that starts with https://"))
}
pub async fn install(State(app): State<Shared>, Json(b): Json<Install>) -> Res<Json<Value>> {
    let (m, yaml) =
        catalog(&app).into_iter().find(|x| x.0.id == b.id).ok_or_else(|| not_found("That app is not in the store"))?;
    let d = dir(&app, &b.id)?;
    let old: Option<Installed> = read_json(&d.join("app.json"));
    if old.as_ref().is_some_and(|o| !o.kept) {
        return Err(conflict(format!("{} is already installed", m.name)));
    }
    if !m.arch.iter().any(|a| a == std::env::consts::ARCH) {
        return Err(bad(format!("{} does not run on this type of processor", m.name)));
    }
    check_url(&b.url)?;
    let port = if m.port == 0 { 0 } else { b.port };
    if m.port != 0 && port == 0 {
        return Err(bad("Choose a port"));
    }
    check_place(&app, &b.id, port, &b.bind, true)?;
    // Data kept from last time only opens with the passwords it was created with.
    let mut env = env_parse(&env_file(&d)?);
    for f in &m.fields {
        let given = b.values.get(&f.key).map(|s| s.trim()).unwrap_or("");
        let value = match (given.is_empty(), env.get(&f.key)) {
            (false, _) => given.to_string(),
            (true, Some(old)) if !old.is_empty() => old.clone(),
            _ if f.generate => random_hex(24),
            _ if f.required => return Err(bad(format!("Fill in: {}", f.label))),
            _ => f.default.clone(),
        };
        if f.kind == "check" && f.required && value != "true" {
            return Err(bad(format!("Please confirm: {}", f.label)));
        }
        env.insert(f.key.clone(), value);
    }
    env.insert("PORT".into(), port.to_string());
    env.insert("BIND".into(), b.bind.clone());
    env.insert("TZ".into(), crate::machine::zone());
    env.insert("APP_URL".into(), if b.url.is_empty() { format!("http://localhost:{port}") } else { b.url.clone() });
    let env = env_text(&env)?;
    std::fs::create_dir_all(&d)?;
    write_atomic(&d.join("compose.yaml"), yaml.as_bytes())?;
    write_atomic(&d.join(".env"), env.as_bytes())?;
    let name = m.name.clone();
    let rec = Installed { manifest: m, port, bind: b.bind, url: b.url, installed: now(), custom: false, kept: false };
    write_json(&d.join("app.json"), &rec)?;
    bring_up(&app, &b.id, &format!("Install {name}"))
}
fn env_file(d: &std::path::Path) -> Res<String> {
    String::from_utf8(read_if_there(&d.join(".env"))?)
        .map_err(|_| conflict("The settings of this app (.env) hold characters that are not UTF-8"))
}
/// While this file is there, some of the app's data is missing. It must not run like that: an app that syncs would tell
/// your other devices that the rest was deleted. Nor be copied, or the good copies would go one by one.
const HALF: &str = "half-restored";
fn complete(d: &std::path::Path) -> Res<()> {
    if d.join(HALF).exists() {
        return Err(conflict(
            "Some of its data is missing: a restore is still running or did not finish. Restore it once more",
        ));
    }
    Ok(())
}
/// Puts a copy back, inside a container. $1 is the archive. The rest are the settings an app got by itself when it was
/// installed, such as the password of its database. They are in its data as well, so they come back with it, also when
/// the app was erased and installed again. Its other settings stay as they are.
const PUT_BACK: &str = r#"set -e; f=$1; shift; cd /data
for d in */; do [ "$d" = _config/ ] || find "$d" -mindepth 1 -delete; done
for x in _config/* _config/.[!.]*; do
  case "${x#*/}" in app.json | compose.yaml | .env | .env.back | half-restored) ;; *) rm -rf "$x" ;; esac
done
tar xzf "$f" --exclude ./_config/app.json --exclude ./_config/compose.yaml --exclude ./_config/.env
for d in */; do grep -q " /data/${d%/} " /proc/mounts || echo "Left out, because the app has no place for it now: ${d%/}"; done
cd _config; cp -p .env .env.new
for k in "$@"; do
  v=$(grep "^$k=" .env.back | tail -n 1)
  [ -z "$v" ] || { grep -v "^$k=" .env.new >/tmp/e; echo "$v" >>/tmp/e; cat /tmp/e >.env.new; }
done
mv .env.new .env; rm -f .env.back"#;
/// Reads the whole archive first: a damaged backup, or one of something else, must not cost you the live data.
const LOOK: &str = "umask 077; b=/data/_config/.env.back; tar xzf \"$1\" -O ./_config/.env >$b || { rm -f $b; \
    echo 'This is not a whole copy of an app. Nothing was changed.'; exit 1; }";
fn bring_up(app: &Shared, id: &str, title: &str) -> Res<Json<Value>> {
    complete(&dir(app, id)?)?;
    let steps = vec![
        // Apps built from a folder have no image to download.
        Step::new(compose(app, id, &["pull", "--ignore-buildable"])?),
        Step::new(compose(app, id, &["up", "-d", "--build", "--remove-orphans"])?),
    ];
    Ok(Json(json!({ "job": jobs::start(app, title, Some(id), steps, |_, _| {})? })))
}

#[derive(Deserialize)]
pub struct Custom {
    name: String,
    compose: String,
    #[serde(default)]
    env: String,
    port: u16,
    #[serde(default)]
    url: String,
    icon: String,
    colors: [String; 2],
}
async fn validate(app: &Shared, id: &str, yaml: &str, env: &str) -> Res<()> {
    let d = dir(app, id)?;
    write_atomic(&d.join("compose.next.yaml"), yaml.as_bytes())?;
    write_atomic(&d.join("next.env"), env.as_bytes())?;
    let (f, e) = (d.join("compose.next.yaml"), d.join("next.env"));
    let (ds, f, e, p) = (d.to_string_lossy(), f.to_string_lossy(), e.to_string_lossy(), project(id));
    let c = docker::cmd(&["compose", "-p", &p, "--project-directory", &ds, "-f", &f, "--env-file", &e, "config", "-q"]);
    let r = run_ok(&c, 20).await;
    let _ = std::fs::remove_file(d.join("compose.next.yaml"));
    let _ = std::fs::remove_file(d.join("next.env"));
    r.map(drop).map_err(|e| ApiError(StatusCode::BAD_REQUEST, e.1))
}
pub async fn custom(State(app): State<Shared>, Json(b): Json<Custom>) -> Res<Json<Value>> {
    let id = slug(&b.name);
    let d = dir(&app, &id).map_err(|_| bad("Give the app a name with letters or numbers"))?;
    if d.exists() || catalog(&app).iter().any(|x| x.0.id == id) {
        return Err(conflict("An app with that name already exists"));
    }
    check_url(&b.url)?;
    check_place(&app, &id, b.port, "127.0.0.1", true)?;
    std::fs::create_dir_all(&d)?;
    if let Err(e) = validate(&app, &id, &b.compose, &b.env).await {
        let _ = std::fs::remove_dir_all(&d);
        return Err(e);
    }
    write_atomic(&d.join("compose.yaml"), b.compose.as_bytes())?;
    write_atomic(&d.join(".env"), b.env.as_bytes())?;
    let manifest = Manifest {
        id: id.clone(),
        name: b.name.trim().chars().take(40).collect(),
        tagline: "Your own app".into(),
        category: "Custom".into(),
        icon: b.icon,
        colors: b.colors,
        like: String::new(),
        port: b.port,
        arch: both(),
        ram_mb: 0,
        site: String::new(),
        notes: String::new(),
        fields: vec![],
    };
    let title = format!("Install {}", manifest.name);
    let rec = Installed {
        manifest,
        port: b.port,
        bind: "127.0.0.1".into(),
        url: b.url,
        installed: now(),
        custom: true,
        kept: false,
    };
    write_json(&d.join("app.json"), &rec)?;
    let mut r = bring_up(&app, &id, &title)?;
    r.0["id"] = json!(id);
    Ok(r)
}

pub async fn get(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let (a, d) = (load(&app, &id)?, dir(&app, &id)?);
    let backups = crate::plan::copies(&app.dir.join("backups").join(&id));
    Ok(Json(json!({
        "app": a, "backups": backups,
        "compose": std::fs::read_to_string(d.join("compose.yaml"))?,
        "env": env_file(&d)?,
    })))
}
#[derive(Deserialize)]
pub struct Edit {
    compose: String,
    env: String,
    url: String,
}
pub async fn edit(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Edit>) -> Res<Json<Value>> {
    let (mut a, d) = (load(&app, &id)?, dir(&app, &id)?);
    complete(&d)?;
    check_url(&b.url)?;
    let env = env_parse(&b.env);
    let port = env.get("PORT").and_then(|p| p.parse().ok()).unwrap_or(a.port);
    let bind = env.get("BIND").cloned().unwrap_or(a.bind.clone());
    check_place(&app, &id, port, &bind, port != a.port)?;
    validate(&app, &id, &b.compose, &b.env).await?;
    write_atomic(&d.join("compose.yaml"), b.compose.as_bytes())?;
    write_atomic(&d.join(".env"), b.env.as_bytes())?;
    (a.url, a.port, a.bind) = (b.url, port, bind);
    write_json(&d.join("app.json"), &a)?;
    bring_up(&app, &id, &format!("Apply changes to {}", a.manifest.name))
}

#[derive(Deserialize)]
pub struct Act {
    action: String,
    #[serde(default)]
    file: String,
}
fn backup_name(s: &str) -> Res<()> {
    check_name(s, "-_.")?;
    if s.ends_with(".tar.gz") {
        Ok(())
    } else {
        Err(bad("Unknown backup"))
    }
}
pub fn exists(app: &Shared, id: &str) -> Res<()> {
    load(app, id).map(drop)
}
/// Used by the schedule. Scheduled copies carry a mark, so only they are ever thrown away.
pub async fn backup(app: &Shared, id: &str, auto: bool) -> Res<String> {
    let b = Act { action: "backup".into(), file: if auto { "auto".into() } else { String::new() } };
    let r = act(State(app.clone()), Path(id.into()), Json(b)).await?;
    Ok(r.0["job"].as_str().unwrap_or("").into())
}
pub async fn act(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Act>) -> Res<Json<Value>> {
    let (a, d) = (load(&app, &id)?, dir(&app, &id)?);
    let name = a.manifest.name.clone();
    let c = |args: &[&str]| compose(&app, &id, args).map(Step::new);
    let start = |title: String, steps, after: Box<dyn FnOnce(&Shared, bool) + Send>| {
        jobs::start(&app, &title, Some(&id), steps, after).map(|j| Json(json!({ "job": j })))
    };
    let nothing = || Box::new(|_: &Shared, _| {});
    // A container goes on without the command that started it, so it has a name to stop it by.
    let helper = |who: &str, mounts: &[String], tail: &[&str]| {
        let mut v = docker::cmd(&["run", "--rm", "--name", who]);
        v.extend(mounts.iter().cloned());
        v.push("alpine:3".into());
        v.extend(tail.iter().map(|s| s.to_string()));
        Step::new(v).undo(docker::cmd(&["rm", "-f", who]))
    };
    if ["start", "restart", "update", "backup"].contains(&b.action.as_str()) {
        complete(&d)?;
    }
    match b.action.as_str() {
        "start" => start(format!("Start {name}"), vec![c(&["up", "-d"])?], nothing()),
        "stop" => start(format!("Stop {name}"), vec![c(&["stop"])?], nothing()),
        "restart" => start(format!("Restart {name}"), vec![c(&["restart"])?], nothing()),
        "update" => bring_up(&app, &id, &format!("Update {name}")),
        "uninstall" => {
            let file = d.join("app.json");
            let done = move |_: &Shared, ok| {
                if ok {
                    let _ = write_json(&file, &Installed { kept: true, ..a });
                }
            };
            start(format!("Uninstall {name}"), vec![c(&["down", "--remove-orphans"])?], Box::new(done))
        }
        "erase" => {
            let mut steps = vec![c(&["down", "--volumes", "--remove-orphans"])?];
            // What lies in a folder such as ./data can belong to an account that only exists inside the app.
            if std::fs::read_dir(&d)?.flatten().any(|e| e.path().is_dir()) {
                let own = ["-v".to_string(), format!("{}:/app", d.display())];
                let who = format!("praxel-erase-{id}-{}", random_hex(4));
                // Our own files stay until all of that is gone, so that a second try still finds the app.
                let find = "find /app -mindepth 1 ( -type d -o -path /app/*/* ) -delete";
                steps.push(helper(&who, &own, &find.split(' ').collect::<Vec<_>>()));
            }
            let done = move |_: &Shared, ok| {
                if ok {
                    let _ = std::fs::remove_dir_all(&d);
                }
            };
            start(format!("Erase {name} and its data"), steps, Box::new(done))
        }
        "backup" | "restore" => {
            let restore = b.action == "restore";
            let out = app.dir.join("backups").join(&id);
            std::fs::create_dir_all(&out)?;
            let filter = format!("label=com.docker.compose.project={}", project(&id));
            let vols = run_ok(&docker::cmd(&["volume", "ls", "-q", "--filter", &filter]), 15).await?;
            let mut mounts: Vec<String> = vec![];
            for v in vols.lines() {
                let ro = if restore { "" } else { ":ro" };
                mounts.extend(["-v".into(), format!("{v}:/data/{v}{ro}")]);
            }
            let who = format!("praxel-copy-{id}-{}", random_hex(4));
            let (mut steps, mut on) = (vec![], true);
            // A restore can change the settings, and only "up" takes them over.
            let mut run_again = c(if restore { &["up", "-d"] } else { &["start"] })?;
            if restore {
                backup_name(&b.file)?;
                if !out.join(&b.file).is_file() {
                    return Err(not_found("That backup is gone"));
                }
                // An app that keeps everything in folders such as ./data has no volumes. Others get them when they start.
                if mounts.is_empty() {
                    let named = run_ok(&compose(&app, &id, &["config", "--volumes"])?, 15).await?;
                    if !named.trim().is_empty() {
                        return Err(conflict("Start the app once before restoring, so its storage exists"));
                    }
                }
                let from =
                    ["-v", &format!("{}:/backup:ro", out.display()), "-v", &format!("{}:/data/_config", d.display())]
                        .map(String::from);
                let file = format!("/backup/{}", b.file);
                let look = format!("{who}-look");
                steps.push(helper(&look, &from, &["sh", "-c", LOOK, "sh", &file]));
                steps.push(c(&["stop"])?);
                mounts.extend(from);
                let mut put = vec!["sh", "-c", PUT_BACK, "sh", &file];
                put.extend(a.manifest.fields.iter().filter(|f| f.generate).map(|f| f.key.as_str()));
                let half = d.join(HALF).to_string_lossy().to_string();
                let mut unpack =
                    argv("sh", &["-c", "m=$1; shift; touch \"$m\" && \"$@\" && rm -f \"$m\"", "sh", &half]);
                unpack.extend(helper(&who, &mounts, &put).cmd);
                steps.push(Step::new(unpack).whole());
                // The unpacking goes on when PraxelOS restarts, so this waits for its container first.
                let sh =
                    "m=$1 w=$2 n=$3; shift 3; \"${@:1:n}\" wait \"$w\" >/dev/null 2>&1; rm -f \"${m%/*}/.env.back\"; \
                    for _ in 1 2 3 4 5; do [ -e \"$m\" ] || exec \"${@:n+1}\"; sleep 1; done; \
                    echo 'Some of its data is missing, so it stays off. Restore it once more.'; exit 1";
                let engine = docker::cmd(&[]);
                let mut wait = argv("bash", &["-c", sh, "bash", &half, &who, &engine.len().to_string()]);
                wait.extend(engine);
                wait.extend(run_again.cmd);
                run_again = Step::new(wait);
            } else {
                mounts.extend(["-v".into(), format!("{}:/data/_config:ro", d.display())]);
                mounts.extend(["-v".into(), format!("{}:/backup", out.display())]);
                let copy = format!("{id}-{}{}.tar.gz", if b.file == "auto" { "auto-" } else { "" }, now());
                let file = format!("/backup/{copy}");
                let half = out.join(format!("{copy}.part")).to_string_lossy().to_string();
                let mut undo = argv("sh", &["-c", "f=$1; shift; \"$@\"; rm -f -- \"$f\"", "sh", &half]);
                undo.extend(docker::cmd(&["rm", "-f", &who]));
                // An app that is off stays off.
                on = !run_ok(&docker::cmd(&["ps", "-q", "--filter", &filter]), 15).await?.trim().is_empty();
                if on {
                    steps.push(c(&["stop"])?);
                }
                // Finish under a temporary name so a failed backup never looks complete.
                let sh = "tar czf \"$1.part\" -C /data . && mv \"$1.part\" \"$1\" || { rm -f \"$1.part\"; exit 1; }";
                steps.push(helper(&who, &mounts, &["sh", "-c", sh, "sh", &file]).undo(undo));
            }
            if on {
                steps.push(run_again.always());
            }
            let title = if restore { format!("Restore {name}") } else { format!("Back up {name}") };
            let auto = b.file == "auto";
            start(
                title,
                steps,
                Box::new(move |app, ok| {
                    if !ok && auto {
                        crate::notify::send(app, "error", "A scheduled backup failed", &name, "backups");
                    }
                }),
            )
        }
        "delete-backup" => {
            backup_name(&b.file)?;
            std::fs::remove_file(app.dir.join("backups").join(&id).join(&b.file))?;
            app.audit("backup-delete", &b.file);
            Ok(Json(json!({ "ok": true })))
        }
        _ => Err(bad("Unknown action")),
    }
}
pub async fn logs(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    load(&app, &id)?;
    let o = run(&compose(&app, &id, &["logs", "--no-color", "--tail", "300"])?, 20).await?;
    if !o.ok {
        return Err(failed(o.err));
    }
    Ok(Json(json!({ "text": o.out })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn env_is_literal_and_round_trips() {
        let mut e = Env::new();
        e.insert("A".into(), "p$w # \"x\" ${HOME}".into());
        assert_eq!(env_parse(&env_text(&e).unwrap()), e);
        e.insert("B".into(), "it's".into());
        assert!(env_text(&e).is_err());
        e.insert("B".into(), "x\nEVIL=1".into());
        assert!(env_text(&e).is_err());
    }
    #[test]
    fn catalog_is_valid() {
        let mut ports = std::collections::HashSet::new();
        let mut n = 0;
        for d in CATALOG.dirs() {
            let id = d.path().display().to_string();
            assert_eq!(slug(&id), id);
            let get = |f: &str| d.get_file(d.path().join(f)).unwrap().contents_utf8().unwrap();
            let m: Manifest = serde_json::from_str(get("app.json")).unwrap_or_else(|e| panic!("{id}: {e}"));
            let yaml = get("compose.yaml");
            if m.port != 0 {
                assert!(ports.insert(m.port), "{id} reuses port {}", m.port);
                assert!(yaml.contains("${BIND}:${PORT}:"), "{id} must publish ${{BIND}}:${{PORT}}");
            }
            // Every ${NAME} in the file must be something the installer fills in.
            for part in yaml.split("${").skip(1) {
                let key = part.split('}').next().unwrap();
                let known = ["PORT", "BIND", "TZ", "APP_URL"].contains(&key);
                assert!(known || m.fields.iter().any(|f| f.key == key), "{id}: {key} is not defined");
            }
            for f in &m.fields {
                assert!(yaml.contains(&format!("${{{}}}", f.key)), "{id}: {} is unused", f.key);
            }
            n += 1;
        }
        assert!(n >= 20, "only {n} apps");
    }
}
