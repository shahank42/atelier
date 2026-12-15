import { RoomId } from "@atelier/protocol"
import { Effect, Schema } from "effect"
import { SqlClient } from "effect/sql"

export const roomsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`
    CREATE TABLE rooms (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      lifecycle TEXT NOT NULL,
      created_at INTEGER NOT NULL
    )
  `
})

export const roomPurposeMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`ALTER TABLE rooms ADD COLUMN purpose TEXT NOT NULL DEFAULT ''`
})

export const roomPinnedMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`ALTER TABLE rooms ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0`
})

export const RoomRow = Schema.Struct({
  id: RoomId,
  name: Schema.String,
  purpose: Schema.String,
  lifecycle: Schema.String,
  pinned: Schema.Int,
  createdAt: Schema.Int
})
export type RoomRow = typeof RoomRow.Type
