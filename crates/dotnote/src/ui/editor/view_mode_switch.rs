//! The view mode picker in the editor header: one button showing the current
//! mode (Live / Source / Split / Preview) that opens a menu with all four.

use dotnote_core::settings::ViewMode;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::{Action, App, Context, IntoElement, ParentElement as _, Styled as _, Window, px};

use crate::actions::{CycleViewMode, ViewLive, ViewPreview, ViewSource, ViewSplit, WORKSPACE};

/// One mode: its label and icon, and the action that switches to it.
fn modes() -> [(ViewMode, &'static str, IconName, Box<dyn Action>); 4] {
    [
        (
            ViewMode::Live,
            "Live",
            IconName::PenLine,
            Box::new(ViewLive),
        ),
        (
            ViewMode::Source,
            "Source",
            IconName::Code,
            Box::new(ViewSource),
        ),
        (
            ViewMode::Split,
            "Split",
            IconName::Columns2,
            Box::new(ViewSplit),
        ),
        (
            ViewMode::Preview,
            "Preview",
            IconName::Eye,
            Box::new(ViewPreview),
        ),
    ]
}

/// The button for the `active` mode. Choosing an item sends the same action as
/// its shortcut (⌘/Ctrl+1/2/3/4), so the workspace handles every way of
/// switching in one place.
pub fn render(active: ViewMode, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let (_, label, icon, _) = modes()
        .into_iter()
        .find(|(mode, ..)| *mode == active)
        .expect("every mode is listed");

    Button::new("view-mode")
        .ghost()
        .small()
        .tooltip_with_action("View Mode", &CycleViewMode, Some(WORKSPACE))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(Icon::new(icon).text_color(muted))
                .child(label)
                .child(
                    Icon::new(IconName::ChevronDown)
                        .size(px(14.))
                        .text_color(muted),
                ),
        )
        .dropdown_menu(move |menu, _, cx| build_menu(menu, active, cx))
}

/// The menu, built each time it opens so the check mark is on the current mode.
fn build_menu(menu: PopupMenu, active: ViewMode, _: &mut Context<PopupMenu>) -> PopupMenu {
    let mut menu = menu.min_w(px(160.));
    for (mode, label, icon, action) in modes() {
        menu = menu.item(
            PopupMenuItem::new(label)
                .icon(icon)
                .checked(mode == active)
                .on_click(move |_, window: &mut Window, cx| {
                    // The menu holds focus while it's open; the action must start
                    // from the workspace, so send it once the menu has closed.
                    let action = action.boxed_clone();
                    window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
                }),
        );
    }
    menu
}
