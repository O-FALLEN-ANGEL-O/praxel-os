//! One small GET through Windows' own web service, so certificates and proxies follow the PC's settings.
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::*;

pub struct Answer {
    pub status: u32,
    pub body: Vec<u8>,
}
struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// Splits an address into https or not, the name, the port and the rest.
fn split(url: &str) -> Option<(bool, String, u16, String)> {
    let (kind, rest) = url.split_once("://")?;
    let safe = match kind {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let cut = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    let (name, port) = match host.rsplit_once(':') {
        Some((n, p)) if !p.contains(']') => (n, p.parse().ok()?),
        _ => (host, if safe { 443 } else { 80 }),
    };
    let ok = !name.is_empty() && !url.chars().any(|c| c.is_whitespace() || c.is_control()) && !name.contains('@');
    ok.then(|| (safe, name.to_string(), port, if path.is_empty() { "/".into() } else { path.to_string() }))
}
/// Never follows a redirect: the key must not travel to another address.
pub fn get(url: &str, key: &str) -> Option<Answer> {
    within(Duration::from_secs(30), url, key)
}
fn within(limit: Duration, url: &str, key: &str) -> Option<Answer> {
    let begun = Instant::now();
    let (safe, host, port, path) = split(url)?;
    if key.chars().any(|c| c.is_control()) {
        return None;
    }
    unsafe {
        let s = Handle(WinHttpOpen(
            wide("Praxel Widgets").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ));
        WinHttpSetTimeouts(s.0, 8000, 8000, 10000, 15000);
        let c = Handle(WinHttpConnect(s.0, wide(&host).as_ptr(), port, 0));
        let r = Handle(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(&path).as_ptr(),
            null(),
            null(),
            null(),
            if safe { WINHTTP_FLAG_SECURE } else { 0 },
        ));
        if r.0.is_null() {
            return None;
        }
        let off = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        if WinHttpSetOption(r.0, WINHTTP_OPTION_DISABLE_FEATURE, &off as *const u32 as _, 4) == 0 {
            return None;
        }
        let head = if key.is_empty() { vec![] } else { wide(&format!("Authorization: Bearer {key}")) };
        let (p, n) = if head.is_empty() { (null(), 0) } else { (head.as_ptr(), head.len() as u32 - 1) };
        if WinHttpSendRequest(r.0, p, n, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 {
            return None;
        }
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status as *mut u32 as _,
            &mut size,
            null_mut(),
        );
        let (mut body, mut part) = (vec![], [0u8; 8192]);
        loop {
            // Only what is here already, so that an answer that comes drop by drop ends as well.
            let (mut here, mut got) = (0u32, 0u32);
            if WinHttpQueryDataAvailable(r.0, &mut here) == 0 || body.len() > 4_000_000 || begun.elapsed() > limit {
                return None;
            }
            if here == 0 {
                return Some(Answer { status, body });
            }
            if WinHttpReadData(r.0, part.as_mut_ptr() as _, here.min(part.len() as u32), &mut got) == 0 {
                return None;
            }
            body.extend_from_slice(&part[..got as usize]);
        }
    }
}
/// Makes a value safe inside an address.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn addresses() {
        assert_eq!(split("https://a.b/c?d"), Some((true, "a.b".into(), 443, "/c?d".into())));
        assert_eq!(split("http://localhost:7700"), Some((false, "localhost".into(), 7700, "/".into())));
        assert!(
            split("file:///c:/x").is_none()
                && split("https://a b/").is_none()
                && split("https://u@h/").is_none()
                && split("https:///x").is_none()
        );
        assert_eq!(encode("São Paulo&x"), "S%C3%A3o%20Paulo%26x");
    }
    #[test]
    fn an_answer_without_an_end_is_given_up() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0u8; 4096]);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\n\r\n");
            while s.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let begun = Instant::now();
        assert!(within(Duration::from_secs(1), &format!("http://127.0.0.1:{at}/"), "").is_none());
        assert!(begun.elapsed() < Duration::from_secs(4), "{:?}", begun.elapsed());
    }
    #[test]
    fn sends_the_key_and_stays_put() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap();
            s.write_all(
                b"HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi",
            )
            .unwrap();
            String::from_utf8_lossy(&b[..n]).to_string()
        });
        let a = get(&format!("http://127.0.0.1:{at}/x"), "abc").unwrap();
        assert_eq!((a.status, a.body.as_slice()), (302, b"hi".as_slice()));
        assert!(t.join().unwrap().contains("Authorization: Bearer abc"));
    }
}
