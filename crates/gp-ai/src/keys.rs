//! Keys of cloud providers. They live in the keychain of the operating system and never in a file.

use crate::cloud::Provider;
use crate::problem::{Kind, Problem, Result};
use std::fmt;

/// A key that cannot end up in a log by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// Takes what a user pasted. Refuses what cannot be a key.
    pub fn new(text: &str) -> Result<Self> {
        let text = text.trim();
        let plain = text.chars().all(|c| c.is_ascii_graphic());
        if text.len() < 8 || text.len() > 512 || !plain {
            return Err(Problem::new(Kind::BadKey, "This does not look like a key."));
        }
        Ok(Self(text.into()))
    }
    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
    /// The last characters, so that a user can tell two keys apart.
    pub fn hint(&self) -> String {
        format!("…{}", &self.0[self.0.len() - 4..])
    }
    /// Removes the key from a text, such as an error message that repeats it.
    pub(crate) fn redact(&self, text: &str) -> String {
        text.replace(&self.0, "…")
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Environment,
    Keychain,
}

const SERVICE: &str = "GrandPhysics";

fn entry(p: Provider) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, p.id()).map_err(|e| unavailable(p, &e))
}

fn unavailable(p: Provider, e: &keyring::Error) -> Problem {
    let var = &p.info().key_var;
    Problem::new(
        Kind::NoKey,
        format!("The system keychain is not available ({e}). You can set the variable {var} instead."),
    )
}

/// The key of a provider: from its environment variable, or else from the keychain.
pub fn find(p: Provider) -> Result<Option<(Secret, Source)>> {
    if let Some(text) = std::env::var(&p.info().key_var).ok().filter(|t| !t.trim().is_empty()) {
        return Ok(Some((Secret::new(&text)?, Source::Environment)));
    }
    match entry(p)?.get_password() {
        Ok(text) => Ok(Some((Secret::new(&text)?, Source::Keychain))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(unavailable(p, &e)),
    }
}

pub fn save(p: Provider, key: &Secret) -> Result<()> {
    entry(p)?.set_password(key.reveal()).map_err(|e| unavailable(p, &e))
}

/// Deletes the key from the keychain. Says whether there was one.
pub fn remove(p: Provider) -> Result<bool> {
    match entry(p)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(unavailable(p, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_stays_secret() {
        let k = Secret::new("  sk-test-1234567890\n").unwrap();
        assert_eq!(format!("{k:?}"), "Secret(…)");
        assert_eq!(k.hint(), "…7890");
        assert_eq!(k.redact("bad key sk-test-1234567890!"), "bad key …!");
        assert!(Secret::new("two words here").is_err() && Secret::new("").is_err());
    }
}
