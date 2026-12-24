//! Passwords and keys for other services, encrypted with AES-256-GCM.
//! The key is a private file on this server, or PRAXEL_KEY (64 hex digits) if you keep it elsewhere.
use crate::util::*;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

type Map = BTreeMap<String, String>;
static WRITE: Mutex<()> = Mutex::new(());

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}
/// The file with the key. It is made when PraxelOS starts for the first time, so that a copy
/// can be kept from the first day. None: it comes from PRAXEL_KEY.
pub fn key_file(dir: &Path) -> Res<Option<PathBuf>> {
    if std::env::var_os("PRAXEL_KEY").is_some() {
        return Ok(None);
    }
    let f = dir.join("secret.key");
    if !f.exists() {
        write_atomic(&f, random_hex(32).as_bytes())?;
    }
    Ok(Some(f))
}
fn key_text(dir: &Path) -> Res<String> {
    Ok(match key_file(dir)? {
        Some(f) => std::fs::read_to_string(f)?,
        None => std::env::var("PRAXEL_KEY").unwrap_or_default(),
    })
}
/// Tells this server from every other one, and stays when PraxelOS moves to a new machine. It gives nothing of the key away.
pub fn server_id(dir: &Path) -> Res<String> {
    Ok(hex(&Sha256::digest(format!("PraxelOS server {}", key_text(dir)?.trim())))[..32].to_string())
}
fn cipher(dir: &Path) -> Res<Aes256Gcm> {
    let key = unhex(key_text(dir)?.trim()).filter(|k| k.len() == 32);
    let key = key.ok_or_else(|| failed("The encryption key is damaged: it must be 64 hex digits"))?;
    Aes256Gcm::new_from_slice(&key).map_err(|e| failed(e.to_string()))
}
fn load(dir: &Path) -> Map {
    read_json(&dir.join("vault.json")).unwrap_or_default()
}
/// The name is bound to the value, so entries cannot be swapped inside the file.
pub fn put(dir: &Path, name: &str, value: &str) -> Res<()> {
    let _one = WRITE.lock();
    let mut all = load(dir);
    if value.is_empty() {
        all.remove(name);
    } else {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce).map_err(|e| failed(e.to_string()))?;
        let data = Payload { msg: value.as_bytes(), aad: name.as_bytes() };
        let sealed = cipher(dir)?.encrypt(Nonce::from_slice(&nonce), data).map_err(|e| failed(e.to_string()))?;
        all.insert(name.into(), hex(&nonce) + &hex(&sealed));
    }
    write_json(&dir.join("vault.json"), &all)
}
pub fn get(dir: &Path, name: &str) -> Option<String> {
    let raw = unhex(load(dir).get(name)?)?;
    let (nonce, sealed) = raw.split_at_checked(12)?;
    let data = Payload { msg: sealed, aad: name.as_bytes() };
    String::from_utf8(cipher(dir).ok()?.decrypt(Nonce::from_slice(nonce), data).ok()?).ok()
}
pub fn has(dir: &Path, name: &str) -> bool {
    load(dir).contains_key(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seals_and_refuses_changes() {
        let d = std::env::temp_dir().join(format!("praxel-vault-{}", random_hex(4)));
        std::fs::create_dir_all(&d).unwrap();
        let key = std::fs::read(key_file(&d).unwrap().unwrap()).unwrap();
        put(&d, "a", "secret words").unwrap();
        assert_eq!(std::fs::read(d.join("secret.key")).unwrap(), key, "the key that was copied stays the one in use");
        assert_eq!(get(&d, "a").as_deref(), Some("secret words"));
        let id = server_id(&d).unwrap();
        assert!(id == server_id(&d).unwrap() && !String::from_utf8_lossy(&key).contains(&id));
        assert!(!std::fs::read_to_string(d.join("vault.json")).unwrap().contains("secret words"));
        let mut m = load(&d);
        let v = m.remove("a").unwrap();
        m.insert("b".into(), v);
        write_json(&d.join("vault.json"), &m).unwrap();
        assert_eq!(get(&d, "b"), None, "a moved entry must not open");
        put(&d, "b", "").unwrap();
        assert!(!has(&d, "b"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
