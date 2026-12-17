import { RoomId, type RoomNotFound, Subagent, SubagentId, type SubagentStatus } from "@atelier/protocol"
import { Clock, Context, Effect, Layer, Option } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { Rooms } from "../rooms/rooms.ts"

export class Subagents extends Context.Service<Subagents, {
  list(roomId: RoomId): Effect.Effect<ReadonlyArray<Subagent>, RoomNotFound>
  spawn(roomId: RoomId, name: string, role: string, task: string): Effect.Effect<Subagent>
  finish(id: SubagentId, status: Exclude<SubagentStatus, "working">, summary: string, output: string): Effect.Effect<Option.Option<Subagent>>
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
                     created_at AS createdAt, updated_at AS updatedAt
              FROM subagents WHERE room_id = ${roomId} ORDER BY created_at DESC, rowid DESC`
      })

      const byId = SqlSchema.findOneOption({
        Request: SubagentId,
        Result: Subagent,
        execute: (id) =>
          sql`SELECT id, room_id AS roomId, name, role, task, status, summary, output,
                     created_at AS createdAt, updated_at AS updatedAt
              FROM subagents WHERE id = ${id}`
      })

      // Recover any subagents that were mid-flight when the server last stopped.
      const bootedAt = yield* Clock.currentTimeMillis
      yield* sql`
        UPDATE subagents
        SET status = 'failed',
            summary = CASE WHEN summary = '' THEN 'Interrupted when Atelier restarted' ELSE summary END,
            updated_at = ${bootedAt}
        WHERE status = 'working'
      `.pipe(Effect.orDie)

      const spawn = Effect.fn("Subagents.spawn")(function*(
        roomId: RoomId,
        name: string,
        role: string,
        task: string
      ) {
        const now = yield* Clock.currentTimeMillis
        const subagent = new Subagent({
          id: SubagentId.make(crypto.randomUUID()),
          roomId,
          name: name.trim() || "Helper",
          role: role.trim() || "Assistant",
          task: task.trim(),
          status: "working",
          summary: "Working on it…",
          output: "",
          createdAt: now,
          updatedAt: now
        })
        yield* sql`
          INSERT INTO subagents (id, room_id, name, role, task, status, summary, output, created_at, updated_at)
          VALUES (${subagent.id}, ${subagent.roomId}, ${subagent.name}, ${subagent.role}, ${subagent.task},
                  ${subagent.status}, ${subagent.summary}, ${subagent.output}, ${subagent.createdAt}, ${subagent.updatedAt})
        `.pipe(Effect.orDie)
        yield* bus.publish({ _tag: "SubagentUpdated", subagent })
        return subagent
      })

      const finish = Effect.fn("Subagents.finish")(function*(
        id: SubagentId,
        status: Exclude<SubagentStatus, "working">,
        summary: string,
        output: string
      ) {
        const now = yield* Clock.currentTimeMillis
        yield* sql`
          UPDATE subagents
          SET status = ${status}, summary = ${summary}, output = ${output}, updated_at = ${now}
          WHERE id = ${id}
        `.pipe(Effect.orDie)
        const updated = yield* byId(id).pipe(Effect.orDie)
        if (Option.isSome(updated)) {
          yield* bus.publish({ _tag: "SubagentUpdated", subagent: updated.value })
        }
        return updated
      })

      return Subagents.of({
        list: (roomId) => rooms.find(roomId).pipe(Effect.andThen(byRoom(roomId).pipe(Effect.orDie))),
        spawn,
        finish
      })
    })
  )
}
