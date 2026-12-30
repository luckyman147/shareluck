-- A database as version 0.3.0 made it, during a workday.
CREATE TABLE repeats (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT NOT NULL, time TEXT,
  rule TEXT NOT NULL CHECK (rule IN ('daily','weekdays','weekly')),
  start_day TEXT NOT NULL, end_day TEXT, minutes INTEGER);
CREATE TABLE tasks (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, note TEXT NOT NULL,
  day TEXT NOT NULL, time TEXT,
  status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','doing','done')),
  sort REAL NOT NULL,
  repeat_id TEXT REFERENCES repeats(id), repeat_day TEXT,
  carried_from TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, minutes INTEGER, spent INTEGER NOT NULL DEFAULT 0, running_since INTEGER, main_day TEXT);
CREATE INDEX tasks_by_day ON tasks(day) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX one_doing ON tasks(status) WHERE status = 'doing' AND deleted_at IS NULL;
CREATE UNIQUE INDEX one_copy_per_day ON tasks(repeat_id, repeat_day) WHERE repeat_id IS NOT NULL;
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE suggestions (
                   id TEXT PRIMARY KEY, day TEXT NOT NULL, title TEXT NOT NULL, why TEXT NOT NULL,
                   minutes INTEGER, source TEXT NOT NULL,
                   state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting','added','no')),
                   created_at TEXT NOT NULL);
CREATE INDEX suggestions_by_day ON suggestions(day);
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
INSERT INTO tasks (id, title, note, day, status, sort, created_at, updated_at, minutes, spent, main_day) VALUES ('a', 'Main one', '', '2026-12-29', 'doing', 1, 'x', 'x', 25, 600, '2026-12-29');
INSERT INTO settings VALUES ('tracking', 'yes');
INSERT INTO workdays (id, day, started) VALUES (1, '2026-12-29', 1000);
INSERT INTO activity_blocks (id, workday, day, started, ended, state, app, category) VALUES (1, 1, '2026-12-29', 1000, 1600, 'active', 'code', 'coding'), (2, 1, '2026-12-29', 1600, 2200, 'away', '', NULL), (3, 1, '2026-12-29', 2200, 2300, 'active', 'code', 'coding');
INSERT INTO apps (app, name) VALUES ('code', 'Visual Studio Code');
