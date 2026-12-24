//! Long-running work (installs, updates, backups) with a live log.
use crate::{util::*, Shared};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{process::Stdio, sync::Arc};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, BufReader},
    process::Command,
    sync::Notify,
};

const MAX_LINES: usize = 2000;
const KEEP: usize = 40;
/// What is running right now, on disk: after a power cut it says what to tidy up, and the installer waits for it.
const UNDER_WAY: &str = "under-way.json";

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Done,
    Failed,
    Cancelled,
}
pub struct Inner {
    status: Status,
    ended: Option<u64>,
    lines: Vec<String>,
    dropped: usize,
    /// The step at work now has to run to its end.
    whole: bool,
    /// Somebody wants it to stop.
    asked: bool,
}
pub struct Job {
    pub id: String,
    pub title: String,
    pub app: Option<String>,
    started: u64,
    inner: Mutex<Inner>,
    stop: Notify,
    left: Left,
}
#[derive(Default)]
pub struct Step {
    pub cmd: Vec<String>,
    /// Runs even after a failure or cancel, such as starting an app again after its backup.
    always: bool,
    /// Never stopped halfway, such as the package manager.
    whole: bool,
    /// Clears away what the command leaves behind when it is stopped, such as a container.
    undo: Vec<String>,
}
impl Step {
    pub fn new(cmd: Vec<String>) -> Self {
        Step { cmd, ..Default::default() }
    }
    pub fn always(mut self) -> Self {
        self.always = true;
        self
    }
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }
    pub fn undo(mut self, cmd: Vec<String>) -> Self {
        self.undo = cmd;
        self
    }
}
/// What has to be done if PraxelOS or the whole server stops in the middle of a job.
#[derive(Serialize, Deserialize, Clone)]
struct Left {
    title: String,
    app: Option<String>,
    undo: Vec<Vec<String>>,
    always: Vec<Vec<String>>,
}
/// A command with everything it started, such as both ends of a pipe. They end together.
struct Family(Option<u32>);
impl Drop for Family {
    fn drop(&mut self) {
        if let Some(p) = self.0 {
            unsafe { libc::kill(-(p as i32), libc::SIGKILL) };
        }
    }
}

impl Job {
    pub fn log(&self, line: impl Into<String>) {
        let mut i = self.inner.lock();
        // Progress bars redraw with \r: keep only the final state of the line.
        let line: String = line.into();
        let line = line.trim_end_matches('\r').rsplit('\r').next().unwrap_or("").to_string();
        i.lines.push(line);
        if i.lines.len() > MAX_LINES {
            let cut = i.lines.len() - MAX_LINES;
            i.lines.drain(..cut);
            i.dropped += cut;
        }
    }
    pub fn status(&self) -> Status {
        self.inner.lock().status
    }
    fn end(&self, status: Status) {
        let mut i = self.inner.lock();
        i.status = status;
        i.ended = Some(now());
    }
    fn brief(&self) -> Value {
        let i = self.inner.lock();
        json!({ "id": self.id, "title": self.title, "app": self.app, "status": i.status,
                "started": self.started, "ended": i.ended, "last": i.lines.last() })
    }
    async fn pump(self: Arc<Self>, r: impl AsyncRead + Unpin) {
        let mut r = BufReader::new(r);
        let mut buf = Vec::new();
        while let Ok(n) = r.read_until(b'\n', &mut buf).await {
            if n == 0 {
                break;
            }
            self.log(String::from_utf8_lossy(&buf).trim_end_matches('\n'));
            buf.clear();
        }
    }
    async fn step(self: &Arc<Self>, s: &Step) -> Result<(), String> {
        self.log(format!("$ {}", s.cmd.join(" ")));
        let mut c = Command::new(&s.cmd[0]);
        c.args(&s.cmd[1..])
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        let mut child = c.spawn().map_err(|e| format!("Could not start {}: {e}", s.cmd[0]))?;
        let mut family = Family(child.id());
        let out = tokio::spawn(self.clone().pump(child.stdout.take().unwrap()));
        let err = tokio::spawn(self.clone().pump(child.stderr.take().unwrap()));
        let st = child.wait().await.map_err(|e| e.to_string())?;
        // It ended by itself, so what it started on purpose may stay.
        family.0 = None;
        // A daemon started by the step may keep the pipe open, so do not wait forever.
        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            let _ = out.await;
            let _ = err.await;
        })
        .await;
        if st.success() {
            Ok(())
        } else {
            Err(format!("{} exited with code {}", s.cmd[0], st.code().unwrap_or(-1)))
        }
    }
    async fn work(self: &Arc<Self>, steps: &[Step]) -> Status {
        let mut status = Status::Done;
        for s in steps {
            if status != Status::Done && !s.always {
                continue;
            }
            let whole = s.whole || s.always;
            let asked = {
                let mut i = self.inner.lock();
                i.whole = whole;
                i.asked && !s.always
            };
            let r = tokio::select! {
                biased;
                _ = self.stop.notified(), if !whole => None,
                _ = std::future::ready(()), if asked => None,
                r = self.step(s) => Some(r),
            };
            if !matches!(r, Some(Ok(()))) && !s.undo.is_empty() {
                let _ = run(&s.undo, 60).await;
            }
            match r {
                Some(Ok(())) => {}
                Some(Err(e)) => {
                    self.log(&e);
                    status = Status::Failed;
                }
                None => {
                    self.log("Cancelled");
                    status = Status::Cancelled;
                }
            }
        }
        status
    }
}

/// What the run before this one left unfinished. It stays in the file until it is dealt with.
static OLD: Mutex<Vec<Left>> = Mutex::new(Vec::new());

/// Reads the list of the run before. Before anything can start that would write it anew.
pub fn remember(app: &Shared) {
    *OLD.lock() = read_json(&app.dir.join(UNDER_WAY)).unwrap_or_default();
}
/// Is there still something of that run nobody has looked after yet?
pub fn recovering() -> bool {
    !OLD.lock().is_empty()
}
/// One at a time, and each looks for itself, so the last one to write knows everything. Not with the list of jobs
/// in hand: a busy disk takes seconds for this, and every page asks for that list.
fn note(app: &Shared) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let mut left = OLD.lock().clone();
    left.extend(app.jobs.lock().iter().filter(|j| j.status() == Status::Running).map(|j| j.left.clone()));
    let f = app.dir.join(UNDER_WAY);
    if left.is_empty() {
        let _ = std::fs::remove_file(f);
    } else if let Err(e) = write_json(&f, &left) {
        eprintln!("{UNDER_WAY}: {}", e.1);
    }
}
/// The title of something that is still running.
pub fn busy(app: &Shared) -> Option<String> {
    app.jobs.lock().iter().find(|j| j.status() == Status::Running).map(|j| j.title.clone())
}
/// At the start: finish what was cut off, such as an app that stood still for its backup, and say so.
pub async fn recover(app: Shared) {
    loop {
        let Some(l) = OLD.lock().first().cloned() else { break };
        for c in &l.undo {
            let _ = run(c, 60).await;
        }
        // It may have been cut off while it tidied up.
        let what = l.title.trim_start_matches("Tidy up after: ").to_string();
        let title = format!("Not finished: {what}");
        let tell = move |app: &Shared, ok: bool| {
            let text = if ok {
                "PraxelOS or the server stopped in the middle of it. Do it again if you still need it."
            } else {
                "PraxelOS or the server stopped in the middle of it, and tidying up did not work. Activity says why."
            };
            crate::notify::send(app, "error", &title, text, "activity");
        };
        if l.always.is_empty() {
            tell(&app, true);
        } else {
            let steps = l.always.into_iter().map(|c| Step::new(c).always()).collect();
            let again = tell.clone();
            // It cannot start when somebody is already doing something with that app.
            if start(&app, &format!("Tidy up after: {what}"), l.app.as_deref(), steps, tell).is_err() {
                again(&app, true);
            }
        }
        drop(OLD.lock().remove(0));
        note(&app);
    }
    note(&app); // also clears away a list that nobody can read
}

/// Start a job. `after` runs once, with whether every required step succeeded.
pub fn start(
    app: &Shared,
    title: &str,
    for_app: Option<&str>,
    steps: Vec<Step>,
    after: impl FnOnce(&Shared, bool) + Send + 'static,
) -> Res<String> {
    let mut jobs = app.jobs.lock();
    if let Some(a) = for_app {
        if jobs.iter().any(|j| j.app.as_deref() == Some(a) && j.status() == Status::Running) {
            return Err(conflict("Something is already running for this app. Wait for it to finish"));
        }
    }
    let job = Arc::new(Job {
        id: random_hex(8),
        title: title.into(),
        app: for_app.map(String::from),
        started: now(),
        inner: Mutex::new(Inner {
            status: Status::Running,
            ended: None,
            lines: vec![],
            dropped: 0,
            whole: false,
            asked: false,
        }),
        stop: Notify::new(),
        left: Left {
            title: title.into(),
            app: for_app.map(String::from),
            undo: steps.iter().filter(|s| !s.undo.is_empty()).map(|s| s.undo.clone()).collect(),
            always: steps.iter().filter(|s| s.always).map(|s| s.cmd.clone()).collect(),
        },
    });
    jobs.push(job.clone());
    while jobs.len() > KEEP {
        match jobs.iter().position(|j| j.status() != Status::Running) {
            Some(i) => drop(jobs.remove(i)),
            None => break,
        }
    }
    drop(jobs);
    note(app);
    app.audit("job", title);
    let (app, id, watch) = (app.clone(), job.id.clone(), job.clone());
    let all = app.clone();
    let work = tokio::spawn(async move {
        let status = job.work(&steps).await;
        after(&app, status == Status::Done);
        job.end(status);
    });
    tokio::spawn(async move {
        // Otherwise a mistake in here would leave it running for good.
        if work.await.is_err() {
            watch.log("PraxelOS made a mistake here. The server's log says more");
            watch.end(Status::Failed);
        }
        note(&all);
    });
    Ok(id)
}

fn find(app: &Shared, id: &str) -> Res<Arc<Job>> {
    let jobs = app.jobs.lock();
    jobs.iter().find(|j| j.id == id).cloned().ok_or_else(|| not_found("That task is gone"))
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let jobs = app.jobs.lock();
    Json(jobs.iter().rev().map(|j| j.brief()).collect())
}
#[derive(Deserialize)]
pub struct From {
    #[serde(default)]
    from: usize,
}
pub async fn get(State(app): State<Shared>, Path(id): Path<String>, Query(q): Query<From>) -> Res<Json<Value>> {
    let j = find(&app, &id)?;
    let mut v = j.brief();
    let i = j.inner.lock();
    let skip = q.from.saturating_sub(i.dropped).min(i.lines.len());
    v["lines"] = json!(i.lines[skip..]);
    v["next"] = json!(i.dropped + i.lines.len());
    Ok(Json(v))
}
pub async fn cancel(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let j = find(&app, &id)?;
    if j.status() == Status::Running {
        let whole = {
            let mut i = j.inner.lock();
            i.asked = true;
            i.whole
        };
        j.stop.notify_one();
        if whole {
            j.log("This step cannot stop halfway, so it runs to its end");
        }
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::PathBuf, time::Duration};
    fn job() -> Arc<Job> {
        let inner =
            Inner { status: Status::Running, ended: None, lines: vec![], dropped: 0, whole: false, asked: false };
        let left = Left { title: "".into(), app: None, undo: vec![], always: vec![] };
        Arc::new(Job {
            id: "".into(),
            title: "".into(),
            app: None,
            started: 0,
            inner: Mutex::new(inner),
            stop: Notify::new(),
            left,
        })
    }
    /// A folder of its own, and steps that leave a file there.
    fn place() -> (PathBuf, impl Fn(&str) -> Step) {
        let d = std::env::temp_dir().join(format!("praxel-jobs-{}", random_hex(4)));
        std::fs::create_dir_all(&d).unwrap();
        let at = d.to_string_lossy().to_string();
        (d, move |sh: &str| Step::new(argv("sh", &["-c", &format!("cd {at}; {sh}")])))
    }
    fn stop(j: &Job) {
        j.inner.lock().asked = true;
        j.stop.notify_one();
    }
    async fn soon() {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    fn files(d: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        v.sort();
        v
    }
    #[tokio::test]
    async fn cancel_stops_all_of_it_and_tidies_up() {
        let (d, sh) = place();
        let steps = [
            sh("touch began; sleep 9 | (sleep 1; touch late)").undo(sh("touch undone").cmd),
            sh("touch never"),
            sh("touch tidy").always(),
        ];
        let j = job();
        let (end, _) = tokio::join!(j.work(&steps), async {
            soon().await;
            stop(&j);
        });
        assert_eq!(end, Status::Cancelled);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert_eq!(files(&d), ["began", "tidy", "undone"], "both ends of the pipe are gone");
    }
    #[tokio::test]
    async fn some_steps_run_to_their_end() {
        let (d, sh) = place();
        let steps = [sh("sleep 1; touch whole").whole(), sh("touch next").whole()];
        let j = job();
        let (end, _) = tokio::join!(j.work(&steps), async {
            soon().await;
            stop(&j);
        });
        assert_eq!((end, files(&d)), (Status::Cancelled, vec!["whole".into()]));
    }
    #[tokio::test]
    async fn after_a_failure_only_the_tidying_runs() {
        let (d, sh) = place();
        let j = job();
        let steps = [sh("exit 3").undo(sh("touch undone").cmd), sh("touch never"), sh("touch tidy").always()];
        assert_eq!(j.work(&steps).await, Status::Failed);
        assert_eq!(files(&d), ["tidy", "undone"]);
        assert!(j.inner.lock().lines.iter().any(|l| l == "sh exited with code 3"));
    }
    #[tokio::test]
    async fn what_a_step_starts_on_purpose_stays() {
        let (d, sh) = place();
        assert_eq!(job().work(&[sh("(sleep 1; touch daemon) >/dev/null 2>&1 &")]).await, Status::Done);
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert_eq!(files(&d), ["daemon"]);
    }
}
