//! Data for home screen widgets, and read-only access for the Windows widget app.
use crate::{ai, docker, metrics, people::Me, system, util::*, web, Shared};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Digest;

/// Answers from other sites are kept for a while, so many open tabs cause one call.
async fn cached(app: &Shared, key: &str, secs: u64, get: impl std::future::Future<Output = Res<Value>>) -> Res<Value> {
    if let Some((t, v)) = app.cache.lock().get(key) {
        if t + secs > now() {
            return Ok(v.clone());
        }
    }
    let v = get.await?;
    let mut c = app.cache.lock();
    if c.len() > 60 {
        c.clear();
    }
    c.insert(key.into(), (now(), v.clone()));
    Ok(v)
}
#[derive(Deserialize)]
pub struct Find {
    #[serde(default)]
    q: String,
    #[serde(default)]
    lat: f64,
    #[serde(default)]
    lon: f64,
}
pub async fn weather(State(app): State<Shared>, Query(q): Query<Find>) -> Res<Json<Value>> {
    let (url, keep) = if !q.q.is_empty() {
        (format!("https://geocoding-api.open-meteo.com/v1/search?count=6&name={}", web::encode(&q.q)), 86400)
    } else {
        (
            format!(
                "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&timezone=auto&forecast_days=5\
                  &current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,is_day\
                  &daily=weather_code,temperature_2m_max,temperature_2m_min",
                q.lat, q.lon
            ),
            1200,
        )
    };
    cached(&app, &url, keep, web::json(&[("url", &url)], 12)).await.map(Json)
}
fn plain(s: &str) -> String {
    let s = s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>");
    let (mut out, mut tag) = (String::new(), false);
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    for (a, b) in [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&#8217;", "’"),
        ("&#8216;", "‘"),
        ("&#8220;", "“"),
        ("&#8221;", "”"),
        ("&#8211;", "–"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        out = out.replace(a, b);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}
/// Titles and links of an RSS or Atom feed. Nothing else of it is used, so nothing in it can run.
fn feed(xml: &str) -> Value {
    let between = |s: &str, a: &str, b: &str| -> Option<String> {
        let i = s.find(a)?;
        let j = i + s[i..].find('>')? + 1;
        Some(s[j..j + s[j..].find(b)?].to_string())
    };
    let atom = !xml.contains("<item");
    let (open, end) = if atom { ("<entry", "</entry>") } else { ("<item", "</item>") };
    let head = &xml[..xml.find(open).unwrap_or(xml.len())];
    let items: Vec<Value> = xml
        .split(open)
        .skip(1)
        .take(12)
        .filter_map(|x| {
            let x = x.split(end).next()?;
            let title = plain(&between(x, "<title", "</title>")?);
            let link = between(x, "<link>", "</link>").map(|l| plain(&l)).or_else(|| {
                let l = x.split("<link").skip(1).find(|l| !l.contains("rel=\"self\""))?;
                Some(plain(l.split("href=\"").nth(1)?.split('"').next()?))
            })?;
            link.starts_with("http").then(|| json!({ "title": title, "link": link }))
        })
        .collect();
    json!({ "name": plain(&between(head, "<title", "</title>").unwrap_or_default()), "items": items })
}
#[derive(Deserialize)]
pub struct Url {
    url: String,
}
pub async fn news(State(app): State<Shared>, who: Me, Query(q): Query<Url>) -> Res<Json<Value>> {
    web::check(&q.url)?;
    let agent = "Mozilla/5.0 (feed reader)";
    let get = async {
        let o = [("url", q.url.as_str()), ("location", ""), ("max-redirs", "4"), ("user-agent", agent)];
        let (code, body) = if who.guest() { web::public(&q.url, agent).await? } else { web::call(&o, 15).await? };
        let f = feed(&body);
        if code != 200 || f["items"].as_array().is_none_or(|i| i.is_empty()) {
            return Err(failed("That address is not a news feed (RSS or Atom)"));
        }
        Ok(f)
    };
    // What was found inside for an administrator is not for a guest who knows the address.
    let key = if who.guest() { format!("public {}", q.url) } else { q.url.clone() };
    cached(&app, &key, 900, get).await.map(Json)
}
pub async fn spend(State(app): State<Shared>) -> Json<Value> {
    Json(ai::spent(&app))
}

// ---- Devices that may look but not touch ----
#[derive(Serialize, Deserialize, Clone)]
struct Device {
    id: String,
    name: String,
    hash: String,
    created: u64,
}
fn devices(app: &Shared) -> Vec<Device> {
    read_json(&app.dir.join("devices.json")).unwrap_or_default()
}
fn hash(t: &str) -> String {
    hex(&sha2::Sha256::digest(t.as_bytes()))
}
pub fn device_ok(app: &Shared, h: &HeaderMap) -> bool {
    let t = h.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
    // Tokens are 192 random bits and only their hash is compared, so timing tells nothing useful.
    t.is_some_and(|t| t.len() == 48 && devices(app).iter().any(|d| d.hash == hash(t)))
}
pub async fn device_list(State(app): State<Shared>) -> Json<Value> {
    Json(devices(&app).iter().map(|d| json!({ "id": d.id, "name": d.name, "created": d.created })).collect())
}
#[derive(Deserialize)]
pub struct Name {
    name: String,
}
pub async fn device_add(State(app): State<Shared>, Json(b): Json<Name>) -> Res<Json<Value>> {
    let token = random_hex(24);
    if b.name.trim().is_empty() {
        return Err(bad("Give this device a name"));
    }
    change(&app.dir.join("devices.json"), |all: &mut Vec<Device>| {
        if all.len() >= 30 {
            return Err(conflict("There are 30 devices already. Remove one you no longer use"));
        }
        all.push(Device {
            id: random_hex(6),
            name: b.name.trim().chars().take(40).collect(),
            hash: hash(&token),
            created: now(),
        });
        Ok(())
    })?;
    app.audit("device-add", &b.name);
    Ok(Json(json!({ "token": token })))
}
pub async fn device_remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    change(&app.dir.join("devices.json"), |all: &mut Vec<Device>| {
        all.retain(|d| d.id != id);
        Ok(())
    })?;
    app.audit("device-remove", &id);
    Ok(Json(json!({ "ok": true })))
}
pub async fn widget(State(app): State<Shared>) -> Json<Value> {
    let m = metrics::snapshot(&app.metrics.lock());
    let get = async {
        let c = docker::containers().await.unwrap_or_default();
        let on = c.iter().filter(|c| c["State"] == "running").count();
        Ok(json!({ "alerts": system::all_alerts(&app).await, "containers": c.len(), "running": on }))
    };
    let slow = cached(&app, "widget", 30, get).await.unwrap_or(Value::Null);
    let fleet: Vec<Value> = {
        let f = app.fleet.lock();
        crate::hosts::load(&app).iter().map(|h| json!({ "name": h.name, "state": f.get(&h.id).map(|s| json!({ "now": s["now"], "down": s["down"] })) })).collect()
    };
    Json(json!({ "name": host_name(), "metrics": m, "more": slow, "servers": fleet }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn feeds() {
        let rss = "<rss><channel><title>News &amp; more</title><item><title><![CDATA[One <b>big</b> day]]></title><link>https://a.b/1</link></item>\
                   <item><title>Bad</title><link>javascript:alert(1)</link></item></channel></rss>";
        let f = super::feed(rss);
        assert_eq!(f["name"], "News & more");
        assert_eq!(f["items"].as_array().unwrap().len(), 1);
        assert_eq!(f["items"][0]["title"], "One big day");
        let atom = "<feed><title>T</title><entry><title type=\"html\">X</title><link rel=\"alternate\" href=\"https://a.b/2\"/></entry></feed>";
        assert_eq!(super::feed(atom)["items"][0]["link"], "https://a.b/2");
        assert!(super::feed("junk")["items"].as_array().unwrap().is_empty());
    }
}
