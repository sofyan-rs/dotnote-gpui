//! `content_search::search_files` on real files.

use std::fs;

use dotnote_core::content_search::search_files;

#[test]
fn ranks_by_occurrences_and_skips_locked_and_binary_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name);
    fs::write(path("one.md"), "apple pie").unwrap();
    fs::write(path("many.md"), "apple apple apple\nsecond line").unwrap();
    fs::write(path("none.md"), "banana").unwrap();
    fs::write(path("locked.md.age"), "apple").unwrap();
    fs::write(
        path("binary.md"),
        [0xff, 0xfe, b'a', b'p', b'p', b'l', b'e'],
    )
    .unwrap();
    fs::write(path("crlf.md"), "x\r\napple\r\n").unwrap();
    let paths: Vec<_> = [
        "one.md",
        "many.md",
        "none.md",
        "locked.md.age",
        "binary.md",
        "crlf.md",
        "missing.md",
    ]
    .iter()
    .map(|name| path(name))
    .collect();

    let found = search_files(&paths, "APPLE");
    let names: Vec<_> = found
        .iter()
        .map(|m| m.path.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(names[0], "many.md", "most occurrences first");
    assert_eq!(
        names.len(),
        3,
        "locked, binary, missing and non-matching are out: {names:?}"
    );
    assert!(names.contains(&"one.md".to_string()) && names.contains(&"crlf.md".to_string()));
    let crlf = found.iter().find(|m| m.path.ends_with("crlf.md")).unwrap();
    assert_eq!(crlf.hit.snippet, "apple");
}

#[test]
fn an_empty_query_finds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let note = dir.path().join("a.md");
    fs::write(&note, "text").unwrap();
    assert!(search_files(&[note], "   ").is_empty());
}

#[test]
fn match_case_and_whole_word_apply_to_note_text() {
    use dotnote_core::content_search::{find_with, terms_with};
    use dotnote_core::search::MatchOptions;

    let text = "Concat the cat and the Cat\n";
    let find = |query: &str, options| find_with(text, &terms_with(query, options), options);

    let plain = MatchOptions::default();
    assert_eq!(find("CAT", plain).unwrap().count, 3, "any case, any place");

    let case = MatchOptions {
        match_case: true,
        whole_word: false,
    };
    assert_eq!(find("Cat", case).unwrap().count, 1);
    assert!(find("CAT", case).is_none());

    let whole = MatchOptions {
        match_case: false,
        whole_word: true,
    };
    let hit = find("cat", whole).unwrap();
    assert_eq!(hit.count, 2, "not inside Concat");
    assert_eq!(hit.first, 11..14);
    assert_eq!(hit.highlights.len(), 2);

    let both = MatchOptions {
        match_case: true,
        whole_word: true,
    };
    assert_eq!(find("Cat", both).unwrap().count, 1);
}
