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

/// The calls `HomeroomActivity` (android/…/HomeroomActivity.kt) makes into this library.
/// Rune's own Android host never tells `rune-notify` which Activity is live or what the permission
/// dialog answered, and without the Activity `rune-notify` won't show the dialog at all.
#[cfg(all(target_os = "android", not(test)))]
#[allow(unsafe_code)]
mod android_glue {
    use std::ffi::c_void;

    /// `HomeroomActivity.nativeActivity(live)`: registers (or clears) the live Activity.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativeActivity(
        _env: *mut c_void,
        this: *mut c_void,
        live: u8,
    ) {
        // SAFETY: `this` is the calling Activity's local reference on this (the main) thread, or we pass null.
        unsafe { rune_notify::android::set_activity(if live != 0 { this } else { std::ptr::null_mut() }) };
    }

    /// `HomeroomActivity.nativeSmallIcon(resId)`: the status-bar icon `rune-notify` should use.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativeSmallIcon(_env: *mut c_void, _this: *mut c_void, res_id: i32) {
        rune_notify::android::set_small_icon(res_id);
    }

    /// `HomeroomActivity.nativeOpenRequested()`: a notification shown while the app was closed was
    /// tapped; Kotlin left `open-request.txt`, so read it now (a cold start reads it on the first tick).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativeOpenRequested(
        _env: *mut c_void,
        _this: *mut c_void,
    ) {
        if let Some(h) = crate::HANDLE.get() {
            h.update(|s: &mut crate::State, _| s.check_open_request());
        }
    }

    /// `HomeroomActivity.nativeTakeScanRequest()`: whether "Scan QR code" was pressed since the last
    /// look (the activity polls this while it is on screen).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativeTakeScanRequest(
        _env: *mut c_void,
        _this: *mut c_void,
    ) -> u8 {
        u8::from(crate::scan::take_request())
    }

    /// `HomeroomActivity.nativeScanFrame(w, h)`: a camera frame is in `scan-frame.raw`. 1: a pairing
    /// code was found and handed to the app, 2: a QR code that isn't Homeroom's, 0: nothing.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativeScanFrame(
        _env: *mut c_void,
        _this: *mut c_void,
        w: i32,
        h: i32,
    ) -> i32 {
        crate::scan::read_frame_file(w.max(0) as usize, h.max(0) as usize)
    }

    /// `HomeroomActivity.nativePermissionResult(code, result)`: 0 granted, -1 denied, -2 interrupted.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_homeroom_app_HomeroomActivity_nativePermissionResult(
        _env: *mut c_void,
        _this: *mut c_void,
        request_code: i32,
        result: i32,
    ) {
        let perm = rune_notify::android::POST_NOTIFICATIONS_PERMISSION;
        match result {
            0 => rune_notify::android::on_request_permissions_result(request_code, &[perm], &[0]),
            -1 => rune_notify::android::on_request_permissions_result(request_code, &[perm], &[-1]),
            _ => rune_notify::android::on_request_permissions_result(request_code, &[], &[]),
        };
    }
}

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
