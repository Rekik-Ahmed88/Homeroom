# Plan: moving Homeroom off Tauri/WebView to a native Rust UI

Status: proposal, no code written. Date: 2026-12-16.

## Goal and constraints

- Remove the WebView (Tauri's wry/WebKitGTK/Android WebView) and the JS/React layer. Pure Rust if possible; if not, at least no webview and no Electron.
- Must run on **Linux + Windows desktop** (today: AppImage + NSIS) and **Android** (today: signed arm64 APK, `com.homeroom.app`).
- Keep: local-first data, JSON backup, encrypted LAN sync, reminders, QR pairing.
- App is GPL-3.0-only, so GPL-compatible toolkits are fine.

## What the app actually needs (from reading the code)

| Need | Where today | Difficulty in native Rust |
|---|---|---|
| Text-heavy forms (subject, period, homework, exam, settings) | `components/*-form.tsx`, `ui/input|select|date-field|time-field` | **Hardest on Android**: soft keyboard + IME/composition. This decides the framework. |
| Drawers, bottom sheets, popovers, toasts, hold-to-confirm, app tour | `ui/drawer.tsx` (497 lines), `ui/popover.tsx`, ... | Need building in any toolkit; ~1.5k lines of web UI to redo |
| Timetable week grid with now-line, attendance month calendar, rings/progress | `routes/timetable.tsx`, `attendance.tsx` | Custom drawing/layout; fine in Slint/egui |
| Light/dark theme + 2 bundled fonts (Figtree, Fraunces) | `styles.css`, `lib/theme.ts` | Easy (palette struct + font embedding) |
| Persistence | zustand `persist` -> **WebView localStorage** | Replace with a file in the app data dir |
| LAN sync (X25519 + ChaCha20, `HRM1` protocol) | `src-tauri/src/sync.rs` (684 lines) + `lib/sync.ts` (675) | Already Rust; only the Tauri `State`/`Emitter` glue changes |
| Show a QR code | `qrcode.react` | Easy: `qrcode` crate -> image |
| **Scan a QR with the camera** | `tauri-plugin-barcode-scanner` (ML Kit, native view behind a transparent WebView) | **Hard everywhere**: needs JNI/Kotlin or NDK Camera2 + a Rust decoder (`rqrr`/`rxing`) |
| OS notifications | `plugin-notification`; `reminders.ts` polls **only while the app is open** | Desktop: `notify-rust`. Android: one JNI call (no AlarmManager scheduling needed to match today's behaviour) |
| Open/save backup file | `plugin-dialog` + `plugin-fs` | Desktop: `rfd`. Android: Storage Access Framework via JNI (e.g. `loki-file-access`) |

## Framework survey

"Pure Rust" here means Rust UI code and renderer. Findings come from web searches on 2026-12-16; items marked *unverified* I could not confirm from a primary source.

| Option | Rendering | Android | Desktop | Verdict |
|---|---|---|---|---|
| **Slint** | Own renderer (femtovg/skia/software), declarative `.slint` DSL + Rust | **Officially supported** since 1.3 via `android-activity`; Slint's own viewer app is on F-Droid (1.19.x, Nov 2026). Soft keyboard + preedit handled via a hidden Java view; the mobile guide says the keyboard is opened/hidden automatically on text focus and exposes `virtual-keyboard-size` | Linux/Windows/macOS | **Best fit.** Only toolkit with first-party Android and a real text-input story. Licence: GPL-3.0 option exists (*confirm current terms before committing*) |
| **egui / eframe** | Immediate-mode, wgpu/glow | eframe builds for Android, but native soft-keyboard/IME is weak: third-party `egui_virtual_keyboard` crate exists as a workaround; open 2024 issues about keyboard covering fields | Excellent | Fast to prototype; form-heavy UI on a phone is its weak spot. Fallback candidate |
| **Dioxus Native (Blitz)** | HTML/CSS in Rust (Stylo + Vello), no webview | `dioxus-native` source has Android hooks, but I found **no official status**; Dioxus mobile default is still a WebView (*unverified for native path*) | Yes | Closest to the current React/Tailwind mental model, but too immature on Android to bet on. Spike only if Slint fails |
| **Makepad** | Own GPU DSL | Supported via `cargo-makepad`; used by Robrix (still WIP) | Yes | Viable, but unusual DSL + sparse docs; text input on Android *unverified* |
| **Xilem / Masonry** | Vello | No usable Android story found | Yes | Pre-1.0. No |
| **Iced** | wgpu | README lists desktop + web only | Yes | No (no mobile) |
| **Freya** | Skia | Desktop only per results | Yes | No |
| **GPUI** | GPU | Not a mobile target | Yes | No |
| **Rune** (user's suggestion) | Own GPU renderer, spring animations | Targets macOS/Windows/Linux/**web**; **no Android**. README says pre-release | Yes | Ruled out on Android alone |
| **NativeShell** (user's suggestion) | Flutter engine embedded from Rust | **Desktop only**, experimental, no releases | Yes | Ruled out |
| **Rinf (Flutter UI + Rust logic)** | Flutter (Skia/Impeller), **no WebView** | Yes | Linux/Windows | Meets "no webview", **not pure Rust** (UI is Dart). Now in *maintenance mode*; its own notice points new projects elsewhere. Fallback tier only |
| **Qt bridge for Rust** | Qt Quick | Possible | Yes | Technology preview, needs C++ toolchain; heavy. No |

**Note on naming:** I assumed "native shell" = NativeShell and "rune" = the Rune UI framework. If you meant something else (e.g. Rinf, Rust-with-Kotlin-shell, or the Rune scripting language), say so and I'll redo that row.

## Recommendation

1. **Primary: Slint** (Rust + `.slint` UI) for both desktop and Android.
2. **Do not commit until a spike passes** (Phase 1) — the Android keyboard/IME test is the deciding risk.
3. **If Slint fails the spike:** try egui (+ virtual keyboard workaround) or Dioxus Native, in that order; if neither works, the honest "no webview, not pure Rust" fallback is Flutter + Rinf, or a thin Kotlin/Jetpack Compose shell on Android around a shared Rust core.
4. **Whatever the toolkit, camera QR scanning and OS notifications on Android are the only parts that cannot be pure Rust** (JNI to a few Android APIs). Budget for a small Kotlin/Java shim there; that's normal for every toolkit above.

## Phases

### Phase 0 — Freeze compatibility (no code)
- **Backup JSON format** (`lib/backup.ts`) and **sync wire protocol** (`HRM1`, `sync.rs`, message shapes in `lib/sync.ts`/`merge.ts`) stay byte-compatible so old (Tauri) and new builds can import/sync with each other during the transition.
- Keep `applicationId` `com.homeroom.app` and the release keystore so the new APK installs as an **update**; keep the deterministic `versionCode` scheme.
- **Data migration:** existing data lives in WebView localStorage, which a native app cannot read. Ship one last Tauri release that can export to a file (already possible via backup), and have the new app's first run offer "Import backup" (and/or LAN-sync from the old app — the protocol is compatible, so this is free).

### Phase 1 — Spike (1–2 days per candidate)
Build one throwaway app per candidate (Slint first): a drawer containing a form with text fields, a date field, a select, and a hold-to-confirm button; Figtree/Fraunces fonts; dark mode. Build an **APK, run on a real phone**, and check: soft-keyboard open/close, field scrolled into view above the keyboard, autocorrect/composition (Gboard), selection handles, paste, rotation, back gesture, and draw performance. Plus on desktop Linux and Windows. Pass/fail decides the framework.

### Phase 2 — `homeroom-core` crate (framework-agnostic, headless-testable)
Port the ~2.5k lines of non-UI TypeScript to a plain Rust crate with unit tests:
`types`, `store` (CRUD, semesters, tombstones), `merge` (commutative merge), `selectors`, `dates`, `semesters`, `sample-data`, `reminders` (pure "what is due now"), `backup` (serde, same JSON), and `sync` orchestration. Move `sync.rs` in with the Tauri `State`/`Emitter` coupling replaced by a channel/callback. Persistence = atomic JSON file write in the platform data dir. Port-time check: round-trip real exported backups and cross-sync against the old build to prove compatibility.

### Phase 3 — Screens
Theme/palette + components first (button, input, select, date/time field, switch, progress, badge, toast, drawer/sheet, popover), then screens in order of dependency: shell + Today, Subjects/Timetable, Homework, Exams, Attendance, Settings (appearance, semesters, reminders, backup, danger zone), app tour. ~6k lines of TSX/CSS to re-express; expect this to be the bulk of the effort.

### Phase 4 — Platform features
- Desktop: `rfd` file dialogs, `notify-rust` notifications, single-instance/window sizing.
- Android: JNI shim for notifications + notification permission, Storage Access Framework picker for backup, back-gesture handling, safe-area/insets.
- **QR pairing, de-risked:** ship pairing with **manual code + address entry first** (the protocol already uses a typed pairing code), show the QR on the host. Add camera scanning last: NDK Camera2 `ImageReader` -> `rxing`/`rqrr`, or a tiny Kotlin CameraX activity returning the string over JNI.

### Phase 5 — Packaging and CI
Replace `tauri build`, `tauri android build`, `scripts/prepare-android.sh` (ML Kit pins, ProGuard rules, manifest CAMERA patch), `patch-android-manifest.sh`, `build-appimage.sh` and the Release workflow with `cargo-apk`/`xbuild`/Gradle + AppImage/NSIS (or `cargo-packager`). Delete `src/`, `vite`, `package.json`, `src-tauri/capabilities`. The ML Kit workarounds go away unless the camera path keeps ML Kit.

## Risks and open questions

- **Android text input quality** is the single biggest risk (see Phase 1). A passing desktop prototype proves nothing here.
- **Accessibility** (screen readers) in custom-rendered toolkits is weaker than a WebView's; decide whether that matters for you.
- **Rendering/fonts on old Android GPUs**; software renderer fallback needs testing.
- **Effort:** realistically a rewrite of the UI (~6k lines) plus a straightforward core port (~2.5k). Not a mechanical conversion.
- Several claims above are *unverified* (Slint's current licence terms, Blitz/Makepad Android maturity). They get checked in Phase 1 before any commitment.
- Questions for you: which Android versions to support (affects NDK/min SDK)? Is arm64-only still fine? Is accessibility a requirement? OK to ship manual pairing before camera scan? Is a Kotlin shim acceptable if pure Rust proves impossible for camera/notifications?

## Sources

- Slint Android guide: https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/android/
- Slint general mobile guide: https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/general/
- Slint Android port (NLnet): https://nlnet.nl/project/SlintAndroid/
- Dioxus Native / Blitz: https://github.com/DioxusLabs/blitz
- egui Android keyboard workaround: https://lib.rs/crates/egui_virtual_keyboard
- Rune (pre-release): https://braindetox.kr/en/posts/rune_rust_native_gpu_ui_framework.html
- NativeShell: https://github.com/nativeshell/nativeshell
- Rinf (maintenance mode): https://github.com/cunarist/rinf
- Rust GUI comparison: https://ruststudio.org/rust-gui-framework-comparison
- Rust Android file picker options: https://docs.rs/loki-file-access
