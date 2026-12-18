//! The subject sheet: add, edit and delete a subject. Mirrors `src/components/subject-form.tsx`.
//!
//! Reached from the Attendance tab (the + and each row's pencil), from "New subject…" at the end of
//! the subject select in the homework, exam and class forms (the new subject is then picked in that
//! form, like the web form's `onCreated`), and from the empty Timetable.

use rune::{Cx, El, ScrollSpec, TextEdit, col, el, row, text, text_input};

use crate::manage::{CODE_MAX, SubjectDraft, clamp_target};
use crate::model::{DEFAULT_TARGET, SubjectColor};
use crate::ui::*;
use crate::{Color, State};

pub(crate) const COLORS: [(SubjectColor, &str); 8] = [
    (SubjectColor::Pine, "Pine"),
    (SubjectColor::Slate, "Slate"),
    (SubjectColor::Clay, "Clay"),
    (SubjectColor::Ink, "Ink"),
    (SubjectColor::Olive, "Olive"),
    (SubjectColor::Dusk, "Dusk"),
    (SubjectColor::Sea, "Sea"),
    (SubjectColor::Wine, "Wine"),
];

/// The form a new subject should be picked in once it exists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Then {
    Nothing,
    Homework,
    Exam,
    Period,
}

/// The sheet's draft: kept when dismissed, reset when another subject opens or after save/delete.
pub(crate) struct SubjectForm {
    /// `None` = new subject; `Some(id)` = editing.
    pub(crate) target: Option<String>,
    pub(crate) name: TextEdit,
    pub(crate) code: TextEdit,
    pub(crate) teacher: TextEdit,
    pub(crate) target_pct: TextEdit,
    pub(crate) color: SubjectColor,
    pub(crate) confirm_delete: bool,
    pub(crate) error: Option<String>,
    pub(crate) then: Then,
}

fn blank_form(target: Option<String>, s: &State, then: Then) -> SubjectForm {
    let sub = target.as_deref().and_then(|id| s.data.subject(id));
    SubjectForm {
        name: TextEdit::new(sub.map_or("", |x| x.name.as_str())),
        code: TextEdit::new(sub.map_or("", |x| x.course_code.as_str())),
        teacher: TextEdit::new(sub.map_or("", |x| x.teacher.as_str())),
        target_pct: TextEdit::new(&sub.map_or(DEFAULT_TARGET, |x| x.attendance_target).to_string()),
        color: sub.map_or(SubjectColor::Slate, |x| x.color),
        target,
        confirm_delete: false,
        error: None,
        then,
    }
}

impl State {
    pub(crate) fn open_subject_sheet(&mut self, target: Option<String>, then: Then) {
        self.toast = None;
        let keep = self.sform.as_ref().is_some_and(|f| f.target == target);
        if keep {
            if let Some(f) = &mut self.sform {
                f.then = then;
            }
        } else {
            self.sform = Some(blank_form(target, self, then));
        }
        self.subject_sheet = true;
    }

    pub(crate) fn close_subject_sheet(&mut self) {
        self.subject_sheet = false;
        if let Some(f) = &mut self.sform {
            f.confirm_delete = false;
        }
    }

    pub(crate) fn save_subject(&mut self) {
        let Some(f) = &mut self.sform else { return };
        let name = f.name.text.trim().to_string();
        if name.is_empty() {
            f.error = Some("Give the subject a name".into());
            return;
        }
        let current = f.target.as_deref().and_then(|id| self.data.subject(id)).map_or(DEFAULT_TARGET, |s| s.attendance_target);
        let draft = SubjectDraft {
            name,
            course_code: f.code.text.trim().chars().take(CODE_MAX).collect(),
            teacher: f.teacher.text.trim().to_string(),
            color: f.color,
            attendance_target: clamp_target(&f.target_pct.text, current),
        };
        let (target, then) = (f.target.clone(), f.then);
        match target {
            Some(id) => {
                self.data.update_subject(&id, draft);
                self.toast = Some("Subject updated".into());
            }
            None => {
                let now = self.stamp();
                let id = self.data.add_subject(draft, now);
                self.toast = Some("Subject added".into());
                self.pick_in_form(then, &id);
            }
        }
        self.sform = None;
        self.subject_sheet = false;
        self.recheck = true;
        self.persist();
    }

    /// The web form's `onCreated`: the new subject is selected in the form that asked for it.
    fn pick_in_form(&mut self, then: Then, id: &str) {
        match then {
            Then::Homework => {
                if let Some(f) = &mut self.form {
                    (f.subject_id, f.subject_open, f.error) = (id.to_string(), false, None);
                }
            }
            Then::Exam => {
                if let Some(f) = &mut self.eform {
                    (f.subject_id, f.subject_open, f.error) = (id.to_string(), false, None);
                }
            }
            Then::Period => {
                if let Some(f) = &mut self.pform {
                    (f.subject_id, f.subject_open, f.error) = (id.to_string(), false, None);
                }
            }
            Then::Nothing => {}
        }
    }

    pub(crate) fn delete_subject_pressed(&mut self) {
        let Some(f) = &mut self.sform else { return };
        let Some(id) = f.target.clone() else { return };
        if !f.confirm_delete {
            f.confirm_delete = true;
            return;
        }
        let now = self.stamp();
        self.data.delete_subject(&id, now);
        // Drafts, filters and open views may name the subject that just went.
        self.forget_open_views();
        self.sform = None;
        self.subject_sheet = false;
        self.toast = Some("Subject removed".into());
        self.recheck = true;
        self.persist();
    }
}

pub(crate) fn sheet(_s: &State, f: &SubjectForm, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let editing = f.target.is_some();

    let mut name = col().gap(4.0).w_full().child(field_frame(
        text_input(&f.name, body())
            .key("sname")
            .label("Name")
            .placeholder("Mathematics", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.sform.as_mut().expect("form while the sheet is open").name),
        false,
        p,
    ));
    if let Some(err) = &f.error {
        name = name.child(text(err.clone()).font(small()).color(p.danger).wrap());
    }
    let code = field_frame(
        text_input(&f.code, body())
            .key("scode")
            .label("Course code")
            .placeholder("Optional, e.g. CS101", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.sform.as_mut().expect("form while the sheet is open").code),
        false,
        p,
    );
    let teacher = field_frame(
        text_input(&f.teacher, body())
            .key("steacher")
            .label("Teacher")
            .placeholder("Optional", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.sform.as_mut().expect("form while the sheet is open").teacher),
        false,
        p,
    );
    let target = field_frame(
        text_input(&f.target_pct, body())
            .key("starget")
            .label("Attendance target %")
            .placeholder("75", p.muted)
            .single_line()
            .input_mode(rune::InputMode::Numeric)
            .on_edit(|s: &mut State| &mut s.sform.as_mut().expect("form while the sheet is open").target_pct),
        false,
        p,
    );

    let mut swatches = row().w_full().gap(4.0).flex_wrap();
    for (c, label) in COLORS {
        let on = f.color == c;
        swatches = swatches.child(
            el().key(format!("sc-{}", label.to_lowercase()))
                .role("button")
                .label(label)
                .checked(on)
                .focusable(true)
                .size(44.0, 44.0)
                .radius(12.0)
                .center()
                .border(2.0, if on { p.fg } else { Color::TRANSPARENT })
                .child({
                    // The chosen colour gets a ring around its tile and a tick on the dot, so the
                    // change can't be missed on a small screen.
                    let dot = el().size(if on { 30.0 } else { 24.0 }, if on { 30.0 } else { 24.0 }).radius(15.0).center().fill(subject_color(c, p.dark));
                    if on { dot.child(text("✓").font(label_style()).color(if p.dark { Color::srgb(0x14110d) } else { Color::srgb(0xffffff) })) } else { dot }
                })
                .on_press(move |s: &mut State| {
                    if let Some(f) = &mut s.sform {
                        f.color = c;
                    }
                }),
        );
    }

    let mut body_col = col()
        .key("ssheet-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .pb(24.0)
        .gap(8.0)
        .child(text("Colour-code classes so the timetable is scannable.").font(small()).color(p.muted).wrap())
        .child(field_label("Name", p))
        .child(name)
        .child(field_label("Course code", p))
        .child(code)
        .child(field_label("Teacher", p))
        .child(teacher)
        .child(field_label("Attendance target % (50–100)", p))
        .child(target)
        .child(text("This subject is flagged when attendance slips below the minimum.").font(small()).color(p.muted).wrap())
        .child(field_label("Colour", p))
        .child(swatches);
    if editing {
        let armed = f.confirm_delete;
        let caption = if armed { "Delete subject and its classes" } else { "Delete" };
        body_col = body_col.child(el().h(8.0)).child(
            el().key("sdelete")
                .role("button")
                .label(caption)
                .focusable(true)
                .w_full()
                .h(48.0)
                .radius(12.0)
                .center()
                .border(1.0, p.danger)
                .fill(if armed { p.danger } else { Color::TRANSPARENT })
                .child(text(caption).font(label_style()).color(if armed { p.bg } else { p.danger }))
                .on_press(|s: &mut State| s.delete_subject_pressed()),
        );
    }

    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("scancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.close_subject_sheet()))
        .child(
            button("ssave".into(), if editing { "Save" } else { "Add subject" }, true, p)
                .on_press(|s: &mut State| s.save_subject()),
        );

    let title = if editing { "Edit subject" } else { "New subject" };
    let panel = col()
        .key("subject-sheet")
        .role("dialog")
        .label(title)
        .w_full()
        .h(win_h * 0.85)
        .pb(bottom_pad)
        .fill(p.elevated)
        .radius(24.0)
        .child(el().w_full().h(56.0).px(20.0).center_y().child(text(title).font(heading(22.0)).color(p.fg)))
        .child(body_col)
        .child(footer)
        // Absorb taps on non-interactive parts of the panel so they don't reach the backdrop.
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.close_subject_sheet());

    el().key("subject-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_subject_sheet())
        .child(el().key("subject-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}
