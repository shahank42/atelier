import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer } from "effect"
import { SqlClient } from "effect/sql"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { initialLifecycle, advance, LifecycleEvent } from "../src/rooms/lifecycle.ts"

test("upgrade preserves old conversations and queues legacy unfinished work only once", async () => {
  const dir = mkdtempSync(join(tmpdir(), "atelier-upgrade-"))
  const provider = ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: join(dir, "test.db") }))
  const legacy = Object.fromEntries(Object.entries(migrations).filter(([name]) => name <= "0007_subagents"))
  try {
    await Effect.runPromise(Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      const working = yield* advance((yield* initialLifecycle).encoded, LifecycleEvent.Send())
      if (working._tag === "None") return yield* Effect.die("Invalid initial transition")
      yield* sql`INSERT INTO rooms(id,name,lifecycle,created_at) VALUES('r','Meals',${working.value.encoded},0)`
      yield* sql`INSERT INTO messages VALUES('m','r','you','My plan',1)`
      yield* sql`INSERT INTO subagents VALUES('a','r','Meal','Plan','Menu','done','Ready','Oats',1,2)`
    }).pipe(Effect.provide(databaseLayer(legacy).pipe(Layer.provide(provider)))))
    for (let boot = 0; boot < 2; boot++) {
      await Effect.runPromise(Effect.gen(function*() {
        const sql = yield* SqlClient.SqlClient
        expect(yield* sql`SELECT id,body,links FROM messages`).toEqual([{ id:"m",body:"My plan",links:"{}" }])
        expect(yield* sql`SELECT id,output,revision FROM subagents`).toEqual([{ id:"a",output:"Oats",revision:1 }])
        expect(yield* sql`SELECT prompt_id FROM pending_replies`).toEqual([{ prompt_id:"m" }])
      }).pipe(Effect.provide(databaseLayer(migrations).pipe(Layer.provide(provider)))))
    }
  } finally {
    rmSync(dir,{ recursive:true, force:true })
  }
})
