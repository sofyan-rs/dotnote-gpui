//! Searching inside notes (the quick switcher's "text" results): which notes
//! contain every word of a query (any letter case, any order), how often, and a
//! one-line snippet around the first hit. Ported from Dotnote for Android
//! (`ContentSearch.kt`) so both apps rank and cut snippets the same way.
//!
//! `terms` and `find` are pure. `search_files` reads the files (locked notes are
//! never read) and is meant to run on a background thread.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::line_ending::normalize;
use crate::lock::is_locked_note;
use crate::search::{MatchOptions, match_ranges_with};

/// Longest snippet, in characters, before it is cut around the hit with "…".
pub const SNIPPET_LENGTH: usize = 90;
/// How many characters to keep before the hit when a long line is cut.
const CONTEXT_BEFORE: usize = 24;
/// Notes bigger than this are skipped (they're not notes, and reading them is slow).
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// At most this many notes are returned.
pub const MAX_RESULTS: usize = 30;

/// What `find` found in one note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// How many times the words occur in the note, for ranking.
    pub count: usize,
    /// Byte range of the first hit in the note's text (with `\n` line endings).
    pub first: Range<usize>,
    /// The line of the first hit, cleaned up and cut to `SNIPPET_LENGTH` chars.
    pub snippet: String,
    /// Byte ranges of the words inside `snippet`, sorted and not overlapping.
    pub highlights: Vec<Range<usize>>,
}

/// A note that matched, ready to list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentMatch {
    pub path: PathBuf,
    pub hit: Hit,
}

/// The words of `query`: split at whitespace, lowercased, without repeats.
pub fn terms(query: &str) -> Vec<String> {
    terms_with(query, MatchOptions::default())
}

/// Like `terms`; with `match_case` the words keep their letter case.
pub fn terms_with(query: &str, options: MatchOptions) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in query.split_whitespace() {
        let word = if options.match_case {
            word.to_string()
        } else {
            word.to_lowercase()
        };
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// Where `text` contains every one of `terms` (lowercase), or `None` if a word is
/// missing or there are no words.
pub fn find(text: &str, terms: &[String]) -> Option<Hit> {
    find_with(text, terms, MatchOptions::default())
}

/// Like `find`, following `options` (`terms` made with `terms_with` and the same options).
pub fn find_with(text: &str, terms: &[String], options: MatchOptions) -> Option<Hit> {
    if terms.is_empty() {
        return None;
    }
    let mut first: Option<Range<usize>> = None;
    let mut count = 0;
    for term in terms {
        let ranges = match_ranges_with(text, &[term.as_str()], options);
        let earliest = ranges.first()?;
        count += ranges.len();
        // The earliest hit wins; at the same place the longer word wins.
        let better = match &first {
            None => true,
            Some(current) => {
                earliest.start < current.start
                    || (earliest.start == current.start && earliest.len() > current.len())
            }
        };
        if better {
            first = Some(earliest.clone());
        }
    }
    let first = first?;
    let (snippet, highlights) = snippet(text, first.start, terms, options);
    Some(Hit {
        count,
        first,
        snippet,
        highlights,
    })
}

/// The line around byte `offset`, without its block marker, cut to fit, and where
/// `terms` are inside it.
fn snippet(
    text: &str,
    offset: usize,
    terms: &[String],
    options: MatchOptions,
) -> (String, Vec<Range<usize>>) {
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    let mut line = text[start..end].trim_end_matches('\r');
    let mut hit = offset - start;

    // Indentation and a "- [ ] " in front only take room.
    let trimmed = line.trim_start();
    hit = hit.saturating_sub(line.len() - trimmed.len());
    line = trimmed;
    let marker = marker_len(line);
    if marker > 0 && hit >= marker {
        line = &line[marker..];
        hit -= marker;
    }

    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let hit_char = chars.iter().position(|(at, _)| *at >= hit).unwrap_or(0);
    let cut = if chars.len() > SNIPPET_LENGTH {
        let from = hit_char
            .saturating_sub(CONTEXT_BEFORE)
            .min(chars.len() - SNIPPET_LENGTH);
        let to = from + SNIPPET_LENGTH;
        let byte = |index: usize| chars.get(index).map_or(line.len(), |(at, _)| *at);
        let middle = line[byte(from)..byte(to)].trim();
        let before = if from > 0 { "…" } else { "" };
        let after = if to < chars.len() { "…" } else { "" };
        format!("{before}{middle}{after}")
    } else {
        line.to_string()
    };

    let words: Vec<&str> = terms.iter().map(String::as_str).collect();
    let highlights = match_ranges_with(&cut, &words, options);
    (cut, highlights)
}

/// Length in bytes of a block marker at the start of `line`: `## `, `> `, `- `,
/// `1. `, `- [x] `. Zero if there is none.
fn marker_len(line: &str) -> usize {
    let bytes = line.as_bytes();
    let after_spaces = |from: usize| {
        let rest = &line[from..];
        from + (rest.len() - rest.trim_start().len())
    };
    // Heading: 1 to 6 '#' then whitespace.
    let hashes = bytes.iter().take_while(|&&b| b == b'#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(char::is_whitespace) {
        return after_spaces(hashes);
    }
    // Quote: '>' and any spaces.
    if bytes.first() == Some(&b'>') {
        return after_spaces(1);
    }
    // Bullet ("- ", also "- [ ] ") or number ("1. ", "1) ").
    let list_end = if matches!(bytes.first(), Some(b'-' | b'*' | b'+')) {
        Some(1)
    } else {
        let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        (digits > 0 && matches!(bytes.get(digits), Some(b'.' | b')'))).then_some(digits + 1)
    };
    if let Some(end) = list_end
        && line[end..].starts_with(char::is_whitespace)
    {
        let mut at = after_spaces(end);
        let rest = &line[at..];
        if rest.len() >= 3
            && rest.starts_with('[')
            && matches!(rest.as_bytes()[1], b' ' | b'x' | b'X')
            && rest.as_bytes()[2] == b']'
            && rest[3..].starts_with(char::is_whitespace)
        {
            at = after_spaces(at + 3);
        }
        return at;
    }
    0
}

/// Searches the notes at `paths` for `query`. Skips locked notes, files that are
/// too big or not UTF-8, and files that can't be read. Best match first: most
/// occurrences, then most recently changed. At most `MAX_RESULTS`.
pub fn search_files(paths: &[PathBuf], query: &str) -> Vec<ContentMatch> {
    search_files_with(paths, query, MatchOptions::default())
}

/// Like `search_files`, following `options`.
pub fn search_files_with(
    paths: &[PathBuf],
    query: &str,
    options: MatchOptions,
) -> Vec<ContentMatch> {
    let terms = terms_with(query, options);
    if terms.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(ContentMatch, SystemTime)> = paths
        .iter()
        .filter(|path| !is_locked_note(path))
        .filter_map(|path| {
            let text = read_note(path)?;
            let hit = find_with(&text, &terms, options)?;
            let modified = fs::metadata(path)
                .and_then(|meta| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some((
                ContentMatch {
                    path: path.clone(),
                    hit,
                },
                modified,
            ))
        })
        .collect();
    found.sort_by(|(a, a_time), (b, b_time)| {
        b.hit
            .count
            .cmp(&a.hit.count)
            .then_with(|| b_time.cmp(a_time))
    });
    found.truncate(MAX_RESULTS);
    found.into_iter().map(|(found, _)| found).collect()
}

/// The text of a note with `\n` endings (like the editor's buffer), or `None`.
fn read_note(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(normalize(&String::from_utf8(bytes).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(query: &str) -> Vec<String> {
        terms(query)
    }

    #[test]
    fn terms_split_lowercase_and_dedupe() {
        assert_eq!(t("  Foo  bar FOO "), vec!["foo", "bar"]);
        assert!(t("   ").is_empty());
    }

    #[test]
    fn find_needs_every_word_in_any_order() {
        let text = "Buy milk\nand some eggs";
        assert!(find(text, &t("eggs MILK")).is_some());
        assert!(find(text, &t("milk bread")).is_none());
        assert!(find(text, &[]).is_none());
    }

    #[test]
    fn find_counts_and_locates_the_first_hit() {
        let hit = find("a cat, a Cat, a dog", &t("cat dog")).unwrap();
        assert_eq!(hit.count, 3);
        assert_eq!(hit.first, 2..5);
    }

    #[test]
    fn snippet_drops_markers_and_highlights_words() {
        let hit = find("intro\n## Weekly review notes", &t("review")).unwrap();
        assert_eq!(hit.snippet, "Weekly review notes");
        assert_eq!(hit.highlights, vec![7..13]);

        let task = find("- [x] pay the bills", &t("bills")).unwrap();
        assert_eq!(task.snippet, "pay the bills");
        let quote = find("> quoted words", &t("words")).unwrap();
        assert_eq!(quote.snippet, "quoted words");
        let numbered = find("  12. second step", &t("step")).unwrap();
        assert_eq!(numbered.snippet, "second step");
    }

    #[test]
    fn a_marker_after_the_hit_stays() {
        // The word is inside the marker itself: keep the line as it is.
        let hit = find("- item", &t("-")).unwrap();
        assert_eq!(hit.snippet, "- item");
    }

    #[test]
    fn long_lines_are_cut_around_the_hit() {
        let text = format!("{} needle {}", "a".repeat(200), "b".repeat(200));
        let hit = find(&text, &t("needle")).unwrap();
        assert!(hit.snippet.starts_with('…') && hit.snippet.ends_with('…'));
        assert!(hit.snippet.contains("needle"));
        assert!(hit.snippet.chars().count() <= SNIPPET_LENGTH + 2);
        assert_eq!(hit.highlights.len(), 1);
        let range = hit.highlights[0].clone();
        assert_eq!(&hit.snippet[range], "needle");
    }

    #[test]
    fn multi_byte_text_is_cut_on_char_boundaries() {
        let text = format!("{}🙂 日本語 {}", "é".repeat(150), "ü".repeat(150));
        let hit = find(&text, &t("日本語")).unwrap();
        assert!(hit.snippet.contains("日本語"));
        assert_eq!(&hit.snippet[hit.highlights[0].clone()], "日本語");
    }

    #[test]
    fn crlf_lines_have_no_trailing_return() {
        let hit = find("one\r\ntwo words\r\nthree", &t("words")).unwrap();
        assert_eq!(hit.snippet, "two words");
    }
}
