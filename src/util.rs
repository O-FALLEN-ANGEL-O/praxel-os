//! Shared helpers: API errors, safe command running, atomic writes, validation.
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::{
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::AsyncWriteExt,
    process::{ChildStdin, Command},
};

#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);
pub type Res<T> = Result<T, ApiError>;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind::*;
        let code = match e.kind() {
            NotFound => StatusCode::NOT_FOUND,
            PermissionDenied => StatusCode::FORBIDDEN,
            AlreadyExists => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(code, e.to_string())
    }
}

pub fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}
pub fn not_found(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, msg.into())
}
pub fn conflict(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::CONFLICT, msg.into())
}
pub fn failed(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_GATEWAY, msg.into())
}

/// Work that goes on for as long as the server runs. After a mistake it starts again.
pub fn forever<F: std::future::Future<Output = ()> + Send + 'static>(
    app: &crate::Shared,
    work: fn(crate::Shared) -> F,
) {
    let app = app.clone();
    tokio::spawn(async move {
        loop {
            let _ = tokio::spawn(work(app.clone())).await;
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        }
    });
}

/// A lock that still opens after one request failed while holding it.
#[derive(Default)]
pub struct Mutex<T>(std::sync::Mutex<T>);
impl<T> Mutex<T> {
    pub const fn new(v: T) -> Self {
        Mutex(std::sync::Mutex::new(v))
    }
    pub fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("the OS random source is unavailable");
    hex(&buf)
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Write to a temporary file, then rename, so a crash never leaves half a file.
/// Everything PraxelOS stores is private to its own user (mode 0600).
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", random_hex(4)));
    let result = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
/// For logs: lines go to the end, and only this account can read them.
pub fn append_private(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(path)
}
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
/// Something that may not exist yet. Any other trouble is an error and not "empty", because the caller
/// changes what it gets here and writes it back: starting from nothing would lose the rest.
pub fn read_if_there(path: &Path) -> std::io::Result<Vec<u8>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        r => r,
    }
}
/// Saves what PraxelOS remembers. A damaged file is set aside first, never written over.
pub fn write_json<T: serde::Serialize + serde::de::DeserializeOwned>(path: &Path, v: &T) -> Res<()> {
    let data = serde_json::to_vec_pretty(v).map_err(|e| bad(e.to_string()))?;
    let old = read_if_there(path)?;
    if !old.is_empty() && serde_json::from_slice::<T>(&old).is_err() {
        let aside = path.with_extension(format!("damaged-{}", now()));
        std::fs::rename(path, &aside)?;
        eprintln!("{} could not be understood. It is kept as {}", path.display(), aside.display());
    }
    Ok(write_atomic(path, &data)?)
}
/// Held while a file is read, changed and written back: two changes at the same moment would undo each other.
pub fn one_change() -> std::sync::MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock()
}
/// Changes what a file remembers. Nothing is written when `f` refuses.
pub fn change<T, R>(path: &Path, f: impl FnOnce(&mut T) -> Res<R>) -> Res<R>
where
    T: serde::Serialize + serde::de::DeserializeOwned + Default,
{
    let _one = one_change();
    // What cannot be read is an error and not "empty". What cannot be understood is set aside by write_json.
    let mut all = serde_json::from_slice(&read_if_there(path)?).unwrap_or_default();
    let r = f(&mut all)?;
    write_json(path, &all)?;
    Ok(r)
}

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Prefix a command with `sudo -n` when we are not root. Arguments always stay
/// a list: nothing here goes through a shell, so values cannot inject commands.
pub fn privileged(cmd: &str, args: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if !is_root() {
        v.extend(["sudo".into(), "-n".into()]);
    }
    v.push(cmd.into());
    v.extend(args.iter().map(|s| s.to_string()));
    v
}
pub fn argv(cmd: &str, args: &[&str]) -> Vec<String> {
    std::iter::once(cmd).chain(args.iter().copied()).map(String::from).collect()
}
/// Packs files with tar. GNU tar ends with 1 when a file changed while it was read, such as a log
/// that something still writes to. The archive is whole all the same, so that counts as done.
pub fn pack(args: &[&str]) -> Vec<String> {
    let mut v = argv("bash", &["-c", "tar \"$@\" || [ $? = 1 ]", "tar"]);
    v.extend(args.iter().map(|a| a.to_string()));
    v
}

pub struct Output {
    pub ok: bool,
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// Hand a program its input. One that stops before it has read everything says why in its
/// own words, so the closed pipe is no error here. False: it takes nothing more.
pub async fn feed(to: &mut ChildStdin, data: &[u8]) -> std::io::Result<bool> {
    match to.write_all(data).await {
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        r => r.map(|()| true),
    }
}
pub async fn run_in(cmd: &[String], input: Option<&str>, secs: u64) -> Res<Output> {
    // Messages name the program itself, not the sudo in front of it.
    let name = cmd.iter().find(|w| *w != "sudo" && !w.starts_with('-')).unwrap_or(&cmd[0]);
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..])
        .env("LC_ALL", "C.UTF-8")
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = c.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            failed(format!("{} is not installed on this server", cmd[0]))
        } else {
            failed(format!("Could not run {}: {e}", cmd[0]))
        }
    })?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        feed(&mut stdin, text.as_bytes()).await?;
    }
    let out = tokio::time::timeout(Duration::from_secs(secs), child.wait_with_output())
        .await
        .map_err(|_| ApiError(StatusCode::GATEWAY_TIMEOUT, format!("{name} did not finish within {secs} seconds")))??;
    Ok(Output {
        ok: out.status.success(),
        code: out.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&out.stdout).into_owned(),
        err: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
pub async fn run(cmd: &[String], secs: u64) -> Res<Output> {
    run_in(cmd, None, secs).await
}
/// Run and turn a non-zero exit into an error carrying the command's own words.
pub async fn run_ok(cmd: &[String], secs: u64) -> Res<String> {
    let o = run(cmd, secs).await?;
    if o.ok {
        return Ok(o.out);
    }
    let msg = if o.err.trim().is_empty() { o.out } else { o.err };
    let msg = msg.trim();
    Err(failed(if msg.contains("a password is required") {
        "PraxelOS needs passwordless sudo for this. See the install guide.".to_string()
    } else if msg.is_empty() {
        let name = cmd.iter().find(|w| *w != "sudo" && !w.starts_with('-')).unwrap_or(&cmd[0]);
        format!("{name} failed with exit code {}", o.code)
    } else {
        msg.chars().take(600).collect()
    }))
}

/// Short identifiers used in paths and command arguments: ids, unit names, containers.
pub fn check_name(s: &str, extra: &str) -> Res<()> {
    let ok = !s.is_empty()
        && s.len() <= 200
        && s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        && !s.contains("..")
        && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if ok {
        Ok(())
    } else {
        Err(bad(format!("Invalid name: {}", s.chars().take(60).collect::<String>())))
    }
}
/// What this server calls itself.
pub fn host_name() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default().trim().to_string()
}
pub fn slug(s: &str) -> String {
    let raw: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    raw.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_at_the_same_moment_all_count() {
        let f = std::env::temp_dir().join(format!("praxel-change-{}.json", random_hex(4)));
        let add = |n: u32| {
            change(&f, |all: &mut Vec<u32>| {
                if n == 13 {
                    Err(bad("not this one"))
                } else {
                    all.push(n);
                    Ok(())
                }
            })
        };
        std::thread::scope(|s| {
            for t in 0..8 {
                s.spawn(move || (0..5).for_each(|i| drop(add(t * 5 + i))));
            }
        });
        let mut all: Vec<u32> = read_json(&f).unwrap();
        all.sort();
        assert_eq!(all, (0..40).filter(|n| *n != 13).collect::<Vec<_>>());
        std::fs::remove_file(&f).unwrap();
    }
    #[test]
    fn packing_fails_only_when_something_is_missing() {
        let ok = |file: &str| {
            let c = pack(&["cf", "/dev/null", file]);
            std::process::Command::new(&c[0]).args(&c[1..]).stderr(Stdio::null()).status().unwrap().success()
        };
        assert!(ok("/etc/hostname"));
        assert!(!ok("/no/such/file"));
    }
    #[test]
    fn names_reject_flags_and_traversal() {
        assert!(check_name("nginx.service", "-_.@:").is_ok());
        assert!(check_name("getty@tty1.service", "-_.@:").is_ok());
        for evil in ["", "-rf", "../etc", "a..b", "a b", "a;b", "a/b", "$(x)", "a\nb"] {
            assert!(check_name(evil, "-_.@:").is_err(), "{evil:?} was accepted");
        }
    }
    #[tokio::test]
    async fn a_program_that_stops_early_still_says_why() {
        let cmd = ["sh", "-c", "exec <&-; echo 'No room left' >&2; exit 3"].map(String::from);
        let o = run_in(&cmd, Some(&"x".repeat(1 << 20)), 10).await.unwrap();
        assert_eq!((o.ok, o.code, o.err.trim()), (false, 3, "No room left"));
    }
    #[test]
    fn a_lock_outlives_a_panic() {
        let m = std::sync::Arc::new(Mutex::new(1));
        let n = m.clone();
        let _ = std::thread::spawn(move || {
            let _held = n.lock();
            panic!("on purpose");
        })
        .join();
        assert_eq!(*m.lock(), 1);
    }
    #[test]
    fn slugs() {
        assert_eq!(slug("  My Cool App! "), "my-cool-app");
        assert_eq!(slug("../.."), "");
    }
    #[test]
    fn atomic_write_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let p = std::env::temp_dir().join(format!("praxel-{}", random_hex(4)));
        write_atomic(&p, b"one").unwrap();
        write_atomic(&p, b"two").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::remove_file(&p).unwrap();
    }
    #[test]
    fn a_damaged_list_is_kept() {
        let d = std::env::temp_dir().join(format!("praxel-{}", random_hex(4)));
        let p = d.join("list.json");
        std::fs::create_dir_all(d.join("busy.json")).unwrap();
        std::fs::write(&p, "[1, 2").unwrap();
        write_json(&p, &vec![7]).unwrap();
        write_json(&p, &vec![7, 8]).unwrap();
        assert_eq!(read_json::<Vec<u32>>(&p), Some(vec![7, 8]));
        let kept: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("damaged"))
            .collect();
        assert!(kept.len() == 1 && std::fs::read(kept[0].path()).unwrap() == b"[1, 2");
        // A folder stands in for a file that cannot be read right now: nothing may happen to it.
        assert!(write_json(&d.join("busy.json"), &vec![7]).is_err() && d.join("busy.json").is_dir());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
