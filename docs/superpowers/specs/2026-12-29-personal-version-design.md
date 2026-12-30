# Version 1: personal app

Date: 2026-12-29 · Status: approved by the user on 2026-12-29 ("Start building")

The user asked for the app to be made "for personal computer for first". This page says what that first version is. The [team design](2026-12-29-team-day-sidebar-design.md) stays the plan for later, and "§" refers to its sections. Items marked **(call)** were chosen by Claude.

## What it is

An app for one person on one computer. Install it, open it, and it works: no account, no server, no team, no internet. Everything it records stays on that computer.

A day with it:

1. Click "Start workday". The sidebar shows today's tasks and the ribbon starts to fill.
2. Work. The app notes which kind of work is in front, and nothing else.
3. Click "End workday". Within a few minutes there is a one-page report with a grade.

## Turning the sidebar on and off

The user asked for a toggle pinned in the middle of the right side of the screen. It is a round button that is always there:

- One click hides the whole sidebar and gives its space back to other windows. A click in the same place brings it back.
- Holding it for 0.3 seconds, or starting to drag, lifts it with a short animation. It can then slide up or down the edge, and it stays where it is left.
- The ring around it shows the day's colours, so the day is visible with the sidebar off.
- **Hiding the sidebar does not stop tracking (call).** The dot on the button still shows whether tracking is on. To stop it, pause or end the workday.
- Reminders still appear as desktop notifications while the sidebar is off.
- The app remembers the choice after a restart. If the sidebar is moved to the left side, the button moves with it.
- The button disappears behind full-screen videos, games and presentations, like the sidebar does.
- It replaces the 48 px strip from the team design (call): two ways to shrink the sidebar would be confusing. The details are in the [visual design](../../../DESIGN.md).

## What changes from the team design

| | Version 1, personal | Later, team |
|---|---|---|
| Sidebar, tasks, repeats, carry-over, week and month | Yes | |
| Start, pause and end workday; activity tracking (§7) | Yes | |
| Efficiency score and grade (§8, §9) | Yes, same rules | |
| Daily report written by the chosen AI (§9) | Yes: included model, larger model, own API key, or no AI | |
| Monthly efficiency | Yes | |
| Meetings | Typed in by hand, with a reminder 10 minutes before | Google Calendar, Outlook, invitations |
| Alerts | Desktop notifications for meetings and deadlines | Emails for urgent events |
| English and French | Yes | |
| Several connected desktops | No | Yes |
| Tickets | No; use tasks | Yes |
| Accounts, server, manager, Team page | No | Yes |

Small differences that follow from this **(calls)**:

- The report is ready as soon as it is written. There is no 10:00 release and no "Share it now". The person can add a note for themselves.
- "Points to check" are written to the person, still as questions.
- The person sets their own job profile, categories, hours and time limits.
- The first-run page says what is recorded, that it stays on this computer, and which AI writes the report. Choosing an API key still needs its own separate acceptance.
- A copy of the data is saved on the computer each night and kept for 7 days. "Save a copy" and "Restore" let the person keep one elsewhere. A saved copy never includes the API key.
- Old activity is deleted after 90 days and reports after 12 months, as in §10. The person can change both or delete everything.

## Windows first, then Ubuntu (call)

Version 1 is built for Windows 10 and 11, then for Ubuntu 24.04 and 26.04. The reason is risk: pinning and tracking are well supported on Windows, while on Ubuntu they need a GNOME extension that has not been tested yet. The screens, tasks, score and report code are shared, so Ubuntu adds only the system-specific parts.

## Approaches considered

| Approach | Trade-off | Result |
|---|---|---|
| A. Personal app with no server | Usable soonest, private, nothing to rent or maintain. The team parts come later | **Follows the request** |
| B. Team app used by one person | No later step, but one person would need a server and an account | Not picked |
| C. Separate small app, thrown away later | Slightly faster at first, then everything is built twice | Not picked |

## Ready for the team version

These cost almost nothing now and avoid a rewrite later:

- Same table names, IDs and score rules as in the [data design](../../architecture/data-and-sync.md).
- All data goes through the core, so sync can be added in one place.
- **Joining a team later never uploads earlier activity.** Tracking before that day was private and stays private. Tasks are uploaded only if the person agrees.

## How we know it works

- With the internet off from installation to report, everything works with the included model. Website names still arrive, because the browser extension talks only to the app.
- The app sends nothing over the network unless the person chose an API key, downloads a larger model, or checks for updates.
- A maximized window sits beside the sidebar, on one or two screens. With the sidebar off it fills the screen, and the round button stays in the same place and still works.
- A scripted 30-minute session is categorized with under 1 minute of total error.
- Nothing used before "Start workday" or after "End workday" is in the database, and neither are page titles or full addresses.
- A power cut loses at most 30 seconds of activity and no tasks.
- The same day always gives the same grade, with every model choice.
- On average over a workday it uses under 2% processor and 300 MB of memory, not counting the minutes when the report is written.
- Every screen reads correctly in English and French.
