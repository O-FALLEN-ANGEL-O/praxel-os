//! Live machine metrics read straight from /proc, plus the process list.
use crate::{util::*, Shared};
use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    ffi::CString,
    fs,
    time::{Duration, Instant},
};

const RECENT: usize = 150; // 5 minutes at 2 s
const DAY: usize = 1440; // 24 hours at 1 min

#[derive(Serialize, Clone, Default)]
pub struct Sample {
    pub t: u64,
    pub cpu: f64,
    pub mem: f64,
    pub rx: u64,
    pub tx: u64,
    pub read: u64,
    pub write: u64,
}
#[derive(Default)]
pub struct Metrics {
    recent: VecDeque<Sample>,
    day: VecDeque<Sample>,
    cores: Vec<f64>,
    prev_cpu: Vec<(u64, u64)>,
    prev_io: Option<(Instant, [u64; 4])>,
    minute: Vec<Sample>,
}

fn read(p: &str) -> String {
    fs::read_to_string(p).unwrap_or_default()
}
/// (busy, total) ticks for the whole machine first, then each core.
fn parse_cpu(stat: &str) -> Vec<(u64, u64)> {
    stat.lines()
        .take_while(|l| l.starts_with("cpu"))
        .map(|l| {
            let v: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
            // guest time is already counted inside user time, so stop at steal
            let total: u64 = v.iter().take(8).sum();
            let idle = v.get(3).unwrap_or(&0) + v.get(4).unwrap_or(&0);
            (total - idle, total)
        })
        .collect()
}
fn parse_mem(s: &str) -> HashMap<&str, u64> {
    s.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k, v.split_whitespace().next()?.parse::<u64>().ok()? * 1024))
        })
        .collect()
}
/// Bytes received and sent on real interfaces, skipping loopback and container bridges.
fn parse_net(s: &str) -> (u64, u64) {
    s.lines()
        .skip(2)
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let name = name.trim();
            if ["lo", "veth", "docker", "br-", "virbr", "tailscale", "tun", "wg"].iter().any(|p| name.starts_with(p)) {
                return None;
            }
            let v: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            Some((*v.first()?, *v.get(8)?))
        })
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}
fn whole_disk(name: &str) -> bool {
    !["loop", "ram", "dm-", "zram", "sr", "md"].iter().any(|p| name.starts_with(p))
        && fs::metadata(format!("/sys/block/{name}")).is_ok()
}
fn parse_disk(s: &str, keep: impl Fn(&str) -> bool) -> (u64, u64) {
    s.lines()
        .filter_map(|l| {
            let v: Vec<&str> = l.split_whitespace().collect();
            if !keep(v.get(2)?) {
                return None;
            }
            Some((v.get(5)?.parse::<u64>().ok()? * 512, v.get(9)?.parse::<u64>().ok()? * 512))
        })
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}
/// One digit after the point is all a gauge can show.
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
fn pct(part: u64, all: u64) -> f64 {
    if all == 0 {
        0.0
    } else {
        tenth(part as f64 * 100.0 / all as f64)
    }
}

impl Metrics {
    fn tick(&mut self) {
        let cpu = parse_cpu(&read("/proc/stat"));
        let load: Vec<f64> = cpu
            .iter()
            .enumerate()
            .map(|(i, (busy, total))| {
                let (b, t) = self.prev_cpu.get(i).copied().unwrap_or((*busy, *total));
                pct(busy.saturating_sub(b), total.saturating_sub(t))
            })
            .collect();
        self.prev_cpu = cpu;
        let mi = read("/proc/meminfo");
        let mem = parse_mem(&mi);
        let total = *mem.get("MemTotal").unwrap_or(&0);
        let used = total.saturating_sub(*mem.get("MemAvailable").unwrap_or(&0));
        let (rx, tx) = parse_net(&read("/proc/net/dev"));
        let (rd, wr) = parse_disk(&read("/proc/diskstats"), whole_disk);
        let io = [rx, tx, rd, wr];
        let rate = match &self.prev_io {
            Some((t, old)) => {
                let secs = t.elapsed().as_secs_f64().max(0.1);
                std::array::from_fn(|i| (io[i].saturating_sub(old[i]) as f64 / secs) as u64)
            }
            None => [0; 4],
        };
        self.prev_io = Some((Instant::now(), io));
        self.cores = load.iter().skip(1).copied().collect();
        let s = Sample {
            t: now(),
            cpu: load.first().copied().unwrap_or(0.0),
            mem: pct(used, total),
            rx: rate[0],
            tx: rate[1],
            read: rate[2],
            write: rate[3],
        };
        push(&mut self.recent, s.clone(), RECENT);
        self.minute.push(s);
        if self.minute.len() >= 30 {
            let m = std::mem::take(&mut self.minute);
            let n = m.len() as u64;
            let avg = |f: fn(&Sample) -> u64| m.iter().map(f).sum::<u64>() / n;
            let s = Sample {
                t: now(),
                cpu: tenth(m.iter().map(|x| x.cpu).sum::<f64>() / n as f64),
                mem: tenth(m.iter().map(|x| x.mem).sum::<f64>() / n as f64),
                rx: avg(|x| x.rx),
                tx: avg(|x| x.tx),
                read: avg(|x| x.read),
                write: avg(|x| x.write),
            };
            push(&mut self.day, s, DAY);
        }
    }
}
fn push(q: &mut VecDeque<Sample>, s: Sample, max: usize) {
    if q.len() == max {
        q.pop_front();
    }
    q.push_back(s);
}

pub async fn sampler(app: Shared) {
    let mut every = tokio::time::interval(Duration::from_secs(2));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        every.tick().await;
        app.metrics.lock().tick();
    }
}

fn statvfs(path: &str) -> Option<(u64, u64)> {
    let c = CString::new(path).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let size = s.f_frsize as u64;
    let total = s.f_blocks as u64 * size;
    // Same sum as df: space reserved for root is neither used nor available.
    Some((total.saturating_sub(s.f_bfree as u64 * size), s.f_bavail as u64 * size))
}
/// What is left on the disk that holds this folder.
pub fn disk_free(dir: &std::path::Path) -> Option<u64> {
    statvfs(dir.to_str()?).map(|x| x.1)
}
fn disks() -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    read("/proc/mounts")
        .lines()
        .filter_map(|l| {
            let v: Vec<&str> = l.split_whitespace().collect();
            let (dev, at, kind) = (*v.first()?, v.get(1)?.replace("\\040", " "), *v.get(2)?);
            let real = dev.starts_with("/dev/") && kind != "squashfs" || at == "/";
            // Bind mounts repeat the same device: show it once.
            if !real || !seen.insert(dev.to_string()) {
                return None;
            }
            let (used, free) = statvfs(&at)?;
            Some(json!({ "mount": at, "device": dev, "kind": kind, "used": used, "free": free,
                         "total": used + free, "pct": pct(used, used + free) }))
        })
        .collect()
}
fn temperature() -> Option<f64> {
    fs::read_dir("/sys/class/thermal")
        .ok()?
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("temp")).ok())
        .filter_map(|s| s.trim().parse::<f64>().ok())
        .map(|t| t / 1000.0)
        .filter(|t| (1.0..150.0).contains(t))
        .reduce(f64::max)
}

pub fn snapshot(m: &Metrics) -> Value {
    let mi = read("/proc/meminfo");
    let mem = parse_mem(&mi);
    let g = |k| *mem.get(k).unwrap_or(&0);
    let load: Vec<f64> = read("/proc/loadavg").split(' ').take(3).filter_map(|x| x.parse().ok()).collect();
    let up = read("/proc/uptime").split('.').next().and_then(|x| x.parse::<u64>().ok());
    json!({
        "now": m.recent.back(), "cores": m.cores, "load": load, "uptime": up,
        "mem": { "total": g("MemTotal"), "used": g("MemTotal").saturating_sub(g("MemAvailable")),
                 "cached": g("Cached") + g("Buffers"),
                 "swap_total": g("SwapTotal"), "swap_used": g("SwapTotal").saturating_sub(g("SwapFree")) },
        "disks": disks(), "temp": temperature(),
    })
}
pub async fn get(State(app): State<Shared>, who: crate::people::Me) -> Json<Value> {
    // Guests learn nothing about the machine, only whether their page is up to date.
    let mut v = if who.guest() { json!({}) } else { snapshot(&app.metrics.lock()) };
    v["rev"] = json!(crate::rev_of(&crate::settings(&who.file("prefs.json"))));
    v["me"] = json!(who.rev);
    // An open page compares the build with its own, and so notices that PraxelOS was updated.
    v["version"] = json!(env!("CARGO_PKG_VERSION"));
    v["build"] = json!(&*crate::page::BUILD);
    Json(v)
}
pub async fn history(State(app): State<Shared>, Path(span): Path<String>) -> Json<Value> {
    let m = app.metrics.lock();
    Json(json!(if span == "day" { &m.day } else { &m.recent }))
}

// ---- Processes ----
static PREV: Mutex<Option<(Instant, HashMap<u32, u64>)>> = Mutex::new(None);

/// /proc/PID/stat puts the name in brackets, and the name may itself contain brackets.
fn parse_stat(s: &str) -> Option<(String, char, u64)> {
    let (open, close) = (s.find('(')?, s.rfind(')')?);
    let name = s.get(open + 1..close)?.to_string();
    let v: Vec<&str> = s.get(close + 2..)?.split_whitespace().collect();
    let ticks = v.get(11)?.parse::<u64>().ok()? + v.get(12)?.parse::<u64>().ok()?;
    Some((name, v.first()?.chars().next()?, ticks))
}
pub fn users() -> HashMap<u32, String> {
    read("/etc/passwd")
        .lines()
        .filter_map(|l| {
            let v: Vec<&str> = l.split(':').collect();
            Some((v.get(2)?.parse().ok()?, v.first()?.to_string()))
        })
        .collect()
}
pub async fn processes() -> Json<Value> {
    let list = tokio::task::spawn_blocking(|| {
        let names = users();
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
        let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
        let mut ticks = HashMap::new();
        let mut prev = PREV.lock();
        let secs = prev.as_ref().map_or(0.0, |(t, _)| t.elapsed().as_secs_f64());
        let mut out: Vec<(f64, u64, Value)> = vec![];
        for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            let dir = format!("/proc/{pid}");
            let Some((name, state, t)) = parse_stat(&read(&format!("{dir}/stat"))) else {
                continue;
            };
            ticks.insert(pid, t);
            let cpu = match prev.as_ref().and_then(|(_, p)| p.get(&pid)) {
                Some(old) if secs > 0.2 => t.saturating_sub(*old) as f64 * 100.0 / hz / secs,
                _ => 0.0,
            };
            let rss =
                read(&format!("{dir}/statm")).split(' ').nth(1).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0) * page;
            let uid = fs::metadata(&dir).map(|m| std::os::unix::fs::MetadataExt::uid(&m)).unwrap_or(0);
            let cmd: String =
                read(&format!("{dir}/cmdline")).trim_end_matches('\0').replace('\0', " ").chars().take(300).collect();
            let user = names.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
            let v = json!({ "pid": pid, "name": name, "state": state, "user": user, "mem": rss,
                            "cpu": (cpu * 10.0).round() / 10.0, "cmd": cmd });
            out.push((cpu, rss, v));
        }
        *prev = Some((Instant::now(), ticks));
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        out.into_iter().take(400).map(|x| x.2).collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    Json(json!(list))
}
#[derive(Deserialize)]
pub struct Kill {
    pid: i32,
    #[serde(default)]
    force: bool,
}
pub async fn kill(State(app): State<Shared>, Json(b): Json<Kill>) -> Res<Json<Value>> {
    if b.pid <= 1 || b.pid == std::process::id() as i32 {
        return Err(bad("That process keeps the server or PraxelOS running"));
    }
    let sig = if b.force { libc::SIGKILL } else { libc::SIGTERM };
    if unsafe { libc::kill(b.pid, sig) } != 0 {
        let e = std::io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::EPERM) || is_root() {
            return Err(e.into());
        }
        let flag = if b.force { "-KILL" } else { "-TERM" };
        run_ok(&privileged("kill", &[flag, "--", &b.pid.to_string()]), 5).await?;
    }
    app.audit("kill", &format!("pid {}{}", b.pid, if b.force { " (forced)" } else { "" }));
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_counts_idle_and_iowait() {
        let v = parse_cpu("cpu  10 0 10 70 10 0 0 0 5 0\ncpu0 10 0 10 70 10 0 0 0 0 0\nintr 1");
        assert_eq!(v, vec![(20, 100), (20, 100)]);
    }
    #[test]
    fn net_skips_bridges() {
        let s = "h\nh\n  lo: 9 0 0 0 0 0 0 0 9 0\n ens3: 100 1 0 0 0 0 0 0 50 1\nveth1: 7 0 0 0 0 0 0 0 7 0";
        assert_eq!(parse_net(s), (100, 50));
    }
    #[test]
    fn disk_sectors_become_bytes() {
        let s = "8 0 sda 1 0 2 0 1 0 4 0 0 0\n8 1 sda1 1 0 2 0 1 0 4 0 0 0";
        assert_eq!(parse_disk(s, |n| n == "sda"), (1024, 2048));
    }
    #[test]
    fn process_names_with_brackets() {
        let s = "42 (a (b) c) S 1 1 1 0 -1 0 0 0 0 0 7 3 0 0 20 0 1 0 0 0 0";
        assert_eq!(parse_stat(s), Some(("a (b) c".into(), 'S', 10)));
    }
}
