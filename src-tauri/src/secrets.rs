//! Thin wrapper over the OS keychain. Secrets never touch config files.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const SERVICE: &str = "com.jo9900.danmate";

/// Values already read or written in this run, so the keychain is asked once
/// per account instead of on every request. `None` means "no entry".
fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

fn remember(account: &str, value: Option<&str>) {
    let mut cache = cache().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.insert(account.to_owned(), value.map(str::to_owned));
}

fn remembered(account: &str) -> Option<Option<String>> {
    cache().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(account).cloned()
}

pub fn save(account: &str, value: &str) -> keyring::Result<()> {
    crate::logs::register_secret(value);
    keyring::Entry::new(SERVICE, account)?.set_password(value)?;
    remember(account, Some(value));
    Ok(())
}

pub fn load(account: &str) -> keyring::Result<Option<String>> {
    if let Some(known) = remembered(account) {
        return Ok(known);
    }
    let value = match keyring::Entry::new(SERVICE, account)?.get_password() {
        Ok(value) => {
            crate::logs::register_secret(&value);
            Some(value)
        }
        Err(keyring::Error::NoEntry) => None,
        Err(error) => return Err(error),
    };
    remember(account, value.as_deref());
    Ok(value)
}

pub fn delete(account: &str) -> keyring::Result<()> {
    match keyring::Entry::new(SERVICE, account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {
            remember(account, None);
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Left over from versions that could connect to OBS; it can only be deleted.
const RETIRED_ACCOUNT: &str = "obs.password";

/// Accounts the front end may manage directly (API keys).
/// The Bilibili login is deliberately not reachable through these commands.
fn is_user_secret(account: &str) -> bool {
    account.starts_with("tts.")
}

#[tauri::command]
pub fn secret_set(account: String, value: String) -> Result<(), String> {
    if !is_user_secret(&account) {
        return Err("forbidden".into());
    }
    save(&account, &value).map_err(|_| "keychain".to_owned())
}

#[tauri::command]
pub fn secret_has(account: String) -> Result<bool, String> {
    if !is_user_secret(&account) {
        return Err("forbidden".into());
    }
    load(&account).map(|value| value.is_some()).map_err(|_| "keychain".to_owned())
}

#[tauri::command]
pub fn secret_delete(account: String) -> Result<(), String> {
    if !is_user_secret(&account) && account != RETIRED_ACCOUNT {
        return Err("forbidden".into());
    }
    delete(&account).map_err(|_| "keychain".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remembered_value_is_returned_without_asking_the_keychain_again() {
        remember("test.cached", Some("cached-value"));
        assert_eq!(load("test.cached").unwrap().as_deref(), Some("cached-value"));
        remember("test.cached", None);
        assert_eq!(load("test.cached").unwrap(), None);
    }

    #[test]
    fn only_user_secrets_are_reachable_from_the_front_end() {
        assert!(is_user_secret("tts.minimax"));
        assert!(!is_user_secret(RETIRED_ACCOUNT));
        assert!(!is_user_secret("bilibili-login"));
    }
}
