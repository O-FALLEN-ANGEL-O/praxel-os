//! Praxel Widgets: small live panels on the Windows desktop, for this PC and your PraxelOS server.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod data;
mod draw;
mod http;
mod skin;

use data::Shared;
use serde::{Deserialize, Serialize};
use skin::Skin;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, SystemTime};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB};
use windows_sys::Win32::System::ApplicationInstallationAndServicing::*;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, ReleaseCapture, SetCapture, SetFocus};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Settings {
    server: String,
    /// Locked with your Windows account, so the file is useless on another PC.
    key: String,
    town: String,
    lat: f64,
    lon: f64,
    locked: bool,
    widget: Vec<Place>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Place {
    skin: String,
    x: i32,
    y: i32,
    size: u32,
    opacity: u32,
    on_top: bool,
}
impl Default for Place {
    fn default() -> Self {
        Place { skin: String::new(), x: i32::MIN, y: 0, size: 100, opacity: 100, on_top: false }
    }
}
struct Widget {
    hwnd: HWND,
    skin: Result<Skin, String>,
    changed: Option<SystemTime>,
    past: draw::History,
    drawn: String,
    place: Place,
}
struct App {
    dir: PathBuf,
    home: PathBuf,
    set: Settings,
    data: Shared,
    live: std::sync::Arc<std::sync::Mutex<Settings>>,
    widgets: Vec<Widget>,
    main: HWND,
}
thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}
/// Never call something that sends window messages from inside: the borrow is still held.
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
thread_local! {
    /// "Show desktop" is on: the widgets stand in front of the desktop window until it is over.
    static BARE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
const TRAY: u32 = WM_APP + 1;
const TICK: usize = 1;

// ---- Files ----
/// Your widgets and notes, where you find them.
fn folder() -> PathBuf {
    ours(&FOLDERID_Documents)
}
/// The settings of this PC. Two PCs can share their documents, but neither the key nor the screen.
fn home() -> PathBuf {
    ours(&FOLDERID_LocalAppData)
}
fn ours(id: &windows_sys::core::GUID) -> PathBuf {
    if let Some(d) = std::env::var_os("PRAXEL_WIDGETS_DIR") {
        return d.into();
    }
    let mut p = null_mut();
    let docs = unsafe {
        let ok = SHGetKnownFolderPath(id, 0, null_mut(), &mut p) == 0;
        let s = if ok {
            String::from_utf16_lossy(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count()))
        } else {
            String::new()
        };
        CoTaskMemFree(p as _);
        s
    };
    if docs.is_empty() { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()) } else { docs.into() }
        .join("Praxel Widgets")
}
/// Puts the built-in skins there the first time. Files you changed are never touched.
fn prepare(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let seen = dir.join(".skins");
    let had = std::fs::read_to_string(&seen).unwrap_or_default();
    for (n, t) in skin::BUILT_IN {
        let f = dir.join(format!("{n}.toml"));
        if !had.lines().any(|l| l == n) && !f.exists() {
            std::fs::write(f, t)?;
        }
    }
    let mut names: Vec<&str> = had.lines().collect();
    names.extend(skin::BUILT_IN.iter().map(|b| b.0));
    names.sort();
    names.dedup();
    std::fs::write(seen, names.join("\n"))?;
    if !dir.join("notes.txt").exists() {
        std::fs::write(dir.join("notes.txt"), "Click here to write a note.")?;
    }
    Ok(())
}
fn load(dir: &Path, name: &str) -> (Result<Skin, String>, Option<SystemTime>) {
    let f = dir.join(format!("{name}.toml"));
    let at = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
    (std::fs::read_to_string(&f).map_err(|_| format!("{name}.toml is missing")).and_then(|t| Skin::parse(&t)), at)
}
/// A skin with a mistake shows the mistake instead of vanishing.
fn or_message(s: &Result<Skin, String>, name: &str) -> Skin {
    s.clone().unwrap_or_else(|e| {
        let mut m = Skin::parse("width=320\nheight=110\nbackground='#12151DF2'\nradius=14\n[[item]]\nfont='semibold'\nx=16\ny=14\n[[item]]\nsize=12\nx=16\ny=38\nw=290").unwrap();
        m.items[0].text = format!("{name}.toml has a mistake");
        m.items[1].text = e.replace(['{', '}'], "").lines().filter(|l| !l.trim().is_empty()).take(4).collect::<Vec<_>>().join("\n");
        m
    })
}
fn skins(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
        .filter(|n| n != "settings")
        .collect();
    v.sort();
    v
}
fn save() {
    with(|a| {
        a.set.widget = a.widgets.iter().map(|w| w.place.clone()).collect();
        *a.live.lock().unwrap() = a.set.clone();
        let (tmp, f) = (a.home.join("settings.tmp"), a.home.join("settings.toml"));
        if let Ok(t) = toml::to_string_pretty(&a.set) {
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(tmp, f);
            }
        }
    });
}
/// Locks or unlocks a text with the signed-in Windows account.
fn guard(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    let mut b = b.to_vec();
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_mut_ptr() };
    let mut to = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if lock {
            CryptProtectData(&from, null(), null(), null(), null(), 1, &mut to)
        } else {
            CryptUnprotectData(&from, null_mut(), null(), null(), null(), 1, &mut to)
        };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(to.pbData as _);
        Some(v)
    }
}
fn lock_key(k: &str) -> String {
    guard(k.as_bytes(), true).map(|v| v.iter().map(|b| format!("{b:02x}")).collect()).unwrap_or_default()
}
fn open_key(k: &str) -> String {
    let b: Option<Vec<u8>> =
        k.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
    b.and_then(|b| guard(&b, false)).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}

// ---- Server and weather, on their own thread ----
fn fetcher(d: Shared, live: std::sync::Arc<std::sync::Mutex<Settings>>) {
    std::thread::spawn(move || {
        // Times, not rounds: while the PC sleeps, rounds stand still.
        let (mut asked, mut pause) = (SystemTime::UNIX_EPOCH, 0);
        let (mut town, mut seen) = (String::new(), SystemTime::UNIX_EPOCH);
        loop {
            let s = live.lock().unwrap().clone();
            if s.server.is_empty() {
                d.lock().unwrap().status = "Not set up".into();
            } else {
                let r = data::ask_server(&s.server, &open_key(&s.key));
                let mut d = d.lock().unwrap();
                match r {
                    Ok(v) => (d.server, d.status) = (v, "Connected".into()),
                    // Old numbers would look live, so they go.
                    Err(e) => (d.server, d.status) = (serde_json::Value::Null, e),
                }
            }
            if s.town != town || asked.elapsed().map_or(true, |t| t.as_secs() >= pause) {
                let w = if s.town.is_empty() { None } else { data::ask_weather(s.lat, s.lon) };
                // The weather of the last hour still holds. Older numbers would look new, so they go.
                if w.is_some() || s.town != town || seen.elapsed().map_or(true, |t| t.as_secs() > 3600) {
                    let mut d = d.lock().unwrap();
                    (d.weather, d.town) = (w.clone().unwrap_or_default(), s.town.clone());
                }
                // Without an answer it asks again in a minute, not in 25.
                (asked, pause) = (SystemTime::now(), if w.is_some() || s.town.is_empty() { 1500 } else { 60 });
                if w.is_some() {
                    seen = SystemTime::now();
                }
                town = s.town.clone();
            }
            // Ten seconds, but new settings count at once.
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(500));
                let n = live.lock().unwrap();
                if n.server != s.server || n.key != s.key || n.town != s.town {
                    break;
                }
            }
        }
    });
}

// ---- Drawing on the desktop ----
fn scale(hwnd: HWND, p: &Place) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 * p.size as f32 / 100.0 }
}
fn redraw(hwnd: HWND, tick: bool) {
    let made = with(|a| {
        let i = a.widgets.iter().position(|w| w.hwnd == hwnd)?;
        let d = a.data.lock().unwrap().clone();
        let w = &mut a.widgets[i];
        let s = or_message(&w.skin, &w.place.skin);
        if tick {
            for (n, i) in s.items.iter().enumerate().filter(|(_, i)| i.r#type == skin::Kind::Graph) {
                let p = w.past.entry(n).or_default();
                p.push_back(d.num(&i.value).unwrap_or(0.0));
                if p.len() > draw::POINTS {
                    p.pop_front();
                }
            }
        }
        let k = scale(hwnd, &w.place);
        // The same picture is not drawn twice, which keeps an idle PC idle.
        let mut now = format!("{k} {} {}", w.place.opacity, data::When::here().day);
        for i in &s.items {
            now += &d.fill(&i.text);
            now += &format!("{:.0?}{:?}", d.num(&i.value), if i.of.is_empty() { vec![] } else { d.rows(&i.of) });
            if i.r#type == skin::Kind::Graph {
                now += &format!("{:?}", w.past.values().map(|p| p.iter().sum::<f64>()).collect::<Vec<_>>());
            }
        }
        if now == w.drawn {
            return None;
        }
        w.drawn = now;
        Some((draw::render(&s, &d, &w.past, k)?, w.place.opacity))
    });
    if let Some(Some((map, opacity))) = made {
        show(hwnd, &map, opacity);
    }
}
fn show(hwnd: HWND, map: &tiny_skia::Pixmap, opacity: u32) {
    let (w, h) = (map.width() as i32, map.height() as i32);
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..std::mem::zeroed()
        };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            let out = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            for (o, i) in out.chunks_exact_mut(4).zip(map.data().chunks_exact(4)) {
                o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
            }
            let old = SelectObject(dc, bmp as _);
            let (size, zero) = (SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (opacity.clamp(20, 100) * 255 / 100) as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(hwnd, screen, null(), &size, dc, &zero, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bmp as _);
        }
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}

// ---- Windows ----
fn work_area(at: POINT) -> RECT {
    unsafe {
        let mut m: MONITORINFO = std::mem::zeroed();
        m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut m);
        m.rcWork
    }
}
fn add(mut place: Place) {
    let Some((dir, data)) = with(|a| (a.dir.clone(), a.data.clone())) else { return };
    let (skin, changed) = load(&dir, &place.skin);
    let look = or_message(&skin, &place.skin);
    unsafe {
        let inst = GetModuleHandleW(null());
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | if place.on_top { WS_EX_TOPMOST } else { 0 };
        let first = place.x == i32::MIN;
        if first {
            // Down the right side, below the ones already there.
            let a = work_area(POINT { x: 0, y: 0 });
            let k = GetDpiForSystem() as f32 / 96.0 * place.size as f32 / 100.0;
            let used: Vec<RECT> = with(|a| a.widgets.iter().map(|w| w.hwnd).collect::<Vec<_>>())
                .unwrap_or_default()
                .into_iter()
                .map(|h| {
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(h, &mut r);
                    r
                })
                .collect();
            let (w, h, gap) = ((look.width * k) as i32, (look.height * k) as i32, (16.0 * k) as i32);
            (place.x, place.y) = (a.right - w - gap, a.top + gap);
            while let Some(r) = used
                .iter()
                .find(|r| place.x < r.right && place.x + w > r.left && place.y < r.bottom && place.y + h > r.top)
            {
                place.y = r.bottom + gap;
                if place.y + h > a.bottom {
                    (place.x, place.y) = (place.x - w - gap, a.top + gap);
                }
                if place.x < a.left {
                    (place.x, place.y) = (a.left + gap, a.top + gap);
                    break;
                }
            }
        }
        // A screen that is gone must not take a widget with it.
        let a = work_area(POINT { x: place.x + 20, y: place.y + 20 });
        place.x = place.x.clamp(a.left, (a.right - 60).max(a.left));
        place.y = place.y.clamp(a.top, (a.bottom - 40).max(a.top));
        let hwnd = CreateWindowExW(
            ex,
            wide("PraxelWidget").as_ptr(),
            wide(&format!("Praxel {}", if look.name.is_empty() { &place.skin } else { &look.name })).as_ptr(),
            WS_POPUP,
            place.x,
            place.y,
            10,
            10,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, place.on_top as isize);
        let every = (look.every.clamp(0.1, 3600.0) * 1000.0) as u32;
        data.lock().unwrap().dir = dir;
        with(|a| {
            a.widgets.push(Widget {
                hwnd,
                skin,
                changed,
                past: Default::default(),
                drawn: String::new(),
                place: place.clone(),
            })
        });
        redraw(hwnd, true);
        SetWindowPos(
            hwnd,
            if place.on_top { HWND_TOPMOST } else { HWND_BOTTOM },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetTimer(hwnd, TICK, every, None);
    }
}
fn close(hwnd: HWND) {
    with(|a| a.widgets.retain(|w| w.hwnd != hwnd));
    unsafe { DestroyWindow(hwnd) };
}
fn reopen(hwnd: HWND) {
    if let Some(Some(p)) = with(|a| a.widgets.iter().find(|w| w.hwnd == hwnd).map(|w| w.place.clone())) {
        close(hwnd);
        add(p);
    }
}
/// A saved skin file shows its new look within two seconds.
fn check_files() {
    let old: Vec<HWND> = with(|a| {
        let dir = a.dir.clone();
        a.widgets
            .iter()
            .filter(|w| {
                std::fs::metadata(dir.join(format!("{}.toml", w.place.skin))).and_then(|m| m.modified()).ok()
                    != w.changed
            })
            .map(|w| w.hwnd)
            .collect()
    })
    .unwrap_or_default();
    old.into_iter().for_each(reopen);
}
/// "Show desktop" lifts the desktop above every window. Then the widgets have to follow it up.
fn follow_desktop() {
    unsafe {
        let front = GetForegroundWindow();
        let mut b = [0u16; 32];
        let n = GetClassNameW(front, b.as_mut_ptr(), 32) as usize;
        let desktop = matches!(String::from_utf16_lossy(&b[..n]).as_str(), "WorkerW" | "Progman");
        let low: Vec<HWND> =
            with(|a| a.widgets.iter().filter(|w| !w.place.on_top).map(|w| w.hwnd).collect()).unwrap_or_default();
        if BARE.get() == desktop {
            return;
        }
        // A plain click on the desktop leaves it at the very bottom, below the widgets.
        let mut below = front;
        let covered = desktop
            && std::iter::from_fn(|| {
                below = GetWindow(below, GW_HWNDNEXT);
                (!below.is_null()).then_some(below)
            })
            .any(|h| low.contains(&h));
        if desktop && !covered {
            return;
        }
        BARE.set(desktop);
        for h in low {
            SetWindowPos(
                h,
                if desktop { HWND_TOPMOST } else { HWND_BOTTOM },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}
unsafe extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    follow_desktop();
}
fn open(what: &str) {
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(what).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}
fn edit(file: &Path) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide("notepad.exe").as_ptr(),
            wide(&format!("\"{}\"", file.display())).as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}
fn click(hwnd: HWND, x: i32, y: i32) {
    let what = with(|a| {
        let w = a.widgets.iter().find(|w| w.hwnd == hwnd)?;
        let (k, s) = (scale(hwnd, &w.place), w.skin.as_ref().ok()?);
        let (x, y) = (x as f32 / k, y as f32 / k);
        let hit = s
            .items
            .iter()
            .rev()
            .find(|i| !i.click.is_empty() && x >= i.x && y >= i.y && x <= i.x + i.w && y <= i.y + i.h.max(20.0))?;
        Some((hit.click.clone(), a.set.server.clone(), a.dir.clone()))
    });
    match what.flatten() {
        Some((c, server, _)) if c == "server" => {
            if server.is_empty() {
                settings_window()
            } else {
                open(&server)
            }
        }
        Some((c, _, dir)) if c.ends_with(".txt") && !c.contains(['/', '\\', ':']) => edit(&dir.join(c)),
        Some((c, ..)) => open(&c),
        None => {}
    }
}
fn snap(r: &mut RECT) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let a = work_area(POINT { x: r.left + w / 2, y: r.top + h / 2 });
    let near = |v: i32, to: i32| (v - to).abs() < 12;
    for (x, edge) in [(a.left + 16, true), (a.right - 16, false)] {
        if near(if edge { r.left } else { r.right }, x) {
            r.left = if edge { x } else { x - w };
        }
    }
    for (y, edge) in [(a.top + 16, true), (a.bottom - 16, false)] {
        if near(if edge { r.top } else { r.bottom }, y) {
            r.top = if edge { y } else { y - h };
        }
    }
    (r.right, r.bottom) = (r.left + w, r.top + h);
}
unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    thread_local! { static DOWN: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) }; }
    let at = ((lp & 0xffff) as i16 as i32, (lp >> 16 & 0xffff) as i16 as i32);
    match msg {
        WM_TIMER => redraw(hwnd, true),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            DOWN.set(Some(at));
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            if let Some(d) = DOWN.get().filter(|d| (d.0 - at.0).abs() + (d.1 - at.1).abs() > 5) {
                DOWN.set(None);
                ReleaseCapture();
                if !with(|a| a.set.locked).unwrap_or(true) {
                    let mut p = POINT { x: d.0, y: d.1 };
                    ClientToScreen(hwnd, &mut p);
                    SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        HTCAPTION as usize,
                        ((p.y as isize) << 16) | (p.x as isize & 0xffff),
                    );
                }
            }
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            if DOWN.take().is_some() {
                click(hwnd, at.0, at.1);
            }
        }
        WM_MOVING => {
            snap(&mut *(lp as *mut RECT));
            return 1;
        }
        WM_EXITSIZEMOVE => {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            with(|a| {
                if let Some(w) = a.widgets.iter_mut().find(|w| w.hwnd == hwnd) {
                    (w.place.x, w.place.y) = (r.left, r.top)
                }
            });
            save();
        }
        WM_WINDOWPOSCHANGING if GetWindowLongPtrW(hwnd, GWLP_USERDATA) == 0 && !BARE.get() => {
            // Always behind other windows, even right after a click.
            let p = &mut *(lp as *mut WINDOWPOS);
            p.hwndInsertAfter = HWND_BOTTOM;
            p.flags &= !SWP_NOZORDER;
        }
        WM_DPICHANGED => redraw(hwnd, false),
        WM_RBUTTONUP => widget_menu(hwnd),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

// ---- Menus ----
struct Menu(HMENU);
impl Menu {
    fn new() -> Menu {
        Menu(unsafe { CreatePopupMenu() })
    }
    fn item(&self, id: usize, text: &str, on: bool) {
        unsafe { AppendMenuW(self.0, MF_STRING | if on { MF_CHECKED } else { 0 }, id, wide(text).as_ptr()) };
    }
    fn line(&self) {
        unsafe { AppendMenuW(self.0, MF_SEPARATOR, 0, null()) };
    }
    fn sub(&self, text: &str, m: Menu) {
        unsafe { AppendMenuW(self.0, MF_POPUP, m.0 as usize, wide(text).as_ptr()) };
    }
    fn ask(self) -> usize {
        let main = with(|a| a.main).unwrap_or(null_mut());
        unsafe {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(main); // or the menu stays open after a click elsewhere
            let r = TrackPopupMenu(self.0, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, main, null());
            DestroyMenu(self.0);
            r as usize
        }
    }
}
fn widget_menu(hwnd: HWND) {
    let Some(Some((p, dir, locked))) =
        with(|a| Some((a.widgets.iter().find(|w| w.hwnd == hwnd)?.place.clone(), a.dir.clone(), a.set.locked)))
    else {
        return;
    };
    let (m, size, see) = (Menu::new(), Menu::new(), Menu::new());
    for s in [75, 100, 125, 150, 200] {
        size.item(100 + s, &format!("{s}%"), p.size == s as u32);
    }
    for o in [40, 60, 80, 100] {
        see.item(400 + o, &format!("{o}%"), p.opacity == o as u32);
    }
    m.sub("Size", size);
    m.sub("Opacity", see);
    m.item(1, "Keep above other windows", p.on_top);
    m.item(2, "Lock all widgets in place", locked);
    m.line();
    m.item(3, "Edit this widget", false);
    m.item(4, "Remove", false);
    let pick = m.ask();
    let change = |f: &dyn Fn(&mut Place)| {
        with(|a| {
            if let Some(w) = a.widgets.iter_mut().find(|w| w.hwnd == hwnd) {
                f(&mut w.place)
            }
        });
    };
    match pick {
        1 => {
            change(&|p| p.on_top = !p.on_top);
            reopen(hwnd);
        }
        2 => drop(with(|a| a.set.locked = !locked)),
        3 => edit(&dir.join(format!("{}.toml", p.skin))),
        4 => close(hwnd),
        n @ 100..=399 => {
            change(&|p| p.size = n as u32 - 100);
            redraw(hwnd, false);
        }
        n @ 400..=500 => {
            change(&|p| p.opacity = n as u32 - 400);
            redraw(hwnd, false);
        }
        _ => return,
    }
    save();
}
fn tray_menu() {
    let Some((dir, home, on, locked)) = with(|a| {
        let on: Vec<_> = a.widgets.iter().map(|w| (w.place.skin.clone(), w.hwnd)).collect();
        (a.dir.clone(), a.home.clone(), on, a.set.locked)
    }) else {
        return;
    };
    let all = skins(&dir);
    let m = Menu::new();
    for (i, s) in all.iter().enumerate() {
        let name = load(&dir, s).0.map(|k| k.name).ok().filter(|n| !n.is_empty()).unwrap_or(s.clone());
        m.item(1000 + i, &name.replace('&', "&&"), on.iter().any(|o| &o.0 == s));
    }
    m.line();
    m.item(1, "Server and weather...", false);
    m.item(2, "Lock all widgets in place", locked);
    m.item(3, "Start with Windows", autostart(None));
    m.item(4, "Open the widgets folder", false);
    m.item(6, "Licences", false);
    m.line();
    m.item(5, "Quit", false);
    match m.ask() {
        1 => settings_window(),
        2 => {
            with(|a| a.set.locked = !locked);
            save();
        }
        3 => drop(autostart(Some(!autostart(None)))),
        4 => open(&dir.to_string_lossy()),
        5 => unsafe { PostQuitMessage(0) },
        6 => {
            let f = home.join("licences.txt");
            if std::fs::write(&f, include_str!("../licences.txt").replace('\n', "\r\n")).is_ok() {
                edit(&f);
            }
        }
        n if n >= 1000 => {
            let Some(s) = all.get(n - 1000) else { return };
            let open: Vec<HWND> = on.iter().filter(|o| &o.0 == s).map(|o| o.1).collect();
            if open.is_empty() {
                add(Place { skin: s.clone(), ..Default::default() });
            }
            open.into_iter().for_each(close);
            save();
        }
        _ => {}
    }
}
/// Reads the "Start with Windows" entry, or changes it first.
fn autostart(set: Option<bool>) -> bool {
    let (path, name) = (wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), wide("Praxel Widgets"));
    unsafe {
        match set {
            Some(true) => {
                let v = wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    v.as_ptr() as _,
                    v.len() as u32 * 2,
                );
            }
            Some(false) => drop(RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr())),
            None => {}
        }
        RegGetValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut())
            == 0
    }
}

// ---- Settings window ----
const FIELDS: [(&str, &str); 3] = [
    ("Server address, such as https://server.example.com", ""),
    ("Device key (PraxelOS: Settings, Security, Widget devices)", ""),
    ("Town for the weather (sent to open-meteo.com)", ""),
];
fn settings_window() {
    unsafe {
        let class = wide("PraxelSettings");
        let old = FindWindowW(class.as_ptr(), null());
        if !old.is_null() {
            SetForegroundWindow(old);
            return;
        }
        let k = GetDpiForSystem() as f32 / 96.0;
        let px = |v: i32| (v as f32 * k) as i32;
        let (inst, a) = (GetModuleHandleW(null()), work_area(POINT { x: 0, y: 0 }));
        let (w, h) = (px(460), px(330));
        let win = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide("Praxel Widgets").as_ptr(),
            WS_CAPTION | WS_SYSMENU,
            (a.left + a.right - w) / 2,
            (a.top + a.bottom - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        let font = CreateFontW(
            -px(15),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let set = with(|a| a.set.clone()).unwrap_or_default();
        let make = |class: &str, text: &str, style: u32, ex: u32, x: i32, y: i32, w: i32, h: i32, id: usize| {
            let c = CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                px(x),
                px(y),
                px(w),
                px(h),
                win,
                id as _,
                inst,
                null(),
            );
            SendMessageW(c, WM_SETFONT, font as usize, 1);
            c
        };
        let values = [set.server.clone(), String::new(), set.town.clone()];
        for (i, (label, _)) in FIELDS.iter().enumerate() {
            make("STATIC", label, 0, 0, 20, 16 + i as i32 * 66, 410, 20, 0);
            make(
                "EDIT",
                &values[i],
                WS_TABSTOP | ES_AUTOHSCROLL as u32 | if i == 1 { ES_PASSWORD as u32 } else { 0 },
                WS_EX_CLIENTEDGE,
                20,
                38 + i as i32 * 66,
                404,
                28,
                10 + i,
            );
        }
        if !set.key.is_empty() {
            SetDlgItemTextW(win, 20, wide("").as_ptr());
        }
        make(
            "STATIC",
            if set.key.is_empty() { "" } else { "Leave the key empty to keep the saved one." },
            0,
            0,
            20,
            218,
            250,
            60,
            20,
        );
        make("BUTTON", "Save", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, 314, 226, 110, 34, 1);
        ShowWindow(win, SW_SHOW);
        SetForegroundWindow(win);
        SetFocus(GetDlgItem(win, 10));
    }
}
const SAVED: u32 = WM_APP + 2;
/// At home, in a Tailscale network and through ssh there is no https, and nobody reads along on the internet.
fn near(host: &str) -> bool {
    if let Some(v6) = host.strip_prefix('[') {
        let ip = v6.split(']').next().unwrap_or("").parse::<std::net::Ipv6Addr>();
        return ip.is_ok_and(|ip| ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local());
    }
    let name = host.split(['/', ':']).next().unwrap_or("");
    match name.parse::<std::net::Ipv4Addr>() {
        Ok(ip) => ip.is_loopback() || ip.is_private() || (ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64),
        _ => {
            !name.is_empty()
                && (!name.contains('.') || [".local", ".lan", ".home.arpa"].iter().any(|e| name.ends_with(e)))
        }
    }
}
/// The address of a server, also as a browser shows it, which leaves out http://.
fn address(typed: &str) -> Result<String, String> {
    let t = typed.trim().trim_end_matches('/');
    match t.split_once("://") {
        Some(("http", host)) if !near(host) => Err("Use https, or the key can be read on the way".into()),
        None if !t.is_empty() => Ok(format!("{}://{t}", if near(t) { "http" } else { "https" })),
        _ => Ok(t.into()),
    }
}
unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let read = |id: i32| {
        let mut b = [0u16; 512];
        let n = GetDlgItemTextW(hwnd, id, b.as_mut_ptr(), 512) as usize;
        String::from_utf16_lossy(&b[..n]).trim().to_string()
    };
    match msg {
        WM_COMMAND if wp & 0xffff == 1 => {
            let (server, key, town) = (address(&read(10)), read(11), read(12));
            let old = with(|a| a.set.clone()).unwrap_or_default();
            EnableWindow(GetDlgItem(hwnd, 1), 0);
            SetDlgItemTextW(hwnd, 20, wide("Checking").as_ptr());
            let win = hwnd as isize;
            // Asking takes a moment, and the window must keep working.
            std::thread::spawn(move || {
                let r = (|| {
                    let mut s = Settings { server: server?, ..old.clone() };
                    if !key.is_empty() {
                        s.key = lock_key(&key);
                    }
                    if !s.server.is_empty() {
                        // A saved key only ever goes to the server it was made for.
                        if key.is_empty() && s.server != old.server {
                            return Err("Paste the device key of this server".into());
                        }
                        data::ask_server(&s.server, &open_key(&s.key))?;
                    }
                    if town != old.town {
                        (s.town, s.lat, s.lon) =
                            if town.is_empty() { Default::default() } else { data::find_town(&town)? };
                    }
                    Ok::<Settings, String>(s)
                })();
                unsafe { PostMessageW(win as HWND, SAVED, 0, Box::into_raw(Box::new(r)) as LPARAM) };
            });
        }
        SAVED => match *Box::from_raw(lp as *mut Result<Settings, String>) {
            Ok(s) => {
                with(|a| {
                    (a.set.server, a.set.key, a.set.town, a.set.lat, a.set.lon) =
                        (s.server, s.key, s.town, s.lat, s.lon)
                });
                save();
                DestroyWindow(hwnd);
            }
            Err(e) => {
                EnableWindow(GetDlgItem(hwnd, 1), 1);
                SetDlgItemTextW(hwnd, 20, wide(&e).as_ptr());
            }
        },
        WM_COMMAND if wp & 0xffff == 2 => drop(DestroyWindow(hwnd)), // Escape
        WM_CTLCOLORSTATIC => {
            SetBkMode(wp as HDC, TRANSPARENT as i32);
            return GetSysColorBrush(COLOR_WINDOW) as LRESULT;
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

// ---- Tray ----
/// The PraxelOS "P" on its gradient, drawn here so there is no image file to lose.
fn logo(size: u32) -> Vec<u8> {
    let s = Skin::parse("width=32\nheight=32\nradius=8\nbackground='#7A3FB0'\n[[item]]\ntext='P'\nfont='bold'\nsize=25\nx=16\ny=2.5\nalign='center'").unwrap();
    draw::render(&s, &Default::default(), &Default::default(), size as f32 / 32.0)
        .and_then(|m| m.encode_png().ok())
        .unwrap_or_default()
}
/// What stops the program, or what it had to change.
fn say(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Praxel Widgets").as_ptr(), MB_ICONWARNING) };
}
/// Windows puts a new sign behind the small arrow, where nobody looks for it.
fn hello(hwnd: HWND) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        (n.hWnd, n.uID, n.uFlags) = (hwnd, 1, NIF_INFO);
        let text = "Click the P next to the clock for more widgets, your server and the weather. Windows may keep it behind the small arrow.";
        for (to, t) in [(&mut n.szInfoTitle[..], "Your widgets are on the desktop"), (&mut n.szInfo[..], text)] {
            for (a, c) in to.iter_mut().zip(t.encode_utf16()) {
                *a = c;
            }
        }
        Shell_NotifyIconW(NIM_MODIFY, &n);
    }
}
fn tray(hwnd: HWND, how: u32) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        (n.hWnd, n.uID, n.uFlags, n.uCallbackMessage) = (hwnd, 1, NIF_ICON | NIF_MESSAGE | NIF_TIP, TRAY);
        if how != NIM_DELETE {
            let png = logo(GetSystemMetrics(SM_CXSMICON).max(16) as u32 * 2);
            n.hIcon = CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x30000, 0, 0, 0);
            for (i, c) in "Praxel Widgets".encode_utf16().enumerate() {
                n.szTip[i] = c;
            }
        }
        Shell_NotifyIconW(how, &n);
        if !n.hIcon.is_null() {
            DestroyIcon(n.hIcon);
        }
    }
}
unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    thread_local! { static BACK: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) }; }
    match msg {
        TRAY if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) => tray_menu(),
        WM_TIMER => {
            check_files();
            follow_desktop();
        }
        WM_DISPLAYCHANGE => with(|a| a.widgets.iter().map(|w| w.hwnd).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .for_each(reopen),
        m if m == BACK.with(|b| *b) => {
            // Explorer restarted, and its tray came back empty.
            tray(hwnd, NIM_ADD);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
/// Today's look for buttons, without a manifest inside the program.
unsafe fn modern_buttons() {
    let mut dir = [0u16; 260];
    GetSystemDirectoryW(dir.as_mut_ptr(), 260);
    let file = wide("shell32.dll");
    // Flags: a folder is given, a resource is given, use it for the whole program.
    let c = ACTCTXW {
        cbSize: std::mem::size_of::<ACTCTXW>() as u32,
        dwFlags: 4 | 8 | 16,
        lpSource: file.as_ptr(),
        lpAssemblyDirectory: dir.as_ptr(),
        lpResourceName: 124 as _,
        ..std::mem::zeroed()
    };
    let h = CreateActCtxW(&c);
    let mut cookie = 0;
    if h != INVALID_HANDLE_VALUE {
        ActivateActCtx(h, &mut cookie);
    }
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, home) = (folder(), home());
    // praxel-widgets --picture skin.toml out.png [size]: for skin makers, and for tests.
    if args.first().is_some_and(|a| a == "--picture") {
        let r = (|| {
            let s = Skin::parse(&std::fs::read_to_string(args.get(1)?).ok()?)
                .map_err(|e| std::fs::write(args.get(2).cloned().unwrap_or_default() + ".txt", e))
                .ok()?;
            let d = Shared::default();
            data::watch(d.clone());
            std::thread::sleep(Duration::from_millis(2300));
            let mut d = d.lock().unwrap().clone();
            d.dir = dir.clone();
            let past = s
                .items
                .iter()
                .enumerate()
                .map(|(n, i)| (n, (0..draw::POINTS).map(|_| d.num(&i.value).unwrap_or(0.0)).collect()))
                .collect();
            draw::render(&s, &d, &past, args.get(3).and_then(|x| x.parse().ok()).unwrap_or(1.0))?
                .save_png(args.get(2)?)
                .ok()
        })();
        std::process::exit(r.is_none() as i32);
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CreateMutexW(null(), 0, wide("PraxelWidgetsRunning").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        modern_buttons();
        for (at, r) in [(&dir, prepare(&dir)), (&home, std::fs::create_dir_all(&home))] {
            if let Err(e) = r {
                return say(&format!("{} cannot be used: {e}", at.display()));
            }
        }
        let file = home.join("settings.toml");
        // They used to lie next to the widgets.
        let old = dir.join("settings.toml");
        if !file.exists() && old.exists() && std::fs::copy(&old, &file).is_ok() {
            let _ = std::fs::remove_file(old);
        }
        let mut first = !file.exists();
        let read = std::fs::read_to_string(&file).ok().and_then(|t| toml::from_str::<Settings>(&t).ok());
        if read.is_none() && !first {
            if std::fs::rename(&file, home.join("settings.toml.broken")).is_err() {
                return say("The settings cannot be read at the moment. Start Praxel Widgets again in a minute.");
            }
            say("The settings could not be read, so the widgets start afresh. The old file is kept as settings.toml.broken.");
            first = true;
        }
        let set = read.unwrap_or_default();
        let inst = GetModuleHandleW(null());
        for (n, f, brush) in [
            ("PraxelWidget", widget_proc as unsafe extern "system" fn(_, _, _, _) -> _, null_mut()),
            ("PraxelMain", main_proc, null_mut()),
            ("PraxelSettings", settings_proc, GetSysColorBrush(COLOR_WINDOW)),
        ] {
            let name = wide(n);
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(f),
                hInstance: inst,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: brush,
                lpszClassName: name.as_ptr(),
                ..std::mem::zeroed()
            });
        }
        let main = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            wide("PraxelMain").as_ptr(),
            wide("Praxel Widgets").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        let (data, live) = (Shared::default(), std::sync::Arc::new(std::sync::Mutex::new(set.clone())));
        data::watch(data.clone());
        fetcher(data.clone(), live.clone());
        let list = if first {
            ["clock", "system", "network"].map(|s| Place { skin: s.into(), ..Default::default() }).to_vec()
        } else {
            set.widget.clone()
        };
        APP.with(|a| *a.borrow_mut() = Some(App { dir, home, set, data, live, widgets: vec![], main }));
        list.into_iter().for_each(add);
        save();
        tray(main, NIM_ADD);
        if first {
            hello(main);
        }
        // The program that runs now starts with Windows, even if it was moved or is a newer one.
        if std::env::var_os("PRAXEL_WIDGETS_DIR").is_none() && autostart(None) {
            autostart(Some(true));
        }
        SetTimer(main, TICK, 2000, None);
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            null_mut(),
            Some(front_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            let s = FindWindowW(wide("PraxelSettings").as_ptr(), null());
            if s.is_null() || IsDialogMessageW(s, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        tray(main, NIM_DELETE);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_key_is_locked_and_comes_back() {
        let k = super::lock_key("a-device-key");
        assert!(!k.is_empty() && !k.contains("device"));
        assert_eq!(super::open_key(&k), "a-device-key");
        assert_eq!((super::open_key("zz"), super::open_key("")), (String::new(), String::new()));
    }
    #[test]
    fn addresses_as_people_type_them() {
        let a = |t: &str| super::address(t).unwrap_or_else(|_| "no".into());
        assert_eq!(a(" server.example.com/ "), "https://server.example.com");
        assert_eq!(a("https://pi.tail1234.ts.net"), "https://pi.tail1234.ts.net");
        for t in
            ["localhost:7700", "192.168.1.20:7700", "172.16.0.5:7700", "100.101.2.3:7700", "nas:7700", "nas.local:7700"]
        {
            assert_eq!((a(t), a(&format!("http://{t}"))), (format!("http://{t}"), format!("http://{t}")));
        }
        assert_eq!(
            (a("[::1]:7700"), a("[fd7a:115c:a1e0::1]")),
            ("http://[::1]:7700".into(), "http://[fd7a:115c:a1e0::1]".into())
        );
        assert_eq!(
            (a("[2001:db8::1]:7700"), a("http://[2001:db8::1]")),
            ("https://[2001:db8::1]:7700".into(), "no".into())
        );
        assert_eq!((a("172.32.0.5"), a("100.1.2.3")), ("https://172.32.0.5".into(), "https://100.1.2.3".into()));
        assert_eq!(
            (a("http://server.example.com"), a("http://100.1.2.3:7700"), a("")),
            ("no".into(), "no".into(), "".into())
        );
    }
    #[test]
    fn an_endless_text_does_not_hold_it_up() {
        let s = |t: &str| {
            super::Skin::parse(&format!("width=280\nheight=60\nbackground='#000000'\n[[item]]\ntext='{t}'\nw=244"))
                .unwrap()
        };
        let draw = |t: &str| super::draw::render(&s(t), &Default::default(), &Default::default(), 1.0).unwrap();
        let begun = std::time::Instant::now();
        let long = draw(&"wide ".repeat(100_000));
        assert!(begun.elapsed().as_secs() < 5, "{:?}", begun.elapsed());
        // It ends in dots at the width it was given, like any other text that is too long.
        assert_eq!(long.data(), draw(&"wide ".repeat(60)).data());
        let last = (0..280).rev().find(|x| (0..60).any(|y| long.pixel(*x, y).unwrap().red() > 60)).unwrap();
        assert!((200..=245).contains(&last), "{last}");
    }
    #[test]
    fn every_built_in_skin_draws() {
        let dir = std::env::temp_dir();
        for (n, t) in super::skin::BUILT_IN {
            let s = super::Skin::parse(t).unwrap();
            let d = super::data::Data { dir: dir.clone(), ..Default::default() };
            let m = super::draw::render(&s, &d, &Default::default(), 1.0).unwrap();
            assert!(m.pixels().iter().filter(|p| p.alpha() > 100).count() > 200, "{n} is empty");
        }
    }
}
