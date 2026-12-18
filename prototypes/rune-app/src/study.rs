//! Pure rules for the Exams and Attendance screens: ports of `examPercent`, `groupExams`,
//! `examAverage`, `attendanceStats`, `recordFor` and `remainingSkips` in `src/lib/selectors.ts`.
//! No UI here.

use crate::model::{AttendanceRecord, AttendanceStatus, Exam};

/// `groupExams`: upcoming (ungraded) by date then title; graded by date, newest first, then title.
pub fn group_exams<'a>(items: &[&'a Exam]) -> (Vec<&'a Exam>, Vec<&'a Exam>) {
    let mut upcoming: Vec<&Exam> = items.iter().copied().filter(|e| e.score.is_none()).collect();
    upcoming.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.title.cmp(&b.title)));
    let mut graded: Vec<&Exam> = items.iter().copied().filter(|e| e.score.is_some()).collect();
    graded.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title)));
    (upcoming, graded)
}

/// Mean of the graded percentages, rounded, or `None` when nothing is graded.
pub fn exam_average(items: &[&Exam]) -> Option<u32> {
    let graded: Vec<u32> = items.iter().filter_map(|e| e.percent()).collect();
    if graded.is_empty() {
        return None;
    }
    Some((graded.iter().sum::<u32>() as f64 / graded.len() as f64).round() as u32)
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Stats {
    pub total: u32,
    pub present: u32,
    pub absent: u32,
    pub late: u32,
    pub excused: u32,
    /// Present + absent + late; excused days are ignored.
    pub counted: u32,
    pub percent: Option<u32>,
}

/// `attendanceStats`: late counts as present, excused is ignored.
pub fn stats<'a>(records: impl IntoIterator<Item = &'a AttendanceRecord>, subject: Option<&str>) -> Stats {
    let mut s = Stats::default();
    for r in records.into_iter().filter(|r| subject.is_none_or(|id| r.subject_id == id)) {
        s.total += 1;
        match r.status {
            AttendanceStatus::Present => s.present += 1,
            AttendanceStatus::Absent => s.absent += 1,
            AttendanceStatus::Late => s.late += 1,
            AttendanceStatus::Excused => s.excused += 1,
        }
    }
    s.counted = s.present + s.absent + s.late;
    if s.counted > 0 {
        s.percent = Some((f64::from(s.present + s.late) / f64::from(s.counted) * 100.0).round() as u32);
    }
    s
}

/// `remainingSkips`: how many more classes can be missed before dropping under `target` percent.
pub fn remaining_skips(s: &Stats, target: u32) -> Option<u32> {
    if s.counted == 0 || target == 0 {
        return None;
    }
    let attended = f64::from(s.present + s.late);
    let mut skips = 0;
    let mut counted = s.counted;
    while counted < 400 {
        let next = counted + 1;
        if attended / f64::from(next) * 100.0 < f64::from(target) {
            break;
        }
        skips += 1;
        counted = next;
    }
    Some(skips)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exam(id: &str, title: &str, date: &str, score: Option<f64>, total: f64) -> Exam {
        Exam {
            id: id.into(),
            subject_id: "s".into(),
            title: title.into(),
            notes: String::new(),
            date: date.into(),
            score,
            total,
            created_at: String::new(),
            reminder_days_before: None,
            extra: Default::default(),
        }
    }

    fn rec(status: AttendanceStatus) -> AttendanceRecord {
        AttendanceRecord { id: "r".into(), subject_id: "s".into(), date: "2026-12-01".into(), status, note: String::new(), extra: Default::default() }
    }

    #[test]
    fn percent_rounds_and_needs_a_score() {
        assert_eq!(exam("a", "A", "2026-12-01", Some(34.0), 40.0).percent(), Some(85));
        assert_eq!(exam("a", "A", "2026-12-01", Some(28.0), 40.0).percent(), Some(70));
        assert_eq!(exam("a", "A", "2026-12-01", Some(1.0), 3.0).percent(), Some(33));
        assert_eq!(exam("a", "A", "2026-12-01", None, 40.0).percent(), None);
        assert_eq!(exam("a", "A", "2026-12-01", Some(5.0), 0.0).percent(), None);
    }

    #[test]
    fn groups_sort_like_the_web_app() {
        let a = exam("a", "B quiz", "2026-12-20", None, 10.0);
        let b = exam("b", "A quiz", "2026-12-20", None, 10.0);
        let c = exam("c", "Early", "2026-12-10", None, 10.0);
        let d = exam("d", "Old", "2026-11-01", Some(5.0), 10.0);
        let e = exam("e", "New", "2026-12-05", Some(9.0), 10.0);
        let (up, graded) = group_exams(&[&a, &b, &c, &d, &e]);
        assert_eq!(up.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        assert_eq!(graded.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["e", "d"]);
    }

    #[test]
    fn average_is_the_mean_of_graded_percentages() {
        let a = exam("a", "A", "2026-12-01", Some(34.0), 40.0); // 85
        let b = exam("b", "B", "2026-12-02", Some(28.0), 40.0); // 70
        let c = exam("c", "C", "2026-12-03", None, 40.0);
        assert_eq!(exam_average(&[&a, &b, &c]), Some(78), "77.5 rounds up");
        assert_eq!(exam_average(&[&c]), None);
    }

    #[test]
    fn attendance_counts_late_as_present_and_ignores_excused() {
        use AttendanceStatus::*;
        let r = [rec(Present), rec(Present), rec(Late), rec(Absent), rec(Excused)];
        let s = stats(&r, None);
        assert_eq!((s.total, s.counted, s.excused), (5, 4, 1));
        assert_eq!(s.percent, Some(75));
        assert_eq!(stats(&[rec(Excused)], None).percent, None);
        assert_eq!(stats(&r, Some("other")).total, 0);
    }

    #[test]
    fn skips_left_matches_the_web_loop() {
        use AttendanceStatus::*;
        // 9 of 10 attended, target 75: attended/(10+k) >= .75 → 12 → 2 more misses allowed.
        let mut r = vec![rec(Present); 9];
        r.push(rec(Absent));
        let s = stats(&r, None);
        assert_eq!(remaining_skips(&s, 75), Some(2));
        // Already below target: zero left.
        let s = stats(&[rec(Present), rec(Absent)], None);
        assert_eq!(remaining_skips(&s, 75), Some(0));
        assert_eq!(remaining_skips(&Stats::default(), 75), None, "no marks");
        assert_eq!(remaining_skips(&s, 0), None, "no target");
        // The 400 cap.
        let s = stats(&vec![rec(Present); 399], None);
        assert_eq!(remaining_skips(&s, 1), Some(1));
    }
}
