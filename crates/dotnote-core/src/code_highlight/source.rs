//! Scanning of programming languages and config files: strings, comments,
//! numbers and words (keywords, types, functions, properties, CSS selectors).

use super::{CodeTokenKind, Mode, Scanner};

impl Scanner<'_> {
    pub(super) fn source(&mut self) {
        while let Some(c) = self.ch(self.i) {
            let line_start = self.i == 0 || self.prev(self.i) == Some('\n');
            if line_start && self.line_key() {
                continue;
            }
            if self.comment()
                || self.string()
                || self.annotation()
                || self.color()
                || self.flag()
                || self.number()
                || self.word()
            {
                continue;
            }
            if self.language.mode == Mode::Css {
                if c == '{' {
                    self.braces += 1;
                } else if c == '}' && self.braces > 0 {
                    self.braces -= 1;
                }
            }
            self.i += c.len_utf8();
        }
    }

    pub(super) fn comment(&mut self) -> bool {
        let i = self.i;
        if let Some((open, close)) = self.language.block_comment
            && self.starts(open, i)
        {
            let end = self
                .find_str(close, i + open.len())
                .map_or(self.code.len(), |at| at + close.len());
            self.add(i, end, CodeTokenKind::Comment);
            self.i = end;
            return true;
        }
        for marker in self.language.line_comments {
            if !self.starts(marker, i) {
                continue;
            }
            // `#` only starts a comment at the line start or after a space ($# and a#b are not comments).
            if *marker == "#" && self.prev(i).is_some_and(|c| !c.is_whitespace()) {
                continue;
            }
            let end = self.line_end(i);
            self.add(i, end, CodeTokenKind::Comment);
            self.i = end;
            return true;
        }
        false
    }

    pub(super) fn string(&mut self) -> bool {
        let Some(quote) = self.ch(self.i) else {
            return false;
        };
        if !self.language.quotes.contains(quote) {
            return false;
        }
        let start = self.i;
        if self.language.triple_quotes {
            let triple = quote.to_string().repeat(3);
            if self.starts(&triple, start) {
                let end = self
                    .find_str(&triple, start + 3)
                    .map_or(self.code.len(), |at| at + 3);
                self.add(start, end, CodeTokenKind::Str);
                self.i = end;
                return true;
            }
        }
        // Template strings (`...`) may span lines; other strings end at the line.
        let multiline = quote == '`';
        let mut j = start + 1;
        while let Some(c) = self.ch(j) {
            if c == '\\' {
                j = self.after(j + 1);
                continue;
            }
            if c == quote {
                j += 1;
                break;
            }
            if c == '\n' && !multiline {
                break;
            }
            j += c.len_utf8();
        }
        let end = j.min(self.code.len());
        let is_key = self.language.key_strings && self.next_non_space(end) == Some(':');
        self.add(
            start,
            end,
            if is_key {
                CodeTokenKind::Property
            } else {
                CodeTokenKind::Str
            },
        );
        self.i = end;
        true
    }

    /// CSS colors: `#fff`, `#1a2b3c` (inside a rule).
    pub(super) fn color(&mut self) -> bool {
        let i = self.i;
        if self.ch(i) != Some('#') || self.language.mode != Mode::Css || self.braces == 0 {
            return false;
        }
        if self.prev(i).is_some_and(|c| self.is_word_char(c)) {
            return false;
        }
        let mut j = i + 1;
        while self.ch(j).is_some_and(|c| c.is_ascii_hexdigit()) {
            j += 1;
        }
        if !(3..=8).contains(&(j - i - 1)) || self.ch(j).is_some_and(|c| self.is_word_char(c)) {
            return false;
        }
        self.add(i, j, CodeTokenKind::Number);
        self.i = j;
        true
    }

    /// Shell options: `--force`, `-rf`.
    pub(super) fn flag(&mut self) -> bool {
        let i = self.i;
        if !self.language.flags || self.ch(i) != Some('-') {
            return false;
        }
        if self.prev(i).is_some_and(|c| !c.is_whitespace()) {
            return false;
        }
        if !self
            .ch(i + 1)
            .is_some_and(|c| c.is_alphabetic() || c == '-')
        {
            return false;
        }
        let mut j = i + 1;
        while self
            .ch(j)
            .is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            j = self.after(j);
        }
        self.add(i, j, CodeTokenKind::Property);
        self.i = j;
        true
    }

    pub(super) fn number(&mut self) -> bool {
        let i = self.i;
        if !self.ch(i).is_some_and(|c| c.is_ascii_digit())
            || self.prev(i).is_some_and(|c| self.is_word_char(c))
        {
            return false;
        }
        let mut j = i + 1;
        while let Some(c) = self.ch(j) {
            let fraction = c == '.' && self.ch(j + 1).is_some_and(|d| d.is_ascii_digit());
            if !(c.is_alphanumeric() || c == '_' || fraction) {
                break;
            }
            j += c.len_utf8();
        }
        self.add(i, j, CodeTokenKind::Number);
        self.i = j;
        true
    }

    pub(super) fn word(&mut self) -> bool {
        let i = self.i;
        if !self.is_word_start(i) {
            return false;
        }
        let language = self.language;
        let mut j = self.after(i);
        while self.ch(j).is_some_and(|c| self.is_word_char(c)) {
            j = self.after(j);
        }
        let word = &self.code[i..j];
        let lowered;
        let lookup = if language.ignore_case {
            lowered = word.to_lowercase();
            lowered.as_str()
        } else {
            word
        };
        let bytes = self.code.as_bytes();
        let after_dot = i > 0 && bytes[i - 1] == b'.' && !(i > 1 && bytes[i - 2] == b'.');
        let declared = self.decl_kind.is_some()
            && self.decl_end <= i
            && self.code[self.decl_end..i].trim().is_empty();
        let called = self.ch(j) == Some('(');
        let first = word.chars().next().unwrap_or(' ');
        let mut end = j;
        let kind = if language.mode == Mode::Css {
            self.css_kind(word, j)
        } else if after_dot && language.semantic {
            Some(if called {
                CodeTokenKind::Function
            } else {
                CodeTokenKind::Property
            })
        } else if language.keywords.contains(lookup) {
            Some(CodeTokenKind::Keyword)
        } else if language.literals.contains(lookup) {
            Some(CodeTokenKind::Literal)
        } else if declared {
            self.decl_kind
        } else if language.types.contains(lookup) {
            Some(CodeTokenKind::Type)
        } else if language.functions.contains(lookup) {
            Some(CodeTokenKind::Function)
        } else if language.dollar_vars && word.chars().count() > 1 && first == '$' {
            Some(CodeTokenKind::Property)
        } else if !language.semantic {
            None
        } else if language.macros
            && self.ch(j) == Some('!')
            && matches!(self.next_non_space(j + 1), Some('(' | '[' | '{'))
        {
            end = j + 1;
            Some(CodeTokenKind::Function)
        } else if (word.chars().count() == 1 && first.is_uppercase()) || is_pascal_case(word) {
            Some(CodeTokenKind::Type)
        } else if is_all_caps(word) {
            Some(CodeTokenKind::Literal)
        } else if called {
            Some(CodeTokenKind::Function)
        } else {
            None
        };
        self.decl_kind = if kind == Some(CodeTokenKind::Keyword) {
            if language.decl_functions.contains(lookup) {
                Some(CodeTokenKind::Function)
            } else if language.decl_types.contains(lookup) {
                Some(CodeTokenKind::Type)
            } else {
                None
            }
        } else {
            None
        };
        self.decl_end = j;
        if let Some(kind) = kind {
            self.add(i, end, kind);
        }
        self.i = end;
        true
    }

    pub(super) fn css_kind(&self, word: &str, end: usize) -> Option<CodeTokenKind> {
        let prev = self.prev(self.i).unwrap_or(' ');
        let next = self.next_non_space(end);
        if word.starts_with("--") {
            Some(CodeTokenKind::Property)
        } else if self.braces == 0 {
            Some(match prev {
                '.' | '#' => CodeTokenKind::Type,
                ':' => CodeTokenKind::Keyword,
                _ => CodeTokenKind::Tag,
            })
        } else if next == Some(':') && prev != ':' {
            Some(CodeTokenKind::Property)
        } else if self.ch(end) == Some('(') {
            Some(CodeTokenKind::Function)
        } else {
            None
        }
    }
}

fn is_pascal_case(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
        && word.chars().count() > 1
        && word.chars().any(char::is_lowercase)
}

fn is_all_caps(word: &str) -> bool {
    word.chars().count() >= 2
        && word.chars().next().is_some_and(char::is_uppercase)
        && word
            .chars()
            .all(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_')
}
