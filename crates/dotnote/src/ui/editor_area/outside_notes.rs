//! Tabs of notes opened from outside the vault (Finder, a drop, the command
//! line): watching their folders so they follow changes made elsewhere, and
//! finding an open tab for a file named another way.
//!
//! The vault watcher only covers the vault, so these notes get their own: one
//! OS watcher for all their folders (not subfolders), rebuilt when that set of
//! folders changes. On a change, a deleted note loses its tab and the others
//! show the text on disk (unless they have unsaved typing).

use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::{Context, Window};

use super::EditorArea;
use crate::watcher;

impl EditorArea {
    /// The open tab for the file at `path`, if any, even when the tab names it
    /// another way (`..`, a symlink). Opening it again would give one file two
    /// editors, each saving over the other. A few `stat` calls.
    pub fn open_tab_for(&self, path: &Path) -> Option<PathBuf> {
        let real = fs::canonicalize(path).ok()?;
        self.tabs
            .tabs()
            .iter()
            .map(|tab| &tab.path)
            .find(|tab| fs::canonicalize(tab).is_ok_and(|tab| tab == real))
            .cloned()
    }

    /// The folders of the open notes that are outside the vault, sorted.
    fn outside_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .map(|tab| tab.path.as_path())
            .filter(|path| !self.is_in_vault(path))
            .filter_map(|path| path.parent().map(Path::to_path_buf))
            .collect();
        folders.sort();
        folders.dedup();
        folders
    }

    fn is_in_vault(&self, path: &Path) -> bool {
        self.root
            .as_deref()
            .is_some_and(|root| path.starts_with(root))
    }

    /// Watches the folders of outside notes; called after every tab change.
    /// Only restarts the OS watcher when the set of folders changed.
    pub(super) fn watch_outside_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folders = self.outside_folders();
        if folders == self.watched_folders {
            return;
        }
        self.watched_folders = folders.clone();
        self.outside_watcher = None; // dropping it stops the old OS watcher
        if folders.is_empty() || !self.live_sync {
            return;
        }
        let area = cx.entity().downgrade();
        let window = window.window_handle();
        self.outside_watcher = watcher::watch_folders(
            &folders,
            move |cx| {
                // Both may be gone by now (window closed); then there is nothing to do.
                let _ = window.update(cx, |_, window, cx| {
                    area.update(cx, |area, cx| area.outside_notes_changed(window, cx))
                });
            },
            cx,
        );
    }

    /// Something changed in an outside note's folder.
    /// Called by the folder watcher; UI tests call it directly (they run without one).
    pub fn outside_notes_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let outside: Vec<PathBuf> = self
            .tabs
            .tabs()
            .iter()
            .map(|tab| tab.path.clone())
            .filter(|path| !self.is_in_vault(path))
            .collect();
        // Deleted or renamed elsewhere: close the tab without saving, since
        // writing the note would bring it back.
        let gone: Vec<PathBuf> = outside.iter().filter(|p| !p.exists()).cloned().collect();
        if !gone.is_empty() {
            for path in self.tabs.close_where(|_, tab| gone.contains(&tab.path)) {
                self.forget_pane(&path);
            }
            self.after_tabs_changed(window, cx);
        }
        self.reload_from_disk(&outside, window, cx);
    }
}
