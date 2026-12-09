//! One Dotnote at a time (Windows, Linux): a second launch hands its paths to
//! the running app instead of opening another window. macOS does this itself.
//!
//! The running app listens on a localhost port, written to `instance.port` in
//! the config folder. A new launch connects, sends `HELLO`, then one absolute
//! path per line, and closes its side. The running app answers `ACK`, so a
//! stale port file (or a port now used by another program) is noticed.

use std::path::{Path, PathBuf};

/// First line of a hand-off message.
pub const HELLO: &str = "dotnote-open-v1";
/// The running app's answer once it has the paths.
pub const ACK: &str = "dotnote-ok";
/// Where the running app writes its port, next to `settings.json`.
pub const PORT_FILE: &str = "instance.port";

/// The message a new launch sends. Paths with a line break can't be sent
/// (no real note has one) and are left out.
pub fn encode(paths: &[PathBuf]) -> String {
    let mut message = format!("{HELLO}\n");
    for path in paths {
        let text = path.to_string_lossy();
        if !text.contains(['\n', '\r']) {
            message.push_str(&text);
            message.push('\n');
        }
    }
    message
}

/// The paths in a hand-off message, or `None` if it isn't one.
pub fn decode(message: &str) -> Option<Vec<PathBuf>> {
    let mut lines = message.lines();
    if lines.next()?.trim_end() != HELLO {
        return None;
    }
    Some(
        lines
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
}

/// The port in `instance.port`'s text, if valid.
pub fn parse_port(text: &str) -> Option<u16> {
    text.trim().parse().ok().filter(|port| *port != 0)
}

/// `instance.port` in the folder that holds `settings.json`.
pub fn port_file(settings_file: &Path) -> Option<PathBuf> {
    Some(settings_file.parent()?.join(PORT_FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_paths_with_spaces_and_multi_byte_names() {
        let paths = vec![
            PathBuf::from("/notes/My Plan.md"),
            PathBuf::from("/notes/日記 📝.md"),
        ];
        assert_eq!(decode(&encode(&paths)), Some(paths));
    }

    #[test]
    fn an_empty_launch_is_still_a_hand_off() {
        // A plain second launch just brings the running window forward.
        assert_eq!(decode(&encode(&[])), Some(vec![]));
    }

    #[test]
    fn handles_windows_line_endings() {
        assert_eq!(
            decode("dotnote-open-v1\r\nC:\\notes\\a.md\r\n"),
            Some(vec![PathBuf::from("C:\\notes\\a.md")])
        );
    }

    #[test]
    fn skips_paths_with_line_breaks() {
        let paths = vec![PathBuf::from("/a\nb.md"), PathBuf::from("/c.md")];
        assert_eq!(decode(&encode(&paths)), Some(vec![PathBuf::from("/c.md")]));
    }

    #[test]
    fn rejects_other_messages() {
        assert_eq!(decode("GET / HTTP/1.1\r\n"), None);
        assert_eq!(decode(""), None);
    }

    #[test]
    fn parses_ports() {
        assert_eq!(parse_port("51234\n"), Some(51234));
        assert_eq!(parse_port("0"), None);
        assert_eq!(parse_port("x"), None);
        assert_eq!(parse_port("70000"), None);
    }
}
