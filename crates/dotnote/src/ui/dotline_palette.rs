//! The Dotline colors and corner radius (same palette as Dotnote for Android: black and white
//! with one red accent), poured into gpui-kit's theme.
//! Android keeps the source of truth in `ui/theme/Color.kt`; keep the values in step.

use gpui_kit::component::Theme;
use gpui_kit::{Hsla, px, rgb, rgba};

/// Dotline's one red, the same in both modes (Android's `accent`). Used sparingly: a
/// keyhole, a caret.
pub const ACCENT: u32 = 0xE5211C;

/// One mode's Dotline tokens.
struct Palette {
    /// Editor background.
    bg: Hsla,
    /// Sidebar, popups, tab strip.
    surface: Hsla,
    /// Selected or hovered rows, inputs, segmented-control well.
    raised: Hsla,
    /// Hairlines (semi-transparent).
    line: Hsla,
    /// Edges of controls.
    line_strong: Hsla,
    ink: Hsla,
    ink_muted: Hsla,
    on_ink: Hsla,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: rgb(0x000000).into(),
            surface: rgb(0x111111).into(),
            raised: rgb(0x1C1C1C).into(),
            line: rgba(0xFFFFFF1F).into(),
            line_strong: rgb(0x4A4A4A).into(),
            ink: rgb(0xFFFFFF).into(),
            ink_muted: rgb(0xA6A6A6).into(),
            on_ink: rgb(0x000000).into(),
        }
    } else {
        Palette {
            bg: rgb(0xFFFFFF).into(),
            surface: rgb(0xF2F2F2).into(),
            raised: rgb(0xE8E8E8).into(),
            line: rgba(0x0000001A).into(),
            line_strong: rgb(0xBDBDBD).into(),
            ink: rgb(0x000000).into(),
            ink_muted: rgb(0x4D4D4D).into(),
            on_ink: rgb(0xFFFFFF).into(),
        }
    }
}

/// Overwrites the theme's neutral colors with Dotline's. Call after every
/// light/dark switch, because switching reloads gpui-kit's own colors.
pub fn apply(theme: &mut Theme) {
    let p = palette(theme.is_dark());
    theme.background = p.bg;
    theme.foreground = p.ink;
    theme.border = p.line;
    theme.input = p.line_strong;
    theme.muted = p.raised;
    theme.muted_foreground = p.ink_muted;
    theme.popover = p.surface;
    theme.popover_foreground = p.ink;
    theme.primary = p.ink;
    theme.primary_hover = p.ink.opacity(0.9);
    theme.primary_active = p.ink.opacity(0.8);
    theme.primary_foreground = p.on_ink;
    theme.secondary = p.raised;
    theme.secondary_hover = p.raised;
    theme.secondary_active = p.line_strong;
    theme.secondary_foreground = p.ink;
    theme.accent = p.raised;
    theme.accent_foreground = p.ink;
    theme.ring = p.ink_muted;
    theme.selection = p.ink.opacity(0.22);
    theme.list_active = p.raised;
    theme.list_active_border = p.line;
    theme.list_hover = p.raised.opacity(0.6);
    theme.sidebar = p.surface;
    theme.sidebar_foreground = p.ink;
    theme.sidebar_border = p.line;
    theme.sidebar_accent = p.raised;
    theme.sidebar_accent_foreground = p.ink;
    theme.sidebar_primary = p.ink;
    theme.sidebar_primary_foreground = p.on_ink;
    theme.title_bar = p.bg;
    theme.title_bar_border = p.line;
    theme.tab_bar = p.surface;
    theme.tab = p.surface;
    theme.tab_active = p.bg;
    theme.status_bar = p.bg;
    theme.status_bar_border = p.line;
    // Geist for text, Geist Mono for code (the fonts are registered in `fonts.rs`).
    theme.font_family = crate::fonts::TEXT.into();
    theme.mono_font_family = crate::fonts::MONO.into();
    // Tighter corners on buttons, inputs and menus (gpui-kit's default is larger).
    theme.radius = px(6.);
    theme.radius_lg = px(8.);
}
