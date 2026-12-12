#![forbid(unsafe_code)]
mod plugins;
mod store;
use gpui_kit::{
    assets::IconName as I,
    component::{
        Icon, Theme, ThemeMode,
        input::{Input, InputState},
    },
    prelude::FluentBuilder as _,
    *,
};
use store::{Bot, Store};
const BG: u32 = 0x161719;
const SIDE: u32 = 0x101113;
const TILE: u32 = 0x222427;
const LINE: u32 = 0x303235;
const TEXT: u32 = 0xeff0f2;
const SOFT: u32 = 0x9b9ea6;
const MINT: u32 = 0x92e4c3;
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn fill() -> Div {
    div().flex_1()
}
fn icon(i: I, n: f32) -> Icon {
    Icon::new(i).size(px(n))
}
fn mark(n: f32) -> Icon {
    Icon::default().data(include_bytes!("mark.svg")).size(px(n))
}
fn button(id: impl Into<ElementId>) -> Stateful<Div> {
    row()
        .id(id)
        .cursor_pointer()
        .justify_center()
        .gap_2()
        .px_3()
        .h(px(36.))
        .rounded_lg()
        .hover(|s| s.bg(rgb(LINE)))
}
fn section(label: &'static str) -> Div {
    div()
        .text_color(rgb(SOFT))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

impl Bot {
    fn avatar(&self, n: f32) -> Div {
        let (color, glyph) = match self.avatar {
            0 => (MINT, mark(n * 0.68)),
            1 => (0xbcb3ff, icon(I::Telescope, n * 0.59)),
            _ => (0xffc69d, icon(I::Feather, n * 0.58)),
        };
        row()
            .justify_center()
            .flex_shrink_0()
            .size(px(n))
            .rounded_full()
            .bg(rgb(color))
            .text_color(rgb(0x18191a))
            .child(glyph)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Chat,
    Research,
    Study,
}
impl Mode {
    fn title(self) -> &'static str {
        match self {
            Self::Chat => "Modes",
            Self::Research => "Deep research",
            Self::Study => "Study",
        }
    }
    fn image(self) -> I {
        match self {
            Self::Chat => I::SlidersHorizontal,
            Self::Research => I::Telescope,
            Self::Study => I::GraduationCap,
        }
    }
}
struct Oncilla {
    db: Store,
    suggestions: Vec<plugins::Suggestion>,
    menu: bool,
    alert: Option<String>,
    bots: Vec<Bot>,
    active: usize,
    sidebar: bool,
    activity: bool,
    mode: Mode,
    draft: Entity<InputState>,
}
impl Oncilla {
    fn new(db: Store, bots: Vec<Bot>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.new(|cx| InputState::new(window, cx).placeholder("Ask anything…"));
        let mut app = Self {
            db,
            suggestions: vec![],
            menu: false,
            alert: None,
            bots,
            active: 0,
            sidebar: true,
            activity: false,
            mode: Mode::Chat,
            draft,
        };
        app.reload(cx);
        app
    }
    fn reload(&mut self, cx: &mut Context<Self>) {
        let job = cx.background_spawn(async { load_starter() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                match result {
                    Ok(items) => s.suggestions = items,
                    Err(e) => s.alert = Some(format!("Extension disabled · {e}")),
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn toggle_sidebar(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.sidebar = !self.sidebar;
        cx.notify()
    }
    fn nav(&self, cx: &mut Context<Self>) -> Div {
        col()
            .w(px(236.))
            .flex_shrink_0()
            .h_full()
            .px_3()
            .pb_4()
            .bg(rgb(SIDE))
            .border_r_1()
            .border_color(rgb(0x252629))
            .child(
                row()
                    .px_2()
                    .h(px(74.))
                    .gap_2()
                    .child(mark(27.).text_color(rgb(MINT)))
                    .child(
                        div()
                            .text_size(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Oncilla"),
                    )
                    .child(fill())
                    .child(
                        button("collapse")
                            .px_2()
                            .text_color(rgb(SOFT))
                            .child(icon(I::PanelLeft, 17.))
                            .on_click(cx.listener(Self::toggle_sidebar)),
                    ),
            )
            .child(
                row()
                    .mt_1()
                    .pl_3()
                    .pr_1()
                    .justify_between()
                    .child(section("Bots"))
                    .child(
                        button("add")
                            .px_2()
                            .text_color(rgb(SOFT))
                            .child(icon(I::Plus, 16.)),
                    ),
            )
            .child(col().id("bots").overflow_y_scroll().gap_1().children(
                self.bots.iter().enumerate().map(|(ix, bot)| {
                    button(("bot", ix))
                        .h(px(44.))
                        .justify_start()
                        .gap_3()
                        .when(self.active == ix, |s| s.bg(rgb(0x25282a)))
                        .child(bot.avatar(26.))
                        .child(div().truncate().child(bot.name.clone()))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.active = ix;
                            cx.notify()
                        }))
                }),
            ))
            .child(fill())
            .child(div().mx_2().h(px(1.)).bg(rgb(LINE)).mb_2())
            .child(
                button("plugins")
                    .justify_start()
                    .gap_3()
                    .h(px(44.))
                    .child(
                        row()
                            .size(px(26.))
                            .justify_center()
                            .child(icon(I::Blocks, 18.)),
                    )
                    .child("Extensions"),
            )
            .child(
                button("settings")
                    .justify_start()
                    .gap_3()
                    .h(px(44.))
                    .child(
                        row()
                            .size(px(26.))
                            .justify_center()
                            .child(icon(I::Settings2, 18.)),
                    )
                    .child("Settings"),
            )
    }
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let bot = &self.bots[self.active];
        row()
            .h(px(70.))
            .flex_shrink_0()
            .px_5()
            .child(row().flex_1().when(!self.sidebar, |d| {
                d.child(
                    button("expand")
                        .child(icon(I::PanelLeft, 18.))
                        .on_click(cx.listener(Self::toggle_sidebar)),
                )
            }))
            .child(
                button("activity")
                    .h(px(40.))
                    .gap_2()
                    .child(icon(I::Bot, 21.).text_color(rgb(MINT)))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(bot.name.clone()),
                    )
                    .child(
                        icon(
                            if self.activity {
                                I::ChevronUp
                            } else {
                                I::ChevronDown
                            },
                            14.,
                        )
                        .text_color(rgb(SOFT)),
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.activity = !s.activity;
                        cx.notify()
                    })),
            )
            .child(
                row()
                    .flex_1()
                    .justify_end()
                    .child(
                        button("new")
                            .text_color(rgb(SOFT))
                            .child(icon(I::SquarePen, 18.)),
                    )
                    .child(
                        button("layout")
                            .text_color(rgb(SOFT))
                            .child(icon(I::SlidersHorizontal, 18.)),
                    ),
            )
    }
    fn composer(&self, cx: &mut Context<Self>) -> Div {
        col()
            .w_full()
            .bg(rgb(TILE))
            .rounded(px(22.))
            .border_1()
            .border_color(rgb(0x393b40))
            .p_3()
            .gap_4()
            .child(
                div()
                    .px_1()
                    .child(Input::new(&self.draft).appearance(false).bordered(false)),
            )
            .child(
                row()
                    .gap_1()
                    .child(
                        button("skills")
                            .w(px(35.))
                            .px_0()
                            .text_color(rgb(0xc7c9ce))
                            .child(icon(I::BookOpen, 18.)),
                    )
                    .child(
                        button("modes")
                            .rounded_full()
                            .h(px(34.))
                            .px_2()
                            .text_color(rgb(0xc7c9ce))
                            .when(self.mode != Mode::Chat || self.menu, |d| {
                                d.text_color(rgb(MINT)).bg(rgb(0x293d37))
                            })
                            .child(icon(self.mode.image(), 16.))
                            .child(self.mode.title())
                            .child(icon(I::ChevronDown, 14.))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.menu = !s.menu;
                                cx.notify()
                            })),
                    )
                    .child(fill())
                    .child(
                        button("send")
                            .rounded_full()
                            .size(px(36.))
                            .px_0()
                            .bg(rgb(MINT))
                            .active(|s| s.bg(rgb(0xbdeedc)))
                            .text_color(rgb(BG))
                            .child(icon(I::ArrowUp, 20.)),
                    ),
            )
    }
    fn options(&self, cx: &mut Context<Self>) -> Div {
        let strip = row().justify_center().flex_wrap().gap_2();
        if self.menu {
            return strip.children(
                [Mode::Chat, Mode::Research, Mode::Study]
                    .into_iter()
                    .enumerate()
                    .map(|(i, mode)| {
                        button(("mode", i))
                            .rounded_full()
                            .bg(rgb(TILE))
                            .when(self.mode == mode, |d| d.text_color(rgb(MINT)))
                            .child(icon(mode.image(), 16.))
                            .child(if mode == Mode::Chat {
                                "Standard"
                            } else {
                                mode.title()
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.mode = mode;
                                s.menu = false;
                                cx.notify()
                            }))
                    }),
            );
        }
        strip.children(
            self.suggestions
                .iter()
                .take(3)
                .enumerate()
                .map(|(i, item)| {
                    let glyph = [I::Scale, I::CalendarDays, I::PenLine][i];
                    button(("suggestion", i))
                        .border_1()
                        .border_color(rgb(LINE))
                        .rounded_full()
                        .text_size(px(13.))
                        .text_color(rgb(0xbfc2c8))
                        .child(icon(glyph, 15.))
                        .child(div().max_w(px(165.)).truncate().child(item.label.clone()))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if let Some(item) = s.suggestions.get(i) {
                                s.draft.update(cx, |d, cx| {
                                    d.set_value(item.prompt.clone(), w, cx);
                                    d.focus(w, cx)
                                })
                            }
                        }))
                }),
        )
    }
    fn chat(&self, cx: &mut Context<Self>) -> Div {
        col()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .px_6()
            .child(fill())
            .child(
                col()
                    .w_full()
                    .max_w(px(698.))
                    .items_center()
                    .gap_7()
                    .child(
                        div()
                            .text_size(px(32.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(match self.mode {
                                Mode::Study => "What would you like to learn?",
                                Mode::Research => "What should we research?",
                                _ => "What’s on your mind?",
                            }),
                    )
                    .child(self.composer(cx))
                    .child(self.options(cx)),
            )
            .child(fill())
            .child(div().h(px(94.)))
    }
}
impl Render for Oncilla {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        row()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .when(self.sidebar, |d| d.child(self.nav(cx)))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(cx))
                    .child(row().flex_1().min_h_0().child(self.chat(cx))),
            )
    }
}
fn load_starter() -> anyhow::Result<Vec<plugins::Suggestion>> {
    use std::io::Read;
    let mut source = String::new();
    if let Some(path) = std::env::var_os("ONCILLA_PLUGIN") {
        std::fs::File::open(path)?
            .take(262145)
            .read_to_string(&mut source)?;
    } else {
        source.push_str(include_str!("../plugins/starter.js"));
    }
    plugins::load(&source)
}
fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--plugin-worker") => return plugins::worker(),
        Some("--check-plugin") => {
            println!("Loaded {} suggestions", load_starter()?.len());
            return Ok(());
        }
        _ => {}
    }
    let db = Store::open()?;
    let bots = db.bots()?;
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(700.), px(540.))),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    window.set_window_title("Oncilla");
                    cx.new(|cx| Oncilla::new(db, bots, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
    Ok(())
}
