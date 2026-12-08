//! Version history of notes: copies of earlier texts, kept in the app's own data
//! folder (never in the vault, so they aren't synced or seen by other apps), one
//! folder per vault and note. Ported from Dotnote for Android (`NoteHistory.kt`).
//!
//! The editor saves every few seconds, so not every save becomes a version. A save
//! starts a new version when the last one is `MERGE_WINDOW_MS` old; otherwise it
//! replaces the last one (a burst of typing is one version). The text a note had
//! before an editing session (or after a change from outside, like a git pull) is
//! always kept as its own version, so the first edit can be undone. At most
//! `MAX_VERSIONS` per note are kept; the oldest go first.
//!
//! Locked notes have no history (their text would sit here unencrypted): `delete`
//! the history of a note when it gets locked.
//!
//! Layout: `root/<vault hash>/<note hash>/` holds `path.txt` (the note's path
//! inside the vault, with `/`) and one `<millis>.md` per version, or
//! `<millis>-k.md` for one that a later save must not replace. The time of a
//! version is the number in its name.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Local, TimeZone};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::fs_ops::atomic_write;

/// Saves closer together than this are one version (10 minutes).
pub const MERGE_WINDOW_MS: u64 = 10 * 60 * 1000;
/// Most versions kept per note.
pub const MAX_VERSIONS: usize = 50;

const PATH_FILE: &str = "path.txt";

/// One kept version. `time_ms` is when it was last saved (milliseconds since 1970),
/// `size` its length in characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub id: String,
    pub time_ms: u64,
    pub size: usize,
}

/// The history store. Cheap to clone; clones share one lock, so saves from
/// background threads never interleave.
#[derive(Debug, Clone)]
pub struct NoteHistory {
    root: PathBuf,
    lock: Arc<Mutex<()>>,
}

impl NoteHistory {
    pub fn new(root: PathBuf) -> NoteHistory {
        NoteHistory {
            root,
            lock: Arc::new(Mutex::new(())),
        }
    }

    /// Where history is kept: `$DOTNOTE_CONFIG_DIR/history` if that variable is set
    /// (a separate dev/test instance), otherwise `history` in the OS data folder.
    pub fn default_root() -> Option<PathBuf> {
        match std::env::var_os("DOTNOTE_CONFIG_DIR") {
            Some(dir) if !dir.is_empty() => Some(PathBuf::from(dir).join("history")),
            _ => Some(dirs::data_dir()?.join("dotnote").join("history")),
        }
    }

    /// Records a save of `note` (a plain note in `vault`): `previous` is the text that
    /// was on disk before it, `text` the text saved now, `now_ms` the time.
    pub fn record(
        &self,
        vault: &Path,
        note: &Path,
        previous: Option<&str>,
        text: &str,
        now_ms: u64,
    ) -> Result<()> {
        let _guard = self.guard();
        let key = note_key(vault, note);
        let dir = self.note_dir(vault, &key);
        let versions = list_files(&dir);
        let latest = versions.last();
        let latest_text = latest.and_then(|file| fs::read_to_string(&file.path).ok());
        if latest_text.as_deref() == Some(text) {
            return Ok(());
        }
        fs::create_dir_all(&dir)?;
        atomic_write(&dir.join(PATH_FILE), key.as_bytes())?;

        match previous {
            Some(previous)
                if !previous.is_empty()
                    && Some(previous) != latest_text.as_deref()
                    && previous != text =>
            {
                // The text before this session (or a change made outside the app): keep it.
                write_version(&dir, now_ms.saturating_sub(1), previous, true)?;
            }
            _ => {
                if let Some(latest) = latest
                    && !latest.kept
                    && now_ms.saturating_sub(latest.stamp) < MERGE_WINDOW_MS
                {
                    // Still the same burst of edits: this save replaces the last version.
                    write_version(&dir, now_ms, text, false)?;
                    let _ = fs::remove_file(&latest.path);
                    return Ok(());
                }
            }
        }
        write_version(&dir, now_ms, text, false)?;
        prune(&dir);
        Ok(())
    }

    /// The versions of `note`, newest first.
    pub fn list(&self, vault: &Path, note: &Path) -> Vec<Version> {
        let _guard = self.guard();
        let dir = self.note_dir(vault, &note_key(vault, note));
        let mut versions: Vec<Version> = list_files(&dir)
            .into_iter()
            .map(|file| Version {
                size: fs::read_to_string(&file.path).map_or(0, |text| text.chars().count()),
                id: file.name,
                time_ms: file.stamp,
            })
            .collect();
        versions.reverse();
        versions
    }

    /// The text of version `id` of `note`, or `None` if it's gone.
    pub fn read(&self, vault: &Path, note: &Path, id: &str) -> Option<String> {
        let _guard = self.guard();
        parse_version_name(id)?;
        let dir = self.note_dir(vault, &note_key(vault, note));
        fs::read_to_string(dir.join(id)).ok()
    }

    /// Keeps the newest version of `note` as it is: the next save starts a new
    /// version instead of replacing it. Call it before restoring an earlier version,
    /// so the restore can be undone.
    pub fn keep_latest(&self, vault: &Path, note: &Path) -> Result<()> {
        let _guard = self.guard();
        let dir = self.note_dir(vault, &note_key(vault, note));
        let Some(latest) = list_files(&dir).pop() else {
            return Ok(());
        };
        if !latest.kept {
            fs::rename(&latest.path, dir.join(format!("{}-k.md", latest.stamp)))?;
        }
        Ok(())
    }

    /// The note (or every note in the folder) at `old` now lives at `new`: its
    /// history follows.
    pub fn moved(&self, vault: &Path, old: &Path, new: &Path) {
        let _guard = self.guard();
        let (Some(old_key), Some(new_key)) = (relative_key(vault, old), relative_key(vault, new))
        else {
            return;
        };
        let Ok(entries) = fs::read_dir(self.vault_dir(vault)) else {
            return;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            let Ok(key) = fs::read_to_string(dir.join(PATH_FILE)) else {
                continue;
            };
            let moved = if key == old_key {
                new_key.clone()
            } else if let Some(rest) = key.strip_prefix(&format!("{old_key}/")) {
                format!("{new_key}/{rest}")
            } else {
                continue;
            };
            let target = self.note_dir(vault, &moved);
            if target == dir {
                continue;
            }
            let _ = fs::remove_dir_all(&target);
            if fs::rename(&dir, &target).is_ok() {
                let _ = atomic_write(&target.join(PATH_FILE), moved.as_bytes());
            }
        }
    }

    /// Forgets the history of `note` (it got locked, so its plain text mustn't stay here).
    pub fn delete(&self, vault: &Path, note: &Path) {
        let _guard = self.guard();
        let _ = fs::remove_dir_all(self.note_dir(vault, &note_key(vault, note)));
    }

    /// Forgets the history of a whole vault.
    pub fn delete_vault(&self, vault: &Path) {
        let _guard = self.guard();
        let _ = fs::remove_dir_all(self.vault_dir(vault));
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        // A panic while holding the lock can't leave the files half-written in a way
        // that matters, so a poisoned lock is simply used again.
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn vault_dir(&self, vault: &Path) -> PathBuf {
        self.root.join(short_hash(&vault.to_string_lossy()))
    }

    fn note_dir(&self, vault: &Path, key: &str) -> PathBuf {
        self.vault_dir(vault).join(short_hash(key))
    }
}

/// A version file on disk.
struct VersionFile {
    name: String,
    path: PathBuf,
    stamp: u64,
    kept: bool,
}

/// `(stamp, kept)` for names like `1700000000000.md` and `1700000000000-k.md`.
fn parse_version_name(name: &str) -> Option<(u64, bool)> {
    let base = name.strip_suffix(".md")?;
    let (digits, kept) = match base.strip_suffix("-k") {
        Some(digits) => (digits, true),
        None => (base, false),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, kept))
}

/// The version files of a note folder, oldest first.
fn list_files(dir: &Path) -> Vec<VersionFile> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<VersionFile> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (stamp, kept) = parse_version_name(&name)?;
            Some(VersionFile {
                path: entry.path(),
                name,
                stamp,
                kept,
            })
        })
        .collect();
    files.sort_by_key(|file| file.stamp);
    files
}

fn write_version(dir: &Path, time_ms: u64, text: &str, keep: bool) -> Result<()> {
    let mut stamp = time_ms;
    // Two versions in the same millisecond still get their own files.
    while dir.join(format!("{stamp}.md")).exists() || dir.join(format!("{stamp}-k.md")).exists() {
        stamp += 1;
    }
    let name = if keep {
        format!("{stamp}-k.md")
    } else {
        format!("{stamp}.md")
    };
    atomic_write(&dir.join(name), text.as_bytes())
}

fn prune(dir: &Path) {
    let files = list_files(dir);
    let extra = files.len().saturating_sub(MAX_VERSIONS);
    for file in files.into_iter().take(extra) {
        let _ = fs::remove_file(file.path);
    }
}

/// `note` relative to `vault`, with `/` on every system; `None` if it isn't inside.
fn relative_key(vault: &Path, note: &Path) -> Option<String> {
    let relative = note.strip_prefix(vault).ok()?;
    let parts: Vec<_> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// What identifies a note inside its vault: its path relative to the vault.
fn note_key(vault: &Path, note: &Path) -> String {
    relative_key(vault, note).unwrap_or_else(|| note.to_string_lossy().into_owned())
}

/// A short, stable folder name for `text` (the first 16 hex digits of its SHA-256).
fn short_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// When a version was saved, for a list: "Today 14:05", "Yesterday 09:30", or
/// "26 Nov 2026, 14:05" (local time). `now` is passed in so tests don't depend on the clock.
pub fn describe_time(time_ms: u64, now: DateTime<Local>) -> String {
    let Some(time) = Local.timestamp_millis_opt(time_ms as i64).single() else {
        return String::new();
    };
    let days_ago = (now.date_naive() - time.date_naive()).num_days();
    match days_ago {
        0 => time.format("Today %H:%M").to_string(),
        1 => time.format("Yesterday %H:%M").to_string(),
        _ => time.format("%-d %b %Y, %H:%M").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60 * 1000;

    fn setup() -> (tempfile::TempDir, NoteHistory, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let history = NoteHistory::new(dir.path().join("history"));
        let vault = PathBuf::from("/vaults/notes");
        let note = vault.join("Projects").join("Plan.md");
        (dir, history, vault, note)
    }

    fn texts(history: &NoteHistory, vault: &Path, note: &Path) -> Vec<String> {
        history
            .list(vault, note)
            .iter()
            .map(|version| history.read(vault, note, &version.id).unwrap())
            .collect()
    }

    #[test]
    fn version_names_are_parsed_strictly() {
        assert_eq!(parse_version_name("12.md"), Some((12, false)));
        assert_eq!(parse_version_name("12-k.md"), Some((12, true)));
        for bad in [
            "", ".md", "-k.md", "a.md", "12.txt", "../12.md", "12-x.md", "path.txt",
        ] {
            assert_eq!(parse_version_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_first_save_keeps_the_text_from_before_it() {
        let (_dir, history, vault, note) = setup();
        history
            .record(&vault, &note, Some("original"), "edited", 1_000_000)
            .unwrap();
        assert_eq!(texts(&history, &vault, &note), vec!["edited", "original"]);
        let versions = history.list(&vault, &note);
        assert_eq!(versions[0].size, "edited".chars().count());
        assert!(versions[0].time_ms > versions[1].time_ms);
    }

    #[test]
    fn saves_in_a_burst_replace_the_last_version_and_later_ones_add() {
        let (_dir, history, vault, note) = setup();
        let t0 = 10_000_000;
        history.record(&vault, &note, Some("a"), "b", t0).unwrap();
        history
            .record(&vault, &note, Some("b"), "bc", t0 + 2 * MIN)
            .unwrap();
        history
            .record(&vault, &note, Some("bc"), "bcd", t0 + 4 * MIN)
            .unwrap();
        assert_eq!(
            texts(&history, &vault, &note),
            vec!["bcd", "a"],
            "one burst is one version"
        );

        // More than the window after the last save: a new version.
        history
            .record(
                &vault,
                &note,
                Some("bcd"),
                "later",
                t0 + 4 * MIN + MERGE_WINDOW_MS,
            )
            .unwrap();
        assert_eq!(texts(&history, &vault, &note), vec!["later", "bcd", "a"]);
    }

    #[test]
    fn identical_text_is_not_recorded_twice() {
        let (_dir, history, vault, note) = setup();
        history
            .record(&vault, &note, None, "same", 5_000_000)
            .unwrap();
        history
            .record(&vault, &note, Some("same"), "same", 9_000_000)
            .unwrap();
        assert_eq!(history.list(&vault, &note).len(), 1);
    }

    #[test]
    fn a_change_from_outside_is_kept_as_its_own_version() {
        let (_dir, history, vault, note) = setup();
        let t0 = 20_000_000;
        history.record(&vault, &note, None, "mine", t0).unwrap();
        // A git pull changed the file; the next save sees it as the previous text.
        history
            .record(
                &vault,
                &note,
                Some("from another computer"),
                "mine plus",
                t0 + MIN,
            )
            .unwrap();
        assert_eq!(
            texts(&history, &vault, &note),
            vec!["mine plus", "from another computer", "mine"]
        );
    }

    #[test]
    fn keep_latest_makes_the_next_save_a_new_version() {
        let (_dir, history, vault, note) = setup();
        let t0 = 30_000_000;
        history.record(&vault, &note, None, "one", t0).unwrap();
        history.keep_latest(&vault, &note).unwrap();
        history
            .record(&vault, &note, Some("one"), "two", t0 + MIN)
            .unwrap();
        assert_eq!(texts(&history, &vault, &note), vec!["two", "one"]);
        history.keep_latest(&vault, &note).unwrap();
        history.keep_latest(&vault, &note).unwrap(); // already kept: nothing happens
        assert_eq!(history.list(&vault, &note).len(), 2);
    }

    #[test]
    fn only_the_newest_versions_are_kept() {
        let (_dir, history, vault, note) = setup();
        let mut now = 40_000_000;
        for index in 0..MAX_VERSIONS + 5 {
            now += MERGE_WINDOW_MS;
            history
                .record(&vault, &note, None, &format!("v{index}"), now)
                .unwrap();
        }
        let all = texts(&history, &vault, &note);
        assert_eq!(all.len(), MAX_VERSIONS);
        assert_eq!(all[0], format!("v{}", MAX_VERSIONS + 4));
        assert_eq!(all[MAX_VERSIONS - 1], "v5", "the five oldest are gone");
    }

    #[test]
    fn history_follows_a_moved_note_or_folder_and_dies_with_a_lock() {
        let (_dir, history, vault, note) = setup();
        let sibling = vault.join("Projects").join("Other.md");
        history
            .record(&vault, &note, None, "plan", 50_000_000)
            .unwrap();
        history
            .record(&vault, &sibling, None, "other", 50_000_000)
            .unwrap();

        let renamed = vault.join("Projects").join("Roadmap.md");
        history.moved(&vault, &note, &renamed);
        assert_eq!(texts(&history, &vault, &renamed), vec!["plan"]);
        assert!(history.list(&vault, &note).is_empty());

        // A whole folder moves.
        history.moved(&vault, &vault.join("Projects"), &vault.join("Archive"));
        assert_eq!(
            texts(&history, &vault, &vault.join("Archive").join("Roadmap.md")),
            vec!["plan"]
        );
        assert_eq!(
            texts(&history, &vault, &vault.join("Archive").join("Other.md")),
            vec!["other"]
        );

        history.delete(&vault, &vault.join("Archive").join("Other.md"));
        assert!(
            history
                .list(&vault, &vault.join("Archive").join("Other.md"))
                .is_empty()
        );
        history.delete_vault(&vault);
        assert!(
            history
                .list(&vault, &vault.join("Archive").join("Roadmap.md"))
                .is_empty()
        );
    }

    #[test]
    fn read_refuses_names_that_are_not_versions() {
        let (_dir, history, vault, note) = setup();
        history
            .record(&vault, &note, None, "x", 60_000_000)
            .unwrap();
        assert_eq!(history.read(&vault, &note, "path.txt"), None);
        assert_eq!(history.read(&vault, &note, "../../x.md"), None);
    }

    #[test]
    fn multi_byte_text_round_trips_and_counts_characters() {
        let (_dir, history, vault, note) = setup();
        history
            .record(&vault, &note, None, "日本語 🙂", 70_000_000)
            .unwrap();
        assert_eq!(history.list(&vault, &note)[0].size, 5);
        assert_eq!(texts(&history, &vault, &note), vec!["日本語 🙂"]);
    }

    #[test]
    fn times_are_described_relative_to_today() {
        let now = Local.with_ymd_and_hms(2026, 11, 26, 18, 0, 0).unwrap();
        let ms = |y, m, d, h, min| {
            Local
                .with_ymd_and_hms(y, m, d, h, min, 0)
                .unwrap()
                .timestamp_millis() as u64
        };
        assert_eq!(describe_time(ms(2026, 11, 26, 9, 5), now), "Today 09:05");
        assert_eq!(
            describe_time(ms(2026, 11, 25, 23, 59), now),
            "Yesterday 23:59"
        );
        assert_eq!(
            describe_time(ms(2026, 3, 4, 14, 5), now),
            "4 Mar 2026, 14:05"
        );
    }
}
