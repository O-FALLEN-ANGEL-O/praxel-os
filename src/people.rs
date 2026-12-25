//! Everyone who may sign in: the owner, people who look after the server with them, and guests.
//! What belongs to the owner stays where an older PraxelOS looks for it. Everyone else has a folder of their own,
//! people/ID. Should that older version come back, nobody else's session or passkey counts as the owner's there.
use crate::{auth, passkey, scene, util::*, App, Shared};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{Method, StatusCode},
    response::Response,
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path as FsPath, PathBuf};

pub const OWNER: &str = "owner";
const MOST: usize = 50;
/// The page makes a picture 256 by 256 before it sends it.
const PICTURE: usize = 400_000;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Owner,
    /// May do everything the owner may, except decide about administrators.
    Admin,
    /// Has a desktop of their own with the apps that were chosen for them, and nothing of the server.
    Guest,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Person {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub face: String,
    pub role: Role,
    /// What a guest may open.
    #[serde(default)]
    pub apps: Vec<String>,
    pub hash: String,
    #[serde(default)]
    pub totp: Option<String>,
    /// Somebody else knows this password. Until they have chosen their own, nothing else opens.
    #[serde(default)]
    pub fresh: bool,
    #[serde(default)]
    pub blocked: bool,
    #[serde(default)]
    pub created: u64,
    /// The last time they signed in. Devices that are signed in know more.
    #[serde(default)]
    pub seen: u64,
    /// Grows with every change, so that an open page of theirs notices it.
    #[serde(skip)]
    pub rev: u64,
}
/// The owner's sign-in, as every version of PraxelOS wrote it.
#[derive(Serialize, Deserialize, Default)]
struct Account {
    hash: String,
    #[serde(default)]
    totp: Option<String>,
}
#[derive(Serialize, Deserialize, Default)]
struct Profile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    face: String,
    #[serde(default)]
    created: u64,
}

/// Where everything of this person is.
pub fn home(dir: &FsPath, id: &str) -> PathBuf {
    if id == OWNER {
        dir.into()
    } else {
        dir.join("people").join(id)
    }
}
/// Everyone there is, the owner first. Without an owner PraxelOS is not set up.
pub fn load(dir: &FsPath) -> Vec<Person> {
    let mut all = vec![];
    for e in std::fs::read_dir(dir.join("people")).into_iter().flatten().flatten() {
        let p: Option<Person> = read_json(&e.path().join("person.json"));
        let named = |p: &Person| e.file_name().to_str() == Some(p.id.as_str());
        all.extend(p.filter(|p| named(p) && p.role != Role::Owner));
    }
    all.sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
    if let Some(a) = read_json::<Account>(&dir.join("auth.json")) {
        // Before there were several people, the name was one of the settings.
        let old = || {
            let prefs: Value = read_json(&dir.join("prefs.json")).unwrap_or_default();
            Profile { name: plain_name(prefs["owner"].as_str().unwrap_or("")), ..Default::default() }
        };
        let at = dir.join("profile.json");
        let p = read_json(&at).unwrap_or_else(|| {
            let p = old();
            // From now on it stands here: whoever puts the look back to the start loses it there.
            if !p.name.is_empty() {
                let _ = write_json(&at, &p);
            }
            p
        });
        all.insert(0, owner(p.name, p.face, a.hash, a.totp, p.created));
    }
    all
}
pub fn owner(name: String, face: String, hash: String, totp: Option<String>, created: u64) -> Person {
    let (id, role) = (OWNER.into(), Role::Owner);
    Person { id, name, face, role, apps: vec![], hash, totp, fresh: false, blocked: false, created, seen: 0, rev: 0 }
}
/// Writes down what is different from before.
pub fn keep(dir: &FsPath, old: Option<&Person>, p: &Person) -> Res<()> {
    let at = home(dir, &p.id);
    if p.id != OWNER {
        std::fs::create_dir_all(&at)?;
        return write_json(&at.join("person.json"), p);
    }
    if old.is_none_or(|o| (&o.hash, &o.totp) != (&p.hash, &p.totp)) {
        write_json(&at.join("auth.json"), &Account { hash: p.hash.clone(), totp: p.totp.clone() })?;
    }
    if old.is_none_or(|o| (&o.name, &o.face) != (&p.name, &p.face)) {
        let mine = Profile { name: p.name.clone(), face: p.face.clone(), created: p.created };
        write_json(&at.join("profile.json"), &mine)?;
    }
    Ok(())
}

/// A name as people see it: one line, no signs that are invisible or turn the text around.
pub fn plain_name(s: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !odd(*c)).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect::<String>().trim_end().into()
}
/// A name nobody else has here, in small or large letters. Only the owner may go without one.
pub fn free_name(all: &[Person], me: &str, name: &str) -> Res<String> {
    let name = plain_name(name);
    if name.is_empty() && me != OWNER {
        return Err(bad("Give this person a name"));
    }
    let low = name.to_lowercase();
    // Someone signs in with an id or a name, so a name must not look like somebody's id either.
    let taken = |p: &Person| p.id != me && (p.name.to_lowercase() == low || p.id == low);
    if !name.is_empty() && (all.iter().any(taken) || (low == OWNER && me != OWNER)) {
        return Err(conflict("Somebody here has that name already"));
    }
    Ok(name)
}
/// The first letter of the name, or one of the drawings in ui/js/art/people.js.
pub fn drawn(face: &str) -> Res<String> {
    let ok = |id: &str| (1..=24).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric());
    if face.is_empty() || face.strip_prefix("drawn:").is_some_and(ok) {
        Ok(face.into())
    } else {
        Err(bad("There is no such picture"))
    }
}

// ---- What someone may ask for ----
/// Who makes a request. The guard finds out and hands it on.
#[derive(Clone)]
pub struct Who {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub apps: Vec<String>,
    pub fresh: bool,
    pub rev: u64,
    home: PathBuf,
}
pub type Me = Extension<Who>;
impl Who {
    pub fn new(dir: &FsPath, p: &Person) -> Self {
        Who {
            id: p.id.clone(),
            name: p.name.clone(),
            role: p.role,
            apps: p.apps.clone(),
            fresh: p.fresh,
            rev: p.rev,
            home: home(dir, &p.id),
        }
    }
    pub fn guest(&self) -> bool {
        self.role == Role::Guest
    }
    /// One of their own files, such as prefs.json.
    pub fn file(&self, name: &str) -> PathBuf {
        self.home.join(name)
    }
    /// Why this call is not for them.
    pub fn refused(&self, m: &Method, path: &str) -> Option<ApiError> {
        let no = |why: &str| Some(ApiError(StatusCode::FORBIDDEN, why.into()));
        if self.fresh && !before_own_password(m, path) {
            return no("Choose your own password first");
        }
        if self.guest() && !guest_may(m, path) {
            return no("Only someone who looks after this server can do that");
        }
        None
    }
}
fn parts(path: &str) -> Vec<&str> {
    path.strip_prefix("/api/").unwrap_or("").split('/').collect()
}
fn before_own_password(m: &Method, path: &str) -> bool {
    match (m.as_str(), &parts(path)[..]) {
        ("GET" | "HEAD", ["public" | "health" | "me" | "prefs" | "info"] | ["me", "picture"] | ["scene", _]) => true,
        ("PUT", ["me"]) | ("POST", ["me", "picture"] | ["auth", "password" | "logout"]) => true,
        _ => false,
    }
}
/// Everything a guest may ask for. What is not here is refused, so a new call is closed to guests until somebody
/// decides otherwise. tests/attack.mjs tries all the others.
fn guest_may(m: &Method, path: &str) -> bool {
    let p = &parts(path)[..];
    match m.as_str() {
        "GET" | "HEAD" => matches!(
            p,
            ["public" | "health" | "me" | "prefs" | "info" | "metrics" | "apps" | "weather" | "news"]
                | ["auth" | "passkeys" | "scenes" | "pictures" | "icons"]
                | ["me", "picture"]
                | ["scene" | "pictures", _]
                | ["icons", _, _]
        ),
        "POST" => matches!(
            p,
            ["pictures" | "passkeys"]
                | ["icons", _] // only asks which icon of a pack belongs to what
                | ["me", "picture"]
                | ["auth", "logout" | "password" | "totp" | "login" | "passkey"]
                | ["auth", "totp", "enable" | "disable"]
                | ["auth", "passkey", "login"]
        ),
        "PUT" => matches!(p, ["me" | "prefs" | "passkeys"]),
        "DELETE" => matches!(p, ["me", "picture"] | ["pictures" | "passkeys", _] | ["auth", "sessions", _]),
        _ => false,
    }
}

// ---- Myself ----
fn mine(p: &Person, several: bool) -> Json<Value> {
    Json(json!({ "id": p.id, "name": p.name, "face": p.face, "role": p.role, "apps": p.apps, "fresh": p.fresh,
                 "rev": p.rev, "several": several }))
}
pub async fn me(State(app): State<Shared>, who: Me) -> Res<Json<Value>> {
    let a = app.auth.lock();
    Ok(mine(a.person(&who.id)?, a.several()))
}
#[derive(Deserialize)]
pub struct Mine {
    name: Option<String>,
    face: Option<String>,
}
pub async fn me_save(State(app): State<Shared>, who: Me, Json(b): Json<Mine>) -> Res<Json<Value>> {
    let mut a = app.auth.lock();
    let was = a.person(&who.id)?.face.clone();
    let name = b.name.map(|n| free_name(&a.people, &who.id, &n)).transpose()?;
    let face = b.face.filter(|f| *f != was).map(|f| drawn(&f)).transpose()?;
    if face.is_some() {
        let _ = std::fs::remove_file(who.file("picture"));
    }
    let p = a.change(&who.id, |p| {
        p.name = name.unwrap_or(std::mem::take(&mut p.name));
        p.face = face.unwrap_or(std::mem::take(&mut p.face));
        Ok(())
    })?;
    Ok(mine(&p, a.several()))
}
async fn show(file: PathBuf) -> Res<Response> {
    scene::show(tokio::fs::read(file).await.map_err(|_| not_found("There is no picture"))?)
}
pub async fn picture(who: Me) -> Res<Response> {
    show(who.file("picture")).await
}
pub async fn picture_save(State(app): State<Shared>, who: Me, b: Bytes) -> Res<Json<Value>> {
    scene::kind(&b).ok_or_else(|| bad("Use a JPEG, PNG or WebP picture"))?;
    if b.len() > PICTURE {
        return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE, "That picture is too large".into()));
    }
    let mut a = app.auth.lock();
    a.person(&who.id)?;
    write_atomic(&who.file("picture"), &b)?;
    // The address of a picture has this in it, so a browser never shows an older one.
    let face = format!("own:{}", &hex(&Sha256::digest(&b))[..12]);
    let p = a.change(&who.id, |p| {
        p.face = face;
        Ok(())
    })?;
    Ok(mine(&p, a.several()))
}
pub async fn picture_remove(State(app): State<Shared>, who: Me) -> Res<Json<Value>> {
    let mut a = app.auth.lock();
    let _ = std::fs::remove_file(who.file("picture"));
    let p = a.change(&who.id, |p| {
        p.face = String::new();
        Ok(())
    })?;
    Ok(mine(&p, a.several()))
}

// ---- Everybody, for those who look after the server ----
fn row(app: &App, a: &auth::Auth, p: &Person) -> Value {
    let (devices, seen) = a.devices(&p.id);
    json!({ "id": p.id, "name": p.name, "face": p.face, "role": p.role, "apps": p.apps, "created": p.created,
            "seen": seen.max(p.seen), "devices": devices, "totp": p.totp.is_some(),
            "passkeys": passkey::count(&home(&app.dir, &p.id)), "fresh": p.fresh, "blocked": p.blocked })
}
pub async fn list(State(app): State<Shared>, who: Me) -> Json<Value> {
    let a = app.auth.lock();
    Json(json!({ "people": a.people.iter().map(|p| row(&app, &a, p)).collect::<Vec<_>>(), "me": who.id }))
}
fn forbidden(why: &str) -> ApiError {
    ApiError(StatusCode::FORBIDDEN, why.into())
}
/// The owner looks after themselves, and nobody but the owner decides about administrators.
fn may_change(who: &Who, p: &Person, to: Option<Role>) -> Res<()> {
    if p.role == Role::Owner {
        return Err(forbidden("Nobody else can change the owner"));
    }
    may_make(who, p.role)?;
    to.map_or(Ok(()), |r| may_make(who, r))
}
fn may_make(who: &Who, role: Role) -> Res<()> {
    match role {
        Role::Owner => Err(bad("There is one owner")),
        Role::Admin if who.role != Role::Owner => {
            Err(forbidden("Only the owner can add, change or remove administrators"))
        }
        _ => Ok(()),
    }
}
fn some_apps(l: Vec<String>) -> Res<Vec<String>> {
    if l.len() > 200 {
        return Err(bad("Those are too many apps"));
    }
    l.iter().try_for_each(|x| check_name(x, "-_"))?;
    Ok(l)
}
#[derive(Deserialize)]
pub struct New {
    name: String,
    password: String,
    role: Role,
    #[serde(default)]
    apps: Vec<String>,
    #[serde(default)]
    face: String,
}
/// How a new desktop looks: like the owner's. Widgets, notes and everything personal start empty.
const LOOK: [&str; 17] = [
    "v",
    "name",
    "os",
    "style",
    "menu",
    "tasks",
    "ctl",
    "frame",
    "buttons",
    "pack",
    "plate",
    "iconSize",
    "paint",
    "accent",
    "theme",
    "clock24",
    "fahrenheit",
];
fn first_look(prefs: &Value) -> Value {
    let mut v = json!({ "rev": 1 });
    for k in LOOK.iter().filter(|k| !prefs[**k].is_null()) {
        v[*k] = prefs[*k].clone();
    }
    for k in ["pos", "size", "hide"].iter().filter(|k| !prefs["dock"][**k].is_null()) {
        v["dock"][*k] = prefs["dock"][*k].clone();
    }
    if let Some(w) = scene::outside(prefs) {
        v["wallpaper"] = w;
    }
    v
}
pub async fn add(State(app): State<Shared>, who: Me, Json(b): Json<New>) -> Res<Json<Value>> {
    may_make(&who, b.role)?;
    let (face, apps) = (drawn(&b.face)?, some_apps(b.apps)?);
    let hash = {
        let _one = app.hashing.acquire().await;
        auth::hash_password(&b.password)?
    };
    let mut a = app.auth.lock();
    if a.people.len() >= MOST {
        return Err(conflict("There are 50 people already. Remove someone first"));
    }
    let p = Person {
        id: random_hex(6),
        name: free_name(&a.people, "", &b.name)?,
        face,
        role: b.role,
        apps: if b.role == Role::Guest { apps } else { vec![] },
        hash,
        totp: None,
        fresh: true,
        blocked: false,
        created: now(),
        seen: 0,
        rev: 0,
    };
    let at = home(&app.dir, &p.id);
    std::fs::create_dir_all(at.join("pictures"))?;
    write_json(&at.join("prefs.json"), &first_look(&crate::prefs_of(&app)))?;
    keep(&app.dir, None, &p)?;
    a.people.push(p.clone());
    let v = row(&app, &a, &p);
    drop(a);
    app.audit("person-add", &p.name);
    Ok(Json(v))
}
#[derive(Deserialize)]
pub struct Edit {
    name: Option<String>,
    role: Option<Role>,
    apps: Option<Vec<String>>,
    blocked: Option<bool>,
    /// A new first password, for someone who cannot get in any more.
    password: Option<String>,
}
pub async fn edit(State(app): State<Shared>, who: Me, Path(id): Path<String>, Json(b): Json<Edit>) -> Res<Json<Value>> {
    may_change(&who, app.auth.lock().person(&id)?, b.role)?;
    let apps = b.apps.map(some_apps).transpose()?;
    let hash = match &b.password {
        Some(pw) => {
            let _one = app.hashing.acquire().await;
            Some(auth::hash_password(pw)?)
        }
        None => None,
    };
    let mut a = app.auth.lock();
    // Again: somebody may have changed the role while the password was worked on.
    may_change(&who, a.person(&id)?, b.role)?;
    let name = b.name.map(|n| free_name(&a.people, &id, &n)).transpose()?;
    let out = b.blocked == Some(true) || hash.is_some();
    // Whoever needs a new password may have lost the phone with the codes and the passkeys too.
    if hash.is_some() {
        passkey::forget_all(&home(&app.dir, &id))?;
    }
    let p = a.change(&id, |p| {
        p.name = name.unwrap_or(std::mem::take(&mut p.name));
        p.role = b.role.unwrap_or(p.role);
        p.apps = apps.unwrap_or(std::mem::take(&mut p.apps));
        if p.role == Role::Admin {
            p.apps.clear();
        }
        p.blocked = b.blocked.unwrap_or(p.blocked);
        if let Some(h) = hash {
            (p.hash, p.totp, p.fresh) = (h, None, true);
        }
        Ok(())
    })?;
    if out {
        a.sign_out(&id, None);
    }
    let v = row(&app, &a, &p);
    drop(a);
    app.audit(if out { "person-locked-out" } else { "person-change" }, &p.name);
    Ok(Json(v))
}
pub async fn remove(State(app): State<Shared>, who: Me, Path(id): Path<String>) -> Res<Json<Value>> {
    let mut a = app.auth.lock();
    let p = a.person(&id)?.clone();
    may_change(&who, &p, None)?;
    if p.id == who.id {
        return Err(conflict("Somebody else has to remove you"));
    }
    a.sign_out(&id, None);
    a.people.retain(|x| x.id != id);
    // Without person.json nobody is there any more, whatever happens to the rest.
    let at = home(&app.dir, &id);
    std::fs::remove_file(at.join("person.json"))?;
    let _ = std::fs::remove_dir_all(&at);
    drop(a);
    app.audit("person-remove", &p.name);
    Ok(Json(json!({ "ok": true })))
}
pub async fn picture_of(State(app): State<Shared>, Path(id): Path<String>) -> Res<Response> {
    let id = app.auth.lock().person(&id)?.id.clone();
    show(home(&app.dir, &id).join("picture")).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn someone(id: &str, name: &str, role: Role) -> Person {
        Person { id: id.into(), name: name.into(), role, ..owner(String::new(), String::new(), "x".into(), None, 1) }
    }
    #[test]
    fn names() {
        assert_eq!(plain_name("  Anna \n  Lee\u{202e} "), "Anna Lee");
        assert_eq!(plain_name("\u{905}\u{928}\u{94d}\u{200d}"), "\u{905}\u{928}\u{94d}\u{200d}", "Hindi needs joiners");
        assert_eq!(plain_name(&"x".repeat(90)).len(), 40);
        let all = [someone(OWNER, "Meera", Role::Owner), someone("5a1c0e77b2d4", "Arun", Role::Admin)];
        for no in ["meera", " ARUN ", "owner", "5A1C0E77B2D4", "", " \u{200b}"] {
            assert!(free_name(&all, "", no).is_err(), "{no}");
        }
        assert_eq!(free_name(&all, "5a1c0e77b2d4", "arun").unwrap(), "arun", "their own name in other letters");
        assert_eq!(free_name(&all, OWNER, "").unwrap(), "", "the owner may go without");
        assert!(free_name(&all, OWNER, "Arun").is_err());
    }
    #[test]
    fn faces() {
        assert!(drawn("").is_ok() && drawn("drawn:owl").is_ok());
        for no in ["own:123", "drawn:", "drawn:../x", "http://x", "drawn:<b>"] {
            assert!(drawn(no).is_err(), "{no}");
        }
    }
    #[test]
    fn guests_get_only_what_is_theirs() {
        let who = |role, fresh| Who::new(FsPath::new("/d"), &Person { fresh, ..someone("a1", "Noor", role) });
        let (guest, admin) = (who(Role::Guest, false), who(Role::Admin, false));
        assert_eq!(guest.file("prefs.json"), PathBuf::from("/d/people/a1/prefs.json"));
        for (m, p) in [("GET", "/api/apps"), ("PUT", "/api/prefs"), ("DELETE", "/api/auth/sessions/abc")] {
            assert!(guest.refused(&m.parse().unwrap(), p).is_none(), "{m} {p}");
        }
        for (m, p) in [
            ("GET", "/api/files"),
            ("POST", "/api/apps"),
            ("GET", "/api/apps/x"),
            ("GET", "/api/people"),
            ("GET", "/api/metrics/day"),
            ("POST", "/api/power"),
            ("GET", "/api/me/"),
            ("GET", "/api//me"),
            ("GET", "/api/auth/totp"),
            ("PATCH", "/api/me"),
            ("GET", "/api/widget"),
        ] {
            assert!(guest.refused(&m.parse().unwrap(), p).is_some(), "{m} {p}");
            assert!(admin.refused(&m.parse().unwrap(), p).is_none(), "{m} {p}");
        }
        let new = who(Role::Admin, true);
        assert!(new.refused(&Method::GET, "/api/files").is_some() && new.refused(&Method::GET, "/api/me").is_none());
        assert!(new.refused(&Method::POST, "/api/auth/password").is_none());
    }
    #[test]
    fn only_the_owner_decides_about_administrators() {
        let who = |id: &str, role| Who::new(FsPath::new("/d"), &someone(id, "x", role));
        let (boss, helper) = (who(OWNER, Role::Owner), who("a1", Role::Admin));
        let (o, a, g) =
            (someone(OWNER, "", Role::Owner), someone("b2", "b", Role::Admin), someone("c3", "c", Role::Guest));
        assert!(may_change(&boss, &a, Some(Role::Guest)).is_ok() && may_change(&boss, &g, Some(Role::Admin)).is_ok());
        assert!(may_change(&boss, &o, None).is_err() && may_change(&boss, &g, Some(Role::Owner)).is_err());
        assert!(may_change(&helper, &g, None).is_ok() && may_change(&helper, &g, Some(Role::Admin)).is_err());
        assert!(may_change(&helper, &a, Some(Role::Guest)).is_err() && may_change(&helper, &o, None).is_err());
    }
    #[test]
    fn everyone_is_found_again() {
        let dir = std::env::temp_dir().join(format!("praxel-people-{}", random_hex(4)));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load(&dir).is_empty());
        // As an older version left it.
        std::fs::write(dir.join("auth.json"), r#"{"hash":"h"}"#).unwrap();
        std::fs::write(dir.join("prefs.json"), r#"{"owner":"Meera"}"#).unwrap();
        assert_eq!(load(&dir)[0].name, "Meera");
        keep(&dir, None, &someone("a1", "Noor", Role::Guest)).unwrap();
        // Nobody becomes the owner by writing it into a file, and a copied folder is nobody.
        keep(&dir, None, &someone("b2", "Eve", Role::Owner)).unwrap();
        std::fs::create_dir_all(dir.join("people/c3")).unwrap();
        std::fs::copy(dir.join("people/a1/person.json"), dir.join("people/c3/person.json")).unwrap();
        let ids: Vec<String> = load(&dir).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, [OWNER, "a1"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_new_desktop_has_nothing_personal() {
        let v = first_look(
            &json!({ "os": "mac", "notes": "secret", "links": [1], "dock": { "pos": "left", "items": ["x"] },
                                    "wallpaper": { "kind": "pictures", "list": ["mine"] } }),
        );
        assert_eq!(v["os"], "mac");
        assert_eq!(v["dock"], json!({ "pos": "left" }));
        assert!(v["notes"].is_null() && v["links"].is_null() && v["wallpaper"].is_null());
    }
}
