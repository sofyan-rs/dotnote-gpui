//! All views, grouped by feature. `workspace.rs` is the root view of the window.

pub mod change_password_dialog;
pub mod clone_dialog;
#[cfg(test)]
mod clone_dialog_tests;
pub mod daily_settings;
pub mod dialogs;
pub mod dot_art;
pub mod dotline_palette;
pub mod editor;
pub mod editor_area;
pub mod empty_state;
pub mod git_sync_dialog;
pub mod note_lock;
#[cfg(test)]
mod note_lock_tests;
pub mod quick_switcher;
#[cfg(test)]
mod quick_switcher_tests;
pub mod rename_dialog;
pub mod segmented_control;
pub mod settings_dialog;
#[cfg(test)]
mod settings_dialog_tests;
pub mod sidebar;
#[cfg(test)]
pub mod test_helpers;
pub mod title_bar;
pub mod unlock_dialog;
pub mod update_dialog;
pub mod version_history_dialog;
mod window_buttons;
pub mod workspace;
