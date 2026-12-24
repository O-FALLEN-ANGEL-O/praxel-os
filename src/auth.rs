//! One owner account: Argon2 password, optional authenticator code, server-side
//! sessions, login throttling, and the request guard every API call passes through.
use crate::{util::*, App, Shared};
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
use std::{collections::HashMap, path::Path as FsPath};

const COOKIE: &str = "praxel_session";
const MAX_AGE: u64 = 30 * 86400;
const IDLE: u64 = 7 * 86400;
const MIN_PASSWORD: usize = 12;

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Account {
    pub hash: String,
    #[serde(default)]
    pub totp: Option<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Session {
    pub created: u64,
    pub seen: u64,
    pub agent: String,
    /// Hash of the half that only the page knows.
    #[serde(default)]
    key: String,
}
#[derive(Default)]
struct Throttle {
    fails: u32,
    until: u64,
    last: u64,
}
pub struct Auth {
    account: Option<Account>,
    /// Keyed by SHA-256 of the cookie, so a leaked sessions file cannot be replayed.
    sessions: HashMap<String, Session>,
    throttle: HashMap<String, Throttle>,
    pending_totp: Option<String>,
    last_step: u64,
    dir: std::path::PathBuf,
}

impl Auth {
    pub fn load(dir: &FsPath) -> Self {
        let mut a = Auth {
            account: read_json(&dir.join("auth.json")),
            sessions: read_json(&dir.join("sessions.json")).unwrap_or_default(),
            throttle: HashMap::new(),
            pending_totp: None,
            last_step: 0,
            dir: dir.into(),
        };
        a.prune();
        a
    }
    pub fn needs_setup(&self) -> bool {
        self.account.is_none()
    }
    /// Signing in takes a code besides the password.
    pub fn two_step(&self) -> bool {
        self.account.as_ref().is_some_and(|x| x.totp.is_some())
    }
    fn prune(&mut self) {
        let t = now();
        self.sessions.retain(|_, s| t < s.created + MAX_AGE && t < s.seen + IDLE);
        self.throttle.retain(|_, x| t < x.last + 3600);
    }
    fn save_sessions(&self) {
        let _ = write_json(&self.dir.join("sessions.json"), &self.sessions);
    }
    /// Both halves must fit: the cookie, and the key the page adds to each request.
    fn check(&mut self, token: &str, key: &str) -> Option<String> {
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
        if t > s.seen + 300 {
            s.seen = t;
            self.save_sessions();
        }
        Some(id)
    }
    /// For what stays open after its request: terminals and the frames of add-ons.
    pub fn alive(&self, id: &str) -> bool {
        let t = now();
        self.sessions.get(id).is_some_and(|s| t < s.created + MAX_AGE && t < s.seen + IDLE)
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
    fn start(&mut self, agent: &str) -> (String, String) {
        self.prune();
        let (token, key, t) = (random_hex(32), random_hex(16), now());
        let s = Session { created: t, seen: t, agent: agent.chars().take(160).collect(), key: digest(&key) };
        self.sessions.insert(digest(&token), s);
        self.save_sessions();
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
fn cookies(h: &HeaderMap) -> impl Iterator<Item = &str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .filter(|(k, _)| *k == COOKIE)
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
            | "/api/auth/passkey"
            | "/api/auth/passkey/login"
    ) || (!write && path.starts_with("/api/scene/"));
    let device = path == "/api/widget" && !write && crate::panels::device_ok(&app, h);
    let id = cookies(h).find_map(|t| app.auth.lock().check(t, page_key(&req)));
    match id {
        Some(id) => drop(req.extensions_mut().insert(SessionId(id))),
        None if open || device => {}
        None => return ApiError(StatusCode::UNAUTHORIZED, "Sign in to continue".into()).into_response(),
    }
    let mut res = next.run(req).await;
    res.headers_mut().entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    res
}
#[derive(Clone)]
pub struct SessionId(pub String);

fn set_cookie(h: &HeaderMap, token: &str, age: u64) -> [(header::HeaderName, String); 1] {
    let https = h.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let secure = if https { "; Secure" } else { "" };
    [(header::SET_COOKIE, format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}"))]
}
fn agent(h: &HeaderMap) -> &str {
    h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("Unknown device")
}

// ---- Handlers ----
#[derive(Deserialize)]
pub struct Setup {
    code: String,
    password: String,
}
pub async fn setup(State(app): State<Shared>, h: HeaderMap, Json(b): Json<Setup>) -> Res<Response> {
    let file = app.dir.join("setup-code");
    {
        let mut a = app.auth.lock();
        if !a.needs_setup() {
            return Err(conflict("PraxelOS is already set up"));
        }
        let wait = a.wait_for("setup");
        if wait > 0 {
            return Err(too_many(wait));
        }
        let code = std::fs::read_to_string(&file).unwrap_or_default();
        if code.trim().is_empty() || !same(code.trim(), &b.code.trim().to_lowercase()) {
            a.fail("setup", 5);
            return Err(ApiError(StatusCode::FORBIDDEN, "That setup code is not right".into()));
        }
    }
    let hash = hash_password(&b.password)?;
    let (token, key) = {
        let mut a = app.auth.lock();
        if !a.needs_setup() {
            return Err(conflict("PraxelOS is already set up"));
        }
        let acc = Account { hash, totp: None };
        write_json(&app.dir.join("auth.json"), &acc)?;
        a.account = Some(acc);
        a.start(agent(&h))
    };
    let _ = std::fs::remove_file(&file);
    app.audit("setup", "Owner account created");
    Ok((set_cookie(&h, &token, MAX_AGE), Json(json!({ "ok": true, "key": key }))).into_response())
}

#[derive(Deserialize)]
pub struct Login {
    password: String,
    #[serde(default)]
    code: String,
}
fn too_many(wait: u64) -> ApiError {
    ApiError(StatusCode::TOO_MANY_REQUESTS, format!("Too many attempts. Try again in {wait} seconds"))
}
pub async fn login(State(app): State<Shared>, h: HeaderMap, Json(b): Json<Login>) -> Res<Response> {
    let who = client(&h);
    // One try at a time, each counted before the next begins, so a hundred at once gain nothing.
    // It also keeps the 19 MB that each check takes from adding up.
    let _one = app.hashing.acquire().await;
    let acc = {
        let a = app.auth.lock();
        let wait = a.wait_for(&who).max(a.wait_for("everyone"));
        if wait > 0 {
            return Err(too_many(wait));
        }
        a.account.clone().ok_or_else(|| conflict("Finish setup first"))?
    };
    let good = b.password.len() <= 512 && verify_slow(b.password, acc.hash.clone()).await;
    if good && acc.totp.is_some() && b.code.trim().is_empty() {
        return Ok(Json(json!({ "ok": false, "code_required": true })).into_response());
    }
    let mut a = app.auth.lock();
    let step = acc.totp.as_ref().map(|s| totp_step(s, &b.code));
    // A code works once: the same time step cannot be used again.
    let code_ok = step.is_none_or(|s| s.is_some_and(|s| s > a.last_step));
    if !(good && code_ok) {
        a.fail(&who, 5);
        a.fail("everyone", 40);
        drop(a);
        app.audit("login-failed", &who);
        return Err(ApiError(StatusCode::UNAUTHORIZED, "Incorrect password or code".into()));
    }
    if let Some(Some(s)) = step {
        a.last_step = s;
    }
    a.throttle.remove(&who);
    a.throttle.remove("everyone");
    let (token, key) = a.start(agent(&h));
    drop(a);
    app.audit("login", agent(&h));
    Ok((set_cookie(&h, &token, MAX_AGE), Json(json!({ "ok": true, "key": key }))).into_response())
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
pub fn enter(app: &Shared, h: &HeaderMap) -> Response {
    let (token, key) = app.auth.lock().start(agent(h));
    app.audit("login", &format!("{} with a passkey", agent(h)));
    (set_cookie(h, &token, MAX_AGE), Json(json!({ "ok": true, "key": key }))).into_response()
}
type Me = axum::Extension<SessionId>;
pub async fn logout(State(app): State<Shared>, me: Me, h: HeaderMap) -> Response {
    let mut a = app.auth.lock();
    a.sessions.remove(&me.0 .0);
    a.save_sessions();
    (set_cookie(&h, "", 0), Json(json!({ "ok": true }))).into_response()
}
pub async fn info(State(app): State<Shared>, me: Me) -> Json<Value> {
    let a = app.auth.lock();
    let mut list: Vec<_> = a
        .sessions
        .iter()
        .map(|(id, s)| {
            json!({ "id": &id[..16], "agent": s.agent, "created": s.created, "seen": s.seen,
                    "current": *id == me.0 .0 })
        })
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s["seen"].as_u64()));
    Json(json!({ "sessions": list, "totp": a.two_step() }))
}
pub async fn revoke(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    if id.len() != 16 {
        return Err(bad("Unknown device"));
    }
    let mut a = app.auth.lock();
    a.sessions.retain(|k, _| !k.starts_with(&id));
    a.save_sessions();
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
pub async fn confirm(app: &Shared, current: String) -> Res<Account> {
    let _one = app.hashing.acquire().await;
    let acc = {
        let a = app.auth.lock();
        let wait = a.wait_for("confirm");
        if wait > 0 {
            return Err(too_many(wait));
        }
        a.account.clone().ok_or_else(|| conflict("Finish setup first"))?
    };
    if !verify_slow(current, acc.hash.clone()).await {
        app.auth.lock().fail("confirm", 5);
        return Err(ApiError(StatusCode::FORBIDDEN, "Your current password is not right".into()));
    }
    Ok(acc)
}
/// Changes the account for someone who just gave its password. When that password was changed at the same moment on
/// another device, it opens nothing any more, and nothing here may bring it back.
fn save(app: &App, a: &mut Auth, seen: &Account, f: impl FnOnce(&mut Account)) -> Res<()> {
    let now = a.account.clone().filter(|x| x.hash == seen.hash);
    let mut acc = now.ok_or_else(|| conflict("The password was changed at the same moment. Use the new one"))?;
    f(&mut acc);
    write_json(&app.dir.join("auth.json"), &acc)?;
    a.account = Some(acc);
    Ok(())
}
pub async fn password(State(app): State<Shared>, me: Me, Json(b): Json<Change>) -> Res<Json<Value>> {
    let seen = confirm(&app, b.current).await?;
    let hash = hash_password(&b.password)?;
    let mut a = app.auth.lock();
    save(&app, &mut a, &seen, |x| x.hash = hash)?;
    a.sessions.retain(|k, _| *k == me.0 .0);
    a.save_sessions();
    drop(a);
    app.audit("password", "Password changed; other devices signed out");
    Ok(Json(json!({ "ok": true })))
}
pub async fn totp_begin(State(app): State<Shared>) -> Res<Json<Value>> {
    let mut key = [0u8; 20];
    getrandom::fill(&mut key).map_err(|e| bad(e.to_string()))?;
    let secret = b32_encode(&key);
    app.auth.lock().pending_totp = Some(secret.clone());
    // Each server under its own name: an authenticator app may put a second entry of the same name in place of the first.
    let name: String = host_name().chars().filter(|c| c.is_ascii_alphanumeric() || "-.".contains(*c)).collect();
    let name = if name.is_empty() { "owner" } else { &name };
    let uri = format!("otpauth://totp/PraxelOS:{name}?secret={secret}&issuer=PraxelOS");
    Ok(Json(json!({ "secret": secret, "uri": uri })))
}
pub async fn totp_enable(State(app): State<Shared>, Json(b): Json<Change>) -> Res<Json<Value>> {
    let seen = confirm(&app, b.current).await?;
    let mut a = app.auth.lock();
    let secret = a.pending_totp.clone().ok_or_else(|| bad("Start again to get a new key"))?;
    a.last_step = totp_step(&secret, &b.code).ok_or_else(|| bad("That code is not right"))?;
    save(&app, &mut a, &seen, |x| x.totp = Some(secret))?;
    a.pending_totp = None;
    drop(a);
    app.audit("2fa", "Two-step sign-in turned on");
    Ok(Json(json!({ "ok": true })))
}
pub async fn totp_disable(State(app): State<Shared>, Json(b): Json<Change>) -> Res<Json<Value>> {
    let seen = confirm(&app, b.current).await?;
    save(&app, &mut app.auth.lock(), &seen, |x| x.totp = None)?;
    app.audit("2fa", "Two-step sign-in turned off");
    Ok(Json(json!({ "ok": true })))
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
