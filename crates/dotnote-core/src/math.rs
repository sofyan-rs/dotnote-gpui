//! LaTeX math in notes, written like Obsidian and KaTeX: `$x^2$` inside a line and
//! `$$ ... $$` as a block. The same rules as Dotnote for Android (`MathText.kt`).
//!
//! `inline_formula` and `block_formula` decide what counts as a formula (a dollar
//! amount like "$5 and $10" isn't one); `render` turns LaTeX into an SVG picture
//! with its size and baseline, using the pure-Rust `latex-rust` crate (its STIX
//! Two Math font is bundled, so nothing is needed on the computer).
//!
//! No gpui here: the Preview shows the SVG (`ui/editor/math.rs`).

use std::sync::OnceLock;

use latex_rust::{
    Color, Dim, MathFont, MathStyle, SvgOptions, layout, parse, render_svg_with_metrics,
};

/// A formula: its LaTeX source, and whether it is a block (`$$`) or inline (`$`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formula {
    pub latex: String,
    pub display: bool,
}

/// A formula in an inline math node: `raw` is the node's text as typed
/// (`$x^2$`, `$$x^2$$`) and `after` the character right after it, if any.
///
/// `$$...$$` is always a formula (drawn in display style). A single `$` is one
/// only if the opening `$` isn't followed by a space, the closing one doesn't
/// follow a space and isn't followed by a digit, so "$5 and $10" stays text.
pub fn inline_formula(raw: &str, after: Option<char>) -> Option<Formula> {
    let dollars = raw.chars().take_while(|&c| c == '$').count();
    if dollars == 0 || raw.len() < dollars * 2 || !raw.ends_with(&"$".repeat(dollars)) {
        return None;
    }
    let inner = &raw[dollars..raw.len() - dollars];
    if inner.trim().is_empty() {
        return None;
    }
    if dollars >= 2 {
        return Some(Formula {
            latex: inner.trim().to_string(),
            display: true,
        });
    }
    let starts_with_space = inner.starts_with(char::is_whitespace);
    let ends_with_space = inner.ends_with(char::is_whitespace);
    let digit_follows = after.is_some_and(|c| c.is_ascii_digit());
    if starts_with_space || ends_with_space || digit_follows {
        return None;
    }
    Some(Formula {
        latex: inner.to_string(),
        display: false,
    })
}

/// A `$$` block (its body, as the markdown parser gives it).
pub fn block_formula(body: &str) -> Option<Formula> {
    let latex = body.trim();
    (!latex.is_empty()).then(|| Formula {
        latex: latex.to_string(),
        display: true,
    })
}

/// A formula drawn as an SVG picture. Sizes are in CSS pixels at the requested
/// font size; `baseline` is the distance from the top down to the text baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct MathImage {
    pub svg: String,
    pub width: f32,
    pub height: f32,
    pub baseline: f32,
}

/// CSS pixels per point (an SVG `pt` is 96/72 px).
const PX_PER_PT: f64 = 96.0 / 72.0;

fn font() -> Result<&'static MathFont, String> {
    static FONT: OnceLock<Result<MathFont, String>> = OnceLock::new();
    FONT.get_or_init(|| MathFont::stix_two_math().map_err(|error| format!("{error:?}")))
        .as_ref()
        .map_err(Clone::clone)
}

fn to_f64(dim: &Dim) -> f64 {
    match dim.as_ratio() {
        Some((num, den)) if den != 0 => num as f64 / den as f64,
        _ => dim.to_dec_string().parse().unwrap_or(0.0),
    }
}

/// Draws `latex` with an em of `font_px` pixels in the color `rgb`. `scale` (2 for
/// a sharp picture on a high-DPI screen) makes the SVG that many times bigger; the
/// returned sizes stay in logical pixels, so show the picture at `width` x `height`.
/// `Err` has a short reason (unknown command, bad syntax) for a formula that can't be drawn.
pub fn render(
    latex: &str,
    display: bool,
    font_px: f32,
    scale: f32,
    rgb: [u8; 3],
) -> Result<MathImage, String> {
    let font = font()?;
    let ast = parse(latex).map_err(|error| format!("{error:?}"))?;
    let style = if display {
        MathStyle::Display
    } else {
        MathStyle::Text
    };
    let boxed = layout(&ast, font, style).map_err(|error| format!("{error:?}"))?;

    // The SVG is in points; ask for an em that comes out `font_px * scale` pixels wide.
    let em_pt = f64::from(font_px) * f64::from(scale) / PX_PER_PT;
    let mut options = SvgOptions::new();
    options.font_size_pt = Dim::ratio((em_pt * 1000.0).round() as i64, 1000);
    options.color = Color::rgb(rgb[0], rgb[1], rgb[2]);
    options.display = display;
    let image =
        render_svg_with_metrics(&boxed, font, &options).map_err(|error| format!("{error:?}"))?;

    let to_logical = |dim: &Dim| (to_f64(dim) * PX_PER_PT / f64::from(scale)) as f32;
    Ok(MathImage {
        width: to_logical(&image.width_pt),
        height: to_logical(&image.height_pt),
        baseline: to_logical(&image.baseline_pt),
        svg: image.svg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inline(raw: &str, after: Option<char>) -> Option<String> {
        inline_formula(raw, after).map(|formula| formula.latex)
    }

    #[test]
    fn single_dollars_follow_the_obsidian_rules() {
        assert_eq!(inline("$x^2$", None), Some("x^2".into()));
        assert_eq!(inline("$x^2$", Some('.')), Some("x^2".into()));
        // Money isn't math.
        assert_eq!(
            inline("$5 and $", Some('1')),
            None,
            "closing before a digit"
        );
        assert_eq!(inline("$ x$", None), None, "opening followed by a space");
        assert_eq!(inline("$x $", None), None, "closing after a space");
        assert_eq!(inline("$$", None), None);
        assert_eq!(inline("not math", None), None);
    }

    #[test]
    fn double_dollars_are_display_math() {
        let formula = inline_formula("$$ a + b $$", None).unwrap();
        assert_eq!(
            formula,
            Formula {
                latex: "a + b".into(),
                display: true
            }
        );
        assert_eq!(inline_formula("$$  $$", None), None);
        assert_eq!(block_formula("\n x = 1 \n").unwrap().latex, "x = 1");
        assert!(block_formula("  \n").is_none());
    }

    #[test]
    fn multi_byte_formulas_are_kept_whole() {
        assert_eq!(inline("$日本語$", None), Some("日本語".into()));
        assert_eq!(inline("$🙂$", None), Some("🙂".into()));
    }

    #[test]
    fn a_formula_renders_with_sane_metrics() {
        let small = render("x^2", false, 16.0, 2.0, [255, 255, 255]).unwrap();
        assert!(small.svg.contains("<svg"));
        assert!(
            small.svg.contains("#ffffff") || small.svg.contains("#FFFFFF"),
            "color is used"
        );
        // Roughly an em wide and a bit taller; the baseline is inside the picture.
        assert!(small.width > 6.0 && small.width < 40.0, "{}", small.width);
        assert!(
            small.height > 8.0 && small.height < 40.0,
            "{}",
            small.height
        );
        assert!(small.baseline > 0.0 && small.baseline < small.height);

        let double = render("x^2", false, 16.0, 1.0, [0, 0, 0]).unwrap();
        assert!(
            (double.width - small.width).abs() < 0.5,
            "scale doesn't change the logical size"
        );
    }

    #[test]
    fn display_style_is_bigger_than_text_style() {
        let fraction = r"\frac{\sum_{i=1}^{n} i}{2}";
        let text = render(fraction, false, 16.0, 2.0, [0, 0, 0]).unwrap();
        let display = render(fraction, true, 16.0, 2.0, [0, 0, 0]).unwrap();
        assert!(display.height > text.height);
    }

    #[test]
    fn bad_latex_is_an_error_not_a_picture() {
        assert!(render(r"\badcommand{x}", false, 16.0, 2.0, [0, 0, 0]).is_err());
        assert!(render(r"\frac{1", false, 16.0, 2.0, [0, 0, 0]).is_err());
    }

    #[test]
    fn matrices_and_text_render() {
        assert!(
            render(
                r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
                true,
                16.0,
                2.0,
                [0, 0, 0]
            )
            .is_ok()
        );
        assert!(render(r"x \text{ for all } y", false, 16.0, 2.0, [0, 0, 0]).is_ok());
    }
}
