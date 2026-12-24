//! The numbers skins can show: this PC, your PraxelOS server, and the weather.
use crate::http;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GetSystemTime, GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::GetSystemTimes;

#[derive(Default, Clone)]
pub struct Data {
    pub cpu: f64,
    pub mem_used: f64,
    pub mem_total: f64,
    pub down: f64,
    pub up: f64,
    pub battery: Option<f64>,
    pub charging: bool,
    pub disks: Vec<(char, f64, f64)>, // letter, free, total
    pub server: Value,
    pub status: String,
    pub weather: Value,
    pub town: String,
    pub dir: std::path::PathBuf,
}
pub type Shared = Arc<Mutex<Data>>;

/// Watches this PC once a second.
pub fn watch(d: Shared) {
    std::thread::spawn(move || {
        let (mut cpu, mut net, mut n) = (cpu_times(), traffic(), 0u32);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let (c, t) = (cpu_times(), traffic());
            let (busy, all) = (c.0.saturating_sub(cpu.0), c.1.saturating_sub(cpu.1));
            let disks = if n % 20 == 0 { Some(disks()) } else { None };
            let (mu, mt) = memory();
            let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
            let has =
                unsafe { GetSystemPowerStatus(&mut p) } != 0 && p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0;
            let mut d = d.lock().unwrap();
            if all > 0 {
                d.cpu = (busy as f64 * 100.0 / all as f64).clamp(0.0, 100.0);
            }
            // An adapter that goes away makes the total drop: that is not traffic.
            d.down = t.0.saturating_sub(net.0) as f64;
            d.up = t.1.saturating_sub(net.1) as f64;
            (d.mem_used, d.mem_total) = (mu, mt);
            d.battery = has.then_some(p.BatteryLifePercent as f64);
            d.charging = p.ACLineStatus == 1;
            if let Some(x) = disks {
                d.disks = x;
            }
            drop(d);
            (cpu, net, n) = (c, t, n.wrapping_add(1));
        }
    });
}
fn cpu_times() -> (u64, u64) {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (z, z, z);
    unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    let all = n(kernel) + n(user); // kernel time includes idle time
    (all.saturating_sub(n(idle)), all)
}
fn memory() -> (f64, f64) {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    ((m.ullTotalPhys - m.ullAvailPhys) as f64, m.ullTotalPhys as f64)
}
fn traffic() -> (u64, u64) {
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    let mut sum = (0, 0);
    unsafe {
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return sum;
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // Bit 0 marks real hardware. Filters and virtual adapters repeat the same bytes.
        for r in rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 == 1) {
            sum.0 += r.InOctets;
            sum.1 += r.OutOctets;
        }
        FreeMibTable(t as _);
    }
    sum
}
fn disks() -> Vec<(char, f64, f64)> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let c = (b'A' + i) as char;
            let path: Vec<u16> = format!("{c}:\\").encode_utf16().chain([0]).collect();
            let (mut free, mut total) = (0u64, 0u64);
            // 3 is a fixed disk: a missing DVD or a slow network drive is never asked.
            let good = unsafe {
                GetDriveTypeW(path.as_ptr()) == 3
                    && GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) != 0
            };
            (good && total > 0).then_some((c, free as f64, total as f64))
        })
        .collect()
}

/// Plain words for what went wrong. The key itself never shows up in an error.
pub fn ask_server(server: &str, key: &str) -> Result<Value, String> {
    let a =
        http::get(&format!("{}/api/widget", server.trim_end_matches('/')), key).ok_or("The server does not answer")?;
    match a.status {
        200 => serde_json::from_slice(&a.body).map_err(|_| "That address is not a PraxelOS server".into()),
        300..=399 => Err("The server sent this app to another page".into()),
        401 | 403 => Err("The server refused the device key".into()),
        c => Err(format!("The server answered with error {c}")),
    }
}
fn open_meteo(url: &str) -> Option<Value> {
    http::get(url, "").filter(|a| a.status == 200).and_then(|a| serde_json::from_slice(&a.body).ok())
}
pub fn find_town(name: &str) -> Result<(String, f64, f64), String> {
    let v = open_meteo(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1", http::encode(name)))
        .ok_or("The weather service does not answer")?;
    let r = &v["results"][0];
    match (r["name"].as_str(), r["latitude"].as_f64(), r["longitude"].as_f64()) {
        (Some(n), Some(a), Some(b)) => Ok((n.into(), (a * 100.0).round() / 100.0, (b * 100.0).round() / 100.0)),
        _ => Err(format!("No town called {name}")),
    }
}
pub fn ask_weather(lat: f64, lon: f64) -> Option<Value> {
    open_meteo(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"))
}

pub fn size(b: f64) -> String {
    let mut v = b;
    for u in ["B", "KB", "MB", "GB"] {
        if v < 1000.0 {
            return if v < 10.0 && u != "B" { format!("{v:.1} {u}") } else { format!("{v:.0} {u}") };
        }
        v /= 1024.0;
    }
    format!("{v:.1} TB")
}
pub fn span(s: f64) -> String {
    let m = (s / 60.0) as u64;
    match (m / 1440, m / 60 % 24, m % 60) {
        (0, 0, m) => format!("{m} min"),
        (0, h, m) => format!("{h} h {m} min"),
        (1, h, _) => format!("1 day {h} h"),
        (d, h, _) => format!("{d} days {h} h"),
    }
}
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub struct When {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub min: i64,
    pub sec: i64,
}
impl When {
    pub fn here() -> When {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        t.into()
    }
    /// The time at a fixed distance from UTC, in hours: 5.5 is India.
    fn at(offset: f64) -> When {
        let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetSystemTime(&mut t) };
        let w: When = t.into();
        let s = days(w.year, w.month, w.day) * 86400 + w.hour * 3600 + w.min * 60 + w.sec + (offset * 3600.0) as i64;
        let (y, m, d) = date(s.div_euclid(86400));
        let r = s.rem_euclid(86400);
        When { year: y, month: m, day: d, hour: r / 3600, min: r / 60 % 60, sec: r % 60 }
    }
    pub fn weekday(&self) -> i64 {
        (days(self.year, self.month, self.day) + 4).rem_euclid(7)
    }
    pub fn month_name(&self) -> &'static str {
        MONTHS[(self.month - 1) as usize]
    }
    fn format(&self, f: &str) -> String {
        let (h12, wd) = ((self.hour + 11) % 12 + 1, DAYS[self.weekday() as usize]);
        let c: Vec<char> = f.chars().collect();
        let (mut out, mut i) = (String::new(), 0);
        while i < c.len() {
            let n = c[i..].iter().take_while(|x| **x == c[i]).count();
            match (c[i], n) {
                ('H', 1) => out += &self.hour.to_string(),
                ('H', _) => out += &format!("{:02}", self.hour),
                ('h', 1) => out += &h12.to_string(),
                ('h', _) => out += &format!("{h12:02}"),
                ('m', _) => out += &format!("{:02}", self.min),
                ('s', _) => out += &format!("{:02}", self.sec),
                ('a', _) => out += if self.hour < 12 { "AM" } else { "PM" },
                ('d', 1) => out += &self.day.to_string(),
                ('d', 2) => out += &format!("{:02}", self.day),
                ('d', 3) => out += &wd[..3],
                ('d', _) => out += wd,
                ('M', 1) => out += &self.month.to_string(),
                ('M', 2) => out += &format!("{:02}", self.month),
                ('M', 3) => out += &self.month_name()[..3],
                ('M', _) => out += self.month_name(),
                ('y', 2) => out += &format!("{:02}", self.year % 100),
                ('y', _) => out += &self.year.to_string(),
                (x, n) => out.extend(std::iter::repeat_n(x, n)),
            }
            i += n;
        }
        out
    }
}
impl From<SYSTEMTIME> for When {
    fn from(t: SYSTEMTIME) -> When {
        When {
            year: t.wYear as i64,
            month: t.wMonth as i64,
            day: t.wDay as i64,
            hour: t.wHour as i64,
            min: t.wMinute as i64,
            sec: t.wSecond as i64,
        }
    }
}
/// Days since 1970-01-01, and back.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
fn date(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

impl Data {
    /// A number for bars, rings and graphs. None when it is not known.
    pub fn num(&self, name: &str) -> Option<f64> {
        let m = &self.server["metrics"];
        let part = |a: &Value, b: &Value| Some(a.as_f64()? * 100.0 / b.as_f64().filter(|x| *x > 0.0)?);
        Some(match name {
            "cpu" => self.cpu,
            "mem" => self.mem_used * 100.0 / self.mem_total.max(1.0),
            "down" => self.down,
            "up" => self.up,
            "battery" => self.battery?,
            "server.cpu" => m["now"]["cpu"].as_f64()?,
            "server.mem" => part(&m["mem"]["used"], &m["mem"]["total"])?,
            "server.disk" => m["disks"][0]["pct"].as_f64()?,
            "server.down" => m["now"]["rx"].as_f64()?,
            "server.up" => m["now"]["tx"].as_f64()?,
            n => {
                let c = n.strip_prefix("disk.")?.chars().next()?.to_ascii_uppercase();
                self.disks.iter().find(|d| d.0 == c).map(|d| (d.2 - d.1) * 100.0 / d.2)?
            }
        })
    }
    pub fn text(&self, name: &str) -> String {
        if let Some(f) = name.strip_prefix("time:") {
            return When::here().format(f);
        }
        if let Some((off, f)) = name.strip_prefix("utc").and_then(|r| r.split_once(':')) {
            let hours = if off.is_empty() { Some(0.0) } else { off.trim_start_matches('+').parse::<f64>().ok() };
            return hours.filter(|h| h.abs() <= 14.0).map_or_else(|| "?".into(), |h| When::at(h).format(f));
        }
        if let Some(f) = name.strip_prefix("file:") {
            // Only a small text file next to your skins.
            let p = self.dir.join(f);
            return if f.contains("..") || std::fs::metadata(&p).map_or(true, |m| m.len() > 64_000) {
                String::new()
            } else {
                std::fs::read_to_string(p).unwrap_or_default().replace('\r', "")
            };
        }
        let (s, w) = (&self.server, &self.weather["current"]);
        let m = &s["metrics"];
        let deg = |v: &Value| v.as_f64().map(|x| format!("{x:.0}°"));
        let known: Option<String> = match name {
            "mem_used" => Some(size(self.mem_used)),
            "mem_total" => Some(size(self.mem_total)),
            "down" | "up" => self.num(name).map(|v| format!("{}/s", size(v))),
            "server.down" | "server.up" => self.num(name).map(|v| format!("{}/s", size(v))),
            "uptime" => Some(span(unsafe { GetTickCount64() } as f64 / 1000.0)),
            "charging" => Some(if self.charging { "Charging" } else { "On battery" }.into()),
            "server" => Some(s["name"].as_str().unwrap_or("Your server").into()),
            "server.status" => Some(self.status.clone()),
            "server.uptime" => m["uptime"].as_f64().map(span),
            "server.apps" => s["more"]["running"]
                .as_u64()
                .map(|r| format!("{r} of {}", s["more"]["containers"].as_u64().unwrap_or(r))),
            "server.alerts" => s["more"]["alerts"].as_array().map(|a| match a.len() {
                0 => "All good".into(),
                1 => "1 problem".into(),
                n => format!("{n} problems"),
            }),
            "weather.temp" => deg(&w["temperature_2m"]),
            "weather.feels" => deg(&w["apparent_temperature"]),
            "weather.high" => deg(&self.weather["daily"]["temperature_2m_max"][0]),
            "weather.low" => deg(&self.weather["daily"]["temperature_2m_min"][0]),
            "weather.wind" => w["wind_speed_10m"].as_f64().map(|v| format!("{v:.0} km/h")),
            "weather.town" => Some(if self.town.is_empty() { "Set your town".into() } else { self.town.clone() }),
            "weather.text" => w["weather_code"].as_u64().map(|c| {
                match c {
                    0 => "Clear",
                    1 | 2 => "Partly cloudy",
                    3 => "Cloudy",
                    45 | 48 => "Fog",
                    51..=67 | 80..=82 => "Rain",
                    71..=77 | 85 | 86 => "Snow",
                    _ => "Thunderstorm",
                }
                .into()
            }),
            n => match n.strip_prefix("free.").and_then(|c| c.chars().next()) {
                Some(c) => self.disks.iter().find(|d| d.0 == c.to_ascii_uppercase()).map(|d| size(d.1)),
                None => self.num(n).map(|v| format!("{v:.0}")),
            },
        };
        known.unwrap_or_else(|| "--".into())
    }
    /// Replaces every {name} in a text.
    pub fn fill(&self, t: &str) -> String {
        let (mut out, mut rest) = (String::new(), t);
        while let Some(a) = rest.find('{') {
            let Some(b) = rest[a..].find('}') else { break };
            out += &rest[..a];
            out += &self.text(&rest[a + 1..a + b]);
            rest = &rest[a + b + 1..];
        }
        out + rest
    }
    /// Rows for a list: a name, a text on the right and whether it is bad news.
    pub fn rows(&self, of: &str) -> Vec<(String, String, bool)> {
        let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let s = |v: &Value| v.as_str().unwrap_or("").to_string();
        match of {
            "disks" => self
                .disks
                .iter()
                .map(|d| (format!("Disk {}", d.0), format!("{} free", size(d.1)), d.1 / d.2 < 0.1))
                .collect(),
            "server.disks" => list(&self.server["metrics"]["disks"])
                .iter()
                .map(|d| {
                    (
                        s(&d["mount"]),
                        format!("{} free", size(d["free"].as_f64().unwrap_or(0.0))),
                        d["pct"].as_f64().unwrap_or(0.0) >= 90.0,
                    )
                })
                .collect(),
            "servers" => list(&self.server["servers"])
                .iter()
                .map(|h| {
                    let (n, down) = (&h["state"]["now"], h["state"]["down"].as_bool().unwrap_or(false));
                    let t = if down {
                        "Not answering".into()
                    } else if let Some(c) = n["cpu"].as_f64() {
                        format!("{c:.0}% load, {:.0}% memory", n["mem"].as_f64().unwrap_or(0.0))
                    } else {
                        "Checking".into()
                    };
                    (s(&h["name"]), t, down)
                })
                .collect(),
            "alerts" => {
                list(&self.server["more"]["alerts"]).iter().map(|a| (s(&a["text"]), String::new(), true)).collect()
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        assert_eq!((days(1970, 1, 1), days(2000, 3, 1)), (0, 11017));
        for d in [-1, 0, 58, 59, 60, 11016, 20000, 47540] {
            let (y, m, x) = date(d);
            assert_eq!(days(y, m, x), d);
        }
        let w = When { year: 2026, month: 12, day: 2, hour: 0, min: 5, sec: 9 };
        assert_eq!(w.format("dddd, d MMMM yyyy h:mm a"), "Wednesday, 2 December 2026 12:05 AM");
        assert_eq!(w.format("ddd dd/MM HH:mm:ss"), "Wed 02/12 00:05:09");
    }
    #[test]
    fn values() {
        let mut d = Data { cpu: 23.4, disks: vec![('C', 25e9, 100e9)], ..Default::default() };
        d.server = serde_json::json!({ "name": "main", "metrics": { "now": { "cpu": 7 }, "mem": { "used": 1, "total": 4 }, "uptime": 90000 },
            "servers": [{ "name": "a", "state": { "down": true } }, { "name": "b", "state": null }] });
        assert_eq!(d.fill("{cpu}% {disk.c}% {nothing} {"), "23% 75% -- {");
        assert_eq!(d.fill("{server} {server.cpu}% {server.mem}% {server.uptime}"), "main 7% 25% 1 day 1 h");
        assert_eq!(d.rows("servers")[0].1, "Not answering");
        assert_eq!(d.text("file:../secret"), "");
        assert_eq!((size(999.0), size(1536.0), size(2.5e9)), ("999 B".into(), "1.5 KB".into(), "2.3 GB".into()));
    }
}
