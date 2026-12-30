# Desktop app

## Parts

```
┌──────────────────────────────────────────────────────────────┐
│ Core (Rust), always running                                  │
│                                                              │
│  tracker ──► local database (SQLite) ◄──► sync ◄──► server   │
│     ▲               │                                        │
│     │               ▼                                        │
│     │         events to the windows                          │
│     │                                                        │
│  platform: Windows │ Ubuntu        report runner             │
└─────▲──────────────▲────────────────────┬────────────────────┘
      │              │                    │ starts, then closes
 browser       GNOME extension            ▼
 extension     (over D-Bus)         llama.cpp process
 (native messaging)                 or the person's own API key

 Windows of the app (React): sidebar, always open · full window, only on demand
```

**The core owns all data; the windows only display it.** If a window crashes, tracking and sync continue. Rust also holds the API key and the server token, so the windows never see them.

One layer hides the differences between systems. It has four jobs: active app, idle time, lock and sleep, and pinning. The rest of the app does not know which system it is on.

| Job | Windows | Ubuntu (GNOME) |
|---|---|---|
| Active app | Looks at the front window every 2 seconds, during a workday only. One look takes about 1 ms | The extension reports it over D-Bus |
| Idle | Time since last input. Someone in a call is there: a program has a microphone open (Core Audio sessions), or a meeting app is in front | GNOME's idle monitor |
| Lock, sleep | The lock state of the session. Sleep is a gap of more than 60 seconds between two looks | System login service |
| Pinning | App bar, or floating | Floating only: a window on the right edge that stays on top. It runs through XWayland, because GNOME on Wayland does not let an app choose its place. Off, only the round button takes clicks (GTK input shape) |

The rows about activity are not built for Ubuntu yet. There, `basic` in the app state hides recording, keeping space and the AI connection.

**Round on/off button.** Turning the sidebar off shrinks its window to a small transparent area around the button and gives the reserved space back to the system. It is the same window, so nothing reloads, and the core keeps tracking. The area is larger than the button, to leave room for its animation, but clicks outside the circle must reach the window underneath. During a drag, the core moves the window along the edge.

## Staying light

The limits are §12's: under 2% processor and 300 MB of memory on average, web view included.

- **One small check.** Front app, idle time and lock are read together every 2 seconds, and only during a workday. The microphone is looked at only after a minute without input.
- **Activity never reloads the task lists.** It has its own event, `activity-changed`, at most once a minute unless the state changes.
- **One web view during the day.** The full window is created when opened and destroyed when closed.
- **Few disk writes.** The current block is saved every 30 seconds and when it ends, so a power cut loses at most 30 seconds.
- **Redraw only what changed.** The live score updates once a minute, not every second.
- **The AI is a separate program.** It starts for the report at low priority and closes when done, which gives all its memory back. If it crashes, the app does not.
- **Memory check first.** If there is too little free memory for the chosen model, the app waits and tries again. After 30 minutes it follows the failure order in §9.

Each automatic build measures start time, memory and processor use. A result over the limit fails the build.

## Workday states

```
             accept              Start workday
 Not accepted ─────► Off ─────────────────────► Tracking ◄────► Paused
      ▲               ▲                          │   │            │
      │ withdraw      │                          │   └► Idle ─────┤
      └── any state   │  End workday, or 20:00   │        │       │
                      └──────────────────────────┴────────┴───────┘
```

Activity can only be written in Tracking and Idle. In Paused, only the start and end of the pause are saved. This check sits in one function in the core, in front of the database, so no other code can record outside a workday. A change made on one desktop reaches the person's others through sync. A desktop that is offline follows its own buttons and the hour limit until it reconnects.

## Writing the report

1. Send the last blocks. The server returns totals, grade and points to check.
2. Build the digest of about 500 tokens.
3. Run the chosen model with a time limit.
4. Check the text (§9). Retry once, then the included model, then standard sentences.
5. Send the text and the model's name to the server, which runs the same check again.

Step 5 matters because the desktop belongs to the person. The server never trusts numbers, a grade or unchecked text from a desktop.

## Installing and updating

| File | Contents | Built for |
|---|---|---|
| Windows installer | App and 0.8B model, about 700 MB | Windows 10 and 11, 64-bit |
| Ubuntu `.deb` | App, extension and 0.8B model, about 700 MB | Ubuntu 24.04 and 26.04, 64-bit |
| Update | App only | Both; signed and checked before installing |
| Larger models | 1.3 GB or 2.8 GB | Exact version and checksum fixed in the app |

Installers are built automatically on Windows and Ubuntu machines for every release. The model is stored outside the app folder so updates leave it alone.
