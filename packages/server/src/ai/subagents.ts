import { RoomId, type RoomNotFound, Subagent, SubagentId, type SubagentStatus } from "@atelier/protocol"
import { Clock, Context, Effect, Layer, Option, Schema } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { Rooms } from "../rooms/rooms.ts"

export const Accepted = Schema.Struct({
  jobs: Schema.Array(Schema.Struct({ id: SubagentId, revision: Schema.Int })),
  reads: Schema.Array(Schema.Struct({ id: Schema.String, revision: Schema.Int, question: Schema.optionalKey(Schema.String) }))
})

export type Assignment = ({ name: string; role: string } | { previous: Subagent; retry?: boolean }) & {
  task: string
  outcome?: string
  constraints?: string
  evidence?: string
  sources?: readonly Subagent[]
}

export class Subagents extends Context.Service<Subagents, {
  list(roomId: RoomId): Effect.Effect<ReadonlyArray<Subagent>, RoomNotFound>
  accept(roomId: RoomId, sourceId: string, assignments: readonly Assignment[], reads?: typeof Accepted.Type["reads"]): Effect.Effect<readonly Option.Option<Subagent>[]>
  spawn(roomId: RoomId, name: string, role: string, task: string, sourceId?: string): Effect.Effect<Subagent>
  revise(task: Subagent, instruction: string, sourceId: string): Effect.Effect<Option.Option<Subagent>>
  start(task: Subagent): Effect.Effect<Option.Option<Subagent>>
  finish(id: SubagentId, status: Extract<SubagentStatus, "done" | "failed" | "needs_input">, summary: string, output: string, revision?: number): Effect.Effect<Option.Option<Subagent>>
}>()("atelier/Subagents") {
  static readonly layer = Layer.effect(
    Subagents,
    Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      const rooms = yield* Rooms
      const bus = yield* EventBus

      const byRoom = SqlSchema.findAll({
        Request: RoomId,
        Result: Subagent,
        execute: (roomId) =>
          sql`SELECT id, room_id AS roomId, name, role, task, status, summary, output,
                     CASE WHEN EXISTS (SELECT 1 FROM decisions d WHERE d.task_id=subagents.id AND d.revision=subagents.revision AND d.state='open') THEN 'approval' END AS inputKind,
                     revision, source_id AS sourceId, created_at AS createdAt, updated_at AS updatedAt
              FROM subagents WHERE room_id = ${roomId} ORDER BY created_at DESC, rowid DESC`
      })

      const byId = SqlSchema.findOneOption({
        Request: SubagentId,
        Result: Subagent,
        execute: (id) =>
          sql`SELECT id, room_id AS roomId, name, role, task, status, summary, output,
                     CASE WHEN EXISTS (SELECT 1 FROM decisions d WHERE d.task_id=subagents.id AND d.revision=subagents.revision AND d.state='open') THEN 'approval' END AS inputKind,
                     revision, source_id AS sourceId, created_at AS createdAt, updated_at AS updatedAt
              FROM subagents WHERE id = ${id}`
      })

      // Recover any subagents that were mid-flight when the server last stopped.
      const bootedAt = yield* Clock.currentTimeMillis
      yield* sql`
        UPDATE subagents
        SET status = 'failed',
            summary = 'Interrupted when Atelier restarted. Please review before retrying.',
            updated_at = ${bootedAt}
        WHERE status IN ('pending','working') AND source_id IS NULL
      `.pipe(Effect.orDie)
      yield* sql`
        UPDATE subagents SET status='pending',summary='Ready to resume'
        WHERE status='working' AND source_id IS NOT NULL
          AND NOT EXISTS (SELECT 1 FROM operations WHERE task_id=subagents.id)
      `.pipe(Effect.orDie)

      const insert = Effect.fn("Subagents.insert")(function*(
        roomId: RoomId,
        name: string,
        role: string,
        task: string,
        sourceId?: string
      ) {
        const now = yield* Clock.currentTimeMillis
        const subagent = new Subagent({
          id: SubagentId.make(crypto.randomUUID()),
          roomId,
          name: name.trim() || "Helper",
          role: role.trim() || "Assistant",
          task: task.trim(),
          status: sourceId ? "pending" : "working",
          revision: 1,
          sourceId: sourceId ?? null,
          summary: sourceId ? "Waiting to start" : "Working on it…",
          output: "",
          createdAt: now,
          updatedAt: now
        })
        yield* sql`
          INSERT INTO subagents (id, room_id, name, role, task, status, summary, output, created_at, updated_at, source_id)
          VALUES (${subagent.id}, ${subagent.roomId}, ${subagent.name}, ${subagent.role}, ${subagent.task},
                  ${subagent.status}, ${subagent.summary}, ${subagent.output}, ${subagent.createdAt}, ${subagent.updatedAt}, ${sourceId ?? null})
        `.pipe(Effect.orDie)
        return subagent
      })

      const publish = Effect.fn("Subagents.publish")(function*(id: SubagentId) {
        const updated = yield* byId(id).pipe(Effect.orDie)
        if (Option.isSome(updated)) {
          yield* bus.publish({ _tag: "SubagentUpdated", subagent: updated.value })
        }
        return updated
      })

      const reviseRow = Effect.fn("Subagents.reviseRow")(function*(task: Subagent, instruction: string, sourceId: string) {
        const now = yield* Clock.currentTimeMillis
        const rows = yield* sql`
          UPDATE subagents SET task = ${instruction}, revision = revision + 1, source_id = ${sourceId},
            status = 'pending', summary = 'Waiting to start', output = '', updated_at = ${now}
          WHERE id = ${task.id} AND room_id = ${task.roomId} AND revision = ${task.revision ?? 1}
            AND status NOT IN ('unknown','cancelled')
            AND NOT EXISTS (SELECT 1 FROM operations WHERE task_id=subagents.id AND state IN ('dispatched','unknown'))
            RETURNING id
        `.pipe(Effect.orDie)
        return rows.length ? yield* byId(task.id).pipe(Effect.orDie) : Option.none<Subagent>()
      })

      const start = Effect.fn("Subagents.start")(function*(task: Subagent) {
        const now = yield* Clock.currentTimeMillis
        const rows = yield* sql`
          UPDATE subagents SET status = 'working', summary = 'Working on it…', updated_at = ${now}
          WHERE id = ${task.id} AND revision = ${task.revision ?? 1} AND status = 'pending' RETURNING id
        `.pipe(Effect.orDie)
        return rows.length ? yield* publish(task.id) : Option.none<Subagent>()
      })

      const finish = Effect.fn("Subagents.finish")(function*(
        id: SubagentId,
        status: Extract<SubagentStatus, "done" | "failed" | "needs_input">,
        summary: string,
        output: string,
        revision = 1
      ) {
        const now = yield* Clock.currentTimeMillis
        const rows = yield* sql`
          UPDATE subagents
          SET status = ${status}, summary = ${summary}, output = ${output}, updated_at = ${now}
          WHERE id = ${id} AND revision = ${revision} AND status = 'working' RETURNING id
        `.pipe(Effect.orDie)
        if (!rows.length) return Option.none<Subagent>()
        const updated = yield* publish(id)
        if (Option.isSome(updated)) {
          yield* rooms.refresh(updated.value.roomId).pipe(Effect.ignore)
        }
        return updated
      })

      // A restart after the first event must see every assignment from this submission.
      const announce = (row: Option.Option<Subagent>) => Option.isSome(row)
        ? bus.publish({ _tag: "SubagentUpdated", subagent: row.value })
        : Effect.void

      return Subagents.of({
        list: (roomId) => rooms.find(roomId).pipe(Effect.andThen(byRoom(roomId).pipe(Effect.orDie))),
        spawn: (...args) => insert(...args).pipe(Effect.tap((subagent) => bus.publish({ _tag: "SubagentUpdated", subagent }))),
        revise: (...args) => reviseRow(...args).pipe(Effect.tap(announce)),
        accept: (roomId, sourceId, assignments, reads = []) => sql.withTransaction(Effect.gen(function*() {
          const accepted = yield* Effect.forEach(assignments, (job) => Effect.gen(function*() {
            const row = "previous" in job
              ? yield* reviseRow(job.previous, job.task, sourceId)
              : yield* insert(roomId, job.name, job.role, job.task, sourceId).pipe(Effect.asSome)
            if (Option.isSome(row)) {
              const task = row.value
              if ("previous" in job && job.retry) {
                yield* sql`INSERT INTO task_briefs
                  SELECT task_id, revision + 1, outcome, constraints_text, evidence, sources FROM task_briefs
                  WHERE task_id=${task.id} AND revision=${job.previous.revision ?? 1}`
                return row
              }
              const sources = (job.sources ?? []).filter((s) => s.roomId === roomId && s.id !== task.id)
                .map(({ id, revision }) => ({ id, revision: revision ?? 1 }))
              const [prior] = yield* sql<{ constraints_text: string; evidence: string; sources: string }>`
                SELECT constraints_text,evidence,sources FROM task_briefs
                WHERE task_id=${task.id} AND revision=${(task.revision ?? 1) - 1}`
              yield* sql`INSERT INTO task_briefs(task_id,revision,outcome,constraints_text,evidence,sources)
                VALUES (${task.id},${task.revision ?? 1},${job.outcome ?? job.task},${job.constraints ?? prior?.constraints_text ?? ""},
                  ${job.evidence ?? prior?.evidence ?? ""},${sources.length ? JSON.stringify(sources) : prior?.sources ?? "[]"})`
            }
            return row
          }))
          // One reply can start work over several turns; keep what earlier turns accepted.
          const [before] = yield* sql<{ accepted: string | null }>`SELECT accepted FROM pending_replies
            WHERE prompt_id=${sourceId} AND room_id=${roomId}`
          const earlier = before?.accepted ? JSON.parse(before.accepted) as typeof Accepted.Type : { jobs: [], reads: [] }
          const jobs = [...earlier.jobs, ...accepted.flatMap((row) => Option.isSome(row) ? [{ id: row.value.id, revision: row.value.revision ?? 1 }] : [])]
          yield* sql`UPDATE pending_replies SET accepted=${JSON.stringify({ jobs, reads: [...earlier.reads, ...reads] })}
            WHERE prompt_id=${sourceId} AND room_id=${roomId}`
          return accepted
        })).pipe(Effect.orDie, Effect.tap((rows) => Effect.forEach(rows, announce, { discard: true }))),
        start,
        finish
      })
    })
  )
}
