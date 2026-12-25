//! PraxelOS: your server's own desktop, in one program.
mod admin;
mod ai;
mod auth;
mod deploy;
mod docker;
mod files;
mod hosts;
mod icons;
mod jobs;
mod machine;
mod metrics;
mod notify;
mod page;
mod panels;
mod passkey;
mod people;
mod plan;
mod plugins;
mod remote;
mod scene;
mod store;
mod system;
mod term;
mod util;
mod vault;
mod web;

use axum::{
    extract::{DefaultBodyLimit, State},
    middleware,
    routing::{delete, get, post, put},
    serve::Listener,
    Extension, Json, Router,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::Write,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, OnceLock},
};
use tokio::net::{TcpListener, TcpStream};
use util::*;

pub struct App {
    pub dir: PathBuf,
    pub auth: Mutex<auth::Auth>,
    pub hashing: tokio::sync::Semaphore,
    pub jobs: Mutex<Vec<Arc<jobs::Job>>>,
    pub metrics: Mutex<metrics::Metrics>,
    pub terms: Mutex<Vec<Arc<term::Term>>>,
    pub info: OnceLock<Value>,
    /// The last readings of your other servers, by id.
    pub fleet: Mutex<HashMap<String, Value>>,
    pub inbox: Mutex<()>,
    pub projects: Mutex<()>,
    pub usage: Mutex<()>,
    pub agent: tokio::sync::Mutex<()>,
    pub agent_pid: Mutex<Option<u32>>,
    /// Passkey challenges that were already answered, until they end by themselves.
    pub challenges: Mutex<Vec<(String, u64)>>,
    pub passes: Mutex<Vec<plugins::Pass>>,
    pub cache: Mutex<HashMap<String, (u64, Value)>>,
    log: Mutex<()>,
}
pub type Shared = Arc<App>;

impl App {
    /// One line per change made through PraxelOS, kept on disk.
    pub fn audit(&self, action: &str, detail: &str) {
        let by = auth::BY.try_with(Clone::clone).ok().flatten();
        self.audit_by(by.as_deref(), action, detail);
    }
    pub fn audit_by(&self, who: Option<&str>, action: &str, detail: &str) {
        // One person alone knows who it was.
        let who = who.filter(|_| self.auth.lock().several());
        let _one = self.log.lock();
        let path = self.dir.join("audit.log");
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1_000_000) {
            let _ = std::fs::rename(&path, self.dir.join("audit.old.log"));
        }
        let mut line = json!({ "t": now(), "action": action, "detail": detail });
        if let Some(who) = who {
            line["who"] = json!(who);
        }
        if let Ok(mut f) = append_private(&path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

async fn activity(State(app): State<Shared>) -> Json<Value> {
    let text = std::fs::read_to_string(app.dir.join("audit.log")).unwrap_or_default();
    Json(json!(text.lines().rev().take(300).filter_map(|l| serde_json::from_str(l).ok()).collect::<Vec<Value>>()))
}
/// The settings of the owner, which are also how the page looks before somebody signs in.
pub fn prefs_of(app: &App) -> Value {
    settings(&app.dir.join("prefs.json"))
}
pub fn settings(file: &std::path::Path) -> Value {
    read_json(file).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
/// The number of these settings. It grows with every change, so an open page can tell that another device made one.
pub fn rev_of(prefs: &Value) -> u64 {
    prefs["rev"].as_u64().unwrap_or(0)
}
/// All the sign-in page may know before you sign in: how it should look.
async fn public(
    State(app): State<Shared>,
    me: Option<Extension<auth::SessionId>>,
    h: axum::http::HeaderMap,
) -> Json<Value> {
    let p = prefs_of(&app);
    let (setup, several) = {
        let a = app.auth.lock();
        (a.needs_setup(), a.several())
    };
    let mut v = json!({ "setup": setup, "inside": me.is_some(), "several": several,
                        "passkey": passkey::available(&app, &h), "wallpaper": scene::outside(&p) });
    for k in ["name", "theme", "paint", "accent", "os", "clock24"] {
        v[k] = p[k].clone();
    }
    // The first page names the command that shows the setup code, and in a container that is another one.
    if setup {
        v["container"] = json!(!std::path::Path::new("/run/systemd/system").exists());
    }
    Json(v)
}
async fn prefs(who: people::Me) -> Json<Value> {
    let mut v = settings(&who.file("prefs.json"));
    v["rev"] = json!(rev_of(&v));
    Json(v)
}
/// A page says which settings it started from. Did another device change them since, nothing is saved: the page takes
/// in what is new and sends both. Without a number everything is replaced.
async fn prefs_save(who: people::Me, Json(mut v): Json<Value>) -> Res<Json<Value>> {
    if !v.is_object() {
        return Err(bad("Settings must be an object"));
    }
    if who.guest() && v.to_string().len() > 500_000 {
        return Err(bad("Those are more settings than there is room for"));
    }
    let from = v["rev"].as_u64();
    let rev = change(&who.file("prefs.json"), |all: &mut Value| {
        let now = rev_of(all);
        if from.is_some_and(|f| f != now) {
            return Err(conflict("Another device changed the settings in the meantime"));
        }
        // The time, so that a number is never used twice, not even after an older copy of the file was put back.
        v["rev"] = json!(millis().max(now + 1));
        *all = std::mem::take(&mut v);
        Ok(rev_of(all))
    })?;
    Ok(Json(json!({ "ok": true, "rev": rev })))
}
fn routes(app: Shared) -> Router {
    let uploads = Router::new()
        .route("/api/files/upload", post(files::upload))
        .route("/api/hosts/{id}/files/upload", post(remote::upload))
        .route("/api/icons", post(icons::add))
        .layer(DefaultBodyLimit::disable());
    // Anyone can call these, so they take little.
    let door = Router::new()
        .route("/api/auth/setup", post(auth::setup))
        .route("/api/auth/setup/check", post(auth::setup_check))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/passkey", post(passkey::begin))
        .route("/api/auth/passkey/login", post(passkey::login))
        .layer(DefaultBodyLimit::max(16 * 1024));
    Router::new()
        .route("/api/public", get(public))
        .route("/api/health", get(|| async { Json(json!({ "status": "ok" })) }))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth", get(auth::info))
        .route("/api/auth/sessions/{id}", delete(auth::revoke))
        .route("/api/auth/password", post(auth::password))
        .route("/api/auth/totp", post(auth::totp_begin))
        .route("/api/auth/totp/enable", post(auth::totp_enable))
        .route("/api/auth/totp/disable", post(auth::totp_disable))
        .route("/api/me", get(people::me).put(people::me_save))
        .route("/api/me/picture", get(people::picture).post(people::picture_save).delete(people::picture_remove))
        .route("/api/people", get(people::list).post(people::add))
        .route("/api/people/{id}", post(people::edit).delete(people::remove))
        .route("/api/people/{id}/picture", get(people::picture_of))
        .route("/api/prefs", get(prefs).put(prefs_save))
        .route("/api/scenes", get(scene::scenes))
        .route("/api/scene/{id}", get(scene::scene))
        .route("/api/pictures", get(scene::pictures).post(scene::add))
        .route("/api/pictures/{id}", get(scene::picture).delete(scene::remove))
        .route("/api/icons", get(icons::list))
        .route("/api/icons/{id}", post(icons::dress).delete(icons::remove))
        .route("/api/icons/{id}/find", get(icons::find))
        .route("/api/icons/{id}/{n}", get(icons::picture))
        .route("/api/activity", get(activity))
        .route("/api/info", get(system::info))
        .route("/api/steps", get(system::steps))
        .route("/api/metrics", get(metrics::get))
        .route("/api/metrics/{span}", get(metrics::history))
        .route("/api/processes", get(metrics::processes).post(metrics::kill))
        .route("/api/alerts", get(system::alerts))
        .route("/api/check", get(system::check))
        .route("/api/services", get(system::services).post(system::service_act))
        .route("/api/logs", get(system::logs))
        .route("/api/updates", get(system::updates).post(system::update_act))
        .route("/api/machine", get(machine::get).post(machine::set))
        .route("/api/power", post(machine::power))
        .route("/api/network", get(system::network).post(system::firewall))
        .route("/api/cron", get(system::cron).put(system::cron_save))
        .route("/api/files", get(files::list).post(files::op))
        .route("/api/files/search", get(files::search))
        .route("/api/files/raw", get(files::raw))
        .route("/api/files/text", get(files::text).put(files::save))
        .route("/api/files/trash", get(files::trash))
        .route("/api/terminals", get(term::list).post(term::open))
        .route("/api/terminals/{id}", delete(term::close))
        .route("/api/terminals/{id}/ws", get(term::attach))
        .route("/api/jobs", get(jobs::list))
        .route("/api/jobs/{id}", get(jobs::get).delete(jobs::cancel))
        .route("/api/containers", get(docker::list).post(docker::act))
        .route("/api/containers/stats", get(docker::stats))
        .route("/api/containers/{name}/logs", get(docker::logs))
        .route("/api/images", get(docker::images).delete(docker::prune))
        .route("/api/store", get(store::store))
        .route("/api/apps", get(store::list).post(store::install))
        .route("/api/apps/custom", put(store::custom))
        .route("/api/apps/{id}", get(store::get).put(store::edit).post(store::act))
        .route("/api/apps/{id}/logs", get(store::logs))
        .route("/api/hosts", get(hosts::list).post(hosts::add))
        .route("/api/hosts/key", post(hosts::make_key))
        .route("/api/hosts/{id}", get(hosts::status).delete(hosts::remove))
        .route("/api/fleet", get(hosts::fleet))
        .route("/api/hosts/{id}/detail", get(hosts::detail).post(hosts::service))
        .route("/api/hosts/{id}/files", get(remote::list).post(remote::op))
        .route("/api/hosts/{id}/files/search", get(remote::search))
        .route("/api/hosts/{id}/files/raw", get(remote::raw))
        .route("/api/hosts/{id}/files/text", get(remote::text).put(remote::save))
        .route("/api/terminals/saved", get(term::saved))
        .route("/api/passkeys", get(passkey::list).post(passkey::begin_add).put(passkey::add))
        .route("/api/passkeys/{id}", delete(passkey::remove))
        .route("/api/messages", get(notify::list).post(notify::add).delete(notify::clear).put(notify::set_limits))
        .route("/api/messages/{id}", delete(notify::remove))
        .route("/api/backups", get(plan::list).post(plan::act).put(plan::add))
        .route("/api/backups/{id}", delete(plan::remove))
        .route("/api/users", get(admin::users).post(admin::user_act))
        .route("/api/keys", get(admin::keys).post(admin::key_act))
        .route("/api/domains", get(admin::domains).post(admin::cf_token))
        .route("/api/domains/{zone}", get(admin::records).post(admin::record_save))
        .route("/api/domains/{zone}/{id}", delete(admin::record_delete))
        .route("/api/certs", post(admin::cert_add).delete(admin::cert_remove))
        .route("/api/projects", get(deploy::list).post(deploy::save))
        .route("/api/projects/{id}", get(deploy::get).post(deploy::act))
        .route("/api/ai", get(ai::info).post(ai::save).put(ai::budget))
        .route("/api/ai/ask", post(ai::ask))
        .route("/api/ai/providers/{id}", get(ai::models).delete(ai::remove))
        .route("/api/ai/chats/{id}", get(ai::chat).delete(ai::forget))
        .route("/api/plugins", get(plugins::list).post(plugins::install))
        .route("/api/plugins/{id}", post(plugins::open).delete(plugins::remove))
        .route("/api/weather", get(panels::weather))
        .route("/api/news", get(panels::news))
        .route("/api/spend", get(panels::spend))
        .route("/api/devices", get(panels::device_list).post(panels::device_add))
        .route("/api/devices/{id}", delete(panels::device_remove))
        .route("/api/widget", get(panels::widget))
        .route("/p/{token}/~/files", get(plugins::listing))
        .route("/p/{token}/~/raw", get(plugins::raw))
        .route("/p/{token}/~/data", get(plugins::data).post(plugins::data_save))
        .route("/p/{token}/~/notify", post(plugins::message))
        .route("/p/{token}/~/call", post(plugins::call))
        .route("/p/{token}/{*path}", get(plugins::file))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .merge(uploads)
        .merge(door)
        .fallback(page::ui)
        .layer(middleware::from_fn_with_state(app.clone(), auth::guard))
        .layer(middleware::from_fn(page::finish))
        .with_state(app)
}

/// The address and port PraxelOS answers on.
fn listen() -> String {
    std::env::var("PRAXEL_LISTEN").map_or("127.0.0.1:7700".into(), |l| l.trim().into())
}
/// The address it was given and, if that one is out in the network, also this server itself: there
/// Tailscale, Cloudflare Tunnel and ssh hand over what comes through them.
struct Doors(TcpListener, Option<TcpListener>);
impl Doors {
    async fn open(listen: &str) -> std::io::Result<Self> {
        let main = TcpListener::bind(listen).await?;
        let at = main.local_addr()?;
        if at.ip().is_unspecified() || at.ip() == Ipv4Addr::LOCALHOST {
            return Ok(Self(main, None));
        }
        let near = TcpListener::bind((Ipv4Addr::LOCALHOST, at.port())).await;
        if let Err(e) = &near {
            eprintln!("praxel-os: tunnels cannot reach it, because 127.0.0.1:{} cannot be used: {e}", at.port());
        }
        Ok(Self(main, near.ok()))
    }
}
impl Listener for Doors {
    type Io = TcpStream;
    type Addr = SocketAddr;
    async fn accept(&mut self) -> (TcpStream, SocketAddr) {
        match &mut self.1 {
            Some(near) => tokio::select! { x = Listener::accept(&mut self.0) => x, x = Listener::accept(near) => x },
            None => Listener::accept(&mut self.0).await,
        }
    }
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.0.local_addr()
    }
}
fn fatal(msg: String) -> ! {
    eprintln!("praxel-os: {msg}");
    std::process::exit(1)
}
fn main() {
    let dir = PathBuf::from(std::env::var("PRAXEL_DATA").unwrap_or_else(|_| "/var/lib/praxel-os".into()));
    // ssh asks for a stored password this way.
    if let Ok(id) = std::env::var("PRAXEL_ASK") {
        std::process::exit(hosts::askpass(&dir, &id, &std::env::args().nth(1).unwrap_or_default()));
    }
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("--version") => return println!("praxel-os {}", env!("CARGO_PKG_VERSION")),
        Some("setup-code") => {
            return match std::fs::read_to_string(dir.join("setup-code")) {
                Ok(c) => println!("{}", c.trim()),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    println!("Only root and PraxelOS itself may read the setup code. Put sudo in front of this.")
                }
                Err(_) => println!("No setup code: this PraxelOS is already set up."),
            }
        }
        // Lost password: run on the server itself, then restart the service.
        Some("reset-login") => {
            for f in ["auth.json", "sessions.json", "passkeys.json"] {
                match std::fs::remove_file(dir.join(f)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        fatal(format!("the sign-in could not be removed: {e}. Put sudo in front of this"))
                    }
                    _ => {}
                }
            }
            return println!("Sign-in removed. Restart praxel-os, then run: praxel-os setup-code");
        }
        Some(_) => return println!("Usage: praxel-os [setup-code | reset-login | --version]"),
    }
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap_or_else(|e| fatal(e.to_string()))
        .block_on(serve(dir));
}
async fn serve(dir: PathBuf) {
    // No other account gets past this folder, whatever the files inside allow.
    for d in ["", "apps", "backups", "catalog", "trash", "plugins", "pictures", "icons", "people"] {
        std::fs::create_dir_all(dir.join(d))
            .unwrap_or_else(|e| fatal(format!("cannot use {}: {e}", dir.join(d).display())));
    }
    let _ = std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    scene::move_old(&dir);
    icons::tidy(&dir);
    if let Err(e) = vault::key_file(&dir) {
        eprintln!("praxel-os: the key for stored passwords could not be made: {}", e.1);
    }
    let listen = listen();
    let app: Shared = Arc::new(App {
        auth: Mutex::new(auth::Auth::load(&dir)),
        hashing: tokio::sync::Semaphore::new(1),
        jobs: Mutex::default(),
        metrics: Mutex::default(),
        terms: Mutex::default(),
        info: OnceLock::new(),
        fleet: Mutex::default(),
        inbox: Mutex::default(),
        projects: Mutex::default(),
        usage: Mutex::default(),
        agent: Default::default(),
        agent_pid: Mutex::default(),
        challenges: Mutex::default(),
        passes: Mutex::default(),
        cache: Mutex::default(),
        log: Mutex::new(()),
        dir,
    });
    let f = app.dir.join("setup-code");
    if !app.auth.lock().needs_setup() {
        // Left over when a folder from another server was unpacked here.
        let _ = std::fs::remove_file(&f);
    } else {
        if !f.exists() {
            write_atomic(&f, random_hex(6).as_bytes()).unwrap_or_else(|e| fatal(e.to_string()));
        }
        println!("Not set up yet. Get the setup code on this server with: praxel-os setup-code");
    }
    jobs::remember(&app);
    forever(&app, metrics::sampler);
    forever(&app, notify::watcher);
    forever(&app, plan::keeper);
    forever(&app, admin::cert_watcher);
    let doors = Doors::open(&listen).await.unwrap_or_else(|e| fatal(format!("cannot listen on {listen}: {e}")));
    println!("PraxelOS {} is ready on http://{listen}", env!("CARGO_PKG_VERSION"));
    let stop = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    };
    tokio::spawn(jobs::recover(app.clone()));
    let (last, second) = (app.clone(), std::time::Duration::from_secs(1));
    let asked = Arc::new(tokio::sync::Notify::new());
    let ask = asked.clone();
    let serve = axum::serve(doors, routes(app).into_make_service()).with_graceful_shutdown(async move {
        stop.await;
        ask.notify_one();
    });
    // Open terminals would otherwise hold it here forever.
    let late = async {
        asked.notified().await;
        tokio::time::sleep(2 * second).await;
    };
    tokio::select! { _ = serve => {}, _ = late => {} }
    // A copy or an update gets time to finish. systemd waits for 90 seconds.
    for _ in 0..80 {
        if jobs::busy(&last).is_none() {
            break;
        }
        tokio::time::sleep(second).await;
    }
    let agent = *last.agent_pid.lock();
    if let Some(p) = agent {
        unsafe { libc::kill(p as i32, libc::SIGTERM) };
    }
    files::tidy();
    // Not by returning: that would kill what is still at work.
    std::process::exit(0);
}
