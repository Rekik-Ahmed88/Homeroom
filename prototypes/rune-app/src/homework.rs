//! The Homework screen: list, cards and the add/edit sheet.
//! Mirrors `src/routes/homework.tsx`, `homework-card.tsx` and `homework-form.tsx`.

use rune::{Cx, El, ScrollSpec, TextEdit, col, el, row, spacer, text, text_input};

use crate::date::{Date, due_label};
use crate::model::{Data, Draft, Filter, Homework, Priority, sections};
use crate::ui::*;
use crate::{Color, State};


/// The sheet's form. Kept when the sheet is dismissed (back gesture, tap outside) and reset only when
/// a different entry is opened or after save/delete, like `HomeworkFormDrawer`.
pub(crate) struct Form {
    /// `None` = new entry; `Some(id)` = editing.
    pub(crate) target: Option<String>,
    pub(crate) title: TextEdit,
    pub(crate) notes: TextEdit,
    pub(crate) reminder: TextEdit,
    pub(crate) subject_id: String,
    pub(crate) due: Date,
    pub(crate) priority: Priority,
    pub(crate) subject_open: bool,
    pub(crate) confirm_delete: bool,
    pub(crate) error: Option<&'static str>,
}


pub(crate) fn blank_form(target: Option<String>, data: &Data, today: Date, default_subject: Option<&str>) -> Form {
    let hw = target.as_deref().and_then(|id| data.find(id));
    Form {
        subject_id: hw
            .map(|h| h.subject_id.clone())
            .or_else(|| default_subject.map(str::to_string))
            .or_else(|| data.subjects_in_scope().first().map(|s| s.id.clone()))
            .unwrap_or_default(),
        title: TextEdit::new(hw.map_or("", |h| h.title.as_str())),
        notes: TextEdit::new(hw.map_or("", |h| h.notes.as_str())),
        reminder: TextEdit::new(&hw.and_then(|h| h.reminder_days_before).map_or(String::new(), |d| d.to_string())),
        due: hw.and_then(Homework::due).unwrap_or(today),
        priority: hw.map_or(Priority::Medium, |h| h.priority),
        target,
        subject_open: false,
        confirm_delete: false,
        error: None,
    }
}


impl State {
    pub(crate) fn open_sheet(&mut self, target: Option<String>) {
        self.toast = None;
        let keep = self.form.as_ref().is_some_and(|f| f.target == target);
        if !keep {
            let default_subject = self.subject_filter.clone();
            self.form = Some(blank_form(target, &self.data, self.today, default_subject.as_deref()));
        }
        self.sheet_open = true;
    }

    /// Dismiss without discarding the draft.
    pub(crate) fn close_sheet(&mut self) {
        if self.subject_sheet {
            // The subject sheet is on top of this one: Back closes that first.
            return self.close_subject_sheet();
        }
        self.sheet_open = false;
        if let Some(f) = &mut self.form {
            f.subject_open = false;
            f.confirm_delete = false;
        }
    }

    pub(crate) fn save(&mut self) {
        let Some(f) = &mut self.form else { return };
        let title = f.title.text.trim().to_string();
        if title.is_empty() {
            f.error = Some("Add a title");
            return;
        }
        if f.subject_id.is_empty() || self.data.subject(&f.subject_id).is_none() {
            f.error = Some("Add a subject first");
            return;
        }
        let reminder = f.reminder.text.trim();
        let draft = Draft {
            subject_id: f.subject_id.clone(),
            title,
            notes: f.notes.text.trim().to_string(),
            due_date: f.due,
            priority: f.priority,
            reminder_days_before: (!reminder.is_empty()).then(|| reminder.parse::<u32>().unwrap_or(0).min(30)),
        };
        let target = f.target.clone();
        match target {
            Some(id) => {
                self.data.update(&id, draft);
                self.toast = Some("Homework updated".into());
            }
            None => {
                let now = self.stamp();
                self.data.add(draft, now);
                self.toast = Some("Homework added".into());
            }
        }
        self.form = None;
        self.sheet_open = false;
        self.persist();
    }

    /// First press arms it ("Confirm delete"), second deletes: `ConfirmDeleteButton` in the web app.
    pub(crate) fn delete_pressed(&mut self) {
        let Some(f) = &mut self.form else { return };
        let Some(id) = f.target.clone() else { return };
        if !f.confirm_delete {
            f.confirm_delete = true;
            return;
        }
        let now = self.stamp();
        self.data.delete(&id, now);
        self.form = None;
        self.sheet_open = false;
        self.toast = Some("Homework deleted".into());
        self.persist();
    }

    pub(crate) fn toggle(&mut self, id: &str) {
        self.toast = None;
        self.data.toggle(id);
        self.persist();
    }
}

// ---------------------------------------------------------------- list

pub(crate) fn card(h: &Homework, s: &State, p: &Pal) -> El {
    let subject = s.data.subject(&h.subject_id);
    let overdue = !h.done && h.due().is_some_and(|d| d < s.today);
    let tone = if overdue { p.danger } else { priority_tone(h.priority, p) };
    let due_text = h.due().map_or_else(|| h.due_date.clone(), |d| due_label(d, s.today));

    let id = h.id.clone();
    let check = el()
        .key(format!("check-{}", h.id))
        .role("checkbox")
        .label(if h.done { "Mark as not done" } else { "Mark as done" })
        .checked(h.done)
        .focusable(true)
        .size(44.0, 44.0)
        .center()
        .child(
            el().size(24.0, 24.0)
                .radius(6.0)
                .center()
                .fill(if h.done { p.primary } else { p.elevated })
                .border(if h.done { 0.0 } else { 1.5 }, p.border)
                .child(if h.done { crate::icons::icon_weight("check", 16.0, 2.6).color(p.primary_fg) } else { el().size(16.0, 16.0) }),
        )
        .on_press(move |s: &mut State| s.toggle(&id));

    let mut meta = row().gap(8.0).center_y().flex_wrap();
    if let Some(sub) = subject {
        meta = meta.child(
            row()
                .gap(6.0)
                .center_y()
                .child(el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)))
                .child(text(sub.name.clone()).font(medium(13.0)).color(p.fg)),
        );
    }
    meta = meta.child(badge(due_text, tone));

    let mut title = text(h.title.clone()).font(medium(16.0)).color(if h.done { p.muted } else { p.fg }).wrap();
    if h.done {
        title = title.strike(0, h.title.len(), Some(p.muted));
    }
    let mut details = col().gap(4.0).grow(1.0).shrink().min_w(0.0).py(10.0).child(title).child(meta);
    if !h.notes.is_empty() {
        details = details.child(text(h.notes.clone()).font(small()).color(p.muted).wrap().max_lines(2));
    }
    let id = h.id.clone();
    let details = details
        .key(format!("open-{}", h.id))
        .role("button")
        .label(format!("Open {}", h.title))
        .focusable(true)
        .on_press(move |s: &mut State| s.open_sheet(Some(id.clone())));

    let bell_on = s.data.settings.reminders_enabled && h.reminder_days_before.is_some();
    let id = h.id.clone();
    let bell = el()
        .key(format!("bell-{}", h.id))
        .role("button")
        .label(if bell_on { "Reminders on" } else { "Reminders off" })
        .checked(bell_on)
        .focusable(true)
        .size(44.0, 44.0)
        .center()
        .child(
            el().size(28.0, 28.0)
                .radius(14.0)
                .center()
                .fill(if bell_on { p.primary } else { Color::TRANSPARENT })
                .border(if bell_on { 0.0 } else { 1.0 }, p.border)
                .child(crate::icons::icon(if bell_on { "bell" } else { "bell-off" }, 16.0).color(if bell_on { p.primary_fg } else if s.data.settings.reminders_enabled { p.muted } else { p.subtle })),
        )
        .on_press(move |s: &mut State| s.toggle_item_reminder(&id));

    row()
        .key(format!("card-{}", h.id))
        .w_full()
        .gap(2.0)
        .pl(2.0)
        .pr(12.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(check)
        .child(details)
        .child(bell)
}

pub(crate) fn list(s: &State, p: &Pal) -> El {
    let secs = sections(&s.data, s.filter, s.subject_filter.as_deref(), s.today);
    let mut c = col()
        .key("list")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(20.0)
        .pb(p.clear + 16.0);
    if secs.is_empty() {
        let (title, body_text) = if s.filter == Filter::Done {
            ("Nothing completed yet", "Tick a task off and it lands here.")
        } else {
            ("No homework", "Capture an assignment the moment it’s set.")
        };
        let mut empty = col()
            .key("empty")
            .w_full()
            .gap(8.0)
            .py(40.0)
            .items_center()
            .child(text(title).font(heading(22.0)).color(p.fg))
            .child(text(body_text).font(body()).color(p.muted));
        if s.filter == Filter::Open {
            empty = empty.child(el().h(8.0)).child(
                button("empty-add".into(), "Add homework", true, p)
                    .grow(0.0)
                    .px(20.0)
                    .on_press(|s: &mut State| s.open_sheet(None)),
            );
        }
        return c.child(empty);
    }
    for (section, items) in secs {
        let mut group = col().gap(8.0).w_full().child(
            row()
                .gap(8.0)
                .child(text(section.title().to_uppercase()).font(label_style()).color(p.subtle))
                .child(text(items.len().to_string()).font(label_style()).color(p.subtle)),
        );
        for h in items {
            group = group.child(rise_at(card(h, s, p), 0));
        }
        c = c.child(group);
    }
    c
}

// ---------------------------------------------------------------- sheet

pub(crate) fn sheet(s: &State, f: &Form, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    // Footer rides above the keyboard (Rune keeps keyboard and system-bar insets separate).
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let editing = f.target.is_some();

    let mut title = col().gap(4.0).w_full().child(field_frame(
        text_input(&f.title, body())
            .key("title")
            .label("Title")
            .placeholder("Essay, worksheet, lab write-up", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").title),
        false,
        p,
    ));
    if let Some(err) = f.error {
        title = title.child(text(err).font(small()).color(p.danger));
    }

    let subject = subject_select(
        &s.data,
        &f.subject_id,
        f.subject_open,
        p,
        |s: &mut State| {
            if let Some(f) = &mut s.form {
                f.subject_open = !f.subject_open;
            }
        },
        |s: &mut State, id: &str| {
            if let Some(f) = &mut s.form {
                f.subject_id = id.to_string();
                f.subject_open = false;
                f.error = None;
            }
        },
        crate::subjects::Then::Homework,
    );

    // Due date: step by day, or jump.
    let step = |key: &'static str, caption: &'static str, delta: i64| {
        el().key(key)
            .role("button")
            .label(if delta < 0 { "Previous day" } else { "Next day" })
            .focusable(true)
            .size(44.0, 44.0)
            .radius(12.0)
            .center()
            .fill(p.bg)
            .border(1.0, p.border)
            .child({
                let _ = caption;
                crate::icons::icon(if delta < 0 { "chevron-left" } else { "chevron-right" }, 20.0).color(p.fg)
            })
            .on_press(move |s: &mut State| {
                if let Some(f) = &mut s.form {
                    f.due = f.due.add_days(delta);
                }
            })
    };
    let today = s.today;
    let jump = |key: &'static str, caption: &'static str, offset: i64| {
        chip(key.into(), caption, false, p).on_press(move |s: &mut State| {
            let t = s.today;
            if let Some(f) = &mut s.form {
                f.due = t.add_days(offset);
            }
        })
    };
    let due = col()
        .gap(8.0)
        .w_full()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(step("due-prev", "‹", -1))
                .child(
                    el().key("due")
                        .role("status")
                        .label("Due date")
                        .grow(1.0)
                        .h(44.0)
                        .center()
                        .child(text(f.due.long()).font(body()).color(p.fg)),
                )
                .child(step("due-next", "›", 1)),
        )
        .child(
            row()
                .gap(8.0)
                .child(jump("due-today", "Today", 0))
                .child(jump("due-tomorrow", "Tomorrow", 1))
                .child(jump("due-week", "Next week", 7)),
        )
        .child(text(due_label(f.due, today)).font(small()).color(p.muted));

    let mut prio = row().w_full().gap(8.0);
    for (i, (pr, name)) in [(Priority::Low, "Low"), (Priority::Medium, "Medium"), (Priority::High, "High")]
        .into_iter()
        .enumerate()
    {
        let on = f.priority == pr;
        prio = prio.child(
            el().key(format!("prio-{i}"))
                .role("button")
                .label(name)
                .focusable(true)
                .grow(1.0)
                .h(44.0)
                .radius(12.0)
                .center()
                .fill(if on { p.primary } else { p.bg })
                .border(1.0, p.border)
                .child(text(name).font(body()).color(if on { p.primary_fg } else { p.fg }))
                .on_press(move |s: &mut State| {
                    if let Some(f) = &mut s.form {
                        f.priority = pr;
                    }
                }),
        );
    }

    let notes = field_frame(
        text_input(&f.notes, body())
            .key("notes")
            .label("Notes")
            .placeholder("Pages, questions, reminders", p.muted)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").notes),
        true,
        p,
    );

    let reminder = field_frame(
        text_input(&f.reminder, body())
            .key("reminder")
            .label("Remind me, days before")
            .placeholder("Off", p.muted)
            .single_line()
            .input_mode(rune::InputMode::Numeric)
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").reminder),
        false,
        p,
    );

    let mut body_col = col()
        .key("sheet-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .pb(24.0)
        .gap(8.0)
        .child(field_label("Title", p))
        .child(title)
        .child(field_label("Subject", p))
        .child(subject)
        .child(field_label("Due", p))
        .child(due)
        .child(field_label("Priority", p))
        .child(prio)
        .child(field_label("Notes", p))
        .child(notes)
        .child(field_label("Remind me (days before, blank = off)", p))
        .child(reminder);
    if editing {
        let armed = f.confirm_delete;
        body_col = body_col.child(el().h(8.0)).child(
            el().key("delete")
                .role("button")
                .label(if armed { "Confirm delete" } else { "Delete" })
                .focusable(true)
                .w_full()
                .h(48.0)
                .radius(12.0)
                .center()
                .border(1.0, p.danger)
                .fill(if armed { p.danger } else { Color::TRANSPARENT })
                .child(
                    text(if armed { "Confirm delete" } else { "Delete" })
                        .font(label_style())
                        .color(if armed { p.bg } else { p.danger }),
                )
                .on_press(|s: &mut State| s.delete_pressed()),
        );
    }

    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("cancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.close_sheet()))
        .child(
            button("save".into(), if editing { "Save" } else { "Add homework" }, true, p)
                .on_press(|s: &mut State| s.save()),
        );

    let panel = col()
        .key("sheet")
        .role("dialog")
        .label(if editing { "Edit homework" } else { "New homework" })
        .w_full()
        .h(win_h * 0.85)
        .pb(bottom_pad)
        .fill(p.elevated)
        .radius(24.0)
        .child(
            el().w_full()
                .h(56.0)
                .px(20.0)
                .center_y()
                .child(text(if editing { "Edit homework" } else { "New homework" }).font(heading(22.0)).color(p.fg)),
        )
        .child(body_col)
        .child(footer)
        // Absorb taps on non-interactive parts of the panel so they don't reach the backdrop.
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.close_sheet());

    el().key("backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_sheet())
        .child(el().key("sheet-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}


/// The whole Homework tab: header, filters and the list.
pub(crate) fn screen(s: &State, p: &Pal) -> El {
    let add = el()
        .key("add")
        .role("button")
        .label("Add homework")
        .focusable(true)
        .size(44.0, 44.0)
        .radius(22.0)
        .center()
        .fill(p.primary)
        .child(crate::icons::icon("plus", 24.0).color(p.primary_fg))
        .on_press(|s: &mut State| s.open_sheet(None));

    let header = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(text("Homework").font(heading(32.0)).color(p.fg))
                .child(text(format!("{} open", s.data.open_count())).font(body()).color(p.muted)),
        )
        .child(spacer())
        .child(add);

    let mut tabs = row().w_full().gap(4.0).px(4.0).py(4.0).radius(12.0).fill(p.surface);
    for (f, name) in [(Filter::Open, "Open"), (Filter::All, "All"), (Filter::Done, "Done")] {
        let on = s.filter == f;
        tabs = tabs.child(
            el().key(format!("tab-{name}"))
                .role("tab")
                .label(name)
                .focusable(true)
                .grow(1.0)
                .h(36.0)
                .radius(8.0)
                .center()
                .fill(if on { p.elevated } else { Color::TRANSPARENT })
                .child(text(name).font(label_style()).color(if on { p.fg } else { p.muted }))
                .on_press(move |s: &mut State| {
                    s.toast = None;
                    s.filter = f;
                }),
        );
    }

    let mut chips = row().w_full().gap(8.0).flex_wrap();
    if s.data.subjects_in_scope().len() > 1 {
        chips = chips.child(
            chip("sub-all".into(), "All subjects", s.subject_filter.is_none(), p)
                .on_press(|s: &mut State| s.subject_filter = None),
        );
        for sub in s.data.subjects_in_scope() {
            let id = sub.id.clone();
            chips = chips.child(
                chip(format!("sub-{}", sub.id), &sub.name, s.subject_filter.as_deref() == Some(sub.id.as_str()), p)
                    .on_press(move |s: &mut State| s.subject_filter = Some(id.clone())),
            );
        }
    }

    col()
        .key("homework-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(20.0)
        .pt(4.0)
        .gap(16.0)
        .child(rise_at(header, 0))
        .child(rise_at(tabs, 1))
        .child(rise_at(chips, 1))
        .child(list(s, p))
}
