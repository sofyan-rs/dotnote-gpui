//! Opening today's note (File > Today's Note, `secondary-shift-d`): the note of
//! the day in the vault's daily folder, created from the vault's template the
//! first time. The rules live in `dotnote_core::daily`.

use gpui_kit::{App, Entity};

use dotnote_core::daily;

use crate::settings_store::SettingsStore;
use crate::vault_store::{VaultEvent, VaultStore};

/// Opens today's note of the open vault, creating it if needed. A new note opens
/// ready to type; an existing one just opens. Does nothing if no vault is open.
pub fn open_today(vault: &Entity<VaultStore>, cx: &mut App) {
    let Some(root) = vault.read(cx).root().map(std::path::Path::to_path_buf) else {
        return;
    };
    let settings = SettingsStore::get(cx).recent_vaults.daily(&root);
    let template = daily::read_template(&root, &settings);
    let now = chrono::Local::now().naive_local();
    // Creating one small file is quick, so it stays on the UI thread like new notes in the tree.
    match daily::open_or_create(&root, &settings, now, template.as_deref()) {
        Ok((path, true)) => vault.update(cx, |vault, cx| vault.note_created(path, cx)),
        Ok((path, false)) => vault.update(cx, |vault, cx| vault.open_note(path, cx)),
        Err(error) => vault.update(cx, |_, cx| {
            cx.emit(VaultEvent::Error(format!(
                "Couldn't open today's note: {error}"
            )))
        }),
    }
}
