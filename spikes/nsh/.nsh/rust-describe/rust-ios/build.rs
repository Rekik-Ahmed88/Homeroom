//! The linker arguments the app's crates declare (`[package.metadata.nsh.ios.linkerArgs]`)
//! and, for iOS Simulator targets, the simulated entitlements section
//! (`cargo:rustc-link-arg-bins`).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
