# CLAUDE.md

This file guides Claude Code (claude.ai/code) when working in this repository.

## Overview

Dotnote is a minimal, cross-platform (**macOS, Windows, Linux — Fedora is the Linux target**) markdown vault app in Rust. It opens a folder on disk as a "vault". Files on disk are the only source of truth, with no database. UI is built with [gpui-kit](https://gpui-kit.com/) (`gpui-kit = "0.7.1"`), which re-exports GPUI. Don't add `gpui` as a direct dependency.

Scope is intentionally minimal: open a folder, browse it, edit markdown. One vault is open at a time; the UI calls a vault a "workspace" and can switch between recent ones (ARCHITECTURE §6.14). There are no wikilinks, backlinks, tags, graph, or plugins. (Tabs are in scope; split editor groups are not. Optional git sync with the user's own remote is in scope, using the installed `git`; no Dotnote sync service.) Push back on scope creep.

**Status:** v1.0 released.

## Docs (read before non-trivial changes)

- `docs/ARCHITECTURE.md`: stack, project structure and "where does my code go" (§3), `VaultStore` state model, per-component specs (§6), save/watcher pipeline (§7), cross-platform rules (§8), feature summary (§10), open questions (§11).
- `docs/CONTRIBUTION.md`: setup per OS, conventions, PR checklist.
- `fixtures/sample-vault/`: manual-test vault; `Example.md` covers every preview element.

If the design changes, update ARCHITECTURE.md in the same change.

## Code discovery (codebase-memory MCP)

The repo is indexed in codebase-memory as project `Users-sofyan-Dev-Project-Personal-kunotes-gpui`.
- Explore code with codebase-memory tools first: `search_graph` (find functions, structs, modules), `trace_path` (call chains), `get_code_snippet` (exact source), `get_architecture`, and `search_code`. Use Grep/Read for docs, configs, and before editing.
- Re-run `index_repository` after adding or moving modules, or when results look stale.
- After re-indexing, check `adr_present` in the result. Re-indexing sometimes wipes the ADR; if it's `false`, re-save it with `manage_adr` (mode `update`).
- Architecture decisions are stored as an ADR (`manage_adr`, mode `get`). Update it in the same change as ARCHITECTURE.md when a decision changes.

## Build / Test

```bash
cargo run -p dotnote                                   # app (debug)
cargo test -p dotnote-core                             # fast pure-logic tests
cargo test --workspace
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings  # must be clean
bacon dev-win      # (bacon dev on macOS/Linux) rerun the app on save, see bacon.toml
```

Rust ≥ 1.92 (required by gpui-kit). Windows needs the MSVC toolchain. Fedora needs the dnf packages listed in CONTRIBUTION.md, plus a Vulkan driver.

## Layout

- `crates/dotnote-core/`: **pure logic, no gpui.** Covers scan (`node.rs`), file ops and `atomic_write` (`fs_ops.rs`), filename validation (`names.rs`), relative path and breadcrumb (`paths.rs`), recent workspaces with per-vault tabs (`recent_vaults.rs`), formatter transforms (`format.rs`), GTK theme button colors (`gtk_theme.rs`), line/col and char count (`cursor.rs`), `\n`/`\r\n` preservation (`line_ending.rs`), file flatten/filter, match ranges and tree `visible_rows` (`search.rs`), search inside notes (`content_search.rs`), daily notes (`daily.rs`) and note templates (`template.rs`), version history of notes (`history.rs`), LaTeX formula rules and drawing to SVG (`math.rs`), syntax highlighting of code blocks (`code_highlight/`, languages in `code_languages.rs`, per Live line in `live_code.rs`), note to printable HTML for PDF export (`export.rs`), `Settings` (`settings.rs`), file URL/argv to path for notes opened from outside (`open_request.rs`), the one-Dotnote hand-off message (`instance.rs`), git sync (`git.rs`, runs the installed `git`; `git_clone.rs`, address to folder name and the clone), app updates (`update.rs`, GitHub Releases via the installed `curl`; `update_install.rs`, install kind (app/exe/rpm/Copr/AppImage) and putting the update in place), locked notes (`lock.rs`, age encryption; `VaultKey::export` for the Touch ID key store), and Live-mode logic (`live.rs` spans, `live_view.rs` per-line drawing and position mapping, `live_buffer.rs` text/selection/undo, `live_table.rs` tables). Anything that can be written without gpui goes here, with tests.
- `crates/dotnote/`: the GPUI app.
  - `vault_store.rs`: the `VaultStore` entity, the single source of truth, which emits `VaultEvent`.
  - `watcher.rs`: `notify` events go through a channel to `refresh`.
  - `git_sync.rs`: the `GitSync` entity (when to sync, status); UI in `ui/git_sync_dialog.rs` and `ui/sidebar/sync_footer.rs`.
  - `ui/clone_dialog.rs`: File > Clone from Git… modal (address, folder picker, keep synced).
  - `updater.rs`: the `Updater` entity (check GitHub Releases at launch / on demand, install); dialogs in `ui/update_dialog.rs`.
  - `biometric.rs`: Touch ID unlock on macOS (LocalAuthentication + login Keychain; stub elsewhere).
  - `vault_lock.rs`: the `VaultLock` entity (vault key in memory, auto-lock, Touch ID); UI in `ui/unlock_dialog.rs`, `ui/change_password_dialog.rs`, `ui/note_lock.rs`, `ui/editor/locked.rs`.
  - `export_note.rs`: File > Export as PDF… (writes the page to a temp folder, opens the browser's print dialog).
  - `history_store.rs`: the `HistoryStore` global (version history); dialog in `ui/version_history_dialog.rs`.
  - `open_paths.rs`: notes/folders opened from outside (Finder "Open With" via `on_open_urls`, drops from Finder/Explorer, argv); outside notes open in a tab without joining the vault. URL parsing in `dotnote-core/src/open_request.rs`.
  - `single_instance.rs`: Windows/Linux, a second launch hands its paths to the running app over localhost (message in `dotnote-core/src/instance.rs`).
  - `daily_note.rs`: opens today's note (File > Today's Note); rules in `dotnote-core/src/daily.rs`.
  - `platform.rs`: the **only** place for `#[cfg(target_os)]` and OS wording.
  - `ui/`: views grouped by feature: `workspace.rs`, `title_bar.rs`, `window_buttons.rs` (Linux GNOME-style title bar), `sidebar/` (`mod.rs`, `vault_switcher.rs` = workspace switcher, `file_tree.rs`, `inline_edit.rs`, `keyboard.rs`, `context_menu.rs`), `editor/` (`mod.rs` = EditorPane, `drawing.rs` = header/render, `saving.rs` = autosave + preview refresh, `formatting.rs` = toolbar commands/images/task toggle, `markdown_style.rs` = Source styling, `view_mode_switch.rs` (dropdown), `formatter_bar.rs`, `preview.rs` (+ `math.rs` = formula plugins), `status_bar.rs`, `edit_menu.rs` = right-click menu of Live and Source, `live/` = custom Live editor: `mod.rs`, `keys.rs`, `input.rs`, `layout.rs`, `style.rs`, `table.rs`, `element.rs`), `editor_area/` (tabs: `mod.rs` = EditorArea, `tab_bar.rs`, `outside_notes.rs` = watcher and tab reuse for notes outside the vault), `rename_dialog.rs` (Rename Note for notes outside the vault), `quick_switcher.rs`, `settings_dialog.rs` (Settings…, `secondary-,`), `daily_settings.rs` (daily note folder/template form), `segmented_control.rs` (look of the theme picker), `dialogs.rs` (also the form dialog title row and `form_input`), `empty_state.rs`, `dot_art.rs` (dot-grid pictures, from Android); fonts are in `src/fonts.rs` (Geist, Geist Mono, Doto). Tab rules are pure in `dotnote-core/src/tabs.rs`.

Structure rules (ARCHITECTURE §3): the codebase must stay readable for engineers new to Rust.
- Start with one file; make a folder (with `mod.rs`) only when a module needs several files.
- Group UI by feature, not by type. One main type per file, named after the file.
- At most two folder levels under `src/`. Files under ~400 lines.
- Every file starts with a `//!` purpose comment.
- Private by default.
- Unit tests go in the same file; filesystem tests go in `crates/dotnote-core/tests/`.
- Prefer plain, explicit code over clever generics or macros. Add short comments where Rust or GPUI idioms aren't obvious (lifetimes, `cx.listener`, entity updates).

## Editor modes

Live (realtime formatter, the default), Source (highlighted raw markdown), Split, Preview. All modes share **one markdown string buffer**. Live is not rich-text WYSIWYG: never introduce a separate document model or an HTML round-trip, and switching modes must never change file bytes. Live uses the custom `LiveEditor` (markers hidden except on the cursor's line, styled like Preview); Source/Split use gpui-kit's `EditorState`. `EditorPane` hands the text over on mode switch. See ARCHITECTURE §6.3 and §6.9.

## Rules

- **Data safety:**
  - User files are written only through `dotnote_core::fs_ops::atomic_write`.
  - A locked note (`.md.age`) is never written in plain text: save it with `lock::write_note`.
  - Deletes go only through the `trash` crate. Never `remove_file` or `remove_dir_all` vault content.
  - Flush pending saves on file switch, vault switch, window close, and app quit.
- **Main thread:** no blocking FS scans on the UI thread. Use `cx.background_spawn` and bring results back with `cx.spawn` / `entity.update`.
- **Cross-platform:**
  - Keybindings use `secondary-` (cmd on macOS, ctrl elsewhere). Never bare `cmd-`.
  - Use `Path`/`PathBuf`, never string-joined paths.
  - Don't assume a case-sensitive filesystem or `\n` endings. Preserve the line endings on disk.
  - Names must pass `names::validate_name`.
- **Text ranges** are UTF-8 byte offsets on char boundaries. Test multi-byte text (emoji, CJK).
- **GPUI patterns:**
  - Views hold `Entity` handles and `cx.subscribe`.
  - Call `cx.notify()` after state changes.
  - Store `Subscription`s and `Task`s; dropping one cancels it.
  - Scope keybindings with `key_context` (`Workspace`, `FileTree`, `EditorPane`).
  - The delete key is bound only in `FileTree`.
- **Errors:**
  - `dotnote-core` returns `CoreError` (`thiserror`).
  - The app surfaces user-facing failures with `VaultEvent::Error` → `push_notification`.
  - Don't silently `let _ =` or `.ok()` failed I/O. Don't call `unwrap()` in app code paths.
  - Use `log`, not `println!`.
- **gpui-kit is pre-1.0** and its docs are incomplete. Before using an API whose signature you haven't seen, verify it on docs.rs/gpui-kit or in the crate source (`~/.cargo/registry/src/*/gpui-kit-*`). Don't guess. Record findings in ARCHITECTURE §11.
- Commits use Conventional Commits (`feat(tree): …`, `fix(save): …`). Only commit when asked.
