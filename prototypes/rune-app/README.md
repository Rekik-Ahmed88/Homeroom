# Prototype: Homeroom screens in Rune (Homework, Timetable, Exams, Attendance, Reminders)

Real screens of the web app rebuilt in Rune, in one app with a bottom bar, on the same pinned Rune
rev as `../../spikes/rune`. One crate for desktop and Android. Android package id:
**`com.homeroom.proto.rune`** (never `com.homeroom.app`).

- **Homework** (`src/homework.rs`): `src/routes/homework.tsx`, `homework-card.tsx`, `homework-form.tsx`.
  Phone-tested by the owner: "works flawlessly".
- **Timetable** (`src/timetable.rs`): `src/routes/timetable.tsx`, `period-form.tsx`. Phone-tested by the owner: works.
- **Reminders** (`src/reminders.rs`, `src/settings.rs`, `src/os.rs`): `src/lib/reminders.ts`, `notify.ts`, `notification-settings.tsx`, `settings/reminders-section.tsx`. Phone-tested by the owner (build 2): works.
- **Exams** (`src/exams.rs`, `src/study.rs`): `src/routes/exams.tsx`, `exam-card.tsx`, `exam-form.tsx`. Phone-tested by the owner: all checks pass.
- **Attendance** (`src/attendance.rs`, `src/study.rs`): `src/routes/attendance.tsx`, `attendance-mark.tsx`. Phone-tested by the owner: all checks pass.
- **Closed-app reminders** (`src/background.rs`, `android/…/Background.kt`): no web equivalent (the web app only reminds while open). Phone-tested by the owner: all checks pass.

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

While the app is open it evaluates these rules every minute, like the web app's 60 s `setInterval`. For a
closed app see "Closed-app reminders" below.

## Exams

| Web app | Prototype |
|---|---|
| Header with the average ("78% average · 2 graded" / "No grades yet") and a + button | ✅ |
| Subject filter | ✅ chips, like Homework |
| Sections Upcoming (by date, then title) and Graded (newest first), with counts | ✅ `study::group_exams`, tested |
| Card: date block, title, subject, badge (percent in green ≥70 / amber ≥50 / red, or the due wording, or "Awaiting grade" once past), notes, "28 of 40 · Sat, 12 Dec 2026" | ✅ |
| Add / edit sheet: title, subject, date, score, out of, notes, reminder days; the web's validation messages ("Add a title", "Total must be above zero", "Score must be between 0 and N"); new exams start with the category default reminder days; delete with confirm | ✅ the date field is the ‹ › + Today / Tomorrow / Next week picker (no month grid); score and total use the decimal keypad |
| Per-exam bell | ✅ same as homework; exam reminders fire like homework ones until the exam is graded |
| Exam reminder days in Settings; "enable all" fills exams too | ✅ (`Data::enable_all_reminders`) |
| Subject "New subject…" from the sheet, subject editing | ❌ not in the prototype (nor on the other screens) |

## Attendance

| Web app | Prototype |
|---|---|
| Subject list: percentage ring, "N of M counted · K excused", "Below T%" / "On track", "N skips left" | ✅ the "ring" is a circle with a coloured edge and the number inside, not a progress arc (deviation) |
| Overall percentage in the header; "Late counts as present; excused is ignored" | ✅ `study::stats`, `study::remaining_skips` (the 400 cap included), tested against the web's formulas |
| Subject view: month calendar (Monday first), class days from the timetable highlighted, a dot per mark (green/amber/red), prev/next month, picked day | ✅ |
| Four marks Present / Late / Absent / Excused for the picked day, replacing an earlier mark; a day with no class on the timetable offers nothing unless it already has a mark; "Today" / "Future date" hints; "Jump to today" | ✅ |
| Android Back inside a subject returns to the list (the web app went out of its way for this) | ✅ `on_escape` on the subject view, tested with an Escape key; Rune's Android host turns an unhandled Back into Escape (its own `back_gesture_tests.rs`), the same route the sheets use. **Phone check below** |
| Pencil button to edit the subject (name, colour, target) | ❌ left out; the per-subject target (default 75%) is read from a backup and used, not editable here |

Sample data: four weeks of marks on the timetable's weekdays (the web sample's own pattern) and four exams.
A data file saved by an earlier build has neither, so on the first launch the sample exams and marks are added
to it (only when it still contains the sample subjects; real data and backups are never touched).

## Closed-app reminders

The web app only reminds while open. This goes further: reminders arrive with the app closed.

**How it works (no reminder logic in Kotlin).** Whenever anything changes, the Rust app writes a *plan* to
`alarms.json` in its data folder: every reminder that will become due in the next 14 days (max 60), each with its
exact time as an epoch millisecond (`src/background.rs`, tested), computed from the same rules as the in-app
check. When the app is left (`onPause`), `HomeroomActivity` calls `Background.arm`, which sets one `AlarmManager`
alarm per entry (exact when allowed, else inexact). When an alarm fires, `ReminderReceiver` (a plain
`BroadcastReceiver`, so it works with the app's process gone) shows the notification, with the same tag as the
in-app one so the two never stack, and drops a small `fired-*.txt` file; the app merges those into
`reminders-seen.json` on its next tick, so opening it doesn't repeat what was already shown. Tapping a
notification writes `open-request.txt` and opens the item. A boot/update receiver re-arms the plan, because
Android forgets alarms on reboot and app updates.

- Classes fire `class minutes` before they start. **Homework and exams fire at 07:30 local** on each day of
  their window ("due in 2 days", "due in 1 day", "due today"): a closed app has no "first check of the day", so
  this is a fixed time (`background::DAILY_MINUTE`), not configurable yet.
- Times are converted with the phone's current UTC offset, so a plan made just before a daylight-saving
  change can be an hour off until the app is opened again.
- The plan covers 14 days: a phone not opened for two weeks stops reminding.
- **Exact vs inexact:** the manifest asks for `USE_EXACT_ALARM` (granted at install on Android 13+, meant for
  alarm and calendar apps, so it would need a Play-policy answer for a store release; fine for sideloading).
  If exact alarms aren't allowed (Android 12), it falls back to `setAndAllowWhileIdle`, which can be late by
  minutes. Settings → "When the app is closed" shows what Android last armed (`N alarm(s), exact`).
- Settings has the queue ("12 queued … Next: Fri 07:30, Homework due today: …") and a **Background test: notify
  in 1 min** button for checking delivery without waiting.
- **Force stop cancels all alarms** by Android's design: nothing arrives until the app is opened once more.
  Samsung's "Sleeping apps" / "Deep sleeping apps" and similar vendor battery settings can also stop delivery;
  check there first if the test doesn't arrive.

## Shared

- Persistence: JSON file in the app's data dir (`rune::dirs`), written after every change.
- Reads the web app's data: a `backup.json` (a `homeroom-backup` export) next to the data file is imported on
  first launch; JSON is the web app's shape (camelCase), including `periods`, subject `courseCode`/`teacher`.
- Light / dark follows the system. Time zone: today and the clock come from Rune's `LocalTime` (OS zone;
  `localtime_r`, which on Android is bionic's), not UTC. Verified on the phone: the now-line matches the clock.
- Timers: Rune's `poll` hook with keyed wakes drives the now-line (every 30 s, and across midnight) and the
  snackbar (auto-dismiss after 3 s), so nothing polls while idle.

Not in it: the Today tab, semesters, "new subject…" and subject editing, sync, app tour, list animations,
TalkBack work, a configurable time for the closed-app homework/exam reminders.

## Layout of the code

- `src/date.rs`, `src/model.rs`: pure logic (dates, store operations, grouping, timetable selectors, overlap,
  backup import, sample data). No UI dependency.
- `src/reminders.rs`: reminder rules and settings (pure, tested). `src/study.rs`: exam and attendance rules (pure, tested). `src/background.rs`: the closed-app plan (pure, tested).
- `src/ui.rs`: palette and shared widgets (button, chip, badge, switch, subject select, steppers).
- `src/homework.rs`, `src/timetable.rs`, `src/exams.rs`, `src/attendance.rs`, `src/settings.rs`: one screen each (view + its state methods); `settings.rs` also holds the reminder runner.
- `src/os.rs`: the OS notification API behind a small interface (`rune-notify` in real builds, an in-memory fake in tests), plus the Android JNI glue.
- `android/com/homeroom/proto/rune/`: `HomeroomActivity.kt` (registers with `rune-notify`, arms alarms when left, passes taps on) and `Background.kt` (the alarm scheduler, `ReminderReceiver`, `BootReceiver`); included by `rune.toml` `sources`.
- `src/lib.rs`: app state, shell (bottom bar, snackbar, FAB), timers, scenes.
- `src/tests.rs`: UI tests through Rune's headless `Runtime` (tap by key, run frames).

## Verification status (honest)

| | status |
|---|---|
| `cargo test --lib` | ✅ 85/85 (about 35 pure-logic tests; the rest UI through the headless runtime: homework, timetable, exams, attendance incl. the Back gesture, reminders, the closed-app plan files, the five tabs) |
| Headless render (scenes incl. exams, exam-edit, attendance, attendance-detail, settings) | ✅ looked at; see `shots/` |
| `rune android build --release --abi arm64-v8a` | ✅ APK built. Checked without a device: the three `Java_…` symbols are exported, `Background`/`ReminderReceiver`/`BootReceiver` are in the dex, the manifest lists both receivers and the alarm/boot permissions |
| Homework on a phone (owner, SM-S938B) | ✅ "works flawlessly, renders perfectly, very responsive" |
| Timetable on a phone (owner, SM-S938B) | ✅ works; the now-line matches the clock (local time zone confirmed) and tapping empty space adds a class on that day. Other checklist items not individually reported |
| Reminders on a phone, build 1 (owner, SM-S938B) | Passed: test notification, tap to open, homework reminders, bell, master switch off/on, closed-app (nothing, as expected). **Failed:** the Enable button never showed Android's permission dialog (turning it on in system settings worked); a class reminder never showed (no toast, no notification) |
| Reminders, build 2 (owner, SM-S938B) | ✅ Permission dialog now appears; Allow → "On", Deny → "Blocked in system settings". Class reminder works (build 1's miss was the tester looking at Monday instead of the current day, not a bug). Closed-app delivery still not covered by design |
| Exams, Attendance, closed-app reminders on a phone (owner, SM-S938B) | ✅ "all tests pass" on the new build: the Exams, Attendance (incl. Back inside a subject) and Closed-app reminders checklists, with the alarm → receiver → notification → tap path running on the device. Per-step details weren't reported |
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
- **Closed-app delivery is Kotlin + files, not `rune-notify`.** `rune-notify` posts immediately and has no
  scheduling, and loading the whole Rust library inside a broadcast receiver of a dead process was too risky to
  ship untested, so the receiver is plain Kotlin that only shows what Rust planned (see "Closed-app reminders").
  The cost: the exchange is a handful of files in the data folder rather than a typed API.
- **Notification icon:** `rune-notify` falls back to the app icon (or Android's default) for the small icon;
  I haven't looked at how it renders. Channel: it creates a silent low-importance channel by default, so
  reminders arrive without sound unless `Notification::sound(true)` is set. For reminders you'd want sound/
  heads-up; that is a one-line change in `os.rs`.
- **`rune-notify` is a separate dependency** (same repo and rev; Rune doesn't re-export it).
- **Lists/grids aren't virtualized**, and saving writes the whole file on the UI thread: fine at this size.
- **Round-tripping a real backup is still lossy**: exams and attendance are read now, but semesters and most
  settings are ignored, so this prototype writes its own file and never overwrites a backup.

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

## Try on the phone (Exams)

1. Bottom bar → Exams (★): the five tabs fit (Homework, Timetable, Exams, Attendance, Settings). Header says
   "78% average · 2 graded"; Upcoming has Mechanics midterm and Moles quiz, Graded has the other two with 70% / 85%.
2. Subject chips filter the list.
3. Tap Mechanics midterm → sheet with its values. Enter a score of 45 (out of 60) → Save: it moves to Graded
   with 75% and the average changes.
4. + → add an exam: leave the title empty → "Add a title"; total 0 → "Total must be above zero"; score above the
   total → "Score must be between 0 and N"; then a valid one (try a decimal score such as 17.5): "Exam added".
5. Edit → scroll → Delete → Confirm delete. Back gesture with the sheet open closes it and keeps the draft.
6. The ◷ on an ungraded exam turns reminders on; with a date 1 day out you should get "Exam due in 1 day(s)".

## Try on the phone (Attendance)

1. Bottom bar → Attendance (✓): every subject with a ring-style percentage, "N of M counted", On track / Below,
   "N skips left". Overall percentage in the header.
2. Tap a subject → month calendar (Monday first), today highlighted, class days shaded, dots for marks.
3. Tap a day with a class, then Present / Late / Absent / Excused: the dot and the percentage change; tapping
   another status replaces it. A weekend day offers no buttons (unless it already has a mark).
4. ‹ › change the month; "Jump to today" returns.
5. **Back gesture inside a subject returns to the subject list, not out of the app.** From the list, Back leaves
   the app as usual. (The "‹ All subjects" button does the same as Back.)
6. Rotate and switch tabs: the open subject stays open when you come back to Attendance.

## Try on the phone (Closed-app reminders)

Use Settings → "When the app is closed". Allow notifications first (Settings → Enable).

1. The card shows what is queued, e.g. "14 queued for when the app is closed. Next: Fri 08:45, Class in 15 min: …".
2. Tap **Background test: notify in 1 min**, then press **Home**. Within about a minute a notification "Background
   test: this arrived while the app was closed." should appear. Reopen the app: the line "Last armed by Android:
   N alarm(s), exact" appears (if it says "inexact (can be late)" the notification may arrive a few minutes late).
3. Repeat, but this time swipe the app away from Recents before the minute is up. It should still arrive.
4. With the app closed, tap that notification: the app opens (on Settings).
5. Class: Settings → Classes, minutes before → 5. Timetable → add a class today whose start (times step in
   15 minutes) is the next quarter hour that is **at least 7 minutes away**, then press Home straight away (if
   the start is already inside the 5-minute window while the app is open, the in-app check fires first and the
   closed-app path isn't exercised). "Class in 5 min: …" should arrive 5 minutes before the start. Open the app:
   no second toast or notification for the same class.
6. Homework/exam 07:30: not worth waiting for, but check the queue line names the right day and text
   (e.g. "Next: Fri 07:30, Homework due today: …"), and tomorrow morning at 07:30 see whether it arrived if the
   app was closed.
7. Reboot the phone with a reminder still queued (e.g. a class later today with a long lead time): it should
   still arrive (the boot receiver re-arms).
8. **Expected not to work:** Settings → Apps → Homeroom Proto (Rune) → **Force stop** cancels alarms; nothing arrives
   until the app is opened once. And if the test never arrives on a Samsung: Settings → Battery → Background usage
   limits → make sure the app isn't in "Sleeping apps" / "Deep sleeping apps".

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
8. (Closed-app delivery has its own checklist below; with this build the app being closed no longer means silence.)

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
