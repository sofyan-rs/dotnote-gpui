//! UI tests for opening notes and folders from outside the app
//! (`open_paths.rs`): Finder "Open With", drops, and the command line.

use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::{AppContext as _, TestAppContext};

use crate::ui::test_helpers::{Setup, setup};

fn open(s: &Setup, cx: &mut TestAppContext, paths: Vec<PathBuf>) {
    let workspace = s.workspace.clone();
    cx.update_window(s.window, |_, window, cx| {
        workspace.update(cx, |workspace, cx| workspace.open_paths(paths, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

fn active_tab(s: &Setup, cx: &mut TestAppContext) -> Option<PathBuf> {
    s.workspace.read_with(cx, |workspace, cx| {
        let area = workspace.editor_area();
        let list = area.read(cx).tab_list();
        list.active().map(|tab| tab.path.clone())
    })
}

fn root(s: &Setup, cx: &mut TestAppContext) -> Option<PathBuf> {
    s.vault
        .read_with(cx, |vault, _| vault.root().map(Path::to_path_buf))
}

#[gpui_kit::test]
fn a_note_outside_the_vault_opens_in_a_tab_without_changing_the_vault(cx: &mut TestAppContext) {
    let s = setup(cx);
    let outside = tempfile::tempdir().unwrap();
    let note = outside.path().join("日記 📝.md");
    fs::write(&note, "# Outside\n").unwrap();

    open(&s, cx, vec![note.clone()]);

    assert_eq!(active_tab(&s, cx), Some(note.clone()));
    assert_eq!(root(&s, cx).as_deref(), Some(s.dir.path()));
    // It isn't copied into the vault, and isn't the tree selection.
    assert!(!s.path("日記 📝.md").exists());
    let selected = s
        .vault
        .read_with(cx, |vault, _| vault.selected_path().map(Path::to_path_buf));
    assert_ne!(selected, Some(note));
}

#[gpui_kit::test]
fn a_note_inside_the_vault_opens_like_a_tree_click(cx: &mut TestAppContext) {
    let s = setup(cx);
    let plan = s.path("Projects/Plan.md");

    open(&s, cx, vec![plan.clone()]);

    assert_eq!(active_tab(&s, cx), Some(plan.clone()));
    let selected = s
        .vault
        .read_with(cx, |vault, _| vault.selected_path().map(Path::to_path_buf));
    assert_eq!(selected, Some(plan));
}

#[gpui_kit::test]
fn a_folder_opens_as_the_workspace(cx: &mut TestAppContext) {
    let s = setup(cx);
    let other = tempfile::tempdir().unwrap();

    open(&s, cx, vec![other.path().to_path_buf()]);

    assert_eq!(root(&s, cx).as_deref(), Some(other.path()));
}

#[gpui_kit::test]
fn other_files_are_not_opened(cx: &mut TestAppContext) {
    let s = setup(cx);
    let outside = tempfile::tempdir().unwrap();
    let picture = outside.path().join("photo.png");
    fs::write(&picture, [0u8; 4]).unwrap();

    open(&s, cx, vec![picture]);

    assert_eq!(active_tab(&s, cx), None);
}

#[gpui_kit::test]
fn a_note_outside_the_vault_is_renamed_where_it_is(cx: &mut TestAppContext) {
    let s = setup(cx);
    let outside = tempfile::tempdir().unwrap();
    let note = outside.path().join("Draft.md");
    fs::write(&note, "# Draft\n").unwrap();
    open(&s, cx, vec![note.clone()]);

    // What the Rename dialog does on submit.
    s.vault
        .update(cx, |vault, cx| vault.rename(&note, "Final 日記.md", cx))
        .unwrap();
    cx.run_until_parked();

    let renamed = outside.path().join("Final 日記.md");
    assert!(renamed.is_file() && !note.exists());
    assert_eq!(active_tab(&s, cx), Some(renamed));
    assert_eq!(root(&s, cx).as_deref(), Some(s.dir.path()));
}

#[gpui_kit::test]
fn a_note_outside_the_vault_keeps_its_history_under_its_own_folder(cx: &mut TestAppContext) {
    let s = setup(cx);
    let outside = tempfile::tempdir().unwrap();
    let note = outside.path().join("Draft.md");
    fs::write(&note, "").unwrap();
    open(&s, cx, vec![note]);

    let history_root = s.workspace.read_with(cx, |workspace, cx| {
        let pane = workspace.editor(cx).unwrap();
        pane.read(cx).vault_root().to_path_buf()
    });
    assert_eq!(history_root, outside.path());
}

#[gpui_kit::test]
fn a_vault_note_named_another_way_still_opens_as_a_vault_note(cx: &mut TestAppContext) {
    let s = setup(cx);
    // `Projects/../Welcome.md`: the same file, spelled differently.
    let roundabout = s.path("Projects").join("..").join("Welcome.md");

    open(&s, cx, vec![roundabout]);

    assert_eq!(active_tab(&s, cx), Some(s.path("Welcome.md")));
}
