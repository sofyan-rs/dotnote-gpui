# Plan: features from Dotnote for Android that desktop doesn't have yet

Status: draft, needs scope approval (CLAUDE.md: push back on scope creep). When a phase is approved,
update ARCHITECTURE.md (§6 spec, §10 summary, §3 file map) in the same change.

Source of truth for each spec is the Android code, so vaults behave the same on both:
`dotnote-android/core/src/main/kotlin/org/kurodev/dotnote/core/*.kt` (pure Kotlin, ports almost 1:1 to `dotnote-core`).

## Ground rules for every phase

- Pure logic goes in `dotnote-core` with tests (multi-byte text: emoji, CJK). UI goes in `crates/dotnote/src/ui/`. `cfg(target_os)` only in `platform.rs`.
- Files stay compatible with Android: same names, same placeholders, same formats.
- Writes only through `atomic_write` (`lock::write_note` for locked notes). No blocking FS work on the UI thread.
- Each new setting goes into `settings.rs` and the Settings dialog (§6.15).

## Phases (ordered by value / cost)

### Phase 1: Search inside notes (done; opening a hit doesn't select the found word yet)
- Port `ContentSearch.kt` (all words, any order, case-insensitive, hit count, snippet around first hit) and `NoteSnippet.kt` to `dotnote-core/src/content_search.rs`, next to `search.rs`.
- Quick switcher (`ui/quick_switcher.rs`): names first, then a "In notes" section with snippets. Read files on `cx.background_spawn`, cache text per vault, invalidate through the watcher.
- Skip locked notes (`.md.age`): never decrypt for search. Skip files over a size cap.
- Tests: ranking, snippet cut with multi-byte text, marker stripping (`## `, `- [x] `).

### Phase 2: Daily notes and templates (done)
- Port `DailyNotes.kt` + `Templates.kt` to `dotnote-core/src/daily.rs`: folder setting (default `Daily`), `YYYY-MM-DD.md`, `{{date}}`, `{{time}}`, `{{title}}`.
- Settings: daily folder, template file. UI: command in the File menu + shortcut (`secondary-shift-d`), "Today" button in the empty state.
- Crate: `chrono` or `time` for local date (check what the repo already uses before adding).
- New note creation (not just daily) can reuse the template engine later; out of scope for now.

### Phase 3: Math (LaTeX) in Preview and Live (done for Preview/Split with real rendering via `latex-rust`; Live and Source show the formula as typed)
- Port `MathText.kt` (extract `$…$` / `$$…$$`, ignore code, `$5 and $10` rule, `\$`) to `dotnote-core/src/math_text.rs`. This part is easy and testable.
- **Rendering is the risk, spike first (Phase 0 style, record result in ARCHITECTURE §11).** Android uses the native AndroidMath (iosMath port) with Latin Modern Math. Options for Rust, to evaluate:
  1. LaTeX to Typst (`mitex`) then Typst to SVG, drawn with gpui `svg()`. Accurate, heavy dependency.
  2. A small LaTeX box-layout renderer written in-repo with an OpenType MATH font. Light, large effort.
  3. Fallback: `MathUnicode.kt` port (`E=mc²`, `α ≤ 1/2`), inline only, formulas it can't convert shown as monospace source. Cheap, ships first.
- Decision gate: ship option 3 in Preview first, then upgrade if the spike shows a clean path. Binary size and the Fedora/Windows build matter.
- Live mode: formula drawn on lines without the cursor, raw source on the cursor line (same rule as other markers). Must not change file bytes.

### Phase 4: Version history (done)
- Port `NoteHistory.kt` to `dotnote-core/src/history.rs`: versions in the app data dir, **never in the vault** (not synced), `root/<vault id>/<sha1 of note path>/<millis>.md`, merge window, max versions, "kept" versions (text before an editing session or after an external change such as a git pull).
- No history for locked notes; delete a note's history when it gets locked.
- Hook into `editor/saving.rs` (after `atomic_write` succeeds) and the git-sync reload path.
- UI: "Version history…" in the editor menu, dialog with list + read-only view + Restore (restore goes through the normal save path, so it is itself a version).
- Use the `directories`/`dirs` crate path already used for settings (check `settings.rs`).

### Phase 6: Export as PDF (done)
- Android builds HTML (`NoteHtml.kt`) and prints through the OS dialog. Desktop options: render Preview to HTML and hand off to the system browser's print dialog (cheap, no new engine), or draw directly with a Rust PDF crate (needs own text layout, fonts, CJK).
- Recommended: HTML to a temp file, open in the default browser to print. Formulas depend on Phase 3, images from `.img/` inlined as data URIs.
- Menu: File, Export as PDF…

### Phase 7: Touch ID / Windows Hello unlock for locked notes (macOS light version done; Windows not built)
- **Done (macOS):** `biometric.rs`, the vault key in the login Keychain behind an `LAContext` fingerprint prompt, chosen by the owner because there is no Developer ID. It is a convenience, not Keychain-enforced; see ARCHITECTURE §6.12. The text below is the original plan, kept for the full version (Keychain access control, Windows Hello).
- **Blocked:** `packaging/macos/bundle.sh` signs ad hoc (`codesign --sign -`). A Keychain item with a biometric access control needs a Developer ID signature with keychain entitlements, and the prompt can't be tested without it (or on Windows without real hardware). Not started: unverified security code is worse than none. Unblock = Developer ID + notarization in `release.yml`.
- Spec = Android §8.3: store the **vault key** (not the password) wrapped by an OS-protected key that needs biometrics, so it skips the ~1 s scrypt step and survives a password change on another device (the key doesn't change).
- `dotnote-core/lock.rs`: expose "unlock with raw vault key bytes" (pure, tested). No OS code there.
- `platform.rs`:
  - macOS: Keychain item with access control `biometryCurrentSet` (invalidated when fingerprints change). Crate `security-framework`, or objc bindings for `LAContext`.
  - Windows: Windows Hello (`UserConsentVerifier` / `KeyCredentialManager`) via the `windows` crate.
  - Linux: not planned (fprintd gives no real hardware-backed key). Option hidden there.
- State: per-vault flag `biometric_vaults` in `Settings`, like Android. If the key is invalidated or auth fails, fall back to the password; never block the password path.
- UI: toggle in the unlock dialog ("Unlock with Touch ID" / "Windows Hello" wording from `platform.rs`) and in Settings; turn off on Change Password only if the vault key changes.
- Risk: macOS Keychain with biometrics needs a signed and notarized build with correct entitlements. Check the release pipeline before starting. Windows needs a test on real hardware.

### Phase 8: Smaller items (skipped by the owner)
Decided: none of these are built. Reasons below.
- **Language setting:** Android has one. Needs an i18n layer (e.g. `fluent` or plain string tables) and every UI string moved out of code. Large, touches all of `ui/`. Skipped; revisit if users ask.
- **Undo after delete:** Android keeps its own `.trash/` because it has no system trash. Desktop rule says deletes go only through the `trash` crate. Undo is only possible where the crate can restore (Windows, Linux; not macOS). Skipped; the confirmation dialog stays.
- **Grid view in the file tree:** mobile-oriented. Skipped.

## Not porting
Reminders on tasks (dropped by the owner: desktop has no background process to fire them).

Mobile only: home-screen widgets, quick capture (launcher shortcut, Quick Settings tile, share intents), Photo Picker, tablet rail and bottom tabs, "Open notes" row (desktop has tabs).

## Suggested order and sizing

| Phase | Size | Depends on | Notes |
|---|---|---|---|
| 1 Content search | S | none | Highest daily value |
| 2 Daily notes | S | none | |
| 4 Version history | M | none | Safety net, good before riskier features |
| 3 Math | M (Unicode fallback) to L (real layout) | spike | Spike first |
| 7 Biometric unlock | M | signing check | macOS first |
| 6 PDF export | S to M | 3 | |
| 8 Smaller items | variable | | Skipped |

## Open questions for the owner
1. Is content search and version history acceptable under "minimal scope"? Both are new (version history overlaps with git).
2. Math: accept Unicode fallback first, or hold until real rendering exists?
3. Biometrics: macOS only first, or macOS and Windows together?
4. Is the macOS release build signed and notarized today?
