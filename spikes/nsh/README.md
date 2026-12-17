# Spike: NSH (Native Shell)

Same screen as [`../SPEC.md`](../SPEC.md). [`longbridge/nsh`](https://github.com/longbridge/nsh)
(Apache-2.0, v0.10.0 on crates.io): a **Rust-only** app whose UI is mapped onto the *platform's own native
views* (Android `EditText`/`StaticLayout`, GTK 4.14+ on Linux, Win32, AppKit) — no WebView, no custom
renderer. That is the biggest conceptual difference from the other three spikes: text input, IME,
selection and the keyboard are the OS's own widgets.

- **Pinned:** `nsh-core`/`nsh-base`/`nsh-platform-*` `=0.10.0`; keep the `nsh` CLI at the same version.
- Android package id: **`com.homeroom.spike.nsh`** (`nsh.json`) — never `com.homeroom.app` (it would
  collide with your real app and an uninstall wipes its WebView-stored data; export a backup first).
- Docs live in the repo under `website/` (nsh.dev itself isn't reachable from the sandbox).

## What is implemented

Everything in SPEC.md using NSH's `input()`, `select()`, `sheet()`, `switch()`, `scroll()` elements
and `AdaptiveColor` palette (dark toggle via `set_color_scheme`). Date field is a select of 7 relative
days. Hold-to-delete uses `long_press_delay(800.0)`; no animated progress fill. Fonts are static TTFs
registered with `asset!(...)` `FontAsset`s.

## Verification status (honest)

| | status |
|---|---|
| `cargo build` on Linux x86_64 (GTK 4 backend; needs GTK4 dev libs) | ✅ compiled (3m24s cold) |
| Run on a Linux desktop | ✅ ran in a real GTK window (Xvfb): main page + sheet (native `sheet()`) render; tapping opens the sheet; **typing into Title works** |
| **Fonts** | ✅ Fraunces heading + Figtree body load under `cargo run` (see below for the cause of the earlier failure) |
| Keyboard-avoidance/IME | ❌ not testable on desktop |
| `nsh package --target android --abi arm64-v8a` | ✅ **APK built** (7.5 MB, `com.homeroom.spike.nsh`, arm64-v8a, `com.longbridge.nsh.AppActivity`; nsh-cli 0.10.0; 13m45s cold incl. the nsh runtime crate). Needed the manual runtime step below. **crashed at launch on the phone** (SM-S938B, Android 17): `UnsatisfiedLinkError: No implementation found for Native.setMediaSession`. Cause (my mistake): the Java runtime (`classes.dex`) came from NSH's main branch while the native library is the published 0.10.0. Rebuilt the dex from the 0.10.0 crate's own `java/` sources; rebuilt APK **not yet tested on the phone**. `nsh run` not tried |
| On a phone | ❌ not run |

![sheet](shots/sheet-light.png)

**Fonts under plain `cargo run`:** `asset!` only declares a font; the engine registers it from the registry that
`#[native_module]` fills with `assets!()`, and reads it through an asset base. `nsh run` / `nsh package` wire both up.
A hand-written `main.rs` must do it itself, which `src/main.rs` now does (`set_ui_sets` with this crate's `registry()`, plus
`AssetBase::Directory` pointing at a dir holding `@homeroom-spike-nsh/` -> `assets/`). Without that the fonts silently
fell back to a system sans, with no log line. The `nsh` CLI path on Android is expected to handle this, but I haven't run it.

## Desktop

```bash
cd spikes/nsh
cargo run            # GTK 4.14+ required (sudo apt install libgtk-4-dev on Debian/Ubuntu)
```

## Android (copy-paste, on your machine with the Android SDK/NDK from `scripts/android-env.sh`)

```bash
source ../../scripts/android-env.sh        # JAVA_HOME / ANDROID_HOME / NDK_HOME
rustup target add aarch64-linux-android
cargo install nsh-cli --version 0.10.0      # provides the `nsh` command
cd spikes/nsh
# The crates.io CLI has no prebuilt Android runtime (it looks for it under ~/.cargo/android/bin and, I
# assume, would download it from the blocked nsh.dev). Build the Java half (classes.dex) from an nsh checkout:
git clone --depth 1 https://github.com/longbridge/nsh ~/nsh                       # I used a default-branch checkout whose Cargo.toml says 0.10.0
# IMPORTANT: the Java half must match the 0.10.0 crates. Use the Java sources shipped in the crates.io package, not the checkout's:
rm -rf ~/nsh/crates/nsh-platform-android/java && cp -r ~/.cargo/registry/src/*/nsh-platform-android-0.10.0/java ~/nsh/crates/nsh-platform-android/java
(cd ~/nsh && cargo xtask android --release --dex-only)                         # -> ~/nsh/target/android/release
mkdir -p ~/nsh-runtime/android && cp -r ~/nsh/target/android/release ~/nsh-runtime/android/release
export NSH_RUNTIME=~/nsh-runtime
nsh package --target android --abi arm64-v8a -o out   # signed with the debug key; the .apk lands in out/
adb install -r "out/Homeroom Spike (NSH).apk"
adb logcat | grep -iE 'nsh|homeroom'
# `nsh run --target android` (dev loop on a connected device) is untested.
```

I ran `nsh package` as above (with scratch paths instead of `~`). `nsh --help` is authoritative if a flag has moved.

## Results (Samsung SM-S938B, Android 17 (SDK 37), arm64, 4 KB pages; tested by the owner)

**Verdict (owner):** "also a solid choice", works after the launch fix. IME, selection, paste, back, rotation, hold-to-delete all ✅ — the native-widget approach shows. Issues: **keyboard check partial (⚠️)**: the page scrolls up but the Room field is still under the keyboard; scrolling *inside the Notes field* (long text, scrollbar visible) back toward the top closes the sheet (cause not yet found: `closeOnSwipe` defaults to false in NSH, so it isn't the swipe-to-dismiss gesture; the app now prints the close reason (`OpenChangeReason`) in the status line, retest pending).


| # | Check | Result | Notes |
|---|---|---|---|
| 1 | Keyboard covers Room field? | ⚠️ | The page does go up but still under the keyboard |
| 2 | Keyboard show/hide | ✅ |  |
| 3 | IME composition (Gboard) | ✅ |  |
| 4 | Caret + selection | ✅ |  |
| 5 | Paste / copy | ✅ |  |
| 6 | Multi-line Notes | ⚠️ | A touch-drag inside a long Notes does not scroll it; it scrolls only by dragging the cursor handle. (The sheet-closing symptom was not seen in the round-4 recording.) |
| 7 | Back gesture | ✅ |  |
| 8 | Rotation | ✅ |  |
| 9 | Hold-to-delete | ✅ |  |
| 10 | Sheet scrolling | ✅ |  |
| 11 | Dark mode | ✅ |  |
| 12 | Fonts | ✅ |  |
| 13 | Cold start (ms) | — | not tested but feels a bit faster than the other.(pretty negligible advantage) |
| 14 | APK size (MB) | ✅ | 7.5 MB |
| 15 | Idle CPU | — |  |
| 16 | TalkBack | — |  |
| 17 | Desktop | — |  |

### Round-4 findings (owner screen recording)

- The sheet did not close while scrolling Notes in the recording; the close-reason status line was not triggered.
- Scrolling a long Notes works only by dragging the text-cursor handle, not by dragging the text.
