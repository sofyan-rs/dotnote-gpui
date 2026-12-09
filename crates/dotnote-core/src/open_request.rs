//! Opening a note or folder from outside the app: Finder's "Open With", a
//! double-click on a `.md` file, or a path given on the command line.
//!
//! The OS hands Dotnote `file://` URLs (macOS) or plain paths (argv). A folder
//! opens as the workspace. A note opens in a tab where it is: it isn't copied
//! or moved into the workspace, and the workspace doesn't change.

use std::path::{Path, PathBuf};

/// Turns what the OS passed in (`file:///Users/me/My%20Note.md` or a plain path)
/// into a path. Other URL schemes (`https:`, …) give `None`.
pub fn path_from_arg(arg: &str) -> Option<PathBuf> {
    let Some(rest) = arg.strip_prefix("file://") else {
        if arg.contains("://") || arg.is_empty() {
            return None;
        }
        return Some(PathBuf::from(arg));
    };
    // `file://localhost/path` and `file:///path` both mean `/path`.
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None; // a file on another host
    }
    let decoded = percent_decode(rest)?;
    // On Windows a file URL looks like `file:///C:/Users/...`: drop the leading `/`.
    let decoded = if decoded.as_bytes().get(2) == Some(&b':') {
        decoded[1..].to_string()
    } else {
        decoded
    };
    Some(PathBuf::from(decoded))
}

/// `real_path` inside the vault, named from `root` (the vault path the app
/// uses), or `None` if it is outside. Both `real_` paths must be canonical
/// (`fs::canonicalize`), so `..`, symlinks and `/tmp` vs `/private/tmp` can't
/// make a vault note look like an outside one.
pub fn within_vault(real_path: &Path, real_root: &Path, root: &Path) -> Option<PathBuf> {
    let relative = real_path.strip_prefix(real_root).ok()?;
    Some(if relative.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(relative)
    })
}

/// Decodes `%20`-style escapes. `None` if an escape is broken or the result
/// isn't UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_urls() {
        assert_eq!(
            path_from_arg("file:///Users/me/My%20Notes/Plan.md"),
            Some(PathBuf::from("/Users/me/My Notes/Plan.md"))
        );
        assert_eq!(
            path_from_arg("file://localhost/tmp/a.md"),
            Some(PathBuf::from("/tmp/a.md"))
        );
    }

    #[test]
    fn decodes_multi_byte_names() {
        // "日記 📝.md", percent-encoded as UTF-8 bytes.
        assert_eq!(
            path_from_arg("file:///n/%E6%97%A5%E8%A8%98%20%F0%9F%93%9D.md"),
            Some(PathBuf::from("/n/日記 📝.md"))
        );
        // Unencoded non-ASCII passes through as is.
        assert_eq!(
            path_from_arg("file:///n/日記.md"),
            Some(PathBuf::from("/n/日記.md"))
        );
    }

    #[test]
    fn windows_file_urls_drop_the_leading_slash() {
        assert_eq!(
            path_from_arg("file:///C:/Notes/a.md"),
            Some(PathBuf::from("C:/Notes/a.md"))
        );
    }

    #[test]
    fn plain_paths_pass_through() {
        assert_eq!(
            path_from_arg("notes/a%20b.md"),
            Some(PathBuf::from("notes/a%20b.md"))
        );
    }

    #[test]
    fn rejects_other_urls_and_broken_escapes() {
        assert_eq!(path_from_arg("https://example.com/a.md"), None);
        assert_eq!(path_from_arg("file://server/share/a.md"), None);
        assert_eq!(path_from_arg("file:///a%2"), None);
        assert_eq!(path_from_arg("file:///a%zz"), None);
        assert_eq!(path_from_arg("file:///a%FF"), None); // not UTF-8
        assert_eq!(path_from_arg(""), None);
    }

    #[test]
    fn within_vault_names_the_note_from_the_vault_path() {
        let note = within_vault(
            Path::new("/private/tmp/vault/日記/a.md"),
            Path::new("/private/tmp/vault"),
            Path::new("/tmp/vault"),
        );
        assert_eq!(
            note,
            Some(Path::new("/tmp/vault").join("日記").join("a.md"))
        );
        assert_eq!(
            within_vault(Path::new("/v"), Path::new("/v"), Path::new("/v")),
            Some(PathBuf::from("/v"))
        );
        // Whole components only: `/vault-old` isn't inside `/vault`.
        assert_eq!(
            within_vault(
                Path::new("/vault-old/a.md"),
                Path::new("/vault"),
                Path::new("/vault")
            ),
            None
        );
    }
}
