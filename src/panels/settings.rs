use super::*;
type Field = Entity<InputState>;

pub(crate) struct Editor {
    pub(super) focus: FocusHandle,
    name: Field,
    model: Field,
    rules: Field,
    endpoint: Field,
    model_key: Field,
    search_key: Field,
    search_url: Field,
    saving: bool,
}
impl Editor {
    pub(super) fn new(bot: &Bot, w: &mut Window, cx: &mut Context<Oncilla>) -> Self {
        let mut field = |hint: &'static str, value: &str, secret| {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .placeholder(hint)
                    .default_value(value.to_owned())
                    .masked(secret)
            })
        };
        let name = field("Bot name", &bot.name, false);
        let model = field("Model ID", &bot.model, false);
        let rules = field("How should this bot respond?", &bot.rules, false);
        let endpoint = field(
            "Base URL ending in /v1 or full chat completions URL",
            &bot.endpoint,
            false,
        );
        let model_key = field("Optional bearer token", "", true);
        let search_key = field("Enter your search API key", "", true);
        let search_url = field("https://search.example.org/search", &bot.search_url, false);
        cx.subscribe_in(&search_url, w, |s, _, event, w, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(editor) = &s.editor
            {
                editor.search_key.update(cx, |k, cx| k.set_value("", w, cx));
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&endpoint, w, |s, _, event, w, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(editor) = &s.editor
            {
                editor.model_key.update(cx, |k, cx| k.set_value("", w, cx));
                cx.notify();
            }
        })
        .detach();
        Self {
            focus: cx.focus_handle(),
            name,
            model,
            rules,
            endpoint,
            model_key,
            search_key,
            search_url,
            saving: false,
        }
    }
}
fn group() -> Div {
    col()
        .rounded(px(15.))
        .bg(rgb(palette().tile))
        .flex_shrink_0()
}
fn label(text: &'static str) -> Div {
    hint(text).pl_1().font_weight(FontWeight::MEDIUM)
}
fn field(name: &'static str, input: &Field) -> Div {
    col().gap_2().child(label(name)).child(
        group()
            .py_2()
            .px_2()
            .child(Input::new(input).appearance(false).bordered(false)),
    )
}
fn choice(id: &'static str, on: bool) -> Stateful<Div> {
    button(id)
        .flex_1()
        .rounded_lg()
        .when(on, |d| d.bg(rgb(palette().line)))
        .when(!on, |d| d.text_color(rgb(palette().soft)))
        .child(id)
}

impl Oncilla {
    fn editor(&self) -> &Editor {
        self.editor.as_ref().expect("open settings")
    }
    fn dismiss_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.editor().saving {
            return;
        }
        self.editor = None;
        self.panel = None;
        self.alert = None;
        self.draft.update(cx, |d, cx| d.focus(w, cx));
        cx.notify();
    }
    pub(crate) fn settings_view(&self, p: Panel, w: &Window, cx: &mut Context<Self>) -> Div {
        let create = self.edit.id == 0;
        let saving = self.editor().saving;
        let narrow = content_size(w).width < px(840.);
        let nav =
            col()
                .w(px(if narrow { 168. } else { 207. }))
                .flex_shrink_0()
                .h_full()
                .rounded_tl(px(20.))
                .rounded_bl(px(20.))
                .bg(rgb(palette().side))
                .p_3()
                .gap_1()
                .children(
                    [
                        (Panel::Appearance, I::Settings),
                        (
                            if create {
                                Panel::Create
                            } else {
                                Panel::Profile
                            },
                            I::Bot,
                        ),
                        (Panel::Model, I::Cpu),
                        (Panel::Web, I::Globe),
                        (Panel::Memory, I::Brain),
                        (Panel::Privacy, I::MessagesSquare),
                    ]
                    .into_iter()
                    .filter(|(page, _)| {
                        !create || matches!(page, Panel::Create | Panel::Model | Panel::Web)
                    })
                    .map(|(page, glyph)| {
                        button(page.title())
                            .h(px(40.))
                            .gap_3()
                            .justify_start()
                            .when(p == page, |d| d.bg(rgb(palette().tile)))
                            .child(icon(glyph, 16.).text_color(rgb(palette().soft)))
                            .child(page.title())
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if p != page {
                                    s.show(page, w, cx)
                                }
                            }))
                    }),
                )
                .child(fill())
                .child(row().gap_2().p_2().child(self.edit.avatar(26.)).child(
                    div().truncate().child(if create {
                        "New bot".to_owned()
                    } else {
                        self.bot().name.clone()
                    }),
                ));
        let padding = px(if narrow { 18. } else { 32. });
        let body = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                row()
                    .pl(padding)
                    .pr_4()
                    .h(px(76.))
                    .flex_shrink_0()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(22.))
                            .child(p.title()),
                    )
                    .child(
                        button("dismiss")
                            .px_2()
                            .text_color(rgb(palette().soft))
                            .child(icon(I::X, 19.))
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss_settings(w, cx))),
                    ),
            )
            .child(
                col()
                    .id((p.title(), self.note_offset as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(padding)
                    .pb_4()
                    .child(self.panel_content(p, cx).flex_shrink_0()),
            )
            .when_some(self.alert.clone(), |d, msg| {
                d.child(hint(msg).px(padding).pb_2().text_color(rgb(0xffaba7)))
            })
            .when(
                matches!(
                    p,
                    Panel::Profile | Panel::Create | Panel::Model | Panel::Web
                ),
                |d| {
                    d.child(
                        row()
                            .flex_shrink_0()
                            .px(padding)
                            .pt_3()
                            .pb_5()
                            .justify_end()
                            .gap_3()
                            .child(
                                button("cancel")
                                    .text_color(rgb(palette().soft))
                                    .child("Cancel")
                                    .on_click(cx.listener(|s, _, w, cx| s.dismiss_settings(w, cx))),
                            )
                            .child(
                                primary_button("apply")
                                    .px_5()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(if saving {
                                        "Saving…"
                                    } else if create {
                                        "Create bot"
                                    } else {
                                        "Save changes"
                                    })
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        if let Err(err) = s.save_profile(w, cx) {
                                            s.alert = Some(err.to_string());
                                            cx.notify()
                                        }
                                    })),
                            ),
                    )
                },
            );
        row()
            .absolute()
            .inset_0()
            .size_full()
            .justify_center()
            .occlude()
            .bg(rgba(0x000000ae))
            .track_focus(&self.editor().focus)
            .tab_group()
            .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    s.dismiss_settings(w, cx);
                } else if e.keystroke.key == "tab" {
                    cx.stop_propagation();
                    if e.keystroke.modifiers.shift {
                        w.focus_prev(cx)
                    } else {
                        w.focus_next(cx)
                    }
                    if !s.editor().focus.contains_focused(w, cx) {
                        s.editor().focus.focus(w, cx)
                    }
                }
            }))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .id("backdrop")
                    .on_click(cx.listener(|s, _, w, cx| s.dismiss_settings(w, cx))),
            )
            .child(
                row()
                    .relative()
                    .occlude()
                    .overflow_hidden()
                    .rounded(px(20.))
                    .shadow_xl()
                    .bg(rgb(palette().bg))
                    .w((content_size(w).width - px(44.)).min(px(900.)))
                    .h((content_size(w).height - px(64.)).min(px(670.)))
                    .child(nav)
                    .child(body)
                    .when(saving, |d| {
                        d.child(div().absolute().inset_0().occlude().bg(rgba(0x00000045)))
                    }),
            )
    }

    pub(super) fn appearance_panel(&self, cx: &mut Context<Self>) -> Div {
        let toggles = |items: Vec<(&'static str, bool)>, cx: &mut Context<Self>| {
            let mut card = group();
            for (i, (key, on)) in items.into_iter().enumerate() {
                if i > 0 {
                    card = card.child(div().mx_4().h(px(1.)).bg(rgb(palette().line)))
                }
                card = card.child(setting(key, on).on_click(cx.listener(move |s, _, _, cx| {
                    if let Err(err) = s.db.set_pref(key, u32::from(!on)) {
                        s.alert = Some(err.to_string());
                        cx.notify();
                        return;
                    }
                    match key {
                        "Compact spacing" => s.compact = !on,
                        "Wide conversation" => s.wide = !on,
                        "Show timestamps" => s.times = !on,
                        "Show sidebar" => s.sidebar = !on,
                        "Animate replies" => s.motion = !on,
                        _ => {
                            s.dev = !on;
                            s.metrics.clear();
                        }
                    }
                    cx.notify()
                })));
            }
            card
        };
        col()
            .gap_3()
            .child(label("Theme"))
            .child(
                group().p_2().child(row().gap_1().children(
                    theme::PALETTES.iter().enumerate().map(|(i, p)| {
                        let active = palette().name == p.name;
                        col()
                            .id(("theme", i))
                            .cursor_pointer()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .rounded_lg()
                            .py_2()
                            .gap_2()
                            .when(active, |d| d.bg(rgb(palette().line)))
                            .hover(|d| d.bg(rgb(palette().line)))
                            .child(
                                row()
                                    .w(relative(0.86))
                                    .h(px(48.))
                                    .rounded_lg()
                                    .overflow_hidden()
                                    .bg(rgb(p.bg))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(0.27))
                                            .rounded_tl_lg()
                                            .rounded_bl_lg()
                                            .bg(rgb(p.side)),
                                    )
                                    .child(
                                        col()
                                            .flex_1()
                                            .px_2()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .rounded_full()
                                                    .w(relative(0.66))
                                                    .h(px(4.))
                                                    .bg(rgb(p.accent)),
                                            )
                                            .child(
                                                div()
                                                    .rounded_full()
                                                    .w_full()
                                                    .h(px(4.))
                                                    .bg(rgb(p.line)),
                                            )
                                            .child(
                                                div()
                                                    .rounded_full()
                                                    .w(relative(0.76))
                                                    .h(px(4.))
                                                    .bg(rgb(p.line)),
                                            ),
                                    ),
                            )
                            .child(div().text_size(px(12.)).child(p.name))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                match s.db.set_pref("Theme", i as u32) {
                                    Ok(()) => theme::apply(i as u32, cx),
                                    Err(e) => s.alert = Some(e.to_string()),
                                }
                                cx.notify()
                            }))
                    }),
                )),
            )
            .child(label("Conversation").mt_2())
            .child(toggles(
                vec![
                    ("Compact spacing", self.compact),
                    ("Wide conversation", self.wide),
                    ("Show timestamps", self.times),
                    ("Animate replies", self.motion),
                ],
                cx,
            ))
            .child(label("Workspace").mt_2())
            .child(toggles(
                vec![("Show sidebar", self.sidebar), ("Dev mode", self.dev)],
                cx,
            ))
            .child(hint("Dev mode shows tokens per second and time to first token.").pl_1())
    }
    pub(super) fn profile_panel(&self, cx: &mut Context<Self>) -> Div {
        let editor = self.editor();
        col()
            .gap_4()
            .child(self.picture_controls(cx))
            .child(field("Bot name", &editor.name))
            .child(
                col().gap_2().child(label("System prompt")).child(
                    group().p_2().child(
                        Textarea::new(&self.prompt)
                            .appearance(false)
                            .bordered(false)
                            .h(px(105.)),
                    ),
                ),
            )
            .child(field("Rules", &editor.rules))
    }
    fn key_input(&self, search: bool, cx: &mut Context<Self>) -> Div {
        let e = self.editor();
        let saved = if search {
            self.edit.search_key.is_some()
                && (self.edit.provider != Provider::Custom
                    || e.search_url.read(cx).value().trim() == self.edit.search_url)
        } else {
            self.edit.model_key.is_some()
                && e.endpoint.read(cx).value().trim() == self.edit.endpoint
        };
        let env = if search || e.endpoint.read(cx).value().trim() == self.edit.endpoint {
            self.edit.env_key(search)
        } else {
            None
        };
        col()
            .gap_2()
            .child(field(
                if search && self.edit.provider == Provider::Custom {
                    "Bearer token (optional)"
                } else {
                    "API key"
                },
                if search { &e.search_key } else { &e.model_key },
            ))
            .child(
                row()
                    .gap_2()
                    .child(
                        hint(if saved {
                            "Saved in your desktop keyring. Enter a new key to replace it."
                                .to_owned()
                        } else if let Some(name) = env {
                            format!("Using {name} unless you enter a key.")
                        } else {
                            "Keys are stored in your desktop keyring.".to_owned()
                        })
                        .flex_1(),
                    )
                    .when(saved, |d| {
                        d.child(button("remove-key").child("Remove").on_click(cx.listener(
                            move |s, _, w, cx| {
                                let field = if search {
                                    s.edit.search_key = None;
                                    &s.editor().search_key
                                } else {
                                    s.edit.model_key = None;
                                    &s.editor().model_key
                                };
                                field.update(cx, |k, cx| k.set_value("", w, cx));
                                cx.notify()
                            },
                        )))
                    }),
            )
    }
    pub(super) fn model_panel(&self, cx: &mut Context<Self>) -> Div {
        let e = self.editor();
        let modes = [(false, "Local"), (true, "Hosted")].map(|(hosted, name)| {
            choice(name, self.edit.hosted == hosted).on_click(cx.listener(move |s, _, w, cx| {
                if s.edit.hosted == hosted {
                    return;
                }
                s.edit.hosted = hosted;
                let url = if s.edit.id != 0 && hosted == s.bot().hosted {
                    s.bot().endpoint.clone()
                } else {
                    providers::default_url(hosted)
                };
                s.editor()
                    .endpoint
                    .update(cx, |i, cx| i.set_value(url, w, cx));
                s.editor()
                    .model_key
                    .update(cx, |i, cx| i.set_value("", w, cx));
                cx.notify()
            }))
        });
        let help = if self.edit.hosted {
            "Use an HTTPS /v1 or chat completions URL. This provider receives your messages, bot instructions and matching context."
        } else {
            "Use an HTTP /v1 or chat completions URL on 127.0.0.1 or [::1]."
        };
        col()
            .gap_4()
            .child(label("OpenAI-compatible connection"))
            .child(group().p_1().child(row().gap_1().children(modes)))
            .child(
                col()
                    .gap_2()
                    .child(field("Endpoint URL", &e.endpoint))
                    .child(hint(help)),
            )
            .child(field("Model ID", &e.model))
            .child(self.key_input(false, cx))
    }
    pub(super) fn web_panel(&self, cx: &mut Context<Self>) -> Div {
        let providers = std::iter::once(None)
            .chain(Provider::ALL.map(Some))
            .map(|provider| {
                choice(
                    provider.map_or("Off", Provider::name),
                    self.edit.web() == provider,
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    if s.edit.web() == provider {
                        return;
                    }
                    s.edit.search = provider.is_some();
                    if let Some(provider) = provider {
                        s.edit.provider = provider;
                        s.edit.search_key = if s.edit.id != 0 && s.bot().provider == provider {
                            s.bot().search_key.clone()
                        } else {
                            None
                        };
                    }
                    s.editor()
                        .search_key
                        .update(cx, |i, cx| i.set_value("", w, cx));
                    cx.notify();
                }))
            });
        let mut page = col()
            .gap_4()
            .child(label("Search provider"))
            .child(group().p_1().child(row().gap_1().children(providers)));
        if self.edit.web() == Some(Provider::Custom) {
            let help = "Enter a server address or full search URL. Enable JSON results in SearXNG, Whoogle or your own service.";
            let privacy = "Your server receives lookup queries, including scheduled searches. Deep research sends three queries. Oncilla omits location headers.";
            page = page
                .child(
                    col()
                        .gap_2()
                        .child(field("Search endpoint", &self.editor().search_url))
                        .child(hint(help)),
                )
                .child(self.key_input(true, cx))
                .child(hint(privacy));
        } else if let Some(provider) = self.edit.web() {
            let message = format!(
                "For web lookups, including scheduled ones, {} receives up to 32 words and 300 characters from your question. Start with “Search for” to request a lookup. Deep research sends three queries.",
                provider.name()
            );
            page = page.child(hint(message)).child(self.key_input(true, cx));
        } else {
            page = page.child(hint(
                "Choose a provider to turn on automatic web search and Deep research.",
            ));
        }
        page
    }
}

impl Oncilla {
    fn save_profile(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        let editor = self.editor();
        if editor.saving {
            return Ok(());
        }
        let mut bot = self.edit.clone();
        ensure!(
            !self.pending.contains(&bot.id),
            "Wait for the bot to finish before saving changes."
        );
        let value = |field: &Field| field.read(cx).value().trim().to_owned();
        bot.name = value(&editor.name);
        bot.rules = value(&editor.rules);
        bot.model = value(&editor.model);
        bot.prompt = self.prompt.read(cx).value().to_string();
        if bot.web() == Some(Provider::Custom) {
            bot.set_search_url(&value(&editor.search_url))?;
        }
        Store::validate(&bot)?;
        let endpoint = providers::endpoint(&value(&editor.endpoint), bot.hosted)?.to_string();
        if endpoint != bot.endpoint {
            bot.model_key = None;
        }
        bot.endpoint = endpoint;
        let keys = [&editor.model_key, &editor.search_key].map(|field| {
            let key = field.read(cx).value();
            (!key.trim().is_empty()).then(|| oo7::Secret::text(key.trim()))
        });
        for key in keys.iter().flatten() {
            providers::validate(key)?
        }
        ensure!(
            !bot.search
                || bot.provider == Provider::Custom
                || bot.search_key.is_some()
                || keys[1].is_some()
                || bot.env_key(true).is_some(),
            "Enter a {} API key in Web search.",
            bot.provider.name()
        );
        if keys.iter().all(Option::is_none) {
            return self.commit_profile(bot, w, cx);
        }
        self.editor.as_mut().unwrap().saving = true;
        self.alert = None;
        let original = bot.clone();
        let job = cx.background_spawn(async move {
            let result = providers::save_keys(&mut bot, keys).await;
            (result, bot)
        });
        cx.spawn_in(w, async move |view, cx| {
            let (result, bot) = job.await;
            let cleanup = bot.clone();
            let saved = cx.update(|w, cx| {
                view.update(cx, |s, cx| {
                    let Some(editor) = s.editor.as_mut() else {
                        return false;
                    };
                    editor.saving = false;
                    let result = result.map_err(|_| anyhow::anyhow!(
                        "Could not save the API key. Unlock your desktop keyring and try again."
                    )).and_then(|()| s.commit_profile(bot, w, cx));
                    if let Err(err) = result {
                        s.alert = Some(err.to_string());
                        cx.notify();
                        return false;
                    }
                    true
                })
            });
            if !matches!(saved, Ok(Ok(true))) {
                let _ = providers::remove_replaced(cleanup, original).await;
            }
        })
        .detach();
        cx.notify();
        Ok(())
    }

    fn commit_profile(
        &mut self,
        mut bot: Bot,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        ensure!(
            !self.pending.contains(&bot.id),
            "Wait for the bot to finish before saving changes."
        );
        let create = bot.id == 0;
        let old = self.bot().clone();
        let changed = !create
            && (old.endpoint != bot.endpoint
                || old.hosted != bot.hosted
                || old.web() != bot.web()
                || old.custom_search_url() != bot.custom_search_url());
        let id = self.db.save(&bot)?;
        bot.id = id;
        if changed {
            self.stash_draft(cx);
        }
        self.dismiss_settings(w, cx);
        if create {
            self.bots.push(bot);
            self.home(self.bots.len() - 1, w, cx);
        } else {
            self.bots[self.active] = bot.clone();
            if changed {
                self.restore_draft(w, cx);
            }
            self.reset_position();
            self.peer = None;
            if old.model_key != bot.model_key || old.search_key != bot.search_key {
                let job = cx.background_spawn(providers::remove_replaced(old, bot));
                cx.spawn(async move |view, cx| {
                    if job.await.is_err() {
                        let _ = view.update(cx, |s, cx| {
                            s.alert = Some(
                                "Saved changes, but an unused key remains in your desktop keyring."
                                    .into(),
                            );
                            cx.notify()
                        });
                    }
                })
                .detach();
            }
        }
        if let Err(err) = self.db.publish(id) {
            self.alert = Some(format!("Profile saved locally. Sharing failed · {err}"));
        }
        Ok(())
    }
}
