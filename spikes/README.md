# Toolkit spikes

Four throw-away apps rendering the same screen ([`SPEC.md`](SPEC.md)) to compare no-WebView Rust UI toolkits
for Homeroom on desktop + Android. Plan: [`../docs/native-rust-plan.md`](../docs/native-rust-plan.md).
Each spike is a standalone crate (own `Cargo.lock`, not a workspace) and uses its own Android package id,
never `com.homeroom.app`.

| Spike | Linux build | Ran in a desktop window | Android APK built | Phone-tested |
|---|---|---|---|---|
| [Slint](slint/) | ✅ | ✅ (typing works) | ❌ | ❌ |
| [Rune](rune/) | ✅ | ❌ (headless snapshots + 2 tests only) | ❌ | ❌ |
| [Dioxus-native](dioxus/) | ✅ | ✅ (typing works) | ❌ | ❌ |
| [NSH](nsh/) | ✅ | ✅ (typing works; **custom fonts did not apply**) | ❌ | ❌ |

No Android SDK/NDK was available where these were written, so **no APK has been built for any spike**.
Each README has copy-paste Android commands and an empty results table for the phone run.
