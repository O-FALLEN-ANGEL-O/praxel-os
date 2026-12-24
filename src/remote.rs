//! Files on other servers, over the same SSH connection as the terminal.
//! Answers have the same shape as the local file manager, so the app is the same.
use crate::{files, hosts, util::*, Shared};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::header,
    response::Response,
    Json,
};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use std::process::Stdio;

const MAX_TEXT: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
pub struct At {
    #[serde(default)]
    path: String,
    #[serde(default)]
    q: String,
    dl: Option<String>,
    replace: Option<String>,
}
async fn go(app: &Shared, id: &str, script: &str, args: &[&str], secs: u64) -> Res<String> {
    let h = hosts::find(app, id)?;
    run_ok(&hosts::sh(app, &h, script, args).await?, secs).await
}
/// "~" and "" mean the remote home folder; anything else must be a full path.
fn path(p: &str) -> Res<String> {
    if p.is_empty() || p == "~" {
        return Ok("~".into());
    }
    Ok(files::clean(p)?.to_string_lossy().into())
}
const LIST: &str = "[ \"$1\" = '~' ] && set -- \"$HOME\"; cd -- \"$1\" || exit 1; pwd; echo \"$HOME\"; \
    find . -mindepth 1 -maxdepth 1 -printf '%y\\t%Y\\t%s\\t%T@\\t%m\\t%u\\t%f\\0'";
fn entry(dir: &str, l: &str) -> Option<Value> {
    let v: Vec<&str> = l.splitn(7, '\t').collect();
    let name = v.get(6)?.trim_start_matches("./");
    let full = if name.starts_with('/') { name.to_string() } else { format!("{}/{name}", dir.trim_end_matches('/')) };
    Some(json!({ "name": full.rsplit('/').next(), "path": full, "dir": v[1] == "d", "link": v[0] == "l",
        "size": v[2].parse::<u64>().ok()?, "mtime": v[3].split('.').next()?.parse::<i64>().ok()?,
        "mode": v[4], "owner": v[5] }))
}
pub async fn list(State(app): State<Shared>, Path(id): Path<String>, Query(q): Query<At>) -> Res<Json<Value>> {
    let out = go(&app, &id, LIST, &[&path(&q.path)?], 20).await?;
    let mut l = out.splitn(3, '\n');
    let (dir, home) = (l.next().unwrap_or("/"), l.next().unwrap_or("/"));
    let v: Vec<Value> = l.next().unwrap_or("").split('\0').filter_map(|x| entry(dir, x)).collect();
    Ok(Json(json!({ "path": dir, "home": home, "entries": v })))
}
pub async fn search(State(app): State<Shared>, Path(id): Path<String>, Query(q): Query<At>) -> Res<Json<Value>> {
    if q.q.trim().len() < 2 {
        return Err(bad("Type at least two letters"));
    }
    // Escaped so the text is searched for as written.
    let want: String =
        q.q.trim().chars().flat_map(|c| if "*?[]\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
    let script = "[ \"$1\" = '~' ] && set -- \"$HOME\" \"$2\"; timeout 8 find \"$1\" -xdev -iname \"*$2*\" \
                  -printf '%y\\t%Y\\t%s\\t%T@\\t%m\\t%u\\t%p\\0' 2>/dev/null | head -z -n 201; true";
    let out = go(&app, &id, script, &[&path(&q.path)?, &want], 15).await?;
    let v: Vec<Value> = out.split('\0').filter_map(|x| entry("", x)).collect();
    Ok(Json(json!({ "more": v.len() > 200, "entries": v })))
}
pub async fn raw(State(app): State<Shared>, Path(id): Path<String>, Query(q): Query<At>) -> Res<Response> {
    let p = path(&q.path)?;
    let h = hosts::find(&app, &id)?;
    let size = go(&app, &id, "[ -f \"$1\" ] && [ -r \"$1\" ] && stat -Lc %s -- \"$1\"", &[&p], 15).await;
    let size = size.map_err(|_| not_found("That file cannot be read on the other server"))?;
    let c = hosts::sh(&app, &h, "cat -- \"$1\"", &[&p]).await?;
    let mut child = tokio::process::Command::new(&c[0])
        .args(&c[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let out = child.stdout.take().ok_or_else(|| failed("No output"))?;
    // The child lives as long as the download, and ends with it.
    let s = tokio_util::io::ReaderStream::with_capacity(out, 65536).map(move |x| {
        let _keep = &child;
        x
    });
    let (kind, how, name) = files::served(std::path::Path::new(&p), q.dl.is_some());
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_LENGTH, size.trim())
        .header(header::CONTENT_DISPOSITION, format!("{how}; filename*=UTF-8''{name}"))
        .body(Body::from_stream(s))
        .map_err(|e| failed(e.to_string()))
}
const STAMP: &str = "stat -Lc '%Y.%s' -- \"$1\"";
pub async fn text(State(app): State<Shared>, Path(id): Path<String>, Query(q): Query<At>) -> Res<Json<Value>> {
    let p = path(&q.path)?;
    let script = "[ -f \"$1\" ] || exit 1; stat -Lc '%Y.%s' -- \"$1\"; head -c 2097153 -- \"$1\"";
    let out = go(&app, &id, script, &[&p], 30).await?;
    let (stamp, text) = out.split_once('\n').unwrap_or((&out, ""));
    if text.len() > MAX_TEXT {
        return Err(bad("This file is over 2 MB. Download it instead"));
    }
    if text.contains('\u{fffd}') || text.contains('\0') {
        return Err(bad("This is not a text file"));
    }
    Ok(Json(json!({ "path": p, "text": text, "stamp": stamp })))
}
#[derive(Deserialize)]
pub struct Save {
    path: String,
    text: String,
    stamp: Option<String>,
}
pub async fn save(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Save>) -> Res<Json<Value>> {
    let (p, h) = (path(&b.path)?, hosts::find(&app, &id)?);
    if let Some(want) = &b.stamp {
        if go(&app, &id, STAMP, &[&p], 15).await.is_ok_and(|s| s.trim() != want) {
            return Err(conflict("This file changed on the server since you opened it"));
        }
    }
    // Complete copy first, then in place: keeps owner, mode and links, and survives a lost connection.
    let script = "t=$(mktemp) && cat >\"$t\" && [ \"$(wc -c <\"$t\")\" = \"$2\" ] && cat \"$t\" >\"$1\"; r=$?; rm -f \"$t\"; exit $r";
    let c = hosts::sh(&app, &h, script, &[&p, &b.text.len().to_string()]).await?;
    let o = run_in(&c, Some(&b.text), 60).await?;
    if !o.ok {
        return Err(failed(if o.err.trim().is_empty() { "The file was not saved".into() } else { o.err }));
    }
    app.audit("edit", &format!("{p} on {}", h.name));
    Ok(Json(json!({ "stamp": go(&app, &id, STAMP, &[&p], 15).await?.trim() })))
}
pub async fn upload(
    State(app): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<At>,
    head: axum::http::HeaderMap,
    body: Body,
) -> Res<Json<Value>> {
    let mut s = body.into_data_stream();
    let r = async {
        let (p, h) = (path(&q.path)?, hosts::find(&app, &id)?);
        let size = head.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).ok_or_else(|| bad("Unknown size"))?;
        if q.replace.is_none() && go(&app, &id, "[ ! -e \"$1\" ]", &[&p], 15).await.is_err() {
            return Err(conflict("A file with that name is already there, or the server cannot be reached"));
        }
        let script = "t=\"$1.praxel-upload\"; cat >\"$t\" && [ \"$(wc -c <\"$t\")\" = \"$2\" ] && mv -f -- \"$t\" \"$1\" || { rm -f -- \"$t\"; exit 1; }";
        let c = hosts::sh(&app, &h, script, &[&p, size]).await?;
        let mut child = tokio::process::Command::new(&c[0])
            .args(&c[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let mut to = child.stdin.take().ok_or_else(|| failed("No input"))?;
        while let Some(x) = s.next().await {
            if !feed(&mut to, &x.map_err(|_| bad("The upload was interrupted"))?).await? {
                break;
            }
        }
        drop(to);
        let o = child.wait_with_output().await?;
        if !o.status.success() {
            return Err(failed(format!("The other server did not accept the file. {}", String::from_utf8_lossy(&o.stderr).trim())));
        }
        app.audit("upload", &format!("{p} on {}", h.name));
        Ok(Json(json!({ "ok": true })))
    }
    .await;
    if r.is_err() {
        while let Some(Ok(_)) = s.next().await {}
    }
    r
}
#[derive(Deserialize)]
pub struct Op {
    op: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    to: String,
    #[serde(default)]
    name: String,
}
pub async fn op(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Op>) -> Res<Json<Value>> {
    let named = matches!(b.op.as_str(), "mkdir" | "touch" | "rename" | "compress");
    if named {
        files::name_ok(&b.name)?;
    }
    let mut paths = vec![];
    for p in &b.paths {
        let p = files::clean(p)?;
        if !matches!(b.op.as_str(), "copy" | "compress" | "extract") {
            files::guard_system(&p)?;
        }
        paths.push(p.to_string_lossy().into_owned());
    }
    let to = if b.to.is_empty() { String::new() } else { path(&b.to)? };
    let script = match b.op.as_str() {
        "mkdir" => "mkdir -- \"$1/$2\"",
        "touch" => "[ ! -e \"$1/$2\" ] && : >\"$1/$2\"",
        "rename" => "shift; n=$1; d=$(dirname -- \"$2\"); [ ! -e \"$d/$n\" ] || { echo 'That name is taken' >&2; exit 1; }; mv -- \"$2\" \"$d/$n\"",
        "copy" => "d=$1; shift 2; cp -a --backup=numbered -t \"$d\" -- \"$@\"",
        "move" => "d=$1; shift 2; for f; do [ ! -e \"$d/$(basename -- \"$f\")\" ] || { echo \"$(basename -- \"$f\") is already there\" >&2; exit 1; }; done; mv -t \"$d\" -- \"$@\"",
        "chmod" => "m=$2; shift 2; chmod \"$m\" -- \"$@\"",
        // GNU tar ends with 1 when a file changed while it was read. The archive is whole all the same.
        "compress" => "n=$2; shift 2; d=$(dirname -- \"$1\"); o=\"$d/$n.tar.gz\"; [ ! -e \"$o\" ] || { echo 'That archive already exists' >&2; exit 1; }; for f; do shift; set -- \"$@\" \"./$(basename -- \"$f\")\"; done; tar czf \"$o\" -C \"$d\" -- \"$@\" && exit; s=$?; [ $s = 1 ] && tar --version 2>/dev/null | grep -q 'GNU tar' && exit; rm -f -- \"$o\"; exit $s",
        // Other servers have no PraxelOS Trash, so the app says this cannot be undone.
        "delete" => "shift 2; rm -rf -- \"$@\"",
        _ => return Err(bad("That is not available on another server")),
    };
    if b.op == "chmod" && !(3..=4).contains(&b.name.len()) | !b.name.bytes().all(|c| (b'0'..=b'7').contains(&c)) {
        return Err(bad("Permissions look like 644 or 755"));
    }
    if paths.is_empty() && !matches!(b.op.as_str(), "mkdir" | "touch") {
        return Err(bad("Nothing is selected"));
    }
    let mut args: Vec<&str> = vec![&to, &b.name];
    args.extend(paths.iter().map(|s| s.as_str()));
    go(&app, &id, script, &args, 300).await?;
    app.audit(
        &b.op,
        &format!("{} on another server", if paths.is_empty() { format!("{to}/{}", b.name) } else { paths.join(", ") }),
    );
    Ok(Json(json!({ "ok": true })))
}
