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
| **Dioxus** (`dioxuslabs/dioxus`) | Two paths. **Default: system WebView.** **Experimental: Blitz native renderer** (HTML/CSS via Stylo + Taffy + Vello, optional Skia backend), no webview | **Confirmed on the 0.7 mobile docs page:** "Mobile apps are rendered with either the platform's WebView or experimentally with WGPU"; Android toolchain setup + `dx serve` documented. Source check: `blitz-shell`/`dioxus-native` depend on `android-activity` and expose `set_android_app`, so the native path is *wired* for Android (winit + android-activity). Blitz README: "beta ... many bugs and missing features" | Yes (native path experimental; desktop docs say a Blitz-based renderer is a *future* plan) | **Viable experimental candidate, and the closest to the current React/Tailwind code** (RSX components, CSS styling). Open risks, none confirmed: Android soft-keyboard/IME (Blitz calls winit's IME API, which has had limited Android support), HTML form controls (listed as a *goal* only), Tailwind v4 on Blitz (status page lists flex/grid/position/transform/@font-face/box-shadow as supported; I could not find custom properties, `transition`, `animation` or `@media` on the page I could read, so Tailwind's CSS variables are unverified), no `overflow:auto`, no scroll-snap, `position:sticky` in progress |
| **Makepad** | Own GPU DSL | Supported via `cargo-makepad`; used by Robrix (still WIP) | Yes | Viable, but unusual DSL + sparse docs; text input on Android *unverified* |
| **Xilem / Masonry** | Vello | No usable Android story found | Yes | Pre-1.0. No |
| **Iced** | wgpu | README lists desktop + web only | Yes | No (no mobile) |
| **Freya** | Skia | Desktop only per results | Yes | No |
| **GPUI** | GPU | Not a mobile target | Yes | No |
| **Rune** (`anomalyco/rune`) | Pure Rust, own wgpu renderer/text/layout/springs, **no webview** | **Yes, first-class**: draws into a `SurfaceView` over JNI; `TextEdit` with a real Android `InputConnection` bridge (composing spans, `replaceText`, surrounding text, keyboard inset); SAF pickers, biometrics, widgets, deep links; `rune android build` makes a signed APK **without Gradle** (needs SDK, NDK, `kotlinc`, `keytool`) | Linux (X11+Wayland, AT-SPI2 a11y), Windows (Win32), macOS | **Strongest pure-Rust candidate.** MIT. README: "pre-release. Pin a rev of `dev`"; no tagged releases found; maintainers don't take PRs. **My earlier "no Android" verdict was wrong** (it came from a secondary summary) |
| **NSH / Native Shell** (`longbridge/nsh`; *not* the older Flutter "NativeShell" I mixed it up with) | Native platform widgets: Android views + `StaticLayout`, GTK 4 + Pango, Win32 + Direct2D/DirectWrite; GPUI also on Linux. No webview | Android 8+ (API 26+) via `NshView` in `nsh.aar` (Java/Kotlin host) | Linux (GTK 4.14+), Windows 10 1809+, macOS, iOS, web | Real native look + platform text input, Apache-2.0, very active (4.8k stars, commits on 2026-12-16). Apps can be **TSX on QuickJS**, mixed, or **Rust-only** ("no JavaScript VM") — you'd use the Rust template. Not "pure Rust rendering": it drives native views through a Java layer. Maturity label, IME behaviour and Android build details unconfirmed (nsh.dev docs unreachable) |
| **Rinf (Flutter UI + Rust logic)** | Flutter (Skia/Impeller), **no WebView** | Yes | Linux/Windows | Meets "no webview", **not pure Rust** (UI is Dart). Now in *maintenance mode*; its own notice points new projects elsewhere. Fallback tier only |
| **Qt bridge for Rust** | Qt Quick | Possible | Yes | Technology preview, needs C++ toolchain; heavy. No |

**Correction (2026-12-16, after you gave me the real repos):** my first pass dismissed "Rune" and "NativeShell" from search-engine summaries of *different projects*. The repos you named are `anomalyco/rune` and `longbridge/nsh`; both support Android and are now first-class candidates. Reports come from reading each README (and Rune's ANDROID.md); I have not built or run either.

## Recommendation

You're open to experimental, so the shortlist is a three-way spike, ranked by fit:

1. **Rune** — the only pure-Rust option that documents an Android text-input bridge (`InputConnection`), the thing this form-heavy app depends on. Highest upside; highest risk (pre-release, git-pinned, no PRs accepted, unknown Android min API). Not confirmed from the docs: OS notifications, camera/QR, file *save* dialog on desktop.
2. **Slint** — the mature, stable pick (official Android since 1.3, IME via hidden Java view, F-Droid-shipped viewer). UI is the `.slint` DSL, not Rust code. The safe fallback if Rune's Android feels rough. Licence terms to confirm.
3. **NSH (Rust template)** — real native widgets and OS text input, Apache-2.0, very active. Not pure Rust rendering (Java host layer), and I'd avoid its TSX/QuickJS mode since you want to leave JS behind. Good if native look-and-feel/accessibility matters more than purity.

4. **Dioxus + Blitz** (experimental native path) — added to the spike on your pointer. Biggest reuse of the current UI idioms (CSS, component model), weakest on Android text input and form controls; worth a time-boxed spike, not a bet.

Not recommended: egui (weak Android IME), Iced/Xilem/Freya/GPUI (no Android). Flutter+Rinf remains the "no webview, not pure Rust" safety net.

Whichever wins, **camera QR scanning and OS notifications on Android will need a small JNI/Kotlin shim** unless the chosen toolkit already exposes them.

## Phases

### Phase 0 — Freeze compatibility (no code)
- **Backup JSON format** (`lib/backup.ts`) and **sync wire protocol** (`HRM1`, `sync.rs`, message shapes in `lib/sync.ts`/`merge.ts`) stay byte-compatible so old (Tauri) and new builds can import/sync with each other during the transition.
- Keep `applicationId` `com.homeroom.app` and the release keystore so the new APK installs as an **update**; keep the deterministic `versionCode` scheme.
- **Data migration:** existing data lives in WebView localStorage, which a native app cannot read. Ship one last Tauri release that can export to a file (already possible via backup), and have the new app's first run offer "Import backup" (and/or LAN-sync from the old app — the protocol is compatible, so this is free).

### Phase 1 — Spike (1–2 days per candidate)
Build one throwaway app per candidate (Rune, Slint, NSH-Rust, Dioxus-native; same spec for all): a drawer containing a form with text fields, a date field, a select, and a hold-to-confirm button; Figtree/Fraunces fonts; dark mode. Build an **APK, run on a real phone**, and check: soft-keyboard open/close, field scrolled into view above the keyboard, autocorrect/composition (Gboard), selection handles, paste, rotation, back gesture, and draw performance. Plus on desktop Linux and Windows. Also record: APK size, cold-start time, build setup pain, and whether notifications / file open+save / camera are reachable. Pass/fail decides the framework.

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

## Spike results (one phone: Samsung SM-S938B, Android 17; single tester)

Details and per-check notes: [`spikes/README.md`](../spikes/README.md) and each spike's README. Interim read, not a final decision:

| | Keyboard covers field (#1) | IME / autocorrect | Selection / paste | Back | Rotation | Notable problems |
|---|---|---|---|---|---|---|
| Rune | ✅ | ✅ | ✅ | ✅ (after tap-through fix) | ✅ (after upstream fix, pin bump) | 45.7 MB APK; pre-release framework |
| NSH | ⚠️ page scrolls but field still under keyboard | ✅ | ✅ | ✅ | ✅ | long Notes only scrolls via cursor handle |
| Slint (dev head) | ✅ | ✅ (1.19.1 duplicated text; fixed on dev) | ✅ | ✅ (needs an app-side Back handler) | ✅ | no touch-scroll in long Notes (cursor-drag works); needs NDK r30 and a git pin of Slint |
| Dioxus (Blitz) | ❌ | ❌ | ❌ | ⚠️ | ✅ | text input on Android not usable yet |

Both Rune and NSH had one launch/rotation bug each that came from my build setup or an older pinned revision rather than the app code; the Slint launch crash was an NDK/Skia mismatch. Not yet tested on any phone: TalkBack, desktop builds, any real app code (all four are one-screen spikes).

**Prototype (Rune):** the real Homework screen (list, filters, grouping, add/edit/delete sheet, JSON persistence, reads the web app's backup format) is in [`prototypes/rune-app/`](../prototypes/rune-app/README.md). Owner tested it on the phone: works flawlessly, renders perfectly, very responsive. The timetable screen (weekly grid, live now-line, class sheet with overlap checks) was added to the same app; owner tested it on the phone too: works, the now-line matches the clock (so local time zone is confirmed) and tap-to-add on empty slots works. Reminders were then added (the web app's rules ported and tested; OS notifications through `rune-notify`, permission prompt, tap-to-open, a Settings tab); phone-tested and working (the permission dialog needed a small Kotlin `RuneActivity` subclass plus JNI glue, because Rune's host doesn't wire `rune-notify` up itself). Exams and Attendance were added next (same approach, pure rules ported and tested; Back inside an attendance subject returns to the list). Closed-app delivery is not covered by `rune-notify` (it posts immediately), so the prototype plans reminders in Rust and arms them with `AlarmManager` from a small Kotlin helper and receiver (files in the app's data folder as the interface); phone-tested and working. Data import/export and semesters were added last: the model now carries the web app's whole `AppData` (unknown fields too), a port of `parseBackup`/`applyBackup`/`serializeBackup` reads and writes the web app's backup format, and every screen and reminder engine is scoped to the active semester. Tested headless: a real web backup round-trips field for field and the web app's own parser accepts the prototype's exports; on the phone (all checks pass) the owner imported a real web export and re-exported it from the prototype: the two files carry identical data (only `rev` and tombstones differ, as designed), so the Android file picker (Rune's `FileHandle` dialogs over the system document picker) works too. Subject management followed (add / edit / delete subjects with cascade and tombstones, "New subject…" in the forms' selects, semester add / rename / delete, load sample / start fresh with undo), covered by headless tests; phone-tested, all checks pass. The Today tab followed (stat cards, today's classes with attendance marks, homework and exam cut-offs, sample banner; the app now opens on it), phone-tested, all checks pass. On the owner's feedback the shell was then reworked: Settings behind a header gear (five tabs as on the web), a floating tab bar, the web's lucide icons drawn from their SVG source with Rune's `OwnedIcon`, and the web's `animate-rise` entrance ported with Rune enter transitions plus `enter_delay` staggering; phone-tested, all checks pass. Motion followed on the owner's request: faster rise (0.3 s), every bottom sheet slides up and down (Rune `move_edge` transition) and can be swiped down to dismiss (`on_drag` with `claims_drag_axis`), and the tab bar can be swiped to change tabs; headless-tested with a simulated mouse, awaiting its phone run. Known gaps to close before a port: a reusable select / date / time picker kit, TalkBack, desktop window run.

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
- Rune: https://github.com/anomalyco/rune (README, ANDROID.md, crates/rune/README.md)
- NSH / Native Shell: https://github.com/longbridge/nsh
- Dioxus: https://github.com/dioxuslabs/dioxus, https://github.com/DioxusLabs/blitz
- Dioxus 0.7 mobile guide: https://dioxuslabs.com/learn/0.7/guides/platforms/mobile/
- Dioxus 0.7 desktop guide: https://dioxuslabs.com/learn/0.7/guides/platforms/desktop/
- Blitz CSS status: https://blitz.is/status/css
- Rinf (maintenance mode): https://github.com/cunarist/rinf
- Rust GUI comparison: https://ruststudio.org/rust-gui-framework-comparison
- Rust Android file picker options: https://docs.rs/loki-file-access
