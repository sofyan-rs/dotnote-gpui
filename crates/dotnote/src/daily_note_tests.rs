//! UI test for File > Today's Note. The test vault is described in `ui/test_helpers.rs`.

use std::fs;
use std::path::Path;

use dotnote_core::daily;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

use crate::ui::test_helpers::{in_window, setup};

#[gpui_kit::test]
fn the_shortcut_creates_todays_note_and_opens_it(cx: &mut TestAppContext) {
    let s = setup(cx);
    let today = chrono::Local::now().naive_local().date();
    let expected = s.path("Daily").join(format!("{}.md", daily::title(today)));

    in_window(&s, cx, |window, cx| window.press("secondary-shift-d", cx));
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&expected).unwrap(),
        format!("# {}\n\n", daily::title(today))
    );
    let opened = s
        .vault
        .read_with(cx, |vault, _| vault.selected_file().map(Path::to_path_buf));
    assert_eq!(opened, Some(expected.clone()));

    // A second press opens the same note and leaves what's in it alone.
    fs::write(&expected, "written today").unwrap();
    in_window(&s, cx, |window, cx| window.press("secondary-shift-d", cx));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&expected).unwrap(), "written today");
}
