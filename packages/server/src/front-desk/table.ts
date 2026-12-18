import { decodeLifecycle } from "../rooms/lifecycle.ts"
import { Effect } from "effect"
import { SqlClient } from "effect/sql"

export const messagesMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`
    CREATE TABLE messages (
      id TEXT PRIMARY KEY,
      room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
      author TEXT NOT NULL CHECK (author IN ('you', 'front_desk')),
      body TEXT NOT NULL,
      created_at INTEGER NOT NULL
    )
  `
  yield* sql`CREATE INDEX messages_by_room ON messages(room_id, created_at)`
})

export const repliesMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`ALTER TABLE messages ADD COLUMN links TEXT NOT NULL DEFAULT '{}'`
  yield* sql`CREATE UNIQUE INDEX submissions ON messages(room_id, json_extract(links, '$.requestId')) WHERE author = 'you'`
  yield* sql`CREATE TABLE pending_replies (
    id TEXT PRIMARY KEY,
    room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    prompt_id TEXT UNIQUE REFERENCES messages(id) ON DELETE CASCADE
  )`
  yield* sql`CREATE INDEX pending_by_room ON pending_replies(room_id)`
  // Legacy working rooms had one unanswered message or an onboarding greeting.
  for (const room of yield* sql<{ id: string; lifecycle: string }>`SELECT id, lifecycle FROM rooms`) {
    if ((yield* decodeLifecycle(room.lifecycle)).status === "working") {
      yield* sql`INSERT INTO pending_replies VALUES (${crypto.randomUUID()}, ${room.id},
        (SELECT id FROM messages WHERE room_id = ${room.id} AND author = 'you' ORDER BY rowid DESC LIMIT 1))`
    }
  }
})
