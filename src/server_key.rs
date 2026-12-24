//! Keeps the key of the user's server in the Windows password store.
//!
//! It is never written in settings.toml, because that file gets shared.

use anyhow::{Context, Result};
use keyring::v1::{Entry, Error};

/**
 * Where Windows keeps the key. It is visible in the Credential Manager.
 */
fn entry() -> Result<Entry> {
    Entry::new("Willy Notes", "server key").context("cannot open the Windows password store")
}

/**
 * Reads the key, empty if there is none.
 */
pub fn load() -> Result<String> {
    match entry()?.get_password() {
        Err(Error::NoEntry) => Ok(String::new()),
        found => found.context("cannot read the key of the server"),
    }
}

/**
 * Keeps a new key, or forgets it when it is empty.
 */
pub fn save(key: &str) -> Result<()> {
    if !key.is_empty() {
        return entry()?.set_password(key).context("cannot keep the key of the server");
    }
    match entry()?.delete_credential() {
        Err(Error::NoEntry) => Ok(()),
        done => done.context("cannot forget the key of the server"),
    }
}
