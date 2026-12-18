//! Reminders for a closed app.
//!
//! The in-app rules (`reminders::due`) only run while the app is open, like the web app's. To
//! notify while it is closed, the app writes a **plan**: the reminders that will become due in the
//! next two weeks, each with its exact local time turned into an epoch millisecond. On Android a
//! small Kotlin helper (`Background.kt`) reads `alarms.json` when the app is left, sets one
//! `AlarmManager` alarm per entry, and a `BroadcastReceiver` posts the notification when it fires,
//! even if the app's process is gone. No reminder rules live in Kotlin: it only schedules and shows
//! what this module planned.
//!
//! Files in the app's data folder (all small JSON/text):
//! - `alarms.json`: the plan (written here, read by Kotlin).
//! - `alarm-status.txt`: how Kotlin armed it (`exact|inexact`, count, next time).
//! - `fired-*.txt`: one small file per reminder Kotlin showed, holding `key<TAB>stamp`; merged into
//!   `reminders-seen.json` here (and deleted), so opening the app doesn't repeat it.
//! - `open-request.txt`: `kind<TAB>id`, written by Kotlin when a notification was tapped.
//!
//! Homework and exams have no clock time (the web app fires them at the first check of the day),
//! so a closed app uses a fixed [`DAILY_MINUTE`] (07:30). Classes fire `class_reminder_minutes`
//! before they start. Times are converted with the phone's *current* UTC offset, so a plan made
//! just before a daylight-saving change can be an hour off until the app is opened again.

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Data, parse_minutes};
use crate::reminders::{Kind, Seen, TITLE};

/// When a closed app reminds about homework and exams due soon: 07:30 local.
pub const DAILY_MINUTE: u32 = 7 * 60 + 30;
/// How far ahead the plan looks. A phone not opened for longer than this stops getting reminders.
pub const HORIZON_DAYS: i64 = 14;
/// At most this many alarms are armed (Android allows far more).
pub const MAX_ALARMS: usize = 60;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planned {
    /// Epoch milliseconds.
    pub at: i64,
    /// Key in `reminders-seen.json` (`class:<id>`, or the homework/exam id).
    pub key: String,
    /// Value stored under `key` once shown.
    pub stamp: String,
    /// `class`, `homework`, `exam` or `test`: what a tap opens.
    pub kind: String,
    pub id: String,
    pub title: String,
    pub body: String,
}

/// Epoch milliseconds of `minutes` after local midnight on `day`, for a zone `offset_ms` east of UTC.
pub fn local_ms(day: Date, minutes: i64, offset_ms: i64) -> i64 {
    day.unix_days() * 86_400_000 + minutes * 60_000 - offset_ms
}

/// The reminders to arm, soonest first: everything that will become due after `now_ms`, within the
/// horizon, not already shown, from the same rules as `reminders::due`.
pub fn plan(data: &Data, seen: &Seen, today: Date, now_ms: i64, offset_ms: i64) -> Vec<Planned> {
    let s = &data.settings;
    if !s.reminders_enabled {
        return Vec::new();
    }
    let mut out = Vec::new();

    if let Some(window) = s.class_reminder_minutes {
        for d in 0..=HORIZON_DAYS {
            let day = today.add_days(d);
            for p in data.periods_for_day(day.weekday() as u8) {
                let start = i64::from(parse_minutes(&p.start));
                let at = local_ms(day, start - i64::from(window), offset_ms);
                let key = format!("class:{}", p.id);
                let stamp = day.to_string();
                if at <= now_ms || seen.get(&key) == Some(&stamp) {
                    continue;
                }
                let name = data.subject(&p.subject_id).map_or("Class", |s| s.name.as_str());
                let room = if p.room.is_empty() { String::new() } else { format!(" ({})", p.room) };
                let when = if window == 0 { "starting now".to_string() } else { format!("in {window} min") };
                out.push(Planned {
                    at,
                    key,
                    stamp,
                    kind: Kind::Class.as_str().into(),
                    id: p.id.clone(),
                    title: TITLE.into(),
                    body: format!("Class {when}: {name}{room}"),
                });
            }
        }
    }

    let mut dated = |kind: Kind, id: &str, title: &str, label: &str, due: Date, days_before: u32| {
        for left in (0..=i64::from(days_before)).rev() {
            let day = due.add_days(-left);
            if day < today || day > today.add_days(HORIZON_DAYS) {
                continue;
            }
            let at = local_ms(day, i64::from(DAILY_MINUTE), offset_ms);
            let stamp = format!("{due}:{day}");
            if at <= now_ms || seen.get(id) == Some(&stamp) {
                continue;
            }
            let body = if left == 0 { format!("{label} due today: {title}") } else { format!("{label} due in {left} day(s): {title}") };
            out.push(Planned {
                at,
                key: id.to_string(),
                stamp,
                kind: kind.as_str().into(),
                id: id.to_string(),
                title: TITLE.into(),
                body,
            });
        }
    };
    for h in data.homework_in_scope() {
        if let (Some(days), Some(due), false) = (h.reminder_days_before, h.due(), h.done) {
            dated(Kind::Homework, &h.id, &h.title, "Homework", due, days);
        }
    }
    for e in data.exams_in_scope() {
        if let (Some(days), Some(due), None) = (e.reminder_days_before, e.day(), e.score) {
            dated(Kind::Exam, &e.id, &e.title, "Exam", due, days);
        }
    }

    out.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.key.cmp(&b.key)));
    out.truncate(MAX_ALARMS);
    out
}

/// "Fri 14:45" for a plan entry, in the zone `offset_ms` east of UTC.
pub fn when_label(at: i64, offset_ms: i64) -> String {
    let local = at + offset_ms;
    let day = Date::from_unix_secs(local.div_euclid(1000));
    let min = local.div_euclid(60_000).rem_euclid(1440);
    format!("{} {:02}:{:02}", day.weekday_name(), min / 60, min % 60)
}

/// What the Settings card says about the plan.
pub fn summary(plan: &[Planned], enabled: bool, offset_ms: i64) -> String {
    if !enabled {
        return "Turn reminders on to get them while the app is closed.".into();
    }
    match plan.first() {
        None => "Nothing to remind about in the next two weeks.".into(),
        Some(first) => format!(
            "{} queued for when the app is closed. Next: {}, {}",
            plan.len(),
            when_label(first.at, offset_ms),
            first.body
        ),
    }
}

/// `key<TAB>stamp` lines the Kotlin receiver appended when it showed a reminder.
pub fn parse_fired(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

/// `kind<TAB>id` from `open-request.txt`.
pub fn parse_open_request(text: &str) -> Option<(String, String)> {
    let (k, v) = text.trim().split_once('\t')?;
    (!k.is_empty() && !v.is_empty()).then(|| (k.to_string(), v.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sample;
    use crate::reminders::Settings;

    fn today() -> Date {
        Date::parse("2026-12-17").unwrap() // Thursday
    }

    /// 08:00 local on `today()` in a zone 2 hours east of UTC.
    const OFFSET: i64 = 2 * 3_600_000;
    fn now_ms() -> i64 {
        local_ms(today(), 8 * 60, OFFSET)
    }

    #[test]
    fn local_time_is_converted_with_the_zone_offset() {
        // 09:00 on 1970-01-02 at UTC+2 is 07:00 UTC.
        let d = Date::parse("1970-01-02").unwrap();
        assert_eq!(local_ms(d, 9 * 60, OFFSET), 86_400_000 + 7 * 3_600_000);
        assert_eq!(when_label(local_ms(today(), 14 * 60 + 45, OFFSET), OFFSET), "Thu 14:45");
    }

    #[test]
    fn classes_are_planned_n_minutes_before_and_in_order() {
        let mut d = sample(today());
        d.settings = Settings::on();
        let plan = plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        assert!(plan.windows(2).all(|w| w[0].at <= w[1].at), "soonest first");
        let first = plan.iter().find(|p| p.kind == "class").expect("a class is coming");
        // Thursday 08:00 now; History (p13) starts at 09:00 → 08:45.
        assert_eq!(first.id, "p13");
        assert_eq!(first.at, local_ms(today(), 8 * 60 + 45, OFFSET));
        assert_eq!(first.body, "Class in 15 min: History (305)");
        assert_eq!(first.stamp, "2026-12-17");
    }

    #[test]
    fn nothing_in_the_past_or_already_shown_and_nothing_when_off() {
        let mut d = sample(today());
        d.settings = Settings::on();
        let mut seen = Seen::new();
        // Past the 08:45 reminder: p13 is skipped today, but still planned for next Thursday.
        let late = local_ms(today(), 8 * 60 + 50, OFFSET);
        let plan_late = plan(&d, &seen, today(), late, OFFSET);
        assert!(plan_late.iter().all(|p| p.at > late));
        assert!(plan_late.iter().any(|p| p.id == "p13" && p.stamp == "2026-12-24"));
        // Already shown today.
        seen.insert("class:p13".into(), "2026-12-17".into());
        assert!(plan(&d, &seen, today(), now_ms(), OFFSET).iter().all(|p| !(p.id == "p13" && p.stamp == "2026-12-17")));
        d.settings.reminders_enabled = false;
        assert!(plan(&d, &Seen::new(), today(), now_ms(), OFFSET).is_empty());
        d.settings.reminders_enabled = true;
        d.settings.class_reminder_minutes = None;
        assert!(plan(&d, &Seen::new(), today(), now_ms(), OFFSET).iter().all(|p| p.kind != "class"));
    }

    #[test]
    fn homework_and_exams_fire_at_the_daily_time_on_each_day_of_their_window() {
        let mut d = sample(today());
        d.settings = Settings::on();
        d.set_exam_reminder("ex3", true);
        d.exams.iter_mut().find(|e| e.id == "ex3").unwrap().reminder_days_before = Some(2); // exam 20+1 = 2026-12-20
        let plan = plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        let ex: Vec<_> = plan.iter().filter(|p| p.key == "ex3").collect();
        // 2 days before, 1 day before, on the day.
        assert_eq!(ex.iter().map(|p| p.body.as_str()).collect::<Vec<_>>(), ["Exam due in 2 day(s): Mechanics midterm", "Exam due in 1 day(s): Mechanics midterm", "Exam due today: Mechanics midterm"]);
        assert_eq!(ex[0].at, local_ms(Date::parse("2026-12-18").unwrap(), 7 * 60 + 30, OFFSET));
        assert_eq!(ex[0].stamp, "2026-12-20:2026-12-18");
        // h2 is due today (reminder 1 day): today's 07:30 has passed, so only... nothing for it today.
        assert!(plan.iter().all(|p| p.key != "h2"));
        // h3 is due tomorrow with 1 day: tomorrow's 07:30 is still ahead (the on-the-day one).
        assert!(plan.iter().any(|p| p.key == "h3" && p.body == "Homework due today: Read acts 1–2 of Hamlet"));
        // Graded exams and finished homework never plan.
        d.exams.iter_mut().find(|e| e.id == "ex3").unwrap().score = Some(1.0);
        d.homework.iter_mut().find(|h| h.id == "h3").unwrap().done = true;
        let plan = super::plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        assert!(plan.iter().all(|p| p.key != "ex3" && p.key != "h3"));
    }

    #[test]
    fn the_plan_is_capped_and_bounded_by_the_horizon() {
        let mut d = sample(today());
        d.settings = Settings::on();
        let plan = plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        assert!(plan.len() <= MAX_ALARMS);
        let end = local_ms(today().add_days(HORIZON_DAYS + 1), 0, OFFSET);
        assert!(plan.iter().all(|p| p.at < end));
    }

    #[test]
    fn plan_round_trips_through_json_for_the_kotlin_side() {
        let mut d = sample(today());
        d.settings = Settings::on();
        let p = plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        let json = serde_json::to_string(&p).unwrap();
        let back: Vec<Planned> = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
        for field in ["\"at\"", "\"key\"", "\"stamp\"", "\"kind\"", "\"id\"", "\"title\"", "\"body\""] {
            assert!(json.contains(field), "Kotlin reads {field}");
        }
    }

    #[test]
    fn fired_and_open_files_parse() {
        let fired = parse_fired("class:p13\t2026-12-17\nh2\t2026-12-17:2026-12-17\n\nbroken line\n");
        assert_eq!(fired, [("class:p13".to_string(), "2026-12-17".to_string()), ("h2".to_string(), "2026-12-17:2026-12-17".to_string())]);
        assert_eq!(parse_open_request("homework\th3\n"), Some(("homework".into(), "h3".into())));
        assert_eq!(parse_open_request("homework\n"), None);
        assert_eq!(parse_open_request(""), None);
    }

    #[test]
    fn summary_says_what_is_queued() {
        assert!(summary(&[], true, 0).contains("Nothing"));
        assert!(summary(&[], false, 0).contains("Turn reminders on"));
        let mut d = sample(today());
        d.settings = Settings::on();
        let p = plan(&d, &Seen::new(), today(), now_ms(), OFFSET);
        let s = summary(&p, true, OFFSET);
        assert!(s.contains("queued") && s.contains("Thu 08:45"));
    }
}
