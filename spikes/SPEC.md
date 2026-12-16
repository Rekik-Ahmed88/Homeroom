# Spike spec: one screen, four toolkits

Goal: decide which non-WebView Rust UI stack Homeroom should move to
(see `docs/native-rust-plan.md`). Every spike implements **exactly this screen**
so the comparison is fair. The pass/fail question is: *does text entry on a real
Android phone feel like a normal app?*

| Spike | Toolkit | Dir | Android package id |
|---|---|---|---|
| Slint | Slint (`.slint` DSL + Rust) | `spikes/slint` | `com.homeroom.spike.slint` |
| Rune | `anomalyco/rune` (pure Rust, own renderer) | `spikes/rune` | `com.homeroom.spike.rune` |
| Dioxus | Dioxus + Blitz native renderer (no webview) | `spikes/dioxus` | `com.homeroom.spike.dioxus` |
| NSH | `longbridge/nsh` Rust template (native views) | `spikes/nsh` | `com.homeroom.spike.nsh` |

> **Never use `com.homeroom.app` for a spike.** That is the real app's package id.
> Its data lives in the app's WebView localStorage; installing a differently-signed
> APK with the same id forces an uninstall, which **wipes that data**. Export a
> backup (Settings → Backup) before experimenting on a phone that has the real app.

Each spike is a standalone crate with its own `Cargo.lock` (not a shared
workspace: Rune and Dioxus/Blitz are git-pinned pre-releases). Fonts live in
`spikes/assets/` (static TTF instances cut from the app's variable WOFF2 files,
because most Rust font stacks do not decode WOFF2 or drive variable axes).

## The screen

**Main page**

- Heading "Homeroom spike" in **Fraunces SemiBold**, body text in **Figtree**.
- A light/dark **toggle** (switch) that flips the whole palette.
- A button **"New homework"** that opens the sheet.
- A status line showing the last saved values (proves state round-trips).

**Bottom sheet** (slides up, ~80% height, scrollable, scrim behind it)

In this order, top to bottom:

1. **Title** — single-line text field
2. **Subject** — select (opens a simple list; 4 hard-coded subjects)
3. **Due date** — field that opens a popover with the next 7 days as buttons
4. **Remind me** — switch
5. **Priority** — 3-way segmented control (Low / Med / High)
6. **Notes** — multi-line text field (≥ 4 lines tall)
7. **Hold to delete** — button that must be pressed ~800 ms; a progress fill
   shows the hold; releasing early cancels
8. **Final field — "Room"** — single-line text field **at the very bottom of the
   scrollable sheet content**, under the delete button. Add ~24 px of space below it.
9. Footer: **Cancel** / **Save** (Save writes the status line and closes the sheet)

Palette (from `src/styles.css`):

| | light | dark |
|---|---|---|
| bg | `#f3efe6` | `#14110d` |
| elevated | `#faf8f3` | `#1e1a14` |
| fg | `#1a1714` | `#ece4d3` |
| muted | `#6b645c` | `#ada191` |
| border | `#d9d1c3` | `#3a3325` |
| primary | `#2c3d38` | `#93b5a6` |
| danger | `#8f3d32` | `#cf8779` |

Radii 12 px (fields), 24 px (sheet top corners). Min touch target 44 px.

## Test checklist (do on a real phone, not an emulator, if you can)

Fill in `results` in each spike's README. Mark ✅ / ⚠️ (works with a glitch,
describe) / ❌.

| # | Check | How |
|---|---|---|
| 1 | **Keyboard covers the Room field?** | Scroll to Room, tap it. The field must stay visible above the keyboard (auto-scroll or inset). ❌ here fails the spike. |
| 2 | Keyboard shows/hides correctly | Tap field → shows; tap Cancel / scrim / Back → hides |
| 3 | IME composition (Gboard) | Type "helo" with autocorrect, accept a suggestion; type with glide typing; type in a CJK/Amharic keyboard if you have one |
| 4 | Caret + selection | Long-press selects a word, handles draggable, caret placement by tap |
| 5 | Paste / copy | Copy text from elsewhere, paste into Notes; copy out |
| 6 | Multi-line Notes | Enter inserts newline; scroll inside field |
| 7 | Back gesture | With keyboard open: first Back hides keyboard/blurs; with sheet open: closes sheet; on main page: exits |
| 8 | Rotation | Rotate with sheet open and text typed; state kept, layout reflows |
| 9 | Hold-to-delete | 800 ms hold completes; early release cancels; no accidental trigger while scrolling the sheet |
| 10 | Scrolling the sheet | Drag from inside a field and from empty space; momentum feels native |
| 11 | Dark mode toggle | Instant, no flash; follows system on first launch |
| 12 | Fonts | Fraunces heading + Figtree body render; no tofu |
| 13 | Cold start | Time from tap to first frame (adb `am start -W`) |
| 14 | APK size | Release arm64 APK size in MB |
| 15 | Idle CPU/battery | Leave the sheet open 1 min; is the app redrawing continuously? |
| 16 | TalkBack | Can it focus Title and read its label? |
| 17 | Desktop (Linux/Windows) | Same flow with mouse + physical keyboard; resize window |

## Verification status in this repo

Scaffolds were written and compile-checked on **Linux x86_64 only** in a sandbox
without an Android SDK/NDK. **No APK has been built or run by the author.** Each
spike README states exactly what was and was not verified; trust that over this
file.
