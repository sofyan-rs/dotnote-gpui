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
