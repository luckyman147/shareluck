-- A database as version 0.2.0 made it.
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
                   created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT, minutes INTEGER, spent INTEGER NOT NULL DEFAULT 0, running_since INTEGER);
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
PRAGMA user_version = 2;
INSERT INTO tasks (id, title, note, day, status, sort, created_at, updated_at, minutes, spent) VALUES ('a', 'Timed one', 'With a note', '2026-12-29', 'doing', 1, 'x', 'x', 25, 600);
INSERT INTO tasks (id, title, note, day, status, sort, created_at, updated_at) VALUES ('b', 'Done one', '', '2026-12-29', 'done', 2, 'x', 'x');
INSERT INTO settings VALUES ('pin', 'space');
