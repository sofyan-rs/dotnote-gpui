//! The small special cases of source scanning: YAML and TOML keys at the start
//! of a line, `@annotations`, Rust attributes, `#include` and friends.

use super::{CodeTokenKind, Mode, Scanner};

impl Scanner<'_> {
    /// YAML `key:` and TOML `key =` / `[table]` at the start of a line.
    pub(super) fn line_key(&mut self) -> bool {
        let found = match self.language.mode {
            Mode::Yaml => self.yaml_key(),
            Mode::Toml => self.toml_key(),
            _ => None,
        };
        let Some((start, end)) = found else {
            return false;
        };
        let kind = if self.ch(start) == Some('[') {
            CodeTokenKind::Type
        } else {
            CodeTokenKind::Property
        };
        self.add(start, end, kind);
        self.i = end;
        true
    }

    pub(super) fn skip_blanks(&self, mut at: usize) -> usize {
        while matches!(self.ch(at), Some(' ' | '\t')) {
            at += 1;
        }
        at
    }

    /// `  - key: value` → the range of `key`. The key can hold spaces; it ends at the
    /// first `:` that is followed by a blank or the end of the line.
    pub(super) fn yaml_key(&self) -> Option<(usize, usize)> {
        let mut start = self.skip_blanks(self.i);
        // Any number of `- ` list dashes first.
        while self.ch(start) == Some('-') && matches!(self.ch(start + 1), Some(' ' | '\t')) {
            start = self.skip_blanks(start + 1);
        }
        let first = self.ch(start)?;
        if first.is_whitespace() || "#:'\"[]{},&*!|>%@`-".contains(first) {
            return None;
        }
        let colon = self.find(|c| matches!(c, ':' | '#' | '\n'), start + first.len_utf8())?;
        if self.ch(colon) != Some(':') {
            return None;
        }
        let rest = &self.code[colon + 1..];
        if !(rest.is_empty() || rest.starts_with([' ', '\t', '\n']) || rest.starts_with("\r\n")) {
            return None;
        }
        let key = self.code[start..colon].trim_end_matches([' ', '\t']);
        Some((start, start + key.len()))
    }

    /// `[table]`, `[[array]]` or `key =` → the range of the table header or key.
    pub(super) fn toml_key(&self) -> Option<(usize, usize)> {
        let start = self.skip_blanks(self.i);
        if self.ch(start) == Some('[') {
            for second in [true, false] {
                let mut j = start + 1;
                if second && self.ch(j) == Some('[') {
                    j += 1;
                } else if second {
                    continue;
                }
                let body = j;
                while self.ch(j).is_some_and(|c| c != ']' && c != '\n') {
                    j = self.after(j);
                }
                if j > body && self.ch(j) == Some(']') {
                    j += 1;
                    if self.ch(j) == Some(']') {
                        j += 1;
                    }
                    return Some((start, j));
                }
            }
            return None;
        }
        let mut j = start;
        while self
            .ch(j)
            .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        {
            j += 1;
        }
        (j > start && self.ch(self.skip_blanks(j)) == Some('=')).then_some((start, j))
    }

    /// `@Annotation`, `#[attr]`, `#include`, `:symbol`, `@ivar`, CSS `@media` and `!important`.
    pub(super) fn annotation(&mut self) -> bool {
        let i = self.i;
        let Some(c) = self.ch(i) else { return false };
        let next = self.ch(i + c.len_utf8());
        let css = self.language.mode == Mode::Css;
        let next_is_letter = next.is_some_and(char::is_alphabetic);
        if c == '@' && next_is_letter && (self.language.annotations || css) {
            let mut j = i + 1;
            while self
                .ch(j)
                .is_some_and(|c| self.is_word_char(c) || c == '.' || (css && c == '-'))
            {
                j = self.after(j);
            }
            let kind = if css {
                CodeTokenKind::Keyword
            } else {
                CodeTokenKind::Type
            };
            self.add(i, j, kind);
            self.i = j;
        } else if c == '@'
            && self.language.at_vars
            && (next_is_letter || matches!(next, Some('_' | '@')))
        {
            let mut j = i + 1;
            while self.ch(j).is_some_and(|c| c == '@' || self.is_word_char(c)) {
                j = self.after(j);
            }
            self.add(i, j, CodeTokenKind::Property);
            self.i = j;
        } else if c == '!' && css && self.starts("important", i + 1) {
            let end = i + "!important".len();
            self.add(i, end, CodeTokenKind::Keyword);
            self.i = end;
        } else if c == '#' && self.language.rust_attrs && matches!(next, Some('[' | '!')) {
            let line_end = self.line_end(i);
            let end = match self.find(|c| c == ']', i) {
                Some(close) if close <= line_end => close + 1,
                _ => line_end,
            };
            self.add(i, end, CodeTokenKind::Type);
            self.i = end;
        } else if c == '#'
            && self.language.preprocessor
            && next_is_letter
            && self.only_blank_before(i)
        {
            self.directive();
        } else if c == ':'
            && self.language.symbols
            && next_is_letter
            && self
                .prev(i)
                .is_none_or(|before| !self.is_word_char(before) && before != ':')
        {
            let mut j = i + 1;
            while self.ch(j).is_some_and(|c| self.is_word_char(c)) {
                j = self.after(j);
            }
            self.add(i, j, CodeTokenKind::Literal);
            self.i = j;
        } else {
            return false;
        }
        true
    }

    pub(super) fn only_blank_before(&self, index: usize) -> bool {
        let before = &self.code[..index];
        let line = before.rsplit('\n').next().unwrap_or("");
        line.chars().all(char::is_whitespace)
    }

    /// `#include <stdio.h>`: the directive is a keyword, the `<...>` a string.
    pub(super) fn directive(&mut self) {
        let i = self.i;
        let mut j = i + 1;
        while self.ch(j).is_some_and(char::is_alphabetic) {
            j = self.after(j);
        }
        self.add(i, j, CodeTokenKind::Keyword);
        let name = &self.code[i + 1..j];
        let includes = name == "include" || name == "import";
        self.i = j;
        if includes {
            let k = self.skip_blanks(j);
            if self.ch(k) == Some('<')
                && let Some(close) = self.find(|c| c == '>', k)
                && close < self.line_end(k)
            {
                self.add(k, close + 1, CodeTokenKind::Str);
                self.i = close + 1;
            }
        }
    }
}
