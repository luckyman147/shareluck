//! The workday, and what is recorded during it: which program is in front, and whether the person is there.
//!
//! Nothing is read or stored outside a workday, or while it is paused. Stored are the program's
//! name, start, end, and active or away. Window titles, addresses and typed text are never read.
//!
//! `Db::look` gets a few signals every 2 seconds and applies the rules. It asks Windows nothing by
//! itself, so the rules can be tested with an invented clock. `Reader` collects the signals.

use crate::categories;
use crate::db::{Db, Error, Result};
use chrono::{Duration, Local, NaiveDate, TimeZone};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

/// A longer silence between two looks means the computer slept or the app was closed.
const MAX_GAP: i64 = 60;
/// After this long away, the workday ends by itself at the last activity.
const FORGOTTEN: i64 = 2 * 3600;
/// People in calls often don't type. But a microphone left on must not count forever.
const LONGEST_CALL: i64 = 3 * 3600;
/// A meeting app may stay in front after the call, so without a microphone it counts for less.
const LONGEST_SILENT_CALL: i64 = 3600;
/// Less activity than this between two absences makes them one.
const NUDGE: i64 = 60;
const SAVE_EVERY: i64 = 30;
const KEEP_DAYS: i64 = 90;
pub const IDLE_MINUTES: i64 = 5;

/// The program in front: its file name in small letters without ".exe", and the name people know.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct App {
    pub key: String,
    pub name: String,
}

/// What can be seen at one moment.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub at: i64,
    /// Empty for a moment while windows change.
    pub app: Option<App>,
    /// Seconds since the last use of the mouse or keyboard.
    pub idle: i64,
    pub locked: bool,
    pub microphone: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Active,
    Away,
    Paused,
}

#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub(crate) id: i64,
    pub(crate) kind: Kind,
    app: String,
    start: i64,
    /// What the database says. The time since then is only in memory, for 30 seconds at most.
    saved: i64,
}

/// The running workday.
#[derive(Debug, Clone)]
pub struct Live {
    workday: i64,
    day: String,
    pub(crate) block: Option<Block>,
    /// The last look.
    pub(crate) last: i64,
    /// The last moment the person was surely there.
    seen: i64,
    /// What `seen` was when the person left: only newer input is a return.
    left: i64,
    /// The task whose timer was paused because the person left.
    task: Option<String>,
    pub(crate) focus: Option<crate::day::Focus>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Away {
    pub id: i64,
    pub minutes: i64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct DayState {
    /// "ask" until the person accepted or refused, then "yes" or "no".
    pub tracking: String,
    /// "before", "working", "paused" or "ended".
    pub phase: &'static str,
    /// Seconds of work today.
    pub active: i64,
    /// When the pause began, as "HH:MM".
    pub paused_at: Option<String>,
    /// The last time away, until the person says what it was.
    pub away: Option<Away>,
    /// When the workday ended without a click, as "HH:MM".
    pub ended_by_itself: Option<String>,
    pub focus: Option<crate::day::FocusState>,
}

fn day_of(at: i64) -> String {
    Local.timestamp_opt(at, 0).earliest().map(|t| t.date_naive().to_string()).unwrap_or_default()
}

pub(crate) fn clock(at: i64) -> String {
    Local.timestamp_opt(at, 0).earliest().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

/// The first second of the next day.
fn day_end(day: &str) -> Option<i64> {
    let next = day.parse::<NaiveDate>().ok()? + Duration::days(1);
    // Where summer time starts at midnight, that hour does not exist.
    (0..3).find_map(|hour| Local.from_local_datetime(&next.and_hms_opt(hour, 0, 0)?).earliest()).map(|t| t.timestamp())
}

impl Db {
    pub fn tracking(&self) -> Result<String> {
        Ok(self.setting("tracking")?.unwrap_or_else(|| "ask".into()))
    }

    fn idle_limit(&self) -> Result<i64> {
        Ok(self.setting("idle_minutes")?.and_then(|v| v.parse().ok()).unwrap_or(IDLE_MINUTES) * 60)
    }

    /// True when Windows may be asked what is in front.
    pub fn recording(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.block.as_ref().is_none_or(|b| b.kind != Kind::Paused))
    }

    /// Goes on with a workday that was running when the app closed. The time in between counts as away.
    pub fn resume_day(&mut self) -> Result<()> {
        let open: Option<(i64, String, i64)> = self
            .conn
            .query_row("SELECT id, day, started FROM workdays WHERE ended IS NULL", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?;
        let Some((workday, day, started)) = open else { return Ok(()) };
        let block = self
            .conn
            .query_row(
                "SELECT id, state, app, started, ended FROM activity_blocks WHERE workday = ?1 ORDER BY id DESC LIMIT 1",
                [workday],
                |r| {
                    let kind = match r.get::<_, String>(1)?.as_str() {
                        "active" => Kind::Active,
                        "away" => Kind::Away,
                        _ => Kind::Paused,
                    };
                    Ok(Block { id: r.get(0)?, kind, app: r.get(2)?, start: r.get(3)?, saved: r.get(4)? })
                },
            )
            .optional()?;
        let last = block.as_ref().map_or(started, |b| b.saved);
        let seen = block.as_ref().filter(|b| b.kind == Kind::Away).map_or(last, |b| b.start);
        self.live = Some(Live { workday, day, block, last, seen, left: seen, task: None, focus: None });
        Ok(())
    }

    pub fn start_day(&mut self, at: i64) -> Result<()> {
        if self.tracking()? != "yes" {
            return Err(Error::Rule("no_consent"));
        }
        if self.live.is_some() {
            return Ok(());
        }
        let day = day_of(at);
        self.conn.execute("INSERT INTO workdays (day, started) VALUES (?1, ?2)", params![day, at])?;
        self.live = Some(Live { workday: self.conn.last_insert_rowid(), day, block: None, last: at, seen: at, left: at, task: None, focus: None });
        Ok(())
    }

    /// Changes the running workday as one unit: after an error, everything is as it was before.
    fn change<T>(&mut self, run: impl FnOnce(&mut Self, &mut Live) -> Result<T>) -> Result<Option<T>> {
        let Some(before) = self.live.take() else { return Ok(None) };
        let mut live = before.clone();
        let result = (|| {
            self.conn.execute_batch("SAVEPOINT workday")?;
            let result = run(self, &mut live).and_then(|x| Ok(self.conn.execute_batch("RELEASE workday").map(|_| x)?));
            if result.is_err() {
                let _ = self.conn.execute_batch("ROLLBACK TO workday; RELEASE workday");
            }
            result
        })();
        self.live = Some(if result.is_ok() { live } else { before });
        result.map(Some)
    }

    /// A break the person chose. The task timer waits too.
    pub fn pause_day(&mut self, at: i64) -> Result<()> {
        self.change(|db, live| {
            let kind = live.block.as_ref().map(|b| b.kind);
            if kind == Some(Kind::Paused) {
                return Ok(());
            }
            db.save(live, at)?;
            live.focus = None;
            let stopped = db.stop_timer(at, at)?;
            // Someone who is away had a timer that stopped earlier. A timer paused by hand stays paused.
            live.task = stopped.or(live.task.take().filter(|_| kind == Some(Kind::Away)));
            db.begin(live, Kind::Paused, None, at, at)
        })?
        .ok_or(Error::Rule("no_workday"))
    }

    pub fn continue_day(&mut self, at: i64) -> Result<()> {
        self.change(|db, live| {
            if live.block.as_ref().is_none_or(|b| b.kind != Kind::Paused) {
                return Ok(());
            }
            db.save(live, at)?;
            live.block = None;
            (live.last, live.seen) = (at, at);
            db.start_timer(live, at)
        })?
        .ok_or(Error::Rule("no_workday"))
    }

    /// Ends the workday. Someone who presses the button is there, so an open time away ends too.
    pub fn end_day(&mut self, at: i64) -> Result<()> {
        self.change(|db, live| {
            db.save(live, at)?;
            db.pause_all(at)?;
            let end = at.max(live.last);
            db.finish(live, end, false)
        })?;
        self.live = None;
        Ok(())
    }

    /// Keeps what is only in memory. Called when the app closes.
    pub fn save_day(&mut self) -> Result<()> {
        self.change(|db, live| {
            let last = live.last;
            db.save(live, last)
        })?;
        Ok(())
    }

    /// Applies the rules to one moment. Returns true when the state of the day changed.
    pub fn look(&mut self, look: &Look) -> Result<bool> {
        let Some((changed, goes_on)) = self.change(|db, live| db.step(live, look))? else { return Ok(false) };
        if !goes_on {
            self.live = None;
        }
        Ok(changed)
    }

    /// Returns whether something changed, and whether the workday goes on.
    fn step(&mut self, live: &mut Live, look: &Look) -> Result<(bool, bool)> {
        let at = look.at;
        let limit = self.idle_limit()?;
        let gap = at - live.last;
        if gap < 0 {
            // The clock was set back: go on from here.
            let last = live.last;
            self.save(live, last)?;
            (live.last, live.seen) = (at, at);
            match live.block.as_ref().map(|b| b.kind) {
                Some(Kind::Paused) | None => {}
                Some(Kind::Active) => live.block = None,
                // "Away since 12:00" means nothing at 11:00. Whoever is still away is noticed again soon.
                Some(Kind::Away) => {
                    live.block = None;
                    self.start_timer(live, at)?;
                    return Ok((true, true));
                }
            }
            return Ok((false, true));
        }
        let silent = gap > MAX_GAP;
        let kind = |live: &Live| live.block.as_ref().map_or(Kind::Active, |b| b.kind);
        let start = |live: &Live| live.block.as_ref().map_or(live.last, |b| b.start);

        let midnight = day_end(&live.day).unwrap_or(i64::MAX);
        if at >= midnight {
            let last = live.last;
            // A timer that was started during a break counted on purpose: nothing is taken back then.
            let (end, since) = match kind(live) {
                Kind::Active if silent => (live.seen, live.seen.min(last)),
                Kind::Active => (midnight, last),
                Kind::Away | Kind::Paused => (start(live), last),
            };
            self.stop_timer(last, since)?;
            self.finish(live, end, true)?;
            return Ok((true, false));
        }
        if kind(live) == Kind::Paused {
            live.last = at;
            self.save_sometimes(live)?;
            return Ok((false, true));
        }

        let mut changed = false;
        if silent && kind(live) == Kind::Active {
            let last = live.last;
            self.leave(live, last, at)?;
            changed = true;
        }
        if !look.locked {
            let meeting = look.app.as_ref().is_some_and(|a| categories::of(&a.key) == "meetings");
            let call = look.microphone && look.idle < LONGEST_CALL || meeting && look.idle < LONGEST_SILENT_CALL;
            live.seen = if call { at } else { live.seen.max(at - look.idle.max(0)) };
        } else if kind(live) == Kind::Active {
            // Locking the computer by hand is the last input. When it locks by itself, that is long ago.
            live.seen = live.seen.max(at - look.idle.max(0));
        }
        live.last = at;
        match kind(live) {
            Kind::Active if look.locked || at - live.seen >= limit => {
                self.leave(live, at, at)?;
                changed = true;
            }
            Kind::Active => {
                changed = self.focus_step(live, look.app.as_ref(), at, gap)? || changed;
                let same = live.block.as_ref().is_some_and(|b| look.app.as_ref().is_none_or(|a| a.key == b.app));
                if same {
                    self.save_sometimes(live)?;
                } else {
                    let from = if live.block.is_some() { at } else { at - gap };
                    self.save(live, at)?;
                    self.begin(live, Kind::Active, Some(look.app.clone().unwrap_or_default()), from, at)?;
                }
            }
            _ => {
                let left = start(live);
                if at - left >= FORGOTTEN {
                    self.finish(live, left, true)?;
                    return Ok((true, false));
                }
                // The last input is only known to the second, so a little newer is still the same one.
                if !look.locked && live.seen >= live.left + 3 {
                    let back = live.seen;
                    self.save(live, back)?;
                    self.begin(live, Kind::Active, Some(look.app.clone().unwrap_or_default()), back, at)?;
                    self.start_timer(live, at)?;
                    changed = true;
                } else {
                    self.save_sometimes(live)?;
                }
            }
        }
        Ok((changed, true))
    }

    /// The person left at the last moment they were seen: what was recorded since is taken back.
    /// `counted` is how far the task timer has counted.
    fn leave(&mut self, live: &mut Live, counted: i64, at: i64) -> Result<()> {
        let since = live.seen;
        self.save(live, since)?;
        self.cut(live.workday, since)?;
        live.task = self.stop_timer(counted, since)?;
        live.left = since;
        if let Some(focus) = &mut live.focus {
            focus.rest();
        }
        if let Some(earlier) = self.absence_before(live.workday)? {
            // The mouse was only nudged: it is still the same absence.
            self.conn.execute("DELETE FROM activity_blocks WHERE workday = ?1 AND id > ?2", params![live.workday, earlier.id])?;
            live.block = Some(earlier);
            return self.save(live, at);
        }
        self.begin(live, Kind::Away, None, since, at)?;
        let id = live.block.as_ref().map(|b| b.id);
        self.conn.execute("UPDATE activity_blocks SET task = ?2 WHERE id = ?1", params![id, live.task])?;
        Ok(())
    }

    /// The absence just before now, when less than a minute of activity lies in between.
    fn absence_before(&self, workday: i64) -> Result<Option<Block>> {
        let mut query = self.conn.prepare("SELECT id, state, started, ended, counts_as IS NULL FROM activity_blocks WHERE workday = ?1 ORDER BY id DESC")?;
        let mut rows = query.query([workday])?;
        let mut active = 0;
        while let Some(r) = rows.next()? {
            let (state, start, end): (String, i64, i64) = (r.get(1)?, r.get(2)?, r.get(3)?);
            match state.as_str() {
                "active" if active + end - start < NUDGE => active += end - start,
                "away" if r.get(4)? => return Ok(Some(Block { id: r.get(0)?, kind: Kind::Away, app: String::new(), start, saved: end })),
                _ => break,
            }
        }
        Ok(None)
    }

    /// Stops the task timer and takes back what it counted after `since`.
    fn stop_timer(&mut self, counted: i64, since: i64) -> Result<Option<String>> {
        let task: Option<String> = self.conn.query_row("SELECT id FROM tasks WHERE running_since IS NOT NULL", [], |r| r.get(0)).optional()?;
        if task.is_some() {
            self.beat(counted)?;
            self.conn.execute(
                "UPDATE tasks SET spent = MAX(0, spent - ?1), running_since = NULL WHERE running_since IS NOT NULL",
                [(counted - since).max(0)],
            )?;
        }
        Ok(task)
    }

    /// Goes on with the timer that was stopped, if its task is still the current one.
    fn start_timer(&mut self, live: &mut Live, at: i64) -> Result<()> {
        match live.task.take().map(|id| self.run_timer(&id, true, at)) {
            None | Some(Ok(_)) | Some(Err(Error::Rule(_))) => Ok(()),
            Some(Err(e)) => Err(e),
        }
    }

    fn cut(&self, workday: i64, to: i64) -> Result<()> {
        self.conn.execute("DELETE FROM activity_blocks WHERE workday = ?1 AND started >= ?2", params![workday, to])?;
        self.conn.execute("UPDATE activity_blocks SET ended = ?2 WHERE workday = ?1 AND ended > ?2", params![workday, to])?;
        Ok(())
    }

    fn finish(&self, live: &mut Live, end: i64, by_itself: bool) -> Result<()> {
        self.save(live, end)?;
        self.cut(live.workday, end)?;
        self.conn.execute("UPDATE workdays SET ended = MAX(started, ?2), by_itself = ?3 WHERE id = ?1", params![live.workday, end, by_itself])?;
        Ok(())
    }

    fn begin(&self, live: &mut Live, kind: Kind, app: Option<App>, start: i64, at: i64) -> Result<()> {
        let app = app.unwrap_or_default();
        let (state, category) = match kind {
            Kind::Active => ("active", Some(self.category(&app)?)),
            Kind::Away => ("away", None),
            Kind::Paused => ("paused", None),
        };
        self.conn.execute(
            "INSERT INTO activity_blocks (workday, day, started, ended, state, app, category) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![live.workday, live.day, start, at, state, app.key, category],
        )?;
        live.block = Some(Block { id: self.conn.last_insert_rowid(), kind, app: app.key, start, saved: at });
        Ok(())
    }

    /// The person's own choice for this program, or the usual one.
    fn category(&self, app: &App) -> Result<String> {
        self.conn.execute(
            "INSERT INTO apps (app, name) VALUES (?1, ?2) ON CONFLICT(app) DO UPDATE SET name = excluded.name WHERE name <> excluded.name",
            params![app.key, app.name],
        )?;
        let own: Option<String> = self.conn.query_row("SELECT category FROM apps WHERE app = ?1", [&app.key], |r| r.get(0))?;
        Ok(own.unwrap_or_else(|| categories::of(&app.key).into()))
    }

    fn save(&self, live: &mut Live, at: i64) -> Result<()> {
        if let Some(block) = &mut live.block {
            let end = at.max(block.start);
            self.conn.execute("UPDATE activity_blocks SET ended = ?2 WHERE id = ?1", params![block.id, end])?;
            block.saved = end;
        }
        Ok(())
    }

    fn save_sometimes(&self, live: &mut Live) -> Result<()> {
        let at = live.last;
        if live.block.as_ref().is_some_and(|b| at - b.saved >= SAVE_EVERY) {
            self.save(live, at)?;
        }
        Ok(())
    }

    /// What a time away was: "break", "meeting" or "work".
    pub fn answer_away(&mut self, id: i64, what: &str) -> Result<()> {
        if !["break", "meeting", "work"].contains(&what) {
            return Err(Error::Rule("bad_setting"));
        }
        let open = self.live.as_ref().and_then(|l| l.block.as_ref()).map(|b| b.id);
        let found: Option<(i64, i64, Option<String>)> = self
            .conn
            .query_row("SELECT workday, ended - started, task FROM activity_blocks WHERE id = ?1 AND state = 'away' AND counts_as IS NULL", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let Some((workday, seconds, task)) = found.filter(|_| open != Some(id)) else { return Err(Error::Rule("not_found")) };
        let category: Option<String> = match what {
            "meeting" => Some("meetings".into()),
            // The same kind of work as before leaving.
            "work" => self
                .conn
                .query_row(
                    "SELECT category FROM activity_blocks WHERE workday = ?1 AND id < ?2 AND state = 'active' ORDER BY id DESC LIMIT 1",
                    params![workday, id],
                    |r| r.get(0),
                )
                .optional()?
                .or(Some("other".into())),
            _ => None,
        };
        self.conn.execute("UPDATE activity_blocks SET counts_as = ?2, category = ?3 WHERE id = ?1", params![id, what, category])?;
        if what == "work" {
            // The task whose timer stopped then, whatever happened to it since.
            if let Some(task) = task {
                self.conn.execute(
                    "UPDATE tasks SET spent = spent + ?2 WHERE id = ?1 AND minutes IS NOT NULL AND deleted_at IS NULL",
                    params![task, seconds],
                )?;
            }
        }
        Ok(())
    }

    pub fn day_state(&self, today: &str) -> Result<DayState> {
        let saved: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(ended - started), 0) FROM activity_blocks WHERE day = ?1 AND (state = 'active' OR counts_as IN ('meeting', 'work'))",
            [today],
            |r| r.get(0),
        )?;
        let live = self.live.as_ref();
        let block = live.and_then(|l| l.block.as_ref());
        let unsaved = block.filter(|b| b.kind == Kind::Active).map_or(0, |b| (live.unwrap().last - b.saved).max(0));
        let paused = block.filter(|b| b.kind == Kind::Paused);
        let last: Option<(i64, bool)> = self
            .conn
            .query_row("SELECT ended, by_itself FROM workdays WHERE day = ?1 AND ended IS NOT NULL ORDER BY id DESC LIMIT 1", [today], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let limit = self.idle_limit()?;
        let open = block.map_or(-1, |b| b.id);
        // Only the latest long one is asked about. Without an answer it stays a break.
        let away: Option<(i64, i64, bool)> = match live {
            Some(l) => self
                .conn
                .query_row(
                    "SELECT id, ended - started, counts_as IS NULL FROM activity_blocks WHERE workday = ?1 AND state = 'away' AND id <> ?2 AND ended - started >= ?3 ORDER BY id DESC LIMIT 1",
                    [l.workday, open, limit],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?,
            None => None,
        };
        Ok(DayState {
            tracking: self.tracking()?,
            phase: match (live, paused, last) {
                (Some(_), Some(_), _) => "paused",
                (Some(_), None, _) => "working",
                (None, _, Some(_)) => "ended",
                _ => "before",
            },
            active: saved + unsaved,
            paused_at: paused.map(|b| clock(b.start)),
            away: away
                .filter(|(_, _, unanswered)| *unanswered)
                .map(|(id, seconds, _)| Away { id, minutes: (seconds + 30) / 60 }),
            ended_by_itself: last.filter(|(_, by_itself)| *by_itself && live.is_none()).map(|(end, _)| clock(end)),
            focus: self.focus_state(),
        })
    }

    /// Old activity goes away by itself.
    pub fn forget_old(&self, today: &str) -> Result<()> {
        if let Ok(day) = today.parse::<NaiveDate>() {
            let first = (day - Duration::days(KEEP_DAYS)).to_string();
            // Its blocks go with it.
            self.conn.execute("DELETE FROM workdays WHERE day < ?1 AND ended IS NOT NULL", [first])?;
            // And the names of programs, except where the person chose something for them.
            self.conn.execute(
                "DELETE FROM apps WHERE category IS NULL AND distracting IS NULL AND app NOT IN (SELECT app FROM activity_blocks)",
                [],
            )?;
        }
        Ok(())
    }

    /// Deletes everything recorded, and ends the workday. Tasks stay.
    pub fn forget_all(&mut self, at: i64) -> Result<()> {
        self.end_day(at)?;
        // The space is written over, so nothing can be read back from the file.
        self.conn.execute_batch("PRAGMA secure_delete = ON; BEGIN; DELETE FROM activity_blocks; DELETE FROM workdays; DELETE FROM apps; COMMIT; PRAGMA secure_delete = OFF; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
}

#[cfg(windows)]
pub use reader::{bring_back, Reader};

/// Asks Windows for the signals.
#[cfg(windows)]
mod reader {
    use super::{App, Look};
    use std::collections::HashMap;
    use windows::core::{BOOL, HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::Media::Audio::{
        eCapture, AudioSessionStateActive, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::System::RemoteDesktop::{
        WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
    };
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE};

    /// The microphone is looked at only when nobody has typed for this long: usually never.
    const QUIET: i64 = 60;
    const MICROPHONE_EVERY: i64 = 10;

    /// Use it on one thread only.
    #[derive(Default)]
    pub struct Reader {
        /// The names of programs, by their path.
        names: HashMap<String, App>,
        microphone: (i64, bool),
        /// The window that was in front at the last look.
        pub window: isize,
        ready: bool,
    }

    impl Reader {
        pub fn look(&mut self, at: i64) -> Look {
            let idle = idle();
            if idle < QUIET {
                self.microphone = (0, false);
            } else if !(0..MICROPHONE_EVERY).contains(&(at - self.microphone.0)) {
                if !self.ready {
                    self.ready = true;
                    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                }
                self.microphone = (at, microphone_in_use().unwrap_or(false));
            }
            Look { at, app: self.front(), idle, locked: locked(), microphone: self.microphone.1 }
        }

        fn front(&mut self) -> Option<App> {
            let window = unsafe { GetForegroundWindow() };
            if window.is_invalid() {
                return None;
            }
            self.window = window.0 as isize;
            let mut path = path_of(process_of(window))?;
            // Apps from the Microsoft Store are shown inside a window of Windows itself.
            if key_of(&path) == "applicationframehost" {
                let mut inner = (process_of(window), 0u32);
                unsafe { _ = EnumChildWindows(Some(window), Some(other_process), LPARAM(&mut inner as *mut _ as isize)) };
                path = path_of(inner.1)?;
            }
            if self.names.len() > 500 {
                self.names.clear();
            }
            Some(self.names.entry(path).or_insert_with_key(|path| {
                let key = key_of(path);
                App { name: description(path).unwrap_or_else(|| key.clone()), key }
            }).clone())
        }
    }

    /// Brings a window back to the front, for a person who just pressed "Back".
    pub fn bring_back(window: isize) {
        let window = HWND(window as _);
        unsafe {
            if IsWindow(Some(window)).as_bool() {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindow(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
            }
        }
    }

    unsafe extern "system" fn other_process(window: HWND, found: LPARAM) -> BOOL {
        let found = &mut *(found.0 as *mut (u32, u32));
        let process = process_of(window);
        if process != found.0 {
            found.1 = process;
        }
        (found.1 == 0).into()
    }

    fn process_of(window: HWND) -> u32 {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        process
    }

    fn path_of(process: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
            let (mut text, mut length) = ([0u16; 1024], 1024);
            let read = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut length);
            let _ = CloseHandle(handle);
            read.ok().map(|_| String::from_utf16_lossy(&text[..length as usize]))
        }
    }

    fn key_of(path: &str) -> String {
        std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
    }

    /// The name the program gives itself, such as "Google Chrome".
    fn description(path: &str) -> Option<String> {
        unsafe {
            let path = HSTRING::from(path);
            let size = GetFileVersionInfoSizeW(&path, None);
            if size == 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            GetFileVersionInfoW(&path, None, size, data.as_mut_ptr() as _).ok()?;
            let ask = |what: &str| {
                let (mut found, mut length) = (std::ptr::null_mut(), 0u32);
                (VerQueryValueW(data.as_ptr() as _, &HSTRING::from(what), &mut found, &mut length).as_bool() && length > 0 && !found.is_null())
                    .then_some((found as *const u16, length as usize))
            };
            let (language, length) = ask("\\VarFileInfo\\Translation")?;
            if length < 4 {
                return None;
            }
            let (text, length) = ask(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", *language, *language.add(1)))?;
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
            let name: String = name.split('\0').next()?.chars().filter(|c| !c.is_control()).take(60).collect();
            Some(name.trim().to_owned()).filter(|n| !n.is_empty())
        }
    }

    fn idle() -> i64 {
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe {
            if !GetLastInputInfo(&mut last).as_bool() {
                return 0;
            }
            // Both start again at zero after 49 days.
            (GetTickCount().wrapping_sub(last.dwTime) as i32).max(0) as i64 / 1000
        }
    }

    fn locked() -> bool {
        unsafe {
            let (mut data, mut size) = (PWSTR::null(), 0);
            if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut data, &mut size).is_err() || data.is_null() {
                return false;
            }
            let info = &*(data.0 as *const WTSINFOEXW);
            let locked = size as usize >= std::mem::size_of::<WTSINFOEXW>()
                && info.Level == 1
                && info.Data.WTSInfoExLevel1.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK;
            WTSFreeMemory(data.0 as _);
            locked
        }
    }

    /// True while any program listens to a microphone. It asks who has one open, and hears nothing.
    fn microphone_in_use() -> windows::core::Result<bool> {
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let devices = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let Ok(manager) = devices.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
                for j in 0..sessions.GetCount()? {
                    if sessions.GetSession(j)?.GetState()? == AudioSessionStateActive {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Opens the default microphone for a moment and never takes the sound, so nothing is recorded:
        /// cargo test -- --ignored signals
        #[test]
        #[ignore = "opens the microphone for a moment"]
        fn signals_from_the_real_computer() {
            use windows::Win32::Media::Audio::*;
            let mut reader = Reader::default();
            let look = reader.look(1000);
            println!("{look:?}");
            assert!(!look.locked && look.idle >= 0);
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                println!("before: {:?}", microphone_in_use());
                assert!(!microphone_in_use().unwrap(), "another program uses the microphone now");
                let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
                let client: IAudioClient = devices.GetDefaultAudioEndpoint(eCapture, eConsole).unwrap().Activate(CLSCTX_ALL, None).unwrap();
                let format = client.GetMixFormat().unwrap();
                client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, format, None).unwrap();
                client.Start().unwrap();
                std::thread::sleep(std::time::Duration::from_millis(700));
                let during = microphone_in_use();
                client.Stop().unwrap();
                drop(client);
                assert!(during.unwrap(), "an open microphone is seen");
                std::thread::sleep(std::time::Duration::from_millis(700));
                assert!(!microphone_in_use().unwrap(), "and it is seen that it was closed");
            }
            let start = std::time::Instant::now();
            for i in 0..100 {
                reader.look(2000 + i);
            }
            println!("one look takes {:?}", start.elapsed() / 100);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::NewTask;

    /// 09:00 local time on a day without a clock change.
    fn nine() -> i64 {
        Local.with_ymd_and_hms(2026, 12, 30, 9, 0, 0).unwrap().timestamp()
    }
    const TODAY: &str = "2026-12-30";
    const MIN: i64 = 60;

    fn db() -> Db {
        let db = Db::in_memory();
        db.set_setting("tracking", "yes").unwrap();
        db
    }

    fn app(key: &str) -> Option<App> {
        Some(App { key: key.into(), name: key.to_uppercase() })
    }

    /// Looks every 2 seconds from `from` up to `to`, with the last input at `input` (or always just now).
    fn run(db: &mut Db, from: i64, to: i64, key: &str, input: Option<i64>, with: impl Fn(&mut Look)) {
        let mut at = from + 2;
        while at <= to {
            let mut look = Look { at, app: app(key), idle: input.map_or(0, |i| at - i), ..Default::default() };
            with(&mut look);
            db.look(&look).unwrap();
            // As the app does.
            if (at - from) % 20 == 0 {
                db.beat(at).unwrap();
            }
            at += 2;
        }
    }
    fn work(db: &mut Db, from: i64, to: i64, key: &str) {
        run(db, from, to, key, None, |_| {});
    }

    /// State, app, start and end in minutes after nine, as in the database.
    fn blocks(db: &mut Db) -> Vec<(String, String, f64, f64)> {
        db.save_day().unwrap();
        let nine = nine();
        let mut query = db.conn.prepare("SELECT state, app, started, ended FROM activity_blocks ORDER BY id").unwrap();
        let rows = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))).unwrap();
        rows.map(|r| r.unwrap()).map(|(s, a, b, e): (String, String, i64, i64)| (s, a, (b - nine) as f64 / 60.0, (e - nine) as f64 / 60.0)).collect()
    }
    fn b(state: &str, app: &str, start: f64, end: f64) -> (String, String, f64, f64) {
        (state.into(), app.into(), start, end)
    }
    fn timed(db: &mut Db, minutes: i64, at: i64) -> String {
        let task = db.add(NewTask { title: "Offer".into(), note: String::new(), day: TODAY.into(), time: None, repeat: None, minutes: Some(minutes) }).unwrap();
        db.set_status(&task.id, "doing", at).unwrap();
        task.id
    }
    fn refused<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
        match result {
            Err(Error::Rule(code)) => code,
            other => panic!("expected a rule error, got {other:?}"),
        }
    }

    #[test]
    fn nothing_is_recorded_without_consent_before_start_or_after_the_end() {
        let mut db = Db::in_memory();
        let t = nine();
        assert_eq!(db.day_state(TODAY).unwrap().tracking, "ask");
        assert_eq!(refused(db.start_day(t)), "no_consent");
        work(&mut db, t, t + 10 * MIN, "code");
        db.set_setting("tracking", "yes").unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        assert!(!db.recording());
        assert_eq!(blocks(&mut db), []);
        assert_eq!(db.day_state(TODAY).unwrap().phase, "before");
        db.start_day(t).unwrap();
        assert!(db.recording());
        work(&mut db, t, t + 10 * MIN, "code");
        db.end_day(t + 10 * MIN).unwrap();
        work(&mut db, t + 10 * MIN, t + 20 * MIN, "chrome");
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.0)]);
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.phase, state.active, state.ended_by_itself), ("ended", 600, None));
    }

    #[test]
    fn programs_are_told_apart_and_moments_without_one_are_ignored() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        run(&mut db, t + 10 * MIN, t + 10 * MIN + 4, "", None, |l| l.app = None);
        work(&mut db, t + 10 * MIN + 4, t + 15 * MIN, "chrome");
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.1), b("active", "chrome", 10.1, 15.0)]);
        let kept: Vec<String> = db.conn.prepare("SELECT category FROM activity_blocks ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(kept, ["coding", "browsing"]);
        assert_eq!(db.day_state(TODAY).unwrap().active, 900);
    }

    #[test]
    fn a_half_hour_with_many_switches_is_right_to_the_minute() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        // The switches fall between two looks.
        let (mut real, mut change) = ([0i64; 3], t);
        let mut at = t;
        let lengths = [7, 41, 3, 90, 13, 200, 5, 65, 31, 11];
        let mut n = 0;
        while change < t + 30 * MIN {
            let end = (change + lengths[n % 10]).min(t + 30 * MIN);
            real[n % 3] += end - change;
            while at + 2 <= end {
                at += 2;
                db.look(&Look { at, app: app(["code", "chrome", "figma"][n % 3]), ..Default::default() }).unwrap();
            }
            (change, n) = (end, n + 1);
        }
        db.end_day(t + 30 * MIN).unwrap();
        for (i, key) in ["code", "chrome", "figma"].iter().enumerate() {
            let found: i64 = db.conn.query_row("SELECT SUM(ended - started) FROM activity_blocks WHERE app = ?1", [key], |r| r.get(0)).unwrap();
            assert!((found - real[i]).abs() <= 20, "{key}: {found} instead of {}", real[i]);
        }
    }

    #[test]
    fn five_quiet_minutes_are_away_from_the_last_input() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        // Another window comes to the front by itself while nobody is there.
        run(&mut db, t + 10 * MIN, t + 12 * MIN, "code", Some(t + 10 * MIN), |_| {});
        run(&mut db, t + 12 * MIN, t + 15 * MIN - 2, "chrome", Some(t + 10 * MIN), |_| {});
        assert_eq!(db.day_state(TODAY).unwrap().active, 15 * MIN - 2, "not away yet");
        run(&mut db, t + 15 * MIN - 2, t + 28 * MIN, "chrome", Some(t + 10 * MIN), |_| {});
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.0), b("away", "", 10.0, 28.0)]);
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.active, state.away), (600, None), "asked only after coming back");
        let paused = db.get(&task).unwrap();
        assert_eq!((paused.spent, paused.running_since), (600, None));

        work(&mut db, t + 28 * MIN, t + 30 * MIN, "code");
        let state = db.day_state(TODAY).unwrap();
        assert_eq!(state.away.as_ref().unwrap().minutes, 18);
        assert_eq!(state.active, 12 * MIN - 2);
        assert!(db.get(&task).unwrap().running_since.is_some(), "the timer goes on");
        // Counting it as work gives it back to the day and to the task.
        db.answer_away(state.away.unwrap().id, "work").unwrap();
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.active, state.away), (30 * MIN, None));
        assert!((db.get(&task).unwrap().spent - 30 * MIN).abs() <= 2);
    }

    #[test]
    fn breaks_and_meetings_are_told_apart_and_answered_once() {
        for (what, active) in [("break", 12 * MIN), ("meeting", 30 * MIN)] {
            let (mut db, t) = (db(), nine());
            db.start_day(t).unwrap();
            work(&mut db, t, t + 10 * MIN, "code");
            run(&mut db, t + 10 * MIN, t + 28 * MIN, "code", Some(t + 10 * MIN), |_| {});
            work(&mut db, t + 28 * MIN, t + 30 * MIN, "code");
            let id = db.day_state(TODAY).unwrap().away.unwrap().id;
            assert_eq!(refused(db.answer_away(id, "nap")), "bad_setting");
            db.answer_away(id, what).unwrap();
            assert!((db.day_state(TODAY).unwrap().active - active).abs() <= 2, "{what}");
            assert_eq!(refused(db.answer_away(id, "work")), "not_found");
        }
    }

    #[test]
    fn a_call_without_typing_is_not_away() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        run(&mut db, t, t + 50 * MIN, "chrome", Some(t), |l| l.microphone = true);
        assert_eq!(db.day_state(TODAY).unwrap().active, 50 * MIN);
        // The call ends and nobody comes back: away from the end of the call, not from the last key.
        run(&mut db, t + 50 * MIN, t + 60 * MIN, "chrome", Some(t), |_| {});
        assert_eq!(blocks(&mut db), [b("active", "chrome", 0.0, 50.0), b("away", "", 50.0, 60.0)]);

        let mut db = self::db();
        db.start_day(t).unwrap();
        run(&mut db, t, t + 40 * MIN, "zoom", Some(t), |_| {});
        assert_eq!(db.day_state(TODAY).unwrap().active, 40 * MIN);
        run(&mut db, t + 40 * MIN, t + 100 * MIN, "zoom", Some(t), |_| {});
        assert_eq!(db.day_state(TODAY).unwrap().active, 60 * MIN - 2, "left open after the call");
    }

    #[test]
    fn a_locked_computer_is_away_at_once() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        // Typing the password is not work, and neither is a call without anybody at the desk.
        run(&mut db, t + 10 * MIN, t + 11 * MIN, "lockapp", None, |l| (l.locked, l.microphone) = (true, true));
        assert_eq!(db.day_state(TODAY).unwrap().active, 602, "up to the key that locked it");
        work(&mut db, t + 11 * MIN, t + 12 * MIN, "code");
        assert_eq!(blocks(&mut db)[1], b("away", "", 10.0 + 2.0 / 60.0, 11.0 + 2.0 / 60.0));
        assert_eq!(db.day_state(TODAY).unwrap().away, None, "one minute is not worth a question");
    }

    #[test]
    fn sleep_counts_as_away_and_a_forced_stop_loses_half_a_minute_at_most() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        db.look(&Look { at: t + 40 * MIN, app: app("code"), ..Default::default() }).unwrap();
        assert_eq!(blocks(&mut db)[..2], [b("active", "code", 0.0, 10.0), b("away", "", 10.0, 40.0)]);
        assert_eq!(db.day_state(TODAY).unwrap().away.unwrap().minutes, 30);
        assert_eq!(db.get(&task).unwrap().spent, 600);

        // The app is stopped by force: only what is in the database is left.
        work(&mut db, t + 40 * MIN, t + 50 * MIN + 28, "code");
        db.live = None;
        db.resume_day().unwrap();
        let kept = db.day_state(TODAY).unwrap();
        assert_eq!(kept.phase, "working");
        assert!((20 * MIN - 2..=20 * MIN + 28).contains(&kept.active), "{}", kept.active);
        // Back within a minute: as if nothing happened.
        work(&mut db, t + 50 * MIN + 28, t + 51 * MIN, "code");
        assert!((21 * MIN - db.day_state(TODAY).unwrap().active).abs() <= 2);
    }

    #[test]
    fn a_forgotten_workday_ends_at_the_last_activity() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        run(&mut db, t + 10 * MIN, t + 131 * MIN, "code", Some(t + 10 * MIN), |_| {});
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.phase, state.active, state.ended_by_itself.as_deref()), ("ended", 600, Some("09:10")));
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.0)]);
        // It can be started again the same day, and both parts count.
        db.start_day(t + 200 * MIN).unwrap();
        work(&mut db, t + 200 * MIN, t + 205 * MIN, "code");
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.phase, state.active, state.ended_by_itself), ("working", 15 * MIN, None));
        // Asleep overnight: found the next morning.
        db.look(&Look { at: t + 24 * 60 * MIN, app: app("code"), ..Default::default() }).unwrap();
        assert_eq!(db.day_state(TODAY).unwrap().ended_by_itself.as_deref(), Some("12:25"));
        assert!(!db.recording());
    }

    #[test]
    fn midnight_ends_the_workday() {
        let (mut db, t) = (db(), nine() + 14 * 3600 + 50 * MIN);
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 20 * MIN, "code");
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.phase, state.active, state.ended_by_itself.as_deref()), ("ended", 10 * MIN, Some("00:00")));
        assert_eq!(db.get(&task).unwrap().running_since, None);
        assert!((db.get(&task).unwrap().spent - 10 * MIN).abs() <= 2);
        assert_eq!(db.day_state("2026-12-31").unwrap().phase, "before");
    }

    #[test]
    fn a_pause_records_nothing_and_stops_the_timer() {
        let (mut db, t) = (db(), nine());
        assert_eq!(refused(db.pause_day(t)), "no_workday");
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        db.pause_day(t + 10 * MIN).unwrap();
        db.pause_day(t + 10 * MIN).unwrap();
        assert!(!db.recording(), "Windows is not asked during a pause");
        work(&mut db, t + 10 * MIN, t + 180 * MIN, "chrome");
        let state = db.day_state(TODAY).unwrap();
        assert_eq!((state.phase, state.active, state.paused_at.as_deref()), ("paused", 600, Some("09:10")));
        assert_eq!(db.get(&task).unwrap().spent, 600);
        db.continue_day(t + 180 * MIN).unwrap();
        db.continue_day(t + 180 * MIN).unwrap();
        work(&mut db, t + 180 * MIN, t + 185 * MIN, "code");
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.0), b("paused", "", 10.0, 180.0), b("active", "code", 180.0, 185.0)]);
        assert_eq!(db.day_state(TODAY).unwrap().away, None);
        assert_eq!(db.get(&task).unwrap().spent, 15 * MIN, "the timer goes on");
    }

    #[test]
    fn the_quiet_time_can_be_chosen_and_the_clock_can_go_back() {
        let (mut db, t) = (db(), nine());
        db.set_setting("idle_minutes", "2").unwrap();
        db.start_day(t).unwrap();
        run(&mut db, t, t + 3 * MIN, "code", Some(t), |_| {});
        assert_eq!(db.day_state(TODAY).unwrap().active, 0);
        work(&mut db, t + 3 * MIN, t + 13 * MIN, "code");
        db.look(&Look { at: t + 5 * MIN, app: app("code"), ..Default::default() }).unwrap();
        work(&mut db, t + 5 * MIN, t + 6 * MIN, "code");
        assert!((db.day_state(TODAY).unwrap().active - 11 * MIN).abs() <= 2);
    }

    /// Away from `from` to `to`: no input at all.
    fn away(db: &mut Db, from: i64, to: i64) {
        run(db, from, to, "code", Some(from), |_| {});
    }

    #[test]
    fn a_short_second_absence_does_not_hide_the_long_one() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        away(&mut db, t + 10 * MIN, t + 50 * MIN);
        work(&mut db, t + 50 * MIN, t + 55 * MIN, "code");
        run(&mut db, t + 55 * MIN, t + 56 * MIN, "lockapp", Some(t + 55 * MIN), |l| l.locked = true);
        work(&mut db, t + 56 * MIN, t + 59 * MIN, "code");
        assert_eq!(db.day_state(TODAY).unwrap().away.unwrap().minutes, 40);
        // Another long one replaces it: only one question at a time, and none comes back later.
        away(&mut db, t + 59 * MIN, t + 69 * MIN);
        work(&mut db, t + 69 * MIN, t + 70 * MIN, "code");
        let last = db.day_state(TODAY).unwrap().away.unwrap();
        assert_eq!(last.minutes, 10);
        db.answer_away(last.id, "break").unwrap();
        assert_eq!(db.day_state(TODAY).unwrap().away, None);
    }

    #[test]
    fn a_nudged_mouse_does_not_split_an_absence() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        away(&mut db, t + 10 * MIN, t + 95 * MIN);
        // Ten seconds of moving, and then nothing again.
        work(&mut db, t + 95 * MIN, t + 95 * MIN + 10, "code");
        away(&mut db, t + 95 * MIN + 10, t + 110 * MIN);
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 10.0), b("away", "", 10.0, 110.0)]);
        work(&mut db, t + 110 * MIN, t + 113 * MIN, "code");
        let state = db.day_state(TODAY).unwrap();
        assert_eq!(state.away.unwrap().minutes, 100);
        assert!((db.get(&task).unwrap().spent - 13 * MIN).abs() <= 12, "{}", db.get(&task).unwrap().spent);
        // The two hours of a forgotten workday are not started again either.
        away(&mut db, t + 113 * MIN, t + 200 * MIN);
        work(&mut db, t + 200 * MIN, t + 200 * MIN + 4, "code");
        away(&mut db, t + 200 * MIN + 4, t + 234 * MIN);
        assert_eq!(db.day_state(TODAY).unwrap().ended_by_itself.as_deref(), Some("10:53"));
    }

    #[test]
    fn counted_work_goes_to_the_task_of_that_time() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let first = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        away(&mut db, t + 10 * MIN, t + 30 * MIN);
        work(&mut db, t + 30 * MIN, t + 31 * MIN, "code");
        let second = timed(&mut db, 60, t + 31 * MIN);
        db.set_status(&first, "done", t + 31 * MIN).unwrap();
        db.pause_day(t + 32 * MIN).unwrap();
        db.continue_day(t + 40 * MIN).unwrap();
        let id = db.day_state(TODAY).unwrap().away.unwrap().id;
        db.answer_away(id, "work").unwrap();
        assert!((db.get(&first).unwrap().spent - 31 * MIN).abs() <= 2, "{}", db.get(&first).unwrap().spent);
        assert!(db.get(&second).unwrap().spent <= MIN, "{}", db.get(&second).unwrap().spent);
    }

    #[test]
    fn a_timer_paused_by_hand_stays_paused_after_a_break() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        away(&mut db, t + 10 * MIN, t + 20 * MIN);
        work(&mut db, t + 20 * MIN, t + 21 * MIN, "code");
        db.run_timer(&task, false, t + 21 * MIN).unwrap();
        db.pause_day(t + 22 * MIN).unwrap();
        db.continue_day(t + 30 * MIN).unwrap();
        assert_eq!(db.get(&task).unwrap().running_since, None);
        // A break that starts while away still remembers the timer.
        db.run_timer(&task, true, t + 30 * MIN).unwrap();
        work(&mut db, t + 30 * MIN, t + 31 * MIN, "code");
        away(&mut db, t + 31 * MIN, t + 40 * MIN);
        db.pause_day(t + 40 * MIN).unwrap();
        db.continue_day(t + 41 * MIN).unwrap();
        assert!(db.get(&task).unwrap().running_since.is_some());
    }

    #[test]
    fn locking_the_computer_is_the_last_input() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        // Four minutes of reading, then Windows + L.
        run(&mut db, t, t + 4 * MIN, "code", Some(t), |_| {});
        run(&mut db, t + 4 * MIN, t + 5 * MIN, "lockapp", Some(t + 4 * MIN), |l| l.locked = true);
        assert_eq!(blocks(&mut db), [b("active", "code", 0.0, 4.0), b("away", "", 4.0, 5.0)]);
        // The computer locks by itself: nobody pressed anything.
        let mut db = self::db();
        db.start_day(t).unwrap();
        run(&mut db, t, t + 5 * MIN - 10, "code", Some(t), |_| {});
        run(&mut db, t + 5 * MIN - 10, t + 6 * MIN, "lockapp", Some(t), |l| l.locked = true);
        assert_eq!(db.day_state(TODAY).unwrap().active, 0);
    }

    #[test]
    fn a_timer_used_during_a_break_keeps_its_time_at_midnight() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        db.pause_day(t + 10 * MIN).unwrap();
        let late = t + 14 * 3600 + 50 * MIN;
        db.look(&Look { at: late, ..Default::default() }).unwrap();
        db.run_timer(&task, true, late).unwrap();
        work(&mut db, late, late + 12 * MIN, "code");
        let task = db.get(&task).unwrap();
        assert!((task.spent - 20 * MIN).abs() <= 2 && task.running_since.is_none(), "{task:?}");
    }

    #[test]
    fn a_storage_error_leaves_everything_as_it_was() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        db.conn.execute_batch("CREATE TEMP TRIGGER full1 BEFORE UPDATE ON workdays BEGIN SELECT RAISE(ABORT, 'full'); END; CREATE TEMP TRIGGER full2 BEFORE INSERT ON activity_blocks BEGIN SELECT RAISE(ABORT, 'full'); END;").unwrap();
        assert!(db.end_day(t + 10 * MIN).is_err());
        assert_eq!(db.day_state(TODAY).unwrap().phase, "working");
        assert!(db.get(&task).unwrap().running_since.is_some());
        assert!(db.look(&Look { at: t + 10 * MIN + 2, locked: true, ..Default::default() }).is_err());
        assert!(db.get(&task).unwrap().running_since.is_some());
        db.conn.execute_batch("DROP TRIGGER full1; DROP TRIGGER full2;").unwrap();
        db.look(&Look { at: t + 10 * MIN + 4, locked: true, ..Default::default() }).unwrap();
        work(&mut db, t + 10 * MIN + 10, t + 11 * MIN, "code");
        assert!(db.get(&task).unwrap().running_since.is_some(), "the timer goes on after coming back");
        db.end_day(t + 11 * MIN).unwrap();
        db.start_day(t + 12 * MIN).unwrap();
    }

    #[test]
    fn a_clock_set_back_while_away_does_not_keep_the_person_away() {
        let (mut db, t) = (db(), nine() + 3 * 3600);
        db.start_day(t).unwrap();
        let task = timed(&mut db, 60, t);
        work(&mut db, t, t + 10 * MIN, "code");
        away(&mut db, t + 10 * MIN, t + 20 * MIN);
        let back = t - 40 * MIN;
        db.look(&Look { at: back, app: app("code"), idle: 600, ..Default::default() }).unwrap();
        work(&mut db, back, back + 10 * MIN, "code");
        assert!((db.day_state(TODAY).unwrap().active - 20 * MIN).abs() <= 4);
        assert!(db.get(&task).unwrap().running_since.is_some());
    }

    #[test]
    fn names_of_programs_go_away_with_their_activity() {
        let (mut db, t) = (db(), nine());
        db.start_day(t).unwrap();
        let t2 = t + 5 * MIN;
        work(&mut db, t, t2, "code");
        work(&mut db, t2, t2 + 5 * MIN, "chrome");
        db.set_category("chrome", "design", TODAY).unwrap();
        db.end_day(t2 + 5 * MIN).unwrap();
        db.forget_old("2027-03-31").unwrap();
        let left: Vec<String> = db.conn.prepare("SELECT app FROM apps").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        assert_eq!(left, ["chrome"], "only what the person chose stays");
    }

    #[test]
    fn old_activity_and_everything_on_request_is_deleted_but_never_a_task() {
        let (mut db, t) = (db(), nine());
        timed(&mut db, 10, t);
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        db.end_day(t + 10 * MIN).unwrap();
        db.forget_old("2027-03-30").unwrap();
        assert_eq!(blocks(&mut db).len(), 1, "90 days are kept");
        db.forget_old("2027-03-31").unwrap();
        assert_eq!(blocks(&mut db).len(), 0);
        db.start_day(t).unwrap();
        work(&mut db, t, t + 10 * MIN, "code");
        db.forget_all(t + 10 * MIN).unwrap();
        assert_eq!((blocks(&mut db).len(), db.day_state(TODAY).unwrap().phase), (0, "before"));
        let names: i64 = db.conn.query_row("SELECT COUNT(*) FROM apps", [], |r| r.get(0)).unwrap();
        assert_eq!((names, db.list(TODAY, TODAY).unwrap().len()), (0, 1));
    }
}
