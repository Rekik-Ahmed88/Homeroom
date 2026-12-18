//! The Today tab: a port of `src/routes/index.tsx`. The numbers on it are computed here, as pure
//! functions, so they can be tested without a window; the view at the bottom only lays them out.

use rune::{ScrollSpec, col, el, row, spacer, text};

use crate::date::Date;
use crate::model::{AttendanceStatus, Data, Exam, Filter, Homework, Period, Section, sections};
use crate::study::{group_exams, remaining_skips, stats};
use crate::ui::*;
use crate::{El, State, Tab};

/// How many homework items and exams the tab shows (`slice(0, 4)` and `slice(0, 3)` on the web).
pub const HOMEWORK_SHOWN: usize = 4;
pub const EXAMS_SHOWN: usize = 3;

/// `greeting()`: by the hour of the day.
pub fn greeting(now_min: u32) -> &'static str {
    match now_min / 60 {
        0..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Summary {
    /// Overall attendance percentage (late counts as present, excused ignored).
    pub percent: Option<u32>,
    /// The sum of the skips each subject can still afford against its own target; `None` when no
    /// subject has marks yet.
    pub skips: Option<u32>,
    pub overdue: usize,
    pub due_today: usize,
    pub classes: usize,
    /// Subjects whose attendance is under their own target.
    pub below_target: usize,
}

/// The three stat cards and the red attendance banner.
pub fn summary(data: &Data, today: Date) -> Summary {
    let marks = data.attendance_in_scope();
    let subjects = data.subjects_in_scope();
    let budget: Vec<u32> = subjects
        .iter()
        .filter_map(|s| remaining_skips(&stats(marks.iter().copied(), Some(&s.id)), s.attendance_target))
        .collect();
    let groups = sections(data, Filter::Open, None, today);
    let count = |which: Section| groups.iter().find(|(s, _)| *s == which).map_or(0, |(_, v)| v.len());
    Summary {
        percent: stats(marks.iter().copied(), None).percent,
        skips: if budget.is_empty() { None } else { Some(budget.iter().sum()) },
        overdue: count(Section::Overdue),
        due_today: count(Section::Today),
        classes: data.periods_for_day(today.weekday() as u8).len(),
        below_target: subjects
            .iter()
            .filter(|s| stats(marks.iter().copied(), Some(&s.id)).percent.is_some_and(|v| v < s.attendance_target))
            .count(),
    }
}

/// Overdue, then due today, then upcoming (open items only), first four.
pub fn homework_due_soon(data: &Data, today: Date) -> Vec<&Homework> {
    sections(data, Filter::Open, None, today).into_iter().flat_map(|(_, v)| v).take(HOMEWORK_SHOWN).collect()
}

/// Ungraded exams, soonest first, first three.
pub fn exams_coming_up(data: &Data) -> Vec<&Exam> {
    group_exams(&data.exams_in_scope()).0.into_iter().take(EXAMS_SHOWN).collect()
}

/// Today's classes in time order.
pub fn classes_today(data: &Data, today: Date) -> Vec<&Period> {
    data.periods_for_day(today.weekday() as u8)
}

/// Which of today's classes get the "Mark …" buttons: the first class of each subject, so a subject
/// with two classes is marked once (attendance is one mark per subject per day).
pub fn is_first_of_subject(classes: &[&Period], index: usize) -> bool {
    classes.iter().position(|c| c.subject_id == classes[index].subject_id) == Some(index)
}

impl State {
    pub(crate) fn go(&mut self, tab: Tab) {
        self.toast = None;
        if tab == Tab::Settings && self.tab != Tab::Settings {
            self.prev_tab = self.tab;
        }
        self.tab = tab;
        if tab == Tab::Settings {
            self.danger_armed = None;
            crate::os::refresh_permission();
        }
    }

    /// The gear again (or Back) from Settings: return to the tab it was opened from.
    pub(crate) fn leave_settings(&mut self) {
        self.toast = None;
        self.danger_armed = None;
        self.tab = if self.prev_tab == Tab::Settings { Tab::Today } else { self.prev_tab };
    }

    /// The pills under a class on the Today tab (`AttendanceMark` on the web).
    pub(crate) fn mark_today(&mut self, subject: &str, status: AttendanceStatus) {
        let now = self.stamp();
        self.data.upsert_attendance(subject, self.today, status, now);
        self.toast = Some(format!("{} recorded", status.label()));
        self.persist();
    }

    pub(crate) fn dismiss_sample_banner(&mut self) {
        self.data.settings.sample_banner_dismissed = true;
        self.persist();
    }
}

// ---------------------------------------------------------------- view

#[allow(clippy::too_many_arguments)]
fn stat_card(key: &'static str, label: &'static str, value: String, hint: String, ring_pct: Option<Option<u32>>, tone: rune::Color, p: &Pal, index: usize) -> El {
    let mut c = col().key(key).grow(1.0).w(0.0).gap(2.0).px(12.0).py(12.0).radius(16.0).fill(p.elevated).border(1.0, p.border);
    if let Some(pct) = ring_pct {
        c = c.child(
            el().size(48.0, 48.0)
                .radius(24.0)
                .center()
                .border(5.0, if pct.is_some() { tone } else { p.border })
                .child(text(pct.map_or("—".to_string(), |v| v.to_string())).font(medium(12.0)).color(p.fg)),
        )
        .child(el().h(6.0));
    }
    rise_at(
        c.child(text(value).font(heading(26.0)).color(p.fg))
            .child(text(label).font(label_style()).color(p.muted))
            .child(text(hint).font(small()).color(p.subtle).wrap()),
        index,
    )
}

fn section_head(title: &'static str, link_key: &'static str, link: &'static str, tab: Tab, p: &Pal) -> El {
    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(text(title).font(heading(22.0)).color(p.fg))
        .child(spacer())
        .child(
            row()
                .key(link_key)
                .role("button")
                .label(link.to_string())
                .focusable(true)
                .h(44.0)
                .gap(4.0)
                .center_y()
                .child(text(link).font(label_style()).color(p.muted))
                .child(crate::icons::icon("arrow-right", 16.0).color(p.muted))
                .on_press(move |s: &mut State| s.go(tab)),
        )
}

fn empty_block(key: &'static str, title: &str, body_text: &str, action_key: &'static str, action: &str, on_press: impl Fn(&mut State) + 'static, p: &Pal) -> El {
    col()
        .key(key)
        .w_full()
        .gap(6.0)
        .py(24.0)
        .items_center()
        .radius(16.0)
        .border(1.0, p.border)
        .child(text(title.to_string()).font(heading(20.0)).color(p.fg))
        .child(text(body_text.to_string()).font(small()).color(p.muted).wrap())
        .child(el().h(6.0))
        .child(button(action_key.into(), action, true, p).grow(0.0).min_h(44.0).px(20.0).on_press(on_press))
}

fn class_row(period: &Period, s: &State, p: &Pal) -> El {
    let subject = s.data.subject(&period.subject_id);
    let rec = s.data.record_for(&period.subject_id, &s.today.to_string());
    let mut who = row().gap(8.0).flex_wrap();
    if !period.room.is_empty() {
        who = who.child(
            row()
                .gap(4.0)
                .center_y()
                .child(crate::icons::icon("map-pin", 12.0).color(p.subtle))
                .child(text(period.room.clone()).font(small()).color(p.muted)),
        );
    }
    if let Some(t) = subject.map(|x| x.teacher.clone()).filter(|t| !t.is_empty()) {
        who = who.child(text(t).font(small()).color(p.muted));
    }
    let mut name = row().gap(8.0).center_y();
    if let Some(sub) = subject {
        name = name.child(el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)));
    }
    name = name.child(text(subject.map_or("Unknown".to_string(), |x| x.name.clone())).font(medium(16.0)).color(p.fg));

    let id = period.id.clone();
    let day = period.day;
    let mut r = row()
        .key(format!("tc-{}", period.id))
        .role("button")
        .label(format!("Open class {}", subject.map_or("", |x| x.name.as_str())))
        .focusable(true)
        .w_full()
        .gap(12.0)
        .px(12.0).py(12.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(
            col()
                .w(52.0)
                .justify_center()
                .child(text(period.start.clone()).font(medium(14.0)).color(p.fg))
                .child(text(period.end.clone()).font(small()).color(p.subtle)),
        )
        .child(col().grow(1.0).shrink().min_w(0.0).gap(2.0).child(name).child(who));
    if let Some(rec) = rec {
        let tone = match rec.status {
            AttendanceStatus::Absent => p.danger,
            AttendanceStatus::Late => p.warn,
            _ => p.success,
        };
        r = r.child(el().self_center().child(badge(rec.status.label().to_lowercase(), tone)));
    }
    r.on_press(move |s: &mut State| s.open_period_sheet(Some(id.clone()), day))
}

fn mark_pills(subject_id: &str, current: Option<AttendanceStatus>, p: &Pal) -> El {
    let mut buttons = row().w_full().gap(6.0).flex_wrap();
    for status in AttendanceStatus::ALL {
        let on = current == Some(status);
        let tone = match status {
            AttendanceStatus::Absent => p.danger,
            AttendanceStatus::Late => p.warn,
            _ => p.primary,
        };
        let id = subject_id.to_string();
        buttons = buttons.child(
            el().key(format!("tm-{subject_id}-{}", status.label().to_lowercase()))
                .role("button")
                .label(status.label())
                .checked(on)
                .focusable(true)
                .h(40.0)
                .px(14.0)
                .radius(20.0)
                .center()
                .fill(if on { tone } else { p.surface })
                .child(text(status.label()).font(small()).color(if on { p.bg } else { p.muted }))
                .on_press(move |s: &mut State| s.mark_today(&id, status)),
        );
    }
    buttons
}

pub(crate) fn screen(s: &State, p: &Pal) -> El {
    let sum = summary(&s.data, s.today);
    let name = s.data.settings.student_name.trim();
    let hello = if name.is_empty() { greeting(s.now_min).to_string() } else { format!("{}, {name}", greeting(s.now_min)) };

    let mut c = col()
        .key("today-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(p.gutter)
        .pt(4.0)
        .pb(p.clear + 16.0)
        .gap(24.0)
        .child(
            rise_at(col()
                .gap(4.0)
                .child(text(s.today.pretty()).key("today-date").font(body()).color(p.muted))
                .child(text(hello).key("today-greeting").font(heading(30.0)).color(p.fg).wrap()),
                0,
            ),
        );

    // ---- attendance warning: first, so it can't be missed (the web app puts it lower)
    if sum.below_target > 0 {
        c = c.child(
            row()
                .key("today-below")
                .role("button")
                .label("Attendance below target")
                .focusable(true)
                .w_full()
                .h(52.0)
                .px(16.0)
                .gap(8.0)
                .center_y()
                .radius(16.0)
                .fill(p.danger.alpha(0.14))
                .child(
                    text(format!("Attendance below target in {} subject{}", sum.below_target, if sum.below_target == 1 { "" } else { "s" }))
                        .font(medium(14.0))
                        .color(p.danger)
                        .grow(1.0)
                        .wrap(),
                )
                .child(crate::icons::icon("arrow-right", 18.0).color(p.danger))
                .on_press(|s: &mut State| s.go(Tab::Attendance)),
        );
    }

    if !s.data.settings.sample_banner_dismissed {
        c = c.child(
            row()
                .key("today-banner")
                .w_full()
                .gap(8.0)
                .pl(16.0)
                .py(4.0)
                .radius(16.0)
                .fill(p.elevated)
                .border(1.0, p.border)
                .center_y()
                .child(
                    text("A sample week is loaded so you can look around. Edit anything, or start fresh from settings.")
                        .font(small())
                        .color(p.muted)
                        .wrap()
                        .grow(1.0),
                )
                .child(
                    el().key("banner-dismiss")
                        .role("button")
                        .label("Dismiss")
                        .focusable(true)
                        .size(44.0, 44.0)
                        .center()
                        .child(crate::icons::icon("x", 18.0).color(p.muted))
                        .on_press(|s: &mut State| s.dismiss_sample_banner()),
                ),
        );
    }

    let due_now = sum.overdue + sum.due_today;
    c = c.child(
        row()
            .w_full()
            .gap(8.0)
            .child(stat_card(
                "stat-attendance",
                "Attendance",
                sum.percent.map_or("—".to_string(), |v| format!("{v}%")),
                match sum.skips {
                    None => "No marks yet".to_string(),
                    Some(0) => "At the limit".to_string(),
                    Some(n) => format!("{n} skip{} left", if n == 1 { "" } else { "s" }),
                },
                Some(sum.percent),
                p.primary,
                p,
                0,
            ))
            .child(stat_card(
                "stat-due",
                "Due",
                due_now.to_string(),
                if sum.overdue > 0 { format!("{} overdue", sum.overdue) } else { "Today + overdue".to_string() },
                None,
                p.fg,
                p,
                1,
            ))
            .child(stat_card(
                "stat-classes",
                "Classes",
                sum.classes.to_string(),
                if sum.classes > 0 { "On the board".to_string() } else { "Free day".to_string() },
                None,
                p.fg,
                p,
                2,
            )),
    );

    // ---- classes
    let classes = classes_today(&s.data, s.today);
    let mut sec = col().w_full().gap(12.0).child(section_head("Today’s classes", "link-timetable", "Timetable", Tab::Timetable, p));
    if classes.is_empty() {
        let weekend = s.today.weekday() >= 5;
        let day = s.today.weekday() as u8;
        let empty = empty_block(
            "today-no-classes",
            if weekend { "Weekend" } else { "Nothing scheduled" },
            if weekend { "No classes today. Catch up on homework or map next week." } else { "Add your first class to build the week." },
            "today-add-class",
            if s.data.subjects_in_scope().is_empty() { "Add a subject first" } else { "Add a class" },
            move |s: &mut State| {
                if s.data.subjects_in_scope().is_empty() {
                    s.open_subject_sheet(None, crate::subjects::Then::Nothing);
                } else {
                    s.open_period_sheet(None, day);
                }
            },
            p,
        );
        sec = sec.child(empty);
    } else {
        for (i, period) in classes.iter().enumerate() {
            let mut block = col().w_full().gap(8.0).child(class_row(period, s, p));
            if is_first_of_subject(&classes, i) {
                let rec = s.data.record_for(&period.subject_id, &s.today.to_string());
                let name = s.data.subject(&period.subject_id).map_or("class".to_string(), |x| x.name.clone());
                let mut marks = col().w_full().gap(6.0).px(4.0);
                if rec.is_none() {
                    marks = marks.child(text(format!("Mark {name}")).font(small()).color(p.subtle));
                }
                block = block.child(marks.child(mark_pills(&period.subject_id, rec.map(|r| r.status), p)));
            }
            sec = sec.child(rise(block, i, 25.0));
        }
    }
    c = c.child(rise_at(sec, 1));

    // ---- homework
    let due = homework_due_soon(&s.data, s.today);
    let mut sec = col().w_full().gap(12.0).child(section_head("Homework", "link-homework", "All tasks", Tab::Homework, p));
    if due.is_empty() {
        sec = sec.child(
            empty_block("today-no-homework", "Nothing due", "You’re all clear. Add a task when a teacher sets one.", "today-add-homework", "Add homework", |s: &mut State| s.open_sheet(None), p),
        );
    } else {
        for (i, h) in due.into_iter().enumerate() {
            sec = sec.child(rise(crate::homework::card(h, s, p), i, 25.0));
        }
    }
    c = c.child(rise_at(sec, 2));

    // ---- exams
    let exams = exams_coming_up(&s.data);
    if !exams.is_empty() {
        let mut sec = col().w_full().gap(12.0).child(section_head("Exams", "link-exams", "All exams", Tab::Exams, p));
        for (i, e) in exams.into_iter().enumerate() {
            sec = sec.child(rise_at(crate::exams::card(e, s, p), i));
        }
        c = c.child(rise_at(sec, 3));
    }
    c
}
