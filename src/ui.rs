//! Palette (matches src/styles.css) and small widgets shared by the screens.

use rune::tok::TextStyle;
use rune::{Color, Cursor, Drag, Edge, El, Family, Phase, Spring, SpringPair, Transition, col, el, row, spacer, text};

use crate::State;
use crate::model::{Data, Priority, SubjectColor};

// ---------------------------------------------------------------- palette (matches src/styles.css)

pub(crate) struct Pal {
    pub(crate) bg: Color,
    pub(crate) surface: Color,
    pub(crate) elevated: Color,
    pub(crate) fg: Color,
    pub(crate) muted: Color,
    pub(crate) subtle: Color,
    pub(crate) border: Color,
    pub(crate) primary: Color,
    pub(crate) primary_fg: Color,
    pub(crate) danger: Color,
    pub(crate) warn: Color,
    pub(crate) success: Color,
    pub(crate) dark: bool,
    /// How far the bottom of a scrolling screen must stay clear of the floating tab bar.
    pub(crate) clear: f32,
    /// A wide window (desktop): sidebar instead of the floating bar, centred column, dialogs instead of sheets.
    pub(crate) wide: bool,
    /// Left and right padding of a screen: 20 on a phone, whatever centres the column on a wide window.
    pub(crate) gutter: f32,
}

pub(crate) fn pal(dark: bool) -> Pal {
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
            success: Color::srgb(0x8fb598),
            dark,
            clear: 0.0,
            wide: false,
            gutter: 20.0,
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
            success: Color::srgb(0x3d5a45),
            dark,
            clear: 0.0,
            wide: false,
            gutter: 20.0,
        }
    }
}

pub(crate) fn subject_color(c: SubjectColor, dark: bool) -> Color {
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

pub(crate) fn body() -> TextStyle {
    TextStyle::new(15.0, 400.0)
}
pub(crate) fn small() -> TextStyle {
    TextStyle::new(13.0, 400.0)
}
pub(crate) fn label_style() -> TextStyle {
    TextStyle { family: Family::Named("Figtree SemiBold"), ..TextStyle::new(13.0, 400.0) }
}
pub(crate) fn medium(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Figtree SemiBold"), ..TextStyle::new(size, 400.0) }
}
pub(crate) fn heading(size: f32) -> TextStyle {
    TextStyle { family: Family::Named("Fraunces"), ..TextStyle::new(size, 400.0) }
}

// ---------------------------------------------------------------- motion

/// The web's `animate-rise`: fade in while moving up 10 px over 0.45 s, held back by
/// `riseDelay(index, step_ms)` (45 ms a step, at most six steps). Only the entrance animates; an
/// element that is removed is gone at once, like a page change on the web.
pub(crate) fn rise(e: El, index: usize, step_ms: f32) -> El {
    let enter = Transition::offset(0.0, 10.0)
        .combined(Transition::opacity())
        .springs(SpringPair::new(Spring::new(0.3, 0.0), Spring::NONE));
    e.transition(enter).enter_delay(index.min(6) as f32 * step_ms / 1000.0)
}

/// `animate-rise` with the default 30 ms step.
pub(crate) fn rise_at(e: El, index: usize) -> El {
    rise(e, index, 30.0)
}

// ---------------------------------------------------------------- bottom sheets

/// How far (points) a sheet must be pulled down, or how fast (points/s) flicked, to be dismissed.
const SHEET_DISMISS_DISTANCE: f32 = 110.0;
const SHEET_DISMISS_VELOCITY: f32 = 700.0;

/// Everything a bottom sheet needs from its screen: the scrim, the slide-up/slide-down motion and
/// the swipe-down-to-dismiss gesture. `panel` is the sheet itself; `dy` is how far the user has
/// pulled it down right now (kept in state by `set_dy`); `close` is the same close function Back
/// and the Cancel button use, so every way out slides the sheet down.
pub(crate) fn sheet_shell(
    p: &Pal,
    (backdrop_key, slot_key): (&str, &str),
    panel: El,
    dy: f32,
    win_h: f32,
    close: fn(&mut State),
    set_dy: fn(&mut State, f32),
) -> El {
    // The scrim fades with the sheet: the further it is pulled down, the lighter it gets.
    let fade = Transition::opacity().springs(SpringPair::new(Spring::new(0.32, 0.0), Spring::new(0.32, 0.0)));
    if p.wide {
        // A centred dialog on a wide window: no pulling it down, a click outside closes it.
        let _ = slot_key;
        let panel = panel.w(DIALOG_W).h((win_h * 0.85).min(DIALOG_MAX_H)).radius(20.0).on_press(|_s: &mut State| {});
        return el()
            .key(backdrop_key.to_string())
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 })
            .center()
            .transition(fade)
            .on_press(move |s: &mut State| close(s))
            .child(panel);
    }
    let scrim = 0.45 * (1.0 - (dy / (win_h * 0.85)).clamp(0.0, 1.0));
    let slide = Transition::move_edge(Edge::Bottom)
        .fade_last(0.01)
        .springs(SpringPair::new(Spring::new(0.32, 0.0), Spring::new(0.32, 0.0)));
    let panel = panel
        .claims_drag_axis(false)
        .on_drag(move |s: &mut State, d: &mut Drag, tx| match d.phase {
            Phase::Down => {}
            Phase::Move => set_dy(s, d.dy.max(0.0)),
            Phase::Up => {
                let dismiss = !d.cancelled() && (d.dy > SHEET_DISMISS_DISTANCE || d.velocity[1] > SHEET_DISMISS_VELOCITY);
                if dismiss {
                    // Keep the pulled-down position; the exit carries on from there.
                    close(s);
                } else {
                    // Let go short of the threshold: spring back up.
                    tx.animated();
                    set_dy(s, 0.0);
                }
            }
        });
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().key(backdrop_key.to_string())
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: scrim })
                .transition(fade)
                .on_press(move |s: &mut State| close(s)),
        )
        .child(
            el().key(slot_key.to_string())
                .pin(Some(0.0), None, Some(0.0), Some(-dy))
                .transition(slide)
                .child(panel),
        )
}

/// A wide window's dialog: this wide, and at most this tall.
const DIALOG_W: f32 = 560.0;
const DIALOG_MAX_H: f32 = 720.0;

/// The grabber pill that tells you a sheet can be pulled down (a dialog has nothing to pull: a margin).
pub(crate) fn sheet_grabber(p: &Pal) -> El {
    if p.wide {
        return el().w_full().h(12.0);
    }
    el().w_full().h(20.0).center().child(el().w(36.0).h(4.0).radius(2.0).fill(p.border))
}

// ---------------------------------------------------------------- small widgets

/// Pointer feedback: a lighter fill (or brightness) under the mouse and a hand cursor. Desktop only:
/// a phone has no pointer, and a touch shouldn't leave an element lit.
pub(crate) fn hoverable(e: El, hover_fill: Option<Color>, brightness: f32) -> El {
    if cfg!(target_os = "android") {
        return e;
    }
    let e = e.hover_brightness(brightness).cursor(Cursor::Pointer);
    match hover_fill {
        Some(c) => e.hover_fill(c),
        None => e,
    }
}

pub(crate) fn button(key: String, caption: &str, filled: bool, p: &Pal) -> El {
    let b = el().key(key)
        .role("button")
        .label(caption.to_string())
        .focusable(true)
        .h(44.0)
        .grow(1.0)
        .radius(12.0)
        .center()
        .fill(if filled { p.primary } else { Color::TRANSPARENT })
        .border(if filled { 0.0 } else { 1.0 }, p.border)
        .child(text(caption.to_string()).font(label_style()).color(if filled { p.primary_fg } else { p.fg }));
    hoverable(b, (!filled).then_some(p.surface), if filled { 1.12 } else { 1.0 })
}

pub(crate) fn chip(key: String, caption: &str, on: bool, p: &Pal) -> El {
    let c = el().key(key)
        .role("button")
        .label(caption.to_string())
        .focusable(true)
        .h(36.0)
        .px(14.0)
        .radius(18.0)
        .center()
        .fill(if on { p.primary } else { p.surface })
        .child(text(caption.to_string()).font(small()).color(if on { p.primary_fg } else { p.fg }));
    hoverable(c, None, 1.08)
}

pub(crate) fn badge(caption: String, tone: Color) -> El {
    el().px(8.0)
        .h(22.0)
        .radius(11.0)
        .center()
        .fill(tone.alpha(0.16))
        .child(text(caption).font(TextStyle::new(12.0, 400.0)).color(tone))
}

pub(crate) fn field_label(s: &'static str, p: &Pal) -> El {
    text(s).font(label_style()).color(p.muted)
}

/// A bordered box around a text input (the box owns the height; see the spike README).
pub(crate) fn field_frame(input: El, tall: bool, p: &Pal) -> El {
    let b = el().w_full().px(12.0).radius(12.0).fill(p.bg).border(1.0, p.border).focus_border(p.primary);
    let b = if tall { b.min_h(110.0).py(10.0) } else { b.h(44.0).center_y() };
    b.child(input.color(p.fg).w_full())
}

pub(crate) fn priority_tone(pr: Priority, p: &Pal) -> Color {
    match pr {
        Priority::Low => p.muted,
        Priority::Medium => p.warn,
        Priority::High => p.danger,
    }
}


/// A select: a row showing the current subject that expands into an inline list of subjects.
pub(crate) fn subject_select(
    data: &Data,
    selected: &str,
    open: bool,
    p: &Pal,
    toggle: impl Fn(&mut State) + 'static,
    pick: impl Fn(&mut State, &str) + Clone + 'static,
    then: crate::subjects::Then,
) -> El {
    let current = data.subject(selected);
    let dot = |c: Option<SubjectColor>| match c {
        Some(c) => el().size(8.0, 8.0).radius(4.0).fill(subject_color(c, p.dark)),
        None => el().size(8.0, 8.0),
    };
    let mut c = col().gap(4.0).w_full().child(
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
            .child(dot(current.map(|c| c.color)))
            .child(text(current.map_or("No subjects yet", |c| c.name.as_str()).to_string()).font(body()).color(p.fg))
            .child(spacer())
            .child(crate::icons::icon("chevron-down", 18.0).color(p.muted))
            .on_press(toggle),
    );
    if open {
        for sub in data.subjects_in_scope() {
            let id = sub.id.clone();
            let pick = pick.clone();
            c = c.child(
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
                    .fill(if sub.id == selected { p.bg } else { Color::TRANSPARENT })
                    .child(dot(Some(sub.color)))
                    .child(text(sub.name.clone()).font(body()).color(p.fg))
                    .on_press(move |s: &mut State| pick(s, &id)),
            );
        }
        // The web select's "New subject…" option.
        c = c.child(
            row()
                .key("subject-new")
                .role("button")
                .label("New subject")
                .focusable(true)
                .w_full()
                .h(40.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .child(crate::icons::icon("plus", 16.0).color(p.primary))
                .child(text("New subject…").font(body()).color(p.primary))
                .on_press(move |s: &mut State| s.open_subject_sheet(None, then)),
        );
    }
    c
}

/// `‹ value ›`-style stepper button.
pub(crate) fn step_button(key: String, caption: &str, label: &str, p: &Pal) -> El {
    el().key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(44.0)
        .min_w(44.0)
        .px(8.0)
        .radius(12.0)
        .center()
        .fill(p.bg)
        .border(1.0, p.border)
        .child(match caption {
            "‹" => crate::icons::icon("chevron-left", 20.0).color(p.fg),
            "›" => crate::icons::icon("chevron-right", 20.0).color(p.fg),
            _ => text(caption.to_string()).font(medium(15.0)).color(p.fg),
        })
}

/// An on/off switch (50 x 28).
pub(crate) fn switch(key: &'static str, name: &'static str, on: bool, p: &Pal) -> El {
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

/// A day picker: `‹ date ›` plus Today / Tomorrow / Next week chips. `shift` moves by days, `set`
/// jumps to a day relative to today (offset in days). Keys are `{prefix}-prev|-next|-today|…`.
pub(crate) fn date_picker(
    prefix: &'static str,
    label: &'static str,
    date: crate::date::Date,
    hint: String,
    p: &Pal,
    shift: impl Fn(&mut State, i64) + Clone + 'static,
    jump: impl Fn(&mut State, i64) + Clone + 'static,
) -> El {
    let prev = {
        let shift = shift.clone();
        el().key(format!("{prefix}-prev"))
            .role("button")
            .label("Previous day")
            .focusable(true)
            .size(44.0, 44.0)
            .radius(12.0)
            .center()
            .fill(p.bg)
            .border(1.0, p.border)
            .child(crate::icons::icon("chevron-left", 20.0).color(p.fg))
            .on_press(move |s: &mut State| shift(s, -1))
    };
    let next = {
        let shift = shift.clone();
        el().key(format!("{prefix}-next"))
            .role("button")
            .label("Next day")
            .focusable(true)
            .size(44.0, 44.0)
            .radius(12.0)
            .center()
            .fill(p.bg)
            .border(1.0, p.border)
            .child(crate::icons::icon("chevron-right", 20.0).color(p.fg))
            .on_press(move |s: &mut State| shift(s, 1))
    };
    let chip_for = |name: &'static str, caption: &'static str, offset: i64| {
        let jump = jump.clone();
        chip(format!("{prefix}-{name}"), caption, false, p).on_press(move |s: &mut State| jump(s, offset))
    };
    col()
        .gap(8.0)
        .w_full()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(prev)
                .child(
                    el().key(prefix.to_string())
                        .role("status")
                        .label(label)
                        .grow(1.0)
                        .h(44.0)
                        .center()
                        .child(text(date.long()).font(body()).color(p.fg)),
                )
                .child(next),
        )
        .child(
            row()
                .gap(8.0)
                .child(chip_for("today", "Today", 0))
                .child(chip_for("tomorrow", "Tomorrow", 1))
                .child(chip_for("week", "Next week", 7)),
        )
        .child(text(hint).font(small()).color(p.muted))
}
