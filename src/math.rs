//! Only generated, bounded path outlines reach the SVG renderer.
use super::*;
use base::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    TextViewState, markdown_ast::Node,
};
use latex_rust::{
    Color, Dim, MathFont, MathStyle, SvgOptions, layout, parse, render_svg_with_metrics,
};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone)]
pub struct Formula {
    pub tex: SharedString,
    image: Arc<Image>,
    w: f32,
    h: f32,
    baseline: f32,
}
impl Formula {
    pub fn element(&self, scale: f32) -> impl IntoElement {
        img(self.image.clone())
            .w(px(self.w * scale))
            .h(px(self.h * scale))
            .flex_shrink_0()
    }
}
// Reject extreme dimensions before either renderer allocates a surface.
// The PDF rasterizer uses 24 pixels per em at its default resolution.
pub(super) fn bounded_layout(
    tex: &str,
    display: bool,
) -> Option<(&'static MathFont, latex_rust::MathBox)> {
    static FONT: OnceLock<Option<MathFont>> = OnceLock::new();
    if tex.len() > 2048 || tex.is_empty() {
        return None;
    }
    let font = FONT
        .get_or_init(|| MathFont::stix_two_math().ok())
        .as_ref()?;
    let ast = parse(tex).ok()?;
    let style = if display {
        MathStyle::Display
    } else {
        MathStyle::Text
    };
    let tree = layout(&ast, font, style).ok()?;
    let em = |d: &Dim| f32::from_bits(d.to_ieee32_bits());
    let width = em(&tree.width);
    let height = em(&(&tree.height + &tree.depth));
    if !(0.0..=120.).contains(&width) || !(0.0..=36.).contains(&height) {
        return None;
    }
    Some((font, tree))
}

fn typeset(tex: SharedString, display: bool) -> Option<Formula> {
    let (font, tree) = bounded_layout(&tex, display)?;
    let mut opts = SvgOptions::new();
    opts.font_size_pt = Dim::from_i64(if display { 36 } else { 25 });
    opts.color = Color::rgb(239, 240, 242);
    let svg = render_svg_with_metrics(&tree, font, &opts).ok()?;
    let pts = |d: Dim| f32::from_bits(d.to_ieee32_bits()) * 2. / 3.;
    let (w, h, baseline) = (pts(svg.width_pt), pts(svg.height_pt), pts(svg.baseline_pt));
    if !(0.1..=1900.).contains(&w)
        || !(0.1..=600.).contains(&h)
        || !(0.0..=h).contains(&baseline)
        || svg.svg.len() > 200_000
    {
        return None;
    }
    Some(Formula {
        tex,
        image: Arc::new(Image::from_bytes(ImageFormat::Svg, svg.svg.into_bytes())),
        w,
        h,
        baseline,
    })
}
#[derive(Default)]
struct Pending {
    started: AtomicBool,
    figure: OnceLock<Option<Formula>>,
}
#[derive(Default)]
pub struct Cache(std::sync::Mutex<std::collections::HashMap<String, Arc<Pending>>>);
pub struct Math {
    pub cache: Arc<Cache>,
    pub block: bool,
    pub owner: WeakEntity<Oncilla>,
    pub state: WeakEntity<TextViewState>,
}
impl Math {
    fn figure<'a>(&self, node: &'a MarkdownNode, cx: &mut App) -> Option<&'a Formula> {
        let pending = node.data::<Arc<Pending>>()?;
        if !pending.started.swap(true, Ordering::Relaxed) {
            let (tex, display, state, pending) = (
                SharedString::from(node.as_text().to_owned()),
                self.block,
                self.state.clone(),
                pending.clone(),
            );
            let job = cx.background_spawn(async move {
                std::panic::catch_unwind(|| typeset(tex, display))
                    .ok()
                    .flatten()
            });
            cx.spawn(async move |cx| {
                let _ = pending.figure.set(job.await);
                let _ = state.update(cx, |s, cx| s.invalidate_inline_layout(cx));
            })
            .detach();
        }
        pending.figure.get()?.as_ref()
    }
    fn clickable(&self, f: &Formula, index: usize, scale: f32) -> Stateful<Div> {
        let (owner, formula) = (self.owner.clone(), f.clone());
        row()
            .id(("formula", index))
            .cursor_pointer()
            .child(f.element(scale))
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |s, cx| {
                    s.formula = Some(formula.clone());
                    cx.notify()
                });
            })
    }
}
impl MarkdownPlugin for Math {
    fn name(&self) -> &str {
        if self.block {
            "equation"
        } else {
            "inline-equation"
        }
    }
    fn is_block(&self) -> bool {
        self.block
    }
    fn parse(&self, node: &Node, ctx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let tex = match node {
            Node::InlineMath(n) if !self.block => &n.value,
            Node::Math(n) if self.block => &n.value,
            _ => return None,
        };
        let source = ctx.node_source(node)?;
        if tex.len() > 2048
            || tex.trim().is_empty()
            || !source.trim_end().ends_with('$')
            || (self.block && (!source.trim_end().ends_with("$$") || source.trim() == "$$"))
            || (!self.block && (tex.trim() != tex || tex.contains('\n')))
        {
            return None;
        }
        let mut cache = self.cache.0.lock().ok()?;
        if cache.len() >= 64 && !cache.contains_key(tex) {
            return None;
        }
        let pending = cache.entry(tex.clone()).or_default().clone();
        Some(
            MarkdownNode::new(self.name(), pending)
                .text(tex.clone())
                .markdown(source.to_owned())
                .accessibility_label(tex.clone()),
        )
    }
    fn render_inline(
        &self,
        node: &MarkdownNode,
        ctx: &InlineRenderContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let f = self.figure(node, cx)?;
        let ratio = f32::from(ctx.font_size()) / 16.;
        Some(
            InlineElement::new(self.clickable(f, node.source_range()?.start, ratio))
                .with_baseline(px(f.baseline * ratio)),
        )
    }
    fn render(&self, node: &MarkdownNode, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(f) = self.figure(node, cx) else {
            return div()
                .font_family("monospace")
                .child(node.as_text().to_owned());
        };
        let ix = node.source_range().map_or(0, |r| r.start);
        row()
            .w_full()
            .min_w_0()
            .py_3()
            .px_3()
            .bg(rgb(0x1c1e21))
            .rounded_lg()
            .gap_2()
            .child(
                row()
                    .id(("math-scroll", ix))
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .child(fill())
                    .child(self.clickable(f, ix, 1.))
                    .child(fill()),
            )
            .child(super::rich::copy_button(
                ("copy-tex", ix),
                f.tex.clone(),
                "Copy LaTeX",
            ))
    }
}
#[cfg(test)]
mod tests {
    use super::typeset;
    #[test]
    fn formulas() {
        for tex in [
            r"\frac{a}{b}",
            r"\int_0^1 x^2\,dx",
            r"\begin{bmatrix}1&2\\3&4\end{bmatrix}",
        ] {
            assert!(typeset(tex.into(), true).is_some());
        }
        assert!(super::bounded_layout(&"W".repeat(500), true).is_none());
        assert!(typeset(r"\frac{x}{".into(), false).is_none());
        assert!(typeset(r"\input{file}".into(), true).is_none());
    }
}
