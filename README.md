# Homeroom

A local-first student planner: timetable, homework, exams and attendance. Written in Rust with [Rune](https://github.com/anomalyco/rune): one code base, drawn by the GPU, no webview. Runs on Android and on Linux / Windows desktops. No accounts, no cloud: your data is one JSON file on the device, with export and import as backup.

![license](https://img.shields.io/badge/license-GPL--3.0-blue)

> [!NOTE]
> Homeroom is a side project I build in my free time, with the help of LLMs.

| Today | Timetable | Homework |
|---|---|---|
| ![Today](docs/screenshots/today.png) | ![Timetable](docs/screenshots/timetable.png) | ![Homework](docs/screenshots/homework.png) |

| Exams | Attendance |
|---|---|
| ![Exams](docs/screenshots/exams.png) | ![Attendance](docs/screenshots/attendance.png) |

## Features

- **Today**: greeting, attendance ring, what is due, today's classes with one-tap Present / Late / Absent / Excused, homework due soon, upcoming exams.
- **Timetable**: week grid with a live now-line, a sheet per class (overlap checks), rooms.
- **Homework / Exams**: filters by subject and state, groups (open / done, upcoming / graded), a bell per item.
- **Attendance**: per-subject percentage, skip budget against a target, month calendar, mark any day.
- **Semesters**: each keeps its own subjects and items; load a sample week or start fresh (both can be undone).
- **Reminders**: system notifications for classes (minutes before), homework and exams (days before), also when the app is closed on Android (alarms armed from the Rust plan).
- **Backup**: export and import the whole database as JSON (the format of the earlier Tauri versions works too). Light, dark or system theme.
- Swipe the tab bar to change tabs; swipe a sheet down to close it.

Not ported yet: LAN sync between devices (the old implementation is in the git history at `09448bc`).

## Install

Download from the [Releases](../../releases) page:

- **Android**: `homeroom-arm64-v8a.apk` (Android 8+, 64-bit ARM). It is signed with the same key as the earlier releases (certificate SHA-256 `0716375b8c180f382c6cfdd96bdb8d94685068b0bfb788ee38c117f080a033db`; compare with `apksigner verify --print-certs`), so it installs over them; the old app's data is *not* carried over (see below). If Android says the package conflicts, the APK was signed with a different key: do not uninstall the old app before exporting its data.
- **Linux**: the AppImage, or the tarball.
- **Windows**: the setup `.exe`, or the zip.

### Coming from the Tauri versions (0.1.x)

The new app cannot read the old app's browser storage. Before updating, in the old app open Settings → Backup → **Export**, and after installing the new one use Settings → Backup → **Import…** and pick that file.

## Develop

Toolchain: Rust 1.99.1 (`rust-toolchain.toml`; Rune's `dev` branch pins it) and a C linker (on Windows the MSVC build tools that rustup asks for). The desktop window needs a display; tests and snapshots do not.

```bash
cargo run                      # desktop window
cargo test                     # headless: logic and the UI through Rune's test runtime
cargo clippy --all-targets -- -D warnings

# a screenshot without a display (scenes live in src/lib.rs):
RUNE_DIRS_ROOT=/tmp/hr cargo run --features snapshots -- --scene today --snap /tmp/today.png
```

`RUNE_DIRS_ROOT=<dir>` moves the data file; by default it is `homework.json` in the app's data folder (`~/.local/share/com.homeroom.app` on Linux, `%APPDATA%\com.homeroom.app` on Windows, the app's private storage on Android).

### Android

You need the Android SDK (platform 35, build-tools 35), NDK 27, a JDK, `kotlinc` (2.1) and the Rune CLI at the pinned revision:

```bash
cargo install --git https://github.com/anomalyco/rune --rev <rev in Cargo.toml> rune-cli
export ANDROID_HOME=… ANDROID_NDK_HOME=…
rune android build --release --abi arm64-v8a            # debug-signed APK, for trying it out
```

A release build is signed through `RUNE_ANDROID_KEYSTORE`, `RUNE_ANDROID_STORE_PASS`, `RUNE_ANDROID_KEY_ALIAS` and `RUNE_ANDROID_KEY_PASS`; CI does this from the repository secrets. Package id `com.homeroom.app`, version and versionCode are in `AndroidManifest.xml` (bump `versionCode` with every release; the Tauri releases ended at 1001).

### Desktop packages

```bash
rune bundle --format tar-gz,appimage      # Linux;  win-setup,win-zip on Windows
```

### Releasing

Actions → **Release** → Run workflow, enter the tag. It builds the signed APK, the Linux and Windows packages and publishes the release. The `ci.yml` workflow lints and tests every push.

## Layout

```
src/lib.rs          app state, shell (header, floating tab bar), timers, screenshot scenes
src/ui.rs           palette, shared widgets, sheet motion and swipe-to-dismiss
src/{today,homework,timetable,exams,attendance,settings}.rs   one screen each
src/{subjects,semesters,backup_ui}.rs                         sheets and Settings cards
src/{model,date,study,manage,backup,reminders,background}.rs  pure logic, no UI (tested)
src/os.rs           notifications behind a small interface + the Android JNI glue
src/tests.rs        UI tests through Rune's headless runtime
android/            Kotlin: HomeroomActivity, closed-app reminder receiver and boot receiver
res/                Android launcher icons          assets/  fonts and the desktop icon
docs/NOTES.md       how each web screen maps to the Rust one, and things to know
```

## Licence

GPL-3.0-only, see [LICENSE](LICENSE). Bundled third-party material: see [THIRD_PARTY.md](THIRD_PARTY.md).
