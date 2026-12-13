#![forbid(unsafe_code)]
mod authority;
mod computer;
mod display;
mod engine;
mod export;
mod frame;
mod math;
mod mcp;
mod panels;
mod photo;
mod plugins;
mod providers;
use providers::Provider;
mod rich;
mod routing;
mod session;
mod skills;
mod stream;
mod thinking;
mod widgets;
use panels::Panel;
const SKILLS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/skills.rs"));
mod store;
use gpui_kit::{
    assets::IconName as I,
    component::{
        Icon, Theme, ThemeMode,
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
    },
    prelude::FluentBuilder as _,
    *,
};
use store::{Bot, Store};
mod theme;
use theme::palette;
// GPUI Kit installs its resize frame and shadow through the root plugin.
fn content_size(w: &Window) -> Size<Pixels> {
    let bounds = w.viewport_size();
    let inset = component::window_paddings(w);
    size(
        bounds.width - inset.left - inset.right,
        bounds.height - inset.top - inset.bottom,
    )
}
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col()
}
fn fill() -> Div {
    div().flex_1()
}
// Keep compositor gestures out of every control's hit box.
fn window_drag(region: Div) -> Div {
    region.on_mouse_down(MouseButton::Left, |event, w, _| {
        if event.click_count == 2 {
            w.zoom_window()
        } else {
            w.start_window_move()
        }
    })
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
        .hover(|s| s.bg(rgb(palette().line)))
}
fn primary_button(id: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .h(px(36.))
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .bg(rgb(palette().accent))
        .text_color(rgb(palette().side))
        .hover(|d| d.bg(rgb(palette().text)))
}
fn section(label: &'static str) -> Div {
    div()
        .text_color(rgb(palette().soft))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

impl Bot {
    fn avatar(&self, n: f32) -> Div {
        if let Some(image) = &self.photo {
            return row()
                .size(px(n))
                .flex_shrink_0()
                .child(img(image.clone()).size(px(n)).rounded_full());
        }
        Self::preset(self.avatar, n)
    }
    fn preset(avatar: u32, n: f32) -> Div {
        let (color, glyph) = match avatar {
            0 => (palette().accent, mark(n * 0.68)),
            1 => (0xbcb3ff, icon(I::Telescope, n * 0.59)),
            3 => (0x96ccff, icon(I::Globe, n * 0.58)),
            4 => (0xf9aacb, icon(I::GraduationCap, n * 0.58)),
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
            Self::Chat => I::Sparkles,
            Self::Research => I::Telescope,
            Self::Study => I::GraduationCap,
        }
    }
}
struct Oncilla {
    tools: computer::Tools,
    screen: Option<display::Screen>,
    db: Store,
    suggestions: Vec<plugins::Suggestion>,
    loading: bool,
    menu: bool,
    picker: Option<skills::Picker>,
    alert: Option<String>,
    bots: Vec<Bot>,
    active: usize,
    sidebar: bool,
    panel: Option<Panel>,
    edit: Bot,
    prompt: Entity<TextareaState>,
    fields: Vec<Entity<InputState>>,
    confirm: Option<i64>,
    compact: bool,
    wide: bool,
    times: bool,
    dev: bool,
    formula: Option<math::Formula>,
    motion: bool,
    position: Option<widgets::LocationGrant>,
    locating: bool,
    location_epoch: u64,
    attachment: Option<photo::Attachment>,
    attachment_id: u64,
    decoding: bool,
    metrics: std::collections::BTreeMap<i64, String>,
    streaming: std::collections::HashMap<i64, String>,
    messages: Vec<store::Entry>,
    pages: Vec<i64>,
    older: bool,
    items: Vec<store::Entry>,
    note_offset: i64,
    tasks: Vec<store::Entry>,
    chat_id: Option<i64>,
    skill: Option<usize>,
    peer: Option<usize>,
    pending: std::collections::HashSet<i64>,
    scroll: ScrollHandle,
    mode: Mode,
    draft: Entity<TextareaState>,
    drafts: std::collections::VecDeque<session::Draft>,
    bot_scroll: ScrollHandle,
    editor: Option<panels::Editor>,
}
impl Oncilla {
    fn new(db: Store, bots: Vec<Bot>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        theme::apply(db.pref("Theme").ok().flatten().unwrap_or_default(), cx);
        let draft = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 5)
                .submit_on_enter(true)
                .placeholder("Message…")
        });
        let pref = |key, default| {
            db.pref(key)
                .ok()
                .flatten()
                .map(|x| x != 0)
                .unwrap_or(default)
        };
        let mut app = Self {
            sidebar: pref("Show sidebar", true),
            compact: pref("Compact spacing", false),
            wide: pref("Wide conversation", false),
            formula: None,
            attachment: None,
            attachment_id: 0,
            decoding: false,
            position: None,
            locating: false,
            location_epoch: 0,
            motion: pref("Animate replies", true),
            dev: pref("Dev mode", false),
            metrics: Default::default(),
            streaming: Default::default(),
            times: pref("Show timestamps", true),
            panel: None,
            edit: bots[0].clone(),
            prompt: cx.new(|cx| TextareaState::new(window, cx)),
            fields: vec![],
            confirm: None,
            messages: vec![],
            pages: vec![],
            older: false,
            items: vec![],
            note_offset: 0,
            tasks: vec![],
            chat_id: None,
            skill: None,
            peer: None,
            pending: Default::default(),
            scroll: ScrollHandle::new(),
            db,
            tools: Default::default(),
            screen: None,
            suggestions: vec![],
            loading: false,
            menu: false,
            picker: None,
            alert: None,
            bots,
            active: 0,

            mode: Mode::Chat,
            draft,
            drafts: Default::default(),
            bot_scroll: ScrollHandle::new(),
            editor: None,
        };
        app.start(window, cx);
        app.reload(cx);
        app
    }
    fn reload(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.suggestions.clear();
        let job = cx.background_spawn(async { load_starter() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.loading = false;
                match result {
                    Ok(items) => s.suggestions = items,
                    Err(_) => {
                        s.alert = Some(
                            "Extension disabled. Check the plugin and sandbox configuration."
                                .into(),
                        )
                    }
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn toggle_sidebar(&mut self, _: &ClickEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.panel.is_some() && content_size(w).width < px(980.) {
            self.tools.discard_review();
            self.panel = None;
            self.sidebar = true;
        } else {
            self.sidebar = !self.sidebar;
        }
        self.bot_scroll.scroll_to_item(self.active);
        if let Err(e) = self.db.set_pref("Show sidebar", u32::from(self.sidebar)) {
            self.alert = Some(e.to_string())
        }
        cx.notify()
    }
    fn nav(&self, cx: &mut Context<Self>) -> Div {
        col()
            .w(px(236.))
            .flex_shrink_0()
            .h_full()
            .px_3()
            .pb_4()
            .bg(rgb(palette().side))
            .child(
                row()
                    .px_2()
                    .h(px(74.))
                    .flex_shrink_0()
                    .child(window_drag(
                        row()
                            .flex_1()
                            .h_full()
                            .gap_2()
                            .child(mark(27.).text_color(rgb(palette().accent)))
                            .child(
                                div()
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Oncilla"),
                            ),
                    ))
                    .child(
                        button("collapse")
                            .px_2()
                            .text_color(rgb(palette().soft))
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
                            .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Create, w, cx)))
                            .px_2()
                            .text_color(rgb(palette().soft))
                            .child(icon(I::Plus, 16.)),
                    ),
            )
            .child(
                col()
                    .id("bots")
                    .track_scroll(&self.bot_scroll)
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_1()
                    .children(self.bots.iter().enumerate().map(|(ix, bot)| {
                        row()
                            .id(("bot", ix))
                            .px_3()
                            .cursor_pointer()
                            .h(px(44.))
                            .flex_shrink_0()
                            .justify_start()
                            .rounded_xl()
                            .hover(|s| s.bg(rgba((palette().text << 8) | 0x13)))
                            .gap_3()
                            .when(self.active == ix, |s| {
                                s.bg(rgba((palette().text << 8) | 0x0e))
                            })
                            .child(bot.avatar(30.))
                            .child(div().truncate().child(bot.name.clone()))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if ix != s.active {
                                    s.home(ix, w, cx);
                                }
                            }))
                    })),
            )
            .child(window_drag(fill().w_full()))
            .child(
                row()
                    .w_full()
                    .flex_shrink_0()
                    .text_color(rgb(palette().soft))
                    .child(
                        button("settings")
                            .flex_1()
                            .min_w_0()
                            .px_0()
                            .child("Settings")
                            .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Appearance, w, cx))),
                    )
                    .child(
                        div()
                            .w(px(2.))
                            .flex_shrink_0()
                            .h(px(14.))
                            .bg(rgba((palette().text << 8) | 0x15)),
                    )
                    .child(
                        button("plugins")
                            .flex_1()
                            .min_w_0()
                            .px_0()
                            .child("Extensions")
                            .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Extensions, w, cx))),
                    ),
            )
    }
    fn window_controls() -> Div {
        row()
            .occlude()
            .child(
                button("minimize")
                    .px_0()
                    .w(px(36.))
                    .child(icon(I::Minus, 15.))
                    .on_click(|_, w, _| w.minimize_window()),
            )
            .child(
                button("maximize")
                    .px_0()
                    .w(px(36.))
                    .child(icon(I::Square, 12.))
                    .on_click(|_, w, _| w.zoom_window()),
            )
            .child(
                row()
                    .id("quit")
                    .h(px(36.))
                    .rounded_lg()
                    .justify_center()
                    .cursor_pointer()
                    .px_0()
                    .w(px(36.))
                    .hover(|s| s.bg(rgb(0xba3948)).text_color(rgb(0xffffff)))
                    .child(icon(I::X, 15.))
                    .on_click(|_, w, _| w.remove_window()),
            )
            .text_color(rgb(palette().soft))
    }
    fn header(&self, width: Pixels, controls: bool, cx: &mut Context<Self>) -> Div {
        let bot = &self.bots[self.active];
        let drag_space = || window_drag(fill().min_w_0().h_full());
        row()
            .h(px(60.))
            .flex_shrink_0()
            .px_3()
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .when(
                        !self.sidebar
                            || (self.panel.is_some_and(|p| !p.settings()) && width < px(980.)),
                        |d| {
                            d.child(
                                button("expand")
                                    .child(icon(I::PanelLeft, 18.))
                                    .on_click(cx.listener(Self::toggle_sidebar)),
                            )
                        },
                    )
                    .child(drag_space()),
            )
            .child(
                button("activity")
                    .debug_selector(|| "bot-activity".into())
                    .occlude()
                    .h(px(39.))
                    .bg(rgb(palette().tile))
                    .rounded_full()
                    .pl_2()
                    .gap_2()
                    .child(bot.avatar(26.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .max_w(px(if width < px(1060.) { 74. } else { 160. }))
                            .truncate()
                            .child(bot.name.clone()),
                    )
                    .child(
                        icon(
                            if self.panel == Some(Panel::Activity) {
                                I::ChevronUp
                            } else {
                                I::ChevronDown
                            },
                            14.,
                        )
                        .text_color(rgb(palette().soft)),
                    )
                    .on_click(cx.listener(|s, _, w, cx| {
                        if s.panel == Some(Panel::Activity) {
                            s.panel = None
                        } else {
                            s.show(Panel::Activity, w, cx)
                        }
                        cx.notify()
                    })),
            )
            .child(
                row()
                    .flex_1()
                    .h_full()
                    .child(drag_space())
                    .when(controls, |d| d.child(Self::window_controls())),
            )
    }
    fn composer(&self, cx: &mut Context<Self>) -> Div {
        let owner = cx.weak_entity();
        col()
            .w_full()
            .bg(rgb(palette().tile))
            .rounded(px(26.))
            .p_2()
            .gap_2()
            .when(self.decoding, |d| d.child(section("Preparing image…")))
            .when_some(self.attachment.as_ref(), |d, image| {
                d.child(self.preview(image, cx))
            })
            .child(
                row()
                    .gap_1()
                    .child(
                        button("attach")
                            .flex_shrink_0()
                            .tooltip(|w, cx| {
                                component::tooltip::Tooltip::new("Attach image").build(w, cx)
                            })
                            .w(px(35.))
                            .px_0()
                            .text_color(rgb(palette().soft))
                            .child(icon(I::Plus, 19.))
                            .on_click(cx.listener(|s, _, _, cx| s.attach(None, cx))),
                    )
                    .when_some(self.skill, |d, ix| d.child(self.skill_chip(ix, cx)))
                    .child(
                        div()
                            .px_1()
                            .flex_1()
                            .min_w(px(72.))
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::dismiss_menu))
                            .map(|d| self.skill_keys(d, cx))
                            .child(
                                Textarea::new(&self.draft)
                                    .appearance(false)
                                    .bordered(false)
                                    .on_paste(move |item, _, cx| {
                                        let Some(img) = item.entries().iter().find(|e| {
                                            matches!(
                                                e,
                                                ClipboardEntry::Image(_)
                                                    | ClipboardEntry::ExternalPaths(_)
                                            )
                                        }) else {
                                            return false;
                                        };
                                        let _ = owner
                                            .update(cx, |s, cx| s.attach(Some(img.clone()), cx));
                                        true
                                    }),
                            ),
                    )
                    .child(
                        button("skills")
                            .flex_shrink_0()
                            .debug_selector(|| "composer-skills".into())
                            .tooltip(|w, cx| {
                                component::tooltip::Tooltip::new("Skills").build(w, cx)
                            })
                            .on_click(cx.listener(|s, _, w, cx| {
                                if s.panel == Some(Panel::Skills) {
                                    s.panel = None;
                                    s.draft.update(cx, |draft, cx| draft.focus(w, cx));
                                    cx.notify();
                                } else {
                                    s.show(Panel::Skills, w, cx);
                                }
                            }))
                            .w(px(35.))
                            .px_0()
                            .text_color(rgb(palette().soft))
                            .when(self.panel == Some(Panel::Skills), |d| {
                                d.text_color(rgb(palette().accent)).bg(rgb(palette().line))
                            })
                            .child(icon(I::BookOpen, 18.)),
                    )
                    .child(
                        button("modes")
                            .flex_shrink_0()
                            .tooltip(|w, cx| component::tooltip::Tooltip::new("Modes").build(w, cx))
                            .rounded_full()
                            .h(px(34.))
                            .px_2()
                            .text_color(rgb(palette().soft))
                            .when(self.mode != Mode::Chat || self.menu, |d| {
                                d.text_color(rgb(palette().accent)).bg(rgb(palette().line))
                            })
                            .child(icon(self.mode.image(), 16.))
                            .when(self.mode != Mode::Chat && self.panel.is_none(), |d| {
                                d.child(self.mode.title())
                            })
                            .child(icon(I::ChevronDown, 13.))
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.picker = None;
                                s.menu = !s.menu;
                                s.draft.update(cx, |draft, cx| draft.focus(w, cx));
                                cx.notify()
                            })),
                    )
                    .child(
                        primary_button("send")
                            .flex_shrink_0()
                            .on_click(cx.listener(|s, _, w, cx| s.submit(w, cx)))
                            .size(px(36.))
                            .child(icon(I::ArrowUp, 20.)),
                    ),
            )
    }
    fn dismiss_menu(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.picker.take().is_some() || self.menu {
            self.menu = false;
            cx.notify();
        }
    }
    fn options(&self, cx: &mut Context<Self>) -> Div {
        let strip = row().justify_center().flex_wrap().gap_2();
        if self.menu {
            return strip
                .children(
                    [Mode::Chat, Mode::Research, Mode::Study]
                        .into_iter()
                        .enumerate()
                        .map(|(i, mode)| {
                            button(("mode", i))
                                .rounded_full()
                                .bg(rgb(palette().tile))
                                .when(self.mode == mode, |d| d.text_color(rgb(palette().accent)))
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
                )
                .when(
                    self.bot().web() == Some(Provider::Brave) && self.position.is_none(),
                    |d| {
                        d.child(
                            button("locate")
                                .rounded_full()
                                .bg(rgb(palette().tile))
                                .child(icon(I::MapPin, 15.))
                                .child("Share area with Brave once")
                                .on_click(cx.listener(|s, _, _, cx| s.locate(cx))),
                        )
                    },
                );
        }
        strip
    }
    fn suggestion_list(&self, cx: &mut Context<Self>) -> Div {
        col().gap_2().children(
            self.suggestions
                .iter()
                .take(12)
                .enumerate()
                .map(|(i, item)| {
                    let glyph = [I::Scale, I::CalendarDays, I::PenLine][i % 3];
                    button(("suggestion", i))
                        .border_1()
                        .border_color(rgb(palette().line))
                        .rounded_full()
                        .text_size(px(13.))
                        .text_color(rgb(0xbfc2c8))
                        .child(icon(glyph, 15.))
                        .child(div().max_w(px(165.)).truncate().child(item.label.clone()))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if let Some(item) = s.suggestions.get(i) {
                                s.panel = None;
                                cx.notify();
                                s.draft.update(cx, |d, cx| {
                                    d.set_value(item.prompt.clone(), w, cx);
                                    d.focus(w, cx)
                                })
                            }
                        }))
                }),
        )
    }
    fn chat(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        // Follow new receipts, streamed text and sidebar reflow only while at the bottom.
        if self.scroll.max_offset().y + self.scroll.offset().y <= px(1.) {
            self.scroll.scroll_to_bottom();
        }
        let width = if self.wide { 1200. } else { 800. };
        let bot = self.bot();
        col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px_5()
            .pb_5()
            .items_center()
            .gap_3()
            .child(
                col()
                    .id("messages")
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::dismiss_menu))
                    .track_scroll(&self.scroll)
                    .w_full()
                    .max_w(px(width))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(if self.compact { 8. } else { 20. }))
                    .py_3()
                    .when(self.older, |d| {
                        d.child(
                            button("older")
                                .flex_shrink_0()
                                .text_color(rgb(palette().soft))
                                .child("Older messages")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(first) = s.messages.first() {
                                        s.pages.push(first.id);
                                        s.refresh(cx);
                                        s.scroll.scroll_to_bottom();
                                    }
                                })),
                        )
                    })
                    .children(self.messages.iter().map(|entry| {
                        if matches!(entry.kind.as_str(), "handoff" | "received") {
                            let target = entry.body.parse::<i64>().ok();
                            let mut status = row().w_full().justify_center();
                            if let Some(peer) = self.bots.iter().find(|b| Some(b.id) == target) {
                                let received = entry.kind == "received";
                                let description = if received {
                                    format!("Message received from {}", peer.name)
                                } else {
                                    format!("{} DM’d {}", bot.name, peer.name)
                                };
                                status = status.child(
                                    button(("handoff", entry.id as usize))
                                        .rounded_full()
                                        .max_w_full()
                                        .bg(rgb(palette().tile))
                                        .text_size(px(13.))
                                        .text_color(rgb(0xc9cbd0))
                                        .child(peer.avatar(21.))
                                        .when(!received, |d| {
                                            d.child(
                                                div().min_w_0().truncate().child(bot.name.clone()),
                                            )
                                        })
                                        .child(div().flex_shrink_0().child(if received {
                                            "Message received from"
                                        } else {
                                            "DM’d"
                                        }))
                                        .child(div().min_w_0().truncate().child(peer.name.clone()))
                                        .tooltip(move |w, cx| {
                                            component::tooltip::Tooltip::new(description.clone())
                                                .build(w, cx)
                                        })
                                        .child(
                                            icon(I::ChevronRight, 13.)
                                                .text_color(rgb(palette().soft)),
                                        )
                                        .on_click(cx.listener(|s, _, w, cx| {
                                            s.show(Panel::Activity, w, cx)
                                        })),
                                );
                            }
                            return status;
                        }
                        let user = entry.kind == "user";
                        row()
                            .w_full()
                            .items_start()
                            .gap_3()
                            .when(user, |d| d.justify_end())
                            .when(!user, |d| d.child(bot.avatar(30.)))
                            .child(
                                col()
                                    .when(user, |d| d.max_w(relative(0.84)))
                                    .when(!user, |d| d.flex_1().min_w_0())
                                    .gap_1()
                                    .when(user, |d| d.items_end())
                                    .child(
                                        row()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(if user {
                                                        "You".to_string()
                                                    } else {
                                                        bot.name.clone()
                                                    }),
                                            )
                                            .when(self.times, |d| {
                                                d.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .text_size(px(11.))
                                                        .text_color(rgb(palette().soft))
                                                        .child(entry.stamp.clone()),
                                                )
                                            }),
                                    )
                                    .when(entry.cards.iter().any(|c| !c.is_source()), |d| {
                                        d.child(widgets::gallery(entry.id, &entry.cards))
                                    })
                                    .when_some(entry.preview.as_ref(), |d, im| {
                                        d.child(
                                            img(im.clone())
                                                .w(px(208.))
                                                .h(px(132.))
                                                .object_fit(ObjectFit::Contain)
                                                .rounded_lg(),
                                        )
                                    })
                                    .child(
                                        div()
                                            .when(user, |d| {
                                                d.rounded_xl().bg(rgb(palette().line)).px_4().py_2()
                                            })
                                            .when(entry.kind == "error", |d| {
                                                d.text_color(rgb(0xffadab))
                                            })
                                            .text_size(px(15.))
                                            .child(if entry.kind == "assistant" {
                                                self.rich(entry.id, entry.body.clone(), w, cx)
                                            } else if user {
                                                rich::user_message(entry.id, entry.body.clone())
                                            } else {
                                                entry.body.clone().into_any_element()
                                            }),
                                    )
                                    .when(entry.cards.iter().any(widgets::Card::is_source), |d| {
                                        d.child(widgets::sources(entry.id, &entry.cards))
                                    })
                                    .when_some(
                                        self.metrics.get(&entry.id).filter(|_| self.dev),
                                        |d, label| {
                                            d.child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(rgb(palette().soft))
                                                    .child(label.clone()),
                                            )
                                        },
                                    ),
                            )
                    }))
                    .when(!self.pages.is_empty(), |d| {
                        d.child(
                            button("newer")
                                .flex_shrink_0()
                                .text_color(rgb(palette().accent))
                                .child("Newer messages")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.pages.pop();
                                    s.refresh(cx);
                                    s.scroll.set_offset(Point::default());
                                    s.scroll.scroll_to_top_of_item(0);
                                })),
                        )
                    })
                    .when_some(
                        self.chat_id
                            .filter(|_| self.pages.is_empty())
                            .and_then(|id| self.streaming.get(&id).map(|text| (id, text))),
                        |d, (id, text)| {
                            let body = if text.trim_start().is_empty() {
                                thinking::spell(id, self.motion)
                            } else {
                                self.rich(-id, text.clone().into(), w, cx)
                            };
                            d.child(
                                row().items_start().gap_3().child(bot.avatar(30.)).child(
                                    col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap_1()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::MEDIUM)
                                                .truncate()
                                                .child(bot.name.clone()),
                                        )
                                        .child(body),
                                ),
                            )
                        },
                    ),
            )
            .when_some(self.alert.clone(), |d, text| {
                d.child(div().text_color(rgb(0xffadab)).child(text))
            })
            .when(self.menu, |d| d.child(self.options(cx)))
            .when(self.locating || self.position.is_some(), |d| {
                d.child(
                    button("forget-location")
                        .text_color(rgb(palette().accent))
                        .child(icon(I::MapPin, 15.))
                        .child(if self.locating {
                            "Waiting for location permission…"
                        } else {
                            "Approximate area · next Brave search only"
                        })
                        .child(icon(I::X, 14.))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.reset_position();
                            cx.notify()
                        })),
                )
            })
            .when_some(self.peer, |d, i| {
                d.child(
                    button("cancel-peer")
                        .max_w_full()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .child(format!("Ask {}", self.bots[i].name)),
                        )
                        .child(icon(I::X, 14.))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.peer = None;
                            cx.notify()
                        })),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w(px(width))
                    .child(self.composer(cx))
                    .when_some(self.picker.as_ref(), |d, picker| {
                        d.child(self.skill_picker(picker, cx))
                    }),
            )
    }
}
impl Render for Oncilla {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(f) = &self.formula {
            return self.formula_view(f, cx);
        }
        if self.panel != Some(Panel::Computer) || self.bot().id != 1 {
            if let Some(screen) = self.screen.take() {
                screen.close(window);
            }
        } else if let Some(screen) = self.screen.as_ref().filter(|s| s.expanded) {
            return screen.desktop(window, cx);
        }
        let controls = matches!(window.window_decorations(), Decorations::Client { .. })
            && !window.is_fullscreen();
        let dialog = self.panel.filter(|p| p.settings());
        let side = self.panel.filter(|p| !p.settings());
        row()
            .relative()
            .size_full()
            .bg(rgb(palette().bg))
            .text_color(rgb(palette().text))
            .text_size(px(14.))
            .when(self.menu, |d| {
                d.capture_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" {
                        s.menu = false;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
            })
            .when(
                self.sidebar && (side.is_none() || content_size(window).width >= px(980.)),
                |d| d.child(self.nav(cx)),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(content_size(window).width, controls && side.is_none(), cx))
                    .child(self.chat(window, cx).min_h_0()),
            )
            .when_some(side, |d, p| d.child(self.panel_view(p, controls, cx)))
            .when_some(dialog, |d, p| d.child(self.settings_view(p, window, cx)))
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
        Some("--plugin-isolate") => return plugins::sandbox::isolate(),
        Some("--plugin-worker") => return plugins::worker(),
        Some("--check-plugin") => {
            println!("Loaded {} suggestions", load_starter()?.len());
            return Ok(());
        }
        _ => {}
    }
    std::sync::LazyLock::force(&session::OFFSET);
    let db = Store::open()?;
    if let Err(error) = db.load_profiles() {
        eprintln!("Profile import skipped: {error}");
    }
    let bots = db.bots()?;
    gpui_kit::application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.set_app_identity("oncilla", "Oncilla");
            Theme::change(ThemeMode::Dark, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
            let icon = image::load_from_memory_with_format(
                include_bytes!("../assets/oncilla.png"),
                image::ImageFormat::Png,
            )
            .ok()
            .map(|img| std::sync::Arc::new(img.into_rgba8()));
            gpui_kit::open_window(
                WindowOptions {
                    app_id: Some("oncilla".into()),
                    icon,
                    window_decorations: Some(WindowDecorations::Client),
                    window_background: WindowBackgroundAppearance::Transparent,
                    titlebar: None,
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

#[cfg(test)]
mod ui_tests {
    use super::{Oncilla, Panel, Store};
    use gpui_kit::{AppContext, TestAppContext, base};
    #[gpui_kit::test]
    fn drafts_stay_with_their_chat_and_reset_with_history(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let chat = db.send(1, None, "saved").unwrap();
        let bots = db.bots().unwrap();
        let (view, cx) = cx.add_window_view(|w, cx| Oncilla::new(db, bots, w, cx));
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.draft
                    .update(cx, |d, cx| d.set_value("first\nsecond", w, cx));
                for (hosted, search) in [(true, false), (false, true), (true, true), (false, false)]
                {
                    s.stash_draft(cx);
                    s.bots[0].hosted = hosted;
                    s.bots[0].search = search;
                    s.restore_draft(w, cx);
                    assert_eq!(s.draft.read(cx).value().is_empty(), hosted || search);
                }
                s.bots[0].search = true;
                s.bots[0].provider = super::Provider::Custom;
                s.bots[0].set_search_url("https://one.example").unwrap();
                s.stash_draft(cx);
                s.bots[0].set_search_url("https://two.example").unwrap();
                s.restore_draft(w, cx);
                assert!(s.draft.read(cx).value().is_empty());
                s.bots[0].set_search_url("https://one.example").unwrap();
                s.restore_draft(w, cx);
                s.home(1, w, cx);
                assert!(s.draft.read(cx).value().is_empty());
                s.home(0, w, cx);
                assert_eq!(s.draft.read(cx).value().as_ref(), "first\nsecond");
                s.switch_chat(s.active, None, w, cx);
                assert!(s.draft.read(cx).value().is_empty());
                s.forget_drafts(w, cx);
                s.switch_chat(s.active, Some(chat), w, cx);
                assert!(s.draft.read(cx).value().is_empty());
            })
        });
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn bot_header_toggles_activity_across_the_entire_button(cx: &mut TestAppContext) {
        use gpui_kit::{point, px};
        cx.update(gpui_kit::init);
        let db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let bots = db.bots().unwrap();
        let mut app = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Oncilla::new(db, bots, w, cx));
            app = Some(view.clone());
            base::Root::new(view, w, cx)
        });
        let view = app.unwrap();
        cx.run_until_parked();
        for fraction in [0.16, 0.5, 0.88] {
            for open in [true, false] {
                let bounds = cx.debug_bounds("bot-activity").unwrap();
                let point = point(
                    bounds.left() + bounds.size.width * fraction,
                    bounds.top() + px(19.),
                );
                cx.simulate_click(point, Default::default());
                cx.run_until_parked();
                cx.update(|_, cx| assert_eq!(view.read(cx).panel == Some(Panel::Activity), open));
            }
        }
    }
    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn skills_button_toggles_without_clearing_selection(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let bots = db.bots().unwrap();
        let mut app = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Oncilla::new(db, bots, w, cx));
            app = Some(view.clone());
            base::Root::new(view, w, cx)
        });
        let view = app.unwrap();
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                s.skill = Some(0);
                cx.notify();
            })
        });
        cx.run_until_parked();
        for expected in [Some(Panel::Skills), None] {
            let point = cx.debug_bounds("composer-skills").unwrap().center();
            cx.simulate_click(point, Default::default());
            cx.run_until_parked();
            cx.update(|_, cx| {
                assert!(view.read(cx).panel == expected);
                assert_eq!(view.read(cx).skill, Some(0));
            });
        }
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn thinking_follows_the_chat_until_visible_text(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let chat = db.send(1, None, "question").unwrap();
        let bots = db.bots().unwrap();
        let mut view = None;
        let (_root, cx) = cx.add_window_view(|w, cx| {
            let app = cx.new(|cx| Oncilla::new(db, bots, w, cx));
            view = Some(app.clone());
            base::Root::new(app, w, cx)
        });
        let app = view.unwrap();
        for (active, text, waiting) in [
            (Some(chat), "", true),
            (None, "", false),
            (Some(chat), "\n", true),
            (Some(chat), "\nHello", false),
        ] {
            cx.update(|w, cx| {
                app.update(cx, |s, cx| {
                    s.motion = false;
                    s.streaming.insert(chat, text.into());
                    s.switch_chat(s.active, active, w, cx);
                })
            });
            cx.run_until_parked();
            assert_eq!(cx.debug_bounds("thinking").is_some(), waiting);
        }
    }

    #[gpui_kit::test]
    fn picture_selection_and_receipt_privacy(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let mut db = Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let chat = db.send(1, None, "private question").unwrap();
        db.dm(1, chat, 2, "handoff", "2").unwrap();
        db.dm(1, chat, 2, "dm", "private reply").unwrap();
        let bots = db.bots().unwrap();
        let mut view = None;
        let window = cx.add_window(|w, cx| {
            let app = cx.new(|cx| Oncilla::new(db, bots, w, cx));
            view = Some(app.clone());
            base::Root::new(app, w, cx)
        });
        let view = view.unwrap();
        cx.update_window(window.into(), |_, w, cx| {
            view.update(cx, |s, cx| {
                assert!(!s.dev && s.panel.is_none());
                s.home(1, w, cx);
                assert_eq!(s.messages.len(), 1);
                assert_eq!(s.messages[0].kind, "received");
                assert_eq!(s.messages[0].body.as_ref(), "1");
                s.show(Panel::Profile, w, cx);
                s.choose_photo(cx);
            })
        })
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.png");
        image::RgbaImage::new(50, 80).save(&path).unwrap();
        cx.simulate_path_prompt_response(move |opts| {
            assert!(opts.files && !opts.multiple);
            Some(vec![path])
        });
        cx.run_until_parked();
        cx.update(|cx| {
            view.update(cx, |s, _| {
                assert!(s.edit.photo.is_some());
                s.db.save(&s.edit).unwrap();
                let bots = s.db.bots().unwrap();
                assert!(bots[0].photo.is_none() && bots[1].photo.is_some());
            })
        });
    }
}
