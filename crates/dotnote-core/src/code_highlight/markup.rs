//! HTML/XML, diff and markdown: the languages scanned by tags or by line
//! instead of word by word.

use super::{CodeTokenKind, Scanner};

impl Scanner<'_> {
    pub(super) fn markup(&mut self) {
        while let Some(c) = self.ch(self.i) {
            let i = self.i;
            let next = self.ch(i + 1);
            if self.starts("<!--", i) {
                let end = self
                    .find_str("-->", i + 4)
                    .map_or(self.code.len(), |at| at + 3);
                self.add(i, end, CodeTokenKind::Comment);
                self.i = end;
            } else if c == '<'
                && next.is_some_and(|n| n.is_alphabetic() || matches!(n, '/' | '!' | '?'))
            {
                self.tag();
            } else if c == '&'
                && let Some(end) = self.entity_end()
            {
                self.add(i, end, CodeTokenKind::Literal);
                self.i = end;
            } else {
                self.i += c.len_utf8();
            }
        }
    }

    pub(super) fn entity_end(&self) -> Option<usize> {
        let i = self.i;
        let mut j = i + 1;
        while j - i < 10 && self.ch(j).is_some_and(|c| c.is_alphanumeric() || c == '#') {
            j = self.after(j);
        }
        (j > i + 1 && self.ch(j) == Some(';')).then_some(j + 1)
    }

    pub(super) fn tag(&mut self) {
        let mut j = self.i + 1;
        while matches!(self.ch(j), Some('/' | '!' | '?')) {
            j += 1;
        }
        let name_start = j;
        while self
            .ch(j)
            .is_some_and(|c| c.is_alphanumeric() || "-_:.".contains(c))
        {
            j = self.after(j);
        }
        self.add(name_start, j, CodeTokenKind::Tag);
        while let Some(c) = self.ch(j) {
            if c == '>' {
                break;
            }
            if c == '"' || c == '\'' {
                let close = self
                    .find(|d| d == c, j + 1)
                    .map_or(self.code.len(), |at| at + 1);
                self.add(j, close, CodeTokenKind::Str);
                j = close;
            } else if c.is_alphabetic() || matches!(c, '@' | ':' | '_') {
                let start = j;
                while self
                    .ch(j)
                    .is_some_and(|c| c.is_alphanumeric() || "-_:.@".contains(c))
                {
                    j = self.after(j);
                }
                self.add(start, j, CodeTokenKind::Property);
            } else {
                j += c.len_utf8();
            }
        }
        self.i = (j + 1).min(self.code.len());
    }

    /// Calls `action(start, end)` for every line (without its `\n`).
    pub(super) fn each_line(&mut self, mut action: impl FnMut(&mut Self, usize, usize)) {
        let mut start = 0;
        while start <= self.code.len() {
            let end = self.line_end(start);
            action(self, start, end);
            start = end + 1;
        }
    }

    pub(super) fn diff(&mut self) {
        self.each_line(|this, start, end| {
            let line = &this.code[start..end];
            let kind = if line.starts_with("+++")
                || line.starts_with("---")
                || line.starts_with("diff ")
                || line.starts_with("index ")
            {
                Some(CodeTokenKind::Keyword)
            } else if line.starts_with("@@") {
                Some(CodeTokenKind::Function)
            } else if line.starts_with('+') {
                Some(CodeTokenKind::Added)
            } else if line.starts_with('-') {
                Some(CodeTokenKind::Removed)
            } else {
                None
            };
            if let Some(kind) = kind {
                this.add(start, end, kind);
            }
        });
    }

    pub(super) fn markdown(&mut self) {
        let mut fenced = false;
        self.each_line(|this, start, end| {
            let trimmed = this.code[start..end].trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                this.add(start, end, CodeTokenKind::Comment);
            } else if fenced {
            } else if trimmed.starts_with('#') && trimmed.trim_start_matches('#').starts_with(' ') {
                this.add(start, end, CodeTokenKind::Keyword);
            } else if trimmed.starts_with('>') {
                this.add(start, end, CodeTokenKind::Comment);
            } else {
                this.inline_code(start, end);
            }
        });
    }

    pub(super) fn inline_code(&mut self, start: usize, end: usize) {
        let mut k = start;
        while k < end {
            if self.ch(k) != Some('`') {
                k = self.after(k);
                continue;
            }
            match self.find(|c| c == '`', k + 1) {
                Some(close) if close < end => {
                    self.add(k, close + 1, CodeTokenKind::Str);
                    k = close + 1;
                }
                _ => break,
            }
        }
    }
}
