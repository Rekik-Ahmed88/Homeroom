//! The operating system's notifications, behind a tiny API the rest of the app (and its tests) use.
//!
//! Real builds go through `rune-notify` (Android `NotificationManager`, Linux D-Bus, ...). Tests use
//! an in-memory fake so nothing talks to the OS.

use crate::reminders::Reminder;

/// Whether the app may show system notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, allow(dead_code))]
pub(crate) enum Perm {
    /// Not asked yet / not checked yet.
    Unknown,
    NotAsked,
    Allowed,
    Denied,
    /// This system can't show them (no notification server, unsupported platform).
    Unavailable,
}

impl Perm {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Perm::Unknown => "Checking…",
            Perm::NotAsked => "Not enabled yet",
            Perm::Allowed => "On",
            Perm::Denied => "Blocked in system settings",
            Perm::Unavailable => "Not available on this system",
        }
    }
}

#[cfg(not(test))]
mod real {
    use super::{Perm, Reminder};
    use crate::{HANDLE, State};
    use rune_notify::{Notification, Permission};

    fn map(p: Permission) -> Perm {
        match p {
            Permission::Allowed | Permission::Provisional => Perm::Allowed,
            Permission::NotDetermined => Perm::NotAsked,
            Permission::Denied => Perm::Denied,
            _ => Perm::Unavailable,
        }
    }

    /// Reads the current permission and stores it in the app state (from whatever thread answers).
    pub(crate) fn refresh_permission() {
        rune_notify::permission(|p| {
            if let Some(h) = HANDLE.get() {
                let perm = map(p);
                h.update_if(move |s: &mut State, _| std::mem::replace(&mut s.perm, perm) != perm);
            }
        });
    }

    /// Shows the system's permission prompt (Android 13+). The Android host doesn't forward the
    /// answer to `rune-notify`, so the caller re-reads the permission afterwards.
    pub(crate) fn request_permission() {
        rune_notify::request_permission(|p| {
            if let Some(h) = HANDLE.get() {
                let perm = map(p);
                h.update_if(move |s: &mut State, _| std::mem::replace(&mut s.perm, perm) != perm);
            }
        });
    }

    pub(crate) fn post(r: &Reminder) -> bool {
        let n = Notification::new(format!("{}:{}", r.kind.as_str(), r.item_id), r.title)
            .body(r.body.clone())
            .info("kind", r.kind.as_str())
            .info("id", r.item_id.clone())
            .group("homeroom-reminders");
        rune_notify::post(&n)
    }

    /// Call once at startup: names the app for the system, and routes notification taps to the app.
    pub(crate) fn install() {
        let _ = rune_notify::register(&rune_notify::Identity::new(crate::APP_ID, "Homeroom"));
        rune_notify::on_click(|click| {
            let kind = click.get("kind").map(str::to_owned);
            let id = click.get("id").map(str::to_owned);
            if let (Some(h), Some(kind), Some(id)) = (HANDLE.get(), kind, id) {
                h.update(move |s: &mut State, _| s.open_from_notification(&kind, &id));
            }
        });
    }
}

#[cfg(not(test))]
pub(crate) use real::*;

#[cfg(test)]
pub(crate) use fake::*;

#[cfg(test)]
mod fake {
    use super::Reminder;
    use std::cell::RefCell;

    thread_local! {
        pub(crate) static POSTED: RefCell<Vec<Reminder>> = const { RefCell::new(Vec::new()) };
        pub(crate) static REQUESTS: RefCell<u32> = const { RefCell::new(0) };
    }

    pub(crate) fn refresh_permission() {}
    pub(crate) fn request_permission() {
        REQUESTS.with(|r| *r.borrow_mut() += 1);
    }
    pub(crate) fn post(r: &Reminder) -> bool {
        POSTED.with(|p| p.borrow_mut().push(r.clone()));
        true
    }
    pub(crate) fn install() {}
}
