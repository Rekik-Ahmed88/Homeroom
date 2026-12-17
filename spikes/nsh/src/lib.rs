//! Homeroom toolkit spike: NSH (Native Shell), Rust-only. Same screen as ../../SPEC.md.
//!
//! Desktop: `cargo run` (GTK 4 on Linux). Android: `nsh run --target android` (see README.md).
//! On Android NSH uses real platform widgets: `input()` is an `EditText`, so typing, the caret,
//! selection, autocorrect and the keyboard-avoidance logic are the platform's / NSH's own.

use nsh_base::{SelectItem, SheetEvent, input, select, sheet, switch};
use nsh_core::{
    element::{AdaptiveColor, FontAsset, desktop::window as app_window},
    platform::Appearance,
    prelude::*,
};

// Static TTF instances cut from the app's variable WOFF2 (copies of ../../assets/*.ttf, because
// `asset!` resolves relative to this crate's `assets/`).
const FIGTREE: FontAsset = asset!("fonts/Figtree-Regular.ttf");
const FIGTREE_SEMI: FontAsset = asset!("fonts/Figtree-SemiBold.ttf");
const FRAUNCES: FontAsset = asset!("fonts/Fraunces-SemiBold.ttf");

#[native_module("homeroom_spike_nsh/native")]
fn native(registry: &mut Registry) {
    registry.assets(assets!());
    registry.register::<App>();
}

const SUBJECTS: [&str; 4] = ["Mathematics", "Physics", "Literature", "History"];
const DAYS: [&str; 7] =
    ["Today", "Tomorrow", "In 2 days", "In 3 days", "In 4 days", "In 5 days", "Next week"];
const PRIOS: [&str; 3] = ["Low", "Med", "High"];

// ---- palette (SPEC.md; matches src/styles.css): (light, dark) pairs that switch natively.
fn bg() -> AdaptiveColor {
    AdaptiveColor::rgb(0xf3efe6, 0x14110d)
}
fn elevated() -> AdaptiveColor {
    AdaptiveColor::rgb(0xfaf8f3, 0x1e1a14)
}
fn fg() -> AdaptiveColor {
    AdaptiveColor::rgb(0x1a1714, 0xece4d3)
}
fn muted() -> AdaptiveColor {
    AdaptiveColor::rgb(0x6b645c, 0xada191)
}
fn border() -> AdaptiveColor {
    AdaptiveColor::rgb(0xd9d1c3, 0x3a3325)
}
fn primary() -> AdaptiveColor {
    AdaptiveColor::rgb(0x2c3d38, 0x93b5a6)
}
fn primary_fg() -> AdaptiveColor {
    AdaptiveColor::rgb(0xf3efe6, 0x131c17)
}
fn danger() -> AdaptiveColor {
    AdaptiveColor::rgb(0x8f3d32, 0xcf8779)
}

fn label(s: &'static str) -> impl IntoElement {
    text(s)
        .font_family(FIGTREE_SEMI.family)
        .text_size(px(13.0))
        .text_color(muted())
        .mt_2()
}

fn button_box(caption: &'static str, filled: bool, on_press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .flex_1()
        .h(px(44.0))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .bg(if filled { primary() } else { elevated() })
        .border_1()
        .border_color(if filled { primary() } else { border() })
        .active(|s| s.opacity(0.6))
        .on_press(on_press)
        .child(
            text(caption)
                .font_family(FIGTREE_SEMI.family)
                .text_size(px(15.0))
                .text_color(if filled { primary_fg() } else { fg() }),
        )
}

/// A bordered single-line field box shared by Title and Room.
fn input_style<T: Styled>(i: T, height: f32) -> T {
    i.h(px(height))
        .px_3()
        .rounded(px(12.0))
        .border_1()
        .border_color(border())
        .bg(bg())
        .text_size(px(16.0))
        .text_color(fg())
        .font_family(FIGTREE.family)
}

#[component]
pub fn App() -> impl IntoElement {
    let dark_on = signal(false);
    let sheet_open = signal(false);
    let status = signal("Nothing saved yet".to_string());

    let title = signal(String::new());
    let subject = signal(Some(SharedString::from(SUBJECTS[0])));
    let due = signal(Some(SharedString::from(DAYS[0])));
    let remind = signal(true);
    let prio = signal(1usize);
    let notes = signal(String::new());
    let room = signal(String::new());
    let holding = signal(false);

    let close = move || sheet_open.set(false);

    let page = move || {
        view()
            .flex_1()
            .bg(bg())
            .font_family(FIGTREE.family)
            .child(
                view()
                    .flex_1()
                    .p_safe_area()
                    .p_6()
                    .gap_4()
                    .child(
                        text("Homeroom spike")
                            .font_family(FRAUNCES.family)
                            .text_size(px(32.0))
                            .text_color(fg()),
                    )
                    .child(
                        text(move || if dark_on.get() { "NSH · dark" } else { "NSH · light" })
                            .text_color(muted()),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(text("Dark mode").text_color(fg()))
                            .child(
                                switch()
                                    .checked(dark_on)
                                    .on_change(move |next: &bool| {
                                        dark_on.set(*next);
                                        set_color_scheme(if *next {
                                            Appearance::Dark
                                        } else {
                                            Appearance::Light
                                        });
                                    })
                                    .track_style(|s| {
                                        s.w(px(50.0))
                                            .p(px(3.0))
                                            .rounded_full()
                                            .bg(border())
                                            .checked(|s| s.bg(primary()))
                                    })
                                    .thumb_style(|s| s.size(px(22.0)).rounded_full().bg(white())),
                            ),
                    )
                    .child(view().flex_row().child(button_box("New homework", true, move || sheet_open.set(true))))
                    .child(text(move || status.get()).text_color(fg())),
            )
            .child(new_homework_sheet(
                sheet_open, title, subject, due, remind, prio, notes, room, holding, status, close,
            ))
    };

    app_window().id("main").content(page)
}

#[allow(clippy::too_many_arguments)]
fn new_homework_sheet(
    open: Signal<bool>,
    title: Signal<String>,
    subject: Signal<Option<SharedString>>,
    due: Signal<Option<SharedString>>,
    remind: Signal<bool>,
    prio: Signal<usize>,
    notes: Signal<String>,
    room: Signal<String>,
    holding: Signal<bool>,
    status: Signal<String>,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let save = move || {
        status.set(format!(
            "Saved: {} · {} · due {} · remind={} · {} · notes={}ch · room {}",
            title.get(),
            subject.get().unwrap_or_default(),
            due.get().unwrap_or_default(),
            remind.get(),
            PRIOS[prio.get()],
            notes.get().chars().count(),
            room.get(),
        ));
        close();
    };

    let subject_select = select()
        .items(SUBJECTS.iter().map(|s| SelectItem::new(*s, *s)).collect::<Vec<_>>())
        .value(move || subject.get())
        .on_change(move |next: &Option<SharedString>| subject.set(next.clone()))
        .accessibility_label("Subject")
        .trigger(
            view()
                .h(px(44.0))
                .px_3()
                .flex_row()
                .items_center()
                .rounded(px(12.0))
                .border_1()
                .border_color(border())
                .bg(bg())
                .child(text(move || subject.get().unwrap_or_default().to_string()).text_color(fg())),
        );

    let due_select = select()
        .items(DAYS.iter().map(|s| SelectItem::new(*s, *s)).collect::<Vec<_>>())
        .value(move || due.get())
        .on_change(move |next: &Option<SharedString>| due.set(next.clone()))
        .accessibility_label("Due date")
        .trigger(
            view()
                .h(px(44.0))
                .px_3()
                .flex_row()
                .items_center()
                .rounded(px(12.0))
                .border_1()
                .border_color(border())
                .bg(bg())
                .child(text(move || due.get().unwrap_or_default().to_string()).text_color(fg())),
        );

    let prio_row = view().flex_row().gap_2().child(each(
        move || (0..PRIOS.len()).collect::<Vec<_>>(),
        |i: &usize| *i,
        move |i, _index| {
            let i = i.get();
            view()
                .flex_1()
                .h(px(44.0))
                .items_center()
                .justify_center()
                .rounded(px(12.0))
                .border_1()
                .border_color(border())
                .bg(move || if prio.get() == i { primary() } else { bg() })
                .on_press(move || prio.set(i))
                .child(text(PRIOS[i]).text_color(move || {
                    if prio.get() == i { primary_fg() } else { fg() }
                }))
        },
    ));

    // Hold-to-delete: NSH's long press with an 800 ms delay (no progress-fill animation here).
    let hold = view()
        .h(px(48.0))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .border_1()
        .border_color(danger())
        .long_press_delay(800.0)
        .on_long_press(move || {
            holding.set(false);
            status.set("Deleted (hold completed)".to_string());
            open.set(false);
        })
        .child(
            text(move || if holding.get() { "Keep holding…" } else { "Hold to delete" })
                .font_family(FIGTREE_SEMI.family)
                .text_color(danger()),
        );

    sheet()
        .open(move || Some(open.get()))
        .on_open_change(move |e: &SheetEvent| {
            if let SheetEvent::OpenChange(next, reason) = e {
                if !*next {
                    // Diagnostic for a phone bug ("scrolling in Notes closes the sheet"): show why.
                    status.set(format!("Sheet closed by: {reason:?}"));
                }
                open.set(*next);
            }
        })
        .child(
            view()
                .h(px(640.0))
                .bg(elevated())
                .rounded_t(px(24.0))
                .child(
                    view().h(px(56.0)).px_5().justify_center().child(
                        text("New homework")
                            .font_family(FRAUNCES.family)
                            .text_size(px(22.0))
                            .text_color(fg()),
                    ),
                )
                // NSH keeps a focused input above the software keyboard itself (docs:
                // forms-and-keyboard). Room is deliberately the last child of this scroll.
                .child(
                    scroll().flex_1().child(
                        view()
                            .px_5()
                            .pb_6()
                            .gap_2()
                            .child(label("Title"))
                            .child(input_style(
                                input()
                                    .value(title)
                                    .on_change(move |t: &str| title.set(t.to_string()))
                                    .placeholder("e.g. Chapter 4 exercises")
                                    .return_key_type(ReturnKeyType::Next),
                                44.0,
                            ))
                            .child(label("Subject"))
                            .child(subject_select)
                            .child(label("Due date"))
                            .child(due_select)
                            .child(
                                view()
                                    .h(px(48.0))
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(text("Remind me").text_color(fg()))
                                    .child(
                                        switch()
                                            .checked(remind)
                                            .on_change(move |next: &bool| remind.set(*next))
                                            .track_style(|s| {
                                                s.w(px(50.0))
                                                    .p(px(3.0))
                                                    .rounded_full()
                                                    .bg(border())
                                                    .checked(|s| s.bg(primary()))
                                            })
                                            .thumb_style(|s| s.size(px(22.0)).rounded_full().bg(white())),
                                    ),
                            )
                            .child(label("Priority"))
                            .child(prio_row)
                            .child(label("Notes"))
                            .child(
                                input_style(
                                    input()
                                        .value(notes)
                                        .on_change(move |t: &str| notes.set(t.to_string()))
                                        .placeholder("Anything to remember")
                                        .multiline(true),
                                    120.0,
                                )
                                .py_2(),
                            )
                            .child(label("Danger zone"))
                            .child(hold)
                            .child(label("Room"))
                            .child(input_style(
                                input()
                                    .value(room)
                                    .on_change(move |t: &str| room.set(t.to_string()))
                                    .placeholder("e.g. B204")
                                    .return_key_type(ReturnKeyType::Done),
                                44.0,
                            )),
                    ),
                )
                .child(
                    view()
                        .h(px(72.0))
                        .px_5()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .pb_safe_area()
                        .child(button_box("Cancel", false, move || close()))
                        .child(button_box("Save", true, save)),
                ),
        )
}
