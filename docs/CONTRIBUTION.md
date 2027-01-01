# Contributing

This guide covers setting up the project, building it, and the rules for changes. Read [ARCHITECTURE.md](./ARCHITECTURE.md) for the design.

---

## 1. Prerequisites

All platforms need **Rust ≥ 1.92** via [rustup](https://rustup.rs/). `rust-toolchain.toml` pins the exact version, and rustup installs it automatically.

### macOS (15+)
```bash
xcode-select --install
xcode-select -p        # must print a developer directory
```

### Windows (10+)
- Visual Studio 2022 Build Tools (or Community) with the **"Desktop development with C++"** workload, which includes MSVC and the Windows SDK.
- Use the **MSVC** Rust toolchain, not GNU. `rustup show active-toolchain` should end in `-msvc`.
- CMake on `PATH` (`cmake --version`).

### Linux (Fedora)
Fedora is the supported Linux target.
```bash
sudo dnf install -y gcc gcc-c++ clang cmake pkgconf-pkg-config \
  fontconfig-devel wayland-devel webkit2gtk4.1-devel \
  libxkbcommon-x11-devel libxcb-devel libX11-devel \
  openssl-devel libzstd-devel vulkan-loader vulkan-validation-layers vulkan-tools
```
- CI builds with this list in a `fedora:latest` container (plus `vulkan-loader-devel` for linking). Running the app still needs a check on a real Fedora desktop.
- Running the app needs a Wayland or X11 session and a **working Vulkan driver** (`vulkaninfo` should succeed).
- The folder picker needs the XDG desktop portal. Fedora Workstation includes `xdg-desktop-portal-gnome` and the KDE spin includes `xdg-desktop-portal-kde`.
- Other distros aren't supported, but equivalent packages should work.

---

## 2. Build and run

```bash
cargo run -p dotnote                       # debug build of the app
cargo run -p dotnote --release             # release build
RUST_LOG=dotnote=debug cargo run -p dotnote  # verbose logging
cargo test --workspace                     # all tests
cargo test -p dotnote-core                 # fast pure-logic tests only
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

Windows PowerShell: `$env:RUST_LOG="dotnote=debug"; cargo run -p dotnote`

**Separate dev settings:** `DOTNOTE_CONFIG_DIR=/tmp/kn-dev cargo run -p dotnote` keeps settings (last vault, view mode) in that folder instead of your real ones. Use it when testing with a throwaway vault while your normal Dotnote is in use.

**Rebuild on save** (GPUI has no hot reload): install [bacon](https://dystroy.org/bacon/) once (`cargo install --locked bacon`), then:

```bash
bacon dev-win   # Windows: run the app, restart it after every save
bacon dev       # macOS / Linux
bacon           # check;  `bacon clippy`, `bacon test` also work (c = clippy)
```

The `dev` jobs keep settings in `.dev-config/` (git-ignored), so your real Dotnote settings stay untouched. Their `kill` command stops the whole process tree: a leftover app would keep its window open, and on Windows would lock `dotnote.exe` so the next build can't link. Jobs are in `bacon.toml`.

The first build is slow because GPUI is large. Framework crates are built at `opt-level = 3` even in debug (see `[profile.dev.package]` in the root `Cargo.toml`), which makes the first build slower but keeps the debug app responsive.

**Testing "Open With" and one-window hand-off** (ARCHITECTURE §6.22): Finder only offers apps with `CFBundleDocumentTypes`, so on macOS test a bundle: `packaging/macos/bundle.sh`, then `open --env DOTNOTE_CONFIG_DIR=/tmp/kn-dev -a target/release/bundle/macos/Dotnote.app Note.md` (run it again with another note: it must open as a tab in the same window). Afterwards remove the test bundle from Finder's list: `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u target/release/bundle/macos/Dotnote.app`. On Windows and Linux the hand-off to a running Dotnote is off in debug builds (so `cargo run` never sends notes to your installed copy): use `cargo run --release -p dotnote -- Note.md` twice.

A test vault: open `fixtures/sample-vault/`. Its `Example.md` uses every markdown element the preview must render.

### Packaging

| OS | Command | Output |
|---|---|---|
| macOS | `packaging/macos/bundle.sh` | `target/release/bundle/macos/Dotnote.app` + `.dmg` + `Dotnote-macos-arm64.zip` (updater package) |
| Windows | `cargo build --release -p dotnote` | `target/release/dotnote.exe` (icon embedded) |
| Fedora | `cargo build --release -p dotnote && cargo generate-rpm -p crates/dotnote` (`cargo install cargo-generate-rpm` once) | `target/generate-rpm/*.rpm` |
| Linux (any) | `packaging/linux/appimage.sh` | `target/release/bundle/appimage/Dotnote-x86_64.AppImage` |

**Copr (dnf repository).** Fedora users can install with `sudo dnf copr enable kurodev/dotnote && sudo dnf install dotnote`; dnf then updates it. Copr builds from source with `packaging/linux/dotnote.spec`. One-time setup:
1. Fedora account (accounts.fedoraproject.org), then sign in at copr.fedorainfracloud.org.
2. New project `dotnote`: pick the current Fedora releases (x86_64, aarch64) and turn on **"Enable internet access during builds"** (cargo downloads the crates).
3. Add a package: source type **SCM**, clone URL `https://github.com/sofyan-rs/dotnote-gpui`, committish `main`, spec `packaging/linux/dotnote.spec`, build method **make_srpm** (it runs `.copr/Makefile`). Leave **Auto-rebuild off**: every push to `main` would publish unreleased code under the last release's version.
4. Copy the API config from https://copr.fedorainfracloud.org/api/ into a GitHub secret named **`COPR_CONFIG`** (repo *Settings → Secrets and variables → Actions*). The release workflow's `copr` job then builds each pushed `v*` tag. The token expires after 180 days; when the job fails with an auth error, paste the new config into the secret and re-run the job.

Without the secret, the `copr` job fails (the GitHub release is still published); click *Rebuild* in Copr by hand instead.

To test the spec locally on Fedora: `make -f .copr/Makefile srpm` then `rpmbuild --rebuild _srpm/*.src.rpm`.

The icon is drawn in `assets/icon/dotnote.svg`; export it at 1024 px to the master, `assets/icon/dotnote.png`. macOS 26 and newer use the Icon Composer file `packaging/macos/Dotnote.icon` instead, so make the same change there. Then run `packaging/make_icons.sh` (macOS, Xcode 26 or newer) and commit the regenerated files.

**Releasing:**
1. Bump `version` in the root `Cargo.toml` (`[workspace.package]`), run `cargo build` so `Cargo.lock` follows, and commit (`chore(release): v0.2.0`).
2. Tag and push: `git tag v0.2.0 && git push origin main v0.2.0`. The tag must match the `Cargo.toml` version or the workflow stops.
3. The Release workflow builds the packages (macOS, Windows, rpm, AppImage), writes `SHA256SUMS`, publishes a GitHub Release with generated notes, then starts the Copr build of the tag. Installed copies of Dotnote find it at their next launch (or *Check for Updates…*) and offer to install it (ARCHITECTURE §6.13).

Don't rename the release assets: the updater looks for those exact names. To test packaging without releasing, run the workflow manually from the Actions tab and download the artifacts.

---

## 3. Project structure

```
crates/dotnote-core/   library: pure logic, no GPUI (start at src/lib.rs)
crates/dotnote/        app: main.rs → app.rs → ui/workspace.rs
  src/ui/sidebar/      workspace switcher, file tree, sidebar header, sync footer
  src/ui/editor/       editor pane, preview, formatter bar, status bar
fixtures/              sample vault for manual testing
docs/                  architecture, plan, spike notes
```

The full tree, the rules for adding files, and the "where does my code go?" table are in [ARCHITECTURE §3](./ARCHITECTURE.md#3-project-structure).

**Rule of thumb:** if code can be written without `gpui`, it goes in `dotnote-core` with tests. UI files should mostly be layout and event wiring.

### Reading order for newcomers

1. `crates/dotnote-core/src/lib.rs`, then any module with its tests at the bottom. The tests show how each function is meant to be used.
2. `crates/dotnote/src/main.rs` → `app.rs` → `ui/workspace.rs`. This follows how the window is built.
3. `vault_store.rs`, which is the shared state every view reads from.
4. One feature folder, e.g. `ui/sidebar/`.

---

## 4. Code conventions

### General
- Edition 2024. `rustfmt` defaults. Clippy must be clean with `-D warnings`.
- Don't call `unwrap()` or `expect()` in app code paths. Exceptions are startup invariants and tests. Use `?` and surface errors (§6).
- Use `std::path::{Path, PathBuf}` for paths. **Never** build paths with string concatenation or a hard-coded `/`.
- Every file starts with a `//!` comment saying what it's for. Doc comments (`///`) go on public items. Otherwise comment *why*, not *what*.
- Write for readers who are new to Rust. Prefer plain structs, enums, and functions over clever generics, trait tricks, or custom macros. When a Rust or GPUI idiom isn't obvious (a lifetime, `cx.listener`, `entity.update`), add a one-line comment.
- Follow the structure rules in ARCHITECTURE §3: one main type per file, at most two folder levels, files under ~400 lines, private by default.

### GPUI patterns
- Shared state is an `Entity<T>` (`VaultStore`). Views hold `Entity` handles and `cx.subscribe` to events. They don't hold copies of the state.
- Call `cx.notify()` after mutating any state that affects rendering.
- **No blocking I/O on the main thread.** Directory scans and writes go through `cx.background_spawn`. Results come back via `cx.spawn` / `this.update(..)`.
- Keep `Subscription`s alive by storing them in the view (`_subscriptions: Vec<Subscription>`).
- Timers and debounces: store the `Task`. Dropping or replacing it cancels the work.
- Key contexts: give focusable views a `key_context` (`Workspace`, `FileTree`, `EditorPane`) and scope keybindings to them.
- Import from `gpui_kit::*` and `gpui_kit::component::…`. Don't add `gpui` as a direct dependency.
- Icons: use `gpui_kit::assets::IconName`. gpui-kit embeds only ~100 icons by default, so a new icon must be added to `icon_assets!` in `crates/dotnote/src/assets.rs` or it renders blank. Watch the log for `could not find asset at path "icons/…"`.

### Cross-platform rules
- Keybindings use `secondary-` (cmd on macOS, ctrl elsewhere). Never `cmd-` or `ctrl-` alone unless the binding really is OS-specific, and then gate it with `#[cfg]`.
- User-facing OS terms (Finder/Explorer, Trash/Recycle Bin) come from `platform.rs`, never inline strings.
- `#[cfg(target_os = "…")]` belongs only in `platform.rs` (and tests that need it). Everything else stays platform-neutral.
- Don't assume a case-sensitive filesystem or `\n` line endings. Preserve what's on disk.
- Filenames must pass `dotnote_core::names::validate_name`.

### Data safety (non-negotiable)
- Every write to a user file goes through `dotnote_core::fs_ops::atomic_write`.
- Deletes go through `trash`. **Never** call `remove_file` or `remove_dir_all` on vault content.
- Any change that touches loading or saving needs a manual test: type, then switch files or quit within 500ms, then reopen and check that nothing was lost.

---

## 5. Testing

| Layer | How |
|---|---|
| `dotnote-core` | Plain `#[test]`. Filesystem tests use `tempfile::tempdir()`. OS-specific cases use `#[cfg(unix)]` / `#[cfg(windows)]`. |
| UI behavior | Headless UI tests with gpui-kit `test-support` (`#[gpui_kit::test]`, `TestWindowExt::click/press/drag_to/input`). Open the real `Workspace` on a `tempfile` vault, call `SettingsStore::init_in_memory` so the user's settings are never touched, and assert on disk/state. Mark elements to find with `.test_support()` (before `track_focus`). Example: `ui/sidebar/file_tree_tests.rs`. Put them in `<view>_tests.rs` next to the view. |
| Manual | The feature summary in ARCHITECTURE §10, per OS, before each release. |

Every bug fix in `dotnote-core` gets a regression test. New format transforms need tests for empty selections, multi-byte text, and the start and end of the document.

---

## 6. Errors and logging

- `dotnote-core`: return `Result<_, CoreError>` (`thiserror`).
- App: `anyhow` is fine internally. User-visible failures become `VaultEvent::Error`, which shows as a notification.
- Use `log::{warn, error, debug}`, not `println!`.

---

## 7. Dependencies

- Add shared versions under `[workspace.dependencies]` and reference them with `dep.workspace = true`.
- Before adding a crate, check that it supports macOS, Windows, and Linux, is maintained, and that we really need it.
- gpui-kit upgrades go in their own PR, with notes on API changes and a manual smoke test on all three OSes.

---

## 8. Git workflow

- Branch from `main`: `feat/…`, `fix/…`, `docs/…`, `chore/…`.
- Use [Conventional Commits](https://www.conventionalcommits.org/): `feat(tree): drag-and-drop move`, `fix(save): flush on window close`.
- Keep PRs small and focused. One plan checklist item per PR is ideal.

### PR checklist
- [ ] `cargo fmt`, `clippy -D warnings`, and `cargo test --workspace` pass locally.
- [ ] CI is green on macOS, Windows, and Fedora.
- [ ] New logic in `dotnote-core` has tests.
- [ ] No new `cfg(target_os)` outside `platform.rs`.
- [ ] Data-safety rules (§4) are respected. Save/load changes were tested manually.
- [ ] ARCHITECTURE.md is updated if the design changed.
- [ ] UI changes include screenshots (ideally on more than one OS).

---

## 9. Scope guard

Dotnote is intentionally minimal: **open a folder, browse it, edit markdown.** Proposals for wikilinks, backlinks, tags, graph, plugins, or sync should start as a discussion issue, not a PR.
