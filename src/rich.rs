use super::*;
use base::text::{
    MarkdownExtensions, MarkdownNode, SelectionFormat, TextView, TextViewMotion, TextViewState,
    TextViewStyle, markdown_ast::Node,
};
use component::{
    menu::{ContextMenuExt, PopupMenuItem},
    tooltip::Tooltip,
};
use std::time::Duration;

pub(super) fn user_message(id: i64, text: SharedString) -> AnyElement {
    div()
        .id(("sent", id as usize))
        .child(text.clone())
        .context_menu(move |menu, _, _| {
            let text = text.clone();
            menu.item(
                PopupMenuItem::new("Copy message").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                }),
            )
        })
        .into_any_element()
}

pub fn copy_button(
    id: impl Into<ElementId>,
    text: SharedString,
    title: &'static str,
) -> Stateful<Div> {
    button(id)
        .h(px(25.))
        .px_2()
        .gap_1()
        .text_color(rgb(0xc6cad0))
        .text_size(px(12.))
        .child(icon(I::Copy, 13.))
        .child(title)
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            cx.stop_propagation()
        })
}
pub fn safe_url(raw: &str) -> Option<url::Url> {
    let url = url::Url::parse(raw).ok()?;
    (raw.len() <= 2048
        && !raw.contains(char::is_control)
        && url.scheme() == "https"
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

// Normalize model delimiters only in prose. Avoid matching prices as the start of a formula.
pub fn normalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut fence = None;
    let mut inline = 0;
    for line in input.split_inclusive('\n') {
        let trim = line.trim_start();
        let n = trim
            .chars()
            .take_while(|&c| trim.starts_with(c) && matches!(c, '~' | '`'))
            .count();
        if n >= 3 || fence.is_some() {
            if let Some((ch, len)) = fence {
                if n >= len && trim.starts_with(ch) && trim[n..].trim().is_empty() {
                    fence = None
                }
            } else {
                fence = Some((trim.as_bytes()[0] as char, n));
                inline = 0
            }
            out.push_str(line);
            continue;
        }
        let mut s = line;
        while !s.is_empty() {
            if s.starts_with('`') {
                let n = s.bytes().take_while(|&b| b == 96).count();
                if inline == 0 {
                    inline = n
                } else if inline == n {
                    inline = 0
                }
                out.push_str(&s[..n]);
                s = &s[n..];
                continue;
            }
            if inline == 0 {
                if s.starts_with(r"\[") || s.starts_with(r"\]") || s.starts_with("$$") {
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n')
                    }
                    out.push_str("$$");
                    s = &s[2..];
                    if !s.starts_with('\n') {
                        out.push('\n')
                    }
                    continue;
                }
                if s.starts_with(r"\(") || s.starts_with(r"\)") {
                    out.push('$');
                    s = &s[2..];
                    continue;
                }
                if s.starts_with(r"\$") || s.starts_with(r"\\") {
                    out.push_str(&s[..2]);
                    s = &s[2..];
                    continue;
                }
                if let Some(after) = s.strip_prefix('$')
                    && after.starts_with(|c: char| c.is_ascii_digit())
                {
                    let tail = after
                        .trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ',' | '.'));
                    let paired = after.split_once('$').is_some_and(|(expr, rest)| {
                        !expr.ends_with(char::is_whitespace) && !rest.starts_with('$')
                    });
                    if !paired && (tail.is_empty() || tail.starts_with(char::is_whitespace)) {
                        out.push('\\')
                    }
                }
            }
            let c = s.chars().next().unwrap();
            out.push(c);
            s = &s[c.len_utf8()..]
        }
    }
    out
}
fn sheet_cell(cell: &str) -> String {
    let mut s = cell.replace(['\n', '\r', '\t'], " ");
    if s.trim_start().starts_with(['=', '+', '-', '@']) {
        s.insert(0, '\'')
    }
    s
}
struct Document {
    state: Entity<TextViewState>,
    source: SharedString,
    raw: bool,
    extensions: MarkdownExtensions,
}
impl Oncilla {
    fn explain(&mut self, text: &str, w: &mut Window, cx: &mut Context<Self>) {
        let old = self.draft.read(cx).value();
        let prompt = format!(
            "{}Explain this step by step: {}",
            if old.is_empty() {
                String::new()
            } else {
                format!("{old} ")
            },
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        self.draft.update(cx, |i, cx| i.set_value(prompt, w, cx));
        self.formula = None;
        cx.notify()
    }
    pub(super) fn formula_view(&self, f: &math::Formula, cx: &mut Context<Self>) -> Div {
        let tex = f.tex.clone();
        col()
            .size_full()
            .bg(rgb(palette().bg))
            .text_color(rgb(palette().text))
            .text_size(px(14.))
            .p_6()
            .gap_4()
            .child(
                row().child("Equation").child(fill()).child(
                    button("back")
                        .child(icon(I::X, 20.))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.formula = None;
                            cx.notify()
                        })),
                ),
            )
            .child(
                row()
                    .id("expanded")
                    .flex_1()
                    .overflow_scroll()
                    .child(fill())
                    .child(f.element(1.8))
                    .child(fill()),
            )
            .child(
                div()
                    .font_family("monospace")
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(palette().tile))
                    .child(tex.clone()),
            )
            .child(
                row()
                    .justify_center()
                    .gap_3()
                    .child(copy_button("copy-tex", tex.clone(), "Copy LaTeX"))
                    .child(
                        button("explain")
                            .bg(rgb(0x243c35))
                            .text_color(rgb(palette().accent))
                            .child("Explain equation")
                            .on_click(cx.listener(move |s, _, w, cx| s.explain(&tex, w, cx))),
                    ),
            )
    }
    pub(super) fn rich(
        &self,
        id: i64,
        source: SharedString,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let owner = cx.weak_entity();
        let doc = w.use_keyed_state(("document", id as usize), cx, |_, cx| {
            let state = cx.new(|cx| TextViewState::markdown("", cx));
            let mut extensions = MarkdownExtensions::default().raw_html(false);
            for block in [false, true] {
                extensions = extensions.plugin(math::Math {
                    block,
                    cache: Default::default(),
                    owner: owner.clone(),
                    state: state.downgrade(),
                });
            }
            extensions = extensions
                .block_parser(|node, ctx| {
                    if !matches!(node, Node::Blockquote(_)) {
                        return None;
                    }
                    let source = ctx.node_source(node)?;
                    let text = source
                        .strip_prefix("> [!TIP]")?
                        .lines()
                        .map(|l| l.trim_start_matches('>').trim())
                        .collect::<Vec<_>>()
                        .join(" ");
                    Some(
                        MarkdownNode::new("hint", ())
                            .text(text)
                            .markdown(source.to_string()),
                    )
                })
                .block_renderer("hint", |node, w, cx| {
                    let i = node.source_range().map_or(0, |r| r.start);
                    let shown = w.use_keyed_state(("shown", i), cx, |_, _| false);
                    let open = *shown.read(cx);
                    col()
                        .p_2()
                        .gap_2()
                        .bg(rgb(0x20312e))
                        .rounded_lg()
                        .child(
                            button(("hint", i))
                                .justify_start()
                                .text_color(rgb(palette().accent))
                                .child(icon(I::Lightbulb, 15.))
                                .child(if open { "Hide hint" } else { "Reveal hint" })
                                .on_click(move |_, _, cx| {
                                    shown.update(cx, |s, cx| {
                                        *s = !*s;
                                        cx.notify()
                                    })
                                }),
                        )
                        .when(open, |d| d.child(node.as_text().to_string()))
                });
            Document {
                state,
                source: SharedString::default(),
                raw: false,
                extensions,
            }
        });
        if doc.read(cx).source != source {
            doc.update(cx, |d, cx| {
                d.state
                    .update(cx, |state, cx| state.set_text(&normalize(&source), cx));
                d.source = source.clone()
            });
        }
        let d = doc.read(cx);
        let raw = d.raw;
        let state = d.state.clone();
        let motion = if self.motion && id < 0 {
            TextViewMotion::default()
                .with_stream_fade(Duration::from_millis(175))
                .with_stream_fade_stagger(Duration::from_millis(26))
        } else {
            Default::default()
        };
        let mut table = StyleRefinement::default();
        table.overflow.x = Some(Overflow::Scroll);
        let style = TextViewStyle::default()
            .with_table(table)
            .with_dark(true)
            .with_foreground(rgb(palette().text).into())
            .with_muted_foreground(rgb(palette().soft).into())
            .with_link(rgb(palette().accent).into())
            .with_link_hover(rgb(palette().accent).into())
            .with_paragraph_gap(rems(if self.compact { 0.35 } else { 0.65 }))
            .with_border(rgb(palette().line).into())
            .with_code_background(rgb(0x101214).into())
            .with_code_block(StyleRefinement::default().pt(px(43.)).rounded_lg())
            .with_table_head(StyleRefinement::default().bg(rgb(palette().tile)))
            .with_inline_code(HighlightStyle {
                background_color: Some(rgb(0x293631).into()),
                color: Some(rgb(palette().accent).into()),
                ..Default::default()
            });
        let view = TextView::new(&state)
            .style(style)
            .motion(motion)
            .selection_format(SelectionFormat::SourceAcrossStyles)
            .markdown_extensions(d.extensions.clone())
            .image_source(|_| {
                ImageSource::Image(std::sync::Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    br##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="14"><rect width="18" height="14" rx="2" fill="#44484b"/></svg>"##.to_vec(),
                )))
            })
            .link(|l, _| safe_url(&l.url).map(|url| l.clone().url(url.to_string())))
            .link_tooltip(|url, w, cx| Tooltip::new(url.clone()).build(w, cx))
            .on_link_click(|url, e, _, cx| {
                if e.standard_click()
                    && let Some(url) = safe_url(url)
                {
                    cx.open_url(url.as_str())
                }
            })
            .code_block_actions(|code, _, _| {
                row()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(palette().soft))
                            .child(code.lang().unwrap_or("text".into())),
                    )
                    .child(copy_button("copy", code.code(), "Copy code"))
            })
            .table_actions(|table, _, _| {
                let tsv = std::iter::once(&table.headers)
                    .chain(table.rows.iter())
                    .map(|r| {
                        r.iter()
                            .map(|s| sheet_cell(s))
                            .collect::<Vec<_>>()
                            .join("\t")
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                row()
                    .gap_2()
                    .child(copy_button("sheet", tsv.into(), "Copy for spreadsheet"))
                    .child(copy_button(
                        "table",
                        table.markdown.clone().into(),
                        "Markdown",
                    ))
            })
            .w_full()
            .text_size(px(15.))
            .line_height(px(24.));
        div()
            .id(("reply", id as usize))
            .w_full()
            .min_w_0()
            .when(raw, |d| d.font_family("monospace").child(source.clone()))
            .when(!raw, |d| d.child(view))
            .context_menu(move |menu, _, cx| {
                let selected = state.read(cx).selected_text();
                let owner = owner.clone();
                let doc = doc.clone();
                let copy = source.clone();
                let exporter = owner.clone();
                let menu = menu
                    .when(!selected.is_empty(), |m| {
                        m.item(
                            PopupMenuItem::new("Explain selection").on_click(move |_, w, cx| {
                                let _ = owner.update(cx, |s, cx| s.explain(&selected, w, cx));
                            }),
                        )
                    })
                    .item(
                        PopupMenuItem::new(if raw { "Show formatted" } else { "View source" })
                            .on_click(move |_, _, cx| {
                                doc.update(cx, |d, cx| {
                                    d.raw = !raw;
                                    cx.notify()
                                })
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Copy Markdown").on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.to_string()))
                        }),
                    );
                crate::export::menu(menu.separator(), source.clone(), exporter)
            })
            .into_any_element()
    }
}
#[cfg(test)]
mod tests {
    use super::{normalize, safe_url, sheet_cell};
    #[test]
    fn untrusted() {
        for url in [
            "file:///tmp/foo",
            "javascript:alert(1)",
            "data:abc",
            "https://a@b.com",
        ] {
            assert!(safe_url(url).is_none())
        }
        assert_eq!(sheet_cell(" =sum(1)"), "' =sum(1)");
    }
    #[test]
    fn delimiters() {
        assert_eq!(
            normalize(r"Cost $5 and $10. Area \(x^2\)"),
            r"Cost \$5 and \$10. Area $x^2$"
        );
        let code = "\x60\x60\x60rust\nlet s = \"$$\";\n\x60\x60\x60";
        assert_eq!(normalize(code), code);
        assert_eq!(normalize("$2 + 2 = 4$"), "$2 + 2 = 4$");
        assert_eq!(normalize(r"\[x^2\]"), "$$\nx^2\n$$\n");
    }
}
