import { Effect, Schema } from "effect"
import { SqlClient } from "effect/sql"

// One row at most: the node this server is linked as.
export const cloudLinkMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`
    CREATE TABLE cloud_link (
      id INTEGER PRIMARY KEY CHECK (id = 1),
      cloud_url TEXT NOT NULL,
      node_id TEXT NOT NULL,
      node_secret TEXT NOT NULL,
      name TEXT NOT NULL
    )
  `
})

export const SavedLink = Schema.Struct({
  cloudUrl: Schema.String,
  nodeId: Schema.String,
  nodeSecret: Schema.String,
  name: Schema.String
})
