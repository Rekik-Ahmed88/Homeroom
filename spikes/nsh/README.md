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
| `nsh run --target android` / APK | ❌ **not attempted** (sandbox has no Android SDK/NDK; the `nsh` CLI was not run) |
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
nsh run --target android                    # build + install + launch on a connected device/emulator
nsh package --target android                # produce an installable package (see `nsh package --help`)
adb logcat | grep -iE 'nsh|homeroom'
```

If a flag has moved in your `nsh` version, `nsh --help` / `nsh run --help` are authoritative; I read
these commands from the repo's docs, not from a successful run.

## Results (fill in on a phone; see SPEC.md checklist)

| # | Check | Result | Notes |
|---|---|---|---|
| 1 | Keyboard covers Room field? | | |
| 2 | Keyboard show/hide | | |
| 3 | IME composition (Gboard) | | |
| 4 | Caret + selection | | |
| 5 | Paste / copy | | |
| 6 | Multi-line Notes | | |
| 7 | Back gesture | | |
| 8 | Rotation | | |
| 9 | Hold-to-delete | | |
| 10 | Sheet scrolling | | |
| 11 | Dark mode | | |
| 12 | Fonts | | |
| 13 | Cold start (ms) | | |
| 14 | APK size (MB) | | |
| 15 | Idle CPU | | |
| 16 | TalkBack | | |
| 17 | Desktop | | |
