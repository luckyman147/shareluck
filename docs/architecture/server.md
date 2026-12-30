# Server and growth

## What runs

One Docker Compose file starts five containers.

| Container | Job |
|---|---|
| `caddy` | HTTPS certificates, passes requests to the API |
| `api` | Requests from desktops, live connections, permissions, score and grade |
| `worker` | Scheduled and background jobs |
| `postgres` | All data, jobs and change signals |
| `backup` | Encrypted nightly copy, sent to storage outside this machine |

`api` and `worker` are the same image, started with `ROLE=api` or `ROLE=worker`.

## Inside the program

Each area owns its tables. Another area calls its functions and never reads its tables directly. This keeps a later split possible and changes easy to follow.

```
apps/server/src
├─ people       accounts, groups, desktops, invites, consent
├─ tasks        tasks, repeats, carry-over
├─ tickets      tickets, comments
├─ meetings     app meetings, Google and Microsoft calendars
├─ activity     time blocks, categories, day totals
├─ reports      grade, points to check, stored pages
├─ alerts       notifications, emails, quiet hours
└─ platform     sign-in, permissions, change log, jobs, database
```

`packages/shared` holds the types, score and grade rules, and the English and French text.

## Jobs

Jobs are rows in PostgreSQL, run with [pg-boss](https://github.com/timgit/pg-boss). Several workers can run at once because each job is locked by one of them. A failed job is retried with longer waits, then kept in a failed list.

| Job | When | Notes |
|---|---|---|
| Calendar check | Every 5 minutes per calendar | Spread evenly over the 5 minutes, never all at once. Reads the next 14 days and saves only differences |
| Meeting reminder | 10 and 5 minutes before | Checks again at the moment of sending, because the meeting may have moved |
| Urgent email | At once | Before calendar checks in the queue, so a slow calendar service cannot delay it |
| Overdue check | Every minute | One indexed query for the whole company |
| Carry-over | After midnight, team time zone | One statement |
| Report release | 10:00, team time zone | Adds standard sentences where there is no AI text |
| Clean-up | Nightly | Deletes in small batches, following the limits in §10 |

**Emails and duplicates.** Each event has a unique key, so the same event cannot be queued twice. If the worker crashes in the seconds between sending an email and recording it, that email can go out twice. We accept that, because a missed urgent alert is worse. Both copies carry the same message ID, so many mail programs show only one.

## Live updates

```
 Desktop A          API copy 1          PostgreSQL          API copy 2          Desktop B
    │ change task       │                    │                   │                   │
    ├──────────────────►│ save task and      │                   │                   │
    │                   │ change number 418  │                   │                   │
    │                   ├───────────────────►│                   │                   │
    │◄──────────────────┤ done               │ "person 7: 418"   │                   │
    │                   │                    ├──────────────────►│ read change once  │
    │                   │                    │                   ├──────────────────►│
    │                   │                    │                   │   change 418      │
```

- The signal uses PostgreSQL `LISTEN/NOTIFY` and holds only a name and number. The API copy reads the change once and sends it to every desktop that needs it. One ticket change therefore costs one database read, not 750.
- If a desktop receives 420 after 418, it asks for what it missed. A lost message delays an update but never loses it.
- Time blocks do not use signals. They are frequent and nobody waits for them.
- Each API copy keeps one direct database connection for signals, because they do not pass through a connection pooler in transaction mode.

## Speed limits

These are the targets for the load test with 750 simulated desktops.

| What | Limit |
|---|---|
| A change appears on another online desktop | 2 seconds at most (§12); normally under 300 ms |
| Ordinary request, 95 of 100 | Under 150 ms |
| Team page with 500 people | Under 500 ms |
| All 750 desktops reconnected after a restart | Under 1 minute |
| Urgent email handed to the mail service | Under 1 minute |

How they are met:

- The Team page and month view read **day totals**, never raw time blocks.
- Every list has a page size limit. No request can ask for everything.
- Desktops hold open tickets and those that concern the person. Older tickets are searched on the server.
- Each API copy has a fixed number of database connections (10 to start).
- Installers are about 700 MB, so they come from file storage, not from this server.

## Updates

- **Server:** database changes are always done in two releases: add the new form first, remove the old one later. A release can then be undone without restoring a backup.
- **Desktops:** updates are signed and offered to a few people first, then to everyone. They never contain the AI model again.
- **Old versions:** people update at different times, so the server supports the current and previous app version. Older ones are asked to update and keep their unsent data until they do.

## Watching it

The server exposes a health page and a few numbers: request time, connected desktops, waiting jobs, failed jobs, disk space and age of the last good backup. An email goes to the person who runs the server when the disk is 80% full, a backup is more than 26 hours old, or an urgent email has waited more than 2 minutes. If the server is down it cannot send email, so an outside service should check the health page.
