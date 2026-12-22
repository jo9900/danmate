//! Thin wrapper over the OS keychain. Secrets never touch config files.

const SERVICE: &str = "com.jo9900.danmate";

pub fn save(account: &str, value: &str) -> keyring::Result<()> {
    keyring::Entry::new(SERVICE, account)?.set_password(value)
}

pub fn load(account: &str) -> keyring::Result<Option<String>> {
    match keyring::Entry::new(SERVICE, account)?.get_password() {
        Ok(value) => Ok(Some(value)),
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
