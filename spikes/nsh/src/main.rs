//! Runs the app directly on the machine's native backend (`cargo run`): GTK 4 on Linux,
//! AppKit on macOS, Win32 on Windows. Android/iOS/web go through the `nsh` CLI (see README).

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<homeroom_spike_nsh::App>()),
        platform::AppOptions {
            title: "Homeroom spike (NSH)".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.homeroom.spike.nsh".to_owned(),
            size: (420, 820),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("Run this binary on macOS, Windows or Linux; use `nsh run --target android` for Android.");
