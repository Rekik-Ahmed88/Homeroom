# Toolkit spikes

Four throw-away apps rendering the same screen ([`SPEC.md`](SPEC.md)) to compare no-WebView Rust UI toolkits
for Homeroom on desktop + Android. Plan: [`../docs/native-rust-plan.md`](../docs/native-rust-plan.md).
Each spike is a standalone crate (own `Cargo.lock`, not a workspace) and uses its own Android package id,
never `com.homeroom.app`.

| Spike | Linux build | Ran in a desktop window | Android APK built | Phone-tested |
|---|---|---|---|---|
| [Slint](slint/) | ✅ | ✅ (typing works) | ✅ built (arm64) | ❌ |
| [Rune](rune/) | ✅ | ❌ (headless snapshots + 2 tests only) | ✅ built (arm64) | ❌ |
| [Dioxus-native](dioxus/) | ✅ | ✅ (typing works) | ✅ built (arm64) | ❌ |
| [NSH](nsh/) | ✅ | ✅ (typing works; fonts load) | ✅ built (arm64) | ❌ |

All four now build an **arm64-v8a APK** (SDK platform 35, NDK r27c, in the Linux sandbox; commands in each README).
**None has been installed or launched**: the sandbox has no `/dev/kvm`, and the Android emulator refuses arm64
images on an x86 host, so there is no way to run them here. Treat "APK built" as "compiles, links and packages
with the right package id", not "works". Each README has an empty results table for the phone run.

Sizes (release, arm64 only): Slint 7.4 MB, NSH 7.5 MB, Dioxus 9.5 MB, Rune 45.7 MB (Rune bundles its Kotlin host,
runtime and a larger native lib; `--compact` may shrink it, untested).
