use super::*;
use anyhow::{Result, ensure};
use std::time::Duration;

pub(super) static OFFSET: std::sync::LazyLock<time::UtcOffset> = std::sync::LazyLock::new(|| {
    time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC)
});

pub(super) fn stamp(at: i64) -> String {
    let dt =
        time::OffsetDateTime::from_unix_timestamp(at).unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
    let dt = dt.to_offset(*OFFSET);
    format!(
        "{} {}  ·  {:02}:{:02}",
        dt.day(),
        &dt.month().to_string()[..3],
        dt.hour(),
        dt.minute()
    )
}

pub(super) struct Draft {
    bot: i64,
    chat: Option<i64>,
    hosted: bool,
    search: Option<Provider>,
    search_url: Option<String>,
    endpoint: String,
    text: SharedString,
    image: Option<photo::Attachment>,
}

impl Oncilla {
    pub(super) fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(&self.draft, window, |s, _, e: &InputEvent, w, cx| match e {
            InputEvent::PressEnter { shift: false, .. } => s.submit(w, cx),
            InputEvent::Change => s.draft_changed(w, cx),
            InputEvent::Blur if s.picker.take().is_some() => cx.notify(),
            _ => {}
        })
        .detach();
        self.home(self.active, window, cx);
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(10))
                    .await;
                if view
                    .update(cx, |s, cx| {
                        let result = s.tick(cx);
                        if let Err(e) = result {
                            s.alert = Some(e.to_string());
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn tick(&mut self, cx: &mut Context<Self>) -> Result<()> {
        if self.pending.len() >= 4 {
            return Ok(());
        }
        let now = store::now();
        if let Some((task, bot)) = self.db.next(now, &self.pending)? {
            if !self.bots.iter().any(|b| b.id == bot) {
                self.bots = self.db.bots()?;
            }
            let profile = self
                .bots
                .iter()
                .find(|b| b.id == bot)
                .ok_or_else(|| anyhow::anyhow!("Unknown bot"))?
                .clone();
            if let Some(chat) = self.db.claim(&profile, task, now)? {
                self.launch(profile, Some(chat), "", true, cx)?;
            }
            self.refresh(cx);
        }
        Ok(())
    }
    pub(super) fn bot(&self) -> &Bot {
        &self.bots[self.active]
    }
    pub(super) fn home(&mut self, ix: usize, w: &mut Window, cx: &mut Context<Self>) {
        let latest = self
            .db
            .recent(self.bots[ix].id, None, "history")
            .map(|v| v.first().map(|r| r.id));
        match latest {
            Ok(id) => self.switch_chat(ix, id, w, cx),
            Err(e) => self.alert = Some(e.to_string()),
        }
    }
    pub(super) fn forget_drafts(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let bot = self.bot().id;
        self.drafts.retain(|d| d.bot != bot);
        self.remove_attachment();
        self.draft.update(cx, |d, cx| d.set_value("", w, cx));
    }
    pub(super) fn switch_chat(
        &mut self,
        ix: usize,
        id: Option<i64>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tools.discard_review();
        self.stash_draft(cx);
        self.active = ix;
        self.bot_scroll.scroll_to_item(ix);
        self.pages.clear();
        self.chat_id = id;
        self.mode = Mode::Chat;
        self.skill = None;
        self.picker = None;
        self.menu = false;
        self.alert = None;
        self.panel = None;
        self.editor = None;
        self.restore_draft(w, cx);
        self.refresh(cx);
        self.scroll.scroll_to_bottom();
    }
    pub(super) fn stash_draft(&mut self, cx: &App) {
        let text = self.draft.read(cx).value();
        if !text.is_empty() || self.attachment.is_some() {
            self.drafts.push_front(Draft {
                bot: self.bot().id,
                chat: self.chat_id,
                hosted: self.bot().hosted,
                search: self.bot().web(),
                search_url: self.bot().custom_search_url().map(str::to_owned),
                endpoint: self.bot().endpoint.clone(),
                text,
                image: self.attachment.take(),
            });
        }
        self.remove_attachment();
    }
    pub(super) fn restore_draft(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let bot = self.bot();
        let draft = self
            .drafts
            .iter()
            .position(|d| {
                oncilla_gate::may_restore_draft(
                    d.bot == bot.id,
                    d.chat == self.chat_id,
                    d.hosted == bot.hosted && d.endpoint == bot.endpoint,
                    d.search == bot.web() && d.search_url.as_deref() == bot.custom_search_url(),
                )
            })
            .and_then(|i| self.drafts.remove(i));
        // Keep a bounded, memory-only cache. Never restore consent to share or delegate.
        self.drafts.truncate(8);
        let text = draft
            .map(|d| {
                self.attachment = d.image;
                d.text
            })
            .unwrap_or_default();
        self.reset_position();
        self.peer = None;
        self.draft
            .update(cx, |input, cx| input.set_value(text, w, cx));
    }
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let bot = self.bot().id;
        let result = (|| -> Result<()> {
            self.messages.clear();
            self.items.clear();
            self.tasks.clear();
            self.older = false;
            (self.messages, self.older) =
                self.db
                    .page(bot, self.chat_id, self.pages.last().copied())?;
            if let Some(p) = self.panel {
                self.items = match p.list() {
                    Some("memory") => self.db.recent(bot, Some(self.note_offset), "memory")?,
                    Some(kind) => self.db.recent(bot, None, kind)?,
                    None => vec![],
                };
                if p == Panel::Activity {
                    self.tasks = self.db.recent(bot, None, "tasks")?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.alert = Some(e.to_string());
        }
        cx.notify()
    }
    pub(super) fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.picker.is_some() {
            self.pick_skill(w, cx);
            return;
        }
        let text = self.draft.read(cx).value();
        if self.editor.is_some() || self.decoding || self.locating {
            return;
        }
        let text = if text.trim().is_empty() && self.attachment.is_some() {
            "Describe this image."
        } else {
            text.trim()
        };
        if text.is_empty() {
            return;
        }
        self.alert = None;
        match self.launch(self.bot().clone(), self.chat_id, text.trim(), false, cx) {
            Ok(()) => {
                self.draft
                    .update(cx, |input, cx| input.set_value("", w, cx));
                self.remove_attachment();
                self.reset_position();
                self.peer = None;
                self.menu = false;
                self.refresh(cx);
                self.scroll.scroll_to_bottom();
            }
            Err(e) => {
                self.alert = Some(e.to_string());
                cx.notify();
            }
        }
    }
    fn launch(
        &mut self,
        bot: Bot,
        chat: Option<i64>,
        text: &str,
        scheduled: bool,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let id = bot.id;
        ensure!(
            !self.pending.contains(&id) && self.pending.len() < 4,
            "Wait for the current reply."
        );
        let mut peers = Vec::new();
        if !scheduled {
            if let Some((ix, body)) = routing::direct_message(text, &self.bots)? {
                peers.push(engine::Peer {
                    bot: self.bots[ix].clone(),
                    job: engine::Job::Direct(body.to_owned()),
                });
            } else {
                for (ix, task) in routing::assignments(text, &self.bots)? {
                    peers.push(engine::Peer {
                        bot: self.bots[ix].clone(),
                        job: engine::Job::Task(task.to_owned()),
                    });
                }
            }
            if let Some(ix) = self.peer {
                if peers.is_empty() {
                    peers.push(engine::Peer {
                        bot: self.bots[ix].clone(),
                        job: engine::Job::Consult,
                    });
                } else {
                    ensure!(
                        peers.len() == 1 && peers[0].bot.id == self.bots[ix].id,
                        "The named bots and the selected bot differ. Clear the selection or change the request."
                    );
                }
            }
        }
        let direct = peers
            .first()
            .is_some_and(|p| matches!(p.job, engine::Job::Direct(_)));
        if direct {
            ensure!(
                self.attachment.is_none() && self.position.is_none(),
                "DMs are text only. Remove the attachment or location before sending."
            );
        }
        let mut recipients = Vec::new();
        for peer in &peers {
            let other = &peer.bot;
            ensure!(
                oncilla_gate::may_delegate(scheduled, other.id == id, bot.hosted, other.hosted),
                "Choose a different bot with the same local or hosted setting."
            );
            ensure!(
                !recipients.contains(&other.id),
                "Give each bot one task per request."
            );
            ensure!(
                !self.pending.contains(&other.id),
                "{} is busy. Wait for the current reply.",
                other.name
            );
            recipients.push(other.id);
        }
        ensure!(
            self.pending.len() + recipients.len() < 4,
            "At most four bots can work at once."
        );
        ensure!(
            scheduled
                || self.attachment.is_none()
                || !peers.iter().any(|p| matches!(p.job, engine::Job::Task(_))),
            "Named bot tasks are text only. Remove the image before sending."
        );
        let mode = if scheduled || direct {
            Mode::Chat
        } else {
            self.mode
        };
        ensure!(
            mode != Mode::Research || bot.search,
            "Enable web search in Settings for Deep research."
        );
        let image = if scheduled {
            None
        } else {
            self.attachment.clone()
        };
        let (thread, question_id) = if scheduled {
            let thread = chat.ok_or_else(|| anyhow::anyhow!("Missing scheduled conversation"))?;
            (thread, thread)
        } else {
            self.db.send_image(
                id,
                bot.hosted,
                chat,
                text,
                image.as_ref().map(|a| a.preview.bytes.as_slice()),
            )?
        };
        let hosted = bot.hosted;
        let (history, memory) = self.db.context(&bot, thread)?;
        let position = if scheduled {
            None
        } else {
            self.position
                .take()
                .and_then(|grant| grant.consume(scheduled, &bot, chat))
        };
        let turn = engine::Turn {
            question_id,
            scheduled,
            position,
            image,
            dev: self.dev,
            bot,
            mode,
            history,
            memory,
            skill: if scheduled {
                None
            } else {
                self.skill.map(|i| SKILLS[i].1)
            },
            peer_names: self
                .bots
                .iter()
                .filter(|b| oncilla_gate::may_delegate(scheduled, b.id == id, hosted, b.hosted))
                .map(|b| b.name.clone())
                .collect(),
            peers,
        };
        if !scheduled {
            self.pages.clear();
            self.chat_id = Some(thread);
        }
        self.pending.insert(id);
        self.pending.extend(&recipients);
        // Track the wait on this conversation, independently of bot-wide tool work.
        self.streaming.insert(thread, String::new());
        let (tx, rx) = async_channel::unbounded();
        cx.background_spawn(async move {
            let result = turn.run(|peer, kind, msg| {
                let _ = tx.try_send((peer, kind, msg.to_owned(), None, vec![]));
            });
            let _ = tx.try_send(match result {
                Ok((reply, cards)) => (None, "assistant", reply.text, reply.metrics, cards),
                Err(err) => (None, "error", err.to_string(), None, vec![]),
            });
        })
        .detach();
        cx.spawn(async move |view, cx| {
            while let Ok((peer, kind, text, metrics, cards)) = rx.recv().await {
                if view
                    .update(cx, |s, cx| {
                        if kind == "stream" {
                            s.streaming.entry(thread).or_default().push_str(&text);
                            if s.chat_id == Some(thread) {
                                cx.notify()
                            }
                            return;
                        }
                        if matches!(kind, "assistant" | "error") {
                            s.streaming.remove(&thread);
                        }
                        let stored = match (peer, kind) {
                            (Some(target), "dm" | "handoff") => {
                                s.db.dm(id, thread, target, kind, &text)
                            }
                            _ => {
                                s.db.append_cards(id, hosted, thread, kind, &text, &cards)
                                    .map(|key| {
                                        if let Some(label) = metrics.filter(|_| s.dev) {
                                            s.metrics.insert(key, label);
                                            if s.metrics.len() > 60 {
                                                s.metrics.pop_first();
                                            }
                                        }
                                    })
                            }
                        };
                        if let Err(e) = stored {
                            s.alert = Some(e.to_string());
                        }
                        if (s.bot().id == id || Some(s.bot().id) == peer)
                            && (matches!(kind, "assistant" | "error" | "handoff")
                                || s.panel == Some(Panel::Activity))
                        {
                            s.refresh(cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = view.update(cx, |s, cx| {
                s.streaming.remove(&thread);
                s.pending.remove(&id);
                for peer in recipients {
                    s.pending.remove(&peer);
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
    pub(super) fn inspect(&mut self, cx: &mut Context<Self>) {
        let id = self.bot().id;
        let Some(permit) = self.inspection() else {
            return;
        };
        if !self.pending.insert(id) {
            return;
        }
        self.tools.status = Some("Checking VM status…".into());
        let task = cx.background_spawn(async move { engine::inspect(permit) });
        cx.spawn(async move |view, cx| {
            let status = task.await.unwrap_or_else(|e| e.to_string());
            let _ = view.update(cx, |s, cx| {
                s.pending.remove(&id);
                s.tools.status = Some(status.clone());
                if let Err(e) = s.db.append(id, None, "event", &status) {
                    s.alert = Some(e.to_string());
                }
                s.refresh(cx)
            });
        })
        .detach();
        cx.notify();
    }
}
