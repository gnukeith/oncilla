use super::*;
use gpui_kit::component::input::{
    Backspace, Delete, Enter, Escape, IndentInline, MoveDown, MoveUp,
};
use std::ops::Range;

pub(super) fn description(source: &'static str) -> &'static str {
    let text = source
        .lines()
        .take(8)
        .find_map(|line| line.strip_prefix("description: "))
        .unwrap_or_default();
    text.split_once(". ")
        .map_or(text, |(sentence, _)| &text[..sentence.len() + 1])
}

pub(super) struct Picker {
    token: Range<usize>,
    matches: Vec<usize>,
    selected: usize,
    scroll: ScrollHandle,
}

impl Picker {
    fn from_text(text: &str, cursor: usize) -> Option<Self> {
        let (before, after) = text.split_at_checked(cursor)?;
        if !after.is_empty() && !after.starts_with(char::is_whitespace) {
            return None;
        }
        let token = before.rsplit(char::is_whitespace).next()?;
        let query = token.strip_prefix('/')?.to_ascii_lowercase();
        // Keep /dm, paths, URLs and ordinary slashes in the draft.
        let mut matches: Vec<_> = SKILLS
            .iter()
            .enumerate()
            .filter_map(|(ix, (name, _))| name.contains(&query).then_some(ix))
            .collect();
        if matches.is_empty() {
            return None;
        }
        matches.sort_by_key(|&ix| !SKILLS[ix].0.starts_with(&query));
        Some(Self {
            token: cursor - token.len()..cursor,
            matches,
            selected: 0,
            scroll: ScrollHandle::new(),
        })
    }
}

impl Oncilla {
    pub(super) fn draft_changed(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft.read(cx);
        let text = draft.value();
        // Space completes an exact leading command while the picker is open.
        // After Escape the same text can be used literally.
        if let Some(picker) = &self.picker
            && picker.token.start == 0
            && draft.cursor() == picker.token.end + 1
            && text.as_bytes().get(picker.token.end) == Some(&b' ')
            && let Some(&ix) = picker.matches.iter().find(|&&ix| {
                text.get(1..picker.token.end)
                    .is_some_and(|name| SKILLS[ix].0.eq_ignore_ascii_case(name))
            })
        {
            self.attach_skill(ix, 0..draft.cursor(), w, cx);
            return;
        }
        let picker = Picker::from_text(&text, draft.cursor());
        if self.picker.is_some() || picker.is_some() {
            self.menu = false;
            self.picker = picker;
            cx.notify();
        }
    }

    fn attach_skill(
        &mut self,
        ix: usize,
        token: Range<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker = None;
        self.skill = Some(ix);
        self.draft.update(cx, |input, cx| {
            input.set_selected_range(token, cx);
            input.replace("", w, cx);
            input.focus(w, cx);
        });
        cx.notify();
    }

    pub(super) fn pick_skill(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(picker) = self.picker.take() {
            self.attach_skill(picker.matches[picker.selected], picker.token, w, cx);
        }
    }

    fn navigate_skills(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.picker {
            let len = picker.matches.len();
            picker.selected = (picker.selected + if down { 1 } else { len - 1 }) % len;
            picker.scroll.scroll_to_item(picker.selected);
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn delete_skill(&mut self, cx: &mut Context<Self>) {
        let draft = self.draft.read(cx);
        if self.skill.is_some() && !draft.is_composing() && draft.selected_range() == (0..0) {
            self.skill = None;
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub(super) fn skill_keys(&self, d: Div, cx: &mut Context<Self>) -> Div {
        let d = d.when(self.skill.is_some(), |d| {
            d.capture_action(cx.listener(|s, _: &Backspace, _, cx| s.delete_skill(cx)))
                .capture_action(cx.listener(|s, _: &Delete, _, cx| s.delete_skill(cx)))
        });
        if self.picker.is_none() {
            return d;
        }

        d.capture_action(cx.listener(|s, _: &MoveDown, _, cx| s.navigate_skills(true, cx)))
            .capture_action(cx.listener(|s, _: &MoveUp, _, cx| s.navigate_skills(false, cx)))
            .capture_action(cx.listener(|s, e: &Enter, w, cx| {
                if !e.shift {
                    s.pick_skill(w, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|s, _: &IndentInline, w, cx| {
                s.pick_skill(w, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|s, _: &Escape, _, cx| {
                s.picker = None;
                cx.stop_propagation();
                cx.notify();
            }))
    }

    pub(super) fn skill_chip(&self, ix: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let name = SKILLS[ix].0;
        button("detach")
            .debug_selector(|| "composer-skill-chip".into())
            .group("skill-chip")
            .min_w_0()
            .max_w(relative(0.32))
            .px_1()
            .gap_1()
            .text_color(rgb(theme::SKILL))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .size(px(14.))
                    .child(
                        div()
                            .group_hover("skill-chip", |d| d.invisible())
                            .child(icon(I::Box, 14.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .invisible()
                            .group_hover("skill-chip", |d| d.visible())
                            .child(icon(I::X, 14.)),
                    ),
            )
            .child(div().min_w_0().truncate().child(name))
            .tooltip(move |w, cx| {
                component::tooltip::Tooltip::new(format!("Remove {name}")).build(w, cx)
            })
            .on_click(cx.listener(|s, _, w, cx| {
                s.skill = None;
                s.draft.update(cx, |draft, cx| draft.focus(w, cx));
                cx.notify();
            }))
    }

    pub(super) fn skill_picker(&self, picker: &Picker, cx: &mut Context<Self>) -> Div {
        col()
            .absolute()
            .bottom(relative(1.))
            .mb_2()
            .left_0()
            .right_0()
            .occlude()
            .bg(rgb(palette().tile))
            .border_1()
            .border_color(rgb(palette().line))
            .rounded_xl()
            .p_1()
            .child(
                row()
                    .px_3()
                    .h(px(32.))
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(rgb(palette().soft))
                    .child("Skills")
                    .child("↑ ↓  Navigate    ↵  Select    Esc  Close"),
            )
            .child(
                col()
                    .id("skill-picker")
                    .debug_selector(|| "skill-picker".into())
                    .track_scroll(&picker.scroll)
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .children(picker.matches.iter().enumerate().map(|(row, &ix)| {
                        let (name, source) = SKILLS[ix];
                        button(("slash-skill", ix))
                            .justify_start()
                            .h(px(40.))
                            .flex_shrink_0()
                            .gap_3()
                            .when(row == picker.selected, |d| {
                                d.bg(rgb(palette().line)).text_color(rgb(palette().accent))
                            })
                            .child(div().flex_shrink_0().w(px(208.)).child(format!("/{name}")))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(rgb(palette().soft))
                                    .child(description(source)),
                            )
                            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if let Some(picker) = s.picker.take() {
                                    s.attach_skill(ix, picker.token, w, cx);
                                }
                            }))
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    #[cfg(debug_assertions)]
    use super::Focusable;
    use super::{AppContext, Oncilla, Picker, SKILLS, Store, TestAppContext, base};

    #[test]
    fn slash_matches_only_a_standalone_skill_token() {
        assert_eq!(
            Picker::from_text("/", 1).unwrap().matches.len(),
            SKILLS.len()
        );
        let text = "Résumé /RESE";
        let picker = Picker::from_text(text, text.len()).unwrap();
        assert_eq!(&text[picker.token], "/RESE");
        assert_eq!(SKILLS[picker.matches[0]].0, "deep-research");
        for text in [
            "/dm",
            "/usr/bin",
            "https://example.org/",
            "a/b",
            "5/2",
            "/unknown",
        ] {
            assert!(Picker::from_text(text, text.len()).is_none(), "{text}");
        }
        assert!(Picker::from_text("/tdd", 2).is_none());
    }

    #[gpui_kit::test]
    fn delete_keys_remove_the_skill_only_at_the_start_of_the_draft(cx: &mut TestAppContext) {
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
        for key in ["delete", "backspace"] {
            for (text, selection, expected, attached) in [
                ("", 0..0, "", false),
                ("hello", 0..0, "hello", false),
                ("hello", 0..2, "llo", true),
                (
                    "hello",
                    1..1,
                    if key == "delete" { "hllo" } else { "ello" },
                    true,
                ),
            ] {
                cx.update(|w, cx| {
                    view.update(cx, |s, cx| {
                        s.skill = Some(0);
                        s.draft.update(cx, |draft, cx| {
                            draft.set_value(text, w, cx);
                            draft.set_selected_range(selection, cx);
                            draft.focus(w, cx);
                        });
                        cx.notify();
                    })
                });
                cx.run_until_parked();
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                cx.update(|_, cx| {
                    let s = view.read(cx);
                    assert_eq!(s.skill.is_some(), attached, "{key} on {text}");
                    assert_eq!(s.draft.read(cx).value().as_ref(), expected);
                });
            }
        }
    }

    #[cfg(debug_assertions)]
    #[gpui_kit::test]
    fn keyboard_picker_preserves_draft_without_submitting(cx: &mut TestAppContext) {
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
        cx.update(|w, cx| {
            view.read(cx)
                .draft
                .clone()
                .update(cx, |d, cx| d.focus(w, cx))
        });
        cx.run_until_parked();
        cx.simulate_input("Hello /");
        cx.run_until_parked();
        assert!(cx.debug_bounds("skill-picker").is_some());
        cx.simulate_keystrokes("down tab");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let app = view.read(cx);
            assert_eq!(app.skill, Some(1));
            assert_eq!(app.draft.read(cx).value().as_ref(), "Hello ");
        });
        cx.simulate_input("/deep");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let app = view.read(cx);
            assert_eq!(SKILLS[app.skill.unwrap()].0, "deep-research");
            assert_eq!(app.draft.read(cx).value().as_ref(), "Hello ");
            assert!(app.chat_id.is_none() && app.pending.is_empty());
        });
        cx.simulate_input("/td");
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let app = view.read(cx);
            assert!(app.picker.is_none());
            assert_eq!(app.draft.read(cx).value().as_ref(), "Hello /td");
            assert_eq!(SKILLS[app.skill.unwrap()].0, "deep-research");
        });
        let chip = cx.debug_bounds("composer-skill-chip").unwrap();
        let book = cx.debug_bounds("composer-skills").unwrap();
        assert_eq!(chip.center().y, book.center().y);
        assert!(chip.right() < book.left());
        cx.simulate_click(chip.center(), Default::default());
        cx.run_until_parked();
        cx.update(|w, cx| {
            let app = view.read(cx);
            assert!(app.skill.is_none());
            let draft = app.draft.read(cx);
            assert_eq!(draft.value().as_ref(), "Hello /td");
            assert!(draft.focus_handle(cx).is_focused(w));
        });
    }
}
