//! Data model and homework logic: pure Rust, no UI. Mirrors `src/lib/types.ts`, the homework part
//! of `src/lib/store.ts` and `groupHomework` in `src/lib/selectors.ts`.
//!
//! The JSON shape is the web app's (camelCase), so a `homeroom-backup` file's `data` object
//! deserializes straight into [`Data`]. Fields this prototype doesn't model (periods, exams,
//! attendance, settings, semesters) are ignored on read, so **saving back into a real backup would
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
    pub homework: Vec<Homework>,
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
    let s = |id: &str, name: &str, color| Subject { id: id.into(), name: name.into(), color };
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
    Data {
        subjects: vec![
            s("sub-math", "Mathematics", SubjectColor::Slate),
            s("sub-eng", "English", SubjectColor::Clay),
            s("sub-phy", "Physics", SubjectColor::Sea),
            s("sub-his", "History", SubjectColor::Wine),
            s("sub-cs", "Computer Science", SubjectColor::Ink),
        ],
        homework: vec![
            hw("h1", "sub-math", "Chapter 4 exercises", "Odd-numbered problems, show the working.", -2, Priority::High, false),
            hw("h2", "sub-phy", "Lab write-up: pendulum", "Include the error analysis and one graph.", 0, Priority::High, false),
            hw("h3", "sub-eng", "Read acts 1–2 of Hamlet", "", 1, Priority::Medium, false),
            hw("h4", "sub-his", "Essay: causes of the First World War", "1200 words. Cite at least three sources and include a short bibliography; the introduction should state the argument in one sentence and the conclusion must not introduce new evidence.", 4, Priority::Medium, false),
            hw("h5", "sub-cs", "Binary search tree worksheet", "", 9, Priority::Low, false),
            hw("h6", "sub-math", "Practice quiz 3", "", -5, Priority::Low, true),
        ],
        tombstones: vec![],
    }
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
}
