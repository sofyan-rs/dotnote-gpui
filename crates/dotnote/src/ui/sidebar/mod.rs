//! The sidebar: the workspace switcher (`vault_switcher.rs`) and a row of
//! action buttons on top, the vault's file tree below, and the git sync status
//! at the bottom (`sync_footer.rs`).

mod context_menu;
mod file_tree;
#[cfg(test)]
pub use file_tree::row_id as row_id_for_tests;
#[cfg(test)]
mod file_tree_tests;
mod inline_edit;
mod keyboard;
mod sync_footer;
mod vault_switcher;

use std::path::PathBuf;

use crate::actions::ToggleSidebar;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, TITLE_BAR_HEIGHT, h_flex, v_flex,
};
use gpui_kit::{
    Action, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
    WindowControlArea, div, prelude::FluentBuilder as _, px,
};

use crate::actions::{NewFile, NewFolder, OpenDailyNote, OpenVault, WORKSPACE};
use crate::git_sync::GitSync;
use crate::platform;
use crate::ui::workspace::Workspace;
use crate::vault_store::VaultStore;
use file_tree::FileTree;
use gpui_kit::Anchor;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};

pub struct Sidebar {
    /// For the toggle button in the macOS top row.
    workspace: WeakEntity<Workspace>,
    vault: Entity<VaultStore>,
    file_tree: Entity<FileTree>,
    git_sync: Entity<GitSync>,
}

impl Sidebar {
    pub fn new(
        vault: Entity<VaultStore>,
        git_sync: Entity<GitSync>,
        workspace: WeakEntity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Self {
        let file_tree = cx.new(|cx| FileTree::new(vault.clone(), cx));
        // Redraw when the vault changes (e.g. buttons become enabled).
        cx.observe(&vault, |_, _, cx| cx.notify()).detach();
        // Redraw the sync status when it changes.
        cx.observe(&git_sync, |_, _, cx| cx.notify()).detach();
        Sidebar {
            workspace,
            vault,
            file_tree,
            git_sync,
        }
    }

    /// Starts typing the name of a new note or folder in the tree, inside the
    /// selected folder (or the selected note's folder, or the vault root).
    pub fn start_new_item(&mut self, is_dir: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.vault.read(cx).target_folder() else {
            return;
        };
        self.file_tree
            .update(cx, |tree, cx| tree.start_new(folder, is_dir, window, cx));
    }

    /// Starts renaming `path` inline in the tree.
    pub fn start_rename(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.file_tree
            .update(cx, |tree, cx| tree.start_rename(path, window, cx));
    }

    /// The top row: the workspace switcher on the left, the + menu (New Note,
    /// New Folder, Today's Note) on the right.
    fn render_header(&self, has_vault: bool, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .px_2()
            .pt_2()
            .pb_1()
            .gap_0p5()
            .items_center()
            .child(vault_switcher::render(&self.vault, cx))
            .child(div().flex_1())
            .child(new_menu(has_vault))
    }

    /// macOS only: the row the traffic lights sit in, with the sidebar toggle.
    /// It also moves the window, like a title bar.
    fn render_top_row(&self) -> impl IntoElement {
        let workspace = self.workspace.clone();
        h_flex()
            .id("sidebar-top-row")
            .h(TITLE_BAR_HEIGHT)
            .flex_none()
            // Clear of the traffic lights.
            .pl(px(80.))
            .pr_2()
            .justify_end()
            .items_center()
            .window_control_area(WindowControlArea::Drag)
            .on_mouse_move(|event, window, _| {
                if event.pressed_button == Some(MouseButton::Left) {
                    window.start_window_move();
                }
            })
            .on_click(|event, window, _| {
                if event.click_count() == 2 {
                    window.titlebar_double_click();
                }
            })
            .child(
                div().occlude().child(
                    Button::new("sidebar-toggle")
                        .ghost()
                        .small()
                        .icon(IconName::PanelLeft)
                        .tooltip_with_action("Toggle Sidebar", &ToggleSidebar, Some(WORKSPACE))
                        .on_click(move |_, window, cx| {
                            let _ = workspace.update(cx, |workspace, cx| {
                                workspace.toggle_sidebar(&ToggleSidebar, window, cx)
                            });
                        }),
                ),
            )
    }

    fn render_no_vault(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("No Workspace Open"),
            )
            .child(
                Button::new("sidebar-open-vault")
                    .small()
                    .label("Open Workspace…")
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenVault), cx)),
            )
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_vault = self.vault.read(cx).root().is_some();
        v_flex()
            .size_full()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            // No right border: the resize handle already draws the divider.
            .when(platform::sidebar_has_traffic_lights(), |col| {
                col.child(self.render_top_row())
            })
            .child(self.render_header(has_vault, cx))
            .child(if has_vault {
                div()
                    .flex_1()
                    .min_h_0()
                    // Side room, so row highlights don't touch the panel edge.
                    .px_2()
                    .pt_1()
                    .child(self.file_tree.clone())
                    .into_any_element()
            } else {
                self.render_no_vault(cx).into_any_element()
            })
            .when(has_vault, |sidebar| {
                sidebar.child(sync_footer::render(&self.git_sync, cx))
            })
    }
}

/// The `+` button: a menu with New Note, New Folder and Today's Note. Each item sends
/// the same action as its menu bar entry and shortcut.
fn new_menu(enabled: bool) -> impl IntoElement {
    let items: [(&str, IconName, Box<dyn Action>); 3] = [
        ("New Note", IconName::SquarePen, Box::new(NewFile)),
        ("New Folder", IconName::FolderPlus, Box::new(NewFolder)),
        (
            "Today's Note",
            IconName::CalendarDays,
            Box::new(OpenDailyNote),
        ),
    ];
    Button::new("new-menu")
        .ghost()
        .small()
        .icon(IconName::Plus)
        .tooltip("New…")
        .disabled(!enabled)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            let mut menu = menu.min_w(px(160.));
            for (label, icon, action) in &items {
                let action = action.boxed_clone();
                menu = menu.item(PopupMenuItem::new(*label).icon(*icon).on_click(
                    move |_, window: &mut Window, cx| {
                        // The menu holds focus while open; send the action once it has
                        // closed so it starts from the workspace.
                        let action = action.boxed_clone();
                        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                    },
                ));
            }
            menu
        })
}
