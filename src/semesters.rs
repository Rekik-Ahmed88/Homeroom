//! Settings: the Semester card (switch, add, rename, delete) and the two wipes at the bottom
//! ("Load sample week", "Start fresh"). Mirrors `settings/semester-section.tsx` and
//! `settings/danger-section.tsx`.
//!
//! Deviation from the web app: it asks for a *hold* on the two wipes; here the first tap arms the
//! button ("Tap again to …") and the second does it. Both can be undone (**Undo** in the Backup
//! card) until the app is closed.

use rune::{El, TextEdit, col, el, row, text, text_input};

use crate::ui::*;
use crate::{State, Color};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Danger {
    Sample,
    Fresh,
}

impl State {
    fn close_semester_edits(&mut self) {
        self.sem_rename = None;
        self.sem_confirm_remove = false;
    }

    /// Subjects of the semester we leave (or that changed) may be named by filters and half-open views.
    fn forget_subject_views(&mut self) {
        self.subject_filter = None;
        self.exam_subject = None;
        self.att_subject = None;
    }

    pub(crate) fn set_semester(&mut self, id: &str) {
        self.close_semester_edits();
        if self.data.active_semester_id == id || self.data.semester(id).is_none() {
            return;
        }
        self.data.active_semester_id = id.to_string();
        self.forget_subject_views();
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn add_semester_pressed(&mut self) {
        self.close_semester_edits();
        let now = self.stamp();
        self.data.add_semester(now);
        self.forget_subject_views();
        self.toast = Some("Semester added".into());
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn start_rename(&mut self) {
        let name = self.data.semester(&self.data.active_semester_id).map(|s| s.name.clone());
        if let Some(name) = name {
            self.sem_confirm_remove = false;
            self.sem_rename = Some(TextEdit::new(&name));
        }
    }

    pub(crate) fn commit_rename(&mut self) {
        let Some(draft) = self.sem_rename.take() else { return };
        let name = draft.text.trim().to_string();
        let id = self.data.active_semester_id.clone();
        let changed = self.data.semester(&id).is_some_and(|s| s.name != name);
        if !name.is_empty() && changed {
            self.data.rename_semester(&id, &name);
            self.persist();
        }
    }

    pub(crate) fn ask_remove_semester(&mut self) {
        if self.data.semesters.len() < 2 {
            return;
        }
        self.sem_rename = None;
        self.sem_confirm_remove = true;
    }

    pub(crate) fn remove_semester_pressed(&mut self) {
        self.sem_confirm_remove = false;
        let id = self.data.active_semester_id.clone();
        let now = self.stamp();
        if self.data.remove_semester(&id, now) {
            self.forget_open_views();
            self.toast = Some("Semester removed".into());
            self.recheck = true;
            self.persist();
        }
    }

    /// First press arms, second runs.
    pub(crate) fn danger_pressed(&mut self, which: Danger) {
        if self.danger_armed != Some(which) {
            self.danger_armed = Some(which);
            return;
        }
        self.danger_armed = None;
        let before = self.data.clone();
        let now = self.stamp();
        let (what, toast) = match which {
            Danger::Sample => {
                self.data.load_sample(self.today, now);
                ("sample week", "Sample week loaded")
            }
            Danger::Fresh => {
                self.data.start_fresh(now);
                ("start fresh", "All data cleared")
            }
        };
        self.undo = Some((what, before));
        self.forget_open_views();
        self.toast = Some(format!("{toast}. Undo is under Backup."));
        self.recheck = true;
        self.persist();
    }
}

fn small_button(key: &'static str, caption: &str, danger: bool, off: bool, p: &Pal) -> El {
    let tone = if off { p.subtle } else if danger { p.danger } else { p.fg };
    el().key(key)
        .role("button")
        .label(caption.to_string())
        .focusable(true)
        .h(40.0)
        .grow(1.0)
        .radius(12.0)
        .center()
        .border(1.0, if danger && !off { p.danger } else { p.border })
        .child(text(caption.to_string()).font(label_style()).color(tone))
}

/// The "Semester" card.
pub(crate) fn card(s: &State, p: &Pal) -> El {
    let mut chips = row().w_full().gap(8.0).flex_wrap();
    for sem in &s.data.semesters {
        let id = sem.id.clone();
        chips = chips.child(
            chip(format!("sem-{}", sem.id), &sem.name, sem.id == s.data.active_semester_id, p)
                .on_press(move |s: &mut State| s.set_semester(&id)),
        );
    }
    let only_one = s.data.semesters.len() < 2;
    let mut c = col()
        .key("semester-card")
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Semester").font(medium(16.0)).color(p.fg))
        .child(
            text("Each semester keeps its own subjects, timetable, homework, exams and attendance; every screen and reminder shows the selected one.")
                .font(small())
                .color(p.muted)
                .wrap(),
        )
        .child(chips)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(small_button("sem-add", "Add", false, false, p).on_press(|s: &mut State| s.add_semester_pressed()))
                .child(small_button("sem-rename", "Rename", false, false, p).on_press(|s: &mut State| s.start_rename()))
                .child(
                    small_button("sem-delete", "Delete", true, only_one, p).on_press(|s: &mut State| s.ask_remove_semester()),
                ),
        );
    if let Some(draft) = &s.sem_rename {
        c = c.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    col().grow(1.0).w(0.0).child(field_frame(
                        text_input(draft, body())
                            .key("sem-name")
                            .label("Semester name")
                            .placeholder("Semester name", p.muted)
                            .single_line()
                            .on_edit(|s: &mut State| match s.sem_rename.as_mut() {
                                Some(e) => e,
                                None => &mut s.sink,
                            }),
                        false,
                        p,
                    )),
                )
                .child(button("sem-name-save".into(), "Save", true, p).grow(0.0).px(16.0).on_press(|s: &mut State| s.commit_rename())),
        );
    } else if s.sem_confirm_remove {
        let name = s.data.semester(&s.data.active_semester_id).map_or("", |x| x.name.as_str());
        c = c
            .child(text(format!("Delete “{name}” and all of its data?")).key("sem-confirm").font(small()).color(p.danger).wrap())
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .child(button("sem-del-cancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.sem_confirm_remove = false))
                    .child(
                        el().key("sem-del-confirm")
                            .role("button")
                            .label("Delete semester")
                            .focusable(true)
                            .h(44.0)
                            .grow(1.0)
                            .radius(12.0)
                            .center()
                            .fill(p.danger)
                            .child(text("Delete").font(label_style()).color(p.bg))
                            .on_press(|s: &mut State| s.remove_semester_pressed()),
                    ),
            );
    }
    c
}

/// "Load sample week" and "Start fresh".
pub(crate) fn danger_card(s: &State, p: &Pal) -> El {
    let wipe = |key: &'static str, which: Danger, idle: &'static str, armed: &'static str, danger: bool| {
        let on = s.danger_armed == Some(which);
        let caption = if on { armed } else { idle };
        el().key(key)
            .role("button")
            .label(caption)
            .focusable(true)
            .w_full()
            .h(48.0)
            .radius(12.0)
            .center()
            .border(1.0, if danger { p.danger } else { p.border })
            .fill(if on && danger { p.danger } else { Color::TRANSPARENT })
            .child(text(caption).font(label_style()).color(if on && danger { p.bg } else if danger { p.danger } else { p.fg }))
            .on_press(move |s: &mut State| s.danger_pressed(which))
    };
    col()
        .key("danger-card")
        .w_full()
        .gap(10.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Reset").font(medium(16.0)).color(p.fg))
        .child(wipe("dg-sample", Danger::Sample, "Load sample week", "Tap again: replace this semester", false))
        .child(
            text("Replaces the semester on show with a sample week; other semesters are kept.").font(small()).color(p.muted).wrap(),
        )
        .child(wipe("dg-fresh", Danger::Fresh, "Start fresh", "Tap again: erase everything", true))
        .child(text("Erases everything on this device. You can undo it under Backup until you close the app.").font(small()).color(p.muted).wrap())
}
