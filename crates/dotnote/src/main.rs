//! Dotnote entry point: sets up logging and starts the GPUI app.
//! Everything else happens in `app.rs`.

// Release builds on Windows are GUI apps: don't open a console window next to Dotnote.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod assets;
mod biometric;
mod daily_note;
#[cfg(test)]
mod daily_note_tests;
mod export_note;
mod fonts;
mod git_sync;
mod history_store;
mod open_paths;
#[cfg(test)]
mod open_paths_tests;
mod platform;
mod settings_store;
mod single_instance;
mod ui;
mod updater;
mod vault_lock;
mod vault_store;
#[cfg(test)]
mod vault_store_tests;
mod watcher;

fn main() {
    // Default to warnings only; use RUST_LOG=dotnote=debug for more detail.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    // Paths on the command line (Linux, Windows, `dotnote Plan.md`). If Dotnote
    // is already running, they open there and this launch ends.
    let from_args = open_paths::from_command_line();
    if single_instance::hand_off(&from_args) {
        return;
    }

    let (open_requests, requests) = open_paths::channel();
    single_instance::listen(open_requests.clone());
    if !from_args.is_empty() {
        // The receiver is still alive here, so sending can't fail.
        let _ = open_requests.unbounded_send(from_args);
    }

    let app = gpui_kit::application().with_assets(assets::AppAssets);
    // macOS: Finder's "Open With" and double-clicked notes arrive as file URLs,
    // at launch or while Dotnote is running.
    app.on_open_urls(move |urls| {
        let paths: Vec<_> = urls
            .iter()
            .filter_map(|url| dotnote_core::open_request::path_from_arg(url))
            .collect();
        if !paths.is_empty() && open_requests.unbounded_send(paths).is_err() {
            log::warn!("couldn't open files: the app is shutting down");
        }
    });
    app.run(move |cx| app::run(cx, requests));
}
