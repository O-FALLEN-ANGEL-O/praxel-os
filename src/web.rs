//! Calls to other services through curl. Settings go in on standard input,
//! so tokens never appear in the process list.
use crate::util::*;
use serde_json::Value;
use std::net::IpAddr;

fn quote(v: &str) -> String {
    let mut s = String::from("\"");
    for c in v.chars() {
        match c {
            '\\' => s.push_str("\\\\"),
            '"' => s.push_str("\\\""),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c => s.push(c),
        }
    }
    s + "\""
}
pub fn config(options: &[(&str, &str)]) -> String {
    options.iter().map(|(k, v)| format!("{k} = {}\n", quote(v))).collect()
}
/// A bearer header, refusing values that would add another header.
pub fn bearer(token: &str) -> Res<String> {
    if token.chars().any(|c| c.is_control()) {
        return Err(bad("That key contains a line break"));
    }
    Ok(format!("Authorization: Bearer {token}"))
}
/// Returns the status code and the body.
pub async fn call(options: &[(&str, &str)], secs: u64) -> Res<(u16, String)> {
    let max = secs.to_string();
    let c = argv(
        "curl",
        &[
            "-sSg", // g: brackets in an address are part of it, not a list of addresses
            "-m",
            &max,
            "--max-filesize",
            "8000000",
            "--proto",
            "=http,https,smtp,smtps",
            "-w",
            "\n%{http_code}",
            "-K",
            "-",
        ],
    );
    let o = run_in(&c, Some(&config(options)), secs + 3).await?;
    let (body, code) = o.out.rsplit_once('\n').unwrap_or(("", &o.out));
    let code = code.trim().parse().unwrap_or(0);
    if !o.ok {
        let why = o.err.trim().trim_start_matches("curl: ");
        return Err(failed(if why.is_empty() { "The other service did not answer" } else { why }));
    }
    Ok((code, body.into()))
}
/// A JSON call that turns the service's own error text into ours.
pub async fn json(options: &[(&str, &str)], secs: u64) -> Res<Value> {
    let (code, body) = call(options, secs).await?;
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if (200..300).contains(&code) {
        return Ok(v);
    }
    Err(failed(format!("{} (error {code})", reason(&v))))
}
pub fn reason(v: &Value) -> String {
    [&v["error"]["message"], &v["errors"][0]["message"], &v["description"], &v["reason"], &v["error"], &v["message"]]
        .iter()
        .find_map(|x| x.as_str())
        .unwrap_or("The other service refused")
        .chars()
        .take(300)
        .collect()
}
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
pub fn check(url: &str) -> Res<()> {
    let ok = (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= 1000
        && !url.chars().any(|c| c.is_control() || c.is_whitespace());
    if ok {
        Ok(())
    } else {
        Err(bad("Use a web address that starts with https://"))
    }
}

// ---- For guests ----
/// The name and the port of an ordinary website. Whatever another program could read in another way is refused: numbers
/// instead of a name, a user in front of it, brackets and odd signs.
fn place(url: &str) -> Option<(String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let usual = if scheme == "https" { 443 } else { 80 };
    let at = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match at.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (at, usual),
    };
    let host = host.to_ascii_lowercase();
    let part = |l: &str| (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let (_, end) = host.rsplit_once('.')?;
    let name = end.starts_with(|c: char| c.is_ascii_lowercase()) && end != "localhost" && host.split('.').all(part);
    (name && matches!(port, 80 | 443)).then_some((host, port))
}
/// Out on the internet, and neither this server nor its network nor the inside of a cloud.
fn outside(ip: IpAddr) -> bool {
    let out = match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            let kept = [(a == 100 && b & 0xc0 == 64), (a == 198 && b & 0xfe == 18), (a == 192 && b == 0 && c == 0)];
            let own = v.is_private() || v.is_loopback() || v.is_link_local() || v.is_documentation();
            !own && a != 0 && a < 224 && !kept.contains(&true) && (a, b, c) != (192, 88, 99)
        }
        // Only the part that is given out, without the tunnels that carry an older address inside.
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            a & 0xe000 == 0x2000 && a != 0x2002 && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        }
    };
    // An address can only be taken on the machine it belongs to. From inside, no firewall stands in front of it.
    out && std::net::UdpSocket::bind((ip, 0)).is_err()
}
/// Gets a page for a guest. Whoever has no way into the server's own network must not find one here. Each address is
/// looked up and checked first, also the ones a page sends us on to, and curl then goes to that machine and no other.
pub async fn public(url: &str, agent: &str) -> Res<(u16, String)> {
    let no = || bad("There is no public website at that address");
    let mut url = url.to_string();
    for _ in 0..5 {
        check(&url)?;
        let (host, port) = place(&url).ok_or_else(no)?;
        let look = tokio::net::lookup_host((host.as_str(), port));
        let found = tokio::time::timeout(std::time::Duration::from_secs(5), look).await;
        let mut all: Vec<IpAddr> = found.ok().and_then(|r| r.ok()).ok_or_else(no)?.map(|a| a.ip()).collect();
        if all.is_empty() || !all.iter().all(|ip| outside(*ip)) {
            return Err(no());
        }
        all.sort_by_key(|ip| ip.is_ipv6()); // many servers have no way out for the newer kind
        let to = if all[0].is_ipv6() { format!("::[{}]:{port}", all[0]) } else { format!("::{}:{port}", all[0]) };
        let o = [
            ("url", url.as_str()),
            ("connect-to", &to),
            ("noproxy", "*"),
            ("proto", "=http,https"),
            ("user-agent", agent),
            ("write-out", "\n%{redirect_url}\n%{http_code}"),
        ];
        let (code, text) = call(&o, 12).await?;
        let (body, next) = text.rsplit_once('\n').unwrap_or((&text, ""));
        if !(300..400).contains(&code) || next.is_empty() {
            return Ok((code, body.into()));
        }
        url = next.into();
    }
    Err(failed("That address leads in circles"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn guests_only_get_out() {
        let at = |u: &str| super::place(u).map(|(h, p)| format!("{h}:{p}"));
        assert_eq!(at("https://News.example.org/feed?a=b#c").as_deref(), Some("news.example.org:443"));
        assert_eq!(at("http://example.org").as_deref(), Some("example.org:80"));
        assert_eq!(at("http://example.org:443?x").as_deref(), Some("example.org:443"));
        for u in [
            "http://localhost/",
            "http://localhost:7700/",
            "http://a.localhost/",
            "http://localhost./",
            "http://127.0.0.1/",
            "http://127.1/",
            "http://2130706433/",
            "http://0x7f000001/",
            "http://0x7f.1/",
            "http://0177.0.0.1/",
            "http://[::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://example.org@127.0.0.1/",
            "http://127.0.0.1#.example.org/",
            "http://example.org\\@127.0.0.1/",
            "http://example.org:22/",
            "http://example.org:7700/",
            "http://example.org:80:80/",
            "http://example..org/",
            "http://.org/",
            "http://exam_ple.org/",
            "http://{127.0.0.1,example.org}/",
            "http://①②⑦.org/",
            "http:///etc/passwd",
            "file.example.org",
        ] {
            assert_eq!(at(u), None, "{u}");
        }
        let out = |ip: &str| super::outside(ip.parse().unwrap());
        for ip in
            ["1.1.1.1", "8.8.8.8", "100.63.255.255", "172.32.0.1", "198.20.0.1", "223.255.255.1", "2606:4700::1111"]
        {
            assert!(out(ip), "{ip}");
        }
        for ip in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "100.64.0.1",
            "100.127.255.255",
            "127.0.0.1",
            "127.9.9.9",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.192",
            "192.168.1.1",
            "198.18.0.1",
            "198.19.255.255",
            "203.0.113.5",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001::1",
            "2001:db8::1",
            "fc00::1",
            "fd00:c1::a9fe:a9fe",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!out(ip), "{ip}");
        }
    }
    #[test]
    fn values_cannot_add_options() {
        let c = super::config(&[("data", "a\"\nurl = \"http://evil\\")]);
        assert_eq!(c.lines().count(), 1);
        assert_eq!(c, "data = \"a\\\"\\nurl = \\\"http://evil\\\\\"\n");
        assert!(super::bearer("a\nX-Other: 1").is_err());
    }
}
