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
