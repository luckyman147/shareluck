//! Tasks, repeating tasks and settings, stored in one SQLite file.
//! Days are "YYYY-MM-DD" and times "HH:MM", both local, so they sort as text.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_TITLE: usize = 200;
/// The month view shows six weeks. Longer ranges are refused.
const MAX_RANGE_DAYS: i64 = 62;
pub const MAX_MINUTES: i64 = 600;
/// A longer silence than this means the computer slept or the app was closed: that time does not count.
const MAX_GAP: i64 = 60;
/// Main tasks of one day, at most.
const MAX_MAIN: i64 = 3;
/// Suggestions waiting for an answer, at most.
const MAX_WAITING: i64 = 8;

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    /// A short code the interface translates.
    Rule(&'static str),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Sql(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Sql(e) => write!(f, "storage: {e}"),
            Error::Rule(code) => write!(f, "{code}"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub note: String,
    pub day: String,
    pub time: Option<String>,
    pub status: String,
    pub sort: f64,
    pub carried_from: Option<String>,
    /// "daily", "weekdays" or "weekly" when the task repeats.
    pub repeat: Option<String>,
    /// How long the task should take. Without it there is no timer.
    pub minutes: Option<i64>,
    /// Seconds already used, not counting the time since `running_since`.
    pub spent: i64,
    /// Seconds since 1970. Set while the timer runs.
    pub running_since: Option<i64>,
    /// One of the main tasks of its day.
    pub main: bool,
    /// Seconds really used, also those forgiven by "5 more".
    pub used: i64,
    /// The length before "5 more" made it longer.
    pub planned: Option<i64>,
}

/// Something an AI tool proposed. It becomes a task only when the person adds it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    pub why: String,
    pub minutes: Option<i64>,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSuggestion {
    pub title: String,
    #[serde(default)]
    pub why: String,
    pub minutes: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewTask {
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub day: String,
    pub time: Option<String>,
    pub repeat: Option<String>,
    pub minutes: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TaskEdit {
    pub title: String,
    pub note: String,
    pub day: String,
    pub time: Option<String>,
    pub minutes: Option<i64>,
}

pub struct Db {
    pub(crate) conn: Connection,
    /// The running workday, see `activity.rs`.
    pub(crate) live: Option<crate::activity::Live>,
}

const TASK_COLUMNS: &str = "t.id, t.title, t.note, t.day, t.time, t.status, t.sort, t.carried_from, r.rule, t.minutes, t.spent, t.running_since, t.main_day IS NOT NULL AND t.main_day = t.day,
     t.spent + t.forgiven, COALESCE(t.first_minutes, t.minutes)";

fn read_task(row: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        note: row.get(2)?,
        day: row.get(3)?,
        time: row.get(4)?,
        status: row.get(5)?,
        sort: row.get(6)?,
        carried_from: row.get(7)?,
        repeat: row.get(8)?,
        minutes: row.get(9)?,
        spent: row.get(10)?,
        running_since: row.get(11)?,
        main: row.get(12)?,
        used: row.get(13)?,
        planned: row.get(14)?,
    })
}

fn parse_day(day: &str) -> Result<NaiveDate> {
    let date = NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| Error::Rule("bad_day"))?;
    // "2026-1-5" parses too, but would not sort as text.
    if date.to_string() != day {
        return Err(Error::Rule("bad_day"));
    }
    Ok(date)
}

fn check_time(time: &Option<String>) -> Result<()> {
    if let Some(t) = time {
        let parsed = NaiveTime::parse_from_str(t, "%H:%M").map_err(|_| Error::Rule("bad_time"))?;
        if parsed.format("%H:%M").to_string() != *t {
            return Err(Error::Rule("bad_time"));
        }
    }
    Ok(())
}

fn check_minutes(minutes: Option<i64>) -> Result<()> {
    match minutes {
        Some(m) if !(1..=MAX_MINUTES).contains(&m) => Err(Error::Rule("bad_minutes")),
        _ => Ok(()),
    }
}

fn check_title(title: &str) -> Result<String> {
    let clean = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return Err(Error::Rule("empty_title"));
    }
    if clean.chars().count() > MAX_TITLE {
        return Err(Error::Rule("long_title"));
    }
    Ok(clean)
}

fn repeats_on(rule: &str, start: NaiveDate, day: NaiveDate) -> bool {
    match rule {
        "daily" => true,
        "weekdays" => day.weekday().number_from_monday() <= 5,
        "weekly" => day.weekday() == start.weekday(),
        _ => false,
    }
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

fn now() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        Self::prepare(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self::prepare(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn prepare(conn: Connection) -> Result<Self> {
        // WAL with FULL keeps every finished change through a power cut.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > 4 {
            // Written by a newer version of the app: do not touch it.
            return Err(Error::Rule("newer_data"));
        }
        if version == 0 {
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE repeats (
                   id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT NOT NULL, time TEXT,
                   rule TEXT NOT NULL CHECK (rule IN ('daily','weekdays','weekly')),
                   start_day TEXT NOT NULL, end_day TEXT);
                 CREATE TABLE tasks (
                   id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT NOT NULL,
                   day TEXT NOT NULL, time TEXT,
                   status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','doing','done')),
                   sort REAL NOT NULL,
                   repeat_id TEXT REFERENCES repeats(id), repeat_day TEXT,
                   carried_from TEXT,
                   created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT);
                 CREATE INDEX tasks_by_day ON tasks(day) WHERE deleted_at IS NULL;
                 CREATE UNIQUE INDEX one_doing ON tasks(status) WHERE status = 'doing' AND deleted_at IS NULL;
                 CREATE UNIQUE INDEX one_copy_per_day ON tasks(repeat_id, repeat_day) WHERE repeat_id IS NOT NULL;
                 CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 PRAGMA user_version = 1;
                 COMMIT;",
            )?;
        }
        if version < 2 {
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE tasks ADD COLUMN minutes INTEGER;
                 ALTER TABLE tasks ADD COLUMN spent INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE tasks ADD COLUMN running_since INTEGER;
                 ALTER TABLE repeats ADD COLUMN minutes INTEGER;
                 CREATE TABLE suggestions (
                   id TEXT PRIMARY KEY, day TEXT NOT NULL, title TEXT NOT NULL, why TEXT NOT NULL,
                   minutes INTEGER, source TEXT NOT NULL,
                   state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting','added','no')),
                   created_at TEXT NOT NULL);
                 CREATE INDEX suggestions_by_day ON suggestions(day);
                 PRAGMA user_version = 2;
                 COMMIT;",
            )?;
        }
        if version < 3 {
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE tasks ADD COLUMN main_day TEXT;
                 CREATE TABLE workdays (
                   id INTEGER PRIMARY KEY, day TEXT NOT NULL, started INTEGER NOT NULL, ended INTEGER,
                   by_itself INTEGER NOT NULL DEFAULT 0);
                 CREATE UNIQUE INDEX one_workday ON workdays((1)) WHERE ended IS NULL;
                 CREATE INDEX workdays_by_day ON workdays(day);
                 CREATE TABLE activity_blocks (
                   id INTEGER PRIMARY KEY, workday INTEGER NOT NULL REFERENCES workdays(id) ON DELETE CASCADE,
                   day TEXT NOT NULL, started INTEGER NOT NULL, ended INTEGER NOT NULL,
                   state TEXT NOT NULL CHECK (state IN ('active','away','paused')),
                   app TEXT NOT NULL, category TEXT,
                   counts_as TEXT CHECK (counts_as IN ('break','meeting','work')));
                 CREATE INDEX blocks_by_day ON activity_blocks(day);
                 CREATE INDEX blocks_by_workday ON activity_blocks(workday);
                 CREATE TABLE apps (app TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT, distracting INTEGER);
                 CREATE TABLE day_notes (day TEXT PRIMARY KEY, note TEXT NOT NULL);
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        if version < 4 {
            conn.execute_batch(
                "BEGIN;
                 ALTER TABLE tasks ADD COLUMN forgiven INTEGER NOT NULL DEFAULT 0;
                 ALTER TABLE tasks ADD COLUMN first_minutes INTEGER;
                 ALTER TABLE activity_blocks ADD COLUMN task TEXT;
                 PRAGMA user_version = 4;
                 COMMIT;",
            )?;
        }
        Ok(Db { conn, live: None })
    }

    /// Adds the time since the last look to the running task. Returns true when the timer was corrected
    /// after a silence (sleep, or the clock was changed), so the screens must read it again.
    pub fn beat(&self, at: i64) -> Result<bool> {
        let running: Option<(String, i64)> = self
            .conn
            .query_row("SELECT id, running_since FROM tasks WHERE running_since IS NOT NULL", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((id, since)) = running else { return Ok(false) };
        let gap = at - since;
        let counts = (0..=MAX_GAP).contains(&gap);
        self.conn.execute(
            "UPDATE tasks SET spent = spent + ?2, running_since = ?3 WHERE id = ?1",
            params![id, if counts { gap } else { 0 }, at],
        )?;
        Ok(!counts)
    }

    /// Stops the timer and keeps the time used so far.
    pub fn pause_all(&self, at: i64) -> Result<()> {
        self.beat(at)?;
        self.conn.execute("UPDATE tasks SET running_since = NULL WHERE running_since IS NOT NULL", [])?;
        Ok(())
    }

    /// Pauses or continues the timer of the current task.
    pub fn run_timer(&self, id: &str, run: bool, at: i64) -> Result<Task> {
        let task = self.get(id)?;
        if run && (task.status != "doing" || task.minutes.is_none()) {
            return Err(Error::Rule("no_timer"));
        }
        self.pause_all(at)?;
        if run {
            self.conn.execute("UPDATE tasks SET running_since = ?2 WHERE id = ?1", params![id, at])?;
        }
        self.get(id)
    }

    /// Sets how long a task should take. The current task starts counting at once.
    pub fn set_minutes(&self, id: &str, minutes: Option<i64>, at: i64) -> Result<Task> {
        check_minutes(minutes)?;
        let task = self.get(id)?;
        self.beat(at)?;
        if minutes != task.minutes {
            // A first length starts from zero. A changed one keeps the time used so far.
            self.conn.execute(
                "UPDATE tasks SET spent = CASE WHEN minutes IS NULL OR ?2 IS NULL THEN 0 ELSE spent END,
                   running_since = CASE WHEN ?2 IS NOT NULL AND minutes IS NULL AND status = 'doing' THEN ?3
                                        WHEN ?2 IS NULL THEN NULL ELSE running_since END,
                   forgiven = CASE WHEN minutes IS NULL OR ?2 IS NULL THEN 0 ELSE forgiven END,
                   first_minutes = NULL, minutes = ?2, updated_at = ?4 WHERE id = ?1",
                params![id, minutes, at, now()],
            )?;
        }
        self.get(id)
    }

    /// Gives a task that ran out of time some more, counted from now.
    pub fn more_time(&self, id: &str, extra: i64, at: i64) -> Result<Task> {
        self.beat(at)?;
        let task = self.get(id)?;
        let (Some(minutes), true) = (task.minutes, (1..=60).contains(&extra)) else {
            return Err(Error::Rule("no_timer"));
        };
        let left = (minutes * 60 - task.spent).max(0);
        // The length grows, and the seconds already over are forgiven. Both are remembered for the page
        // about the day.
        let minutes = minutes + extra;
        let spent = minutes * 60 - left - extra * 60;
        self.conn.execute(
            "UPDATE tasks SET first_minutes = COALESCE(first_minutes, minutes), forgiven = forgiven + ?6, minutes = ?2, spent = ?3, running_since = CASE status WHEN 'doing' THEN ?4 END, updated_at = ?5 WHERE id = ?1",
            params![id, minutes, spent, at, now(), task.spent - spent],
        )?;
        self.get(id)
    }

    /// The running task whose time is up.
    pub fn time_up(&self, at: i64) -> Result<Option<Task>> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM tasks WHERE running_since IS NOT NULL AND minutes IS NOT NULL AND deleted_at IS NULL
                 AND spent + MIN(MAX(?1 - running_since, 0), ?2) >= minutes * 60",
                params![at, MAX_GAP],
                |r| r.get(0),
            )
            .optional()?;
        id.map(|id| self.get(&id)).transpose()
    }

    pub fn suggestions(&self, day: &str) -> Result<Vec<Suggestion>> {
        let mut query = self
            .conn
            .prepare("SELECT id, title, why, minutes, source FROM suggestions WHERE day = ?1 AND state = 'waiting' ORDER BY id")?;
        let rows = query.query_map([day], |r| {
            Ok(Suggestion { id: r.get(0)?, title: r.get(1)?, why: r.get(2)?, minutes: r.get(3)?, source: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps the usable suggestions and returns how many. Left out: no title, already on today's list,
    /// already suggested or refused today, or too many waiting.
    pub fn suggest(&mut self, day: &str, source: &str, new: Vec<NewSuggestion>) -> Result<usize> {
        parse_day(day)?;
        let source: String = source.chars().filter(|c| !c.is_control()).take(30).collect();
        let mut kept = 0;
        for s in new {
            let Ok(title) = check_title(&s.title) else { continue };
            let why: String = s.why.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
            let known: Vec<String> = self
                .conn
                .prepare("SELECT title FROM tasks WHERE day = ?1 AND deleted_at IS NULL UNION ALL SELECT title FROM suggestions WHERE day = ?1")?
                .query_map([day], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let waiting: i64 =
                self.conn.query_row("SELECT COUNT(*) FROM suggestions WHERE day = ?1 AND state = 'waiting'", [day], |r| r.get(0))?;
            if waiting >= MAX_WAITING || known.iter().any(|k| k.to_lowercase() == title.to_lowercase()) {
                continue;
            }
            self.conn.execute(
                "INSERT INTO suggestions (id, day, title, why, minutes, source, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![new_id(), day, title, why, s.minutes.filter(|m| (1..=MAX_MINUTES).contains(m)), source, now()],
            )?;
            kept += 1;
        }
        Ok(kept)
    }

    /// The person's answer: the suggestion becomes a task, or goes away.
    pub fn answer(&mut self, id: &str, yes: bool) -> Result<Option<Task>> {
        let found: Option<(String, String, Option<i64>)> = self
            .conn
            .query_row("SELECT day, title, minutes FROM suggestions WHERE id = ?1 AND state = 'waiting'", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let (day, title, minutes) = found.ok_or(Error::Rule("not_found"))?;
        let task = if yes {
            Some(self.add(NewTask { title, note: String::new(), day, time: None, repeat: None, minutes })?)
        } else {
            None
        };
        self.conn.execute("UPDATE suggestions SET state = ?2 WHERE id = ?1", params![id, if yes { "added" } else { "no" }])?;
        Ok(task)
    }

    /// Moves unfinished one-time tasks from past days to today.
    /// Missed repeating tasks stay where they were. Returns how many moved.
    pub fn carry_over(&mut self, today: &str) -> Result<usize> {
        parse_day(today)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE tasks SET status = 'todo', running_since = NULL, updated_at = ?2
             WHERE day < ?1 AND status = 'doing' AND repeat_id IS NOT NULL AND deleted_at IS NULL",
            params![today, now()],
        )?;
        let moved = tx.execute(
            "UPDATE tasks SET carried_from = COALESCE(carried_from, day), day = ?1, updated_at = ?2
             WHERE day < ?1 AND status <> 'done' AND repeat_id IS NULL AND deleted_at IS NULL",
            params![today, now()],
        )?;
        tx.commit()?;
        Ok(moved)
    }

    /// Creates the copies of repeating tasks for the given days, once each.
    fn fill_repeats(&mut self, from: NaiveDate, to: NaiveDate) -> Result<()> {
        type Repeat = (String, String, String, Option<String>, String, String, Option<String>, Option<i64>);
        let tx = self.conn.transaction()?;
        let repeats: Vec<Repeat> = tx
            .prepare("SELECT id, title, note, time, rule, start_day, end_day, minutes FROM repeats WHERE start_day <= ?1 AND (end_day IS NULL OR end_day >= ?2)")?
            .query_map(params![to.to_string(), from.to_string()], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (id, title, note, time, rule, start_day, end_day, minutes) in repeats {
            let start = parse_day(&start_day)?;
            let end = match end_day {
                Some(d) => parse_day(&d)?.min(to),
                None => to,
            };
            let mut day = start.max(from);
            while day <= end {
                if repeats_on(&rule, start, day) {
                    let at = now();
                    tx.execute(
                        "INSERT OR IGNORE INTO tasks (id, title, note, day, time, sort, repeat_id, repeat_day, created_at, updated_at, minutes)
                         VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(sort), 0) + 1 FROM tasks WHERE day = ?4), ?6, ?4, ?7, ?7, ?8)",
                        params![new_id(), title, note, day.to_string(), time, id, at, minutes],
                    )?;
                }
                day += Duration::days(1);
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list(&mut self, from: &str, to: &str) -> Result<Vec<Task>> {
        let (first, last) = (parse_day(from)?, parse_day(to)?);
        if last < first || (last - first).num_days() > MAX_RANGE_DAYS {
            return Err(Error::Rule("bad_range"));
        }
        self.fill_repeats(first, last)?;
        let mut query = self.conn.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM tasks t LEFT JOIN repeats r ON r.id = t.repeat_id
             WHERE t.day BETWEEN ?1 AND ?2 AND t.deleted_at IS NULL
             ORDER BY t.day, t.status = 'done', 13 DESC, t.sort, t.id"
        ))?;
        let rows = query.query_map(params![from, to], read_task)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get(&self, id: &str) -> Result<Task> {
        self.conn
            .query_row(
                &format!("SELECT {TASK_COLUMNS} FROM tasks t LEFT JOIN repeats r ON r.id = t.repeat_id WHERE t.id = ?1 AND t.deleted_at IS NULL"),
                [id],
                read_task,
            )
            .optional()?
            .ok_or(Error::Rule("not_found"))
    }

    pub fn add(&mut self, new: NewTask) -> Result<Task> {
        let title = check_title(&new.title)?;
        let day = parse_day(&new.day)?;
        check_time(&new.time)?;
        check_minutes(new.minutes)?;
        let (id, at) = (new_id(), now());
        let tx = self.conn.transaction()?;
        let mut repeat_id = None;
        if let Some(rule) = &new.repeat {
            if !["daily", "weekdays", "weekly"].contains(&rule.as_str()) {
                return Err(Error::Rule("bad_repeat"));
            }
            let rid = new_id();
            tx.execute(
                "INSERT INTO repeats (id, title, note, time, rule, start_day, minutes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![rid, title, new.note, new.time, rule, day.to_string(), new.minutes],
            )?;
            repeat_id = Some(rid);
        }
        // The first copy is always made, even when a weekday task is added on a Saturday.
        tx.execute(
            "INSERT INTO tasks (id, title, note, day, time, sort, repeat_id, repeat_day, created_at, updated_at, minutes)
             VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(sort), 0) + 1 FROM tasks WHERE day = ?4), ?6,
                     CASE WHEN ?6 IS NULL THEN NULL ELSE ?4 END, ?7, ?7, ?8)",
            params![id, title, new.note, new.day, new.time, repeat_id, at, new.minutes],
        )?;
        tx.commit()?;
        self.get(&id)
    }

    pub fn edit(&mut self, id: &str, edit: TaskEdit, at: i64) -> Result<Task> {
        let title = check_title(&edit.title)?;
        check_time(&edit.time)?;
        parse_day(&edit.day)?;
        self.set_minutes(id, edit.minutes, at)?;
        self.move_to(id, &edit.day)?;
        self.conn.execute(
            "UPDATE tasks SET title = ?2, note = ?3, time = ?4, updated_at = ?5 WHERE id = ?1",
            params![id, title, edit.note, edit.time, now()],
        )?;
        self.get(id)
    }

    /// Puts a task on another day, at the end of that day's list.
    pub fn move_to(&mut self, id: &str, day: &str) -> Result<Task> {
        parse_day(day)?;
        let task = self.get(id)?;
        if task.day != day {
            self.conn.execute(
                "UPDATE tasks SET day = ?2, carried_from = NULL, main_day = NULL, updated_at = ?3,
                   sort = (SELECT COALESCE(MAX(sort), 0) + 1 FROM tasks WHERE day = ?2)
                 WHERE id = ?1",
                params![id, day, now()],
            )?;
        }
        self.get(id)
    }

    /// Only one task can be "doing", so starting one puts the other back to "todo".
    /// Its timer runs while it is the current task.
    pub fn set_status(&mut self, id: &str, status: &str, clock: i64) -> Result<Task> {
        if !["todo", "doing", "done"].contains(&status) {
            return Err(Error::Rule("bad_status"));
        }
        let before = self.get(id)?;
        if status == "doing" || before.status == "doing" {
            self.pause_all(clock)?;
        }
        let at = now();
        let tx = self.conn.transaction()?;
        if status == "doing" {
            tx.execute(
                "UPDATE tasks SET status = 'todo', updated_at = ?2 WHERE status = 'doing' AND id <> ?1 AND deleted_at IS NULL",
                params![id, at],
            )?;
        }
        tx.execute(
            "UPDATE tasks SET status = ?2, updated_at = ?3,
               running_since = CASE WHEN ?2 = 'doing' AND minutes IS NOT NULL THEN ?4 END WHERE id = ?1",
            params![id, status, at, clock],
        )?;
        tx.commit()?;
        self.get(id)
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.get(id)?;
        self.conn.execute(
            "UPDATE tasks SET deleted_at = ?2, updated_at = ?2, running_since = NULL, status = CASE status WHEN 'doing' THEN 'todo' ELSE status END WHERE id = ?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn restore(&mut self, id: &str) -> Result<Task> {
        self.conn.execute("UPDATE tasks SET deleted_at = NULL, updated_at = ?2 WHERE id = ?1", params![id, now()])?;
        let task = self.get(id)?;
        // Other main tasks were chosen while it was gone.
        if task.main && self.main_tasks(&task.day)? > MAX_MAIN {
            return self.set_main(id, false);
        }
        Ok(task)
    }

    fn main_tasks(&self, day: &str) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM tasks WHERE day = ?1 AND main_day = ?1 AND deleted_at IS NULL", [day], |r| r.get(0))?)
    }

    /// Makes it one of the main tasks of its day, or an ordinary one. On another day it is ordinary again.
    pub fn set_main(&mut self, id: &str, main: bool) -> Result<Task> {
        let task = self.get(id)?;
        if main && !task.main && self.main_tasks(&task.day)? >= MAX_MAIN {
            return Err(Error::Rule("many_main"));
        }
        self.conn.execute("UPDATE tasks SET main_day = ?2, updated_at = ?3 WHERE id = ?1", params![id, main.then_some(&task.day), now()])?;
        self.get(id)
    }

    /// Puts a task before another one of the same day, or at the end of its group. It joins the
    /// main tasks or the others, as asked.
    pub fn place(&mut self, id: &str, before: Option<&str>, main: bool) -> Result<Task> {
        let task = self.get(id)?;
        if let Some(other) = before {
            if other == id || self.get(other)?.day != task.day {
                return Err(Error::Rule("bad_place"));
            }
        }
        self.set_main(id, main)?;
        let mut order: Vec<String> = self
            .conn
            .prepare("SELECT id FROM tasks WHERE day = ?1 AND deleted_at IS NULL ORDER BY sort, id")?
            .query_map([&task.day], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        order.retain(|x| x != id);
        let at = before.and_then(|other| order.iter().position(|x| x == other)).unwrap_or(order.len());
        order.insert(at, id.to_owned());
        let tx = self.conn.transaction()?;
        for (i, x) in order.iter().enumerate() {
            tx.execute("UPDATE tasks SET sort = ?2 WHERE id = ?1", params![x, (i + 1) as f64])?;
        }
        tx.commit()?;
        self.get(id)
    }

    /// Ends the repetition: this copy stays, unfinished later copies are removed.
    pub fn stop_repeat(&mut self, id: &str) -> Result<()> {
        let task = self.get(id)?;
        let at = now();
        let tx = self.conn.transaction()?;
        let repeat_id: Option<String> = tx.query_row("SELECT repeat_id FROM tasks WHERE id = ?1", [id], |r| r.get(0))?;
        let repeat_id = repeat_id.ok_or(Error::Rule("not_repeating"))?;
        tx.execute(
            "UPDATE tasks SET deleted_at = ?3, updated_at = ?3
             WHERE repeat_id = ?1 AND day > ?2 AND status <> 'done' AND deleted_at IS NULL",
            params![repeat_id, task.day, at],
        )?;
        // Separate from the ended repetition, so the task behaves like any other from now on.
        tx.execute("UPDATE tasks SET repeat_id = NULL, repeat_day = NULL, updated_at = ?2 WHERE id = ?1", params![id, at])?;
        tx.execute(
            "UPDATE repeats SET end_day = date(?2, '-1 day') WHERE id = ?1",
            params![repeat_id, task.day],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-29 is a Tuesday.
    const MON: &str = "2026-12-28";
    const TUE: &str = "2026-12-29";
    const WED: &str = "2026-12-30";
    const FRI: &str = "2027-01-01";
    const SAT: &str = "2027-01-02";
    const NEXT_TUE: &str = "2027-01-05";

    fn db() -> Db {
        Db::in_memory()
    }

    fn task(title: &str, day: &str) -> NewTask {
        NewTask { title: title.into(), note: String::new(), day: day.into(), time: None, repeat: None, minutes: None }
    }

    fn repeating(title: &str, day: &str, rule: &str) -> NewTask {
        NewTask { repeat: Some(rule.into()), ..task(title, day) }
    }

    fn titles(db: &mut Db, day: &str) -> Vec<String> {
        db.list(day, day).unwrap().into_iter().map(|t| t.title).collect()
    }

    fn rule<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
        match result {
            Err(Error::Rule(code)) => code,
            other => panic!("expected a rule error, got {other:?}"),
        }
    }

    #[test]
    fn unfinished_tasks_carry_over_once_and_remember_their_first_day() {
        let mut db = db();
        let open = db.add(task("Open", MON)).unwrap();
        let done = db.add(task("Done", MON)).unwrap();
        db.set_status(&done.id, "done", 0).unwrap();

        assert_eq!(db.carry_over(TUE).unwrap(), 1);
        assert_eq!(db.carry_over(TUE).unwrap(), 0);
        // The app stays closed until Friday.
        assert_eq!(db.carry_over(FRI).unwrap(), 1);

        assert_eq!(titles(&mut db, MON), ["Done"]);
        assert_eq!(titles(&mut db, TUE), Vec::<String>::new());
        assert_eq!(titles(&mut db, FRI), ["Open"]);
        assert_eq!(db.get(&open.id).unwrap().carried_from.as_deref(), Some(MON));
    }

    #[test]
    fn a_task_in_progress_carries_over_still_in_progress() {
        let mut db = db();
        let t = db.add(task("Long one", MON)).unwrap();
        db.set_status(&t.id, "doing", 0).unwrap();
        db.carry_over(TUE).unwrap();
        assert_eq!(db.get(&t.id).unwrap().status, "doing");
        assert_eq!(db.get(&t.id).unwrap().day, TUE);
    }

    #[test]
    fn a_missed_repeating_task_is_not_carried_over() {
        let mut db = db();
        let t = db.add(repeating("Check backup", MON, "daily")).unwrap();
        db.set_status(&t.id, "doing", 0).unwrap();
        db.carry_over(TUE).unwrap();
        assert_eq!(db.get(&t.id).unwrap().day, MON);
        assert_eq!(db.get(&t.id).unwrap().status, "todo");
        assert_eq!(titles(&mut db, TUE), ["Check backup"]);
    }

    #[test]
    fn repeats_follow_their_rule_and_never_double() {
        let mut db = db();
        db.add(repeating("Daily", TUE, "daily")).unwrap();
        db.add(repeating("Weekdays", TUE, "weekdays")).unwrap();
        db.add(repeating("Weekly", TUE, "weekly")).unwrap();
        for _ in 0..2 {
            assert_eq!(titles(&mut db, MON), Vec::<String>::new());
            assert_eq!(titles(&mut db, TUE), ["Daily", "Weekdays", "Weekly"]);
            assert_eq!(titles(&mut db, WED), ["Daily", "Weekdays"]);
            assert_eq!(titles(&mut db, SAT), ["Daily"]);
            assert_eq!(titles(&mut db, NEXT_TUE), ["Daily", "Weekdays", "Weekly"]);
        }
    }

    #[test]
    fn a_deleted_or_moved_copy_does_not_come_back() {
        let mut db = db();
        db.add(repeating("Daily", TUE, "daily")).unwrap();
        let wed = db.list(WED, WED).unwrap().remove(0);
        db.delete(&wed.id).unwrap();
        assert_eq!(titles(&mut db, WED), Vec::<String>::new());
        let sat = db.list(SAT, SAT).unwrap().remove(0);
        db.move_to(&sat.id, NEXT_TUE).unwrap();
        assert_eq!(titles(&mut db, SAT), Vec::<String>::new());
        assert_eq!(titles(&mut db, NEXT_TUE).len(), 2);
    }

    #[test]
    fn stopping_a_repeat_keeps_this_copy_and_past_ones() {
        let mut db = db();
        db.add(repeating("Daily", MON, "daily")).unwrap();
        db.list(MON, NEXT_TUE).unwrap();
        let wed = db.list(WED, WED).unwrap().remove(0);
        db.stop_repeat(&wed.id).unwrap();
        for day in [MON, TUE, WED] {
            assert_eq!(titles(&mut db, day), ["Daily"], "{day}");
        }
        assert_eq!(titles(&mut db, FRI), Vec::<String>::new());
        assert_eq!(db.get(&wed.id).unwrap().repeat, None);
        assert_eq!(rule(db.stop_repeat(&wed.id)), "not_repeating");
    }

    #[test]
    fn only_one_task_is_in_progress() {
        let mut db = db();
        let a = db.add(task("A", TUE)).unwrap();
        let b = db.add(task("B", TUE)).unwrap();
        db.set_status(&a.id, "doing", 0).unwrap();
        db.set_status(&b.id, "doing", 0).unwrap();
        assert_eq!(db.get(&a.id).unwrap().status, "todo");
        assert_eq!(db.get(&b.id).unwrap().status, "doing");
        // Deleting it and bringing it back must not break the rule either.
        db.delete(&b.id).unwrap();
        db.set_status(&a.id, "doing", 0).unwrap();
        assert_eq!(db.restore(&b.id).unwrap().status, "todo");
    }

    #[test]
    fn finished_tasks_go_below_open_ones() {
        let mut db = db();
        let a = db.add(task("A", TUE)).unwrap();
        db.add(task("B", TUE)).unwrap();
        db.set_status(&a.id, "done", 0).unwrap();
        assert_eq!(titles(&mut db, TUE), ["B", "A"]);
    }

    #[test]
    fn moving_a_task_by_hand_clears_its_carried_mark() {
        let mut db = db();
        let t = db.add(task("A", MON)).unwrap();
        db.carry_over(TUE).unwrap();
        let moved = db.move_to(&t.id, WED).unwrap();
        assert_eq!((moved.day.as_str(), moved.carried_from), (WED, None));
    }

    #[test]
    fn wrong_input_is_refused() {
        let mut db = db();
        assert_eq!(rule(db.add(task("   \n", TUE))), "empty_title");
        assert_eq!(rule(db.add(task(&"é".repeat(MAX_TITLE + 1), TUE))), "long_title");
        assert!(db.add(task(&"é".repeat(MAX_TITLE), TUE)).is_ok());
        assert_eq!(rule(db.add(task("A", "2026-1-5"))), "bad_day");
        assert_eq!(rule(db.add(task("A", "2026-02-30"))), "bad_day");
        assert_eq!(rule(db.add(NewTask { time: Some("25:00".into()), ..task("A", TUE) })), "bad_time");
        assert_eq!(rule(db.add(NewTask { time: Some("9:00".into()), ..task("A", TUE) })), "bad_time");
        assert_eq!(rule(db.add(repeating("A", TUE, "yearly"))), "bad_repeat");
        assert_eq!(rule(db.list(WED, TUE)), "bad_range");
        assert_eq!(rule(db.set_status("nope", "done", 0)), "not_found");
        // A refused edit changes nothing.
        let t = db.add(task("Keep", TUE)).unwrap();
        let bad = TaskEdit { title: "New".into(), note: String::new(), day: WED.into(), time: Some("x".into()), minutes: None };
        assert_eq!(rule(db.edit(&t.id, bad, 0)), "bad_time");
        assert_eq!(db.get(&t.id).unwrap(), t);
    }

    #[test]
    fn quotes_and_accents_are_stored_as_typed() {
        let mut db = db();
        let title = "L'équipe: \"prévoir\"; DROP TABLE tasks; --";
        db.add(task(title, TUE)).unwrap();
        assert_eq!(titles(&mut db, TUE), [title]);
    }

    #[test]
    fn data_is_there_after_closing_and_newer_files_are_left_alone() {
        let path = std::env::temp_dir().join(format!("team-day-test-{}.db", new_id()));
        {
            let mut db = Db::open(&path).unwrap();
            db.add(task("Kept", TUE)).unwrap();
            db.set_setting("language", "fr").unwrap();
            db.set_setting("language", "en").unwrap();
        }
        let mut db = Db::open(&path).unwrap();
        assert_eq!(titles(&mut db, TUE), ["Kept"]);
        assert_eq!(db.setting("language").unwrap().as_deref(), Some("en"));
        assert_eq!(db.setting("missing").unwrap(), None);
        db.conn.pragma_update(None, "user_version", 99).unwrap();
        drop(db);
        assert!(matches!(Db::open(&path), Err(Error::Rule("newer_data"))));
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }

    fn timed(title: &str, minutes: i64) -> NewTask {
        NewTask { minutes: Some(minutes), ..task(title, TUE) }
    }

    #[test]
    fn the_timer_counts_only_while_the_task_is_current() {
        let mut db = db();
        let a = db.add(timed("A", 25)).unwrap();
        let b = db.add(timed("B", 10)).unwrap();
        assert_eq!((a.minutes, a.spent, a.running_since), (Some(25), 0, None));
        assert_eq!(db.set_status(&a.id, "doing", 1000).unwrap().running_since, Some(1000));
        // Starting B stops A and keeps its time.
        db.set_status(&b.id, "doing", 1030).unwrap();
        let a2 = db.get(&a.id).unwrap();
        assert_eq!((a2.spent, a2.running_since, a2.status.as_str()), (30, None, "todo"));
        let paused = db.run_timer(&b.id, false, 1050).unwrap();
        assert_eq!((paused.spent, paused.running_since, paused.status.as_str()), (20, None, "doing"));
        db.run_timer(&b.id, true, 5000).unwrap();
        assert_eq!(db.set_status(&b.id, "done", 5010).unwrap().spent, 30);
        assert_eq!(rule(db.run_timer(&b.id, true, 5010)), "no_timer");
        // Finishing another task leaves the current one running.
        db.set_status(&a.id, "doing", 6000).unwrap();
        db.set_status(&b.id, "todo", 6010).unwrap();
        assert_eq!(db.get(&a.id).unwrap().running_since, Some(6000));
        db.delete(&a.id).unwrap();
        assert_eq!(db.restore(&a.id).unwrap().running_since, None);
    }

    #[test]
    fn sleep_and_clock_changes_do_not_count() {
        let mut db = db();
        let a = db.add(timed("A", 25)).unwrap();
        db.set_status(&a.id, "doing", 1000).unwrap();
        assert!(!db.beat(1020).unwrap());
        assert!(db.beat(1020 + 8 * 3600).unwrap(), "a night asleep");
        assert!(db.beat(500).unwrap(), "the clock went back");
        assert!(!db.beat(520).unwrap());
        assert_eq!(db.get(&a.id).unwrap().spent, 40);
        assert_eq!(db.time_up(520 + 9999).unwrap(), None, "not before the silence is dealt with");
    }

    #[test]
    fn time_up_and_five_minutes_more() {
        let mut db = db();
        let a = db.add(timed("A", 1)).unwrap();
        db.set_status(&a.id, "doing", 1000).unwrap();
        assert_eq!(db.time_up(1059).unwrap(), None);
        assert_eq!(db.time_up(1060).unwrap().unwrap().id, a.id);
        db.beat(1050).unwrap();
        db.beat(1090).unwrap();
        let more = db.more_time(&a.id, 5, 1090).unwrap();
        assert_eq!(more.minutes.unwrap() * 60 - more.spent, 300);
        assert_eq!(db.time_up(1100).unwrap(), None);
        // Before the end, the time left is kept.
        let more = db.more_time(&a.id, 5, 1100).unwrap();
        assert_eq!(more.minutes.unwrap() * 60 - more.spent, 590);
        // The real time and the first plan are not lost.
        assert_eq!((more.used, more.planned, more.minutes), (100, Some(1), Some(11)));
        let again = db.set_minutes(&a.id, Some(30), 1100).unwrap();
        assert_eq!((again.used, again.planned), (100, Some(30)));
    }

    #[test]
    fn a_length_can_be_set_changed_and_removed() {
        let mut db = db();
        let a = db.add(task("A", TUE)).unwrap();
        db.set_status(&a.id, "doing", 1000).unwrap();
        assert_eq!(db.get(&a.id).unwrap().running_since, None);
        let set = db.set_minutes(&a.id, Some(15), 9000).unwrap();
        assert_eq!((set.spent, set.running_since), (0, Some(9000)));
        let longer = db.set_minutes(&a.id, Some(45), 9030).unwrap();
        assert_eq!((longer.minutes, longer.spent, longer.running_since), (Some(45), 30, Some(9030)));
        let none = db.set_minutes(&a.id, None, 9040).unwrap();
        assert_eq!((none.minutes, none.spent, none.running_since), (None, 0, None));
        for bad in [0, -5, MAX_MINUTES + 1] {
            assert_eq!(rule(db.set_minutes(&a.id, Some(bad), 9040)), "bad_minutes");
            assert_eq!(rule(db.add(timed("B", bad))), "bad_minutes");
        }
        db.add(NewTask { minutes: Some(20), ..repeating("Daily", TUE, "daily") }).unwrap();
        assert_eq!(db.list(WED, WED).unwrap()[0].minutes, Some(20));
    }

    fn idea(title: &str) -> NewSuggestion {
        NewSuggestion { title: title.into(), why: " because\n of it ".into(), minutes: Some(30) }
    }

    #[test]
    fn suggestions_wait_for_the_person() {
        let mut db = db();
        db.add(task("Known", TUE)).unwrap();
        let ideas = vec![idea("One"), idea("one"), idea("KNOWN"), idea("  "), NewSuggestion { minutes: Some(-1), ..idea("Two") }];
        assert_eq!(db.suggest(TUE, "Claude", ideas).unwrap(), 2);
        assert_eq!(titles(&mut db, TUE), ["Known"], "nothing is added by itself");
        let waiting = db.suggestions(TUE).unwrap();
        assert_eq!((waiting[0].title.as_str(), waiting[0].why.as_str(), waiting[1].minutes), ("One", "because of it", None));
        assert_eq!(db.answer(&waiting[0].id, true).unwrap().unwrap().minutes, Some(30));
        assert_eq!(db.answer(&waiting[1].id, false).unwrap(), None);
        assert_eq!(titles(&mut db, TUE), ["Known", "One"]);
        assert_eq!(rule(db.answer(&waiting[0].id, true)), "not_found");
        assert_eq!(db.suggest(TUE, "Claude", vec![idea("Two")]).unwrap(), 0, "refused ones do not come back that day");
        assert_eq!(db.suggest(TUE, "Claude", (0..20).map(|i| idea(&format!("N{i}"))).collect()).unwrap(), MAX_WAITING as usize);
        assert_eq!(db.suggestions(WED).unwrap(), []);
    }

    #[test]
    fn three_main_tasks_a_day_and_never_more() {
        let mut db = db();
        let ids: Vec<String> = ["A", "B", "C", "D"].iter().map(|t| db.add(task(t, MON)).unwrap().id).collect();
        for id in [&ids[3], &ids[1], &ids[2], &ids[2]] {
            assert!(db.set_main(id, true).unwrap().main);
        }
        assert_eq!(rule(db.set_main(&ids[0], true)), "many_main");
        assert_eq!(titles(&mut db, MON), ["B", "C", "D", "A"]);
        // One that is deleted makes room. Bringing it back must not make four.
        db.delete(&ids[1]).unwrap();
        db.set_main(&ids[0], true).unwrap();
        assert!(!db.restore(&ids[1]).unwrap().main);
        // A new day is chosen anew, also after moving there and back.
        db.set_status(&ids[3], "done", 0).unwrap();
        assert!(db.get(&ids[3]).unwrap().main, "a finished one stays a main task");
        db.carry_over(TUE).unwrap();
        assert!(db.list(TUE, TUE).unwrap().iter().all(|t| !t.main));
        db.set_main(&ids[0], true).unwrap();
        db.move_to(&ids[0], WED).unwrap();
        assert!(!db.move_to(&ids[0], TUE).unwrap().main);
    }

    #[test]
    fn tasks_can_be_put_in_order() {
        let mut db = db();
        let ids: Vec<String> = ["A", "B", "C", "D"].iter().map(|t| db.add(task(t, TUE)).unwrap().id).collect();
        db.place(&ids[3], Some(&ids[1]), false).unwrap();
        assert_eq!(titles(&mut db, TUE), ["A", "D", "B", "C"]);
        db.place(&ids[0], None, false).unwrap();
        assert_eq!(titles(&mut db, TUE), ["D", "B", "C", "A"]);
        // Into the main tasks and out again.
        db.place(&ids[2], None, true).unwrap();
        db.place(&ids[0], Some(&ids[2]), true).unwrap();
        assert_eq!(titles(&mut db, TUE), ["A", "C", "D", "B"]);
        db.place(&ids[2], Some(&ids[1]), false).unwrap();
        assert_eq!(titles(&mut db, TUE), ["A", "D", "C", "B"]);
        let other = db.add(task("E", WED)).unwrap().id;
        assert_eq!(rule(db.place(&ids[0], Some(&other), true)), "bad_place");
        assert_eq!(rule(db.place(&ids[0], Some(&ids[0]), true)), "bad_place");
        assert_eq!(titles(&mut db, TUE), ["A", "D", "C", "B"]);
        db.add(task("Last", TUE)).unwrap();
        assert_eq!(titles(&mut db, TUE).last().unwrap(), "Last");
    }

    #[test]
    fn data_from_the_first_version_is_kept() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../tests/version-1.sql")).unwrap();
        let mut db = Db::prepare(conn).unwrap();
        let old = db.list(TUE, TUE).unwrap();
        assert_eq!((old[0].title.as_str(), old[0].status.as_str(), old[0].minutes, old[0].spent), ("Old one", "doing", None, 0));
        assert_eq!(db.setting("language").unwrap().as_deref(), Some("fr"));
        assert_eq!(titles(&mut db, WED), ["Old daily"]);
        assert!(!old[0].main);
    }

    #[test]
    fn data_from_the_second_version_is_kept() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../tests/version-2.sql")).unwrap();
        let mut db = Db::prepare(conn).unwrap();
        assert_eq!(titles(&mut db, TUE), ["Timed one", "Done one"]);
        let old = db.list(TUE, TUE).unwrap();
        assert_eq!((old[0].status.as_str(), old[0].note.as_str(), old[0].minutes, old[0].spent, old[0].main), ("doing", "With a note", Some(25), 600, false));
        assert_eq!(db.setting("pin").unwrap().as_deref(), Some("space"));
        assert!(db.set_main("a", true).unwrap().main);
        assert_eq!(db.day_state(TUE).unwrap().phase, "before");
    }

    #[test]
    fn data_from_the_third_version_is_kept() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../tests/version-3.sql")).unwrap();
        let mut db = Db::prepare(conn).unwrap();
        let old = db.list(TUE, TUE).unwrap();
        assert_eq!((old[0].title.as_str(), old[0].main, old[0].used, old[0].planned), ("Main one", true, 600, Some(25)));
        // A workday was running, with an absence that has no answer yet.
        db.resume_day().unwrap();
        let state = db.day_state(TUE).unwrap();
        assert_eq!((state.phase, state.away.as_ref().map(|a| a.minutes)), ("working", Some(10)));
        db.answer_away(state.away.unwrap().id, "work").unwrap();
        assert_eq!(db.day_log(TUE).unwrap().totals[0].category, "coding");
    }
}
