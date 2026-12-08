//! Dot art: a small picture drawn as a grid of dots, for empty states and the lock
//! screen. Ported from Dotnote for Android (`DotArt.kt`), with the same patterns.
//!
//! Each character of a row is one dot: `X` lit (ink), `R` the red accent, `.` unlit
//! (the field border color at half strength), space = no dot. The gap between dots
//! is half a dot (Android: 8 dp dots, 4 dp apart).

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{App, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use crate::ui::dotline_palette::ACCENT;

/// A note page with a folded corner and a red caret (no workspace, no note open).
pub const NOTE_PAGE: &[&str] = &[
    "XXXXXX...",
    "X....XX..",
    "X....X.X.",
    "X....XXXX",
    "X.......X",
    "X.XXXX..X",
    "X.......X",
    "X.XXXXX.X",
    "X.......X",
    "X.XXR...X",
    "XXXXXXXXX",
];

/// A magnifier (nothing found). Android draws it with 6 px dots.
pub const MAGNIFIER: &[&str] = &[
    "..XXXX...",
    ".X....X..",
    "X......X.",
    "X......X.",
    "X......X.",
    ".X....X..",
    "..XXXXX..",
    "......XX.",
    ".......XX",
];

/// A padlock with a red keyhole (locked note).
pub const LOCK: &[&str] = &[
    "...XXX...",
    "..X...X..",
    "..X...X..",
    ".XXXXXXX.",
    ".XXXXXXX.",
    ".XXXRXXX.",
    ".XXXRXXX.",
    ".XXXXXXX.",
    ".XXXXXXX.",
];

/// Diameter of one dot, the same for every picture. Android draws 8 dp dots (6 dp for the
/// magnifier); on desktop they are smaller so the pictures stay quiet.
const DOT_SIZE: f32 = 6.;

/// Draws `pattern` with dots of `DOT_SIZE` pixels, half a dot apart.
pub fn dot_art(pattern: &[&str], cx: &App) -> impl IntoElement {
    let dot_size = DOT_SIZE;
    let theme = cx.theme();
    let (lit, unlit, red) = (
        theme.foreground,
        theme.input.opacity(0.5),
        rgb(ACCENT).into(),
    );
    let dot = |color| div().size(px(dot_size)).rounded_full().bg(color);
    let hole = || div().size(px(dot_size));
    let gap = px(dot_size / 2.);
    v_flex().gap(gap).children(pattern.iter().map(|row| {
        h_flex()
            .gap(gap)
            .children(row.chars().map(|char| match char {
                'X' => dot(lit).into_any_element(),
                'R' => dot(red).into_any_element(),
                '.' => dot(unlit).into_any_element(),
                _ => hole().into_any_element(),
            }))
    }))
}
