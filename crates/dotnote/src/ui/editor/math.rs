//! Formulas in the Preview: `$x^2$` inside a line and `$$ ... $$` as a block are
//! drawn as pictures. gpui-kit's markdown parser already finds the math nodes; these
//! two plugins decide which of them are formulas (`dotnote_core::math`, same rules
//! as Android: "$5 and $10" is text) and draw them from an SVG made by `latex-rust`.
//!
//! A formula that can't be drawn (a typo like `\fraq`) stays as the text typed, in
//! the error color, so it can be fixed. Live and Source show formulas as typed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use dotnote_core::math::{self, Formula};
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast::Node,
};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    AnyElement, App, Hsla, Image, ImageFormat, IntoElement, ParentElement as _, Pixels,
    Styled as _, Window, div, img, px,
};

/// The SVG is made at the size it's shown. gpui rasterizes an SVG picture at twice
/// its size by itself, which is what keeps it sharp on a high-DPI screen.
const SCALE: f32 = 1.;
/// The cache is emptied when it grows past this many formulas.
const CACHE_LIMIT: usize = 512;

/// A formula drawn as a picture, ready to show.
struct Drawn {
    image: Arc<Image>,
    width: f32,
    height: f32,
    baseline: f32,
}

type Key = (String, bool, u32, [u8; 3]);

/// Drawing is cheap (about a millisecond) but happens on every frame, so a picture
/// is kept for as long as its formula, size and color stay the same.
fn drawn(formula: &Formula, font_px: f32, color: Hsla) -> Option<Arc<Drawn>> {
    static CACHE: Mutex<Option<HashMap<Key, Option<Arc<Drawn>>>>> = Mutex::new(None);
    let rgba = color.to_rgb();
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    let rgb = [channel(rgba.r), channel(rgba.g), channel(rgba.b)];
    let key = (
        formula.latex.clone(),
        formula.display,
        (font_px * 100.) as u32,
        rgb,
    );

    let mut guard = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some(found) = cache.get(&key) {
        return found.clone();
    }
    let result = math::render(&formula.latex, formula.display, font_px, SCALE, rgb)
        .map(|picture| {
            Arc::new(Drawn {
                image: Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    picture.svg.into_bytes(),
                )),
                width: picture.width,
                height: picture.height,
                baseline: picture.baseline,
            })
        })
        .map_err(|error| log::debug!("formula `{}` can't be drawn: {error}", formula.latex))
        .ok();
    if cache.len() >= CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(key, result.clone());
    result
}

fn picture(drawn: &Drawn) -> impl IntoElement {
    img(drawn.image.clone())
        .w(px(drawn.width))
        .h(px(drawn.height))
}

/// The text of a formula that can't be drawn.
fn source_text(node: &MarkdownNode, cx: &App) -> AnyElement {
    div()
        .text_color(cx.theme().danger)
        .child(node.as_text().to_string())
        .into_any_element()
}

fn font_px(window: &Window) -> f32 {
    let size: Pixels = window.text_style().font_size.to_pixels(window.rem_size());
    f32::from(size)
}

/// `$x^2$` and `$$x^2$$` inside a line.
pub struct InlineMath;

impl MarkdownPlugin for InlineMath {
    fn name(&self) -> &str {
        "dotnote-inline-math"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::InlineMath(_) = node else {
            return None;
        };
        let raw = cx.node_source(node)?;
        let end = node.position()?.end.offset;
        let after = cx.source().get(end..)?.chars().next();
        let formula = math::inline_formula(raw, after)?;
        Some(
            MarkdownNode::new(self.name().to_string(), formula)
                .text(raw.to_string())
                .markdown(raw.to_string()),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = window.text_style().color;
        match node
            .data::<Formula>()
            .and_then(|formula| drawn(formula, font_px(window), color))
        {
            Some(found) => picture(&found).into_any_element(),
            None => source_text(node, cx),
        }
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let formula = node.data::<Formula>()?;
        let color = context.text_style().color;
        match drawn(formula, f32::from(context.font_size()), color) {
            // The formula's own baseline sits on the text's baseline.
            Some(found) => {
                Some(InlineElement::new(picture(&found)).with_baseline(px(found.baseline)))
            }
            None => Some(InlineElement::new(self.render(node, window, cx))),
        }
    }
}

/// A `$$` block over its own lines, drawn in the middle of the page.
pub struct BlockMath;

impl MarkdownPlugin for BlockMath {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "dotnote-block-math"
    }

    fn parse(&self, node: &Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let Node::Math(block) = node else {
            return None;
        };
        let formula = math::block_formula(&block.value)?;
        let raw = cx.node_source(node)?.to_string();
        Some(
            MarkdownNode::new(self.name().to_string(), formula)
                .text(raw.clone())
                .markdown(raw),
        )
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = window.text_style().color;
        let found = node
            .data::<Formula>()
            .and_then(|formula| drawn(formula, font_px(window), color));
        let content = match found {
            Some(found) => picture(&found).into_any_element(),
            None => source_text(node, cx),
        };
        h_flex().w_full().justify_center().py_2().child(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{TestAppContext, hsla};

    #[gpui_kit::test]
    fn a_drawn_formula_is_a_picture_gpui_can_rasterize(cx: &mut TestAppContext) {
        let formula = Formula {
            latex: r"\frac{-b \pm \sqrt{b^2-4ac}}{2a}".into(),
            display: false,
        };
        let found = drawn(&formula, 16., hsla(0., 0., 1., 1.)).expect("it can be drawn");
        assert!(found.width > 20. && found.height > 10.);
        assert!(found.baseline > 0. && found.baseline < found.height);

        let rendered = cx
            .update(|cx| found.image.to_image_data(cx.svg_renderer()))
            .expect("gpui rasterizes the SVG");
        let size = rendered.size(0);
        // gpui rasterizes at twice the size it's shown, which keeps it sharp on a Retina screen.
        let ratio = size.width.0 as f32 / found.width;
        assert!((ratio - 2.).abs() < 0.2, "{ratio}");
    }

    #[test]
    fn a_picture_is_kept_for_the_same_formula_size_and_color() {
        let formula = Formula {
            latex: "a^2 + b^2 = c^2".into(),
            display: false,
        };
        let white = hsla(0., 0., 1., 1.);
        let first = drawn(&formula, 16., white).unwrap();
        assert!(Arc::ptr_eq(&first, &drawn(&formula, 16., white).unwrap()));
        let bigger = drawn(&formula, 24., white).unwrap();
        assert!(bigger.width > first.width);
    }

    #[test]
    fn a_formula_with_a_typo_is_not_drawn() {
        let formula = Formula {
            latex: r"\fraq{1}{2}".into(),
            display: false,
        };
        assert!(drawn(&formula, 16., hsla(0., 0., 0., 1.)).is_none());
    }
}
