//! Chat with any OpenAI-compatible service or Ollama, with a count of tokens and money.
use crate::{util::*, vault, web, Shared};
use axum::{
    body::{Body, Bytes},
    extract::{Path, State},
    response::Response,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Write, process::Stdio};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Provider {
    #[serde(default)]
    id: String,
    name: String,
    /// Up to and including /v1, for example http://localhost:11434/v1
    base: String,
    #[serde(default)]
    model: String,
    /// Price for a million tokens, as you typed it from the provider's price list.
    #[serde(default)]
    price_in: f64,
    #[serde(default)]
    price_out: f64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
struct Config {
    #[serde(default)]
    providers: Vec<Provider>,
    /// Stop when this month's spending reaches this. 0 means no limit.
    #[serde(default)]
    budget: f64,
}
fn load(app: &Shared) -> Config {
    read_json(&app.dir.join("ai.json")).unwrap_or_default()
}
fn chats(app: &Shared) -> std::path::PathBuf {
    app.dir.join("chats")
}
fn month(t: u64) -> u64 {
    // Months by calendar in UTC.
    let z = (t / 86400) as i64 + 719468;
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + z.div_euclid(146097) * 400 + i64::from(m <= 2);
    (y * 100 + m) as u64
}
fn usage(app: &Shared) -> Vec<Value> {
    let s = std::fs::read_to_string(app.dir.join("ai-usage.jsonl")).unwrap_or_default();
    s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}
pub fn spent(app: &Shared) -> Value {
    let this = month(now());
    let mut by: std::collections::BTreeMap<String, (u64, u64, f64, u64)> = Default::default();
    let mut total = 0.0;
    for u in usage(app).iter().filter(|u| month(u["t"].as_u64().unwrap_or(0)) == this) {
        let e = by.entry(u["model"].as_str().unwrap_or("").into()).or_default();
        let cost = u["cost"].as_f64().unwrap_or(0.0);
        *e = (e.0 + u["in"].as_u64().unwrap_or(0), e.1 + u["out"].as_u64().unwrap_or(0), e.2 + cost, e.3 + 1);
        total += cost;
    }
    json!({ "month": this, "total": total, "budget": load(app).budget,
            "models": by.iter().map(|(m, x)| json!({ "model": m, "in": x.0, "out": x.1, "cost": x.2, "calls": x.3 })).collect::<Vec<_>>() })
}
pub async fn info(State(app): State<Shared>) -> Json<Value> {
    let mut list: Vec<Value> = std::fs::read_dir(chats(&app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| read_json::<Value>(&f.path()))
        .map(|c| json!({ "id": c["id"], "title": c["title"], "t": c["t"] }))
        .collect();
    list.sort_by_key(|c| std::cmp::Reverse(c["t"].as_u64()));
    Json(json!({ "providers": load(&app).providers, "spent": spent(&app), "chats": list }))
}
#[derive(Deserialize)]
pub struct Save {
    #[serde(flatten)]
    provider: Provider,
    #[serde(default)]
    key: String,
}
pub async fn save(State(app): State<Shared>, Json(b): Json<Save>) -> Res<Json<Value>> {
    let mut p = b.provider;
    p.base = p.base.trim().trim_end_matches('/').into();
    web::check(&p.base)?;
    let prices = [p.price_in, p.price_out];
    if p.name.trim().is_empty() || prices.iter().any(|x| !x.is_finite() || *x < 0.0) {
        return Err(bad("Fill in a name, and prices of 0 or more"));
    }
    change(&app.dir.join("ai.json"), |c: &mut Config| {
        match c.providers.iter_mut().find(|x| x.id == p.id && !p.id.is_empty()) {
            Some(old) => {
                // A saved key is only ever sent to the address it was saved for.
                if old.base != p.base && b.key.is_empty() && vault::has(&app.dir, &format!("ai-{}", p.id)) {
                    return Err(bad("You changed the address, so enter the key again"));
                }
                *old = p.clone();
            }
            None => {
                p.id = random_hex(6);
                c.providers.push(p.clone());
            }
        }
        if !b.key.is_empty() {
            web::bearer(&b.key)?;
            vault::put(&app.dir, &format!("ai-{}", p.id), b.key.trim())?;
        }
        Ok(())
    })?;
    app.audit("ai-provider", &p.name);
    Ok(Json(json!(p)))
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    change(&app.dir.join("ai.json"), |c: &mut Config| {
        c.providers.retain(|p| p.id != id);
        Ok(())
    })?;
    vault::put(&app.dir, &format!("ai-{id}"), "")?;
    app.audit("ai-provider-remove", &id);
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct Budget {
    budget: f64,
}
pub async fn budget(State(app): State<Shared>, Json(b): Json<Budget>) -> Res<Json<Value>> {
    if !b.budget.is_finite() || b.budget < 0.0 {
        return Err(bad("Enter an amount, or 0 for no limit"));
    }
    change(&app.dir.join("ai.json"), |c: &mut Config| {
        c.budget = b.budget;
        Ok(())
    })?;
    Ok(Json(json!({ "ok": true })))
}
fn provider(app: &Shared, id: &str) -> Res<(Provider, String)> {
    let p = load(app).providers.into_iter().find(|p| p.id == id).ok_or_else(|| not_found("Choose a service first"))?;
    let key = vault::get(&app.dir, &format!("ai-{id}")).unwrap_or_default();
    Ok((p, key))
}
pub async fn models(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let (p, key) = provider(&app, &id)?;
    let (url, auth) = (format!("{}/models", p.base), web::bearer(&key)?);
    let mut o = vec![("url", url.as_str())];
    if !key.is_empty() {
        o.push(("header", auth.as_str()));
    }
    let v = web::json(&o, 15).await?;
    let mut m: Vec<&str> = v["data"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str()).collect();
    m.sort();
    Ok(Json(json!(m)))
}
pub async fn chat(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    check_name(&id, "")?;
    read_json(&chats(&app).join(format!("{id}.json"))).map(Json).ok_or_else(|| not_found("That chat is gone"))
}
pub async fn forget(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    check_name(&id, "")?;
    std::fs::remove_file(chats(&app).join(format!("{id}.json")))?;
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct Ask {
    #[serde(default)]
    chat: String,
    provider: String,
    model: String,
    text: String,
}
struct Tidy(std::path::PathBuf);
impl Drop for Tidy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
/// One line of the stream: the new text, and the token counts when they come.
fn piece(line: &str) -> Option<(String, Option<(u64, u64)>)> {
    let v: Value = serde_json::from_str(line.strip_prefix("data:")?.trim()).ok()?;
    let text = v["choices"][0]["delta"]["content"].as_str().unwrap_or("").to_string();
    let u = &v["usage"];
    Some((text, u["prompt_tokens"].as_u64().zip(u["completion_tokens"].as_u64())))
}
/// Streams lines of JSON: {"t": text}, then {"done": ...} or {"error": ...}.
/// Pressing Stop closes the stream, which also ends the request to the service.
pub async fn ask(State(app): State<Shared>, Json(b): Json<Ask>) -> Res<Response> {
    let (p, key) = provider(&app, &b.provider)?;
    if b.text.trim().is_empty() || b.model.is_empty() || b.text.len() > 400_000 {
        return Err(bad("Write a message and choose a model"));
    }
    let s = spent(&app);
    let (total, cap) = (s["total"].as_f64().unwrap_or(0.0), load(&app).budget);
    if cap > 0.0 && total >= cap {
        return Err(conflict(format!("This month's limit of {cap} is used up. Raise it in the AI app to go on")));
    }
    std::fs::create_dir_all(chats(&app))?;
    let start: Value = if b.chat.is_empty() {
        let title: String = b.text.trim().lines().next().unwrap_or("").chars().take(60).collect();
        json!({ "id": random_hex(8), "title": title, "messages": [] })
    } else {
        check_name(&b.chat, "")?;
        read_json(&chats(&app).join(format!("{}.json", b.chat))).ok_or_else(|| not_found("That chat is gone"))?
    };
    let say = |c: &mut Value, role: &str, text: &str| {
        if let Some(m) = c["messages"].as_array_mut() {
            m.push(json!({ "role": role, "content": text }));
        }
    };
    let mut c = start.clone();
    say(&mut c, "user", &b.text);
    let body = json!({ "model": b.model, "messages": c["messages"], "stream": true, "stream_options": { "include_usage": true } });
    let sent = body["messages"].to_string().len() as u64;
    let file = Tidy(app.dir.join(format!("ask-{}", random_hex(6))));
    write_atomic(&file.0, body.to_string().as_bytes())?;
    let (url, auth, data) =
        (format!("{}/chat/completions", p.base), web::bearer(&key)?, format!("@{}", file.0.display()));
    let mut o =
        vec![("url", url.as_str()), ("header", "Content-Type: application/json"), ("data-binary", data.as_str())];
    if !key.is_empty() {
        o.push(("header", auth.as_str()));
    }
    let mut child = tokio::process::Command::new("curl")
        .args(["-sSN", "-m", "900", "--connect-timeout", "15", "--proto", "=http,https", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| failed("curl is not installed on this server"))?;
    feed(&mut child.stdin.take().unwrap(), web::config(&o).as_bytes()).await?;
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(64);
    let pack = |v: Value| Ok(Bytes::from(format!("{v}\n")));
    tokio::spawn(async move {
        let _file = file;
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let (mut text, mut count, mut other) = (String::new(), None, String::new());
        let _ = tx.send(pack(json!({ "chat": c["id"], "title": c["title"] }))).await;
        loop {
            // A closed browser ends the wait even while the model is still thinking.
            let line = tokio::select! {
                l = lines.next_line() => match l { Ok(Some(l)) => l, _ => break },
                _ = tx.closed() => break,
            };
            match piece(&line) {
                Some((t, u)) => {
                    count = u.or(count);
                    if !t.is_empty() {
                        text.push_str(&t);
                        if tx.send(pack(json!({ "t": t }))).await.is_err() {
                            break;
                        }
                    }
                }
                None if !line.starts_with("data:") && !line.starts_with(':') && other.len() < 4000 => {
                    other.push_str(&line)
                }
                None => {}
            }
        }
        let gone = tx.is_closed();
        if text.is_empty() && count.is_none() && !gone {
            let mut err = String::new();
            let _ = child.stderr.take().unwrap().take(2000).read_to_string(&mut err).await;
            let v: Value = serde_json::from_str(&other).unwrap_or(Value::Null);
            let v = if v.is_array() { v[0].clone() } else { v };
            let why = if v.is_null() && !err.trim().is_empty() {
                err.trim().trim_start_matches("curl: ").into()
            } else {
                web::reason(&v)
            };
            let _ = tx.send(pack(json!({ "error": why }))).await;
            return;
        }
        drop(child);
        // Without counts from the service, four letters are taken as one token and marked as a guess.
        let (i, o) = count.unwrap_or((sent / 4, text.len() as u64 / 4));
        let cost = (i as f64 * p.price_in + o as f64 * p.price_out) / 1e6;
        let row = json!({ "t": now(), "provider": p.name, "model": b.model, "in": i, "out": o, "cost": cost, "guess": count.is_none() });
        {
            let _one = app.usage.lock();
            let f = append_private(&app.dir.join("ai-usage.jsonl"));
            if let Ok(mut f) = f {
                let _ = writeln!(f, "{row}");
            }
        }
        // Another device may have talked in this chat meanwhile: both talks stay. A chat that was deleted meanwhile stays deleted.
        let _ = change(&chats(&app).join(format!("{}.json", c["id"].as_str().unwrap_or("x"))), |all: &mut Value| {
            if all.is_null() {
                if !b.chat.is_empty() {
                    return Err(not_found("That chat is gone"));
                }
                *all = start;
            }
            say(all, "user", &b.text);
            say(all, "assistant", &text);
            (all["t"], all["provider"], all["model"]) = (json!(now()), json!(p.id), json!(b.model));
            all["cost"] = json!(all["cost"].as_f64().unwrap_or(0.0) + cost);
            Ok(())
        });
        let _ = tx.send(pack(json!({ "done": row }))).await;
    });
    let s = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|x| (x, rx)) });
    Response::builder()
        .header("content-type", "application/x-ndjson")
        .header("x-accel-buffering", "no")
        .body(Body::from_stream(s))
        .map_err(|e| failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_stream() {
        let a = piece(r#"data: {"choices":[{"delta":{"content":"Hi"}}]}"#).unwrap();
        assert_eq!((a.0.as_str(), a.1), ("Hi", None));
        let b = piece(r#"data: {"choices":[],"usage":{"prompt_tokens":3,"completion_tokens":5}}"#).unwrap();
        assert_eq!(b.1, Some((3, 5)));
        assert!(piece("data: [DONE]").is_none());
    }
    #[test]
    fn months() {
        assert_eq!(month(0), 197001);
        assert_eq!(month(1_835_440_215), 202802);
        assert_eq!(month(1_798_761_600), 202701);
    }
}
