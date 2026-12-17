# Spike: Rune

Same screen as [`../SPEC.md`](../SPEC.md). [`anomalyco/rune`](https://github.com/anomalyco/rune): pure-Rust UI with
its own wgpu renderer, text and layout (no WebView, no Java UI toolkit; a small Kotlin host owns the
`SurfaceView` and the `InputConnection`).

- **Pinned rev:** `c0afcc3f66b9b59cdaa91c6362d74f20266d15b7` on `dev` (Cargo.toml). Rune says: *"Rune is
  pre-release. Pin a rev of `dev`; `dev` is never rewritten."* No tagged releases were found.
- **Toolchain:** `rust-toolchain.toml` pins 1.99.1 (Rune's own pin; edition 2024). rustup installs it
  automatically.
- Licence: Rune is MIT. Maintainers don't accept PRs ("have your agent open an issue").
- Android package id: **`com.homeroom.spike.rune`** (`AndroidManifest.xml`) — never `com.homeroom.app`
  (it would collide with your real app and an uninstall wipes its WebView-stored data; export a backup
  first).
- Android IME: Rune's `RuneInputConnection` implements `InputConnection` directly (composing spans,
  `replaceText`, surrounding-text queries), `RuneActivity` uses `adjustNothing`, and the keyboard height
  is exposed as `Cx::keyboard_inset()` (kept apart from system-bar insets). Per Rune's `ANDROID.md`,
  focused text fields auto-scroll above the keyboard. **Whether that holds on a real phone is what this
  spike is for.**

## What is implemented

Everything in SPEC.md, with these simplifications:

- Date field is a list of 7 relative days (as the spec allows); select is a simple inline list.
- Hold-to-delete uses Rune's `on_long_press` with an 800 ms threshold; while held the label reads
  "Keep holding…" and the button tints — **there is no animated progress fill** in this spike.
- Single-line fields are a bordered box around `text_input(...).single_line()`; in this Rune rev a text
  element's own `.h()` was ignored (field collapsed to one line), so the box owns the height.
- Fonts: static TTF instances in `../assets/`, registered with `AppSpec::fonts`, used by name
  (`Family::Named`).

## Verification status (honest)

| | status |
|---|---|
| `cargo build` on Linux x86_64 (toolchain 1.99.1) | ✅ built (2m34s cold) |
| Headless render, `--snap` (Rune's CPU headless mode, no display needed) | ✅ renders; see `shots/` — light + dark, Fraunces/Figtree load, layout matches SPEC |
| `cargo test --lib` | ✅ 2/2: Save closes the sheet and writes the status; **focused Room field ends above a 300 pt keyboard** (headless layout logic) |
| Run in a real desktop window | ❌ not run (sandbox has no display/GPU) |
| `rune android build --release --abi arm64-v8a` | ✅ **APK built** (45.7 MB, `com.homeroom.spike.rune`, arm64-v8a, `dev.rune.RuneActivity`; 5m17s cold; R8 printed Kotlin-metadata warnings because I used kotlinc 2.1.21 — harmless, or use Kotlin 2.0.x). Installed/launched nowhere |
| On a phone | ❌ not run |

A note from the headless test: the field only ends up above the keyboard when the field is focused
**before** the keyboard inset rises (the real-phone order). Raising the inset first and then tapping left
it covered — so on a phone, watch what happens if the keyboard is already up when you tap into Room
(switching from the Title field is exactly this case).

![light](shots/sheet-light.png) ![dark](shots/sheet-dark.png)

## Desktop

```bash
cd spikes/rune
cargo run                                   # window; headless: cargo run -- --scene sheet --snap /tmp/rune.png
cargo run -- --scene sheet-dark --snap /tmp/rune-dark.png
cargo test --lib
```

Linux needs `libxkbcommon0` and `libwayland-client0` at runtime (loaded via `dlopen`), plus Vulkan or
Rune's software fallback.

## Android (copy-paste, on your machine with the Android SDK/NDK from `scripts/android-env.sh`)

Prereqs per Rune's `ANDROID.md`: SDK platform + build-tools (`aapt2`, `d8`, `zipalign`, `apksigner`),
NDK, and **`kotlinc` + `keytool` on PATH** (JDK). No Gradle.

```bash
source ../../scripts/android-env.sh
rustup target add aarch64-linux-android           # rust-toolchain.toml already lists it
# `cargo install --git … --rev … rune-cli` failed for me ("could not find rune-cli"), so install from a checkout:
git clone https://github.com/anomalyco/rune ~/rune && git -C ~/rune checkout c0afcc3f66b9b59cdaa91c6362d74f20266d15b7
cargo install --path ~/rune/crates/rune-cli --locked
# kotlinc is not in apt (1.3 only): download a release zip from github.com/JetBrains/kotlin and put kotlinc/bin on PATH
cd spikes/rune
rune android build --release --abi arm64-v8a      # signed with a debug/deterministic key
rune android run   --release --abi arm64-v8a      # installs + launches on a connected device
adb logcat -s Rune
```

`rune android build` reads `AndroidManifest.xml` and `rune.toml`. If it can't find the Kotlin host, pass
`--rune-kotlin-dir <rune checkout>/crates/rune/android/src/main/java`. For a smaller APK add `--compact`.

## Results (Samsung SM-S938B, Android 17 (SDK 37), arm64, 4 KB pages; tested by the owner)

**Verdict (owner):** "works; a solid choice". Core keyboard/IME/selection/paste checks ✅ (#1 passes). Back gesture now ✅ after the tap-through fix. Rotation bug fixed by the pin bump (owner re-tested: works). Hold-to-delete, TalkBack and desktop not tested.

**Rotation bug:** portrait → landscape → portrait, the UI is drawn into a narrow strip (~45% of the width, squashed text) until restart. Matches upstream Rune issue fixed in `c0afcc3f` (*honor requested Vulkan swapchain extent on Android rotation*, #8884, merged after the first pin; Samsung phones use Vulkan). The pin was bumped to that commit and **re-tested on the phone: rotation now works**.



| # | Check | Result | Notes |
|---|---|---|---|
| 1 |Keyboard covers Room field?| ✅ |  |
| 2 |Keyboard show/hide| ✅ |  |
| 3 |IME composition (Gboard)| ✅ |  |
| 4 |Caret + selection| ✅ |  |
| 5 |Paste / copy| ✅ |  |
| 6 |Multi-line Notes|  |  |
| 7 |Back gesture| ✅ | The app behaves correctly now |
| 8 |Rotation| ✅ | broke before pin bump (stale Vulkan swapchain size); fixed by upstream #8884 |
| 9 |Hold-to-delete| — |  |
| 10 |Sheet scrolling| ✅ |  |
| 11 |Dark mode| ✅ |  |
| 12 |Fonts| ✅ |  |
| 13 |Cold start (ms)| ✅ | 101 ms (`am start -W` TotalTime) |
| 14 |APK size (MB)| ✅ | 45.7 MB |
| 15 |Idle CPU| ✅ |  |
| 16 |TalkBack| — |  |
| 17 |Desktop| — |  |
