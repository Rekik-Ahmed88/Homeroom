//! Backup files: a port of `src/lib/backup.ts` (`parseBackup`, `serializeBackup`, `applyBackup`).
//! Pure: text in, data out, no UI and no files.
//!
//! The file is the web app's `homeroom-backup` v1: `{ format, version, exportedAt, data }`, where
//! `data` is the whole database. Reading validates the same things in the same order with the same
//! messages as the web app, **before** anything is deserialized, so a truncated file (a missing
//! `homework` array, say) is refused instead of silently importing as "no homework" and wiping
//! the real data when the user confirms the replace.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::date::Date;
use crate::model::{Data, Stamp, Tombstone};

pub const FORMAT: &str = "homeroom-backup";
pub const VERSION: u64 = 1;

/// A backup that passed validation.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub data: Data,
    /// The `exportedAt` stamp, when the file carries one (cosmetic).
    pub exported_at: Option<String>,
}

/// How JS's `String(x)` would print the JSON value (for "Unsupported backup version (…)").
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) => "null".into(),
        Some(other) => other.to_string(),
    }
}

/// `parseBackup`: validates, then reads. Errors are the web app's wording.
pub fn parse(text: &str) -> Result<Parsed, String> {
    let root: Value = serde_json::from_str(text).map_err(|_| "That file isn't valid JSON".to_string())?;
    let obj = root.as_object();
    if obj.and_then(|o| o.get("format")).and_then(Value::as_str) != Some(FORMAT) {
        return Err("That isn't a Homeroom backup".into());
    }
    let obj = obj.expect("format check passed");
    if obj.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return Err(format!("Unsupported backup version ({})", js_string(obj.get("version"))));
    }
    let Some(data) = obj.get("data").and_then(Value::as_object) else {
        return Err("Backup is missing its data".into());
    };
    for key in ["semesters", "subjects", "periods", "homework", "exams", "attendance"] {
        if !data.get(key).is_some_and(Value::is_array) {
            return Err(format!("Backup is missing \"{key}\""));
        }
    }
    if !data.get("activeSemesterId").is_some_and(Value::is_string) {
        return Err("Backup is missing its active semester".into());
    }
    if !data.get("settings").is_some_and(Value::is_object) {
        return Err("Backup is missing its settings".into());
    }
    // The web app tolerates a bad `tombstones` / `rev` by defaulting them; so do we.
    let mut data = data.clone();
    if !data.get("tombstones").is_some_and(Value::is_array) {
        data.insert("tombstones".into(), json!([]));
    }
    if !data.get("rev").is_some_and(Value::is_number) {
        data.insert("rev".into(), json!(0));
    } else if let Some(f) = data.get("rev").and_then(Value::as_f64) {
        // A fractional `rev` (never written by the web app) still has to fit our integer.
        data.insert("rev".into(), json!(f as i64));
    }
    let data: Data = serde_json::from_value(Value::Object(data))
        .map_err(|e| format!("This backup has data Homeroom can't read ({e})"))?;
    let exported_at = obj.get("exportedAt").and_then(Value::as_str).map(str::to_string);
    Ok(Parsed { data, exported_at })
}

/// `serializeBackup`: the file the web app would write, pretty-printed.
pub fn export(data: &Data, now_ms: i64) -> String {
    let body = json!({
        "format": FORMAT,
        "version": VERSION,
        "exportedAt": Stamp { unix_ms: now_ms, seq: 0 }.iso(),
        "data": data,
    });
    serde_json::to_string_pretty(&body).expect("plain data serializes")
}

/// `homeroom-backup-YYYY-MM-DD.json`, the web app's default name (UTC date, like `toISOString`).
pub fn file_name(now_ms: i64) -> String {
    format!("homeroom-backup-{}.json", Date::from_unix_secs(now_ms.div_euclid(1000)))
}

/// `applyBackup`: the data after replacing `cur` with `incoming`.
///
/// Ids the backup doesn't carry are tombstoned (so a later sync can't flow the old records back
/// in); ids it does carry are kept as they are. `rev` goes past both sides so the import wins the
/// next sync.
pub fn apply(cur: &Data, mut incoming: Data, now_ms: i64) -> Data {
    let mut order: Vec<String> = Vec::new();
    let mut at: HashMap<String, i64> = HashMap::new();
    let mut note = |id: &str, t: i64, force: bool| {
        match at.get_mut(id) {
            Some(old) => {
                if force || t > *old {
                    *old = t;
                }
            }
            None => {
                order.push(id.to_string());
                at.insert(id.to_string(), t);
            }
        }
    };
    for t in incoming.tombstones.iter().chain(&cur.tombstones) {
        // The web app only records a time that beats what it already has (and starts from 0).
        note(&t.id, t.at.max(0), false);
    }
    let keep: std::collections::HashSet<&str> = incoming
        .semesters
        .iter()
        .map(|x| x.id.as_str())
        .chain(incoming.subjects.iter().map(|x| x.id.as_str()))
        .chain(incoming.periods.iter().map(|x| x.id.as_str()))
        .chain(incoming.homework.iter().map(|x| x.id.as_str()))
        .chain(incoming.exams.iter().map(|x| x.id.as_str()))
        .chain(incoming.attendance.iter().map(|x| x.id.as_str()))
        .collect();
    let current_ids = cur
        .semesters
        .iter()
        .map(|x| x.id.as_str())
        .chain(cur.subjects.iter().map(|x| x.id.as_str()))
        .chain(cur.periods.iter().map(|x| x.id.as_str()))
        .chain(cur.homework.iter().map(|x| x.id.as_str()))
        .chain(cur.exams.iter().map(|x| x.id.as_str()))
        .chain(cur.attendance.iter().map(|x| x.id.as_str()));
    for id in current_ids {
        if !keep.contains(id) {
            note(id, now_ms, true);
        }
    }
    drop(keep);
    incoming.tombstones = order.into_iter().map(|id| Tombstone { at: at[&id], id }).collect();
    incoming.rev = now_ms.max(incoming.rev).max(cur.rev);
    incoming.normalize();
    incoming
}

/// What a backup holds, for the confirmation line.
pub fn counts(d: &Data) -> String {
    fn n(count: usize, one: &str, many: &str) -> String {
        format!("{count} {}", if count == 1 { one } else { many })
    }
    [
        n(d.semesters.len(), "semester", "semesters"),
        n(d.subjects.len(), "subject", "subjects"),
        n(d.periods.len(), "class", "classes"),
        n(d.homework.len(), "homework", "homework"),
        n(d.exams.len(), "exam", "exams"),
        n(d.attendance.len(), "attendance mark", "attendance marks"),
    ]
    .join(" · ")
}

/// `2026-03-11T10:00:00.000Z` → `11 Mar 2026, 10:00 UTC`; anything else is shown as it is.
pub fn pretty_stamp(iso: &str) -> String {
    let parsed = iso.get(..10).and_then(Date::parse).zip(iso.get(11..16).filter(|_| iso.ends_with('Z')));
    match parsed {
        Some((d, hm)) => format!("{} {}, {hm} UTC", d.short(), d.ymd().0),
        None => iso.to_string(),
    }
}
