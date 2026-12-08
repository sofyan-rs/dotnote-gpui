//! Syntax highlighting for fenced code blocks: comments, strings, numbers,
//! keywords, types, functions, properties, tags and diff lines. A small scanner,
//! not a parser: good enough to make code in a note readable and colorful, the
//! same way in Live mode, Preview and the PDF export. Ported from Dotnote for
//! Android (`CodeHighlight.kt`); the languages are in `code_languages.rs`.
//!
//! Offsets are UTF-8 byte offsets on char boundaries. No gpui here.

mod keys;
mod markup;
mod source;

use crate::code_languages::{Language, Mode, language_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeTokenKind {
    Keyword,
    Str,
    Comment,
    Number,
    /// `true`, `null`, constants (`MAX_SIZE`), symbols.
    Literal,
    /// Type and class names, annotations, Rust attributes, TOML tables.
    Type,
    /// Function and method names, macros.
    Function,
    /// Object properties, JSON/YAML/TOML keys, CSS properties, HTML attributes, variables.
    Property,
    /// HTML/XML tag names, CSS selectors.
    Tag,
    /// A diff line that was added.
    Added,
    /// A diff line that was removed.
    Removed,
}

/// `start..end` (end excluded) of the code is one `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeToken {
    pub start: usize,
    pub end: usize,
    pub kind: CodeTokenKind,
}

/// The highlighted parts of `code`, in order, not overlapping. `info` is the
/// fence's info string (` ```kotlin `); an unknown or missing language only gets
/// strings and numbers.
pub fn tokens(code: &str, info: Option<&str>) -> Vec<CodeToken> {
    Scanner::new(code, language_of(info)).scan()
}

struct Scanner<'a> {
    code: &'a str,
    language: &'static Language,
    tokens: Vec<CodeToken>,
    i: usize,
    /// CSS: how deep inside `{ }` the scan is.
    braces: usize,
    decl_kind: Option<CodeTokenKind>,
    decl_end: usize,
}

impl<'a> Scanner<'a> {
    fn new(code: &'a str, language: &'static Language) -> Self {
        Scanner {
            code,
            language,
            tokens: Vec::new(),
            i: 0,
            braces: 0,
            decl_kind: None,
            decl_end: 0,
        }
    }

    fn scan(mut self) -> Vec<CodeToken> {
        match self.language.mode {
            Mode::Markup => self.markup(),
            Mode::Diff => self.diff(),
            Mode::Markdown => self.markdown(),
            _ => self.source(),
        }
        self.tokens
    }

    fn add(&mut self, start: usize, end: usize, kind: CodeTokenKind) {
        if end > start {
            self.tokens.push(CodeToken { start, end, kind });
        }
    }

    fn ch(&self, at: usize) -> Option<char> {
        self.code.get(at..)?.chars().next()
    }

    fn prev(&self, at: usize) -> Option<char> {
        self.code.get(..at)?.chars().next_back()
    }

    /// The index after the char at `at` (one past the end at the end of the text).
    fn after(&self, at: usize) -> usize {
        at + self.ch(at).map_or(1, char::len_utf8)
    }

    fn starts(&self, text: &str, at: usize) -> bool {
        self.code
            .get(at..)
            .is_some_and(|rest| rest.starts_with(text))
    }

    fn find(&self, needle: impl Fn(char) -> bool, from: usize) -> Option<usize> {
        self.code.get(from..)?.find(needle).map(|at| at + from)
    }

    fn find_str(&self, needle: &str, from: usize) -> Option<usize> {
        self.code.get(from..)?.find(needle).map(|at| at + from)
    }

    fn line_end(&self, from: usize) -> usize {
        self.find(|c| c == '\n', from).unwrap_or(self.code.len())
    }

    fn next_non_space(&self, from: usize) -> Option<char> {
        let mut j = from;
        while matches!(self.ch(j), Some(' ' | '\t')) {
            j += 1;
        }
        self.ch(j)
    }

    fn is_word_char(&self, c: char) -> bool {
        c.is_alphanumeric() || c == '_' || c == '$' || (c == '-' && self.language.mode == Mode::Css)
    }

    fn is_word_start(&self, at: usize) -> bool {
        let Some(c) = self.ch(at) else { return false };
        if c.is_alphabetic() || c == '_' || c == '$' {
            return true;
        }
        // CSS: `-webkit-box`, `--var`.
        self.language.mode == Mode::Css
            && c == '-'
            && self
                .ch(at + 1)
                .is_some_and(|next| next.is_alphabetic() || next == '-')
    }
}
