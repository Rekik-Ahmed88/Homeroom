//! Homeroom toolkit spike: Rune. Same screen as ../../SPEC.md.
//!
//! Desktop: `cargo run`. Android: see README.md (`rune android build`).
//! Written against Rune `dev` @ the rev pinned in Cargo.toml; Rune is pre-release.

#![forbid(unsafe_code)]

use std::time::Duration;

use rune::tok::TextStyle;
use rune::{
    App, AppSpec, Color, Cx, El, Family, ScrollSpec, TextEdit, col, el, row, spacer, text,
    text_input,
};

// Static TTF instances cut from the app's variable WOFF2 (see ../assets).
const FIGTREE: &[u8] = include_bytes!("../../assets/Figtree-Regular.ttf");
const FIGTREE_SEMI: &[u8] = include_bytes!("../../assets/Figtree-SemiBold.ttf");
const FRAUNCES: &[u8] = include_bytes!("../../assets/Fraunces-SemiBold.ttf");

const SUBJECTS: [&str; 4] = ["Mathematics", "Physics", "Literature", "History"];
const DAYS: [&str; 7] =
    ["Today", "Tomorrow", "In 2 days", "In 3 days", "In 4 days", "In 5 days", "Next week"];
const PRIOS: [&str; 3] = ["Low", "Med", "High"];

struct State {
    /// `None` = follow the system; the toggle sets an explicit choice.
    dark_override: Option<bool>,
    sheet_open: bool,
    title: TextEdit,
    subject: usize,
    subject_open: bool,
    due: usize,
    due_open: bool,
    remind: bool,
    prio: usize,
    notes: TextEdit,
    room: TextEdit,
    holding: bool,
    status: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            dark_override: None,
            sheet_open: false,
            title: TextEdit::new(""),
            subject: 0,
            subject_open: false,
            due: 0,
            due_open: false,
            remind: true,
            prio: 1,
            notes: TextEdit::new(""),
            room: TextEdit::new(""),
            holding: false,
            status: "Nothing saved yet".into(),
        }
    }
}

impl State {
    fn save(&mut self) {
        self.status = format!(
            "Saved: {} · {} · due {} · remind={} · {} · notes={}ch · room {}",
            self.title.text,
            SUBJECTS[self.subject],
            DAYS[self.due],
            self.remind,
            PRIOS[self.prio],
            self.notes.text.chars().count(),
            self.room.text,
        );
        self.close_sheet();
    }
    fn close_sheet(&mut self) {
        self.sheet_open = false;
        self.subject_open = false;
        self.due_open = false;
        self.holding = false;
    }
}

// ---- palette (SPEC.md; matches src/styles.css)
struct Pal {
    bg: Color,
    elevated: Color,
    fg: Color,
    muted: Color,
    border: Color,
    primary: Color,
    primary_fg: Color,
    danger: Color,
}

fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: Color::srgb(0x14110d),
            elevated: Color::srgb(0x1e1a14),
            fg: Color::srgb(0xece4d3),
            muted: Color::srgb(0xada191),
            border: Color::srgb(0x3a3325),
            primary: Color::srgb(0x93b5a6),
            primary_fg: Color::srgb(0x131c17),
            danger: Color::srgb(0xcf8779),
        }
    } else {
        Pal {
            bg: Color::srgb(0xf3efe6),
            elevated: Color::srgb(0xfaf8f3),
            fg: Color::srgb(0x1a1714),
            muted: Color::srgb(0x6b645c),
            border: Color::srgb(0xd9d1c3),
            primary: Color::srgb(0x2c3d38),
            primary_fg: Color::srgb(0xf3efe6),
            danger: Color::srgb(0x8f3d32),
        }
    }
}

fn body() -> TextStyle {
    TextStyle::new(15.0, 400.0)
}
fn label_style() -> TextStyle {
    TextStyle { family: Family::Named("Figtree SemiBold"), ..TextStyle::new(13.0, 400.0) }
}
fn heading(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Fraunces"), ..TextStyle::new(size, 400.0) }
}

fn label(s: &'static str, p: &Pal) -> El {
    text(s).font(label_style()).color(p.muted)
}

fn button(key: &'static str, caption: &'static str, filled: bool, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(caption)
        .focusable(true)
        .h(44.0)
        .grow(1.0)
        .radius(12.0)
        .center()
        .fill(if filled { p.primary } else { Color::TRANSPARENT })
        .border(if filled { 0.0 } else { 1.0 }, p.border)
        .child(
            text(caption)
                .font(label_style())
                .color(if filled { p.primary_fg } else { p.fg }),
        )
}

fn switch(key: &'static str, name: &'static str, on: bool, p: &Pal) -> El {
    let knob = el()
        .size(22.0, 22.0)
        .radius(11.0)
        .fill(Color::WHITE)
        .absolute(if on { 24.0 } else { 3.0 }, 3.0);
    el().key(key)
        .role("switch")
        .label(name)
        .checked(on)
        .focusable(true)
        .size(50.0, 28.0)
        .radius(14.0)
        .fill(if on { p.primary } else { p.border })
        .child(knob)
}

fn field_frame(f: El, p: &Pal) -> El {
    f.color(p.fg)
        .w_full()
        .px(12.0)
        .radius(12.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .focus_border(p.primary)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.dark_override.unwrap_or_else(|| cx.system_dark());
    let p = pal(dark);
    let [top, right, bottom, left] = cx.safe_area();

    let page = col()
        .key("page")
        .w_full()
        .h_full()
        .pt(24.0 + top)
        .pr(24.0 + right)
        .pb(24.0 + bottom)
        .pl(24.0 + left)
        .gap(16.0)
        .fill(p.bg)
        .child(text("Homeroom spike").font(heading(32.0)).color(p.fg))
        .child(text(if dark { "Rune · dark" } else { "Rune · light" }).font(body()).color(p.muted))
        .child(
            row()
                .gap(12.0)
                .child(text("Dark mode").font(body()).color(p.fg))
                .child(switch("dark-switch", "Dark mode", dark, &p).on_press(
                    move |s: &mut State| s.dark_override = Some(!dark),
                )),
        )
        .child(
            button("new-hw", "New homework", true, &p)
                .on_press(|s: &mut State| s.sheet_open = true),
        )
        .child(text(s.status.clone()).font(body()).color(p.fg));

    let mut root = el().key("root").w_full().h_full().fill(p.bg).child(page);
    if s.sheet_open {
        root = root.child(sheet(s, cx, &p));
    }
    root
}

fn sheet(s: &State, cx: &mut Cx<State>, p: &Pal) -> El {
    let (_, win_h) = cx.window_size();
    let [_, _, safe_bottom, _] = cx.safe_area();
    // Rune keeps the keyboard separate from the system bars; pad the sheet by whichever
    // is larger so the footer rides above the keyboard (ANDROID.md, "Insets and Back").
    let bottom_pad = safe_bottom.max(cx.keyboard_inset());
    let sheet_h = win_h * 0.8;

    let title = field_frame(
        text_input(&s.title, body())
            .key("title")
            .label("Title")
            .placeholder("e.g. Chapter 4 exercises", p.muted)
            .single_line()
            .h(44.0)
            .on_edit(|s: &mut State| &mut s.title),
        p,
    );

    let subject = {
        let mut c = col().gap(4.0).w_full().child(
            row()
                .key("subject")
                .role("button")
                .label("Subject")
                .focusable(true)
                .w_full()
                .h(44.0)
                .px(12.0)
                .radius(12.0)
                .fill(p.bg)
                .border(1.0, p.border)
                .child(text(SUBJECTS[s.subject]).font(body()).color(p.fg))
                .child(spacer())
                .child(text("▾").font(body()).color(p.muted))
                .on_press(|s: &mut State| s.subject_open = !s.subject_open),
        );
        if s.subject_open {
            for (i, name) in SUBJECTS.iter().enumerate() {
                c = c.child(
                    row()
                        .key(format!("subject-{i}"))
                        .role("button")
                        .label(*name)
                        .focusable(true)
                        .w_full()
                        .h(40.0)
                        .px(12.0)
                        .radius(8.0)
                        .fill(if i == s.subject { p.bg } else { Color::TRANSPARENT })
                        .child(text(*name).font(body()).color(p.fg))
                        .on_press(move |s: &mut State| {
                            s.subject = i;
                            s.subject_open = false;
                        }),
                );
            }
        }
        c
    };

    let due = {
        let mut c = col().gap(4.0).w_full().child(
            row()
                .key("due")
                .role("button")
                .label("Due date")
                .focusable(true)
                .w_full()
                .h(44.0)
                .px(12.0)
                .radius(12.0)
                .fill(p.bg)
                .border(1.0, p.border)
                .child(text(DAYS[s.due]).font(body()).color(p.fg))
                .on_press(|s: &mut State| s.due_open = !s.due_open),
        );
        if s.due_open {
            for (i, name) in DAYS.iter().enumerate() {
                c = c.child(
                    row()
                        .key(format!("due-{i}"))
                        .role("button")
                        .label(*name)
                        .focusable(true)
                        .w_full()
                        .h(40.0)
                        .px(12.0)
                        .radius(8.0)
                        .fill(if i == s.due { p.bg } else { Color::TRANSPARENT })
                        .child(text(*name).font(body()).color(p.fg))
                        .on_press(move |s: &mut State| {
                            s.due = i;
                            s.due_open = false;
                        }),
                );
            }
        }
        c
    };

    let remind = row()
        .w_full()
        .h(48.0)
        .gap(12.0)
        .child(text("Remind me").font(body()).color(p.fg))
        .child(spacer())
        .child(
            switch("remind", "Remind me", s.remind, p)
                .on_press(|s: &mut State| s.remind = !s.remind),
        );

    let mut prio = row().w_full().gap(8.0);
    for (i, name) in PRIOS.iter().enumerate() {
        let on = s.prio == i;
        prio = prio.child(
            el().key(format!("prio-{i}"))
                .role("button")
                .label(*name)
                .focusable(true)
                .grow(1.0)
                .h(44.0)
                .radius(12.0)
                .center()
                .fill(if on { p.primary } else { p.bg })
                .border(1.0, p.border)
                .child(text(*name).font(body()).color(if on { p.primary_fg } else { p.fg }))
                .on_press(move |s: &mut State| s.prio = i),
        );
    }

    // Multi-line by default in Rune; Return inserts a newline for an editor.
    let notes = field_frame(
        text_input(&s.notes, body())
            .key("notes")
            .label("Notes")
            .placeholder("Anything to remember", p.muted)
            .return_inserts_newline(true)
            .min_h(120.0)
            .py(10.0)
            .on_edit(|s: &mut State| &mut s.notes),
        p,
    );

    // Hold-to-delete: Rune's long-press with an 800 ms threshold. (No progress-fill animation
    // in this spike; the label changes while the press is held.)
    let hold = el()
        .key("hold")
        .role("button")
        .label("Hold to delete")
        .focusable(true)
        .w_full()
        .h(48.0)
        .radius(12.0)
        .center()
        .border(1.0, p.danger)
        .fill(if s.holding { p.danger.alpha(0.25) } else { Color::TRANSPARENT })
        .long_press_delay(Duration::from_millis(800))
        .on_pressing_change(|s: &mut State, pressing, _tx| s.holding = pressing)
        .on_long_press(|s: &mut State, _p, _tx| {
            s.status = "Deleted (hold completed)".into();
            s.close_sheet();
        })
        .child(
            text(if s.holding { "Keep holding…" } else { "Hold to delete" })
                .font(label_style())
                .color(p.danger),
        );

    // Last field, at the very bottom of the scrollable content (spec check #1).
    let room = field_frame(
        text_input(&s.room, body())
            .key("room")
            .label("Room")
            .placeholder("e.g. B204", p.muted)
            .single_line()
            .h(44.0)
            .on_edit(|s: &mut State| &mut s.room),
        p,
    );

    let body_col = col()
        .key("sheet-scroll")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .px(20.0)
        .pb(24.0)
        .gap(8.0)
        .child(label("Title", p))
        .child(title)
        .child(label("Subject", p))
        .child(subject)
        .child(label("Due date", p))
        .child(due)
        .child(remind)
        .child(label("Priority", p))
        .child(prio)
        .child(label("Notes", p))
        .child(notes)
        .child(label("Danger zone", p))
        .child(hold)
        .child(label("Room", p))
        .child(room);

    let footer = row()
        .w_full()
        .h(72.0)
        .px(20.0)
        .gap(12.0)
        .center()
        .child(button("cancel", "Cancel", false, p).on_press(|s: &mut State| s.close_sheet()))
        .child(button("save", "Save", true, p).on_press(|s: &mut State| s.save()));

    let panel = col()
        .key("sheet")
        .role("dialog")
        .label("New homework")
        .w_full()
        .h(sheet_h)
        .pb(bottom_pad)
        .fill(p.elevated)
        .radius(24.0)
        .child(
            el().w_full()
                .h(56.0)
                .px(20.0)
                .center_y()
                .child(text("New homework").font(heading(22.0)).color(p.fg)),
        )
        .child(body_col)
        .child(footer)
        .on_escape(|s: &mut State, _tx| s.close_sheet());

    el().key("backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
        .on_press(|s: &mut State| s.close_sheet())
        .child(el().key("sheet-slot").pin(Some(0.0), None, Some(0.0), Some(0.0)).child(panel))
}

pub fn start() {
    App::new(AppSpec::<State> {
        fonts: &[FIGTREE, FIGTREE_SEMI, FRAUNCES],
        families: ("Figtree", "Figtree"),
        ..AppSpec::new("Homeroom spike (Rune)", (420.0, 820.0), State::default, view)
    })
    .run();
}

rune::android_main!(start);
