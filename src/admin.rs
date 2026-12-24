//! People and SSH keys on this server, DNS at Cloudflare, and certificate checks.
use crate::{files::home, util::*, vault, web, Shared};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Digest;

// ---- Users ----
fn passwd() -> Vec<(String, u32, String, String)> {
    let s = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    s.lines()
        .filter_map(|l| {
            let v: Vec<&str> = l.split(':').collect();
            Some((v.first()?.to_string(), v.get(2)?.parse().ok()?, v.get(5)?.to_string(), v.get(6)?.to_string()))
        })
        .collect()
}
fn me() -> String {
    let id = unsafe { libc::geteuid() };
    passwd().into_iter().find(|u| u.1 == id).map(|u| u.0).unwrap_or_default()
}
fn admins() -> (String, Vec<String>) {
    let s = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let group = if s.lines().any(|l| l.starts_with("sudo:")) { "sudo" } else { "wheel" };
    let line = s.lines().find(|l| l.starts_with(&format!("{group}:"))).unwrap_or("");
    (group.into(), line.rsplit(':').next().unwrap_or("").split(',').map(String::from).collect())
}
pub async fn users() -> Res<Json<Value>> {
    let (admins, me) = (admins().1, me());
    // Only the end date and whether there is a password are used; the hashes go nowhere.
    let shadow = run_ok(&privileged("getent", &["shadow"]), 10).await.unwrap_or_default();
    let today = crate::util::now() / 86400;
    let v: Vec<Value> = passwd()
        .into_iter()
        .filter(|u| (1000..60000).contains(&u.1))
        .map(|(name, id, home, shell)| {
            let line: Vec<&str> =
                shadow.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|v| v[0] == name).unwrap_or_default();
            let ended = line.get(7).and_then(|d| d.parse::<u64>().ok()).is_some_and(|d| d <= today);
            let blocked = ended || shell.ends_with("nologin") || shell.ends_with("false");
            let pw = line.get(1).map(|p| p.starts_with('$'));
            json!({ "admin": admins.contains(&name), "me": name == me, "name": name, "id": id, "home": home,
                    "blocked": blocked, "password": pw })
        })
        .collect();
    Ok(Json(json!(v)))
}
#[derive(Deserialize)]
pub struct User {
    name: String,
    action: String,
    #[serde(default)]
    key: String,
}
pub async fn user_act(State(app): State<Shared>, Json(b): Json<User>) -> Res<Json<Value>> {
    let ok = b.name.len() <= 32
        && b.name.starts_with(|c: char| c.is_ascii_lowercase())
        && b.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c));
    if !ok {
        return Err(bad("Use a name of lowercase letters, numbers and dashes"));
    }
    let n = b.name.as_str();
    let all = passwd();
    let old = all.iter().find(|u| u.0 == n);
    let (group, _) = admins();
    if b.action == "add" {
        if old.is_some() {
            return Err(conflict("That name is already used on this server"));
        }
        let key = parse_key(&b.key)?.0;
        run_ok(&privileged("useradd", &["-m", "-s", "/bin/bash", "--", n]), 20).await?;
        let dir = passwd().into_iter().find(|u| u.0 == n).map(|u| u.2).unwrap_or(format!("/home/{n}")) + "/.ssh";
        run_ok(&privileged("install", &["-d", "-m", "700", "-o", n, "-g", n, &dir]), 10).await?;
        let f = format!("{dir}/authorized_keys");
        run_in(&privileged("tee", &["--", &f]), Some(&format!("{key}\n")), 10).await?;
        run_ok(&privileged("chown", &[&format!("{n}:{n}"), &f]), 10).await?;
        run_ok(&privileged("chmod", &["600", &f]), 10).await?;
    } else {
        match old {
            Some(u) if (1000..60000).contains(&u.1) && *n != *me() => {}
            _ => return Err(conflict("PraxelOS runs as that account or the system needs it, so it stays as it is")),
        }
        match b.action.as_str() {
            "admin" => run_ok(&privileged("usermod", &["-aG", &group, "--", n]), 10).await?,
            "not-admin" => run_ok(&privileged("gpasswd", &["-d", n, &group]), 10).await?,
            // An expired account refuses SSH keys too; locking the password alone would not.
            "block" => run_ok(&privileged("usermod", &["-L", "-e", "1", "--", n]), 10).await?,
            "unblock" => run_ok(&privileged("usermod", &["-e", "", "--", n]), 10).await?,
            "remove" => run_ok(&privileged("userdel", &["--", n]), 20).await?,
            _ => return Err(bad("Unknown action")),
        };
    }
    app.audit(&format!("user-{}", b.action), n);
    Ok(Json(json!({ "ok": true })))
}

// ---- Keys that may sign in as this account ----
/// Returns the clean line, its fingerprint as ssh-keygen shows it, and the comment.
fn parse_key(line: &str) -> Res<(String, String, String)> {
    let wrong = || bad("Paste one public key. It starts with ssh-ed25519 or ssh-rsa");
    let l = line.trim();
    let mut w = l.split_whitespace();
    let (kind, blob) = (w.next().ok_or_else(wrong)?, w.next().ok_or_else(wrong)?);
    let known = kind.starts_with("ssh-") || kind.starts_with("ecdsa-sha2-") || kind.starts_with("sk-");
    let raw = base64::engine::general_purpose::STANDARD.decode(blob).map_err(|_| wrong())?;
    let len = raw.get(..4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(wrong)?;
    if l.contains(['\n', '\r']) || !known || raw.get(4..4 + len) != Some(kind.as_bytes()) {
        return Err(wrong());
    }
    let print = base64::engine::general_purpose::STANDARD_NO_PAD.encode(sha2::Sha256::digest(&raw));
    Ok((l.into(), format!("SHA256:{print}"), w.collect::<Vec<_>>().join(" ")))
}
fn key_file() -> std::path::PathBuf {
    home().join(".ssh/authorized_keys")
}
pub async fn keys() -> Json<Value> {
    // The name of a key may be written in any old character set.
    let s = String::from_utf8_lossy(&std::fs::read(key_file()).unwrap_or_default()).into_owned();
    Json(json!({ "user": me(), "keys": s.lines().filter_map(|l| {
        // Options may stand in front of the key type.
        let at = ["ssh-", "ecdsa-", "sk-"].iter().filter_map(|k| l.find(k)).min()?;
        let (_, print, name) = parse_key(&l[at..]).ok()?;
        Some(json!({ "print": print, "name": name, "kind": l[at..].split(' ').next() }))
    }).collect::<Vec<_>>() }))
}
#[derive(Deserialize)]
pub struct KeyAct {
    #[serde(default)]
    add: String,
    #[serde(default)]
    remove: String,
}
pub async fn key_act(State(app): State<Shared>, Json(b): Json<KeyAct>) -> Res<Json<Value>> {
    let (f, _one) = (key_file(), one_change());
    // Line by line and byte by byte: the other keys must come out exactly as they went in.
    let old = read_if_there(&f)?;
    let print = |l: &Vec<u8>| {
        let l = String::from_utf8_lossy(l);
        let at = ["ssh-", "ecdsa-", "sk-"].iter().filter_map(|k| l.find(k)).min()?;
        parse_key(&l[at..]).ok().map(|k| k.1)
    };
    let mut lines: Vec<Vec<u8>> = old.split(|c| *c == b'\n').map(<[u8]>::to_vec).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if !b.add.is_empty() {
        let (line, new, name) = parse_key(&b.add)?;
        if lines.iter().any(|l| print(l).as_deref() == Some(&new)) {
            return Err(conflict("That key is already allowed"));
        }
        lines.push(line.into());
        app.audit("key-allow", &format!("{new} {name}"));
    } else {
        let left = lines.iter().filter(|l| print(l).is_some_and(|p| p != b.remove)).count();
        if left == 0 {
            return Err(conflict("This is the last key. Removing it could lock you out of SSH, so add another first"));
        }
        lines.retain(|l| print(l).as_deref() != Some(&b.remove));
        app.audit("key-remove", &b.remove);
    }
    std::fs::create_dir_all(home().join(".ssh"))?;
    std::fs::set_permissions(home().join(".ssh"), std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    lines.push(vec![]);
    write_atomic(&f, &lines.join(&b'\n'))?;
    Ok(Json(json!({ "ok": true })))
}

// ---- DNS at Cloudflare ----
const CF: &str = "https://api.cloudflare.com/client/v4";
async fn cf(app: &Shared, method: &str, path: &str, body: Option<Value>) -> Res<Value> {
    let token = vault::get(&app.dir, "cloudflare").ok_or_else(|| not_found("Add your Cloudflare token first"))?;
    let (url, auth) = (format!("{CF}/{path}"), web::bearer(&token)?);
    let data = body.map(|b| b.to_string()).unwrap_or_default();
    let mut o = vec![("url", url.as_str()), ("request", method), ("header", auth.as_str())];
    if !data.is_empty() {
        o.extend([("header", "Content-Type: application/json"), ("data", data.as_str())]);
    }
    web::json(&o, 20).await
}
#[derive(Deserialize)]
pub struct Token {
    token: String,
}
pub async fn cf_token(State(app): State<Shared>, Json(b): Json<Token>) -> Res<Json<Value>> {
    let old = vault::get(&app.dir, "cloudflare").unwrap_or_default();
    vault::put(&app.dir, "cloudflare", b.token.trim())?;
    if !b.token.trim().is_empty() {
        if let Err(e) = cf(&app, "GET", "zones?per_page=1", None).await {
            vault::put(&app.dir, "cloudflare", &old)?;
            return Err(bad(&format!("Cloudflare did not accept that token: {}", e.1)));
        }
    }
    app.audit("dns-token", if b.token.is_empty() { "Removed" } else { "Saved" });
    Ok(Json(json!({ "ok": true })))
}
pub async fn domains(State(app): State<Shared>) -> Json<Value> {
    let ready = vault::has(&app.dir, "cloudflare");
    let mut v = json!({ "ready": ready, "zones": [], "certs": certs(&app) });
    if ready {
        match cf(&app, "GET", "zones?per_page=50", None).await {
            Ok(r) => {
                v["zones"] = r["result"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|z| json!({ "id": z["id"], "name": z["name"], "status": z["status"] }))
                    .collect()
            }
            Err(e) => v["error"] = json!(e.1),
        }
    }
    Json(v)
}
pub async fn records(State(app): State<Shared>, Path(zone): Path<String>) -> Res<Json<Value>> {
    check_name(&zone, "")?;
    let r = cf(&app, "GET", &format!("zones/{zone}/dns_records?per_page=500&order=name"), None).await?;
    Ok(Json(r["result"].clone()))
}
#[derive(Deserialize)]
pub struct Record {
    #[serde(default)]
    id: String,
    #[serde(rename = "type")]
    kind: String,
    name: String,
    content: String,
    #[serde(default)]
    proxied: bool,
}
pub async fn record_save(
    State(app): State<Shared>,
    Path(zone): Path<String>,
    Json(b): Json<Record>,
) -> Res<Json<Value>> {
    check_name(&zone, "")?;
    if !["A", "AAAA", "CNAME", "TXT", "MX", "NS"].contains(&b.kind.as_str()) {
        return Err(bad("Unknown record type"));
    }
    let mut v = json!({ "type": b.kind, "name": b.name.trim(), "content": b.content.trim(), "ttl": 1 });
    if ["A", "AAAA", "CNAME"].contains(&b.kind.as_str()) {
        v["proxied"] = json!(b.proxied);
    }
    if b.kind == "MX" {
        v["priority"] = json!(10);
    }
    if b.id.is_empty() {
        cf(&app, "POST", &format!("zones/{zone}/dns_records"), Some(v)).await?;
    } else {
        check_name(&b.id, "")?;
        // PATCH keeps what this form does not show, such as comments and mail priority.
        let o = v.as_object_mut().unwrap();
        o.remove("ttl");
        o.remove("priority");
        cf(&app, "PATCH", &format!("zones/{zone}/dns_records/{}", b.id), Some(v)).await?;
    }
    app.audit("dns", &format!("{} {} {}", b.kind, b.name, b.content));
    Ok(Json(json!({ "ok": true })))
}
pub async fn record_delete(State(app): State<Shared>, Path((zone, id)): Path<(String, String)>) -> Res<Json<Value>> {
    check_name(&zone, "")?;
    check_name(&id, "")?;
    cf(&app, "DELETE", &format!("zones/{zone}/dns_records/{id}"), None).await?;
    app.audit("dns-delete", &id);
    Ok(Json(json!({ "ok": true })))
}

// ---- Certificates ----
fn certs(app: &Shared) -> Vec<Value> {
    read_json(&app.dir.join("certs.json")).unwrap_or_default()
}
/// "Jan  5 09:34:43 2027 GMT" to seconds since 1970.
fn openssl_date(s: &str) -> Option<u64> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = m.iter().position(|x| Some(x) == w.first())? as i64 + 1;
    let (day, year): (i64, i64) = (w.get(1)?.parse().ok()?, w.get(3)?.parse().ok()?);
    let t: Vec<u64> = w.get(2)?.split(':').filter_map(|x| x.parse().ok()).collect();
    let y = if month <= 2 { year - 1 } else { year };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some(days as u64 * 86400 + t.first()? * 3600 + t.get(1)? * 60 + t.get(2)?)
}
async fn cert(host: &str) -> Value {
    let script = "timeout 12 openssl s_client -connect \"$1:443\" -servername \"$1\" -verify_hostname \"$1\" </dev/null 2>/dev/null \
                  | tee >(grep -m1 'Verify return code' >&2) | openssl x509 -noout -enddate -issuer";
    let o = run(&argv("bash", &["-c", script, "bash", host]), 20).await;
    let mut v = json!({ "host": host, "t": now() });
    match o {
        Ok(o) if o.out.contains("notAfter=") => {
            let get = |k: &str| o.out.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
            v["until"] = json!(openssl_date(&get("notAfter=")));
            let by = get("issuer=");
            v["issuer"] = json!(by.split("O = ").nth(1).or(by.split("O=").nth(1)).unwrap_or(&by).split(',').next());
            let ok = o.err.contains("code: 0 ");
            v["trusted"] = json!(ok);
            if !ok {
                v["why"] =
                    json!(o.err.split_once('(').map(|x| x.1.trim().trim_end_matches(')')).unwrap_or("not trusted"));
            }
        }
        _ => v["why"] = json!("No certificate: the address did not answer on port 443"),
    }
    v
}
#[derive(Deserialize)]
pub struct Watch {
    host: String,
}
pub async fn cert_add(State(app): State<Shared>, Json(b): Json<Watch>) -> Res<Json<Value>> {
    let host = b.host.trim().trim_start_matches("https://").split('/').next().unwrap_or("").to_lowercase();
    check_name(&host, "-.")?;
    let v = cert(&host).await;
    change(&app.dir.join("certs.json"), |all: &mut Vec<Value>| {
        all.retain(|c| c["host"] != host);
        all.push(v.clone());
        Ok(())
    })?;
    Ok(Json(v))
}
pub async fn cert_remove(State(app): State<Shared>, Query(q): Query<Watch>) -> Res<Json<Value>> {
    change(&app.dir.join("certs.json"), |all: &mut Vec<Value>| {
        all.retain(|c| c["host"] != q.host);
        Ok(())
    })?;
    Ok(Json(json!({ "ok": true })))
}
pub fn cert_alerts(app: &Shared) -> Vec<Value> {
    let mut v = vec![];
    for c in certs(app) {
        let host = c["host"].as_str().unwrap_or("");
        let left = c["until"].as_u64().map(|u| u.saturating_sub(now()) / 86400);
        let text = match left {
            Some(d) if d < 14 => format!("The certificate of {host} ends in {d} days"),
            Some(_) if c["trusted"] == false => {
                format!("The certificate of {host} is not trusted: {}", c["why"].as_str().unwrap_or(""))
            }
            _ => continue,
        };
        v.push(json!({ "level": "warning", "text": text, "open": "domains" }));
    }
    v
}
pub async fn cert_watcher(app: Shared) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        for c in certs(&app).iter().filter(|c| c["t"].as_u64().unwrap_or(0) + 43200 < now()) {
            let new = cert(c["host"].as_str().unwrap_or("")).await;
            let _ = change(&app.dir.join("certs.json"), |all: &mut Vec<Value>| {
                if let Some(x) = all.iter_mut().find(|x| x["host"] == c["host"]) {
                    *x = new;
                }
                Ok(())
            });
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::openssl_date("Jan  1 00:00:00 1970 GMT"), Some(0));
        assert_eq!(super::openssl_date("Feb 29 12:30:15 2028 GMT"), Some(1_835_440_215));
        assert_eq!(super::openssl_date("nonsense"), None);
    }
    #[test]
    fn public_keys() {
        let good = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f me@pc";
        assert_eq!(super::parse_key(good).unwrap().2, "me@pc");
        for evil in [
            "",
            "ssh-rsa",
            "ssh-rsa AAAAC3NzaC1lZDI1NTE5AAAAIAAB x",
            "command=\"x\" ssh-ed25519 AAAA",
            "-----BEGIN OPENSSH PRIVATE KEY-----",
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f a\nssh-rsa b",
        ] {
            assert!(super::parse_key(evil).is_err(), "{evil:?}");
        }
    }
}
