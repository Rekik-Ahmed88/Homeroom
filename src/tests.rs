use super::*;
use crate::model::Priority;
use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};

const W: f32 = 360.0;
const H: f32 = 800.0;

fn today() -> Date {
    Date::parse("2026-12-17").unwrap()
}

fn rt_with(state: State) -> Runtime<State> {
    let mut rt = Runtime::new(state, view, (W, H), Env::new(false, 3.0));
    rt.frame(0.0);
    rt
}

fn app() -> Runtime<State> {
    rt_with(State::new(model::sample(today()), today(), None))
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    scroll_into_view(rt, key);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element with key {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    // Let transitions (a newly mounted row sliding in, a sheet entering) settle, as on a device.
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

fn scroll_sheet_to_end(rt: &mut Runtime<State>) {
    scroll_to_end_of(rt, "sheet-scroll");
}

fn scroll_to_end_of(rt: &mut Runtime<State>, key: &str) {
    let (sx, sy) = rt.find(key).expect("scroll area");
    for _ in 0..8 {
        rt.wheel(sx, sy, -400.0);
        rt.frame(1.0 / 60.0);
    }
}

const SCROLL_AREAS: [&str; 5] = ["today-screen", "settings-screen", "list", "att-list", "att-scroll"];

/// Scrolls `area` from the top, a little at a time, until `key` is on screen and clear of the floating
/// tab bar (a button behind the bar can't be tapped). False if it never gets there.
fn reveal(rt: &mut Runtime<State>, area: &str, key: &str) -> bool {
    let Some((sx, sy)) = rt.find(area) else { return false };
    let visible = |rt: &Runtime<State>| rt.find(key).is_some_and(|(_, y)| y > 70.0 && y < H - nav_clear(0.0) - 8.0);
    for _ in 0..8 {
        rt.wheel(sx, sy, 400.0);
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..40 {
        if visible(rt) {
            return true;
        }
        rt.wheel(sx, sy, -120.0);
        for _ in 0..3 {
            rt.frame(1.0 / 60.0);
        }
    }
    false
}

/// What a person does before pressing something: scroll until it is on screen above the bar.
fn scroll_into_view(rt: &mut Runtime<State>, key: &str) {
    // Inside a sheet or dialog nothing scrolls the page, and the bar is underneath.
    let overlay = |rt: &Runtime<State>| rt.state.any_sheet_open() || rt.state.import_pending.is_some();
    let in_view = |rt: &Runtime<State>, y: f32| overlay(rt) || (y > 70.0 && y < H - nav_clear(0.0) - 8.0);
    match rt.find(key) {
        Some((_, y)) if in_view(rt, y) => {}
        _ => {
            for area in SCROLL_AREAS {
                if reveal(rt, area, key) {
                    break;
                }
            }
        }
    }
}

fn has(rt: &Runtime<State>, key: &str) -> bool {
    rt.find(key).is_some()
}

#[test]
fn open_list_shows_open_items_only() {
    let rt = app();
    for id in ["h1", "h2", "h3", "h4", "h5"] {
        assert!(has(&rt, &format!("card-{id}")), "{id} should be listed");
    }
    assert!(!has(&rt, "card-h6"), "done item hidden under Open");
}

#[test]
fn tabs_filter_the_list() {
    let mut rt = app();
    tap(&mut rt, "tab-Done");
    assert!(has(&rt, "card-h6") && !has(&rt, "card-h1"));
    tap(&mut rt, "tab-All");
    assert!(has(&rt, "card-h6") && has(&rt, "card-h1"));
}

#[test]
fn subject_chip_filters_and_all_clears_it() {
    let mut rt = app();
    tap(&mut rt, "sub-sub-math");
    assert!(has(&rt, "card-h1") && !has(&rt, "card-h2"));
    tap(&mut rt, "sub-all");
    assert!(has(&rt, "card-h2"));
}

#[test]
fn checking_a_task_moves_it_to_done_and_is_undoable() {
    let mut rt = app();
    tap(&mut rt, "check-h2");
    assert!(!has(&rt, "card-h2"), "checked item leaves the Open list");
    assert_eq!(rt.state.data.open_count(), 4);
    tap(&mut rt, "tab-Done");
    tap(&mut rt, "check-h2");
    assert_eq!(rt.state.data.open_count(), 5);
}

#[test]
fn plus_opens_a_new_sheet_and_cancel_closes_it() {
    let mut rt = app();
    tap(&mut rt, "add");
    assert!(rt.state.sheet_open && has(&rt, "sheet") && !has(&rt, "delete"), "new entries have no delete");
    tap(&mut rt, "cancel");
    assert!(!rt.state.sheet_open && !has(&rt, "sheet"));
}

#[test]
fn saving_without_a_title_shows_an_error_and_keeps_the_sheet() {
    let mut rt = app();
    tap(&mut rt, "add");
    tap(&mut rt, "save");
    assert!(rt.state.sheet_open);
    assert_eq!(rt.state.form.as_ref().unwrap().error, Some("Add a title"));
    assert_eq!(rt.state.data.homework.len(), 6);
}

#[test]
fn saving_a_new_entry_adds_it_first_and_defaults_to_today() {
    let mut rt = app();
    tap(&mut rt, "add");
    rt.state.form.as_mut().unwrap().title = TextEdit::new("  Read chapter 5 ");
    rt.state.form.as_mut().unwrap().reminder = TextEdit::new("99");
    tap(&mut rt, "due-tomorrow");
    tap(&mut rt, "prio-2");
    tap(&mut rt, "save");
    assert!(!rt.state.sheet_open && rt.state.form.is_none(), "saved: the draft is cleared");
    let h = &rt.state.data.homework[0];
    assert_eq!(h.title, "Read chapter 5", "trimmed");
    assert_eq!(h.due_date, "2026-12-18");
    assert_eq!(h.priority, Priority::High);
    assert_eq!(h.reminder_days_before, Some(30), "clamped like the web form's max");
    assert_eq!(h.subject_id, "sub-math", "first subject by default");
    assert_eq!(rt.state.toast.as_deref(), Some("Homework added"));
    assert!(has(&rt, &format!("card-{}", h.id)));
}

#[test]
fn editing_loads_the_entry_and_saves_changes() {
    let mut rt = app();
    tap(&mut rt, "open-h3");
    {
        let f = rt.state.form.as_ref().unwrap();
        assert_eq!(f.title.text, "Read acts 1–2 of Hamlet");
        assert_eq!(f.due, today().add_days(1));
        assert!(has(&rt, "delete"));
    }
    rt.state.form.as_mut().unwrap().title = TextEdit::new("Read acts 1–3");
    tap(&mut rt, "due-next");
    tap(&mut rt, "save");
    let h = rt.state.data.find("h3").unwrap();
    assert_eq!(h.title, "Read acts 1–3");
    assert_eq!(h.due_date, "2026-12-19");
    assert_eq!(rt.state.data.homework.len(), 6, "edit doesn't add");
}

#[test]
fn delete_needs_a_second_press_and_leaves_a_tombstone() {
    let mut rt = app();
    tap(&mut rt, "open-h2");
    scroll_sheet_to_end(&mut rt); // Delete sits at the bottom of the form, below the fold
    tap(&mut rt, "delete");
    assert!(rt.state.data.find("h2").is_some(), "first press only arms it");
    tap(&mut rt, "delete");
    assert!(rt.state.data.find("h2").is_none());
    assert_eq!(rt.state.data.tombstones.len(), 1);
    assert!(!rt.state.sheet_open);
}

#[test]
fn dismissing_keeps_the_draft_for_the_same_entry_only() {
    let mut rt = app();
    tap(&mut rt, "add");
    rt.state.form.as_mut().unwrap().title = TextEdit::new("half-typed");
    // Back gesture / Escape.
    rt.state.close_sheet();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "add");
    assert_eq!(rt.state.form.as_ref().unwrap().title.text, "half-typed", "same target: draft kept");
    rt.state.close_sheet();
    rt.frame(1.0 / 60.0);
    tap(&mut rt, "open-h1");
    assert_eq!(rt.state.form.as_ref().unwrap().title.text, "Chapter 4 exercises", "other target: fresh form");
}

#[test]
fn tapping_the_sheet_keeps_it_open_but_the_backdrop_closes_it() {
    let mut rt = app();
    tap(&mut rt, "add");
    let ([sx, sy, sw, _], _) = rt.presented("sheet").expect("sheet laid out");
    let (x, y) = (sx + sw / 2.0, sy + 28.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.sheet_open, "heading strip is not interactive");
    rt.pointer_down(W / 2.0, 20.0);
    rt.pointer_up(W / 2.0, 20.0);
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.sheet_open);
}

#[test]
fn subject_select_expands_and_picks() {
    let mut rt = app();
    tap(&mut rt, "add");
    tap(&mut rt, "subject");
    assert!(has(&rt, "subject-sub-phy"));
    tap(&mut rt, "subject-sub-phy");
    let f = rt.state.form.as_ref().unwrap();
    assert_eq!(f.subject_id, "sub-phy");
    assert!(!f.subject_open);
}

#[test]
fn reminder_field_stays_above_the_keyboard() {
    // Spec check #1 for the real form: scroll to the last field, focus it, raise a 300 pt keyboard.
    let mut rt = app();
    tap(&mut rt, "add");
    scroll_sheet_to_end(&mut rt);
    let (fx, fy) = rt.find("reminder").expect("reminder field");
    rt.pointer_down(fx, fy);
    rt.pointer_up(fx, fy);
    rt.frame(1.0 / 60.0);
    rt.set_keyboard_inset(300.0);
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.has_focus());
    let ([_x, y, _w, fh], _) = rt.presented("reminder").expect("laid out");
    assert!(y + fh <= H - 300.0 + 0.5, "field bottom {} vs keyboard top {}", y + fh, H - 300.0);
}

#[test]
fn changes_are_written_to_disk_and_reloaded() {
    let dir = std::env::temp_dir().join(format!("homeroom-test-{}", std::process::id()));
    let path = dir.join("nested").join("homework.json");
    let mut s = State::new(model::sample(today()), today(), Some(path.clone()));
    s.toggle("h1");
    s.delete_pressed(); // no form: no-op
    assert!(path.exists(), "parent dirs are created");
    let back = load(&path).expect("reads its own file");
    assert!(back.find("h1").unwrap().done);
    assert_eq!(back, s.data);
    // A web-app backup next to a missing own file is imported once.
    let dir2 = dir.join("fresh");
    std::fs::create_dir_all(&dir2).unwrap();
    std::fs::write(
        dir2.join("backup.json"),
        r#"{"format":"homeroom-backup","version":1,"data":{"semesters":[{"id":"q","name":"Q"}],"activeSemesterId":"q","subjects":[],"periods":[],"homework":[],"exams":[],"attendance":[],"settings":{}}}"#,
    )
    .unwrap();
    let first = load(&dir2.join("homework.json")).unwrap();
    assert_eq!((first.semesters.len(), first.active_semester_id.as_str()), (1, "q"));
    // A truncated backup (no `homework`) is refused, not imported as "no homework".
    std::fs::write(dir2.join("backup.json"), r#"{"format":"homeroom-backup","version":1,"data":{"subjects":[],"homework":[]}}"#).unwrap();
    assert!(load(&dir2.join("homework.json")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_state_offers_add_on_the_open_tab() {
    let mut s = State::new(Data::default(), today(), None);
    let mut rt = rt_with(State::new(Data::default(), today(), None));
    assert!(has(&rt, "empty-add"));
    tap(&mut rt, "empty-add");
    assert!(rt.state.sheet_open);
    s.filter = Filter::Done;
    let rt = rt_with(s);
    assert!(!has(&rt, "empty-add"), "Done tab has no add button");
}

// ---------------------------------------------------------------- timetable

fn timetable() -> Runtime<State> {
    let mut rt = app();
    tap(&mut rt, "nav-timetable");
    rt
}

#[test]
fn bottom_bar_switches_screens() {
    let mut rt = app();
    assert!(has(&rt, "homework-screen") && !has(&rt, "timetable-screen"));
    tap(&mut rt, "nav-timetable");
    assert!(has(&rt, "timetable-screen") && !has(&rt, "homework-screen"));
    assert!(has(&rt, "tt-add"), "the class FAB shows on the timetable");
    tap(&mut rt, "nav-homework");
    assert!(has(&rt, "homework-screen") && !has(&rt, "tt-add"));
}

#[test]
fn grid_shows_every_class_sized_by_its_duration() {
    let rt = timetable();
    for n in 1..=19 {
        assert!(has(&rt, &format!("period-p{n}")), "p{n} should be on the grid");
    }
    let ([_, gy, _, gh], _) = rt.presented("tt-grid").expect("grid");
    // Bounds are 09:00-15:00 padded by 30 min: a 7-hour = 420-minute day shown as 08:30-15:30.
    let per_min = gh / 420.0;
    let ([_, y1, _, h1], _) = rt.presented("period-p1").unwrap();
    let ([_, y2, _, h2], _) = rt.presented("period-p2").unwrap();
    assert!((h1 - 60.0 * per_min).abs() < 1.0, "p1 is 60 min: {h1} vs {}", 60.0 * per_min);
    assert!((h2 - 60.0 * per_min).abs() < 1.0);
    assert!((y1 - (gy + 30.0 * per_min)).abs() < 1.5, "p1 starts 30 min into the grid");
    assert!((y2 - y1 - 75.0 * per_min).abs() < 1.5, "p2 starts 75 min after p1 (09:00 -> 10:15)");
    // Days are side by side: Monday's block is left of Tuesday's.
    let ([x_mon, ..], _) = rt.presented("period-p1").unwrap();
    let ([x_tue, ..], _) = rt.presented("period-p5").unwrap();
    assert!(x_tue > x_mon + 20.0);
}

#[test]
fn today_column_has_the_now_line_only_inside_the_day() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.tab = Tab::Timetable;
    s.now_min = 11 * 60;
    let rt = rt_with(s);
    assert!(has(&rt, "now-line"));
    // The line sits at 11:00 on the 08:30-15:30 axis.
    let ([_, gy, _, gh], _) = rt.presented("tt-grid").unwrap();
    let ([_, ny, _, nh], _) = rt.presented("now-row").expect("now row");
    let expect = gy + gh * ((11.0 * 60.0 - 8.5 * 60.0) / 420.0);
    assert!((ny + nh / 2.0 - expect).abs() < 5.0, "line centre {} vs 11:00 at {expect}", ny + nh / 2.0);
    let mut s = State::new(model::sample(today()), today(), None);
    s.tab = Tab::Timetable;
    s.now_min = 22 * 60;
    assert!(!has(&rt_with(s), "now-line"), "clock outside the padded day");
    // 2026-12-19 is a Saturday: no weekend classes, so today's column isn't on screen.
    let sat = Date::parse("2026-12-19").unwrap();
    let mut s = State::new(model::sample(sat), sat, None);
    s.tab = Tab::Timetable;
    s.now_min = 11 * 60;
    assert!(!has(&rt_with(s), "now-line"));
}

#[test]
fn tapping_a_class_opens_it_for_editing() {
    let mut rt = timetable();
    tap(&mut rt, "period-p2");
    assert!(rt.state.period_sheet && has(&rt, "psheet") && has(&rt, "pdelete"));
    let f = rt.state.pform.as_ref().unwrap();
    assert_eq!((f.subject_id.as_str(), f.day, f.start, f.end), ("sub-eng", 0, 10 * 60 + 15, 11 * 60 + 15));
    assert_eq!(f.room.text, "108");
}

#[test]
fn tapping_empty_space_or_a_day_header_adds_a_class_on_that_day() {
    let mut rt = timetable();
    // Friday afternoon: nothing scheduled after 12:30.
    let (hx, _) = rt.find("day-4").unwrap();
    let ([_, gy, _, gh], _) = rt.presented("tt-grid").unwrap();
    let y = gy + gh * ((14.0 * 60.0 - 8.5 * 60.0) / 420.0);
    rt.pointer_down(hx, y);
    rt.pointer_up(hx, y);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.period_sheet, "tapping the empty gap opened the sheet");
    {
        let f = rt.state.pform.as_ref().unwrap();
        assert_eq!((f.target.as_deref(), f.day), (None, 4));
        assert!(!has(&rt, "pdelete"));
    }
    tap(&mut rt, "pcancel");
    tap(&mut rt, "day-1");
    assert_eq!(rt.state.pform.as_ref().unwrap().day, 1, "a different default day starts a fresh form");
}

#[test]
fn fab_adds_on_the_selected_day() {
    let mut rt = timetable();
    tap(&mut rt, "tt-add");
    assert_eq!(rt.state.pform.as_ref().unwrap().day, 3, "today is Thursday");
}

#[test]
fn new_class_saves_and_appears_on_the_grid() {
    let mut rt = timetable();
    tap(&mut rt, "day-4");
    tap(&mut rt, "pday-4");
    // Friday 13:00-14:00: 09:00 + 4h, then end 10:00 + 4h.
    for _ in 0..4 {
        tap(&mut rt, "start-p60");
        tap(&mut rt, "end-p60");
    }
    rt.state.pform.as_mut().unwrap().room = TextEdit::new("  Gym ");
    tap(&mut rt, "psave");
    assert!(!rt.state.period_sheet && rt.state.pform.is_none());
    let new = rt.state.data.periods.last().unwrap().clone();
    assert_eq!((new.day, new.start.as_str(), new.end.as_str(), new.room.as_str()), (4, "13:00", "14:00", "Gym"));
    assert!(has(&rt, &format!("period-{}", new.id)));
    assert_eq!(rt.state.toast.as_deref(), Some("Class added"));
}

#[test]
fn bad_times_and_overlaps_are_rejected_with_a_message() {
    let mut rt = timetable();
    tap(&mut rt, "day-0");
    // End before start.
    tap(&mut rt, "end-m60");
    tap(&mut rt, "end-m15");
    tap(&mut rt, "psave");
    assert_eq!(rt.state.pform.as_ref().unwrap().error, Some("End time must be after start"));
    // Overlap: Monday 09:00-10:00 is taken by p1.
    tap(&mut rt, "end-p60");
    tap(&mut rt, "end-p15");
    tap(&mut rt, "psave");
    assert_eq!(rt.state.pform.as_ref().unwrap().error, Some("That slot overlaps another class"));
    assert!(rt.state.period_sheet);
    assert_eq!(rt.state.data.periods.len(), 19);
    // Moving the slot to a free time clears it on save.
    tap(&mut rt, "start-p60"); // 10:00
    tap(&mut rt, "end-p60"); // 11:15 -> 11:15 collides with p2 (10:15-11:15)? start 10:00 < 11:15 and end > 10:15: still overlaps
    tap(&mut rt, "psave");
    assert_eq!(rt.state.pform.as_ref().unwrap().error, Some("That slot overlaps another class"));
}

#[test]
fn editing_a_class_can_keep_its_own_slot_but_delete_needs_confirmation() {
    let mut rt = timetable();
    tap(&mut rt, "period-p1");
    tap(&mut rt, "psave");
    assert!(!rt.state.period_sheet, "saving an unchanged class doesn't clash with itself");
    tap(&mut rt, "period-p1");
    {
        let (sx, sy) = rt.find("psheet-scroll").unwrap();
        for _ in 0..8 {
            rt.wheel(sx, sy, -400.0);
            rt.frame(1.0 / 60.0);
        }
    }
    tap(&mut rt, "pdelete");
    assert!(rt.state.data.find_period("p1").is_some());
    tap(&mut rt, "pdelete");
    assert!(rt.state.data.find_period("p1").is_none());
    assert_eq!(rt.state.data.tombstones.len(), 1);
    assert!(!has(&rt, "period-p1"));
}

#[test]
fn empty_timetable_offers_to_add_a_class() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.data.periods.clear();
    s.tab = Tab::Timetable;
    let mut rt = rt_with(s);
    assert!(has(&rt, "tt-empty") && !has(&rt, "tt-add"));
    tap(&mut rt, "tt-empty-add");
    assert!(rt.state.period_sheet);
}

#[test]
fn the_clock_and_the_toast_are_driven_by_tick() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.data.settings.reminders_enabled = false; // reminders have their own tests
    let noon = (today(), 12 * 60);
    assert!(s.tick(0.0, noon), "a new minute changes the view");
    assert_eq!(s.now_min, 720);
    assert!(!s.tick(1.0, noon), "same minute, nothing to do");
    // Midnight rolls the date over.
    assert!(s.tick(2.0, (today().add_days(1), 0)));
    assert_eq!(s.today, today().add_days(1));
    // A toast gets a 3 s deadline when first seen, and is cleared at it.
    s.toast = Some("hi".into());
    assert!(!s.tick(10.0, (s.today, 0)));
    assert_eq!(s.toast_until, Some(10.0 + TOAST_SECS));
    assert!(!s.tick(12.9, (s.today, 0)) && s.toast.is_some());
    assert!(s.tick(13.0, (s.today, 0)));
    assert!(s.toast.is_none() && s.toast_until.is_none());
    // Dismissing early drops the deadline.
    s.toast = Some("again".into());
    s.tick(20.0, (s.today, 0));
    s.toast = None;
    s.tick(21.0, (s.today, 0));
    assert!(s.toast_until.is_none());
}

#[test]
fn fab_and_toast_sit_at_the_bottom() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.tab = Tab::Timetable;
    s.toast = Some("Class added".into());
    let rt = rt_with(s);
    let ([fx, fy, fw, fh], _) = rt.presented("tt-add").expect("fab");
    assert!(fx + fw > W - 40.0 && fy + fh < H - NAV_H && fy > H / 2.0, "bottom right, above the bar: {fx},{fy}");
    let ([tx, ty, tw, th], _) = rt.presented("toast").expect("toast");
    assert!(tx < 20.0 && tx + tw > W - 20.0, "spans the width");
    assert!(ty + th <= H - NAV_H && ty > H / 2.0, "just above the bar: {ty}");
}

// ---------------------------------------------------------------- reminders

fn posted() -> Vec<reminders::Reminder> {
    crate::os::POSTED.with(|p| p.borrow().clone())
}

fn clear_posted() {
    crate::os::POSTED.with(|p| p.borrow_mut().clear());
    crate::os::REQUESTS.with(|r| *r.borrow_mut() = 0);
}

fn requests() -> u32 {
    crate::os::REQUESTS.with(|r| *r.borrow())
}

/// A state on Thursday 2026-12-17 with the sample data (reminders on: 15 min, 1 day).
fn reminder_state() -> State {
    clear_posted();
    State::new(model::sample(today()), today(), None)
}

#[test]
fn a_due_class_and_due_homework_reach_the_os_once() {
    let mut s = reminder_state();
    // 08:50: History starts at 09:00 (Thursday, p13). h2 is due today, h3 tomorrow (both have reminders on).
    assert!(s.tick(0.0, (today(), 8 * 60 + 50)));
    let bodies: Vec<_> = s.outbox.iter().map(|r| r.body.as_str()).collect();
    assert_eq!(
        bodies,
        ["Class in 10 min: History (305)", "Homework due today: Lab write-up: pendulum", "Homework due in 1 day(s): Read acts 1–2 of Hamlet"]
    );
    assert_eq!(s.toast.as_deref(), Some("Class in 10 min: History (305) (+2 more)"));
    assert_eq!(s.flush_outbox(), 3);
    assert_eq!(posted().len(), 3);
    assert_eq!(posted()[0].kind, reminders::Kind::Class);
    assert!(s.outbox.is_empty());
    // A minute later: nothing repeats.
    s.toast = None;
    s.tick(60.0, (today(), 8 * 60 + 51));
    assert!(s.outbox.is_empty() && s.toast.is_none());
}

#[test]
fn nothing_fires_while_reminders_are_off() {
    let mut s = reminder_state();
    s.data.settings.reminders_enabled = false;
    s.tick(0.0, (today(), 8 * 60 + 50));
    assert!(s.outbox.is_empty() && s.toast.is_none());
}

#[test]
fn the_seen_list_survives_a_restart() {
    clear_posted();
    let dir = std::env::temp_dir().join(format!("homeroom-seen-{}", std::process::id()));
    let path = dir.join("homework.json");
    let mut s = State::new(model::sample(today()), today(), Some(path.clone()));
    s.tick(0.0, (today(), 8 * 60 + 50));
    assert_eq!(s.seen.len(), 3);
    let text = std::fs::read_to_string(dir.join("reminders-seen.json")).expect("seen file written");
    let back: reminders::Seen = serde_json::from_str(&text).unwrap();
    assert_eq!(back, s.seen);
    // A restarted app with the same file doesn't repeat them.
    let mut again = State::new(model::sample(today()), today(), Some(path));
    again.seen = back;
    again.tick(0.0, (today(), 8 * 60 + 52));
    assert!(again.outbox.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_tab_switch_and_steppers_change_the_rules() {
    let mut rt = rt_with(reminder_state());
    tap(&mut rt, "nav-settings");
    assert!(has(&rt, "settings-screen") && has(&rt, "rem-master") && has(&rt, "rem-class-p"));
    tap(&mut rt, "rem-class-p");
    assert_eq!(rt.state.data.settings.class_reminder_minutes, Some(20));
    for _ in 0..4 {
        tap(&mut rt, "rem-class-m");
    }
    assert_eq!(rt.state.data.settings.class_reminder_minutes, Some(0));
    tap(&mut rt, "rem-class-m");
    assert_eq!(rt.state.data.settings.class_reminder_minutes, None, "below 0 = off");
    tap(&mut rt, "rem-hw-p");
    assert_eq!(rt.state.data.settings.homework_reminder_days, Some(2));
    tap(&mut rt, "rem-ex-p");
    assert_eq!(rt.state.data.settings.exam_reminder_days, Some(2));
    tap(&mut rt, "rem-ex-m");
    tap(&mut rt, "rem-ex-m");
    tap(&mut rt, "rem-ex-m");
    assert_eq!(rt.state.data.settings.exam_reminder_days, None, "2 → 1 → 0 → off");
    // Master off hides the steppers; on again restores defaults and re-checks.
    tap(&mut rt, "rem-master");
    assert!(!rt.state.data.settings.reminders_enabled && !has(&rt, "rem-class-p"));
    tap(&mut rt, "rem-master");
    assert!(rt.state.data.settings.reminders_enabled && rt.state.recheck);
    assert_eq!(rt.state.data.settings.class_reminder_minutes, Some(15), "off categories come back at their default");
}

#[test]
fn turning_reminders_on_asks_for_notification_permission_unless_it_has_it() {
    let mut s = reminder_state();
    s.data.settings.reminders_enabled = false;
    s.perm = os::Perm::NotAsked;
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "rem-master");
    assert_eq!(requests(), 1);
    assert!(rt.state.perm_pending);
    // Already allowed: no prompt.
    let mut s = reminder_state();
    s.data.settings.reminders_enabled = false;
    s.perm = os::Perm::Allowed;
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "rem-master");
    assert_eq!(requests(), 0);
    // The explicit button asks too (when not yet allowed).
    let mut s = reminder_state();
    s.perm = os::Perm::NotAsked;
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
    scroll_to_end_of(&mut rt, "settings-screen");
    tap(&mut rt, "rem-perm");
    assert_eq!(requests(), 1);
}

#[test]
fn test_notification_goes_through_the_same_path() {
    let mut s = reminder_state();
    s.perm = os::Perm::Allowed;
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
    scroll_to_end_of(&mut rt, "settings-screen");
    tap(&mut rt, "rem-test");
    assert_eq!(rt.state.toast.as_deref(), Some("Test notification sent"));
    assert_eq!(rt.state.flush_outbox(), 1);
    assert_eq!(posted()[0].kind, reminders::Kind::Test);
    rt.state.perm = os::Perm::Denied;
    rt.state.send_test_notification();
    assert_eq!(rt.state.toast.as_deref(), Some("Notifications are blocked in system settings"));
}

#[test]
fn the_bell_on_a_card_toggles_that_items_reminder() {
    let mut rt = rt_with(reminder_state());
    assert_eq!(rt.state.data.find("h2").unwrap().reminder_days_before, Some(1));
    assert_eq!(rt.state.data.find("h4").unwrap().reminder_days_before, None);
    tap(&mut rt, "bell-h4");
    assert_eq!(rt.state.data.find("h4").unwrap().reminder_days_before, Some(1), "on = category default");
    tap(&mut rt, "bell-h4");
    assert_eq!(rt.state.data.find("h4").unwrap().reminder_days_before, None);
    // Master off: the bell only explains.
    rt.state.data.settings.reminders_enabled = false;
    tap(&mut rt, "bell-h4");
    assert_eq!(rt.state.data.find("h4").unwrap().reminder_days_before, None);
    assert_eq!(rt.state.toast.as_deref(), Some("Reminders are off — turn them on in Settings"));
}

#[test]
fn tapping_a_notification_opens_what_it_was_about() {
    let mut s = reminder_state();
    s.tab = Tab::Settings;
    s.open_from_notification("homework", "h3");
    assert!(s.tab == Tab::Homework && s.sheet_open);
    assert_eq!(s.form.as_ref().unwrap().target.as_deref(), Some("h3"));
    s.close_sheet();
    s.open_from_notification("class", "p13");
    assert!(s.tab == Tab::Timetable && s.period_sheet);
    assert_eq!(s.pform.as_ref().unwrap().target.as_deref(), Some("p13"));
    s.close_period_sheet();
    s.open_from_notification("test", "test");
    assert!(s.tab == Tab::Settings);
    // Items that no longer exist, or unknown kinds, do nothing.
    s.tab = Tab::Timetable;
    s.open_from_notification("homework", "gone");
    s.open_from_notification("what", "h1");
    assert!(s.tab == Tab::Timetable && !s.sheet_open);
}

// ---------------------------------------------------------------- exams

fn press_back(rt: &mut Runtime<State>) {
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_exams_tab_groups_upcoming_and_graded_and_filters_by_subject() {
    let mut rt = app();
    tap(&mut rt, "nav-exams");
    for id in ["ex1", "ex2", "ex3", "ex4"] {
        assert!(has(&rt, &format!("card-{id}")), "{id} listed");
    }
    // Physics only: the midterm.
    tap(&mut rt, "esub-sub-phy");
    assert!(has(&rt, "card-ex3"));
    assert!(!has(&rt, "card-ex1") && !has(&rt, "card-ex4"));
    tap(&mut rt, "esub-all");
    assert!(has(&rt, "card-ex1"));
}

#[test]
fn a_new_exam_is_validated_like_the_web_form() {
    let mut rt = app();
    tap(&mut rt, "nav-exams");
    tap(&mut rt, "exam-add");
    assert!(rt.state.exam_sheet);
    // The category default (1 day) is preset, the total starts at 100.
    assert_eq!(rt.state.eform.as_ref().unwrap().reminder.text, "1");
    assert_eq!(rt.state.eform.as_ref().unwrap().total.text, "100");

    tap(&mut rt, "esave");
    assert_eq!(rt.state.eform.as_ref().unwrap().error.as_deref(), Some("Add a title"));
    rt.state.eform.as_mut().unwrap().title = TextEdit::new("Unit test");
    rt.state.eform.as_mut().unwrap().total = TextEdit::new("0");
    tap(&mut rt, "esave");
    assert_eq!(rt.state.eform.as_ref().unwrap().error.as_deref(), Some("Total must be above zero"));
    rt.state.eform.as_mut().unwrap().total = TextEdit::new("40");
    rt.state.eform.as_mut().unwrap().score = TextEdit::new("41");
    tap(&mut rt, "esave");
    assert_eq!(rt.state.eform.as_ref().unwrap().error.as_deref(), Some("Score must be between 0 and 40"));
    rt.state.eform.as_mut().unwrap().score = TextEdit::new("");
    tap(&mut rt, "esave");
    assert!(!rt.state.exam_sheet, "saved");
    assert_eq!(rt.state.toast.as_deref(), Some("Exam added"));
    let e = &rt.state.data.exams[0];
    assert_eq!((e.title.as_str(), e.total, e.score, e.reminder_days_before), ("Unit test", 40.0, None, Some(1)));
    assert_eq!(e.date, today().to_string(), "defaults to today");
}

#[test]
fn grading_moves_an_exam_to_graded_and_stops_its_reminder() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.data.set_exam_reminder("ex3", true);
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-exams");
    tap(&mut rt, "open-ex3");
    assert_eq!(rt.state.eform.as_ref().unwrap().target.as_deref(), Some("ex3"));
    rt.state.eform.as_mut().unwrap().score = TextEdit::new("45.5");
    tap(&mut rt, "esave");
    let e = rt.state.data.find_exam("ex3").unwrap();
    assert_eq!(e.score, Some(45.5));
    assert_eq!(e.percent(), Some(76));
    assert!(reminders::due(&rt.state.data, &reminders::Seen::new(), today(), 8 * 60).iter().all(|r| r.item_id != "ex3"));
}

#[test]
fn deleting_an_exam_needs_a_second_press() {
    let mut rt = app();
    tap(&mut rt, "nav-exams");
    tap(&mut rt, "open-ex4");
    scroll_to_end_of(&mut rt, "esheet-scroll");
    tap(&mut rt, "edelete");
    assert!(rt.state.data.find_exam("ex4").is_some(), "armed, not deleted");
    tap(&mut rt, "edelete");
    assert!(rt.state.data.find_exam("ex4").is_none());
    assert_eq!(rt.state.data.tombstones.last().map(|t| t.id.as_str()), Some("ex4"));
}

#[test]
fn the_exam_bell_toggles_and_exam_reminders_fire_once() {
    let mut s = reminder_state();
    s.tab = Tab::Exams;
    let mut rt = rt_with(s);
    // ex3 (Mechanics midterm) is 3 days out; the default is 1 day, so the bell sets 1 day: not yet due.
    tap(&mut rt, "bell-ex3");
    assert_eq!(rt.state.data.find_exam("ex3").unwrap().reminder_days_before, Some(1));
    rt.state.data.settings.exam_reminder_days = Some(3);
    rt.state.data.set_exam_reminder("ex3", true);
    assert!(rt.state.tick(0.0, (today(), 8 * 60 + 5)));
    assert!(rt.state.outbox.iter().any(|r| r.kind == reminders::Kind::Exam && r.body == "Exam due in 3 day(s): Mechanics midterm"));
    // Once per day.
    let before = rt.state.outbox.len();
    rt.state.tick(1.0, (today(), 8 * 60 + 6));
    assert_eq!(rt.state.outbox.len(), before);
    tap(&mut rt, "bell-ex3");
    assert_eq!(rt.state.data.find_exam("ex3").unwrap().reminder_days_before, None);
}

#[test]
fn a_notification_for_an_exam_opens_its_sheet() {
    let mut s = reminder_state();
    s.open_from_notification("exam", "ex3");
    assert!(s.tab == Tab::Exams && s.exam_sheet);
    assert_eq!(s.eform.as_ref().unwrap().target.as_deref(), Some("ex3"));
}

#[test]
fn a_backups_exams_and_attendance_come_through_with_the_per_subject_target() {
    let backup = r#"{"format":"homeroom-backup","version":1,"data":{"semesters":[{"id":"q","name":"Q"}],"activeSemesterId":"q",
        "subjects":[{"id":"s","name":"X","color":"pine","attendanceTarget":80,"semesterId":"q"}],"periods":[],"homework":[],
        "exams":[{"id":"e","subjectId":"s","title":"T","date":"2026-12-20","score":null,"total":40,"reminderDaysBefore":null}],
        "attendance":[{"id":"a","subjectId":"s","date":"2026-12-10","status":"late","note":""}],"settings":{}}}"#;
    let d = backup::parse(backup).unwrap().data;
    assert_eq!((d.exams.len(), d.attendance.len(), d.subjects[0].attendance_target), (1, 1, 80));
}

// ---------------------------------------------------------------- attendance

#[test]
fn attendance_lists_subjects_and_opens_a_month() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    assert!(has(&rt, "att-sub-math") && has(&rt, "att-sub-his"));
    tap(&mut rt, "att-sub-his");
    assert_eq!(rt.state.att_subject.as_deref(), Some("sub-his"));
    assert_eq!(rt.state.att_month, today().first_of_month());
    assert_eq!(rt.state.att_picked, today());
    // Thursday is a History day: the mark buttons show.
    assert!(has(&rt, "mark-present") && has(&rt, "mark-absent"));
    tap(&mut rt, "att-prev-month");
    assert_eq!(rt.state.att_month.to_string(), "2026-11-01");
    tap(&mut rt, "att-next-month");
    tap(&mut rt, "att-next-month");
    assert_eq!(rt.state.att_month.to_string(), "2027-01-01");
}

#[test]
fn marking_a_day_records_it_and_changes_the_percentage() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-sub-his");
    let before = study::stats(&rt.state.data.attendance, Some("sub-his"));
    tap(&mut rt, "mark-absent");
    assert_eq!(rt.state.toast.as_deref(), Some("Absent recorded"));
    let after = study::stats(&rt.state.data.attendance, Some("sub-his"));
    assert_eq!(after.absent, before.absent + 1);
    assert!(after.percent < before.percent);
    assert_eq!(rt.state.data.record_for("sub-his", "2026-12-17").unwrap().status, model::AttendanceStatus::Absent);
    // Marking again replaces the status; there is still one record for the day.
    tap(&mut rt, "mark-late");
    let n = rt.state.data.attendance.iter().filter(|r| r.subject_id == "sub-his" && r.date == "2026-12-17").count();
    assert_eq!(n, 1);
    assert_eq!(rt.state.data.record_for("sub-his", "2026-12-17").unwrap().status, model::AttendanceStatus::Late);
}

#[test]
fn a_day_without_a_class_offers_no_marks_but_a_marked_one_does() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-sub-his");
    // 18 Dec is a Friday: History is on the timetable (p19). 19 Dec is a Saturday: not.
    rt.state.att_picked = today().add_days(2);
    tap(&mut rt, "att-prev-month");
    tap(&mut rt, "att-next-month");
    assert!(!has(&rt, "mark-present"));
    // A record on an off-day (e.g. a make-up class) keeps its buttons.
    let now = rt.state.stamp();
    rt.state.data.upsert_attendance("sub-his", today().add_days(2), model::AttendanceStatus::Present, now);
    tap(&mut rt, "att-prev-month");
    tap(&mut rt, "att-next-month");
    assert!(has(&rt, "mark-present"));
}

#[test]
fn back_leaves_the_subject_instead_of_the_app() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-sub-math");
    assert!(rt.state.att_subject.is_some());
    press_back(&mut rt);
    assert!(rt.state.att_subject.is_none(), "the Back gesture returns to the list");
    assert!(has(&rt, "att-sub-math"));
    // The on-screen button does the same.
    tap(&mut rt, "att-sub-math");
    tap(&mut rt, "att-back");
    assert!(rt.state.att_subject.is_none());
}

#[test]
fn the_five_tabs_all_fit_and_switch() {
    let mut rt = app();
    for (key, tab) in [
        ("nav-exams", Tab::Exams),
        ("nav-attendance", Tab::Attendance),
        ("nav-settings", Tab::Settings),
        ("nav-timetable", Tab::Timetable),
        ("nav-homework", Tab::Homework),
    ] {
        tap(&mut rt, key);
        assert!(rt.state.tab == tab);
    }
}

// ---------------------------------------------------------------- closed-app reminders

fn bg_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("homeroom-bg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plan_on_disk(dir: &std::path::Path) -> Vec<background::Planned> {
    serde_json::from_str(&std::fs::read_to_string(dir.join("alarms.json")).unwrap()).unwrap()
}

#[test]
fn the_plan_is_written_for_kotlin_and_rewritten_only_when_it_changes() {
    let dir = bg_dir("plan");
    let mut s = State::new(model::sample(today()), today(), Some(dir.join("homework.json")));
    let now = background::local_ms(today(), 8 * 60, 0);
    s.sync_background(now, 0);
    let plan = plan_on_disk(&dir);
    assert!(!plan.is_empty() && plan.windows(2).all(|w| w[0].at <= w[1].at));
    assert_eq!(plan[0].key, "class:p13");

    // Unchanged → not rewritten (the file's contents stay, even if we corrupt it to check).
    std::fs::write(dir.join("alarms.json"), "[]").unwrap();
    s.sync_background(now, 0);
    assert_eq!(std::fs::read_to_string(dir.join("alarms.json")).unwrap(), "[]");

    // Marking homework done removes its entries from the plan.
    s.toggle("h3");
    s.sync_background(now, 0);
    assert!(plan_on_disk(&dir).iter().all(|p| p.key != "h3"));
    // Reminders off → empty plan.
    s.set_reminders_master(false);
    s.sync_background(now, 0);
    assert!(plan_on_disk(&dir).is_empty());
}

#[test]
fn the_background_test_button_plans_one_notification_a_minute_out() {
    let dir = bg_dir("test");
    let mut s = State::new(model::sample(today()), today(), Some(dir.join("homework.json")));
    let now = background::local_ms(today(), 8 * 60, 0);
    s.bg_test = Some(now + 60_000);
    s.sync_background(now, 0);
    let plan = plan_on_disk(&dir);
    let t = plan.iter().find(|p| p.key == "bgtest").expect("test entry");
    assert_eq!((t.at, t.kind.as_str()), (now + 60_000, "test"));
    // After it has passed it drops out and the state forgets it.
    s.sync_background(now + 130_000, 0);
    assert!(s.bg_test.is_none());
    assert!(plan_on_disk(&dir).iter().all(|p| p.key != "bgtest"));
}

#[test]
fn what_kotlin_showed_is_not_shown_again_and_a_tap_opens_the_item() {
    let dir = bg_dir("fired");
    let mut s = reminder_state();
    s.path = Some(dir.join("homework.json"));
    // Kotlin showed h3's reminder and the 09:00 class while the app was closed.
    std::fs::write(dir.join("fired-1.txt"), "h3\t2026-12-18:2026-12-17\n").unwrap();
    std::fs::write(dir.join("fired-2.txt"), "class:p13\t2026-12-17\n").unwrap();
    std::fs::write(dir.join("alarm-status.txt"), "7 alarm(s), exact").unwrap();
    s.tick(0.0, (today(), 8 * 60 + 50));
    assert!(s.outbox.iter().all(|r| r.item_id != "h3" && r.item_id != "p13"), "already shown by the receiver");
    assert!(s.outbox.iter().any(|r| r.item_id == "h2"), "h2 was not");
    assert!(!dir.join("fired-1.txt").exists() && !dir.join("fired-2.txt").exists(), "consumed");
    assert_eq!(s.bg_status, "7 alarm(s), exact");
    // It was also persisted, so a restart agrees.
    let saved: reminders::Seen = serde_json::from_str(&std::fs::read_to_string(dir.join("reminders-seen.json")).unwrap()).unwrap();
    assert_eq!(saved.get("h3").map(String::as_str), Some("2026-12-18:2026-12-17"));

    // A tap on a notification shown while closed.
    std::fs::write(dir.join("open-request.txt"), "exam\tex3\n").unwrap();
    s.tick(1.0, (today(), 8 * 60 + 51));
    assert!(s.tab == Tab::Exams && s.exam_sheet);
    assert!(!dir.join("open-request.txt").exists());
}

#[test]
fn the_settings_card_summarises_the_plan() {
    let mut rt = rt_with(reminder_state());
    rt.state.sync_background(background::local_ms(today(), 8 * 60, 0), 0);
    tap(&mut rt, "nav-settings");
    assert!(has(&rt, "bg-summary") && has(&rt, "bg-test") && has(&rt, "bg-status"));
    scroll_to_end_of(&mut rt, "settings-screen"); // the button is below the fold on a small phone
    tap(&mut rt, "bg-test");
    assert!(rt.state.bg_test.is_some());
    assert!(rt.state.toast.as_deref().unwrap_or("").contains("leave the app"));
}

// ---------------------------------------------------------------- backup: import, export, semesters

/// A real `homeroom-backup`, written by the web app's own `createSampleData` (see README): two
/// semesters, a second semester's subject with every record kind, non-default settings, tombstones
/// and fields this build has never heard of.
const WEB_BACKUP: &str = include_str!("../tests/fixtures/web-backup.json");

/// JSON numbers compare by representation (`50` ≠ `50.0`); the web app and serde print them
/// differently, so compare them as numbers.
fn canon(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::Number(n) => Value::from(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.iter().map(canon).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), canon(v))).collect()),
        other => other.clone(),
    }
}

fn web_data() -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(WEB_BACKUP).unwrap()["data"].clone()
}

#[test]
fn a_web_backup_survives_import_and_export_unchanged() {
    let parsed = backup::parse(WEB_BACKUP).expect("the web app's own file parses");
    assert_eq!(parsed.exported_at.as_deref(), Some("2026-03-11T10:00:00.000Z"));
    let d = &parsed.data;
    assert_eq!((d.semesters.len(), d.subjects.len(), d.periods.len(), d.homework.len(), d.exams.len(), d.attendance.len()), (2, 8, 20, 7, 5, 77));
    assert_eq!(d.settings.student_name, "Alex Rivera");
    assert_eq!(d.settings.theme, "dark");
    assert!(d.settings.sample_banner_dismissed);
    assert_eq!(d.rev, 1_773_223_200_000);

    // Export what we read and compare it with what the web app wrote: every field, including the
    // ones this build doesn't know (`futureTopLevel`, `futureSetting`, `futureSubjectField`).
    let out: serde_json::Value = serde_json::from_str(&backup::export(d, 1_773_300_000_000)).unwrap();
    assert_eq!(out["format"], "homeroom-backup");
    assert_eq!(out["version"], 1);
    assert_eq!(canon(&out["data"]), canon(&web_data()), "nothing lost or invented");
    {
        let kept = "futureTopLevel";
        assert!(out["data"].get(kept).is_some(), "{kept}");
    }
    assert_eq!(out["data"]["settings"]["futureSetting"], "keep me");
    assert_eq!(out["data"]["subjects"][7]["futureSubjectField"]["a"], 1);
    // And the output is itself a valid backup.
    assert_eq!(backup::parse(&backup::export(d, 5)).unwrap().data, *d);
}

#[test]
fn export_names_the_file_like_the_web_app_and_stamps_it() {
    assert_eq!(backup::file_name(1_773_223_200_000), "homeroom-backup-2026-03-11.json");
    let v: serde_json::Value = serde_json::from_str(&backup::export(&model::sample(today()), 1_773_223_200_123)).unwrap();
    assert_eq!(v["exportedAt"], "2026-03-11T10:00:00.123Z");
    assert_eq!(backup::pretty_stamp("2026-03-11T10:00:00.123Z"), "11 Mar 2026, 10:00 UTC");
    assert_eq!(backup::pretty_stamp("whenever"), "whenever");
}

#[test]
fn bad_files_are_refused_with_the_web_apps_messages() {
    let parse = |t: &str| backup::parse(t).unwrap_err();
    assert_eq!(parse("{nope"), "That file isn't valid JSON");
    assert_eq!(parse("[]"), "That isn't a Homeroom backup");
    assert_eq!(parse(r#"{"format":"other","version":1}"#), "That isn't a Homeroom backup");
    assert_eq!(parse(r#"{"format":"homeroom-backup","version":2}"#), "Unsupported backup version (2)");
    assert_eq!(parse(r#"{"format":"homeroom-backup"}"#), "Unsupported backup version (undefined)");
    assert_eq!(parse(r#"{"format":"homeroom-backup","version":1}"#), "Backup is missing its data");
    // Each missing collection is named, and a truncated file never imports as "empty".
    for key in ["semesters", "subjects", "periods", "homework", "exams", "attendance"] {
        let mut v: serde_json::Value = serde_json::from_str(WEB_BACKUP).unwrap();
        v["data"].as_object_mut().unwrap().remove(key);
        assert_eq!(parse(&v.to_string()), format!("Backup is missing \"{key}\""));
    }
    let mut v: serde_json::Value = serde_json::from_str(WEB_BACKUP).unwrap();
    v["data"].as_object_mut().unwrap().remove("activeSemesterId");
    assert_eq!(parse(&v.to_string()), "Backup is missing its active semester");
    let mut v: serde_json::Value = serde_json::from_str(WEB_BACKUP).unwrap();
    v["data"]["settings"] = serde_json::Value::Null;
    assert_eq!(parse(&v.to_string()), "Backup is missing its settings");
    // Optional parts default, as in the web app.
    let mut v: serde_json::Value = serde_json::from_str(WEB_BACKUP).unwrap();
    let o = v["data"].as_object_mut().unwrap();
    o.remove("tombstones");
    o.remove("rev");
    let d = backup::parse(&v.to_string()).unwrap().data;
    assert_eq!((d.tombstones.len(), d.rev), (0, 0));
    // A record that doesn't fit the model is an error, not a silent default.
    let mut v: serde_json::Value = serde_json::from_str(WEB_BACKUP).unwrap();
    v["data"]["homework"][0]["priority"] = "urgent".into();
    assert!(parse(&v.to_string()).starts_with("This backup has data Homeroom can't read"));
}

#[test]
fn replacing_tombstones_what_the_backup_lacks_and_moves_rev_past_both() {
    let cur = model::sample(today());
    let mut cur = Data { rev: 9_000, tombstones: vec![model::Tombstone { id: "old".into(), at: 100 }], ..cur };
    cur.semesters[0].id = "sem-sample".into();
    let incoming = backup::parse(WEB_BACKUP).unwrap().data;
    let next = backup::apply(&cur, incoming.clone(), 5_000_000_000_000);
    // Everything in the backup is now the data (the sample's ids overlap the web sample's).
    assert_eq!(next.subjects, incoming.subjects);
    assert_eq!(next.homework, incoming.homework);
    assert_eq!(next.settings, incoming.settings);
    // The sample's homework h1..h6 aren't in the web backup: tombstoned at `now`.
    let tomb = |id: &str| next.tombstones.iter().find(|t| t.id == id).map(|t| t.at);
    assert_eq!(tomb("h1"), Some(5_000_000_000_000));
    assert_eq!(tomb("old"), Some(100), "earlier tombstones are kept");
    assert_eq!(tomb("gone-2"), Some(1_760_000_001_234), "the backup's tombstones too");
    assert_eq!(tomb("sub-math"), None, "ids the backup carries aren't tombstoned");
    assert_eq!(next.rev, 5_000_000_000_000);
    // `rev` never goes backwards: a device ahead of the clock keeps its own.
    let ahead = Data { rev: 9_000_000_000_000, ..cur };
    assert_eq!(backup::apply(&ahead, incoming, 5_000_000_000_000).rev, 9_000_000_000_000);
}

#[test]
fn only_the_active_semester_shows_and_the_switcher_changes_it() {
    let mut s = State::new(backup::parse(WEB_BACKUP).unwrap().data, today(), None);
    assert_eq!(s.data.active_semester_id, "sem-sample");
    assert_eq!(s.data.subjects_in_scope().len(), 7, "Art belongs to the other semester");
    assert!(s.data.find("hw-art").is_some() && !s.data.homework_in_scope().iter().any(|h| h.id == "hw-art"));
    assert!(!s.data.exams_in_scope().iter().any(|e| e.id == "ex-art"));
    assert!(!s.data.attendance_in_scope().iter().any(|a| a.id == "att-art-1"));
    assert!(!s.data.periods_in_scope().iter().any(|p| p.id == "per-art"));
    // Reminders and the closed-app plan only see this semester too.
    s.data.exams.iter_mut().find(|e| e.id == "ex-art").unwrap().score = None;
    s.data.exams.iter_mut().find(|e| e.id == "ex-art").unwrap().date = today().add_days(2).to_string();
    s.data.settings = reminders::Settings::on();
    let due = reminders::due(&s.data, &Seen::new(), today(), 7 * 60 + 40);
    assert!(!due.iter().any(|r| r.item_id == "ex-art"));
    let plan = background::plan(&s.data, &Seen::new(), today(), 1_000, 0);
    assert!(!plan.iter().any(|p| p.id == "ex-art" || p.id == "per-art"));

    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
    assert!(has(&rt, "sem-sem-sample") && has(&rt, "sem-sem-old"));
    tap(&mut rt, "sem-sem-old");
    assert_eq!(rt.state.data.active_semester_id, "sem-old");
    tap(&mut rt, "nav-exams");
    assert_eq!(rt.state.data.exams_in_scope().len(), 1);
    assert_eq!(rt.state.data.subjects_in_scope().len(), 1);
    let due = reminders::due(&rt.state.data, &Seen::new(), today(), 7 * 60 + 40);
    assert!(due.iter().any(|r| r.item_id == "ex-art"), "the reminder follows the semester");
}

fn import_file(rt: &mut Runtime<State>, name: &str, bytes: &[u8]) {
    if rt.state.tab != Tab::Settings {
        tap(rt, "nav-settings");
    }
    tap(rt, "bk-import");
    let (kind, _) = rt.file_dialog().expect("the picker opens");
    assert_eq!(kind, rune::FileDialogKind::Open);
    assert!(rt.file_dialog_handles(), "handle-based, so Android's document picker works");
    rt.resolve_file_dialog_handle(Some(rune::FileHandle::from_bytes(name, bytes.to_vec()))).unwrap();
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("homeroom-bk-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn importing_a_file_asks_first_then_replaces_and_can_be_undone() {
    let dir = scratch("import");
    let path = dir.join("homework.json");
    let before = model::sample(today());
    let mut rt = rt_with(State::new(before.clone(), today(), Some(path.clone())));
    import_file(&mut rt, "homeroom-backup-2026-03-11.json", WEB_BACKUP.as_bytes());
    // Step one changed nothing; the dialog names the backup.
    assert!(has(&rt, "import-dialog") && has(&rt, "import-confirm") && has(&rt, "import-when"));
    assert_eq!(rt.state.data, before);
    assert!(rt.state.import_pending.as_ref().unwrap().parsed.exported_at.is_some());

    // Back/Escape dismisses it, still unchanged.
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.import_pending.is_none() && !has(&rt, "import-dialog"));
    assert_eq!(rt.state.data, before);

    import_file(&mut rt, "b.json", WEB_BACKUP.as_bytes());
    tap(&mut rt, "import-cancel");
    assert!(rt.state.import_pending.is_none() && rt.state.data == before);

    import_file(&mut rt, "b.json", WEB_BACKUP.as_bytes());
    tap(&mut rt, "import-confirm");
    assert!(!has(&rt, "import-dialog"));
    let d = &rt.state.data;
    assert_eq!((d.semesters.len(), d.subjects.len(), d.attendance.len()), (2, 8, 77));
    assert_eq!(d.settings.student_name, "Alex Rivera");
    assert!(rt.state.backup_msg.as_ref().is_some_and(|(err, m)| !err && m.contains("Imported b.json")));
    // The old data is kept on disk, and the new data is saved.
    let kept: Data = Data::from_json(&std::fs::read_to_string(dir.join("homework.before-import.json")).unwrap()).unwrap();
    assert_eq!(kept, before);
    let saved = load(&path).unwrap();
    assert_eq!(saved, rt.state.data);
    assert!(saved.rev > 1_773_223_200_000, "rev moved past the backup's");

    // Undo puts the old data back, in memory and on disk.
    assert!(has(&rt, "bk-undo"));
    tap(&mut rt, "bk-undo");
    assert_eq!(rt.state.data.subjects, before.subjects);
    assert_eq!(rt.state.data.homework, before.homework);
    assert!(!has(&rt, "bk-undo"));
    assert_eq!(load(&path).unwrap().homework, before.homework);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bad_file_shows_an_error_and_changes_nothing() {
    let mut rt = app();
    let before = rt.state.data.clone();
    import_file(&mut rt, "notes.json", br#"{"hello":"world"}"#);
    assert!(rt.state.import_pending.is_none() && !has(&rt, "import-dialog"));
    assert_eq!(rt.state.backup_msg, Some((true, "That isn't a Homeroom backup".into())));
    assert!(has(&rt, "bk-msg"));
    assert_eq!(rt.state.data, before);
    import_file(&mut rt, "binary.json", &[0xff, 0xfe, 0x00]);
    assert_eq!(rt.state.backup_msg, Some((true, "That file isn't valid JSON".into())));
    // A byte-order mark (some editors add one) is fine.
    let mut bom = vec![0xef, 0xbb, 0xbf];
    bom.extend_from_slice(WEB_BACKUP.as_bytes());
    import_file(&mut rt, "bom.json", &bom);
    assert!(rt.state.import_pending.is_some());
}

#[test]
fn a_cancelled_picker_does_nothing() {
    let mut rt = app();
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "bk-import");
    rt.resolve_file_dialog_handle(None).unwrap();
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    assert!(rt.state.import_pending.is_none() && rt.state.backup_msg.is_none());
}

#[test]
fn importing_closes_open_sheets_and_clears_filters_that_name_old_ids() {
    let mut rt = app();
    tap(&mut rt, "sub-sub-math");
    assert!(rt.state.subject_filter.is_some());
    tap(&mut rt, "add");
    assert!(rt.state.sheet_open);
    rt.state.import_pending = Some(backup_ui::PendingImport { name: "x".into(), parsed: backup::parse(WEB_BACKUP).unwrap() });
    rt.state.confirm_import();
    assert!(!rt.state.sheet_open && rt.state.form.is_none() && rt.state.subject_filter.is_none());
}

#[test]
fn exporting_writes_the_whole_database_to_the_chosen_file() {
    let dir = scratch("export");
    let mut rt = rt_with(State::new(backup::parse(WEB_BACKUP).unwrap().data, today(), None));
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "bk-export");
    let (kind, options) = rt.file_dialog().expect("the save dialog opens");
    assert_eq!(kind, rune::FileDialogKind::Save);
    let name = options.file_name.clone().unwrap();
    assert!(name.starts_with("homeroom-backup-") && name.ends_with(".json"), "{name}");
    let out = dir.join(&name);
    rt.resolve_file_dialog_handle(Some(rune::FileHandle::from_path(&out))).unwrap();
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    let written = std::fs::read_to_string(&out).unwrap();
    let back = backup::parse(&written).expect("the web app's reader accepts it");
    assert_eq!(back.data, rt.state.data, "both semesters, settings, tombstones: all of it");
    assert!(rt.state.backup_msg.as_ref().is_some_and(|(err, m)| !err && m.contains("Saved")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_write_is_reported() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.write_export("x.json".into(), |_| Err(std::io::Error::other("disk full")));
    assert_eq!(s.backup_msg, Some((true, "Couldn't write the file: disk full".into())));
}

#[test]
fn saving_bumps_rev_and_a_file_from_an_earlier_build_gets_a_semester() {
    let dir = scratch("old");
    let path = dir.join("homework.json");
    // What an older build wrote: no semesters, no rev, subjects without a semester.
    let mut old = serde_json::to_value(model::sample(today())).unwrap();
    for key in ["semesters", "activeSemesterId", "rev"] {
        old.as_object_mut().unwrap().remove(key);
    }
    for sub in old["subjects"].as_array_mut().unwrap() {
        sub.as_object_mut().unwrap().remove("semesterId");
    }
    std::fs::write(&path, old.to_string()).unwrap();
    let d = load(&path).expect("old files still open");
    assert_eq!(d.semesters.len(), 1);
    assert_eq!(d.subjects_in_scope().len(), 7, "every subject landed in that semester");
    let mut s = State::new(d, today(), Some(path.clone()));
    s.toggle("h1");
    assert!(s.data.rev > 0 && load(&path).unwrap().rev == s.data.rev);
    // A data file we can't read is set aside, not overwritten by the sample.
    std::fs::write(&path, "{ truncated").unwrap();
    assert!(load(&path).is_none());
    assert!(dir.join("homework.unreadable.json").exists() && !path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_not_shown_in_this_build_survive_a_reminder_change() {
    let mut s = State::new(backup::parse(WEB_BACKUP).unwrap().data, today(), None);
    s.set_reminders_master(true);
    s.bump_class_minutes(5);
    assert_eq!(s.data.settings.student_name, "Alex Rivera");
    assert_eq!(s.data.settings.theme, "dark");
    assert_eq!(s.data.settings.extra["futureSetting"], "keep me");
}

#[test]
fn the_web_apps_days_and_times_mean_the_same_here() {
    // The web sample and this app's sample describe the same week; if `day` counted from a
    // different weekday (or times were read differently) the imported timetable would differ.
    let web = backup::parse(WEB_BACKUP).unwrap().data;
    let own = model::sample(today());
    for day in 0..5u8 {
        let flat = |d: &Data| -> Vec<(String, String, String)> {
            d.periods_for_day(day).iter().map(|p| (p.subject_id.clone(), p.start.clone(), p.end.clone())).collect()
        };
        assert_eq!(flat(&web), flat(&own), "day {day}");
    }
    assert_eq!(web.grid_bounds(), own.grid_bounds());
    assert_eq!(web.visible_days(), own.visible_days());
}

// ---------------------------------------------------------------- subjects and semesters

fn esc(rt: &mut Runtime<State>) {
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn a_subject_is_added_from_attendance_with_the_web_forms_rules() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-add");
    assert!(rt.state.subject_sheet && has(&rt, "subject-sheet") && !has(&rt, "sdelete"), "new subjects have no delete");
    // No name: refused, sheet stays.
    tap(&mut rt, "ssave");
    assert!(rt.state.subject_sheet);
    assert_eq!(rt.state.sform.as_ref().unwrap().error.as_deref(), Some("Give the subject a name"));
    {
        let f = rt.state.sform.as_mut().unwrap();
        f.name = TextEdit::new("  Art ");
        f.code = TextEdit::new("ART-1012345678901234567890");
        f.teacher = TextEdit::new("Ms. Lind");
        f.target_pct = TextEdit::new("20");
        f.color = model::SubjectColor::Wine;
    }
    tap(&mut rt, "ssave");
    assert!(!rt.state.subject_sheet && rt.state.sform.is_none());
    assert_eq!(rt.state.toast.as_deref(), Some("Subject added"));
    let sub = rt.state.data.subjects.last().unwrap().clone();
    assert_eq!((sub.name.as_str(), sub.teacher.as_str(), sub.attendance_target, sub.color), ("Art", "Ms. Lind", 50, model::SubjectColor::Wine));
    assert_eq!(sub.course_code.chars().count(), 20, "the code is cut to 20 characters");
    assert_eq!(sub.semester_id, rt.state.data.active_semester_id);
    assert!(has(&rt, &format!("att-{}", sub.id)), "it shows in the list");
}

#[test]
fn a_subject_can_be_edited_from_the_list_and_from_its_page() {
    let mut rt = app();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-edit-sub-his");
    assert!(rt.state.subject_sheet && has(&rt, "sdelete"));
    {
        let f = rt.state.sform.as_ref().unwrap();
        assert_eq!((f.name.text.as_str(), f.code.text.as_str(), f.target_pct.text.as_str()), ("History", "HIS-110", "75"));
    }
    rt.state.sform.as_mut().unwrap().name = TextEdit::new("World history");
    rt.state.sform.as_mut().unwrap().target_pct = TextEdit::new("");
    tap(&mut rt, "sc-sea");
    tap(&mut rt, "ssave");
    let s = rt.state.data.subject("sub-his").unwrap();
    assert_eq!((s.name.as_str(), s.attendance_target, s.color), ("World history", 75, model::SubjectColor::Sea), "blank target keeps the old one");
    assert_eq!(rt.state.toast.as_deref(), Some("Subject updated"));
    // The pencil inside a subject's page edits that subject too, and Back closes the sheet first.
    tap(&mut rt, "att-sub-his");
    tap(&mut rt, "att-detail-edit");
    assert!(rt.state.subject_sheet);
    esc(&mut rt);
    assert!(!rt.state.subject_sheet && rt.state.att_subject.as_deref() == Some("sub-his"), "Back closes the sheet, not the page");
    esc(&mut rt);
    assert!(rt.state.att_subject.is_none());
}

#[test]
fn deleting_a_subject_asks_twice_and_takes_its_records_with_it() {
    let mut rt = app();
    let before = rt.state.data.clone();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-sub-math");
    tap(&mut rt, "att-detail-edit");
    scroll_to_end_of(&mut rt, "ssheet-scroll");
    tap(&mut rt, "sdelete");
    assert!(rt.state.sform.as_ref().unwrap().confirm_delete && rt.state.data.subject("sub-math").is_some(), "first press only arms");
    tap(&mut rt, "sdelete");
    let d = &rt.state.data;
    assert!(d.subject("sub-math").is_none() && d.homework.iter().all(|h| h.subject_id != "sub-math"));
    assert!(d.periods.iter().all(|x| x.subject_id != "sub-math") && d.attendance.iter().all(|x| x.subject_id != "sub-math"));
    assert!(d.tombstones.iter().any(|t| t.id == "sub-math") && d.tombstones.iter().any(|t| t.id == "h1"));
    assert_eq!(d.subjects.len(), before.subjects.len() - 1);
    assert!(rt.state.att_subject.is_none() && !rt.state.subject_sheet, "the open page of a deleted subject is left");
    assert_eq!(rt.state.toast.as_deref(), Some("Subject removed"));
}

#[test]
fn new_subject_from_a_forms_select_picks_it_there_and_back_closes_one_sheet_at_a_time() {
    for (tab, open, then_key) in [("nav-homework", "add", "subject"), ("nav-exams", "exam-add", "subject")] {
        let mut rt = app();
        tap(&mut rt, tab);
        tap(&mut rt, open);
        tap(&mut rt, then_key);
        assert!(has(&rt, "subject-new"), "the select ends with New subject…");
        tap(&mut rt, "subject-new");
        assert!(rt.state.subject_sheet);
        // Back closes the subject sheet only; the form underneath survives.
        esc(&mut rt);
        assert!(!rt.state.subject_sheet && (rt.state.sheet_open || rt.state.exam_sheet));
        tap(&mut rt, "subject-new");
        rt.state.sform.as_mut().unwrap().name = TextEdit::new("Latin");
        tap(&mut rt, "ssave");
        let new_id = rt.state.data.subjects.last().unwrap().id.clone();
        assert!(!rt.state.subject_sheet);
        let picked = rt.state.form.as_ref().map(|f| f.subject_id.clone()).filter(|_| rt.state.sheet_open).or_else(|| rt.state.eform.as_ref().map(|f| f.subject_id.clone()));
        assert_eq!(picked, Some(new_id), "the new subject is selected in the form that asked for it");
    }
    // And from the class form.
    let mut rt = app();
    tap(&mut rt, "nav-timetable");
    tap(&mut rt, "tt-add");
    tap(&mut rt, "subject");
    tap(&mut rt, "subject-new");
    rt.state.sform.as_mut().unwrap().name = TextEdit::new("Latin");
    tap(&mut rt, "ssave");
    assert_eq!(rt.state.pform.as_ref().unwrap().subject_id, rt.state.data.subjects.last().unwrap().id);
}

#[test]
fn with_no_subjects_every_empty_state_offers_to_add_one() {
    let mut rt = rt_with(State::new(Data { semesters: vec![model::Semester { id: "q".into(), name: "Semester 1".into(), extra: Default::default() }], active_semester_id: "q".into(), ..Data::default() }, today(), None));
    tap(&mut rt, "nav-attendance");
    assert!(has(&rt, "att-empty-add"));
    tap(&mut rt, "nav-timetable");
    assert!(has(&rt, "tt-empty-subject"));
    tap(&mut rt, "tt-empty-subject");
    assert!(rt.state.subject_sheet);
    rt.state.sform.as_mut().unwrap().name = TextEdit::new("Maths");
    tap(&mut rt, "ssave");
    assert_eq!(rt.state.data.subjects.len(), 1);
    assert!(has(&rt, "tt-empty-add"), "now there's something to put a class on");
}

#[test]
fn semesters_can_be_added_renamed_and_deleted_and_the_last_one_stays() {
    let mut rt = app();
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "sem-add");
    assert_eq!(rt.state.data.semesters.len(), 2);
    assert_eq!(rt.state.data.semester(&rt.state.data.active_semester_id).unwrap().name, "Semester 2");
    assert!(rt.state.data.subjects_in_scope().is_empty(), "the new semester is empty");
    tap(&mut rt, "nav-homework");
    assert!(rt.state.data.homework_in_scope().is_empty());
    tap(&mut rt, "nav-settings");
    // Rename.
    tap(&mut rt, "sem-rename");
    assert_eq!(rt.state.sem_rename.as_ref().unwrap().text, "Semester 2");
    rt.state.sem_rename = Some(TextEdit::new("  Spring  "));
    tap(&mut rt, "sem-name-save");
    assert_eq!(rt.state.data.semester(&rt.state.data.active_semester_id).unwrap().name, "Spring");
    assert!(rt.state.sem_rename.is_none());
    // A blank name is ignored.
    tap(&mut rt, "sem-rename");
    rt.state.sem_rename = Some(TextEdit::new("   "));
    tap(&mut rt, "sem-name-save");
    assert_eq!(rt.state.data.semester(&rt.state.data.active_semester_id).unwrap().name, "Spring");
    // Delete asks first; Cancel keeps it.
    tap(&mut rt, "sem-delete");
    assert!(rt.state.sem_confirm_remove && has(&rt, "sem-confirm"));
    tap(&mut rt, "sem-del-cancel");
    assert_eq!(rt.state.data.semesters.len(), 2);
    tap(&mut rt, "sem-delete");
    tap(&mut rt, "sem-del-confirm");
    assert_eq!(rt.state.data.semesters.len(), 1);
    assert_eq!(rt.state.data.subjects.len(), 7, "the other semester's data is untouched");
    assert_eq!(rt.state.data.active_semester_id, rt.state.data.semesters[0].id);
    // The last semester can't be deleted.
    tap(&mut rt, "sem-delete");
    assert!(!rt.state.sem_confirm_remove);
}

#[test]
fn deleting_a_semester_removes_what_it_held_and_leaves_tombstones() {
    let mut rt = rt_with(State::new(backup::parse(WEB_BACKUP).unwrap().data, today(), None));
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "sem-sem-old");
    tap(&mut rt, "sem-delete");
    tap(&mut rt, "sem-del-confirm");
    let d = &rt.state.data;
    assert!(d.semester("sem-old").is_none() && d.subject("sub-art").is_none() && d.find("hw-art").is_none());
    assert!(["sem-old", "sub-art", "hw-art", "ex-art", "per-art", "att-art-1"].iter().all(|id| d.tombstones.iter().any(|t| t.id == *id)));
    assert_eq!(d.active_semester_id, "sem-sample");
}

#[test]
fn the_two_wipes_need_two_taps_and_can_be_undone() {
    let mut rt = app();
    let before = rt.state.data.clone();
    tap(&mut rt, "nav-settings");
    scroll_to_end_of(&mut rt, "settings-screen");
    tap(&mut rt, "dg-fresh");
    assert!(rt.state.danger_armed.is_some() && rt.state.data == before, "the first tap only arms");
    tap(&mut rt, "dg-fresh");
    let d = &rt.state.data;
    assert!(d.subjects.is_empty() && d.homework.is_empty() && d.attendance.is_empty());
    assert_eq!(d.semesters.len(), 1);
    assert!(rt.state.danger_armed.is_none());
    assert!(has(&rt, "bk-undo"));
    // Arming one and pressing the other re-arms instead of running it.
    tap(&mut rt, "dg-sample");
    assert!(rt.state.data.subjects.is_empty());
    tap(&mut rt, "dg-sample");
    assert_eq!(rt.state.data.subjects_in_scope().len(), 7);
    assert_eq!(rt.state.data.homework_in_scope().len(), 6);
    scroll_to_end_of(&mut rt, "settings-screen");
    let sample_loaded = rt.state.data.clone();
    assert_ne!(sample_loaded, before);
    // Start fresh again, then undo it: back to the sample week.
    tap(&mut rt, "dg-fresh");
    tap(&mut rt, "dg-fresh");
    let emptied = rt.state.undo.as_ref().map(|(w, _)| *w);
    assert_eq!(emptied, Some("start fresh"));
    rt.state.undo_import();
    // Saving bumps `rev`; everything else must come back exactly.
    let mut restored = rt.state.data.clone();
    restored.rev = sample_loaded.rev;
    assert_eq!(restored, sample_loaded);
}

#[test]
fn tombstones_from_a_wipe_survive_an_export() {
    let mut s = State::new(model::sample(today()), today(), None);
    s.danger_pressed(semesters::Danger::Fresh);
    s.danger_pressed(semesters::Danger::Fresh);
    let parsed = backup::parse(&backup::export(&s.data, 5)).unwrap().data;
    assert!(parsed.tombstones.iter().any(|t| t.id == "sub-math") && parsed.subjects.is_empty());
}

#[test]
fn deleting_a_subject_takes_its_reminders_and_closed_app_alarms_with_it() {
    let mut rt = app();
    rt.state.data.settings = reminders::Settings::on();
    let now = background::local_ms(today(), 6 * 60, 0);
    rt.state.sync_background(now, 0);
    let mentions_math = |plan: &[background::Planned], d: &Data| {
        plan.iter().any(|p| {
            d.periods.iter().any(|x| x.id == p.id && x.subject_id == "sub-math")
                || d.homework.iter().any(|h| h.id == p.id && h.subject_id == "sub-math")
                || d.exams.iter().any(|e| e.id == p.id && e.subject_id == "sub-math")
        })
    };
    let before = rt.state.planned.clone().unwrap();
    assert!(mentions_math(&before, &rt.state.data), "the sample has math reminders to begin with");
    let math_data = rt.state.data.clone();
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-edit-sub-math");
    scroll_to_end_of(&mut rt, "ssheet-scroll");
    tap(&mut rt, "sdelete");
    tap(&mut rt, "sdelete");
    rt.state.sync_background(now, 0);
    let after = rt.state.planned.clone().unwrap();
    assert!(!after.iter().any(|p| mentions_math(std::slice::from_ref(p), &math_data)), "no alarm for a deleted subject");
    assert!(after.len() < before.len());
    let due = reminders::due(&rt.state.data, &Seen::new(), today(), 7 * 60 + 40);
    assert!(!due.iter().any(|r| math_data.periods.iter().any(|x| x.id == r.item_id && x.subject_id == "sub-math")));
}

// ---------------------------------------------------------------- Today

fn today_app() -> Runtime<State> {
    let mut s = State::new(model::sample(today()), today(), None);
    let d = today().to_string();
    s.data.attendance.retain(|r| r.date != d);
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-today");
    rt
}

#[test]
fn greeting_and_date_follow_the_web_app() {
    assert_eq!(today::greeting(0), "Good morning");
    assert_eq!(today::greeting(11 * 60 + 59), "Good morning");
    assert_eq!(today::greeting(12 * 60), "Good afternoon");
    assert_eq!(today::greeting(17 * 60 + 59), "Good afternoon");
    assert_eq!(today::greeting(18 * 60), "Good evening");
    assert_eq!(Date::parse("2026-12-18").unwrap().pretty(), "Friday 18 December");
    assert_eq!(Date::parse("2027-03-01").unwrap().pretty(), "Monday 1 March");
}

#[test]
fn the_summary_matches_the_attendance_and_homework_screens() {
    let d = model::sample(today());
    let sum = today::summary(&d, today());
    let marks = d.attendance_in_scope();
    assert_eq!(sum.percent, study::stats(marks.iter().copied(), None).percent);
    let by_hand: u32 = d
        .subjects_in_scope()
        .iter()
        .filter_map(|s| study::remaining_skips(&study::stats(marks.iter().copied(), Some(&s.id)), s.attendance_target))
        .sum();
    assert_eq!(sum.skips, Some(by_hand));
    let open = model::sections(&d, model::Filter::Open, None, today());
    assert_eq!(sum.overdue + sum.due_today, open.iter().filter(|(s, _)| *s != model::Section::Upcoming).map(|(_, v)| v.len()).sum::<usize>());
    assert_eq!(sum.classes, 4, "Thursday has four classes in the sample");
    assert_eq!(sum.below_target, 0);
    // Nothing marked: a dash and no skip budget.
    let mut none = d.clone();
    none.attendance.clear();
    let sum = today::summary(&none, today());
    assert_eq!((sum.percent, sum.skips), (None, None));
    // A subject under its own target is counted.
    let mut low = d.clone();
    for i in 0..4 {
        low.attendance.push(model::AttendanceRecord {
            id: format!("a{i}"),
            subject_id: "sub-pe".into(),
            date: today().add_days(-30 - i).to_string(),
            status: model::AttendanceStatus::Absent,
            note: String::new(),
            extra: Default::default(),
        });
    }
    assert_eq!(today::summary(&low, today()).below_target, 1);
}

#[test]
fn the_lists_are_cut_to_four_homework_items_and_three_exams_in_the_web_order() {
    let mut d = model::sample(today());
    let due = today::homework_due_soon(&d, today());
    assert!(due.len() <= today::HOMEWORK_SHOWN && due.iter().all(|h| !h.done));
    let order: Vec<_> = due.iter().map(|h| h.due().unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] <= w[1]), "overdue first, then soonest");
    let mut extra = d.homework[0].clone();
    for i in 0..6 {
        extra.id = format!("x{i}");
        extra.done = false;
        d.homework.push(extra.clone());
    }
    assert_eq!(today::homework_due_soon(&d, today()).len(), 4);
    let mut e = d.exams[0].clone();
    for i in 0..5 {
        e.id = format!("xe{i}");
        e.score = None;
        d.exams.push(e.clone());
    }
    assert_eq!(today::exams_coming_up(&d).len(), 3);
    assert!(today::exams_coming_up(&d).iter().all(|e| e.score.is_none()));
}

#[test]
fn today_only_sees_the_active_semester() {
    let mut s = State::new(backup::parse(WEB_BACKUP).unwrap().data, today(), None);
    s.data.active_semester_id = "sem-old".into();
    let sum = today::summary(&s.data, today());
    assert!(today::homework_due_soon(&s.data, today()).iter().all(|h| h.subject_id == "sub-art"));
    assert!(today::exams_coming_up(&s.data).iter().all(|e| e.subject_id == "sub-art"));
    assert_eq!((sum.percent, sum.skips), (None, None), "the old semester's only mark is excused, so it counts for nothing");
    assert_eq!(s.data.subjects_in_scope().len(), 1);
}

#[test]
fn the_app_opens_on_today_and_five_tabs_plus_a_gear_fit() {
    let mut rt = today_app();
    assert!(rt.state.tab == Tab::Today && has(&rt, "today-screen"));
    for (key, tab) in [
        ("nav-timetable", Tab::Timetable),
        ("nav-homework", Tab::Homework),
        ("nav-exams", Tab::Exams),
        ("nav-attendance", Tab::Attendance),
        ("nav-today", Tab::Today),
    ] {
        tap(&mut rt, key);
        assert!(rt.state.tab == tab);
    }
    // The five tabs sit side by side in the web's order, inside the screen and above its bottom edge.
    let pts: Vec<(f32, f32)> = ["nav-today", "nav-timetable", "nav-homework", "nav-exams", "nav-attendance"]
        .iter()
        .map(|k| rt.find(k).unwrap())
        .collect();
    assert!(pts.windows(2).all(|w| w[0].0 < w[1].0 && (w[0].1 - w[1].1).abs() < 1.0));
    assert!(pts[4].0 < W && pts[0].0 > 0.0 && pts[0].1 > H - 100.0 && pts[0].1 < H);
    // The gear is in the header, away from the bar; it opens Settings and a second press returns.
    let (gx, gy) = rt.find("nav-settings").unwrap();
    assert!(gx > W - 60.0 && gy < 80.0);
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "nav-settings");
    assert!(rt.state.tab == Tab::Settings);
    tap(&mut rt, "nav-settings");
    assert!(rt.state.tab == Tab::Attendance, "the gear goes back to where it was opened from");
    tap(&mut rt, "nav-settings");
    esc(&mut rt);
    assert!(rt.state.tab == Tab::Attendance, "so does Back");
    assert_eq!(State::default().tab, Tab::Today, "a real launch starts on Today");
}

#[test]
fn marking_a_class_from_today_records_it_once_per_subject_and_day() {
    let mut rt = today_app();
    let classes: Vec<String> = today::classes_today(&rt.state.data, today()).iter().map(|p| p.id.clone()).collect();
    assert_eq!(classes, ["p13", "p14", "p15", "p16"]);
    assert!(has(&rt, "tm-sub-his-present") && has(&rt, "tm-sub-chem-late"));
    tap(&mut rt, "tm-sub-his-late");
    let rec = rt.state.data.record_for("sub-his", &today().to_string()).unwrap();
    assert_eq!(rec.status, model::AttendanceStatus::Late);
    assert_eq!(rt.state.toast.as_deref(), Some("Late recorded"));
    // Changing the mark replaces it; there is still one record for the day.
    tap(&mut rt, "tm-sub-his-absent");
    let n = rt.state.data.attendance.iter().filter(|r| r.subject_id == "sub-his" && r.date == today().to_string()).count();
    assert_eq!(n, 1);
    assert_eq!(rt.state.data.record_for("sub-his", &today().to_string()).unwrap().status, model::AttendanceStatus::Absent);
    // The attendance tab shows the same mark.
    tap(&mut rt, "nav-attendance");
    tap(&mut rt, "att-sub-his");
    assert!(rt.state.att_picked == today());
    assert!(rt.find("att-detail-subtitle").is_some());
}

#[test]
fn a_subject_with_two_classes_in_a_day_gets_one_row_of_marks() {
    let mut s = State::new(model::sample(today()), today(), None);
    let mut second = s.data.periods.iter().find(|p| p.id == "p13").unwrap().clone();
    (second.id, second.start, second.end) = ("p13b".into(), "15:00".into(), "16:00".into());
    s.data.periods.push(second);
    let classes = today::classes_today(&s.data, today());
    assert_eq!(classes.len(), 5);
    let firsts: Vec<_> = (0..classes.len()).filter(|&i| today::is_first_of_subject(&classes, i)).collect();
    assert_eq!(firsts.len(), 4);
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-today");
    assert!(has(&rt, "tc-p13") && has(&rt, "tc-p13b"));
}

#[test]
fn today_shows_the_marked_status_on_the_class_row() {
    let mut rt = today_app();
    tap(&mut rt, "tm-sub-chem-excused");
    assert_eq!(rt.state.data.record_for("sub-chem", &today().to_string()).unwrap().status, model::AttendanceStatus::Excused);
    assert!(rt.find("tc-p14").is_some());
}

#[test]
fn a_class_opens_its_sheet_and_the_section_links_go_to_their_tabs() {
    let mut rt = today_app();
    tap(&mut rt, "tc-p14");
    assert!(rt.state.period_sheet && rt.state.pform.as_ref().unwrap().target.as_deref() == Some("p14"));
    esc(&mut rt);
    assert!(!rt.state.period_sheet && rt.state.tab == Tab::Today);
    tap(&mut rt, "link-timetable");
    assert!(rt.state.tab == Tab::Timetable);
    for (link, tab) in [("link-homework", Tab::Homework), ("link-exams", Tab::Exams)] {
        tap(&mut rt, "nav-today");
        scroll_to_end_of(&mut rt, "today-screen");
        tap(&mut rt, link);
        assert!(rt.state.tab == tab, "{link}");
    }
}

#[test]
fn homework_on_today_can_be_ticked_and_opened_and_exams_open_too() {
    let mut rt = today_app();
    let first = today::homework_due_soon(&rt.state.data, today())[0].id.clone();
    scroll_to_end_of(&mut rt, "today-screen");
    if has(&rt, &format!("check-{first}")) {
        tap(&mut rt, &format!("check-{first}"));
        assert!(rt.state.data.find(&first).unwrap().done);
        assert!(!today::homework_due_soon(&rt.state.data, today()).iter().any(|h| h.id == first), "done items leave the list");
    }
    let exam = today::exams_coming_up(&rt.state.data).first().map(|e| e.id.clone());
    if let Some(id) = exam {
        scroll_to_end_of(&mut rt, "today-screen");
        tap(&mut rt, &format!("open-{id}"));
        assert!(rt.state.exam_sheet, "tapping an exam on Today opens its sheet");
    }
}

#[test]
fn the_sample_banner_can_be_dismissed_and_stays_dismissed() {
    let dir = bg_dir("banner");
    let path = dir.join("homework.json");
    let mut s = State::new(model::sample(today()), today(), Some(path.clone()));
    assert!(!s.data.settings.sample_banner_dismissed);
    let mut rt = rt_with(std::mem::replace(&mut s, State::new(Data::default(), today(), None)));
    tap(&mut rt, "nav-today");
    assert!(has(&rt, "today-banner"));
    tap(&mut rt, "banner-dismiss");
    assert!(!has(&rt, "today-banner") && rt.state.data.settings.sample_banner_dismissed);
    let saved = Data::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved.settings.sample_banner_dismissed, "persisted, so it doesn't come back");
}

#[test]
fn the_red_banner_appears_for_a_subject_under_target_and_opens_attendance() {
    let mut s = State::new(model::sample(today()), today(), None);
    for i in 0..4 {
        s.data.attendance.push(model::AttendanceRecord {
            id: format!("low{i}"),
            subject_id: "sub-pe".into(),
            date: today().add_days(-40 - i).to_string(),
            status: model::AttendanceStatus::Absent,
            note: String::new(),
            extra: Default::default(),
        });
    }
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-today");
    scroll_to_end_of(&mut rt, "today-screen");
    tap(&mut rt, "today-below");
    assert!(rt.state.tab == Tab::Attendance);
    // And not when everything is fine.
    let mut rt = today_app();
    scroll_to_end_of(&mut rt, "today-screen");
    assert!(!has(&rt, "today-below"));
}

#[test]
fn a_free_day_and_an_empty_app_offer_the_right_first_step() {
    // No classes today: add one for today's weekday.
    let mut s = State::new(model::sample(today()), today(), None);
    s.data.periods.retain(|p| p.day != 3);
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-today");
    assert!(has(&rt, "today-no-classes"));
    tap(&mut rt, "today-add-class");
    assert!(rt.state.period_sheet && rt.state.pform.as_ref().unwrap().day == 3);
    // Nothing at all: a subject first, and homework from the empty block.
    let mut s = State::new(model::sample(today()), today(), None);
    s.data.start_fresh(model::Stamp::now(1));
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-today");
    tap(&mut rt, "today-add-class");
    assert!(rt.state.subject_sheet && !rt.state.period_sheet);
    esc(&mut rt);
    scroll_to_end_of(&mut rt, "today-screen");
    tap(&mut rt, "today-add-homework");
    assert!(rt.state.sheet_open);
}

#[test]
fn today_follows_the_clock_and_semester_switches() {
    let mut rt = today_app();
    rt.state.now_min = 19 * 60;
    rt.state.data.settings.student_name = "Alex".into();
    tap(&mut rt, "nav-settings");
    tap(&mut rt, "sem-add");
    tap(&mut rt, "nav-today");
    assert!(has(&rt, "today-no-classes") && has(&rt, "today-greeting"));
    assert_eq!(today::summary(&rt.state.data, today()).classes, 0, "the new semester is empty");
}



fn sheet_y(rt: &Runtime<State>, key: &str) -> Option<f32> {
    rt.presented(key).map(|(r, _)| r[1])
}

fn frames(rt: &mut Runtime<State>, n: usize) {
    for _ in 0..n {
        rt.frame(1.0 / 60.0);
    }
}

/// Drag from `(x, y)` down to `y + dy` in a few steps, hold there a frame, and let go.
fn swipe_down(rt: &mut Runtime<State>, x: f32, y: f32, dy: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for step in 1..=6 {
        rt.pointer_move(x, y + dy * step as f32 / 6.0);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x, y + dy);
    rt.frame(1.0 / 60.0);
}

#[test]
fn sheets_slide_up_when_opened_and_down_when_closed() {
    let mut rt = app();
    let (x, y) = rt.find("add").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    let first = sheet_y(&rt, "sheet").unwrap();
    assert!(first > H * 0.9, "starts below the screen, got {first}");
    frames(&mut rt, 40);
    let rest = sheet_y(&rt, "sheet").unwrap();
    assert!(rest < H * 0.2, "comes to rest near the top, got {rest}");
    // Back: gone from the tree at once, but its exit is still playing a moment later.
    esc(&mut rt);
    assert!(!rt.state.sheet_open && !has(&rt, "sheet"));
    assert!(rt.presented("sheet-slot").is_some(), "still on screen while it slides out");
    frames(&mut rt, 40);
    assert!(rt.presented("sheet-slot").is_none(), "gone once the exit is over");
}

#[test]
fn swiping_a_sheet_down_dismisses_it_and_a_short_pull_springs_back() {
    for (open, key) in [("add", "sheet"), ("att-add", "subject-sheet")] {
        let mut rt = app();
        if open == "att-add" {
            tap(&mut rt, "nav-attendance");
        }
        tap(&mut rt, open);
        let ([sx, sy, sw, _], _) = rt.presented(key).expect("sheet laid out");
        let (x, y) = (sx + sw / 2.0, sy + 26.0);
        let rest = sy;
        // A short pull follows the finger, then springs back up.
        swipe_down(&mut rt, x, y, 50.0);
        assert!(rt.state.sheet_open || rt.state.subject_sheet, "{key}: 50 pt is not enough");
        frames(&mut rt, 40);
        let back = rt.presented(key).unwrap().0[1];
        assert!((back - rest).abs() < 1.0, "{key}: springs back to {rest}, got {back}");
        assert_eq!(rt.state.sheet_dy + rt.state.subject_dy, 0.0);
        // A long pull dismisses.
        swipe_down(&mut rt, x, y, 220.0);
        frames(&mut rt, 40);
        assert!(!rt.state.sheet_open && !rt.state.subject_sheet, "{key}: dismissed");
        assert!(!has(&rt, key) && rt.presented(key).is_none());
    }
}

#[test]
fn a_sheet_follows_the_finger_while_it_is_pulled() {
    let mut rt = app();
    tap(&mut rt, "add");
    let ([sx, sy, sw, _], _) = rt.presented("sheet").unwrap();
    let (x, y) = (sx + sw / 2.0, sy + 26.0);
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    for step in 1..=5 {
        rt.pointer_move(x, y + 20.0 * step as f32);
        frames(&mut rt, 12);
    }
    let pulled = rt.presented("sheet").unwrap().0[1];
    assert!(pulled > sy + 60.0, "the sheet moved with the finger: {sy} -> {pulled}");
    rt.pointer_up(x, y + 100.0);
}

#[test]
fn the_subject_sheet_on_top_dismisses_alone_and_the_one_below_stays_put() {
    let mut rt = app();
    tap(&mut rt, "add");
    tap(&mut rt, "subject");
    tap(&mut rt, "subject-new");
    assert!(rt.state.sheet_open && rt.state.subject_sheet);
    let below = rt.presented("sheet").unwrap().0[1];
    let ([sx, sy, sw, _], _) = rt.presented("subject-sheet").unwrap();
    swipe_down(&mut rt, sx + sw / 2.0, sy + 26.0, 240.0);
    frames(&mut rt, 40);
    assert!(!rt.state.subject_sheet && rt.state.sheet_open, "only the top sheet goes");
    assert_eq!(rt.presented("sheet").unwrap().0[1], below);
}

/// Drag along the tab bar from the middle of one item to the middle of another.
fn swipe_bar(rt: &mut Runtime<State>, from: &str, to: &str) {
    let (x0, y) = rt.find(from).unwrap();
    let (x1, _) = rt.find(to).unwrap();
    rt.pointer_move(x0, y);
    rt.pointer_down(x0, y);
    for step in 1..=10 {
        rt.pointer_move(x0 + (x1 - x0) * step as f32 / 10.0, y);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x1, y);
    frames(rt, 30);
}

#[test]
fn tab_zones_split_the_bar_in_five() {
    let w = 328.0;
    assert_eq!(tab_at(-30.0, w), Tab::Today);
    assert_eq!(tab_at(10.0, w), Tab::Today);
    assert_eq!(tab_at(4.0 + 64.0 * 1.5, w), Tab::Timetable);
    assert_eq!(tab_at(w / 2.0, w), Tab::Homework);
    assert_eq!(tab_at(4.0 + 64.0 * 3.5, w), Tab::Exams);
    assert_eq!(tab_at(w + 40.0, w), Tab::Attendance);
}

#[test]
fn swiping_along_the_bar_changes_tabs_and_a_tap_still_does() {
    let mut rt = app();
    tap(&mut rt, "nav-today");
    assert_eq!(rt.state.tab, Tab::Today);
    swipe_bar(&mut rt, "nav-today", "nav-attendance");
    assert_eq!(rt.state.tab, Tab::Attendance, "ends on the tab under the finger");
    assert!(has(&rt, "att-add") || has(&rt, "att-list") || has(&rt, "att-scroll"), "that screen is showing");
    swipe_bar(&mut rt, "nav-attendance", "nav-timetable");
    assert_eq!(rt.state.tab, Tab::Timetable);
    swipe_bar(&mut rt, "nav-timetable", "nav-homework");
    assert_eq!(rt.state.tab, Tab::Homework);
    // Letting go on the way back to where it started leaves that tab open.
    swipe_bar(&mut rt, "nav-homework", "nav-homework");
    assert_eq!(rt.state.tab, Tab::Homework);
    // A plain tap on an item still opens it.
    tap(&mut rt, "nav-exams");
    assert_eq!(rt.state.tab, Tab::Exams);
}

#[test]
fn a_swipe_on_the_bar_leaves_settings_too() {
    let mut rt = app();
    tap(&mut rt, "nav-settings");
    assert_eq!(rt.state.tab, Tab::Settings);
    swipe_bar(&mut rt, "nav-today", "nav-exams");
    assert_eq!(rt.state.tab, Tab::Exams);
}

#[test]
fn the_theme_chips_set_the_theme_and_keep_it_across_a_restart() {
    let dir = std::env::temp_dir().join(format!("homeroom-test-theme-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("homework.json");
    let mut state = State::new(model::sample(today()), today(), Some(path.clone()));
    state.tab = Tab::Today;
    let mut rt = rt_with(state);
    tap(&mut rt, "nav-settings");
    assert_eq!(rt.state.data.settings.theme, "system");
    tap(&mut rt, "theme-dark");
    assert_eq!(rt.state.data.settings.theme, "dark");
    tap(&mut rt, "theme-light");
    assert_eq!(rt.state.data.settings.theme, "light");
    tap(&mut rt, "theme-system");
    tap(&mut rt, "theme-dark");
    let saved = Data::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.settings.theme, "dark", "written to the data file, so a backup carries it");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_class_with_an_impossible_weekday_from_a_backup_cannot_crash_the_sheet() {
    // Backups are not validated for `day`; the grid only draws 0..=6, but a notification or a
    // hand-edited file can still point at such a class.
    let mut state = State::new(model::sample(today()), today(), None);
    state.tab = Tab::Timetable;
    let id = state.data.add_period(
        model::PeriodDraft { subject_id: "sub-math".into(), day: 9, start: 600, end: 660, room: String::new() },
        model::Stamp { unix_ms: 1, seq: 0 },
    );
    state.open_period_sheet(Some(id), 0);
    let mut rt = rt_with(state);
    frames(&mut rt, 40);
    assert!(has(&rt, "psheet"), "the sheet opens instead of panicking");
}

/// A fresh State on the Settings tab whose sync endpoint listens on a free port (not 8787).
fn sync_settings() -> State {
    let mut state = State::new(model::sample(today()), today(), None);
    state.sync = crate::sync::Link::new(None, 0);
    state.tab = Tab::Settings;
    state
}

fn wait_for(rt: &mut Runtime<State>, what: &str, done: impl Fn(&Runtime<State>) -> bool) {
    wait_for_with(rt, None, what, done);
}

/// Like `wait_for`, and also runs the inbox of a second device (the other end of the pairing).
fn wait_for_with(rt: &mut Runtime<State>, mut peer: Option<&mut State>, what: &str, done: impl Fn(&Runtime<State>) -> bool) {
    for _ in 0..400 {
        if let Some(p) = peer.as_deref_mut() {
            p.sync_drain();
        }
        // The app's `AppHandle::update_if` marks the view stale after a worker thread changed the
        // state; the headless runtime only re-runs the view after a handler, so press a switch
        // twice (it ends where it started) to get the same effect.
        if rt.state.sync_drain() {
            tap(rt, "sync-auto");
            tap(rt, "sync-auto");
        }
        rt.frame(1.0 / 60.0);
        if done(rt) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("timed out waiting for {what}: host {:?}, error {:?}, starting {}", rt.state.sync.host, rt.state.sync.error, rt.state.sync.host_starting);
}

#[test]
fn the_sync_card_starts_hosting_and_shows_the_code_to_type() {
    let mut rt = rt_with(sync_settings());
    assert!(has(&rt, "sync-card") && has(&rt, "sync-join"), "an unpaired device offers both ways");
    assert!(!has(&rt, "sync-host-stop") && !has(&rt, "sync-now") && !has(&rt, "sync-unpair"));
    tap(&mut rt, "sync-host");
    wait_for(&mut rt, "the code", |rt| rt.state.sync.host.is_some());
    assert!(has(&rt, "sync-code-text") && has(&rt, "sync-host-info"));
    if !rt.state.sync.host.as_ref().unwrap().addrs.is_empty() {
        scroll_into_view(&mut rt, "sync-qr");
        assert!(has(&rt, "sync-qr"), "a host with an address shows its QR code");
    }
    let code = rt.state.sync.host.as_ref().unwrap().code.clone();
    assert_eq!(code.len(), 9);
    assert!(has(&rt, "sync-host-stop") && !has(&rt, "sync-host"));
    assert!(rt.state.sync.cfg.hosting);
    tap(&mut rt, "sync-host-stop");
    assert!(!has(&rt, "sync-host-info") && has(&rt, "sync-host"));
    assert!(!rt.state.sync.cfg.hosting);
}

#[test]
fn typing_nothing_into_the_join_form_explains_what_is_missing() {
    let mut rt = rt_with(sync_settings());
    tap(&mut rt, "sync-pair");
    assert!(has(&rt, "sync-error"));
    assert_eq!(rt.state.sync.error.as_deref(), Some("Enter the address and the code shown on the other device"));
}

#[test]
fn the_settings_card_follows_a_pairing_through_the_first_sync_question() {
    let mut host = sync_settings();
    host.sync_host_start();
    let mut rt = rt_with(sync_settings());
    // Pump the host by hand: it is a second State here.
    while host.sync.host.is_none() {
        host.sync_drain();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    rt.state.sync.addr_in = TextEdit::new(format!("127.0.0.1:{}", host.sync.host_port()));
    rt.state.sync.code_in = TextEdit::new(host.sync.host.as_ref().unwrap().code.clone());
    tap(&mut rt, "sync-pair");
    wait_for_with(&mut rt, Some(&mut host), "the first-sync question", |rt| rt.state.sync.prompt.is_some());
    scroll_into_view(&mut rt, "sync-keep-both");
    assert!(has(&rt, "sync-keep-both") && has(&rt, "sync-keep-this") && has(&rt, "sync-keep-other"));
    assert!(!has(&rt, "sync-join"), "paired: the join form is gone");
    wait_for_with(&mut rt, Some(&mut host), "the other device's counts", |rt| rt.state.sync.prompt.as_ref().is_some_and(|p| p.remote.is_some()));
    tap(&mut rt, "sync-keep-both");
    assert!(!has(&rt, "sync-choice"));
    assert!(has(&rt, "sync-now") && has(&rt, "sync-unpair"));
    assert_eq!(rt.state.toast.as_deref(), Some("Paired — kept both"));
    tap(&mut rt, "sync-unpair");
    assert!(has(&rt, "sync-join") && !has(&rt, "sync-now"));
    host.sync_host_stop();
}

// ---------------------------------------------------------------- desktop layout

fn wide_app() -> Runtime<State> {
    let mut rt = Runtime::new(State::new(model::sample(today()), today(), None), view, (1080.0, 760.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, c: char) {
    rt.key(KeyEvent { key: Key::Command(c), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } });
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn a_wide_window_has_a_sidebar_and_a_centred_column() {
    let mut rt = wide_app();
    assert!(has(&rt, "sidebar") && !has(&rt, "nav"), "sidebar instead of the floating bar");
    let ([x, _, w, _], _) = rt.presented("nav-homework").expect("sidebar entry");
    assert!(x + w < SIDEBAR_W, "inside the sidebar");
    assert!(!has(&rt, "nav-settings") || rt.presented("nav-settings").unwrap().0[0] < SIDEBAR_W, "settings lives in the sidebar too");
    tap(&mut rt, "nav-homework");
    assert_eq!(rt.state.tab, Tab::Homework);
    let ([cx, _, cw, _], _) = rt.presented("card-h1").expect("a card");
    assert!((cw - COLUMN_W).abs() < 2.0, "the column stops at its maximum: {cw}");
    let middle = SIDEBAR_W + 1.0 + (1080.0 - SIDEBAR_W - 1.0) / 2.0;
    assert!((cx + cw / 2.0 - middle).abs() < 2.0, "and is centred beside the sidebar: {}", cx + cw / 2.0);
    // The timetable gets the wider column.
    tap(&mut rt, "nav-timetable");
    let ([_, _, gw, _], _) = rt.presented("timetable-screen").expect("timetable");
    assert!(gw > COLUMN_W + 100.0, "the grid uses more room: {gw}");
}

#[test]
fn narrowing_the_window_brings_the_phone_layout_back() {
    let mut rt = wide_app();
    rt.set_viewport((WIDE_AT - 20.0, 760.0), 1.0);
    rt.frame(1.0 / 60.0);
    assert!(has(&rt, "nav") && !has(&rt, "sidebar"));
    rt.set_viewport((1080.0, 760.0), 1.0);
    rt.frame(1.0 / 30.0);
    assert!(has(&rt, "sidebar") && !has(&rt, "nav"));
}

#[test]
fn on_a_wide_window_a_sheet_is_a_centred_dialog() {
    let mut rt = wide_app();
    tap(&mut rt, "nav-homework");
    tap(&mut rt, "add");
    assert!(rt.state.sheet_open);
    let ([x, y, w, h], _) = rt.presented("sheet").expect("dialog");
    assert!((w - 560.0).abs() < 1.0 && (x + w / 2.0 - 540.0).abs() < 2.0, "560 wide, centred: {x} {w}");
    assert!(y > 10.0 && y + h < 750.0, "floating, not docked to the bottom: {y} {h}");
    // A click inside keeps it open; one outside closes it.
    rt.pointer_down(x + w / 2.0, y + 20.0);
    rt.pointer_up(x + w / 2.0, y + 20.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.sheet_open);
    rt.pointer_down(5.0, 5.0);
    rt.pointer_up(5.0, 5.0);
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.sheet_open);
}

#[test]
fn keyboard_shortcuts_switch_tabs_and_add_things() {
    let mut rt = wide_app();
    rt.on_key = Some(on_key);
    press(&mut rt, '3');
    assert_eq!(rt.state.tab, Tab::Homework);
    press(&mut rt, '2');
    assert_eq!(rt.state.tab, Tab::Timetable);
    press(&mut rt, ',');
    assert_eq!(rt.state.tab, Tab::Settings);
    press(&mut rt, ',');
    assert_eq!(rt.state.tab, Tab::Timetable, "again goes back");
    press(&mut rt, '3');
    press(&mut rt, 'n');
    assert!(rt.state.sheet_open, "Ctrl+N on Homework adds homework");
    press(&mut rt, '4');
    assert_eq!(rt.state.tab, Tab::Homework, "tabs don't change under an open sheet");
    press(&mut rt, 'n');
    assert!(rt.state.sheet_open);
}
