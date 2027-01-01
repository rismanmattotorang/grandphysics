//! Writes to the real keychain, so it runs only when asked: `GP_TEST_KEYCHAIN=1 cargo test -p gp-ai --test keychain`
#![cfg(feature = "providers")]

use gp_ai::Provider;
use gp_ai::keys::{self, Secret, Source};

#[test]
fn a_key_is_kept_found_and_deleted() {
    if std::env::var_os("GP_TEST_KEYCHAIN").is_none() {
        eprintln!("skipped: set GP_TEST_KEYCHAIN to use the keychain of this machine");
        return;
    }
    let p = Provider::DeepSeek;
    assert_eq!(keys::find(p).unwrap(), None, "this test does not touch a key that is in use");
    let key = Secret::new("sk-test-not-a-real-key").unwrap();
    keys::save(p, &key).unwrap();
    assert_eq!(keys::find(p).unwrap(), Some((key, Source::Keychain)));
    assert!(keys::remove(p).unwrap() && !keys::remove(p).unwrap());
    assert_eq!(keys::find(p).unwrap(), None);
}
