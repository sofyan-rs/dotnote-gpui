//! The vault password dialog: unlocks locked notes, or sets the vault password
//! the first time a note is locked.

use crate::ui::dialogs::{DIALOG_TOP, dialog_title, form_input};
use dotnote_core::lock::MIN_PASSWORD_LEN;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::actions::{FORM, SubmitForm};
use crate::biometric::Failure;
use crate::platform;
use crate::vault_lock::VaultLock;

/// Runs after a successful unlock (e.g. "now lock this note").
pub type AfterUnlock = Box<dyn FnOnce(&mut Window, &mut App)>;

/// Opens the dialog. `then` runs once the vault is unlocked.
pub fn open(
    vault_lock: Entity<VaultLock>,
    then: Option<AfterUnlock>,
    window: &mut Window,
    cx: &mut App,
) {
    if vault_lock.read(cx).is_unlocked() {
        if let Some(then) = then {
            then(window, cx);
        }
        return;
    }
    let form = cx.new(|cx| UnlockForm::new(vault_lock, then, window, cx));
    let content = form.clone();
    let creating = form.read(cx).creating;
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .w(px(420.))
            .pt(DIALOG_TOP)
            .title(dialog_title(
                if creating {
                    "Set a Workspace Password"
                } else {
                    "Unlock Notes"
                },
                cx,
            ))
            .child(content.clone())
    });
    form.update(cx, |form, cx| {
        form.password
            .update(cx, |input, cx| input.focus(window, cx));
        // With Touch ID on, ask for the fingerprint right away.
        if form.touch_id_on {
            form.use_touch_id(window, cx);
        }
    });
}

struct UnlockForm {
    vault_lock: Entity<VaultLock>,
    /// True the first time: there's no vault password yet.
    creating: bool,
    password: Entity<InputState>,
    /// Typed again, when creating.
    repeat: Entity<InputState>,
    error: Option<String>,
    busy: bool,
    then: Option<AfterUnlock>,
    /// Touch ID can be used here, and is already on for this workspace.
    touch_id_on: bool,
    /// Touch ID can be used here but isn't on yet: the box "Use Touch ID next time".
    offer_touch_id: bool,
    want_touch_id: bool,
}

impl UnlockForm {
    fn new(
        vault_lock: Entity<VaultLock>,
        then: Option<AfterUnlock>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let creating = !vault_lock.read(cx).has_password();
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Workspace password")
        });
        let repeat = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Type it again")
        });
        let (available, on) = {
            let lock = vault_lock.read(cx);
            (
                platform::biometric_name().is_some() && lock.touch_id_available(),
                lock.touch_id_enabled(cx),
            )
        };
        UnlockForm {
            vault_lock,
            creating,
            touch_id_on: available && on && !creating,
            offer_touch_id: available && !on,
            want_touch_id: false,
            password,
            repeat,
            error: None,
            busy: false,
            then,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let password = self.password.read(cx).value().to_string();
        if self.creating {
            if password.chars().count() < MIN_PASSWORD_LEN {
                self.error = Some(format!("Use at least {MIN_PASSWORD_LEN} characters."));
                cx.notify();
                return;
            }
            if password != self.repeat.read(cx).value().as_ref() {
                self.error = Some("The passwords don't match.".into());
                cx.notify();
                return;
            }
        }
        self.busy = true;
        self.error = None;
        cx.notify();
        let task = self
            .vault_lock
            .update(cx, |lock, cx| lock.unlock(password, cx));
        cx.spawn_in(window, async move |form, cx| {
            let result = task.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.busy = false;
                match result {
                    Ok(()) => {
                        form.finish(window, cx);
                    }
                    Err(message) => {
                        form.error = Some(message);
                        form.password.update(cx, |input, cx| {
                            input.set_value("", window, cx);
                            input.focus(window, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks for a fingerprint. A cancelled prompt leaves the password field as is.
    fn use_touch_id(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        cx.notify();
        let task = self
            .vault_lock
            .update(cx, |lock, cx| lock.unlock_with_touch_id(cx));
        cx.spawn_in(window, async move |form, cx| {
            let result = task.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.busy = false;
                match result {
                    Ok(()) => form.finish(window, cx),
                    Err(Failure::Cancelled) => {}
                    Err(Failure::Other(message)) => form.error = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Unlocked: remember Touch ID if asked, close, and run what came next.
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.want_touch_id {
            let task = self
                .vault_lock
                .update(cx, |lock, cx| lock.set_touch_id(true, cx));
            cx.spawn_in(window, async move |_, cx| {
                if let Err(message) = task.await {
                    let _ = cx.update(|window, cx| window.push_notification(message, cx));
                }
            })
            .detach();
        }
        window.close_dialog(cx);
        if let Some(then) = self.then.take() {
            then(window, cx);
        }
    }
}

impl Render for UnlockForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let intro = if self.creating {
            "Locked notes are encrypted with this password. It's asked once, then \
             notes stay unlocked until 5 minutes without use or until Dotnote quits."
        } else {
            "Enter the workspace password to unlock locked notes."
        };
        v_flex()
            // Enter in either field submits (see `actions::FORM`).
            .key_context(FORM)
            .on_action(cx.listener(|form, _: &SubmitForm, window, cx| form.submit(window, cx)))
            .gap_3()
            .child(div().text_sm().text_color(muted).child(intro))
            .child(form_input(&self.password, window, cx))
            .when(self.creating, |form| {
                form.child(form_input(&self.repeat, window, cx)).child(
                    div().text_xs().text_color(danger).child(
                        "If you forget this password, locked notes can't be opened. \
                         Nobody can recover it.",
                    ),
                )
            })
            .when(self.offer_touch_id, |form| {
                let name = platform::biometric_name().unwrap_or("Touch ID");
                form.child(
                    Checkbox::new("unlock-touch-id")
                        .label(format!("Unlock with {name} next time"))
                        .checked(self.want_touch_id)
                        .on_click(cx.listener(|form, checked: &bool, _, cx| {
                            form.want_touch_id = *checked;
                            cx.notify();
                        })),
                )
            })
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(danger).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .when(self.touch_id_on, |row| {
                        let name = platform::biometric_name().unwrap_or("Touch ID");
                        row.child(
                            Button::new("unlock-touch-id-button")
                                .label(format!("Use {name}"))
                                .on_click(
                                    cx.listener(|form, _, window, cx| {
                                        form.use_touch_id(window, cx)
                                    }),
                                ),
                        )
                    })
                    .child(
                        Button::new("unlock-submit")
                            .primary()
                            .loading(self.busy)
                            .label(if self.creating {
                                "Set Password"
                            } else {
                                "Unlock"
                            })
                            .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                    ),
            )
    }
}
