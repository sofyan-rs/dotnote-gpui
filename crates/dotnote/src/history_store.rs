//! App-wide access to the note version history (`dotnote_core::history`), stored
//! as a GPUI global. `HistoryStore::get(cx)` is `None` when there is no data
//! folder (or in UI tests that don't turn history on): then nothing is recorded.

use dotnote_core::history::NoteHistory;
use gpui_kit::{App, Global};

pub struct HistoryStore(Option<NoteHistory>);

impl Global for HistoryStore {}

impl HistoryStore {
    /// Sets up the history in the OS data folder. Call once at startup.
    pub fn init(cx: &mut App) {
        cx.set_global(HistoryStore(
            NoteHistory::default_root().map(NoteHistory::new),
        ));
    }

    /// A history kept in `root`. For tests.
    #[cfg(test)]
    pub fn init_at(cx: &mut App, root: std::path::PathBuf) {
        cx.set_global(HistoryStore(Some(NoteHistory::new(root))));
    }

    /// The history (a cheap clone, so it can go to a background thread).
    pub fn get(cx: &App) -> Option<NoteHistory> {
        cx.try_global::<HistoryStore>()?.0.clone()
    }
}

/// Milliseconds since 1970, the clock history versions are stamped with.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
