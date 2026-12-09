//! Pure logic for Dotnote: vault scanning, file operations, name validation,
//! path helpers, and markdown formatting transforms. No GPUI dependency.
//!
//! Start reading with `node.rs` (how a vault folder becomes a tree), then
//! `fs_ops.rs` (how files are created, renamed, moved, and saved).

pub mod code_highlight;
mod code_languages;
pub mod content_search;
pub mod cursor;
pub mod daily;
pub mod error;
pub mod export;
pub mod format;
pub mod fs_ops;
pub mod git;
pub mod git_clone;
pub mod gtk_theme;
pub mod history;
pub mod instance;
pub mod line_ending;
pub mod live;
pub mod live_buffer;
pub mod live_code;
pub mod live_table;
pub mod live_view;
pub mod lock;
pub mod math;
pub mod names;
pub mod node;
pub mod open_request;
pub mod paths;
pub mod recent_vaults;
pub mod search;
pub mod settings;
pub mod tabs;
pub mod template;
pub mod update;
pub mod update_install;

pub use error::{CoreError, Result};
pub use node::VaultNode;

/// Application name used for config directories and window titles.
pub const APP_NAME: &str = "Dotnote";
