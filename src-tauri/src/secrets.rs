//! Thin wrapper over the OS keychain. Secrets never touch config files.

const SERVICE: &str = "com.jo9900.danmate";

pub fn save(account: &str, value: &str) -> keyring::Result<()> {
    crate::logs::register_secret(value);
    keyring::Entry::new(SERVICE, account)?.set_password(value)
}

pub fn load(account: &str) -> keyring::Result<Option<String>> {
    match keyring::Entry::new(SERVICE, account)?.get_password() {
        Ok(value) => {
            crate::logs::register_secret(&value);
            Ok(Some(value))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn delete(account: &str) -> keyring::Result<()> {
    match keyring::Entry::new(SERVICE, account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Accounts the front end may manage directly (API keys, OBS password).
/// The Bilibili login is deliberately not reachable through these commands.
fn is_user_secret(account: &str) -> bool {
    account.starts_with("tts.") || account == "obs.password"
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
    if !is_user_secret(&account) {
        return Err("forbidden".into());
    }
    delete(&account).map_err(|_| "keychain".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_user_secrets_are_reachable_from_the_front_end() {
        assert!(is_user_secret("tts.minimax"));
        assert!(is_user_secret("obs.password"));
        assert!(!is_user_secret("bilibili-login"));
    }
}
