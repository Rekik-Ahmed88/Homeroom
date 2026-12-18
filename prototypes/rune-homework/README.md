# Prototype: homework list + sheet in Rune

The Homework screen of the web app (`src/routes/homework.tsx`, `homework-card.tsx`,
`homework-form.tsx`) rebuilt in Rune, on the same pinned Rune rev as `../../spikes/rune`. One crate for
desktop and Android. Android package id: **`com.homeroom.proto.rune`** (never `com.homeroom.app`).

## What is in it

| Web app | Prototype |
|---|---|
| Header with "N open" and a + button | ✅ |
| Open / All / Done tabs; subject filter | ✅ tabs; subject filter is a row of chips (not a `<select>`) |
| Sections Overdue / Due today / Upcoming / Done, same sorting | ✅ `model::sections` (unit-tested against the same rules) |
| Card: checkbox, title (struck through when done), subject dot, due badge (danger when overdue, priority tint otherwise), notes clamped to 2 lines | ✅ |
| `dueLabel` wording ("Due tomorrow", "3 days overdue", "Due Sun", "Due 24 Dec") | ✅ `date::due_label`, tested |
| Add / edit sheet: title, subject, due date, priority, notes, reminder days | ✅ the date field is ‹ › day steppers plus Today / Tomorrow / Next week (no month grid yet) |
| Draft kept after an accidental dismiss, reset on a different entry or after save/delete | ✅ same rule as `HomeworkFormDrawer` |
| Delete with a confirm step | ✅ tap, then "Confirm delete" (not hold) |
| Validation toasts ("Add a title") | ✅ inline error under Title; a snackbar for added/updated/deleted |
| Light / dark | ✅ follows the system |
| Persistence | ✅ JSON file in the app's data dir (`rune::dirs`), written after every change |
| Reads the web app's data | ✅ a `backup.json` (a `homeroom-backup` export) placed next to the data file is imported on first launch; the JSON shape is the web app's, camelCase, so `data.homework` and `data.subjects` deserialize directly |

Not in it: other screens, semesters, "new subject…" from the sheet, notifications/reminders (the field is
stored but nothing fires), sync, app tour, empty-state illustration, list animations.

## Layout of the code

- `src/date.rs`: dates as day numbers (no dependency), `due_label`. Pure.
- `src/model.rs`: types, store operations (add/update/toggle/delete + tombstones), grouping, backup import,
  sample data. Pure, no UI.
- `src/lib.rs`: Rune view and state only.
- `src/tests.rs`: UI tests through Rune's headless `Runtime` (tap by key, run frames).

`cargo test --lib` has 22 tests: 3 date, 4 model, 15 UI (filtering, checking items, add/edit/delete flows,
draft retention, backdrop vs sheet taps, subject select, the Reminder field staying above a 300 pt
keyboard, writing and reloading the file, backup import, empty state).

## Verification status (honest)

| | status |
|---|---|
| `cargo test --lib` | ✅ 22/22 |
| Headless render (`cargo run -- --scene list --snap x.png`; scenes: list, list-dark, done, new, edit, edit-dark, empty) | ✅ looked at light + dark + edit + done; see `shots/` |
| `rune android build --release --abi arm64-v8a` | ✅ APK built, 45.7 MB, arm64-v8a, `dev.rune.RuneActivity` |
| Real desktop window | ❌ not run (no GPU/display here) |
| On a phone (owner, SM-S938B) | ✅ "works flawlessly": renders perfectly, very responsive, no bugs seen in simple testing. Not covered: TalkBack, long-session use, large data sets, time zones |

![list](shots/list.png) ![edit](shots/edit.png)

## Things I noticed while building it

- **Tests had to scroll to reach the Delete button**: in an 800 pt-tall window the edit form is taller than
  the sheet, so Delete (last item) starts below the fold. Fine on a phone, but a hint that the form should
  get a more compact layout, or that Delete belongs in the sheet header.
- **Newly mounted rows aren't tappable instantly**: a tap on the subject list item right after expanding it
  missed until the mount transition had settled (about half a second of frames). Humans won't notice;
  tests need `frame()` calls after each interaction.
- **No `<select>`, no date picker, no toast**: each is a few lines of custom view code in Rune. A reusable
  kit of those (select, date grid, snackbar with timeout) is the main work the migration would add.
  The snackbar here has no timeout (it clears on the next action or when tapped); a timed one needs
  Rune's `poll`/`wake_after` hook, which I did not wire.
- **"Today" is UTC.** `std` has no time zone database and `chrono`'s local time falls back to UTC on
  Android, so a student east of UTC sees yesterday's date for part of the evening. Needs the platform's
  zone offset (JNI `TimeZone` or a Rune API) before real use.
- **Lists aren't virtualized.** Fine for hundreds of homework items; `El::virtual_rows` exists if not.
- **Saving writes the whole file on the UI thread.** A few KB; fine, but it should move off-thread (Rune has
  `task::spawn`) once there is real data.
- **Round-tripping a real backup would be lossy**: periods, exams, attendance and settings are ignored on
  read, so this prototype writes its own file and never overwrites a backup.

## Run it

```bash
cd prototypes/rune-homework
cargo run                                          # desktop window
RUNE_DIRS_ROOT=/tmp/hr cargo run -- --scene edit --snap /tmp/edit.png   # headless
cargo test --lib
rune android build --release --abi arm64-v8a       # see ../../spikes/rune/README.md for the Android toolchain
```

`RUNE_DIRS_ROOT=<dir>` moves the data file (`<dir>/data/com.homeroom.proto.rune/homework.json`) so a run
doesn't touch your real one. On a first launch with no file the screen shows sample data (dates relative
to today).

## Try on the phone

1. Install, open: list shows 5 open items in three sections; light/dark follows the system.
2. Tick an item; it leaves Open and appears in Done (struck through). Untick it there.
3. Tap + → type a title, pick a subject, change the due date, save: the card appears at the right place.
4. Tap a card → edit → Save. Back gesture with the sheet open closes it and keeps the draft (reopen: text still there).
5. Edit → scroll down → Delete → Confirm delete.
6. Long Notes text; Reminder field (numeric keyboard) above the keyboard; autocorrect/paste as before.
7. Kill the app and reopen: changes persisted.
