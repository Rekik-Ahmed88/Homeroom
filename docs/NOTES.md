# Porting notes: the web app's screens in Rune

How each screen of the old Tauri/React app (`com.homeroom.app` up to 0.1.1; its last commit is `09448bc`) was rebuilt in Rust with [Rune](https://github.com/anomalyco/rune), what differs on purpose, and what to know when changing it. Source file names in backticks like `src/routes/homework.tsx` refer to that commit.

Why Rune: it was the only candidate of Slint, NSH, Dioxus and Rune that gave one Rust code base with a GPU-drawn UI on Android and desktop, with working text input, rotation, a document picker and notifications on a real phone (Samsung SM-S938B, Android 17). Slint crashed at launch with the NDK available at the time, and Dioxus had no usable text input on Android. The code is pinned to one Rune revision (see `Cargo.toml`); Rune is pre-release, so bumping it is a deliberate step.

LAN sync is ported too (last section). The Android app scans the pairing QR code in-app (`QrScanner.kt` + `scan.rs`); the phone's camera app works too.

## Homework

| Web app | Rune app |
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

| Web app | Rune app |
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

| Web app | Rune app |
|---|---|
| `checkReminders` rules: classes N minutes before they start (once per class per day); homework due today or within its own days (once per due date per day); skips done, overdue, switched-off | ✅ `reminders::due`, same semantics, 9 unit tests incl. the minute-window edges |
| Evaluated on launch and every minute while the app is open | ✅ every minute and on the first tick, driven by the app's `poll`; also re-run when a setting changes |
| In-app toast + OS notification | ✅ toast, and a real Android `NotificationManager` notification through `rune-notify` |
| "Seen" list so a restart doesn't repeat | ✅ `reminders-seen.json` next to the data file |
| Settings: master switch (`enableAllReminders`), class minutes, homework days, enable system notifications | ✅ a Settings tab; the number fields are − / + steppers (below 0 = off). Exam days are stored but exams aren't in the app |
| Per-item bell on homework cards | ✅ tap to turn the item's reminder on (category default) or off; dimmed when the master switch is off. The icon is a plain ◷ glyph, not the web's bell |
| Notification permission (Android 13+) | ✅ asked when you turn reminders on, from the bell, or from "Enable"; status shown in Settings |
| Tap a notification | ✅ opens the homework item or class it was about (also from a cold start) |
| — | **Send a test** button in Settings: posts a notification through the same path, to check permission and delivery without waiting for a due item |

While the app is open it evaluates these rules every minute, like the web app's 60 s `setInterval`. For a
closed app see "Closed-app reminders" below.

## Exams

| Web app | Rune app |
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

| Web app | Rune app |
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
from an earlier build of this app, which has no semesters, gets "Semester 1" on load, as the web migration does.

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
shown in UTC, not local time; there is an Undo; no "start fresh" / "load sample" (not in the app).

**Not modelled but preserved:** the profile name, theme and "sample banner dismissed" aren't shown or editable here
(there is no theme switch yet), but they survive import → use → export.

## Today

Port of `src/routes/index.tsx`. The web app's home route; it is now the first tab and what the app opens on.

| Web app | Rune app |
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
| Rise-in animations, settings gear in the header | ✅ both (see the end of this file). The red banner sits at the top here, above the sample banner and the stat cards (the web app puts it below Homework; moved at the owner's request) |

![today](shots/today.png) ![today, dark](shots/today-dark.png) ![free day](shots/today-free-day.png)

## Subject and semester management

Until now subjects only came from imports or the sample. Ported from the web app's `store.ts` and `subject-form.tsx`
(`src/manage.rs` holds the pure operations, same tombstone rules as `applyBackup`):

| Web app | Rune app |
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

Not in it: the app tour, TalkBack testing, a configurable time for the closed-app homework/exam reminders.

## Layout of the code

- `src/date.rs`, `src/model.rs`: pure logic (dates, store operations, grouping, timetable selectors, overlap,
  semester scoping, sample data). No UI dependency. `src/backup.rs`: backup parse / apply / export (pure, tested);
  `src/backup_ui.rs`: the Settings cards, the import dialog and the file-picker calls.
- `src/reminders.rs`: reminder rules and settings (pure, tested). `src/study.rs`: exam and attendance rules (pure, tested). `src/background.rs`: the closed-app plan (pure, tested).
- `src/ui.rs`: palette and shared widgets (button, chip, badge, switch, subject select, steppers).
- `src/today.rs`: the Today tab (its numbers are pure functions, tested). `src/manage.rs`: subject / semester operations (pure, tested). `src/subjects.rs`: the subject sheet. `src/semesters.rs`: the Semester card and the Reset card.
- `src/homework.rs`, `src/timetable.rs`, `src/exams.rs`, `src/attendance.rs`, `src/settings.rs`: one screen each (view + its state methods); `settings.rs` also holds the reminder runner.
- `src/os.rs`: the OS notification API behind a small interface (`rune-notify` in real builds, an in-memory fake in tests), plus the Android JNI glue.
- `android/com/homeroom/app/`: `HomeroomActivity.kt` (registers with `rune-notify`, arms alarms when left, passes taps on) and `Background.kt` (the alarm scheduler, `ReminderReceiver`, `BootReceiver`); included by `rune.toml` `sources`.
- `src/merge.rs`: the sync merge (pure, tested). `src/sync_net.rs`: the encrypted TCP transport (std threads, tested over loopback). `src/sync.rs`: pairing config, push / receive, the first-sync question (tested with two `State`s). `src/sync_ui.rs`: the Settings card.
- `src/lib.rs`: app state, shell (bottom bar, snackbar, FAB), timers, scenes.
- `src/tests.rs`: UI tests through Rune's headless `Runtime` (tap by key, run frames).

## Things I noticed

- **Snackbar position bug in the first APK (found now).** `El::pin` takes `(left, top, right, bottom)`; the
  homework snackbar passed them in a different order, so on the phone it was probably at the top, not above the
  bottom. Fixed, with a test.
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
  `android/com/homeroom/app/HomeroomActivity.kt` (`class HomeroomActivity : RuneActivity()`, registered in
  the manifest and included via `rune.toml` `sources = ["android"]`) which calls two JNI functions defined in
  `src/os.rs` (`Java_com_homeroom_app_HomeroomActivity_nativeActivity` / `…_nativePermissionResult`).
  That's one Kotlin file and about 30 lines of Rust glue (`unsafe`, hence `deny` rather than `forbid` for
  `unsafe_code`), but it is the kind of host plumbing a real port would own. Rune could do this itself;
  worth an upstream issue. The one-second permission re-read stays as a backstop.
- **Closed-app delivery is Kotlin + files, not `rune-notify`.** `rune-notify` posts immediately and has no
  scheduling, and loading the whole Rust library inside a broadcast receiver of a dead process was too risky to
  ship untested, so the receiver is plain Kotlin that only shows what Rust planned (see "Closed-app reminders").
  The cost: the exchange is a handful of files in the data folder rather than a typed API.
- **Notification icon and channel:** the status-bar icon is the launcher icon's notebook mark as a one-colour vector (`res/drawable/ic_stat_homeroom.xml`; Android shows status-bar icons by their alpha only, so the coloured launcher icon cannot be used), set for `rune-notify` through `HomeroomActivity.nativeSmallIcon` and used directly by the closed-app receiver. `rune-notify` creates a silent low-importance channel by default, so in-app reminders arrive without sound unless `Notification::sound(true)` is set (a one-line change in `os.rs`); the receiver's own channel (`Background.channel`) is high importance.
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
  can grey out a perfectly good backup. The Android open dialog is therefore unfiltered.

## Shell and motion

- Header: "Homeroom" (the month name on the Timetable) and a gear that opens Settings over the current tab; the gear again, or Back, returns. Five tabs in the web's order. The bar floats 12 pt above the bottom edge; screens pad their bottoms (`Pal::clear`) so the last item scrolls clear of it. Swiping along the bar changes tabs.
- Icons are the web app's lucide icons (lucide-react 0.510.0, ISC licence), drawn from their SVG source (`src/icons_data.rs`) with Rune's `OwnedIcon`.
- `animate-rise` is Rune's enter transition (fade + 10 pt up, spring 0.3 s, 30 ms stagger, 25 ms for list rows, six steps at most). Sheets slide up from the bottom and close the same way in reverse (0.32 s); a swipe down dismisses them (110 pt or a 700 pt/s flick, otherwise they spring back).

## LAN sync

Ported from `src-tauri/src/sync.rs`, `src/lib/sync.ts` and `src/lib/merge.ts` at `09448bc`. The wire format is the old one byte for byte (`HRM1` frames, HKDF salt/info, confirm strings, `push` / `seed` / `want` / `peek` envelopes), so the design that was proven on phones is unchanged; only the plumbing differs.

- **Threads and state.** `Net` (`sync_net.rs`) knows nothing of the app: it reports `Event`s to a callback. `sync.rs` turns each into a closure queued in an inbox that the UI thread drains (`State::sync_drain`; the real app wakes it with `HANDLE.update_if`, tests call it themselves). All blocking calls (bind, dial, handshake, sending) run on worker threads; one sender thread keeps messages in order and quietly redials a dropped host (10 s cooldown).
- **`rev` and echoes.** An edit goes through `persist()` (bumps `rev`, schedules a push 500 ms later). Data adopted from a peer goes through `write_data()` instead: it keeps the merged `rev` and is not pushed back. Otherwise the receiver would look newer than data it never wrote and win the next settings conflict. A push is answered only if the fingerprint of the merge differs from what the sender sent, which ends every exchange.
- **Merge** (`merge.rs`): union by id, tombstones (kept 180 days) win, a record on both sides takes the side with the higher `rev` (a tie goes to the smaller canonical JSON, the same on both devices), records whose subject or semester is gone are dropped, the active semester falls back deterministically. `canon` relies on `serde_json`'s sorted map (a test pins it; `preserve_order` must stay off). Unknown fields (`extra`) are compared and travel.
- **Views.** After a merge, a sheet is closed only if the record or subject it edits is gone; everything else the user has open stays.
- **Android.** `INTERNET` is declared. With `targetSdk` 35 the system grants local-network access implicitly; targeting 37 would need `ACCESS_LOCAL_NETWORK` and a runtime request ([docs](https://developer.android.com/privacy-and-security/local-network-permission)). Hosting only works while the process lives (no foreground service).
- **QR pairing.** The host draws a QR code of `homeroom-sync://pair?addr=<ip:port>&code=<code>` (`qrcode` crate without image support; `sync_ui.rs` draws one bar per run of dark modules, whole-point modules on a white box; a test decodes the modules with `rqrr`, and the same decoder read a rendered screenshot). The guest's camera app offers the link; an intent filter on `HomeroomActivity` (`launchMode="singleTask"`, so a running app gets `onNewIntent` instead of a second Activity) hands it to Rust through `sync-link.txt` + `nativeOpenRequested`, like a tapped notification. Rust only **fills in the join form** and switches to Settings: a scanned code must not pair by itself, or someone else's QR code would send this device's data to their host. The link's address must be an IP literal. That path needs no camera permission.
- **In-app scanner (Android only).** The join panel's *Scan QR code* button raises a flag (`scan::request`); `HomeroomActivity` polls it (`nativeTakeScanRequest`, every 250 ms while resumed: Rune can't call into Java and `Tx::open_url` refuses any scheme but http/https/mailto) and asks for the CAMERA permission (request code 4242, answered before the notification-permission forward) before `QrScanner` adds a full-screen overlay with `addContentView`: a `TextureView` preview from the platform `android.hardware.Camera` (no AndroidX in this build), opened on its own `HandlerThread` so its preview callbacks and the decoding stay off the UI thread, orientation locked while it shows, Back (registered at `PRIORITY_OVERLAY` on API 33+, plus `onBackPressed`) and `onPause` close it and release the camera. Five frames a second the brightness plane (width ≤ 1280) is written to `scan-frame.raw` in the data folder and `nativeScanFrame(w, h)` decodes it with `rqrr` (a dependency on Android only: `scan::read_frame`, tested on the host with generated frames, turned and foreign codes). A valid pairing link goes through `open_sync_link` exactly like a camera-app link (fills the form, never pairs by itself) and the overlay closes; another QR code just changes the hint line. Raw JNI array calls were avoided on purpose (no way to test them here), hence the file. The desktop app doesn't show the button.
- **Differences from the old app.** No in-app scanner. Handshake frames are capped at 4 KB (the old cap was 32 MB before authentication). The host listens with a blocking `accept` and is woken to stop by a throwaway connection, instead of polling every 150 ms. Unpairing on the host drops its guests directly instead of restarting the listener.
- **Not done.** No TCP keep-alive or heartbeat. A link that dies silently (a Wi-Fi change) can look connected until a write fails, so an automatic push may go nowhere until the next one; **Sync now** therefore always dials afresh and only says "Synced" after a new handshake and write. Address candidates are ranked by interface name (Wi-Fi and Ethernet before mobile data, VPNs and container bridges).

## Desktop layout

One `view`, two shells, chosen by the window width (`cx.window_size()`, `WIDE_AT` = 820 points; the window can be resized across it). The desktop app only: Android never gets the wide shell, even sideways, because a phone's sheets have to sit above the keyboard):

- **Pal carries the layout.** `Pal.wide` and `Pal.gutter` (left/right padding of a screen: 20 on a phone, whatever centres a `COLUMN_W` = 720 column beside the sidebar, `TIMETABLE_W` = 1080 for the grid, never under 28) are what the screens read, so no screen knows about the sidebar: the six screen-level scroll columns use `px(p.gutter)` instead of `px(20.0)`. The scroll view still spans the window, so the wheel works over the margins.
- **Sidebar** (`wide_shell`, `side_item`): app name, the five tabs, Settings at the bottom, each with its shortcut. The same keys as the phone bar (`nav-today` …, `nav-settings`) so tests and `go()` are shared; the header gear, the floating bar, the swipe gesture and `NAV_H` clearances are phone-only (`p.clear` is 32 on a wide window).
- **Dialogs, not sheets** (`ui::sheet_shell` with `p.wide`): a centred 560-wide panel (at most 720 tall) over a scrim that closes on click, a fade instead of the slide, no grabber, no pull-down. The import confirmation is capped at 480.
- **Shortcuts** (`on_key`, an `AppSpec` hook that hears keys nothing focused took): `Command` is Ctrl off macOS, ⌘ on it. Ignored while a sheet or the import dialog is open.
- **Pointer polish:** `hover_fill`/`hover_brightness` and a pointer cursor on buttons, chips and sidebar entries. The window opens at 1080×760 with a 400×560 minimum on desktop.
- Not done: window size isn't remembered between runs; no drag-to-reorder or multi-column Today; the timetable keeps the phone's single-pane grid (it just gets wider).
