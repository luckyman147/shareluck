# Team Day, desktop app

A sidebar with the tasks of the day, a timer, the workday in colours, focus sessions, and task suggestions from Claude Code or OpenCode, for Windows. Version 0.4 of the [roadmap](../../docs/superpowers/plans/2026-12-29-roadmap.md).

## Commands

Run them in this folder. They need Node.js 22, Rust 1.95 and the Visual Studio C++ tools.

| Command | What it does |
|---|---|
| `npm install` | Gets the packages, once |
| `npm test` | Type check and interface tests |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Database, workday, focus and button area tests |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored` | Tests on the real computer. One reserves space on the screen for about a second, one opens the microphone for a moment without recording |
| `powershell -ExecutionPolicy Bypass -File tests/no-refresh.ps1 -Exe <team-day.exe>` | Before each setup file. Fails when the floating sidebar changes the screen space even once, which would make other apps redraw |
| `npm run tauri dev` | Starts the app while working on it |
| `npm run tauri build` | Makes the setup file, about 2 MB |

Set `TEAM_DAY_DATA` to a folder to run the app with separate data. It then also leaves the Windows startup list alone.

### Ubuntu

`npm run tauri build -- --bundles deb` on Ubuntu 24.04 or newer, with `libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev patchelf`. `bash tests/ubuntu.sh out` starts the installed app on a GNOME desktop without a screen, uses it, and puts pictures into `out`. The automatic build does both; its result holds the `.deb` and the pictures.

## Where things are

- `src-tauri/src/db.rs`: tasks, repeats, carry-over, settings
- `src-tauri/src/activity.rs`: the workday, the active check, and reading the signals from Windows
- `src-tauri/src/day.rs`: the day in colours, categories, focus sessions, the note of the day
- `src-tauri/src/categories.rs`: which kind of work known programs are
- `src-tauri/src/ai.rs`: finding, asking and connecting Claude Code and OpenCode
- `src-tauri/src/link.rs`: the MCP helper (`team-day.exe --mcp`) and its private pipe to the running app
- `src-tauri/src/dock.rs`: floating or keeping its own space, and the window shape when the sidebar is off
- `src-tauri/src/lib.rs`: what the windows may ask the core
- `src/sidebar`, `src/full`, `src/timer`: the three windows
- `src/lib`: dates, texts in English and French, button movement

Data is in `%LOCALAPPDATA%\app.teamday.desktop`, all of it on this computer. Uninstalling the app keeps it, unless you tick the box to delete it.

## What is recorded

Only between Start workday and End workday, only after the person accepted, and not during a break: the program in front, when it started and ended, and active or away. Never window titles, website addresses, typed text or pictures. To notice a call, it checks whether a microphone is in use; that is not stored, and nothing is heard. Activity is deleted after 90 days, or at once in Settings. A program for which you chose a category keeps its name and that choice. No AI gets it.

## Claude Code and OpenCode

The person picks one in Settings, or none. Choosing it adds one entry, `team-day`, to that tool's own list of MCP servers; choosing "No AI" or uninstalling removes it. The tool then has two functions: `list_tasks` and `suggest_tasks`. A suggestion becomes a task only when the person presses Add.

"Suggest my day" runs `claude -p` or `opencode run` once, in an empty folder, with all their tools off. It uses the person's own sign-in. The task titles, notes and times go to that AI's provider.

## Computers that block Microsoft Edge

The app draws its screens with Microsoft Edge WebView2. Windows 11 has it, and the setup file adds it when it is missing. On a computer where Edge's updater is blocked, that step does nothing.

For those, make a setup file that carries its own copy:

1. Download the x64 "Fixed Version" from Microsoft's WebView2 page and unpack it into `src-tauri/webview2`, so that `src-tauri/webview2/msedgewebview2.exe` exists.
2. Run `npm run tauri build -- --config src-tauri/tauri.with-webview.conf.json`.

This copy does not update itself. Make a new setup file from time to time to get Microsoft's security fixes.
