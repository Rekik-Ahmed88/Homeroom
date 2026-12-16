//! Homeroom toolkit spike: Dioxus + Blitz native renderer (no WebView). Same screen as ../../SPEC.md.
//!
//! Desktop: `cargo run`. Android: `cargo apk run --lib` (NativeActivity), see README.md.
//! Written against dioxus-native 0.8.0-alpha.4. Blitz is beta: CSS custom properties are not
//! assumed to work, so the palette is substituted into the stylesheet in Rust instead.

use base64::Engine as _;
use dioxus_native::prelude::*;
use std::time::{Duration, Instant};

// Static TTF instances cut from the app's variable WOFF2 (see ../assets).
const FIGTREE: &[u8] = include_bytes!("../../assets/Figtree-Regular.ttf");
const FIGTREE_SEMI: &[u8] = include_bytes!("../../assets/Figtree-SemiBold.ttf");
const FRAUNCES: &[u8] = include_bytes!("../../assets/Fraunces-SemiBold.ttf");

const SUBJECTS: [&str; 4] = ["Mathematics", "Physics", "Literature", "History"];
const DAYS: [&str; 7] =
    ["Today", "Tomorrow", "In 2 days", "In 3 days", "In 4 days", "In 5 days", "Next week"];
const PRIOS: [&str; 3] = ["Low", "Med", "High"];
const HOLD: Duration = Duration::from_millis(800);

struct Pal {
    bg: &'static str,
    elevated: &'static str,
    fg: &'static str,
    muted: &'static str,
    border: &'static str,
    primary: &'static str,
    primary_fg: &'static str,
    danger: &'static str,
}

const LIGHT: Pal = Pal {
    bg: "#f3efe6",
    elevated: "#faf8f3",
    fg: "#1a1714",
    muted: "#6b645c",
    border: "#d9d1c3",
    primary: "#2c3d38",
    primary_fg: "#f3efe6",
    danger: "#8f3d32",
};
const DARK: Pal = Pal {
    bg: "#14110d",
    elevated: "#1e1a14",
    fg: "#ece4d3",
    muted: "#ada191",
    border: "#3a3325",
    primary: "#93b5a6",
    primary_fg: "#131c17",
    danger: "#cf8779",
};

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

fn stylesheet(p: &Pal) -> String {
    format!(
        r#"
@font-face {{ font-family: 'Figtree'; src: url(data:font/ttf;base64,{figtree}); }}
@font-face {{ font-family: 'Figtree SemiBold'; src: url(data:font/ttf;base64,{semi}); }}
@font-face {{ font-family: 'Fraunces'; src: url(data:font/ttf;base64,{fraunces}); }}
* {{ box-sizing: border-box; }}
body {{ margin: 0; background: {bg}; color: {fg}; font-family: 'Figtree'; font-size: 15px; }}
.page {{ padding: 24px; display: flex; flex-direction: column; gap: 16px; }}
h1 {{ font-family: 'Fraunces'; font-weight: 400; font-size: 32px; margin: 0; }}
.muted {{ color: {muted}; }}
.row {{ display: flex; flex-direction: row; align-items: center; gap: 12px; }}
.grow {{ flex-grow: 1; }}
.btn {{ height: 44px; min-height: 44px; border-radius: 12px; display: flex; align-items: center;
        justify-content: center; font-family: 'Figtree SemiBold'; border: 1px solid {border}; color: {fg}; }}
.btn.filled {{ background: {primary}; color: {primary_fg}; border-color: {primary}; }}
.switch {{ width: 50px; height: 28px; border-radius: 14px; background: {border}; position: relative; }}
.switch.on {{ background: {primary}; }}
.knob {{ position: absolute; top: 3px; left: 3px; width: 22px; height: 22px; border-radius: 11px; background: #ffffff; }}
.switch.on .knob {{ left: 25px; }}
.scrim {{ position: fixed; top: 0; left: 0; right: 0; bottom: 0; background: rgba(0,0,0,0.45); }}
.sheet {{ position: fixed; left: 0; right: 0; bottom: 0; height: 80%; background: {elevated};
          border-radius: 24px 24px 0 0; display: flex; flex-direction: column; overflow: hidden; }}
.sheet-head {{ height: 56px; min-height: 56px; padding: 0 20px; display: flex; align-items: center; }}
.sheet-head h2 {{ font-family: 'Fraunces'; font-weight: 400; font-size: 22px; margin: 0; }}
.sheet-body {{ flex-grow: 1; overflow-y: scroll; padding: 0 20px 24px 20px; display: flex;
               flex-direction: column; gap: 8px; }}
.sheet-foot {{ height: 72px; min-height: 72px; padding: 0 20px; display: flex; flex-direction: row;
               align-items: center; gap: 12px; }}
.sheet-foot .btn {{ flex-grow: 1; }}
.sheet-body > * {{ flex-shrink: 0; }}
.label {{ font-family: 'Figtree SemiBold'; font-size: 13px; color: {muted}; margin-top: 8px; }}
input, textarea, .field {{ width: 100%; height: 44px; padding: 0 12px; border-radius: 12px;
        border: 1px solid {border}; background: {bg}; color: {fg}; font-family: 'Figtree'; font-size: 16px; }}
textarea {{ height: 120px; padding: 10px 12px; }}
.field {{ display: flex; align-items: center; }}
.opt {{ height: 40px; padding: 0 12px; border-radius: 8px; display: flex; align-items: center; }}
.opt.sel {{ background: {bg}; }}
.seg {{ display: flex; flex-direction: row; gap: 8px; }}
.seg .btn {{ flex-grow: 1; }}
.seg .btn.on {{ background: {primary}; color: {primary_fg}; }}
.hold {{ height: 48px; border-radius: 12px; border: 1px solid {danger}; color: {danger};
         font-family: 'Figtree SemiBold'; display: flex; align-items: center; justify-content: center;
         position: relative; overflow: hidden; }}
.hold-fill {{ position: absolute; top: 0; left: 0; bottom: 0; background: {danger}; opacity: 0.35; }}
"#,
        figtree = b64(FIGTREE),
        semi = b64(FIGTREE_SEMI),
        fraunces = b64(FRAUNCES),
        bg = p.bg,
        elevated = p.elevated,
        fg = p.fg,
        muted = p.muted,
        border = p.border,
        primary = p.primary,
        primary_fg = p.primary_fg,
        danger = p.danger,
    )
}

pub fn app() -> Element {
    let mut dark = use_signal(|| false);
    let mut sheet_open = use_signal(|| false);
    let mut status = use_signal(|| "Nothing saved yet".to_string());

    let mut title = use_signal(String::new);
    let mut subject = use_signal(|| 0usize);
    let mut subject_open = use_signal(|| false);
    let mut due = use_signal(|| 0usize);
    let mut due_open = use_signal(|| false);
    let mut remind = use_signal(|| true);
    let mut prio = use_signal(|| 1usize);
    let mut notes = use_signal(String::new);
    let mut room = use_signal(String::new);

    // Hold-to-delete: pointer-down records a start time; a timer loop advances `hold` (0..=1).
    let mut hold_start = use_signal(|| None::<Instant>);
    let mut hold = use_signal(|| 0.0f32);
    use_future(move || async move {
        loop {
            futures_timer::Delay::new(Duration::from_millis(16)).await;
            if let Some(t0) = hold_start() {
                let f = (t0.elapsed().as_secs_f32() / HOLD.as_secs_f32()).min(1.0);
                hold.set(f);
                if f >= 1.0 {
                    hold_start.set(None);
                    hold.set(0.0);
                    status.set("Deleted (hold completed)".to_string());
                    sheet_open.set(false);
                }
            }
        }
    });

    let pal = if dark() { &DARK } else { &LIGHT };
    let css = stylesheet(pal);

    let mut close = move || {
        sheet_open.set(false);
        subject_open.set(false);
        due_open.set(false);
        hold_start.set(None);
        hold.set(0.0);
    };

    rsx! {
        document::Title { "Homeroom spike (Dioxus native)" }
        body {
            style { {css} }
            div { class: "page",
                h1 { "Homeroom spike" }
                div { class: "muted", if dark() { "Dioxus native · dark" } else { "Dioxus native · light" } }
                div { class: "row",
                    div { "Dark mode" }
                    div { class: if dark() { "switch on" } else { "switch" },
                        onclick: move |_| dark.set(!dark()),
                        div { class: "knob" }
                    }
                }
                div { class: "btn filled", onclick: move |_| sheet_open.set(true), "New homework" }
                div { "{status}" }
            }

            if sheet_open() {
                div { class: "scrim", onclick: move |_| close() }
                div { class: "sheet",
                    div { class: "sheet-head", h2 { "New homework" } }
                    div { class: "sheet-body",
                        div { class: "label", "Title" }
                        input {
                            r#type: "text",
                            placeholder: "e.g. Chapter 4 exercises",
                            value: "{title}",
                            oninput: move |e| title.set(e.value()),
                        }

                        div { class: "label", "Subject" }
                        div { class: "field", onclick: move |_| subject_open.set(!subject_open()),
                            "{SUBJECTS[subject()]}"
                        }
                        if subject_open() {
                            for (i, name) in SUBJECTS.iter().enumerate() {
                                div {
                                    key: "{i}",
                                    class: if subject() == i { "opt sel" } else { "opt" },
                                    onclick: move |_| { subject.set(i); subject_open.set(false); },
                                    "{name}"
                                }
                            }
                        }

                        div { class: "label", "Due date" }
                        div { class: "field", onclick: move |_| due_open.set(!due_open()), "{DAYS[due()]}" }
                        if due_open() {
                            for (i, name) in DAYS.iter().enumerate() {
                                div {
                                    key: "{i}",
                                    class: if due() == i { "opt sel" } else { "opt" },
                                    onclick: move |_| { due.set(i); due_open.set(false); },
                                    "{name}"
                                }
                            }
                        }

                        div { class: "row", style: "height: 48px;",
                            div { class: "grow", "Remind me" }
                            div { class: if remind() { "switch on" } else { "switch" },
                                onclick: move |_| remind.set(!remind()),
                                div { class: "knob" }
                            }
                        }

                        div { class: "label", "Priority" }
                        div { class: "seg",
                            for (i, name) in PRIOS.iter().enumerate() {
                                div {
                                    key: "{i}",
                                    class: if prio() == i { "btn on" } else { "btn" },
                                    onclick: move |_| prio.set(i),
                                    "{name}"
                                }
                            }
                        }

                        div { class: "label", "Notes" }
                        textarea {
                            placeholder: "Anything to remember",
                            value: "{notes}",
                            oninput: move |e| notes.set(e.value()),
                        }

                        div { class: "label", "Danger zone" }
                        div {
                            class: "hold",
                            onmousedown: move |_| hold_start.set(Some(Instant::now())),
                            onmouseup: move |_| { hold_start.set(None); hold.set(0.0); },
                            div { class: "hold-fill", style: "width: {hold() * 100.0}%;" }
                            if hold() > 0.0 { "Keep holding…" } else { "Hold to delete" }
                        }

                        // Last field, at the very bottom of the scrollable content (spec check #1).
                        div { class: "label", "Room" }
                        input {
                            r#type: "text",
                            placeholder: "e.g. B204",
                            value: "{room}",
                            oninput: move |e| room.set(e.value()),
                        }
                    }
                    div { class: "sheet-foot",
                        div { class: "btn", onclick: move |_| close(), "Cancel" }
                        div { class: "btn filled",
                            onclick: move |_| {
                                status.set(format!(
                                    "Saved: {} · {} · due {} · remind={} · {} · notes={}ch · room {}",
                                    title(), SUBJECTS[subject()], DAYS[due()], remind(), PRIOS[prio()],
                                    notes().chars().count(), room(),
                                ));
                                close();
                            },
                            "Save"
                        }
                    }
                }
            }
        }
    }
}

pub fn run() {
    dioxus_native::launch(app);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(android_app: dioxus_native::AndroidApp) {
    dioxus_native::set_android_app(android_app);
    run();
}
