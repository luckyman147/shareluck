-- A database as version 0.1.0 made it.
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
INSERT INTO tasks (id, title, note, day, status, sort, created_at, updated_at) VALUES ('a', 'Old one', '', '2026-12-29', 'doing', 1, 'x', 'x');
INSERT INTO repeats (id, title, note, rule, start_day) VALUES ('r', 'Old daily', '', 'daily', '2026-12-30');
INSERT INTO settings VALUES ('language', 'fr');
