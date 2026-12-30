//! What a day looked like, which kind of work each program is, and the focus session.

use crate::activity::{clock, App, Kind, Live};
use crate::categories::{self, CATEGORIES};
use crate::db::{Db, Error, Result};
use chrono::{Local, TimeZone, Timelike};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;

/// The strip shows the main activity of each 5 minutes. Finer pieces would only be noise.
const PIECE: i64 = 300;
/// Below this, the 5 minutes stay empty.
const LEAST: i64 = 60;
/// So long in a distracting app before the question, and between two questions.
const DISTRACTED: i64 = 3 * 60;
const ASK_AGAIN: i64 = 10 * 60;
/// Parts of Windows that are in front for a moment, such as the taskbar and the start menu.
const SHELL: [&str; 9] = ["explorer", "searchapp", "searchhost", "searchui", "startmenuexperiencehost", "shellexperiencehost", "lockapp", "textinputhost", "applicationframehost"];
/// The app itself: looking at the tasks is neither a distraction nor a return to work.
const OWN: &str = "team-day";

#[derive(Debug, Serialize, PartialEq)]
pub struct Piece {
    /// Minutes since midnight.
    pub start: i64,
    pub end: i64,
    pub category: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct AppTotal {
    /// Empty for time away that was counted as a meeting or as work.
    pub app: String,
    pub name: String,
    pub seconds: i64,
    pub distracting: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Total {
    pub category: String,
    pub seconds: i64,
    pub apps: Vec<AppTotal>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct DayLog {
    pub pieces: Vec<Piece>,
    pub totals: Vec<Total>,
    pub note: String,
}

/// A stretch of time on one task, during which distracting apps are pointed out.
#[derive(Debug, Clone)]
pub struct Focus {
    task: String,
    until: i64,
    /// Seconds in distracting apps, without a break.
    distracted: i64,
    asked: Option<i64>,
    /// Key and name of the app the question is about, while it is open.
    asking: Option<App>,
    /// Apps that turned out to be for work.
    allowed: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct FocusState {
    pub task: String,
    /// As "HH:MM".
    pub until: String,
    /// The app the person is asked about.
    pub asking: Option<String>,
}

/// The main category of each 5 minutes, with equal neighbours put together.
fn pieces(blocks: &[(i64, i64, String)]) -> Vec<Piece> {
    let mut parts: BTreeMap<i64, [i64; CATEGORIES.len()]> = BTreeMap::new();
    for (start, end, category) in blocks {
        let Some(c) = CATEGORIES.iter().position(|x| x == category) else { continue };
        let mut at = *start;
        while at < *end {
            let part = at.div_euclid(PIECE);
            let to = ((part + 1) * PIECE).min(*end);
            parts.entry(part).or_default()[c] += to - at;
            at = to;
        }
    }
    let mut found: Vec<Piece> = Vec::new();
    for (part, seconds) in parts {
        if seconds.iter().sum::<i64>() < LEAST {
            continue;
        }
        let most = *seconds.iter().max().unwrap();
        let category = CATEGORIES[seconds.iter().position(|s| *s == most).unwrap()];
        let Some(start) = Local.timestamp_opt(part * PIECE, 0).earliest().map(|t| (t.hour() * 60 + t.minute()) as i64) else { continue };
        let end = start + PIECE / 60;
        match found.last_mut() {
            Some(last) if last.end == start && last.category == category => last.end = end,
            _ => found.push(Piece { start, end, category: category.into() }),
        }
    }
    found
}

impl Db {
    pub fn day_log(&self, day: &str) -> Result<DayLog> {
        let live = self.live.as_ref();
        // The last seconds of the open block are only in memory.
        let open = live.and_then(|l| l.block.as_ref().filter(|b| b.kind == Kind::Active).map(|b| (b.id, l.last)));
        let mut query = self.conn.prepare(
            "SELECT b.id, b.started, b.ended, b.category, b.app, COALESCE(a.name, b.app)
             FROM activity_blocks b LEFT JOIN apps a ON a.app = b.app
             WHERE b.day = ?1 AND (b.state = 'active' OR b.counts_as IN ('meeting', 'work')) ORDER BY b.started, b.id",
        )?;
        let rows = query.query_map([day], |r| {
            let (id, end): (i64, i64) = (r.get(0)?, r.get(2)?);
            let end = open.filter(|(o, _)| *o == id).map_or(end, |(_, last)| end.max(last));
            let category: Option<String> = r.get(3)?;
            Ok((r.get::<_, i64>(1)?, end, category.unwrap_or_else(|| "other".into()), r.get::<_, String>(4)?, r.get::<_, String>(5)?))
        })?;
        let (mut blocks, mut totals): (Vec<(i64, i64, String)>, Vec<Total>) = (vec![], vec![]);
        for row in rows {
            let (start, end, category, app, name) = row?;
            let seconds = end - start;
            let at = totals.iter().position(|t| t.category == category).unwrap_or_else(|| {
                totals.push(Total { category: category.clone(), seconds: 0, apps: vec![] });
                totals.len() - 1
            });
            let total = &mut totals[at];
            total.seconds += seconds;
            match total.apps.iter_mut().find(|a| a.app == app) {
                Some(a) => a.seconds += seconds,
                None => {
                    let distracting = !app.is_empty() && self.distracts(&app)?;
                    total.apps.push(AppTotal { app, name, seconds, distracting });
                }
            }
            blocks.push((start, end, category));
        }
        totals.sort_by_key(|t| -t.seconds);
        for total in &mut totals {
            total.apps.sort_by_key(|a| -a.seconds);
        }
        let note = self.conn.query_row("SELECT note FROM day_notes WHERE day = ?1", [day], |r| r.get(0)).optional()?.unwrap_or_default();
        Ok(DayLog { pieces: pieces(&blocks), totals, note })
    }

    /// Changes the category of a program for today and later. Earlier days stay as they were.
    pub fn set_category(&mut self, app: &str, category: &str, today: &str) -> Result<()> {
        if !CATEGORIES.contains(&category) {
            return Err(Error::Rule("bad_setting"));
        }
        if self.conn.execute("UPDATE apps SET category = ?2 WHERE app = ?1", params![app, category])? == 0 {
            return Err(Error::Rule("not_found"));
        }
        self.conn.execute("UPDATE activity_blocks SET category = ?2 WHERE app = ?1 AND state = 'active' AND day >= ?3", params![app, category, today])?;
        Ok(())
    }

    pub fn set_distracting(&mut self, app: &str, yes: bool) -> Result<()> {
        match self.conn.execute("UPDATE apps SET distracting = ?2 WHERE app = ?1", params![app, yes])? {
            0 => Err(Error::Rule("not_found")),
            _ => Ok(()),
        }
    }

    /// One line about the day, in the person's own words. An empty one is removed.
    pub fn set_note(&mut self, day: &str, note: &str) -> Result<()> {
        if day.parse::<chrono::NaiveDate>().is_err() {
            return Err(Error::Rule("bad_day"));
        }
        let note: String = note.trim().chars().take(500).collect();
        if note.is_empty() {
            self.conn.execute("DELETE FROM day_notes WHERE day = ?1", [day])?;
        } else {
            self.conn.execute("INSERT OR REPLACE INTO day_notes (day, note) VALUES (?1, ?2)", params![day, note])?;
        }
        Ok(())
    }

    fn distracts(&self, app: &str) -> Result<bool> {
        let own: Option<Option<bool>> = self.conn.query_row("SELECT distracting FROM apps WHERE app = ?1", [app], |r| r.get(0)).optional()?;
        if let Some(own) = own.flatten() {
            return Ok(own);
        }
        let browser = categories::of(app) == "browsing" && self.setting("focus_browsers")?.as_deref() == Some("1");
        Ok(browser || categories::distracting(app))
    }

    /// Starts a focus session on a task, for some minutes or for what is left of its own length.
    pub fn start_focus(&mut self, id: &str, minutes: Option<i64>, at: i64) -> Result<()> {
        if !self.recording() {
            return Err(Error::Rule("no_workday"));
        }
        let task = self.get(id)?;
        let seconds = match (minutes, task.minutes) {
            (Some(m), _) if (1..=600).contains(&m) => m * 60,
            (Some(_), _) => return Err(Error::Rule("bad_minutes")),
            (None, Some(m)) if m * 60 > task.spent => m * 60 - task.spent,
            _ => return Err(Error::Rule("no_length")),
        };
        if task.status != "doing" {
            self.set_status(id, "doing", at)?;
        }
        if task.minutes.is_none() {
            self.set_minutes(id, Some(((task.spent + seconds) / 60).clamp(1, 600)), at)?;
        } else if task.minutes.is_some_and(|m| m * 60 > task.spent) {
            self.run_timer(id, true, at)?;
        }
        if let Some(live) = &mut self.live {
            live.focus = Some(Focus { task: id.into(), until: at + seconds, distracted: 0, asked: None, asking: None, allowed: vec![] });
        }
        Ok(())
    }

    pub fn end_focus(&mut self) {
        if let Some(live) = &mut self.live {
            live.focus = None;
        }
    }

    /// The answer to "Back to your task?". An app that is for work is not asked about again.
    pub fn answer_focus(&mut self, for_work: bool) {
        if let Some(focus) = self.live.as_mut().and_then(|l| l.focus.as_mut()) {
            if let Some(app) = focus.asking.take().filter(|_| for_work) {
                focus.allowed.push(app.key);
            }
            focus.distracted = 0;
        }
    }

    pub fn focus_state(&self) -> Option<FocusState> {
        let focus = self.live.as_ref()?.focus.as_ref()?;
        Some(FocusState { task: focus.task.clone(), until: clock(focus.until), asking: focus.asking.as_ref().map(|a| a.name.clone()) })
    }

    /// True when this app is where "Back" should lead.
    pub fn is_work(&self, app: &str) -> bool {
        self.live.as_ref().and_then(|l| l.focus.as_ref()).is_some_and(|f| {
            app != OWN && !SHELL.contains(&app) && (f.allowed.iter().any(|a| a == app) || matches!(self.distracts(app), Ok(false)))
        })
    }

    /// One moment of a focus session. Returns true when something to show changed.
    pub(crate) fn focus_step(&self, live: &mut Live, app: Option<&App>, at: i64, gap: i64) -> Result<bool> {
        let Some(focus) = &mut live.focus else { return Ok(false) };
        let current: bool = self
            .conn
            .query_row("SELECT 1 FROM tasks WHERE id = ?1 AND status = 'doing' AND deleted_at IS NULL", [&focus.task], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if at >= focus.until || !current {
            live.focus = None;
            return Ok(true);
        }
        let Some(app) = app.filter(|a| a.key != OWN) else { return Ok(false) };
        if focus.allowed.contains(&app.key) || !self.distracts(&app.key)? {
            focus.distracted = 0;
            return Ok(focus.asking.take().is_some());
        }
        focus.distracted += gap;
        if focus.distracted < DISTRACTED || focus.asking.is_some() || focus.asked.is_some_and(|last| at - last < ASK_AGAIN) {
            return Ok(false);
        }
        focus.asked = Some(at);
        focus.asking = Some(app.clone());
        Ok(true)
    }
}

impl Focus {
    /// Nobody is there to be asked.
    pub(crate) fn rest(&mut self) {
        self.asking = None;
        self.distracted = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::Look;
    use crate::db::NewTask;

    const TODAY: &str = "2026-12-30";
    const MIN: i64 = 60;
    fn nine() -> i64 {
        Local.with_ymd_and_hms(2026, 12, 30, 9, 0, 0).unwrap().timestamp()
    }
    fn db() -> Db {
        let mut db = Db::in_memory();
        db.set_setting("tracking", "yes").unwrap();
        db.start_day(nine()).unwrap();
        db
    }
    fn work(db: &mut Db, from: i64, minutes: i64, key: &str) -> i64 {
        let to = from + minutes * MIN;
        for at in (from + 2..=to).step_by(2) {
            db.look(&Look { at, app: Some(App { key: key.into(), name: key.to_uppercase() }), ..Default::default() }).unwrap();
        }
        to
    }
    fn task(db: &mut Db, minutes: Option<i64>) -> String {
        db.add(NewTask { title: "Offer".into(), note: String::new(), day: TODAY.into(), time: None, repeat: None, minutes }).unwrap().id
    }
    fn refused<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
        match result {
            Err(Error::Rule(code)) => code,
            other => panic!("expected a rule error, got {other:?}"),
        }
    }
    fn piece(start: i64, end: i64, category: &str) -> Piece {
        Piece { start, end, category: category.into() }
    }

    #[test]
    fn the_strip_shows_the_main_activity_of_every_five_minutes() {
        let t = nine();
        let b = |from: i64, to: i64, c: &str| (t + from, t + to, c.to_string());
        assert_eq!(pieces(&[]), []);
        // A look at the browser does not break the coding.
        assert_eq!(pieces(&[b(0, 400, "coding"), b(400, 460, "browsing"), b(460, 900, "coding")]), [piece(540, 555, "coding")]);
        // Less than a minute stays empty, and so does a break.
        assert_eq!(pieces(&[b(0, 330, "design"), b(1200, 1500, "meetings")]), [piece(540, 545, "design"), piece(560, 565, "meetings")]);
    }

    #[test]
    fn totals_name_every_app_and_add_up() {
        let mut db = db();
        let t = work(&mut db, nine(), 20, "code");
        let t = work(&mut db, t, 5, "chrome");
        let t = work(&mut db, t, 10, "cursor");
        let log = db.day_log(TODAY).unwrap();
        assert_eq!(log.totals.iter().map(|t| t.category.as_str()).collect::<Vec<_>>(), ["coding", "browsing"]);
        assert_eq!(log.totals[0].apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["CODE", "CURSOR"]);
        // The same number as in the sidebar, with the seconds that are only in memory.
        assert_eq!(log.totals.iter().map(|t| t.seconds).sum::<i64>(), db.day_state(TODAY).unwrap().active);
        assert_eq!(log.pieces, [piece(540, 560, "coding"), piece(560, 565, "browsing"), piece(565, 575, "coding")]);
        // A meeting away from the computer is part of the day.
        for at in (t + 2..=t + 30 * MIN).step_by(2) {
            db.look(&Look { at, app: None, idle: at - t, ..Default::default() }).unwrap();
        }
        work(&mut db, t + 30 * MIN, 5, "code");
        let id = db.day_state(TODAY).unwrap().away.unwrap().id;
        db.answer_away(id, "meeting").unwrap();
        let log = db.day_log(TODAY).unwrap();
        assert_eq!(log.pieces[3], piece(575, 605, "meetings"));
        assert_eq!(log.totals[1].apps[0].app, "");
    }

    #[test]
    fn a_category_changes_today_and_later_but_not_the_past() {
        let mut db = db();
        let t = work(&mut db, nine(), 10, "chrome");
        db.end_day(t).unwrap();
        db.conn.execute("INSERT INTO workdays (id, day, started, ended) VALUES (90, '2026-12-29', 1, 2)", []).unwrap();
        db.conn.execute("INSERT INTO activity_blocks (workday, day, started, ended, state, app, category) VALUES (90, '2026-12-29', 1, 99, 'active', 'chrome', 'browsing')", []).unwrap();
        db.set_category("chrome", "design", TODAY).unwrap();
        assert_eq!(db.day_log(TODAY).unwrap().totals[0].category, "design");
        assert_eq!(db.day_log("2026-12-29").unwrap().totals[0].category, "browsing");
        db.start_day(t + 60).unwrap();
        work(&mut db, t + 60, 5, "chrome");
        assert_eq!(db.day_log(TODAY).unwrap().totals.len(), 1);
        assert_eq!(refused(db.set_category("chrome", "games", TODAY)), "bad_setting");
        assert_eq!(refused(db.set_category("unknown", "design", TODAY)), "not_found");
    }

    #[test]
    fn a_focus_session_asks_quietly_and_rarely() {
        let mut db = db();
        let id = task(&mut db, None);
        db.start_focus(&id, Some(50), nine()).unwrap();
        let asking = |db: &Db| db.focus_state().and_then(|f| f.asking);
        assert_eq!(db.focus_state().unwrap().until, "09:50");
        assert_eq!(db.get(&id).unwrap().minutes, Some(50), "a task without a length gets one");
        let t = work(&mut db, nine(), 5, "code");
        let t = work(&mut db, t, 2, "steam");
        // Two minutes, then work again: no question.
        let t = work(&mut db, t, 1, "code");
        let t = work(&mut db, t, 2, "steam");
        assert_eq!(asking(&db), None);
        let t = work(&mut db, t, 1, "steam");
        assert_eq!(asking(&db).as_deref(), Some("STEAM"));
        // Going back answers it. The next one comes 10 minutes later at the earliest.
        let t = work(&mut db, t, 1, "code");
        assert_eq!(asking(&db), None);
        let t = work(&mut db, t, 8, "steam");
        assert_eq!(asking(&db), None);
        let t = work(&mut db, t, 2, "steam");
        assert!(asking(&db).is_some());
        // Looking at the sidebar keeps the question; "for work" ends it for this app.
        let t = work(&mut db, t, 1, "team-day");
        assert!(asking(&db).is_some());
        db.answer_focus(true);
        assert!(db.is_work("steam") && !db.is_work("discord") && !db.is_work("team-day"));
        assert!(db.is_work("code") && !db.is_work("explorer") && !db.is_work("searchapp"), "the taskbar and the start menu are no place to go back to");
        let t = work(&mut db, t, 15, "steam");
        assert_eq!(asking(&db), None);
        work(&mut db, t, 13, "code");
        assert_eq!(db.focus_state(), None, "it ends by itself");
    }

    #[test]
    fn browsers_and_other_apps_distract_only_when_chosen() {
        let mut db = db();
        let id = task(&mut db, Some(120));
        db.start_focus(&id, None, nine()).unwrap();
        assert_eq!(db.focus_state().unwrap().until, "11:00");
        let t = work(&mut db, nine(), 10, "chrome");
        assert_eq!(db.focus_state().unwrap().asking, None);
        db.set_setting("focus_browsers", "1").unwrap();
        let t = work(&mut db, t, 4, "chrome");
        assert!(db.focus_state().unwrap().asking.is_some());
        assert!(db.day_log(TODAY).unwrap().totals[0].apps[0].distracting, "the page about the day says the same");
        db.answer_focus(false);
        db.set_distracting("chrome", false).unwrap();
        let t = work(&mut db, t, 15, "chrome");
        assert_eq!(db.focus_state().unwrap().asking, None, "the choice for one app wins");
        work(&mut db, t, 1, "code");
        db.set_distracting("code", true).unwrap();
        work(&mut db, t + MIN, 4, "code");
        assert!(db.focus_state().unwrap().asking.is_some());
        assert_eq!(refused(db.set_distracting("unknown", true)), "not_found");
    }

    #[test]
    fn a_focus_session_needs_a_workday_and_ends_with_its_task() {
        let mut db = db();
        let (id, other) = (task(&mut db, None), task(&mut db, None));
        assert_eq!(refused(db.start_focus(&id, None, nine())), "no_length");
        assert_eq!(refused(db.start_focus(&id, Some(0), nine())), "bad_minutes");
        db.start_focus(&id, Some(25), nine()).unwrap();
        let t = work(&mut db, nine(), 1, "code");
        db.set_status(&other, "doing", t).unwrap();
        let t = work(&mut db, t, 1, "code");
        assert_eq!(db.focus_state(), None);
        db.start_focus(&id, Some(25), t).unwrap();
        db.end_focus();
        assert_eq!(db.focus_state(), None);
        db.start_focus(&id, Some(25), t).unwrap();
        db.pause_day(t).unwrap();
        assert_eq!(db.focus_state(), None);
        assert_eq!(refused(db.start_focus(&id, Some(25), t)), "no_workday");
    }

    #[test]
    fn a_note_belongs_to_its_day() {
        let mut db = db();
        db.set_note(TODAY, "  Long call, good offer. ").unwrap();
        assert_eq!(db.day_log(TODAY).unwrap().note, "Long call, good offer.");
        assert_eq!(db.day_log("2026-12-29").unwrap().note, "");
        db.set_note(TODAY, " ").unwrap();
        assert_eq!(db.day_log(TODAY).unwrap().note, "");
        assert_eq!(refused(db.set_note("tomorrow", "x")), "bad_day");
    }
}
