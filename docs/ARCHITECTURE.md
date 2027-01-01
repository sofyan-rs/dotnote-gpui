# Architecture

Dotnote is a minimal, cross-platform (macOS, Windows, Linux) markdown vault app. The Linux target is **Fedora** (Workstation, GNOME/Wayland first; KDE spin second). It uses Rust, [GPUI](https://www.gpui.rs/), and [GPUI Kit](https://gpui-kit.com/) (`gpui-kit` crate, which bundles GPUI, GPUI Base, the component library, and default icons).

Scope: **open a folder, browse it, edit markdown.** There are no wikilinks, backlinks, graph view, tags, or plugins. Files on disk are the only source of truth, so there is no database or lock-in. Syncing is optional and uses plain git with a remote the user owns (§6.11).

---

## 1. Goals and non-goals

### Goals
- Ship the feature set in [§10 Feature summary](#10-feature-summary).
- One codebase that builds and behaves the same on macOS 15+, Windows 10+, and Fedora Linux (Wayland/X11 with Vulkan).
- Never lose user data: debounced autosave, flush on file switch or quit, atomic writes, delete moves to the OS trash.
- Stay responsive on large vaults: no blocking filesystem I/O on the UI thread.
- Keep logic testable: pure logic lives in a crate with no GPUI dependency and has unit tests.

### Non-goals (for now)
- Wikilinks, backlinks, tags, graph, plugins, a Dotnote sync service (git sync with the user's own remote is in scope, §6.11).
- Multiple windows or multiple vaults open at once. (One vault is open at a time; the workspace switcher, §6.14, makes switching between vaults one click.)
- Split editor groups (several tabs side by side).
- Merging an outside edit with unsaved typing in the same note (see [§7.3](#73-external-changes-to-the-open-file)).

---

## 2. Tech stack

| Concern | Choice | Notes |
|---|---|---|
| UI framework | `gpui-kit = "0.7.1"` | Re-exports GPUI. Do not add `gpui` separately. |
| Toolchain | Rust ≥ 1.92, edition 2024 | 1.92 is required by gpui-kit's locked dependency graph. Windows needs the MSVC toolchain. |
| Markdown preview | `gpui_kit::component::text::TextView::markdown` | Renders task lists; style hooks via `TextViewStyle` (§6.5). |
| Editor (Source, Split) | gpui-kit `EditorState` (`.language("markdown")`, soft wrap, no line numbers) | Styled by our own `InputHighlighter` (`ui/editor/markdown_style.rs`). |
| Editor (Live) | Custom `LiveEditor` element on GPUI primitives (`EntityInputHandler`, `shape_text` layout) over a plain `String` buffer (`dotnote_core::live_buffer`) | See §6.9. |
| File watching | `notify` + `notify-debouncer-full` | FSEvents on macOS, ReadDirectoryChangesW on Windows, inotify on Linux. |
| Trash | `trash` crate | macOS Trash, Windows Recycle Bin, freedesktop trash on Linux. |
| Reveal in file manager | `opener` crate (`reveal` feature) | Finder, Explorer, or the default Linux file manager. |
| Config dir | `dirs` crate | `dirs::config_dir()/dotnote/` |
| Settings serialization | `serde` + `serde_json` | |
| Natural sort | `natord` | Case-insensitive, `a2` sorts before `a10`. |
| LaTeX math | `latex-rust` (pure Rust, MIT/Apache; embeds STIX Two Math, OFL 1.1, ~0.8 MB) | Formula to SVG with size and baseline, no JavaScript or system fonts (§6.5, §11). Its MSRV is 1.99, which CI and `rust-toolchain.toml` already pin. |
| Character count | `unicode-segmentation` | Counts grapheme clusters, so an emoji counts as one character. |
| Errors and logging | `thiserror` (core), `anyhow` (app), `log` + `env_logger` | |
| Folder picker | GPUI `cx.prompt_for_paths(PathPromptOptions { directories: true, .. })` | Native dialog on each OS; uses the XDG portal on Linux. |
| Clipboard | GPUI `cx.write_to_clipboard(ClipboardItem::new_string(..))` | |

Exact versions are pinned in `Cargo.lock` once Phase 0 is done.

---

## 3. Project structure

The layout follows common Rust practice but stays small and flat, so someone new to Rust can find things quickly.

```
dotnote-gpui/
├── Cargo.toml                 # workspace: member crates, shared dependency versions
├── Cargo.lock                 # exact dependency versions (committed; this is an app)
├── rust-toolchain.toml        # pinned Rust version
├── crates/
│   ├── dotnote-core/          # LIBRARY: pure logic, no GPUI, fully unit-tested
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs         # lists the modules; start reading here
│   │   │   ├── error.rs       # CoreError
│   │   │   ├── node.rs        # VaultNode + scan a folder into a tree
│   │   │   ├── search.rs      # flatten files, quick-switcher filter, match ranges, tree visible rows
│   │   │   ├── content_search.rs # search inside notes: words, snippet, ranking
│   │   │   ├── fs_ops.rs      # create / rename / move / trash, atomic_write, unique names
│   │   │   ├── git.rs         # git sync: connect, sync, conflict copies (runs `git`)
│   │   │   ├── gtk_theme.rs   # Linux: window button ring colors from the GTK theme
│   │   │   ├── daily.rs       # daily notes: folder, file name, create from a template
│   │   │   ├── template.rs    # note template placeholders ({{title}}, {{date:FORMAT}}, ...)
│   │   │   ├── instance.rs    # one Dotnote at a time: the hand-off message (Windows, Linux)
│   │   │   ├── history.rs     # version history of notes (app data folder, never the vault)
│   │   │   ├── lock.rs        # locked notes: vault password/key, encrypt, lock/unlock
│   │   │   ├── names.rs       # filename validation (cross-platform rules)
│   │   │   ├── paths.rs       # relative path, breadcrumb, note title, remap after rename
│   │   │   ├── open_request.rs # file:// URL or argv -> path (notes opened from outside)
│   │   │   ├── recent_vaults.rs # recent workspaces list + each vault's saved tabs
│   │   │   ├── format.rs      # formatter-bar transforms (bold, link, heading, ...)
│   │   │   ├── cursor.rs      # byte offset -> (line, col), character count
│   │   │   ├── line_ending.rs # keep \n or \r\n unchanged across load/save
│   │   │   ├── settings.rs    # Settings + load/save JSON
│   │   │   ├── update.rs      # app updates from GitHub Releases (runs `curl`)
│   │   │   ├── update_install.rs # how this copy was installed; put the update in place
│   │   │   ├── live.rs        # markdown parts (spans) for Live and Source styling
│   │   │   ├── live_view.rs   # what each Live line draws; drawn ⇄ file positions
│   │   │   ├── live_table.rs  # tables: find them, split rows into cells
│   │   │   └── live_buffer.rs # Live editor text, selection, undo, list continuation
│   │   └── tests/             # integration tests that touch the real filesystem
│   │       ├── fs_ops.rs
│   │       ├── scan.rs
│   │       └── settings.rs
│   └── dotnote/               # BINARY: the GPUI desktop app
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs        # entry point only: logging + start the app
│           ├── app.rs         # setup: theme, menus, open the main window
│           ├── actions.rs     # every action + its keybinding, in one place
│           ├── platform.rs    # the ONLY place for OS-specific code and wording
│           ├── assets.rs      # icons: gpui-kit defaults + the extra icons we use
│           ├── export_note.rs # File › Export as PDF… (temp HTML page, opened in the browser)
│           ├── open_paths.rs  # notes/folders from Finder "Open With", drops, argv
│           ├── settings_store.rs # Settings as a GPUI global, saved on change
│           ├── single_instance.rs # later launches hand their notes to the running app
│           ├── vault_store.rs # VaultStore entity: shared app state + events
│           ├── watcher.rs     # file watcher -> VaultStore::refresh; folders of notes outside the vault
│           ├── updater.rs     # Updater entity: check at launch / on demand, install
│           └── ui/            # all views, grouped by feature
│               ├── mod.rs
│               ├── rename_dialog.rs   # Rename Note dialog, for notes opened from outside the vault
│               ├── workspace.rs       # root view: title bar + sidebar + editor
│               ├── title_bar.rs
│               ├── window_buttons.rs  # Linux: GNOME-style title bar and window buttons
│               ├── sidebar/
│               │   ├── mod.rs         # Sidebar view: switcher + header buttons + tree + footer
│               │   ├── vault_switcher.rs # workspace switcher (recent workspaces dropdown)
│               │   ├── sync_footer.rs # git sync status line
│               │   ├── file_tree.rs   # FileTree (uniform_list rows, drag and drop)
│               │   ├── inline_edit.rs # rename / new note named inline
│               │   ├── keyboard.rs    # arrow-key navigation
│               │   ├── context_menu.rs
│               │   └── file_tree_tests.rs # headless UI tests (click, keys, drag)
│               ├── editor/
│               │   ├── mod.rs         # EditorPane: load, autosave, view modes, formatting
│               │   ├── editor_tests.rs # headless UI tests (autosave, rename, format)
│               │   ├── edit_menu.rs   # right-click menu of Live and Source
│               │   ├── formatter_bar.rs
│               │   ├── markdown_style.rs # Source/Split colors (InputHighlighter)
│               │   ├── preview.rs     # rendered markdown, clickable checkboxes
│               │   ├── status_bar.rs
│               │   ├── view_mode_switch.rs
│               │   └── live/          # custom Live editor: mod, keys, input, layout, style, table, element
│               ├── editor_area/       # tabs: EditorArea (mod.rs), tab_bar.rs, outside_notes.rs, tests
│               ├── git_sync_dialog.rs # enter the remote address / turn sync off
│               ├── change_password_dialog.rs # change the locked-notes password
│               ├── update_dialog.rs   # "update available" / "restart to finish"
│               ├── quick_switcher.rs
│               ├── quick_switcher_tests.rs
│               ├── daily_settings.rs  # Settings… > Daily notes (folder, template)
│               ├── version_history_dialog.rs # File › Version History…
│               ├── settings_dialog.rs # Settings… (theme, updates, workspace shortcuts)
│               ├── settings_dialog_tests.rs
│               ├── segmented_control.rs # segmented look (theme picker)
│               ├── dialogs.rs         # folder picker, delete confirmation, About, form title row, form_input
│               ├── dotline_palette.rs # Dotline colors (shared with Android) applied to the theme
│               └── empty_state.rs
├── assets/icon/               # app icon: drawing (.svg) and 1024px master (.png)
├── fixtures/sample-vault/     # sample notes for manual testing
├── packaging/                 # per-OS bundling files
│   ├── make_icons.sh          # regenerates all icons from the master (macOS)
│   ├── macos/Dotnote.icns     # icon for older macOS
│   ├── macos/Dotnote.icon/    # Icon Composer file, for macOS 26 and newer
│   ├── macos/Assets.car       # Dotnote.icon compiled by make_icons.sh
│   ├── windows/dotnote.ico
│   └── linux/                 # .desktop, icons/hicolor/, dotnote.spec (Copr), appimage.sh
├── docs/
└── .github/workflows/         # CI
```

### Why two crates?

- **`dotnote-core`** has no GPUI dependency. Its tests build in seconds and run headless on every OS. Anything that can be written without GPUI belongs here: file operations, parsing, text transforms.
- **`dotnote`** is the app. It only does layout, events, and wiring. It calls into `dotnote-core` for the real work.

This split is the main "best practice" in the layout. Keeping business logic out of the UI keeps both sides simple.

### Rules for adding code

1. **Start with one file.** Make a folder only when a module needs more than one file (as with `ui/sidebar/` and `ui/editor/`). Don't create empty folders "for later".
2. **Folder modules use `mod.rs`** (`ui/editor/mod.rs`), so everything for a feature lives inside its folder.
3. **Group UI by feature, not by type.** All editor views go in `ui/editor/`. There are no `components/` or `widgets/` folders.
4. **One main type per file, named after the file:** `file_tree.rs` → `FileTree`, `vault_store.rs` → `VaultStore`.
5. **At most two folder levels under `src/`** (`ui/editor/live/` is the deepest).
6. **Every file starts with a `//!` comment** that says what it's for, in one or two lines.
7. **Keep files under ~400 lines.** Past that, split by responsibility.
8. **Tests:**
   - Unit tests go at the bottom of the same file in `#[cfg(test)] mod tests`.
   - Tests that create real files go in `crates/dotnote-core/tests/`.
9. **Visibility:** keep items private by default. Use `pub` only for what another module needs. Use `pub(crate)` for helpers shared inside a crate.

### Where does my code go?

| I'm writing… | Put it in |
|---|---|
| Logic that doesn't need GPUI (parsing, paths, file ops, text math) | `dotnote-core/src/<topic>.rs` + tests |
| A new shortcut or menu command | `dotnote/src/actions.rs` (define and bind), handler in the view that owns it |
| State shared by several views | `vault_store.rs` (or a new `<name>_store.rs` entity if it's unrelated to the vault) |
| A new view for an existing feature | that feature's folder in `ui/` |
| A new feature with a single view | `ui/<feature>.rs` |
| Code that differs per OS | `platform.rs` |

## 4. Runtime model

```
                     ┌────────────────────────────────────────┐
                     │        Workspace (root view)            │
                     │  owns Entity<VaultStore>, view mode,    │
                     │  sidebar visibility, Settings           │
                     └──────┬───────────────────┬──────────────┘
                 subscribe  │                   │ subscribe
              ┌─────────────▼─────┐     ┌───────▼────────────────┐
              │  Sidebar          │     │  EditorPane            │
              │  └ FileTree       │     │  (re-created per file) │
              └─────────┬─────────┘     └───────┬────────────────┘
                        │ update()              │ load_note / autosave
                        ▼                       ▼
              ┌──────────────────────────────────────────────┐
              │  VaultStore (Entity)                          │
              │  vault_root, root_node, selected_file,        │
              │  selected_path, expanded: HashSet<PathBuf>    │
              │  emits VaultEvent                              │
              └──────────▲───────────────────────┬───────────┘
                         │ refresh()             │ fs ops → dotnote-core
              ┌──────────┴──────────┐            ▼
              │  Watcher (notify)   │      disk (source of truth)
              │  background thread  │
              └─────────────────────┘
```

### 4.1 `VaultStore` (Entity)

This is the single source of truth for the vault tree and selection.

```rust
pub struct VaultStore {
    vault_root: Option<PathBuf>,
    root_node: Option<VaultNode>,
    selected_file: Option<PathBuf>,   // file shown in the editor
    selected_path: Option<PathBuf>,   // tree selection (file OR folder), used by delete
    expanded: HashSet<PathBuf>,       // tree expansion; survives refreshes
    watcher: Option<VaultWatcher>,
    scan_generation: u64,             // discards stale background scans
}

pub enum VaultEvent {
    TreeChanged,
    SelectedFileChanged(Option<PathBuf>),
    SelectionChanged(Option<PathBuf>),
    Error(String),                    // surfaced as a notification
}
impl EventEmitter<VaultEvent> for VaultStore {}
```

Methods (each wraps a `dotnote-core` function, then calls `refresh` and updates selection):

| Method | Behavior |
|---|---|
| `open_vault(path)` | Stop the old watcher, set the root, save settings (`last_vault`, move it to the front of `recent_vaults`), `refresh`, start the watcher. |
| `open_recent(path)` | Open a vault from the recent list. If its folder is gone, emit `Error` and drop it from the list. Does nothing if it's already open. |
| `clear_recent()` | Empty the recent list, except the open vault. |
| `restore_last_vault()` | Read `Settings.last_vault`. If the directory still exists, call `open_vault`; otherwise clear it. |
| `close_vault()` | Drop the watcher, clear state, clear `last_vault` (it stays in the recent list with its tabs). |
| `refresh()` | Rescan on `cx.background_spawn`, apply the result on the main thread if `scan_generation` still matches, emit `TreeChanged`. Prune `expanded` entries that no longer exist. |
| `create_note(folder, name)` | Create exactly the typed name (`.md` added unless present), seeded with `# <name>`. Refuses a taken name. Opens the note and emits `NoteCreated` (the editor takes focus). |
| `create_folder(folder, name)` | Create exactly the typed name. Refuses a taken name. |
| `target_folder()` | Where a new item goes: the selected folder, the selected note's folder, or the root. |
| `rename(path, new_name)` | Validate the name (§8.2). Append `.md` unless the name already ends in `.md`. Remap paths (below). |
| `move_into(path, folder)` | Reject moving into itself or a descendant, and reject collisions. Remap paths (below). |
| `trash(path)` | `trash::delete`. Clear the selection if it pointed at the path or something under it. |

**Remapping paths on rename and move:** any `selected_file`, `selected_path`, or `expanded` entry equal to or under the old path is rewritten to the new path. Renaming a folder that contains the open file keeps that file open.

### 4.2 Threading rules

- **Main thread:** GPUI rendering and entity updates only.
- **Background (`cx.background_spawn`):** directory scans, file reads larger than a trivial size, and writes.
- **Watcher thread:** owned by `notify`. It only sends a unit signal over an async channel. A `cx.spawn` loop on the GPUI side receives it and calls `VaultStore::refresh`.
- Small single-file reads and writes on file switch may stay synchronous if profiling shows they're fine, but scans must never run on the main thread.

### 4.3 Settings persistence

The app isn't sandboxed, so the last vault is stored as a plain path.

```rust
// $DOTNOTE_CONFIG_DIR/settings.json if set, else dirs::config_dir()/dotnote/settings.json
// (read from the old dirs::config_dir()/kunotes/settings.json once if the new file is missing)
#[derive(Serialize, Deserialize, Default)]
pub struct Settings {
    pub last_vault: Option<PathBuf>,
    pub recent_vaults: RecentVaults,  // newest first (max 10), each with its open tabs
    pub view_mode: ViewMode,          // Live | Source | Split | Preview
    pub sidebar_width: Option<f32>,
    pub sidebar_visible: bool,
    pub appearance: Appearance,       // System | Light | Dark
    // … plus synced vaults, update checks
}
```

Settings are written atomically and saved on change (debounced). A missing or corrupt file falls back to `Default`.

---

## 5. Window and layout

```
┌─ TitleBar ───────────────────────────────────────────────────────────┐
│ ● ● ●  [▤ sidebar toggle]            Example                           │
├─ Sidebar (resizable 220–400, default 250) ─┬─ EditorPane ─────────────┤
│ [📁][✎][📁+][🗑]                       [🔍] │ TEST › Example  [Live|Source|Split|Preview]
│ ▾ 📁 TEST                                   │ [B][I] | H1 H2 | 🔗 <> {} ❝ | • 1. | ─
│     📄 Example.md   (selected)              │ ┌─ editor ──────┬─ preview ─────┐
│ ▸ 📁 Account                                │ │ # Example      │ Example       │
│ ▸ 📁 AI                                     │ │ ...            │ ...           │
│   ...                                       │ └───────────────┴───────────────┘
│                                             │ Ln 5, Col 13          539 characters
└─────────────────────────────────────────────┴──────────────────────────┘
```

- Window options: `TitleBar::window_options()` with `app_owns_titlebar_drag: true` on macOS. On Windows, `TitleBar` draws its own window controls. On Linux with client-side decorations (GNOME on Wayland), Dotnote draws the whole title bar itself (`ui/window_buttons.rs`, `platform::draws_gnome_title_bar`): buttons follow GNOME's `button-layout` (`cx.button_layout()`, side and order), minus what `window.window_controls()` doesn't support. If the GTK theme draws ring buttons (adw-colors; `~/.config/gtk-4.0/gtk.css` and its imports, read once by `dotnote_core::gtk_theme`), they are those rings in its colors; otherwise libadwaita's round grey buttons. With server-side decorations the window manager draws its own.
- Root: `gpui_kit::open_window(..)` wraps the workspace in `Root`, which hosts dialogs, sheets, and notifications.
- Layout: `h_resizable("workspace")` → `resizable_panel().size(250).size_range(220..400).visible(sidebar_visible)` plus the detail element. Subscribe to `ResizablePanelEvent::Resized` to persist `sidebar_width`.
- Theme: **Dotnote → Theme** offers System (Default), Dark Mode, Light Mode (`Settings::appearance`). System follows the OS light/dark appearance while the app runs. The menus are rebuilt when it changes so the check mark moves (`app::install_menus`, which also reloads the in-window `AppMenuBar`). Accent color is blue.
- Title bar: the title is centered on the full window width. On Windows/Linux its overlay is stretched under the window buttons (`platform::draws_window_controls`), since the title bar's own row ends where they begin.

---

## 6. Components

### 6.1 Sidebar (`ui/sidebar/mod.rs`)

Colors come from the Dotline palette shared with Dotnote for Android (`ui/dotline_palette.rs`): black/white neutrals, sidebar one step lighter than the editor in dark mode and darker in light mode. Look (macOS Sequoia style, flat and opaque: no floating panels, no transparency). On macOS the sidebar runs the full window height: its top row holds the traffic lights (80px inset), the sidebar toggle, and acts as a drag area, and the title bar only spans the editor column. On Windows/Linux the title bar still spans the full width.

The top row has the workspace switcher (§6.14) on the left (only as wide as its name) and two icon buttons on the right (search is not here: it is the icon at the right end of the title bar, `ui/title_bar.rs`, which opens the quick switcher, `secondary-k`). *Collapse Folders* (close every folder, like VS Code) is an item in the switcher's menu, not a button:

| Icon | Action | Shortcut | Disabled when |
|---|---|---|---|
| square-pen | New file in vault root | `secondary-n` | no vault |
| folder-plus | New folder in vault root | `secondary-shift-n` | no vault |

Deleting is in the tree's right-click menu, the File menu, and `backspace` / `delete` / `secondary-backspace` *(FileTree context only)*.

The body shows `FileTree` when a vault is open. Otherwise it shows "No Workspace Open" and an "Open Workspace…" button.

The delete keybinding is scoped to the `FileTree` key context, so it can never fire while typing in the editor.

### 6.2 File tree (`ui/sidebar/file_tree.rs`): custom, not `Tree`

The gpui-kit `Tree` component's docs don't cover double-click, context menus, or drag-and-drop, and they don't expose expansion changes. We need expansion to survive rescans triggered by the watcher.

**Decision:** build `FileTree` on GPUI `uniform_list` over a **flattened list of visible rows**, styled with gpui-kit `ListItem` and icons. We own the model, so every interaction is explicit:

```rust
struct VisibleRow { path: PathBuf, name: SharedString, depth: usize, is_dir: bool, is_expanded: bool }

fn visible_rows(root: &VaultNode, expanded: &HashSet<PathBuf>) -> Vec<VisibleRow>  // in dotnote-core, tested
```

| Interaction | Implementation |
|---|---|
| Click | Select. A folder also toggles open/closed (there are no chevrons); a file also sets `selected_file`. Double-clicking a note keeps its tab open. |
| Hover a row | Shows “…” (the row's context menu) at the right end; folder rows also show “+” (new note inside the folder). |
| Keyboard | `up`/`down` move the selection; `right` expands; `left` collapses or jumps to the parent; `enter` toggles a folder or opens a file. |
| Context menu (`context_menu.rs`) | Folders: New Note, New Folder, separator. All rows: Rename, Delete, separator, Reveal in Finder / Show in Explorer / Open Containing Folder, Copy Path, Copy Relative Path. **Empty space** below the rows: a click clears the tree selection (`VaultStore::clear_tree_selection`; the open note stays open, new items then go in the root); right-click shows New Note, New Folder (in the vault root), Reveal. That menu sits on a layer behind the rows, and rows stop the right-click from reaching it (gpui-kit menus don't stop propagation, so nested menus would both open). Items that open the inline name field run after the menu closes (`window.defer`), because the closing menu hands focus back to where it was. |
| Inline editing (`inline_edit.rs`) | Like VS Code/Zed. **Rename** (F2, menu) turns the row's name into a field with the name minus `.md` selected. **New note/folder** (header buttons, `secondary-n`, `secondary-shift-n`, menu) shows an empty field at the top of the target folder, expanding it. Enter confirms; Escape cancels; focus leaving the field confirms (or cancels when empty). An invalid or taken name keeps the field open after Enter and shows a notification. Focus loss uses `cx.on_focus_out` on the field. |
| Drag and drop | Row `.on_drag(DraggedEntry { path }, preview)`. Folder rows and empty space below the list get `.drag_over::<DraggedEntry>(highlight)` and `.on_drop::<DraggedEntry>(→ VaultStore::move_into)`. Dropping on a file row is ignored. Dropping on empty space moves the item to the vault root. |
| Icons | 16px: folder in the foreground color, file-text muted. |
| Sort | Folders first, then natural case-insensitive order (`natord`). |

If Phase 0 shows that `Tree` can cover all of this cleanly, swapping it in is a contained change, because `visible_rows` and the `expanded` set stay the same.

### 6.3 Editor pane (`ui/editor/mod.rs`)

A new `EditorPane` entity is created whenever `selected_file` changes, so per-file state never leaks between files.

- **Load:** read the file as UTF-8 (lossy fallback with a warning notification), then `set_value`. Keep the original line ending style (`\n` vs `\r\n`) and write it back unchanged.
- **Header row:** breadcrumb on the left (path relative to the vault root, vault name omitted, `.md` stripped, last segment highlighted, chevron separators). A dropdown button on the right (`ui/editor/view_mode_switch.rs`): icon, label of the current mode and a chevron; it opens a menu with Live / Source / Split / Preview (icon each, check mark on the current one). Choosing an item sends the same action as the shortcut (deferred until the menu has closed, so the action starts from the workspace); the tooltip shows the cycle shortcut (`secondary-e`).
- **Formatter bar:** shown in Live, Source, and Split modes (§6.4).
- **Body:** the four view modes:

| Mode | What you see | Editable | Built with |
|---|---|---|---|
| **Live** (default) | Formatted as you type: headings large, bold bold, markdown markers hidden except around the cursor, clickable checkboxes (§6.9) | yes | `LiveEditor` |
| **Source** | Raw markdown, monospace, syntax highlighted (like VS Code / Zed) | yes | gpui-kit editor |
| **Split** | Source on the left, Preview on the right; `h_resizable("split")`, 50/50 default | left side | both |
| **Preview** | Read-only rendered document | no | `TextView` (§6.5) |

- **One buffer, many views:** the markdown text is the only model. Every mode reads and writes the same string, so switching modes never changes the file. The cursor/selection offset carries over when switching between Live and Source.
- **Source styling:** monospace 15px, soft wrap, ~25px padding, no line numbers, markdown highlighting via the `tree-sitter-markdown` feature.
- **Default mode:** Live.
- **Status bar** (`StatusBar` component): left `Ln {line}, Col {col}` (1-based, from the cursor offset via `dotnote_core::cursor`), right `{n} characters` (grapheme count). Monospace 11px.
- **Title:** the window title and the centered title-bar text show the file name without `.md`.

### 6.4 Formatter bar (`ui/editor/formatter_bar.rs`)

Each button calls a **pure** transform in `dotnote_core::format` and applies the result to the editor in one undoable replace. Then it sets the new selection or cursor.

```rust
pub struct Edit { pub range: Range<usize>, pub replacement: String, pub new_selection: Range<usize> }

pub fn wrap(text: &str, sel: Range<usize>, prefix: &str, suffix: &str) -> Edit;   // **bold**, *italic*, ~~strike~~, `code`
pub fn heading(text: &str, sel: Range<usize>, level: usize) -> Edit;               // "# ", "## ", "### "
pub fn quote / bullet_list / numbered_list / task_list(text, sel) -> Edit;         // "> ", "- ", "1. ", "- [ ] "
pub fn link(text: &str, sel: Range<usize>) -> Edit;                                // [sel](url), selects "url"
pub fn images(text: &str, sel: Range<usize>, images: &[(alt, path)]) -> Edit;      // ![alt](path), one per line
pub fn code_block(text: &str, sel: Range<usize>) -> Edit;                          // ```\nsel\n```
pub fn table(text: &str, sel: Range<usize>) -> Edit;                               // 2-column table, "Column 1" selected
pub fn horizontal_rule(text: &str, sel: Range<usize>) -> Edit;                     // \n\n---\n\n
```

Groups: **B** *I* ~~S~~ | H1 H2 H3 | link, image, inline code, code block, quote | bullet, numbered, task | table, horizontal rule. The commands live in `ui/editor/formatting.rs` and work on whichever editor is in charge.

**Images.** The Image button asks for files (`prompt_for_paths`), then in the background `fs_ops::import_image` copies each into a **`.img` folder next to the note** (created on demand; dot-named, so the tree and watcher ignore it), turning spaces into dashes and adding `-2`, `-3` on clashes. The copy goes through `atomic_write`. The note gets `![name](.img/name.png)` links, relative to the note, so they keep working when the note's folder moves. Preview resolves them with gpui-base's `TextView::image_source` and `paths::image_file`; Live draws a line that is only an image as the picture (`live_view::image_link`, loaded with `window.use_asset::<ImgResourceLoader>`, painted with `paint_image`), keeping the markdown visible above it on the cursor's line.

Ranges are **UTF-8 byte offsets on char boundaries**, which matches GPUI's text APIs. Tests cover multi-byte text (emoji, CJK).

With no selection, transforms apply at the cursor position. They fall back to the end of the document only if the editor has never been focused.

### 6.5 Preview (`ui/editor/preview.rs`)

- `TextView::markdown("preview", content).scrollable(true)` with selectable text (on by default) and the same 24px side padding as Live and Source.
- **Right-click menu:** Copy and Select All, as actions sent to the preview (`action_context` = the `TextViewState`'s focus handle), so they show their shortcuts. `EditorPane` owns the `TextViewState` (rendered with `TextView::new(&state)`). Copy is enabled by the window-wide `TextSelection::has_selection`, because task items are drawn by nested text views with their own selections; the preview's Copy handler also reads the window-wide selection.
- **Clickable task checkboxes:** lists with tasks are parsed into a custom block and drawn by us; a click flips `[ ]` ⇄ `[x]` in the note (§6.9).
- It must render: headings H1–H6, paragraphs, bold, italic, inline code (accent color), links (accent color with underline, opened in the browser via `cx.open_url`), fenced code blocks (muted rounded background, monospace), ordered and unordered lists with nesting, task lists with checked and unchecked boxes, blockquotes (accent left bar, muted text), and thematic breaks.
- **Math (LaTeX):** `$x^2$` inside a line and `$$ ... $$` blocks are drawn as pictures in Preview and Split, with the same rules as Dotnote for Android (`dotnote_core::math`): `$$...$$` is always a formula (display style); a single `$` is one only if the opening `$` isn't followed by a space, the closing one doesn't follow a space and isn't followed by a digit, so "$5 and $10" stays text; code spans and fenced code are never math (the markdown parser decides). gpui-kit's parser already produces math nodes; two `MarkdownPlugin`s (`ui/editor/math.rs`: `InlineMath`, `BlockMath`) claim the ones that are formulas (a declined node is shown as ordinary text again) and draw them from an SVG made by `latex-rust` (`math::render`, about 1 ms per formula; matrices, `\text`, `\frac`, `\sum`, `\int`, accents, fonts and more). The SVG is made at the size it's shown and `img(Image::from_bytes(Svg, ..))` shows it (gpui rasterizes SVGs at 2x itself, so it's sharp on Retina). Inline formulas sit on the text's baseline (`InlineElement::with_baseline`); blocks are centered. Pictures are cached per formula, size and text color (emptied past 512). A formula that can't be drawn (`\fraq`) stays as the typed text in the error color. Live and Source show formulas as typed (the Live editor doesn't draw pictures yet); formulas in task items are drawn too.
- **Throttle:** in Split mode, update the preview at most every ~150ms while typing, so large notes don't re-parse on every keystroke.
- **Styling:** `TextViewStyle` sets heading sizes, code-block background, and inline-code style. Blockquote styling is fixed by the component (muted text, left border in the border color) and is accepted as is.

### 6.6 Quick switcher (`ui/quick_switcher.rs`)

- A small `QuickSwitcher` view (own search field + `uniform_list`) inside `window.open_dialog(..)`, width 480. gpui-kit's `Command` palette was replaced because its search field can't be padded (it looked cramped).
- Items: every `.md` file in the vault, flattened (`dotnote_core::search::flatten_files`). The label is the name without `.md` (long names end with "…"). The right-hand hint is the parent folder name in uppercase, 10 px, in ink at 70% opacity.
- Filter: every typed word must appear in "title + vault-relative path" (case-insensitive). The matched letters of a title are ink, semibold and underlined, the rest is muted (`search::match_ranges`).
- **Toggles** (right of the field, remembered in `Settings`: `switcher_match`, `switcher_title_only`): `Aa` match case, `ab` match whole word (`search::MatchOptions`, `match_ranges_with`, `content_search::find_with`/`search_files_with`), `T` titles only (the path isn't matched and the text search is off), and a clear button (a plain X) while there is text. They apply to name matches, text matches and the highlights.
- **Text search:** with 2+ characters, 200 ms after the last keystroke, the text of every note is searched on a background thread (`dotnote_core::content_search::search_files`: every word, any order, any case; locked notes are never read; files over 2 MB, non-UTF-8 files and unreadable ones are skipped; the best 30 by occurrences, then newest). Matches follow the name matches (a note already listed by name isn't repeated) as two lines, the title and under it the snippet (two lists, one below the other: name matches stay thin one-liners, text matches are 58 px tall; with both listed each shows fewer rows and scrolls on its own): the line of the first hit, without its `##`/`- [ ]` marker, cut to 90 characters around the hit, the words highlighted like in titles. Each keystroke replaces `search_task`, which cancels the previous search. The same spec as Dotnote for Android (`ContentSearch.kt`). Opening a hit opens the note; it doesn't select the found word yet.
- Keys (key context `QuickSwitcher`): `up`/`down` move the highlight, `enter` opens the note and closes the dialog, `escape` closes it. Enter is bound in the switcher's own context so it's handled before the dialog's own Enter (which would only close it). Footer hints: "↑↓ move · ↵ open · esc close".
- Empty state: the dot-art magnifier over "No matches".

### 6.7 Dialogs (`ui/dialogs.rs`)

- **Rename and new items** are edited inline in the tree (§6.2), not in dialogs.
- **Delete:** an `AlertDialog` titled "Delete?" that names the item, with a destructive "Move to Trash" button and Cancel.
- **Form dialogs** (Settings, Git Sync, Unlock, Change Password, Version History) share `dialog_title`: a bold 18 px title row with a divider under it and `DIALOG_TOP` (8 px) padding above and below, so the two gaps match. The alert dialogs (delete, update, About) keep gpui-kit's own layout.
- **Text fields in forms** use `form_input(state, window, cx)`: no focus ring, but the border takes the theme's `ring` color while the field has focus (the inline name field in the tree always has it while editing). The Quick Open field has no border; the Source editor's find panel is drawn by gpui-kit and keeps its own look.
- **Theme radius** is 6 px (`radius_lg` 8 px) in `dotline_palette.rs`, so buttons and fields are a little rounder than gpui-kit's default.
- **Errors** (I/O failures, name collisions) appear as `window.push_notification(..)`. Nothing fails silently.

### 6.8 Empty states (`ui/empty_state.rs`)

- No vault: the dot-art note page (§6.21), "NO WORKSPACE SELECTED" in Doto, "Open a folder to use it as your workspace.", an [Open Workspace…] button, and below it the recent workspaces (one button each, path in the tooltip).
- Vault open but no file selected: the dot-art note page, "NO FILE SELECTED" in Doto, "Select a file from the sidebar to start writing."

### 6.10 Tabs (`ui/editor_area/`)

`EditorArea` is the right side of the window: a tab bar above the active note's editor, like VS Code. The tab rules live in `dotnote_core::tabs::TabList` (pure, unit-tested); `EditorArea` connects them to editors and the tree.

- **Preview tabs:** a single click in the tree opens a *preview* tab (italic), which the next clicked note replaces. Typing in it, double-clicking the note in the tree, double-clicking the tab, or opening it from the quick switcher or as a new note makes it permanent.
- **One editor per tab** (`EditorPane`), created the first time the tab is shown, so the cursor and unsaved changes survive switching. Leaving a tab saves it immediately; every pane also autosaves.
- **Pinned tabs** stay on the left with a pin icon, and Close Others / to the Right / All skip them. Dragging keeps pinned and unpinned tabs separate.
- **Tab bar:** click activates; double-click keeps; middle-click closes; drag to reorder; a dot replaces the close button while a note has unsaved changes. Right-click selects the tab and shows: Close (`secondary-w`), Close Others (`secondary-alt-t`), Close to the Right, Close Saved, Close All (`secondary-shift-w`), Pin/Unpin, Copy Path, Copy Relative Path, Reveal in Finder/Explorer. `ctrl-tab` / `ctrl-shift-tab` cycle tabs.
- **Sync with the vault:** the active tab is the vault's `selected_file` (so the tree highlights it). Renames and moves remap every tab (`TabList::remap`) and its editor. Tabs of notes that no longer exist close without saving.
- **Restore:** open tabs (order, pin, preview) and the active tab are saved **per vault**, in that vault's `recent_vaults` entry, on every tab change. They reopen on launch and when switching back to the vault. Opening another vault saves the open notes and closes their tabs. (Settings from before 1.2 kept one vault's tabs at the top level; `Settings::load_from` moves them into the entry of `last_vault`.)
- Tab actions are bound in the `Workspace` context and forwarded to `EditorArea`, so they work wherever the focus is.

### 6.9 Live mode (`ui/editor/live/`)

Live mode is a "realtime formatter", in the style of Obsidian Live Preview or Typora. It is **not** a rich-text WYSIWYG: there is no separate document model and no HTML round-trip. The raw markdown string stays the single source of truth, and Live mode is only a different way to draw and edit it. Saving writes exactly the characters in the buffer.

It shipped in two stages. Stage A (a styled gpui-kit editor with markers faded but visible) was replaced by stage B, a custom editor, because the gpui-kit editor can't hide characters or vary font sizes per line.

**Who owns the text.** `EditorPane` holds two editors: `LiveEditor` (Live) and gpui-kit's `EditorState` (Source and Split). Only one is in charge at a time (`live_active`). When the mode switches between them, `sync_active_editor` hands the text and cursor over (`LiveEditor::set_text` / `EditorState::replace_all`, only if the text differs). Preview keeps whichever was in charge. Saving, the preview, the status bar and the formatter bar all read from the editor in charge (`EditorPane::text`). The file bytes never change from switching (tested).

**Pure logic (`dotnote-core`, unit-tested):**
- `live.rs`: `spans(text)`, a single-pass, line-by-line scan into styled parts (headings, bold/italic, inline code, links, list markers and task boxes, quotes, fenced code, rules, and the marker characters around them). Also drives Source-mode colors.
- `live_view.rs`: `lines(text)` splits into lines with their spans; `line_view(line, spans, revealed)` decides what one line draws (`LineKind`: heading, task, bullet, quote, code, rule, ...) and maps cursor positions between the drawn text and the file (`to_display` / `to_source`).
- `live_buffer.rs`: `LiveBuffer`, the text + selection: grapheme-aware movement, word movement, select word/line, delete, Enter with list continuation (`- `, `1. ` → `2. `, `- [ ] `; Enter on an empty item ends the list), `toggle_task`, undo/redo with typing grouped. `task_toggle(text, offset)` is shared with the Preview's checkboxes.

**App (`ui/editor/live/`):**
- `mod.rs`: the `LiveEditor` entity (buffer, focus, IME marked range, last layout, scroll) and the mouse: click, shift-click, drag-select, double-click word, triple-click line, checkbox click.
- Right-click menu: `ui/editor/edit_menu.rs` (Cut, Copy, Paste, Bold, Italic, Link, Select All), shared with Source mode. Items are actions with `action_context` set to the editor, so they show their shortcuts. In Live, right-click outside the selection moves the cursor first. Source turns off gpui-kit's built-in menu (`set_context_menu_enabled(false)`), which is a native OS menu with code-editor items, so all menus in the app look the same.
- `keys.rs`: keyboard actions. The root uses gpui-kit's **`Input` key context**, so its bindings (arrows, Home/End, word jumps, delete-word, undo/redo, clipboard, select all, Enter, Tab) work with each OS's usual keys; we only handle the actions.
- `input.rs`: `EntityInputHandler` (typing, IME composition, emoji picker), converting the OS's UTF-16 ranges to UTF-8 byte offsets.
- `layout.rs`: one shaped `WrappedLine` per line (`text_system().shape_text` with a wrap width). The element uses a *measured* layout (`request_measured_layout`), because the height depends on the width. Also hit-testing (`offset_for_point`), caret position, Up/Down at a kept x, selection rectangles.
- `style.rs`: fonts and colors from the theme.
- Drawing rule: **no vector paths** (`paint_path`). GPUI keeps a window-sized GPU texture after the first one (tens of MB). Icons are SVG sprites (`paint_svg`), lines and boxes are quads.
- `element.rs`: paints code backgrounds, quote bars, rules, checkboxes, the selection, text backgrounds (inline code), text, placeholder and caret; registers the input handler; scrolls the caret into view.

**Rendering rules:**
- **Reveal on cursor:** every line the cursor or selection touches shows its raw markers (dimmed). Other lines hide them: `## Title` draws a large "Title", `**x**` a bold "x", `[label](url)` a link "label", `- item` a "• item", `- [x] done` a checkbox and "done".
- **Looks like Preview:** heading sizes and weights (28/21/17.5/16px, bold/semibold), foreground heading color, inline code on the accent background, links in the primary color, 14px square checkboxes, muted quotes with a 3px bar, and empty lines as tall as Preview's paragraph gap. Live, Source and Preview text all start 24px from the editor's left edge.
- **Code blocks:** monospace with a background; the fences stay visible. Words are colored by kind (keyword, string, comment, number, type, function, property...) from the fence's language, like Preview (§6.19).
- **Images:** a line that is only `![alt](path)` shows the picture (scaled down to the width, one image pixel per point like Preview); inline images and failed loads show the alt text like a link.
- **Tables:** `dotnote_core::live_table` finds tables (header, `| --- |` delimiter, body rows) and splits rows into cells. With the cursor outside a table it's drawn as a grid like the Preview's (`ui/editor/live/table.rs`): bordered cells, a semibold header on a shaded row, the delimiter row hidden, columns sized to their widest cell and shrunk to fit. Clicking a cell puts the cursor in that cell's text, which reveals the whole table as markdown.

**Preview checkboxes.** `preview.rs` installs a markdown block parser that turns lists containing tasks into a custom block, drawn with our own clickable checkboxes (the item text is rendered by a nested `TextView`). A click calls `EditorPane::toggle_task(offset)` through a `WeakEntity` captured by the renderer (actions don't reach the pane in Preview, since nothing there has focus).

Not done yet: page up/down, Cmd/Ctrl+click on links, laying out only visible lines for very large notes, and a manual IME check on Windows and Fedora.

### 6.11 Git sync (`dotnote-core/src/git.rs`, `git_sync.rs`, `ui/git_sync_dialog.rs`, `ui/sidebar/sync_footer.rs`)

Optional, per vault. The user enters a repository address (e.g. `https://github.com/you/notes.git`) in the Git Sync dialog, opened from the sidebar footer.

- **Uses the installed `git`** (`std::process::Command`), not a git library: Dotnote never handles passwords or tokens; signing in is whatever git already uses (macOS Keychain, Git Credential Manager, `gh auth login`, SSH keys). For `https://github.com/…` addresses, each run also passes `-c credential.https://github.com.helper=!"<gh>" auth git-credential` when the GitHub CLI is installed, so a `gh auth login` works even if gh is set to the SSH protocol (it then never ran `gh auth setup-git`); the user's git config isn't changed. Apps opened from the Finder/launcher don't get the terminal's `PATH`, so `gh` is also looked for in the usual install folders (`/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin`, `%ProgramFiles%\\GitHub CLI`). SSH addresses (`git@github.com:…`) use the user's SSH key/agent. Every run also passes `core.autocrlf=false`, so files sync byte for byte between Windows and other systems (Dotnote preserves each file's line endings itself). Every run sets `GIT_TERMINAL_PROMPT=0` so git fails instead of waiting for a password, and errors are rewritten into plain advice (`friendly_error`). On Windows git runs with `CREATE_NO_WINDOW` (the one `cfg(windows)` outside `platform.rs`, inside `dotnote-core`). If git isn't installed, the error says so.
- **Connect** (`git::connect`): `git init` (branch `main`) if needed, a default `.gitignore` (`.DS_Store`, `Thumbs.db`, Dotnote temp files; `.img` *is* synced), set `origin`, then a first sync that merges the remote's notes with the ones already in the folder (`--allow-unrelated-histories`). The vault is added to `Settings::synced_vaults`; the address itself lives in the vault's `.git/config`.
- **One sync** (`git::sync`): commit everything (`add -A`), find the remote's default branch (`ls-remote --symref`), fetch, merge, push. Commits and merges never sign (`commit.gpgsign=false`) and use a stand-in identity (`Dotnote <dotnote@localhost>`) if git has none.
- **Conflicts never lose text:** a file changed on both sides keeps this computer's version and saves the other as `Name (conflict YYYY-MM-DD).md` next to it (also for images); deleted-here/changed-there brings the file back; changed-here/deleted-there keeps it. The user gets a notification per copy.
- **When** (`GitSync` entity, owned by `Workspace`): on opening the vault, 60 s after the last edit (`EditorAreaEvent::NoteEdited`), every 5 min, on click of the sidebar status, and on quit (commit + a push that gives up after 5 s). Only one sync runs at a time; a request during one runs right after. Open notes are saved (`EditorArea::save_all`) before every sync, and all git work runs on a background thread.
- **After a pull**: the vault rescans, and open notes whose files changed reload (`EditorPane::reload_from_disk`) unless they have unsaved typing, which wins and is synced next time.
- **Already a repository** (e.g. a `git clone`): while sync is off, `GitSync` looks up the vault's own `origin` (`git::existing_remote`, which requires `<vault>/.git` so a parent folder's repository never counts). The dialog fills it in and says so, so turning on is one click.
- **Sidebar footer**: "Set Up Git Sync…" when off; otherwise "Synced N min ago" / "Syncing…" / "Sync failed · click to retry" (error in the tooltip) plus a git-branch button for the dialog (change the address, Turn Off). Not a gear, so it isn't mistaken for the app's Settings (§6.15). Turning off removes the remote; the `.git` history stays.
- **Clone from Git** (`dotnote-core/src/git_clone.rs`, `ui/clone_dialog.rs`): File menu, workspace switcher menu and the empty state. A modal asks for the repository address and a parent folder (text field + folder picker, remembered in `Settings::clone_folder`). The folder name comes from the address, is checked with `names::validate_name`, and must not exist yet. `git clone` runs on a background task with the same credential handling as sync; the form shows git's error inline. On success the new folder is opened as the workspace and, if "Keep it synced with git" is ticked (default), added to `synced_vaults`, so the existing-remote path above applies.
- Tests: `dotnote-core/tests/git.rs` syncs two vaults through a local bare repository (round trip, both-sides conflict, bad address, quit push, existing remote of a clone).

---

### 6.12 Locked notes (`dotnote-core/src/lock.rs`, `vault_lock.rs`, `ui/editor/locked.rs`, `ui/note_lock.rs`, `ui/unlock_dialog.rs`, `ui/change_password_dialog.rs`)

For notes holding credentials: the note is **encrypted on disk**, so it's unreadable in the vault folder and in its git remote.

- **Format:** a locked note is `Name.md.age`, ASCII-armored [age](https://age-encryption.org) (the `age` crate). It shows in the tree and tabs as `Name.md` with a lock icon; `node::is_markdown` and `paths::note_title` treat `.md.age` as a note, rename keeps the double extension, and git conflict copies become `Name (conflict DATE).md.age`.
- **One password per vault** (the UI says "workspace password", §6.14)**, protecting a vault key:** `.dotnote-lock.age` at the vault root holds a random age X25519 identity, encrypted with the password (age's scrypt passphrase recipient, ~1 s on purpose). Notes are encrypted to that key, so after one unlock, opening and saving locked notes is fast. The key file is hidden from the tree but synced by git (another computer needs it). Setting the password asks twice, needs ≥ 8 characters, and warns that it can't be recovered. A key file from before the rename (`.kunotes-lock.age`) is renamed to `.dotnote-lock.age` when the vault opens (`lock::migrate_old_key_file`).
- **Without Dotnote:** `age -d .dotnote-lock.age > key.txt` (asks the password), then `age -d -i key.txt "Name.md.age"`.
- **`VaultLock`** (owned by `Workspace`) holds the key in memory only while unlocked. It forgets it after 5 minutes without using a locked note (typing touches it), on `secondary-shift-l` / *Lock Notes Now* / the header's lock button, when another vault opens, and when the app quits.
- **In the editor** (`Secret`: `No` / `Hidden` / `Shown`): a locked note opens hidden (lock screen with *Unlock*) or, if unlocked, decrypted. Saving a shown note encrypts it (`lock::write_note` → `atomic_write`); a hidden one never saves. When the vault locks, a shown note saves with its own copy of the key, then its editors and preview are **rebuilt empty**, dropping the text and its undo history.
- **Lock / Remove Lock** (tree menu, `ToggleNoteLock`): asks for the password if needed, saves open notes, writes the other form (`lock_note` checks the encrypted copy opens before anything else happens), then `VaultStore::replace_note` moves the tab to the new path and the old file to the OS trash. The notification reminds that the old plain copy is in the trash and older versions may remain in git history.
- **Lock All Notes / Remove All Locks** (folder menu, `SetFolderLock`): the same for every note in the folder and its subfolders (hidden and symlinked folders skipped, like the tree). Asks for the password if needed, saves open notes, then `lock::convert_folder` runs in the background; notes already in the wanted form are skipped, and one failing note (e.g. `Name.md.age` already exists) doesn't stop the others. `VaultStore::replace_notes` moves every open tab (`last_moves` holds all of them) and trashes the old files; one notification sums up how many changed and the first failure. A folder isn't a lock of its own: new notes in it start unlocked.
- **Change Notes Password…** (File menu, `ChangeNotesPassword`): current password + new one twice. `lock::change_password` unlocks the vault key with the current password and rewrites only `.dotnote-lock.age` with the new one (`atomic_write`); the key stays the same, so locked notes aren't touched, and with git sync other computers pick up the new key file on their next sync. Afterwards notes are unlocked. Without a vault password yet, a notification says to lock a note first.
- **Touch ID (macOS, `biometric.rs`):** per-vault switch (`Settings.biometric_vaults`; Settings > Workspace > "Unlock with Touch ID", or the box in the unlock dialog). The **vault key** (`VaultKey::export` / `lock::key_from_export`), not the password, is kept in the login Keychain (`security-framework`, service "Dotnote vault key", one entry per vault folder). Unlocking asks for a fingerprint (`LAContext`, biometrics only), reads the key, and `VaultLock::set_key`s it. The unlock dialog asks for the fingerprint when it opens and has a "Use Touch ID" button; the password field is always there. A cancelled prompt does nothing; a failure shows its text and leaves the password path alone. Changing the password keeps Touch ID working (the key doesn't change). Everything blocks, so it runs in `background_spawn`. `platform::biometric_name()` gives the wording and is `None` elsewhere; other systems get a stub that says "not available" (Windows Hello isn't built).
  - **This is the light version.** The app asks for the fingerprint itself; the Keychain entry is not bound to it (that needs a Developer ID signature with keychain entitlements, and release builds are signed ad hoc). Another program running as the same user could read the entry without a fingerprint. The password stays the real protection. If the app gets a Developer ID, switch the entry to a `biometryCurrentSet` access control.
  - An ad hoc signature changes with every build, so after an update macOS may ask once to let the new build read the Keychain entry.
- Limits: plaintext is in memory while shown (not zeroized); file names aren't encrypted.
- Tests: `dotnote-core/tests/lock.rs` (password, round trip, wrong password, other vault's key, folder lock/unlock), `ui/note_lock_tests.rs` (lock an open note, encrypted autosave, lock hides the text, unlock restores it, folder lock moves open tabs).


### 6.13 App updates (`dotnote-core/src/update.rs`, `update_install.rs`, `updater.rs`, `ui/update_dialog.rs`)

Dotnote updates itself from this repository's **GitHub Releases**; there's no Dotnote update server.

- **Publishing** (`.github/workflows/release.yml`): pushing a tag `vX.Y.Z` (it must match the `Cargo.toml` version, or the workflow fails) builds and publishes a release with fixed asset names: `Dotnote-macos-arm64.zip` (the `.app`, zipped with `ditto`), `Dotnote-windows-x64.zip` (`Dotnote.exe`), `Dotnote-fedora-x86_64.rpm`, `Dotnote-x86_64.AppImage` (`packaging/linux/appimage.sh`, built on Ubuntu 22.04 so it runs on that glibc or newer; no libraries bundled), and `SHA256SUMS`. The `.dmg` (macOS) and `Dotnote-<version>-windows-x64-setup.exe` (Inno Setup, `packaging/windows/dotnote.iss`) are also attached for first installs. The Windows installer installs per user into `%LOCALAPPDATA%\Programs\Dotnote` (no admin), so the updater can replace the exe there.
- **Uses installed programs**, like git sync: `curl` for HTTPS (built into macOS, Windows 10+, Fedora), `ditto` (macOS) and `tar` (Windows) to unpack. No HTTP or TLS library is linked in. On Windows they run with `CREATE_NO_WINDOW`.
- **Check** (`update::fetch_latest_release`): `GET api.github.com/repos/…/releases/latest`; 404 means nothing released yet. A release is offered when its tag is a higher `major.minor.patch` than `CARGO_PKG_VERSION`. Drafts and pre-releases are never offered.
- **When** (`Updater` entity, owned by `Workspace`): once, 5 s after launch, in release builds with `Settings::check_for_updates` on (default; quiet unless there's an update), and on *Dotnote → Check for Updates…* (always reports the result).
- **How this copy was installed** (`update_install::InstallKind`, decided by `InstallKind::detect`, unit-tested): macOS app, Windows exe; on Linux an **AppImage** (the runtime sets `APPIMAGE` to the `.AppImage` file), the **Copr** package (built with `DOTNOTE_PACKAGED_BY=copr`, read with `option_env!`), the **GitHub rpm** (`/usr/bin/dotnote`), or anything else (e.g. `cargo run`), which can't update itself. The kind picks the release asset (`InstallKind::package_name`).
- **Copr** (`packaging/linux/dotnote.spec`, `.copr/Makefile`): the dnf repository `kurodev/dotnote` builds the rpm from source for each tag; the release workflow's `copr` job starts it (`copr-cli buildscm --commit <tag>`, API token in the `COPR_CONFIG` secret). Auto-rebuild on push is off, so unreleased `main` never ships. dnf updates it, so the app still checks GitHub but the dialog shows `sudo dnf upgrade --refresh dotnote` instead of *Install Update*.
- **Install** (`update::download_and_install`, background thread) after the user clicks *Install Update*: download `SHA256SUMS` and this system's package into a temp folder, **refuse it if the SHA-256 doesn't match**, then:
  - macOS: unpack next to the running `Dotnote.app`, rename the running app aside, rename the new one in, remove the old one. Only a bundled app updates itself (a dev build says so).
  - Windows: unpack, rename the running exe to `Dotnote.exe.old` (allowed while running), move the new exe in. The `.old` file is removed on the next launch.
  - GitHub rpm: `pkexec dnf install -y <rpm>` (system password prompt).
  - AppImage: copy the new file next to the running one, make it executable, and rename it over the old one (`install_appimage`). Linux keeps the running app's file open, so the app goes on until it restarts from the same path. A folder the user can't write to (e.g. `/opt`) gets an error that says to move the AppImage or download it by hand.
  - A failed swap renames the original back, so the app is never left missing.
- **Restart**: a dialog offers *Restart Now* → `cx.set_restart_path(path)` + `cx.restart()`. GPUI quits (running the save-on-quit handlers, so open notes are saved), waits for the process to exit, then starts the new version. *Later* keeps working; the new version starts next time.
- Limits: the checksum guards against damaged downloads, not a compromised GitHub account (no separate signing key yet). macOS packages are ad-hoc signed; the updater's download isn't quarantined, so no Gatekeeper prompt. Intel Macs and Linux ARM have no package yet.
- Tests: `update.rs` unit tests (release JSON, version compare, checksum lines); `update_install.rs` unit tests (install kind, package names); `dotnote-core/tests/update.rs` (swap, rollback, AppImage replace, SHA-256, cleanup; an ignored test calls GitHub).

### 6.14 Workspaces: switching vaults (`dotnote-core/src/recent_vaults.rs`, `ui/sidebar/vault_switcher.rs`)

The UI calls a vault a **workspace**; the code keeps the word `vault` (`Workspace` is already the root view). One workspace is open at a time.

- **Recent list** (`RecentVaults`, in `Settings::recent_vaults`): every opened vault moves to the front; at most 10, older ones drop off. Each entry keeps that vault's open tabs (§6.10). Labels are the folder name, plus the parent folder in parentheses when two share a name (`RecentVaults::labels`).
- **Switcher** at the top of the sidebar: the open workspace's name with a chevron. Its dropdown lists the recent workspaces (the open one checked; click to switch), then *Collapse Folders*, *Open Workspace…* (the folder picker, `dialogs::pick_vault_folder`) and *Close Workspace*. Items call `VaultStore` directly rather than dispatching actions, because the open menu holds the focus.
- **File › Open Recent** lists the same workspaces (`OpenRecentVault { path }`) and *Clear Recent* (`ClearRecentVaults`). `Workspace` rebuilds the app menus (`app::install_menus`) when the list's paths change.
- **Switching** is `VaultStore::open_recent` → `open_vault`, so it does what opening a folder does: open notes are saved and their tabs closed, the vault lock forgets its key, git sync follows the new vault, and the new vault's tabs come back. A folder that no longer exists is reported and dropped from the list.
- Tests: `recent_vaults.rs` unit tests (order, cap, tabs kept, labels, JSON shape); `dotnote-core/tests/settings.rs` (old top-level tabs move into the list); `ui/editor_area/editor_area_tests.rs` (switching saves typing and brings back each vault's tabs; a missing folder is dropped).

### 6.15 Settings dialog (`ui/settings_dialog.rs`)

Opened with *Dotnote › Settings…* or `secondary-,` (`OpenSettings`). It only gathers settings that already exist; it is not a place to add new options. Choices the app remembers by itself (view mode, sidebar width and visibility) stay where they're used.

- **General:** Theme (System / Light / Dark with icons, a segmented control, `ui/segmented_control.rs`; same as the *Theme* menu, which stays) and *Check for updates at launch* (`Settings::check_for_updates`, a switch; before this it had no UI).
- **Daily notes** (the open workspace; `ui/daily_settings.rs`, §6.16): folder and template note.
- **Workspace** (the open one): its name and path; Git sync (On/Off, *Git Sync…* opens §6.11's dialog); Notes password (*Change…* opens §6.12's dialog); Recent workspaces (*Clear* empties the switcher list except the open one). Without an open workspace, a short hint.
- The dialog content is rebuilt on every frame (gpui-kit calls the `open_dialog` builder in `Root`'s render), so it reads `SettingsStore` directly and keeps no copy. Controls save, then `window.refresh()` so it redraws. Buttons that open another dialog close this one first, so dialogs don't stack.
- Tests: `ui/settings_dialog_tests.rs` (opens; theme and update switch change the settings).

### 6.16 Daily notes (`dotnote-core/src/daily.rs`, `template.rs`, `daily_note.rs`, `ui/daily_settings.rs`)

Same behaviour as Dotnote for Android, and Obsidian's Daily notes with its defaults, so one vault works in all three.

- **File > Today's Note** / `secondary-shift-d` (`OpenDailyNote`) opens today's note: `<folder>/YYYY-MM-DD.md` in the vault, local date. If it doesn't exist, the folder and the note are created (`create_new`, so a note that appeared meanwhile, for example through sync, is never overwritten) and it opens in a permanent tab with the editor focused (`VaultStore::note_created`). If only its locked twin (`.md.age`) exists, that one opens.
- **Settings per workspace** (`DailySettings`, stored with the vault in `recent_vaults`, so they follow it): the folder (default `Daily`; `Journal/Daily` works, empty is the vault's top folder; an invalid name such as `a:b` falls back to `Daily`) and an optional template note (a vault-relative path; a missing, locked, non-text or outside-the-vault template is ignored). Edited in Settings, saved as you type.
- **Template placeholders** (`template::render`, Obsidian's): `{{title}}` (the date), `{{date}}` (`2026-11-26`), `{{time}}` (`14:05`), `{{date:FORMAT}}` / `{{time:FORMAT}}` with a Moment.js format (`YYYY YY MMMM MMM MM M dddd ddd DD D HH H hh h mm m ss s A a`, `[literal]`). Names are case-insensitive. Unknown placeholders stay as typed. Day and month names are English (no i18n yet). Default template: `# {{title}}\n\n`.
- Creating the one small file happens on the UI thread, like new notes made in the tree.
- Tests: `dotnote-core/src/template.rs` and `daily.rs` (units), `tests/daily.rs` (real folders, locked twin, bad settings, JSON), `daily_note_tests.rs` (the shortcut creates and opens it, a second press leaves the text alone).

### 6.17 Version history (`dotnote-core/src/history.rs`, `history_store.rs`, `ui/version_history_dialog.rs`)

Same behaviour as Dotnote for Android (`NoteHistory.kt`).

- **Where:** copies of earlier texts live in the app's data folder (`history/` under the OS data dir, or `$DOTNOTE_CONFIG_DIR/history`), **never in the vault**, so they aren't synced by git or seen by other apps. One folder per vault and note (`<hash of vault path>/<hash of the note's path inside the vault>/`), holding `path.txt` and `<millis>.md` files; the number is the version's time.
- **What is recorded:** every successful save of a plain note (`EditorPane::save_now`, `record_version`, on a background thread; `NoteHistory` clones share a mutex). A save within 10 minutes of the last one replaces it (a burst of typing is one version); a later one adds a version. The text that was on disk before an editing session, or after a change from outside (a git pull), is kept as its own version (`<millis>-k.md`, never replaced), so the first edit can be undone. At most 50 versions per note; the oldest go first. Identical text isn't recorded twice.
- **Locked notes have no history** (their text would sit there unencrypted): nothing is recorded for them, and locking a note deletes its history (`VaultStore::replace_notes`). Notes that can't be saved (not UTF-8) have none either.
- **Rename and move** carry the history along, for a note or a whole folder (`VaultStore::rename` / `move_into` call `NoteHistory::moved`). Trashing a note leaves its history in place.
- **UI:** *File › Version History…* (`OpenVersionHistory`) and a clock button in the editor header (not shown for locked notes). The dialog (660 px) saves the pending text first, then lists the versions newest first ("Today 14:05 · latest", "Yesterday 09:30", "4 Mar 2026, 14:05", with the length) beside a read-only preview of the selected one. *Restore This Version* keeps the newest version as it is (`keep_latest`), puts the chosen text in the editor (`EditorPane::restore_text`, not an edit by itself) and saves it, so the restore is a version too and can be undone from the list.
- Not done: history of a vault isn't deleted when the vault leaves the recent list (`NoteHistory::delete_vault` exists for it).
- Tests: `history.rs` units (burst merge, kept versions, outside changes, 50-version cap, moves, delete, char boundaries, names), `ui/editor/editor_tests.rs` (saves are recorded, restore, history follows a rename).

---

## 7. Data integrity


### 6.18 Export as PDF (`dotnote-core/src/export.rs`, `export_note.rs`)

- *File › Export as PDF…* (`ExportPdf`) turns the active note's current text into one HTML page, saves it as `<temp>/dotnote-export/<name>.html` and opens it in the default browser, whose print dialog (opened by a tiny script in the page) saves the PDF. No PDF engine or fonts are bundled.
- `export::note_html`: `markdown` crate (CommonMark + GFM + math; raw HTML in a note is escaped), formulas drawn by `math::render` and inlined as SVG (same rules as the editor: "$5 and $10" stays text; a line that is just `$$ x $$` is a block), local images inlined as `data:` URIs (percent-encoded names work; web images stay links).
- **No browser header or footer** (date, title, file address, page number): `@page{margin:0}` leaves the browser no room for them (the date/title/address come from the print dialog, not from the page, and Safari has no page-number margin boxes, so there is no page number). The paper margins come from the page itself: side padding, and a `thead`/`tfoot` spacer table that repeats on every printed page.
- Locked notes are refused: the page would put their text unencrypted in the temp folder. Building the page runs on a background thread.

### 6.19 Code block highlighting (`dotnote-core/src/code_highlight/`, `code_languages.rs`, `live_code.rs`, `ui/editor/code_style.rs`)

- A small scanner, not a parser, ported from Dotnote for Android (`CodeHighlight.kt`) so a block looks the same on both. `code_highlight::tokens(code, info)` returns non-overlapping `CodeToken { start, end, kind }` (UTF-8 byte offsets) for the fence's language word (`kotlin`, `ts`, `py`, `sh`, `yaml`, `html`, `css`, `sql`, `diff`... 24 languages with aliases; case-insensitive; unknown or missing language: only strings and numbers). Files: `mod.rs` (types, helpers), `source.rs` (strings, comments, numbers, words), `keys.rs` (YAML/TOML keys, annotations, attributes, `#include`), `markup.rs` (HTML/XML, diff, markdown).
- Colors come from the theme's syntax colors (`CodeColors::from_theme`: `keyword`, `string`, `comment` (italic), `number`, `constant`, `type`, `function`, `property`, `tag`; added/removed lines use the success/danger colors), so light and dark both work.
- **Preview/Split:** gpui-kit's `code_block_highlighter` callback gets each block's code and language. **Live:** a block is scanned as a whole (strings and comments span lines) by `live_code::line_tokens`, which files the tokens by line; `live/layout.rs` turns them into text runs. **PDF export:** `export.rs` writes the same tokens as inline `<span style="color">` in a fixed light palette. **Source mode** is unchanged (it highlights markdown itself).
- No tree-sitter grammars are added: they'd cost build time and binary size for every language. A language is a few lines in `code_languages.rs`.

### 6.20 Header menus (`ui/editor/drawing.rs`, `ui/sidebar/mod.rs`)

- **`+` in the sidebar header:** New Note, New Folder, Today's Note.
- **`…` in the editor header:** Rename, Find & Replace, Export as PDF, Version History (not for locked notes), Lock Note / Remove Lock, Move to Trash (red). Rename and Trash use `RenameNote { path }` / `TrashNote { path }`, so they act on the open note, not on whatever is selected in the tree. A menu gives focus back to where it was when it closes, so the workspace starts the rename a moment later (`Workspace::later`), or the name field would lose focus at once and cancel.
- **Find & Replace** (`FindInNote`, `secondary-f`, also in File): the panel belongs to gpui-kit's Source editor (it has its own `secondary-f` there). From Live or Preview the workspace switches to Source first, then opens the panel. Live has no find of its own yet.
- Every icon used must be embedded: `assets.rs` has a test that loads each one.

### 6.21 Fonts (`fonts.rs`, `assets/fonts/`)

- **Geist** for text and **Geist Mono** for code and labels, the families Dotnote for Android uses (Doto, Android's display font, isn't used: it needs 24 px or more, and desktop has almost no text that big). `fonts::register` adds the files with `cx.text_system().add_fonts` at startup, and `dotline_palette::apply` sets `theme.font_family` / `mono_font_family`, so every view, Live, Source and Preview follow.
- **Static files, not the variable ones.** GPUI doesn't apply a variable font's weight axis (bold and headings came out regular). `packaging/make_fonts.py` cuts static instances from Android's variable fonts: Geist Regular, Medium, SemiBold, Bold, Italic, Bold Italic; Geist Mono Regular, Bold, Italic (about 0.9 MB in the binary). Geist has no italic design, so the italics are the upright letters slanted 9 degrees (`CoreText` doesn't fake an oblique).
- **Doto** (Bold only, `fonts::DISPLAY`) is for the big titles of the empty states and the lock screen: capitals at 24 px, the smallest size it is read at. Never body text, and not for text that can hold any character (the note's name stays in Geist: the header and tab show it).
- **Dot art** (`ui/dot_art.rs`, ported from Android's `DotArt.kt`, same patterns): a picture drawn as a grid of round dots, one char per dot (`X` ink, `R` the red accent `dotline_palette::ACCENT`, `.` unlit at half the field border color, space = hole), half a dot apart, every picture at one size (`DOT_SIZE`, 6 px; Android uses 8 dp). Patterns: note page (no workspace, no file), padlock with a red keyhole (locked note, the title is "LOCKED"), magnifier (no matches). Android also has an empty-folder picture; desktop has no use for it yet.
- Checked on macOS. Windows and Linux use another font backend; look at bold and italic there before a release.
- License: SIL OFL 1.1, noted in `assets/fonts/README.md`.

### 6.22 Opening notes from outside (`dotnote-core/src/open_request.rs`, `open_paths.rs`)

- **Sources:** macOS Finder ("Open With", double-click when Dotnote is the default) sends `file://` URLs to `Application::on_open_urls`, at launch or while running; `packaging/macos/Info.plist` declares `CFBundleDocumentTypes` (markdown as `Alternate`, folders as `None` rank) so Finder lists Dotnote. Linux/Windows pass paths on the command line (`.desktop` has `Exec=dotnote %F`, `MimeType=text/markdown;`; the Windows installer registers a `Dotnote.Markdown` ProgID under `.md\OpenWithProgids` and `Applications\Dotnote.exe`, per user, so Explorer's "Open with" lists Dotnote without taking over the default). A drop of files from Finder / Explorer onto the window arrives as `ExternalPaths` on the workspace's `on_drop`.
- **Channel:** the OS callback has no `App`, so `main.rs` sends paths down a `futures` mpsc channel; `open_paths::listen` (spawned in `app::run`) opens each batch in the main window.
- **Rules:** a folder opens as the workspace (`open_recent`). A note inside the open workspace opens like the quick switcher (`open_note`). Any other note opens in a permanent tab where it is: never copied or moved into the vault, and the workspace stays. Its pane uses the note's own folder as `vault_root` (breadcrumb, images, history key; `VaultStore::history_root` uses the same rule when it renames or trashes). It never becomes the tree selection. The note menu's Rename opens `ui/rename_dialog.rs` (renamed in place through `VaultStore::rename`, the tab follows); Version History reads the pane's `vault_root`; Lock Note is hidden (the vault password is only for vault notes) and `ToggleNoteLock` ignores such a note. Its tab isn't restored next launch (`restore_tabs` keeps only notes inside the vault) and it closes when the workspace switches. Their folders are watched (non-recursive, `watcher::watch_folders`, one OS watcher rebuilt when the set of folders changes; `ui/editor_area/outside_notes.rs`): a note deleted or renamed elsewhere loses its tab without being written back, the others reload. A file already open under another spelling (`..`, symlink) reuses its tab (`EditorArea::open_tab_for`, canonical compare). Non-markdown files are refused with a notification.
- **Reload on outside change (all notes):** after every vault rescan (`VaultEvent::TreeChanged`) open notes reload from disk unless they have unsaved typing (`EditorPane::reload_from_disk`; save is synchronous on the UI thread, so a clean pane always matches disk). An outside edit made while the user is typing is still overwritten by the next autosave.
- **One Dotnote at a time** (Windows, Linux, release builds; `platform::hands_off_to_running_app`): the running app listens on a localhost port written to `instance.port` next to `settings.json` (`single_instance.rs`, a plain thread since `accept` blocks). A new launch connects, sends `dotnote-open-v1` plus one path per line (`dotnote-core/src/instance.rs`), waits for `dotnote-ok`, and quits; no answer (stale file, port reused by another program) means it starts normally. Paths go down the same channel as Finder's. macOS needs none of this: Launch Services sends files to the running app. Off in debug builds so `cargo run` never hands off to an installed copy. Update restarts are safe: GPUI starts the new process only after the old one exits.

### 7.1 Save pipeline (`ui/editor/mod.rs`)

```
InputEvent::Change ─► dirty = true; schedule_save()
                          │  replacing `save_task` drops (cancels) the previous timer
                          ▼
                 cx.spawn: timer(500ms) ─► save_now()
save_now(): if dirty && can_save → atomic_write(path, line_ending.apply(text))  (UI thread)
```

The write itself runs on the UI thread, on purpose. Notes are small, so it takes well under a frame, and a single writer means two saves can never race on the same temp file.

When to save immediately (`save_now`):
- another note gets selected. The workspace saves the old pane first, unless its file no longer exists: a deleted note must not be written back.
- the open note is renamed or moved. The pane isn't recreated; `VaultStore::last_moves` lets the workspace call `set_path`, so unsaved typing follows the note.
- `cx.on_app_quit`, and when the window closes (the app quits when its only window closes).
- `secondary-s`, as an explicit "save now".

Files that aren't valid UTF-8 open read-only (`can_save = false`) and are never written.

`atomic_write`: write to `.<name>.dotnote.tmp` in the same directory, `fsync`, then rename over the target. `std::fs::rename` replaces existing files on Windows too. The temp name starts with a dot, so the tree scanner skips it.

### 7.2 Watcher (`watcher.rs`)

- `watch_os` (no GPUI, tested with real files) runs `notify-debouncer-full` recursively on the vault with a 500ms debounce. It reports a change only if some event path is visible, meaning no part below the vault root starts with `.`. That skips `.git` churn and our own `.name.dotnote.tmp` save files.
- Event paths are compared against both the opened path and its canonical form, because the OS may report the real path (macOS `/var` → `/private/var`, symlinked vaults). Canonicalizing alone would break Windows (`\\?\` prefix).
- `start` sends signals over a `futures` channel to a `cx.spawn` loop that calls `VaultStore::refresh`, which scans in the background.
- After each rescan, `forget_missing_paths` drops a selection or expanded folder whose path is gone. A note deleted outside the app therefore closes, and the workspace doesn't write it back.
- On a watcher error (e.g. the Linux inotify limit): log it, show one notification ("Live sync is unavailable…"), keep working.
- UI tests call `VaultStore::disable_live_sync`, because the watcher's OS thread breaks GPUI's deterministic test scheduler.

### 7.3 External changes to the open file

Open notes follow changes made on disk (since 1.4): vault notes after every vault rescan (`VaultEvent::TreeChanged`), notes opened from outside the vault through their folder watcher (§6.22), and after a git sync. `EditorPane::reload_from_disk` skips a note with unsaved typing, so typing is never thrown away; saving is synchronous on the UI thread, so a clean editor always matches the disk.

Still out of scope: if another app changes a note while the user is typing in it (before the debounced autosave), the autosave overwrites that outside edit. A later improvement would compare the mtime before saving and ask.

---

## 8. Cross-platform concerns

### 8.1 Keybindings

Use GPUI's `secondary-` modifier, which is `cmd` on macOS and `ctrl` on Windows and Linux, for every app shortcut. Never hard-code `cmd-`.

| Action | Binding | Context |
|---|---|---|
| Open workspace (vault) | `secondary-o` | Workspace |
| New file | `secondary-n` | Workspace |
| New folder | `secondary-shift-n` | Workspace |
| Quick switcher | `secondary-k`, `secondary-shift-o` | Workspace |
| Settings | `secondary-,` | Workspace |
| Save now | `secondary-s` | EditorPane |
| Toggle sidebar | `secondary-\` | Workspace |
| View: Live / Source / Split / Preview | `secondary-1` / `secondary-2` / `secondary-3` / `secondary-4` | Workspace |
| Cycle view mode | `secondary-e` | Workspace |
| Bold / Italic / Link | `secondary-b` / `secondary-i` / `secondary-shift-k` | Editor |
| Delete selection | `backspace`, `delete`, `secondary-backspace` | FileTree |
| Rename selection | `f2` (all platforms; `enter` opens/toggles instead) | FileTree |
| Quit | `cmd-q` (macOS), `ctrl-q` (Linux), `alt-f4` (Windows, provided by the OS) | global |

### 8.2 Filenames (`dotnote_core::names`)

Rename and create reject, with a readable error:
- empty or whitespace-only names, `.` and `..`,
- path separators `/` and `\` (prevents escaping the parent dir),
- on **all** platforms, Windows-invalid characters `< > : " | ? *` and control characters (vaults move between OSes via git, Dropbox, and similar),
- Windows reserved names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, case-insensitive, with or without an extension),
- names ending in a space or a dot.

**Case-only renames** (`note.md` → `Note.md`) on case-insensitive filesystems (the macOS and Windows defaults): rename via a temporary name so the collision check doesn't block it.

### 8.3 Scanning

- Include directories and files whose extension is `md` (case-insensitive). Skip anything whose name starts with `.` (covers `.git`, `.obsidian`, and our temp files).
- **Don't follow directory symlinks** (prevents cycles). Symlinked `.md` files are shown.
- Unreadable directories are shown empty, not as an error.

### 8.4 OS integration labels (`platform.rs`)

| | macOS | Windows | Linux |
|---|---|---|---|
| Reveal | "Reveal in Finder" | "Show in Explorer" | "Open Containing Folder" |
| Trash wording | "Move to Trash" | "Move to Recycle Bin" | "Move to Trash" |
| App menu | native menu bar via `cx.set_menus` | menu in the title bar | menu in the title bar |
| Window buttons | traffic lights | gpui-kit `TitleBar` controls | GNOME-style (`ui/window_buttons.rs`), or the window manager's |

### 8.5 Linux (Fedora) runtime requirements
A Wayland or X11 session with a working Vulkan driver (`vulkan-loader` plus Mesa or the vendor driver). The folder picker uses the XDG desktop portal. Fedora Workstation ships `xdg-desktop-portal-gnome`; the KDE spin ships `xdg-desktop-portal-kde`. Distribution is `.rpm`.

---

## 9. Error handling

- `dotnote-core` returns `Result<T, CoreError>` (`thiserror`), with variants such as `NameInvalid(reason)`, `AlreadyExists(path)`, `MoveIntoSelf`, and `Io(io::Error)`.
- `VaultStore` turns errors into `VaultEvent::Error`, and `Workspace` shows them with `push_notification`.
- Nothing is silently swallowed except "file vanished during scan", which is expected during external churn.

---

## 10. Feature summary

| Area | Features | Spec |
|---|---|---|
| Vault | Open a folder via the native picker, reopen the last vault on launch; switch between recent vaults ("workspaces") with their tabs | §4.1, §4.3, §6.14 |
| File tree | Folders + `.md` only, folders first, natural sort; click to select (a folder click also expands it); keyboard nav; drag-and-drop move; context menu | §6.2, §8.3 |
| File ops | New note / folder and rename, named inline in the tree (auto `.md`, validated, taken names refused), delete to OS trash with confirmation | §4.1, §6.2, §6.7, §8.2 |
| Editor | Live (realtime formatter), Source (highlighted raw markdown), Split, Preview modes on one text buffer; formatter bar, breadcrumb, status bar (Ln/Col, characters) | §6.3, §6.4, §6.9 |
| Preview | CommonMark: headings, emphasis, inline code, code blocks, nested lists, task lists, blockquotes, links, rules, LaTeX math (`$x^2$`, `$$...$$`); selectable text | §6.5 |
| Saving | Debounced atomic autosave, flushed on switch and quit | §7.1 |
| Quick switcher | Filter all notes by name, and by the text inside them (snippets), keyboard driven | §6.6 |
| Tabs | Several notes open; preview tabs; pin, close variants, drag to reorder, copy path, reveal; restored on launch | §6.10 |
| Live sync | Changes made outside the app appear in the tree | §7.2 |
| Git sync | Optional: sync the vault with the user's git remote (auto + manual), conflicts kept as copies | §6.11 |
| Locked notes | Encrypt notes with credentials (age, one vault password), one note or a whole folder, auto-lock after 5 min | §6.12 |
| Updates | Check GitHub Releases at launch and on demand; download, verify (SHA-256), install, restart (AppImage too); the Copr package is updated by dnf | §6.13 |
| Layout | Resizable, toggleable sidebar; view mode and sidebar width remembered; theme System / Dark / Light | §5, §4.3 |
| Version history | Earlier texts of a note, kept in the app's data folder (not in the vault); read them and restore one | §6.17 |
| Code block colors | Words in fenced code blocks colored by language (Live, Preview, PDF) | §6.19 |
| Export as PDF | The note as a printable page in the browser (formulas and images included) | §6.18 |
| Daily notes | Today's note in one key (`secondary-shift-d`), from an optional template with Obsidian placeholders; folder and template per workspace | §6.16 |
| Open from outside | Finder "Open With" / double-click, drag from Finder or Explorer, `dotnote file.md`: notes open in a tab without joining the vault; folders open as the workspace | §6.22 |
| Settings | One dialog for theme, update checks, daily notes, and the open workspace's sync / password / recent list | §6.15 |

---

## 11. Open questions (Phase 0 spike results)

Answered from crate source.

| # | Question | Result |
|---|---|---|
| 1 | Editor API | `EditorState` + `.language("markdown")`, `.line_number(false)`, soft wrap on by default. Byte offsets. No public range replace: select the range, then `replace` (undoable). |
| 2 | TextView | Renders task lists (display-only), heading-size and code-block style hooks, link handler. Blockquote style is fixed (muted + left border), which we accept. No pulldown-cmark fallback needed. |
| 3 | `secondary-` | Supported. |
| 4 | Double-click | `ClickEvent::click_count()`. |
| 5 | Drag and drop | `on_drag` / `on_drop` / `drag_over` exist; `ListItem` supports them. Runtime check inside `uniform_list` pending. |
| 6 | ToggleGroup | Multi-select; re-clicking unchecks. View mode derives the changed index and ignores un-checking the active mode. |
| 7 | App menu Win/Linux | `AppMenuBar` component, fed via `GlobalState::set_app_menus`. |
| 8 | Theme sync | `Theme::sync_system_appearance` + `cx.observe_window_appearance`; a fixed choice uses `Theme::change(ThemeMode::Light/Dark, ..)`. |
| 9 | Folder picker | `prompt_for_paths` returns a oneshot receiver; `Err` shows a notification. Fedora runtime check pending. |
| 10 | Live stage A styling | Color, weight, italic per capture; no per-capture font size. Must use the unstyled `gpui_base::input::Editor` + `set_editor_style`, because the styled component forces the global highlight theme. |
| 11 | Live stage B input | `EntityInputHandler` with **UTF-16** ranges; reference `gpui-pre/examples/input.rs`. IME runtime check on Windows/Fedora pending. |
| 12 | Clickable title bar controls | `TitleBar` marks its row `WindowControlArea::Drag`. On Windows any hitbox stack containing it answers `HTCAPTION`, so the OS eats clicks. Wrap each clickable child in `div().occlude()` (as `AppMenuBar` does). |
| 13 | Checked menu items | `MenuItem::action(..).checked(bool)` and `MenuItem::submenu(Menu)` work in the native menu and in `AppMenuBar`. `AppMenuBar` copies the menus once; call `AppMenuBar::reload` after `set_app_menus`. |
| 14 | Window buttons | gpui-kit draws minimize/maximize/close as squares `TITLE_BAR_HEIGHT` (34 px) wide, only those `window.window_controls()` allows, and on Linux only with client-side decorations. `TitleBar` can't hide them, so Linux uses its own bar. `cx.button_layout()` gives GNOME's layout (`None` off Linux). `group_active` needs a stateful (`.id(..)`) element. |
| 15 | Dropdown menu on a button | `gpui_kit::component::menu::DropdownMenu` (`button.dropdown_menu(\|menu, window, cx\| ..)`), built each time it opens. `PopupMenuItem::new(label).checked(..).on_click(..)`. While the menu is open it holds the focus, so an item's action dispatch may not reach the workspace's handlers: items call entities directly (§6.14). |
| 16 | Dialog content | `window.open_dialog` keeps the builder closure and calls it on every render of `Root`, so a dialog can read live state (§6.15). After changing state that `Root` doesn't observe, call `window.refresh()`. Dialogs stack (`active_dialogs`); `close_dialog` closes the top one. |
| 17 | `Switch` | Controlled: `.checked(value)` shows what it's given; `.on_change(\|checked, window, cx\| ..)` must save the new value and redraw. |
| 18 | `.test_support()` type | With the `test-support` feature (UI tests) it wraps the element (`Observed<E>`); without it, it returns `E`. A helper that returns such an element must return `impl IntoElement + StatefulInteractiveElement`, not `Stateful<Div>` (`ui/segmented_control.rs`). |
