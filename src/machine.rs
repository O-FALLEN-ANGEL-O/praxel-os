//! What this server is called, which time it keeps, and when it restarts.
use crate::{jobs, util::*, Shared};
use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

const ZONES: &str = "/usr/share/zoneinfo";
/// A week is the furthest somebody may plan ahead.
const LATEST: u64 = 7 * 24 * 60;

/// Such as Europe/Berlin, as the link of /etc/localtime says it.
pub fn zone() -> String {
    named(&std::fs::read_link("/etc/localtime").unwrap_or_default().to_string_lossy())
}
/// Some systems write the link as /usr/share/zoneinfo//UTC.
fn named(link: &str) -> String {
    let z = link.split("zoneinfo/").nth(1).unwrap_or("").trim_matches('/');
    if z.is_empty() { "UTC" } else { z }.into()
}
/// Whether the clock follows a time server. None: this system does not say.
fn synced() -> Option<bool> {
    const UNSYNC: i32 = 0x40;
    let mut t: libc::timex = unsafe { std::mem::zeroed() };
    // Asks only: with modes 0 nothing is changed.
    let r = unsafe { libc::adjtimex(&mut t) };
    (r >= 0).then_some(t.status as i32 & UNSYNC == 0)
}
/// In a container the name and the clock belong to the machine around it.
fn own_machine() -> bool {
    Path::new("/run/systemd/system").exists()
}
/// What systemd was asked to do later: `USEC=1735095600000000`, `MODE=reboot`.
fn parse_plan(s: &str) -> Option<Value> {
    let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('='));
    let at = get("USEC")?.parse::<u64>().ok()? / 1_000_000;
    let action = if get("MODE")? == "reboot" { "reboot" } else { "shutdown" };
    Some(json!({ "at": at, "action": action }))
}
fn planned() -> Option<Value> {
    parse_plan(&std::fs::read_to_string("/run/systemd/shutdown/scheduled").ok()?)
}
pub async fn get() -> Json<Value> {
    let own = own_machine();
    Json(json!({
        "hostname": host_name(), "zone": zone(), "now": now(), "synced": synced(),
        "can": { "name": own, "zone": own && Path::new(ZONES).is_dir(), "power": own }, "planned": planned(),
    }))
}

#[derive(Deserialize)]
pub struct Set {
    hostname: Option<String>,
    zone: Option<String>,
}
fn good_name(n: &str) -> bool {
    (1..=63).contains(&n.len())
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && !n.starts_with('-')
        && !n.ends_with('-')
}
/// The path stays inside the folder of time zones, and what is there is one.
fn good_zone(z: &str) -> bool {
    let plain = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c));
    let file = || std::fs::read(Path::new(ZONES).join(z)).is_ok_and(|b| b.starts_with(b"TZif"));
    // Every system knows UTC, also one whose list of zones leaves it out.
    z == "UTC" || z.len() <= 64 && z.split('/').all(plain) && file()
}
/// Besides the name itself: the server must find itself under it, or every sudo waits for a name server first. And
/// cloud images give the machine its old name back at the next start unless they are told not to. Oracle Linux at Oracle
/// has a file of its own for that.
const RENAME: &str = r#"set -e
hostnamectl set-hostname "$1"
rest=$(grep -v '# PraxelOS$' /etc/hosts || true)
printf '%s\n' "$rest" > /etc/hosts
printf '127.0.1.1 %s # PraxelOS\n' "$1" >> /etc/hosts
[ ! -d /etc/cloud/cloud.cfg.d ] || printf '# This server was named in PraxelOS.\npreserve_hostname: true\n' > /etc/cloud/cloud.cfg.d/99-praxelos.cfg
[ ! -f /etc/oci-hostname.conf ] || sed -i 's/^PRESERVE_HOSTINFO=0/PRESERVE_HOSTINFO=2/' /etc/oci-hostname.conf
"#;
pub async fn set(State(app): State<Shared>, Json(b): Json<Set>) -> Res<Json<Value>> {
    if !own_machine() {
        return Err(bad("PraxelOS runs in a container here. Change this on the machine around it"));
    }
    if let Some(n) = b.hostname.map(|n| n.trim().to_ascii_lowercase()) {
        if !good_name(&n) {
            return Err(bad("Use letters, numbers and hyphens, at most 63"));
        }
        run_ok(&privileged("sh", &["-c", RENAME, "sh", &n]), 20).await?;
        app.audit("server-name", &n);
    }
    if let Some(z) = b.zone {
        if !good_zone(&z) {
            return Err(bad("This server does not know that time zone"));
        }
        run_ok(&privileged("timedatectl", &["set-timezone", &z]), 20).await?;
        // The daemon for scheduled tasks reads the zone when it starts. It is called cron or crond.
        for d in ["cron", "crond"] {
            let _ = run(&privileged("systemctl", &["try-restart", d]), 20).await;
        }
        app.audit("time-zone", &z);
    }
    Ok(get().await)
}

#[derive(Deserialize)]
pub struct Power {
    action: String,
    /// Minutes from now. Without it: at once.
    #[serde(rename = "in")]
    later: Option<u64>,
}
pub async fn power(State(app): State<Shared>, Json(b): Json<Power>) -> Res<Json<Value>> {
    let (now, later, words) = match b.action.as_str() {
        "reboot" => ("reboot", "-r", "Restart"),
        "shutdown" => ("poweroff", "-P", "Shutdown"),
        "cancel" => {
            run_ok(&privileged("shutdown", &["-c"]), 20).await?;
            app.audit("power", "The planned restart or shutdown was called off");
            return Ok(Json(json!({ "ok": true, "planned": planned() })));
        }
        _ => return Err(bad("Unknown action")),
    };
    if let Some(min) = b.later.filter(|m| *m > 0) {
        if min > LATEST {
            return Err(bad("Choose a time within the next seven days"));
        }
        if !own_machine() {
            return Err(bad("PraxelOS runs in a container here. Plan this on the machine around it"));
        }
        let min = format!("+{min}");
        run_ok(&privileged("shutdown", &[later, &min, "Planned in PraxelOS"]), 20).await?;
        app.audit("power", &format!("{words} planned in {} minutes", &min[1..]));
        return Ok(Json(json!({ "ok": true, "planned": planned() })));
    }
    if let Some(what) = jobs::busy(&app) {
        return Err(conflict(format!("Still busy: {what}. Wait until it is finished. Activity shows how far it is")));
    }
    app.audit("power", now);
    run_ok(&privileged("systemctl", &[now]), 20).await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zones_by_their_link() {
        for (link, z) in [
            ("/usr/share/zoneinfo/Asia/Kolkata", "Asia/Kolkata"),
            ("../usr/share/zoneinfo/Etc/UTC", "Etc/UTC"),
            ("/usr/share/zoneinfo//UTC", "UTC"),
            ("", "UTC"),
        ] {
            assert_eq!(named(link), z, "{link}");
        }
    }
    #[test]
    fn plans_of_systemd() {
        let p = parse_plan("USEC=1735095600000000\nWARN_WALL=1\nMODE=reboot\n").unwrap();
        assert_eq!(p, json!({ "at": 1735095600, "action": "reboot" }));
        assert_eq!(parse_plan("USEC=5000000\nMODE=poweroff\n").unwrap()["action"], "shutdown");
        assert!(parse_plan("").is_none() && parse_plan("USEC=x\nMODE=reboot").is_none());
    }
    #[test]
    fn names_and_zones() {
        assert!(good_name("web-1") && good_name("7"));
        for no in ["", "-a", "a-", "a.b", "a b", "a;reboot", "$(id)", &"x".repeat(64)] {
            assert!(!good_name(no), "{no}");
        }
        for no in ["", "/etc/passwd", "../../../etc/localtime", "Europe/../UTC", "UTC;id", "Europe//Paris"] {
            assert!(!good_zone(no), "{no}");
        }
    }
}
