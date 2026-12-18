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
    let dir = std::env::temp_dir().join(format!("homeroom-proto-{}", std::process::id()));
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
        r#"{"format":"homeroom-backup","version":1,"data":{"subjects":[],"homework":[]}}"#,
    )
    .unwrap();
    assert_eq!(load(&dir2.join("homework.json")).unwrap(), Data::default());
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
    tap(&mut rt, "rem-perm");
    assert_eq!(requests(), 1);
}

#[test]
fn test_notification_goes_through_the_same_path() {
    let mut s = reminder_state();
    s.perm = os::Perm::Allowed;
    let mut rt = rt_with(s);
    tap(&mut rt, "nav-settings");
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
fn old_files_without_exams_get_the_sample_ones_but_real_data_does_not() {
    let mut old = model::sample(today());
    old.exams.clear();
    old.attendance.clear();
    old.seed_sample_extras(today());
    assert_eq!(old.exams.len(), 4);
    assert!(!old.attendance.is_empty());
    // Not the sample subjects → untouched.
    let mut real = model::Data::default();
    real.seed_sample_extras(today());
    assert!(real.exams.is_empty() && real.attendance.is_empty());
    // A web backup's exams and attendance come through, with the per-subject target.
    let backup = r#"{"format":"homeroom-backup","version":1,"data":{"subjects":[{"id":"s","name":"X","color":"pine","attendanceTarget":80}],
        "exams":[{"id":"e","subjectId":"s","title":"T","date":"2026-12-20","score":null,"total":40,"reminderDaysBefore":null}],
        "attendance":[{"id":"a","subjectId":"s","date":"2026-12-10","status":"late","note":""}]}}"#;
    let d = model::Data::from_backup(backup).unwrap();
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
