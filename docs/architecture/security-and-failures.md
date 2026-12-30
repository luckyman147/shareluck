# Security, failures and tests

## Who can see what

"Manager" below means a manager of that person's group if you choose group limits, or any manager if you do not.

| Data | The person | Teammates | Manager |
|---|---|---|---|
| Tasks | Yes | No | Yes |
| Tickets | Yes | Yes | Yes |
| Imported meeting titles | Yes | No | No, only total time |
| Time blocks | Yes | No | No, only the report and totals |
| Report | Yes | No | From 10:00 the next day, or when shared |
| API key | On their computer only | No | No |

- Permission rules are in one file, and every request must pass through it. A request with no rule is refused, so a forgotten check fails safely.
- Rules are applied inside the database query. The server never loads data first and hides it afterwards.
- The server treats every desktop as untrusted, because it belongs to the staff. It checks sizes, times and owners, and calculates every score itself.

**Limit to know about:** a skilled person can change the app on their own computer and send false activity. No tracker on a personal computer can fully prevent this. The report supports a conversation; it is not proof.

## Protecting the data

| Item | Protection |
|---|---|
| Traffic | HTTPS only |
| Passwords | Argon2id; sign-in attempts limited; two-step sign-in for managers |
| Desktop access | One token per desktop; revoking it closes the live connection at once |
| Calendar access | Read-only; encrypted; key kept outside the database |
| Backups | Encrypted before leaving the machine |
| Logs | Record numbers and IDs only, never titles, website names, emails or keys |
| Browser extension | Sends the website name only; the core removes anything more before saving |
| Database | Not reachable from the internet |

## When something breaks

| What breaks | What people notice | What happens |
|---|---|---|
| Internet at one desktop | "Offline" and score for "this desktop only" | Everything is saved locally and sent later |
| The server | Same as above, for everyone; no emails or calendar updates | Desktops reconnect after a random wait |
| PostgreSQL | Same | The API reports itself unhealthy; nothing is accepted that cannot be saved |
| The worker | Emails and calendars stop; tasks still sync | It restarts; jobs were saved and continue |
| The mail service | Emails are late; desktop alerts still work | Retries; meeting reminders that are too late are dropped |
| Google or Microsoft | Old meetings with "last updated 14:05" | Retries with longer waits |
| Calendar access withdrawn | "Reconnect your calendar" | Checks stop until the person signs in again |
| GNOME extension or browser extension | A warning in the sidebar | The report shows a gap or missing website names, never idle time |
| The AI model | The app says why | Included model, then standard sentences |
| The disk fills | An email at 80%, before anyone notices | Clean-up, or a larger disk |
| The whole server is lost | Work continues locally | Restore on a new machine. Tasks and activity from the lost day come back from the desktops. Email history and changes made only on the server since the backup are lost |

A wrong clock on a computer could put work at the wrong time. Each upload compares clocks; a difference over 2 minutes is corrected, and the person is told.

## Tests

| Level | Covers |
|---|---|
| Rules | Every score, grade, carry-over, overlap and quiet-hours case, including no tasks, no active time, clock changes and midnight |
| Permissions | Each request tried as owner, teammate, manager, manager of another group, and signed out. A new request without these tests fails the build |
| Sync | Thousands of random edits, disconnections and repeats on simulated desktops, which must all end with identical data |
| Server with a real PostgreSQL | Jobs run once with two workers, a worker killed in mid-job, restore from backup |
| Desktop | Scripted 30-minute session on Windows and both Ubuntu versions; no recording outside a workday |
| AI text | 20 fixed sample days in English and French for each model, run whenever the model or instructions change |
| Full journeys | Invite to first task; urgent ticket to email; end of workday to the manager's page |
| Load | 750 simulated desktops against the limits in [server.md](server.md) |

**First to write:** permissions and sync. A mistake there exposes private data or loses someone's work, and both are hard to notice later.
