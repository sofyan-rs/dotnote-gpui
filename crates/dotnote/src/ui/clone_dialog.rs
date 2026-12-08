//! The Clone from Git dialog: the repository address and the folder to save it
//! in (typed, or picked with the system folder picker). A good clone is opened as
//! the workspace, with git sync turned on if the box is ticked.

use std::path::PathBuf;

use dotnote_core::git_clone;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, Render, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::actions::{FORM, SubmitForm};
use crate::settings_store::SettingsStore;
use crate::ui::dialogs::{DIALOG_TOP, dialog_title, form_input};
use crate::vault_store::VaultStore;

/// Opens the dialog. A good clone becomes the open workspace of `vault`.
pub fn open(vault: Entity<VaultStore>, window: &mut Window, cx: &mut App) {
    let form = cx.new(|cx| CloneForm::new(vault, window, cx));
    let content = form.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .w(px(480.))
            .pt(DIALOG_TOP)
            .title(dialog_title("Clone from Git", cx))
            .child(content.clone())
    });
    form.update(cx, |form, cx| {
        form.url.update(cx, |input, cx| input.focus(window, cx))
    });
}

struct CloneForm {
    vault: Entity<VaultStore>,
    url: Entity<InputState>,
    folder: Entity<InputState>,
    /// Turn git sync on for the new workspace.
    sync: bool,
    error: Option<String>,
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl CloneForm {
    fn new(vault: Entity<VaultStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The folder of the last clone, if it's still there.
        let folder = SettingsStore::get(cx)
            .clone_folder
            .clone()
            .filter(|folder| folder.is_dir())
            .unwrap_or_else(git_clone::default_folder);
        let url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("git@github.com:you/notes.git  or  https://github.com/you/notes.git")
        });
        let folder = cx.new(|cx| {
            InputState::new(window, cx).default_value(folder.to_string_lossy().into_owned())
        });
        // Typing updates the "will be cloned into" line and drops an old error.
        let subscriptions = [&url, &folder]
            .map(|input| {
                cx.subscribe(input, |form, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        form.error = None;
                        cx.notify();
                    }
                })
            })
            .into();
        CloneForm {
            vault,
            url,
            folder,
            sync: true,
            error: None,
            busy: false,
            _subscriptions: subscriptions,
        }
    }

    /// Where the clone would end up, if the address and folder are filled in.
    fn destination(&self, cx: &App) -> Option<PathBuf> {
        let name = git_clone::repo_name(self.url.read(cx).value().as_ref())?;
        let folder = self.folder.read(cx).value().trim().to_string();
        (!folder.is_empty()).then(|| PathBuf::from(folder).join(name))
    }

    /// The system folder picker; the chosen folder goes into the field.
    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
        });
        cx.spawn_in(window, async move |form, cx| {
            let result = answer.await;
            let _ = form.update_in(cx, |form, window, cx| match result {
                Ok(Ok(Some(mut paths))) => {
                    if let Some(path) = paths.pop() {
                        let text = path.to_string_lossy().into_owned();
                        form.folder
                            .update(cx, |input, cx| input.set_value(text, window, cx));
                    }
                }
                Ok(Err(error)) => {
                    form.error = Some(format!("Couldn't open the folder picker: {error}"));
                    cx.notify();
                }
                _ => {} // cancelled
            });
        })
        .detach();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let address = self.url.read(cx).value().trim().to_string();
        let parent = PathBuf::from(self.folder.read(cx).value().trim());
        let Some(name) = git_clone::repo_name(&address) else {
            self.error = Some("Enter the address of a git repository.".into());
            cx.notify();
            return;
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        let (clone_parent, clone_address) = (parent.clone(), address);
        cx.spawn_in(window, async move |form, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    git_clone::clone_repo(&clone_address, &clone_parent, &name)
                        .map_err(|error| error.to_string())
                })
                .await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.busy = false;
                match result {
                    Ok(destination) => form.opened(destination, parent, window, cx),
                    Err(message) => form.error = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The clone worked: remember the folder, maybe turn sync on, open it.
    fn opened(
        &mut self,
        destination: PathBuf,
        parent: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sync = self.sync;
        let synced = destination.clone();
        SettingsStore::update(cx, move |settings| {
            settings.clone_folder = Some(parent);
            if sync && !settings.synced_vaults.contains(&synced) {
                settings.synced_vaults.push(synced);
            }
        });
        self.vault
            .update(cx, |vault, cx| vault.open_vault(destination, cx));
        window.close_dialog(cx);
    }
}

impl Render for CloneForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let label = |text: &'static str| div().text_sm().child(text);
        let destination = self.destination(cx);
        v_flex()
            // Enter in either field clones (see `actions::FORM`).
            .key_context(FORM)
            .on_action(cx.listener(|form, _: &SubmitForm, window, cx| form.submit(window, cx)))
            .gap_3()
            .child(div().text_sm().text_color(muted).child(
                "Download a repository (like a GitHub repo of notes) into a new folder and \
                 open it as your workspace. Dotnote uses the git installed on this computer.",
            ))
            .child(
                v_flex()
                    .gap_1p5()
                    .child(label("Repository address"))
                    .child(form_input(&self.url, window, cx)),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(label("Save in"))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(form_input(&self.folder, window, cx)))
                            .child(Button::new("clone-choose-folder").label("Choose").on_click(
                                cx.listener(|form, _, window, cx| form.choose_folder(window, cx)),
                            )),
                    )
                    .when_some(destination, |column, destination| {
                        column.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("Will be cloned into {}", destination.display())),
                        )
                    }),
            )
            .child(
                Checkbox::new("clone-sync")
                    .label("Keep it synced with git")
                    .checked(self.sync)
                    .on_click(cx.listener(|form, checked: &bool, _, cx| {
                        form.sync = *checked;
                        cx.notify();
                    })),
            )
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(danger).child(error))
            })
            .child(
                h_flex().justify_end().child(
                    Button::new("clone-submit")
                        .primary()
                        .loading(self.busy)
                        .label("Clone")
                        .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                ),
            )
    }
}
