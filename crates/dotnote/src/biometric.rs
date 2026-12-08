//! Touch ID unlock for locked notes (macOS). The vault key, which opens the
//! vault's locked notes, is kept in the login Keychain; reading it back asks
//! for a fingerprint first, so the password isn't typed again.
//!
//! This is the light version: the app asks for the fingerprint itself
//! (`LAContext`), it is not enforced by the Keychain entry. That would need a
//! Developer ID signature, which release builds don't have. Another program
//! running as the same user could read the entry without a fingerprint, so the
//! password stays the real protection and this is a convenience.
//!
//! Everything here blocks (the fingerprint prompt waits for the user), so call
//! it from `cx.background_spawn`. On other systems every function says it is
//! not available. Rules around it (per-vault setting, fall back to the
//! password) live in `vault_lock.rs`.

use std::path::Path;

/// Why Touch ID didn't unlock the vault.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The user closed the prompt or chose to type the password. Not an error.
    /// Only built on macOS; other systems never show the prompt.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Cancelled,
    /// Anything else, as text to show.
    Other(String),
}

/// Name of the key store entry for a vault: one entry per vault folder.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn account(vault: &Path) -> String {
    vault.to_string_lossy().into_owned()
}

#[cfg(target_os = "macos")]
pub use macos::{authenticate, forget, is_available, load, store};

#[cfg(not(target_os = "macos"))]
pub use other::{authenticate, forget, is_available, load, store};

#[cfg(target_os = "macos")]
mod macos {
    use std::path::Path;
    use std::sync::mpsc;

    use block2::RcBlock;
    use dotnote_core::lock::{self, VaultKey};
    use objc2::runtime::Bool;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    use security_framework::passwords;

    use super::{Failure, account};

    /// Keychain "service" of every entry Dotnote makes.
    const SERVICE: &str = "Dotnote vault key";
    /// `LAErrorUserCancel`, `LAErrorUserFallback` and `LAErrorSystemCancel`.
    const CANCEL_CODES: [isize; 3] = [-2, -3, -4];

    const POLICY: LAPolicy = LAPolicy::DeviceOwnerAuthenticationWithBiometrics;

    /// True if this Mac has Touch ID set up with at least one fingerprint.
    pub fn is_available() -> bool {
        // SAFETY: a fresh context, used on this thread only.
        let context = unsafe { LAContext::new() };
        unsafe { context.canEvaluatePolicy_error(POLICY) }.is_ok()
    }

    /// Shows the Touch ID prompt with `reason` and waits for the answer.
    pub fn authenticate(reason: &str) -> Result<(), Failure> {
        let context = unsafe { LAContext::new() };
        let (sender, receiver) = mpsc::channel();
        let reply = RcBlock::new(move |ok: Bool, error: *mut NSError| {
            let result = if ok.as_bool() {
                Ok(())
            } else if error.is_null() {
                Err(Failure::Other("Touch ID didn't recognize you.".into()))
            } else {
                // SAFETY: the system passes a valid error for the call's duration.
                let error = unsafe { &*error };
                if CANCEL_CODES.contains(&error.code()) {
                    Err(Failure::Cancelled)
                } else {
                    Err(Failure::Other(error.localizedDescription().to_string()))
                }
            };
            // The receiver only goes away if the caller gave up; nothing to do then.
            let _ = sender.send(result);
        });
        let reason = NSString::from_str(reason);
        // SAFETY: the block is `Send` and lives until the reply has run.
        unsafe { context.evaluatePolicy_localizedReason_reply(POLICY, &reason, &reply) };
        receiver
            .recv()
            .unwrap_or_else(|_| Err(Failure::Other("Touch ID stopped answering.".into())))
    }

    /// Saves the vault key for `vault` in the Keychain (replacing an old one).
    pub fn store(vault: &Path, key: &VaultKey) -> Result<(), String> {
        use dotnote_core::lock::ExposeSecret as _;
        let secret = key.export();
        passwords::set_generic_password(SERVICE, &account(vault), secret.expose_secret().as_bytes())
            .map_err(|error| format!("Couldn't save the key in the Keychain: {error}"))
    }

    /// Asks for a fingerprint, then reads the vault key of `vault`.
    pub fn load(vault: &Path, reason: &str) -> Result<VaultKey, Failure> {
        authenticate(reason)?;
        let bytes = passwords::get_generic_password(SERVICE, &account(vault)).map_err(|error| {
            Failure::Other(format!("Couldn't read the key from the Keychain: {error}"))
        })?;
        let text = String::from_utf8(bytes)
            .map_err(|_| Failure::Other("The saved vault key is damaged.".into()))?;
        lock::key_from_export(&text).map_err(|error| Failure::Other(error.to_string()))
    }

    /// Deletes the saved key of `vault`. Nothing saved is fine.
    pub fn forget(vault: &Path) -> Result<(), String> {
        match passwords::delete_generic_password(SERVICE, &account(vault)) {
            Ok(()) => Ok(()),
            // errSecItemNotFound
            Err(error) if error.code() == -25300 => Ok(()),
            Err(error) => Err(format!(
                "Couldn't remove the key from the Keychain: {error}"
            )),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod other {
    use std::path::Path;

    use dotnote_core::lock::VaultKey;

    use super::Failure;

    const MISSING: &str = "Biometric unlock isn't available on this system.";

    pub fn is_available() -> bool {
        false
    }

    pub fn authenticate(_reason: &str) -> Result<(), Failure> {
        Err(Failure::Other(MISSING.into()))
    }

    pub fn store(_vault: &Path, _key: &VaultKey) -> Result<(), String> {
        Err(MISSING.into())
    }

    pub fn load(_vault: &Path, _reason: &str) -> Result<VaultKey, Failure> {
        Err(Failure::Other(MISSING.into()))
    }

    pub fn forget(_vault: &Path) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use dotnote_core::lock;

    /// The Keychain part only (the fingerprint prompt needs a person): a saved
    /// key comes back as a key that opens what the original locked.
    #[test]
    fn the_keychain_keeps_and_forgets_a_key() {
        let vault = std::env::temp_dir().join("dotnote-biometric-test-vault");
        let dir = tempfile::tempdir().unwrap();
        let key = lock::create_password(dir.path(), "correct horse").unwrap();
        let sealed = key.encrypt("hello").unwrap();

        store(&vault, &key).unwrap();
        let bytes = security_framework::passwords::get_generic_password(
            "Dotnote vault key",
            &account(&vault),
        )
        .unwrap();
        let restored = lock::key_from_export(std::str::from_utf8(&bytes).unwrap()).unwrap();
        assert_eq!(restored.decrypt(&sealed).unwrap(), "hello");

        forget(&vault).unwrap();
        assert!(
            security_framework::passwords::get_generic_password(
                "Dotnote vault key",
                &account(&vault)
            )
            .is_err()
        );
        // Forgetting twice is fine.
        forget(&vault).unwrap();
    }
}
