//! The "Daily notes" part of the Settings dialog: the folder today's note goes in
//! and the note it starts from, for the open workspace. Changes are saved as you
//! type (settings are saved to disk shortly after, see `settings_store.rs`).

use std::path::PathBuf;

use dotnote_core::daily::{self, DailySettings};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div,
};

use crate::settings_store::SettingsStore;
use crate::ui::dialogs::form_input;
use crate::ui::settings_dialog::section;

pub struct DailyForm {
    root: PathBuf,
    folder: Entity<InputState>,
    template: Entity<InputState>,
    // Dropping a subscription stops it, so the form keeps them.
    _subscriptions: Vec<Subscription>,
}

impl DailyForm {
    /// A form for the workspace at `root`, filled with its current settings.
    pub fn new(root: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current = SettingsStore::get(cx).recent_vaults.daily(&root);
        let folder = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(daily::DEFAULT_FOLDER)
                .default_value(current.folder)
        });
        let template = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("None, a heading with the date")
                .default_value(current.template.unwrap_or_default())
        });
        let subscriptions = [&folder, &template]
            .map(|input| {
                cx.subscribe(input, |form, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        form.save(cx);
                    }
                })
            })
            .into();
        DailyForm {
            root,
            folder,
            template,
            _subscriptions: subscriptions,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder.read(cx).value().to_string();
        let template = self.template.read(cx).value().trim().to_string();
        let settings = DailySettings {
            folder,
            template: (!template.is_empty()).then_some(template),
        };
        let root = self.root.clone();
        SettingsStore::update(cx, |all| all.recent_vaults.set_daily(&root, settings));
        cx.notify();
    }
}

impl Render for DailyForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let folder = self.folder.read(cx).value().to_string();
        let hint = if daily::folder_path(&folder).is_none() {
            format!(
                "Not a valid folder name, so {} is used.",
                daily::DEFAULT_FOLDER
            )
        } else {
            "Folder for today's note (File › Today's Note). Placeholders in the template: \
             {{title}}, {{date}}, {{time}}, {{date:YYYY-MM-DD}}."
                .to_string()
        };
        let label = |text: &str| div().text_sm().child(text.to_string());
        section(
            "Daily notes",
            vec![
                v_flex()
                    .gap_1p5()
                    .child(label("Folder"))
                    .child(form_input(&self.folder, window, cx))
                    .child(label("Template note"))
                    .child(form_input(&self.template, window, cx))
                    .child(div().text_xs().text_color(muted).child(hint))
                    .into_any_element(),
            ],
            cx,
        )
    }
}
