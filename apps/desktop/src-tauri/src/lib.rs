mod activity;
mod ai;
mod categories;
mod day;
mod db;
#[cfg(windows)]
mod dock;
mod link;
#[cfg(target_os = "linux")]
mod linux;

use activity::{DayState, Look};
use db::{Db, NewTask, Suggestion, Task, TaskEdit};
use serde::Serialize;
#[cfg(windows)]
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

const TASKS_CHANGED: &str = "tasks-changed";
const SETTINGS_CHANGED: &str = "settings-changed";
const SHOW_DAY: &str = "show-day";
/// The workday changed, or a minute passed. Lists of tasks are not read again for it.
const ACTIVITY_CHANGED: &str = "activity-changed";
#[cfg(windows)]
const SLIDE_AWAY: &str = "slide-away";
const DAY_END: &str = "18:00";

/// Set by tests: keeps them away from the real data and the Windows startup list.
const TEST_DATA: &str = "TEAM_DAY_DATA";

/// The installer starts the app with this to close the running copy. If it were stopped by force,
/// Windows would keep the sidebar's space reserved.
const QUIT: &str = "--quit";

struct Store(Mutex<Db>);
/// The folder with the app's data, and the one for the web view's own files.
struct Folders {
    data: std::path::PathBuf,
    web: std::path::PathBuf,
}
/// Where the timer box was moved to, until it is saved.
struct TimerPlace(Mutex<Option<(i32, i32)>>);
static ASKING: AtomicBool = AtomicBool::new(false);

impl Store {
    fn with<T>(&self, f: impl FnOnce(&mut Db) -> db::Result<T>) -> Result<T, String> {
        let mut db = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut db).map_err(|e| e.to_string())
    }
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn seconds() -> i64 {
    chrono::Utc::now().timestamp()
}

fn changed<T>(app: &AppHandle, result: Result<T, String>) -> Result<T, String> {
    if result.is_ok() {
        let _ = app.emit(TASKS_CHANGED, ());
    }
    result
}

#[derive(Serialize)]
struct AppState {
    today: String,
    language: Option<String>,
    theme: Option<String>,
    on: bool,
    knob: f64,
    autostart: bool,
    version: String,
    /// "float" or "space".
    pin: String,
    /// The timer box stays on the screen.
    timer: bool,
    day_end: String,
    /// "none", "claude" or "opencode".
    ai: String,
    /// The floating sidebar slides away when another app is clicked.
    slide: bool,
    /// Browsers count as distracting during a focus session.
    focus_browsers: bool,
    /// Minutes without mouse or keyboard after which the person counts as away.
    idle_minutes: i64,
    /// Not on Windows: no recording, no keeping space and no AI connection yet.
    basic: bool,
}

fn read_ai(db: &Db) -> db::Result<String> {
    Ok(db.setting("ai")?.unwrap_or_else(|| "none".into()))
}

fn read_day_end(db: &Db) -> db::Result<String> {
    Ok(db.setting("day_end")?.unwrap_or_else(|| DAY_END.into()))
}

fn keeps_space(db: &Db) -> db::Result<bool> {
    Ok(db.setting("pin")?.as_deref() == Some("space"))
}

fn slides(db: &Db) -> db::Result<bool> {
    Ok(db.setting("slide")?.as_deref() == Some("1"))
}

fn read_dock(db: &Db) -> db::Result<(bool, f64)> {
    let on = db.setting("sidebar_on")?.as_deref() != Some("0");
    let knob = db.setting("knob")?.and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite()).unwrap_or(0.5);
    Ok((on, knob))
}

#[tauri::command]
fn app_state(app: AppHandle, store: State<Store>) -> Result<AppState, String> {
    store.with(|db| {
        let (on, knob) = read_dock(db)?;
        Ok(AppState {
            today: today(),
            language: db.setting("language")?,
            theme: db.setting("theme")?,
            on,
            knob,
            autostart: app.autolaunch().is_enabled().unwrap_or(false),
            version: app.package_info().version.to_string(),
            pin: if keeps_space(db)? { "space" } else { "float" }.into(),
            timer: db.setting("timer")?.as_deref() == Some("1"),
            day_end: read_day_end(db)?,
            ai: read_ai(db)?,
            slide: slides(db)?,
            focus_browsers: db.setting("focus_browsers")?.as_deref() == Some("1"),
            idle_minutes: db.setting("idle_minutes")?.and_then(|v| v.parse().ok()).unwrap_or(activity::IDLE_MINUTES),
            basic: cfg!(not(windows)),
        })
    })
}

#[tauri::command]
fn list_tasks(store: State<Store>, from: String, to: String) -> Result<Vec<Task>, String> {
    store.with(|db| db.list(&from, &to))
}

#[tauri::command]
fn add_task(app: AppHandle, store: State<Store>, task: NewTask) -> Result<Task, String> {
    changed(&app, store.with(|db| db.add(task)))
}

#[tauri::command]
fn edit_task(app: AppHandle, store: State<Store>, id: String, edit: TaskEdit) -> Result<Task, String> {
    changed(&app, store.with(|db| db.edit(&id, edit, seconds())))
}

#[tauri::command]
fn move_task(app: AppHandle, store: State<Store>, id: String, day: String) -> Result<Task, String> {
    changed(&app, store.with(|db| db.move_to(&id, &day)))
}

#[tauri::command]
fn set_status(app: AppHandle, store: State<Store>, id: String, status: String) -> Result<Task, String> {
    changed(&app, store.with(|db| db.set_status(&id, &status, seconds())))
}

#[tauri::command]
fn set_main(app: AppHandle, store: State<Store>, id: String, main: bool) -> Result<Task, String> {
    changed(&app, store.with(|db| db.set_main(&id, main)))
}

#[tauri::command]
fn place_task(app: AppHandle, store: State<Store>, id: String, before: Option<String>, main: bool) -> Result<Task, String> {
    changed(&app, store.with(|db| db.place(&id, before.as_deref(), main)))
}

#[tauri::command]
fn day_state(store: State<Store>) -> Result<DayState, String> {
    store.with(|db| db.day_state(&today()))
}

/// After a change of the workday, which can also stop or start the task timer.
fn day_changed(app: &AppHandle, result: Result<(), String>) -> Result<(), String> {
    if result.is_ok() {
        let _ = app.emit(ACTIVITY_CHANGED, ());
        let _ = app.emit(TASKS_CHANGED, ());
    }
    result
}

/// `what` is "start", "pause", "continue" or "end".
#[tauri::command]
fn workday(app: AppHandle, store: State<Store>, what: String) -> Result<(), String> {
    let at = seconds();
    let result = store.with(|db| match what.as_str() {
        "start" => db.start_day(at),
        "pause" => db.pause_day(at),
        "continue" => db.continue_day(at),
        "end" => db.end_day(at),
        _ => Err(db::Error::Rule("bad_setting")),
    });
    day_changed(&app, result)
}

#[tauri::command]
fn answer_away(app: AppHandle, store: State<Store>, id: i64, what: String) -> Result<(), String> {
    day_changed(&app, store.with(|db| db.answer_away(id, &what)))
}

/// The person accepts or refuses that their workday is recorded. Refusing ends a running workday.
#[tauri::command]
fn accept_tracking(app: AppHandle, store: State<Store>, yes: bool) -> Result<(), String> {
    let result = store.with(|db| {
        if !yes {
            db.end_day(seconds())?;
        }
        db.set_setting("tracking", if yes { "yes" } else { "no" })
    });
    day_changed(&app, result)
}

#[tauri::command]
fn day_log(store: State<Store>, day: String) -> Result<day::DayLog, String> {
    store.with(|db| db.day_log(&day))
}

#[tauri::command]
fn set_category(app: AppHandle, store: State<Store>, id: String, category: String) -> Result<(), String> {
    day_changed(&app, store.with(|db| db.set_category(&id, &category, &today())))
}

#[tauri::command]
fn set_distracting(app: AppHandle, store: State<Store>, id: String, yes: bool) -> Result<(), String> {
    day_changed(&app, store.with(|db| db.set_distracting(&id, yes)))
}

#[tauri::command]
fn set_note(store: State<Store>, day: String, note: String) -> Result<(), String> {
    store.with(|db| db.set_note(&day, &note))
}

/// Starts a focus session on a task, or ends the running one when there is no task.
#[tauri::command]
fn focus(app: AppHandle, store: State<Store>, id: Option<String>, minutes: Option<i64>) -> Result<(), String> {
    let result = store.with(|db| match &id {
        Some(id) => db.start_focus(id, minutes, seconds()),
        None => Ok(db.end_focus()),
    });
    day_changed(&app, result)
}

/// The window to go back to from a distraction.
static WORK_WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[tauri::command]
fn answer_focus(app: AppHandle, store: State<Store>, for_work: bool) -> Result<(), String> {
    #[cfg(windows)]
    if !for_work {
        activity::bring_back(WORK_WINDOW.load(std::sync::atomic::Ordering::SeqCst));
    }
    day_changed(&app, store.with(|db| Ok(db.answer_focus(for_work))))
}

#[tauri::command]
fn forget_activity(app: AppHandle, store: State<Store>) -> Result<(), String> {
    day_changed(&app, store.with(|db| db.forget_all(seconds())))
}

#[tauri::command]
fn delete_task(app: AppHandle, store: State<Store>, id: String) -> Result<(), String> {
    changed(&app, store.with(|db| db.delete(&id)))
}

#[tauri::command]
fn restore_task(app: AppHandle, store: State<Store>, id: String) -> Result<Task, String> {
    changed(&app, store.with(|db| db.restore(&id)))
}

#[tauri::command]
fn stop_repeat(app: AppHandle, store: State<Store>, id: String) -> Result<(), String> {
    changed(&app, store.with(|db| db.stop_repeat(&id)))
}

#[tauri::command]
fn set_minutes(app: AppHandle, store: State<Store>, id: String, minutes: Option<i64>) -> Result<Task, String> {
    changed(&app, store.with(|db| db.set_minutes(&id, minutes, seconds())))
}

#[tauri::command]
fn run_timer(app: AppHandle, store: State<Store>, id: String, run: bool) -> Result<Task, String> {
    changed(&app, store.with(|db| db.run_timer(&id, run, seconds())))
}

#[tauri::command]
fn more_time(app: AppHandle, store: State<Store>, id: String) -> Result<Task, String> {
    changed(&app, store.with(|db| db.more_time(&id, 5, seconds())))
}

#[tauri::command]
fn list_suggestions(store: State<Store>) -> Result<Vec<Suggestion>, String> {
    store.with(|db| db.suggestions(&today()))
}

#[tauri::command]
fn answer_suggestion(app: AppHandle, store: State<Store>, id: String, yes: bool) -> Result<Option<Task>, String> {
    changed(&app, store.with(|db| db.answer(&id, yes)))
}

fn day_from_now(days: i64) -> String {
    (chrono::Local::now().date_naive() + chrono::Duration::days(days)).to_string()
}

/// Asks the chosen AI tool once. Returns how many new suggestions came.
#[tauri::command]
async fn suggest_day(app: AppHandle) -> Result<usize, String> {
    if ASKING.swap(true, SeqCst) {
        return Err("ai_busy".into());
    }
    let asked = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let store = asked.state::<Store>();
        let (tool, day_end, tasks) =
            store.with(|db| Ok((read_ai(db)?, read_day_end(db)?, db.list(&day_from_now(-7), &day_from_now(7))?)))?;
        if tool == "none" {
            return Err("ai_off".to_owned());
        }
        if tasks.is_empty() {
            return Err("ai_no_tasks".to_owned());
        }
        let now = chrono::Local::now().format("%A %Y-%m-%d, %H:%M").to_string();
        let found = ai::ask(&tool, &asked.state::<Folders>().data.join("ai"), &now, &day_end, &tasks)?;
        // Turned off, or changed, while waiting for the answer.
        if store.with(|db| read_ai(db))? != tool {
            return Err("ai_off".to_owned());
        }
        store.with(|db| db.suggest(&today(), ai::label(&tool), found))
    })
    .await
    .unwrap_or_else(|_| Err("ai_failed".into()));
    ASKING.store(false, SeqCst);
    changed(&app, result)
}

/// Connects the chosen AI tool to this app and lets go of the other one.
#[tauri::command]
async fn choose_ai(app: AppHandle, tool: String) -> Result<(), String> {
    if !["none", ai::CLAUDE, ai::OPENCODE].contains(&tool.as_str()) {
        return Err("bad_setting".into());
    }
    let chosen = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let store = chosen.state::<Store>();
        let old = store.with(|db| read_ai(db))?;
        if tool == "none" {
            // Closed first: even if the tool cannot be reached, nothing is answered any more.
            store.with(|db| db.set_setting("ai", "none"))?;
        } else {
            ai::connect(&tool)?;
            store.with(|db| db.set_setting("ai", &tool))?;
        }
        if old != tool {
            ai::disconnect(&old);
        }
        Ok::<(), String>(())
    })
    .await
    .unwrap_or_else(|_| Err("ai_connect".into()))?;
    let _ = app.emit(SETTINGS_CHANGED, ());
    Ok(())
}

/// What an AI tool asks through the connection.
#[cfg(windows)]
fn answer_tool(app: &AppHandle, request: &Value) -> Result<Value, String> {
    let store = app.state::<Store>();
    let chosen = store.with(|db| read_ai(db))?;
    if chosen == "none" {
        return Err("The user has turned AI off in Team Day. They can turn it on in its Settings.".into());
    }
    if !request["client"].as_str().unwrap_or_default().to_lowercase().contains(&chosen) {
        return Err(format!("The user has set Team Day to work with {} only.", ai::label(&chosen)));
    }
    let with = &request["with"];
    match request["tool"].as_str() {
        Some("list_tasks") => {
            let day = |name: &str, other: i64| with[name].as_str().map_or_else(|| day_from_now(other), str::to_owned);
            let (from, to) = match (with["from"].as_str(), with["to"].as_str()) {
                (Some(from), None) => (from.to_owned(), day_from_now(7).max(from.to_owned())),
                (None, Some(to)) => (day_from_now(-7).min(to.to_owned()), to.to_owned()),
                _ => (day("from", -7), day("to", 7)),
            };
            let (tasks, day_end) = store
                .with(|db| Ok((db.list(&from, &to)?, read_day_end(db)?)))
                .map_err(|_| "Give days as YYYY-MM-DD, the first before the last, at most 62 days apart.".to_owned())?;
            Ok(json!({ "today": today(), "now": chrono::Local::now().format("%H:%M").to_string(), "day_ends": day_end, "tasks": ai::describe(&tasks) }))
        }
        Some("suggest_tasks") => {
            let kept = changed(app, store.with(|db| db.suggest(&today(), ai::label(&chosen), ai::read(&with["suggestions"]))))?;
            Ok(json!({ "shown_to_the_user": kept, "note": "Suggestions already known, refused today or unusable are left out." }))
        }
        _ => Err("Unknown tool".into()),
    }
}

#[tauri::command]
fn set_preference(app: AppHandle, store: State<Store>, key: String, value: String) -> Result<(), String> {
    let allowed: &[&str] = match key.as_str() {
        "language" => &["en", "fr"],
        "theme" => &["system", "light", "dark"],
        "pin" => &["float", "space"],
        "welcomed" => &["1"],
        "slide" | "focus_browsers" => &["0", "1"],
        "idle_minutes" => &["2", "3", "5", "10", "15"],
        "day_end" if chrono::NaiveTime::parse_from_str(&value, "%H:%M").is_ok_and(|t| t.format("%H:%M").to_string() == value) => {
            &[value.as_str()]
        }
        _ => &[],
    };
    if !allowed.contains(&value.as_str()) {
        return Err("bad_setting".into());
    }
    store.with(|db| db.set_setting(&key, &value))?;
    #[cfg(windows)]
    if key == "pin" {
        dock::set_keeps_space(handle(&sidebar(&app)?)?, value == "space");
    }
    #[cfg(windows)]
    if key == "slide" {
        dock::set_slides(value == "1");
    }
    let _ = app.emit(SETTINGS_CHANGED, ());
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let launch = app.autolaunch();
    // Turning off something that is already off is an error in the plugin.
    if launch.is_enabled().unwrap_or(false) != on {
        if on { launch.enable() } else { launch.disable() }.map_err(|e| e.to_string())?;
    }
    let _ = app.emit(SETTINGS_CHANGED, ());
    Ok(())
}

#[cfg(windows)]
fn handle(window: &WebviewWindow) -> Result<windows::Win32::Foundation::HWND, String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    Ok(windows::Win32::Foundation::HWND(hwnd.0 as _))
}

fn sidebar(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window("sidebar").ok_or_else(|| "no_sidebar".into())
}

const TIMER_SIZE: (f64, f64) = (264.0, 132.0);

/// Shows the timer box where it was last, or beside the sidebar. Not on the main thread.
fn open_timer(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window("timer").is_some() {
        return Ok(());
    }
    let window = WebviewWindowBuilder::new(app, "timer", WebviewUrl::App("timer.html".into()))
        .title("Team Day")
        .data_directory(app.state::<Folders>().web.clone())
        .inner_size(TIMER_SIZE.0, TIMER_SIZE.1)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
    let saved = app.state::<Store>().with(|db| db.setting("timer_at"))?;
    let saved = saved.and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))));
    let screens = window.available_monitors().unwrap_or_default();
    // The screen it was on may be gone.
    let seen = saved.filter(|(x, y)| {
        screens.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            let scale = m.scale_factor();
            *x >= p.x && *y >= p.y && x + (TIMER_SIZE.0 * scale) as i32 <= p.x + s.width as i32 && y + (TIMER_SIZE.1 * scale) as i32 <= p.y + s.height as i32
        })
    });
    let place = seen.or_else(|| {
        let m = window.primary_monitor().ok()??;
        let scale = m.scale_factor();
        let from_right = (320.0 + 24.0 + TIMER_SIZE.0) * scale;
        Some((m.position().x + m.size().width as i32 - from_right as i32, m.position().y + (24.0 * scale) as i32))
    });
    if let Some((x, y)) = place {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
    window.show().map_err(|e| e.to_string())?;
    // After showing it: the window library sets its own window style then.
    #[cfg(windows)]
    {
        let hwnd = handle(&window)?.0 as isize;
        let _ = app.run_on_main_thread(move || dock::timer_box(Some(windows::Win32::Foundation::HWND(hwnd as _))));
    }
    Ok(())
}

/// Pins the timer box to the screen or takes it away. Asynchronous for the same reason as `open_full`.
#[tauri::command]
async fn pin_timer(app: AppHandle, on: bool) -> Result<(), String> {
    app.state::<Store>().with(|db| db.set_setting("timer", if on { "1" } else { "0" }))?;
    let _ = app.emit(SETTINGS_CHANGED, ());
    if on {
        return open_timer(&app);
    }
    match app.get_webview_window("timer") {
        Some(window) => window.destroy().map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

// The three commands below change the window, so they must stay synchronous:
// Tauri runs synchronous commands on the main thread.

#[tauri::command]
fn dock_on(app: AppHandle, store: State<Store>, on: bool) -> Result<(), String> {
    #[cfg(windows)]
    dock::set_on(handle(&sidebar(&app)?)?, on);
    #[cfg(target_os = "linux")]
    linux::set_on(&sidebar(&app)?, on);
    store.with(|db| db.set_setting("sidebar_on", if on { "1" } else { "0" }))
}

#[tauri::command]
fn knob_busy(app: AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    dock::knob_busy(handle(&sidebar(&app)?)?);
    #[cfg(target_os = "linux")]
    linux::knob_busy(&sidebar(&app)?);
    Ok(())
}

#[tauri::command]
fn knob_rest(app: AppHandle, store: State<Store>, knob: f64) -> Result<(), String> {
    if !knob.is_finite() {
        return Err("bad_setting".into());
    }
    #[cfg(windows)]
    dock::knob_rest(handle(&sidebar(&app)?)?, knob);
    #[cfg(target_os = "linux")]
    linux::knob_rest(&sidebar(&app)?, knob);
    store.with(|db| db.set_setting("knob", &knob.clamp(0.0, 1.0).to_string()))
}

// Asynchronous on purpose: creating a window inside a synchronous command freezes on Windows.
#[tauri::command]
async fn open_full(app: AppHandle, day: Option<String>) -> Result<(), String> {
    show_full(&app, day.as_deref())
}

/// `page` is a day, "settings", "welcome", "consent" or "review".
fn show_full(app: &AppHandle, page: Option<&str>) -> Result<(), String> {
    let valid = page.filter(|d| {
        ["settings", "welcome", "consent", "review"].contains(d) || d.len() == 10 && d.chars().all(|c| c.is_ascii_digit() || c == '-')
    });
    if let Some(window) = app.get_webview_window("full") {
        let _ = window.unminimize();
        window.set_focus().map_err(|e| e.to_string())?;
        if let Some(page) = valid {
            let _ = app.emit_to("full", SHOW_DAY, page);
        }
        return Ok(());
    }
    let page = match valid {
        Some(page) => format!("full.html#{page}"),
        None => "full.html".into(),
    };
    WebviewWindowBuilder::new(app, "full", WebviewUrl::App(page.into()))
        .title("Team Day")
        .data_directory(app.state::<Folders>().web.clone())
        .inner_size(1180.0, 700.0)
        .min_inner_size(560.0, 420.0)
        .center()
        // The window library's own file dropping would block dragging tasks between days.
        .disable_drag_drop_handler()
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn quit(app: AppHandle) {
    closing(&app);
    app.exit(0);
}

/// Gives the space back, stops the timer and keeps the place of the timer box. Safe to call twice.
fn closing(app: &AppHandle) {
    #[cfg(windows)]
    dock::stop();
    let _ = app.state::<Store>().with(|db| db.save_day().and(db.pause_all(seconds())));
    save_timer_place(app);
}

fn save_timer_place(app: &AppHandle) {
    let moved = app.state::<TimerPlace>().0.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((x, y)) = moved {
        let _ = app.state::<Store>().with(|db| db.set_setting("timer_at", &format!("{x},{y}")));
    }
}

/// True when a time is up and this was not said yet. Time taken back after an absence makes it news again.
fn is_news<T: PartialEq + Clone>(said: &mut Option<T>, now: Option<T>) -> bool {
    let news = now.is_some() && *said != now;
    *said = now;
    news
}

/// Looks every 2 seconds whether a timer ran out and, during a workday, whether the person is there; every 20 keeps the time used and moves
/// unfinished tasks forward when the date changed. Both also right after sleep.
fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut current = today();
        let (mut last, mut kept) = (seconds(), seconds());
        // The task and length that were already announced.
        let mut announced = None;
        #[cfg(windows)]
        let mut reader = activity::Reader::default();
        let mut told = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let at = seconds();
            let store = app.state::<Store>();
            // Before the timer is brought up to date, so that time away can be taken back exactly.
            #[cfg(windows)]
            let look = if store.with(|db| Ok(db.recording())) == Ok(true) { reader.look(at) } else { Look { at, ..Default::default() } };
            #[cfg(not(windows))]
            let look = Look { at, ..Default::default() };
            #[cfg(windows)]
            if let Some(front) = &look.app {
                if store.with(|db| Ok(db.is_work(&front.key))) == Ok(true) {
                    WORK_WINDOW.store(reader.window, std::sync::atomic::Ordering::SeqCst);
                }
            }
            match store.with(|db| Ok((db.look(&look)?, db.recording()))) {
                Ok((true, _)) => {
                    // The question must be seen even when the sidebar is off.
                    if store.with(|db| Ok(db.focus_state().is_some_and(|f| f.asking.is_some()))) == Ok(true) {
                        let _ = open_timer(&app);
                    }
                    told = at;
                    let _ = day_changed(&app, Ok(()));
                }
                Ok((false, true)) if !(0..60).contains(&(at - told)) => {
                    told = at;
                    let _ = app.emit(ACTIVITY_CHANGED, ());
                }
                _ => {}
            }
            if at - kept >= 20 || !(0..10).contains(&(at - last)) {
                kept = at;
                #[cfg(target_os = "linux")]
                if let Ok(window) = sidebar(&app) {
                    let _ = app.run_on_main_thread(move || linux::place(&window));
                }
                if store.with(|db| db.beat(at)) == Ok(true) {
                    let _ = app.emit(TASKS_CHANGED, ());
                }
                let now = today();
                if now != current && store.with(|db| db.carry_over(&now)).is_ok() {
                    let _ = store.with(|db| db.forget_old(&now));
                    current = now;
                    let _ = app.emit(ACTIVITY_CHANGED, ());
                    let _ = app.emit(TASKS_CHANGED, ());
                    let _ = app.emit(SETTINGS_CHANGED, ());
                }
            }
            last = at;
            save_timer_place(&app);
            if let Ok(up) = store.with(|db| db.time_up(at)) {
                if is_news(&mut announced, up.map(|task| (task.id, task.minutes))) {
                    let _ = open_timer(&app);
                }
            }
        }
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Asked to close, but no other copy is running.
    if std::env::args().any(|a| a == QUIT) {
        std::process::exit(0);
    }
    // Some Windows 10 computers do not have it. The installer adds it when it is missing.
    #[cfg(windows)]
    if tauri::webview_version().is_err() {
        tell(
            "Team Day needs Microsoft Edge WebView2, which is missing on this computer. Install Team Day again to add it. If this message comes back, something on this computer blocks Microsoft Edge updates.\n\n\
             Team Day a besoin de Microsoft Edge WebView2, absent de cet ordinateur. Réinstallez Team Day pour l'ajouter. Si ce message revient, quelque chose sur cet ordinateur bloque les mises à jour de Microsoft Edge.",
        );
        std::process::exit(1);
    }
    let test_data = std::env::var_os(TEST_DATA).map(std::path::PathBuf::from);
    let testing = test_data.is_some();
    let folder = match test_data {
        Some(folder) => folder,
        None => app.path().app_local_data_dir()?,
    };
    std::fs::create_dir_all(&folder)?;
    let opened = Db::open(&folder.join("team-day.db")).and_then(|mut db| {
        db.carry_over(&today())?;
        // The app was stopped without closing. The timer waits for the person.
        db.pause_all(seconds())?;
        db.forget_old(&today())?;
        db.resume_day()?;
        Ok(db)
    });
    let db = match opened {
        Ok(db) => db,
        Err(e) => {
            tell(&format!(
                "Team Day cannot open its data. Nothing was changed.\n\nTeam Day ne peut pas ouvrir ses données. Rien n'a été modifié.\n\n{}\n{e}",
                folder.display()
            ));
            std::process::exit(1);
        }
    };
    let (on, knob) = read_dock(&db).map_err(|e| e.to_string())?;
    // The active app cannot be read there yet, so nothing is recorded and nothing asks for it.
    #[cfg(not(windows))]
    db.set_setting("tracking", "no").map_err(|e| e.to_string())?;
    let space = keeps_space(&db).map_err(|e| e.to_string())?;
    let slide = slides(&db).map_err(|e| e.to_string())?;
    let timer = db.setting("timer").ok().flatten().as_deref() == Some("1");
    let welcomed = db.setting("welcomed").ok().flatten().is_some();

    // Starts with Windows from the first run on. It can be turned off in Settings.
    if !testing && !cfg!(debug_assertions) && db.setting("started_before").ok().flatten().is_none() {
        let _ = app.autolaunch().enable();
        let _ = db.set_setting("started_before", "1");
    }
    app.manage(Store(Mutex::new(db)));
    app.manage(TimerPlace(Mutex::new(None)));
    // The web view's own files stay with the app's data.
    let web_files = folder.join("webview");
    app.manage(Folders { data: folder, web: web_files.clone() });

    let window = WebviewWindowBuilder::new(app, "sidebar", WebviewUrl::App("index.html".into()))
        .title("Team Day")
        .data_directory(web_files)
        .inner_size(320.0, 600.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        // The window library's own file dropping would block dragging tasks into order.
        .disable_drag_drop_handler()
        .build()?;
    #[cfg(windows)]
    {
        let app = app.handle().clone();
        dock::when_left(move || drop(app.emit(SLIDE_AWAY, ())));
        dock::set_slides(slide);
        dock::start(handle(&window)?, on, space, knob);
    }
    #[cfg(not(windows))]
    let _ = (space, slide);
    #[cfg(target_os = "linux")]
    linux::start(&window, on, knob);
    window.show()?;
    // Some window managers forget the place of a window that was not shown yet.
    #[cfg(target_os = "linux")]
    linux::place(&window);
    #[cfg(windows)]
    dock::hide_from_alt_tab(handle(&window)?);
    watch(app.handle().clone());
    #[cfg(windows)]
    {
        let app = app.handle().clone();
        link::serve(move |request| answer_tool(&app, request));
    }
    let app = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        if timer {
            let _ = open_timer(&app);
        }
        if !welcomed {
            let _ = show_full(&app, Some("welcome"));
        }
    });
    Ok(())
}

/// For problems that happen before there is a window to show them in.
#[cfg(windows)]
fn tell(text: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Team Day"), MB_ICONERROR) };
}

#[cfg(not(windows))]
fn tell(text: &str) {
    eprintln!("{text}");
}

/// Removes the entry in the AI tool's settings. The uninstaller starts the app with this.
const DISCONNECT: &str = "--disconnect";

pub fn run() {
    let asked = |what: &str| std::env::args().any(|a| a == what);
    if asked(link::MCP) {
        return link::run_mcp();
    }
    if asked(DISCONNECT) {
        ai::disconnect(ai::CLAUDE);
        return ai::disconnect(ai::OPENCODE);
    }
    #[cfg(windows)]
    if asked(QUIT) {
        link::stop_helpers();
    }
    #[cfg(target_os = "linux")]
    linux::before_start();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let app = app.clone();
            if args.iter().any(|a| a == QUIT) {
                let _ = app.clone().run_on_main_thread(move || quit(app));
                return;
            }
            // A second start opens the full window of the first copy.
            tauri::async_runtime::spawn(async move { open_full(app, None).await });
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .setup(setup)
        .on_window_event(|window, event| {
            match (event, window.label()) {
            (WindowEvent::CloseRequested { api, .. }, "sidebar") => api.prevent_close(),
            (WindowEvent::Moved(to), "timer") => {
                *window.state::<TimerPlace>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some((to.x, to.y));
            }
            #[cfg(windows)]
            (WindowEvent::Destroyed, "timer") => dock::timer_box(None),
            _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_state, list_tasks, add_task, edit_task, move_task, set_status, delete_task, restore_task, stop_repeat,
            set_preference, set_autostart, dock_on, knob_busy, knob_rest, open_full, quit, set_minutes, run_timer,
            more_time, list_suggestions, answer_suggestion, suggest_day, choose_ai, pin_timer, set_main, place_task,
            day_state, day_log, set_category, set_distracting, set_note, focus, answer_focus, workday, answer_away, accept_tracking, forget_activity
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                closing(app);
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_that_is_up_is_said_once_and_again_after_time_was_taken_back() {
        let mut said = None;
        let up = Some(("task", 25));
        let steps = [(None, false), (up, true), (up, false), (None, false), (up, true), (Some(("task", 30)), true)];
        for (now, news) in steps {
            assert_eq!(super::is_news(&mut said, now), news, "{now:?}");
        }
    }
}
