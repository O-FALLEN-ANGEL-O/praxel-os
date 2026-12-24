//! Icon packs the owner adds: an Android pack, Material icons, any archive or folder of pictures.
//! The file is read once, by the crate in icons/, which writes everything again in its own words.
use crate::{metrics::disk_free, util::*, Shared};
use axum::{
    body::{Body, BodyDataStream},
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use futures_util::StreamExt;
use praxel_icons::{names::Want, About, Set};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use tokio::io::AsyncWriteExt;

const SETS: usize = 12;
/// The largest file, in bytes.
const MOST: u64 = 400 << 20;
/// Reading a pack takes a whole core for a few seconds.
static READER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// The sets in use, so the list of their icons is not read again for each picture.
static OPEN: Mutex<Vec<(String, Arc<Set>)>> = Mutex::new(vec![]);

fn place(app: &Shared, id: &str) -> Res<PathBuf> {
    check_name(id, "")?;
    Ok(app.dir.join("icons").join(id))
}
fn all(app: &Shared) -> Vec<(String, About)> {
    let dirs = std::fs::read_dir(app.dir.join("icons")).into_iter().flatten().flatten();
    let mut v: Vec<(String, About)> = dirs
        .filter_map(|e| {
            Some((
                e.file_name().into_string().ok().filter(|n| check_name(n, "").is_ok())?,
                praxel_icons::about(&e.path())?,
            ))
        })
        .collect();
    v.sort_by_key(|x| (x.1.own, x.1.when));
    v
}
fn one(id: &str, a: &About) -> Value {
    let mut v = json!(a);
    v["id"] = json!(id);
    v
}
/// Runs `work` with a set, away from the threads that answer requests.
async fn with<T: Send + 'static>(app: &Shared, id: String, work: impl FnOnce(&Set) -> T + Send + 'static) -> Res<T> {
    let dir = place(app, &id)?;
    let job = tokio::task::spawn_blocking(move || {
        let mut all = OPEN.lock();
        let s = match all.iter().position(|x| x.0 == id) {
            Some(i) => all[i].1.clone(),
            None => {
                let s = Arc::new(Set::open(&dir)?);
                all.insert(0, (id, s.clone()));
                all.truncate(2);
                s
            }
        };
        drop(all);
        Some(work(&s))
    });
    job.await
        .map_err(|_| failed("That icon pack could not be read"))?
        .ok_or_else(|| not_found("That icon pack is gone"))
}
fn forget(id: &str) {
    OPEN.lock().retain(|x| x.0 != id);
}

pub async fn list(State(app): State<Shared>) -> Json<Value> {
    Json(json!({ "sets": all(&app).iter().map(|(id, a)| one(id, a)).collect::<Vec<_>>(), "most": MOST }))
}
#[derive(Deserialize)]
pub struct Add {
    #[serde(default)]
    name: String,
    /// The file is one icon of the owner's, which joins the others.
    own: Option<u8>,
}
pub async fn add(State(app): State<Shared>, Query(q): Query<Add>, body: Body) -> Res<Json<Value>> {
    let mut s = body.into_data_stream();
    let r = receive(&app, q, &mut s).await;
    if r.is_err() {
        // Browsers only look at the answer once they have sent everything.
        while let Some(Ok(_)) = s.next().await {}
    }
    let (id, about, from) = r?;
    app.audit("icons-add", &about.name);
    Ok(Json(json!({ "set": one(&id, &about), "from": from })))
}
/// A folder that goes away when the work ends, whatever happens in between.
struct Tidy(PathBuf);
impl Drop for Tidy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
async fn receive(app: &Shared, q: Add, s: &mut BodyDataStream) -> Res<(String, About, usize)> {
    let sets = all(app);
    let own = q.own.is_some();
    if !own && sets.iter().filter(|x| !x.1.own).count() >= SETS {
        return Err(conflict("There is room for 12 icon packs. Remove one first"));
    }
    let root = app.dir.join("icons");
    let new = Tidy(root.join(format!(".new-{}", random_hex(6))));
    tokio::fs::create_dir(&new.0).await?;
    let up = new.0.join("up");
    let mut f = tokio::fs::File::create_new(&up).await?;
    let (mut n, mut look) = (0, 0);
    while let Some(chunk) = s.next().await {
        let chunk = chunk.map_err(|_| bad("The upload was interrupted"))?;
        // Several files may be on their way at once.
        if n >= look {
            enough(&root, 0)?;
            look = n + (16 << 20);
        }
        n += chunk.len() as u64;
        if n > MOST {
            return Err(bad(
                "That file is larger than 400 MB. Choose a smaller pack, or only the folder with the icons",
            ));
        }
        f.write_all(&chunk).await?;
    }
    f.flush().await?;
    drop(f);
    let _one = READER.lock().await;
    let free = enough(&root, 3 * n)?;
    let name: String = q.name.chars().take(200).collect();
    let mut made = make(app, &new.0, &name, own, free / 3).await?;
    // One icon is no pack. It joins the owner's others.
    if made.1.count == 1 && !own {
        made = make(app, &new.0, &name, true, free / 3).await?;
    }
    let set = new.0.join("set");
    if set.exists() {
        tokio::fs::rename(&set, place(app, &made.0)?).await?;
    }
    forget(&made.0);
    Ok(made)
}
/// The room on the disk, when it holds this much and a reserve for everything else.
fn enough(root: &std::path::Path, size: u64) -> Res<u64> {
    let free = disk_free(root).unwrap_or(u64::MAX);
    if free < size + (256 << 20) {
        return Err(conflict("The disk is nearly full. Make some room first"));
    }
    Ok(free)
}
/// Reads the file `up` in the folder `new`. The owner's loose icons share one set, which only grows. A pack gets a new
/// name each time, so browsers may keep its pictures.
async fn make(app: &Shared, new: &std::path::Path, name: &str, own: bool, room: u64) -> Res<(String, About, usize)> {
    let old = all(app).into_iter().find(|x| own && x.1.own).map(|x| x.0);
    let id = old.clone().unwrap_or_else(|| random_hex(6));
    let _ = tokio::fs::remove_dir_all(new.join("set")).await;
    let to = if old.is_some() { place(app, &id)? } else { new.join("set") };
    let (up, name) = (new.join("up"), name.to_string());
    let work = tokio::task::spawn_blocking(move || Set::make(&up, &name, &to, own, room.min(1500 << 20)));
    let (about, from) = work.await.map_err(|_| failed("That file could not be read"))?.map_err(bad)?;
    Ok((id, about, from))
}
pub async fn remove(State(app): State<Shared>, Path(id): Path<String>) -> Res<Json<Value>> {
    let dir = place(&app, &id)?;
    let about = praxel_icons::about(&dir).ok_or_else(|| not_found("That icon pack is gone"))?;
    // It disappears at once. The files may take a moment.
    let old = Tidy(app.dir.join("icons").join(format!(".new-{}", random_hex(6))));
    tokio::fs::rename(&dir, &old.0).await?;
    forget(&id);
    let _ = tokio::task::spawn_blocking(move || drop(old)).await;
    app.audit("icons-remove", &about.name);
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Ask {
    #[serde(default)]
    style: String,
    #[serde(default)]
    want: Vec<Want>,
    #[serde(default)]
    pick: Vec<u32>,
}
/// Which icon of the set belongs to which app.
pub async fn dress(State(app): State<Shared>, Path(id): Path<String>, Json(q): Json<Ask>) -> Res<Json<Value>> {
    with(&app, id, move |s| s.dress(&q.style, &q.want, &q.pick)).await.map(Json)
}
#[derive(Deserialize)]
pub struct Find {
    #[serde(default)]
    q: String,
    #[serde(default)]
    style: String,
    #[serde(default)]
    from: usize,
    n: Option<usize>,
}
pub async fn find(State(app): State<Shared>, Path(id): Path<String>, Query(f): Query<Find>) -> Res<Json<Value>> {
    let q: String = f.q.chars().take(80).collect();
    with(&app, id, move |s| s.find(&q, &f.style, f.from, f.n.unwrap_or(60))).await.map(Json)
}
pub async fn picture(State(app): State<Shared>, Path((id, n)): Path<(String, usize)>) -> Res<Response> {
    let (kind, b) = with(&app, id, move |s| s.picture(n)).await?.ok_or_else(|| not_found("That icon is gone"))?;
    // A number never gets another picture, so the browser may keep it.
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], b)
        .into_response())
}
/// What an interrupted upload left behind.
pub fn tidy(dir: &std::path::Path) {
    for e in std::fs::read_dir(dir.join("icons")).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(".new-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}
