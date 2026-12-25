//! Wallpapers: scenes drawn here at the size of each screen, and your own pictures.
use crate::{
    auth::SessionId,
    people::{Me, Who},
    prefs_of,
    util::*,
    Shared,
};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use praxel_art::{draw, png, Hour, SCENES};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The longest side of a drawing, and the most pixels in one.
const SIDE: u32 = 3200;
const AREA: f32 = 8e6;
/// The scene of a new PraxelOS, as in ui/js/prefs.js.
const FIRST: (&str, u64) = ("harbour", 4);
/// Someone who has not signed in gets the nearest of these, so nobody can keep the server busy drawing.
const SHAPES: [(u32, u32); 9] = [
    (1408, 768),
    (1920, 1088),
    (2560, 1472),
    (3200, 1800),
    (832, 1728),
    (1216, 2560),
    (1664, 2368),
    (2368, 1664),
    (2560, 1216),
];
/// The last drawings. A picture is 20 to 80 KB, so they fit in memory.
static DRAWN: Mutex<Vec<(String, Bytes)>> = Mutex::new(vec![]);
/// One drawing at a time: it takes a whole core and up to 30 MB.
static PEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn scenes() -> Json<Value> {
    Json(SCENES.iter().map(|s| json!({ "id": s.id, "name": s.name, "about": s.about })).collect())
}
fn near(w: u32, h: u32) -> (u32, u32) {
    let far = |&(a, b): &(u32, u32)| {
        let (x, y) = ((w as f32 / a as f32).ln(), (h as f32 / b as f32).ln());
        ((x * x + y * y) * 1000.0) as u32
    };
    SHAPES.into_iter().min_by_key(far).unwrap_or(SHAPES[0])
}
fn fit(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (w.clamp(64, SIDE), h.clamp(64, SIDE));
    let k = (AREA / (w as f32 * h as f32)).sqrt().min(1.0);
    ((w as f32 * k) as u32, (h as f32 * k) as u32)
}
/// The part of the wallpaper settings that may show before you sign in. Your own pictures never do.
pub fn outside(prefs: &Value) -> Option<Value> {
    let w = &prefs["wallpaper"];
    let kind = w["kind"].as_str()?;
    ["scene", "plain"].contains(&kind).then(|| {
        json!({ "kind": kind, "id": w["id"], "seed": w["seed"], "hour": w["hour"], "dim": w["dim"], "ink": w["ink"] })
    })
}
fn known(name: &str) -> Option<Bytes> {
    let mut all = DRAWN.lock();
    let i = all.iter().position(|x| x.0 == name)?;
    let x = all.remove(i);
    all.insert(0, x);
    Some(all[0].1.clone())
}
fn one() -> u64 {
    1
}
#[derive(Deserialize)]
pub struct Want {
    #[serde(default)]
    hour: String,
    #[serde(default = "one")]
    seed: u64,
    #[serde(default)]
    w: u32,
    #[serde(default)]
    h: u32,
}
pub async fn scene(
    State(app): State<Shared>,
    me: Option<Extension<SessionId>>,
    Path(id): Path<String>,
    Query(q): Query<Want>,
) -> Res<Response> {
    let hour = Hour::parse(&q.hour).unwrap_or(Hour::Day);
    let ((w, h), secs) = if me.is_some() {
        (fit(q.w, q.h), 604_800)
    } else {
        let set = outside(&prefs_of(&app)).unwrap_or_default();
        if set["id"].as_str().unwrap_or(FIRST.0) != id || set["seed"].as_u64().unwrap_or(FIRST.1) != q.seed {
            return Err(ApiError(StatusCode::UNAUTHORIZED, "Sign in to continue".into()));
        }
        (near(q.w, q.h), 300)
    };
    let name = format!("{id} {} {} {w}x{h}", hour.name(), q.seed);
    let b = match known(&name) {
        Some(b) => b,
        None => {
            let _one = PEN.lock().await;
            // Another request may have drawn it while this one waited.
            match known(&name) {
                Some(b) => b,
                None => {
                    let paint = move || draw(&id, hour, q.seed as u32, w, h).map(|m| png::small(&m));
                    let b = tokio::task::spawn_blocking(paint)
                        .await
                        .map_err(|_| failed("That scene could not be drawn"))?;
                    let b = Bytes::from(
                        b.ok_or_else(|| not_found("There is no such scene"))?
                            .ok_or_else(|| failed("That scene could not be drawn"))?,
                    );
                    let mut all = DRAWN.lock();
                    all.insert(0, (name, b.clone()));
                    all.truncate(80);
                    b
                }
            }
        }
    };
    Ok((
        [(header::CONTENT_TYPE, "image/png".to_string()), (header::CACHE_CONTROL, format!("private, max-age={secs}"))],
        b,
    )
        .into_response())
}

// ---- Your own pictures, for the wallpaper, icons and frames ----
/// How many, and how much together. Guests get less, because the disk belongs to somebody else.
fn room(who: &Who) -> (usize, u64) {
    if who.guest() {
        (20, 40_000_000)
    } else {
        (200, 300_000_000)
    }
}
pub fn kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}
fn place(who: &Who, id: &str) -> Res<PathBuf> {
    check_name(id, "")?;
    Ok(who.file("pictures").join(id))
}
fn all(who: &Who) -> Vec<Value> {
    let mut v: Vec<Value> = std::fs::read_dir(who.file("pictures"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            let id = e.file_name().into_string().ok().filter(|n| check_name(n, "").is_ok())?;
            Some(json!({ "id": id, "size": m.len(), "when": std::os::unix::fs::MetadataExt::mtime(&m) }))
        })
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x["when"].as_i64()));
    v
}
pub async fn pictures(who: Me) -> Json<Value> {
    Json(json!(all(&who)))
}
pub async fn add(who: Me, b: Bytes) -> Res<Json<Value>> {
    kind(&b).ok_or_else(|| bad("Use a JPEG, PNG or WebP picture"))?;
    let (old, (most, space)) = (all(&who), room(&who));
    let used: u64 = old.iter().filter_map(|x| x["size"].as_u64()).sum();
    if old.len() >= most || used + b.len() as u64 > space {
        let mb = space / 1_000_000;
        return Err(conflict(format!("There is room for {most} pictures or {mb} MB. Remove some first")));
    }
    let id = random_hex(6);
    write_atomic(&place(&who, &id)?, &b)?;
    Ok(Json(json!({ "id": id })))
}
pub async fn picture(who: Me, Path(id): Path<String>) -> Res<Response> {
    show(tokio::fs::read(place(&who, &id)?).await.map_err(|_| not_found("That picture is gone"))?)
}
pub fn show(b: Vec<u8>) -> Res<Response> {
    let kind = kind(&b).ok_or_else(|| not_found("That picture is damaged"))?;
    // A name is never used twice, so the browser may keep it.
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], b)
        .into_response())
}
pub async fn remove(who: Me, Path(id): Path<String>) -> Res<Json<Value>> {
    std::fs::remove_file(place(&who, &id)?).map_err(|_| not_found("That picture is gone"))?;
    Ok(Json(json!({ "ok": true })))
}
/// PraxelOS 0.2 kept one wallpaper. The settings call it "first" now.
pub fn move_old(dir: &std::path::Path) {
    let _ = std::fs::rename(dir.join("wallpaper"), dir.join("pictures").join("first"));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visitors_get_a_near_shape() {
        assert_eq!(near(1408, 768), (1408, 768));
        assert_eq!(near(1216, 2560), (1216, 2560));
        assert_eq!(near(0, 0), near(1, 1));
        assert_eq!(near(9999, 5000), (3200, 1800));
        let (w, h) = near(1000, 2100);
        assert!(h > w, "a phone gets an upright picture");
    }
    #[test]
    fn drawings_stay_within_bounds() {
        assert_eq!(fit(1408, 768), (1408, 768));
        assert_eq!(fit(0, 0), (64, 64));
        let (w, h) = fit(u32::MAX, u32::MAX);
        assert!(w <= SIDE && (w as f32 * h as f32) <= AREA);
    }
    #[test]
    fn own_pictures_stay_inside() {
        let w = |k: &str| outside(&json!({ "wallpaper": { "kind": k, "id": "tea", "seed": 9, "list": ["secret"] } }));
        assert_eq!(w("scene").unwrap()["id"], "tea");
        assert!(!w("scene").unwrap().to_string().contains("secret"));
        assert!(w("pictures").is_none() && outside(&json!({})).is_none());
    }
    #[test]
    fn only_pictures_are_pictures() {
        assert_eq!(kind(b"RIFF1234WEBPVP8 "), Some("image/webp"));
        for no in [&b"<svg onload=alert(1)>"[..], b"GIF89a", b"", b"\xff\xd8"] {
            assert!(kind(no).is_none());
        }
    }
}
