//! Locked notes: notes encrypted on disk, so a credential written in a note
//! isn't readable in the vault folder or in its git repository.
//!
//! - A locked note is `Name.md.age`, in the [age](https://age-encryption.org)
//!   format, so it can also be opened without Dotnote (see `docs`).
//! - Each vault has one password. It protects the vault key: a random age key
//!   stored, encrypted with the password, in `.dotnote-lock.age` at the vault
//!   root. Notes are encrypted with that key. Typing the password unlocks the
//!   key once (slow on purpose, so passwords are hard to guess); after that,
//!   opening and saving locked notes is fast.
//! - Forgetting the password means the locked notes can't be opened. Deleting
//!   `.dotnote-lock.age` has the same effect.

use std::fs;
use std::path::{Path, PathBuf};

/// Re-exported so the app can read an exported key without depending on `age`.
pub use age::secrecy::ExposeSecret;
use age::secrecy::SecretString;
use age::x25519;

use crate::error::{CoreError, Result};
use crate::fs_ops::atomic_write;
use crate::node::VaultNode;
use crate::search::flatten_files;

/// The encrypted vault key, at the vault root (hidden, but synced with git).
pub const KEY_FILE: &str = ".dotnote-lock.age";

/// The key file's name before the app was renamed from KuNotes to Dotnote.
const OLD_KEY_FILE: &str = ".kunotes-lock.age";

/// The extra extension of a locked note: `Name.md` → `Name.md.age`.
const LOCKED_SUFFIX: &str = ".age";

/// Passwords shorter than this are refused when creating the vault password.
pub const MIN_PASSWORD_LEN: usize = 8;

/// The error text of `unlock` when the password is wrong.
const WRONG_PASSWORD: &str = "Wrong password.";

/// The unlocked vault key. Kept only in memory, only while notes are unlocked.
pub struct VaultKey {
    identity: x25519::Identity,
}

impl VaultKey {
    /// Encrypts note text (ASCII-armored, so git sees text, not binary).
    pub fn encrypt(&self, text: &str) -> Result<Vec<u8>> {
        let recipient = self.identity.to_public();
        let armored = age::encrypt_and_armor(&recipient, text.as_bytes())
            .map_err(|error| CoreError::Lock(format!("Couldn't encrypt the note: {error}")))?;
        Ok(armored.into_bytes())
    }

    /// The key as text, for an OS-protected store (Touch ID unlock keeps it in
    /// the Keychain). Whoever can read this text can open the vault's locked
    /// notes, so it must never be logged or written into the vault.
    pub fn export(&self) -> SecretString {
        SecretString::from(self.identity.to_string().expose_secret().to_owned())
    }

    /// Decrypts a locked note's bytes to its text.
    pub fn decrypt(&self, bytes: &[u8]) -> Result<String> {
        let plain = age::decrypt(&self.identity, bytes).map_err(|_| {
            CoreError::Lock("This note was locked with another vault password.".into())
        })?;
        String::from_utf8(plain)
            .map_err(|_| CoreError::Lock("The unlocked note isn't valid text.".into()))
    }
}

/// Renames a vault key saved under the old KuNotes name to `KEY_FILE`, so
/// locked notes still open after the rename. Does nothing if there is no old
/// key, or if the vault already has a new one.
pub fn migrate_old_key_file(root: &Path) -> Result<()> {
    let old = root.join(OLD_KEY_FILE);
    let new = root.join(KEY_FILE);
    if old.is_file() && !new.exists() {
        fs::rename(&old, &new)?;
    }
    Ok(())
}

/// True if the vault already has a password (a key file).
pub fn has_password(root: &Path) -> bool {
    root.join(KEY_FILE).exists()
}

/// Sets the vault password: makes a new vault key and saves it encrypted with
/// `password`. Refuses if the vault already has one (that would make its
/// locked notes unreadable).
pub fn create_password(root: &Path, password: &str) -> Result<VaultKey> {
    if has_password(root) {
        return Err(CoreError::Lock("This vault already has a password.".into()));
    }
    check_new_password(password)?;
    let key = VaultKey {
        identity: x25519::Identity::generate(),
    };
    save_key(root, &key, password)?;
    Ok(key)
}

/// Changes the vault password from `current` to `new`. The vault key stays
/// the same, so locked notes don't change: only `.dotnote-lock.age` is
/// rewritten. Returns the unlocked key.
pub fn change_password(root: &Path, current: &str, new: &str) -> Result<VaultKey> {
    check_new_password(new)?;
    let key = unlock(root, current).map_err(|error| match error {
        CoreError::Lock(message) if message == WRONG_PASSWORD => {
            CoreError::Lock("The current password is wrong.".into())
        }
        error => error,
    })?;
    save_key(root, &key, new)?;
    Ok(key)
}

fn check_new_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(CoreError::Lock(format!(
            "Use at least {MIN_PASSWORD_LEN} characters."
        )));
    }
    Ok(())
}

/// Writes the vault key to `.dotnote-lock.age`, encrypted with `password`.
fn save_key(root: &Path, key: &VaultKey, password: &str) -> Result<()> {
    let recipient = age::scrypt::Recipient::new(SecretString::from(password.to_owned()));
    let key_text = key.identity.to_string();
    let encrypted = age::encrypt_and_armor(&recipient, key_text.expose_secret().as_bytes())
        .map_err(|error| CoreError::Lock(format!("Couldn't save the vault key: {error}")))?;
    atomic_write(&root.join(KEY_FILE), encrypted.as_bytes())
}

/// Unlocks the vault key with `password`. Takes about a second (on purpose).
pub fn unlock(root: &Path, password: &str) -> Result<VaultKey> {
    let bytes = fs::read(root.join(KEY_FILE))?;
    let identity = age::scrypt::Identity::new(SecretString::from(password.to_owned()));
    let key_text =
        age::decrypt(&identity, &bytes).map_err(|_| CoreError::Lock(WRONG_PASSWORD.into()))?;
    let key_text = String::from_utf8(key_text)
        .map_err(|_| CoreError::Lock("The vault key file is damaged.".into()))?;
    let identity = key_text
        .trim()
        .parse::<x25519::Identity>()
        .map_err(|_| CoreError::Lock("The vault key file is damaged.".into()))?;
    Ok(VaultKey { identity })
}

/// The vault key from the text `VaultKey::export` gave, without the password.
pub fn key_from_export(text: &str) -> Result<VaultKey> {
    let identity = text
        .trim()
        .parse::<x25519::Identity>()
        .map_err(|_| CoreError::Lock("The saved vault key is damaged.".into()))?;
    Ok(VaultKey { identity })
}

/// True if `path` is a locked note (`*.md.age`, any letter case).
pub fn is_locked_note(path: &Path) -> bool {
    path.file_name()
        .map(|name| name.to_string_lossy().to_lowercase().ends_with(".md.age"))
        .unwrap_or(false)
}

/// `Name.md` → `Name.md.age`.
pub fn locked_path(note: &Path) -> PathBuf {
    let mut name = note.file_name().unwrap_or_default().to_os_string();
    name.push(LOCKED_SUFFIX);
    note.with_file_name(name)
}

/// `Name.md.age` → `Name.md`.
pub fn unlocked_path(locked: &Path) -> PathBuf {
    let name = locked.file_name().unwrap_or_default().to_string_lossy();
    let plain = &name[..name.len().saturating_sub(LOCKED_SUFFIX.len())];
    locked.with_file_name(plain)
}

/// Reads a locked note.
pub fn read_note(key: &VaultKey, path: &Path) -> Result<String> {
    key.decrypt(&fs::read(path)?)
}

/// Saves a locked note's text, encrypted.
pub fn write_note(key: &VaultKey, path: &Path, text: &str) -> Result<()> {
    atomic_write(path, &key.encrypt(text)?)
}

/// Locks a note: writes `Name.md.age` (and checks it opens again).
/// Returns its path. The caller then moves `Name.md` to the trash.
pub fn lock_note(key: &VaultKey, note: &Path) -> Result<PathBuf> {
    let locked = locked_path(note);
    if locked.exists() {
        return Err(CoreError::AlreadyExists(locked));
    }
    let text = fs::read_to_string(note)?;
    write_note(key, &locked, &text)?;
    // Check it opens again before giving up the readable copy.
    if read_note(key, &locked)? != text {
        return Err(CoreError::Lock(
            "Locking didn't round-trip; the note was left as it is.".into(),
        ));
    }
    Ok(locked)
}

/// Removes the lock: writes `Name.md`. Returns its path. The caller then
/// moves `Name.md.age` to the trash.
pub fn unlock_note(key: &VaultKey, locked: &Path) -> Result<PathBuf> {
    let note = unlocked_path(locked);
    if note.exists() {
        return Err(CoreError::AlreadyExists(note));
    }
    let text = read_note(key, locked)?;
    atomic_write(&note, text.as_bytes())?;
    Ok(note)
}

/// What locking (or unlocking) every note in a folder did.
#[derive(Debug, Default)]
pub struct FolderChange {
    /// `(old path, new path)` of each converted note. The caller then moves
    /// the old files to the trash.
    pub converted: Vec<(PathBuf, PathBuf)>,
    /// Notes left as they were, with the reason.
    pub failed: Vec<(PathBuf, CoreError)>,
}

/// Locks (`locking`) or removes the lock of every note in `folder` and its
/// subfolders. Notes already in the wanted form are skipped; hidden and
/// symlinked folders are skipped like in the tree. One failing note doesn't
/// stop the others.
pub fn convert_folder(key: &VaultKey, folder: &Path, locking: bool) -> FolderChange {
    let tree = VaultNode::scan(folder);
    let mut change = FolderChange::default();
    for note in flatten_files(&tree) {
        if is_locked_note(&note.path) == locking {
            continue;
        }
        let result = if locking {
            lock_note(key, &note.path)
        } else {
            unlock_note(key, &note.path)
        };
        match result {
            Ok(new_path) => change.converted.push((note.path.clone(), new_path)),
            Err(error) => change.failed.push((note.path.clone(), error)),
        }
    }
    change
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_names() {
        let note = Path::new("vault").join("Keys.md");
        let locked = locked_path(&note);
        assert_eq!(locked, Path::new("vault").join("Keys.md.age"));
        assert!(is_locked_note(&locked));
        assert!(is_locked_note(Path::new("A.MD.AGE")));
        assert!(!is_locked_note(&note));
        assert!(!is_locked_note(Path::new("photo.age")));
        assert_eq!(unlocked_path(&locked), note);
    }

    #[test]
    fn an_exported_key_opens_what_the_original_locked() {
        let dir = tempfile::tempdir().unwrap();
        let key = create_password(dir.path(), "correct horse").unwrap();
        let sealed = key.encrypt("secret 🔐 密码").unwrap();
        let text = key.export();
        let restored = key_from_export(text.expose_secret()).unwrap();
        assert_eq!(restored.decrypt(&sealed).unwrap(), "secret 🔐 密码");
    }

    #[test]
    fn a_damaged_export_is_refused() {
        assert!(key_from_export("not a key").is_err());
        assert!(key_from_export("").is_err());
    }
}
