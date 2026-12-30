# Data and sync

## Main tables

```
groups ──< people ──< desktops ──< tasks >── tickets ──< comments
   │         │            │
   │         │            └──< activity_blocks
   │         ├──< workdays        start, end, pauses
   │         ├──< day_totals ──── reports ──< report_versions
   │         ├──< calendars ──< meetings ──< meeting_people
   │         ├──< alerts ──── emails
   │         └──< consents
   └──< manager_groups >── people (managers)

 streams, change_log, applied_changes      sync
 categories, job_profiles, settings        rules
```

`A ──< B` means one A has many B.

| Table | Key points |
|---|---|
| `tasks` | Belongs to a desktop. Its ID is made on the desktop, so tasks can be created offline |
| `tickets` | The number (#42) is given by the server. A ticket made offline shows "new" until it is sent |
| `activity_blocks` | Key: desktop, day, block number. Only the fields listed in §7, so there is no place to store a page title |
| `day_totals` | One row per person per day: time by category, focus, tasks, score, grade |
| `report_versions` | Every published version of a page. Old ones are never changed |
| `calendars` | Access tokens, encrypted with a key kept outside the database |

IDs are UUID version 7. They can be made on any computer without clashing, and sort by time, which keeps indexes compact. Times are stored in UTC, and each day is worked out in the team's time zone.

## Tasks, tickets and meetings: two-way sync

Every desktop keeps a local copy, so the sidebar opens at once and works offline.

**What a desktop follows.** Two numbered lists of changes, called streams:

- `person`: that person's tasks on all desktops, meetings, alerts, own reports
- `company`: open tickets, names of colleagues, categories and settings

Managers do **not** receive everyone's tasks. The Team page loads what it shows and follows changes only while it is open. A manager of 500 people therefore has a sidebar as light as anyone else's.

**Sending a change**

1. The desktop saves the change locally together with an entry in its outbox. The screen updates at once.
2. The entry is sent with a unique ID and only the fields that changed.
3. The server checks permission, saves it, and gives it the next number in the stream, all in one transaction.
4. If the answer is lost, the desktop sends it again. The server recognizes the ID and does not apply it twice.

**Receiving changes.** The desktop remembers the last number it has. On reconnecting it asks for everything after that. Changes are kept for 30 days; a desktop away for longer reloads its lists in full.

| Problem | How it is handled |
|---|---|
| Two people edit the same task offline | Different fields: both are kept. Same field: the last to reach the server wins (§5) |
| One change finishes saving after a later one | Numbers are given per stream under a lock, so a desktop can never skip one |
| A task moves to someone else's desktop | It is removed from the first person's stream and added to the second's |
| A task was deleted while someone edited it offline | It stays deleted, and the person is told |
| The server is restored from a backup | Its numbers go back in time. Each restore gets a new database ID; desktops notice it, reload, and resend their last 2 days of changes and last 14 days of time blocks |

After a restore, if two people edited the same field during the lost hours, the older edit can win. That is rare and accepted.

## Activity: one-way sync

Time blocks are only ever created by their own desktop, so they need no conflict handling.

```
 app in front changes
        │
        ▼
 tracker makes a block ──► local database ──► batch every 60 s ──► server
                                 │                                    │
                                 ▼                                    ▼
                       live bars and score              new blocks from the person's
                                 ▲                      OTHER desktops come back
                                 └────────────────────────────────────┘
```

- Every block has a number. Sending it twice only overwrites it with the same data, so retries are safe.
- The answer to each upload contains blocks from the person's other desktops. The sidebar can then count shared time once and show the same score as the server.
- Switches shorter than 5 seconds join the previous block. This greatly reduces rows and stays within the accuracy target (§12).
- The desktop keeps sent blocks for 14 days in case the server must be restored.

**Official totals.** At "End workday", the server calculates the whole day again from the blocks. It never adds to a running total, so late or repeated data cannot make the total wrong. One day is a few hundred rows and takes milliseconds. Late data runs the same calculation (§9).

## Growth of the largest table

`activity_blocks` is the only large table: up to 13.5 million rows at 500 people. A normal table with a nightly clean-up handles this. The day is already part of its key, so it can later be divided into one part per day without changing the app. Do that if the nightly clean-up takes more than 10 minutes.
