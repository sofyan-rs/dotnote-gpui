//! File > Export as PDF…: writes the active note as a printable HTML page to a
//! temp folder and opens it in the browser, whose print dialog saves the PDF.
//! The page is built by `dotnote_core::export`.

use std::path::{Path, PathBuf};

use dotnote_core::{export, fs_ops, lock};
use gpui_kit::{App, AppContext as _, Entity};

use crate::vault_store::{VaultEvent, VaultStore};

/// Exports the note at `path` with its current `text`. A locked note is refused:
/// the page would leave its text unencrypted in a temp folder.
pub fn export_pdf(vault: &Entity<VaultStore>, path: PathBuf, text: String, cx: &mut App) {
    if lock::is_locked_note(&path) {
        report(
            vault,
            "Locked notes can't be exported: the page would be unencrypted.",
            cx,
        );
        return;
    }
    let vault = vault.clone();
    cx.spawn(async move |cx| {
        // Drawing formulas and reading images can take a moment: not on the UI thread.
        let result = cx
            .background_spawn(async move { write_page(&path, &text) })
            .await;
        let outcome = result.and_then(|page| {
            opener::open(&page).map_err(|error| format!("Couldn't open the browser: {error}"))
        });
        if let Err(message) = outcome {
            cx.update(|cx| report(&vault, &message, cx));
        }
    })
    .detach();
}

/// Builds the page and saves it as `<temp>/dotnote-export/<note name>.html`.
fn write_page(path: &Path, text: &str) -> Result<PathBuf, String> {
    let title = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Note".into());
    let dir = path.parent().unwrap_or(Path::new("."));
    let html = export::note_html(&title, text, dir);
    let page = std::env::temp_dir()
        .join("dotnote-export")
        .join(format!("{title}.html"));
    if let Some(parent) = page.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Couldn't prepare the export: {error}"))?;
    }
    fs_ops::atomic_write(&page, html.as_bytes())
        .map_err(|error| format!("Couldn't write the export: {error}"))?;
    Ok(page)
}

fn report(vault: &Entity<VaultStore>, message: &str, cx: &mut App) {
    vault.update(cx, |_, cx| cx.emit(VaultEvent::Error(message.to_string())));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_written_next_to_the_temp_folder_with_the_note_name() {
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("Trip plan.md");
        let page = write_page(&note, "# Trip\n\n$x^2$").unwrap();
        assert!(page.ends_with("dotnote-export/Trip plan.html"));
        let html = std::fs::read_to_string(&page).unwrap();
        assert!(html.contains("<h1>Trip</h1>") && html.contains("<svg"));
    }
}
