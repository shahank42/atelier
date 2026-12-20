import { Effect } from "effect"
import { SqlClient } from "effect/sql"

export const aiSettingsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`
    CREATE TABLE ai_settings (
      id INTEGER PRIMARY KEY CHECK (id = 1),
      api_key TEXT NOT NULL DEFAULT '',
      model TEXT NOT NULL,
      updated_at INTEGER NOT NULL
    )
  `
})

export const subagentsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`
    CREATE TABLE subagents (
      id TEXT PRIMARY KEY,
      room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
      name TEXT NOT NULL,
      role TEXT NOT NULL,
      task TEXT NOT NULL,
      status TEXT NOT NULL CHECK (status IN ('working', 'done', 'failed')),
      summary TEXT NOT NULL DEFAULT '',
      output TEXT NOT NULL DEFAULT '',
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL
    )
  `
  yield* sql`CREATE INDEX subagents_by_room ON subagents(room_id, created_at)`
})

export const tasksMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`ALTER TABLE subagents RENAME TO legacy_subagents`
  yield* sql`CREATE TABLE subagents (
    id TEXT PRIMARY KEY,
    room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    name TEXT NOT NULL, role TEXT NOT NULL, task TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending','working','blocked','needs_input','done','failed','cancelled','unknown')),
    summary TEXT NOT NULL DEFAULT '', output TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1, source_id TEXT
  )`
  yield* sql`INSERT INTO subagents SELECT *, 1, NULL FROM legacy_subagents`
  yield* sql`DROP TABLE legacy_subagents`
  yield* sql`CREATE INDEX subagents_by_room ON subagents(room_id, created_at)`
  yield* sql`CREATE TABLE task_revisions (
    task_id TEXT NOT NULL REFERENCES subagents(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL, snapshot TEXT NOT NULL, PRIMARY KEY(task_id,revision)
  )`
  yield* sql`CREATE TRIGGER save_task_revision BEFORE UPDATE OF revision ON subagents
    WHEN new.revision > old.revision BEGIN
      INSERT INTO task_revisions VALUES(old.id,old.revision,json_object('task',old.task,'summary',old.summary,'output',old.output,'sourceId',old.source_id,'status',old.status));
    END`
})

export const aiRequestsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`CREATE TABLE ai_requests (
    id INTEGER PRIMARY KEY,
    request TEXT NOT NULL, response TEXT NOT NULL,
    status INTEGER, error TEXT,
    created_at INTEGER NOT NULL, duration_ms INTEGER NOT NULL
  )`
})
