import { SqliteClient, SqliteMigrator } from "@effect/sql-sqlite-bun"
import { Config, Effect, Layer } from "effect"
import { SqlClient, type SqlError } from "effect/sql"

export const databaseLayer = (migrations: Record<string, Effect.Effect<void, SqlError.SqlError, SqlClient.SqlClient>>) =>
  SqliteMigrator.layer({ loader: SqliteMigrator.fromRecord(migrations) }).pipe(
    Layer.provideMerge(
      Layer.effectDiscard(Effect.gen(function*() {
        const sql = yield* SqlClient.SqlClient
        yield* sql`PRAGMA foreign_keys = ON`
      })).pipe(Layer.provideMerge(SqliteClient.layerConfig({ filename: Config.String("ATELIER_DB").pipe(Config.withDefault("atelier.db")) })))
    )
  )
