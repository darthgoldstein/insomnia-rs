//! Secrets kept out of `data.json`: auth passwords, tokens and API key values, OAuth client secrets and passwords,
//! proxy addresses that carry a password, client-certificate passphrases and private environments. When the data
//! is saved they are taken out of the file and written to the operating system's secret store (the macOS
//! Keychain, Windows Credential Manager, or the Secret Service on Linux) as one entry; when it is loaded they are
//! put back. Where there is no secret store, they stay in the file and the app says so.

use super::*;
use std::collections::BTreeMap;

/// The service name the entries are stored under.
const SERVICE: &str = "rustomnia";
/// The service name of builds before the rename; entries there are still read until the next save writes them anew.
const OLD_SERVICE: &str = "insomnia-rs";
/// The entry that holds how many parts the secrets were split into; the parts are `secrets-0`, `secrets-1`, ….
const COUNT: &str = "secrets";
/// Windows limits one entry to 2,560 bytes, so the secrets are split into parts below that.
const PART: usize = 1800;

/// Where secrets are kept.
pub trait SecretStore: Send + Sync {
    /// The value of `account`, `Ok(None)` when there is none.
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    /// Remove `account`; a missing one is not an error.
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// The operating system's secret store.
#[derive(Debug, Default)]
pub struct System;

/// The service name this copy's entries are stored under. A portable copy has one of its own, so it and an installed
/// copy (or a second portable one) never overwrite each other's secrets.
fn service_for(portable: Option<&std::path::Path>) -> String {
    let Some(dir) = portable else {
        return SERVICE.into();
    };
    let file = dir.join("portable-id");
    let saved = std::fs::read_to_string(&file).unwrap_or_default();
    let mut id = saved.trim().to_string();
    if id.is_empty() {
        id = uuid::Uuid::new_v4().simple().to_string();
        // A folder that cannot be written to cannot keep the data file either, so a failure here loses nothing more.
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&file, &id);
    }
    format!("{SERVICE}-portable-{id}")
}

impl System {
    fn service() -> &'static str {
        static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        NAME.get_or_init(|| service_for(super::portable_dir().as_deref()))
    }

    fn entry(account: &str) -> Result<keyring::Entry, String> {
        Self::entry_in(Self::service(), account)
    }

    fn entry_in(service: &str, account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(service, account).map_err(|e| e.to_string())
    }

    fn read(service: &str, account: &str) -> Result<Option<String>, String> {
        match Self::entry_in(service, account)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl SecretStore for System {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match Self::read(Self::service(), account)? {
            Some(v) => Ok(Some(v)),
            // Only an installed copy takes over what a build from before the rename stored.
            None if Self::service() == SERVICE => Self::read(OLD_SERVICE, account),
            None => Ok(None),
        }
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        Self::entry(account)?.set_password(value).map_err(|e| e.to_string())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// A store in memory, for tests and for builds that must not touch the real one.
#[derive(Debug, Default)]
pub struct Memory {
    pub entries: std::sync::Mutex<BTreeMap<String, String>>,
    /// Fail every call, as a machine with no secret store does.
    pub broken: bool,
}

impl SecretStore for Memory {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        if self.broken {
            return Err("no secret store".into());
        }
        Ok(self.entries.lock().map_err(|e| e.to_string())?.get(account).cloned())
    }

    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        if self.broken {
            return Err("no secret store".into());
        }
        self.entries
            .lock()
            .map_err(|e| e.to_string())?
            .insert(account.into(), value.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        if self.broken {
            return Err("no secret store".into());
        }
        self.entries.lock().map_err(|e| e.to_string())?.remove(account);
        Ok(())
    }
}

#[cfg(test)]
thread_local! {
    /// Each test thread has a store of its own, as it has a data folder of its own.
    static TEST_STORE: &'static Memory = Box::leak(Box::default());
}

/// The store the app uses: the system's, or under test this thread's memory store.
pub fn store() -> &'static dyn SecretStore {
    #[cfg(test)]
    {
        TEST_STORE.with(|s| *s as &'static dyn SecretStore)
    }
    #[cfg(not(test))]
    {
        static SYSTEM: System = System;
        &SYSTEM
    }
}

/// The store and the secrets last written to it, so a save that changes no secret does not write them again.
static LAST: std::sync::Mutex<Option<(usize, String)>> = std::sync::Mutex::new(None);

/// [`save_map`], skipped when `store` already holds exactly these secrets from this run's last write.
pub fn save_map_if_changed(store: &dyn SecretStore, map: &BTreeMap<String, String>) -> Result<(), String> {
    let text = serde_json::to_string(map).map_err(|e| e.to_string())?;
    let key = (std::ptr::from_ref(store).cast::<()>() as usize, text);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if last.as_ref() == Some(&key) {
        return Ok(());
    }
    save_map(store, map)?;
    *last = Some(key);
    Ok(())
}

/// Write the secrets as one JSON object split into parts, and remove parts left from a longer earlier write.
pub fn save_map(store: &dyn SecretStore, map: &BTreeMap<String, String>) -> Result<(), String> {
    let text = serde_json::to_string(map).map_err(|e| e.to_string())?;
    let chars: Vec<char> = text.chars().collect();
    let parts: Vec<String> = chars.chunks(PART).map(|c| c.iter().collect()).collect();
    let old = store.get(COUNT)?.and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    for (i, part) in parts.iter().enumerate() {
        store.set(&format!("{COUNT}-{i}"), part)?;
    }
    store.set(COUNT, &parts.len().to_string())?;
    for i in parts.len()..old {
        store.delete(&format!("{COUNT}-{i}"))?;
    }
    Ok(())
}

/// Read the secrets back. No entry yet means no secrets.
pub fn load_map(store: &dyn SecretStore) -> Result<BTreeMap<String, String>, String> {
    let Some(n) = store.get(COUNT)? else {
        return Ok(BTreeMap::new());
    };
    let n: usize = n.parse().map_err(|_| "the secret store's entry count is unreadable")?;
    let mut text = String::new();
    for i in 0..n {
        text += &store
            .get(&format!("{COUNT}-{i}"))?
            .ok_or_else(|| format!("part {i} of the secrets is missing from the secret store"))?;
    }
    serde_json::from_str(&text).map_err(|e| format!("the secrets in the secret store are unreadable: {e}"))
}

/// Whether a proxy address holds a password (`user:pass@host`).
fn proxy_has_password(p: &str) -> bool {
    p.split_once("://")
        .map_or(p, |(_, rest)| rest)
        .split('/')
        .next()
        .is_some_and(|authority| authority.contains('@'))
}

/// The secret fields of an auth block, by name.
fn auth_fields(a: &mut Auth) -> Vec<(&'static str, &mut String)> {
    match a.kind {
        // OAuth 2: the client id is in `b`; the client secret and the password are secret.
        AuthKind::OAuth2 => vec![("c", &mut a.c), ("f", &mut a.f)],
        _ => vec![("b", &mut a.b)],
    }
}

/// Call `f` with a stable key and the field for every secret in `data`.
fn visit(data: &mut Data, f: &mut dyn FnMut(String, &mut String)) {
    // An empty proxy is visited too, so a password taken out of it can be put back.
    if data.settings.proxy.is_empty() || proxy_has_password(&data.settings.proxy) {
        f("settings|proxy".into(), &mut data.settings.proxy);
    }
    for w in &mut data.workspaces {
        let ws = w.id.clone();
        for it in &mut w.items {
            if let ItemKind::Request(r) = &mut it.kind {
                for (name, field) in auth_fields(&mut r.auth) {
                    f(format!("{ws}|req|{}|auth.{name}", it.id), field);
                }
                if let Some(p) = r.proxy.as_mut().filter(|p| p.is_empty() || proxy_has_password(p)) {
                    f(format!("{ws}|req|{}|proxy", it.id), p);
                }
            }
        }
        for (id, folder) in &mut w.folders {
            for (name, field) in auth_fields(&mut folder.auth) {
                f(format!("{ws}|fld|{id}|auth.{name}"), field);
            }
        }
        for c in &mut w.client_certs {
            f(format!("{ws}|cert|{}|passphrase", c.id), &mut c.passphrase);
        }
        for e in w.environments.iter_mut().filter(|e| e.private) {
            f(format!("{ws}|env|{}|data", e.id), &mut e.data);
        }
    }
}

/// A copy of `data` with every secret emptied, and the secrets by key.
pub fn split(data: &Data) -> (Data, BTreeMap<String, String>) {
    let mut out = data.clone();
    let mut map = BTreeMap::new();
    visit(&mut out, &mut |key, field| {
        if !field.is_empty() {
            map.insert(key, std::mem::take(field));
        }
    });
    (out, map)
}

/// Put secrets back into the fields they were taken from. A field that has a value of its own keeps it.
pub fn merge(data: &mut Data, map: &BTreeMap<String, String>) {
    visit(data, &mut |key, field| {
        if field.is_empty()
            && let Some(v) = map.get(&key)
        {
            field.clone_from(v);
        }
    });
}

/// Whether `data` holds any secret.
pub fn any(data: &Data) -> bool {
    !split(data).1.is_empty()
}

#[cfg(test)]
mod tests;
