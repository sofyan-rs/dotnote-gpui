//! Opens notes and folders handed to Dotnote from outside: Finder's
//! "Open With" (or a double-click on a `.md` file), a drop from Finder /
//! Explorer, or paths on the command line.
//!
//! - A folder opens as the workspace.
//! - A note inside the open workspace opens like a click in the tree.
//! - Any other note opens in a tab where it is. It isn't copied or moved into
//!   the workspace, and the workspace doesn't change.

use std::fs;
use std::path::{Path, PathBuf};

use dotnote_core::lock::is_locked_note;
use dotnote_core::node::is_markdown;
use dotnote_core::open_request::within_vault;
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{AnyWindowHandle, App, Entity, Window};

use crate::ui::editor_area::EditorArea;
use crate::ui::workspace::Workspace;
use crate::vault_store::VaultStore;

/// Paths the OS asks Dotnote to open. The OS callback has no `App` to work
/// with, so it sends them down this channel and `listen` handles them.
pub fn channel() -> (
    UnboundedSender<Vec<PathBuf>>,
    UnboundedReceiver<Vec<PathBuf>>,
) {
    unbounded()
}

/// The notes or folders given on the command line (`dotnote Plan.md`).
/// Arguments that aren't existing paths (e.g. macOS's `-psn_…`) are skipped.
pub fn from_command_line() -> Vec<PathBuf> {
    std::env::args()
        .skip(1)
        .filter_map(|arg| dotnote_core::open_request::path_from_arg(&arg))
        .filter(|path| path.exists())
        .filter_map(|path| std::path::absolute(&path).ok())
        .collect()
}

/// Opens each batch of paths in the main window as it arrives.
pub fn listen(
    mut requests: UnboundedReceiver<Vec<PathBuf>>,
    window: AnyWindowHandle,
    workspace: Entity<Workspace>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Some(paths) = requests.next().await {
            let opened = window.update(cx, |_, window, cx| {
                workspace.update(cx, |workspace, cx| workspace.open_paths(paths, window, cx));
                window.activate_window();
            });
            if opened.is_err() {
                break; // the window is gone (the app is quitting)
            }
        }
    })
    .detach();
}

/// Opens `paths` in the workspace's vault and tabs (see the module comment).
pub fn open(
    paths: Vec<PathBuf>,
    vault: &Entity<VaultStore>,
    editor_area: &Entity<EditorArea>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut skipped = Vec::new();
    for path in paths {
        // The same file can be named in several ways (`..`, symlinks, `/tmp` vs
        // `/private/tmp`). Compare the real paths, so a vault note never opens
        // a second time as an "outside" tab: two editors saving one file would
        // overwrite each other. A few `stat` calls: cheap on the UI thread.
        let root = vault.read(cx).root().map(Path::to_path_buf);
        let in_vault = root.as_deref().and_then(|root| {
            let real_root = fs::canonicalize(root).ok()?;
            let real_path = fs::canonicalize(&path).ok()?;
            within_vault(&real_path, &real_root, root)
        });
        if path.is_dir() {
            if in_vault.as_deref() != root.as_deref() {
                vault.update(cx, |vault, cx| vault.open_recent(path, cx));
            }
        } else if !(is_markdown(&path) || is_locked_note(&path)) || !path.is_file() {
            if let Some(name) = path.file_name() {
                skipped.push(name.to_string_lossy().into_owned());
            }
        } else if let Some(note) = in_vault {
            vault.update(cx, |vault, cx| vault.open_note(note, cx));
        } else {
            // Already open under another name (a symlink, `..`): use that tab.
            let path = editor_area.read(cx).open_tab_for(&path).unwrap_or(path);
            editor_area.update(cx, |area, cx| area.open(path, false, window, cx));
        }
    }
    if !skipped.is_empty() {
        window.push_notification(
            format!(
                "Dotnote opens only markdown notes, so “{}” wasn't opened.",
                skipped.join("”, “")
            ),
            cx,
        );
    }
}
