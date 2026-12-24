//! Alerts for every server, and messages about them: in the app first, then any channel you add.
use crate::{hosts, system, util::*, vault, web, Shared};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Channel {
    #[serde(default)]
    id: String,
    kind: String,
    /// ntfy: topic address. telegram: chat id. email: address. whatsapp: phone number. webhook: address.
    to: String,
    /// email: smtps://host:465. whatsapp: phone number id.
    #[serde(default)]
    server: String,
    #[serde(default)]
    user: String,
}
type Options = Vec<(&'static str, String)>;
/// One way of sending a message. A new service needs only this.
trait Notifier {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options>;
}
struct Ntfy;
struct Telegram;
struct Email;
struct WhatsApp;
struct Webhook;
const JSON: (&str, &str) = ("header", "Content-Type: application/json");
fn line(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}
impl Notifier for Ntfy {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options> {
        // The JSON form carries any language in the title; a header cannot.
        let (base, topic) =
            c.to.trim_end_matches('/').rsplit_once('/').ok_or_else(|| bad("Use the full topic address"))?;
        let mut o = vec![
            ("url", format!("{base}/")),
            (JSON.0, JSON.1.into()),
            ("data", json!({ "topic": topic, "title": title, "message": text }).to_string()),
        ];
        if !secret.is_empty() {
            o.push(("header", web::bearer(secret)?));
        }
        Ok(o)
    }
}
impl Notifier for Telegram {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options> {
        check_name(secret, "-_:")?;
        Ok(vec![
            ("url", format!("https://api.telegram.org/bot{secret}/sendMessage")),
            (JSON.0, JSON.1.into()),
            ("data", json!({ "chat_id": c.to, "text": format!("{title}\n{text}") }).to_string()),
        ])
    }
}
impl Notifier for Email {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options> {
        if !(c.server.starts_with("smtps://") || c.server.starts_with("smtp://")) {
            return Err(bad("The mail server looks like smtps://smtp.example.com:465"));
        }
        let (from, to) = (line(&c.user), line(&c.to));
        let subject = format!("=?utf-8?B?{}?=", crate::passkey::b64(title.as_bytes()));
        let body = format!(
            "From: PraxelOS <{from}>\r\nTo: <{to}>\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\n\
                            Content-Type: text/plain; charset=utf-8\r\n\r\n{}\r\n",
            text.replace('\n', "\r\n")
        );
        // `form` would build a different message, so the finished one is sent from a private file.
        Ok(vec![
            ("url", c.server.clone()),
            ("ssl-reqd", String::new()),
            ("user", format!("{from}:{secret}")),
            ("mail-from", from),
            ("mail-rcpt", to),
            ("upload-file", body),
        ])
    }
}
impl Notifier for WhatsApp {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options> {
        check_name(&c.server, "")?;
        let to: String = c.to.chars().filter(|x| x.is_ascii_digit()).collect();
        Ok(vec![
            ("url", format!("https://graph.facebook.com/v21.0/{}/messages", c.server)),
            (JSON.0, JSON.1.into()),
            ("header", web::bearer(secret)?),
            (
                "data",
                json!({ "messaging_product": "whatsapp", "to": to, "type": "text",
                                 "text": { "body": format!("{title}\n{text}") } })
                .to_string(),
            ),
        ])
    }
}
impl Notifier for Webhook {
    fn options(&self, c: &Channel, secret: &str, title: &str, text: &str) -> Res<Options> {
        // "content" is what Discord reads and "text" what Slack reads.
        let all = format!("{title}\n{text}");
        let mut o = vec![
            ("url", c.to.clone()),
            (JSON.0, JSON.1.into()),
            ("data", json!({ "title": title, "message": text, "content": all, "text": all }).to_string()),
        ];
        if !secret.is_empty() {
            o.push(("header", web::bearer(secret)?));
        }
        Ok(o)
    }
}
fn notifier(kind: &str) -> Res<&'static dyn Notifier> {
    Ok(match kind {
        "ntfy" => &Ntfy,
        "telegram" => &Telegram,
        "email" => &Email,
        "whatsapp" => &WhatsApp,
        "webhook" => &Webhook,
        _ => return Err(bad("Unknown kind of channel")),
    })
}
async fn deliver(app: &Shared, c: &Channel, title: &str, text: &str) -> Res<()> {
    let secret = vault::get(&app.dir, &format!("notify-{}", c.id)).unwrap_or_default();
    let mut o = notifier(&c.kind)?.options(c, &secret, title, text)?;
    let mut file = None;
    for x in o.iter_mut().filter(|x| x.0 == "upload-file") {
        let f = app.dir.join(format!("mail-{}", random_hex(6)));
        write_atomic(&f, x.1.as_bytes())?;
        x.1 = f.to_string_lossy().into();
        file = Some(f);
    }
    let refs: Vec<(&str, &str)> = o.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let r = web::call(&refs, 20).await;
    if let Some(f) = file {
        let _ = std::fs::remove_file(f);
    }
    let (code, body) = r?;
    // SMTP answers 250; web services answer 2xx.
    if (200..300).contains(&code) {
        return Ok(());
    }
    let v = serde_json::from_str(&body).unwrap_or(Value::Null);
    Err(failed(format!("{} (error {code})", web::reason(&v))))
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Item {
    t: u64,
    level: String,
    title: String,
    text: String,
    open: String,
}
fn inbox(app: &Shared) -> Vec<Item> {
    read_json(&app.dir.join("inbox.json")).unwrap_or_default()
}
fn channels(app: &Shared) -> Vec<Channel> {
    read_json(&app.dir.join("channels.json")).unwrap_or_default()
}
/// Tell the owner. The app keeps it first, so a broken channel never loses a message.
pub fn send(app: &Shared, level: &str, title: &str, text: &str, open: &str) {
    {
        let _one = app.inbox.lock();
        let mut all = inbox(app);
        all.insert(
            0,
            Item { t: now(), level: level.into(), title: title.into(), text: text.into(), open: open.into() },
        );
        all.truncate(100);
        let _ = write_json(&app.dir.join("inbox.json"), &all);
    }
    let (app, title, text) = (app.clone(), title.to_string(), text.to_string());
    tokio::spawn(async move {
        for c in channels(&app) {
            if let Err(e) = deliver(&app, &c, &title, &text).await {
                app.audit("message-failed", &format!("{}: {}", c.kind, e.1));
            }
        }
    });
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    Json(json!({ "inbox": inbox(&app), "channels": channels(&app), "limits": limits(&app) }))
}
pub async fn clear(State(app): State<Shared>) -> Res<Json<Value>> {
    let _one = app.inbox.lock();
    write_json(&app.dir.join("inbox.json"), &Vec::<Item>::new())?;
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct NewChannel {
    #[serde(flatten)]
    channel: Channel,
    #[serde(default)]
    secret: String,
}
/// A channel is saved only after a test message got through.
pub async fn add(State(app): State<Shared>, Json(b): Json<NewChannel>) -> Res<Json<Value>> {
    let mut c = b.channel;
    if matches!(c.kind.as_str(), "ntfy" | "webhook") {
        web::check(&c.to)?;
    }
    if c.to.trim().is_empty() {
        return Err(bad("Fill in where to send messages"));
    }
    c.id = random_hex(6);
    let name = format!("notify-{}", c.id);
    vault::put(&app.dir, &name, &b.secret)?;
    if let Err(e) = deliver(&app, &c, "PraxelOS is connected", "Messages from your server will arrive here.").await {
        vault::put(&app.dir, &name, "")?;
        return Err(e);
    }
    let kind = c.kind.clone();
    change(&app.dir.join("channels.json"), |all: &mut Vec<Channel>| {
        all.push(c);
        Ok(())
    })?;
    app.audit("channel-add", &kind);
    Ok(Json(json!({ "ok": true })))
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    change(&app.dir.join("channels.json"), |all: &mut Vec<Channel>| {
        all.retain(|c| c.id != id);
        Ok(())
    })?;
    vault::put(&app.dir, &format!("notify-{id}"), "")?;
    app.audit("channel-remove", &id);
    Ok(Json(json!({ "ok": true })))
}

// ---- Watching ----
#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Limits {
    pub cpu: u32,
    pub mem: u32,
    pub disk: u32,
}
pub fn limits(app: &Shared) -> Limits {
    read_json(&app.dir.join("limits.json")).unwrap_or(Limits { cpu: 95, mem: 92, disk: 85 })
}
pub async fn set_limits(State(app): State<Shared>, Json(b): Json<Limits>) -> Res<Json<Value>> {
    if [b.cpu, b.mem, b.disk].iter().any(|v| !(20..=100).contains(v)) {
        return Err(bad("Choose limits from 20 to 100 percent"));
    }
    write_json(&app.dir.join("limits.json"), &b)?;
    Ok(Json(json!({ "ok": true })))
}
/// What another server's last reading says. `down` counts failed tries in a row.
fn host_alerts(name: &str, s: &Value, l: Limits) -> Vec<Value> {
    let mut v = vec![];
    let mut add = |level: &str, text: String| v.push(json!({ "level": level, "text": text, "open": "servers" }));
    if s["down"].as_u64().unwrap_or(0) >= 2 {
        add("error", format!("{name} is not answering"));
        return v;
    }
    for (key, word, max) in [("cpu", "Load on", l.cpu), ("mem", "Memory on", l.mem), ("disk", "Disk on", l.disk)] {
        // The last three readings, so one busy minute is not an alarm.
        let h =
            s["history"].as_array().map(|h| h.iter().rev().take(3).filter_map(|x| x[key].as_f64()).collect::<Vec<_>>());
        let h = h.unwrap_or_default();
        if h.len() == 3 && h.iter().all(|x| *x >= max as f64) {
            add("warning", format!("{word} {name} is above {max}%"));
        }
    }
    v
}
pub fn fleet_alerts(app: &Shared) -> Vec<Value> {
    let (f, l) = (app.fleet.lock(), limits(app));
    hosts::load(app).iter().filter_map(|h| Some(host_alerts(&h.name, f.get(&h.id)?, l))).flatten().collect()
}
async fn look(app: &Shared) {
    let all = hosts::load(app);
    let work = all.iter().map(|h| async move { (h, hosts::probe(app, h).await) });
    for (h, r) in futures_util::future::join_all(work).await {
        let mut f = app.fleet.lock();
        let s = f.entry(h.id.clone()).or_insert_with(|| json!({ "history": [] }));
        s["t"] = json!(now());
        match r {
            Ok(m) => {
                let old = s["now"].clone();
                let rate = |k: &str| {
                    let (a, b) = (old[k].as_u64()?, m[k].as_u64()?);
                    let secs = m["uptime"].as_u64()?.checked_sub(old["uptime"].as_u64()?).filter(|x| *x > 0)?;
                    b.checked_sub(a).map(|d| d / secs)
                };
                (s["rx"], s["tx"]) = (json!(rate("rx")), json!(rate("tx")));
                if let Some(h) = s["history"].as_array_mut() {
                    h.push(json!({ "cpu": m["cpu"], "mem": m["mem"], "disk": m["disk"] }));
                    let cut = h.len().saturating_sub(60);
                    h.drain(..cut);
                }
                (s["now"], s["down"], s["error"]) = (m, json!(0), Value::Null);
            }
            Err(e) => {
                s["down"] = json!(s["down"].as_u64().unwrap_or(0) + 1);
                s["error"] = json!(e.1);
            }
        }
    }
}
pub async fn watcher(app: Shared) {
    // Repeated numbers must not look like a new problem, so compare without digits' changes.
    let key = |a: &Value| a["text"].as_str().unwrap_or("").chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let mut known: HashMap<String, (u32, String)> = HashMap::new();
    let mut told: BTreeMap<String, String> = read_json(&app.dir.join("told.json")).unwrap_or_default();
    let mut every = tokio::time::interval(std::time::Duration::from_secs(60));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut rounds = 0u32;
    loop {
        every.tick().await;
        look(&app).await;
        rounds += 1;
        let mut found = HashMap::new();
        for a in system::all_alerts(&app).await {
            let text = a["text"].as_str().unwrap_or("").to_string();
            let seen = known.get(&key(&a)).map_or(0, |x| x.0) + 1;
            if seen == 2 && a["level"] != "info" && !told.contains_key(&key(&a)) {
                send(
                    &app,
                    a["level"].as_str().unwrap_or("warning"),
                    &text,
                    "Open PraxelOS to see more.",
                    a["open"].as_str().unwrap_or("monitor"),
                );
                told.insert(key(&a), text.clone());
            }
            found.insert(key(&a), (seen, text));
        }
        // Just after a start, readings are still missing, so nothing counts as solved yet.
        let over: Vec<String> =
            told.keys().filter(|k| rounds > 4 && !found.contains_key(*k) && !known.contains_key(*k)).cloned().collect();
        for k in &over {
            if let Some(t) = told.remove(k) {
                send(&app, "ok", "Solved", &t, "monitor");
            }
        }
        let _ = write_json(&app.dir.join("told.json"), &told);
        known = found;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_high_readings_make_an_alert() {
        let l = Limits { cpu: 90, mem: 90, disk: 85 };
        let r = |c| json!({ "cpu": c, "mem": 10, "disk": 10 });
        assert!(host_alerts("a", &json!({ "history": [r(99), r(99)] }), l).is_empty());
        assert_eq!(host_alerts("a", &json!({ "history": [r(1), r(99), r(95), r(90)] }), l).len(), 1);
        assert!(host_alerts("a", &json!({ "history": [r(99), r(99), r(10)] }), l).is_empty());
        assert_eq!(host_alerts("a", &json!({ "down": 2 }), l)[0]["level"], "error");
    }
    #[test]
    fn mail_headers_stay_one_line() {
        let c = Channel {
            kind: "email".into(),
            to: "a@b.c\r\nBcc: x@y.z".into(),
            server: "smtps://m".into(),
            ..Default::default()
        };
        let o = Email.options(&c, "s", "Hi\nBcc: q", "t").unwrap();
        let m = &o.iter().find(|x| x.0 == "upload-file").unwrap().1;
        assert!(!m.contains("\nBcc"));
    }
}
