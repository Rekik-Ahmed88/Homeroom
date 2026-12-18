//! Merging two copies of the database (LAN sync). Pure: data in, data out.
//!
//! A port of the web app's `src/lib/merge.ts`: an additive union of every collection, deletions
//! carried by the union of tombstones, and scalar conflicts (settings, the active semester, a
//! record edited on both sides) resolved towards whichever copy changed last (`rev`). The result
//! does not depend on which side is "local", so both devices end up with the same content and
//! the exchange stops (see [`fingerprint`]).

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;

use crate::model::{Data, Tombstone};

/// Tombstones older than this are forgotten. Ids are never reused, so a resurrection only happens
/// for a record untouched on one device for half a year (the trade-off against unbounded growth).
pub const TOMBSTONE_TTL_MS: i64 = 180 * 24 * 60 * 60 * 1000;

/// Canonical JSON of a value: object keys sorted (serde_json's map is a `BTreeMap` here, which
/// the `canon_sorts_keys` test pins), so equal content is the same string on every device.
fn canon<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v).expect("plain data serializes").to_string()
}

trait Item: Serialize + Clone {
    fn id(&self) -> &str;
}

macro_rules! item {
    ($($t:ty),*) => {$(impl Item for $t { fn id(&self) -> &str { &self.id } })*};
}
item!(
    crate::model::Semester,
    crate::model::Subject,
    crate::model::Period,
    crate::model::Homework,
    crate::model::Exam,
    crate::model::AttendanceRecord
);

fn by_id<T: Item>(list: &[T]) -> Vec<String> {
    let mut v: Vec<(&str, String)> = list.iter().map(|x| (x.id(), canon(x))).collect();
    v.sort();
    v.into_iter().map(|(_, c)| c).collect()
}

/// An order-independent hash input for everything except `rev`: two databases with the same
/// fingerprint hold the same data. It is how "nothing new" is detected, so that applying a peer's
/// data or answering it doesn't go on forever.
pub fn fingerprint(d: &Data) -> String {
    let mut tombs: Vec<(&str, i64)> = d.tombstones.iter().map(|t| (t.id.as_str(), t.at)).collect();
    tombs.sort();
    serde_json::json!([
        by_id(&d.semesters),
        d.active_semester_id,
        by_id(&d.subjects),
        by_id(&d.periods),
        by_id(&d.homework),
        by_id(&d.exams),
        by_id(&d.attendance),
        canon(&d.settings),
        canon(&d.extra),
        tombs,
    ])
    .to_string()
}

/// How a record present on both sides is settled.
#[derive(Clone, Copy)]
struct Prefer {
    remote: bool,
    /// Same `rev` on both sides: the smaller canonical string wins, on both devices alike, which
    /// keeps the merge commutative.
    tie: bool,
}

impl Prefer {
    fn pick<T: Clone>(self, local: &T, remote: &T, canon_of: impl Fn(&T) -> String) -> T {
        if self.remote || (self.tie && canon_of(remote) < canon_of(local)) { remote.clone() } else { local.clone() }
    }
}

/// Union by id: tombstoned records are dropped; a record on both sides keeps the preferred copy.
fn union<T: Item>(local: &[T], remote: &[T], prefer: Prefer, dead: &HashSet<&str>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for x in local.iter().filter(|x| !dead.contains(x.id())) {
        at.insert(x.id().to_string(), out.len());
        out.push(x.clone());
    }
    for x in remote.iter().filter(|x| !dead.contains(x.id())) {
        match at.get(x.id()) {
            None => {
                at.insert(x.id().to_string(), out.len());
                out.push(x.clone());
            }
            Some(&i) => out[i] = prefer.pick(&out[i], x, |v| canon(v)),
        }
    }
    out
}

/// Merges two copies. `now_ms` only decides which tombstones are too old to keep.
pub fn merge(local: &Data, remote: &Data, now_ms: i64) -> Data {
    let mut tomb_at: HashMap<&str, i64> = HashMap::new();
    let mut order: Vec<&str> = Vec::new();
    for t in local.tombstones.iter().chain(&remote.tombstones) {
        if now_ms - t.at > TOMBSTONE_TTL_MS {
            continue;
        }
        let e = tomb_at.entry(t.id.as_str()).or_insert_with(|| {
            order.push(t.id.as_str());
            0
        });
        *e = (*e).max(t.at);
    }
    let dead: HashSet<&str> = tomb_at.keys().copied().collect();

    let prefer = Prefer { remote: remote.rev > local.rev, tie: remote.rev == local.rev };

    let semesters = union(&local.semesters, &remote.semesters, prefer, &dead);
    let sem_ids: HashSet<&str> = semesters.iter().map(|s| s.id.as_str()).collect();

    // Referential integrity: nothing survives whose owner didn't.
    let mut subjects = union(&local.subjects, &remote.subjects, prefer, &dead);
    subjects.retain(|s| sem_ids.contains(s.semester_id.as_str()));
    let subj_ids: HashSet<&str> = subjects.iter().map(|s| s.id.as_str()).collect();
    let mut periods = union(&local.periods, &remote.periods, prefer, &dead);
    periods.retain(|p| subj_ids.contains(p.subject_id.as_str()));
    let mut homework = union(&local.homework, &remote.homework, prefer, &dead);
    homework.retain(|h| subj_ids.contains(h.subject_id.as_str()));
    let mut exams = union(&local.exams, &remote.exams, prefer, &dead);
    exams.retain(|e| subj_ids.contains(e.subject_id.as_str()));
    let mut attendance = union(&local.attendance, &remote.attendance, prefer, &dead);
    attendance.retain(|a| subj_ids.contains(a.subject_id.as_str()));

    let settings = prefer.pick(&local.settings, &remote.settings, canon);
    let extra = prefer.pick(&local.extra, &remote.extra, canon);
    let mut active = prefer.pick(&local.active_semester_id, &remote.active_semester_id, |v| v.clone());
    if !sem_ids.contains(active.as_str()) {
        // The chosen semester didn't survive: take whichever side's choice did, the same way on
        // both devices (the smaller id), else the first semester.
        let mut survivors: Vec<&String> = [&local.active_semester_id, &remote.active_semester_id]
            .into_iter()
            .filter(|id| sem_ids.contains(id.as_str()))
            .collect();
        survivors.sort();
        active = survivors
            .first()
            .map(|s| (*s).clone())
            .or_else(|| semesters.first().map(|s| s.id.clone()))
            .unwrap_or_else(|| local.active_semester_id.clone());
    }

    let mut tombstones: Vec<Tombstone> =
        order.iter().map(|id| Tombstone { id: (*id).to_string(), at: tomb_at[id] }).collect();
    tombstones.sort_by(|a, b| a.id.cmp(&b.id));

    let mut merged = Data {
        semesters,
        active_semester_id: active,
        subjects,
        periods,
        settings,
        homework,
        exams,
        attendance,
        tombstones,
        rev: local.rev.max(remote.rev),
        extra,
    };
    merged.normalize();
    merged
}

/// Whether the database holds anything the user made (decides whether the first sync must ask
/// what to keep).
pub fn has_content(d: &Data) -> bool {
    !(d.subjects.is_empty()
        && d.homework.is_empty()
        && d.exams.is_empty()
        && d.attendance.is_empty()
        && d.tombstones.is_empty())
}

/// For a payload that isn't a database (also a guard against a peer sending nonsense):
/// the value must be an object with the collections, else it is refused.
pub fn parse_data(v: Value) -> Option<Data> {
    let obj = v.as_object()?;
    for key in ["semesters", "subjects", "periods", "homework", "exams", "attendance"] {
        if !obj.get(key)?.is_array() {
            return None;
        }
    }
    let mut d: Data = serde_json::from_value(v).ok()?;
    d.normalize();
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::model::{Draft, Priority, Stamp, sample};

    const DAY: i64 = 24 * 60 * 60 * 1000;

    fn base() -> Data {
        sample(Date::parse("2026-12-17").unwrap())
    }

    fn draft(subject: &str, title: &str) -> Draft {
        Draft {
            subject_id: subject.into(),
            title: title.into(),
            notes: String::new(),
            due_date: Date::parse("2026-12-20").unwrap(),
            priority: Priority::Medium,
            reminder_days_before: None,
        }
    }

    fn at(ms: i64, seq: u32) -> Stamp {
        Stamp { unix_ms: ms, seq }
    }

    /// Two devices that started from the same data and then each changed something.
    fn forked() -> (Data, Data) {
        let mut a = base();
        let mut b = base();
        a.rev = 1_000;
        b.rev = 1_000;
        let subject = a.subjects[0].id.clone();
        a.add(draft(&subject, "only on A"), at(2_000, 1));
        a.rev = 2_000;
        b.add(draft(&subject, "only on B"), at(3_000, 1));
        b.rev = 3_000;
        (a, b)
    }

    #[test]
    fn canon_sorts_keys() {
        // If a dependency ever turned on serde_json's `preserve_order`, this would fail and the
        // fingerprints would depend on field order.
        let v = serde_json::json!({ "b": 1, "a": { "d": 1, "c": 2 } });
        assert_eq!(canon(&v), r#"{"a":{"c":2,"d":1},"b":1}"#);
    }

    #[test]
    fn merging_is_commutative_and_idempotent() {
        let (a, b) = forked();
        let ab = merge(&a, &b, 5_000);
        let ba = merge(&b, &a, 5_000);
        assert_eq!(fingerprint(&ab), fingerprint(&ba));
        assert_eq!(ab.homework.len(), a.homework.len() + 1);
        assert_eq!(fingerprint(&merge(&ab, &ab, 5_000)), fingerprint(&ab));
        assert_eq!(fingerprint(&merge(&ab, &b, 5_000)), fingerprint(&ab));
        assert_eq!(fingerprint(&merge(&a, &ab, 5_000)), fingerprint(&ab));
        assert_eq!(ab.rev, 3_000);
    }

    #[test]
    fn a_tombstone_beats_an_edit_and_travels() {
        let (mut a, mut b) = forked();
        let gone = a.homework.last().unwrap().id.clone();
        a.delete(&gone, at(4_000, 2));
        a.rev = 4_000;
        // B edited the same record meanwhile.
        b.homework.iter_mut().find(|h| h.id == gone).unwrap().title = "edited".into();
        let ab = merge(&a, &b, 5_000);
        assert!(ab.homework.iter().all(|h| h.id != gone));
        assert!(ab.tombstones.iter().any(|t| t.id == gone));
        assert_eq!(fingerprint(&ab), fingerprint(&merge(&b, &a, 5_000)));
    }

    #[test]
    fn old_tombstones_are_forgotten() {
        let mut a = base();
        a.tombstones.push(Tombstone { id: "old".into(), at: 1_000 });
        a.tombstones.push(Tombstone { id: "new".into(), at: 1_000 + 179 * DAY });
        let m = merge(&a, &base(), 1_000 + 181 * DAY);
        let ids: Vec<&str> = m.tombstones.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["new"]);
    }

    #[test]
    fn a_record_edited_on_both_sides_takes_the_newer_copy() {
        let (mut a, mut b) = forked();
        let id = a.homework.last().unwrap().id.clone();
        a.homework.iter_mut().find(|h| h.id == id).unwrap().title = "from A".into();
        b.homework.iter_mut().find(|h| h.id == id).unwrap().title = "from B".into();
        // B's `rev` is higher, so B wins on both devices.
        let m = merge(&a, &b, 5_000);
        assert_eq!(m.homework.iter().find(|h| h.id == id).unwrap().title, "from B");
        assert_eq!(fingerprint(&m), fingerprint(&merge(&b, &a, 5_000)));
    }

    #[test]
    fn a_rev_tie_resolves_the_same_way_on_both_sides() {
        let (mut a, mut b) = forked();
        a.rev = 7_000;
        b.rev = 7_000;
        let id = a.homework.last().unwrap().id.clone();
        a.homework.iter_mut().find(|h| h.id == id).unwrap().title = "from A".into();
        b.homework.iter_mut().find(|h| h.id == id).unwrap().title = "from B".into();
        a.settings.reminders_enabled = true;
        b.settings.reminders_enabled = false;
        let (ab, ba) = (merge(&a, &b, 8_000), merge(&b, &a, 8_000));
        assert_eq!(fingerprint(&ab), fingerprint(&ba));
        assert_eq!(ab.settings, ba.settings);
    }

    #[test]
    fn children_of_a_deleted_subject_go_with_it() {
        let (mut a, b) = forked();
        let subject = a.subjects[0].id.clone();
        a.subjects.retain(|s| s.id != subject);
        a.tombstones.push(Tombstone { id: subject.clone(), at: 4_000 });
        a.rev = 4_000;
        let m = merge(&a, &b, 5_000);
        assert!(m.subjects.iter().all(|s| s.id != subject));
        assert!(m.homework.iter().all(|h| h.subject_id != subject));
        assert!(m.exams.iter().all(|e| e.subject_id != subject));
        assert!(m.periods.iter().all(|p| p.subject_id != subject));
        assert!(m.attendance.iter().all(|r| r.subject_id != subject));
    }

    #[test]
    fn a_deleted_semester_falls_back_to_a_surviving_one() {
        let (mut a, mut b) = forked();
        let active = a.active_semester_id.clone();
        b.semesters.push(crate::model::Semester {
            id: "sem-extra".into(),
            name: "Extra".into(),
            extra: Default::default(),
        });
        a.semesters.retain(|s| s.id != active);
        a.tombstones.push(Tombstone { id: active.clone(), at: 4_000 });
        a.rev = 4_000;
        let m = merge(&a, &b, 5_000);
        assert!(m.semester(&m.active_semester_id).is_some());
        assert_ne!(m.active_semester_id, active);
        assert_eq!(fingerprint(&m), fingerprint(&merge(&b, &a, 5_000)));
    }

    #[test]
    fn the_result_is_already_normal_and_unknown_fields_count() {
        let (a, mut b) = forked();
        let m = merge(&a, &b, 5_000);
        let mut n = m.clone();
        n.normalize();
        assert_eq!(n, m);
        // A field this build doesn't know is part of what's compared, and travels.
        b.homework[0].extra.insert("flag".into(), Value::Bool(true));
        assert_ne!(fingerprint(&b), fingerprint(&base_with_forked_homework(&b)));
        let again = merge(&a, &b, 5_000);
        assert!(again.homework.iter().any(|h| h.extra.contains_key("flag")));
    }

    fn base_with_forked_homework(b: &Data) -> Data {
        let mut c = b.clone();
        c.homework[0].extra.clear();
        c
    }

    #[test]
    fn fingerprint_ignores_order_and_rev() {
        let (a, _) = forked();
        let mut shuffled = a.clone();
        shuffled.homework.reverse();
        shuffled.rev += 99;
        assert_eq!(fingerprint(&a), fingerprint(&shuffled));
    }

    #[test]
    fn parse_data_refuses_what_is_not_a_database() {
        assert!(parse_data(serde_json::json!({ "homework": [] })).is_none());
        assert!(parse_data(serde_json::json!("hello")).is_none());
        let ok = serde_json::to_value(base()).unwrap();
        assert_eq!(parse_data(ok).map(|d| fingerprint(&d)), Some(fingerprint(&base())));
    }

    #[test]
    fn has_content_sees_user_data() {
        assert!(has_content(&base()));
        assert!(!has_content(&Data::default()));
    }
}
