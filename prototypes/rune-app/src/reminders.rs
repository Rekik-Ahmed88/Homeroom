//! Reminder rules: a port of `checkReminders` (src/lib/reminders.ts) and the reminder parts of the
//! store (`enableAllReminders`). Pure: given the data, what was already shown and "now", it says
//! which reminders are due. Showing them (toast, OS notification) is the app's job.
//!
//! Like the web app, this only fires while the app is open: it is evaluated once a minute (and when
//! settings change). Scheduling for a closed app is a separate question (see the README).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Data, parse_minutes};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Master switch.
    #[serde(default)]
    pub reminders_enabled: bool,
    /// Minutes before a class starts, or `None` = off.
    #[serde(default)]
    pub class_reminder_minutes: Option<u32>,
    /// Default days-before for homework, or `None` = off.
    #[serde(default)]
    pub homework_reminder_days: Option<u32>,
    /// Default days-before for exams, or `None` = off.
    #[serde(default)]
    pub exam_reminder_days: Option<u32>,
    /// The web app's profile name. Not shown anywhere yet; kept so a backup round-trips it.
    #[serde(default)]
    pub student_name: String,
    /// `"system"`, `"light"` or `"dark"` in the web app. This prototype has no theme switch yet.
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub sample_banner_dismissed: bool,
    #[serde(flatten)]
    pub extra: crate::model::Extra,
}

fn default_theme() -> String {
    "system".into()
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            reminders_enabled: false,
            class_reminder_minutes: None,
            homework_reminder_days: None,
            exam_reminder_days: None,
            student_name: String::new(),
            theme: default_theme(),
            sample_banner_dismissed: false,
            extra: Default::default(),
        }
    }
}

impl Settings {
    /// The web app's sample/default values: on, 15 min, 1 day, 1 day.
    pub fn on() -> Settings {
        Settings {
            reminders_enabled: true,
            class_reminder_minutes: Some(15),
            homework_reminder_days: Some(1),
            exam_reminder_days: Some(1),
            ..Settings::default()
        }
    }
}

/// What has been shown already: key → stamp. Persisted, so a restart doesn't repeat reminders.
pub type Seen = BTreeMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Class,
    Homework,
    Exam,
    /// "Send a test notification" from settings.
    Test,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Class => "class",
            Kind::Homework => "homework",
            Kind::Exam => "exam",
            Kind::Test => "test",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "class" => Some(Kind::Class),
            "homework" => Some(Kind::Homework),
            "exam" => Some(Kind::Exam),
            "test" => Some(Kind::Test),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub kind: Kind,
    /// The class or homework id this is about.
    pub item_id: String,
    /// Key in [`Seen`].
    pub key: String,
    /// Value stored under `key` once shown.
    pub stamp: String,
    pub title: &'static str,
    pub body: String,
}

pub const TITLE: &str = "Homeroom reminder";

/// Reminders that are due now and haven't been shown. Same rules as the web app:
///
/// - **Classes:** today's classes that start within `class_reminder_minutes` (0 = at the start
///   minute), once per class per day.
/// - **Homework:** not done, due today or within the item's own `reminder_days_before`, once per
///   due date per day.
pub fn due(data: &Data, seen: &Seen, today: Date, now_min: u32) -> Vec<Reminder> {
    let s = &data.settings;
    if !s.reminders_enabled {
        return Vec::new();
    }
    let today_s = today.to_string();
    let mut out = Vec::new();

    if let Some(window) = s.class_reminder_minutes {
        for p in data.periods_for_day(today.weekday() as u8) {
            let start = parse_minutes(&p.start);
            if start < now_min || start - now_min > window {
                continue;
            }
            let key = format!("class:{}", p.id);
            if seen.get(&key) == Some(&today_s) {
                continue;
            }
            let name = data.subject(&p.subject_id).map_or("Class", |s| s.name.as_str());
            let room = if p.room.is_empty() { String::new() } else { format!(" ({})", p.room) };
            let mins = start - now_min;
            let when = if mins == 0 { "starting now".to_string() } else { format!("in {mins} min") };
            out.push(Reminder {
                kind: Kind::Class,
                item_id: p.id.clone(),
                key,
                stamp: today_s.clone(),
                title: TITLE,
                body: format!("Class {when}: {name}{room}"),
            });
        }
    }

    for h in data.homework_in_scope() {
        let (Some(reminder), Some(due)) = (h.reminder_days_before, h.due()) else { continue };
        if h.done {
            continue;
        }
        let left = today.days_until(due);
        if left < 0 || left > i64::from(reminder) {
            continue;
        }
        let stamp = format!("{}:{today_s}", h.due_date);
        if seen.get(&h.id) == Some(&stamp) {
            continue;
        }
        let body = if left == 0 {
            format!("Homework due today: {}", h.title)
        } else {
            format!("Homework due in {left} day(s): {}", h.title)
        };
        out.push(Reminder { kind: Kind::Homework, item_id: h.id.clone(), key: h.id.clone(), stamp, title: TITLE, body });
    }

    // Exams: same rule as homework, until they are graded.
    for e in data.exams_in_scope() {
        let (Some(reminder), Some(date)) = (e.reminder_days_before, e.day()) else { continue };
        if e.score.is_some() {
            continue;
        }
        let left = today.days_until(date);
        if left < 0 || left > i64::from(reminder) {
            continue;
        }
        let stamp = format!("{}:{today_s}", e.date);
        if seen.get(&e.id) == Some(&stamp) {
            continue;
        }
        let body = if left == 0 {
            format!("Exam due today: {}", e.title)
        } else {
            format!("Exam due in {left} day(s): {}", e.title)
        };
        out.push(Reminder { kind: Kind::Exam, item_id: e.id.clone(), key: e.id.clone(), stamp, title: TITLE, body });
    }
    out
}

/// One line saying which class the class reminder is waiting for, so "nothing happened" can be told
/// apart from "nothing to remind about": the next class today and when its reminder fires.
pub fn next_class_line(data: &Data, seen: &Seen, today: Date, now_min: u32) -> String {
    let Some(window) = data.settings.class_reminder_minutes else {
        return "Class reminders are off.".into();
    };
    let next = data
        .periods_for_day(today.weekday() as u8)
        .into_iter()
        .filter(|p| parse_minutes(&p.start) >= now_min)
        .min_by_key(|p| parse_minutes(&p.start));
    let Some(p) = next else {
        return "No more classes today, so nothing to remind about until the next school day.".into();
    };
    let start = parse_minutes(&p.start);
    let name = data.subject(&p.subject_id).map_or("Class", |s| s.name.as_str());
    let shown = seen.get(&format!("class:{}", p.id)) == Some(&today.to_string());
    let tail = if shown {
        "already reminded".to_string()
    } else if start - now_min <= window {
        "reminder is due now".to_string()
    } else {
        format!("reminder in {} min", start - now_min - window)
    };
    format!("Next class: {name} at {} ({tail}).", crate::model::fmt_minutes(start))
}

/// A "−" / "+" stepper over an optional number: stepping down from 0 turns it off, stepping up from
/// off starts at `default`.
pub fn step(value: Option<u32>, delta: i32, max: u32, default: u32) -> Option<u32> {
    match value {
        None if delta > 0 => Some(default),
        None => None,
        Some(0) if delta < 0 => None,
        Some(v) => Some((v as i32 + delta).clamp(0, max as i32) as u32),
    }
}

impl Data {
    /// Master switch on: fills in any missing category default and turns on every homework item that
    /// had reminders off, like `enableAllReminders` in the store.
    pub fn enable_all_reminders(&mut self) {
        let class = self.settings.class_reminder_minutes.unwrap_or(15);
        let hw = self.settings.homework_reminder_days.unwrap_or(1);
        let exam = self.settings.exam_reminder_days.unwrap_or(1);
        // Field by field: the profile name, theme and unknown settings must survive.
        self.settings.reminders_enabled = true;
        self.settings.class_reminder_minutes = Some(class);
        self.settings.homework_reminder_days = Some(hw);
        self.settings.exam_reminder_days = Some(exam);
        for h in &mut self.homework {
            h.reminder_days_before.get_or_insert(hw);
        }
        for e in &mut self.exams {
            e.reminder_days_before.get_or_insert(exam);
        }
    }

    /// The per-item bell on an exam card.
    pub fn set_exam_reminder(&mut self, id: &str, on: bool) {
        let default = self.settings.exam_reminder_days.unwrap_or(1);
        if let Some(e) = self.exams.iter_mut().find(|e| e.id == id) {
            e.reminder_days_before = on.then_some(default);
        }
    }

    /// The per-item bell: on = the category default (or 1 day), off = none.
    pub fn set_homework_reminder(&mut self, id: &str, on: bool) {
        let default = self.settings.homework_reminder_days.unwrap_or(1);
        if let Some(h) = self.homework.iter_mut().find(|h| h.id == id) {
            h.reminder_days_before = on.then_some(default);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Homework, Period, Priority, Subject, SubjectColor};

    fn today() -> Date {
        Date::parse("2026-12-17").unwrap() // Thursday
    }

    fn data() -> Data {
        let hw = |id: &str, due: &str, reminder, done| Homework {
            id: id.into(),
            subject_id: "m".into(),
            title: format!("Task {id}"),
            notes: String::new(),
            due_date: due.into(),
            priority: Priority::Medium,
            done,
            created_at: String::new(),
            reminder_days_before: reminder,
            extra: Default::default(),
        };
        Data {
            subjects: vec![Subject {
                id: "m".into(),
                name: "Maths".into(),
                color: SubjectColor::Pine,
                course_code: String::new(),
                teacher: String::new(),
                attendance_target: 75,
                semester_id: "sem".into(),
                extra: Default::default(),
            }],
            active_semester_id: "sem".into(),
            periods: vec![
                Period { id: "c1".into(), subject_id: "m".into(), day: 3, start: "09:00".into(), end: "10:00".into(), room: "214".into(), extra: Default::default() },
                Period { id: "c2".into(), subject_id: "m".into(), day: 3, start: "13:30".into(), end: "14:30".into(), room: String::new(), extra: Default::default() },
                Period { id: "c3".into(), subject_id: "m".into(), day: 1, start: "09:00".into(), end: "10:00".into(), room: String::new(), extra: Default::default() },
            ],
            homework: vec![
                hw("today", "2026-12-17", Some(1), false),
                hw("tomorrow", "2026-12-18", Some(1), false),
                hw("later", "2026-12-25", Some(1), false),
                hw("off", "2026-12-18", None, false),
                hw("done", "2026-12-18", Some(3), true),
                hw("overdue", "2026-12-10", Some(3), false),
                hw("wide", "2026-12-20", Some(3), false),
            ],
            settings: Settings::on(),
            ..Data::default()
        }
    }

    fn bodies(v: &[Reminder]) -> Vec<&str> {
        v.iter().map(|r| r.body.as_str()).collect()
    }

    #[test]
    fn nothing_when_the_master_switch_is_off() {
        let mut d = data();
        d.settings.reminders_enabled = false;
        assert!(due(&d, &Seen::new(), today(), 8 * 60 + 50).is_empty());
    }

    #[test]
    fn classes_fire_inside_the_window_only() {
        let d = data();
        let at = |m| bodies(&due(&d, &Seen::new(), today(), m)).into_iter().filter(|b| b.starts_with("Class")).map(String::from).collect::<Vec<_>>();
        assert!(at(8 * 60 + 44).is_empty(), "16 min before: outside the 15 min window");
        assert_eq!(at(8 * 60 + 45), ["Class in 15 min: Maths (214)"]);
        assert_eq!(at(8 * 60 + 59), ["Class in 1 min: Maths (214)"]);
        assert_eq!(at(9 * 60), ["Class starting now: Maths (214)"]);
        assert!(at(9 * 60 + 1).is_empty(), "already started");
        assert_eq!(at(13 * 60 + 20), ["Class in 10 min: Maths"], "no room, no brackets");
    }

    #[test]
    fn class_reminders_respect_their_own_switch_and_other_weekdays() {
        let mut d = data();
        d.settings.class_reminder_minutes = None;
        assert!(due(&d, &Seen::new(), today(), 8 * 60 + 50).iter().all(|r| r.kind != Kind::Class));
        // Tuesday's class (c3) never fires on a Thursday.
        d.settings.class_reminder_minutes = Some(600);
        let ids: Vec<_> = due(&d, &Seen::new(), today(), 8 * 60).into_iter().filter(|r| r.kind == Kind::Class).map(|r| r.item_id).collect();
        assert_eq!(ids, ["c1", "c2"]);
    }

    #[test]
    fn homework_fires_within_its_days_and_skips_done_off_and_overdue() {
        let d = data();
        let hw: Vec<_> = due(&d, &Seen::new(), today(), 12 * 60).into_iter().filter(|r| r.kind == Kind::Homework).collect();
        let ids: Vec<_> = hw.iter().map(|r| r.item_id.as_str()).collect();
        assert_eq!(ids, ["today", "tomorrow", "wide"], "later is >1 day, off has no reminder, done/overdue skipped");
        assert_eq!(hw[0].body, "Homework due today: Task today");
        assert_eq!(hw[1].body, "Homework due in 1 day(s): Task tomorrow");
        assert_eq!(hw[2].body, "Homework due in 3 day(s): Task wide");
    }

    #[test]
    fn each_reminder_shows_once_per_day() {
        let d = data();
        let mut seen = Seen::new();
        let first = due(&d, &seen, today(), 8 * 60 + 50);
        assert!(!first.is_empty());
        for r in &first {
            seen.insert(r.key.clone(), r.stamp.clone());
        }
        assert!(due(&d, &seen, today(), 8 * 60 + 51).is_empty(), "nothing repeats within the day");
        // Next day: homework due tomorrow-of-yesterday is now due today, so it shows again once.
        let next = due(&d, &seen, today().add_days(1), 8 * 60);
        assert!(next.iter().any(|r| r.item_id == "tomorrow" && r.body == "Homework due today: Task tomorrow"));
        // Moving the due date makes the same item eligible again.
        let mut d2 = d.clone();
        d2.homework.iter_mut().find(|h| h.id == "today").unwrap().due_date = "2026-12-18".into();
        assert!(due(&d2, &seen, today(), 8 * 60).iter().any(|r| r.item_id == "today"));
    }

    #[test]
    fn enabling_everything_fills_defaults_and_turns_on_items() {
        let mut d = data();
        d.settings = Settings::default();
        d.homework.iter_mut().for_each(|h| h.reminder_days_before = None);
        d.homework[0].reminder_days_before = Some(5);
        d.enable_all_reminders();
        assert_eq!(d.settings, Settings::on());
        assert_eq!(d.homework[0].reminder_days_before, Some(5), "explicit per-item values are kept");
        assert!(d.homework[1..].iter().all(|h| h.reminder_days_before == Some(1)));
        d.settings.homework_reminder_days = Some(2);
        d.set_homework_reminder("later", false);
        assert_eq!(d.find("later").unwrap().reminder_days_before, None);
        d.set_homework_reminder("later", true);
        assert_eq!(d.find("later").unwrap().reminder_days_before, Some(2), "bell on = category default");
    }

    #[test]
    fn stepper_goes_off_below_zero_and_on_at_the_default() {
        assert_eq!(step(Some(15), 5, 120, 15), Some(20));
        assert_eq!(step(Some(118), 5, 120, 15), Some(120), "clamped at the max");
        assert_eq!(step(Some(3), -5, 120, 15), Some(0));
        assert_eq!(step(Some(0), -5, 120, 15), None, "below zero = off");
        assert_eq!(step(None, -5, 120, 15), None);
        assert_eq!(step(None, 5, 120, 15), Some(15), "from off, start at the default");
    }

    #[test]
    fn settings_read_a_web_backup_shape() {
        let s: Settings = serde_json::from_str(
            r#"{"studentName":"Alex","theme":"dark","remindersEnabled":true,"classReminderMinutes":null,"homeworkReminderDays":2,"examReminderDays":1}"#,
        )
        .unwrap();
        assert_eq!(s, Settings { reminders_enabled: true, class_reminder_minutes: None, homework_reminder_days: Some(2), exam_reminder_days: Some(1), student_name: "Alex".into(), theme: "dark".into(), ..Settings::default() });
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(), Settings::default());
    }

    #[test]
    fn next_class_line_explains_what_the_reminder_waits_for() {
        let mut d = data();
        d.settings = Settings::on();
        let seen = Seen::new();
        let line = |d: &Data, seen: &Seen, now| next_class_line(d, seen, today(), now);
        // The test data's Thursday class is whatever `data()` defines; just check the shapes.
        assert!(line(&d, &seen, 23 * 60 + 59).contains("No more classes today"));
        d.settings.class_reminder_minutes = None;
        assert_eq!(line(&d, &seen, 0), "Class reminders are off.");
    }

    #[test]
    fn exams_remind_like_homework_until_graded() {
        let mut d = data();
        d.settings = Settings::on();
        d.exams.push(crate::model::Exam {
            id: "e1".into(),
            subject_id: "m".into(),
            title: "Midterm".into(),
            notes: String::new(),
            date: "2026-12-19".into(),
            score: None,
            total: 50.0,
            created_at: String::new(),
            reminder_days_before: Some(2),
            extra: Default::default(),
        });
        let seen = Seen::new();
        let r = due(&d, &seen, today(), 8 * 60);
        let e = r.iter().find(|r| r.kind == Kind::Exam).expect("2 days out, 2 days before");
        assert_eq!(e.body, "Exam due in 2 day(s): Midterm");
        assert_eq!(e.stamp, "2026-12-19:2026-12-17");
        let mut seen = Seen::new();
        seen.insert("e1".into(), "2026-12-19:2026-12-17".into());
        assert!(due(&d, &seen, today(), 8 * 60).iter().all(|r| r.kind != Kind::Exam), "once a day");
        d.exams[0].score = Some(40.0);
        assert!(due(&d, &Seen::new(), today(), 8 * 60).iter().all(|r| r.kind != Kind::Exam), "graded: no more");
        d.exams[0].score = None;
        d.exams[0].date = "2026-12-16".into();
        assert!(due(&d, &Seen::new(), today(), 8 * 60).iter().all(|r| r.kind != Kind::Exam), "past: no");
        d.exams[0].date = "2026-12-30".into();
        d.exams[0].reminder_days_before = None;
        d.enable_all_reminders();
        assert_eq!(d.exams[0].reminder_days_before, Some(1), "enable-all fills exams too");
    }
}
