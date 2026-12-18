# Prototype: Homeroom screens in Rune (Homework, Timetable, Reminders)

Real screens of the web app rebuilt in Rune, in one app with a bottom bar, on the same pinned Rune
rev as `../../spikes/rune`. One crate for desktop and Android. Android package id:
**`com.homeroom.proto.rune`** (never `com.homeroom.app`).

- **Homework** (`src/homework.rs`): `src/routes/homework.tsx`, `homework-card.tsx`, `homework-form.tsx`.
  Phone-tested by the owner: "works flawlessly".
- **Timetable** (`src/timetable.rs`): `src/routes/timetable.tsx`, `period-form.tsx`. Phone-tested by the owner: works.
- **Reminders** (`src/reminders.rs`, `src/settings.rs`, `src/os.rs`): `src/lib/reminders.ts`, `notify.ts`, `notification-settings.tsx`, `settings/reminders-section.tsx`. **Not yet phone-tested** (checklist at the bottom).

## Homework

| Web app | Prototype |
|---|---|
| Header with "N open" and a + button | ✅ |
| Open / All / Done tabs; subject filter | ✅ tabs; subject filter is a row of chips (not a `<select>`) |
| Sections Overdue / Due today / Upcoming / Done, same sorting | ✅ `model::sections` (unit-tested) |
| Card: checkbox, struck-through title, subject dot, due badge, notes clamped to 2 lines | ✅ |
| `dueLabel` wording | ✅ `date::due_label`, tested |
| Add / edit sheet: title, subject, due date, priority, notes, reminder days | ✅ the date field is ‹ › day steppers plus Today / Tomorrow / Next week (no month grid yet) |
| Draft kept after an accidental dismiss | ✅ same rule as `HomeworkFormDrawer` |
| Delete with a confirm step | ✅ tap, then "Confirm delete" |
| Validation / snackbars | ✅ inline error under Title; a snackbar for added/updated/deleted |

## Timetable

| Web app | Prototype |
|---|---|
| Day letters with the week's dates; today highlighted | ✅ |
| Weekly grid, hour gutter and lines, 30 min padding, 5 or 7 day columns | ✅ blocks are sized and placed by minutes (see below), tested against the time axis |
| Class blocks: subject name, course code, room, subject colour (light/dark variants) | ✅ |
| Live "now" line (only while today's column is shown and the clock is inside the day) | ✅ refreshed by a 30 s timer; follows the OS time zone |
| Tap a class to edit; tap an empty slot or a day header to add on that day; floating + button | ✅ |
| Class sheet: subject, day, start/end, room; overlap and end-before-start checks; delete with confirm; draft kept | ✅ times are −1h / −15 / +15 / +1h steppers (no time picker yet) |
| Empty state ("Build your week") | ✅ |

**How the grid is laid out.** No pixel maths and no measuring: each day is a column of flex children whose
`grow` is the number of minutes they cover (gap, class, gap, class …) on a zero basis, so the day always fills
the space it is given, as the web version's `top: n%` does. Hour lines, hour labels and the now-line are
separate full-size layers built the same way. One catch found while testing: padding on a zero-basis flex item
adds to its size and breaks the proportion, so block padding lives on an inner element.

## Reminders

| Web app | Prototype |
|---|---|
| `checkReminders` rules: classes N minutes before they start (once per class per day); homework due today or within its own days (once per due date per day); skips done, overdue, switched-off | ✅ `reminders::due`, same semantics, 9 unit tests incl. the minute-window edges |
| Evaluated on launch and every minute while the app is open | ✅ every minute and on the first tick, driven by the app's `poll`; also re-run when a setting changes |
| In-app toast + OS notification | ✅ toast, and a real Android `NotificationManager` notification through `rune-notify` |
| "Seen" list so a restart doesn't repeat | ✅ `reminders-seen.json` next to the data file |
| Settings: master switch (`enableAllReminders`), class minutes, homework days, enable system notifications | ✅ a Settings tab; the number fields are − / + steppers (below 0 = off). Exam days are stored but exams aren't in the prototype |
| Per-item bell on homework cards | ✅ tap to turn the item's reminder on (category default) or off; dimmed when the master switch is off. The icon is a plain ◷ glyph, not the web's bell |
| Notification permission (Android 13+) | ✅ asked when you turn reminders on, from the bell, or from "Enable"; status shown in Settings |
| Tap a notification | ✅ opens the homework item or class it was about (also from a cold start) |
| — | **Send a test** button in Settings: posts a notification through the same path, to check permission and delivery without waiting for a due item |

**Foreground only, like the web app.** The web app's own text says "Reminders appear while the app is
open" (a 60 s `setInterval`), and so does this prototype. A phone app that is closed or swiped away gets
nothing. See "Closed-app delivery" below.

## Shared

- Persistence: JSON file in the app's data dir (`rune::dirs`), written after every change.
- Reads the web app's data: a `backup.json` (a `homeroom-backup` export) next to the data file is imported on
  first launch; JSON is the web app's shape (camelCase), including `periods`, subject `courseCode`/`teacher`.
- Light / dark follows the system. Time zone: today and the clock come from Rune's `LocalTime` (OS zone;
  `localtime_r`, which on Android is bionic's), not UTC. Verified on the phone: the now-line matches the clock.
- Timers: Rune's `poll` hook with keyed wakes drives the now-line (every 30 s, and across midnight) and the
  snackbar (auto-dismiss after 3 s), so nothing polls while idle.

Not in it: the other screens (attendance, exams), semesters, "new subject…" from a sheet, reminders for a
closed app, sync, app tour, list animations, TalkBack work.

## Layout of the code

- `src/date.rs`, `src/model.rs`: pure logic (dates, store operations, grouping, timetable selectors, overlap,
  backup import, sample data). No UI dependency.
- `src/reminders.rs`: reminder rules and settings (pure, tested).
- `src/ui.rs`: palette and shared widgets (button, chip, badge, switch, subject select, steppers).
- `src/homework.rs`, `src/timetable.rs`, `src/settings.rs`: one screen each (view + its state methods); `settings.rs` also holds the reminder runner.
- `src/os.rs`: the OS notification API behind a small interface (`rune-notify` in real builds, an in-memory fake in tests), plus the Android JNI glue.
- `android/…/HomeroomActivity.kt`: the Activity subclass that registers itself with `rune-notify`.
- `src/lib.rs`: app state, shell (bottom bar, snackbar, FAB), timers, scenes.
- `src/tests.rs`: UI tests through Rune's headless `Runtime` (tap by key, run frames).

## Verification status (honest)

| | status |
|---|---|
| `cargo test --lib` | ✅ 54/54 (19 pure-logic tests, the rest UI: homework flows, grid geometry, now-line position, overlap and time validation, FAB, toast placement, timers) |
| Headless render (scenes: list, list-dark, done, new, edit, edit-dark, empty, timetable, timetable-dark, class-edit, timetable-empty) | ✅ looked at light + dark; see `shots/` |
| `rune android build --release --abi arm64-v8a` | ✅ APK built, 46.2 MB (adds the `POST_NOTIFICATIONS` permission and `HomeroomActivity`) |
| Homework on a phone (owner, SM-S938B) | ✅ "works flawlessly, renders perfectly, very responsive" |
| Timetable on a phone (owner, SM-S938B) | ✅ works; the now-line matches the clock (local time zone confirmed) and tapping empty space adds a class on that day. Other checklist items not individually reported |
| Reminders on a phone, build 1 (owner, SM-S938B) | Passed: test notification, tap to open, homework reminders, bell, master switch off/on, closed-app (nothing, as expected). **Failed:** the Enable button never showed Android's permission dialog (turning it on in system settings worked); a class reminder never showed (no toast, no notification) |
| Reminders, build 2 (owner, SM-S938B) | ✅ Permission dialog now appears; Allow → "On", Deny → "Blocked in system settings". Class reminder works (build 1's miss was the tester looking at Monday instead of the current day, not a bug). Closed-app delivery still not covered by design |
| Real desktop window | ❌ not run (no GPU/display here) |

![timetable](shots/timetable.png) ![class](shots/class-edit.png) ![settings](shots/settings.png)

## Things I noticed

- **Snackbar position bug in the first APK (found now).** `El::pin` takes `(left, top, right, bottom)`; the
  homework snackbar passed them in a different order, so on the phone it was probably at the top, not above the
  bottom. The owner's "flawless" report didn't mention it; fixed in this build, with a test.
- **Course names don't fit narrow columns.** "Mathematics (MATH-115)" in a ~60 pt column at 10.5 pt breaks
  mid-word (`wrap_anywhere`, like the web's `break-words`). The web grid has the same pressure; a real port
  should pick a smaller type size or drop the code on narrow screens.
- **Delete sits below the fold** in the homework form on small windows (scroll to reach it).
- **Newly mounted rows aren't tappable until their enter transition settles** (about half a second);
  tests run frames after each tap.
- **No `<select>`, no date or time picker** in Rune's kit: each is custom view code (here: an inline list,
  day steppers, time steppers). A reusable set is the main extra work a migration would add.
- **Time zone:** the previous UTC limitation is replaced by `LocalTime`, confirmed on the phone for the now-line (not checked: "Due today" flipping at local midnight).
- **Android permission dialog: needs a small Kotlin subclass of Rune's activity.** Phone test of build 1: the
  Enable button did nothing. Cause (read in `rune-notify`): it only shows the dialog when it has been told which
  Activity is live (`rune_notify::android::set_activity`), and it is only told the dialog's answer if the
  host's `onRequestPermissionsResult` calls `on_request_permissions_result`. Rune's own `RuneActivity` does
  neither, so with no Activity `request_permission` returned immediately without asking. Build 2 adds
  `android/com/homeroom/proto/rune/HomeroomActivity.kt` (`class HomeroomActivity : RuneActivity()`, registered in
  the manifest and included via `rune.toml` `sources = ["android"]`) which calls two JNI functions defined in
  `src/os.rs` (`Java_com_homeroom_proto_rune_HomeroomActivity_nativeActivity` / `…_nativePermissionResult`).
  That's one Kotlin file and about 30 lines of Rust glue (`unsafe`, hence `deny` rather than `forbid` for
  `unsafe_code`), but it is the kind of host plumbing a real port would own. Rune could do this itself;
  worth an upstream issue. The one-second permission re-read stays as a backstop.
- **Closed-app delivery needs more than `rune-notify`.** It posts immediately; it has no scheduling. To
  notify while the app isn't running, the shape is: schedule an Android alarm (`AlarmManager`, inexact or exact
  with the `SCHEDULE_EXACT_ALARM` permission) per upcoming reminder, with a small Kotlin `BroadcastReceiver`
  (bundled via `rune.toml` `sources`, as Rune's widget docs do) that posts the notification, and reschedule on
  boot and whenever the data changes. Not built: it needs Kotlin + JNI glue that can't be verified without a
  device, and the web app doesn't do it either.
- **Notification icon:** `rune-notify` falls back to the app icon (or Android's default) for the small icon;
  I haven't looked at how it renders. Channel: it creates a silent low-importance channel by default, so
  reminders arrive without sound unless `Notification::sound(true)` is set. For reminders you'd want sound/
  heads-up; that is a one-line change in `os.rs`.
- **`rune-notify` is a separate dependency** (same repo and rev; Rune doesn't re-export it).
- **Lists/grids aren't virtualized**, and saving writes the whole file on the UI thread: fine at this size.
- **Round-tripping a real backup would be lossy**: exams, attendance and settings are ignored on read, so this
  prototype writes its own file and never overwrites a backup.

## Run it

```bash
cd prototypes/rune-app
cargo run                                          # desktop window
RUNE_DIRS_ROOT=/tmp/hr cargo run -- --scene timetable --snap /tmp/tt.png   # headless
cargo test --lib
rune android build --release --abi arm64-v8a       # toolchain: ../../spikes/rune/README.md
```

`RUNE_DIRS_ROOT=<dir>` moves the data file (`<dir>/data/com.homeroom.proto.rune/homework.json`). On a first
launch with no file the app shows sample data (dates relative to today). Headless scenes replace the clock with
the real one, so the now-line only shows when the real time is inside the grid's hours.

## Try on the phone (Reminders)

Use the Settings tab (⚙ in the bottom bar). The sample data has a reminder on for "Lab write-up" (due today) and
"Read acts 1–2 of Hamlet" (due tomorrow), and class reminders at 15 minutes.

0. To see the permission dialog again, uninstall the **prototype** (Homeroom Proto (Rune), never the real Homeroom)
   and install the new APK, or switch its notifications off in Android's app settings and then back to
   "ask": once you've denied twice, Android stops showing the dialog and no app can bring it back.
1. Settings → System notifications shows its status. Tap **Enable**: Android should show its "Allow notifications?"
   prompt. Allow it. Does the status change to **On** within a few seconds? Try Deny on a fresh install too:
   the status should read "Blocked in system settings".
2. Tap **Send a test**: a notification "Homeroom reminder: This is a test notification" should appear in the
   shade. Pull the shade down to check; also try it with the app in the background (press Home, then come back
   and tap Send a test and Home again quickly).
3. Tap the notification: the app opens (on Settings for the test).
4. With reminders on, the due homework should already have produced notifications the first minute the app was
   open after allowing (they show once per day). To see them again, clear the app's data or change a due date.
5. Classes: Settings now has a line under the steppers, e.g. "Next class: Mathematics at 09:00 (reminder in 20
   min)", saying which class today it is waiting for. The sample timetable only has classes Monday to Friday,
   09:00 to 14:30, so on a weekend or after 14:30 there is nothing to remind about (build 1's test probably hit
   this; the line "No more classes today" now says so). To force one: Timetable → tap empty space today → add a class
   that starts 3–10 minutes from now, go back to Settings; within a minute you should get "Class in N min: …" as a
   toast and a notification. Tap it: it should open that class on the Timetable.
6. Homework cards: tap the ◷ on a card with reminders off: it turns dark (on, with the category default). With the
   master switch off the ◷ dims and tapping it just explains.
7. Switch reminders off in Settings: no new notifications. Back on: they can fire again (not repeats of today's).
8. Kill the app and wait a minute: nothing arrives (foreground only; expected).

## Try on the phone (Timetable)

1. Bottom bar → Timetable: Mon–Fri week with this week's dates, today's date filled in; blocks in subject colours.
2. During class hours (08:30–15:30 local) a red line + dot marks the time, on today's column row only; after
   hours or on a weekend it's absent. It should match your clock.
3. Tap a class → Edit class: values match the block. Change the end time (+15) → Save; the block grows.
4. Tap an empty slot (e.g. Friday afternoon) → Add class on Friday; pick a subject, set times, room, Save.
5. Try an overlapping time (Save should say "That slot overlaps another class") and end before start.
6. Edit → scroll → Delete → Confirm delete. Back gesture with a sheet open closes it and keeps the draft.
7. The floating + opens Add class on today's column (Thursday if today is Thursday; Friday if the weekend).
8. Rotate to landscape and back; light/dark; kill and reopen: changes persisted.
9. Also re-check the Homework snackbar (Added/Updated/Deleted) now sits just above the bottom bar and fades
   after about 3 seconds.
