# Spike: Slint

Same screen as [`../SPEC.md`](../SPEC.md). Slint dev head `7f1c0e2` (1.20.0-dev; 1.19.1 was the first round), `.slint` UI + Rust glue.

- Licence: Slint 1.19.1 is `GPL-3.0-only OR Royalty-free-2.0 OR Software-3.0` (read from the crate's
  `Cargo.toml`), so the GPL option is compatible with Homeroom (GPL-3.0-only).
- Android package id: **`com.homeroom.spike.slint`** — never `com.homeroom.app` (that would collide with
  your real app and an uninstall wipes its WebView-stored data; export a backup first).
- Android activity: Slint's backend needs `android.app.NativeActivity` (not GameActivity).
  Soft keyboard + preedit go through Slint's android-activity backend; the `Flickable` in the sheet
  subtracts the virtual keyboard and scrolls the focused field into view (`i-slint-core`
  `Flickable::geometry_without_virtual_keyboard`). **Whether that is good enough on a real phone is the
  thing this spike exists to find out.**

## What is implemented

Everything in SPEC.md except:

- Date field is a popover list of 7 relative days (as the spec allows), not a calendar.
- The hold-to-delete progress fill is driven by a Rust `Timer` (16 ms ticks, 800 ms hold).
- Select uses Slint's std-widgets `ComboBox`; text fields use `LineEdit` / `TextEdit` (so IME/selection
  behaviour is Slint's own, not custom).
- Fonts: static TTF instances in `../assets/` (Figtree Regular/SemiBold, Fraunces SemiBold).

## Verification status (honest)

| | status |
|---|---|
| `cargo build` on Linux x86_64 (Slint 1.19.1, default winit + femtovg backend) | ✅ compiled (2m06s cold) |
| Run on a Linux desktop | ✅ ran in a real X11 window (Xvfb, software rendering): main page + sheet render, Fraunces/Figtree load, tapping opens the sheet, **typing into Title works** (`xdotool`; see `shots/`) |
| Desktop only: keyboard-avoidance/IME | ❌ not testable on desktop (no soft keyboard) |
| `cargo apk build --release --lib --target aarch64-linux-android` | ✅ **APK built** (7.4 MB, `com.homeroom.spike.slint`, arm64-v8a, NativeActivity, minSdk 26; cargo-apk 0.10.0, **NDK r30 required**, platform 35; 2m11s cold) — **crashed at launch on the phone** (SM-S938B, Android 17): `UnsatisfiedLinkError … cannot locate symbol _ZNSt6__ndk113__hash_memoryEPKvm`. Cause: the Skia prebuilt that Slint's Android backend always links references that libc++ function; NDK r27c, r28c and r29 libc++ do not define it. Worked around by defining it in `src/lib.rs`; later replaced by building with NDK r30 (see Round 5) |
| On a phone | ❌ not run |

![main](shots/main-light.png) ![sheet](shots/sheet-light.png) ![typed](shots/typed-title.png)

## Desktop

```bash
cd spikes/slint
cargo run            # window opens; resize it; try the sheet
```

## Android (copy-paste, on your machine with the Android SDK/NDK from `scripts/android-env.sh`)

```bash
source ../../scripts/android-env.sh        # JAVA_HOME / ANDROID_HOME / NDK_HOME
rustup target add aarch64-linux-android
cargo install cargo-apk                    # or cargo-apk2; Slint's docs also list cargo-ndk + gradle and xbuild
cd spikes/slint
# one-off throwaway signing key (cargo-apk refuses --release without one):
keytool -genkeypair -keystore ~/spike-debug.keystore -storepass android -keypass android -alias androiddebugkey \
  -dname "CN=Android Debug,O=Android,C=US" -keyalg RSA -keysize 2048 -validity 10000
export CARGO_APK_RELEASE_KEYSTORE=~/spike-debug.keystore CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android
cargo apk build --release --lib --target aarch64-linux-android   # APK in target/release/apk/
# install on a connected phone (id: com.homeroom.spike.slint):
cargo apk run --release --lib --target aarch64-linux-android
adb logcat | grep -i slint
```

cargo-apk reads `[package.metadata.android]` in `Cargo.toml` (package id, label, SDK levels,
`window_soft_input_mode = "adjustResize"`). If the keyboard covers the Room field, try
`adjustPan` / `adjustNothing` there and re-test — that setting interacts with Slint's own inset handling.

## Results (Samsung SM-S938B, Android 17 (SDK 37), arm64, 4 KB pages; tested by the owner)

**Verdict (owner):** works after the launch fix. ✅ on IME, selection, paste, rotation, hold-to-delete, scrolling, dark mode, fonts. Issues: scrolling *inside the Notes field* (long text, scrollbar visible) back toward the top closed the sheet, and Back closes the whole app instead of the sheet. Keyboard-covers-Room (#1, the key check) ✅. *The scroll-closes-sheet bug was diagnosed by reading the UI (not reproduced): touches landing on no control fell through to the scrim's click handler; an absorbing `TouchArea` under the sheet did not obviously cure it, so the scrim's tap area now ends where the sheet begins (touches inside the sheet cannot reach it), and the app prints *why* the sheet closed in the status line; not yet re-tested. Back handling not addressed.*


| # | Check | Result | Notes |
|---|---|---|---|
| 1 |Keyboard covers Room field?| ✅ | Flickable subtracts the keyboard and scrolls the focused field into view |
| 2 | Keyboard show/hide | ✅ |  |
| 3 | IME composition (Gboard) | ❌ | With autocorrect/suggestions on, typing in Notes duplicates the in-progress word ("R" → "RRa" → "RRaRan"…); seen in a screen recording. Bug is in Slint 1.19.1's Android IME bridge, not app code (open upstream IME issues exist, e.g. composing-text reporting). Not checked whether Title is affected. Severity is the owner's call (was ✅ before this recording). |
| 4 | Caret + selection | ✅ |  |
| 5 | Paste / copy | ✅ |  |
| 6 | Multi-line Notes | ⚠️ | A touch-drag inside a long Notes cannot scroll it (sheet no longer closes after the scrim fix). |
| 7 | Back gesture | ✅ | Needs app code: Slint hands Android Back to the app as a key event (`U+F748`) and exits if nothing handles it. A root `FocusScope` closes the sheet on it (400 ms duplicate guard). Phone-verified on the dev build. |
| 8 | Rotation | ✅ |  |
| 9 | Hold-to-delete | ✅ |  |
| 10 | Sheet scrolling | ✅ |  |
| 11 | Dark mode | ✅ |  |
| 12 | Fonts | ✅ |  |
| 13 | Cold start (ms) | — | not tested but feels instant |
| 14 | APK size (MB) | ✅ | 7.4 MB |
| 15 | Idle CPU | — |  |
| 16 | TalkBack | — |  |
| 17 | Desktop | — |  |

### Round-4 findings (owner screen recordings)

- Sheet no longer closes while scrolling Notes (scrim tap area now ends at the sheet).
- **Touch-drag in Notes doesn't scroll it** (a drag moves the caret/selection instead).
- **Autocorrect bug**, see check 3. Back exits the app, see check 7.
- Upstream: Slint's own tracker has an issue titled *"Android: app crashes at startup with NDK < r30 since skia 0.157 (undefined libc++ symbols)"* (closed) — the same crash I worked around with the `__hash_memory` shim; per the title, building with NDK r30+ is the proper fix (not tried; NDK r30 not installed here).

### Round 5: launch crash properly fixed with NDK r30

`cargo apk build` with **NDK r30.0.16248370** links `__hash_memory` from its libc++ (r27c, r28c and r29 do not provide it), so the app-side shim added in round 2 was removed and the APK has no undefined `__ndk1` symbols (checked with `llvm-nm`). Matches the upstream issue *"Android: app crashes at startup with NDK < r30 since skia 0.157"*. On-phone retest of this build: pending.

### Round 6: dev pin is now the default; Back handling

`Cargo.toml` now pins Slint's development head `7f1c0e25da6ae02d5c5dbfedf2e6549d2f90c1a6` (1.20.0-dev, GPL option). Phone result (owner): the **autocorrect duplication is fixed** and long Notes can be scrolled by dragging the cursor (same as NSH). **Back from the sheet still exited the app**, so `ui/app.slint` now wraps the screen in a root `FocusScope` that, while the sheet is open, handles the Back key (Slint delivers Android Back as key text `U+F748`; Escape also works on desktop), closes the sheet and returns `accept`. A 400 ms guard swallows a second Back event (upstream reports Android 16+ can deliver one gesture twice). The status line reads *Sheet closed by: Back* when the handler fires. Verified on desktop with Escape and **on the phone (owner): Back now closes the sheet.**
