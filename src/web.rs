//! Calls to other services through curl. Settings go in on standard input,
//! so tokens never appear in the process list.
use crate::util::*;
use serde_json::Value;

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
            "-sS",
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

#[cfg(test)]
mod tests {
    #[test]
    fn values_cannot_add_options() {
        let c = super::config(&[("data", "a\"\nurl = \"http://evil\\")]);
        assert_eq!(c.lines().count(), 1);
        assert_eq!(c, "data = \"a\\\"\\nurl = \\\"http://evil\\\\\"\n");
        assert!(super::bearer("a\nX-Other: 1").is_err());
    }
}
