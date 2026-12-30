# Visual design

Date: 2026-12-29 · Status: proposed

**The feeling: calm.** The sidebar sits beside other work all day. It should read like a well-printed day planner: quiet, exact, and easy to ignore until needed.

## The idea: your day is a ribbon

One coloured ribbon shows the day from morning to evening. Colour is what you did, empty is time not recorded or away, an outline is a meeting to come, and a dark line is now. Each 5 minutes take the colour of their main activity, so a quick look at another app does not turn the day into confetti. The totals in words stay exact.

The same ribbon appears everywhere, so people learn it once:

- **Sidebar:** upright along the edge, beside today's tasks. Click it for the day in words.
- **Your day:** laid flat across the page that opens at the end of the workday.
- **Report:** laid flat across the top. You see the shape of the day before reading a word.
- **Week:** a small one at the top of each day.
- **Round button:** bent into a ring around it.

It replaces the bar charts, progress rings and number cards usual in this kind of app.

## Rules that keep it easy

1. **One thing is large.** In the sidebar it is the current task; in the report, the grade.
2. **One filled button per screen**, for the most useful action now. Others are outlined or plain text.
3. **Say it in words.** "in 20 minutes", "Active 3 h 10", "Tomorrow, 4 tasks". An icon stands alone only for the bell and the arrow in the round button, which explains itself when pointed at.
4. **Colour always means something.** It marks a type of activity, a meeting or something urgent. It never decorates.
5. **Nothing moves by itself.** No blinking, counting or bouncing. The one exception is the timer box, which counts down because the person asked for it. The score updates once a minute without animation. Only the round button is playful, and only while someone uses it.
6. **Space separates things, not boxes.** A thin line is used only above totals.
7. **Never blame.** Points to check are questions. Idle time and pauses are grey, never red. A low grade looks the same as a high one.

## What we avoid

Purple gradients, glass effects, glowing edges, rows of identical cards, an icon beside every label, pill-shaped everything, emoji, confetti, and "Good morning, Sara!" greetings.

## Type

**Radio Canada**, one family for everything. It was drawn for a French and English broadcaster, so accents look right in both of our languages, and it stays clear at small sizes. It is free to include (SIL Open Font License) and ships inside the app, so nothing loads from the internet.

| Use | Size / line height | Weight |
|---|---|---|
| Grade | 132 / 104 | 500 |
| Page title | 34 / 40 | 600 |
| Report text | 24 / 35 | 400 |
| Current task, day name, score | 22 / 28 | 500 or 600 |
| Full window text | 15 to 16 / 22 to 24 | 400 |
| Sidebar text | 15 / 20 | 400 or 500 |
| Details | 13 / 18 | 400 |
| Hours on the ribbon | 11 / 14 | 400 |

Numbers all have the same width, so times line up.

## Colour

| Name | Value | Use | Contrast on Paper |
|---|---|---|---|
| Paper | `#EDF1EE` | Background: a cool grey-green, not cream | |
| Raised | `#F8FAF8` | Today's column, text fields | |
| Empty | `#DDE4DF` | Ribbon with nothing recorded | |
| Line | `#C5CFC9` | Thin lines | |
| Ink | `#1D2B2A` | Text, main button | 12.9 |
| Soft ink | `#55635F` | Details | 5.5 |
| Urgent | `#B23A26` | The words "Urgent" and "Due", nothing else | 5.2 |

| Activity | Value |
|---|---|
| Coding | `#2F5D57` pine |
| Design | `#C99A35` ochre |
| Browsing | `#93AFBF` mist |
| Meetings, and links to join them | `#4A5A8C` slate blue |
| Communication | `#A8674F` brick |
| Documents | `#7A7F4B` olive |
| Other | `#8A9490` grey |

Some colours are close in lightness, so colour is never the only sign: totals always carry a name, and pointing at the ribbon shows the activity and time.

### Dark version

It follows the Windows setting until the person chooses. The same rules apply: the filled button turns light, and nothing glows.

| Name | Value | Contrast on Paper |
|---|---|---|
| Paper | `#18201E` | |
| Raised | `#202A27` | |
| Empty | `#2C3734` | |
| Line | `#3A4743` | |
| Ink | `#E2E9E5` | 13.5 |
| Soft ink | `#9FAFA8` | 7.3 |
| Urgent | `#F0917B` | 7.2 |
| Coding | `#63A596` | |
| Design | `#DCB45C` | |
| Browsing | `#88A9BD` | |
| Meetings | `#8C9BD6` | |
| Communication | `#D08C72` | |
| Documents | `#A8AD6D` | |
| Other | `#7E8A85` | |

An automatic test keeps all text at 4.5 to 1 or better in both versions, and every activity colour visible on the ribbon.

## Shape, space and motion

- Spacing in steps of 4 px. Groups are 28 to 36 px apart; items in a group are close together.
- Corners are 3 px. The one round shape is the button on the edge, so it stands out. No shadows, except under that button while it is lifted.
- Everything clickable is at least 44 px high. The round button is 40 px wide; the screen edge stops the pointer, so it stays easy to hit. In the sidebar the box finishes a task, and the rest of the row opens its actions in words: Start, Main today, Edit, Tomorrow, Up, Down, Delete. Tasks can also be dragged into order; a line shows where one will land.
- Keyboard focus is a 2 px dark outline.
- Showing or hiding the sidebar takes 200 ms, or none when the system is set to reduce motion. Apart from the round button, nothing else is animated.

## The round button

A round button sits on the right screen edge, in the middle by default. It turns the sidebar on and off. **Its ring is the day's ribbon bent into a circle**, so the day stays visible when the sidebar is off.

| Action | What happens |
|---|---|
| Point at it | It grows slightly. After a moment: "Hide. Hold and drag to move" |
| Click | The sidebar slides out or in (200 ms) and the arrow turns round |
| Hold | It shrinks a little while a dark line fills its edge in 300 ms, then it lifts |
| Drag | It is 1.3 times larger with a soft shadow, a thin rail shows where it can go, and it stretches slightly with speed. Moving 6 px starts this without waiting |
| Let go | It settles with a small bounce. Within 28 px of the middle, it snaps to the middle |
| Keyboard | Enter turns the sidebar on or off; the up and down arrows move the button |

- The circle is 38 px in a 40 × 44 px click area that touches the screen edge. It fits in the sidebar's 40 px right margin, so it never covers a task at rest.
- A solid dot on the ring marks now. During a break, the dot is hollow.
- The app remembers its position.
- When the system is set to reduce motion, everything still works without animation.

## The sidebar: one thing now

From top to bottom:

1. The day, the date, and the active time.
2. At most one question: "You were away 18 minutes." or, during a focus session, "Back to: Write the offer?". Never answering is fine.
3. **The one large thing:** the current task with the time left and a thin line, or the next task to start.
4. **Main today:** up to three tasks chosen for the day. Then **Later**. Five tasks are shown, and "3 more" opens the rest. Finished ones wait behind "2 done".
5. The line for a new task.
6. The bottom rows, always in view: Take a break, End workday, Schedule, the timer.

Before the workday, the list turns into "Choose up to 3 main tasks" with one filled button, "Start workday". During a break, "Back to work" is the filled button.

## The page about one day

"End workday" opens it. The ribbon lies flat on top. On the left, time in words by activity and app; clicking an app changes what it counts as. On the right, the tasks done, what goes to tomorrow, and one line to write. No grade and no praise.

## The timer box

A small box, 264 × 132 px, that stays above other windows and can be dragged anywhere. It switches between the time left for the current task and the time left today. It is off until the person turns it on, and it steps behind full-screen apps.

## States

| State | What appears |
|---|---|
| First start | A page says what is recorded and what never is. Refusing keeps the tasks and hides everything about the workday |
| Before work | "Choose up to 3 main tasks" and one filled button: "Start workday" |
| A fourth main task | "Three main tasks is the most for one day." |
| Break | The dot becomes hollow; "On a break since 12:10" |
| Away | The task timer stops, counted back to the last input. Afterwards: "You were away 18 minutes." with Break, Meeting, Count as work |
| Focus session | "Focus until 14:45". After 3 minutes in a distracting app, one line with "Back" and "It's for work", at most every 10 minutes, in the timer box when the sidebar is off |
| Forgotten workday | "Your workday ended at 17:40, when you were last active." |
| Offline | "Offline, saved on this computer" under the day name |
| No tasks | "Nothing planned today", above the line for a new task |
| Task just written | "Set a timer?" with 15, 25, 45 and 60 minutes. It can be ignored |
| Task with a length | "25 min" beside it; "20 minutes left" on the current task |
| Suggestions from an AI | "Suggested by Claude", each with a reason, "Add" and "No". They are never added by themselves |
| Time is up | The timer box appears, even when it is not pinned, turns dark and says "Time is up", with "5 more" and "Finish" |
| Task with a time | "Due 16:00" beside it, and a small mark on the ribbon |
| Carried over | "Since Monday" under the task |
| Deleted | "Task deleted. Undo" for 8 seconds |
| Tracking problem | One sentence saying what is missing, with a button to fix it |
| Many tasks | The list scrolls first. When that is not enough, everything above the bottom rows does |
| Weekend | Saturday and Sunday appear in the week when they hold something |

French is often longer than English. Task names wrap to two lines, buttons grow with their text, and nothing is cut off.

## Two choices that differ from similar apps

- **No charts.** We lose detail at a glance, and gain one picture everyone understands. Exact times are always written beside it.
- **The grade is large and plain black.** Most apps colour it green or red. Black states it without praise or alarm.

## Not drawn yet

For version 1: adding a meeting. The dark version, settings, the month view, the page about recording and the page about one day were made directly in the app. For the team version: tickets and the manager's Team page.
