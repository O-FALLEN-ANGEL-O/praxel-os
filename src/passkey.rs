//! Passkeys (WebAuthn): sign in with a fingerprint, face or security key.
use crate::{
    auth,
    people::{self, Me, OWNER},
    util::*,
    vault, Shared,
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use base64::{engine::general_purpose as e, Engine};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{path::Path as FsPath, sync::LazyLock};

pub fn b64(b: &[u8]) -> String {
    e::STANDARD.encode(b)
}
fn url(b: &[u8]) -> String {
    e::URL_SAFE_NO_PAD.encode(b)
}
fn un(s: &str) -> Res<Vec<u8>> {
    e::URL_SAFE_NO_PAD.decode(s).map_err(|_| bad("The passkey answer is damaged"))
}
#[derive(Serialize, Deserialize, Clone)]
struct Key {
    id: String,
    name: String,
    /// The public key as the browser hands it over (SPKI, DER).
    key: String,
    count: u32,
    host: String,
    created: u64,
}
const FILE: &str = "passkeys.json";
fn load(home: &FsPath) -> Vec<Key> {
    read_json(&home.join(FILE)).unwrap_or_default()
}
pub fn count(home: &FsPath) -> usize {
    load(home).len()
}
pub fn forget_all(home: &FsPath) -> std::io::Result<()> {
    match std::fs::remove_file(home.join(FILE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
/// The person who has such a key.
fn whose(app: &Shared, f: impl Fn(&Key) -> bool) -> Option<String> {
    let ids: Vec<String> = app.auth.lock().people.iter().map(|p| p.id.clone()).collect();
    ids.into_iter().find(|id| load(&people::home(&app.dir, id)).iter().any(&f))
}
/// The name in the address bar, without the port: passkeys belong to it.
fn site(h: &HeaderMap) -> Res<String> {
    let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("");
    let name = if host.starts_with('[') { host } else { host.split(':').next().unwrap_or("") };
    if name.is_empty() || name.starts_with('[') || name.parse::<std::net::Ipv4Addr>().is_ok() {
        return Err(bad(
            "Passkeys need a name such as https://server.example.com or http://localhost, not a number address",
        ));
    }
    Ok(name.to_ascii_lowercase())
}
static SEAL: LazyLock<String> = LazyLock::new(|| random_hex(32));
fn seal(body: &[u8]) -> Hmac<Sha256> {
    let mut m = Hmac::<Sha256>::new_from_slice(SEAL.as_bytes()).expect("any key length works");
    m.update(body);
    m
}
/// Good for five minutes. It is sealed, not stored, so a stranger who asks for thousands cannot push out yours.
fn challenge() -> String {
    let mut c = vault::unhex(&random_hex(16)).unwrap_or_default();
    c.extend((now() + 300).to_be_bytes());
    let sum = seal(&c).finalize().into_bytes();
    c.extend(sum);
    url(&c)
}
/// When it ends, if it is one of ours.
fn ours(c: &str) -> Option<u64> {
    let raw = un(c).ok()?;
    let (body, sum) = raw.split_at_checked(24)?;
    seal(body).verify_slice(sum).ok()?;
    let until = u64::from_be_bytes(body[16..].try_into().ok()?);
    (until > now()).then_some(until)
}
/// Each works once. Called last, so only a real passkey can fill this list.
fn spend(app: &Shared, c: &str) -> Res<()> {
    let mut used = app.challenges.lock();
    used.retain(|x| x.1 > now());
    match ours(c).filter(|_| used.iter().all(|x| x.0 != c)) {
        Some(until) => used.push((c.into(), until)),
        None => return Err(expired()),
    }
    Ok(())
}
fn expired() -> ApiError {
    bad("That passkey request has expired. Try again")
}
/// The checks both ceremonies share. Returns the signature counter and the challenge.
fn check(h: &HeaderMap, kind: &str, client: &[u8], data: &[u8]) -> Res<(u32, String)> {
    let c: Value = serde_json::from_slice(client).map_err(|_| bad("The passkey answer is damaged"))?;
    let asked = c["challenge"].as_str().unwrap_or("");
    if c["type"] != kind || ours(asked).is_none() {
        return Err(expired());
    }
    let host = h.get("host").and_then(|v| v.to_str().ok()).unwrap_or("-");
    let from = c["origin"].as_str().and_then(|o| o.split_once("://")).map(|x| x.1).unwrap_or("");
    if !from.eq_ignore_ascii_case(host) {
        return Err(bad("That passkey answer came from another address"));
    }
    Ok((flags(&site(h)?, data)?, asked.into()))
}
fn flags(site: &str, data: &[u8]) -> Res<u32> {
    if data.len() < 37 || data[..32] != Sha256::digest(site.as_bytes())[..] {
        return Err(bad("That passkey belongs to another site"));
    }
    // Bit 0: someone was there. Bit 2: the device checked who.
    if data[32] & 0b101 != 0b101 {
        return Err(bad("Your device did not confirm that it is you"));
    }
    Ok(u32::from_be_bytes([data[33], data[34], data[35], data[36]]))
}
fn verify(spki: &[u8], message: &[u8], sig: &[u8]) -> bool {
    use p256::pkcs8::DecodePublicKey;
    use signature::Verifier;
    if let Ok(k) = p256::ecdsa::VerifyingKey::from_public_key_der(spki) {
        return p256::ecdsa::Signature::from_der(sig).is_ok_and(|s| k.verify(message, &s).is_ok());
    }
    // Windows Hello on some PCs only makes RSA keys.
    if let Ok(k) = rsa::RsaPublicKey::from_public_key_der(spki) {
        let k = rsa::pkcs1v15::VerifyingKey::<Sha256>::new(k);
        return rsa::pkcs1v15::Signature::try_from(sig).is_ok_and(|s| k.verify(message, &s).is_ok());
    }
    false
}
pub async fn list(who: Me) -> Json<Value> {
    Json(
        load(&who.file(""))
            .iter()
            .map(|k| json!({ "id": k.id, "name": k.name, "host": k.host, "created": k.created }))
            .collect(),
    )
}
#[derive(Deserialize)]
pub struct Confirm {
    current: String,
}
pub async fn begin_add(State(app): State<Shared>, who: Me, h: HeaderMap, Json(b): Json<Confirm>) -> Res<Json<Value>> {
    let site = site(&h)?;
    auth::confirm(&app, &who, b.current).await?;
    let ids: Vec<String> = load(&who.file("")).into_iter().map(|k| k.id).collect();
    // A device keeps one passkey for each site and user. Two servers that are both opened as localhost
    // would take each other's place, so every server is a user of its own, and so is everyone on it.
    let mut user = vault::server_id(&app.dir)?;
    if who.id != OWNER {
        user.push_str(&who.id);
    }
    Ok(Json(json!({ "challenge": challenge(), "site": site, "have": ids, "user": user, "server": host_name(),
                    "name": who.name })))
}
#[derive(Deserialize)]
pub struct Add {
    id: String,
    name: String,
    client: String,
    data: String,
    key: String,
}
pub async fn add(State(app): State<Shared>, who: Me, h: HeaderMap, Json(b): Json<Add>) -> Res<Json<Value>> {
    let (count, asked) = check(&h, "webauthn.create", &un(&b.client)?, &un(&b.data)?)?;
    let spki = un(&b.key)?;
    use p256::pkcs8::DecodePublicKey;
    if p256::ecdsa::VerifyingKey::from_public_key_der(&spki).is_err()
        && rsa::RsaPublicKey::from_public_key_der(&spki).is_err()
    {
        return Err(bad("This device uses a kind of key PraxelOS does not know"));
    }
    un(&b.id)?;
    spend(&app, &asked)?;
    let name = b.name.trim().chars().take(40).collect();
    let key = Key { id: b.id, name, key: b.key, count, host: site(&h)?, created: now() };
    if whose(&app, |k| k.id == key.id).is_some() {
        return Err(conflict("That passkey is already here"));
    }
    change(&who.file(FILE), |all: &mut Vec<Key>| {
        if all.len() >= 20 {
            return Err(conflict("There are 20 passkeys already. Remove one you no longer use"));
        }
        all.push(key);
        Ok(())
    })?;
    app.audit("passkey-add", &b.name);
    Ok(Json(json!({ "ok": true })))
}
pub async fn remove(State(app): State<Shared>, who: Me, Path(id): Path<String>) -> Res<Json<Value>> {
    change(&who.file(FILE), |all: &mut Vec<Key>| {
        all.retain(|k| k.id != id);
        Ok(())
    })?;
    app.audit("passkey-remove", "Passkey removed");
    Ok(Json(json!({ "ok": true })))
}
pub fn available(app: &Shared, h: &HeaderMap) -> bool {
    site(h).is_ok_and(|s| whose(app, |k| k.host == s).is_some())
}
pub async fn begin(State(app): State<Shared>, h: HeaderMap) -> Res<Json<Value>> {
    let site = site(&h)?;
    // The device lists its own passkeys, so nobody can read key ids here without signing in.
    if whose(&app, |k| k.host == site).is_none() {
        return Err(not_found("No passkey is set up for this address"));
    }
    Ok(Json(json!({ "challenge": challenge(), "site": site })))
}
#[derive(Deserialize)]
pub struct Proof {
    id: String,
    client: String,
    data: String,
    signature: String,
}
/// A passkey is something you have plus your face, finger or PIN, so no code is asked.
pub async fn login(State(app): State<Shared>, h: HeaderMap, Json(b): Json<Proof>) -> Res<Response> {
    let r: Res<String> = (|| {
        let (client, data) = (un(&b.client)?, un(&b.data)?);
        let (count, asked) = check(&h, "webauthn.get", &client, &data)?;
        let (message, signature, site) =
            ([&data[..], &Sha256::digest(&client)[..]].concat(), un(&b.signature)?, site(&h)?);
        let gone = || not_found("This server no longer knows that passkey");
        let who = whose(&app, |k| k.id == b.id && k.host == site).ok_or_else(gone)?;
        change(&people::home(&app.dir, &who).join(FILE), |all: &mut Vec<Key>| {
            let k = all.iter_mut().find(|k| k.id == b.id && k.host == site).ok_or_else(gone)?;
            if !verify(&un(&k.key)?, &message, &signature) || (count > 0 && count <= k.count) {
                return Err(bad("That passkey was not accepted"));
            }
            spend(&app, &asked)?;
            k.count = count;
            Ok(())
        })?;
        Ok(who)
    })();
    match r {
        Ok(who) => auth::enter(&app, &h, &who),
        Err(e) => {
            auth::wrong_passkey(&app, &h);
            // 404 lets the browser forget a passkey that was removed here.
            let code =
                if e.0 == axum::http::StatusCode::NOT_FOUND { e.0 } else { axum::http::StatusCode::UNAUTHORIZED };
            Err(ApiError(code, e.1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::pkcs8::EncodePublicKey;
    use signature::Signer;
    #[test]
    fn signatures() {
        let k = p256::ecdsa::SigningKey::from_slice(&[7u8; 32]).unwrap();
        let spki = k.verifying_key().to_public_key_der().unwrap();
        let s: p256::ecdsa::Signature = k.sign(b"hello");
        assert!(verify(spki.as_bytes(), b"hello", s.to_der().as_bytes()));
        assert!(!verify(spki.as_bytes(), b"hallo", s.to_der().as_bytes()));
        assert!(!verify(b"junk", b"hello", s.to_der().as_bytes()));
    }
    #[test]
    fn only_our_own_challenges_count() {
        let c = challenge();
        assert!(ours(&c).is_some_and(|t| t > now()));
        let mut raw = un(&c).unwrap();
        raw[20] ^= 1;
        assert!(ours(&url(&raw)).is_none(), "a changed end time");
        assert!(ours("").is_none() && ours(&url(&[0; 56])).is_none());
    }
    #[test]
    fn needs_the_right_site_and_a_verified_person() {
        let mut d = Sha256::digest(b"a.example").to_vec();
        d.extend([5, 0, 0, 0, 9]);
        assert_eq!(flags("a.example", &d).unwrap(), 9);
        assert!(flags("b.example", &d).is_err());
        d[32] = 1;
        assert!(flags("a.example", &d).is_err());
    }
}
