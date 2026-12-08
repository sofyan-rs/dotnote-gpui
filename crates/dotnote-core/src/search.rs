//! Turning the vault tree into flat lists: all files (for the quick switcher)
//! and the currently visible rows (for the file tree view).

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

use crate::node::VaultNode;

/// Every markdown file under `root`, in tree order. Folders themselves are left out.
pub fn flatten_files(root: &VaultNode) -> Vec<&VaultNode> {
    let mut files = Vec::new();
    collect_files(root, &mut files);
    files
}

fn collect_files<'a>(node: &'a VaultNode, files: &mut Vec<&'a VaultNode>) {
    for child in &node.children {
        if child.is_dir {
            collect_files(child, files);
        } else {
            files.push(child);
        }
    }
}

/// Files whose name contains `query`, ignoring letter case.
/// An empty (or whitespace-only) query matches everything.
pub fn filter_files<'a>(files: &[&'a VaultNode], query: &str) -> Vec<&'a VaultNode> {
    let query = query.trim().to_lowercase();
    files
        .iter()
        .copied()
        .filter(|file| query.is_empty() || file.name.to_lowercase().contains(&query))
        .collect()
}

/// One row the file tree should draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleRow {
    pub path: PathBuf,
    pub name: String,
    /// 0 for items directly inside the vault root.
    pub depth: usize,
    pub is_dir: bool,
    pub is_expanded: bool,
}

/// The rows to draw for `root`, given which folders are expanded.
/// The vault root itself is not a row; its children are at depth 0.
pub fn visible_rows(root: &VaultNode, expanded: &HashSet<PathBuf>) -> Vec<VisibleRow> {
    let mut rows = Vec::new();
    collect_rows(root, expanded, 0, &mut rows);
    rows
}

fn collect_rows(
    node: &VaultNode,
    expanded: &HashSet<PathBuf>,
    depth: usize,
    rows: &mut Vec<VisibleRow>,
) {
    for child in &node.children {
        let is_expanded = child.is_dir && expanded.contains(&child.path);
        rows.push(VisibleRow {
            path: child.path.clone(),
            name: child.name.clone(),
            depth,
            is_dir: child.is_dir,
            is_expanded,
        });
        if is_expanded {
            collect_rows(child, expanded, depth + 1, rows);
        }
    }
}

/// How the search words are matched (the toggles of the quick switcher).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct MatchOptions {
    /// `Aa`: letter case must be the same (else it is ignored).
    pub match_case: bool,
    /// `ab`: a hit must be a whole word, not a part of a longer one.
    pub whole_word: bool,
}

/// Byte ranges of `text` where any of `words` occurs, ignoring letter case, sorted and
/// merged so none overlap. `words` must already be lowercase. Ranges are on char
/// boundaries of `text` itself, even if lowercasing changes a char's byte length.
pub fn match_ranges(text: &str, words: &[&str]) -> Vec<Range<usize>> {
    match_ranges_with(text, words, MatchOptions::default())
}

/// Like `match_ranges`, following `options`. Without `match_case`, `words` must be
/// lowercase; with it, they are matched as typed.
pub fn match_ranges_with(text: &str, words: &[&str], options: MatchOptions) -> Vec<Range<usize>> {
    // Lowercase char by char, remembering which original char each lowered byte came from.
    let mut lowered = String::new();
    let mut origin: Vec<Range<usize>> = Vec::new();
    if !options.match_case {
        for (start, ch) in text.char_indices() {
            let before = lowered.len();
            lowered.extend(ch.to_lowercase());
            origin.extend((before..lowered.len()).map(|_| start..start + ch.len_utf8()));
        }
    }
    let haystack = if options.match_case { text } else { &lowered };

    let mut found: Vec<Range<usize>> = Vec::new();
    for word in words.iter().filter(|word| !word.is_empty()) {
        for (at, _) in haystack.match_indices(word) {
            let range = if options.match_case {
                at..at + word.len()
            } else {
                origin[at].start..origin[at + word.len() - 1].end
            };
            if !options.whole_word || is_whole_word(text, &range) {
                found.push(range);
            }
        }
    }
    found.sort_by_key(|range| range.start);

    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in found {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

/// True if the chars right before and after `range` in `text` aren't letters, digits or `_`.
fn is_whole_word(text: &str, range: &Range<usize>) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    !text[..range.start].chars().next_back().is_some_and(is_word)
        && !text[range.end..].chars().next().is_some_and(is_word)
}

/// True if every one of `words` occurs in `text` (see `match_ranges_with`).
pub fn matches_all(text: &str, words: &[&str], options: MatchOptions) -> bool {
    words
        .iter()
        .all(|word| !match_ranges_with(text, &[word], options).is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_ranges_ignores_case_and_merges() {
        assert_eq!(match_ranges("Akun Steam", &["a"]), vec![0..1, 8..9]);
        assert_eq!(match_ranges("Akun", &["ak", "kun"]), vec![0..4]);
        assert!(match_ranges("Akun", &["x"]).is_empty());
        assert!(match_ranges("Akun", &[""]).is_empty());
    }

    #[test]
    fn case_and_whole_word_options() {
        let case = MatchOptions {
            match_case: true,
            whole_word: false,
        };
        assert_eq!(match_ranges_with("Akun akun", &["Akun"], case), vec![0..4]);
        assert_eq!(match_ranges_with("Akun akun", &["akun"], case), vec![5..9]);
        let whole = MatchOptions {
            match_case: false,
            whole_word: true,
        };
        let text = "cat concat cat_x (cat) Cat";
        assert_eq!(
            match_ranges_with(text, &["cat"], whole),
            vec![0..3, 18..21, 23..26],
            "not inside concat or cat_x"
        );
        // Multi-byte neighbours count as letters.
        assert!(match_ranges_with("日本語x", &["日本語"], whole).is_empty());
        assert_eq!(
            match_ranges_with("日本語 x", &["日本語"], whole),
            vec![0..9]
        );
        assert!(matches_all(
            "Plan 2026",
            &["plan", "2026"],
            MatchOptions::default()
        ));
        assert!(!matches_all("Plan 2026", &["plan"], case_only()));
        assert!(matches_all("Plan 2026", &["Plan"], case_only()));
    }

    fn case_only() -> MatchOptions {
        MatchOptions {
            match_case: true,
            whole_word: false,
        }
    }

    #[test]
    fn match_ranges_stay_on_char_boundaries() {
        let text = "日本語 Ünï 🙂 note";
        for range in match_ranges(text, &["ü", "本", "🙂", "note"]) {
            assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        }
        assert_eq!(match_ranges("日本語", &["本"]), vec![3..6]);
        // 'İ' lowercases to two chars ("i̇"); the range still covers the whole original char.
        assert_eq!(match_ranges("İx", &["x"]), vec![2..3]);
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn file(path: &str) -> VaultNode {
        VaultNode {
            path: PathBuf::from(path),
            name: path.rsplit('/').next().unwrap().to_string(),
            is_dir: false,
            children: Vec::new(),
        }
    }

    fn folder(path: &str, children: Vec<VaultNode>) -> VaultNode {
        VaultNode {
            is_dir: true,
            children,
            ..file(path)
        }
    }

    /// vault/
    ///   Projects/
    ///     Archive/old.md
    ///     Plan.md
    ///   Welcome.md
    fn sample() -> VaultNode {
        folder(
            "vault",
            vec![
                folder(
                    "vault/Projects",
                    vec![
                        folder(
                            "vault/Projects/Archive",
                            vec![file("vault/Projects/Archive/old.md")],
                        ),
                        file("vault/Projects/Plan.md"),
                    ],
                ),
                file("vault/Welcome.md"),
            ],
        )
    }

    fn names(nodes: &[&VaultNode]) -> Vec<String> {
        nodes.iter().map(|n| n.name.clone()).collect()
    }

    #[test]
    fn flatten_returns_only_files_in_tree_order() {
        let root = sample();
        assert_eq!(
            names(&flatten_files(&root)),
            ["old.md", "Plan.md", "Welcome.md"]
        );
    }

    #[test]
    fn filter_is_case_insensitive_and_empty_matches_all() {
        let root = sample();
        let files = flatten_files(&root);
        assert_eq!(names(&filter_files(&files, "PLAN")), ["Plan.md"]);
        assert_eq!(filter_files(&files, "  ").len(), 3);
        assert!(filter_files(&files, "nothing").is_empty());
    }

    #[test]
    fn collapsed_tree_shows_only_top_level() {
        let rows = visible_rows(&sample(), &HashSet::new());
        let shown: Vec<(&str, usize)> = rows.iter().map(|r| (r.name.as_str(), r.depth)).collect();
        assert_eq!(shown, [("Projects", 0), ("Welcome.md", 0)]);
        assert!(!rows[0].is_expanded);
    }

    #[test]
    fn expanded_folders_show_children_with_depth() {
        let expanded: HashSet<PathBuf> = [
            PathBuf::from("vault/Projects"),
            PathBuf::from("vault/Projects/Archive"),
        ]
        .into();
        let rows = visible_rows(&sample(), &expanded);
        let shown: Vec<(&str, usize)> = rows.iter().map(|r| (r.name.as_str(), r.depth)).collect();
        assert_eq!(
            shown,
            [
                ("Projects", 0),
                ("Archive", 1),
                ("old.md", 2),
                ("Plan.md", 1),
                ("Welcome.md", 0)
            ]
        );
    }

    #[test]
    fn expanded_child_of_collapsed_parent_stays_hidden() {
        let expanded: HashSet<PathBuf> = [PathBuf::from("vault/Projects/Archive")].into();
        let rows = visible_rows(&sample(), &expanded);
        assert_eq!(rows.len(), 2);
    }
}
