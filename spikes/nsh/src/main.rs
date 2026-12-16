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
    // `cargo run` has none of what `nsh run` / `nsh package` provide, and without both of these the
    // app's fonts silently fall back to a system sans (found the hard way in this spike):
    // 1. the UI sets the engine serves must include this crate's registry (it lists `assets!()`,
    //    and the engine registers the fonts among them before the first render);
    // 2. an asset base that resolves `asset:/@<package>/<path>` to files on disk.
    platform::set_ui_sets(vec![
        nsh_base::registry_of([nsh_base::parts::core as nsh_base::parts::Part]),
        homeroom_spike_nsh::registry(),
    ]);
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<homeroom_spike_nsh::App>()),
        platform::AppOptions {
            title: "Homeroom spike (NSH)".to_owned(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            app_id: "com.homeroom.spike.nsh".to_owned(),
            asset_base: Some(platform::AssetBase::Directory(dev_asset_root())),
            size: (420, 820),
            ..Default::default()
        },
    )
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
compile_error!("Run this binary on macOS, Windows or Linux; use `nsh run --target android` for Android.");

/// A directory with `@homeroom-spike-nsh/` -> this crate's `assets/`, the layout `asset:/@<package>/…`
/// URIs resolve against (what `nsh run` serves). Only for `cargo run` from a checkout.
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn dev_asset_root() -> std::path::PathBuf {
    let root = std::env::temp_dir().join("homeroom-spike-nsh-assets");
    std::fs::create_dir_all(&root).expect("create asset root");
    let link = root.join(concat!("@", env!("CARGO_PKG_NAME")));
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let _ = std::fs::remove_file(&link);
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).expect("link assets");
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&target, &link).expect("link assets");
    root
}
