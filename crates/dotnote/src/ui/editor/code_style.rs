//! Colors for the parts of a fenced code block (keywords, strings, comments...),
//! taken from the theme's syntax colors so light and dark both read well. The
//! tokens come from `dotnote_core::code_highlight`; Preview and Live use this.

use std::ops::Range;

use dotnote_core::code_highlight::{CodeTokenKind, tokens};
use gpui_kit::base::input::HighlightStyleResolver as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, FontStyle, HighlightStyle, Hsla};

/// One color per kind of token.
#[derive(Clone, Copy)]
pub struct CodeColors {
    keyword: Hsla,
    string: Hsla,
    comment: Hsla,
    number: Hsla,
    literal: Hsla,
    type_name: Hsla,
    function: Hsla,
    property: Hsla,
    tag: Hsla,
    added: Hsla,
    removed: Hsla,
}

impl CodeColors {
    pub fn from_theme(cx: &App) -> Self {
        let theme = cx.theme();
        let syntax = |names: &[&str], fallback: Hsla| {
            names
                .iter()
                .find_map(|name| theme.highlight_theme.style(name).and_then(|s| s.color))
                .unwrap_or(fallback)
        };
        CodeColors {
            keyword: syntax(&["keyword"], theme.primary),
            string: syntax(&["string"], theme.success),
            comment: syntax(&["comment"], theme.muted_foreground),
            number: syntax(&["number"], theme.warning),
            literal: syntax(&["constant", "boolean"], theme.warning),
            type_name: syntax(&["type"], theme.info),
            function: syntax(&["function"], theme.info),
            property: syntax(&["property", "variable"], theme.foreground),
            tag: syntax(&["tag"], theme.primary),
            added: theme.success,
            removed: theme.danger,
        }
    }

    pub fn color(&self, kind: CodeTokenKind) -> Hsla {
        match kind {
            CodeTokenKind::Keyword => self.keyword,
            CodeTokenKind::Str => self.string,
            CodeTokenKind::Comment => self.comment,
            CodeTokenKind::Number => self.number,
            CodeTokenKind::Literal => self.literal,
            CodeTokenKind::Type => self.type_name,
            CodeTokenKind::Function => self.function,
            CodeTokenKind::Property => self.property,
            CodeTokenKind::Tag => self.tag,
            CodeTokenKind::Added => self.added,
            CodeTokenKind::Removed => self.removed,
        }
    }

    /// The text style of one kind of token (comments are italic).
    pub fn style(&self, kind: CodeTokenKind) -> HighlightStyle {
        HighlightStyle {
            color: Some(self.color(kind)),
            font_style: (kind == CodeTokenKind::Comment).then_some(FontStyle::Italic),
            ..Default::default()
        }
    }

    /// The styled ranges of a code block's `code` (`info` is the fence's language word).
    pub fn highlights(
        &self,
        code: &str,
        info: Option<&str>,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        tokens(code, info)
            .into_iter()
            .map(|token| (token.start..token.end, self.style(token.kind)))
            .collect()
    }
}
