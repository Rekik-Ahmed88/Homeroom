//! Homeroom toolkit spike: Slint. Same screen as ../SPEC.md.
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::{cell::Cell, rc::Rc, time::Duration};

slint::include_modules!();

/// Hold-to-delete: press for HOLD_MS to confirm; progress is driven here so the
/// UI file stays declarative.
const HOLD_MS: u64 = 800;
const TICK_MS: u64 = 16;

pub fn run() {
    let ui = App::new().expect("create window");

    // --- Save: copy sheet values into the status line.
    {
        let weak = ui.as_weak();
        ui.on_save(move |title, subject, due, remind, prio, notes, room| {
            let ui = weak.unwrap();
            let p = ["Low", "Med", "High"][prio.clamp(0, 2) as usize];
            ui.set_status(SharedString::from(format!(
                "Saved: {title} · {subject} · due {due} · remind={remind} · {p} · notes={}ch · room {room}",
                notes.chars().count()
            )));
            ui.set_sheet_open(false);
        });
    }

    // --- Hold-to-delete: a repeating timer advances `hold` while pressed.
    {
        let weak = ui.as_weak();
        let timer = Rc::new(Timer::default());
        let started = Rc::new(Cell::new(std::time::Instant::now()));
        let t2 = timer.clone();
        ui.on_hold_changed(move |pressed| {
            let ui = weak.unwrap();
            if pressed {
                started.set(std::time::Instant::now());
                let weak = weak.clone();
                let started = started.clone();
                let t3 = t2.clone();
                t2.start(TimerMode::Repeated, Duration::from_millis(TICK_MS), move || {
                    let ui = weak.unwrap();
                    let frac = (started.get().elapsed().as_millis() as f32 / HOLD_MS as f32).min(1.0);
                    ui.set_hold(frac);
                    if frac >= 1.0 {
                        t3.stop();
                        ui.set_hold(0.0);
                        ui.set_status("Deleted (hold completed)".into());
                        ui.set_sheet_open(false);
                    }
                });
            } else {
                t2.stop();
                ui.set_hold(0.0);
            }
        });
    }

    ui.run().expect("run");
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("init android backend");
    run();
}
