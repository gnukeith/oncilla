use super::*;
use anyhow::{Result, ensure};
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Panel {
    Activity,
    Computer,
    Apps,
    Profile,
    Create,
    Appearance,
    Privacy,
    Extensions,
    Skills,
    Memory,
    Schedule,
    Delegate,
}
impl Panel {
    fn title(self) -> &'static str {
        match self {
            Self::Activity => "Activity",
            Self::Computer => "Computer",
            Self::Apps => "Connected apps",
            Self::Profile => "Bot settings",
            Self::Create => "New bot",
            Self::Appearance => "Appearance",
            Self::Privacy => "Chat history",
            Self::Extensions => "Extensions",
            Self::Skills => "Skills",
            Self::Memory => "Memory",
            Self::Schedule => "Schedule a task",
            Self::Delegate => "Ask another bot",
        }
    }
    pub(super) fn list(self) -> Option<&'static str> {
        match self {
            Self::Activity => Some("activity"),
            Self::Privacy => Some("history"),
            Self::Memory => Some("memory"),
            _ => None,
        }
    }
}
fn hint(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(palette().soft))
        .child(s.into())
}
fn setting(id: &'static str, enabled: bool) -> Stateful<Div> {
    button(id)
        .justify_start()
        .px_0()
        .child(id)
        .child(fill())
        .child(
            row()
                .w(px(34.))
                .h(px(20.))
                .px(px(3.))
                .rounded_full()
                .bg(rgb(if enabled { palette().accent } else { 0x44464c }))
                .when(enabled, |r| r.justify_end())
                .child(div().size(px(14.)).rounded_full().bg(rgb(if enabled {
                    palette().bg
                } else {
                    palette().text
                }))),
        )
}
impl Oncilla {
    pub(super) fn show(&mut self, p: Panel, w: &mut Window, cx: &mut Context<Self>) {
        if self.panel == Some(p) && matches!(p, Panel::Profile | Panel::Create) {
            return;
        }
        self.form_error = None;
        self.note_offset = 0;
        if self.panel != Some(p) {
            self.tools.discard_review();
        }
        self.panel = Some(p);
        if p == Panel::Computer && self.inspection().is_some() && self.screen.is_none() {
            self.screen = display::Screen::start(cx)
        }
        if p == Panel::Apps {
            self.configure_apps();
        }
        self.confirm = None;
        self.menu = false;
        self.alert = None;
        let b = self.bot();
        let create = p == Panel::Create;
        self.edit = if create {
            Bot {
                id: 0,
                name: String::new(),
                rules: String::new(),
                prompt: String::new(),
                avatar: 1,
                photo: None,
                model: b.model.clone(),
                hosted: false,
                search: false,
                provider: Provider::Brave,
                endpoint: providers::default_url(false),
                model_key: None,
                search_key: None,
            }
        } else {
            b.clone()
        };
        if matches!(p, Panel::Create | Panel::Profile) {
            self.prompt = cx.new(|cx| {
                TextareaState::new(w, cx)
                    .placeholder("Define this bot’s role, expertise and style…")
                    .default_value(self.edit.prompt.clone())
            });
        }
        let fields = match p {
            Panel::Profile | Panel::Create => vec![
                ("Bot name", self.edit.name.as_str()),
                ("Model ID", self.edit.model.as_str()),
                ("How should this bot respond?", self.edit.rules.as_str()),
            ],
            Panel::Computer | Panel::Apps => vec![("What should I do?", "")],
            Panel::Memory => vec![("Remember this…", "")],
            Panel::Schedule => vec![("What should I do?", ""), ("Delay in minutes", "60")],
            _ => vec![],
        };
        self.fields = fields
            .into_iter()
            .map(|(label, value)| {
                cx.new(|cx| {
                    InputState::new(w, cx)
                        .placeholder(label)
                        .default_value(value.to_owned())
                })
            })
            .collect();
        self.refresh(cx);
    }
    fn apply(&mut self, p: Panel, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let value = |i: usize| self.fields[i].read(cx).value().trim().to_owned();
        let id = self.bot().id;
        match p {
            Panel::Profile | Panel::Create => {
                ensure!(
                    p == Panel::Create || !self.pending.contains(&id),
                    "Wait for the bot to finish before changing its profile."
                );
                self.edit.name = value(0);
                self.edit.model = value(1);
                self.edit.rules = value(2);
                self.edit.prompt = self.prompt.read(cx).value().to_string();
                if self.edit.search {
                    ensure!(
                        std::env::var("BRAVE_SEARCH_API_KEY").is_ok(),
                        "Set BRAVE_SEARCH_API_KEY and restart Oncilla."
                    );
                }
                if self.edit.hosted {
                    ensure!(
                        std::env::var("ONCILLA_HOSTED_URL").is_ok()
                            && std::env::var("ONCILLA_API_KEY").is_ok(),
                        "Set ONCILLA_HOSTED_URL and ONCILLA_API_KEY first."
                    );
                }
                let saved = self.db.save(&self.edit)?;
                self.edit.id = saved;
                self.reset_position();
                self.peer = None;
                let bots = self.db.bots()?;
                let changed = p == Panel::Profile
                    && (self.bot().hosted != self.edit.hosted
                        || self.bot().search != self.edit.search);
                if changed {
                    self.stash_draft(cx);
                }
                self.bots = bots;
                if changed {
                    self.restore_draft(w, cx);
                }
                self.db
                    .publish(saved)
                    .map_err(|e| anyhow::anyhow!("Profile saved locally. Sharing failed · {e}"))?;
            }
            Panel::Memory => {
                let text = value(0);
                ensure!(
                    !text.is_empty() && text.len() <= 1024,
                    "Enter up to 1 KiB of text."
                );
                self.db.remember(self.bot(), &text)?;
            }
            Panel::Schedule => self.db.schedule(self.bot(), &value(0), value(1).parse()?)?,
            _ => {}
        }
        Ok(())
    }
    fn link(p: Panel, glyph: I, cx: &mut Context<Self>) -> Stateful<Div> {
        button(p.title())
            .justify_start()
            .px_1()
            .gap_3()
            .child(icon(glyph, 16.).text_color(rgb(palette().soft)))
            .child(p.title())
            .child(fill())
            .child(icon(I::ChevronRight, 14.).text_color(rgb(palette().soft)))
            .on_click(cx.listener(move |s, _, w, cx| s.show(p, w, cx)))
    }
    fn panel_content(&self, p: Panel, cx: &mut Context<Self>) -> Div {
        match p {
            Panel::Profile | Panel::Create => self.profile_panel(p, cx),
            Panel::Appearance => self.appearance_panel(cx),
            Panel::Activity => self.activity_panel(cx),
            Panel::Computer | Panel::Apps => self.tool_panel(p, cx),
            Panel::Schedule => self.schedule_panel(cx),
            Panel::Delegate => self.delegate_panel(cx),
            Panel::Memory => self.memory_panel(cx),
            Panel::Privacy => self.privacy_panel(cx),
            Panel::Extensions => self.extensions_panel(cx),
            Panel::Skills => self.skills_panel(cx),
        }
    }
    fn save_button(p: Panel, label: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        button("save")
            .bg(rgb(palette().tile))
            .text_color(rgb(palette().accent))
            .child(label)
            .on_click(cx.listener(move |s, _, w, cx| match s.apply(p, w, cx) {
                Ok(()) => match p {
                    Panel::Create => {
                        if let Some(ix) = s.bots.iter().position(|b| b.id == s.edit.id) {
                            s.home(ix, w, cx);
                        }
                    }
                    Panel::Schedule => s.show(Panel::Activity, w, cx),
                    Panel::Memory => s.show(Panel::Memory, w, cx),
                    _ => {
                        s.panel = None;
                        s.alert = None;
                        cx.notify();
                    }
                },
                Err(e) => {
                    if matches!(p, Panel::Profile | Panel::Create) {
                        s.form_error = Some(e.to_string());
                    } else {
                        s.alert = Some(e.to_string());
                    }
                    cx.notify()
                }
            }))
    }
    fn profile_panel(&self, p: Panel, cx: &mut Context<Self>) -> Div {
        let hosted_note = hint(
            "Sends new messages, hosted history and notes, system prompt and rules to the hosted provider.",
        );
        let search_note =
            hint("Shares the first 32 words of each prompt with Brave, including tasks.");
        col()
            .gap_2()
            .child(section("Identity"))
            .child(self.picture_controls(cx))
            .child(Input::new(&self.fields[0]))
            .child(section("Model"))
            .child(Input::new(&self.fields[1]))
            .child(
                setting("Hosted provider", self.edit.hosted).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.edit.hosted = !s.edit.hosted;
                        cx.notify()
                    },
                )),
            )
            .when(self.edit.hosted, |d| d.child(hosted_note))
            .child(
                setting("Brave Search", self.edit.search).on_click(cx.listener(|s, _, _, cx| {
                    s.edit.search = !s.edit.search;
                    cx.notify()
                })),
            )
            .when(self.edit.search, |d| d.child(search_note))
            .child(section("System prompt"))
            .child(Textarea::new(&self.prompt).h(px(88.)))
            .child(section("Rules"))
            .child(Input::new(&self.fields[2]))
            .when_some(self.form_error.clone(), |d, msg| {
                d.child(
                    div()
                        .text_color(rgb(0xffadab))
                        .text_size(px(13.))
                        .child(msg),
                )
            })
            .child(Self::save_button(
                p,
                if p == Panel::Create {
                    "Create bot"
                } else {
                    "Save changes"
                },
                cx,
            ))
            .when(p == Panel::Profile, |d| {
                d.child(div().h(px(1.)).bg(rgb(palette().line)))
                    .child(Self::link(Panel::Memory, I::Brain, cx))
                    .child(Self::link(Panel::Privacy, I::MessagesSquare, cx))
                    .child(Self::link(Panel::Appearance, I::SlidersHorizontal, cx))
            })
    }
    fn appearance_panel(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(section("Layout"))
            .children(
                [
                    ("Compact spacing", self.compact),
                    ("Wide conversation", self.wide),
                    ("Show timestamps", self.times),
                    ("Show sidebar", self.sidebar),
                    ("Animate replies", self.motion),
                    ("Dev mode", self.dev),
                ]
                .into_iter()
                .map(|(key, on)| {
                    setting(key, on).on_click(cx.listener(move |s, _, w, cx| {
                        match key {
                            "Compact spacing" => s.compact = !on,
                            "Wide conversation" => s.wide = !on,
                            "Show timestamps" => s.times = !on,
                            "Animate replies" => s.motion = !on,
                            "Dev mode" => {
                                s.dev = !on;
                                s.metrics.clear();
                            }
                            _ => {
                                s.sidebar = !on;
                                if s.sidebar && w.viewport_size().width < px(980.) {
                                    s.panel = None;
                                }
                            }
                        }
                        if let Err(e) = s.db.set_pref(key, u32::from(!on)) {
                            s.alert = Some(e.to_string())
                        }
                        cx.notify()
                    }))
                }),
            )
            .child(Self::link(Panel::Profile, I::Settings2, cx))
    }
    fn activity_panel(&self, cx: &mut Context<Self>) -> Div {
        let id = self.bot().id;
        col()
            .gap_2()
            .child(Self::link(Panel::Profile, I::Settings2, cx))
            .child(Self::link(Panel::Delegate, I::MessagesSquare, cx))
            .when(id == 1, |d| {
                d.child(Self::link(Panel::Computer, I::Monitor, cx))
                    .child(Self::link(Panel::Apps, I::Blocks, cx))
            })
            .child(
                row()
                    .justify_between()
                    .child(section("Scheduled tasks"))
                    .child(
                        button("schedule")
                            .px_2()
                            .child(icon(I::Plus, 17.))
                            .on_click(cx.listener(|s, _, w, cx| s.show(Panel::Schedule, w, cx))),
                    ),
            )
            .when(self.tasks.is_empty(), |d| {
                d.child(hint("No upcoming tasks."))
            })
            .children(self.tasks.iter().map(|e| self.removable(e, cx)))
            .child(div().h(px(1.)).bg(rgb(palette().line)).my_2())
            .child(section("Recent activity"))
            .when(self.items.is_empty(), |d| {
                d.child(hint(
                    "Model replies, searches and bot messages appear here.",
                ))
            })
            .children(self.items.iter().map(|e| {
                col()
                    .gap_1()
                    .pb_2()
                    .child(hint(format!(
                        "{}  ·  {}",
                        match e.kind.as_str() {
                            "assistant" => "Reply",
                            "dm" => "Direct message",
                            "error" => "Error",
                            _ => "Action",
                        },
                        e.stamp.clone()
                    )))
                    .child(div().text_size(px(13.)).child(e.body.clone()))
            }))
    }
    fn schedule_panel(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(hint(
                "Run once in a new chat. Overdue tasks run when Oncilla reopens.",
            ))
            .child(Input::new(&self.fields[0]))
            .child(section("Delay in minutes"))
            .child(Input::new(&self.fields[1]))
            .child(Self::save_button(Panel::Schedule, "Schedule", cx))
    }
    fn delegate_panel(&self, cx: &mut Context<Self>) -> Div {
        let bot = self.bot();
        let mut peers = self
            .bots
            .iter()
            .enumerate()
            .filter(|(_, b)| b.id != bot.id && b.hosted == bot.hosted)
            .peekable();
        if peers.peek().is_none() {
            return hint("Add another bot with the same provider setting to share a question.");
        }
        col()
            .gap_2()
            .child(hint(
                "Share only the next question. Both bots keep a record in Activity.",
            ))
            .children(peers.map(|(ix, b)| {
                button(("peer", ix))
                    .h_auto()
                    .min_h(px(36.))
                    .py_1()
                    .justify_start()
                    .child(b.avatar(24.))
                    .child(div().flex_1().min_w_0().child(b.name.clone()))
                    .child(hint(if b.hosted { "Hosted" } else { "Local" }).flex_shrink_0())
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.peer = Some(ix);
                        s.panel = None;
                        cx.notify()
                    }))
            }))
    }
    fn memory_panel(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(hint(
                "The bot uses the newest 12 notes for its current provider. Archived notes stay on this device.",
            ))
            .child(Input::new(&self.fields[0]))
            .child(Self::save_button(Panel::Memory, "Remember", cx))
            .when(self.note_offset > 0, |d| d.child(
                button("previous-notes").child("Previous notes").on_click(cx.listener(|s,_,_,cx| {
                    s.note_offset -= 30;
                    s.refresh(cx)
                }))
            ))
            .children(self.items.iter().take(30).map(|e| self.removable(e, cx)))
            .when(self.items.len() > 30, |d| d.child(
                button("more-notes").child("More notes").on_click(cx.listener(|s,_,_,cx| {
                    s.note_offset += 30;
                    s.refresh(cx)
                }))
            ))
    }
    fn privacy_panel(&self, cx: &mut Context<Self>) -> Div {
        let id = self.bot().id;
        col()
            .gap_2()
            .child(hint(
                "Erase messages, shared DMs, memories and tasks. Keep the profile.",
            ))
            .child(
                row().flex_wrap().gap_1().children(
                    [
                        (1, "24 hours"),
                        (7, "7 days"),
                        (30, "30 days"),
                        (0, "All time"),
                    ]
                    .into_iter()
                    .map(|(days, label)| {
                        button(label)
                            .bg(rgb(palette().tile))
                            .child(label)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.confirm = Some(days);
                                cx.notify()
                            }))
                    }),
                ),
            )
            .when_some(self.confirm, |d, days| {
                d.child(
                    button("delete")
                        .text_color(rgb(0xffa3a0))
                        .child(if days == 0 {
                            "Confirm full reset".to_string()
                        } else {
                            format!("Confirm clearing {days} day(s)")
                        })
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if !s.pending.is_empty() {
                                s.alert = Some("Wait for this bot to finish first.".into());
                                cx.notify();
                                return;
                            }
                            match s.db.clear(id, days) {
                                Ok(()) => {
                                    s.tools = Default::default();
                                    s.forget_drafts(w, cx);
                                    s.home(s.active, w, cx)
                                }
                                Err(e) => {
                                    s.alert = Some(e.to_string());
                                    cx.notify()
                                }
                            }
                        })),
                )
            })
            .child(section("Recent conversations"))
            .children(self.items.iter().map(|e| {
                let thread = e.id;
                button(("history", thread as usize))
                    .justify_start()
                    .child(div().truncate().child(e.body.clone()))
                    .on_click(cx.listener(move |s, _, w, cx| s.open_chat(Some(thread), w, cx)))
            }))
    }
    fn extensions_panel(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(Self::link(Panel::Skills, I::BookOpen, cx))
            .child(section("Draft suggestions"))
            .child(hint("Choose a suggestion to edit it before sending."))
            .child(self.suggestion_list(cx))
            .child(
                button("reload")
                    .bg(rgb(palette().tile))
                    .child("Reload extension")
                    .on_click(cx.listener(|s, _, _, cx| s.reload(cx))),
            )
    }
    fn skills_panel(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(hint(
                "Attach instructions to messages in this chat. Select again to remove.",
            ))
            .children(SKILLS.iter().enumerate().map(|(ix, (name, _))| {
                button(("skill", ix))
                    .justify_start()
                    .when(self.skill == Some(ix), |b| {
                        b.text_color(rgb(palette().accent))
                    })
                    .child(*name)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.skill = if s.skill == Some(ix) { None } else { Some(ix) };
                        s.panel = None;
                        cx.notify()
                    }))
            }))
    }
    fn removable(&self, e: &store::Entry, cx: &mut Context<Self>) -> Div {
        let id = e.id;
        row()
            .gap_2()
            .child(
                col()
                    .flex_1()
                    .gap_1()
                    .child(hint(e.stamp.clone()))
                    .child(e.body.clone()),
            )
            .child(
                button(("remove", id as usize))
                    .child(icon(I::Trash, 15.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Err(e) = s.db.remove(s.bot().id, id) {
                            s.alert = Some(e.to_string())
                        }
                        s.refresh(cx)
                    })),
            )
    }
    pub(super) fn panel_view(&self, p: Panel, controls: bool, cx: &mut Context<Self>) -> Div {
        col()
            .bg(rgb(palette().side))
            .h_full()
            .w(px(348.))
            .flex_shrink_0()
            .child(
                row()
                    .h(px(60.))
                    .pl_5()
                    .pr_3()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(p.title()),
                    )
                    .child(
                        button("close")
                            .px_1()
                            .child(icon(I::X, 18.))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.tools.discard_review();
                                s.panel = None;
                                s.alert = None;
                                cx.notify()
                            })),
                    )
                    .when(controls, |d| d.child(Self::window_controls())),
            )
            .child(
                col()
                    .id((p.title(), self.note_offset as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_5()
                    .pb_6()
                    .child(self.panel_content(p, cx)),
            )
    }
}
