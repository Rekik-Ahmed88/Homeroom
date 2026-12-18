//! Subject and semester management: ports of `addSubject`, `updateSubject`, `deleteSubject`,
//! `addSemester`, `renameSemester`, `removeSemester`, `loadSample` and `startFresh` in
//! `src/lib/store.ts`. Pure: no UI, no files.
//!
//! Like the web store, every removal leaves tombstones for the removed ids (the subject *and* everything
//! that followed it), so a later sync can't bring them back.

use std::collections::HashSet;

use crate::date::Date;
use crate::model::{Data, Extra, Semester, Stamp, Subject, SubjectColor, Tombstone, sample};

pub const MIN_TARGET: u32 = 50;
pub const MAX_TARGET: u32 = 100;
pub const CODE_MAX: usize = 20;

/// What the subject form edits.
#[derive(Clone, PartialEq, Debug)]
pub struct SubjectDraft {
    pub name: String,
    pub course_code: String,
    pub teacher: String,
    pub color: SubjectColor,
    pub attendance_target: u32,
}

/// `clampTarget`: blank or unreadable keeps `fallback`; otherwise rounded into 50–100.
pub fn clamp_target(raw: &str, fallback: u32) -> u32 {
    match raw.trim().replace(',', ".").parse::<f64>() {
        Ok(n) if n.is_finite() => n.round().clamp(f64::from(MIN_TARGET), f64::from(MAX_TARGET)) as u32,
        _ => fallback,
    }
}

impl Stamp {
    /// The `i`th distinct id from one moment (for operations that create many records).
    fn nth_id(self, i: u32) -> String {
        Stamp { seq: self.seq.wrapping_add(i), ..self }.new_id()
    }
}

impl Data {
    fn tombs(&mut self, ids: impl IntoIterator<Item = String>, now: Stamp) {
        self.tombstones.extend(ids.into_iter().map(|id| Tombstone { id, at: now.unix_ms }));
    }

    /// Ids of a set of subjects' periods, homework, exams and attendance (not the subjects).
    fn follower_ids(&self, subjects: &HashSet<&str>) -> Vec<String> {
        let mut ids = Vec::new();
        ids.extend(self.periods.iter().filter(|x| subjects.contains(x.subject_id.as_str())).map(|x| x.id.clone()));
        ids.extend(self.homework.iter().filter(|x| subjects.contains(x.subject_id.as_str())).map(|x| x.id.clone()));
        ids.extend(self.exams.iter().filter(|x| subjects.contains(x.subject_id.as_str())).map(|x| x.id.clone()));
        ids.extend(self.attendance.iter().filter(|x| subjects.contains(x.subject_id.as_str())).map(|x| x.id.clone()));
        ids
    }

    /// Removes everything that belongs to `subjects` (not the subjects themselves).
    fn drop_followers(&mut self, subjects: &HashSet<String>) {
        self.periods.retain(|x| !subjects.contains(&x.subject_id));
        self.homework.retain(|x| !subjects.contains(&x.subject_id));
        self.exams.retain(|x| !subjects.contains(&x.subject_id));
        self.attendance.retain(|x| !subjects.contains(&x.subject_id));
    }

    /// `addSubject`: the new subject joins the semester on show.
    pub fn add_subject(&mut self, d: SubjectDraft, now: Stamp) -> String {
        let id = now.new_id();
        self.subjects.push(Subject {
            id: id.clone(),
            name: d.name,
            color: d.color,
            course_code: d.course_code,
            teacher: d.teacher,
            attendance_target: d.attendance_target,
            semester_id: self.active_semester_id.clone(),
            extra: Extra::new(),
        });
        id
    }

    pub fn update_subject(&mut self, id: &str, d: SubjectDraft) {
        if let Some(s) = self.subjects.iter_mut().find(|s| s.id == id) {
            s.name = d.name;
            s.color = d.color;
            s.course_code = d.course_code;
            s.teacher = d.teacher;
            s.attendance_target = d.attendance_target;
        }
    }

    /// `deleteSubject`: the subject and its classes, homework, exams and attendance go, each
    /// tombstoned.
    pub fn delete_subject(&mut self, id: &str, now: Stamp) {
        if self.subject(id).is_none() {
            return;
        }
        let mut gone = vec![id.to_string()];
        gone.extend(self.follower_ids(&HashSet::from([id])));
        self.subjects.retain(|s| s.id != id);
        self.drop_followers(&HashSet::from([id.to_string()]));
        self.tombs(gone, now);
    }

    /// `addSemester`: "Semester N" for the smallest free N, made active.
    pub fn add_semester(&mut self, now: Stamp) -> String {
        let mut n = 1;
        while self.semesters.iter().any(|s| s.name == format!("Semester {n}")) {
            n += 1;
        }
        let id = now.new_id();
        self.semesters.push(Semester { id: id.clone(), name: format!("Semester {n}"), extra: Extra::new() });
        self.active_semester_id = id.clone();
        id
    }

    pub fn rename_semester(&mut self, id: &str, name: &str) {
        if let Some(s) = self.semesters.iter_mut().find(|s| s.id == id) {
            s.name = name.to_string();
        }
    }

    /// `removeSemester`: the semester with every subject in it and everything that follows; never
    /// the last semester. Returns whether anything was removed.
    pub fn remove_semester(&mut self, id: &str, now: Stamp) -> bool {
        if self.semesters.len() <= 1 || self.semester(id).is_none() {
            return false;
        }
        let gone: HashSet<String> =
            self.subjects.iter().filter(|s| s.semester_id == id).map(|s| s.id.clone()).collect();
        let mut ids = vec![id.to_string()];
        ids.extend(gone.iter().cloned());
        ids.extend(self.follower_ids(&gone.iter().map(String::as_str).collect()));
        self.subjects.retain(|s| s.semester_id != id);
        self.drop_followers(&gone);
        self.semesters.retain(|s| s.id != id);
        if self.active_semester_id == id {
            self.active_semester_id = self.semesters[0].id.clone();
        }
        self.tombs(ids, now);
        true
    }

    /// `startFresh`: one empty "Semester 1", default reminder settings, everything else tombstoned.
    /// The profile name and theme are reset like the web app does; fields this build doesn't know
    /// stay.
    pub fn start_fresh(&mut self, now: Stamp) {
        let mut ids: Vec<String> = self.semesters.iter().map(|x| x.id.clone()).collect();
        ids.extend(self.subjects.iter().map(|x| x.id.clone()));
        ids.extend(self.periods.iter().map(|x| x.id.clone()));
        ids.extend(self.homework.iter().map(|x| x.id.clone()));
        ids.extend(self.exams.iter().map(|x| x.id.clone()));
        ids.extend(self.attendance.iter().map(|x| x.id.clone()));
        let id = now.new_id();
        self.semesters = vec![Semester { id: id.clone(), name: "Semester 1".into(), extra: Extra::new() }];
        self.active_semester_id = id;
        self.subjects.clear();
        self.periods.clear();
        self.homework.clear();
        self.exams.clear();
        self.attendance.clear();
        let extra = std::mem::take(&mut self.settings.extra);
        self.settings = crate::reminders::Settings { sample_banner_dismissed: true, extra, ..crate::reminders::Settings::on() };
        self.tombs(ids, now);
    }

    /// `loadSample`: replaces the semester on show with a sample week (every other semester is left
    /// alone). Sample ids are remapped, so two semesters can both hold a sample week; what the
    /// semester held is tombstoned. Settings become the sample's, as in the web app.
    pub fn load_sample(&mut self, today: Date, now: Stamp) {
        let next = sample(today);
        let active = self.active_semester_id.clone();
        let removed: HashSet<String> =
            self.subjects.iter().filter(|s| s.semester_id == active).map(|s| s.id.clone()).collect();
        let mut ids: Vec<String> = removed.iter().cloned().collect();
        ids.extend(self.follower_ids(&removed.iter().map(String::as_str).collect()));
        self.subjects.retain(|s| s.semester_id != active);
        self.drop_followers(&removed);
        self.tombs(ids, now);

        let mut n = 0u32;
        let mut fresh = || {
            n += 1;
            now.nth_id(n)
        };
        let subject_map: std::collections::HashMap<String, String> =
            next.subjects.iter().map(|s| (s.id.clone(), fresh())).collect();
        for mut s in next.subjects {
            s.id = subject_map[&s.id].clone();
            s.semester_id = active.clone();
            self.subjects.push(s);
        }
        for mut p in next.periods {
            p.id = fresh();
            p.subject_id = subject_map[&p.subject_id].clone();
            self.periods.push(p);
        }
        for mut h in next.homework {
            h.id = fresh();
            h.subject_id = subject_map[&h.subject_id].clone();
            self.homework.push(h);
        }
        for mut e in next.exams {
            e.id = fresh();
            e.subject_id = subject_map[&e.subject_id].clone();
            self.exams.push(e);
        }
        for mut a in next.attendance {
            a.subject_id = subject_map[&a.subject_id].clone();
            a.id = format!("att-{}-{}", a.date, a.subject_id);
            self.attendance.push(a);
        }
        let extra = std::mem::take(&mut self.settings.extra);
        self.settings = crate::reminders::Settings { extra, ..next.settings };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Data, sample};

    fn today() -> Date {
        Date::parse("2026-12-17").unwrap()
    }
    fn at(ms: i64, seq: u32) -> Stamp {
        Stamp { unix_ms: ms, seq }
    }
    fn draft(name: &str) -> SubjectDraft {
        SubjectDraft { name: name.into(), course_code: "X1".into(), teacher: "T".into(), color: SubjectColor::Sea, attendance_target: 80 }
    }
    fn all_ids(d: &Data) -> Vec<String> {
        let mut v: Vec<String> = d.semesters.iter().map(|x| x.id.clone()).collect();
        v.extend(d.subjects.iter().map(|x| x.id.clone()));
        v.extend(d.periods.iter().map(|x| x.id.clone()));
        v.extend(d.homework.iter().map(|x| x.id.clone()));
        v.extend(d.exams.iter().map(|x| x.id.clone()));
        v.extend(d.attendance.iter().map(|x| x.id.clone()));
        v
    }

    #[test]
    fn target_is_clamped_like_the_web_form() {
        assert_eq!(clamp_target("80", 75), 80);
        assert_eq!(clamp_target(" 20 ", 75), 50);
        assert_eq!(clamp_target("150", 75), 100);
        assert_eq!(clamp_target("79.6", 75), 80);
        assert_eq!(clamp_target("", 66), 66);
        assert_eq!(clamp_target("abc", 66), 66);
    }

    #[test]
    fn a_new_subject_joins_the_semester_on_show_and_can_be_edited() {
        let mut d = sample(today());
        let id = d.add_subject(draft("Art"), at(1000, 1));
        assert_eq!(d.subject(&id).unwrap().semester_id, d.active_semester_id);
        assert!(d.subjects_in_scope().iter().any(|s| s.id == id));
        let mut e = draft("Fine Art");
        e.attendance_target = 90;
        e.color = SubjectColor::Wine;
        d.update_subject(&id, e);
        let s = d.subject(&id).unwrap();
        assert_eq!((s.name.as_str(), s.attendance_target, s.color), ("Fine Art", 90, SubjectColor::Wine));
        assert_eq!(s.semester_id, d.active_semester_id, "editing never moves a subject");
    }

    #[test]
    fn deleting_a_subject_takes_its_records_and_tombstones_all_of_them() {
        let mut d = sample(today());
        let before = all_ids(&d);
        let of_math: Vec<String> = d
            .periods.iter().filter(|p| p.subject_id == "sub-math").map(|p| p.id.clone())
            .chain(d.homework.iter().filter(|h| h.subject_id == "sub-math").map(|h| h.id.clone()))
            .chain(d.exams.iter().filter(|e| e.subject_id == "sub-math").map(|e| e.id.clone()))
            .chain(d.attendance.iter().filter(|a| a.subject_id == "sub-math").map(|a| a.id.clone()))
            .collect();
        assert!(of_math.len() > 5);
        d.delete_subject("sub-math", at(5000, 1));
        assert!(d.subject("sub-math").is_none());
        assert!(![&d.periods.iter().map(|x| &x.subject_id).collect::<Vec<_>>(), &d.homework.iter().map(|x| &x.subject_id).collect::<Vec<_>>()]
            .iter().any(|v| v.iter().any(|s| *s == "sub-math")));
        assert!(d.exams.iter().chain([].iter()).all(|e| e.subject_id != "sub-math"));
        assert!(d.attendance.iter().all(|a| a.subject_id != "sub-math"));
        let tombs: HashSet<&str> = d.tombstones.iter().map(|t| t.id.as_str()).collect();
        assert!(tombs.contains("sub-math") && of_math.iter().all(|id| tombs.contains(id.as_str())));
        assert_eq!(tombs.len(), of_math.len() + 1);
        assert!(d.tombstones.iter().all(|t| t.at == 5000));
        assert_eq!(all_ids(&d).len(), before.len() - of_math.len() - 1);
        // Deleting what isn't there does nothing.
        let n = d.tombstones.len();
        d.delete_subject("sub-math", at(6000, 1));
        assert_eq!(d.tombstones.len(), n);
    }

    #[test]
    fn semesters_are_numbered_renamed_and_removed_with_their_contents() {
        let mut d = sample(today());
        let two = d.add_semester(at(1000, 1));
        assert_eq!(d.semester(&two).unwrap().name, "Semester 2");
        assert_eq!(d.active_semester_id, two, "a new semester becomes active");
        assert!(d.subjects_in_scope().is_empty());
        let art = d.add_subject(draft("Art"), at(1000, 2));
        d.rename_semester(&two, "Spring");
        assert_eq!(d.semester(&two).unwrap().name, "Spring");
        // The smallest free number is reused.
        let three = d.add_semester(at(1000, 3));
        assert_eq!(d.semester(&three).unwrap().name, "Semester 2");
        d.active_semester_id = two.clone();
        assert!(d.remove_semester(&two, at(9000, 1)));
        assert!(d.semester(&two).is_none() && d.subject(&art).is_none());
        assert_eq!(d.active_semester_id, d.semesters[0].id, "falls back to the first semester");
        assert!(d.tombstones.iter().any(|t| t.id == two) && d.tombstones.iter().any(|t| t.id == art));
        assert_eq!(d.subjects.len(), 7, "the other semester is untouched");
        // Never the last one.
        d.remove_semester(&three, at(9000, 2));
        assert!(!d.remove_semester(&d.semesters[0].id.clone(), at(9000, 3)));
        assert_eq!(d.semesters.len(), 1);
    }

    #[test]
    fn start_fresh_empties_everything_and_tombstones_it() {
        let mut d = sample(today());
        d.settings.student_name = "Sam".into();
        d.settings.extra.insert("futureSetting".into(), 1.into());
        let before = all_ids(&d);
        d.start_fresh(at(7000, 1));
        assert_eq!((d.semesters.len(), d.subjects.len(), d.homework.len(), d.attendance.len()), (1, 0, 0, 0));
        assert_eq!(d.semesters[0].name, "Semester 1");
        assert_eq!(d.active_semester_id, d.semesters[0].id);
        assert!(d.settings.reminders_enabled && d.settings.sample_banner_dismissed);
        assert_eq!(d.settings.student_name, "");
        assert!(d.settings.extra.contains_key("futureSetting"));
        let tombs: HashSet<&str> = d.tombstones.iter().map(|t| t.id.as_str()).collect();
        assert!(before.iter().all(|id| tombs.contains(id.as_str())));
    }

    #[test]
    fn loading_the_sample_replaces_only_the_semester_on_show() {
        let mut d = Data::default();
        d.normalize();
        d.add_subject(draft("Mine"), at(1, 1));
        let other = d.add_semester(at(2, 1));
        let keep = d.add_subject(draft("Elsewhere"), at(2, 2));
        d.active_semester_id = d.semesters[0].id.clone();
        d.load_sample(today(), at(3000, 10));
        assert!(d.subjects.iter().all(|s| s.name != "Mine"), "what the semester held is replaced");
        assert!(d.subject(&keep).is_some_and(|s| s.semester_id == other));
        assert_eq!(d.subjects_in_scope().len(), 7);
        assert_eq!(d.tombstones.len(), 1, "the replaced subject");
        // A second sample week in another semester doesn't collide with the first.
        d.active_semester_id = other;
        d.load_sample(today(), at(4000, 10));
        let ids = all_ids(&d);
        let unique: HashSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "every id is unique");
        assert_eq!(d.subjects.len(), 14);
        // Records still point at subjects of their own semester.
        for p in &d.periods {
            assert!(d.subject(&p.subject_id).is_some());
        }
        for a in &d.attendance {
            assert!(d.subject(&a.subject_id).is_some());
        }
    }
}
