//! Your own projects from Git: build, try on staging, release, and go back in one click.
use crate::{docker, jobs, util::*, vault, Shared};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Default)]
struct Version {
    tag: String,
    commit: String,
    when: u64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Project {
    #[serde(default)]
    id: String,
    name: String,
    repo: String,
    branch: String,
    /// The port the program listens on inside its container.
    inner: u16,
    live_port: u16,
    staging_port: u16,
    #[serde(default)]
    versions: Vec<Version>,
    #[serde(default)]
    staging: String,
    #[serde(default)]
    live: String,
}
const KEEP: usize = 5;

fn load(app: &Shared) -> Vec<Project> {
    read_json(&app.dir.join("projects.json")).unwrap_or_default()
}
fn find(app: &Shared, id: &str) -> Res<Project> {
    load(app).into_iter().find(|p| p.id == id).ok_or_else(|| not_found("Unknown project"))
}
fn change(app: &Shared, id: &str, f: impl FnOnce(&mut Project)) -> Res<()> {
    let _one = app.projects.lock();
    let mut all = load(app);
    if let Some(p) = all.iter_mut().find(|p| p.id == id) {
        f(p);
    }
    write_json(&app.dir.join("projects.json"), &all)
}
fn repo_ok(r: &str) -> bool {
    let web = r.starts_with("https://") || r.starts_with("ssh://");
    let scp = r.strip_prefix("git@").is_some_and(|x| x.contains(':'));
    (web || scp) && r.len() < 400 && !r.chars().any(|c| c.is_whitespace() || c.is_control())
}
fn image(id: &str, tag: &str) -> String {
    format!("praxel-p-{id}:{tag}")
}
pub async fn list(State(app): State<Shared>) -> Json<Value> {
    let up = docker::containers().await;
    // When Docker does not answer in time, nobody may read that everything stands still.
    let state = |name: String| match &up {
        Ok(l) => l.iter().find(|c| c["Names"] == name).map(|c| c["State"].clone()),
        Err(_) => Some(json!("unknown")),
    };
    Json(
        load(&app)
            .iter()
            .map(|p| {
                let mut v = json!(p);
                v["live_state"] = json!(state(format!("praxel-p-{}-live", p.id)));
                v["staging_state"] = json!(state(format!("praxel-p-{}-staging", p.id)));
                v
            })
            .collect(),
    )
}
#[derive(Deserialize)]
pub struct Save {
    #[serde(flatten)]
    project: Project,
    env: Option<String>,
}
pub async fn save(State(app): State<Shared>, Json(b): Json<Save>) -> Res<Json<Value>> {
    let mut p = b.project;
    if p.name.trim().is_empty() || p.name.len() > 60 || !repo_ok(&p.repo) {
        return Err(bad("Fill in a name, and an address such as https://github.com/you/project.git"));
    }
    if p.repo.split_once("://").is_some_and(|x| x.0 == "https" && x.1.split('/').next().unwrap_or("").contains('@')) {
        return Err(bad("Leave passwords out of the address. For a private project use its git@ address and add this server's key to it"));
    }
    check_name(&p.branch, "-_./")?;
    if [p.inner, p.live_port, p.staging_port].iter().any(|x| *x == 0)
        || p.live_port == p.staging_port
        || p.live_port < 1024
        || p.staging_port < 1024
    {
        return Err(bad("Choose two different ports above 1023"));
    }
    // Before anything is stored, so a refused text never leaves half a project.
    let line = |l: &str| {
        l.trim().is_empty() || l.starts_with('#') || l.split_once('=').is_some_and(|x| check_name(x.0, "_").is_ok())
    };
    if !b.env.as_deref().unwrap_or("").lines().all(line) {
        return Err(bad("Write one NAME=value on each line"));
    }
    let _one = app.projects.lock();
    let mut all = load(&app);
    if all.iter().any(|x| {
        x.id != p.id && [x.live_port, x.staging_port].iter().any(|v| [p.live_port, p.staging_port].contains(v))
    }) {
        return Err(conflict("Another project already uses one of those ports"));
    }
    if let Some(old) = all.iter_mut().find(|x| x.id == p.id && !p.id.is_empty()) {
        (p.versions, p.live, p.staging) = (old.versions.clone(), old.live.clone(), old.staging.clone());
        *old = p.clone();
    } else {
        p = Project {
            id: format!("{}-{}", slug(&p.name).chars().take(24).collect::<String>().trim_matches('-'), random_hex(2))
                .trim_matches('-')
                .into(),
            versions: vec![],
            live: String::new(),
            staging: String::new(),
            ..p
        };
        all.push(p.clone());
    }
    write_json(&app.dir.join("projects.json"), &all)?;
    if let Some(env) = b.env {
        vault::put(&app.dir, &format!("env-{}", p.id), &env)?;
    }
    app.audit("project", &p.name);
    Ok(Json(json!(p)))
}
pub async fn get(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let p = find(&app, &id)?;
    Ok(Json(json!({ "project": p, "env": vault::get(&app.dir, &format!("env-{id}")).unwrap_or_default() })))
}
/// Start a new version beside the old one's name; put the old one back if it does not answer.
const SWAP: &str = r#"
name=$1 image=$2 port=$3 inner=$4 envf=$5; shift 5
d() { "${D[@]}" "$@"; }
D=("$@")
old=$name-old
if [ -z "$(d ps -aq -f "name=^$name$")" ] && [ -n "$(d ps -aq -f "name=^$old$")" ]; then d rename "$old" "$name"; fi
d rm -f "$old" >/dev/null 2>&1
had=$(d ps -aq -f "name=^$name$")
if [ -n "$had" ]; then d stop -t 20 "$name" >/dev/null && d rename "$name" "$old" || exit 1; fi
back() {
  echo "$1"; d logs --tail 40 "$name" 2>&1; d rm -f "$name" >/dev/null 2>&1
  if [ -n "$had" ]; then d rename "$old" "$name" && d start "$name" >/dev/null && echo "The version that was running before is back."; fi
  exit 1
}
d run -d --name "$name" --restart unless-stopped --env-file "$envf" -e "PORT=$inner" -p "127.0.0.1:$port:$inner" -v "$name-data:/data" "$image" >/dev/null || back "It could not start"
echo "Waiting for an answer on port $port"
for _ in $(seq 45); do
  code=$(curl -s -o /dev/null -m 3 -w '%{http_code}' "http://127.0.0.1:$port/")
  if [ "$code" -gt 0 ] && [ "$code" -lt 500 ]; then d rm -f "$old" >/dev/null 2>&1; echo "It answers (code $code)."; exit 0; fi
  [ "$(d inspect -f '{{.State.Restarting}}{{.State.Running}}' "$name" 2>/dev/null)" = falsetrue ] || { sleep 1; [ "$(d inspect -f '{{.RestartCount}}' "$name")" -lt 3 ] || back "It keeps stopping"; }
  sleep 1
done
back "It did not answer within 45 tries"
"#;
fn swap(app: &Shared, p: &Project, slot: &str, tag: &str) -> Res<(jobs::Step, std::path::PathBuf)> {
    // Docker reads settings from a file, so they never show in the process list. It is removed after the job.
    let envf = app.dir.join("deploy").join(format!("{}-{}.env", p.id, random_hex(4)));
    std::fs::create_dir_all(app.dir.join("deploy"))?;
    write_atomic(&envf, vault::get(&app.dir, &format!("env-{}", p.id)).unwrap_or_default().as_bytes())?;
    let port = if slot == "live" { p.live_port } else { p.staging_port }.to_string();
    let name = format!("praxel-p-{}-{slot}", p.id);
    let mut c = argv(
        "bash",
        &["-c", SWAP, "bash", &name, &image(&p.id, tag), &port, &p.inner.to_string(), &envf.to_string_lossy()],
    );
    c.extend(docker::cmd(&[]));
    let gone = argv("rm", &["-f", "--", &envf.to_string_lossy()]);
    // Halfway neither version runs.
    Ok((jobs::Step::new(c).whole().undo(gone), envf))
}
#[derive(Deserialize)]
pub struct Act {
    action: String,
    #[serde(default)]
    tag: String,
}
pub async fn act(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Act>) -> Res<Json<Value>> {
    let p = find(&app, &id)?;
    let who = format!("_project-{id}");
    let job = match b.action.as_str() {
        "staging" => {
            let src = app.dir.join("deploy").join(&id);
            let tag = format!("v{}", now());
            let (step, envf) = swap(&app, &p, "staging", &tag)?;
            let clone = "set -e; rm -rf \"$1\"; GIT_TERMINAL_PROMPT=0 GIT_ALLOW_PROTOCOL=https:ssh GIT_SSH_COMMAND='ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new' \
                         git clone --depth 1 --branch \"$2\" -- \"$3\" \"$1\"; git -C \"$1\" log -1 --format='%h %s' | tee \"$1.commit\"; \
                         [ -f \"$1/Dockerfile\" ] || { echo 'This project has no Dockerfile at its top level. Add one, then try again.'; exit 1; }";
            let s = src.to_string_lossy().into_owned();
            let steps = vec![
                jobs::Step::new(argv("bash", &["-c", clone, "bash", &s, &p.branch, &p.repo])),
                jobs::Step::new(docker::cmd(&["build", "-t", &image(&id, &tag), &s])),
                step,
                jobs::Step::new(argv("rm", &["-rf", "--", &s])).always(),
            ];
            let title = format!("Build {} for staging", p.name);
            jobs::start(&app, &title, Some(&who), steps, move |app, ok| {
                let _ = std::fs::remove_file(envf);
                let commit =
                    std::fs::read_to_string(app.dir.join("deploy").join(format!("{id}.commit"))).unwrap_or_default();
                if ok {
                    let _ = change(app, &id, |p| {
                        p.versions.insert(
                            0,
                            Version {
                                tag: tag.clone(),
                                commit: commit.trim().chars().take(120).collect(),
                                when: now(),
                            },
                        );
                        p.staging = tag;
                    });
                    tidy(app, &id);
                }
            })?
        }
        "release" | "rollback" => {
            let tag = if b.action == "release" { p.staging.clone() } else { b.tag };
            if !p.versions.iter().any(|v| v.tag == tag) {
                return Err(conflict("Build it for staging first"));
            }
            let (step, envf) = swap(&app, &p, "live", &tag)?;
            let title =
                format!("{} {}", if b.action == "release" { "Release" } else { "Go back to an earlier" }, p.name);
            jobs::start(&app, &title, Some(&who), vec![step], move |app, ok| {
                let _ = std::fs::remove_file(envf);
                if ok {
                    let _ = change(app, &id, |p| p.live = tag);
                }
            })?
        }
        "remove" => {
            let (a, s) = (format!("praxel-p-{id}-live"), format!("praxel-p-{id}-staging"));
            let steps = vec![jobs::Step::new(docker::cmd(&["rm", "-f", &a, &s]))];
            jobs::start(&app, &format!("Remove {}", p.name), Some(&who), steps, move |app, ok| {
                if ok {
                    let _one = app.projects.lock();
                    let mut all = load(app);
                    all.retain(|p| p.id != id);
                    let _ = write_json(&app.dir.join("projects.json"), &all);
                    let _ = vault::put(&app.dir, &format!("env-{id}"), "");
                }
            })?
        }
        _ => return Err(bad("Unknown action")),
    };
    Ok(Json(json!({ "job": job })))
}
/// Keep the newest builds, and always the ones in use.
fn tidy(app: &Shared, id: &str) {
    let mut gone = vec![];
    let _ = change(app, id, |p| {
        let (live, staging) = (p.live.clone(), p.staging.clone());
        let mut n = 0;
        p.versions.retain(|v| {
            n += 1;
            let keep = n <= KEEP || v.tag == live || v.tag == staging;
            if !keep {
                gone.push(image(&p.id, &v.tag));
            }
            keep
        });
    });
    tokio::spawn(async move {
        for i in gone {
            let _ = run(&docker::cmd(&["rmi", &i]), 60).await;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn addresses() {
        for ok in ["https://github.com/a/b.git", "git@github.com:a/b.git", "ssh://git@host/x"] {
            assert!(super::repo_ok(ok));
        }
        for no in ["--upload-pack=x", "ext::sh -c id", "file:///etc", "https://a b", "/tmp/x"] {
            assert!(!super::repo_ok(no), "{no}");
        }
    }
}
