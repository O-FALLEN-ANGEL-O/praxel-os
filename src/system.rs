//! Services, logs, software updates, firewall, scheduled tasks and power.
use crate::{jobs, metrics, util::*, Shared};
use axum::{
    extract::{Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

fn os_release() -> HashMap<String, String> {
    std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.trim_matches('"').to_string()))
        .collect()
}
fn has(bin: &str) -> bool {
    ["/usr/bin", "/usr/sbin", "/bin", "/sbin", "/usr/local/bin"]
        .iter()
        .any(|d| std::path::Path::new(d).join(bin).exists())
}
/// Oracle Cloud describes each instance on a link-local address only it can reach. Servers elsewhere never ask there.
async fn oracle() -> Option<Value> {
    let says = |f: &str, what: &str| std::fs::read_to_string(f).is_ok_and(|t| t.trim() == what);
    if !says("/sys/class/dmi/id/chassis_asset_tag", "OracleCloud.com") && !says("/run/cloud-init/cloud-id", "oracle") {
        return None;
    }
    let url = "http://169.254.169.254/opc/v2/instance/";
    let c = argv("curl", &["-fsS", "-m", "2", "-H", "Authorization: Bearer Oracle", url]);
    let v: Value = serde_json::from_str(&run(&c, 3).await.ok().filter(|o| o.ok)?.out).ok()?;
    Some(json!({ "name": v["displayName"], "shape": v["shape"], "region": v["canonicalRegionName"],
                 "ocpus": v["shapeConfig"]["ocpus"], "memory_gb": v["shapeConfig"]["memoryInGBs"] }))
}
/// What the First steps window ticks off. It asks every few seconds, so this only looks into small files.
pub async fn steps(State(app): State<Shared>) -> Json<Value> {
    // A passkey is a second way in, not a second lock: the password alone still opens the door.
    let code = app.auth.lock().two_step();
    Json(json!({
        "lock": code, "copies": crate::plan::any(&app),
        "app": crate::store::any(&app), "key": crate::vault::key_file(&app.dir).ok().flatten(),
    }))
}
/// What stays the same while PraxelOS runs.
async fn facts(app: &Shared) -> Value {
    let os = os_release();
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    let cpu = read("/proc/cpuinfo")
        .lines()
        .find_map(|l| l.strip_prefix("model name").and_then(|x| x.split_once(": ")).map(|x| x.1.to_string()));
    json!({
        "hostname": host_name(), "os": os.get("PRETTY_NAME"),
        "kernel": read("/proc/sys/kernel/osrelease"), "arch": std::env::consts::ARCH,
        "cpu": cpu, "cores": std::thread::available_parallelism().map_or(1, |n| n.get()),
        "user": metrics::users().get(&unsafe { libc::geteuid() }), "root": is_root(),
        "systemd": std::path::Path::new("/run/systemd/system").exists(),
        "oracle": oracle().await, "version": env!("CARGO_PKG_VERSION"), "data": app.dir,
        "listen": crate::listen(), "key": crate::vault::key_file(&app.dir).ok().flatten(),
        // Where this release came from. deploy/release.sh knows, and a build of your own has none.
        "installer": option_env!("PRAXEL_INSTALLER"),
    })
}
pub async fn info(State(app): State<Shared>) -> Json<Value> {
    // Tailscale adds an address and Docker may start later, so these two are asked every time.
    let (ips, docker) =
        (argv("hostname", &["-I"]), crate::docker::cmd(&["version", "--format", "{{.Server.Version}}"]));
    let (ips, docker) = tokio::join!(run(&ips, 3), run(&docker, 8));
    let mut v = match app.info.get() {
        Some(v) => v.clone(),
        None => {
            let v = facts(&app).await;
            let _ = app.info.set(v.clone());
            v
        }
    };
    v["ips"] = json!(ips.map(|o| o.out).unwrap_or_default().split_whitespace().collect::<Vec<_>>());
    v["docker"] = json!(docker.ok().filter(|o| o.ok).map(|o| o.out.trim().to_string()));
    Json(v)
}

// ---- Services ----
fn parse_units(units: &str, files: &str) -> Vec<Value> {
    let boot: HashMap<&str, &str> = files
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            Some((w.next()?, w.next()?))
        })
        .collect();
    units
        .lines()
        .filter_map(|l| {
            let mut w = l.trim_start_matches(['●', '*', ' ']).split_whitespace();
            let (unit, load, active, sub) = (w.next()?, w.next()?, w.next()?, w.next()?);
            (load == "loaded").then(|| {
                json!({ "name": unit, "active": active, "sub": sub, "boot": boot.get(unit),
                        "about": w.collect::<Vec<_>>().join(" ") })
            })
        })
        .collect()
}
pub async fn services() -> Res<Json<Value>> {
    let flags = ["--type=service", "--no-legend", "--plain", "--no-pager"];
    let units = argv("systemctl", &[&["list-units", "--all"][..], &flags].concat());
    let files = argv("systemctl", &[&["list-unit-files"][..], &flags].concat());
    let (u, f) = tokio::join!(run_ok(&units, 10), run_ok(&files, 10));
    Ok(Json(json!(parse_units(&u?, &f.unwrap_or_default()))))
}
#[derive(Deserialize)]
pub struct Unit {
    name: String,
    action: String,
}
fn vital(unit: &str) -> bool {
    let n = unit.trim_end_matches(".service");
    ["ssh", "sshd", "praxel-os", "dbus", "dbus-broker", "NetworkManager", "networking", "iscsid"].contains(&n)
        || n.starts_with("systemd-")
}
pub async fn service_act(State(app): State<Shared>, Json(b): Json<Unit>) -> Res<Json<Value>> {
    check_name(&b.name, "-_.@:\\")?;
    if !["start", "stop", "restart", "enable", "disable"].contains(&b.action.as_str()) {
        return Err(bad("Unknown action"));
    }
    if ["stop", "disable"].contains(&b.action.as_str()) && vital(&b.name) {
        return Err(conflict(format!("{} is needed to reach this server, so it stays on", b.name)));
    }
    run_ok(&privileged("systemctl", &[&b.action, "--", &b.name]), 60).await?;
    app.audit(&format!("service-{}", b.action), &b.name);
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct LogQuery {
    #[serde(default)]
    unit: String,
    #[serde(default)]
    errors: Option<String>,
}
pub async fn logs(Query(q): Query<LogQuery>) -> Res<Json<Value>> {
    let mut a = vec!["-n", "400", "--no-pager", "-o", "short-iso"];
    if !q.unit.is_empty() {
        check_name(&q.unit, "-_.@:\\")?;
        a.extend(["-u", &q.unit]);
    }
    if q.errors.is_some() {
        a.extend(["-p", "err"]);
    }
    Ok(Json(json!({ "text": run_ok(&privileged("journalctl", &a), 20).await? })))
}

// ---- Updates and power ----
fn parse_apt(s: &str) -> Vec<Value> {
    s.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once('/')?;
            let mut w = rest.split_whitespace();
            let (source, to) = (w.next()?, w.next()?);
            let from = rest.split("upgradable from: ").nth(1).map(|x| x.trim_end_matches(']'));
            Some(json!({ "name": name, "to": to, "from": from, "security": source.contains("-security") }))
        })
        .collect()
}
fn parse_dnf(s: &str) -> Vec<Value> {
    let mut alone = None; // A long name has its line to itself, and the rest follows on the next.
    s.lines()
        .take_while(|l| !l.starts_with("Obsoleting"))
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let (name, to) = match (w.as_slice(), alone.take()) {
                ([n], _) if n.contains('.') => {
                    alone = Some(*n);
                    return None;
                }
                ([to, _], Some(n)) => (n, *to),
                ([n, to, _], _) if n.contains('.') => (*n, *to),
                _ => return None,
            };
            let name = name.rsplit_once('.').map_or(name, |x| x.0);
            Some(json!({ "name": name, "to": to, "from": null, "security": false }))
        })
        .collect()
}
/// Set when Oracle Linux says that its updates need a restart. Ubuntu and Debian leave a file.
static RESTART: AtomicBool = AtomicBool::new(false);
fn restart_needed() -> bool {
    RESTART.load(Relaxed) || std::path::Path::new("/var/run/reboot-required").exists()
}
/// What is new in the lists this server already has, like `apt list`. "Check now" and a timer of the
/// system bring fresh lists. None: there are no lists yet.
async fn dnf_updates() -> Res<Option<Vec<Value>>> {
    let dnf = |more: &[&str]| privileged("dnf", &[&["-q", "-C"], more].concat());
    let again = run(&dnf(&["needs-restarting", "-r"]), 60).await;
    RESTART.store(again.is_ok_and(|o| o.out.contains("Reboot is required")), Relaxed);
    let all = run(&dnf(&["check-update"]), 180).await?;
    let mut list = match all.code {
        0 => return Ok(Some(vec![])),
        100 => parse_dnf(&all.out),
        _ if all.err.contains("no cache for") => return Ok(None),
        _ => return Err(failed(all.err.trim().chars().take(600).collect::<String>())),
    };
    let urgent = parse_dnf(&run(&dnf(&["--security", "check-update"]), 180).await?.out);
    for p in &mut list {
        p["security"] = json!(urgent.iter().any(|u| u["name"] == p["name"]));
    }
    Ok(Some(list))
}
pub async fn updates() -> Res<Json<Value>> {
    let list = if has("apt") {
        Some(parse_apt(&run_ok(&argv("apt", &["list", "--upgradable"]), 60).await?))
    } else if has("dnf") {
        dnf_updates().await?
    } else {
        return Err(failed("Updates work on systems with apt or dnf, such as Ubuntu, Debian, Fedora and Oracle Linux"));
    };
    Ok(Json(json!({ "checked": list.is_some(), "packages": list.unwrap_or_default(), "reboot": restart_needed() })))
}
#[derive(Deserialize)]
pub struct Do {
    action: String,
}
pub async fn update_act(State(app): State<Shared>, Json(b): Json<Do>) -> Res<Json<Value>> {
    use jobs::Step;
    let apt = has("apt-get");
    let refresh = if apt { privileged("apt-get", &["update"]) } else { privileged("dnf", &["--refresh", "makecache"]) };
    let (title, steps) = match b.action.as_str() {
        "refresh" => ("Check for updates", vec![Step::new(refresh).whole()]),
        "upgrade" if apt => {
            let quiet = |cmd: &[&str]| {
                Step::new(privileged("env", &[&["DEBIAN_FRONTEND=noninteractive", "NEEDRESTART_MODE=l"], cmd].concat()))
                    .whole()
            };
            // The first one finishes what a power cut left halfway. Otherwise apt refuses everything.
            let steps = vec![
                quiet(&["dpkg", "--force-confold", "--configure", "-a"]),
                Step::new(refresh).whole(),
                quiet(&["apt-get", "-y", "-o", "Dpkg::Options::=--force-confold", "upgrade"]),
            ];
            ("Install updates", steps)
        }
        "upgrade" => ("Install updates", vec![Step::new(privileged("dnf", &["-y", "upgrade"])).whole()]),
        _ => return Err(bad("Unknown action")),
    };
    Ok(Json(json!({ "job": jobs::start(&app, title, Some("system-updates"), steps, |_, _| {})? })))
}
pub async fn power(State(app): State<Shared>, Json(b): Json<Do>) -> Res<Json<Value>> {
    let arg = match b.action.as_str() {
        "reboot" => "reboot",
        "shutdown" => "poweroff",
        _ => return Err(bad("Unknown action")),
    };
    if let Some(what) = jobs::busy(&app) {
        return Err(conflict(&format!("Still busy: {what}. Wait until it is finished. Activity shows how far it is")));
    }
    app.audit("power", arg);
    run_ok(&privileged("systemctl", &[arg]), 20).await?;
    Ok(Json(json!({ "ok": true })))
}

// ---- Network ----
/// Listening sockets grouped by port, from `ss -H -tulpn`.
fn parse_ss(s: &str) -> Vec<Value> {
    let mut m: BTreeMap<(u16, String), (bool, String)> = BTreeMap::new();
    for l in s.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let (Some(proto), Some((addr, port))) = (w.first(), w.get(4).and_then(|a| a.rsplit_once(':'))) else {
            continue;
        };
        let Ok(port) = port.parse() else { continue };
        let local = addr.starts_with("127.") || addr == "[::1]";
        let who = l.split("((\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("");
        let e = m.entry((port, proto.to_string())).or_insert((true, String::new()));
        e.0 &= local;
        if e.1.is_empty() {
            e.1 = who.into();
        }
    }
    m.into_iter()
        .map(|((port, proto), (local, who))| json!({ "port": port, "proto": proto, "local": local, "by": who }))
        .collect()
}
const TAG: &str = "praxelos";
/// Ports accepted by an iptables INPUT chain, and whether PraxelOS added them.
fn parse_iptables(s: &str) -> Vec<Value> {
    s.lines()
        .filter(|l| l.starts_with("-A INPUT") && l.ends_with("-j ACCEPT"))
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let after = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).copied();
            let mine = after("--comment").is_some_and(|c| c.trim_matches('"') == TAG);
            Some(json!({ "port": after("--dport")?, "proto": after("-p")?, "mine": mine }))
        })
        .collect()
}
/// What `firewall-cmd --list-all` lets in: ports, and services by name such as ssh.
fn parse_firewalld(s: &str, about: impl Fn(&str) -> String) -> Vec<Value> {
    let words = |key| s.lines().find_map(|l| l.trim().strip_prefix(key)).unwrap_or("").split_whitespace();
    let mut v = Vec::new();
    for name in words("services:") {
        // <port protocol="tcp" port="22"/>
        let text = about(name);
        let n = v.len();
        for p in text.split("<port ").skip(1).filter_map(|p| p.split('>').next()) {
            let get = |k: &str| p.split(k).nth(1).and_then(|x| x.split('"').next());
            if let (Some(port), Some(proto)) = (get(" port=\"").or(get("port=\"")), get("protocol=\"")) {
                v.push(json!({ "port": port, "proto": proto, "mine": false }));
            }
        }
        if v.len() == n {
            v.push(json!({ "port": name, "proto": "", "mine": false }));
        }
    }
    v.extend(
        words("ports:")
            .filter_map(|x| x.split_once('/'))
            .map(|(port, proto)| json!({ "port": port, "proto": proto, "mine": true })),
    );
    v
}
async fn firewall_kind() -> &'static str {
    let on = |o: Res<Output>, word: &str| o.is_ok_and(|o| o.ok && o.out.contains(word));
    if has("firewall-cmd") && on(run(&argv("systemctl", &["is-active", "firewalld"]), 8).await, "active") {
        "firewalld"
    } else if has("ufw") && on(run(&privileged("ufw", &["status"]), 8).await, "Status: active") {
        "ufw"
    } else {
        "iptables"
    }
}
pub async fn network() -> Res<Json<Value>> {
    let ports = run_ok(&privileged("ss", &["-H", "-tulpn"]), 10).await.map(|s| parse_ss(&s));
    let kind = firewall_kind().await;
    let pair = |x: &str| {
        let (port, proto) = x.split_once('/')?;
        Some(json!({ "port": port, "proto": proto, "mine": true }))
    };
    let rules = match kind {
        "firewalld" => run_ok(&privileged("firewall-cmd", &["--list-all"]), 30).await.map(|s| {
            // The names come from firewalld itself, so they are plain words.
            parse_firewalld(&s, |n| {
                std::fs::read_to_string(format!("/usr/lib/firewalld/services/{n}.xml")).unwrap_or_default()
            })
        }),
        "ufw" => run_ok(&privileged("ufw", &["status"]), 8).await.map(|s| {
            s.lines()
                .filter(|l| l.contains("ALLOW") && !l.contains("(v6)"))
                .filter_map(|l| pair(l.split_whitespace().next()?))
                .collect()
        }),
        _ => run_ok(&privileged("iptables", &["-S", "INPUT"]), 8).await.map(|s| parse_iptables(&s)),
    };
    let err = |r: &Res<Vec<Value>>| r.as_ref().err().map(|e| e.1.clone());
    Ok(Json(json!({ "firewall": kind, "ports_error": err(&ports), "rules_error": err(&rules),
                    "ports": ports.unwrap_or_default(), "rules": rules.unwrap_or_default() })))
}
#[derive(Deserialize)]
pub struct Port {
    port: u16,
    proto: String,
    open: bool,
}
pub async fn firewall(State(app): State<Shared>, Json(b): Json<Port>) -> Res<Json<Value>> {
    if b.port == 0 || !["tcp", "udp"].contains(&b.proto.as_str()) {
        return Err(bad("Choose a port from 1 to 65535"));
    }
    if !b.open && b.port == 22 {
        return Err(conflict("Port 22 is how you reach this server over SSH, so it stays open"));
    }
    let (port, pair) = (b.port.to_string(), format!("{}/{}", b.port, b.proto));
    match firewall_kind().await {
        "firewalld" => {
            let flag = format!("--{}-port={pair}", if b.open { "add" } else { "remove" });
            // For later, and for now. A reload would do both, but it also drops Docker's rules for a moment.
            run_ok(&privileged("firewall-cmd", &["--permanent", &flag]), 40).await?;
            run_ok(&privileged("firewall-cmd", &[&flag]), 40).await?;
        }
        "ufw" => {
            let a: &[&str] = if b.open { &["allow", &pair] } else { &["delete", "allow", &pair] };
            run_ok(&privileged("ufw", a), 15).await?;
        }
        _ => {
            let rule =
                ["-p", &b.proto, "-m", &b.proto, "--dport", &port, "-m", "comment", "--comment", TAG, "-j", "ACCEPT"];
            let with = |head: &[&str]| privileged("iptables", &[head, &rule].concat());
            let exists = run(&with(&["-C", "INPUT"]), 8).await?.ok;
            if b.open && !exists {
                // Oracle's images end the chain with REJECT, so a new rule must go first.
                run_ok(&with(&["-I", "INPUT", "1"]), 8).await?;
            } else if !b.open {
                if !exists {
                    return Err(conflict("PraxelOS did not add that rule, so it leaves it alone"));
                }
                run_ok(&with(&["-D", "INPUT"]), 8).await?;
            }
            if has("netfilter-persistent") {
                run_ok(&privileged("netfilter-persistent", &["save"]), 15).await?;
            }
        }
    }
    app.audit(if b.open { "port-open" } else { "port-close" }, &pair);
    Ok(Json(json!({ "ok": true })))
}

// ---- Scheduled tasks ----
async fn crontab() -> Res<String> {
    let o = run(&argv("crontab", &["-l"]), 8).await?;
    if !o.ok && !o.err.contains("no crontab") {
        return Err(failed(o.err));
    }
    Ok(o.out)
}
pub async fn cron() -> Res<Json<Value>> {
    Ok(Json(json!({ "text": crontab().await? })))
}
#[derive(Deserialize)]
pub struct Cron {
    text: String,
    /// What the page started from.
    was: Option<String>,
}
pub async fn cron_save(State(app): State<Shared>, Json(b): Json<Cron>) -> Res<Json<Value>> {
    let is = crontab().await?;
    if b.was.is_some_and(|w| w != is) {
        return Err(conflict(
            "The schedule was changed somewhere else meanwhile. This is how it looks now, so make your change again",
        ));
    }
    if is.contains('\u{FFFD}') {
        return Err(conflict("Your crontab holds characters that are not UTF-8, and they would be lost here. Change it with crontab -e in the terminal"));
    }
    let text = format!("{}\n", b.text.replace("\r\n", "\n").trim_end());
    let o = run_in(&argv("crontab", &["-"]), Some(&text), 8).await?;
    if !o.ok {
        return Err(bad(o.err));
    }
    app.audit("cron", "Scheduled tasks changed");
    Ok(Json(json!({ "ok": true })))
}

// ---- Things that need attention ----
pub async fn alerts(State(app): State<Shared>) -> Json<Value> {
    Json(json!(all_alerts(&app).await))
}
pub async fn all_alerts(app: &Shared) -> Vec<Value> {
    let limit = crate::notify::limits(app);
    let snap = metrics::snapshot(&app.metrics.lock());
    let mut v: Vec<Value> = vec![];
    let mut add = |level: &str, text: String, open: &str| v.push(json!({ "level": level, "text": text, "open": open }));
    for d in snap["disks"].as_array().into_iter().flatten() {
        let p = d["pct"].as_f64().unwrap_or(0.0);
        if p >= limit.disk as f64 {
            let level = if p >= 95.0 { "error" } else { "warning" };
            add(level, format!("Disk {} is {p:.0}% full", d["mount"].as_str().unwrap_or("")), "monitor");
        }
    }
    let (used, total) = (snap["mem"]["used"].as_f64(), snap["mem"]["total"].as_f64());
    if let (Some(u), Some(t)) = (used, total) {
        if t > 0.0 && u * 100.0 / t >= limit.mem as f64 {
            add("warning", format!("Memory is {:.0}% used", u * 100.0 / t), "monitor");
        }
    }
    let load =
        snap["load"][1].as_f64().unwrap_or(0.0) * 100.0 / snap["cores"].as_array().map_or(1, |c| c.len().max(1)) as f64;
    if load >= limit.cpu as f64 {
        add("warning", "The processor has been busy for five minutes".into(), "monitor");
    }
    let failed = argv("systemctl", &["--failed", "--type=service", "--no-legend", "--plain", "--no-pager"]);
    if let Ok(o) = run(&failed, 8).await {
        for u in o.out.lines().filter_map(|l| l.split_whitespace().next()) {
            add("error", format!("{u} has failed"), "services");
        }
    }
    if restart_needed() {
        add("info", "Restart the server to finish installing updates".into(), "updates");
    }
    v.extend(crate::admin::cert_alerts(app));
    v.extend(crate::notify::fleet_alerts(app));
    v
}
#[derive(Deserialize)]
pub struct Url {
    url: String,
}
/// Is one of your sites answering? Any reply below 500 counts as up.
pub async fn check(Query(q): Query<Url>) -> Res<Json<Value>> {
    if !(q.url.starts_with("https://") || q.url.starts_with("http://")) || q.url.len() > 500 {
        return Err(bad("Use a web address that starts with https://"));
    }
    let fmt = "%{http_code} %{time_total}";
    let c = argv("curl", &["-s", "-o", "/dev/null", "-m", "8", "--proto", "=http,https", "-w", fmt, "--", &q.url]);
    let o = run(&c, 10).await?;
    let mut w = o.out.split_whitespace();
    let code: u32 = w.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let ms = w.next().and_then(|x| x.parse::<f64>().ok()).map(|x| (x * 1000.0) as u64);
    Ok(Json(json!({ "up": (1..500).contains(&code), "code": code, "ms": ms })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units() {
        let v = parse_units(
            "nginx.service loaded active running A web server\ngone.service not-found inactive dead gone\n",
            "nginx.service enabled enabled\n",
        );
        assert_eq!(v.len(), 1);
        assert_eq!((v[0]["boot"].as_str(), v[0]["about"].as_str()), (Some("enabled"), Some("A web server")));
    }
    #[test]
    fn apt() {
        let v = parse_apt("Listing...\ncurl/noble-updates,noble-security 8.5.0-2 arm64 [upgradable from: 8.5.0-1]\n");
        assert_eq!(v, vec![json!({"name":"curl","to":"8.5.0-2","from":"8.5.0-1","security":true})]);
    }
    #[test]
    fn dnf() {
        let v = parse_dnf("\ngnutls.x86_64   3.8.10-10.el9_9   ol9_baseos_latest\npython3-a-name-too-long-for-its-column.noarch\n      \
                           1.2-3.el9   ol9_appstream\nSecurity: kernel-uek-6.12 is an installed security update\nObsoleting Packages\n\
                           old.noarch   1   repo\n");
        assert_eq!(
            v,
            vec![
                json!({"name":"gnutls","to":"3.8.10-10.el9_9","from":null,"security":false}),
                json!({"name":"python3-a-name-too-long-for-its-column","to":"1.2-3.el9","from":null,"security":false})
            ]
        );
    }
    #[test]
    fn oracle_linux_rules() {
        let s = "public\n  target: default\n  services: cockpit ssh\n  ports: 8443/tcp 5353/udp\n  forward-ports: \n  source-ports: 1/tcp\n";
        let about = |n: &str| {
            if n == "ssh" {
                "<service>\n <port protocol=\"tcp\" port=\"22\"/>\n</service>".into()
            } else {
                String::new()
            }
        };
        assert_eq!(
            parse_firewalld(s, about),
            vec![
                json!({"port":"cockpit","proto":"","mine":false}),
                json!({"port":"22","proto":"tcp","mine":false}),
                json!({"port":"8443","proto":"tcp","mine":true}),
                json!({"port":"5353","proto":"udp","mine":true})
            ]
        );
    }
    #[test]
    fn sockets() {
        let s =
            "tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:((\"sshd\",pid=1,fd=3))\ntcp LISTEN 0 128 [::]:22 [::]:*\n\
                 tcp LISTEN 0 128 127.0.0.1:7700 0.0.0.0:* users:((\"praxel-os\",pid=2,fd=3))";
        let v = parse_ss(s);
        assert_eq!(v[0], json!({"port":22,"proto":"tcp","local":false,"by":"sshd"}));
        assert_eq!(v[1], json!({"port":7700,"proto":"tcp","local":true,"by":"praxel-os"}));
    }
    #[test]
    fn oracle_ubuntu_rules() {
        let s = "-P INPUT ACCEPT\n-A INPUT -p tcp -m tcp --dport 80 -m comment --comment praxelos -j ACCEPT\n\
                 -A INPUT -p tcp -m state --state NEW -m tcp --dport 22 -j ACCEPT\n-A INPUT -j REJECT --reject-with icmp-host-prohibited";
        let v = parse_iptables(s);
        assert_eq!(
            v,
            vec![json!({"port":"80","proto":"tcp","mine":true}), json!({"port":"22","proto":"tcp","mine":false})]
        );
    }
    #[test]
    fn vital_services_stay_on() {
        assert!(vital("ssh.service") && vital("systemd-networkd.service") && !vital("nginx.service"));
    }
}
