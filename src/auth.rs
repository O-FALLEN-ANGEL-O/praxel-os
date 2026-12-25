//! Signing in: Argon2 passwords, optional authenticator codes, server-side sessions,
//! throttling, and the request guard every API call passes through.
use crate::{
    people::{self, Me, Person, Role, Who, OWNER},
    util::*,
    vault, Shared,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, path::Path as FsPath, sync::OnceLock};

const COOKIE: &str = "praxel_session";
const MAX_AGE: u64 = 30 * 86400;
const IDLE: u64 = 7 * 86400;
const MIN_PASSWORD: usize = 12;

#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    pub created: u64,
    pub seen: u64,
    pub agent: String,
    /// Hash of the half that only the page knows.
    #[serde(default)]
    key: String,
    /// Whose it is. The folder it lies in says so.
    #[serde(skip)]
    who: String,
}
#[derive(Default)]
struct Throttle {
    fails: u32,
    until: u64,
    last: u64,
}
pub struct Auth {
    /// The owner first, once there is one.
    pub people: Vec<Person>,
    /// Keyed by SHA-256 of the cookie, so a leaked sessions file cannot be replayed.
    sessions: HashMap<String, Session>,
    throttle: HashMap<String, Throttle>,
    /// By person.
    pending_totp: HashMap<String, String>,
    last_step: HashMap<String, u64>,
    dir: std::path::PathBuf,
}
/// Nobody's password. Checking it takes as long as checking a real one.
const NOBODY: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$cHJheGVsb3MgcHJheGVsbw$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

impl Auth {
    pub fn load(dir: &FsPath) -> Self {
        DEVICE_KEY.get_or_init(|| {
            vault::get(dir, "devices").unwrap_or_else(|| {
                let k = random_hex(32);
                let _ = vault::put(dir, "devices", &k); // without it, every browser is a new one after a restart
                k
            })
        });
        let (people, mut sessions) = (people::load(dir), HashMap::new());
        for p in &people {
            let own: HashMap<String, Session> =
                read_json(&people::home(dir, &p.id).join("sessions.json")).unwrap_or_default();
            sessions.extend(own.into_iter().map(|(k, s)| (k, Session { who: p.id.clone(), ..s })));
        }
        let mut a = Auth {
            people,
            sessions,
            throttle: HashMap::new(),
            pending_totp: HashMap::new(),
            last_step: HashMap::new(),
            dir: dir.into(),
        };
        a.prune();
        a
    }
    pub fn needs_setup(&self) -> bool {
        self.person(OWNER).is_err()
    }
    pub fn several(&self) -> bool {
        self.people.len() > 1
    }
    pub fn person(&self, id: &str) -> Res<&Person> {
        self.people.iter().find(|p| p.id == id).ok_or_else(|| not_found("That person is not here any more"))
    }
    /// Changes someone here and on the disk. Nothing happens when `f` refuses.
    pub fn change(&mut self, id: &str, f: impl FnOnce(&mut Person) -> Res<()>) -> Res<Person> {
        let old = self.person(id)?;
        let mut p = old.clone();
        f(&mut p)?;
        p.rev += 1;
        people::keep(&self.dir, Some(old), &p)?;
        self.people.iter_mut().filter(|x| x.id == id).for_each(|x| *x = p.clone());
        Ok(p)
    }
    /// How many devices someone is signed in on, and when one of them was last heard of.
    pub fn devices(&self, id: &str) -> (usize, u64) {
        let t = now();
        let own = || self.sessions.values().filter(|s| s.who == id && t < s.created + MAX_AGE && t < s.seen + IDLE);
        (own().count(), own().map(|s| s.seen).max().unwrap_or(0))
    }
    /// Every device of this person, except the one that asked.
    pub fn sign_out(&mut self, id: &str, but: Option<&str>) {
        self.sessions.retain(|k, s| s.who != id || but == Some(k.as_str()));
        self.save_sessions(id);
    }
    fn prune(&mut self) {
        let t = now();
        self.sessions.retain(|_, s| t < s.created + MAX_AGE && t < s.seen + IDLE);
        self.throttle.retain(|_, x| t < x.last + 3600);
    }
    fn save_sessions(&self, who: &str) {
        let own: HashMap<_, _> = self.sessions.iter().filter(|(_, s)| s.who == who).collect();
        let own = serde_json::to_vec_pretty(&own).unwrap_or_default();
        let _ = write_atomic(&people::home(&self.dir, who).join("sessions.json"), &own);
    }
    /// Both halves must fit: the cookie, and the key the page adds to each request.
    fn check(&mut self, token: &str, key: &str) -> Option<(String, Who)> {
        let id = digest(token);
        let t = now();
        let s = self.sessions.get_mut(&id)?;
        if t >= s.created + MAX_AGE || t >= s.seen + IDLE {
            self.sessions.remove(&id);
            return None;
        }
        if !same(&s.key, &digest(key)) {
            return None;
        }
        let (who, late) = (s.who.clone(), t > s.seen + 300);
        if late {
            s.seen = t;
            self.save_sessions(&who);
        }
        let p = self.person(&who).ok().filter(|p| !p.blocked)?;
        Some((id, Who::new(&self.dir, p)))
    }
    /// For what stays open after its request: terminals and the frames of add-ons. Guests have neither, so both end
    /// for someone who becomes one.
    pub fn alive(&self, id: &str) -> bool {
        let t = now();
        let s = self.sessions.get(id).filter(|s| t < s.created + MAX_AGE && t < s.seen + IDLE);
        s.and_then(|s| self.person(&s.who).ok()).is_some_and(|p| p.role != Role::Guest && !p.fresh && !p.blocked)
    }
    fn wait_for(&self, key: &str) -> u64 {
        self.throttle.get(key).map_or(0, |t| t.until.saturating_sub(now()))
    }
    /// Five free tries, then 30 s doubling to 15 minutes.
    fn fail(&mut self, key: &str, free: u32) {
        let t = now();
        let e = self.throttle.entry(key.into()).or_default();
        if t > e.last + 3600 {
            e.fails = 0;
        }
        e.fails += 1;
        e.last = t;
        if e.fails >= free {
            e.until = t + (30u64 << (e.fails - free).min(5)).min(900);
        }
    }
    /// Returns the cookie and the page's key.
    fn start(&mut self, who: &str, agent: &str) -> (String, String) {
        self.prune();
        let (token, key, t) = (random_hex(32), random_hex(16), now());
        let agent = agent.chars().take(160).collect();
        let s = Session { created: t, seen: t, agent, key: digest(&key), who: who.into() };
        self.sessions.insert(digest(&token), s);
        self.save_sessions(who);
        // Written down for the list of people. It is no change, and trouble with it keeps nobody out.
        if let Some(p) = self.people.iter_mut().find(|p| p.id == who && who != OWNER) {
            p.seen = t;
            let _ = people::keep(&self.dir, None, p);
        }
        (token, key)
    }
}

fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}
pub fn hash_password(pw: &str) -> Res<String> {
    if pw.chars().count() < MIN_PASSWORD {
        return Err(bad(format!("Use at least {MIN_PASSWORD} characters")));
    }
    if pw.len() > 512 {
        return Err(bad("That password is too long"));
    }
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| bad(e.to_string()))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| bad(e.to_string()))?;
    Argon2::default().hash_password(pw.as_bytes(), &salt).map(|h| h.to_string()).map_err(|e| bad(e.to_string()))
}
fn verify(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
}
async fn verify_slow(pw: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || verify(&pw, &hash)).await.unwrap_or(false)
}

// ---- Authenticator codes (RFC 6238: SHA-1, 30 seconds, 6 digits) ----
const B32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
fn b32_encode(data: &[u8]) -> String {
    let (mut out, mut buf, mut bits) = (String::new(), 0u32, 0);
    for b in data {
        buf = (buf << 8) | *b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(B32[((buf >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(B32[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}
fn b32_decode(s: &str) -> Vec<u8> {
    let (mut out, mut buf, mut bits) = (vec![], 0u32, 0);
    for v in s.bytes().filter_map(|c| B32.iter().position(|x| *x == c)) {
        buf = (buf << 5) | v as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    out
}
fn totp(secret: &[u8], step: u64) -> String {
    let mut mac = Hmac::<sha1::Sha1>::new_from_slice(secret).expect("any key length works");
    mac.update(&step.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let o = (h[19] & 15) as usize;
    let n = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    format!("{:06}", n % 1_000_000)
}
/// The matching time step, allowing one step of clock drift each way.
fn totp_step(secret: &str, code: &str) -> Option<u64> {
    let key = b32_decode(secret);
    let step = now() / 30;
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    (step - 1..=step + 1).find(|s| same(&totp(&key, *s), &code))
}
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

// ---- Request guard ----
/// All of them: another site on the same domain can add a false one, which must not sign you out.
fn cookies<'a>(h: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .filter(move |(k, _)| *k == name)
        .map(|(_, v)| v)
}
/// A browser sends the cookie to every port of this server, so an app you installed sees it too.
/// It never sees this key: the page keeps it for its own address and adds it to each request,
/// as a header, or as `k` for pictures, downloads and sockets.
fn page_key(req: &Request) -> &str {
    let head = req.headers().get("x-praxel").and_then(|v| v.to_str().ok());
    head.or_else(|| req.uri().query()?.split('&').find_map(|p| p.strip_prefix("k="))).unwrap_or("")
}
/// Browsers always send Origin on WebSockets and cross-site writes.
fn same_origin(h: &HeaderMap) -> bool {
    let (Some(o), Some(host)) = (h.get(header::ORIGIN), h.get(header::HOST)) else {
        return false;
    };
    let (Ok(o), Ok(host)) = (o.to_str(), host.to_str()) else { return false };
    o.split_once("://").is_some_and(|(_, rest)| rest.eq_ignore_ascii_case(host))
}
fn client(h: &HeaderMap) -> String {
    h.get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(45).collect())
        .unwrap_or_else(|| "direct".into())
}

pub async fn guard(State(app): State<Shared>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if !path.starts_with("/api/") {
        return next.run(req).await;
    }
    let h = req.headers();
    let ws = h.contains_key(header::UPGRADE);
    let write = !matches!(*req.method(), Method::GET | Method::HEAD);
    if (ws && !same_origin(h))
        || (write && (!h.contains_key("x-praxel") || (h.contains_key(header::ORIGIN) && !same_origin(h))))
    {
        return ApiError(StatusCode::FORBIDDEN, "Request blocked: wrong origin".into()).into_response();
    }
    let open = matches!(
        path.as_str(),
        "/api/public"
            | "/api/health"
            | "/api/auth/login"
            | "/api/auth/setup"
            | "/api/auth/setup/check"
            | "/api/auth/passkey"
            | "/api/auth/passkey/login"
    ) || (!write && path.starts_with("/api/scene/"));
    let device = path == "/api/widget" && !write && crate::panels::device_ok(&app, h);
    let found = cookies(h, COOKIE).find_map(|t| app.auth.lock().check(t, page_key(&req)));
    let mut by = None;
    match found {
        Some((id, who)) => {
            if let Some(no) = who.refused(req.method(), &path).filter(|_| !open && !device) {
                return no.into_response();
            }
            by = Some(if who.name.is_empty() { "Owner".into() } else { who.name.clone() });
            req.extensions_mut().insert(SessionId(id));
            req.extensions_mut().insert(who);
        }
        None if open || device => {}
        None => return ApiError(StatusCode::UNAUTHORIZED, "Sign in to continue".into()).into_response(),
    }
    let mut res = BY.scope(by, next.run(req)).await;
    res.headers_mut().entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    res
}
#[derive(Clone)]
pub struct SessionId(pub String);
tokio::task_local! {
    /// Whose request is being worked on, for the activity log.
    pub static BY: Option<String>;
}

fn set_cookie(h: &HeaderMap, token: &str, age: u64) -> [(header::HeaderName, String); 1] {
    cookie(h, COOKIE, "/", token, age)
}
fn cookie(h: &HeaderMap, name: &str, path: &str, value: &str, age: u64) -> [(header::HeaderName, String); 1] {
    let https = h.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let secure = if https { "; Secure" } else { "" };
    [(header::SET_COOKIE, format!("{name}={value}; Path={path}; HttpOnly; SameSite=Strict; Max-Age={age}{secure}"))]
}

// A browser that was let in before carries a name of its own. It opens nothing. Its wrong tries are counted apart from
// everybody else's, so strangers who guess lock out strangers, and nobody who lives here.
/// The cookie, with the person behind it: several of them may share a browser.
const DEVICE: &str = "praxel_device_";
/// Signs those names. It is kept with the other secrets.
static DEVICE_KEY: OnceLock<String> = OnceLock::new();
/// The password and the second step are in it as well. A new one ends every name that was given out before, so nobody
/// can collect names while a password has leaked and go on guessing with them later.
fn seal(p: &Person, name: &str) -> Option<Hmac<Sha256>> {
    let mut m = Hmac::<Sha256>::new_from_slice(DEVICE_KEY.get()?.as_bytes()).ok()?;
    m.update(format!("{}.{name}.{}.{}", p.id, p.hash, p.totp.as_deref().unwrap_or("")).as_bytes());
    Some(m)
}
/// The name of this browser, if it was this person who signed in with it.
fn known(h: &HeaderMap, p: &Person) -> Option<String> {
    let mine = format!("{DEVICE}{}", p.id);
    let name = cookies(h, &mine).find_map(|v| {
        let (name, sign) = v.split_once('.')?;
        seal(p, name)?.verify_slice(&vault::unhex(sign)?).is_ok().then(|| name.to_owned())
    });
    name
}
/// Gives it one, or the same for another year.
fn remember(h: &HeaderMap, p: &Person, r: &mut Response) {
    let name = known(h, p).unwrap_or_else(|| random_hex(16));
    let Some(s) = seal(p, &name) else { return };
    let value = format!("{name}.{}", hex(&s.finalize().into_bytes()));
    let [(k, v)] = cookie(h, &format!("{DEVICE}{}", p.id), "/api/auth", &value, 365 * 86400);
    if let Ok(v) = HeaderValue::from_str(&v) {
        r.headers_mut().append(k, v);
    }
}
/// "Done", for the browser in which somebody has just changed how they sign in.
fn changed(h: &HeaderMap, p: &Person) -> Res<Response> {
    let mut r = Json(json!({ "ok": true })).into_response();
    remember(h, p, &mut r);
    Ok(r)
}
fn agent(h: &HeaderMap) -> &str {
    h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("Unknown device")
}

// ---- Handlers ----
#[derive(Deserialize)]
pub struct Setup {
    code: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    face: String,
}
fn right_code(app: &Shared, code: &str) -> Res<()> {
    let mut a = app.auth.lock();
    if !a.needs_setup() {
        return Err(conflict("PraxelOS is already set up"));
    }
    let wait = a.wait_for("setup");
    if wait > 0 {
        return Err(too_many(wait));
    }
    let real = std::fs::read_to_string(app.dir.join("setup-code")).unwrap_or_default();
    if real.trim().is_empty() || !same(real.trim(), &code.trim().to_lowercase()) {
        a.fail("setup", 5);
        return Err(ApiError(StatusCode::FORBIDDEN, "That setup code is not right".into()));
    }
    Ok(())
}
/// The first page asks for the code before anything else, so that nobody fills in the rest for nothing.
pub async fn setup_check(State(app): State<Shared>, Json(b): Json<Setup>) -> Res<Json<Value>> {
    right_code(&app, &b.code)?;
    Ok(Json(json!({ "ok": true })))
}
pub async fn setup(State(app): State<Shared>, h: HeaderMap, Json(b): Json<Setup>) -> Res<Response> {
    right_code(&app, &b.code)?;
    let face = people::drawn(&b.face)?;
    let hash = hash_password(&b.password)?;
    let (who, (token, key)) = {
        let mut a = app.auth.lock();
        if !a.needs_setup() {
            return Err(conflict("PraxelOS is already set up"));
        }
        // After "reset-login" the name from before is still there.
        let was = read_json::<Value>(&app.dir.join("profile.json")).unwrap_or_default();
        let old = |k: &str| was[k].as_str().unwrap_or("").to_string();
        let (name, face) = if b.name.is_empty() && b.face.is_empty() {
            (old("name"), old("face"))
        } else {
            (people::free_name(&a.people, OWNER, &b.name)?, face)
        };
        let p = people::owner(name, face, hash, None, now());
        people::keep(&app.dir, None, &p)?;
        a.people.insert(0, p.clone());
        (p, a.start(OWNER, agent(&h)))
    };
    let _ = std::fs::remove_file(app.dir.join("setup-code"));
    app.audit("setup", "Owner account created");
    let mut r = (set_cookie(&h, &token, MAX_AGE), Json(json!({ "ok": true, "key": key }))).into_response();
    remember(&h, &who, &mut r);
    Ok(r)
}

#[derive(Deserialize)]
pub struct Login {
    password: String,
    #[serde(default)]
    code: String,
    /// The id this device remembers, or a name as it was typed. Without it: the owner.
    #[serde(default)]
    who: String,
}
fn too_many(wait: u64) -> ApiError {
    ApiError(StatusCode::TOO_MANY_REQUESTS, format!("Too many attempts. Try again in {wait} seconds"))
}
pub async fn login(State(app): State<Shared>, h: HeaderMap, Json(b): Json<Login>) -> Res<Response> {
    // Tries count for the name as it was typed, whether anybody has it or not. So a locked name tells nothing either.
    let name = people::plain_name(&b.who).to_lowercase();
    // One try at a time, each counted before the next begins, so a hundred at once gain nothing.
    // It also keeps the 19 MB that each check takes from adding up.
    let _one = app.hashing.acquire().await;
    let (person, tries) = {
        let a = app.auth.lock();
        if a.needs_setup() {
            return Err(conflict("Finish setup first"));
        }
        let id = if name.is_empty() { OWNER } else { &name };
        let same = |p: &&Person| p.id == id || p.name.to_lowercase() == name;
        let person = a.people.iter().find(|p| p.id == id).or_else(|| a.people.iter().find(same)).cloned();
        // They count for the address as well. Otherwise one stranger with many names would soon lock out everybody.
        let tries = match person.as_ref().and_then(|p| known(&h, p)) {
            Some(d) => vec![(format!("device {d}"), 5)],
            None => vec![
                (format!("{}/{name}", client(&h)), 5),
                (format!("from {}", client(&h)), 15),
                ("everyone".into(), 40),
            ],
        };
        let wait = tries.iter().map(|(k, _)| a.wait_for(k)).max().unwrap_or(0);
        if wait > 0 {
            return Err(too_many(wait));
        }
        (person, tries)
    };
    let hash = person.as_ref().map_or(NOBODY.into(), |p| p.hash.clone());
    let good = b.password.len() <= 512 && verify_slow(b.password, hash).await;
    let person = person.filter(|_| good);
    if let Some(p) = &person {
        if p.blocked {
            return Err(locked());
        }
        if p.totp.is_some() && b.code.trim().is_empty() {
            return Ok(Json(json!({ "ok": false, "code_required": true })).into_response());
        }
    }
    let mut a = app.auth.lock();
    // While the password was checked, this account may have got another one, been locked or gone.
    let same = |p: &Person, n: &Person| (&p.hash, &p.totp) == (&n.hash, &n.totp) && !n.blocked;
    let person = person.filter(|p| a.person(&p.id).is_ok_and(|n| same(p, n)));
    let step = person.as_ref().and_then(|p| p.totp.as_ref()).map(|s| totp_step(s, &b.code));
    // A code works once: the same time step cannot be used again.
    let last = person.as_ref().and_then(|p| a.last_step.get(&p.id)).copied().unwrap_or(0);
    let Some(p) = person.filter(|_| step.is_none_or(|s| s.is_some_and(|s| s > last))) else {
        for (k, free) in &tries {
            a.fail(k, *free);
        }
        drop(a);
        app.audit("login-failed", &client(&h));
        let what = if name.is_empty() { "Incorrect password or code" } else { "Incorrect name, password or code" };
        return Err(ApiError(StatusCode::UNAUTHORIZED, what.into()));
    };
    if let Some(Some(s)) = step {
        a.last_step.insert(p.id.clone(), s);
    }
    // Not all of them for guests: one could sign in again and again to go on guessing the password of someone else.
    let clear = if p.role == Role::Guest { 1 } else { tries.len() };
    for (k, _) in &tries[..clear] {
        a.throttle.remove(k);
    }
    Ok(let_in(&app, a, &h, &p, agent(&h)))
}
fn locked() -> ApiError {
    ApiError(StatusCode::FORBIDDEN, "This account is locked. Ask whoever looks after this server".into())
}
fn let_in(app: &Shared, mut a: std::sync::MutexGuard<Auth>, h: &HeaderMap, p: &Person, how: &str) -> Response {
    let (token, key) = a.start(&p.id, agent(h));
    drop(a);
    app.audit_by(Some(&p.name).filter(|n| !n.is_empty()).map(|n| n.as_str()), "login", how);
    let mut r = (set_cookie(h, &token, MAX_AGE), Json(json!({ "ok": true, "key": key }))).into_response();
    remember(h, p, &mut r);
    r
}
/// A signature cannot be guessed, so wrong passkeys lock nobody out: yours still opens the door while
/// a stranger is guessing passwords. Only the first few an hour are written down.
pub fn wrong_passkey(app: &Shared, h: &HeaderMap) {
    let n = {
        let mut a = app.auth.lock();
        a.fail("passkey", u32::MAX);
        a.throttle.get("passkey").map_or(0, |t| t.fails)
    };
    if n <= 20 {
        app.audit("login-failed", &format!("{} with a passkey", client(h)));
    }
}
pub fn enter(app: &Shared, h: &HeaderMap, id: &str) -> Res<Response> {
    let a = app.auth.lock();
    let p = a.person(id)?.clone();
    if p.blocked {
        return Err(locked());
    }
    Ok(let_in(app, a, h, &p, &format!("{} with a passkey", agent(h))))
}
type Here = axum::Extension<SessionId>;
pub async fn logout(State(app): State<Shared>, me: Here, who: Me, h: HeaderMap) -> Response {
    let mut a = app.auth.lock();
    a.sessions.remove(&me.0 .0);
    a.save_sessions(&who.id);
    (set_cookie(&h, "", 0), Json(json!({ "ok": true }))).into_response()
}
pub async fn info(State(app): State<Shared>, me: Here, who: Me) -> Res<Json<Value>> {
    let a = app.auth.lock();
    let mut list: Vec<_> = a
        .sessions
        .iter()
        .filter(|(_, s)| s.who == who.id)
        .map(|(id, s)| {
            json!({ "id": &id[..16], "agent": s.agent, "created": s.created, "seen": s.seen,
                    "current": *id == me.0 .0 })
        })
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s["seen"].as_u64()));
    Ok(Json(json!({ "sessions": list, "totp": a.person(&who.id)?.totp.is_some() })))
}
pub async fn revoke(State(app): State<Shared>, who: Me, Path(id): Path<String>) -> Res<Json<Value>> {
    if id.len() != 16 {
        return Err(bad("Unknown device"));
    }
    let mut a = app.auth.lock();
    a.sessions.retain(|k, s| s.who != who.id || !k.starts_with(&id));
    a.save_sessions(&who.id);
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Change {
    current: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    code: String,
}
/// Security changes ask for the password again, and are throttled like a login.
pub async fn confirm(app: &Shared, who: &Who, current: String) -> Res<Person> {
    let _one = app.hashing.acquire().await;
    let door = format!("confirm/{}", who.id);
    let p = {
        let a = app.auth.lock();
        let wait = a.wait_for(&door);
        if wait > 0 {
            return Err(too_many(wait));
        }
        a.person(&who.id)?.clone()
    };
    if !verify_slow(current, p.hash.clone()).await {
        app.auth.lock().fail(&door, 5);
        return Err(ApiError(StatusCode::FORBIDDEN, "Your current password is not right".into()));
    }
    Ok(p)
}
/// Changes the sign-in of someone who just gave their password. When that password was changed at the same moment on
/// another device, it opens nothing any more, and nothing here may bring it back.
fn save(a: &mut Auth, seen: &Person, f: impl FnOnce(&mut Person)) -> Res<()> {
    a.change(&seen.id, |p| {
        if p.hash != seen.hash {
            return Err(conflict("The password was changed at the same moment. Use the new one"));
        }
        f(p);
        Ok(())
    })?;
    Ok(())
}
pub async fn password(
    State(app): State<Shared>,
    me: Here,
    who: Me,
    h: HeaderMap,
    Json(b): Json<Change>,
) -> Res<Response> {
    if who.fresh && b.current == b.password {
        return Err(bad("Choose a new password, one that nobody else knows"));
    }
    let seen = confirm(&app, &who, b.current).await?;
    let hash = hash_password(&b.password)?;
    let mut a = app.auth.lock();
    save(&mut a, &seen, |p| (p.hash, p.fresh) = (hash, false))?;
    a.sign_out(&who.id, Some(&me.0 .0));
    let p = a.person(&who.id)?.clone();
    drop(a);
    app.audit("password", "Password changed; other devices signed out");
    changed(&h, &p)
}
pub async fn totp_begin(State(app): State<Shared>, who: Me) -> Res<Json<Value>> {
    let mut key = [0u8; 20];
    getrandom::fill(&mut key).map_err(|e| bad(e.to_string()))?;
    let secret = b32_encode(&key);
    app.auth.lock().pending_totp.insert(who.id.clone(), secret.clone());
    // Each server and person under a name of their own: an authenticator app may put a second entry of the same name in
    // place of the first.
    let plain = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || "-.".contains(*c)).collect::<String>();
    let mut name = plain(&host_name());
    if name.is_empty() {
        name = OWNER.into();
    }
    if who.id != OWNER {
        let own = plain(&who.name);
        name = format!("{name}-{}", if own.is_empty() { &who.id } else { &own });
    }
    let uri = format!("otpauth://totp/PraxelOS:{name}?secret={secret}&issuer=PraxelOS");
    Ok(Json(json!({ "secret": secret, "uri": uri })))
}
pub async fn totp_enable(State(app): State<Shared>, who: Me, h: HeaderMap, Json(b): Json<Change>) -> Res<Response> {
    let seen = confirm(&app, &who, b.current).await?;
    let mut a = app.auth.lock();
    let secret = a.pending_totp.get(&who.id).cloned().ok_or_else(|| bad("Start again to get a new key"))?;
    let step = totp_step(&secret, &b.code).ok_or_else(|| bad("That code is not right"))?;
    a.last_step.insert(who.id.clone(), step);
    save(&mut a, &seen, |p| p.totp = Some(secret))?;
    a.pending_totp.remove(&who.id);
    let p = a.person(&who.id)?.clone();
    drop(a);
    app.audit("2fa", "Two-step sign-in turned on");
    changed(&h, &p)
}
pub async fn totp_disable(State(app): State<Shared>, who: Me, h: HeaderMap, Json(b): Json<Change>) -> Res<Response> {
    let seen = confirm(&app, &who, b.current).await?;
    let p = {
        let mut a = app.auth.lock();
        save(&mut a, &seen, |p| p.totp = None)?;
        a.person(&who.id)?.clone()
    };
    app.audit("2fa", "Two-step sign-in turned off");
    changed(&h, &p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn totp_matches_rfc6238() {
        let k = b"12345678901234567890";
        assert_eq!(totp(k, 59 / 30), "287082");
        assert_eq!(totp(k, 1111111109 / 30), "081804");
        assert_eq!(totp(k, 20000000000 / 30), "353130");
    }
    #[test]
    fn base32_round_trip() {
        assert_eq!(b32_encode(b"12345678901234567890"), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(b32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"), b"12345678901234567890");
    }
    #[test]
    fn passwords() {
        assert!(hash_password("short").is_err());
        let h = hash_password("correct horse battery").unwrap();
        assert!(verify("correct horse battery", &h));
        assert!(!verify("wrong horse battery", &h));
    }
    #[test]
    fn origin_must_match_host() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, "os.example.com".parse().unwrap());
        assert!(!same_origin(&h));
        h.insert(header::ORIGIN, "https://os.example.com".parse().unwrap());
        assert!(same_origin(&h));
        h.insert(header::ORIGIN, "https://os.example.com.evil.test".parse().unwrap());
        assert!(!same_origin(&h));
    }
    #[test]
    fn a_browser_from_before() {
        DEVICE_KEY.get_or_init(|| random_hex(32));
        let me = people::owner("Mia".into(), String::new(), "hash one".into(), None, 1);
        let mut other = me.clone();
        other.id = "0123456789ab".into();
        let give = |h: &HeaderMap, p: &Person| {
            let mut r = "".into_response();
            remember(h, p, &mut r);
            r.headers()[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_owned()
        };
        let with = |c: String| {
            let mut h = HeaderMap::new();
            h.insert(header::COOKIE, c.parse().unwrap());
            h
        };
        let (one, two) = (give(&HeaderMap::new(), &me), give(&HeaderMap::new(), &other));
        assert!(known(&HeaderMap::new(), &me).is_none());
        let both = with(format!("a=b; {two}; {one}")); // they share this browser
        assert!(known(&both, &me).is_some_and(|n| one.contains(&n)));
        assert!(known(&both, &other).is_some_and(|n| two.contains(&n)));
        assert_eq!(give(&both, &me), one); // it keeps its name
        for x in [
            one[..one.len() - 2].to_owned(),
            two.replace("0123456789ab", OWNER),
            format!("{DEVICE}owner=x.00"),
            format!("{DEVICE}owner="),
        ] {
            assert!(known(&with(x), &me).is_none());
        }
        assert!(known(&with(one.replace(OWNER, "0123456789ab")), &other).is_none());
        // A new password or a new second step ends the names from before.
        let (mut new, mut code) = (me.clone(), me.clone());
        (new.hash, code.totp) = ("hash two".into(), Some("ABC".into()));
        assert!(known(&both, &new).is_none() && known(&both, &code).is_none());
    }
    #[test]
    fn nobody_takes_as_long_as_somebody() {
        let real = hash_password("correct horse battery").unwrap();
        let of = |h: &str| {
            let h = PasswordHash::new(h).unwrap();
            (h.algorithm.to_string(), h.version, h.params.to_string(), h.hash.unwrap().len())
        };
        assert_eq!(of(NOBODY), of(&real));
        assert!(!verify("", NOBODY));
    }
    #[test]
    fn everyone_has_their_own_devices() {
        let dir = std::env::temp_dir().join(format!("praxel-auth-{}", random_hex(4)));
        std::fs::create_dir_all(&dir).unwrap();
        let boss = people::owner("Meera".into(), "".into(), "h".into(), None, 1);
        people::keep(&dir, None, &boss).unwrap();
        people::keep(&dir, None, &Person { id: "a1".into(), name: "Noor".into(), role: Role::Guest, ..boss }).unwrap();
        let mut a = Auth::load(&dir);
        let ((t1, k1), (t2, k2)) = (a.start(OWNER, "one"), a.start("a1", "two"));
        // An older version reads the first file only, and there is nobody else in it.
        let first: HashMap<String, Session> = read_json(&dir.join("sessions.json")).unwrap();
        assert_eq!(first.keys().collect::<Vec<_>>(), [&digest(&t1)]);
        let mut a = Auth::load(&dir);
        let (id, who) = a.check(&t2, &k2).unwrap();
        assert_eq!((who.id.as_str(), who.role), ("a1", Role::Guest));
        assert!(!a.alive(&id) && a.alive(&digest(&t1)), "a guest has no terminals");
        assert!(a.check(&t2, &k1).is_none());
        a.sign_out("a1", None);
        assert!(a.check(&t2, &k2).is_none() && a.check(&t1, &k1).is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn throttle_kicks_in() {
        let mut a = Auth::load(FsPath::new("/nonexistent"));
        for _ in 0..4 {
            a.fail("x", 5);
        }
        assert_eq!(a.wait_for("x"), 0);
        a.fail("x", 5);
        assert!(a.wait_for("x") >= 29);
        assert_eq!(a.wait_for("y"), 0);
    }
}
