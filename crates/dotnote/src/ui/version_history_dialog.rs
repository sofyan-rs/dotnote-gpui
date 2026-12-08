//! The Version History dialog (File › Version History…): the earlier texts of the
//! open note, newest first. Click one to read it, Restore to put it back. Restoring
//! first keeps the current text as a version, so a restore can be undone from here.
//! The rules are in `dotnote_core::history`.

use crate::ui::dialogs::{DIALOG_TOP, dialog_title};
use std::path::PathBuf;

use chrono::Local;
use dotnote_core::history::{NoteHistory, Version, describe_time};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, WeakEntity, Window,
    div, prelude::FluentBuilder as _, px,
};

use crate::history_store::HistoryStore;
use crate::ui::editor::EditorPane;

/// How much of a version the preview shows (a huge note would slow the dialog down).
const PREVIEW_CHARS: usize = 20_000;

/// Opens the dialog for the note in `pane`. Does nothing without a history folder.
pub fn open(
    vault_root: PathBuf,
    pane: Entity<EditorPane>,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let Some(history) = HistoryStore::get(cx) else {
        window.push_notification("Version history isn't available on this computer.", cx);
        return;
    };
    // Save what's typed so far, so the newest version is the text on screen.
    pane.update(cx, |pane, cx| pane.save_now(cx));
    let path = pane.read(cx).path().to_path_buf();
    let content = cx.new(|cx| VersionHistory::new(history, vault_root, path, pane.downgrade(), cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .w(px(660.))
            .pt(DIALOG_TOP)
            .title(dialog_title("Version History", cx))
            .child(content.clone())
    });
}

struct VersionHistory {
    history: NoteHistory,
    vault_root: PathBuf,
    path: PathBuf,
    pane: WeakEntity<EditorPane>,
    /// `None` while the list is being read.
    versions: Option<Vec<Version>>,
    selected: Option<usize>,
    /// The text of the selected version.
    preview: String,
}

impl VersionHistory {
    fn new(
        history: NoteHistory,
        vault_root: PathBuf,
        path: PathBuf,
        pane: WeakEntity<EditorPane>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Reading the list touches the disk, so it happens on a background thread. The
        // save above is recorded on one too; the history's lock puts them in order.
        let (task_history, task_vault, task_path) =
            (history.clone(), vault_root.clone(), path.clone());
        cx.spawn(async move |this, cx| {
            let versions = cx
                .background_executor()
                .spawn(async move { task_history.list(&task_vault, &task_path) })
                .await;
            // `update` fails only if the dialog was closed; then there's nothing to do.
            let _ = this.update(cx, |dialog, cx| {
                dialog.versions = Some(versions);
                dialog.select(0, cx);
            });
        })
        .detach();
        VersionHistory {
            history,
            vault_root,
            path,
            pane,
            versions: None,
            selected: None,
            preview: String::new(),
        }
    }

    /// Shows the text of the version at `index` (notes are small, so it's read right here).
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(version) = self.versions.as_ref().and_then(|all| all.get(index)) else {
            return;
        };
        let text = self
            .history
            .read(&self.vault_root, &self.path, &version.id)
            .unwrap_or_default();
        self.preview = text.chars().take(PREVIEW_CHARS).collect();
        self.selected = Some(index);
        cx.notify();
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(version) = self
            .selected
            .and_then(|index| self.versions.as_ref()?.get(index))
        else {
            return;
        };
        let Some(text) = self.history.read(&self.vault_root, &self.path, &version.id) else {
            window.push_notification("That version is gone.", cx);
            return;
        };
        let Some(pane) = self.pane.upgrade() else {
            return;
        };
        // The text now on screen stays as its own version, so the restore can be undone.
        if let Err(error) = self.history.keep_latest(&self.vault_root, &self.path) {
            window.push_notification(format!("Couldn't keep the current text: {error}"), cx);
            return;
        }
        pane.update(cx, |pane, cx| pane.restore_text(&text, window, cx));
        window.close_dialog(cx);
    }
}

impl Render for VersionHistory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, selected_bg, hover_bg) = (
            theme.muted_foreground,
            theme.border,
            theme.list_active,
            theme.list_hover,
        );
        let now = Local::now();

        let Some(versions) = &self.versions else {
            return div()
                .py_6()
                .text_sm()
                .text_color(muted)
                .child("Loading…")
                .into_any_element();
        };
        if versions.is_empty() {
            return div()
                .py_6()
                .text_sm()
                .text_color(muted)
                .child("No earlier versions yet. They appear as you edit this note.")
                .into_any_element();
        }

        let rows = versions.iter().enumerate().map(|(index, version)| {
            let is_selected = self.selected == Some(index);
            let label = if index == 0 {
                format!("{} · latest", describe_time(version.time_ms, now))
            } else {
                describe_time(version.time_ms, now)
            };
            div()
                .id(("version", index))
                .test_support() // lets UI tests click it
                .px_2()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .when(is_selected, |row| row.bg(selected_bg))
                .when(!is_selected, |row| row.hover(|row| row.bg(hover_bg)))
                .child(div().text_sm().child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{} characters", version.size)),
                )
                .on_click(cx.listener(move |dialog, _, _, cx| dialog.select(index, cx)))
        });

        let restore = Button::new("version-restore")
            .primary()
            .label("Restore This Version")
            .on_click(cx.listener(|dialog, _, window, cx| dialog.restore(window, cx)));

        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .h(px(340.))
                    .gap_3()
                    .child(
                        v_flex()
                            .id("version-list")
                            .w(px(210.))
                            .flex_none()
                            .h_full()
                            .overflow_y_scroll()
                            .gap_0p5()
                            .children(rows),
                    )
                    .child(
                        div()
                            .id("version-preview")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .p_3()
                            .rounded_md()
                            .border_1()
                            .border_color(border)
                            .text_sm()
                            .whitespace_normal()
                            .child(self.preview.clone()),
                    ),
            )
            .child(h_flex().justify_end().child(restore))
            .into_any_element()
    }
}
