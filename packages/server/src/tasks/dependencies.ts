import type { Subagent } from "@atelier/protocol"
import { Clock, Effect } from "effect"
import { SqlClient } from "effect/sql"
import { publishTask } from "../decisions/decisions.ts"

export const dependencyMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`CREATE TABLE task_waits (
    task_id TEXT PRIMARY KEY REFERENCES subagents(id) ON DELETE CASCADE,
    dependency TEXT NOT NULL REFERENCES subagents(id), CHECK(task_id<>dependency)
  )`
  yield* sql`CREATE TRIGGER clear_task_wait AFTER UPDATE OF status ON subagents
    WHEN OLD.status='blocked' AND NEW.status<>'blocked' BEGIN
      DELETE FROM task_waits WHERE task_id=OLD.id;
    END`
})

// Check reachability and add the edge under the same write transaction.
export const waitFor = Effect.fn("Tasks.waitFor")(function*(task: Subagent, dependency: Subagent) {
  const sql = yield* SqlClient.SqlClient
  const blocked = yield* sql.withTransaction(Effect.gen(function*() {
    const now = yield* Clock.currentTimeMillis
    const changed = yield* sql`WITH RECURSIVE upstream(id) AS (
      SELECT ${dependency.id} UNION SELECT dependency FROM task_waits JOIN upstream ON task_id=upstream.id
    ) UPDATE subagents SET status='blocked',summary='Waiting for another task',updated_at=${now}
      WHERE id=${task.id} AND revision=${task.revision ?? 1} AND status IN ('pending','working')
      AND id NOT IN (SELECT id FROM upstream)
      AND EXISTS (SELECT 1 FROM subagents WHERE id=${dependency.id}
        AND revision=${dependency.revision ?? 1} AND status IN ('pending','working','blocked','needs_input'))
      RETURNING id`
    if (!changed.length) return false
    yield* sql`INSERT INTO task_waits VALUES(${task.id},${dependency.id})`
    return true
  })).pipe(Effect.orDie)
  if (blocked) yield* publishTask(task.id)
  return blocked
})

export const releaseWaits = Effect.fn("Tasks.releaseWaits")(function*() {
  const sql = yield* SqlClient.SqlClient
  const now = yield* Clock.currentTimeMillis
  const changed = yield* sql<{ id: string }>`UPDATE subagents SET status='pending',summary='Ready to resume',updated_at=${now}
    WHERE status='blocked' AND id IN (SELECT w.task_id FROM task_waits w JOIN subagents d ON w.dependency=d.id
      WHERE d.status IN ('done','failed','cancelled')) RETURNING id`.pipe(Effect.orDie)
  for (const { id } of changed) yield* publishTask(id)
  return changed
})
