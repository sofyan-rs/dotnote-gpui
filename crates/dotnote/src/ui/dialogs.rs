//! Dialogs: pick a workspace folder, confirm moving a file or folder to the
//! trash, and About Dotnote, plus the title row the form dialogs share.
//! (Renaming happens inline in the file tree, see `sidebar/inline_edit.rs`.)

use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    PathPromptOptions, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::platform;
use crate::vault_store::VaultStore;

/// Shows the OS folder picker and opens the chosen folder as the vault.
pub fn pick_vault_folder(vault: Entity<VaultStore>, window: &mut Window, cx: &mut App) {
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Open Workspace".into()),
    });
    window
        .spawn(cx, async move |cx| {
            match answer.await {
                // The user picked a folder.
                Ok(Ok(Some(mut paths))) => {
                    if let Some(path) = paths.pop() {
                        vault.update(cx, |vault, cx| vault.open_vault(path, cx));
                    }
                }
                // The system dialog failed (e.g. no portal on Linux).
                Ok(Err(error)) => {
                    let _ = cx.update(|window, cx| {
                        window.push_notification(
                            format!("Couldn't open the folder picker: {error}"),
                            cx,
                        );
                    });
                }
                // Cancelled.
                _ => {}
            }
        })
        .detach();
}

/// Asks for confirmation, then moves the item to the OS trash.
pub fn confirm_trash(vault: Entity<VaultStore>, path: PathBuf, window: &mut Window, cx: &mut App) {
    let title = format!("Delete “{}”?", display_name(&path));
    let description = if path.is_dir() {
        "The folder and everything in it will be moved to the trash."
    } else {
        "The note will be moved to the trash."
    };

    window.open_alert_dialog(cx, move |alert, _, _| {
        let (vault, path) = (vault.clone(), path.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(description)
            .ok_text(platform::trash_label())
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                vault.update(cx, |vault, cx| vault.trash(&path, cx));
                true
            })
    });
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where the code lives (shown, and opened, by the About box).
const REPO_URL: &str = "https://github.com/sofyan-rs/dotnote-gpui";

/// The About box: name, version, what it is, and a link to the code.
pub fn about(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, cx| {
        let link_color = cx.theme().link;
        let muted = cx.theme().muted_foreground;
        alert
            .title(format!("Dotnote {}", env!("CARGO_PKG_VERSION")))
            .description(
                v_flex()
                    .gap_3()
                    .child(div().text_color(muted).child(
                        "A minimal markdown workspace: open a folder, browse it, edit notes. \
                         Files on disk are the only source of truth.",
                    ))
                    .child(
                        div()
                            .id("about-repo-link")
                            .test_support() // lets UI tests find it
                            .text_color(link_color)
                            .cursor_pointer()
                            .hover(|style| style.underline())
                            .child(REPO_URL.trim_start_matches("https://"))
                            .on_click(|_, _, cx| cx.open_url(REPO_URL)),
                    ),
            )
            .ok_text("OK")
    });
}

/// Top padding of a form dialog, so its title row and close button line up.
pub const DIALOG_TOP: gpui_kit::Pixels = px(8.);

/// The title of a form dialog (Settings, Unlock Notes...): larger than gpui-kit's
/// default, with a line under it across the whole dialog. The row is as tall as the
/// close button, which sits at the dialog's top right, so the two line up: the dialog
/// must use `.pt(DIALOG_TOP)` (the button sits 10px above the padding, at least 8px
/// from the top, and a negative margin would be clipped).
pub fn dialog_title(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    // gpui-kit pads a dialog by 16px; the negative margins let the line reach its edges.
    div()
        .mx(px(-16.))
        .px(px(16.))
        .pb(DIALOG_TOP)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .h(px(24.))
                .flex()
                .items_center()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text.into()),
        )
}

/// A text field for the form dialogs: no focus ring, but the border takes the
/// theme's `ring` color while the field has focus.
pub fn form_input(state: &Entity<InputState>, window: &Window, cx: &App) -> Input {
    use gpui_kit::Focusable as _;
    use gpui_kit::component::FocusableExt as _;
    let focused = state.read(cx).focus_handle(cx).is_focused(window);
    Input::new(state)
        .focus_ring(false)
        .when(focused, |input| input.border_color(cx.theme().ring))
}
