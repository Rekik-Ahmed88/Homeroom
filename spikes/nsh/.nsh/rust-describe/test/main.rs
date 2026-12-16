//! The app's headless runner (`nsh test`): its test files and the apps
//! they open, with `nsh/base` and the app's Rust components.

fn main() -> std::process::ExitCode {
    nsh_testing::runner(vec![nsh_base::registry(), set_app_homeroom_spike_nsh()], Some(app_root))
}

/// The UI set of the crate homeroom-spike-nsh: the entry `#[native_module("…")]` makes in it.
fn set_app_homeroom_spike_nsh() -> nsh_core::element::Registry {
    #[allow(unused_imports)]
    use app_homeroom_spike_nsh::*;
    __nsh_native_module() // the crate homeroom-spike-nsh (nsh.json "rust")
}

// Without the entry: nsh's stand-in, which fails the build saying what to add.
#[allow(unused_imports)]
use nsh_core::element::__private::no_native_module as __nsh_native_module;

/// The app's root (`nsh.json` `"root"`), with its theme, appearance and
/// status bar.
fn app_root() -> nsh_core::element::Root {
    nsh_core::element::Root::of::<app_homeroom_spike_nsh::App>()
        .app_id("com.homeroom.spike.nsh")
        .app_info_json("{\"id\":\"com.homeroom.spike.nsh\",\"name\":\"Homeroom Spike (NSH)\",\"version\":\"1.0.0\",\"build\":1,\"development\":false}")
}

// The features the app's programs share (`.nsh/rust/hack`).
use workspace_hack as _;
