//! Terminals that keep running on the server: close the laptop, lock the phone,
//! come back and the same shell is still there with its recent output.
use crate::{auth::SessionId, hosts, util::*, Shared};
use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::Response,
    Extension, Json,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::VecDeque, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{broadcast, mpsc, Notify},
};

const SCROLLBACK: usize = 256 * 1024;
const MAX_TERMS: usize = 16;

enum In {
    Keys(Bytes),
    Size(u16, u16),
}
/// What a terminal has shown lately, and what it shows now.
struct Out {
    past: VecDeque<u8>,
    /// So much of it, from the front, was on somebody's screen already.
    seen: usize,
    live: broadcast::Sender<Bytes>,
}
impl Out {
    fn add(&mut self, b: &[u8]) {
        self.past.extend(b);
        let extra = self.past.len().saturating_sub(SCROLLBACK);
        self.past.drain(..extra);
        let watched = self.live.send(Bytes::copy_from_slice(b)).is_ok();
        self.seen = if watched { self.past.len() } else { self.seen.saturating_sub(extra) };
    }
    /// What was seen before, what is new, and what will come.
    fn watch(&mut self) -> (Vec<u8>, Vec<u8>, broadcast::Receiver<Bytes>) {
        let old = self.past.iter().take(self.seen).copied().collect();
        let new = self.past.iter().skip(self.seen).copied().collect();
        self.seen = self.past.len();
        (old, new, self.live.subscribe())
    }
}
pub struct Term {
    id: String,
    title: String,
    created: u64,
    /// The tmux session it shows, and the server that one is on.
    keep: String,
    host: String,
    input: mpsc::Sender<In>,
    /// Scrollback and live output share one lock so a new viewer misses nothing.
    out: Mutex<Out>,
    ended: Mutex<bool>,
    stop: Notify,
}

#[derive(Deserialize)]
pub struct Open {
    #[serde(default)]
    cwd: String,
    #[serde(default)]
    host: String,
    #[serde(default)]
    container: String,
    /// Keep it in tmux, so it outlives even a restart of PraxelOS. The value names the session.
    #[serde(default)]
    keep: String,
}
/// Our own tmux server: no configuration of yours is changed, and no status line is added.
const TMUX: &str = "command -v tmux >/dev/null || { echo \"tmux is missing here, so this terminal is not kept.\"; exec \"${SHELL:-sh}\" -l; }; \
    exec tmux -L praxel -f /dev/null new-session -A -s \"$1\" \\; set -g status off \\; set -g mouse on \\; set -g history-limit 20000";
#[derive(Deserialize)]
pub struct Where {
    #[serde(default)]
    host: String,
}
/// Kept sessions that can be opened again, here or on another server.
pub async fn saved(
    State(app): State<Shared>,
    axum::extract::Query(q): axum::extract::Query<Where>,
) -> Res<Json<Value>> {
    let sh = "tmux -L praxel ls -F '#{session_name} #{session_created}' 2>/dev/null; true";
    let c = if q.host.is_empty() {
        argv("sh", &["-c", sh])
    } else {
        hosts::sh(&app, &hosts::find(&app, &q.host)?, sh, &[]).await?
    };
    let out = run_ok(&c, 15).await?;
    Ok(Json(
        out.lines()
            .filter_map(|l| l.split_once(' '))
            .map(|(n, t)| json!({ "name": n, "created": t.parse::<u64>().ok() }))
            .collect(),
    ))
}
pub async fn open(State(app): State<Shared>, Json(b): Json<Open>) -> Res<Json<Value>> {
    if app.terms.lock().len() >= MAX_TERMS {
        return Err(conflict("16 terminals are open. Close one first"));
    }
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| s.starts_with('/') && std::path::Path::new(s).exists())
        .unwrap_or_else(|| if std::path::Path::new("/bin/bash").exists() { "/bin/bash" } else { "/bin/sh" }.into());
    if !b.keep.is_empty() {
        check_name(&b.keep, "-_")?;
    }
    let (title, cmd) = if !b.host.is_empty() {
        let h = hosts::find(&app, &b.host)?;
        let mut c = hosts::ssh(&app, &h, &["-t"]).await?;
        if !b.keep.is_empty() {
            c.push(hosts::remote(TMUX, &[&b.keep]));
        }
        (h.name.clone(), c)
    } else if !b.container.is_empty() {
        check_name(&b.container, "-_.")?;
        let sh = "command -v bash >/dev/null && exec bash || exec sh";
        (b.container.clone(), crate::docker::cmd(&["exec", "-it", &b.container, "sh", "-c", sh]))
    } else if !b.keep.is_empty() {
        (b.keep.clone(), argv("sh", &["-c", TMUX, "sh", &b.keep]))
    } else {
        ("This server".into(), vec![shell, "-l".into()])
    };
    let cwd = crate::files::clean(&b.cwd)?;
    let cwd = if cwd.is_dir() { cwd } else { "/".into() };
    let (pty, pts) = pty_process::open().map_err(|e| failed(e.to_string()))?;
    let _ = pty.resize(pty_process::Size::new(24, 80));
    let mut child = pty_process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(cwd)
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .kill_on_drop(true)
        .spawn(pts)
        .map_err(|e| failed(format!("Could not open a terminal: {e}")))?;
    let (input, mut keys) = mpsc::channel(256);
    let t = Arc::new(Term {
        id: random_hex(8),
        title,
        created: now(),
        keep: b.keep,
        host: b.host,
        input,
        out: Mutex::new(Out { past: VecDeque::new(), seen: 0, live: broadcast::channel(512).0 }),
        ended: Mutex::new(false),
        stop: Notify::new(),
    });
    app.terms.lock().push(t.clone());
    let (mut rd, mut wr) = pty.into_split();
    tokio::spawn(async move {
        while let Some(m) = keys.recv().await {
            match m {
                In::Keys(k) => {
                    if wr.write_all(&k).await.is_err() {
                        break;
                    }
                }
                In::Size(r, c) => drop(wr.resize(pty_process::Size::new(r, c))),
            }
        }
    });
    let (id, term, app2) = (t.id.clone(), t, app.clone());
    tokio::spawn(async move {
        let mut buf = vec![0u8; 16384];
        let read = async {
            // Reading fails with EIO when the last program on the terminal exits.
            while let Ok(n) = rd.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                term.out.lock().add(&buf[..n]);
            }
        };
        tokio::select! {
            _ = read => {}
            _ = term.stop.notified() => {}
        }
        let _ = child.start_kill();
        let _ = child.wait().await;
        *term.ended.lock() = true;
        // An empty message tells viewers the session is over.
        let _ = term.out.lock().live.send(Bytes::new());
        app2.terms.lock().retain(|x| x.id != term.id);
    });
    Ok(Json(json!({ "id": id })))
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let t = app.terms.lock();
    Json(
        t.iter()
            .map(|t| json!({ "id": t.id, "title": t.title, "created": t.created, "keep": t.keep, "host": t.host }))
            .collect(),
    )
}
fn find(app: &Shared, id: &str) -> Res<Arc<Term>> {
    let t = app.terms.lock();
    t.iter().find(|t| t.id == id).cloned().ok_or_else(|| not_found("That terminal has ended"))
}
pub async fn close(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    find(&app, &id)?.stop.notify_one();
    Ok(Json(json!({ "ok": true })))
}
pub async fn attach(
    State(app): State<Shared>,
    me: Extension<SessionId>,
    Path(id): Path<String>,
    ws: WebSocketUpgrade,
) -> Res<Response> {
    let t = find(&app, &id)?;
    Ok(ws.max_message_size(1 << 20).on_upgrade(move |s| serve(app, me.0 .0, t, s)))
}
#[derive(Deserialize)]
struct Resize {
    rows: u16,
    cols: u16,
}
async fn serve(app: Shared, me: String, t: Arc<Term>, ws: WebSocket) {
    let (mut tx, mut rx) = ws.split();
    let (old, new, mut live) = t.out.lock().watch();
    // Programs ask a terminal what it can do. In output that is shown once more the page must not answer that once more:
    // nobody waits for it now, so the answer would stand in the shell as if you had typed it.
    let mut past = vec![];
    if !old.is_empty() {
        past = vec![Message::Text(r#"{"old":true}"#.into()), Message::Binary(old.into())];
    }
    if !new.is_empty() {
        past.push(Message::Binary(new.into()));
    }
    for m in past {
        if tx.send(m).await.is_err() {
            return;
        }
    }
    let mut beat = tokio::time::interval(std::time::Duration::from_secs(5));
    let mut beats = 0u32;
    let ended = *t.ended.lock();
    if !ended {
        loop {
            tokio::select! {
                m = live.recv() => match m {
                    Ok(b) if b.is_empty() => break,
                    Ok(b) => if tx.send(Message::Binary(b)).await.is_err() { return },
                    // This viewer is too slow: drop it, the page reattaches and replays.
                    Err(_) => return,
                },
                m = rx.next() => match m {
                    Some(Ok(Message::Binary(b))) => if t.input.send(In::Keys(b)).await.is_err() { break },
                    Some(Ok(Message::Text(s))) => {
                        if let Ok(r) = serde_json::from_str::<Resize>(&s) {
                            if (2..=500).contains(&r.rows) && (2..=1000).contains(&r.cols) {
                                let _ = t.input.send(In::Size(r.rows, r.cols)).await;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                    _ => {}
                },
                _ = beat.tick() => {
                    // A device you signed out must not go on typing here.
                    if !app.auth.lock().alive(&me) {
                        return;
                    }
                    beats += 1;
                    // Keeps the connection alive through Cloudflare's idle timeout.
                    if beats % 5 == 0 && tx.send(Message::Ping(Bytes::new())).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
    let _ = tx.send(Message::Text(r#"{"ended":true}"#.into())).await;
    let _ = tx.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_seen_is_told_apart() {
        let mut o = Out { past: VecDeque::new(), seen: 0, live: broadcast::channel(8).0 };
        o.add(b"first ");
        let (old, new, live) = o.watch();
        assert_eq!((&old[..], &new[..]), (&b""[..], &b"first "[..]));
        o.add(b"second ");
        drop(live);
        o.add(b"third");
        let (old, new, live) = o.watch();
        assert_eq!((&old[..], &new[..]), (&b"first second "[..], &b"third"[..]));
        // Nobody watches, and more comes than is kept.
        drop(live);
        o.add(b"0123456789");
        o.add(&vec![b'x'; SCROLLBACK - 4]);
        let (old, new, _live) = o.watch();
        assert_eq!((old.len(), new.len(), &new[..5]), (0, SCROLLBACK, &b"6789x"[..]));
    }
}
