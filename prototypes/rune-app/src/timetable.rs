//! The Timetable tab: a weekly grid with a live "now" line, and the add/edit class sheet.
//! Mirrors `src/routes/timetable.tsx` and `period-form.tsx`.
//!
//! The grid has no absolute pixel maths: each day is a column of flex children whose `grow` is
//! the number of minutes they cover (gap, class, gap, class …), on a zero basis, so the day always
//! fits the space it is given, like the web version's percentage positions.

use rune::{Cx, El, ScrollSpec, TextEdit, col, el, row, spacer, text, text_input};

use crate::model::{DAY_FULL, DAY_LETTERS, PeriodDraft, fmt_minutes};
use crate::ui::*;
use crate::{Color, State};

const GUTTER: f32 = 28.0;

/// The class sheet's form. Kept when dismissed, like the homework one.
pub(crate) struct PeriodForm {
    /// `None` = new; `Some(id)` = editing. For a new class the key also holds the default day.
    pub(crate) target: Option<String>,
    pub(crate) default_day: u8,
    pub(crate) subject_id: String,
    pub(crate) day: u8,
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) room: TextEdit,
    pub(crate) subject_open: bool,
    pub(crate) confirm_delete: bool,
    pub(crate) error: Option<&'static str>,
}

impl State {
    pub(crate) fn open_period_sheet(&mut self, target: Option<String>, day: u8) {
        self.toast = None;
        let keep = self
            .pform
            .as_ref()
            .is_some_and(|f| f.target == target && (target.is_some() || f.default_day == day));
        if !keep {
            let p = target.as_deref().and_then(|id| self.data.find_period(id));
            self.pform = Some(PeriodForm {
                subject_id: p
                    .map(|p| p.subject_id.clone())
                    .or_else(|| self.data.subjects_in_scope().first().map(|s| s.id.clone()))
                    .unwrap_or_default(),
                day: p.map_or(day, |p| p.day),
                start: p.map_or(9 * 60, |p| crate::model::parse_minutes(&p.start)),
                end: p.map_or(10 * 60, |p| crate::model::parse_minutes(&p.end)),
                room: TextEdit::new(p.map_or("", |p| p.room.as_str())),
                default_day: day,
                target,
                subject_open: false,
                confirm_delete: false,
                error: None,
            });
        }
        self.selected_day = self.pform.as_ref().map_or(day, |f| f.day);
        self.period_sheet = true;
    }

    pub(crate) fn close_period_sheet(&mut self) {
        if self.subject_sheet {
            return self.close_subject_sheet();
        }
        self.period_sheet = false;
        if let Some(f) = &mut self.pform {
            f.subject_open = false;
            f.confirm_delete = false;
        }
    }

    pub(crate) fn save_period(&mut self) {
        let Some(f) = &mut self.pform else { return };
        if f.subject_id.is_empty() || self.data.subject(&f.subject_id).is_none() {
            f.error = Some("Add a subject first");
            return;
        }
        if f.end <= f.start {
            f.error = Some("End time must be after start");
            return;
        }
        if self.data.overlaps(f.day, f.start, f.end, f.target.as_deref()) {
            f.error = Some("That slot overlaps another class");
            return;
        }
        let draft = PeriodDraft {
            subject_id: f.subject_id.clone(),
            day: f.day,
            start: f.start,
            end: f.end,
            room: f.room.text.trim().to_string(),
        };
        match f.target.clone() {
            Some(id) => {
                self.data.update_period(&id, draft);
                self.toast = Some("Class updated".into());
            }
            None => {
                let now = self.stamp();
                self.data.add_period(draft, now);
                self.toast = Some("Class added".into());
            }
        }
        self.pform = None;
        self.period_sheet = false;
        self.persist();
    }

    pub(crate) fn delete_period_pressed(&mut self) {
        let Some(f) = &mut self.pform else { return };
        let Some(id) = f.target.clone() else { return };
        if !f.confirm_delete {
            f.confirm_delete = true;
            return;
        }
        let now = self.stamp();
        self.data.delete_period(&id, now);
        self.pform = None;
        self.period_sheet = false;
        self.toast = Some("Class removed".into());
        self.persist();
    }
}

/// Segments of the visible day, one per whole hour, as `(hour_minute, length_in_minutes)`, plus the
/// minutes before the first full hour.
fn hour_segments(b0: u32, b1: u32) -> (u32, Vec<(u32, u32)>) {
    let first = b0.div_ceil(60) * 60;
    let mut v = Vec::new();
    let mut m = first;
    while m < b1 {
        v.push((m, 60.min(b1 - m)));
        m += 60;
    }
    (first.saturating_sub(b0).min(b1 - b0), v)
}

/// A zero-basis flex child that takes `minutes` of the day's height.
fn slot(minutes: u32) -> El {
    el().h(0.0).min_h(0.0).grow(minutes.max(1) as f32)
}

pub(crate) fn screen(s: &State, p: &Pal) -> El {
    let days = s.data.visible_days();
    let (start, end) = s.data.grid_bounds();
    // Half an hour of breathing room above and below, as the web grid has.
    let (b0, b1) = (start.saturating_sub(30), end + 30);
    let today_col = s.today.weekday();
    let monday = s.today.monday();

    let add_for = |day: u8| move |s: &mut State| s.open_period_sheet(None, day);

    let header = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(text("Timetable").font(heading(32.0)).color(p.fg))
                .child(
                    text(format!("{} – {}", monday.short(), monday.add_days(days as i64 - 1).short()))
                        .font(body())
                        .color(p.muted),
                ),
        )
        .child(spacer());

    let root = col()
        .key("timetable-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .px(12.0)
        .pt(4.0)
        .pb(p.clear)
        .gap(12.0)
        .child(rise_at(el().px(8.0).child(header), 0));

    if s.data.periods_in_scope().is_empty() {
        return root.child(
            col()
                .key("tt-empty")
                .w_full()
                .gap(8.0)
                .py(40.0)
                .items_center()
                .child(text("Build your week").font(heading(22.0)).color(p.fg))
                .child(text("Drop classes onto each day.").font(body()).color(p.muted))
                .child(el().h(8.0))
                .child(if s.data.subjects_in_scope().is_empty() {
                    button("tt-empty-subject".into(), "Add a subject first", true, p)
                        .grow(0.0)
                        .px(20.0)
                        .on_press(|s: &mut State| s.open_subject_sheet(None, crate::subjects::Then::Nothing))
                } else {
                    button("tt-empty-add".into(), "Add a class", true, p).grow(0.0).px(20.0).on_press(add_for(0))
                }),
        );
    }

    // Day letters + date circles.
    let mut head = row().w_full().h(56.0).child(el().w(GUTTER).h(1.0));
    for d in 0..days {
        let is_today = d == today_col && today_col < days;
        head = head.child(
            col()
                .key(format!("day-{d}"))
                .role("button")
                .label(format!("Add class on {}", DAY_FULL[d]))
                .focusable(true)
                .w(0.0)
                .grow(1.0)
                .gap(2.0)
                .py(4.0)
                .items_center()
                .child(text(DAY_LETTERS[d]).font(label_style()).color(if is_today { p.fg } else { p.muted }))
                .child(
                    el().size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(if is_today { p.primary } else { Color::TRANSPARENT })
                        .child(
                            text(monday.add_days(d as i64).day_of_month().to_string())
                                .font(medium(14.0))
                                .color(if is_today { p.primary_fg } else { p.muted }),
                        ),
                )
                .on_press(add_for(d as u8)),
        );
    }

    let (lead, hours) = hour_segments(b0, b1);

    // Layer 1: the day columns' backgrounds.
    let mut bgs = row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pl(GUTTER).gap(2.0);
    for _ in 0..days {
        bgs = bgs.child(el().w(0.0).grow(1.0).radius(6.0).fill(p.surface));
    }

    // Layer 2: hour lines across all days.
    let mut lines = col().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).pl(GUTTER);
    lines = lines.child(slot(lead).h(0.0).grow(lead as f32).min_h(0.0));
    for &(_, len) in &hours {
        lines = lines.child(slot(len).child(el().w_full().h(1.0).fill(p.border)));
    }

    // Layer 3: hour labels + each day's gaps (tap to add) and classes.
    let mut cols = row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).gap(2.0);
    let mut gutter = col().w(GUTTER).h_full();
    gutter = gutter.child(slot(lead));
    for &(m, len) in &hours {
        gutter = gutter.child(
            slot(len).pr(4.0).child(
                row().w_full().child(spacer()).child(text((m / 60).to_string()).font(small()).color(p.subtle)),
            ),
        );
    }
    cols = cols.child(gutter);
    for d in 0..days {
        let day = d as u8;
        let mut c = col().w(0.0).grow(1.0).h_full().px(2.0);
        let mut cursor = b0;
        for per in s.data.periods_for_day(day) {
            let ps = crate::model::parse_minutes(&per.start).clamp(b0, b1);
            let pe = crate::model::parse_minutes(&per.end).clamp(b0, b1);
            if pe <= ps || ps < cursor {
                continue;
            }
            if ps > cursor {
                c = c.child(slot(ps - cursor).on_press(add_for(day)));
            }
            let subject = s.data.subject(&per.subject_id);
            let name = subject.map_or("Unknown".to_string(), |s| {
                if s.course_code.is_empty() { s.name.clone() } else { format!("{} ({})", s.name, s.course_code) }
            });
            let fill = subject.map_or(p.primary, |s| subject_color(s.color, p.dark));
            let ink = if subject.is_some() { p.elevated } else { p.primary_fg };
            let id = per.id.clone();
            // Padding lives on an inner element: padding on a zero-basis flex item would add to
            // its size and break the minutes-to-height proportion.
            let mut inner = col().w_full().px(3.0).py(4.0).gap(2.0).child(text(name.clone()).font(medium(10.5)).color(ink).wrap().wrap_anywhere());
            if !per.room.is_empty() {
                inner = inner.child(text(per.room.clone()).font(TextStyleExt::tiny()).color(ink.alpha(0.8)));
            }
            let block = col()
                .key(format!("period-{}", per.id))
                .role("button")
                .label(format!("{name}, {}–{}", per.start, per.end))
                .focusable(true)
                .h(0.0)
                .min_h(0.0)
                .grow((pe - ps) as f32)
                .w_full()
                .radius(8.0)
                .clip_rounded(8.0)
                .fill(fill)
                .child(inner);
            c = c.child(block.on_press(move |s: &mut State| s.open_period_sheet(Some(id.clone()), day)));
            cursor = pe;
        }
        if cursor < b1 {
            c = c.child(slot(b1 - cursor).on_press(add_for(day)));
        }
        cols = cols.child(c);
    }

    let mut grid = el().key("tt-grid").w_full().grow(1.0).shrink().min_h(0.0).child(bgs).child(lines).child(cols);

    // Layer 4: the now-line, only while today's column is on screen and the clock is inside the day.
    let now = s.now_min;
    if (b0..=b1).contains(&now) && today_col < days {
        grid = grid.child(
            col()
                .key("now-line")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .pl(GUTTER - 4.0)
                .child(slot(now - b0))
                .child(
                    row()
                        .key("now-row")
                        .w_full()
                        .h(8.0)
                        .center_y()
                        .child(el().size(8.0, 8.0).radius(4.0).fill(p.danger))
                        .child(el().grow(1.0).h(2.0).radius(1.0).fill(p.danger)),
                )
                .child(slot(b1 - now)),
        );
    }

    root.child(rise_at(head, 0)).child(rise_at(grid, 1))
}

/// Tiny helper so the 11 pt room label doesn't need its own style in ui.rs.
struct TextStyleExt;
impl TextStyleExt {
    fn tiny() -> rune::tok::TextStyle {
        rune::tok::TextStyle::new(11.0, 400.0)
    }
}

// ---------------------------------------------------------------- sheet

fn time_row(key: &'static str, label: &'static str, minutes: u32, p: &Pal, set: fn(&mut PeriodForm, u32)) -> El {
    let adjust = move |delta: i32| {
        move |s: &mut State| {
            if let Some(f) = &mut s.pform {
                let cur = if key == "start" { f.start } else { f.end };
                let next = (cur as i32 + delta).clamp(0, 24 * 60 - 1) as u32;
                set(f, next);
                f.error = None;
            }
        }
    };
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(el().w(56.0).child(text(label).font(label_style()).color(p.muted)))
        .child(step_button(format!("{key}-m60"), "−1h", &format!("{label} 1 hour earlier"), p).on_press(adjust(-60)))
        .child(step_button(format!("{key}-m15"), "−15", &format!("{label} 15 minutes earlier"), p).on_press(adjust(-15)))
        .child(
            el().key(format!("{key}-value"))
                .role("status")
                .label(label)
                .grow(1.0)
                .h(44.0)
                .center()
                .child(text(fmt_minutes(minutes)).font(medium(17.0)).color(p.fg)),
        )
        .child(step_button(format!("{key}-p15"), "+15", &format!("{label} 15 minutes later"), p).on_press(adjust(15)))
        .child(step_button(format!("{key}-p60"), "+1h", &format!("{label} 1 hour later"), p).on_press(adjust(60)))
}

pub(crate) fn sheet(s: &State, f: &PeriodForm, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let editing = f.target.is_some();

    let subject = subject_select(
        &s.data,
        &f.subject_id,
        f.subject_open,
        p,
        |s: &mut State| {
            if let Some(f) = &mut s.pform {
                f.subject_open = !f.subject_open;
            }
        },
        |s: &mut State, id: &str| {
            if let Some(f) = &mut s.pform {
                f.subject_id = id.to_string();
                f.subject_open = false;
                f.error = None;
            }
        },
        crate::subjects::Then::Period,
    );

    let mut days = row().w_full().gap(6.0);
    for (i, letter) in DAY_LETTERS.iter().enumerate() {
        let on = f.day as usize == i;
        days = days.child(
            el().key(format!("pday-{i}"))
                .role("button")
                .label(DAY_FULL[i])
                .focusable(true)
                .grow(1.0)
                .w(0.0)
                .h(44.0)
                .radius(12.0)
                .center()
                .fill(if on { p.primary } else { p.bg })
                .border(1.0, p.border)
                .child(text(*letter).font(medium(14.0)).color(if on { p.primary_fg } else { p.fg }))
                .on_press(move |s: &mut State| {
                    if let Some(f) = &mut s.pform {
                        f.day = i as u8;
                        f.error = None;
                    }
                }),
        );
    }

    let room = field_frame(
        text_input(&f.room, body())
            .key("room")
            .label("Room")
            .placeholder("214 or Lab 2", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.pform.as_mut().expect("form while the sheet is open").room),
        false,
        p,
    );

    let mut body_col = col()
        .key("psheet-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .pb(24.0)
        .gap(8.0)
        .child(field_label("Subject", p))
        .child(subject)
        .child(field_label("Day", p))
        .child(days)
        .child(text(DAY_FULL[f.day as usize]).font(small()).color(p.muted))
        .child(field_label("Time", p))
        .child(time_row("start", "Starts", f.start, p, |f, v| f.start = v))
        .child(time_row("end", "Ends", f.end, p, |f, v| f.end = v))
        .child(field_label("Room", p))
        .child(room);
    if let Some(err) = f.error {
        body_col = body_col.child(text(err).font(label_style()).color(p.danger));
    }
    if editing {
        let armed = f.confirm_delete;
        body_col = body_col.child(el().h(8.0)).child(
            el().key("pdelete")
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
                .on_press(|s: &mut State| s.delete_period_pressed()),
        );
    }

    let title = if editing { "Edit class" } else { "Add class" };
    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("pcancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.close_period_sheet()))
        .child(
            button("psave".into(), if editing { "Save" } else { "Add class" }, true, p)
                .on_press(|s: &mut State| s.save_period()),
        );

    let panel = col()
        .key("psheet")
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
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.close_period_sheet());

    el().key("pbackdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_period_sheet())
        .child(el().key("psheet-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}
