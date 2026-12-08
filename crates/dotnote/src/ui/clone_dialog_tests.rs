//! UI tests for the Clone from Git dialog (the clone itself is tested in
//! `dotnote-core/tests/git.rs`).

use gpui_kit::TestAppContext;
use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;

use crate::actions::CloneFromGit;
use crate::ui::test_helpers::{in_window, setup};

#[gpui_kit::test]
fn the_dialog_opens_and_an_empty_address_keeps_it_open(cx: &mut TestAppContext) {
    let s = setup(cx);
    in_window(&s, cx, |window, cx| {
        window.dispatch_action(Box::new(CloneFromGit), cx)
    });
    in_window(&s, cx, |window, cx| assert!(window.has_active_dialog(cx)));

    // No address: nothing is cloned, the dialog stays for another try.
    in_window(&s, cx, |window, cx| window.click("clone-submit", cx));
    in_window(&s, cx, |window, cx| assert!(window.has_active_dialog(cx)));
}
