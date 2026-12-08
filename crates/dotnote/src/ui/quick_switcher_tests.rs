//! UI tests for the quick switcher. The test vault is described in `ui/test_helpers.rs`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use gpui_kit::TestAppContext;
use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;

use crate::ui::test_helpers::{in_window, is_expanded, setup};

#[gpui_kit::test]
fn typing_filters_and_enter_opens_the_note(cx: &mut TestAppContext) {
    let s = setup(cx);

    in_window(&s, cx, |window, cx| window.press("secondary-k", cx));
    in_window(&s, cx, |window, cx| {
        assert!(window.has_active_dialog(cx));
        window.input("plan", cx);
    });
    in_window(&s, cx, |window, cx| window.press("enter", cx));

    in_window(&s, cx, |window, cx| assert!(!window.has_active_dialog(cx)));
    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().map(Path::to_path_buf));
    assert_eq!(opened, Some(s.path("Projects/Plan.md")));
    assert!(
        is_expanded(&s, cx, &s.path("Projects")),
        "the note's folder opens so it's visible in the tree"
    );
}

#[gpui_kit::test]
fn escape_closes_without_opening(cx: &mut TestAppContext) {
    let s = setup(cx);

    in_window(&s, cx, |window, cx| window.press("secondary-shift-o", cx));
    in_window(&s, cx, |window, cx| assert!(window.has_active_dialog(cx)));
    in_window(&s, cx, |window, cx| window.press("escape", cx));

    in_window(&s, cx, |window, cx| assert!(!window.has_active_dialog(cx)));
    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().is_some());
    assert!(!opened);
}

#[gpui_kit::test]
fn arrow_keys_choose_which_note_opens(cx: &mut TestAppContext) {
    let s = setup(cx);

    // "md" matches every note's path; the list is in tree order:
    // Archive/old.md, Projects/Plan.md, Welcome.md.
    in_window(&s, cx, |window, cx| window.press("secondary-k", cx));
    in_window(&s, cx, |window, cx| window.input("md", cx));
    in_window(&s, cx, |window, cx| window.press("down", cx));
    in_window(&s, cx, |window, cx| window.press("down", cx));
    in_window(&s, cx, |window, cx| window.press("down", cx)); // stays on the last row
    in_window(&s, cx, |window, cx| window.press("up", cx));
    in_window(&s, cx, |window, cx| window.press("enter", cx));

    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().map(Path::to_path_buf));
    assert_eq!(opened, Some(s.path("Projects/Plan.md")));
}

#[gpui_kit::test]
fn typing_a_word_from_inside_a_note_lists_it_and_enter_opens_it(cx: &mut TestAppContext) {
    let s = setup(cx);
    // No note is named "zebra": only Plan.md's text has it.
    fs::write(
        s.path("Projects/Plan.md"),
        "# Plan\n- [ ] ship the zebra feature\n",
    )
    .unwrap();

    in_window(&s, cx, |window, cx| window.press("secondary-k", cx));
    in_window(&s, cx, |window, cx| window.input("zebra", cx));
    // The text search waits for a pause in typing, then runs in the background.
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    in_window(&s, cx, |window, cx| window.press("enter", cx));

    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().map(Path::to_path_buf));
    assert_eq!(opened, Some(s.path("Projects/Plan.md")));
}

#[gpui_kit::test]
fn text_search_waits_for_two_characters(cx: &mut TestAppContext) {
    let s = setup(cx);
    fs::write(s.path("Projects/Plan.md"), "zebra").unwrap();

    in_window(&s, cx, |window, cx| window.press("secondary-k", cx));
    in_window(&s, cx, |window, cx| window.input("z", cx));
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    // One character matches no names and starts no text search: Enter opens nothing.
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().is_some());
    assert!(!opened);
}

#[gpui_kit::test]
fn the_toggles_match_case_whole_word_and_title_only(cx: &mut TestAppContext) {
    use crate::settings_store::SettingsStore;
    let s = setup(cx);
    fs::write(s.path("Projects/Plan.md"), "# Plan\nthe zebra feature\n").unwrap();
    let open = |cx: &mut TestAppContext| {
        in_window(&s, cx, |window, cx| window.press("secondary-k", cx));
    };
    let still_open = |cx: &mut TestAppContext| {
        let mut open = false;
        in_window(&s, cx, |window, cx| open = window.has_active_dialog(cx));
        open
    };

    // Match case: "welcome" no longer finds "Welcome", so Enter opens nothing.
    open(cx);
    in_window(&s, cx, |window, cx| window.click("switcher-case", cx));
    in_window(&s, cx, |window, cx| window.input("welcome", cx));
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    assert!(still_open(cx), "no note matches with the exact case");
    assert!(cx.read(|cx| SettingsStore::get(cx).switcher_match.match_case));
    in_window(&s, cx, |window, cx| window.click("switcher-case", cx));
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    assert!(!still_open(cx), "with the toggle off it opens Welcome");

    // Whole word: "pla" is only a part of "Plan".
    open(cx);
    in_window(&s, cx, |window, cx| window.click("switcher-word", cx));
    in_window(&s, cx, |window, cx| window.input("pla", cx));
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    assert!(still_open(cx));
    in_window(&s, cx, |window, cx| window.click("switcher-word", cx));
    in_window(&s, cx, |window, cx| window.press("escape", cx));

    // Title only: "zebra" is in a note's text, not in a title.
    open(cx);
    in_window(&s, cx, |window, cx| window.input("zebra", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    in_window(&s, cx, |window, cx| window.click("switcher-title", cx));
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    assert!(still_open(cx), "titles only: the text search is off");
    assert!(cx.read(|cx| SettingsStore::get(cx).switcher_title_only));
    in_window(&s, cx, |window, cx| window.click("switcher-title", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    in_window(&s, cx, |window, cx| window.press("enter", cx));
    assert!(!still_open(cx), "the text match opens Plan");
}
