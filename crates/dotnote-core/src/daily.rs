//! Daily notes: one note per day, named `2026-11-26.md`, in a folder of the vault
//! (Obsidian's Daily notes with its default name format, so the same vault works
//! in both, and in Dotnote for Android).
//!
//! The folder and the template note are settings of each vault (`DailySettings`,
//! kept with the vault in `recent_vaults`).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::lock::{is_locked_note, locked_path};
use crate::names::validate_name;
use crate::template;

/// The folder used when none is set.
pub const DEFAULT_FOLDER: &str = "Daily";
/// The text of a new daily note when no template is set.
pub const DEFAULT_TEMPLATE: &str = "# {{title}}\n\n";

/// Where a vault's daily notes go and what they start with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DailySettings {
    /// The folder inside the vault, like `Journal/Daily`; empty for the vault's top folder.
    pub folder: String,
    /// A note inside the vault to start from, like `Templates/Daily.md`. `None`: `DEFAULT_TEMPLATE`.
    pub template: Option<String>,
}

impl Default for DailySettings {
    fn default() -> Self {
        DailySettings {
            folder: DEFAULT_FOLDER.to_string(),
            template: None,
        }
    }
}

/// The day's title and file name without `.md`: `2026-11-26`.
pub fn title(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// The vault-relative folder for a folder setting like `Journal/Daily`: slashes
/// (either way) separate folders, spaces around names are dropped, and an empty
/// setting is the vault's top folder. `None` if a folder name isn't valid
/// (for example `a:b` or `.hidden`).
pub fn folder_path(setting: &str) -> Option<PathBuf> {
    let mut folder = PathBuf::new();
    for name in setting.split(['/', '\\']).map(str::trim) {
        if name.is_empty() {
            continue;
        }
        validate_name(name).ok()?;
        folder.push(name);
    }
    Some(folder)
}

/// Where the note for `date` is: the plain note, or its locked `.md.age` twin
/// if only that exists.
pub fn note_path(root: &Path, folder: &Path, date: NaiveDate) -> PathBuf {
    let plain = root.join(folder).join(format!("{}.md", title(date)));
    let locked = locked_path(&plain);
    if !plain.exists() && locked.exists() {
        locked
    } else {
        plain
    }
}

/// The text of the template note named by `settings`, or `None` when none is set
/// or it can't be used (missing, locked, not text, or leaving the vault).
pub fn read_template(root: &Path, settings: &DailySettings) -> Option<String> {
    let relative = folder_path(settings.template.as_deref()?)?;
    let path = root.join(relative);
    if is_locked_note(&path) || !path.starts_with(root) {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// Today's note: the one that exists, or a new one (and its folders) filled from
/// `template` (`DEFAULT_TEMPLATE` if `None`). Returns its path and whether it was
/// just created. A folder setting that isn't valid falls back to `DEFAULT_FOLDER`.
pub fn open_or_create(
    root: &Path,
    settings: &DailySettings,
    now: NaiveDateTime,
    template: Option<&str>,
) -> Result<(PathBuf, bool)> {
    let folder = folder_path(&settings.folder).unwrap_or_else(|| PathBuf::from(DEFAULT_FOLDER));
    let date = now.date();
    let path = note_path(root, &folder, date);
    if path.exists() {
        return Ok((path, false));
    }
    fs::create_dir_all(root.join(&folder))?;
    let text = template::render(template.unwrap_or(DEFAULT_TEMPLATE), &title(date), now);
    // `create_new` fails instead of overwriting if the note appeared in the meantime
    // (for example through a sync).
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok((path, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_setting_is_split_trimmed_and_checked() {
        assert_eq!(
            folder_path("Journal/Daily"),
            Some(PathBuf::from("Journal").join("Daily"))
        );
        assert_eq!(
            folder_path(" Journal \\ Daily/ "),
            Some(PathBuf::from("Journal").join("Daily"))
        );
        assert_eq!(folder_path(""), Some(PathBuf::new()));
        assert_eq!(folder_path("a:b"), None);
        assert_eq!(folder_path("ok/.hidden"), None);
        assert_eq!(
            folder_path("日本語/🙂"),
            Some(PathBuf::from("日本語").join("🙂"))
        );
    }

    #[test]
    fn title_is_iso() {
        assert_eq!(
            title(NaiveDate::from_ymd_opt(2026, 3, 4).unwrap()),
            "2026-03-04"
        );
    }
}
