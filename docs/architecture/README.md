# Architecture: overview

Date: 2026-12-29 · Status: proposed · Based on the [approved design](../superpowers/specs/2026-12-29-team-day-sidebar-design.md) ("§" refers to its sections)

**What version 1 uses.** The first version is a [personal app](../superpowers/specs/2026-12-29-personal-version-design.md): only the left half of the diagram below, without sync. [Desktop app](desktop.md) applies to it, except for anything sent to or from the server; the app does those calculations itself. The server pages describe the team version that comes later.

Read this page first. The others go deeper:

- [Server and growth](server.md): what runs on the server, and how it grows from one small machine to several
- [Data and sync](data-and-sync.md): tables, live updates, offline work, activity data
- [Desktop app](desktop.md): what runs on each computer and how it stays light
- [Security, failures and tests](security-and-failures.md): who can see what, what happens when something breaks, how we prove it works

## The idea

**The desktops do the heavy work. The server stays small.** Each computer tracks its own activity, shows its own live score, and writes its own report text. The server stores the results, passes changes between computers, calculates the official grade, and sends emails.

This is why 500 people do not need a large server: no AI runs on it, and it receives finished time blocks instead of a constant stream of events.

```
 Each computer                                   One server to start with
┌─────────────────────────────────┐            ┌──────────────────────────────┐
│  Sidebar and full window        │            │  Caddy   (HTTPS)             │
│        ▲                        │   HTTPS    │    │                         │
│        │                        │  requests  │    ▼                         │
│  Core (Rust)                    │───────────►│  API     (requests + live)   │
│   ├ tracker                     │            │    │                         │
│   ├ local database (SQLite)     │◄───────────│    ▼                         │
│   ├ sync                        │ live socket│  PostgreSQL ◄── Worker       │
│   └ report AI, only when needed │            │   data + jobs    calendars,  │
└───▲─────────────────▲───────────┘            │                  email,      │
    │                 │                        │                  clean-up    │
 GNOME extension   Browser extension           └──────────────────────────────┘
 (Ubuntu)          (website name)
```

## The load at 500 people

These are estimates from the assumptions shown, not measurements. Task T1.7 in the [roadmap](../superpowers/plans/2026-12-29-roadmap.md) tests them with simulated desktops.

| What | Assumption | Result |
|---|---|---|
| Live connections | 1.5 desktops per person | 750 |
| Activity uploads | One batch a minute per desktop | About 13 requests a second |
| New time blocks | 300 per person per day | 150,000 a day, about 5 a second |
| Stored time blocks | 90 days | At most 13.5 million rows, about 3 to 4 GB |
| Calendar checks | 2 calendars per person, every 5 minutes | About 3 a second |
| Reports at the end of the day | Everyone finishes within one hour | 1 every 7 seconds |

None of these is heavy for PostgreSQL and Node.js. The real risk is everyone reconnecting together after a server restart, so desktops wait a random time of up to 30 seconds first.

## Growing without a rewrite

| Step | Setup | Move to it when |
|---|---|---|
| 1 | Everything on one machine: 2 processors, 4 GB of memory | Start here |
| 2 | The same machine, larger: 4 processors, 8 GB | Processor above 60% at the busiest hour, or requests slower than the limits in [server.md](server.md) |
| 3 | PostgreSQL on its own machine or a managed service | Step 2 is not enough, or losing up to a day of data is no longer acceptable |
| 4 | Two or more API machines behind a load balancer, plus a second worker | One machine failing must not stop the team |

Each step changes settings, not code. That works because of three rules the code must follow from the first day:

1. **The API keeps nothing important in memory.** Any copy can answer any request.
2. **API and worker are one program started in two ways**, so they can move apart at any time.
3. **All shared state is in PostgreSQL**, including jobs and the signal that something changed.

We expect 500 people to fit in step 2. The load test decides.

## Main decisions

| Decision | Why | What we give up |
|---|---|---|
| One server program, not many small services | One team can build, deploy and debug it | Parts cannot be deployed separately |
| PostgreSQL also handles jobs and change signals; no Redis or message queue | One system to run, back up and restore. A change and its job are saved together or not at all | A dedicated queue would handle far more, which we do not need |
| Send changes, not whole lists | Small messages, and offline work uses the same path | More care in the sync code |
| AI and live score run on the desktops | No AI cost or load on the server, and activity stays private | Report speed depends on each computer |
| Score rules written once and used by both sides | The live and official scores cannot disagree | The desktop interface and server must both use TypeScript |
| One installation per company | Simple, and one company's data can never leak into another's | A second company needs a second server |
| Managers manage groups | See below | One extra table |

## One change caused by the new size

The design gives every manager access to everyone. With 500 people, that means any manager could read the reports of staff they do not manage.

The data model therefore has **groups**: each person belongs to one, and each manager is given one or more. A small team has a single group and never notices it. Whether managers are limited to their own groups, or all see everyone, is **a decision for you**. Both work with the same tables, and it must be settled before the team version starts (stage T1).

## Not included

Several companies on one server, a web dashboard, servers in several countries, and automatic scaling. None is needed for one company of 500.
