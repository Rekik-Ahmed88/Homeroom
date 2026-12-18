//! Export / import on the Settings tab, and the semester switcher.
//!
//! Picking and saving go through Rune's handle-based dialogs (`Tx::pick_file`,
//! `Tx::pick_save_file`): on Android that is the system document picker (SAF), so the app needs no
//! storage permission and reads or writes whichever `content://` file the user chose.
//!
//! Importing is two steps, like the web app's: read and validate the file (nothing changes), then a
//! confirmation naming the backup's date and what is in it. Replace swaps this device's data for
//! the backup's (`backup::apply`), keeps the previous data as `homework.before-import.json` beside
//! the data file, and offers **Undo import** until the next restart.
//!
//! Deviation from the web app: it asks for a *hold* to confirm; this is a tap on a red button,
//! behind a dialog that Back or Cancel dismisses.

use rune::{Color, Cx, El, FileDialogOptions, Tx, col, el, row, text};

use crate::backup::{self, Parsed};
use crate::model::Data;
use crate::ui::*;
use crate::{State, wall_ms};

/// A file that was read and validated, waiting for the user's yes.
#[derive(Clone, Debug)]
pub(crate) struct PendingImport {
    pub name: String,
    pub parsed: Parsed,
}

/// Anything bigger is not a Homeroom backup (the sample is ~20 KB).
const MAX_BYTES: usize = 25 * 1024 * 1024;

fn json_filter(options: FileDialogOptions) -> FileDialogOptions {
    // Android's picker greys out files whose MIME type isn't the filter's, and a backup saved by
    // another app is often `application/octet-stream`; there the user just sees every file.
    #[cfg(target_os = "android")]
    {
        options
    }
    #[cfg(not(target_os = "android"))]
    {
        options.filter("Homeroom backup", &["json"])
    }
}

impl State {
    pub(crate) fn start_export(&mut self, tx: &mut Tx) {
        self.backup_msg = None;
        let options = json_filter(FileDialogOptions {
            title: "Export Homeroom data".into(),
            file_name: Some(backup::file_name(wall_ms())),
            ..Default::default()
        });
        tx.pick_save_file(options, |s: &mut State, res, _tx| match res {
            Ok(Some(handle)) => s.write_export(handle.name().to_string(), |bytes| handle.write_bytes(bytes)),
            Ok(None) => {}
            Err(e) => s.backup_msg = Some((true, format!("Couldn't open the save dialog: {e}"))),
        });
    }

    /// Writes the whole database (every semester) with `write`, and says what happened.
    pub(crate) fn write_export(&mut self, name: String, write: impl FnOnce(&[u8]) -> std::io::Result<()>) {
        let text = backup::export(&self.data, wall_ms());
        self.backup_msg = Some(match write(text.as_bytes()) {
            Ok(()) => (false, format!("Saved {name}: {}", backup::counts(&self.data))),
            Err(e) => (true, format!("Couldn't write the file: {e}")),
        });
    }

    pub(crate) fn start_import(&mut self, tx: &mut Tx) {
        self.backup_msg = None;
        let options = json_filter(FileDialogOptions { title: "Import Homeroom backup".into(), ..Default::default() });
        tx.pick_file(options, |s: &mut State, res, _tx| match res {
            Ok(Some(handle)) => {
                let name = handle.name().to_string();
                s.read_backup(name, handle.read_bytes());
            }
            Ok(None) => {}
            Err(e) => s.backup_msg = Some((true, format!("Couldn't open the file picker: {e}"))),
        });
    }

    /// Step one: validate. Nothing about the current data changes here.
    pub(crate) fn read_backup(&mut self, name: String, bytes: std::io::Result<Vec<u8>>) {
        let result = bytes.map_err(|e| format!("Couldn't read the file: {e}")).and_then(|b| {
            if b.len() > MAX_BYTES {
                return Err("That file is too big to be a Homeroom backup".to_string());
            }
            let text = String::from_utf8(b).map_err(|_| "That file isn't valid JSON".to_string())?;
            backup::parse(text.strip_prefix('\u{feff}').unwrap_or(&text))
        });
        match result {
            Ok(parsed) => self.import_pending = Some(PendingImport { name, parsed }),
            Err(e) => self.backup_msg = Some((true, e)),
        }
    }

    pub(crate) fn cancel_import(&mut self) {
        self.import_pending = None;
    }

    /// Step two: replace the data.
    pub(crate) fn confirm_import(&mut self) {
        let Some(p) = self.import_pending.take() else { return };
        let now = wall_ms();
        // Keep what was here: on disk (survives a restart) and in memory (the Undo button).
        if let Some(path) = &self.path {
            crate::settings::write_atomic(&path.with_file_name("homework.before-import.json"), &self.data.to_json());
        }
        let next = backup::apply(&self.data, p.parsed.data, now);
        let counts = backup::counts(&next);
        self.undo = Some(std::mem::replace(&mut self.data, next));
        self.reset_after_data_swap();
        self.persist();
        self.backup_msg = Some((false, format!("Imported {}: {counts}", p.name)));
    }

    pub(crate) fn undo_import(&mut self) {
        let Some(old) = self.undo.take() else { return };
        self.data = old;
        self.reset_after_data_swap();
        self.persist();
        self.backup_msg = Some((false, "Import undone: your earlier data is back".into()));
    }

    /// Ids held by open sheets and filters may not exist in the new data.
    fn reset_after_data_swap(&mut self) {
        self.sheet_open = false;
        self.form = None;
        self.period_sheet = false;
        self.pform = None;
        self.exam_sheet = false;
        self.eform = None;
        self.subject_filter = None;
        self.exam_subject = None;
        self.att_subject = None;
        self.toast = None;
        self.recheck = true;
    }

    pub(crate) fn set_semester(&mut self, id: &str) {
        if self.data.active_semester_id == id || self.data.semester(id).is_none() {
            return;
        }
        self.data.active_semester_id = id.to_string();
        // Filters and half-open views name subjects of the semester we just left.
        self.subject_filter = None;
        self.exam_subject = None;
        self.att_subject = None;
        self.recheck = true;
        self.persist();
    }
}

/// The "Semester" card: which semester the screens show.
pub(crate) fn semester_card(s: &State, p: &Pal) -> El {
    let mut chips = row().w_full().gap(8.0).flex_wrap();
    for sem in &s.data.semesters {
        let id = sem.id.clone();
        chips = chips.child(
            chip(format!("sem-{}", sem.id), &sem.name, sem.id == s.data.active_semester_id, p)
                .on_press(move |s: &mut State| s.set_semester(&id)),
        );
    }
    col()
        .key("semester-card")
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Semester").font(medium(16.0)).color(p.fg))
        .child(
            text("Every screen and reminder shows one semester. Subjects belong to a semester; their classes, homework, exams and attendance follow.")
                .font(small())
                .color(p.muted)
                .wrap(),
        )
        .child(chips)
}

/// The "Backup" card: export, import, what happened, undo.
pub(crate) fn card(s: &State, p: &Pal) -> El {
    let mut c = col()
        .key("backup-card")
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Backup").font(medium(16.0)).color(p.fg))
        .child(
            text("Save everything to a file, or replace this device's data with a Homeroom backup. Files from the web app work here, and the other way round.")
                .font(small())
                .color(p.muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(button("bk-export".into(), "Export…", false, p).on_press(|s: &mut State, tx: &mut Tx| s.start_export(tx)))
                .child(button("bk-import".into(), "Import…", false, p).on_press(|s: &mut State, tx: &mut Tx| s.start_import(tx))),
        );
    if let Some((is_err, msg)) = &s.backup_msg {
        c = c.child(
            text(msg.clone())
                .key("bk-msg")
                .role("status")
                .font(small())
                .color(if *is_err { p.danger } else { p.success })
                .wrap(),
        );
    }
    if s.undo.is_some() {
        c = c.child(button("bk-undo".into(), "Undo import", false, p).on_press(|s: &mut State| s.undo_import()));
    }
    c
}

fn summary_line(label: &str, d: &Data, p: &Pal) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(text(label.to_string()).font(label_style()).color(p.muted))
        .child(text(backup::counts(d)).font(body()).color(p.fg).wrap())
}

/// The confirmation, over everything.
pub(crate) fn dialog(s: &State, pending: &PendingImport, _cx: &mut Cx<State>, p: &Pal) -> El {
    let when = pending.parsed.exported_at.as_deref().map_or("Selected backup".to_string(), |t| {
        format!("Backup from {}", backup::pretty_stamp(t))
    });
    let panel = col()
        .key("import-dialog")
        .role("dialog")
        .label("Replace this device's data?")
        .w_full()
        .gap(14.0)
        .px(20.0)
        .py(20.0)
        .fill(p.elevated)
        .radius(24.0)
        .child(text("Replace this device's data?").font(heading(22.0)).color(p.fg))
        .child(text(format!("{when} ({})", pending.name)).key("import-when").font(small()).color(p.muted).wrap())
        .child(summary_line("The backup has", &pending.parsed.data, p))
        .child(summary_line("This device has", &s.data, p))
        .child(
            text("Importing replaces everything on this device. Your current data is kept as a file and can be undone until you close the app.")
                .font(small())
                .color(p.muted)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(button("import-cancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.cancel_import()))
                .child(
                    el().key("import-confirm")
                        .role("button")
                        .label("Replace")
                        .focusable(true)
                        .h(44.0)
                        .grow(1.0)
                        .radius(12.0)
                        .center()
                        .fill(p.danger)
                        .child(text("Replace").font(label_style()).color(p.bg))
                        .on_press(|s: &mut State| s.confirm_import()),
                ),
        )
        // Absorb taps on the panel so they don't reach the backdrop.
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.cancel_import());

    el().key("import-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.55 })
        .center()
        .px(20.0)
        .on_press(|s: &mut State| s.cancel_import())
        .child(panel)
}
