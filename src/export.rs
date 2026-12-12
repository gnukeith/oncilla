//! Source-preserving Markdown, escaped LaTeX and native paginated PDF.
use super::*;
use anyhow::{Result, ensure};
use component::menu::{PopupMenu, PopupMenuItem};
use markdown::{ParseOptions, mdast::Node};
use pangocairo::{functions as pc, pango};
use std::{io::Write, path::Path};

pub(super) fn menu(
    mut menu: PopupMenu,
    source: SharedString,
    owner: WeakEntity<Oncilla>,
) -> PopupMenu {
    for (label, ext) in [
        ("Save Markdown", "md"),
        ("Save LaTeX", "tex"),
        ("Save PDF", "pdf"),
    ] {
        let (source, owner) = (source.clone(), owner.clone());
        menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
            let dir = std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default();
            let path = cx.prompt_for_new_path(&dir, Some(&format!("Oncilla.{ext}")));
            let (source, owner) = (source.clone(), owner.clone());
            cx.spawn(async move |cx| {
                let result = match path.await {
                    Ok(Ok(Some(path))) => {
                        cx.background_executor()
                            .spawn(async move { save(&source, ext, &path) })
                            .await
                    }
                    Ok(Ok(None)) => return,
                    _ => Err(anyhow::anyhow!("Could not open the save dialog.")),
                };
                if let Err(e) = result {
                    let _ = owner.update(cx, |s, cx| {
                        s.alert = Some(format!("Export failed · {e}"));
                        cx.notify()
                    });
                }
            })
            .detach()
        }));
    }
    menu
}
fn document(text: &str) -> Result<Node> {
    let mut opts = ParseOptions::gfm();
    opts.constructs.math_flow = true;
    opts.constructs.math_text = true;
    opts.constructs.html_flow = false;
    opts.constructs.html_text = false;
    markdown::to_mdast(&rich::normalize(text), &opts)
        .map_err(|_| anyhow::anyhow!("Cannot parse document"))
}
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str(r"\textbackslash{}"),
            '~' => out.push_str(r"\textasciitilde{}"),
            '^' => out.push_str(r"\textasciicircum{}"),
            '#' | '%' | '$' | '&' | '_' | '{' | '}' => {
                out.push('\\');
                out.push(c)
            }
            _ => out.push(c),
        }
    }
    out
}
fn safe_math(s: &str) -> bool {
    let mut level = 0;
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' => level += 1,
            '}' => {
                if level == 0 {
                    return false;
                }
                level -= 1
            }
            '\\' => {
                let mut word = String::new();
                while chars.peek().is_some_and(char::is_ascii_alphabetic) {
                    word.push(chars.next().unwrap())
                }
                if !matches!(
                    word.as_str(),
                    "frac"
                        | "sqrt"
                        | "pm"
                        | "sum"
                        | "prod"
                        | "int"
                        | "infty"
                        | "alpha"
                        | "beta"
                        | "gamma"
                        | "delta"
                        | "pi"
                        | "theta"
                        | "lambda"
                        | "sigma"
                        | "mu"
                        | "cdot"
                        | "times"
                        | "leq"
                        | "geq"
                        | "neq"
                        | "sin"
                        | "cos"
                        | "log"
                        | "lim"
                        | "to"
                        | "left"
                        | "right"
                        | "text"
                        | "mathbf"
                ) {
                    return false;
                }
            }
            _ if ch.is_ascii_alphanumeric() || "+-*/^_=.,() []|<>!".contains(ch) => (),
            _ => return false,
        }
    }
    level == 0 && !s.contains("^^")
}
fn tex(n: &Node) -> String {
    let content = || {
        n.children()
            .map(|children| children.iter().map(tex).collect::<String>())
            .unwrap_or_else(|| escape(&n.to_string()))
    };
    match n {
        Node::Heading(_) => format!("\\section*{{{}}}\n", content()),
        Node::Strong(_) => format!("\\textbf{{{}}}", content()),
        Node::Emphasis(_) => format!("\\emph{{{}}}", content()),
        Node::Math(m) if safe_math(&m.value) => format!("\\[{}\\]\n", m.value),
        Node::InlineMath(m) if safe_math(&m.value) => format!("\\({}\\)", m.value),
        Node::Code(c) => format!(
            "{{\\ttfamily {} }}\n\n",
            escape(&c.value).replace('\n', "\\par\n")
        ),
        Node::TableCell(_) => format!("{}  ", content()),
        Node::TableRow(_) | Node::Paragraph(_) | Node::Math(_) => format!("{}\n\n", content()),
        Node::ListItem(_) => format!("\\textbullet{{}} {}", content()),
        Node::Link(link) => format!("{} ({})", content(), escape(&link.url)),
        _ => content(),
    }
}
fn pdf(doc: &Node, file: std::fs::File) -> Result<()> {
    let surface = cairo::PdfSurface::for_stream(595., 842., file)?;
    let ctx = cairo::Context::new(&surface)?;
    let mut y = 55.;
    let mut pages = 1;
    let font = latex_rust::MathFont::stix_two_math().ok();
    for node in doc.children().into_iter().flatten() {
        let mut room = |h: f64| -> Result<f64> {
            if y + h > 800. {
                pages += 1;
                ensure!(pages <= 160, "Too many pages");
                ctx.show_page()?;
                y = 55.;
            }
            let top = y;
            y += h;
            Ok(top)
        };
        if let Node::Math(m) = node
            && m.value.len() <= 2048
            && let Some(font) = &font
            && let Ok(bytes) = latex_rust::latex_to_png(
                &m.value,
                font,
                &latex_rust::PngOptions {
                    display: true,
                    ..Default::default()
                },
            )
            && let Ok(image) = cairo::ImageSurface::create_from_png(&mut bytes.as_slice())
        {
            let scale = 0.6_f64
                .min(490. / image.width() as f64)
                .min(620. / image.height() as f64);
            let top = room(image.height() as f64 * scale + 14.)?;
            ctx.save()?;
            ctx.translate((595. - image.width() as f64 * scale) * 0.5, top);
            ctx.scale(scale, scale);
            ctx.set_source_surface(&image, 0., 0.)?;
            ctx.paint()?;
            ctx.restore()?;
            continue;
        }
        let (style, h) = match node {
            Node::Heading(_) => ("Sans Bold 13", 26.),
            Node::Code(_) => ("Monospace 9", 16.),
            _ => ("Sans 10", 19.),
        };
        let layout = pc::create_layout(&ctx);
        layout.set_width(495 * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_font_description(Some(&pango::FontDescription::from_string(style)));
        let text = match node {
            Node::Table(t) => t
                .children
                .iter()
                .map(|row| {
                    row.children()
                        .into_iter()
                        .flatten()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("    |    ")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Node::List(l) => l
                .children
                .iter()
                .map(|row| format!("• {}",row.to_string()))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => node.to_string(),
        };
        layout.set_text(&text.replace('\0', ""));
        for line in layout.lines_readonly() {
            ctx.move_to(50., room(h)? + 12.);
            pc::show_layout_line(&ctx, &line)
        }
        y += 8.;
    }
    ctx.show_page()?;
    surface
        .finish_output_stream()
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(())
}
fn save(source: &str, ext: &str, path: &Path) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    match ext {
        "md" => file.write_all(source.as_bytes())?,
        "tex" => write!(
            file,
            "\\documentclass{{article}}\n\\usepackage{{amsmath}}\n\\begin{{document}}\n{}\\end{{document}}\n",
            tex(&document(source)?)
        )?,
        "pdf" => pdf(&document(source)?, file.reopen()?)?,
        _ => anyhow::bail!("Unknown format"),
    }
    file.persist_noclobber(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::{safe_math, save};
    #[test]
    fn file_exports() {
        let dir = tempfile::tempdir().unwrap();
        let text = "## Example\n\n$k$\n\n$$\n\\frac{x}{2}\n$$";
        for ext in ["md", "tex", "pdf"] {
            let path = dir.path().join(ext);
            save(text, ext, &path).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.starts_with(match ext {
                "md" => text.as_bytes(),
                "tex" => b"\\documentclass",
                _ => b"%PDF-",
            }));
            assert!(save(text, ext, &path).is_err())
        }
        assert!(!safe_math(r"\input{x}"));
        assert!(!safe_math("x^^41"));
        assert!(safe_math(r"\frac{x}{2}"));
    }
}
