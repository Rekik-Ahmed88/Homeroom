//! The Settings tab (reminders section) and everything that runs reminders:
//! `src/components/settings/reminders-section.tsx`, `notification-settings.tsx`, `reminders.ts`.

use rune::{El, ScrollSpec, col, el, row, spacer, text};

use crate::background;
use crate::os::{self, Perm};
use crate::reminders::{self, Kind, Reminder, step};
use crate::ui::*;
use crate::{State, Tab};

const CLASS_STEP: i32 = 5;
const CLASS_MAX: u32 = 120;
const HW_MAX: u32 = 30;

impl State {
    /// Evaluates the reminder rules now and queues what is due for the OS; shows the first as a toast.
    pub(crate) fn check_reminders(&mut self) {
        let due = reminders::due(&self.data, &self.seen, self.today, self.now_min);
        if due.is_empty() {
            return;
        }
        for r in &due {
            self.seen.insert(r.key.clone(), r.stamp.clone());
        }
        self.persist_seen();
        self.toast = Some(match due.len() {
            1 => due[0].body.clone(),
            n => format!("{} (+{} more)", due[0].body, n - 1),
        });
        self.outbox.extend(due);
    }

    /// Hands queued reminders to the operating system. Returns how many were posted.
    pub(crate) fn flush_outbox(&mut self) -> usize {
        let queued = std::mem::take(&mut self.outbox);
        queued.iter().filter(|r| os::post(r)).count()
    }

    fn persist_seen(&mut self) {
        let Some(path) = self.path.as_ref().map(|p| p.with_file_name("reminders-seen.json")) else { return };
        if let Ok(json) = serde_json::to_string(&self.seen) {
            write_atomic(&path, &json);
        }
    }

    /// The plan for a closed app, written next to the data when it changes. Android arms alarms
    /// from it when the app is left (see background.rs).
    pub(crate) fn sync_background(&mut self, now_ms: i64, offset_ms: i64) {
        if self.bg_test.is_some_and(|t| now_ms > t + 60_000) {
            self.bg_test = None;
        }
        let mut plan = background::plan(&self.data, &self.seen, self.today, now_ms, offset_ms);
        if let Some(at) = self.bg_test.filter(|&t| t > now_ms) {
            plan.push(background::Planned {
                at,
                key: "bgtest".into(),
                stamp: at.to_string(),
                kind: Kind::Test.as_str().into(),
                id: "bg".into(),
                title: reminders::TITLE.into(),
                body: "Background test: this arrived while the app was closed.".into(),
            });
            plan.sort_by_key(|p| p.at);
        }
        self.zone_offset = offset_ms;
        if self.planned.as_ref() == Some(&plan) {
            return;
        }
        if let (Some(path), Ok(json)) = (self.path.as_ref().map(|p| p.with_file_name("alarms.json")), serde_json::to_string(&plan)) {
            write_atomic(&path, &json);
        }
        self.planned = Some(plan);
    }

    /// Reads what the Android side left: reminders it showed (so they aren't shown again), what it
    /// armed, and a tapped notification to open.
    pub(crate) fn merge_background_files(&mut self) {
        let Some(path) = self.path.clone() else { return };
        let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut merged = false;
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with("fired-") && name.ends_with(".txt")) {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(entry.path()) {
                    for (key, stamp) in background::parse_fired(&text) {
                        self.seen.insert(key, stamp);
                        merged = true;
                    }
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            if merged {
                self.persist_seen();
                self.recheck = true;
            }
        }
        if let Ok(text) = std::fs::read_to_string(dir.join("alarm-status.txt")) {
            self.bg_status = text.trim().to_string();
        }
        self.check_open_request();
    }

    /// A tap on a notification that Android showed while the app was closed.
    pub(crate) fn check_open_request(&mut self) {
        self.check_sync_link();
        let Some(file) = self.path.as_ref().map(|p| p.with_file_name("open-request.txt")) else { return };
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        let _ = std::fs::remove_file(&file);
        if let Some((kind, id)) = background::parse_open_request(&text) {
            self.open_from_notification(&kind, &id);
        }
    }

    pub(crate) fn start_background_test(&mut self) {
        let now = crate::wall_ms();
        self.bg_test = Some(now + 60_000);
        self.toast = Some("Now leave the app (Home, or swipe it away): a notification arrives in about a minute".into());
    }

    /// `"system"`, `"light"` or `"dark"`, stored in the settings the way the web app did.
    pub(crate) fn set_theme(&mut self, theme: &str) {
        self.data.settings.theme = theme.to_string();
        self.persist();
    }

    pub(crate) fn set_reminders_master(&mut self, on: bool) {
        self.toast = None;
        if on {
            self.data.enable_all_reminders();
            self.ask_for_notifications();
        } else {
            self.data.settings.reminders_enabled = false;
        }
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn bump_class_minutes(&mut self, delta: i32) {
        let s = &mut self.data.settings;
        s.class_reminder_minutes = step(s.class_reminder_minutes, delta, CLASS_MAX, 15);
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn bump_homework_days(&mut self, delta: i32) {
        let s = &mut self.data.settings;
        s.homework_reminder_days = step(s.homework_reminder_days, delta, HW_MAX, 1);
        self.recheck = true;
        self.persist();
    }

    pub(crate) fn bump_exam_days(&mut self, delta: i32) {
        let s = &mut self.data.settings;
        s.exam_reminder_days = step(s.exam_reminder_days, delta, HW_MAX, 1);
        self.recheck = true;
        self.persist();
    }

    /// The bell on a homework card.
    pub(crate) fn toggle_item_reminder(&mut self, id: &str) {
        if !self.data.settings.reminders_enabled {
            self.toast = Some("Reminders are off — turn them on in Settings".into());
            return;
        }
        let on = self.data.find(id).is_some_and(|h| h.reminder_days_before.is_none());
        self.data.set_homework_reminder(id, on);
        if on {
            self.ask_for_notifications();
            self.recheck = true;
        }
        self.persist();
    }

    /// Asks the system for permission if it hasn't been asked, then keeps re-reading the answer for a
    /// minute (the Android host doesn't forward the permission dialog's result).
    pub(crate) fn ask_for_notifications(&mut self) {
        if matches!(self.perm, Perm::Allowed | Perm::Unavailable) {
            return;
        }
        os::request_permission();
        self.perm_pending = true;
    }

    pub(crate) fn send_test_notification(&mut self) {
        let r = Reminder {
            kind: Kind::Test,
            item_id: "test".into(),
            key: "test".into(),
            stamp: String::new(),
            title: reminders::TITLE,
            body: "This is a test notification from Homeroom.".into(),
        };
        self.toast = Some(match self.perm {
            Perm::Allowed => "Test notification sent".into(),
            Perm::Denied => "Notifications are blocked in system settings".into(),
            _ => "Test sent, but system notifications aren't enabled yet".into(),
        });
        self.outbox.push(r);
    }

    /// A tap on a notification: go to what it was about.
    pub(crate) fn open_from_notification(&mut self, kind: &str, id: &str) {
        match Kind::parse(kind) {
            Some(Kind::Homework) if self.data.find(id).is_some() => {
                self.tab = Tab::Homework;
                self.close_period_sheet();
                self.open_sheet(Some(id.to_string()));
            }
            Some(Kind::Class) if self.data.find_period(id).is_some() => {
                self.tab = Tab::Timetable;
                self.close_sheet();
                let day = self.data.find_period(id).map_or(0, |p| p.day);
                self.open_period_sheet(Some(id.to_string()), day);
            }
            Some(Kind::Exam) if self.data.find_exam(id).is_some() => {
                self.tab = Tab::Exams;
                self.close_sheet();
                self.close_period_sheet();
                self.open_exam_sheet(Some(id.to_string()));
            }
            Some(Kind::Test) => self.tab = Tab::Settings,
            _ => {}
        }
    }
}

/// Writes via a temp file and a rename, so Kotlin never reads half a file.
pub(crate) fn write_atomic(path: &std::path::Path, text: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn value_text(v: Option<u32>, unit: &str) -> String {
    v.map_or("Off".to_string(), |v| format!("{v} {unit}"))
}

pub(crate) fn screen(s: &State, p: &Pal) -> El {
    let st = &s.data.settings;
    let on = st.reminders_enabled;

    let master = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col().grow(1.0).shrink().min_w(0.0).gap(2.0)
                .child(text("Reminders").font(medium(16.0)).color(p.fg))
                .child(text("Classes, homework and exams").font(small()).color(p.muted)),
        )
        .child(switch("rem-master", "Enable reminders", on, p).on_press(move |s: &mut State| s.set_reminders_master(!on)));

    let stepper = |label: &'static str, key: &'static str, value: Option<u32>, unit: &'static str, dec: i32, inc: i32| {
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(col().grow(1.0).shrink().min_w(0.0).child(text(label).font(body()).color(p.fg)))
            .child(step_button(format!("{key}-m"), "−", &format!("{label}: less"), p).on_press(move |s: &mut State| {
                match key {
                    "rem-class" => s.bump_class_minutes(dec),
                    "rem-ex" => s.bump_exam_days(dec),
                    _ => s.bump_homework_days(dec),
                }
            }))
            .child(
                el().key(format!("{key}-value"))
                    .role("status")
                    .label(label)
                    .w(76.0)
                    .h(44.0)
                    .center()
                    .child(text(value_text(value, unit)).font(medium(15.0)).color(if value.is_some() { p.fg } else { p.muted })),
            )
            .child(step_button(format!("{key}-p"), "+", &format!("{label}: more"), p).on_press(move |s: &mut State| {
                match key {
                    "rem-class" => s.bump_class_minutes(inc),
                    "rem-ex" => s.bump_exam_days(inc),
                    _ => s.bump_homework_days(inc),
                }
            }))
    };

    let mut card = col().w_full().gap(14.0).px(16.0).py(16.0).radius(16.0).fill(p.elevated).border(1.0, p.border).child(master);
    if on {
        card = card
            .child(stepper("Classes, minutes before", "rem-class", st.class_reminder_minutes, "min", -CLASS_STEP, CLASS_STEP))
            .child(stepper("Homework, days before", "rem-hw", st.homework_reminder_days, "d", -1, 1))
            .child(stepper("Exams, days before", "rem-ex", st.exam_reminder_days, "d", -1, 1))
            .child(
                text(reminders::next_class_line(&s.data, &s.seen, s.today, s.now_min))
                    .key("rem-next-class")
                    .font(small())
                    .color(p.muted)
                    .wrap(),
            );
    }
    card = card.child(
        text("A blank category is off; each homework and exam has its own bell. Homework and exam reminders come at 07:30 when the app is closed.")
            .font(small())
            .color(p.muted)
            .wrap(),
    );

    let system = col()
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(text("System notifications").font(medium(16.0)).color(p.fg))
                .child(spacer())
                .child(
                    el().key("perm-status")
                        .role("status")
                        .label(format!("System notifications: {}", s.perm.label()))
                        .child(text(s.perm.label()).font(small()).color(if s.perm == Perm::Allowed { p.primary } else { p.muted })),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    button("rem-perm".into(), if s.perm == Perm::Allowed { "Enabled" } else { "Enable" }, s.perm != Perm::Allowed, p)
                        .on_press(|s: &mut State| s.ask_for_notifications()),
                )
                .child(button("rem-test".into(), "Send a test", false, p).on_press(|s: &mut State| s.send_test_notification())),
        );

    let background = col()
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("When the app is closed").font(medium(16.0)).color(p.fg))
        .child(
            text(background::summary(s.planned.as_deref().unwrap_or(&[]), st.reminders_enabled, s.zone_offset))
                .key("bg-summary")
                .font(small())
                .color(p.muted)
                .wrap(),
        )
        .child(
            text(if s.bg_status.is_empty() {
                "Android sets the alarms when you leave the app.".to_string()
            } else {
                format!("Last armed by Android: {}", s.bg_status)
            })
            .key("bg-status")
            .font(small())
            .color(p.muted)
            .wrap(),
        )
        .child(button("bg-test".into(), "Background test: notify in 1 min", false, p).on_press(|s: &mut State| s.start_background_test()));

    let backup = crate::backup_ui::card(s, p);

    let mut themes = row().w_full().gap(8.0);
    for (key, theme, caption) in [("theme-system", "system", "System"), ("theme-light", "light", "Light"), ("theme-dark", "dark", "Dark")] {
        let on = st.theme == theme || (theme == "system" && !matches!(st.theme.as_str(), "light" | "dark"));
        themes = themes.child(chip(key.into(), caption, on, p).on_press(move |s: &mut State| s.set_theme(theme)));
    }
    let appearance = col()
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Theme").font(medium(16.0)).color(p.fg))
        .child(themes);

    col()
        .key("settings-screen")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(p.gutter)
        .pt(4.0)
        .pb(p.clear + 16.0)
        .gap(16.0)
        .child(text("Settings").font(heading(32.0)).color(p.fg))
        .child(appearance)
        .child(crate::semesters::card(s, p))
        .child(backup)
        .child(crate::sync_ui::card(s, p))
        .child(card)
        .child(system)
        .child(background)
        .child(crate::semesters::danger_card(s, p))
        // Back (or the gear) returns to the tab Settings was opened from.
        .on_escape(|s: &mut State, _tx| s.leave_settings())
}
