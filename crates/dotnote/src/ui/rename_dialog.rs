//! The "Rename Note" dialog, for a note opened from outside the vault (Finder,
//! a drop). Notes in the vault are renamed in the tree instead; this one has no
//! row there. The file is renamed where it is, and its tab follows it.

use std::path::PathBuf;

use dotnote_core::paths::rename_selection;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::actions::{FORM, SubmitForm};
use crate::ui::dialogs::{DIALOG_TOP, dialog_title, form_input};
use crate::vault_store::VaultStore;

/// Opens the dialog with the current name filled in, the part before `.md` selected.
pub fn open(path: PathBuf, vault: Entity<VaultStore>, window: &mut Window, cx: &mut App) {
    let form = cx.new(|cx| RenameForm::new(path, vault, window, cx));
    let content = form.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .w(px(420.))
            .pt(DIALOG_TOP)
            .title(dialog_title("Rename Note", cx))
            .child(content.clone())
    });
    form.update(cx, |form, cx| {
        form.name.update(cx, |input, cx| input.focus(window, cx))
    });
}

struct RenameForm {
    path: PathBuf,
    vault: Entity<VaultStore>,
    name: Entity<InputState>,
    error: Option<String>,
}

impl RenameForm {
    fn new(
        path: PathBuf,
        vault: Entity<VaultStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let current = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let selection = rename_selection(&current, false);
        let name = cx.new(|cx| InputState::new(window, cx).default_value(current));
        name.update(cx, |input, cx| input.set_selected_range(selection, cx));
        RenameForm {
            path,
            vault,
            name,
            error: None,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        let unchanged = self.path.file_name().and_then(|n| n.to_str()) == Some(name.as_str());
        if name.is_empty() || unchanged {
            window.close_dialog(cx);
            return;
        }
        // Checks the name (`names::validate_name`) and renames through `fs_ops`;
        // the open tab follows the new path like a rename in the tree.
        let path = self.path.clone();
        let result = self
            .vault
            .update(cx, |vault, cx| vault.rename(&path, &name, cx));
        match result {
            Ok(()) => window.close_dialog(cx),
            Err(message) => {
                self.error = Some(message);
                cx.notify();
            }
        }
    }
}

impl Render for RenameForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let folder = self
            .path
            .parent()
            .map(|folder| folder.display().to_string())
            .unwrap_or_default();
        v_flex()
            // Enter submits (see `actions::FORM`).
            .key_context(FORM)
            .on_action(cx.listener(|form, _: &SubmitForm, window, cx| form.submit(window, cx)))
            .gap_3()
            .child(div().text_sm().text_color(muted).child(format!(
                "This note isn't in the workspace. It stays in {folder}."
            )))
            .child(form_input(&self.name, window, cx))
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(danger).child(error))
            })
            .child(
                h_flex().justify_end().child(
                    Button::new("rename-note-submit")
                        .primary()
                        .label("Rename")
                        .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                ),
            )
    }
}
