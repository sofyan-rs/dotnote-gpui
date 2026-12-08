//! Export a note as a printable HTML page (File → Export as PDF…). The app opens
//! the page in the browser, whose print dialog (it opens by itself) saves it as a PDF.
//!
//! - Markdown becomes HTML with the `markdown` crate (CommonMark + GFM tables,
//!   task lists, strikethrough). Raw HTML in a note is escaped, not run.
//! - Formulas (`$x^2$`, `$$ ... $$`) are drawn with `math::render` and inlined
//!   as SVG, so the page needs nothing from the internet.
//! - Fenced code blocks get syntax colors (`code_highlight`), as inline styles.
//! - Local images are inlined as `data:` URIs, so the page works from a temp file.
//!
//! No gpui here.

use std::fs;
use std::path::Path;

use markdown::{Constructs, Options, ParseOptions};

use crate::code_highlight::{CodeTokenKind, tokens};
use crate::math;

const STYLE: &str = "\
body{font:16px/1.6 -apple-system,'Segoe UI',Roboto,'Helvetica Neue',sans-serif;color:#1a1a1a;max-width:46rem;margin:2rem auto;padding:0 1rem}\
h1,h2,h3,h4{line-height:1.25}\
pre{background:#f4f4f5;padding:.75rem 1rem;border-radius:6px;overflow-x:auto;white-space:pre-wrap}\
code{font-family:ui-monospace,Menlo,Consolas,monospace;font-size:.9em}\
:not(pre)>code{background:#f4f4f5;padding:.1em .3em;border-radius:4px}\
blockquote{margin:1em 0;padding-left:1em;border-left:3px solid #d4d4d8;color:#52525b}\
table{border-collapse:collapse}th,td{border:1px solid #d4d4d8;padding:.35rem .7rem}\
img{max-width:100%}\
.math-display{text-align:center;margin:1em 0}\
.math-error{color:#b91c1c;font-family:ui-monospace,Menlo,Consolas,monospace}\
@page{margin:0}\
.sheet{width:100%;border:0;border-collapse:collapse}.sheet>*>tr>td{border:0;padding:0}.gap{height:0}\
@media print{body{margin:0;max-width:none;padding:0 16mm}.gap{height:16mm}pre,blockquote,img,table{break-inside:avoid}}";

/// The whole HTML page for `text`. `note_dir` is the folder of the note, where
/// relative image paths start.
pub fn note_html(title: &str, text: &str, note_dir: &Path) -> String {
    let body = body_html(text);
    let body = draw_math(&body);
    let body = color_code(&body);
    let body = inline_images(&body, note_dir);
    format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><title>{}</title><style>{STYLE}</style></head><body>\n<table class=\"sheet\"><thead><tr><td><div class=\"gap\"></div></td></tr></thead><tfoot><tr><td><div class=\"gap\"></div></td></tr></tfoot><tbody><tr><td>\n{body}</td></tr></tbody></table><script>addEventListener('load',()=>setTimeout(print,300))</script></body></html>\n",
        escape(title)
    )
}

fn body_html(text: &str) -> String {
    let mut options = Options::gfm();
    options.parse = ParseOptions {
        constructs: Constructs {
            math_flow: true,
            math_text: true,
            ..Constructs::gfm()
        },
        ..ParseOptions::gfm()
    };
    // Parsing markdown never fails without MDX; fall back to escaped text anyway.
    markdown::to_html_with_options(&split_one_line_blocks(text), &options)
        .unwrap_or_else(|_| format!("<pre>{}</pre>", escape(text)))
}

/// The parser only makes a display formula of `$$` on lines of their own, so a
/// line that is just `$$ x $$` becomes three lines (the editors treat it as a
/// block too). Code fences are left alone.
fn split_one_line_blocks(text: &str) -> String {
    let mut in_fence = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
        }
        let one_line =
            !in_fence && trimmed.len() > 4 && trimmed.starts_with("$$") && trimmed.ends_with("$$");
        if one_line {
            out.push_str("$$\n");
            out.push_str(trimmed[2..trimmed.len() - 2].trim());
            out.push_str("\n$$\n");
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Replaces the parser's math nodes with SVG pictures.
fn draw_math(html: &str) -> String {
    let html = replace_tags(
        html,
        "<pre><code class=\"language-math math-display\">",
        "</code></pre>",
        |latex| formula_html(latex, true, "<div class=\"math-display\">", "</div>"),
    );
    replace_tags(
        &html,
        "<code class=\"language-math math-inline\">",
        "</code>",
        |latex| {
            // Money isn't math: apply the same rules as the editor.
            if math::inline_formula(&format!("${latex}$"), None).is_none() {
                return format!("${}$", escape(latex));
            }
            formula_html(latex, false, "", "")
        },
    )
}

fn formula_html(escaped: &str, display: bool, open: &str, close: &str) -> String {
    let latex = unescape(escaped);
    match math::render(latex.trim(), display, 16.0, 1.0, [0, 0, 0]) {
        Ok(image) => {
            let below = (image.height - image.baseline).max(0.0);
            let svg = image.svg.replacen(
                "<svg",
                &format!("<svg style=\"vertical-align:-{below:.2}px\""),
                1,
            );
            format!("{open}{svg}{close}")
        }
        Err(_) => format!("<span class=\"math-error\">{}</span>", escape(&latex)),
    }
}

/// Colors the words of fenced code blocks: `<pre><code class="language-x">`.
fn color_code(html: &str) -> String {
    let start = "<pre><code class=\"language-";
    let end = "</code></pre>";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(from) = rest.find(start) {
        let after = &rest[from + start.len()..];
        let (Some(quote), Some(to)) = (after.find("\">"), after.find(end)) else {
            break;
        };
        if quote > to {
            break;
        }
        out.push_str(&rest[..from]);
        let language = &after[..quote];
        let code = unescape(&after[quote + 2..to]);
        out.push_str(&format!(
            "<pre><code class=\"language-{language}\">{}{end}",
            colored_spans(&code, language)
        ));
        rest = &after[to + end.len()..];
    }
    out.push_str(rest);
    out
}

/// `code` as escaped HTML with a `<span style="color">` around each token.
fn colored_spans(code: &str, language: &str) -> String {
    let mut out = String::with_capacity(code.len() * 2);
    let mut at = 0;
    for token in tokens(code, Some(language)) {
        out.push_str(&escape(&code[at..token.start]));
        out.push_str(&format!(
            "<span style=\"color:{}\">{}</span>",
            token_color(token.kind),
            escape(&code[token.start..token.end])
        ));
        at = token.end;
    }
    out.push_str(&escape(&code[at..]));
    out
}

/// Colors readable on the page's light background.
fn token_color(kind: CodeTokenKind) -> &'static str {
    match kind {
        CodeTokenKind::Keyword => "#cf222e",
        CodeTokenKind::Str => "#0a3069",
        CodeTokenKind::Comment => "#6e7781;font-style:italic",
        CodeTokenKind::Number | CodeTokenKind::Literal => "#0550ae",
        CodeTokenKind::Type => "#953800",
        CodeTokenKind::Function => "#8250df",
        CodeTokenKind::Property => "#116329",
        CodeTokenKind::Tag => "#116329",
        CodeTokenKind::Added => "#1a7f37",
        CodeTokenKind::Removed => "#cf222e",
    }
}

/// Replaces every `start ... end` in `html` with `f(text between)`.
fn replace_tags(html: &str, start: &str, end: &str, f: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(from) = rest.find(start) {
        let after = &rest[from + start.len()..];
        let Some(to) = after.find(end) else { break };
        out.push_str(&rest[..from]);
        out.push_str(&f(&after[..to]));
        rest = &after[to + end.len()..];
    }
    out.push_str(rest);
    out
}

/// Turns `<img src="relative/path.png">` into a `data:` URI. Web images and
/// files that can't be read stay as they are.
fn inline_images(html: &str, note_dir: &Path) -> String {
    let marker = "<img src=\"";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(from) = rest.find(marker) {
        let after = &rest[from + marker.len()..];
        let Some(to) = after.find('"') else { break };
        out.push_str(&rest[..from + marker.len()]);
        let src = &after[..to];
        match data_uri(src, note_dir) {
            Some(uri) => out.push_str(&uri),
            None => out.push_str(src),
        }
        rest = &after[to..];
    }
    out.push_str(rest);
    out
}

fn data_uri(src: &str, note_dir: &Path) -> Option<String> {
    if src.contains("://") || src.starts_with("data:") {
        return None;
    }
    let relative = percent_decode(&unescape(src));
    let bytes = fs::read(note_dir.join(relative)).ok()?;
    let mime = match Path::new(src)
        .extension()?
        .to_str()?
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `%20` → space (markdown writes image paths percent-encoded).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = text.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_no_browser_header_or_footer_and_keeps_its_own_margins() {
        let html = note_html("Note", "text", Path::new("."));
        // Zero page margin: the browser has no room for its date, title and address.
        assert!(html.contains("@page{margin:0}"));
        // The spacer rows repeat on every printed page, so text keeps its margin.
        assert!(html.contains("<thead>") && html.contains("<tfoot>"));
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn markdown_becomes_html_and_raw_html_is_escaped() {
        let html = note_html(
            "A & B",
            "# Hi\n\n- [x] done\n\n<script>x</script>",
            Path::new("."),
        );
        assert!(html.contains("<title>A &amp; B</title>"));
        assert!(html.contains("<h1>Hi</h1>"));
        assert!(html.contains("type=\"checkbox\""));
        assert!(!html.contains("<script>x</script>"));
    }

    #[test]
    fn formulas_become_svg_and_money_stays_text() {
        let html = note_html(
            "t",
            "Area $x^2$ costs $5 and $10.\n\n$$\\frac{a}{b}$$\n",
            Path::new("."),
        );
        assert_eq!(html.matches("<svg").count(), 2, "{html}");
        assert!(html.contains("$5 and $10"));
        assert!(html.contains("class=\"math-display\""));
    }

    #[test]
    fn code_blocks_get_colors_and_stay_escaped() {
        let html = note_html(
            "t",
            "```rust\nfn a<T>() { \"x & y\" } // 日本\n```\n\n```\nplain <b>\n```",
            Path::new("."),
        );
        assert!(
            html.contains("<span style=\"color:#cf222e\">fn</span>"),
            "{html}"
        );
        assert!(html.contains("&quot;x &amp; y&quot;"));
        assert!(html.contains("日本</span>"));
        assert!(
            html.contains("plain &lt;b&gt;"),
            "no language: only escaped"
        );
    }

    #[test]
    fn a_bad_formula_is_shown_as_source() {
        let html = note_html("t", "$\\nosuchcommand{x}$", Path::new("."));
        assert!(html.contains("math-error"), "{html}");
    }

    #[test]
    fn local_images_are_inlined_with_percent_names_and_multibyte_text() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".img")).unwrap();
        fs::write(dir.path().join(".img/a b.png"), b"foo").unwrap();
        let html = note_html(
            "日本語",
            "![x](.img/a%20b.png) ![w](https://e.com/a.png) 🙂",
            dir.path(),
        );
        assert!(html.contains("data:image/png;base64,Zm9v"), "{html}");
        assert!(html.contains("https://e.com/a.png"));
        assert!(html.contains("🙂"));
    }
}
