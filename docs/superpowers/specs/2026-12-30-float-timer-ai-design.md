# Floating sidebar, quick tasks, pinned timer and AI suggestions

Date: 2026-12-30 · Version 0.2.0 · Adds to the [personal version design](2026-12-29-personal-version-design.md)

## Why

- After 0.1.0 started, other apps "refreshed". Each time the sidebar started, showed, hid or quit, Windows changed the free screen space once, and every maximized window was resized and redrawn. Measured on the user's PC: one change per action, none while idle.
- Adding a task took too many steps. The user wants to write a task, save it, and set a timer only if they like.
- The user wants a timer that stays on the screen, for the task or for the day.
- The user wants Claude or OpenCode to suggest tasks for the day.
- **"The user could choose":** none of this is forced. The choices are shown at first start and stay in Settings.

## What the person chooses

| Choice | Options | Before they choose |
|---|---|---|
| Sidebar | Float over other windows · Keep its own space | Float |
| Timer box | Shown or not; the hour the day ends | Not shown; 18:00 |
| AI | None · Claude Code · OpenCode | None |

## How it works

**Sidebar.** Floating: nothing is reserved, so no window is resized. It covers the right edge of other windows while open. Keeping space: as in 0.1.0, and each show or hide resizes maximized windows. The choice says so. Space is taken or given back once a second at most: about thirty changes within a second made Explorer fill the memory. The sidebar itself reacts at once.

**Quick tasks.** One line is always there. Enter saves the task for today. Then "15, 25, 45, 60 min" appears under it, and can be ignored. Time of day, note and other lengths stay under Edit.

**Timer.** A task with a length counts down while it is the current task. It pauses with the task, when the app closes and while the computer sleeps. When the time is up, the box says so and offers 5 more minutes or finishing. The box appears for this even when it is not pinned. The box can show the day instead: the time left until the day ends.

**AI, two ways.**

1. *From the AI tool.* `team-day.exe --mcp` is a small MCP server that Claude Code or OpenCode starts. It has two tools: read tasks, and suggest tasks. It passes requests to the running app over a pipe on this computer, so only the app writes its database.
2. *From the sidebar.* "Suggest my day" runs the chosen tool once, with all its own tools turned off, and reads up to 4 suggestions. OpenCode keeps every chat, so the app deletes its own one afterwards. When the provider refuses because a usage limit is reached, the app says so within seconds.

Suggestions wait in their own list for today. **Add** makes a task, **No** hides it. No tool can add, change or delete a task.

## Rules

- With AI set to None, both ways are closed, and the connection is removed from the AI tool.
- Task titles, notes, times and lengths go to the AI's provider only when one of the two ways is used. The settings page says this.
- Text from an AI is shown as plain text, at most 200 characters for a title.

## Approaches considered

- **Hide the resizing instead of avoiding it:** not possible. Windows sends the change to every app.
- **The MCP server writes the database itself:** simpler, but AI tools installed from a Windows package see a private copy of the data folder, so suggestions could disappear.
- **Calling an AI service with a key:** planned for the daily report. Here the person already has Claude Code or OpenCode, signed in.
