//! Other servers over SSH: with this server's key, a key you paste, or a password.
//! Passwords and pasted keys are kept encrypted in the vault.
use crate::{files::home, util::*, vault, Shared};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Host {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub user: String,
    pub host: String,
    pub port: u16,
    /// "" uses this server's own key, "password" and "key" use the vault.
    #[serde(default)]
    pub auth: String,
}
fn secret(id: &str) -> String {
    format!("ssh-{id}")
}
/// ssh runs this program again to ask for a password. It reads the vault itself,
/// so the password is never in an argument or an environment variable.
pub fn askpass(dir: &std::path::Path, id: &str, prompt: &str) -> i32 {
    match vault::get(dir, &secret(id)) {
        Some(p) if prompt.to_lowercase().contains("password") => {
            println!("{p}");
            0
        }
        _ => 1,
    }
}
fn agent_sock(app: &Shared) -> String {
    app.dir.join("agent.sock").to_string_lossy().into()
}
/// Pasted keys live only in memory, inside our own ssh-agent.
async fn load_key(app: &Shared, h: &Host) -> Res<String> {
    let public = app.dir.join("keys").join(format!("{}.pub", h.id));
    let sock = agent_sock(app);
    let _one = app.agent.lock().await;
    let agent = |c: &str, args: &[&str]| {
        let mut v = vec!["env".to_string(), format!("SSH_AUTH_SOCK={sock}")];
        v.extend(argv(c, args));
        v
    };
    let listed = run(&agent("ssh-add", &["-L"]), 5).await?;
    if listed.code == 2 {
        let _ = std::fs::remove_file(&sock);
        let c = tokio::process::Command::new("ssh-agent")
            .args(["-D", "-a", &sock])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| failed("ssh-agent is not installed on this server"))?;
        *app.agent_pid.lock() = c.id();
        for _ in 0..40 {
            if std::path::Path::new(&sock).exists() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }
    let known = std::fs::read_to_string(&public).unwrap_or_default();
    let blob = known.split_whitespace().nth(1).unwrap_or("-").to_string();
    if listed.ok && listed.out.contains(&blob) {
        return Ok(public.to_string_lossy().into());
    }
    let key = vault::get(&app.dir, &secret(&h.id)).ok_or_else(|| failed("The key for this server is missing"))?;
    let before: Vec<String> = listed.out.lines().map(String::from).collect();
    let add = run_in(&agent("ssh-add", &["-q", "-"]), Some(&format!("{}\n", key.trim())), 10).await?;
    if !add.ok {
        return Err(bad("That private key cannot be used. Paste one without a passphrase"));
    }
    let after = run_ok(&agent("ssh-add", &["-L"]), 5).await?;
    let line = after.lines().find(|l| !before.iter().any(|b| b == l)).or(after.lines().last());
    std::fs::create_dir_all(app.dir.join("keys"))?;
    write_atomic(&public, line.unwrap_or_default().as_bytes())?;
    Ok(public.to_string_lossy().into())
}
/// The ssh command for a server, ready for a remote command to be added.
pub async fn ssh(app: &Shared, h: &Host, flags: &[&str]) -> Res<Vec<String>> {
    let mut v: Vec<String> = vec!["env".into()];
    let mut opt: Vec<String> = argv(
        "-o",
        &[
            "StrictHostKeyChecking=accept-new",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ServerAliveInterval=20",
            "-o",
            "ServerAliveCountMax=3",
        ],
    );
    if h.auth == "password" {
        let exe = std::env::current_exe()?;
        v.extend([
            format!("SSH_ASKPASS={}", exe.display()),
            "SSH_ASKPASS_REQUIRE=force".into(),
            "DISPLAY=:0".into(),
            format!("PRAXEL_ASK={}", h.id),
            format!("PRAXEL_DATA={}", app.dir.display()),
        ]);
        opt.extend(argv(
            "-o",
            &[
                "PreferredAuthentications=password,keyboard-interactive",
                "-o",
                "PubkeyAuthentication=no",
                "-o",
                "NumberOfPasswordPrompts=1",
            ],
        ));
    } else {
        opt.extend(argv("-o", &["BatchMode=yes"]));
    }
    if h.auth == "key" {
        let public = load_key(app, h).await?;
        opt.extend([
            "-i".into(),
            public,
            "-o".into(),
            "IdentitiesOnly=yes".into(),
            "-o".into(),
            format!("IdentityAgent={}", agent_sock(app)),
        ]);
    }
    // One connection per server is kept for a minute, so browsing its files is quick.
    // The id changes with the credentials, so an old connection is never reused.
    opt.extend(argv("-o", &["ControlMaster=auto", "-o", "ControlPersist=60", "-o"]));
    opt.push(format!("ControlPath={}/cm-{}", app.dir.display(), h.id));
    v.extend(argv("ssh", flags));
    v.extend(opt);
    v.extend(["-p".into(), h.port.to_string(), format!("{}@{}", h.user, h.host)]);
    Ok(v)
}
/// Run a script on the server. Arguments are quoted, so names cannot become commands.
pub async fn sh(app: &Shared, h: &Host, script: &str, args: &[&str]) -> Res<Vec<String>> {
    let mut c = ssh(app, h, &["-T"]).await?;
    c.push(remote(script, args));
    Ok(c)
}
pub fn remote(script: &str, args: &[&str]) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let args: Vec<String> = args.iter().map(|a| q(a)).collect();
    format!("sh -c {} sh {}", q(script), args.join(" "))
}
pub fn load(app: &Shared) -> Vec<Host> {
    read_json(&app.dir.join("hosts.json")).unwrap_or_default()
}
pub fn find(app: &Shared, id: &str) -> Res<Host> {
    load(app).into_iter().find(|h| h.id == id).ok_or_else(|| not_found("Unknown server"))
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let key =
        ["id_ed25519.pub", "id_rsa.pub"].iter().find_map(|k| std::fs::read_to_string(home().join(".ssh").join(k)).ok());
    Json(json!({ "hosts": load(&app), "key": key }))
}
#[derive(Deserialize)]
pub struct New {
    #[serde(flatten)]
    host: Host,
    #[serde(default)]
    secret: String,
    /// Only try the connection, keep nothing.
    #[serde(default)]
    test: bool,
}
pub async fn add(State(app): State<Shared>, Json(b): Json<New>) -> Res<Json<Value>> {
    let mut h = b.host;
    check_name(&h.user, "-_.")?;
    // A leading dash can never pass, so ssh sees no extra options.
    check_name(&h.host, "-_.:")?;
    if h.name.trim().is_empty() || h.name.len() > 60 || h.port == 0 {
        return Err(bad("Fill in a name, address and port"));
    }
    if !["", "password", "key"].contains(&h.auth.as_str()) || (h.auth.is_empty() != b.secret.is_empty()) {
        return Err(bad("Enter the password or key for this server"));
    }
    h.id = random_hex(6);
    vault::put(&app.dir, &secret(&h.id), &b.secret)?;
    if b.test {
        let r = async { run_ok(&sh(&app, &h, "uname -srm", &[]).await?, 15).await }.await;
        forget(&app, &h.id);
        return r.map(|s| Json(json!({ "system": s.trim() })));
    }
    change(&app.dir.join("hosts.json"), |all: &mut Vec<Host>| {
        all.push(h.clone());
        Ok(())
    })?;
    app.audit("server-add", &format!("{}@{}", h.user, h.host));
    Ok(Json(json!(h)))
}
fn forget(app: &Shared, id: &str) {
    let _ = vault::put(&app.dir, &secret(id), "");
    let _ = std::fs::remove_file(app.dir.join("keys").join(format!("{id}.pub")));
    let _ = std::fs::remove_file(app.dir.join(format!("cm-{id}")));
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    find(&app, &id)?;
    change(&app.dir.join("hosts.json"), |all: &mut Vec<Host>| {
        all.retain(|h| h.id != id);
        Ok(())
    })?;
    forget(&app, &id);
    app.fleet.lock().remove(&id);
    app.audit("server-remove", &id);
    Ok(Json(json!({ "ok": true })))
}
pub async fn make_key(State(app): State<Shared>) -> Res<Json<Value>> {
    let dir = home().join(".ssh");
    let key = dir.join("id_ed25519");
    if key.exists() {
        return Err(conflict("This server already has a key"));
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    let path = key.to_string_lossy();
    run_ok(&argv("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", "praxelos", "-f", &path]), 20).await?;
    app.audit("ssh-key", "Created a key for connecting to other servers");
    Ok(Json(json!({ "key": std::fs::read_to_string(dir.join("id_ed25519.pub"))? })))
}

const PROBE: &str = "cat /proc/loadavg; nproc; grep -E 'MemTotal|MemAvailable' /proc/meminfo; \
                     df -PB1 / | tail -1; cut -d. -f1 /proc/uptime; \
                     awk 'NR>2 && $1 !~ /^(lo|veth|docker|br-)/ {r+=$2; t+=$10} END {printf \"%.0f %.0f\\n\", r, t}' /proc/net/dev";
fn parse(s: &str) -> Option<Value> {
    let l: Vec<&str> = s.lines().collect();
    let num = |x: &str| x.split_whitespace().find_map(|w| w.parse::<u64>().ok());
    let load: f64 = l.first()?.split(' ').next()?.parse().ok()?;
    let cores = num(l.get(1)?)?.max(1);
    let (total, avail) = (num(l.get(2)?)?, num(l.get(3)?)?);
    let df: Vec<&str> = l.get(4)?.split_whitespace().collect();
    let (size, used): (u64, u64) = (df.get(1)?.parse().ok()?, df.get(2)?.parse().ok()?);
    let net: Vec<u64> = l.get(6).unwrap_or(&"").split(' ').filter_map(|x| x.parse().ok()).collect();
    Some(json!({ "load": load, "cores": cores,
        "cpu": (load * 100.0 / cores as f64).min(100.0).round(),
        "mem": total.saturating_sub(avail) * 100 / total.max(1), "mem_total": total * 1024,
        "disk": used * 100 / size.max(1), "disk_total": size, "uptime": num(l.get(5)?)?,
        "rx": net.first(), "tx": net.get(1) }))
}
pub async fn probe(app: &Shared, h: &Host) -> Res<Value> {
    let out = run_ok(&sh(app, h, PROBE, &[]).await?, 20).await?;
    parse(&out).ok_or_else(|| failed("This server answered, but is not a Linux system PraxelOS can read"))
}
pub async fn status(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let h = find(&app, &id)?;
    probe(&app, &h).await.map(Json)
}
const DETAIL: &str = "ps -eo pid,user,pcpu,pmem,comm --sort=-pcpu | head -16; echo ==; \
    systemctl list-units --type=service --all --no-legend --plain --no-pager 2>/dev/null | awk '{print $1, $3, $4}'";
/// Processes and services of another server.
pub async fn detail(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let h = find(&app, &id)?;
    let out = run_ok(&sh(&app, &h, DETAIL, &[]).await?, 20).await?;
    let (ps, units) = out.split_once("==\n").unwrap_or((&out, ""));
    let rows =
        |s: &str| -> Vec<Vec<String>> { s.lines().map(|l| l.split_whitespace().map(String::from).collect()).collect() };
    Ok(Json(json!({ "processes": rows(ps).split_first().map(|x| x.1), "services": rows(units) })))
}
#[derive(Deserialize)]
pub struct Unit {
    name: String,
    action: String,
}
pub async fn service(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Unit>) -> Res<Json<Value>> {
    check_name(&b.name, "-_.@:\\")?;
    if !["start", "stop", "restart"].contains(&b.action.as_str()) {
        return Err(bad("Unknown action"));
    }
    let h = find(&app, &id)?;
    let script = "if [ \"$(id -u)\" = 0 ]; then systemctl \"$1\" \"$2\"; else sudo -n systemctl \"$1\" \"$2\"; fi";
    run_ok(&sh(&app, &h, script, &[&b.action, &b.name]).await?, 60).await?;
    app.audit("service", &format!("{} {} on {}", b.action, b.name, h.name));
    Ok(Json(json!({ "ok": true })))
}
pub async fn fleet(State(app): State<Shared>) -> Json<Value> {
    let f = app.fleet.lock();
    Json(load(&app).into_iter().map(|h| json!({ "id": h.id, "name": h.name, "state": f.get(&h.id) })).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn probe_output() {
        let s = "0.50 0.4 0.3 1/200 999\n2\nMemTotal: 1000 kB\nMemAvailable: 250 kB\n/dev/sda1 200 50 150 25% /\n86400\n5 6\n";
        let v = super::parse(s).unwrap();
        assert_eq!((v["cpu"].as_f64(), v["mem"].as_u64()), (Some(25.0), Some(75)));
        assert_eq!((v["disk"].as_u64(), v["uptime"].as_u64()), (Some(25), Some(86400)));
        assert_eq!(v["tx"].as_u64(), Some(6));
        assert_eq!(super::remote("echo \"$1\"", &["a'; rm x"]), "sh -c 'echo \"$1\"' sh 'a'\\''; rm x'");
        assert!(super::parse("garbage").is_none());
    }
}
