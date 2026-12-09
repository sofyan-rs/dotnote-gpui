//! The root view of the main window: title bar on top, sidebar and editor area below.

use std::path::PathBuf;

use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode, WindowExt as _, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, ExternalPaths, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div, px, rgb,
};

use dotnote_core::settings::{Appearance, ViewMode};

use crate::actions::{
    About, AppearanceDark, AppearanceLight, AppearanceSystem, ChangeNotesPassword, CheckForUpdates,
    ClearRecentVaults, CloneFromGit, CloseAllTabs, CloseOtherTabs, CloseSavedTabs, CloseTab,
    CloseTabsToTheRight, CloseVault, CollapseFolders, CycleViewMode, DeleteSelection, ExportPdf,
    FindInNote, LockNotes, NewFile, NewFolder, NextTab, OpenDailyNote, OpenRecentVault,
    OpenSettings, OpenVault, OpenVersionHistory, PreviousTab, QuickSwitcher, RenameNote,
    RenameSelection, SetFolderLock, ToggleNoteLock, TogglePinTab, ToggleSidebar, TrashNote,
    ViewLive, ViewPreview, ViewSource, ViewSplit, WORKSPACE,
};
use crate::git_sync::{GitSync, GitSyncEvent};
use crate::platform;
use crate::settings_store::SettingsStore;
use crate::ui::editor_area::EditorArea;
use crate::ui::{
    change_password_dialog, clone_dialog, dialogs, note_lock, quick_switcher, rename_dialog,
    settings_dialog::{self, SettingsTargets},
    sidebar::Sidebar,
    title_bar, update_dialog, version_history_dialog,
};
use crate::updater::{Updater, UpdaterEvent};
use crate::vault_lock::VaultLock;
use crate::vault_store::{VaultEvent, VaultStore};

const SIDEBAR_DEFAULT_WIDTH: f32 = 250.;
const SIDEBAR_MIN_WIDTH: f32 = 220.;
const SIDEBAR_MAX_WIDTH: f32 = 400.;

pub struct Workspace {
    vault: Entity<VaultStore>,
    sidebar: Entity<Sidebar>,
    /// The tabs and the open notes' editors.
    editor_area: Entity<EditorArea>,
    /// Keeps the vault in step with a git remote, if set up.
    git_sync: Entity<GitSync>,
    /// Whether locked notes are unlocked (holds the vault key while they are).
    vault_lock: Entity<VaultLock>,
    /// Looks for and installs new Dotnote releases.
    updater: Entity<Updater>,
    focus_handle: FocusHandle,
    /// The vaults File > Open Recent lists now, to rebuild it only when they change.
    menu_vaults: Vec<PathBuf>,
    /// Kept alive so our listeners keep working; dropping one unsubscribes it.
    _subscriptions: Vec<Subscription>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let vault = cx.new(|_| {
            #[cfg_attr(not(test), allow(unused_mut))]
            let mut vault = VaultStore::default();
            // UI tests: the OS watcher's thread would break the test scheduler.
            #[cfg(test)]
            vault.disable_live_sync();
            vault
        });
        let vault_lock = cx.new(|cx| VaultLock::new(vault.clone(), cx));
        let editor_area =
            cx.new(|cx| EditorArea::new(vault.clone(), vault_lock.clone(), window, cx));
        let git_sync = cx.new(|cx| GitSync::new(vault.clone(), editor_area.clone(), cx));
        let workspace = cx.entity().downgrade();
        let sidebar = cx.new(|cx| Sidebar::new(vault.clone(), git_sync.clone(), workspace, cx));
        let updater = cx.new(Updater::new);

        let subscriptions = vec![
            // Keep the window title in step with the vault and the active tab.
            cx.observe_in(&vault, window, |this, _, window, cx| {
                this.update_window_title(window, cx);
                this.update_recent_menu(cx);
                cx.notify();
            }),
            cx.observe_in(&editor_area, window, |this, _, window, cx| {
                this.update_window_title(window, cx);
                cx.notify();
            }),
            // Save every open note before the app quits (and commit/push them).
            cx.on_app_quit(|this, cx| {
                this.save_open_notes(cx);
                this.git_sync.update(cx, |sync, cx| sync.finish_on_quit(cx));
                async {}
            }),
            // After a git sync: show notes that changed, and mention conflict copies.
            cx.subscribe_in(
                &git_sync,
                window,
                |this, _, event, window, cx| match event {
                    GitSyncEvent::Synced(report) => {
                        this.editor_area.update(cx, |area, cx| {
                            area.reload_from_disk(&report.changed, window, cx)
                        });
                        for copy in &report.conflicts {
                            let name = copy
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned());
                            window.push_notification(
                            format!(
                                "A note changed on two computers. Both versions were kept: “{}”.",
                                name.unwrap_or_default()
                            ),
                            cx,
                        );
                        }
                    }
                    GitSyncEvent::Message(message) => window.push_notification(message.clone(), cx),
                },
            ),
            // A new version: offer to install it, then to restart.
            cx.subscribe_in(&updater, window, |this, _, event, window, cx| match event {
                UpdaterEvent::Available(release) => {
                    update_dialog::offer_update(release.clone(), this.updater.clone(), window, cx)
                }
                UpdaterEvent::Installed { version, path } => {
                    update_dialog::offer_restart(version.clone(), path.clone(), window, cx)
                }
                UpdaterEvent::Message(message) => window.push_notification(message.clone(), cx),
            }),
            // Show file operation errors.
            cx.subscribe_in(&vault, window, |_, _, event, window, cx| {
                if let VaultEvent::Error(message) = event {
                    window.push_notification(message.clone(), cx);
                }
            }),
            // Follow the system light/dark setting while the app is running
            // (`sync_theme` ignores it when the user picked Light or Dark).
            cx.observe_window_appearance(window, |_, window, cx| sync_theme(window, cx)),
        ];
        sync_theme(window, cx);

        // Focus the workspace so its keyboard shortcuts work right away.
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        // Also save when the window is closed (the app quits right after).
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = this.update(cx, |workspace, cx| workspace.save_open_notes(cx));
            true
        });

        vault.update(cx, |vault, cx| vault.restore_last_vault(cx));

        Workspace {
            vault,
            sidebar,
            editor_area,
            git_sync,
            vault_lock,
            updater,
            focus_handle,
            // Empty, so the first vault update rebuilds the menus with the
            // order `restore_last_vault` just changed.
            menu_vaults: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    /// Rebuilds the app menus when the recent vaults changed (opened, removed, cleared).
    fn update_recent_menu(&mut self, cx: &mut Context<Self>) {
        let now = recent_vault_paths(cx);
        if now != self.menu_vaults {
            self.menu_vaults = now;
            crate::app::install_menus(cx);
        }
    }

    /// Writes every open note's unsaved changes now.
    fn save_open_notes(&mut self, cx: &mut Context<Self>) {
        self.editor_area.update(cx, |area, cx| area.save_all(cx));
    }

    /// Window title: the open note, else the vault, else the app name.
    fn update_window_title(&self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .editor_area
            .read(cx)
            .active_title()
            .or_else(|| self.vault.read(cx).name());
        let title = match name {
            Some(name) => format!("{name} — Dotnote"),
            None => "Dotnote".to_string(),
        };
        window.set_window_title(&title);
    }

    fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        SettingsStore::update(cx, |settings| settings.view_mode = mode);
        cx.notify();
        self.editor_area.update(cx, |area, cx| {
            if let Some(pane) = area.active_pane() {
                pane.update(cx, |_, cx| cx.notify());
            }
            cx.notify();
        });
    }

    fn view_live(&mut self, _: &ViewLive, _: &mut Window, cx: &mut Context<Self>) {
        self.set_view_mode(ViewMode::Live, cx);
    }

    fn view_source(&mut self, _: &ViewSource, _: &mut Window, cx: &mut Context<Self>) {
        self.set_view_mode(ViewMode::Source, cx);
    }

    fn view_split(&mut self, _: &ViewSplit, _: &mut Window, cx: &mut Context<Self>) {
        self.set_view_mode(ViewMode::Split, cx);
    }

    fn view_preview(&mut self, _: &ViewPreview, _: &mut Window, cx: &mut Context<Self>) {
        self.set_view_mode(ViewMode::Preview, cx);
    }

    fn cycle_view_mode(&mut self, _: &CycleViewMode, _: &mut Window, cx: &mut Context<Self>) {
        let next = match SettingsStore::get(cx).view_mode {
            ViewMode::Live => ViewMode::Source,
            ViewMode::Source => ViewMode::Split,
            ViewMode::Split => ViewMode::Preview,
            ViewMode::Preview => ViewMode::Live,
        };
        self.set_view_mode(next, cx);
    }

    /// The shared vault state. For tests.
    #[cfg(test)]
    pub fn vault(&self) -> Entity<VaultStore> {
        self.vault.clone()
    }

    /// The active tab's editor. For tests.
    #[cfg(test)]
    pub fn editor(&self, cx: &gpui_kit::App) -> Option<Entity<crate::ui::editor::EditorPane>> {
        self.editor_area.read(cx).active_pane().cloned()
    }

    /// The vault lock. For tests.
    #[cfg(test)]
    pub fn vault_lock(&self) -> Entity<VaultLock> {
        self.vault_lock.clone()
    }

    /// The tabs view. For tests.
    #[cfg(test)]
    pub fn editor_area(&self) -> Entity<EditorArea> {
        self.editor_area.clone()
    }

    /// Whether `path` is inside the open vault (so it has a row in the tree).
    fn is_in_vault(&self, path: &std::path::Path, cx: &App) -> bool {
        self.vault
            .read(cx)
            .root()
            .is_some_and(|root| path.starts_with(root))
    }

    /// Opens notes and folders from outside the app (Finder, a drop, the
    /// command line). See `open_paths.rs`.
    pub fn open_paths(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        crate::open_paths::open(paths, &self.vault, &self.editor_area, window, cx);
    }

    /// Asks the user for a folder and opens it as the vault.
    fn open_vault(&mut self, _: &OpenVault, window: &mut Window, cx: &mut Context<Self>) {
        dialogs::pick_vault_folder(self.vault.clone(), window, cx);
    }

    /// Clones a git repository into a new folder and opens it as the workspace.
    fn clone_from_git(&mut self, _: &CloneFromGit, window: &mut Window, cx: &mut Context<Self>) {
        clone_dialog::open(self.vault.clone(), window, cx);
    }

    fn open_recent_vault(
        &mut self,
        action: &OpenRecentVault,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = action.path.clone();
        self.vault
            .update(cx, |vault, cx| vault.open_recent(path, cx));
    }

    fn clear_recent_vaults(
        &mut self,
        _: &ClearRecentVaults,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.vault.update(cx, |vault, cx| vault.clear_recent(cx));
    }

    fn close_vault(&mut self, _: &CloseVault, _: &mut Window, cx: &mut Context<Self>) {
        self.vault.update(cx, |vault, cx| vault.close_vault(cx));
    }

    fn new_file(&mut self, _: &NewFile, window: &mut Window, cx: &mut Context<Self>) {
        self.start_new_item(false, window, cx);
    }

    fn new_folder(&mut self, _: &NewFolder, window: &mut Window, cx: &mut Context<Self>) {
        self.start_new_item(true, window, cx);
    }

    /// New items are named inline in the tree, so the sidebar must be visible.
    fn start_new_item(&mut self, is_dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show_sidebar(cx);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.start_new_item(is_dir, window, cx));
    }

    fn rename_selection(
        &mut self,
        _: &RenameSelection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.vault.read(cx).selected_path().map(|p| p.to_path_buf()) {
            self.show_sidebar(cx);
            self.sidebar
                .update(cx, |sidebar, cx| sidebar.start_rename(path, window, cx));
        }
    }

    fn rename_note(&mut self, action: &RenameNote, window: &mut Window, cx: &mut Context<Self>) {
        let path = action.path.clone();
        if !self.is_in_vault(&path, cx) {
            // Not in the tree (opened from Finder, a drop): rename it in a dialog.
            let vault = self.vault.clone();
            self.later(window, cx, move |_, window, cx| {
                rename_dialog::open(path, vault, window, cx);
            });
            return;
        }
        self.show_sidebar(cx);
        // The note's row must be on screen: open the folders above it.
        if let Some(folder) = path.parent() {
            self.vault
                .update(cx, |vault, cx| vault.expand_folder_and_parents(folder, cx));
        }
        // The header menu gives focus back to the editor when it closes, which would
        // take it from the name field: start once that has happened.
        self.later(window, cx, move |workspace, window, cx| {
            workspace
                .sidebar
                .update(cx, |sidebar, cx| sidebar.start_rename(path, window, cx));
        });
    }

    /// File > Find & Replace…: the find panel lives in the Source editor, so Live and
    /// Preview switch to Source first (the text and file stay as they are).
    fn find_in_note(&mut self, _: &FindInNote, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.editor_area.read(cx).active_pane().cloned() else {
            return;
        };
        if matches!(
            SettingsStore::get(cx).view_mode,
            ViewMode::Live | ViewMode::Preview
        ) {
            self.set_view_mode(ViewMode::Source, cx);
        }
        self.later(window, cx, move |_, window, cx| {
            pane.update(cx, |pane, cx| pane.open_find(window, cx));
        });
    }

    /// Runs `f` on the workspace a moment later, after menus have closed and the
    /// editor has been redrawn for a new mode.
    fn later(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(80))
                .await;
            // Fails only if the workspace is gone; then there is nothing to do.
            let _ = this.update_in(cx, |workspace, window, cx| f(workspace, window, cx));
        })
        .detach();
    }

    fn trash_note(&mut self, action: &TrashNote, window: &mut Window, cx: &mut Context<Self>) {
        dialogs::confirm_trash(self.vault.clone(), action.path.clone(), window, cx);
    }

    fn show_sidebar(&mut self, cx: &mut Context<Self>) {
        if !SettingsStore::get(cx).sidebar_visible {
            SettingsStore::update(cx, |settings| settings.sidebar_visible = true);
            cx.notify();
        }
    }

    fn collapse_folders(&mut self, _: &CollapseFolders, _: &mut Window, cx: &mut Context<Self>) {
        self.vault.update(cx, |vault, cx| vault.collapse_all(cx));
    }

    fn lock_notes(&mut self, _: &LockNotes, _: &mut Window, cx: &mut Context<Self>) {
        self.vault_lock.update(cx, |lock, cx| lock.lock_now(cx));
    }

    fn change_notes_password(
        &mut self,
        _: &ChangeNotesPassword,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        change_password_dialog::open(self.vault_lock.clone(), window, cx);
    }

    fn toggle_note_lock(
        &mut self,
        action: &ToggleNoteLock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Locking uses the vault's password: only for notes in the vault.
        if !self.is_in_vault(&action.path, cx) {
            return;
        }
        note_lock::toggle(
            action.path.clone(),
            self.vault.clone(),
            self.vault_lock.clone(),
            self.editor_area.clone(),
            window,
            cx,
        );
    }

    fn set_folder_lock(
        &mut self,
        action: &SetFolderLock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        note_lock::set_folder_lock(
            action.path.clone(),
            action.lock,
            self.vault.clone(),
            self.vault_lock.clone(),
            self.editor_area.clone(),
            window,
            cx,
        );
    }

    fn open_daily_note(&mut self, _: &OpenDailyNote, _: &mut Window, cx: &mut Context<Self>) {
        crate::daily_note::open_today(&self.vault, cx);
    }

    fn open_version_history(
        &mut self,
        _: &OpenVersionHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = self.editor_area.read(cx).active_pane().cloned() else {
            return;
        };
        // The vault, or the folder of a note opened from outside it.
        let root = pane.read(cx).vault_root().to_path_buf();
        if pane.read(cx).keeps_no_history() {
            window.push_notification(
                "This note has no version history (locked notes never keep one).",
                cx,
            );
            return;
        }
        version_history_dialog::open(root, pane, window, cx);
    }

    fn export_pdf(&mut self, _: &ExportPdf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.editor_area.read(cx).active_pane().cloned() else {
            window.push_notification("Open a note to export it.", cx);
            return;
        };
        let (path, text) = {
            let pane = pane.read(cx);
            (pane.path().to_path_buf(), pane.text(cx).to_string())
        };
        crate::export_note::export_pdf(&self.vault, path, text, cx);
    }

    fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        let targets = SettingsTargets {
            vault: self.vault.clone(),
            git_sync: self.git_sync.clone(),
            vault_lock: self.vault_lock.clone(),
        };
        settings_dialog::open(targets, window, cx);
    }

    fn about(&mut self, _: &About, window: &mut Window, cx: &mut Context<Self>) {
        dialogs::about(window, cx);
    }

    fn check_for_updates(&mut self, _: &CheckForUpdates, _: &mut Window, cx: &mut Context<Self>) {
        self.updater
            .update(cx, |updater, cx| updater.check(true, cx));
    }

    fn delete_selection(
        &mut self,
        _: &DeleteSelection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = self.vault.read(cx).selected_path().map(|p| p.to_path_buf()) {
            dialogs::confirm_trash(self.vault.clone(), path, window, cx);
        }
    }

    fn quick_switcher(&mut self, _: &QuickSwitcher, window: &mut Window, cx: &mut Context<Self>) {
        quick_switcher::open(self.vault.clone(), window, cx);
    }

    pub fn toggle_sidebar(&mut self, _: &ToggleSidebar, _: &mut Window, cx: &mut Context<Self>) {
        SettingsStore::update(cx, |settings| {
            settings.sidebar_visible = !settings.sidebar_visible;
        });
        cx.notify();
    }
}

impl Workspace {
    /// Wraps an editor-area method as an action handler for the workspace.
    fn tab_action<A: gpui_kit::Action>(
        &self,
        handler: impl Fn(&mut EditorArea, &A, &mut Window, &mut Context<EditorArea>) + 'static,
    ) -> impl Fn(&A, &mut Window, &mut gpui_kit::App) + 'static {
        let area = self.editor_area.clone();
        move |action, window, cx| area.update(cx, |area, cx| handler(area, action, window, cx))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = SettingsStore::get(cx);
        let sidebar_visible = settings.sidebar_visible;
        let sidebar_width = settings
            .sidebar_width
            .unwrap_or(SIDEBAR_DEFAULT_WIDTH)
            .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        let title = self
            .editor_area
            .read(cx)
            .active_title()
            .or_else(|| self.vault.read(cx).name());

        // macOS: the title bar sits above the editor only, so the sidebar can
        // run the full height with the traffic lights in it.
        let title_in_editor_column = platform::sidebar_has_traffic_lights();
        let bar = title_bar::render(
            title,
            cx.listener(|this, _, window, cx| this.toggle_sidebar(&ToggleSidebar, window, cx)),
            cx.listener(|this, _, window, cx| this.quick_switcher(&QuickSwitcher, window, cx)),
            sidebar_visible,
            window,
            cx,
        );
        let (top_bar, column_bar) = if title_in_editor_column {
            (None, Some(bar))
        } else {
            (Some(bar), None)
        };
        let editor_column = v_flex()
            .size_full()
            .bg(cx.theme().background)
            .children(column_bar)
            .child(div().flex_1().min_h_0().child(self.editor_area.clone()));

        v_flex()
            .id("workspace")
            .key_context(WORKSPACE)
            .track_focus(&self.focus_handle)
            // Notes and folders dropped from Finder / Explorer.
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                this.open_paths(dropped.paths().to_vec(), window, cx);
            }))
            // `cx.listener` turns a method into a callback that gets `&mut self`.
            .on_action(cx.listener(Self::open_vault))
            .on_action(cx.listener(Self::clone_from_git))
            .on_action(cx.listener(Self::open_recent_vault))
            .on_action(cx.listener(Self::clear_recent_vaults))
            .on_action(cx.listener(Self::lock_notes))
            .on_action(cx.listener(Self::change_notes_password))
            .on_action(cx.listener(Self::collapse_folders))
            .on_action(cx.listener(Self::toggle_note_lock))
            .on_action(cx.listener(Self::set_folder_lock))
            .on_action(cx.listener(Self::about))
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::open_daily_note))
            .on_action(cx.listener(Self::open_version_history))
            .on_action(cx.listener(Self::export_pdf))
            .on_action(cx.listener(Self::rename_note))
            .on_action(cx.listener(Self::find_in_note))
            .on_action(cx.listener(Self::trash_note))
            .on_action(cx.listener(Self::check_for_updates))
            .on_action(cx.listener(Self::close_vault))
            .on_action(cx.listener(Self::new_file))
            .on_action(cx.listener(Self::new_folder))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::rename_selection))
            .on_action(cx.listener(Self::delete_selection))
            .on_action(cx.listener(Self::view_live))
            .on_action(cx.listener(Self::view_source))
            .on_action(cx.listener(Self::view_split))
            .on_action(cx.listener(Self::view_preview))
            .on_action(cx.listener(Self::cycle_view_mode))
            .on_action(cx.listener(|_, _: &AppearanceSystem, window, cx| {
                set_appearance(Appearance::System, window, cx)
            }))
            .on_action(cx.listener(|_, _: &AppearanceLight, window, cx| {
                set_appearance(Appearance::Light, window, cx)
            }))
            .on_action(cx.listener(|_, _: &AppearanceDark, window, cx| {
                set_appearance(Appearance::Dark, window, cx)
            }))
            .on_action(cx.listener(Self::quick_switcher))
            // Tab commands go to the editor area, wherever the focus is.
            .on_action(
                self.tab_action(|area, _: &CloseTab, window, cx| area.close_active(window, cx)),
            )
            .on_action(
                self.tab_action(|area, _: &CloseOtherTabs, window, cx| {
                    area.close_others(window, cx)
                }),
            )
            .on_action(
                self.tab_action(|area, _: &CloseTabsToTheRight, window, cx| {
                    area.close_to_the_right(window, cx)
                }),
            )
            .on_action(
                self.tab_action(|area, _: &CloseSavedTabs, window, cx| {
                    area.close_saved(window, cx)
                }),
            )
            .on_action(
                self.tab_action(|area, _: &CloseAllTabs, window, cx| area.close_all(window, cx)),
            )
            .on_action(
                self.tab_action(|area, _: &TogglePinTab, window, cx| area.toggle_pin(window, cx)),
            )
            .on_action(self.tab_action(|area, _: &NextTab, window, cx| area.cycle(1, window, cx)))
            .on_action(
                self.tab_action(|area, _: &PreviousTab, window, cx| area.cycle(-1, window, cx)),
            )
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .children(top_bar)
            .child(
                h_resizable("workspace-split")
                    .on_resize(|state, _, cx| {
                        if let Some(width) = state.read(cx).sizes().first().copied() {
                            SettingsStore::update(cx, |settings| {
                                settings.sidebar_width = Some(f32::from(width));
                            });
                        }
                    })
                    .child(
                        resizable_panel()
                            .size(px(sidebar_width))
                            .size_range(px(SIDEBAR_MIN_WIDTH)..px(SIDEBAR_MAX_WIDTH))
                            .visible(sidebar_visible)
                            .child(self.sidebar.clone()),
                    )
                    .child(resizable_panel().child(editor_column)),
            )
    }
}

/// The paths in the recent vaults list, newest first.
fn recent_vault_paths(cx: &App) -> Vec<PathBuf> {
    SettingsStore::get(cx)
        .recent_vaults
        .list()
        .iter()
        .map(|vault| vault.path.clone())
        .collect()
}

/// Saves the user's Appearance choice, recolors the window, and moves the menu check mark.
pub fn set_appearance(appearance: Appearance, window: &mut Window, cx: &mut App) {
    SettingsStore::update(cx, |settings| settings.appearance = appearance);
    sync_theme(window, cx);
    crate::app::install_menus(cx);
}

/// Applies the Appearance setting: the system light/dark setting, or a fixed one.
///
/// The dark theme's `danger` colors are a pale red with red text, and the
/// title bar's close button uses them on hover. Use the light theme's solid
/// red with white text instead, so hovering close looks like a normal window.
fn sync_theme(window: &mut Window, cx: &mut App) {
    match SettingsStore::get(cx).appearance {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
    Theme::update(cx, crate::ui::dotline_palette::apply);
    if cx.theme().is_dark() {
        Theme::update(cx, |theme| {
            theme.danger = rgb(0xef4444).into(); // red-500
            theme.danger_active = rgb(0xdc2626).into(); // red-600
            theme.danger_foreground = rgb(0xfafafa).into(); // neutral-50
        });
    }
}
