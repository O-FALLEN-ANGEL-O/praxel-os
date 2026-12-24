//! Containers and images through the Docker command line.
use crate::{util::*, Shared};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

/// Use the socket directly when allowed, otherwise go through sudo.
pub fn cmd(args: &[&str]) -> Vec<String> {
    let direct = unsafe { libc::access(c"/var/run/docker.sock".as_ptr(), libc::W_OK) == 0 };
    if direct {
        argv("docker", args)
    } else {
        privileged("docker", args)
    }
}
pub fn json_lines(s: &str) -> Vec<Value> {
    s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}
pub fn label<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["Labels"].as_str()?.split(',').find_map(|kv| kv.split_once('=').filter(|x| x.0 == key).map(|x| x.1))
}
/// The containers as they were when somebody last asked. Docker takes a moment to answer, and a desktop that opens should not wait for it.
static LAST: Mutex<Option<Vec<Value>>> = Mutex::new(None);
pub fn last() -> Option<Vec<Value>> {
    LAST.lock().clone()
}
pub async fn containers() -> Res<Vec<Value>> {
    let all = run_ok(&cmd(&["ps", "-a", "--no-trunc", "--format", "{{json .}}"]), 15).await.map(|out| json_lines(&out));
    *LAST.lock() = all.as_ref().ok().cloned();
    all
}
pub async fn list() -> Res<Json<Value>> {
    let v: Vec<Value> = containers()
        .await?
        .iter()
        .map(|c| {
            json!({ "id": c["ID"].as_str().unwrap_or("").get(..12), "name": c["Names"], "image": c["Image"],
                    "state": c["State"], "status": c["Status"], "ports": c["Ports"],
                    "project": label(c, "com.docker.compose.project") })
        })
        .collect();
    Ok(Json(json!(v)))
}
pub async fn stats() -> Res<Json<Value>> {
    let out = run_ok(&cmd(&["stats", "--no-stream", "--format", "{{json .}}"]), 20).await?;
    let v: Vec<Value> = json_lines(&out)
        .iter()
        .map(|c| json!({ "name": c["Name"], "cpu": c["CPUPerc"], "mem": c["MemUsage"], "net": c["NetIO"] }))
        .collect();
    Ok(Json(json!(v)))
}
#[derive(Deserialize)]
pub struct Act {
    name: String,
    action: String,
}
pub async fn act(State(app): State<Shared>, Json(b): Json<Act>) -> Res<Json<Value>> {
    check_name(&b.name, "-_.")?;
    let args: &[&str] = match b.action.as_str() {
        "start" | "stop" | "restart" | "pause" | "unpause" => &[&b.action, &b.name],
        "remove" => &["rm", "-f", &b.name],
        _ => return Err(bad("Unknown action")),
    };
    run_ok(&cmd(args), 60).await?;
    app.audit(&format!("container-{}", b.action), &b.name);
    Ok(Json(json!({ "ok": true })))
}
#[derive(Deserialize)]
pub struct Tail {
    #[serde(default)]
    n: Option<u32>,
}
pub async fn logs(Path(name): Path<String>, Query(q): Query<Tail>) -> Res<Json<Value>> {
    check_name(&name, "-_.")?;
    let n = q.n.unwrap_or(300).min(5000).to_string();
    let o = run(&cmd(&["logs", "--tail", &n, "--timestamps", &name]), 20).await?;
    if !o.ok {
        return Err(failed(o.err));
    }
    // Containers write to both streams: merge them back into time order.
    let mut l: Vec<&str> = o.out.lines().chain(o.err.lines()).collect();
    l.sort_by_key(|x| x.get(..30).unwrap_or(x));
    Ok(Json(json!({ "text": l.join("\n") })))
}
pub async fn images() -> Res<Json<Value>> {
    let out = run_ok(&cmd(&["images", "--format", "{{json .}}"]), 15).await?;
    let v: Vec<Value> = json_lines(&out)
        .iter()
        .map(|i| json!({ "id": i["ID"], "name": i["Repository"], "tag": i["Tag"], "size": i["Size"], "age": i["CreatedSince"] }))
        .collect();
    Ok(Json(json!(v)))
}
/// Removes images no container uses. Never touches volumes, where app data lives.
pub async fn prune(State(app): State<Shared>) -> Res<Json<Value>> {
    let step = crate::jobs::Step::new(cmd(&["image", "prune", "-a", "-f"]));
    let id = crate::jobs::start(&app, "Clean up unused images", None, vec![step], |_, _| {})?;
    Ok(Json(json!({ "job": id })))
}
