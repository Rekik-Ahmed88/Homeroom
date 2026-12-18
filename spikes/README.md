# Toolkit spikes

Four throw-away apps rendering the same screen ([`SPEC.md`](SPEC.md)) to compare no-WebView Rust UI toolkits
for Homeroom on desktop + Android. Plan: [`../docs/native-rust-plan.md`](../docs/native-rust-plan.md).
Each spike is a standalone crate (own `Cargo.lock`, not a workspace) and uses its own Android package id,
never `com.homeroom.app`.

| Spike | Linux build | Ran in a desktop window | Android APK built | Phone-tested |
|---|---|---|---|---|
| [Slint](slint/) | ✅ | ✅ (typing works) | ✅ built (arm64) | ✅ works after launch fix, #1 passes; dev Slint fixes autocorrect and cursor-drag scroll; Back closes the sheet with a small app-side handler; no touch-scroll in long Notes |
| [Rune](rune/) | ✅ | ❌ (headless snapshots + 3 tests only) | ✅ built (arm64) | ✅ works, #1 passes, rotation fixed (upstream fix; re-tested) |
| [Dioxus-native](dioxus/) | ✅ | ✅ (typing works) | ✅ built (arm64) | ✅ runs; **fails keyboard-covers-field, autocorrect, selection, paste** |
| [NSH](nsh/) | ✅ | ✅ (typing works; fonts load) | ✅ built (arm64) | ✅ works after launch fix; #1 partial; open: no touch-scroll in long Notes |

All four build an **arm64-v8a APK** (commands in each README). Phone results (Samsung SM-S938B, Android 17):
All four run. Slint and NSH crashed at launch in round 1; causes were found from the logcat and fixed (details in their READMEs).
The sandbox itself cannot run any of them (no KVM; the emulator refuses arm64 images on x86).

Sizes (release, arm64 only): Slint 7.4 MB, NSH 7.5 MB, Dioxus 9.5 MB, Rune 45.7 MB (Rune bundles its Kotlin host,
runtime and a larger native lib; `--compact` may shrink it, untested).
