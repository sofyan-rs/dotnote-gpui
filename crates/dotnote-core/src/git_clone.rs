//! Cloning a git repository (e.g. a GitHub repo of notes) into a new folder, to
//! open it as a workspace. Runs the installed `git`, like `git.rs`, so signing
//! in is whatever git already uses. Blocks while git runs: call it from a
//! background thread.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, Result};
use crate::git::run;
use crate::names::validate_name;

/// The folder name a repository address suggests: `git@github.com:you/notes.git`,
/// `https://github.com/you/notes/` and `/srv/git/notes.git` all give `notes`.
/// `None` if the address has no usable last part.
pub fn repo_name(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches(['/', '\\']);
    // `https://host` alone has no repository in it, and its last part would be the host.
    if let Some((_, rest)) = url.split_once("://")
        && !rest.contains('/')
    {
        return None;
    }
    let url = url.strip_suffix(".git").unwrap_or(url);
    let name = url.rsplit(['/', '\\', ':']).next()?.trim();
    (validate_name(name).is_ok()).then(|| name.to_string())
}

/// Where a clone is saved the first time: the Documents folder, else the home folder.
pub fn default_folder() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Clones `url` into `parent/name` and returns that folder. Refuses a `name` that
/// isn't a valid file name, a missing `parent`, and a destination that already has
/// something in it (an empty folder is fine, git fills it).
pub fn clone_repo(url: &str, parent: &Path, name: &str) -> Result<PathBuf> {
    let url = url.trim();
    if url.is_empty() {
        return Err(CoreError::Git(
            "Enter the address of a git repository.".into(),
        ));
    }
    if let Err(error) = validate_name(name) {
        return Err(CoreError::Git(format!(
            "The folder name isn't valid: {error}."
        )));
    }
    if !parent.is_dir() {
        return Err(CoreError::Git(
            "The folder to save in doesn't exist. Choose another one.".into(),
        ));
    }
    let destination = parent.join(name);
    if destination.exists() && !is_empty_folder(&destination) {
        return Err(CoreError::Git(format!(
            "“{name}” already exists in that folder. Choose another folder or name."
        )));
    }
    // `--` so an address can never be read as an option.
    run(parent, &["clone", "--", url, name])?;
    Ok(destination)
}

fn is_empty_folder(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_last_part_of_the_address() {
        assert_eq!(
            repo_name("git@github.com:you/notes.git").as_deref(),
            Some("notes")
        );
        assert_eq!(
            repo_name("https://github.com/you/My Notes.git").as_deref(),
            Some("My Notes")
        );
        assert_eq!(
            repo_name("https://github.com/you/notes/").as_deref(),
            Some("notes")
        );
        assert_eq!(
            repo_name("  /srv/git/notes.git  ").as_deref(),
            Some("notes")
        );
        assert_eq!(repo_name(r"C:\repos\notes.git").as_deref(), Some("notes"));
        assert_eq!(repo_name("git@host:notes").as_deref(), Some("notes"));
        assert_eq!(
            repo_name("https://github.com/you/日本語.git").as_deref(),
            Some("日本語")
        );
    }

    #[test]
    fn addresses_without_a_usable_name_give_none() {
        assert_eq!(repo_name(""), None);
        assert_eq!(repo_name("   "), None);
        assert_eq!(repo_name("https://github.com/"), None);
        assert_eq!(repo_name("https://github.com/you/.git"), None);
    }

    #[test]
    fn clone_refuses_bad_input_before_running_git() {
        let dir = tempfile::tempdir().unwrap();
        assert!(clone_repo("  ", dir.path(), "notes").is_err());
        assert!(clone_repo("x", dir.path(), "a/b").is_err());
        assert!(clone_repo("x", &dir.path().join("missing"), "notes").is_err());
        fs::create_dir(dir.path().join("taken")).unwrap();
        fs::write(dir.path().join("taken").join("a.md"), "x").unwrap();
        let error = clone_repo("x", dir.path(), "taken")
            .unwrap_err()
            .to_string();
        assert!(error.contains("already exists"), "{error}");
    }
}
