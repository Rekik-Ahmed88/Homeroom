//! The Exams screen: list, cards and the add/edit sheet.
//! Mirrors `src/routes/exams.tsx`, `exam-card.tsx` and `exam-form.tsx`.

use rune::{Cx, El, ScrollSpec, TextEdit, col, el, row, spacer, text, text_input};

use crate::date::{Date, due_label};
use crate::model::{Exam, ExamDraft};
use crate::study::{exam_average, group_exams};
use crate::ui::*;
use crate::{Color, State};

/// The sheet's draft: kept when dismissed, reset when another entry opens or after save/delete.
pub(crate) struct ExamForm {
    /// `None` = new exam; `Some(id)` = editing.
    pub(crate) target: Option<String>,
    pub(crate) title: TextEdit,
    pub(crate) notes: TextEdit,
    pub(crate) score: TextEdit,
    pub(crate) total: TextEdit,
    pub(crate) reminder: TextEdit,
    pub(crate) subject_id: String,
    pub(crate) date: Date,
    pub(crate) subject_open: bool,
    pub(crate) confirm_delete: bool,
    pub(crate) error: Option<String>,
}

/// `${n}` the way JavaScript prints a number: no ".0" on whole numbers.
pub(crate) fn num(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

fn parse_num(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite())
}

/// "Awaiting grade" once the date has passed, else the usual due wording.
pub(crate) fn exam_date_label(date: Date, today: Date) -> String {
    if date < today { "Awaiting grade".into() } else { due_label(date, today) }
}

fn blank_form(target: Option<String>, s: &State, default_subject: Option<&str>) -> ExamForm {
    let ex = target.as_deref().and_then(|id| s.data.find_exam(id));
    // A new exam starts with the category default days, like the web form.
    let reminder = match ex {
        Some(e) => e.reminder_days_before,
        None => s.data.settings.exam_reminder_days,
    };
    ExamForm {
        subject_id: ex
            .map(|e| e.subject_id.clone())
            .or_else(|| default_subject.map(str::to_string))
            .or_else(|| s.data.subjects_in_scope().first().map(|x| x.id.clone()))
            .unwrap_or_default(),
        title: TextEdit::new(ex.map_or("", |e| e.title.as_str())),
        notes: TextEdit::new(ex.map_or("", |e| e.notes.as_str())),
        score: TextEdit::new(&ex.and_then(|e| e.score).map_or(String::new(), num)),
        total: TextEdit::new(&num(ex.map_or(100.0, |e| e.total))),
        reminder: TextEdit::new(&reminder.map_or(String::new(), |d| d.to_string())),
        date: ex.and_then(Exam::day).unwrap_or(s.today),
        target,
        subject_open: false,
        confirm_delete: false,
        error: None,
    }
}

impl State {
    pub(crate) fn open_exam_sheet(&mut self, target: Option<String>) {
        self.toast = None;
        let keep = self.eform.as_ref().is_some_and(|f| f.target == target);
        if !keep {
            let default_subject = self.exam_subject.clone();
            self.eform = Some(blank_form(target, self, default_subject.as_deref()));
        }
        self.exam_sheet = true;
    }

    pub(crate) fn close_exam_sheet(&mut self) {
        if self.subject_sheet {
            return self.close_subject_sheet();
        }
        self.exam_sheet = false;
        if let Some(f) = &mut self.eform {
            f.subject_open = false;
            f.confirm_delete = false;
        }
    }

    pub(crate) fn save_exam(&mut self) {
        let Some(f) = &mut self.eform else { return };
        let title = f.title.text.trim().to_string();
        if title.is_empty() {
            f.error = Some("Add a title".into());
            return;
        }
        if f.subject_id.is_empty() || self.data.subject(&f.subject_id).is_none() {
            f.error = Some("Add a subject first".into());
            return;
        }
        let total = match parse_num(&f.total.text) {
            Some(t) if t > 0.0 => t,
            _ => {
                f.error = Some("Total must be above zero".into());
                return;
            }
        };
        let score = if f.score.text.trim().is_empty() {
            None
        } else {
            match parse_num(&f.score.text) {
                Some(n) if (0.0..=total).contains(&n) => Some(n),
                _ => {
                    f.error = Some(format!("Score must be between 0 and {}", num(total)));
                    return;
                }
            }
        };
        let reminder = f.reminder.text.trim();
        let draft = ExamDraft {
            subject_id: f.subject_id.clone(),
            title,
            notes: f.notes.text.trim().to_string(),
            date: f.date,
            score,
            total,
            reminder_days_before: (!reminder.is_empty()).then(|| reminder.parse::<u32>().unwrap_or(0).min(30)),
        };
        let target = f.target.clone();
        match target {
            Some(id) => {
                self.data.update_exam(&id, draft);
                self.toast = Some("Exam updated".into());
            }
            None => {
                let now = self.stamp();
                self.data.add_exam(draft, now);
                self.toast = Some("Exam added".into());
            }
        }
        self.eform = None;
        self.exam_sheet = false;
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn delete_exam_pressed(&mut self) {
        let Some(f) = &mut self.eform else { return };
        let Some(id) = f.target.clone() else { return };
        if !f.confirm_delete {
            f.confirm_delete = true;
            return;
        }
        let now = self.stamp();
        self.data.delete_exam(&id, now);
        self.eform = None;
        self.exam_sheet = false;
        self.toast = Some("Exam deleted".into());
        self.persist();
    }

    pub(crate) fn toggle_exam_reminder(&mut self, id: &str) {
        self.toast = None;
        if !self.data.settings.reminders_enabled {
            self.toast = Some("Reminders are off — turn them on in Settings".into());
            return;
        }
        let on = self.data.find_exam(id).is_some_and(|e| e.reminder_days_before.is_none());
        self.data.set_exam_reminder(id, on);
        if on {
            self.ask_for_notifications();
            self.recheck = true;
        }
        self.persist();
    }
}

// ---------------------------------------------------------------- list

fn grade_tone(percent: u32, p: &Pal) -> Color {
    if percent >= 70 {
        p.success
    } else if percent >= 50 {
        p.warn
    } else {
        p.danger
    }
}

pub(crate) fn card(e: &Exam, s: &State, p: &Pal) -> El {
    let subject = s.data.subject(&e.subject_id);
    let percent = e.percent();
    let date = e.day();

    let (day, month) = date.map_or((String::new(), String::new()), |d| {
        (d.day_of_month().to_string(), d.short().split(' ').nth(1).unwrap_or("").to_string())
    });
    let date_block = col()
        .w(48.0)
        .py(10.0)
        .pl(14.0)
        .child(text(day).font(medium(16.0)).color(p.fg))
        .child(text(month).font(small()).color(p.subtle));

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
    meta = meta.child(match percent {
        Some(pc) => badge(format!("{pc}%"), grade_tone(pc, p)),
        None => badge(date.map_or(e.date.clone(), |d| exam_date_label(d, s.today)), p.muted),
    });

    let mut details = col().gap(4.0).grow(1.0).shrink().min_w(0.0).py(10.0).child(
        text(e.title.clone()).font(medium(16.0)).color(p.fg).wrap(),
    ).child(meta);
    if !e.notes.is_empty() {
        details = details.child(text(e.notes.clone()).font(small()).color(p.muted).wrap().max_lines(2));
    }
    if let (Some(score), Some(d)) = (e.score, date) {
        details = details.child(
            text(format!("{} of {} · {}", num(score), num(e.total), d.long())).font(small()).color(p.subtle),
        );
    }
    let id = e.id.clone();
    let details = details
        .key(format!("open-{}", e.id))
        .role("button")
        .label(format!("Open {}", e.title))
        .focusable(true)
        .on_press(move |s: &mut State| s.open_exam_sheet(Some(id.clone())));

    let bell_on = s.data.settings.reminders_enabled && e.reminder_days_before.is_some();
    let id = e.id.clone();
    let bell = el()
        .key(format!("bell-{}", e.id))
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
        .on_press(move |s: &mut State| s.toggle_exam_reminder(&id));

    row()
        .key(format!("card-{}", e.id))
        .w_full()
        .gap(2.0)
        .pr(12.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(date_block)
        .child(details)
        .child(bell)
}

fn list(s: &State, p: &Pal, visible: &[&Exam]) -> El {
    let mut c = col()
        .key("exam-list")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(20.0)
        .pb(p.clear + 16.0);
    if visible.is_empty() {
        return c.child(
            col()
                .key("exam-empty")
                .w_full()
                .gap(8.0)
                .py(40.0)
                .items_center()
                .child(text("No exams yet").font(heading(22.0)).color(p.fg))
                .child(text("Log an upcoming exam, then add the grade when it lands.").font(body()).color(p.muted).wrap())
                .child(el().h(8.0))
                .child(
                    button("exam-empty-add".into(), "Add exam", true, p)
                        .grow(0.0)
                        .px(20.0)
                        .on_press(|s: &mut State| s.open_exam_sheet(None)),
                ),
        );
    }
    let (upcoming, graded) = group_exams(visible);
    for (title, items) in [("Upcoming", upcoming), ("Graded", graded)] {
        if items.is_empty() {
            continue;
        }
        let mut group = col().gap(8.0).w_full().child(
            row()
                .gap(8.0)
                .child(text(title.to_uppercase()).font(label_style()).color(p.subtle))
                .child(text(items.len().to_string()).font(label_style()).color(p.subtle)),
        );
        for e in items {
            group = group.child(rise_at(card(e, s, p), 0));
        }
        c = c.child(group);
    }
    c
}

// ---------------------------------------------------------------- sheet

pub(crate) fn sheet(s: &State, f: &ExamForm, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let editing = f.target.is_some();

    let mut title = col().gap(4.0).w_full().child(field_frame(
        text_input(&f.title, body())
            .key("etitle")
            .label("Title")
            .placeholder("Midterm, quiz, final", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.eform.as_mut().expect("form while the sheet is open").title),
        false,
        p,
    ));
    if let Some(err) = &f.error {
        title = title.child(text(err.clone()).font(small()).color(p.danger).wrap());
    }

    let subject = subject_select(
        &s.data,
        &f.subject_id,
        f.subject_open,
        p,
        |s: &mut State| {
            if let Some(f) = &mut s.eform {
                f.subject_open = !f.subject_open;
            }
        },
        |s: &mut State, id: &str| {
            if let Some(f) = &mut s.eform {
                f.subject_id = id.to_string();
                f.subject_open = false;
                f.error = None;
            }
        },
        crate::subjects::Then::Exam,
    );

    let date = date_picker(
        "edate",
        "Exam date",
        f.date,
        exam_date_label(f.date, s.today),
        p,
        |s: &mut State, delta| {
            if let Some(f) = &mut s.eform {
                f.date = f.date.add_days(delta);
            }
        },
        |s: &mut State, offset| {
            let t = s.today;
            if let Some(f) = &mut s.eform {
                f.date = t.add_days(offset);
            }
        },
    );

    let number = |key: &'static str, label: &'static str, placeholder: &'static str, value: &TextEdit, edit: fn(&mut State) -> &mut TextEdit| {
        col().grow(1.0).w(0.0).gap(6.0).child(field_label(label, p)).child(field_frame(
            text_input(value, body())
            .key(key)
            .label(label)
            .placeholder(placeholder, p.muted)
            .single_line()
            .input_mode(rune::InputMode::Decimal)
            .on_edit(edit),
            false,
            p,
        ))
    };

    let notes = field_frame(
        text_input(&f.notes, body())
            .key("enotes")
            .label("Notes")
            .placeholder("Topics covered, things to revise", p.muted)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.eform.as_mut().expect("form while the sheet is open").notes),
        true,
        p,
    );
    let reminder = field_frame(
        text_input(&f.reminder, body())
            .key("ereminder")
            .label("Remind me, days before")
            .placeholder("Off", p.muted)
            .single_line()
            .input_mode(rune::InputMode::Numeric)
            .on_edit(|s: &mut State| &mut s.eform.as_mut().expect("form while the sheet is open").reminder),
        false,
        p,
    );

    let mut body_col = col()
        .key("esheet-scroll")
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
        .child(field_label("Date", p))
        .child(date)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(number("escore", "Score", "Optional", &f.score, |s: &mut State| {
                    &mut s.eform.as_mut().expect("form while the sheet is open").score
                }))
                .child(number("etotal", "Out of", "100", &f.total, |s: &mut State| {
                    &mut s.eform.as_mut().expect("form while the sheet is open").total
                })),
        )
        .child(field_label("Notes", p))
        .child(notes)
        .child(field_label("Remind me (days before, blank = off)", p))
        .child(reminder);
    if editing {
        let armed = f.confirm_delete;
        body_col = body_col.child(el().h(8.0)).child(
            el().key("edelete")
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
                .on_press(|s: &mut State| s.delete_exam_pressed()),
        );
    }

    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("ecancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.close_exam_sheet()))
        .child(
            button("esave".into(), if editing { "Save" } else { "Add exam" }, true, p)
                .on_press(|s: &mut State| s.save_exam()),
        );

    let heading_text = if editing { "Edit exam" } else { "New exam" };
    let panel = col()
        .key("esheet")
        .role("dialog")
        .label(heading_text)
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
                .child(text(heading_text).font(heading(22.0)).color(p.fg)),
        )
        .child(body_col)
        .child(footer)
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.close_exam_sheet());

    el().key("ebackdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_exam_sheet())
        .child(el().key("esheet-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}

// ---------------------------------------------------------------- screen

pub(crate) fn screen(s: &State, p: &Pal) -> El {
    let visible: Vec<&Exam> =
        s.data.exams_in_scope().into_iter().filter(|e| s.exam_subject.as_deref().is_none_or(|id| e.subject_id == id)).collect();
    let (_, graded) = group_exams(&visible);
    let subtitle = match exam_average(&visible) {
        None => "No grades yet".to_string(),
        Some(avg) => format!("{avg}% average · {} graded", graded.len()),
    };

    let add = el()
        .key("exam-add")
        .role("button")
        .label("Add exam")
        .focusable(true)
        .size(44.0, 44.0)
        .radius(22.0)
        .center()
        .fill(p.primary)
        .child(crate::icons::icon("plus", 24.0).color(p.primary_fg))
        .on_press(|s: &mut State| s.open_exam_sheet(None));

    let header = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(text("Exams").font(heading(32.0)).color(p.fg))
                .child(text(subtitle).key("exam-subtitle").font(body()).color(p.muted)),
        )
        .child(spacer())
        .child(add);

    let mut chips = row().w_full().gap(8.0).flex_wrap();
    if s.data.subjects_in_scope().len() > 1 {
        chips = chips.child(
            chip("esub-all".into(), "All subjects", s.exam_subject.is_none(), p)
                .on_press(|s: &mut State| s.exam_subject = None),
        );
        for sub in s.data.subjects_in_scope() {
            let id = sub.id.clone();
            chips = chips.child(
                chip(format!("esub-{}", sub.id), &sub.name, s.exam_subject.as_deref() == Some(sub.id.as_str()), p)
                    .on_press(move |s: &mut State| s.exam_subject = Some(id.clone())),
            );
        }
    }

    col()
        .key("exams-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(20.0)
        .pt(4.0)
        .gap(16.0)
        .child(rise_at(header, 0))
        .child(rise_at(chips, 1))
        .child(list(s, p, &visible))
}
