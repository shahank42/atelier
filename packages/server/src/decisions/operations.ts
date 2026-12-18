import { Clock, Effect } from "effect"
import { SqlClient } from "effect/sql"
import { publishTask } from "./decisions.ts"

type Outcome = "succeeded" | "failed" | "unknown"
export interface ExternalService {
  dispatch(id: string): Effect.Effect<Outcome, Error>
  lookup(id: string): Effect.Effect<Outcome, Error>
}

// A missing receipt never authorizes a second dispatch, including after a crash.
export const runOperation = Effect.fn("Operations.run")(function*(
  taskId: string, revision: number, service: ExternalService
) {
  const sql = yield* SqlClient.SqlClient
  const now = yield* Clock.currentTimeMillis
  const [claimed] = yield* sql<{ id: string }>`INSERT INTO operations(id,task_id,revision,state)
    SELECT ${crypto.randomUUID()},t.id,t.revision,'dispatched' FROM subagents t
    JOIN decisions d ON t.id=d.task_id AND d.revision=t.revision
    WHERE t.id=${taskId} AND t.revision=${revision} AND t.status='needs_input'
      AND d.state='confirmed' AND (d.deadline IS NULL OR d.deadline>${now})
    ON CONFLICT(task_id,revision) DO NOTHING RETURNING id`.pipe(Effect.orDie)
  const [record] = yield* sql<{ id: string; state: Outcome | "dispatched" }>`
    SELECT id,state FROM operations WHERE task_id=${taskId} AND revision=${revision}`.pipe(Effect.orDie)
  if (!record) return "unavailable"
  if (record.state === "succeeded" || record.state === "failed") return record.state
  const check = (call: Effect.Effect<Outcome, Error>) => call.pipe(
    Effect.timeout("10 seconds"), Effect.orElseSucceed(() => "unknown" as const)
  )
  let outcome: Outcome = claimed ? yield* check(service.dispatch(record.id)) : "unknown"
  // A timeout can follow a successful dispatch. Only retry the receipt lookup.
  for (const delay of [0, 250, 1000]) {
    if (outcome !== "unknown") break
    if (delay) yield* Effect.sleep(delay)
    outcome = yield* check(service.lookup(record.id))
  }
  const status = outcome === "succeeded" ? "done" : outcome
  const summary = outcome === "unknown" ? "Waiting for confirmation. Please check before trying again."
    : outcome === "succeeded" ? "Confirmed" : "Could not complete this request."
  const current = yield* sql.withTransaction(Effect.gen(function*() {
    yield* sql`UPDATE operations SET state=${outcome} WHERE id=${record.id} AND state IN ('dispatched','unknown')`
    const [row] = yield* sql<{ state: Outcome }>`SELECT state FROM operations WHERE id=${record.id}`
    if (row?.state === outcome) {
      yield* sql`UPDATE subagents SET status=${status},summary=${summary},updated_at=${yield* Clock.currentTimeMillis}
        WHERE id=${taskId} AND revision=${revision} AND status IN ('needs_input','unknown')`
    }
    return row?.state
  })).pipe(Effect.orDie)
  yield* publishTask(taskId)
  return current
})
