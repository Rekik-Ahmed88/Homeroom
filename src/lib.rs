//! Homeroom: a local-first student planner (Today, Timetable, Homework, Exams, Attendance and
//! Settings) written in Rust with Rune.
//!
//! Logic (dates, grouping, overlap checks, store operations, backup import, reminder rules) lives in
//! modules with no UI dependency (`model`, `date`, `study`, `today`, `manage`, `backup`, `reminders`);
//! each screen is its own module and the shared palette and widgets are in `ui.rs`.
//!
//! Desktop: `cargo run`. Android: see README.md (`rune android build`).

#![deny(unsafe_code)]

/// The text field behind an `on_edit`: the open form's `field`, or `State::sink` if the form is gone
/// (a sheet that is still sliding out after Save must not panic on a late keystroke).
macro_rules! edit {
    ($s:ident, $form:ident, $field:ident) => {
        match $s.$form.as_mut() {
            Some(f) => &mut f.$field,
            None => &mut $s.sink,
        }
    };
}

mod backup;
mod backup_ui;
mod date;
mod attendance;
mod background;
mod exams;
mod homework;
mod icons;
mod icons_data;
mod manage;
mod merge;
mod model;
mod os;
mod reminders;
mod scan;
mod semesters;
mod settings;
mod study;
mod subjects;
mod sync;
mod sync_net;
mod sync_ui;
mod timetable;
mod today;
mod ui;

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use rune::{Drag, KeyEvent, Phase, App, AppHandle, AppSpec, Color, Cx, El, LocalTime, Tx, WakeKey, col, el, row, spacer, text};

use date::Date;
use exams::ExamForm;
use homework::Form;
use subjects::SubjectForm;
use model::{Data, Filter, Stamp};
use os::Perm;
use reminders::{Reminder, Seen};
use timetable::PeriodForm;
use ui::*;

// Static TTF instances cut from the app's variable WOFF2 (see ../../spikes/assets).
const FIGTREE: &[u8] = include_bytes!("../assets/fonts/Figtree-Regular.ttf");
const FIGTREE_SEMI: &[u8] = include_bytes!("../assets/fonts/Figtree-SemiBold.ttf");
const FRAUNCES: &[u8] = include_bytes!("../assets/fonts/Fraunces-SemiBold.ttf");

const APP_ID: &str = "com.homeroom.app";
/// The floating tab bar: its height and the gap between it and the bottom of the screen.
pub(crate) const NAV_H: f32 = 64.0;
pub(crate) const NAV_GAP: f32 = 12.0;
/// The slim header above every screen (title and settings gear).
const HEADER_H: f32 = 52.0;
/// A desktop window this wide (points) or wider gets the desktop layout: a sidebar instead of the
/// floating bar, a centred column, dialogs instead of sheets. Narrower (a narrowed window) keeps the
/// phone layout, and Android always does.
pub(crate) const WIDE_AT: f32 = 820.0;
const SIDEBAR_W: f32 = 232.0;
/// Widest a screen's content gets on a wide window (the timetable grid can use more).
const COLUMN_W: f32 = 720.0;
const TIMETABLE_W: f32 = 1080.0;
const CLOCK_WAKE: WakeKey = WakeKey::new(1);
const TOAST_WAKE: WakeKey = WakeKey::new(2);
const PERM_WAKE: WakeKey = WakeKey::new(3);
const SYNC_WAKE: WakeKey = WakeKey::new(4);
const PERM_POLL_SECS: f64 = 60.0;

/// Lets code on other threads (notification callbacks) change the app state.
pub(crate) static HANDLE: OnceLock<AppHandle<State>> = OnceLock::new();
const TOAST_SECS: f64 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    Today,
    Homework,
    Timetable,
    Exams,
    Attendance,
    Settings,
}

// ---------------------------------------------------------------- state

pub(crate) struct State {
    data: Data,
    /// Today and the minute of day on the user's wall clock; refreshed by `poll`.
    today: Date,
    now_min: u32,
    /// Where the data is saved; `None` in tests and headless scenes.
    path: Option<PathBuf>,
    seq: u32,
    dark_override: Option<bool>,
    tab: Tab,
    /// Where the settings gear returns to (Settings is a screen over the tabs, like the web's drawer).
    prev_tab: Tab,
    toast: Option<String>,
    /// When the toast goes away (seconds on the app clock); set by `poll` once a toast appears.
    toast_until: Option<f64>,

    // Reminders
    /// What reminders were already shown (persisted next to the data file).
    seen: Seen,
    /// Reminders due for the OS, handed over by `poll`.
    outbox: Vec<Reminder>,
    /// Evaluate the reminder rules at the next tick (settings changed).
    recheck: bool,
    /// The last (day, minute) the rules were evaluated for.
    checked: Option<(Date, u32)>,
    perm: Perm,
    /// A permission prompt was just shown; re-read the answer for a minute.
    perm_pending: bool,
    perm_until: Option<f64>,

    // Homework tab
    filter: Filter,
    subject_filter: Option<String>,
    sheet_open: bool,
    /// How far (points) the user is currently pulling the topmost main sheet down / the subject sheet down.
    sheet_dy: f32,
    subject_dy: f32,
    /// The draft, and which entry it belongs to (`None` = no draft; init on next open).
    form: Option<Form>,

    // Timetable tab
    selected_day: u8,
    period_sheet: bool,
    pform: Option<PeriodForm>,

    // Closed-app reminders (see background.rs)
    /// The plan last written to `alarms.json` (`None` = not written yet).
    planned: Option<Vec<background::Planned>>,
    /// The "notify in a minute" test, as an epoch time.
    bg_test: Option<i64>,
    /// What the Android side said it armed (`alarm-status.txt`).
    bg_status: String,
    /// The time zone's offset from UTC (ms) as of the last plan.
    zone_offset: i64,

    // Exams tab
    exam_subject: Option<String>,
    exam_sheet: bool,
    eform: Option<ExamForm>,

    // Settings: semester rename draft / delete confirmation, and which wipe is armed
    sem_rename: Option<rune::TextEdit>,
    /// Where a late edit goes when its form is already gone; never shown.
    sink: rune::TextEdit,
    sem_confirm_remove: bool,
    danger_armed: Option<semesters::Danger>,

    // Subject sheet (opened from Attendance, the forms' subject selects and the empty Timetable)
    subject_sheet: bool,
    sform: Option<SubjectForm>,

    // Backup (Settings): a validated file waiting for "Replace", the last result (is_error, text),
    // and the data from before the last import.
    import_pending: Option<backup_ui::PendingImport>,
    backup_msg: Option<(bool, String)>,
    undo: Option<(&'static str, Data)>,

    // Attendance tab: the open subject (`None` = the list), the month shown and the day picked.
    att_subject: Option<String>,
    att_month: Date,
    att_picked: Date,

    // LAN sync (see sync.rs)
    sync: sync::Link,
}

/// Milliseconds since the epoch.
fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// How far the OS time zone is east of UTC right now, in milliseconds.
fn zone_offset_ms(now_ms: i64) -> i64 {
    let t = LocalTime::at(now_ms);
    let Some(day) = Date::from_ymd(t.year, t.month, t.day) else { return 0 };
    background::local_ms(day, i64::from(t.hour * 60 + t.minute), 0) - (now_ms - now_ms.rem_euclid(60_000))
}

/// Today and the minute of day in the OS time zone (`localtime_r`, bionic on Android).
fn local_now() -> (Date, u32) {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let t = LocalTime::at(ms);
    (Date::from_ymd(t.year, t.month, t.day).unwrap_or_else(|| Date::from_unix_secs(ms / 1000)), t.hour * 60 + t.minute)
}

impl Default for State {
    fn default() -> Self {
        let (today, now_min) = local_now();
        let path = rune::dirs::AppDirs::new(APP_ID).map(|d| d.data().join("homework.json"));
        let data = path.as_deref().and_then(load).unwrap_or_else(|| model::sample(today));
        let seen = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p.with_file_name("reminders-seen.json")).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut s = State::new(data, today, path);
        // The app opens on Today, like the web app's home route (scenes set their own tab).
        s.tab = Tab::Today;
        s.now_min = now_min;
        s.seen = seen;
        s
    }
}

/// Own file first; else a `backup.json` (a web-app backup) next to it; else nothing (first launch).
/// A data file that exists but can't be read is set aside as `homework.unreadable.json` rather than
/// silently replaced by the sample on the next save.
fn load(path: &std::path::Path) -> Option<Data> {
    let mut data = if let Ok(text) = std::fs::read_to_string(path) {
        match Data::from_json(&text) {
            Ok(d) => d,
            Err(_) => {
                let _ = std::fs::rename(path, path.with_file_name("homework.unreadable.json"));
                return None;
            }
        }
    } else {
        let backup = std::fs::read_to_string(path.with_file_name("backup.json")).ok()?;
        backup::parse(&backup).ok()?.data
    };
    // A file from an earlier build has no semesters yet.
    data.normalize();
    Some(data)
}

impl State {
    fn new(data: Data, today: Date, path: Option<PathBuf>) -> State {
        let sync = sync::Link::new(path.as_deref(), sync_net::PORT);
        State {
            data,
            today,
            now_min: 10 * 60,
            path,
            seq: 0,
            dark_override: None,
            tab: Tab::Homework,
            prev_tab: Tab::Today,
            toast: None,
            toast_until: None,
            seen: Seen::new(),
            outbox: Vec::new(),
            recheck: false,
            checked: None,
            perm: Perm::Unknown,
            perm_pending: false,
            perm_until: None,
            filter: Filter::Open,
            subject_filter: None,
            sheet_open: false,
            sheet_dy: 0.0,
            subject_dy: 0.0,
            form: None,
            selected_day: (today.weekday() as u8).min(4),
            period_sheet: false,
            pform: None,
            planned: None,
            bg_test: None,
            bg_status: String::new(),
            zone_offset: 0,
            exam_subject: None,
            exam_sheet: false,
            eform: None,
            att_subject: None,
            att_month: today.first_of_month(),
            att_picked: today,
            sync,
            sem_rename: None,
            sink: rune::TextEdit::new(""),
            sem_confirm_remove: false,
            danger_armed: None,
            subject_sheet: false,
            sform: None,
            import_pending: None,
            backup_msg: None,
            undo: None,
        }
    }

    fn stamp(&mut self) -> Stamp {
        self.seq += 1;
        Stamp::now(self.seq)
    }

    /// Writes the data after a local change, and (if paired) schedules it for the other device.
    fn persist(&mut self) {
        // Every modification bumps `rev`, as the web app's store does, so an export says when the
        // data last changed and a sync can prefer the newer copy.
        self.data.rev = self.data.rev.max(wall_ms());
        self.sync_changed();
        self.write_data();
    }

    /// Writes the data file. Synchronous on the UI thread: the file is a few KB.
    fn write_data(&mut self) {
        let Some(path) = self.path.clone() else { return };
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, self.data.to_json())?;
            std::fs::rename(&tmp, &path)
        };
        if let Err(e) = write() {
            self.toast = Some(format!("Couldn't save: {e}"));
        }
    }

    /// One step of the timers: the wall clock (now-line, midnight rollover) and the toast's
    /// lifetime. `clock` is seconds on the app clock. Returns whether the view must re-run.
    fn tick(&mut self, clock: f64, now: (Date, u32)) -> bool {
        let mut changed = false;
        if (self.today, self.now_min) != now {
            (self.today, self.now_min) = now;
            changed = true;
        }
        // Things the Android side left for us: reminders it already showed, a tapped notification.
        self.merge_background_files();
        if self.recheck || self.checked != Some((self.today, self.now_min)) {
            self.recheck = false;
            self.checked = Some((self.today, self.now_min));
            let before = self.toast.clone();
            self.check_reminders();
            changed |= self.toast != before;
        }
        if self.perm_pending {
            self.perm_pending = false;
            self.perm_until = Some(clock + PERM_POLL_SECS);
        }
        match (self.toast.is_some(), self.toast_until) {
            (true, None) => self.toast_until = Some(clock + TOAST_SECS),
            (false, Some(_)) => self.toast_until = None,
            (true, Some(t)) if clock >= t => {
                self.toast = None;
                self.toast_until = None;
                changed = true;
            }
            _ => {}
        }
        changed
    }

    pub(crate) fn any_sheet_open(&self) -> bool {
        self.sheet_open || self.period_sheet || self.exam_sheet || self.subject_sheet
    }
}

/// Runs when a timer fires and after each handler: keeps the clock and the toast moving.
fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let changed = s.tick(clock, local_now());
    s.flush_outbox();
    let now = wall_ms();
    s.sync_background(now, zone_offset_ms(now));
    let changed = changed | s.sync_drain();
    match s.sync_poll(now) {
        Some(due) => tx.wake_after_key(SYNC_WAKE, Duration::from_millis((due - now).max(1) as u64)),
        None => tx.cancel_wake(SYNC_WAKE),
    }
    tx.wake_after_key(CLOCK_WAKE, Duration::from_secs(30));
    if s.perm == Perm::Unknown {
        os::refresh_permission();
    }
    // After a permission prompt, re-read the answer every second until it settles (or a minute).
    match s.perm_until {
        Some(until) if clock < until && !matches!(s.perm, Perm::Allowed | Perm::Denied | Perm::Unavailable) => {
            os::refresh_permission();
            tx.wake_after_key(PERM_WAKE, Duration::from_secs(1));
        }
        Some(_) => {
            s.perm_until = None;
            tx.cancel_wake(PERM_WAKE);
        }
        None => {}
    }
    match s.toast_until {
        Some(t) => tx.wake_at_key(TOAST_WAKE, t),
        None => tx.cancel_wake(TOAST_WAKE),
    }
    changed
}

// ---------------------------------------------------------------- shell

fn nav_item(key: &'static str, label: &'static str, icon_name: &'static str, on: bool, p: &Pal) -> El {
    // The web bar draws the open tab bolder (2.2 against 1.7) and a little larger, in the text colour.
    let (stroke, size, tone) = if on { (2.2, 24.0, p.fg) } else { (1.7, 22.0, p.subtle) };
    col().key(key)
        .role("tab")
        .label(label)
        .checked(on)
        .focusable(true)
        .grow(1.0)
        .w(0.0)
        .h_full()
        .gap(2.0)
        .center()
        .child(el().size(24.0, 24.0).center().child(icons::icon_weight(icon_name, size, stroke).color(tone)))
        .child(text(label).font(label_style()).color(tone))
}

/// A sidebar entry: icon, name, and the shortcut that opens it.
fn side_item(key: &'static str, label: &'static str, icon_name: &'static str, shortcut: &str, on: bool, p: &Pal) -> El {
    let (stroke, tone) = if on { (2.2, p.fg) } else { (1.7, p.muted) };
    let item = row()
        .key(key)
        .role("tab")
        .label(label)
        .checked(on)
        .focusable(true)
        .w_full()
        .h(44.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .radius(12.0)
        .fill(if on { p.elevated } else { Color::TRANSPARENT })
        .border(1.0, if on { p.border } else { Color::TRANSPARENT })
        .child(icons::icon_weight(icon_name, 22.0, stroke).color(tone))
        .child(text(label).font(if on { medium(15.0) } else { body() }).color(tone))
        .child(spacer())
        .child(text(format!("{MOD}{shortcut}")).font(small()).color(p.subtle));
    hoverable(item, Some(p.elevated), 1.0)
}

/// What Rune's `Command` key is called on this system.
const MOD: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl " };

/// Keyboard shortcuts (they work on any window size; they matter on a desktop): ⌘/Ctrl 1–5 open the
/// tabs, ⌘/Ctrl , Settings, ⌘/Ctrl N a new item on the open tab. Not while a sheet or dialog is open.
fn on_key(s: &mut State, k: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.any_sheet_open() || s.import_pending.is_some() {
        return false;
    }
    let tab = [('1', Tab::Today), ('2', Tab::Timetable), ('3', Tab::Homework), ('4', Tab::Exams), ('5', Tab::Attendance)]
        .into_iter()
        .find(|(c, _)| k.is_command(*c))
        .map(|(_, t)| t);
    if let Some(tab) = tab {
        s.go(tab);
    } else if k.is_command(',') {
        if s.tab == Tab::Settings { s.leave_settings() } else { s.go(Tab::Settings) }
    } else if k.is_command('n') {
        match s.tab {
            Tab::Homework => s.open_sheet(None),
            Tab::Exams => s.open_exam_sheet(None),
            Tab::Timetable if !s.data.periods_in_scope().is_empty() => s.open_period_sheet(None, s.selected_day),
            _ => return false,
        }
    } else {
        return false;
    }
    true
}

/// The wide window's frame: a sidebar (app name, the five tabs, Settings) and the screen beside it,
/// whose content `p.gutter` keeps in a centred column.
fn wide_shell(s: &State, p: &Pal, content: El, [top, right, bottom, left]: [f32; 4]) -> El {
    let sidebar = col()
        .key("sidebar")
        .w(SIDEBAR_W + left)
        .h_full()
        .pt(top + 20.0)
        .pb(16.0 + bottom)
        .pl(left + 12.0)
        .pr(12.0)
        .gap(4.0)
        .fill(p.surface)
        .child(el().w_full().px(12.0).pb(16.0).child(text("Homeroom").key("header-title").font(heading(22.0)).color(p.fg)))
        .child(side_item("nav-today", "Today", "house", "1", s.tab == Tab::Today, p).on_press(|s: &mut State| s.go(Tab::Today)))
        .child(side_item("nav-timetable", "Timetable", "calendar-days", "2", s.tab == Tab::Timetable, p).on_press(|s: &mut State| s.go(Tab::Timetable)))
        .child(side_item("nav-homework", "Homework", "book-open", "3", s.tab == Tab::Homework, p).on_press(|s: &mut State| s.go(Tab::Homework)))
        .child(side_item("nav-exams", "Exams", "graduation-cap", "4", s.tab == Tab::Exams, p).on_press(|s: &mut State| s.go(Tab::Exams)))
        .child(side_item("nav-attendance", "Attendance", "clipboard-check", "5", s.tab == Tab::Attendance, p).on_press(|s: &mut State| s.go(Tab::Attendance)))
        .child(spacer())
        .child(side_item("nav-settings", "Settings", "settings", ",", s.tab == Tab::Settings, p).on_press(|s: &mut State| {
            if s.tab == Tab::Settings { s.leave_settings() } else { s.go(Tab::Settings) }
        }));
    row()
        .key("page")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(sidebar)
        .child(el().w(1.0).h_full().fill(p.border))
        .child(col().w(0.0).grow(1.0).h_full().pt(top + 16.0).pr(right).child(content))
}

/// The five bar tabs, left to right.
const BAR_TABS: [Tab; 5] = [Tab::Today, Tab::Timetable, Tab::Homework, Tab::Exams, Tab::Attendance];
/// A finger has to travel this far along the bar before it counts as a swipe rather than a tap.
const SWIPE_SLOP: f32 = 8.0;

/// The tab under `x` (points from the bar's left edge) on a bar `w` wide: five equal zones inside
/// the bar's 4-point padding, clamped so a finger past either end still picks the first or last.
pub(crate) fn tab_at(x: f32, w: f32) -> Tab {
    let zone = ((w - 8.0) / BAR_TABS.len() as f32).max(1.0);
    let i = ((x - 4.0) / zone).floor().clamp(0.0, (BAR_TABS.len() - 1) as f32);
    BAR_TABS[i as usize]
}

/// How far the bottom of a scrolling screen must stay clear of the floating bar.
pub(crate) fn nav_clear(bottom: f32) -> f32 {
    NAV_H + 2.0 * NAV_GAP + bottom
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.dark_override.unwrap_or_else(|| match s.data.settings.theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => cx.system_dark(),
    });
    let mut p = pal(dark);
    let [top, right, bottom, left] = cx.safe_area();
    let (win_w, _) = cx.window_size();
    // The desktop app only: a phone turned sideways keeps the phone layout (its sheets sit above the keyboard).
    let wide = !cfg!(target_os = "android") && win_w >= WIDE_AT;
    p.clear = nav_clear(bottom);
    if wide {
        let max = if s.tab == Tab::Timetable { TIMETABLE_W } else { COLUMN_W };
        p.wide = true;
        p.gutter = ((win_w - SIDEBAR_W - left - right - max) / 2.0).max(28.0);
        p.clear = 32.0;
    }
    if s.tab == Tab::Settings {
        // The window doesn't resize for the keyboard: leave room under the last field to scroll it up.
        p.clear += cx.keyboard_inset();
    }

    let content = match s.tab {
        Tab::Today => today::screen(s, &p),
        Tab::Homework => homework::screen(s, &p),
        Tab::Timetable => timetable::screen(s, &p),
        Tab::Exams => exams::screen(s, &p),
        Tab::Attendance => attendance::screen(s, &p),
        Tab::Settings => settings::screen(s, &p),
    };

    // The web's header: the app name (the month on the timetable) and a settings gear.
    let title = if s.tab == Tab::Timetable { s.today.monday().month_name().to_string() } else { "Homeroom".to_string() };
    let on_settings = s.tab == Tab::Settings;
    let gear = el()
        .key("nav-settings")
        .role("button")
        .label("Settings")
        .checked(on_settings)
        .focusable(true)
        .size(44.0, 44.0)
        .radius(22.0)
        .center()
        .fill(if on_settings { p.surface } else { Color::TRANSPARENT })
        .child(icons::icon_weight("settings", 22.0, if on_settings { 2.2 } else { 1.7 }).color(if on_settings { p.fg } else { p.muted }))
        .on_press(|s: &mut State| if s.tab == Tab::Settings { s.leave_settings() } else { s.go(Tab::Settings) });
    let header = row()
        .key("header")
        .w_full()
        .h(HEADER_H)
        .pl(20.0)
        .pr(12.0)
        .center_y()
        .child(text(title).key("header-title").font(heading(22.0)).color(p.fg))
        .child(spacer())
        .child(gear);

    let nav = row()
        .key("nav")
        .pin(Some(16.0 + left), None, Some(16.0 + right), Some(NAV_GAP + bottom))
        .h(NAV_H)
        .px(4.0)
        .radius(24.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .shadow(6.0, 24.0, Color::srgb(0x000000).alpha(if dark { 0.5 } else { 0.14 }))
        .child(nav_item("nav-today", "Today", "house", s.tab == Tab::Today, &p).on_press(|s: &mut State| s.go(Tab::Today)))
        .child(nav_item("nav-timetable", "Timetable", "calendar-days", s.tab == Tab::Timetable, &p).on_press(|s: &mut State| s.go(Tab::Timetable)))
        .child(nav_item("nav-homework", "Homework", "book-open", s.tab == Tab::Homework, &p).on_press(|s: &mut State| s.go(Tab::Homework)))
        .child(nav_item("nav-exams", "Exams", "graduation-cap", s.tab == Tab::Exams, &p).on_press(|s: &mut State| s.go(Tab::Exams)))
        .child(nav_item("nav-attendance", "Attendance", "clipboard-check", s.tab == Tab::Attendance, &p).on_press(|s: &mut State| s.go(Tab::Attendance)))
        // Slide a finger along the bar and the tab under it opens, as in the Claude app. Taps still
        // go to the item they land on; a drag that starts on an item takes over from its press.
        .claims_drag_axis(true)
        .on_drag(|s: &mut State, d: &mut Drag, _tx| {
            let swiping = d.dx.abs() > SWIPE_SLOP && !(d.phase == Phase::Up && d.cancelled());
            if swiping && d.phase != Phase::Down {
                let tab = tab_at(d.x, d.w);
                if s.tab != tab {
                    s.go(tab);
                }
            }
        });

    let mut root = el().key("root").w_full().h_full().fill(p.bg);
    root = if wide {
        root.child(wide_shell(s, &p, content, [top, right, bottom, left]))
    } else {
        let page = col().key("page").w_full().h_full().pt(top).pr(right).pl(left).fill(p.bg).child(header).child(content);
        root.child(page).child(nav)
    };

    // The class FAB floats over the grid, above the bar.
    if s.tab == Tab::Timetable && !s.data.periods_in_scope().is_empty() {
        root = root.child(
            el().key("tt-add")
                .role("button")
                .label("Add class")
                .focusable(true)
                .pin(None, None, Some(if wide { 32.0 } else { 16.0 } + right), Some(if wide { 32.0 + bottom } else { NAV_H + NAV_GAP + bottom + 16.0 }))
                .size(56.0, 56.0)
                .radius(16.0)
                .center()
                .fill(p.primary)
                .child(icons::icon("plus", 26.0).color(p.primary_fg))
                .on_press(|s: &mut State| s.open_period_sheet(None, s.selected_day)),
        );
    }
    if s.sheet_open
        && let Some(f) = &s.form {
            root = root.child(homework::sheet(s, f, cx, &p));
        }
    if s.period_sheet
        && let Some(f) = &s.pform {
            root = root.child(timetable::sheet(s, f, cx, &p));
        }
    if s.exam_sheet
        && let Some(f) = &s.eform {
            root = root.child(exams::sheet(s, f, cx, &p));
        }
    if s.subject_sheet
        && let Some(f) = &s.sform {
            root = root.child(subjects::sheet(s, f, cx, &p));
        }
    if let Some(pending) = &s.import_pending {
        root = root.child(backup_ui::dialog(s, pending, cx, &p));
    }
    if let Some(msg) = &s.toast {
        // Above the bar normally; above the keyboard/footer when a sheet is open.
        let inset = if wide {
            bottom
        } else if s.any_sheet_open() {
            bottom.max(cx.keyboard_inset()) + 88.0
        } else {
            NAV_H + NAV_GAP + bottom
        };
        // On a wide window the toast sits under the content column.
        let (toast_l, toast_r) = if wide { (SIDEBAR_W + left + p.gutter, right + p.gutter) } else { (16.0 + left, 16.0 + right) };
        root = root.child(
            el().key("toast")
                .role("status")
                .label(msg.clone())
                .pin(Some(toast_l), None, Some(toast_r), Some(12.0 + inset))
                .h(48.0)
                .px(16.0)
                .radius(14.0)
                .center_y()
                .fill(p.fg)
                .child(text(msg.clone()).font(medium(14.0)).color(p.bg))
                .on_press(|s: &mut State| s.toast = None),
        );
    }
    root
}

// ---------------------------------------------------------------- entry

/// Data for the screenshot scenes only.
mod demo {
    use crate::date::Date;
    use crate::model::{self, Data, Extra, Semester};

    /// The sample plus a second, older semester with one subject, so the switcher has something to switch.
    pub fn two_semesters(today: Date) -> Data {
        let mut d = model::sample(today);
        d.semesters.push(Semester { id: "sem-old".into(), name: "Autumn".into(), extra: Extra::new() });
        let mut art = d.subjects[0].clone();
        (art.id, art.name, art.course_code, art.semester_id) = ("sub-art".into(), "Art".into(), "ART-101".into(), "sem-old".into());
        d.subjects.push(art);
        d
    }
}

/// Today (the real date: the app re-reads the clock) with nothing marked yet except Mathematics,
/// and Physical Education pushed under its target so the red banner shows.
fn today_scene(s: &mut State, now_min: u32) {
    s.now_min = now_min;
    s.data = model::sample(s.today);
    let today = s.today.to_string();
    s.data.attendance.retain(|r| r.date != today);
    let now = s.stamp();
    s.data.upsert_attendance("sub-math", s.today, model::AttendanceStatus::Present, now);
    for i in 0..3 {
        let now = s.stamp();
        s.data.upsert_attendance("sub-pe", s.today.add_days(-7 * (i + 1)), model::AttendanceStatus::Absent, now);
    }
}

pub fn start() {
    let app = App::new(AppSpec::<State> {
        scenes: &[
            ("list", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Homework;
            }),
            ("list-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Homework;
            }),
            ("done", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Homework;
                s.filter = Filter::Done;
            }),
            ("new", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Homework;
                s.open_sheet(None);
            }),
            ("edit", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Homework;
                s.open_sheet(Some("h4".into()));
            }),
            ("edit-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Homework;
                s.open_sheet(Some("h4".into()));
            }),
            ("empty", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Homework;
                s.data.homework.clear();
            }),
            ("today", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Today;
                today_scene(s, 9 * 60 + 5);
            }),
            ("today-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Today;
                today_scene(s, 19 * 60);
                s.data.settings.sample_banner_dismissed = true;
                s.data.settings.student_name = "Alex".into();
            }),
            ("today-free-day", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Today;
                today_scene(s, 12 * 60);
                s.data.periods.clear();
                s.data.settings.sample_banner_dismissed = true;
                s.toast = None;
            }),
            ("today-no-data", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Today;
                let now = s.stamp();
                s.data.start_fresh(now);
            }),
            ("timetable", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Timetable;
            }),
            ("timetable-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Timetable;
            }),
            ("timetable-now", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Timetable;
                s.now_min = 11 * 60 + 20;
                s.today = Date::from_ymd(2026, 12, 17).expect("valid date");
            }),
            ("settings", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
            }),
            ("semesters", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.data = demo::two_semesters(s.today);
                s.backup_msg = Some((false, "Imported homeroom-backup-2026-03-11.json: 2 semesters · 8 subjects · 20 classes · 7 homework · 5 exams · 77 attendance marks".into()));
                s.undo = Some(("import", model::sample(s.today)));
            }),
            ("semesters-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.data = demo::two_semesters(s.today);
                s.backup_msg = Some((true, "That isn't a Homeroom backup".into()));
            }),
            ("sync-host", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.sync.host = Some(sync_net::HostInfo { code: "K7QM-3WTE".into(), addrs: vec!["192.168.1.24:8787".into()] });
                s.sync.host_conns = 1;
                s.sync.opened = true; // a scene must not open sockets or write sync.json
                s.sync.cfg.last_sync = Some(wall_ms());
            }),
            ("sync-choice-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                let mut other = s.data.clone();
                other.homework.truncate(2);
                s.sync.cfg.guest = Some(sync::GuestLink { addr: "192.168.1.24:8787".into(), id: String::new(), key: String::new() });
                s.sync.opened = true;
                s.sync.guest_up = true;
                s.sync.prompt = Some(sync::Prompt { remote: Some(other), until: i64::MAX });
            }),
            ("sync-paired", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.sync.cfg.guest = Some(sync::GuestLink { addr: "192.168.1.24:8787".into(), id: String::new(), key: String::new() });
                s.sync.opened = true;
                s.sync.guest_up = true;
                s.sync.cfg.last_sync = Some(wall_ms());
                s.sync.error = Some("Couldn't reach the other device".into());
            }),
            ("subject-new", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Attendance;
                s.open_subject_sheet(None, subjects::Then::Nothing);
            }),
            ("subject-edit-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Attendance;
                s.open_subject_sheet(Some("sub-math".into()), subjects::Then::Nothing);
            }),
            ("subject-error", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Attendance;
                s.open_subject_sheet(None, subjects::Then::Nothing);
                s.save_subject();
            }),
            ("semesters-edit", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.data = demo::two_semesters(s.today);
                s.sem_confirm_remove = true;
            }),
            ("semester-rename-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                s.data = demo::two_semesters(s.today);
                s.sem_rename = Some(rune::TextEdit::new("Semester 2"));
            }),
            ("import-confirm", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                let incoming = demo::two_semesters(s.today);
                let text = backup::export(&incoming, 1_773_223_200_000);
                s.import_pending = Some(backup_ui::PendingImport {
                    name: "homeroom-backup-2026-03-11.json".into(),
                    parsed: backup::parse(&text).expect("the demo exports a valid backup"),
                });
            }),
            ("import-confirm-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Settings;
                s.perm = Perm::NotAsked;
                let incoming = demo::two_semesters(s.today);
                let text = backup::export(&incoming, 1_773_223_200_000);
                s.import_pending = Some(backup_ui::PendingImport {
                    name: "homeroom-backup-2026-03-11.json".into(),
                    parsed: backup::parse(&text).expect("the demo exports a valid backup"),
                });
            }),
            ("exams", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Exams;
            }),
            ("exams-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Exams;
            }),
            ("exam-edit", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Exams;
                s.open_exam_sheet(Some("ex3".into()));
            }),
            ("attendance", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Attendance;
            }),
            ("attendance-dark", |s| {
                s.dark_override = Some(true);
                s.tab = Tab::Attendance;
            }),
            ("attendance-detail", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Attendance;
                s.open_attendance("sub-math");
            }),
            ("class-edit", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Timetable;
                s.open_period_sheet(Some("p2".into()), 0);
            }),
            ("timetable-empty", |s| {
                s.dark_override = Some(false);
                s.tab = Tab::Timetable;
                s.data.periods.clear();
            }),
        ],
        fonts: &[FIGTREE, FIGTREE_SEMI, FRAUNCES],
        families: ("Figtree", "Figtree"),
        poll: Some(poll),
        on_key: Some(on_key),
        // A phone ignores both; on a desktop the window opens wide enough for the sidebar and can be
        // narrowed to the phone layout.
        min_size: Some((400.0, 560.0)),
        ..AppSpec::new("Homeroom", if cfg!(target_os = "android") { (420.0, 820.0) } else { (1080.0, 760.0) }, State::default, view)
    });
    let _ = HANDLE.set(app.handle());
    os::install();
    app.run();
}

rune::android_main!(start);

#[cfg(test)]
mod tests;
