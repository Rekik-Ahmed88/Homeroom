use super::*;
use rune::{Env, Runtime};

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
    let (sx, sy) = rt.find("sheet-scroll").expect("scroll area");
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
    tap(&mut rt, "open-h5");
    scroll_sheet_to_end(&mut rt); // Delete sits at the bottom of the form, below the fold
    tap(&mut rt, "delete");
    assert!(rt.state.data.find("h5").is_some(), "first press only arms it");
    tap(&mut rt, "delete");
    assert!(rt.state.data.find("h5").is_none());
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
