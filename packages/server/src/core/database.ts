import { SqliteClient, SqliteMigrator } from "@effect/sql-sqlite-bun"
import { Config, type Effect, Layer } from "effect"
import type { SqlClient, SqlError } from "effect/sql"

export const databaseLayer = (migrations: Record<string, Effect.Effect<void, SqlError.SqlError, SqlClient.SqlClient>>) =>
  SqliteMigrator.layer({ loader: SqliteMigrator.fromRecord(migrations) }).pipe(
    Layer.provideMerge(
      SqliteClient.layerConfig({ filename: Config.String("ATELIER_DB").pipe(Config.withDefault("atelier.db")) })
    )
  )
