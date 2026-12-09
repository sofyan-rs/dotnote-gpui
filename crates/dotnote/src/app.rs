//! App setup: themes, settings, shortcuts, menus, and the main window.

use std::path::PathBuf;

use futures::channel::mpsc::UnboundedReceiver;
use gpui_kit::component::{GlobalState, TitleBar};
use gpui_kit::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};

use crate::actions::{self, Quit};
use crate::history_store::HistoryStore;
use crate::settings_store::SettingsStore;
use crate::ui::title_bar;
use crate::ui::workspace::Workspace;

/// Identifies the app to the OS. On Linux (Wayland) it must match the `.desktop`
/// file name, so the window gets the right icon and title in the dock/taskbar.
pub const APP_ID: &str = "id.sofyan.Dotnote";

/// Called once by GPUI when the app starts. `open_requests` brings notes and
/// folders the OS asks Dotnote to open (see `open_paths.rs`).
pub fn run(cx: &mut App, open_requests: UnboundedReceiver<Vec<PathBuf>>) {
    gpui_kit::init(cx);
    crate::fonts::register(cx);
    SettingsStore::init(cx);
    HistoryStore::init(cx);
    actions::bind_keys(cx);
    install_menus(cx);

    cx.on_action(|_: &Quit, cx| cx.quit());
    // Dotnote has one window; closing it quits (which also saves the open note).
    cx.on_window_closed(|cx, _| cx.quit()).detach();
    cx.on_app_quit(|cx| {
        SettingsStore::save_now(cx);
        async {}
    })
    .detach();

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1100.), px(720.)),
            cx,
        ))),
        window_min_size: Some(size(px(640.), px(400.))),
        app_id: Some(APP_ID.to_string()),
        ..TitleBar::window_options()
    };
    let (window, workspace) = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Workspace::new(window, cx))
    })
    .expect("failed to open the main window");
    crate::open_paths::listen(open_requests, window, workspace, cx);

    cx.activate(true);
}

/// Native menu bar on macOS; the in-window menu bar (Windows, Linux) reads the same list.
/// Called again when a setting shown in the menus changes (the appearance check
/// mark, the recent workspaces).
pub fn install_menus(cx: &mut App) {
    let settings = SettingsStore::get(cx);
    let (appearance, recent) = (settings.appearance, settings.recent_vaults.clone());
    // `Menu` can't be cloned, so build the list once for each consumer.
    let owned_menus = actions::app_menus(appearance, &recent)
        .into_iter()
        .map(|menu| menu.owned())
        .collect();
    GlobalState::global_mut(cx).set_app_menus(owned_menus);
    cx.set_menus(actions::app_menus(appearance, &recent));
    title_bar::reload_menu_bar(cx);
}
