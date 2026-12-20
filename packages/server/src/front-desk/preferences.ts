import { Effect, Schema } from "effect"
import { SqlClient } from "effect/sql"

/** How the person likes to be talked to. A fixed set of choices, so nothing they said is stored. */
export const Style = Schema.Struct({
  length: Schema.optionalKey(Schema.Literals(["short", "detailed"])),
  humor: Schema.optionalKey(Schema.Literals(["playful", "none"])),
  directness: Schema.optionalKey(Schema.Literals(["direct", "gentle"]))
})
export type Style = typeof Style.Type

const wording = {
  short: "Keep replies short.",
  detailed: "They like detail: give the fuller answer.",
  playful: "They enjoy some humour.",
  none: "No jokes.",
  direct: "Be blunt: give your pick and the reason.",
  gentle: "Be gentle: suggest rather than tell."
}

export const describeStyle = (style: Style) => {
  const lines = Object.values(style).map((choice) => wording[choice])
  return lines.length ? `This person has asked for: ${lines.join(" ")} A newer request in the conversation wins.` : ""
}

// One database is one person (see read-room.ts), so these rows are theirs alone.
export const preferencesMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`CREATE TABLE preferences (trait TEXT PRIMARY KEY, choice TEXT NOT NULL)`
})

export const readStyle = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql<{ trait: string; choice: string }>`SELECT trait, choice FROM preferences ORDER BY trait`
  return yield* Schema.decodeUnknownEffect(Style)(Object.fromEntries(rows.map((row) => [row.trait, row.choice])))
}).pipe(Effect.orDie)

/** Clears first when asked to forget, then saves each given trait over its old value. */
export const rememberStyle = Effect.fn("Preferences.remember")(function*(
  { forget, ...style }: Style & { readonly forget?: boolean }
) {
  const sql = yield* SqlClient.SqlClient
  yield* sql.withTransaction(Effect.gen(function*() {
    if (forget) yield* sql`DELETE FROM preferences`
    for (const [trait, choice] of Object.entries(style)) {
      yield* sql`INSERT INTO preferences (trait, choice) VALUES (${trait}, ${choice})
        ON CONFLICT (trait) DO UPDATE SET choice = excluded.choice`
    }
  }))
}, Effect.orDie)
