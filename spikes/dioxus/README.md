# Spike: Dioxus (native renderer, no WebView)

Same screen as [`../SPEC.md`](../SPEC.md). Dioxus's default renderer is a WebView; this spike instead uses
**Blitz** (`dioxus-native`), the experimental wgpu-based HTML/CSS renderer. Dioxus's own mobile docs
confirm both modes: "rendered with either the platform's WebView or experimentally with WGPU".

- **Pinned:** `dioxus-native =0.8.0-alpha.4` (newest published native renderer; 0.7.10 is the newest
  non-alpha). Blitz is beta (winit 0.31 beta underneath): expect API churn and CSS gaps.
- Licence: Dioxus/Blitz are MIT/Apache-2.0; fine under GPL-3.0-only.
- Android package id: **`com.homeroom.spike.dioxus`** — never `com.homeroom.app` (it would collide with
  your real app and an uninstall wipes its WebView-stored data; export a backup first).
- Android: NativeActivity via `android-activity` + `dioxus_native::set_android_app` (same shape as
  Blitz's own `todomvc` example). **Keyboard/IME handling in Blitz on Android is unverified by me** — that
  is the thing to watch on a phone.

## What is implemented

Everything in SPEC.md, as an `rsx!` app with CSS embedded in Rust. Differences forced by Blitz's CSS
status (checked against its status page): no CSS custom properties or `@media` assumed, so the palette is
substituted into the stylesheet in Rust (dark toggle re-renders it); `overflow-y: scroll` instead of
`auto`; the date field is a list of 7 relative days; select is an inline list; fonts are static TTFs
embedded as base64 `@font-face` data URIs. Hold-to-delete is timer-driven (800 ms). One layout bug
found while testing: flex children of the scrolling sheet shrank to ~20 px until given
`flex-shrink: 0` (Blitz honours flex-shrink in a scroll container, so fix explicitly).

## Verification status (honest)

| | status |
|---|---|
| `cargo build` on Linux x86_64 (default `vello-gpu`) | ✅ compiled (2m44s cold) |
| Run on a Linux desktop | ✅ ran in a real X11 window (Xvfb, software GL): main page + sheet render, **Fraunces/Figtree load**, tapping opens the sheet, **typing into Title works** (needed `xdotool windowfocus`) |
| Other renderer features (`skia`, `cpu`, `cpu-softbuffer`, `vello`) | ⚠️ declared in Cargo.toml, **not built** |
| Keyboard-avoidance/IME | ❌ not testable on desktop |
| `cargo apk build --release --lib --target aarch64-linux-android` | ✅ **APK built** (9.5 MB, `com.homeroom.spike.dioxus`, arm64-v8a, NativeActivity, minSdk 26; default `vello-gpu`; 3m42s cold). Only the default renderer was built. Installed/launched nowhere |
| On a phone | ❌ not run |

![main](shots/main-light.png) ![sheet](shots/sheet-light.png) ![typed](shots/typed-title.png)

## Desktop

```bash
cd spikes/dioxus
cargo run            # window opens; resize it; try the sheet
```

## Android (copy-paste, on your machine with the Android SDK/NDK from `scripts/android-env.sh`)

```bash
source ../../scripts/android-env.sh        # JAVA_HOME / ANDROID_HOME / NDK_HOME
rustup target add aarch64-linux-android
cargo install cargo-apk
cd spikes/dioxus
# one-off throwaway signing key (cargo-apk refuses --release without one):
keytool -genkeypair -keystore ~/spike-debug.keystore -storepass android -keypass android -alias androiddebugkey \
  -dname "CN=Android Debug,O=Android,C=US" -keyalg RSA -keysize 2048 -validity 10000
export CARGO_APK_RELEASE_KEYSTORE=~/spike-debug.keystore CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android
cargo apk build --release --lib --target aarch64-linux-android   # APK in target/release/apk/
cargo apk run --release --lib --target aarch64-linux-android      # install + launch (com.homeroom.spike.dioxus)
adb logcat | grep -iE 'blitz|dioxus|vello|wgpu|panic'
```

If the GPU path crashes or renders black on your phone, switch renderer (Blitz's Android browser defaults
to skia) and re-test:

```bash
cargo apk run --release --lib --target aarch64-linux-android --no-default-features --features skia
cargo apk run --release --lib --target aarch64-linux-android --no-default-features --features cpu
```

## Results (Samsung SM-S938B, Android 17 (SDK 37), arm64, 4 KB pages; tested by the owner)

**Verdict:** the keyboard-avoidance check (#1) **fails**, and Samsung-keyboard autocorrect, caret/selection and copy/paste do not work (checks 3–5) — as expected for a pre-1.0 renderer whose Android text input I could not verify. Rendering, fonts, scrolling, dark mode, rotation and performance are fine. Back closes the keyboard but not the sheet. Hold-to-delete works with a glitch (not described). Not tested: TalkBack, desktop. Checks 13 and 15: cold start TotalTime in ms, idle CPU judged OK.


| # | Check | Result | Notes |
|---|---|---|---|
| 1 |Keyboard covers Room field?| ❌ |  |
| 2 |Keyboard show/hide| ✅ |  |
| 3 |IME composition (Gboard)| ❌ | I am using samsung keyboard and autocorrect is not working |
| 4 |Caret + selection| ❌ |  |
| 5 |Paste / copy| ❌ |  |
| 6 |Multi-line Notes| ✅ |  |
| 7 |Back gesture| ⚠️ | Closes the keyboard but not the sheet |
| 8 |Rotation| ✅ |  |
| 9 |Hold-to-delete| ⚠️ |  |
| 10 |Sheet scrolling| ✅ |  |
| 11 |Dark mode| ✅ |  |
| 12 |Fonts| ✅ |  |
| 13 |Cold start (ms)| ✅ | 83 ms (`am start -W` TotalTime) |
| 14 |APK size (MB)| ✅ | 9.5 MB |
| 15 |Idle CPU| ✅ |  |
| 16 |TalkBack| — |  |
| 17 |Desktop| — |  |
