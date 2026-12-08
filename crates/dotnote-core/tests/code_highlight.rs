//! Tests of `code_highlight` (ported from the Android app's `CodeHighlightTest`).

use dotnote_core::code_highlight::{CodeTokenKind as K, tokens};

/// The highlighted text of each token, with its kind.
fn parts(code: &str, language: &str) -> Vec<(String, K)> {
    tokens(code, Some(language))
        .into_iter()
        .map(|t| (code[t.start..t.end].to_string(), t.kind))
        .collect()
}

fn has(result: &[(String, K)], text: &str, kind: K) -> bool {
    result.iter().any(|(t, k)| t == text && *k == kind)
}

fn list(items: &[(&str, K)]) -> Vec<(String, K)> {
    items.iter().map(|(t, k)| (t.to_string(), *k)).collect()
}

#[test]
fn rust_keywords_strings_and_comments() {
    let code =
        "fn greet(name: &str) -> String {\n    // say hi\n    format!(\"Hello, {name}!\")\n}";
    let r = parts(code, "rust");
    assert!(has(&r, "fn", K::Keyword));
    assert!(has(&r, "// say hi", K::Comment));
    assert!(has(&r, "\"Hello, {name}!\"", K::Str));
    assert!(has(&r, "greet", K::Function));
    assert!(has(&r, "String", K::Type));
    assert!(has(&r, "format!", K::Function));
}

#[test]
fn kotlin_types_functions_literals_and_annotations() {
    let r = parts(
        "@Composable\nfun Greet(name: String) { println(null) }",
        "kt",
    );
    assert!(has(&r, "@Composable", K::Type));
    assert!(has(&r, "fun", K::Keyword));
    assert!(has(&r, "Greet", K::Function));
    assert!(has(&r, "String", K::Type));
    assert!(has(&r, "println", K::Function));
    assert!(has(&r, "null", K::Literal));
}

#[test]
fn typescript_properties_and_builtin_types() {
    let r = parts("const n: number = user.age; user.save()", "ts");
    assert!(has(&r, "number", K::Type));
    assert!(has(&r, "age", K::Property));
    assert!(has(&r, "save", K::Function));
}

#[test]
fn rust_attributes() {
    let r = parts(
        "#[derive(Debug)]\nstruct P { x: i32, y: Option<u8> }",
        "rust",
    );
    assert!(has(&r, "#[derive(Debug)]", K::Type));
    assert!(has(&r, "P", K::Type));
    assert!(has(&r, "i32", K::Type));
}

#[test]
fn json_keys_are_properties() {
    let r = parts("{\"a\": \"b\", \"n\": 1, \"ok\": true}", "json");
    assert!(has(&r, "\"a\"", K::Property));
    assert!(has(&r, "\"b\"", K::Str));
    assert!(has(&r, "true", K::Literal));
}

#[test]
fn yaml_keys_and_comments() {
    let r = parts("name: app\nitems:\n  - id: 1 # one\n", "yaml");
    assert!(has(&r, "name", K::Property));
    assert!(has(&r, "items", K::Property));
    assert!(has(&r, "id", K::Property));
    assert!(has(&r, "# one", K::Comment));
}

#[test]
fn toml_tables_and_keys() {
    let r = parts("[package]\nname = \"x\"", "toml");
    assert!(has(&r, "[package]", K::Type));
    assert!(has(&r, "name", K::Property));
    assert!(has(&r, "\"x\"", K::Str));
}

#[test]
fn html_tags_attributes_and_comments() {
    let r = parts("<!-- hi --><a href=\"/x\" class='b'>t</a>", "html");
    assert!(has(&r, "<!-- hi -->", K::Comment));
    assert!(has(&r, "a", K::Tag));
    assert!(has(&r, "href", K::Property));
    assert!(has(&r, "\"/x\"", K::Str));
}

#[test]
fn css_selectors_properties_and_colors() {
    let r = parts(".card { color: #fff; margin: 4px !important; }", "css");
    assert!(has(&r, "card", K::Type));
    assert!(has(&r, "color", K::Property));
    assert!(has(&r, "#fff", K::Number));
    assert!(has(&r, "4px", K::Number));
    assert!(has(&r, "!important", K::Keyword));
}

#[test]
fn c_include_and_calls() {
    let r = parts("#include <stdio.h>\nint main() { printf(\"x\"); }", "c");
    assert!(has(&r, "#include", K::Keyword));
    assert!(has(&r, "<stdio.h>", K::Str));
    assert!(has(&r, "int", K::Type));
    assert!(has(&r, "printf", K::Function));
}

#[test]
fn diff_lines() {
    let r = parts("@@ -1 +1 @@\n-old\n+new\n same", "diff");
    assert!(has(&r, "-old", K::Removed));
    assert!(has(&r, "+new", K::Added));
    assert_eq!(r.len(), 3);
}

#[test]
fn ruby_symbols_and_php_variables() {
    assert!(has(&parts("x = :ok", "rb"), ":ok", K::Literal));
    assert!(has(&parts("echo $user;", "php"), "$user", K::Property));
}

#[test]
fn bash_flags_and_commands() {
    let r = parts("git commit -m \"x\" --amend", "sh");
    assert!(has(&r, "git", K::Function));
    assert!(has(&r, "-m", K::Property));
    assert!(has(&r, "--amend", K::Property));
}

#[test]
fn rust_lifetimes_are_not_strings() {
    assert!(
        parts("fn a<'a>(x: &'a str) {}", "rs")
            .iter()
            .all(|(_, k)| *k != K::Str)
    );
}

#[test]
fn python_triple_quotes_and_hash_comments() {
    let r = parts(
        "def f():\n    \"\"\"Doc\nmore\"\"\"\n    return 42  # answer",
        "py",
    );
    assert!(has(&r, "def", K::Keyword));
    assert!(has(&r, "\"\"\"Doc\nmore\"\"\"", K::Str));
    assert!(has(&r, "42", K::Number));
    assert!(has(&r, "# answer", K::Comment));
}

#[test]
fn bash_hash_only_starts_a_comment_after_a_space() {
    assert_eq!(
        parts("echo $# # count", "bash"),
        list(&[("echo", K::Keyword), ("# count", K::Comment)])
    );
}

#[test]
fn sql_keywords_in_any_case() {
    assert_eq!(
        parts("SELECT name FROM users -- all", "sql"),
        list(&[
            ("SELECT", K::Keyword),
            ("FROM", K::Keyword),
            ("-- all", K::Comment)
        ])
    );
}

#[test]
fn block_comments_and_escaped_quotes() {
    let r = parts("val s = \"a\\\"b\" /* note */", "kotlin");
    assert!(has(&r, "\"a\\\"b\"", K::Str));
    assert!(has(&r, "/* note */", K::Comment));
}

#[test]
fn numbers_inside_words_are_not_numbers() {
    let texts: Vec<_> = parts("x2 = 3.14", "python")
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert_eq!(texts, ["3.14"]);
}

#[test]
fn unknown_language_only_gets_strings_and_numbers() {
    assert_eq!(
        parts("if x == \"y\" then 1 // no", "brainfuck"),
        list(&[("\"y\"", K::Str), ("1", K::Number)])
    );
    assert_eq!(tokens("1", None).len(), 1, "no info string is plain too");
}

#[test]
fn the_info_string_picks_the_language() {
    let code = "fn x() {}";
    assert_eq!(
        tokens(code, Some("rust")),
        tokens(code, Some("  RS title=x "))
    );
}

#[test]
fn an_unclosed_string_ends_at_the_line() {
    let r = parts("let s = \"open\nnext", "js");
    let strings: Vec<_> = r.iter().filter(|(_, k)| *k == K::Str).collect();
    assert_eq!(strings.len(), 1);
    assert_eq!(strings[0].0, "\"open");
}

#[test]
fn multi_byte_text_keeps_offsets_on_char_boundaries() {
    let code = "// 日本語 🙂\nlet s = \"héllo 🙂\"; let 名前 = 1; x.é";
    for language in [
        "rust", "js", "py", "css", "html", "yaml", "toml", "sh", "diff", "md", "json",
    ] {
        for t in tokens(code, Some(language)) {
            assert!(code.is_char_boundary(t.start) && code.is_char_boundary(t.end));
            assert!(t.start < t.end);
        }
    }
    let r = parts(code, "js");
    assert!(has(&r, "// 日本語 🙂", K::Comment));
    assert!(has(&r, "\"héllo 🙂\"", K::Str));
}

#[test]
fn tokens_never_overlap_and_stay_in_order() {
    let code = "fn a() { /* x */ \"s\" } # [ ] \" ' ` \\ <!-- -->\n\n---\n";
    for language in [
        "rust", "kotlin", "py", "css", "html", "yaml", "toml", "sh", "diff", "md", "sql",
    ] {
        let mut end = 0;
        for t in tokens(code, Some(language)) {
            assert!(t.start >= end, "{language}: {t:?}");
            end = t.end;
        }
        assert!(end <= code.len());
    }
}

#[test]
fn empty_and_unterminated_input_is_fine() {
    for language in ["rust", "html", "yaml", "toml", "css", "diff", "md"] {
        assert!(tokens("", Some(language)).is_empty() || language == "diff");
        tokens("<a href=\"", Some(language));
        tokens("/* never closed", Some(language));
        tokens("[", Some(language));
        tokens("#[", Some(language));
    }
}
