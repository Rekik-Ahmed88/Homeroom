//! The "Sync" card on the Settings tab: pairing, status and the first-sync question
//! (`src/components/settings/sync-section.tsx` in the old app, minus the camera: the joining device
//! types the address and code the host shows).

use rune::{El, LocalTime, col, row, text, text_input};

use crate::date::Date;
use crate::State;
use crate::backup;
use crate::sync::Choice;
use crate::ui::*;

/// One line saying where things stand.
pub(crate) fn status(s: &State) -> String {
    let l = &s.sync;
    let mut parts: Vec<String> = Vec::new();
    if let Some(busy) = l.busy {
        return busy.to_string();
    }
    if l.host_starting {
        parts.push("Starting…".into());
    } else if l.host.is_some() {
        parts.push(match l.host_conns {
            0 => "Waiting for the other device".into(),
            1 => "1 device connected".into(),
            n => format!("{n} devices connected"),
        });
    }
    if let Some(g) = &l.cfg.guest {
        parts.push(if l.guest_up { format!("Connected to {}", g.addr) } else { format!("Paired with {} (not connected right now)", g.addr) });
    } else if l.host.is_none() && !l.cfg.host_keys.is_empty() {
        parts.push("Paired — start hosting to sync".into());
    }
    if let Some(at) = l.cfg.last_sync {
        parts.push(last_synced(at, s.today));
    }
    if parts.is_empty() { "Not paired".into() } else { parts.join(" · ") }
}

fn last_synced(at: i64, today: Date) -> String {
    let t = LocalTime::at(at);
    let hm = format!("{:02}:{:02}", t.hour, t.minute);
    match Date::from_ymd(t.year, t.month, t.day) {
        Some(d) if d == today => format!("Last synced {hm}"),
        Some(d) => format!("Last synced {}, {hm}", d.short()),
        None => "Synced".into(),
    }
}

fn panel(p: &Pal) -> El {
    col().w_full().gap(10.0).px(14.0).py(14.0).radius(12.0).fill(p.surface)
}

/// The first-sync question.
fn choice_panel(s: &State, p: &Pal) -> El {
    let prompt = s.sync.prompt.as_ref();
    let remote = prompt.and_then(|q| q.remote.as_ref());
    let mut c = panel(p)
        .key("sync-choice")
        .child(text("First sync — choose what to keep").font(medium(15.0)).color(p.fg))
        .child(text(format!("This device: {}", backup::counts(&s.data))).font(small()).color(p.muted).wrap())
        .child(
            text(match remote {
                Some(d) => format!("Other device: {}", backup::counts(d)),
                None => "Checking what the other device holds…".into(),
            })
            .key("sync-remote-counts")
            .font(small())
            .color(p.muted)
            .wrap(),
        )
        .child(
            text("Keeping both combines everything and deletes nothing. Keeping only one side erases the other side on both devices (a copy of what is replaced stays on the device). If you don't choose, both are kept.")
                .font(small())
                .color(p.muted)
                .wrap(),
        );
    c = c.child(
        row()
            .w_full()
            .gap(8.0)
            .child(button("sync-keep-both".into(), "Keep both", true, p).on_press(|s: &mut State| s.sync_choose(Choice::Both))),
    );
    c.child(
        row()
            .w_full()
            .gap(8.0)
            .child(button("sync-keep-this".into(), "Only this device", false, p).on_press(|s: &mut State| s.sync_choose(Choice::ThisDevice)))
            .child(button("sync-keep-other".into(), "Only the other", false, p).on_press(|s: &mut State| s.sync_choose(Choice::OtherDevice))),
    )
}

/// What the host shows: the address(es) and the code to type on the other device.
fn host_panel(s: &State, p: &Pal) -> El {
    let Some(info) = &s.sync.host else { return col() };
    let mut c = panel(p)
        .key("sync-host-info")
        .child(text("On the other device, open Settings → Sync and enter:").font(small()).color(p.muted).wrap());
    if info.addrs.is_empty() {
        c = c.child(text("This device's address couldn't be found. Is it on Wi-Fi?").key("sync-no-addr").font(small()).color(p.danger).wrap());
    }
    for (i, a) in info.addrs.iter().enumerate() {
        c = c.child(
            col().gap(2.0).child(text(if i == 0 { "Address" } else { "Or address" }).font(label_style()).color(p.muted)).child(
                text(a.clone()).key(format!("sync-addr-{i}")).font(medium(20.0)).color(p.fg),
            ),
        );
    }
    c.child(col().gap(2.0).child(text("Code").font(label_style()).color(p.muted)).child(
        text(info.code.clone()).key("sync-code-text").font(medium(26.0)).color(p.fg),
    ))
}

/// Address and code of the host, typed on the device that joins.
fn join_panel(s: &State, p: &Pal) -> El {
    let busy = s.sync.busy.is_some();
    panel(p)
        .key("sync-join")
        .child(text("Pair with another device: enter the address and code shown in its Sync settings.").font(small()).color(p.muted).wrap())
        .child(field_frame(
            text_input(&s.sync.addr_in, body())
                .key("sync-addr")
                .label("Address of the other device")
                .placeholder("192.168.1.5:8787", p.muted)
                .single_line()
                .on_edit(|s: &mut State| &mut s.sync.addr_in),
            false,
            p,
        ))
        .child(field_frame(
            text_input(&s.sync.code_in, body())
                .key("sync-code")
                .label("Pairing code")
                .placeholder("ABCD-EFGH", p.muted)
                .single_line()
                .on_edit(|s: &mut State| &mut s.sync.code_in),
            false,
            p,
        ))
        .child(button("sync-pair".into(), if busy { "Connecting…" } else { "Pair & sync" }, true, p).on_press(|s: &mut State| s.sync_pair()))
}

pub(crate) fn card(s: &State, p: &Pal) -> El {
    let l = &s.sync;
    let mut c = col()
        .key("sync-card")
        .w_full()
        .gap(12.0)
        .px(16.0)
        .py(16.0)
        .radius(16.0)
        .fill(p.elevated)
        .border(1.0, p.border)
        .child(text("Sync").font(medium(16.0)).color(p.fg))
        .child(
            text("Keep two devices in step over the same Wi-Fi: end-to-end encrypted, no cloud. One device shows a code, the other enters it. After that, every change appears on the other device within moments.")
                .font(small())
                .color(p.muted)
                .wrap(),
        );
    if l.prompt.is_some() {
        c = c.child(choice_panel(s, p));
    }
    if l.host.is_some() {
        c = c.child(host_panel(s, p));
    }
    if l.prompt.is_none() {
        c = c.child(text(status(s)).key("sync-status").role("status").font(small()).color(p.muted).wrap());
    }
    if let Some(e) = &l.error {
        c = c.child(text(e.clone()).key("sync-error").role("status").font(small()).color(p.danger).wrap());
    }
    let auto = l.cfg.auto_sync;
    c = c.child(
        row()
            .w_full()
            .gap(12.0)
            .center_y()
            .child(col().grow(1.0).shrink().min_w(0.0).child(text("Sync when the app opens").font(body()).color(p.fg)))
            .child(switch("sync-auto", "Sync when the app opens", auto, p).on_press(move |s: &mut State| s.sync_set_auto(!auto))),
    );
    let mut buttons = row().w_full().gap(8.0);
    buttons = if l.host.is_some() || l.host_starting {
        buttons.child(button("sync-host-stop".into(), "Stop hosting", false, p).on_press(|s: &mut State| s.sync_host_stop()))
    } else {
        buttons.child(button("sync-host".into(), "Show a code", true, p).on_press(|s: &mut State| s.sync_host_start()))
    };
    if l.cfg.guest.is_some() {
        buttons = buttons.child(button("sync-now".into(), "Sync now", false, p).on_press(|s: &mut State| s.sync_now()));
    }
    c = c.child(buttons);
    if l.paired() {
        c = c.child(row().w_full().child(button("sync-unpair".into(), "Unpair", false, p).on_press(|s: &mut State| s.sync_unpair())));
    }
    if l.cfg.guest.is_none() && l.prompt.is_none() && l.host.is_none() {
        c = c.child(join_panel(s, p));
    }
    c
}
