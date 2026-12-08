//! Syntax colors for the lines inside fenced code blocks, for the Live editor.
//!
//! The highlighter (`code_highlight`) needs a whole block at once (a comment or a
//! string can span lines), but Live draws line by line, so this scans every block
//! and hands the tokens back split by line, relative to each line's start.

use std::ops::Range;

use crate::code_highlight::{CodeTokenKind, tokens};
use crate::live::{fence_opening, is_fence};
use crate::live_view::Line;

/// For each of `lines` (from `live_view::lines(text)`), the colored parts of it
/// when it's inside a code block, relative to the line start. Fence lines and
/// lines outside code blocks have none.
pub fn line_tokens(text: &str, lines: &[Line]) -> Vec<Vec<(Range<usize>, CodeTokenKind)>> {
    let mut result = vec![Vec::new(); lines.len()];
    let mut open: Option<Fence> = None;
    for (index, line) in lines.iter().enumerate() {
        let line_text = &text[line.range.clone()];
        match &open {
            None => {
                if let Some((fence_char, fence_len)) = fence_opening(line_text) {
                    let after = line_text.trim_start_matches(' ')[fence_len..].trim();
                    open = Some(Fence {
                        fence_char,
                        fence_len,
                        info: after.to_string(),
                        first_body: index + 1,
                    });
                }
            }
            Some(fence) if is_fence(line_text, fence.fence_char, fence.fence_len) => {
                color_block(text, lines, fence, index, &mut result);
                open = None;
            }
            Some(_) => {}
        }
    }
    // A fence that never closes runs to the end of the note.
    if let Some(fence) = &open {
        color_block(text, lines, fence, lines.len(), &mut result);
    }
    result
}

struct Fence {
    fence_char: u8,
    fence_len: usize,
    info: String,
    first_body: usize,
}

/// Highlights the body lines `fence.first_body..end` and files the tokens by line.
fn color_block(
    text: &str,
    lines: &[Line],
    fence: &Fence,
    end: usize,
    result: &mut [Vec<(Range<usize>, CodeTokenKind)>],
) {
    if fence.first_body >= end {
        return;
    }
    let body = lines[fence.first_body].range.start..lines[end - 1].range.end;
    let info = (!fence.info.is_empty()).then_some(fence.info.as_str());
    let found = tokens(&text[body.clone()], info);
    for index in fence.first_body..end {
        let line = &lines[index].range;
        let (from, to) = (line.start - body.start, line.end - body.start);
        let first = found.partition_point(|token| token.end <= from);
        result[index] = found[first..]
            .iter()
            .take_while(|token| token.start < to)
            .map(|token| {
                let start = token.start.max(from) - from;
                let end = token.end.min(to) - from;
                (start..end, token.kind)
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_view::lines;

    fn colored(text: &str) -> Vec<Vec<(String, CodeTokenKind)>> {
        let all = lines(text);
        line_tokens(text, &all)
            .into_iter()
            .zip(&all)
            .map(|(tokens, line)| {
                tokens
                    .into_iter()
                    .map(|(range, kind)| (text[line.range.clone()][range].to_string(), kind))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn only_lines_between_the_fences_are_colored() {
        let result = colored("let a = 1\n```rust\nfn go() {}\n```\nlet b = 2");
        assert!(result[0].is_empty());
        assert!(result[1].is_empty(), "the opening fence");
        assert_eq!(result[2][0], ("fn".to_string(), CodeTokenKind::Keyword));
        assert!(result[3].is_empty(), "the closing fence");
        assert!(result[4].is_empty());
    }

    #[test]
    fn a_block_comment_is_colored_on_every_line_it_spans() {
        let result = colored("```c\n/* a\n日本 */ int x;\n```");
        assert_eq!(
            result[1],
            vec![("/* a".to_string(), CodeTokenKind::Comment)]
        );
        assert_eq!(
            result[2][0],
            ("日本 */".to_string(), CodeTokenKind::Comment)
        );
        assert_eq!(result[2][1], ("int".to_string(), CodeTokenKind::Type));
    }

    #[test]
    fn an_unclosed_fence_runs_to_the_end_and_unknown_languages_get_strings() {
        let result = colored("~~~\nsay \"hi\" 42");
        let kinds: Vec<_> = result[1].iter().map(|(_, kind)| *kind).collect();
        assert_eq!(kinds, [CodeTokenKind::Str, CodeTokenKind::Number]);
    }

    #[test]
    fn crlf_notes_and_empty_blocks_are_fine() {
        let result = colored("```js\r\nlet a = 'x'\r\n```\r\n```\r\n```");
        assert_eq!(result[1][0].0, "let");
        assert!(result.iter().skip(2).all(Vec::is_empty));
    }
}
