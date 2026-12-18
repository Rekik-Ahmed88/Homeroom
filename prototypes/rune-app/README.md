# Prototype: Homeroom screens in Rune (Homework, Timetable, Exams, Attendance, Reminders, Backup import/export, Subjects, Today)

Real screens of the web app rebuilt in Rune, in one app with a bottom bar, on the same pinned Rune
rev as `../../spikes/rune`. One crate for desktop and Android. Android package id:
**`com.homeroom.proto.rune`** (never `com.homeroom.app`).

- **Today** (`src/today.rs`): `src/routes/index.tsx`. Phone-tested by the owner: all checks pass.
- **Homework** (`src/homework.rs`): `src/routes/homework.tsx`, `homework-card.tsx`, `homework-form.tsx`.
  Phone-tested by the owner: "works flawlessly".
- **Timetable** (`src/timetable.rs`): `src/routes/timetable.tsx`, `period-form.tsx`. Phone-tested by the owner: works.
- **Reminders** (`src/reminders.rs`, `src/settings.rs`, `src/os.rs`): `src/lib/reminders.ts`, `notify.ts`, `notification-settings.tsx`, `settings/reminders-section.tsx`. Phone-tested by the owner (build 2): works.
- **Exams** (`src/exams.rs`, `src/study.rs`): `src/routes/exams.tsx`, `exam-card.tsx`, `exam-form.tsx`. Phone-tested by the owner: all checks pass.
- **Attendance** (`src/attendance.rs`, `src/study.rs`): `src/routes/attendance.tsx`, `attendance-mark.tsx`. Phone-tested by the owner: all checks pass.
- **Closed-app reminders** (`src/background.rs`, `android/…/Background.kt`): no web equivalent (the web app only reminds while open). Phone-tested by the owner: all checks pass.
- **Backup import / export and semesters** (`src/backup.rs`, `src/backup_ui.rs`): `src/lib/backup.ts`, `semesters.ts`, `settings/backup-section.tsx`, `semester-section.tsx`. Phone-tested by the owner: all checks pass, and the web export and the prototype's re-export carry identical data.
- **Subject and semester management** (`src/manage.rs`, `src/subjects.rs`, `src/semesters.rs`): `src/store.ts` subject / semester actions, `subject-form.tsx`, `settings/semester-section.tsx`. Phone-tested by the owner: all checks pass.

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
| Subject "New subject…" from the sheet | ✅ last row of the subject list; see Subject and semester management |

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

## Backup import / export and semesters

The question this answers: can a Rust port take over from the web app **without losing anything**? Everything the
web app stores now round-trips through this app, and the web app's own parser accepts what this app writes.

**What changed in the model.** `Data` is now the web app's whole `AppData`: `semesters`, `activeSemesterId`, `rev`,
every setting (`studentName`, `theme`, `sampleBannerDismissed` as well as the reminder ones), and each subject's
`semesterId`. Any *field* this build doesn't know (one a newer web app adds) is kept in an `extra` map on `Data`,
`Settings` and every record and written back, so an export doesn't drop it. (A new *value* of a known enum, such as a
fourth priority or a ninth subject colour, isn't tolerated: that file is refused with "This backup has data Homeroom
can't read" rather than imported with a guess.) `src/backup.rs` is a port of
`parseBackup` / `serializeBackup` / `applyBackup`:

- **Reading** checks the same things in the same order with the same messages as the web app (`That file isn't
  valid JSON`, `That isn't a Homeroom backup`, `Unsupported backup version (N)`, `Backup is missing "homework"`, …)
  *before* deserializing. This matters: with the lenient `serde(default)` the earlier code used, a truncated file
  with no `homework` array would have imported as "no homework" and wiped the real data on Replace.
  A record that doesn't fit (`"priority": "urgent"`) is an error too, never a silent default.
- **Replacing** (`applyBackup`): the backup becomes the data; ids the backup doesn't carry are tombstoned (latest time
  per id kept, the backup's own tombstones kept), and `rev = max(now, backup rev, current rev)`. Every save also
  bumps `rev` (the web store does), so an export says when the data last changed.
- **Exporting** writes `{format, version: 1, exportedAt, data}` pretty-printed, default name
  `homeroom-backup-YYYY-MM-DD.json` (UTC date, like `toISOString`). The *whole* database goes out, every semester.

**Semesters.** Subjects own a semester; periods, homework, exams and attendance follow through `subjectId`. Every
screen and both reminder engines (in-app and the closed-app plan) now see only the active semester, as in
`src/lib/semesters.ts`; without this a multi-semester backup would schedule alarms for last term's classes. Settings has
a **Semester** card with one chip per semester to switch. (Adding or renaming a semester isn't built.) A data file
from an earlier build of this prototype, which has no semesters, gets "Semester 1" on load, as the web migration does.

**The UI** (Settings, top): *Export…* and *Import…* open the system file picker. Import is two steps like the web
app's: read and validate (nothing changes; errors show in red), then a dialog naming the backup's date and counts
next to this device's counts, with **Replace** and **Cancel** (Back also cancels). Replace keeps the previous data as
`homework.before-import.json` beside the data file and offers **Undo import** until the app is closed.
After a replace, open sheets and filters that name old ids are closed.

**Picking files (Rune).** `Tx::pick_file` / `Tx::pick_save_file` deliver a `FileHandle` rather than a path, which is
what makes Android work: Rune routes them to the system document picker (`ACTION_OPEN_DOCUMENT` /
`ACTION_CREATE_DOCUMENT`) and reads/writes the chosen `content://` file through a file descriptor, so no storage
permission is needed. On Android the open dialog has no file-type filter, because Android greys out files whose MIME
type isn't the filter's and a backup saved by another app is often `application/octet-stream`. On desktop the
native dialogs (XDG portal / NSOpenPanel / `IFileDialog`, Rune's `native-file-dialog` feature) are enabled by a
target-specific dependency in `Cargo.toml`, so they are never built into the Android library (checked with `cargo tree`
for `aarch64-linux-android`). Not run here: no display or portal in the sandbox, only the headless tests (which pass with the feature on).

**Deviations from the web app:** Replace is a tap on a red button inside a dialog, not a hold; the backup's date is
shown in UTC, not local time; there is an Undo; no "start fresh" / "load sample" (not in the prototype).

**Not modelled but preserved:** the profile name, theme and "sample banner dismissed" aren't shown or editable here
(there is no theme switch yet), but they survive import → use → export.

## Today

Port of `src/routes/index.tsx`. The web app's home route; it is now the first tab and what the app opens on.

| Web app | Prototype |
|---|---|
| Date ("Friday 18 December") and greeting by hour (morning < 12, afternoon < 18, else evening), with the profile name when set | ✅ `today::greeting`, `Date::pretty`; the name comes from an import (there is no field to type it in yet) |
| "A sample week is loaded…" banner with a dismiss button, remembered | ✅ saved in the settings, so it stays gone and survives export/import |
| Three stat cards: Attendance (ring, overall %, "N skips left" = sum of each subject's headroom against its own target, "At the limit", "No marks yet"), Due (overdue + due today, "N overdue"), Classes today ("On the board" / "Free day") | ✅ `today::summary`, checked in a test against the Attendance and Homework screens' own calculations |
| Today's classes in time order, room and teacher, a status badge once marked; tap opens the class sheet | ✅ |
| Present / Late / Absent / Excused pills under the first class of each subject, "Mark X" caption until marked, changeable | ✅ one mark per subject per day, the same record the Attendance screen edits |
| Empty classes: "Weekend" (Sat/Sun) or "Nothing scheduled" with Add a class | ✅ with no subjects at all the button reads "Add a subject first" and opens the subject sheet |
| Homework: overdue, then due today, then upcoming, first four, with the normal card (tick, open, bell); "Nothing due" empty state | ✅ same card as the Homework tab |
| Red "Attendance below target in N subjects" link to Attendance | ✅ |
| Exams: first three ungraded, same card | ✅ |
| Section links (Timetable, All tasks, All exams) | ✅ |
| Rise-in animations, settings gear in the header | ✅ both (see Shell below). The red banner sits at the top here, above the sample banner and the stat cards (the web app puts it below Homework; moved at the owner's request) |

![today](shots/today.png) ![today, dark](shots/today-dark.png) ![free day](shots/today-free-day.png)

## Shell: header, floating tab bar, icons, rise animation

Changed after the owner's Today test (headless-tested, looked at in snapshots, and then run on the phone: "everything checks out"):

- **Settings is a gear in a slim header**, like the web app's: "Homeroom" on the left (the month on the Timetable, as on the web), the gear on the right. The gear opens Settings over the current tab; pressing it again, or Back, returns to the tab you came from. The bar is back to the web's **five tabs in the web's order**: Today, Timetable, Homework, Exams, Attendance.
- **Floating tab bar**: a rounded bar with a border and soft shadow, 12 px above the bottom edge, 16 px in from the sides. Screens scroll underneath it, with enough bottom padding to scroll the last item clear of it (`Pal::clear`).
- **Icons are the web app's lucide icons** (lucide-react 0.510.0, ISC licence): house, calendar-days, book-open, graduation-cap, clipboard-check, settings for the bar and gear; plus, pencil, check, chevrons, arrow-right, x, map-pin, bell / bell-off elsewhere. They are drawn from the icons' real SVG source (`src/icons_data.rs`, generated from the package), tinted with the text colour. The open tab is bolder (stroke 2.2 against 1.7) and a little bigger, as on the web. The plus/minus steppers in Settings still use text.
- **Rise animation** (`animate-rise`): sections, cards and rows fade in while moving up 10 px over 0.3 s, staggered by 30 ms a step (25 ms for list rows), at most six steps, on every screen it is used on the web (Today, Homework, Exams, Attendance, Timetable). Rune's enter transitions with a spring in place of the CSS curve. Only entrances animate; a screen you leave is gone at once. A freshly shown row takes taps again after about 0.1 s (probed in a test).

## Motion and swipes

Changed after the owner's Shell test (headless-tested; the finger gestures themselves are only verified with a simulated mouse, so they need the phone):

- **Faster rise**: 0.3 s (was 0.45 s), 30 ms between steps (was 45), 25 ms for list rows (was 35).
- **Sheets slide**: every bottom sheet (homework, class, exam, subject) slides up from the bottom edge when it opens and slides back down when it closes, whether by Back, Cancel, tapping the dimmed area, saving, or a swipe. The dimmed background fades in and out with it. Opening and closing take the same time (0.32 s) and closing is the opening played backwards. Each sheet has a small grab handle at the top.
- **Swipe a sheet down to dismiss**: drag it down. It follows the finger and the dimming lightens as it goes. Let go past about 110 pt, or flick it down fast (over 700 pt/s), and it slides away; let go earlier and it springs back. The sheet's list of fields still scrolls normally; the drag takes over from the handle, the title, the footer and any gap, and from a field that does not scroll. If a sheet is on top of another (a new subject over the homework form), only the top one goes.
- **Swipe the tab bar**: put a finger on the bar and slide sideways; the tab under the finger opens as you cross it (five equal zones, so a finger that goes past the end picks the first or last tab). A tap on a tab still works as before. A swipe from Settings leaves it for the tab you land on.

Not done: swiping the page itself left and right, and a sheet that dismisses by dragging its scrolled-to-top list.

## Subject and semester management

Until now subjects only came from imports or the sample. Ported from the web app's `store.ts` and `subject-form.tsx`
(`src/manage.rs` holds the pure operations, same tombstone rules as `applyBackup`):

| Web app | Prototype |
|---|---|
| Add a subject (Attendance header +, "New subject…" in the homework / exam / class selects, empty Timetable and Attendance) | ✅ one sheet (`src/subjects.rs`); coming from a form's select, the new subject is picked there |
| Edit a subject (pencil on each Attendance row and inside a subject's page) | ✅ name, course code (max 20), teacher, attendance target 50–100 (blank keeps the old one), eight colours; "Give the subject a name" if empty |
| Delete a subject with its classes, homework, exams and attendance | ✅ asks twice (the button turns into "Delete subject and its classes"); everything is tombstoned so a later merge doesn't bring it back; all open sheets, drafts and filters are closed (they may name it) |
| Add semester ("Semester N", becomes the active one), rename, delete (never the last; data goes with it; the first remaining one becomes active) | ✅ Settings → Semester card |
| "Load sample week" (replaces the *active* semester) and "Start fresh" (everything) | ✅ Settings → Reset card at the bottom. The web holds a button to confirm; here the first tap arms it (text changes) and the second runs it. Both can be undone: the Backup card's button reads **Undo sample week** / **Undo start fresh** |
| Sample-week reuse of ids | the sample's ids are re-stamped so loading it twice doesn't collide |

![new subject](shots/subject-new.png) ![edit, dark](shots/subject-edit-dark.png) ![semester delete](shots/semesters-edit.png)

## Shared

- Persistence: JSON file in the app's data dir (`rune::dirs`), written after every change.
- Reads the web app's data: Settings → Import…, or a `backup.json` (a `homeroom-backup` export) next to the data
  file on first launch; JSON is the web app's shape (camelCase). A data file that can't be read is set aside as
  `homework.unreadable.json` instead of being replaced by the sample on the next save.
- Light / dark follows the system. Time zone: today and the clock come from Rune's `LocalTime` (OS zone;
  `localtime_r`, which on Android is bionic's), not UTC. Verified on the phone: the now-line matches the clock.
- Timers: Rune's `poll` hook with keyed wakes drives the now-line (every 30 s, and across midnight) and the
  snackbar (auto-dismiss after 3 s), so nothing polls while idle.

Not in it: sync, app tour, list animations,
TalkBack work, a configurable time for the closed-app homework/exam reminders.

## Layout of the code

- `src/date.rs`, `src/model.rs`: pure logic (dates, store operations, grouping, timetable selectors, overlap,
  semester scoping, sample data). No UI dependency. `src/backup.rs`: backup parse / apply / export (pure, tested);
  `src/backup_ui.rs`: the Settings cards, the import dialog and the file-picker calls.
- `src/reminders.rs`: reminder rules and settings (pure, tested). `src/study.rs`: exam and attendance rules (pure, tested). `src/background.rs`: the closed-app plan (pure, tested).
- `src/ui.rs`: palette and shared widgets (button, chip, badge, switch, subject select, steppers).
- `src/today.rs`: the Today tab (its numbers are pure functions, tested). `src/manage.rs`: subject / semester operations (pure, tested). `src/subjects.rs`: the subject sheet. `src/semesters.rs`: the Semester card and the Reset card.
- `src/homework.rs`, `src/timetable.rs`, `src/exams.rs`, `src/attendance.rs`, `src/settings.rs`: one screen each (view + its state methods); `settings.rs` also holds the reminder runner.
- `src/os.rs`: the OS notification API behind a small interface (`rune-notify` in real builds, an in-memory fake in tests), plus the Android JNI glue.
- `android/com/homeroom/proto/rune/`: `HomeroomActivity.kt` (registers with `rune-notify`, arms alarms when left, passes taps on) and `Background.kt` (the alarm scheduler, `ReminderReceiver`, `BootReceiver`); included by `rune.toml` `sources`.
- `src/lib.rs`: app state, shell (bottom bar, snackbar, FAB), timers, scenes.
- `src/tests.rs`: UI tests through Rune's headless `Runtime` (tap by key, run frames).

## Verification status (honest)

| | status |
|---|---|
| `cargo test --lib` | ✅ 138/138 (the sheets slide in and out, a swipe down dismisses them and a short pull springs back, the subject sheet on top goes alone, swiping along the tab bar changes tabs and taps still do, the five tab zones; the five tabs and the gear (opens, returns, Back); every lucide icon is admitted by Rune's SVG subset; the tab bar sits above the bottom edge; Today: greeting and date, the three stat cards against the Attendance and Homework screens' own numbers, the four-homework / three-exam cut, one row of marks per subject, marking from Today, banner dismiss persists, red banner, free-day and empty-app first steps, semester scoping). Earlier: 115/115 (+1 ignored dump helper); for subjects and semesters: add with the web form's rules, edit from the list and from a subject's page, delete cascades with tombstones, "New subject…" from the homework / exam / class selects selects the new subject, Back closes one sheet at a time, empty states, semester add / rename / delete (last one stays), the two wipes and Undo, wipe tombstones survive an export, deleting a subject drops its reminders and closed-app alarms. Pure logic plus UI through the headless runtime: homework, timetable, exams, attendance incl. the Back gesture, reminders, the closed-app plan files, the six tabs, and for import: a real web backup round-trips field for field, every parse error message, replace/tombstone/`rev` rules, semester scoping incl. reminders, the web app's weekday and time convention, the confirm dialog (Cancel, Back, Replace, Undo), an export read back, a file from the previous build, an unreadable data file |
| The web app's own `parseBackup` on this build's exports | ✅ ran the real `src/lib/backup.ts` parser (imports stubbed) on three exports: a re-export of the web backup, the same after a Replace, and the prototype's sample. All accepted with the right counts |
| Headless render (scenes incl. exams, exam-edit, attendance, attendance-detail, settings) | ✅ looked at; see `shots/` |
| `rune android build --release --abi arm64-v8a` | ✅ APK built. Checked without a device: the three `Java_…` symbols are exported, `Background`/`ReminderReceiver`/`BootReceiver` are in the dex, the manifest lists both receivers and the alarm/boot permissions |
| Homework on a phone (owner, SM-S938B) | ✅ "works flawlessly, renders perfectly, very responsive" |
| Timetable on a phone (owner, SM-S938B) | ✅ works; the now-line matches the clock (local time zone confirmed) and tapping empty space adds a class on that day. Other checklist items not individually reported |
| Reminders on a phone, build 1 (owner, SM-S938B) | Passed: test notification, tap to open, homework reminders, bell, master switch off/on, closed-app (nothing, as expected). **Failed:** the Enable button never showed Android's permission dialog (turning it on in system settings worked); a class reminder never showed (no toast, no notification) |
| Reminders, build 2 (owner, SM-S938B) | ✅ Permission dialog now appears; Allow → "On", Deny → "Blocked in system settings". Class reminder works (build 1's miss was the tester looking at Monday instead of the current day, not a bug). Closed-app delivery still not covered by design |
| Exams, Attendance, closed-app reminders on a phone (owner, SM-S938B) | ✅ "all tests pass" on the new build: the Exams, Attendance (incl. Back inside a subject) and Closed-app reminders checklists, with the alarm → receiver → notification → tap path running on the device. Per-step details weren't reported |
| Import / export on a phone (owner, SM-S938B) | ✅ all 13 checklist steps pass, including the Android document picker (open and save). I diffed the owner's two files (the web app's export, and the prototype's export after importing it): every collection and all settings are identical, including the web-only `installHintDismissed` setting that this build has no field for. Only `rev` and `tombstones` differ, as designed: `rev` moved forward, and 82 extra tombstones appeared for the prototype's own sample records that the Replace discarded (31 of the web's existing tombstones for ids the sample reuses, such as `sub-math` and `p1`, got the import time, which is what the web app's `applyBackup` does too) |
| Subject management on a phone (owner, SM-S938B) | ✅ all 12 checklist steps pass. One nit: the chosen colour was only a faint tile behind the dot; it now has a dark ring and a tick (checked in the headless snapshots only) |
| Today on a phone (owner, SM-S938B) | ✅ all 10 checklist steps pass. Feedback: the red banner should be on top, the six-tab bar was cramped, a separate gear, the web's icons, a floating bar and the web's rise animation (all done in the next build, see Shell) |
| Shell changes (header gear, floating bar, lucide icons, rise animation) on a phone | ✅ "everything checks out". Feedback: the animations feel a bit slow; sheets should slide up on open and slide down on Back or a swipe down; the bar should be swipeable to change tabs (all done in the next build, see Motion and swipes) |
| Motion and swipes (faster rise, sliding sheets, swipe the bar) on a phone | ⏳ not yet |
| Real desktop window / desktop file dialogs | ❌ not run (no GPU/display or portal here) |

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
- **Round-tripping a real backup is no longer lossy** (it was: semesters and most settings were ignored). The
  round-trip test compares the exported `data` with what the web app wrote, as JSON, field for field. Numbers are
  compared as numbers: serde prints `50.0` where JS prints `50`, which is the same value to every reader.
- **Two existing bugs found while doing this, both fixed.** (1) `enable_all_reminders` rebuilt the whole settings
  object, which would have reset the profile name and theme the moment reminders were switched on; it now sets the
  four reminder fields and leaves the rest (the web store spreads `...s.settings`). (2) `load()` replaced a data file
  it couldn't parse with the sample, which the next save then overwrote for good; it is now renamed to
  `homework.unreadable.json` first. The earlier "give old files their sample exams" migration is gone too: with
  import it could have added sample records to a real backup that has no exams.
- **Records whose subject has no semester are invisible**, as in the web app (the filter is "subject's semester is the
  active one"). Import keeps them, so they would still be in an export, just not shown. Not a regression, but a real
  port should probably repair or surface them.
- **Android's picker and file types:** passing a `json` filter would make Rune ask for `application/json` only, which
  can grey out a perfectly good backup. The Android open dialog is therefore unfiltered (checklist step 3 checks this).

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

## Try on the phone (Motion and swipes)

1. Open any tab: do the cards and rows rise in quicker now? Too fast, still slow, about right?
2. Homework → **+**: the sheet slides up from the bottom (no pop). Tap **Cancel**: it slides down. Do the same with Back, and with a tap on the dimmed area above the sheet.
3. Open the sheet again and **drag it down by the handle or the title**: it follows your finger and the background gets lighter. Let go at about a quarter of the way down: it should spring back. Pull further, or flick quickly: it slides away and the screen under it is the same as before.
4. Same on the Timetable class sheet, an exam, and a subject (Attendance → +). In the homework form open the subject list → **New subject…**: pull the subject sheet down: only it goes; the homework form stays, with what you typed.
5. In a sheet with a long form, scroll the fields with your finger: it should scroll, not move the sheet. Try dragging from a text field and from a button too: tell me if either starts moving the sheet when you meant to scroll or tap.
6. **Swipe the tab bar**: put a finger on Today and slide right along the bar: the tabs change under your finger (Timetable, Homework, Exams, Attendance) and you can slide back. Taps on the bar still work, also quick ones.
7. Swipe the bar while on Settings (opened with the gear): it should leave Settings for the tab you land on.

## Try on the phone (Shell changes)

1. Every tab: scroll to the very bottom. The last item should end fully above the floating bar, with nothing stuck behind it. (Timetable: the grid ends above the bar and the + button floats over it.)
2. Open each tab: things should rise in gently (fade + 10 px), a little staggered, like the web app. On Today the cards, class rows, homework and exam cards come in one after another. Does it feel right, too slow, too fast?
3. Tap the gear: Settings opens (the gear looks pressed). Tap it again: you're back on the tab you were on. Open it again and use the Back gesture: same.
4. Today: if some subject is below its target, the red bar is the first thing under the greeting; tapping it opens Attendance. (Mark a subject Absent a few times on Attendance to try.)
5. Reminder notifications and the closed-app test still open the right tab and sheet.
6. Dark mode: the bar, the icons and the gear read well.
7. Anything that is hard to tap because it sits too close to the bar or the header, or something that no longer scrolls into view: tell me where.

## Try on the phone (Today)

1. Open the app: it starts on **Today**. The bar is a floating rounded bar with five tabs, and Settings is a gear at the top right. Do the labels fit comfortably now? Do the icons look like the web app's? Is the bar high enough off the bottom edge / gesture bar?
2. Date and greeting match your clock and time of day. The three cards: attendance %, due (compare with Homework: overdue + due today), classes (compare with the Timetable column for today).
3. Under each of today's classes there are Present / Late / Absent / Excused. Tap **Late** on one: a "Late recorded" line, the class row gets a "late" badge. Tap **Present** instead: the mark changes (not two marks). Open Attendance → that subject → today's date: same mark.
4. Tap a class row: its edit sheet opens; Back closes it.
5. Homework section: tick one (it leaves the list and the Due card drops), tap one to open its sheet, tap a bell. They match the Homework tab.
6. Exams section (only if an exam is upcoming and ungraded): tapping opens the exam sheet.
7. If the green sample banner is showing, dismiss it, close the app fully, reopen: still gone.
8. Settings → Semester → Add: Today now shows 0 classes / nothing due and "Add a subject first". The button opens the subject sheet; add a subject, the button becomes "Add a class". Switch back with the chips.
9. (If you can) mark a subject Absent a few times on Attendance until it drops under its target: a red "Attendance below target" bar appears on Today and opens Attendance.
10. Reminders still work as before: with the app closed, tap a reminder notification (Settings → "When the app is closed" → test notification, or a real one): the app opens on the right tab (Homework / Timetable / Exams) with the item's sheet, even though it now starts on Today.

## Try on the phone (Subject management)

Only in the prototype. If you want to keep your imported data, export it first (Settings → Backup → Export…).

1. Attendance: a round **+** in the header and a pencil on every subject row. Tap **+**: a "New subject" sheet. Tap Add subject with the name empty: red "Give the subject a name", the sheet stays.
2. Type a name, a teacher, set the target to 20 (it should become 50 when saved), pick a colour → Add subject. A "Subject added" line, and it's in the list with its colour.
3. Pencil on it: the sheet is filled in. Change the name, clear the target field, Save: "Subject updated", target unchanged.
4. Open a subject (tap its row) → pencil next to the title opens the same sheet. With the sheet open, press Back: only the sheet closes, you stay in the subject. Back again: list.
5. Homework → + → open the Subject list: the last row is **New subject…**. Tap it, add one: the homework form is still open and has the new subject picked. Back with the subject sheet open closes only that sheet. Same on Exams and in the Timetable class form.
6. Timetable → add a class on the new subject; Homework → add something to it.
7. Edit the new subject → scroll to the bottom → Delete: the button changes to "Delete subject and its classes". Tap again: "Subject removed", and its class and homework are gone from every screen.
8. Settings → Semester: **Add** makes "Semester 2" active and empty (every screen empty). **Rename** → type a name → Save. Switch back with the chips.
9. Delete on the new semester: red confirm line; Cancel keeps it, Delete removes it and the app falls back to the first semester. Delete is greyed when only one semester is left.
10. Bottom of Settings → Reset: **Load sample week**: first tap changes the caption to "Tap again: replace this semester", second tap loads it into the active semester only. Open Backup card: **Undo sample week** brings your data back.
11. **Start fresh**: same two taps, wipes everything to one empty semester. **Undo start fresh** brings it back. Leaving Settings and returning un-arms a half-pressed button.
12. Close the app fully, reopen: everything from the steps above is still as you left it.

## Try on the phone (Import / export)

**Safety first:** do all of this in the *prototype* only. Never import a file into the real Homeroom app while
testing: Replace overwrites that app's data (that is exactly what this prototype's Replace does to its own sample data).

1. In the **real web/Tauri app**, Settings → Export, and note where the file went (Downloads?).
2. Prototype → Settings (top of the screen): a **Semester** card and a **Backup** card with Export… and Import….
3. Import… → the system picker opens. Can you select the web export (nothing greyed out)? Pick it.
4. A dialog "Replace this device's data?" names the backup's date and lists counts for the backup and for this
   device. Do the backup's counts match what the web app has for *all* semesters? Back (or Cancel) closes it and nothing changed.
5. Import… again → **Replace**. A green line says what was imported; **Undo import** appears.
6. Semester chips: if the backup has several semesters you now see one per semester. Compare the active one with the
   web app: Homework (open/done), Timetable, Exams (average), Attendance (percentages). Switch chips: every screen follows.
7. Export… → the save dialog suggests `homeroom-backup-<today>.json`. Save it somewhere you can find. A green "Saved …" line appears.
8. Please send me **both files** (the web app's export from step 1 and the prototype's from step 7): I compare them
   field by field; they should be the same data except `exportedAt`, `rev` and tombstones.
9. Undo import → your earlier prototype data is back (the sample, if you hadn't changed anything).
10. Import… → pick something that isn't a backup (a photo, a PDF, any JSON file): a red message, nothing changes.
11. Replace again, close the app fully, reopen: the data and the active semester are still there.
12. If **nothing happens** after you pick a file (no dialog, no red message), tell me: that would mean the picker's
    answer never reached the app. (From reading Rune's source it should not: a pending dialog is cancelled only when the
    window closes, not when the system picker covers the app.)
13. Optional: turn reminders on after an import; Settings → "When the app is closed" should list only the active
    semester's classes and the homework/exams of it.

## Try on the phone (Exams)

1. Bottom bar → Exams (★): the tabs fit (Today, Homework, Timetable, Exams, Attendance, Settings). Header says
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
