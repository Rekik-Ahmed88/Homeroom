//! Data model and homework logic: pure Rust, no UI. Mirrors `src/lib/types.ts`, the homework part
//! of `src/lib/store.ts` and `groupHomework` in `src/lib/selectors.ts`.
//!
//! The JSON shape is the web app's (camelCase), so a `homeroom-backup` file's `data` object
//! deserializes straight into [`Data`]. Fields this prototype doesn't model (semesters, and every
//! setting except the reminder ones) are ignored on read, so **saving back into a real backup would
//! drop them**: this prototype keeps its own file and never writes a backup.

use serde::{Deserialize, Serialize};

use crate::date::Date;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubjectColor {
    Pine,
    Slate,
    Clay,
    Ink,
    Olive,
    Dusk,
    Sea,
    Wine,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: String,
    pub name: String,
    pub color: SubjectColor,
    /// Catalogue code shown on timetable blocks, e.g. "MATH-115". Empty = none.
    #[serde(default)]
    pub course_code: String,
    #[serde(default)]
    pub teacher: String,
    /// Minimum attendance % this subject aims to keep (the web app's per-subject default is 75).
    #[serde(default = "default_target")]
    pub attendance_target: u32,
}

pub const DEFAULT_TARGET: u32 = 75;

fn default_target() -> u32 {
    DEFAULT_TARGET
}

/// One block on the weekly timetable. Times are `HH:MM` strings, as the web app stores them.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub id: String,
    pub subject_id: String,
    /// 0 = Monday … 6 = Sunday.
    pub day: u8,
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub room: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PeriodDraft {
    pub subject_id: String,
    pub day: u8,
    /// Minutes since midnight.
    pub start: u32,
    pub end: u32,
    pub room: String,
}

pub const DAY_LETTERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
pub const DAY_FULL: [&str; 7] =
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// `"09:30"` → 570. Anything unparseable counts as 0, like `parseMinutes` in the web app.
pub fn parse_minutes(hhmm: &str) -> u32 {
    let mut it = hhmm.split(':').map(|n| n.trim().parse::<u32>().unwrap_or(0));
    it.next().unwrap_or(0) * 60 + it.next().unwrap_or(0)
}

pub fn fmt_minutes(m: u32) -> String {
    format!("{:02}:{:02}", m / 60 % 24, m % 60)
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Homework {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// `YYYY-MM-DD`, kept as the web app stores it.
    pub due_date: String,
    pub priority: Priority,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub created_at: String,
    /// Days before the due date to remind, or `None` when off.
    #[serde(default)]
    pub reminder_days_before: Option<u32>,
}

impl Homework {
    pub fn due(&self) -> Option<Date> {
        Date::parse(&self.due_date)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exam {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// `None` until graded.
    #[serde(default)]
    pub score: Option<f64>,
    pub total: f64,
    #[serde(default)]
    pub created_at: String,
    /// Days before the date to remind, or `None` when off.
    #[serde(default)]
    pub reminder_days_before: Option<u32>,
}

impl Exam {
    pub fn day(&self) -> Option<Date> {
        Date::parse(&self.date)
    }

    /// `examPercent`: rounded score/total, `None` when ungraded.
    pub fn percent(&self) -> Option<u32> {
        let score = self.score?;
        (self.total > 0.0).then(|| (score / self.total * 100.0).round() as u32)
    }
}

/// What the exam sheet edits.
#[derive(Clone, PartialEq, Debug)]
pub struct ExamDraft {
    pub subject_id: String,
    pub title: String,
    pub notes: String,
    pub date: Date,
    pub score: Option<f64>,
    pub total: f64,
    pub reminder_days_before: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttendanceStatus {
    Present,
    Absent,
    Late,
    Excused,
}

impl AttendanceStatus {
    pub const ALL: [AttendanceStatus; 4] =
        [AttendanceStatus::Present, AttendanceStatus::Late, AttendanceStatus::Absent, AttendanceStatus::Excused];

    pub fn label(self) -> &'static str {
        match self {
            AttendanceStatus::Present => "Present",
            AttendanceStatus::Late => "Late",
            AttendanceStatus::Absent => "Absent",
            AttendanceStatus::Excused => "Excused",
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttendanceRecord {
    pub id: String,
    pub subject_id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub status: AttendanceStatus,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Tombstone {
    pub id: String,
    pub at: i64,
}

/// What a form edits; `Homework` minus the fields the store owns.
#[derive(Clone, PartialEq, Debug)]
pub struct Draft {
    pub subject_id: String,
    pub title: String,
    pub notes: String,
    pub due_date: Date,
    pub priority: Priority,
    pub reminder_days_before: Option<u32>,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Data {
    #[serde(default)]
    pub subjects: Vec<Subject>,
    #[serde(default)]
    pub periods: Vec<Period>,
    #[serde(default)]
    pub settings: crate::reminders::Settings,
    #[serde(default)]
    pub homework: Vec<Homework>,
    #[serde(default)]
    pub exams: Vec<Exam>,
    #[serde(default)]
    pub attendance: Vec<AttendanceRecord>,
    /// Deleted ids, so sync (later) can propagate removals.
    #[serde(default)]
    pub tombstones: Vec<Tombstone>,
}

impl Data {
    pub fn subject(&self, id: &str) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.id == id)
    }

    pub fn find(&self, id: &str) -> Option<&Homework> {
        self.homework.iter().find(|h| h.id == id)
    }

    pub fn open_count(&self) -> usize {
        self.homework.iter().filter(|h| !h.done).count()
    }

    pub fn add(&mut self, draft: Draft, now: Stamp) -> String {
        let id = now.new_id();
        let item = Homework {
            id: id.clone(),
            subject_id: draft.subject_id,
            title: draft.title,
            notes: draft.notes,
            due_date: draft.due_date.to_string(),
            priority: draft.priority,
            done: false,
            created_at: now.iso(),
            reminder_days_before: draft.reminder_days_before,
        };
        self.homework.insert(0, item);
        id
    }

    pub fn update(&mut self, id: &str, draft: Draft) {
        if let Some(h) = self.homework.iter_mut().find(|h| h.id == id) {
            h.subject_id = draft.subject_id;
            h.title = draft.title;
            h.notes = draft.notes;
            h.due_date = draft.due_date.to_string();
            h.priority = draft.priority;
            h.reminder_days_before = draft.reminder_days_before;
        }
    }

    pub fn toggle(&mut self, id: &str) {
        if let Some(h) = self.homework.iter_mut().find(|h| h.id == id) {
            h.done = !h.done;
        }
    }

    pub fn delete(&mut self, id: &str, now: Stamp) {
        let before = self.homework.len();
        self.homework.retain(|h| h.id != id);
        if self.homework.len() != before {
            self.tombstones.push(Tombstone { id: id.to_string(), at: now.unix_ms });
        }
    }

    pub fn find_exam(&self, id: &str) -> Option<&Exam> {
        self.exams.iter().find(|e| e.id == id)
    }

    /// `addExam`: newest first.
    pub fn add_exam(&mut self, d: ExamDraft, now: Stamp) -> String {
        let id = now.new_id();
        self.exams.insert(
            0,
            Exam {
                id: id.clone(),
                subject_id: d.subject_id,
                title: d.title,
                notes: d.notes,
                date: d.date.to_string(),
                score: d.score,
                total: d.total,
                created_at: now.iso(),
                reminder_days_before: d.reminder_days_before,
            },
        );
        id
    }

    pub fn update_exam(&mut self, id: &str, d: ExamDraft) {
        if let Some(e) = self.exams.iter_mut().find(|e| e.id == id) {
            e.subject_id = d.subject_id;
            e.title = d.title;
            e.notes = d.notes;
            e.date = d.date.to_string();
            e.score = d.score;
            e.total = d.total;
            e.reminder_days_before = d.reminder_days_before;
        }
    }

    pub fn delete_exam(&mut self, id: &str, now: Stamp) {
        let before = self.exams.len();
        self.exams.retain(|e| e.id != id);
        if self.exams.len() != before {
            self.tombstones.push(Tombstone { id: id.to_string(), at: now.unix_ms });
        }
    }

    pub fn record_for(&self, subject_id: &str, date: &str) -> Option<&AttendanceRecord> {
        self.attendance.iter().find(|r| r.subject_id == subject_id && r.date == date)
    }

    /// `upsertAttendance`: one record per subject and day; marking again replaces the status.
    pub fn upsert_attendance(&mut self, subject_id: &str, date: Date, status: AttendanceStatus, now: Stamp) {
        let date = date.to_string();
        if let Some(r) = self.attendance.iter_mut().find(|r| r.subject_id == subject_id && r.date == date) {
            r.status = status;
            return;
        }
        self.attendance.push(AttendanceRecord {
            id: now.new_id(),
            subject_id: subject_id.to_string(),
            date,
            status,
            note: String::new(),
        });
    }

    /// First launch after this prototype gained exams and attendance: a file saved by an earlier
    /// build has neither, so give the sample data its sample exams and marks (only when the file is
    /// still the sample data, never to a real backup).
    pub fn seed_sample_extras(&mut self, today: Date) {
        let sample = sample(today);
        if self.subjects.iter().any(|s| s.id == "sub-math") && self.exams.is_empty() && self.attendance.is_empty() {
            self.exams = sample.exams;
            self.attendance = sample.attendance;
        }
    }

    pub fn add_period(&mut self, d: PeriodDraft, now: Stamp) -> String {
        let id = now.new_id();
        self.periods.push(Period {
            id: id.clone(),
            subject_id: d.subject_id,
            day: d.day,
            start: fmt_minutes(d.start),
            end: fmt_minutes(d.end),
            room: d.room,
        });
        id
    }

    pub fn update_period(&mut self, id: &str, d: PeriodDraft) {
        if let Some(p) = self.periods.iter_mut().find(|p| p.id == id) {
            p.subject_id = d.subject_id;
            p.day = d.day;
            p.start = fmt_minutes(d.start);
            p.end = fmt_minutes(d.end);
            p.room = d.room;
        }
    }

    pub fn delete_period(&mut self, id: &str, now: Stamp) {
        let before = self.periods.len();
        self.periods.retain(|p| p.id != id);
        if self.periods.len() != before {
            self.tombstones.push(Tombstone { id: id.to_string(), at: now.unix_ms });
        }
    }

    pub fn find_period(&self, id: &str) -> Option<&Period> {
        self.periods.iter().find(|p| p.id == id)
    }

    /// The day's classes in time order.
    pub fn periods_for_day(&self, day: u8) -> Vec<&Period> {
        let mut v: Vec<&Period> = self.periods.iter().filter(|p| p.day == day).collect();
        v.sort_by_key(|p| parse_minutes(&p.start));
        v
    }

    /// 7 columns if any class falls on a weekend, else 5.
    pub fn visible_days(&self) -> usize {
        if self.periods.iter().any(|p| p.day >= 5) { 7 } else { 5 }
    }

    /// Whole-hour bounds of the classes (09:00–16:00 when there are none), as `gridBounds`.
    pub fn grid_bounds(&self) -> (u32, u32) {
        if self.periods.is_empty() {
            return (9 * 60, 16 * 60);
        }
        let start = self.periods.iter().map(|p| parse_minutes(&p.start)).min().unwrap_or(0);
        let end = self.periods.iter().map(|p| parse_minutes(&p.end)).max().unwrap_or(0);
        let (start, end) = (start / 60 * 60, end.div_ceil(60) * 60);
        (start, if end <= start { start + 60 } else { end })
    }

    /// Would `[start, end)` on `day` overlap another class (ignoring `ignore`)?
    pub fn overlaps(&self, day: u8, start: u32, end: u32, ignore: Option<&str>) -> bool {
        self.periods.iter().any(|p| {
            Some(p.id.as_str()) != ignore
                && p.day == day
                && start < parse_minutes(&p.end)
                && end > parse_minutes(&p.start)
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data serializes")
    }

    pub fn from_json(text: &str) -> Result<Data, String> {
        serde_json::from_str(text).map_err(|e| format!("Couldn't read the data file: {e}"))
    }

    /// Reads a `homeroom-backup` file exported by the web app (version 1).
    pub fn from_backup(text: &str) -> Result<Data, String> {
        #[derive(Deserialize)]
        struct Backup {
            format: String,
            version: u32,
            data: Data,
        }
        let b: Backup = serde_json::from_str(text).map_err(|_| "That file isn't a Homeroom backup".to_string())?;
        if b.format != "homeroom-backup" {
            return Err("That isn't a Homeroom backup".into());
        }
        if b.version != 1 {
            return Err(format!("Unsupported backup version ({})", b.version));
        }
        Ok(b.data)
    }
}

/// A moment, passed in so tests are deterministic. Only used for ids, `createdAt` and tombstones.
#[derive(Clone, Copy, Debug)]
pub struct Stamp {
    pub unix_ms: i64,
    pub seq: u32,
}

impl Stamp {
    pub fn now(seq: u32) -> Stamp {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Stamp { unix_ms: ms, seq }
    }
    fn new_id(self) -> String {
        format!("{:x}-{:x}", self.unix_ms, self.seq)
    }
    fn iso(self) -> String {
        let date = Date::from_unix_secs(self.unix_ms.div_euclid(1000));
        let secs = self.unix_ms.div_euclid(1000).rem_euclid(86_400);
        format!(
            "{date}T{:02}:{:02}:{:02}.{:03}Z",
            secs / 3600,
            secs % 3600 / 60,
            secs % 60,
            self.unix_ms.rem_euclid(1000)
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Open,
    All,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Overdue,
    Today,
    Upcoming,
    Done,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Overdue => "Overdue",
            Section::Today => "Due today",
            Section::Upcoming => "Upcoming",
            Section::Done => "Done",
        }
    }
}

/// The list as the screen shows it: filtered, grouped and sorted like `HomeworkPage`.
/// Empty sections are left out.
pub fn sections<'a>(
    data: &'a Data,
    filter: Filter,
    subject: Option<&str>,
    today: Date,
) -> Vec<(Section, Vec<&'a Homework>)> {
    let items: Vec<&Homework> = data
        .homework
        .iter()
        .filter(|h| subject.is_none_or(|s| h.subject_id == s))
        .filter(|h| match filter {
            Filter::Open => !h.done,
            Filter::Done => h.done,
            Filter::All => true,
        })
        .collect();

    // An unparseable date sorts as overdue-forever rather than crashing the list.
    let due = |h: &Homework| h.due().unwrap_or(Date::from_ymd(1970, 1, 1).unwrap());
    let open = || items.iter().copied().filter(|h| !h.done);
    let mut overdue: Vec<_> = open().filter(|h| due(h) < today).collect();
    overdue.sort_by_key(|h| due(h));
    let due_today: Vec<_> = open().filter(|h| due(h) == today).collect();
    let mut upcoming: Vec<_> = open().filter(|h| due(h) > today).collect();
    upcoming.sort_by_key(|h| due(h));
    let done: Vec<_> = items.iter().copied().filter(|h| h.done).collect();

    let all = match filter {
        Filter::Done => vec![(Section::Done, done)],
        Filter::Open => vec![
            (Section::Overdue, overdue),
            (Section::Today, due_today),
            (Section::Upcoming, upcoming),
        ],
        Filter::All => vec![
            (Section::Overdue, overdue),
            (Section::Today, due_today),
            (Section::Upcoming, upcoming),
            (Section::Done, done),
        ],
    };
    all.into_iter().filter(|(_, v)| !v.is_empty()).collect()
}

/// A few subjects and tasks around `today`, for a first launch.
pub fn sample(today: Date) -> Data {
    let s = |id: &str, name: &str, code: &str, color, teacher: &str| Subject {
        id: id.into(),
        name: name.into(),
        color,
        course_code: code.into(),
        attendance_target: DEFAULT_TARGET,
        teacher: teacher.into(),
    };
    let hw = |id: &str, subj: &str, title: &str, notes: &str, offset: i64, p, done| Homework {
        id: id.into(),
        subject_id: subj.into(),
        title: title.into(),
        notes: notes.into(),
        due_date: today.add_days(offset).to_string(),
        priority: p,
        done,
        created_at: String::new(),
        reminder_days_before: None,
    };
    let pd = |id: &str, subj: &str, day: u8, start: &str, end: &str, room: &str| Period {
        id: id.into(),
        subject_id: subj.into(),
        day,
        start: start.into(),
        end: end.into(),
        room: room.into(),
    };
    let ex = |id: &str, subj: &str, title: &str, notes: &str, offset: i64, score, total| Exam {
        id: id.into(),
        subject_id: subj.into(),
        title: title.into(),
        notes: notes.into(),
        date: today.add_days(offset).to_string(),
        score,
        total,
        created_at: today.to_string(),
        reminder_days_before: None,
    };
    let mut data = Data {
        subjects: vec![
            s("sub-math", "Mathematics", "MATH-115", SubjectColor::Slate, "Ms. Chen"),
            s("sub-eng", "English", "ENG-102", SubjectColor::Clay, "Mr. Hale"),
            s("sub-phy", "Physics", "PHY-201", SubjectColor::Sea, "Dr. Okonkwo"),
            s("sub-his", "History", "HIS-110", SubjectColor::Wine, "Ms. Voss"),
            s("sub-cs", "Computer Science", "CS-230", SubjectColor::Ink, "Mr. Patel"),
            s("sub-chem", "Chemistry", "CHEM-120", SubjectColor::Olive, "Dr. Ruiz"),
            s("sub-pe", "Physical Education", "", SubjectColor::Pine, "Coach Ellis"),
        ],
        periods: vec![
            pd("p1", "sub-math", 0, "09:00", "10:00", "214"),
            pd("p2", "sub-eng", 0, "10:15", "11:15", "108"),
            pd("p3", "sub-phy", 0, "11:30", "12:30", "Lab 2"),
            pd("p4", "sub-his", 0, "13:30", "14:30", "305"),
            pd("p5", "sub-cs", 1, "09:00", "10:00", "Lab 4"),
            pd("p6", "sub-math", 1, "10:15", "11:15", "214"),
            pd("p7", "sub-chem", 1, "11:30", "12:30", "Lab 1"),
            pd("p8", "sub-pe", 1, "13:30", "14:30", "Gym"),
            pd("p9", "sub-eng", 2, "09:00", "10:00", "108"),
            pd("p10", "sub-phy", 2, "10:15", "11:15", "Lab 2"),
            pd("p11", "sub-math", 2, "11:30", "12:30", "214"),
            pd("p12", "sub-cs", 2, "13:30", "14:30", "Lab 4"),
            pd("p13", "sub-his", 3, "09:00", "10:00", "305"),
            pd("p14", "sub-chem", 3, "10:15", "11:15", "Lab 1"),
            pd("p15", "sub-eng", 3, "11:30", "12:30", "108"),
            pd("p16", "sub-phy", 3, "13:30", "14:30", "Lab 2"),
            pd("p17", "sub-math", 4, "09:00", "10:00", "214"),
            pd("p18", "sub-cs", 4, "10:15", "11:15", "Lab 4"),
            pd("p19", "sub-his", 4, "11:30", "12:30", "305"),
        ],
        homework: vec![
            hw("h1", "sub-math", "Chapter 4 exercises", "Odd-numbered problems, show the working.", -2, Priority::High, false),
            hw("h2", "sub-phy", "Lab write-up: pendulum", "Include the error analysis and one graph.", 0, Priority::High, false),
            hw("h3", "sub-eng", "Read acts 1–2 of Hamlet", "", 1, Priority::Medium, false),
            hw("h4", "sub-his", "Essay: causes of the First World War", "1200 words. Cite at least three sources and include a short bibliography; the introduction should state the argument in one sentence and the conclusion must not introduce new evidence.", 4, Priority::Medium, false),
            hw("h5", "sub-cs", "Binary search tree worksheet", "", 9, Priority::Low, false),
            hw("h6", "sub-math", "Practice quiz 3", "", -5, Priority::Low, true),
        ],
        exams: vec![
            ex("ex1", "sub-math", "Differentiation test", "Chapters 4–6, non-calculator section first.", -12, Some(34.0), 40.0),
            ex("ex2", "sub-eng", "Macbeth close reading", "", -6, Some(28.0), 40.0),
            ex("ex3", "sub-phy", "Mechanics midterm", "Formula sheet provided.", 3, None, 60.0),
            ex("ex4", "sub-chem", "Moles & equations quiz", "", 8, None, 25.0),
        ],
        attendance: vec![],
        settings: crate::reminders::Settings::on(),
        tombstones: vec![],
    };
    // Four weeks of marks on the timetable's weekdays, one per subject per day, like the web sample.
    let mut n = 0;
    for i in (1..=28).rev() {
        let day = today.add_days(-i);
        if day.weekday() > 4 {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        for p in data.periods.iter().filter(|p| usize::from(p.day) == day.weekday()) {
            if !seen.insert(p.subject_id.clone()) {
                continue;
            }
            n += 1;
            let status = if n % 17 == 0 {
                AttendanceStatus::Absent
            } else if n % 11 == 0 {
                AttendanceStatus::Late
            } else if n % 23 == 0 {
                AttendanceStatus::Excused
            } else {
                AttendanceStatus::Present
            };
            data.attendance.push(AttendanceRecord {
                id: format!("att-{day}-{}", p.subject_id),
                subject_id: p.subject_id.clone(),
                date: day.to_string(),
                status,
                note: String::new(),
            });
        }
    }
    // Two tasks start with a reminder on, so a first launch has something to show.
    for h in &mut data.homework {
        if matches!(h.id.as_str(), "h2" | "h3") {
            h.reminder_days_before = Some(1);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> Date {
        Date::parse("2026-12-17").unwrap()
    }

    fn draft(title: &str, due: &str) -> Draft {
        Draft {
            subject_id: "sub-math".into(),
            title: title.into(),
            notes: String::new(),
            due_date: Date::parse(due).unwrap(),
            priority: Priority::Medium,
            reminder_days_before: None,
        }
    }

    #[test]
    fn add_update_toggle_delete() {
        let mut d = Data::default();
        let a = d.add(draft("A", "2026-12-20"), Stamp { unix_ms: 1_000, seq: 0 });
        let b = d.add(draft("B", "2026-12-21"), Stamp { unix_ms: 1_000, seq: 1 });
        assert_ne!(a, b, "ids differ even within one millisecond");
        assert_eq!(d.homework[0].title, "B", "newest first, like the store");
        assert_eq!(d.open_count(), 2);

        d.update(&a, draft("A2", "2026-12-25"));
        assert_eq!(d.find(&a).unwrap().title, "A2");
        assert_eq!(d.find(&a).unwrap().due_date, "2026-12-25");

        d.toggle(&a);
        assert!(d.find(&a).unwrap().done);
        assert_eq!(d.open_count(), 1);
        d.toggle(&a);
        assert!(!d.find(&a).unwrap().done);

        d.delete(&a, Stamp { unix_ms: 5_000, seq: 2 });
        assert!(d.find(&a).is_none());
        assert_eq!(d.tombstones, vec![Tombstone { id: a.clone(), at: 5_000 }]);
        d.delete(&a, Stamp { unix_ms: 6_000, seq: 3 });
        assert_eq!(d.tombstones.len(), 1, "deleting a missing id adds no tombstone");
    }

    #[test]
    fn created_at_is_iso() {
        let mut d = Data::default();
        let id = d.add(draft("A", "2026-12-20"), Stamp { unix_ms: 1_797_500_000_123, seq: 0 });
        let c = &d.find(&id).unwrap().created_at;
        assert_eq!(c.len(), 24);
        assert!(c.ends_with('Z') && c.contains('T'), "{c}");
        assert!(c.starts_with("2026-12-17T"), "{c}");
        assert!(c.ends_with(".123Z"), "{c}");
    }

    #[test]
    fn sections_group_and_sort_like_the_web_app() {
        let d = sample(today());
        let all = sections(&d, Filter::All, None, today());
        let names: Vec<_> = all.iter().map(|(s, _)| s.title()).collect();
        assert_eq!(names, ["Overdue", "Due today", "Upcoming", "Done"]);
        let open = sections(&d, Filter::Open, None, today());
        assert_eq!(open.len(), 3);
        assert_eq!(open[2].1.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(), ["h3", "h4", "h5"]);
        let done = sections(&d, Filter::Done, None, today());
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].1[0].id, "h6");
        let math = sections(&d, Filter::All, Some("sub-math"), today());
        assert_eq!(math.iter().map(|(_, v)| v.len()).sum::<usize>(), 2);
        assert!(sections(&Data::default(), Filter::Open, None, today()).is_empty());
    }

    #[test]
    fn reads_a_web_app_backup() {
        let backup = r#"{
          "format": "homeroom-backup", "version": 1, "exportedAt": "2026-12-01T10:00:00.000Z",
          "data": {
            "semesters": [{"id":"sem1","name":"Fall"}],
            "subjects": [{"id":"s1","name":"Maths","courseCode":"M1","color":"pine","teacher":"","semesterId":"sem1","attendanceTarget":75}],
            "periods": [],
            "homework": [
              {"id":"h1","subjectId":"s1","title":"Sheet","notes":"","dueDate":"2026-12-18","priority":"high","done":false,"createdAt":"2026-12-01T09:00:00.000Z","reminderDaysBefore":2},
              {"id":"h2","subjectId":"s1","title":"Old","notes":"x","dueDate":"2026-11-01","priority":"low","done":true,"createdAt":"2026-10-01T09:00:00.000Z","reminderDaysBefore":null}
            ],
            "exams": [], "attendance": [], "settings": {"theme":"dark"},
            "tombstones": [{"id":"gone","at":1700000000000}], "rev": 12
          }
        }"#;
        let d = Data::from_backup(backup).unwrap();
        assert_eq!(d.subjects.len(), 1);
        assert_eq!(d.homework.len(), 2);
        assert_eq!(d.homework[0].reminder_days_before, Some(2));
        assert_eq!(d.homework[0].priority, Priority::High);
        assert_eq!(d.homework[1].reminder_days_before, None);
        assert_eq!(d.tombstones[0].id, "gone");
        // Own file format round-trips.
        assert_eq!(Data::from_json(&d.to_json()).unwrap(), d);
        assert!(Data::from_backup("{}").is_err());
        assert!(Data::from_backup(&backup.replace("homeroom-backup", "nope")).is_err());
        assert!(Data::from_backup(&backup.replace("\"version\": 1", "\"version\": 2")).is_err());
    }

    #[test]
    fn timetable_selectors_match_the_web_app() {
        let d = sample(today());
        assert_eq!(d.visible_days(), 5, "no weekend classes");
        assert_eq!(d.grid_bounds(), (9 * 60, 15 * 60));
        let mon: Vec<_> = d.periods_for_day(0).iter().map(|p| p.id.as_str()).collect();
        assert_eq!(mon, ["p1", "p2", "p3", "p4"]);
        assert_eq!(parse_minutes("09:30"), 570);
        assert_eq!(parse_minutes(""), 0);
        assert_eq!(fmt_minutes(570), "09:30");
        assert_eq!(Data::default().grid_bounds(), (540, 960));
        // 09:00-10:00 and 10:15-11:15 on Monday.
        assert!(d.overlaps(0, 9 * 60 + 30, 10 * 60 + 30, None), "straddles two classes");
        assert!(!d.overlaps(0, 10 * 60, 10 * 60 + 15, None), "the gap between them is free");
        assert!(!d.overlaps(0, 12 * 60 + 30, 13 * 60, None), "touching edges don't overlap");
        assert!(!d.overlaps(0, 9 * 60, 10 * 60, Some("p1")), "ignores itself");
        assert!(!d.overlaps(5, 9 * 60, 10 * 60, None), "other days are separate");
        let mut weekend = d.clone();
        weekend.add_period(
            PeriodDraft { subject_id: "sub-pe".into(), day: 5, start: 600, end: 660, room: String::new() },
            Stamp { unix_ms: 1, seq: 0 },
        );
        assert_eq!(weekend.visible_days(), 7);
    }

    #[test]
    fn period_add_update_delete() {
        let mut d = Data::default();
        let draft = |start, end| PeriodDraft { subject_id: "s".into(), day: 2, start, end, room: "R1".into() };
        let id = d.add_period(draft(540, 600), Stamp { unix_ms: 7, seq: 0 });
        assert_eq!((d.periods[0].start.as_str(), d.periods[0].end.as_str()), ("09:00", "10:00"));
        d.update_period(&id, draft(570, 630));
        assert_eq!(d.find_period(&id).unwrap().start, "09:30");
        d.delete_period(&id, Stamp { unix_ms: 9, seq: 1 });
        assert!(d.periods.is_empty());
        assert_eq!(d.tombstones[0].at, 9);
    }
}
