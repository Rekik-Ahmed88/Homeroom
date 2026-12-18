//! The Attendance screen: a list of subjects with their percentages, and a per-subject month
//! calendar where each class day is marked present / late / absent / excused.
//! Mirrors `src/routes/attendance.tsx` and `attendance-mark.tsx`.
//!
//! Deviations from the web app: the percentage "ring" is a circle with a coloured edge (no arc
//! primitive used), and subjects can't be edited from here (the pencil buttons are left out).

use rune::{El, ScrollSpec, col, el, row, spacer, text};

use crate::date::Date;
use crate::model::{AttendanceStatus, DAY_FULL, DAY_LETTERS};
use crate::study::{remaining_skips, stats};
use crate::subjects::Then;
use crate::ui::*;
use crate::{Color, State};

impl State {
    pub(crate) fn open_attendance(&mut self, subject: &str) {
        self.toast = None;
        self.att_subject = Some(subject.to_string());
        self.att_month = self.today.first_of_month();
        self.att_picked = self.today;
    }

    /// Back to the subject list (the Back gesture and the "All subjects" button).
    pub(crate) fn close_attendance(&mut self) {
        self.att_subject = None;
    }

    pub(crate) fn mark_attendance(&mut self, status: AttendanceStatus) {
        let Some(id) = self.att_subject.clone() else { return };
        let now = self.stamp();
        self.data.upsert_attendance(&id, self.att_picked, status, now);
        self.toast = Some(format!("{} recorded", status.label()));
        self.persist();
    }

    pub(crate) fn jump_to_today(&mut self) {
        self.att_month = self.today.first_of_month();
        self.att_picked = self.today;
    }
}

/// A round "+" / pencil button with a glyph.
fn round_button(key: &'static str, label: &'static str, glyph: &'static str, filled: bool, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(44.0, 44.0)
        .radius(22.0)
        .center()
        .fill(if filled { p.primary } else { p.surface })
        .child(crate::icons::icon(if glyph == "+" { "plus" } else { "pencil" }, if filled { 24.0 } else { 18.0 }).color(if filled { p.primary_fg } else { p.fg }))
}

fn header(overall: Option<u32>, p: &Pal) -> El {
    let add = round_button("att-add", "Add subject", "+", true, p)
        .on_press(|s: &mut State| s.open_subject_sheet(None, Then::Nothing));
    let title = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(text("Attendance").font(heading(32.0)).color(p.fg))
        .child(spacer())
        .child(add);
    col()
        .gap(2.0)
        .w_full()
        .child(title)
        .child(
            text(format!(
                "{} · Late counts as present; excused is ignored.",
                overall.map_or("No marks yet".to_string(), |o| format!("Overall {o}%"))
            ))
            .key("att-subtitle")
            .font(body())
            .color(p.muted)
            .wrap(),
        )
}

/// The percentage badge: a circle with a coloured edge.
fn ring(percent: Option<u32>, tone: Color, p: &Pal) -> El {
    el().size(56.0, 56.0)
        .radius(28.0)
        .center()
        .border(5.0, if percent.is_some() { tone } else { p.border })
        .child(text(percent.map_or("—".to_string(), |v| v.to_string())).font(medium(14.0)).color(p.fg))
}

fn list(s: &State, p: &Pal) -> El {
    let marks = s.data.attendance_in_scope();
    let overall = stats(marks.iter().copied(), None).percent;
    let mut c = col()
        .key("att-list")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(8.0)
        .pb(p.clear + 8.0);
    for (row_index, sub) in s.data.subjects_in_scope().into_iter().enumerate() {
        let st = stats(marks.iter().copied(), Some(&sub.id));
        let target = sub.attendance_target;
        let below = st.percent.is_some_and(|v| v < target);
        let skips = remaining_skips(&st, target);
        let has_class = s.data.periods_in_scope().iter().any(|x| x.subject_id == sub.id);
        let tone = if below { p.danger } else { p.success };

        let summary = if st.counted == 0 {
            if has_class { "No marks yet".to_string() } else { "No classes on the timetable".to_string() }
        } else {
            let mut t = format!("{} of {} counted", st.present + st.late, st.counted);
            if st.excused > 0 {
                t.push_str(&format!(" · {} excused", st.excused));
            }
            t
        };
        let mut badges = row().gap(6.0).flex_wrap();
        if below {
            badges = badges.child(badge(format!("Below {target}%"), p.danger));
        } else if st.percent.is_some() {
            badges = badges.child(badge("On track".into(), p.success));
        }
        if let (Some(n), false) = (skips, below) {
            badges = badges.child(badge(format!("{n} skip{} left", if n == 1 { "" } else { "s" }), p.muted));
        }

        let id = sub.id.clone();
        let edit_id = sub.id.clone();
        let main = row()
                .key(format!("att-{}", sub.id))
                .role("button")
                .label(format!("Open {} attendance", sub.name))
                .focusable(true)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(12.0)
                .px(12.0).py(12.0)
                .center_y()
                .child(ring(st.percent, tone, p))
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)))
                                .child(text(sub.name.clone()).font(medium(16.0)).color(p.fg)),
                        )
                        .child(text(summary).font(small()).color(p.muted).wrap())
                        .child(badges),
                )
                .on_press(move |s: &mut State| s.open_attendance(&id));
        // The row's pencil is its own button, so it isn't inside the row that opens the subject.
        let pencil = el()
            .key(format!("att-edit-{}", sub.id))
            .role("button")
            .label(format!("Edit {}", sub.name))
            .focusable(true)
            .w(52.0)
            .self_stretch()
            .center()
            .child(crate::icons::icon("pencil", 18.0).color(p.muted))
            .on_press(move |s: &mut State| s.open_subject_sheet(Some(edit_id.clone()), Then::Nothing));
        c = c.child(
            rise(
                row()
                    .w_full()
                    .radius(16.0)
                    .fill(p.elevated)
                    .border(1.0, p.border)
                    .child(main)
                    .child(pencil),
                row_index,
                25.0,
            ),
        );
    }
    col()
        .key("attendance-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(p.gutter)
        .pt(4.0)
        .gap(16.0)
        .child(rise_at(header(overall, p), 0))
        .child(c)
}

fn empty(p: &Pal) -> El {
    col()
        .key("attendance-screen")
        .w_full()
        .grow(1.0)
        .px(p.gutter)
        .pt(4.0)
        .gap(16.0)
        .child(header(None, p))
        .child(
            col()
                .key("att-empty")
                .w_full()
                .gap(8.0)
                .py(40.0)
                .items_center()
                .child(text("No subjects yet").font(heading(22.0)).color(p.fg))
                .child(
                    text("Add the classes you take, then mark present, late, or absent each day.")
                        .font(body())
                        .color(p.muted)
                        .wrap(),
                )
                .child(el().h(8.0))
                .child(
                    button("att-empty-add".into(), "Add a subject", true, p)
                        .grow(0.0)
                        .px(20.0)
                        .on_press(|s: &mut State| s.open_subject_sheet(None, Then::Nothing)),
                ),
        )
}

fn mark_dot(status: AttendanceStatus, picked: bool, p: &Pal) -> Color {
    if picked {
        return p.elevated;
    }
    match status {
        AttendanceStatus::Absent => p.danger,
        AttendanceStatus::Late => p.warn,
        _ => p.success,
    }
}

fn detail(s: &State, subject_id: &str, p: &Pal) -> El {
    let Some(sub) = s.data.subject(subject_id) else { return list(s, p) };
    let st = stats(s.data.attendance_in_scope(), Some(subject_id));
    let class_days: Vec<u8> = s.data.periods_in_scope().into_iter().filter(|x| x.subject_id == subject_id).map(|x| x.day).collect();
    let on_timetable = |d: Date| class_days.contains(&(d.weekday() as u8));

    let back = row()
        .key("att-back")
        .role("button")
        .label("All subjects")
        .focusable(true)
        .h(44.0)
        .gap(4.0)
        .center_y()
        .child(crate::icons::icon("chevron-left", 22.0).color(p.fg))
        .child(text("All subjects").font(label_style()).color(p.fg))
        .on_press(|s: &mut State| s.close_attendance());

    let title = col()
        .gap(2.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(el().size(12.0, 12.0).radius(6.0).fill(subject_color(sub.color, p.dark)))
                .child(text(sub.name.clone()).font(heading(28.0)).color(p.fg))
                .child(spacer())
                .child({
                    let id = sub.id.clone();
                    round_button("att-detail-edit", "Edit subject", "✎", false, p)
                        .on_press(move |s: &mut State| s.open_subject_sheet(Some(id.clone()), Then::Nothing))
                }),
        )
        .child(
            text(format!(
                "{}{} · target {}%",
                st.percent.map_or("No marks yet".to_string(), |v| format!("{v}%")),
                if st.counted > 0 { format!(" · {} sessions", st.counted) } else { String::new() },
                sub.attendance_target
            ))
            .key("att-detail-subtitle")
            .font(body())
            .color(p.muted),
        );

    // ---- month card
    let nav = |key: &'static str, caption: &'static str, name: &'static str, delta: i32| {
        step_button(key.into(), caption, name, p).on_press(move |s: &mut State| s.att_month = s.att_month.add_months(delta))
    };
    let month = s.att_month;
    let mut grid = col().gap(4.0).w_full();
    let mut letters = row().w_full().gap(4.0);
    for l in DAY_LETTERS {
        letters = letters.child(
            el().grow(1.0).w(0.0).center().child(text(l).font(label_style()).color(p.subtle)),
        );
    }
    grid = grid.child(letters);
    let lead = month.weekday();
    let mut cells: Vec<Option<Date>> = vec![None; lead];
    cells.extend((0..month.days_in_month()).map(|i| Some(month.add_days(i64::from(i)))));
    while !cells.len().is_multiple_of(7) {
        cells.push(None);
    }
    for week in cells.chunks(7) {
        let mut r = row().w_full().gap(4.0);
        for cell in week {
            let Some(day) = *cell else {
                r = r.child(el().grow(1.0).w(0.0).h(44.0));
                continue;
            };
            let mark = s.data.record_for(subject_id, &day.to_string());
            let picked = day == s.att_picked;
            let enabled = on_timetable(day) || mark.is_some();
            let fg = if picked { p.primary_fg } else if on_timetable(day) { p.fg } else { p.subtle };
            let mut c = col()
                .key(format!("day-{day}"))
                .role("button")
                .label(format!("{}{}", day.long(), mark.map_or(String::new(), |m| format!(", {}", m.status.label()))))
                .grow(1.0)
                .w(0.0)
                .h(44.0)
                .gap(2.0)
                .center()
                .radius(8.0)
                .fill(if picked { p.primary } else if on_timetable(day) { p.surface } else { Color::TRANSPARENT })
                .child(text(day.day_of_month().to_string()).font(small()).color(fg))
                .child(match mark {
                    Some(m) => el().size(5.0, 5.0).radius(2.5).fill(mark_dot(m.status, picked, p)),
                    None => el().size(5.0, 5.0),
                });
            if enabled {
                c = c.focusable(true).on_press(move |s: &mut State| s.att_picked = day);
            }
            r = r.child(c);
        }
        grid = grid.child(r);
    }
    let month_card = col()
        .w_full()
        .gap(10.0)
        .px(14.0).py(14.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(nav("att-prev-month", "‹", "Previous month", -1))
                .child(
                    el().grow(1.0)
                        .center()
                        .child(text(month.month_title()).key("att-month").font(medium(15.0)).color(p.fg)),
                )
                .child(nav("att-next-month", "›", "Next month", 1)),
        )
        .child(grid);

    // ---- the picked day
    let picked = s.att_picked;
    let rec = s.data.record_for(subject_id, &picked.to_string());
    let has_class = on_timetable(picked);
    let mut day_card = col()
        .w_full()
        .gap(10.0)
        .px(14.0).py(14.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(
            text(format!("{} {}", DAY_FULL[picked.weekday()], picked.short()))
                .key("att-picked")
                .font(medium(15.0))
                .color(p.fg),
        );
    if !has_class && rec.is_none() {
        day_card = day_card.child(text(format!("No {} class on this weekday.", sub.name)).font(small()).color(p.muted).wrap());
    } else {
        let mut buttons = row().w_full().gap(6.0).flex_wrap();
        for status in AttendanceStatus::ALL {
            let on = rec.is_some_and(|r| r.status == status);
            let tone = match status {
                AttendanceStatus::Absent => p.danger,
                AttendanceStatus::Late => p.warn,
                _ => p.primary,
            };
            buttons = buttons.child(
                el().key(format!("mark-{}", status.label().to_lowercase()))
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
                    .on_press(move |s: &mut State| s.mark_attendance(status)),
            );
        }
        day_card = day_card.child(buttons);
        if picked == s.today {
            day_card = day_card.child(text("Today").font(small()).color(p.subtle));
        } else if picked > s.today {
            day_card = day_card.child(text("Future date — mark only if you already know.").font(small()).color(p.subtle).wrap());
        }
    }

    let jump = row()
        .gap(6.0)
        .center_y()
        .child(text("Jump to today:").font(small()).color(p.subtle))
        .child(
            el().key("att-today")
                .role("button")
                .label("Jump to today")
                .focusable(true)
                .h(44.0)
                .px(6.0)
                .center_y()
                .child(text(s.today.short()).font(medium(13.0)).color(p.fg))
                .on_press(|s: &mut State| s.jump_to_today()),
        );

    col()
        .key("attendance-detail")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(p.gutter)
        .pt(12.0)
        .child(
            col()
                .key("att-scroll")
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .gap(16.0)
                .pb(p.clear + 8.0)
                .child(back)
                .child(rise_at(title, 0))
                .child(rise_at(month_card, 1))
                .child(rise_at(day_card, 2))
                .child(jump)
                .child(spacer()),
        )
        // The Back gesture returns to the subject list instead of leaving the app.
        .on_escape(|s: &mut State, _tx| s.close_attendance())
}

pub(crate) fn screen(s: &State, p: &Pal) -> El {
    if s.data.subjects_in_scope().is_empty() {
        return empty(p);
    }
    match &s.att_subject {
        Some(id) if s.data.in_scope(id) => detail(s, id, p),
        _ => list(s, p),
    }
}
