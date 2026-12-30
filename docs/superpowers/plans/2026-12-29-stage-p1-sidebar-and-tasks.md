# Stage P1: sidebar and tasks on Windows

**Goal:** a pinned sidebar you can use every day for tasks. No tracking yet.

**Architecture:** a Tauri 2 app in `apps/desktop`. Rust owns the SQLite database and the pinning; React only displays. One transparent sidebar window, plus a full window created on demand.

**Specs:** [version 1](../specs/2026-12-29-personal-version-design.md) · [task rules, §5](../specs/2026-12-29-team-day-sidebar-design.md) · [visual design](../../../DESIGN.md)

**How it is built:** natively in one session, tests first for the database and the button logic, then checks in the running app.

## Limits for every task

- Nothing is sent over the network. The font ships with the app.
- No invented data. Activity totals, score, pause and "End workday" stay out until stage P2 can fill them; the bell and meetings until P4. The ribbon shows the hours, now, and the times of today's tasks.
- Every text exists in English and French. The app follows the Windows language until the person chooses.
- Tests never touch the real data folder or the Windows startup list.

## Files

| File | Job |
|---|---|
| `src-tauri/src/db.rs` | Tables, tasks, repeats, carry-over. No Tauri code, so it is tested alone |
| `src-tauri/src/dock.rs` | App bar, on/off, window shape, full-screen apps, screen changes |
| `src-tauri/src/lib.rs` | Commands, windows, day change, single copy, startup |
| `src/lib/` | Commands with types, dates, texts, button movement rules |
| `src/sidebar/`, `src/full/` | The two screens |
| `src/theme.css` | Colours, light and dark |

## Rules decided here

- **Data:** `tasks(id, title, note, day, time, status, sort, repeat_id, carried_from, created_at, updated_at, deleted_at)`, `repeats(id, title, note, time, rule, start_day, end_day)`, `settings(key, value)`. IDs are UUID version 7. `status` is `todo`, `doing` or `done`; the database allows one `doing`.
- **Carry-over:** when the app starts and when the date changes, unfinished one-time tasks from past days move to today and remember their first day. Unfinished repeating tasks stay on their day.
- **Repeats:** daily, weekdays or weekly. Each day's copy is created when that day is shown, and only once, even if it was deleted or moved.
- **Sidebar window:** always 320 px wide and as high as the work area. When off, its shape is cut down to the round button, so clicks elsewhere reach the window underneath. The window is then also unregistered as a bar, so the space goes back to Windows.
- **Short screens:** the ribbon scales to the height, and only the task list scrolls.

## Most likely problems, each with a check

1. The app is closed for several days, then opened: tasks carry over once, with no duplicates.
2. A second start of the app shows the first copy instead of adding another sidebar.
3. Screen settings change, or a screen is unplugged: the sidebar returns to the right edge of the main screen.
4. A very long or empty task title: long ones wrap to two lines, empty ones are refused.
5. The app is stopped by force: tasks are kept. Windows keeps the space reserved until the app starts again; Quit, updating and uninstalling give it back at once.

## Tasks

- [x] **1. Project:** builds, and `npm test` runs the interface tests and type check. `cargo test` runs the core tests.
- [x] **2. Database:** tests for each rule above, plus a reopen after a forced stop.
- [x] **3. Pinning and round button:** a maximized window ends at the sidebar; off gives the space back; a click beside the button reaches the window underneath; a click never moves it and a drag never toggles it; both choices survive a restart.
- [x] **4. Sidebar screen:** matches the design in light and dark; text contrast at least 4.5 to 1; works with the keyboard.
- [x] **5. Full window:** week, month, dragging a task to another day, repeats, settings. A moved task shows in the sidebar at once.
- [ ] **6. Installer:** one file for the current user, no administrator rights. Starts with Windows, which can be turned off.

## Checked on this PC, 29 and 30 December 2026

Windows 10, main screen at 125 %, a second screen connected.

- Core tests: 14 of 14, including pinning on the real screen. Interface tests: 13 of 13. Screen checks with a stand-in core: all pass.
- The real app: pinning, on and off, dragging the button, tasks, both windows, both languages, change of day at midnight, a second start, forced stop, restart and Quit.
- Explorer while the sidebar is on, off and switched. This found a serious bug, now fixed: with the sidebar off, the first version stayed registered with a width of zero, and Explorer filled the memory (25 GB) and froze once. Measured again with the final code: idle, with steady memory. Any later change to `dock.rs` must repeat this measurement.
- The setup file: install, install again over a running copy, uninstall a running copy. Nothing is left behind and the space comes back.
- Full-screen apps, sidebar on: checked by sending the app the notice Windows sends.

Still to check:

- "Start with Windows" after a real restart of the computer (task 6).
- A real full-screen video or game, with the sidebar on and off.
- Unplugging a screen or changing its scale while the app runs.
- Another computer, and Windows 11.
- Once, the first opening of the new program from a script waited for minutes. Explorer was frozen by the bug above at that time, which is the likely cause. It did not happen again.
