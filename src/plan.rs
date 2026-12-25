//! Backups on a schedule with a retention rule, and backup and restore of databases.
use crate::{docker, files, jobs, notify, store, util::*, Shared};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Plan {
    #[serde(default)]
    id: String,
    /// app, database, folder or settings
    kind: String,
    #[serde(default)]
    target: String,
    /// Day of the week, 0 is Sunday. None means every day.
    day: Option<u8>,
    hour: u8,
    keep: usize,
    #[serde(default)]
    last: u64,
}
struct Local {
    hour: u8,
    wday: u8,
    date: i64,
}
/// Seconds this server is ahead of UTC. A program of its own is asked every time: the C library in this one would go on
/// with the time zone from when PraxelOS started.
async fn ahead() -> i64 {
    let o = run(&argv("date", &["+%z"]), 5).await.map(|o| o.out).unwrap_or_default();
    offset(o.trim())
}
/// "+0530" is five and a half hours.
fn offset(z: &str) -> i64 {
    let n: i64 = z.parse().unwrap_or(0);
    (n / 100 * 60 + n % 100) * 60
}
fn local(t: u64, ahead: i64) -> Local {
    let t = t as i64 + ahead;
    let (date, sec) = (t.div_euclid(86400), t.rem_euclid(86400));
    // The first of January 1970 was a Thursday.
    Local { hour: (sec / 3600) as u8, wday: (date + 4).rem_euclid(7) as u8, date }
}
/// Once on each chosen day, at or after its hour, so a server that was off catches up later that day.
fn due(p: &Plan, now: &Local, last: &Local) -> bool {
    p.day.is_none_or(|d| d == now.wday) && now.hour >= p.hour && now.date != last.date
}
fn load(app: &Shared) -> Vec<Plan> {
    read_json(&app.dir.join("plans.json")).unwrap_or_default()
}
pub fn any(app: &Shared) -> bool {
    !load(app).is_empty()
}
fn folder(app: &Shared, kind: &str, target: &str) -> PathBuf {
    let name = match kind {
        "app" => target.to_string(),
        "settings" => "_settings".into(),
        _ => format!("_{kind}-{}", slug(target)),
    };
    app.dir.join("backups").join(name)
}
fn wrong_db() -> ApiError {
    bad("Only PostgreSQL, MySQL and MariaDB containers can be backed up here")
}
fn engine(image: &str) -> Option<&'static str> {
    let name = image.rsplit('/').next()?.split([':', '@']).next()?;
    let has = |l: &[&str]| l.iter().any(|x| name.contains(x));
    if has(&["exporter", "admin", "backup"]) {
        None
    } else if has(&["postgres", "pgvector", "timescale", "postgis"]) {
        Some("postgres")
    } else if has(&["mariadb", "mysql"]) {
        Some("mysql")
    } else {
        None
    }
}
const MY: &str = "export MYSQL_PWD=\"${MARIADB_ROOT_PASSWORD:-$MYSQL_ROOT_PASSWORD}\"; ";
fn dump(kind: &str) -> String {
    if kind == "postgres" {
        "u=${POSTGRES_USER:-postgres}; exec pg_dump --clean --if-exists --no-owner -U \"$u\" \"${POSTGRES_DB:-$u}\""
            .into()
    } else {
        format!("{MY}d=$(command -v mariadb-dump || command -v mysqldump); exec \"$d\" -uroot --all-databases --single-transaction --routines --events")
    }
}
fn undump(kind: &str) -> String {
    if kind == "postgres" {
        // All or nothing: an error leaves the database as it was.
        "u=${POSTGRES_USER:-postgres}; exec psql -q -v ON_ERROR_STOP=1 --single-transaction -o /dev/null -U \"$u\" \"${POSTGRES_DB:-$u}\"".into()
    } else {
        format!("{MY}c=$(command -v mariadb || command -v mysql); exec \"$c\" -uroot")
    }
}
fn bash(script: &str, args: &[String]) -> jobs::Step {
    let mut v = argv("bash", &["-c", script, "bash"]);
    v.extend(args.iter().cloned());
    jobs::Step::new(v)
}
const SAVE: &str =
    "set -o pipefail; umask 077; out=$1; shift; if \"$@\" | gzip >\"$out.part\"; then mv \"$out.part\" \"$out\"; \
    echo \"Saved $(du -h \"$out\" | cut -f1)\"; else rm -f \"$out.part\"; exit 1; fi";

async fn find_db(name: &str) -> Res<&'static str> {
    let all = docker::containers().await?;
    let c = all.iter().find(|c| c["Names"] == name).ok_or_else(|| not_found("That container is gone"))?;
    engine(c["Image"].as_str().unwrap_or("")).ok_or_else(wrong_db)
}
async fn run_backup(app: &Shared, kind: &str, target: &str, auto: bool) -> Res<String> {
    if kind == "app" {
        return store::backup(app, target, auto).await;
    }
    let dir = folder(app, kind, target);
    std::fs::create_dir_all(&dir)?;
    let mark = if auto { "auto-" } else { "" };
    // The name says what is inside, also when several lie side by side on your own computer.
    let tag = match kind {
        "settings" => "praxelos".to_string(),
        k => format!("{k}-{}", slug(target)).chars().take(120).collect(),
    };
    let (title, end, cmd) = match kind {
        "database" => {
            let sh = dump(find_db(target).await?);
            (format!("Back up database {target}"), "sql.gz", docker::cmd(&["exec", target, "sh", "-c", &sh]))
        }
        "folder" => {
            let p = files::clean(target)?;
            if !p.is_dir() {
                return Err(not_found("That folder is gone"));
            }
            if app.dir.starts_with(&p) {
                return Err(bad("That folder holds the backups themselves. Choose a smaller one"));
            }
            let (up, name) = (p.parent().unwrap_or(&p), p.file_name().unwrap_or_default());
            let c = pack(&["cf", "-", "-C", &up.to_string_lossy(), "--", &name.to_string_lossy()]);
            (format!("Back up {target}"), "tar.gz", c)
        }
        "settings" => {
            let mut c = pack(&["cf", "-", "-C", &app.dir.to_string_lossy()]);
            // The encryption key stays out, so a stolen copy does not open your passwords.
            for x in [
                "backups",
                "trash",
                "deploy",
                "secret.key",
                "sessions.json",
                "people/*/sessions.json",
                "under-way.json",
                "cm-*",
                "*.sock",
                "tmp",
                "icons/.new-*",
            ] {
                c.push(format!("--exclude=./{x}"));
            }
            // What an app keeps beside its settings, such as ./data, is in its own copies, and PraxelOS may not even be
            // allowed to read it.
            c.push("--no-wildcards".into());
            let inside = |d: std::path::PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten();
            for a in inside(app.dir.join("apps")) {
                for x in inside(a.path()).filter(|x| x.file_type().is_ok_and(|t| t.is_dir())) {
                    let (a, x) = (a.file_name(), x.file_name());
                    c.push(format!("--exclude=./apps/{}/{}", a.to_string_lossy(), x.to_string_lossy()));
                }
            }
            c.push(".".into());
            ("Back up PraxelOS settings".into(), "tar.gz", c)
        }
        _ => return Err(bad("Unknown kind of backup")),
    };
    let out = dir.join(format!("{tag}-{mark}{}.{end}", now()));
    let out = out.to_string_lossy().to_string();
    // When PraxelOS restarts, gzip goes on writing there. It has to end first.
    let sh = "w=$(readlink -f -- \"$1\"); for f in /proc/[0-9]*/fd/1; do [ \"$(readlink \"$f\")\" != \"$w\" ] || \
              { p=${f#/proc/}; kill \"${p%%/*}\"; }; done; rm -f -- \"$1\"";
    let half = argv("sh", &["-c", sh, "sh", &format!("{out}.part")]);
    let mut args = vec![out];
    args.extend(cmd);
    let (what, k) = (target.to_string(), kind.to_string());
    let steps = vec![bash(SAVE, &args).undo(half)];
    jobs::start(app, &title, Some(&format!("_{kind}-{target}")), steps, move |app, ok| {
        if !ok && auto {
            notify::send(app, "error", "A scheduled backup failed", &format!("{k} {what}"), "backups");
        }
    })
}
/// When a copy was made. Its name says so, also after it came back from your own computer.
fn made(name: &str) -> Option<i64> {
    name.split(['-', '.']).rev().find_map(|x| x.parse().ok()).filter(|t| *t > 1_000_000_000)
}
/// Files of one place, newest first.
pub fn copies(dir: &std::path::Path) -> Vec<Value> {
    let mut v: Vec<Value> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "gz"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            Some(json!({ "file": name, "path": e.path(), "size": m.len(), "auto": name.contains("-auto-"),
                         "when": made(&name).unwrap_or_else(|| std::os::unix::fs::MetadataExt::mtime(&m)) }))
        })
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse((b["when"].as_i64(), b["file"].to_string())));
    v
}
/// Only scheduled copies are ever thrown away; the ones you made yourself stay.
fn extra(all: &[Value], keep: usize) -> Vec<String> {
    let auto = all.iter().filter(|c| c["auto"] == true);
    auto.skip(keep.max(1)).filter_map(|c| c["path"].as_str().map(String::from)).collect()
}
pub async fn keeper(app: Shared) {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(60));
    // Also kept here, so that a disk too full to note it does not start the same backup every minute.
    let mut ran: std::collections::HashMap<String, u64> = Default::default();
    loop {
        every.tick().await;
        // First the app that stood still for the last one starts again.
        if jobs::recovering() {
            continue;
        }
        let plans = load(&app);
        let zone = if plans.is_empty() { 0 } else { ahead().await };
        for p in plans {
            for old in extra(&copies(&folder(&app, &p.kind, &p.target)), p.keep) {
                let _ = std::fs::remove_file(old);
            }
            let (t, last) = (now(), p.last.max(ran.get(&p.id).copied().unwrap_or(0)));
            if due(&p, &local(t, zone), &local(last, zone)) {
                ran.insert(p.id.clone(), t);
                let _ = change(&app.dir.join("plans.json"), |all: &mut Vec<Plan>| {
                    all.iter_mut().filter(|x| x.id == p.id).for_each(|x| x.last = t);
                    Ok(())
                });
                if let Err(e) = run_backup(&app, &p.kind, &p.target, true).await {
                    notify::send(
                        &app,
                        "error",
                        "A scheduled backup did not start",
                        &format!("{}: {}", p.target, e.1),
                        "backups",
                    );
                }
            }
        }
    }
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let dbs: Vec<Value> = docker::containers()
        .await
        .unwrap_or_default()
        .iter()
        .filter_map(|c| Some(json!({ "name": c["Names"], "engine": engine(c["Image"].as_str()?)?, "running": c["State"] == "running" })))
        .collect();
    let mut seen = vec![];
    for d in std::fs::read_dir(app.dir.join("backups")).into_iter().flatten().flatten() {
        let c = copies(&d.path());
        if !c.is_empty() {
            seen.push(json!({ "place": d.file_name().to_string_lossy(), "copies": c }));
        }
    }
    Json(json!({ "plans": load(&app), "databases": dbs, "places": seen }))
}
pub async fn add(State(app): State<Shared>, Json(mut p): Json<Plan>) -> Res<Json<Value>> {
    if p.hour > 23 || p.day.is_some_and(|d| d > 6) || !(1..=365).contains(&p.keep) {
        return Err(bad("Choose an hour, and how many copies to keep"));
    }
    match p.kind.as_str() {
        "app" => store::exists(&app, &p.target)?,
        "database" => drop(find_db(&p.target).await?),
        "folder" => p.target = files::clean(&p.target)?.to_string_lossy().into(),
        "settings" => p.target = String::new(),
        _ => return Err(bad("Unknown kind of backup")),
    }
    p.id = random_hex(6);
    // The first run is the next time its hour comes round, not this minute.
    p.last = if local(now(), ahead().await).hour >= p.hour { now() } else { 0 };
    let what = format!("Backup of {} {}", p.kind, p.target);
    change(&app.dir.join("plans.json"), |all: &mut Vec<Plan>| {
        if all.iter().any(|x| x.kind == p.kind && x.target == p.target) {
            return Err(conflict("That already has a schedule. Remove the old one first"));
        }
        all.push(p);
        Ok(())
    })?;
    app.audit("schedule-add", &what);
    Ok(Json(json!({ "ok": true })))
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    change(&app.dir.join("plans.json"), |all: &mut Vec<Plan>| {
        all.retain(|p| p.id != id);
        Ok(())
    })?;
    app.audit("schedule-remove", "Scheduled backup removed, its copies stay");
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct Now {
    action: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    target: String,
    #[serde(default)]
    file: String,
}
pub async fn act(State(app): State<Shared>, Json(b): Json<Now>) -> Res<Json<Value>> {
    if b.action == "backup" {
        return run_backup(&app, &b.kind, &b.target, false).await.map(|j| Json(json!({ "job": j })));
    }
    check_name(&b.file, "-_.")?;
    let f = folder(&app, &b.kind, &b.target).join(&b.file);
    if !f.is_file() {
        return Err(not_found("That backup is gone"));
    }
    match (b.action.as_str(), b.kind.as_str()) {
        ("delete", _) => {
            std::fs::remove_file(&f)?;
            app.audit("backup-delete", &b.file);
            Ok(Json(json!({ "ok": true })))
        }
        ("restore", "database") => {
            let sh = undump(find_db(&b.target).await?);
            let mut args = vec![f.to_string_lossy().to_string()];
            args.extend(docker::cmd(&["exec", "-i", &b.target, "sh", "-c", &sh]));
            let script = "set -o pipefail; f=$1; shift; gunzip -t \"$f\" && gunzip -c \"$f\" | \"$@\" && echo Restored";
            let who = format!("_database-{}", b.target);
            jobs::start(
                &app,
                &format!("Restore database {}", b.target),
                Some(&who),
                // Half a database is worse than the old one.
                vec![bash(script, &args).whole()],
                |_, _| {},
            )
            .map(|j| Json(json!({ "job": j })))
        }
        _ => Err(bad("Download that backup and unpack it where you need it")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan(day: Option<u8>) -> Plan {
        Plan { id: "".into(), kind: "app".into(), target: "x".into(), day, hour: 3, keep: 2, last: 0 }
    }
    fn at(hour: u8, wday: u8, date: i64) -> Local {
        Local { hour, wday, date }
    }
    #[test]
    fn local_time() {
        assert_eq!([offset("+0530"), offset("-0330"), offset("+0000"), offset("")], [19800, -12600, 0, 0]);
        // 24 December 2026, 21:00 UTC, a Thursday, is already Friday in India.
        let (here, there) = (local(1_798_146_000, 0), local(1_798_146_000, 19800));
        assert_eq!((here.hour, here.wday, there.hour, there.wday), (21, 4, 2, 5));
        assert_eq!(there.date, here.date + 1);
    }
    #[test]
    fn runs_once_a_day_and_catches_up() {
        let p = plan(None);
        assert!(!due(&p, &at(2, 1, 2), &at(3, 0, 1)));
        assert!(due(&p, &at(3, 1, 2), &at(3, 0, 1)));
        assert!(due(&p, &at(17, 1, 2), &at(3, 0, 1)));
        assert!(!due(&p, &at(17, 1, 2), &at(3, 1, 2)));
        assert!(!due(&plan(Some(5)), &at(4, 1, 2), &at(3, 5, 1)));
    }
    #[test]
    fn keeps_newest_and_everything_made_by_hand() {
        let c = |n: &str, auto| json!({ "path": n, "auto": auto });
        let all = [c("a5", true), c("m", false), c("a4", true), c("a3", true), c("a2", true)];
        assert_eq!(extra(&all, 2), ["a3", "a2"]);
        assert_eq!(extra(&all, 0).len(), 3, "never deletes the newest copy");
    }
    #[test]
    fn engines() {
        assert_eq!(engine("docker.io/library/postgres:17-alpine"), Some("postgres"));
        assert_eq!(engine("mariadb@sha256:abc"), Some("mysql"));
        assert_eq!(engine("phpmyadmin:5"), None);
        assert_eq!(engine("prom/mysqld-exporter"), None);
        assert_eq!(engine("nginx"), None);
    }
}
