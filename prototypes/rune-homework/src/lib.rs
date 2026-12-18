//! Homeroom prototype: the homework list and its add/edit sheet in Rune.
//!
//! Mirrors `src/routes/homework.tsx`, `homework-card.tsx` and `homework-form.tsx` of the web app.
//! The logic (dates, grouping, store operations, backup import) lives in [`model`] and [`date`]
//! with no UI dependency; this file is only the view and its state.
//!
//! Desktop: `cargo run`. Android: see README.md (`rune android build`).

#![forbid(unsafe_code)]

pub mod date;
pub mod model;

use std::path::PathBuf;

use rune::tok::TextStyle;
use rune::{
    App, AppSpec, Color, Cx, El, Family, ScrollSpec, TextEdit, col, el, row, spacer, text,
    text_input,
};

use date::{Date, due_label, today_utc};
use model::{Data, Draft, Filter, Homework, Priority, Stamp, SubjectColor, sections};

// Static TTF instances cut from the app's variable WOFF2 (see ../../spikes/assets).
const FIGTREE: &[u8] = include_bytes!("../../../spikes/assets/Figtree-Regular.ttf");
const FIGTREE_SEMI: &[u8] = include_bytes!("../../../spikes/assets/Figtree-SemiBold.ttf");
const FRAUNCES: &[u8] = include_bytes!("../../../spikes/assets/Fraunces-SemiBold.ttf");

const APP_ID: &str = "com.homeroom.proto.rune";

// ---------------------------------------------------------------- state

/// The sheet's form. Kept when the sheet is dismissed (back gesture, tap outside) and reset only when
/// a different entry is opened or after save/delete, like `HomeworkFormDrawer`.
struct Form {
    /// `None` = new entry; `Some(id)` = editing.
    target: Option<String>,
    title: TextEdit,
    notes: TextEdit,
    reminder: TextEdit,
    subject_id: String,
    due: Date,
    priority: Priority,
    subject_open: bool,
    confirm_delete: bool,
    error: Option<&'static str>,
}

struct State {
    data: Data,
    today: Date,
    /// Where the data is saved; `None` in tests and headless scenes.
    path: Option<PathBuf>,
    seq: u32,
    dark_override: Option<bool>,
    filter: Filter,
    subject_filter: Option<String>,
    sheet_open: bool,
    /// The draft, and which entry it belongs to (`None` = no draft; init on next open).
    form: Option<Form>,
    toast: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let today = today_utc();
        let path = rune::dirs::AppDirs::new(APP_ID).map(|d| d.data().join("homework.json"));
        let data = path.as_deref().and_then(load).unwrap_or_else(|| model::sample(today));
        State::new(data, today, path)
    }
}

/// Own file first; else a `backup.json` (a web-app backup) next to it; else nothing (first launch).
fn load(path: &std::path::Path) -> Option<Data> {
    if let Ok(text) = std::fs::read_to_string(path) {
        return Data::from_json(&text).ok();
    }
    let backup = std::fs::read_to_string(path.with_file_name("backup.json")).ok()?;
    Data::from_backup(&backup).ok()
}

fn blank_form(target: Option<String>, data: &Data, today: Date, default_subject: Option<&str>) -> Form {
    let hw = target.as_deref().and_then(|id| data.find(id));
    Form {
        subject_id: hw
            .map(|h| h.subject_id.clone())
            .or_else(|| default_subject.map(str::to_string))
            .or_else(|| data.subjects.first().map(|s| s.id.clone()))
            .unwrap_or_default(),
        title: TextEdit::new(hw.map_or("", |h| h.title.as_str())),
        notes: TextEdit::new(hw.map_or("", |h| h.notes.as_str())),
        reminder: TextEdit::new(&hw.and_then(|h| h.reminder_days_before).map_or(String::new(), |d| d.to_string())),
        due: hw.and_then(Homework::due).unwrap_or(today),
        priority: hw.map_or(Priority::Medium, |h| h.priority),
        target,
        subject_open: false,
        confirm_delete: false,
        error: None,
    }
}

impl State {
    fn new(data: Data, today: Date, path: Option<PathBuf>) -> State {
        State {
            data,
            today,
            path,
            seq: 0,
            dark_override: None,
            filter: Filter::Open,
            subject_filter: None,
            sheet_open: false,
            form: None,
            toast: None,
        }
    }

    fn stamp(&mut self) -> Stamp {
        self.seq += 1;
        Stamp::now(self.seq)
    }

    /// Writes the data after a change. Synchronous on the UI thread: the file is a few KB.
    fn persist(&mut self) {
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

    fn open_sheet(&mut self, target: Option<String>) {
        self.toast = None;
        let keep = self.form.as_ref().is_some_and(|f| f.target == target);
        if !keep {
            let default_subject = self.subject_filter.clone();
            self.form = Some(blank_form(target, &self.data, self.today, default_subject.as_deref()));
        }
        self.sheet_open = true;
    }

    /// Dismiss without discarding the draft.
    fn close_sheet(&mut self) {
        self.sheet_open = false;
        if let Some(f) = &mut self.form {
            f.subject_open = false;
            f.confirm_delete = false;
        }
    }

    fn save(&mut self) {
        let Some(f) = &mut self.form else { return };
        let title = f.title.text.trim().to_string();
        if title.is_empty() {
            f.error = Some("Add a title");
            return;
        }
        if f.subject_id.is_empty() || self.data.subject(&f.subject_id).is_none() {
            f.error = Some("Add a subject first");
            return;
        }
        let reminder = f.reminder.text.trim();
        let draft = Draft {
            subject_id: f.subject_id.clone(),
            title,
            notes: f.notes.text.trim().to_string(),
            due_date: f.due,
            priority: f.priority,
            reminder_days_before: (!reminder.is_empty()).then(|| reminder.parse::<u32>().unwrap_or(0).min(30)),
        };
        let target = f.target.clone();
        match target {
            Some(id) => {
                self.data.update(&id, draft);
                self.toast = Some("Homework updated".into());
            }
            None => {
                let now = self.stamp();
                self.data.add(draft, now);
                self.toast = Some("Homework added".into());
            }
        }
        self.form = None;
        self.sheet_open = false;
        self.persist();
    }

    /// First press arms it ("Confirm delete"), second deletes: `ConfirmDeleteButton` in the web app.
    fn delete_pressed(&mut self) {
        let Some(f) = &mut self.form else { return };
        let Some(id) = f.target.clone() else { return };
        if !f.confirm_delete {
            f.confirm_delete = true;
            return;
        }
        let now = self.stamp();
        self.data.delete(&id, now);
        self.form = None;
        self.sheet_open = false;
        self.toast = Some("Homework deleted".into());
        self.persist();
    }

    fn toggle(&mut self, id: &str) {
        self.toast = None;
        self.data.toggle(id);
        self.persist();
    }
}

// ---------------------------------------------------------------- palette (matches src/styles.css)

struct Pal {
    bg: Color,
    surface: Color,
    elevated: Color,
    fg: Color,
    muted: Color,
    subtle: Color,
    border: Color,
    primary: Color,
    primary_fg: Color,
    danger: Color,
    warn: Color,
    dark: bool,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: Color::srgb(0x14110d),
            surface: Color::srgb(0x1a1611),
            elevated: Color::srgb(0x1e1a14),
            fg: Color::srgb(0xece4d3),
            muted: Color::srgb(0xada191),
            subtle: Color::srgb(0x8a7f70),
            border: Color::srgb(0x3a3325),
            primary: Color::srgb(0x93b5a6),
            primary_fg: Color::srgb(0x131c17),
            danger: Color::srgb(0xcf8779),
            warn: Color::srgb(0xd1a85c),
            dark,
        }
    } else {
        Pal {
            bg: Color::srgb(0xf3efe6),
            surface: Color::srgb(0xebe6da),
            elevated: Color::srgb(0xfaf8f3),
            fg: Color::srgb(0x1a1714),
            muted: Color::srgb(0x6b645c),
            subtle: Color::srgb(0x857d72),
            border: Color::srgb(0xd9d1c3),
            primary: Color::srgb(0x2c3d38),
            primary_fg: Color::srgb(0xf3efe6),
            danger: Color::srgb(0x8f3d32),
            warn: Color::srgb(0x8a6420),
            dark,
        }
    }
}

fn subject_color(c: SubjectColor, dark: bool) -> Color {
    use SubjectColor::*;
    let (l, d) = match c {
        Pine => (0x3d5a45, 0x6da585),
        Slate => (0x4a5a68, 0x8299ad),
        Clay => (0x7a5347, 0xc08a78),
        Ink => (0x3a3a48, 0xa2a8bd),
        Olive => (0x5c5a38, 0xaaa66b),
        Dusk => (0x4a4558, 0x9c90c2),
        Sea => (0x3a5558, 0x71a8ab),
        Wine => (0x6a3a44, 0xc2808d),
    };
    Color::srgb(if dark { d } else { l })
}

fn body() -> TextStyle {
    TextStyle::new(15.0, 400.0)
}
fn small() -> TextStyle {
    TextStyle::new(13.0, 400.0)
}
fn label_style() -> TextStyle {
    TextStyle { family: Family::Named("Figtree SemiBold"), ..TextStyle::new(13.0, 400.0) }
}
fn medium(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Figtree SemiBold"), ..TextStyle::new(size, 400.0) }
}
fn heading(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Fraunces"), ..TextStyle::new(size, 400.0) }
}

// ---------------------------------------------------------------- small widgets

fn button(key: String, caption: &str, filled: bool, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(caption.to_string())
        .focusable(true)
        .h(44.0)
        .grow(1.0)
        .radius(12.0)
        .center()
        .fill(if filled { p.primary } else { Color::TRANSPARENT })
        .border(if filled { 0.0 } else { 1.0 }, p.border)
        .child(text(caption.to_string()).font(label_style()).color(if filled { p.primary_fg } else { p.fg }))
}

fn chip(key: String, caption: &str, on: bool, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(caption.to_string())
        .focusable(true)
        .h(36.0)
        .px(14.0)
        .radius(18.0)
        .center()
        .fill(if on { p.primary } else { p.surface })
        .child(text(caption.to_string()).font(small()).color(if on { p.primary_fg } else { p.fg }))
}

fn badge(caption: String, tone: Color) -> El {
    el().px(8.0)
        .h(22.0)
        .radius(11.0)
        .center()
        .fill(tone.alpha(0.16))
        .child(text(caption).font(TextStyle::new(12.0, 400.0)).color(tone))
}

fn field_label(s: &'static str, p: &Pal) -> El {
    text(s).font(label_style()).color(p.muted)
}

/// A bordered box around a text input (the box owns the height; see the spike README).
fn field_frame(input: El, tall: bool, p: &Pal) -> El {
    let b = el().w_full().px(12.0).radius(12.0).fill(p.bg).border(1.0, p.border).focus_border(p.primary);
    let b = if tall { b.min_h(110.0).py(10.0) } else { b.h(44.0).center_y() };
    b.child(input.color(p.fg).w_full())
}

fn priority_tone(pr: Priority, p: &Pal) -> Color {
    match pr {
        Priority::Low => p.muted,
        Priority::Medium => p.warn,
        Priority::High => p.danger,
    }
}

// ---------------------------------------------------------------- list

fn card(h: &Homework, s: &State, p: &Pal) -> El {
    let subject = s.data.subject(&h.subject_id);
    let overdue = !h.done && h.due().is_some_and(|d| d < s.today);
    let tone = if overdue { p.danger } else { priority_tone(h.priority, p) };
    let due_text = h.due().map_or_else(|| h.due_date.clone(), |d| due_label(d, s.today));

    let id = h.id.clone();
    let check = el()
        .key(format!("check-{}", h.id))
        .role("checkbox")
        .label(if h.done { "Mark as not done" } else { "Mark as done" })
        .checked(h.done)
        .focusable(true)
        .size(44.0, 44.0)
        .center()
        .child(
            el().size(24.0, 24.0)
                .radius(6.0)
                .center()
                .fill(if h.done { p.primary } else { p.elevated })
                .border(if h.done { 0.0 } else { 1.5 }, p.border)
                .child(text(if h.done { "✓" } else { "" }).font(medium(14.0)).color(p.primary_fg)),
        )
        .on_press(move |s: &mut State| s.toggle(&id));

    let mut meta = row().gap(8.0).center_y().flex_wrap();
    if let Some(sub) = subject {
        meta = meta.child(
            row()
                .gap(6.0)
                .center_y()
                .child(el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)))
                .child(text(sub.name.clone()).font(medium(13.0)).color(p.fg)),
        );
    }
    meta = meta.child(badge(due_text, tone));

    let mut title = text(h.title.clone()).font(medium(16.0)).color(if h.done { p.muted } else { p.fg }).wrap();
    if h.done {
        title = title.strike(0, h.title.len(), Some(p.muted));
    }
    let mut details = col().gap(4.0).grow(1.0).shrink().min_w(0.0).py(10.0).child(title).child(meta);
    if !h.notes.is_empty() {
        details = details.child(text(h.notes.clone()).font(small()).color(p.muted).wrap().max_lines(2));
    }
    let id = h.id.clone();
    let details = details
        .key(format!("open-{}", h.id))
        .role("button")
        .label(format!("Open {}", h.title))
        .focusable(true)
        .on_press(move |s: &mut State| s.open_sheet(Some(id.clone())));

    row()
        .key(format!("card-{}", h.id))
        .w_full()
        .gap(2.0)
        .pl(2.0)
        .pr(12.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(check)
        .child(details)
}

fn list(s: &State, p: &Pal) -> El {
    let secs = sections(&s.data, s.filter, s.subject_filter.as_deref(), s.today);
    let mut c = col()
        .key("list")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .gap(20.0)
        .pb(96.0);
    if secs.is_empty() {
        let (title, body_text) = if s.filter == Filter::Done {
            ("Nothing completed yet", "Tick a task off and it lands here.")
        } else {
            ("No homework", "Capture an assignment the moment it’s set.")
        };
        let mut empty = col()
            .key("empty")
            .w_full()
            .gap(8.0)
            .py(40.0)
            .items_center()
            .child(text(title).font(heading(22.0)).color(p.fg))
            .child(text(body_text).font(body()).color(p.muted));
        if s.filter == Filter::Open {
            empty = empty.child(el().h(8.0)).child(
                button("empty-add".into(), "Add homework", true, p)
                    .grow(0.0)
                    .px(20.0)
                    .on_press(|s: &mut State| s.open_sheet(None)),
            );
        }
        return c.child(empty);
    }
    for (section, items) in secs {
        let mut group = col().gap(8.0).w_full().child(
            row()
                .gap(8.0)
                .child(text(section.title().to_uppercase()).font(label_style()).color(p.subtle))
                .child(text(items.len().to_string()).font(label_style()).color(p.subtle)),
        );
        for h in items {
            group = group.child(card(h, s, p));
        }
        c = c.child(group);
    }
    c
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.dark_override.unwrap_or_else(|| cx.system_dark());
    let p = pal(dark);
    let [top, right, bottom, left] = cx.safe_area();

    let add = el()
        .key("add")
        .role("button")
        .label("Add homework")
        .focusable(true)
        .size(44.0, 44.0)
        .radius(22.0)
        .center()
        .fill(p.primary)
        .child(text("+").font(medium(26.0)).color(p.primary_fg))
        .on_press(|s: &mut State| s.open_sheet(None));

    let header = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            col()
                .gap(2.0)
                .child(text("Homework").font(heading(32.0)).color(p.fg))
                .child(text(format!("{} open", s.data.open_count())).font(body()).color(p.muted)),
        )
        .child(spacer())
        .child(add);

    let mut tabs = row().w_full().gap(4.0).px(4.0).py(4.0).radius(12.0).fill(p.surface);
    for (f, name) in [(Filter::Open, "Open"), (Filter::All, "All"), (Filter::Done, "Done")] {
        let on = s.filter == f;
        tabs = tabs.child(
            el().key(format!("tab-{name}"))
                .role("tab")
                .label(name)
                .focusable(true)
                .grow(1.0)
                .h(36.0)
                .radius(8.0)
                .center()
                .fill(if on { p.elevated } else { Color::TRANSPARENT })
                .child(text(name).font(label_style()).color(if on { p.fg } else { p.muted }))
                .on_press(move |s: &mut State| {
                    s.toast = None;
                    s.filter = f;
                }),
        );
    }

    let mut chips = row().w_full().gap(8.0).flex_wrap();
    if s.data.subjects.len() > 1 {
        chips = chips.child(
            chip("sub-all".into(), "All subjects", s.subject_filter.is_none(), &p)
                .on_press(|s: &mut State| s.subject_filter = None),
        );
        for sub in &s.data.subjects {
            let id = sub.id.clone();
            chips = chips.child(
                chip(format!("sub-{}", sub.id), &sub.name, s.subject_filter.as_deref() == Some(sub.id.as_str()), &p)
                    .on_press(move |s: &mut State| s.subject_filter = Some(id.clone())),
            );
        }
    }

    let page = col()
        .key("page")
        .w_full()
        .h_full()
        .pt(20.0 + top)
        .pr(20.0 + right)
        .pb(bottom)
        .pl(20.0 + left)
        .gap(16.0)
        .fill(p.bg)
        .child(header)
        .child(tabs)
        .child(chips)
        .child(list(s, &p));

    let mut root = el().key("root").w_full().h_full().fill(p.bg).child(page);
    if s.sheet_open {
        if let Some(f) = &s.form {
            root = root.child(sheet(s, f, cx, &p));
        }
    }
    if let Some(msg) = &s.toast {
        let inset = bottom.max(cx.keyboard_inset());
        root = root.child(
            el().key("toast")
                .role("status")
                .label(msg.clone())
                .pin(None, Some(16.0 + right), Some(16.0 + inset), Some(16.0 + left))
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

// ---------------------------------------------------------------- sheet

fn sheet(s: &State, f: &Form, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    // Footer rides above the keyboard (Rune keeps keyboard and system-bar insets separate).
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let editing = f.target.is_some();

    let mut title = col().gap(4.0).w_full().child(field_frame(
        text_input(&f.title, body())
            .key("title")
            .label("Title")
            .placeholder("Essay, worksheet, lab write-up", p.muted)
            .single_line()
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").title),
        false,
        p,
    ));
    if let Some(err) = f.error {
        title = title.child(text(err).font(small()).color(p.danger));
    }

    // Subject select: a row that expands into an inline list.
    let current = s.data.subject(&f.subject_id);
    let mut subject = col().gap(4.0).w_full().child(
        row()
            .key("subject")
            .role("button")
            .label("Subject")
            .focusable(true)
            .w_full()
            .h(44.0)
            .px(12.0)
            .gap(8.0)
            .center_y()
            .radius(12.0)
            .fill(p.bg)
            .border(1.0, p.border)
            .child(match current {
                Some(sub) => el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)),
                None => el().size(8.0, 8.0),
            })
            .child(text(current.map_or("No subjects yet", |c| c.name.as_str()).to_string()).font(body()).color(p.fg))
            .child(spacer())
            .child(text("▾").font(body()).color(p.muted))
            .on_press(|s: &mut State| {
                if let Some(f) = &mut s.form {
                    f.subject_open = !f.subject_open;
                }
            }),
    );
    if f.subject_open {
        for sub in &s.data.subjects {
            let id = sub.id.clone();
            subject = subject.child(
                row()
                    .key(format!("subject-{}", sub.id))
                    .role("button")
                    .label(sub.name.clone())
                    .focusable(true)
                    .w_full()
                    .h(40.0)
                    .px(12.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(if sub.id == f.subject_id { p.bg } else { Color::TRANSPARENT })
                    .child(el().size(8.0, 8.0).radius(4.0).fill(subject_color(sub.color, p.dark)))
                    .child(text(sub.name.clone()).font(body()).color(p.fg))
                    .on_press(move |s: &mut State| {
                        if let Some(f) = &mut s.form {
                            f.subject_id = id.clone();
                            f.subject_open = false;
                            f.error = None;
                        }
                    }),
            );
        }
    }

    // Due date: step by day, or jump.
    let step = |key: &'static str, caption: &'static str, delta: i64| {
        el().key(key)
            .role("button")
            .label(if delta < 0 { "Previous day" } else { "Next day" })
            .focusable(true)
            .size(44.0, 44.0)
            .radius(12.0)
            .center()
            .fill(p.bg)
            .border(1.0, p.border)
            .child(text(caption).font(medium(18.0)).color(p.fg))
            .on_press(move |s: &mut State| {
                if let Some(f) = &mut s.form {
                    f.due = f.due.add_days(delta);
                }
            })
    };
    let today = s.today;
    let jump = |key: &'static str, caption: &'static str, offset: i64| {
        chip(key.into(), caption, false, p).on_press(move |s: &mut State| {
            let t = s.today;
            if let Some(f) = &mut s.form {
                f.due = t.add_days(offset);
            }
        })
    };
    let due = col()
        .gap(8.0)
        .w_full()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(step("due-prev", "‹", -1))
                .child(
                    el().key("due")
                        .role("status")
                        .label("Due date")
                        .grow(1.0)
                        .h(44.0)
                        .center()
                        .child(text(f.due.long()).font(body()).color(p.fg)),
                )
                .child(step("due-next", "›", 1)),
        )
        .child(
            row()
                .gap(8.0)
                .child(jump("due-today", "Today", 0))
                .child(jump("due-tomorrow", "Tomorrow", 1))
                .child(jump("due-week", "Next week", 7)),
        )
        .child(text(due_label(f.due, today)).font(small()).color(p.muted));

    let mut prio = row().w_full().gap(8.0);
    for (i, (pr, name)) in [(Priority::Low, "Low"), (Priority::Medium, "Medium"), (Priority::High, "High")]
        .into_iter()
        .enumerate()
    {
        let on = f.priority == pr;
        prio = prio.child(
            el().key(format!("prio-{i}"))
                .role("button")
                .label(name)
                .focusable(true)
                .grow(1.0)
                .h(44.0)
                .radius(12.0)
                .center()
                .fill(if on { p.primary } else { p.bg })
                .border(1.0, p.border)
                .child(text(name).font(body()).color(if on { p.primary_fg } else { p.fg }))
                .on_press(move |s: &mut State| {
                    if let Some(f) = &mut s.form {
                        f.priority = pr;
                    }
                }),
        );
    }

    let notes = field_frame(
        text_input(&f.notes, body())
            .key("notes")
            .label("Notes")
            .placeholder("Pages, questions, reminders", p.muted)
            .return_inserts_newline(true)
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").notes),
        true,
        p,
    );

    let reminder = field_frame(
        text_input(&f.reminder, body())
            .key("reminder")
            .label("Remind me, days before")
            .placeholder("Off", p.muted)
            .single_line()
            .input_mode(rune::InputMode::Numeric)
            .on_edit(|s: &mut State| &mut s.form.as_mut().expect("form while the sheet is open").reminder),
        false,
        p,
    );

    let mut body_col = col()
        .key("sheet-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .pb(24.0)
        .gap(8.0)
        .child(field_label("Title", p))
        .child(title)
        .child(field_label("Subject", p))
        .child(subject)
        .child(field_label("Due", p))
        .child(due)
        .child(field_label("Priority", p))
        .child(prio)
        .child(field_label("Notes", p))
        .child(notes)
        .child(field_label("Remind me (days before, blank = off)", p))
        .child(reminder);
    if editing {
        let armed = f.confirm_delete;
        body_col = body_col.child(el().h(8.0)).child(
            el().key("delete")
                .role("button")
                .label(if armed { "Confirm delete" } else { "Delete" })
                .focusable(true)
                .w_full()
                .h(48.0)
                .radius(12.0)
                .center()
                .border(1.0, p.danger)
                .fill(if armed { p.danger } else { Color::TRANSPARENT })
                .child(
                    text(if armed { "Confirm delete" } else { "Delete" })
                        .font(label_style())
                        .color(if armed { p.bg } else { p.danger }),
                )
                .on_press(|s: &mut State| s.delete_pressed()),
        );
    }

    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("cancel".into(), "Cancel", false, p).on_press(|s: &mut State| s.close_sheet()))
        .child(
            button("save".into(), if editing { "Save" } else { "Add homework" }, true, p)
                .on_press(|s: &mut State| s.save()),
        );

    let panel = col()
        .key("sheet")
        .role("dialog")
        .label(if editing { "Edit homework" } else { "New homework" })
        .w_full()
        .h(win_h * 0.85)
        .pb(bottom_pad)
        .fill(p.elevated)
        .radius(24.0)
        .child(
            el().w_full()
                .h(56.0)
                .px(20.0)
                .center_y()
                .child(text(if editing { "Edit homework" } else { "New homework" }).font(heading(22.0)).color(p.fg)),
        )
        .child(body_col)
        .child(footer)
        // Absorb taps on non-interactive parts of the panel so they don't reach the backdrop.
        .on_press(|_s: &mut State| {})
        .on_escape(|s: &mut State, _tx| s.close_sheet());

    el().key("backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_sheet())
        .child(el().key("sheet-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}

// ---------------------------------------------------------------- entry

pub fn start() {
    App::new(AppSpec::<State> {
        scenes: &[
            ("list", |s| s.dark_override = Some(false)),
            ("list-dark", |s| s.dark_override = Some(true)),
            ("done", |s| {
                s.dark_override = Some(false);
                s.filter = Filter::Done;
            }),
            ("new", |s| {
                s.dark_override = Some(false);
                s.open_sheet(None);
            }),
            ("edit", |s| {
                s.dark_override = Some(false);
                s.open_sheet(Some("h4".into()));
            }),
            ("edit-dark", |s| {
                s.dark_override = Some(true);
                s.open_sheet(Some("h4".into()));
            }),
            ("empty", |s| {
                s.dark_override = Some(false);
                s.data.homework.clear();
            }),
        ],
        fonts: &[FIGTREE, FIGTREE_SEMI, FRAUNCES],
        families: ("Figtree", "Figtree"),
        ..AppSpec::new("Homeroom (Rune prototype)", (420.0, 820.0), State::default, view)
    })
    .run();
}

rune::android_main!(start);

#[cfg(test)]
mod tests;
