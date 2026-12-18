import { type InvalidSubmission, Room, RoomBusy, RoomId, RoomNotFound } from "@atelier/protocol"
import { Clock, Context, Effect, Layer, Option, Schema } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { advance, decodeLifecycle, initialLifecycle, LifecycleEvent } from "./lifecycle.ts"
import { RoomRow } from "./table.ts"

const toRoom = (row: RoomRow) =>
  decodeLifecycle(row.lifecycle).pipe(
    Effect.map(({ status }) => new Room({ id: row.id, name: row.name, purpose: row.purpose, status, pinned: row.pinned === 1, createdAt: row.createdAt }))
  )

export class Rooms extends Context.Service<Rooms, {
  readonly list: Effect.Effect<ReadonlyArray<Room>>
  find(roomId: RoomId): Effect.Effect<Room, RoomNotFound>
  create(name: string, purpose: string): Effect.Effect<Room>
  configure(roomId: RoomId, name: string, purpose: string): Effect.Effect<Room, RoomNotFound>
  pin(roomId: RoomId, pinned: boolean): Effect.Effect<Room, RoomNotFound>
  remove(roomId: RoomId): Effect.Effect<void, RoomNotFound | RoomBusy>
  refresh(roomId: RoomId): Effect.Effect<void, RoomNotFound>
  transition<A, E extends InvalidSubmission = never>(
    roomId: RoomId,
    alongside: Effect.Effect<A, E>
  ): Effect.Effect<A, RoomNotFound | E>
}>()("atelier/Rooms") {
  static readonly layer = Layer.effect(
    Rooms,
    Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      const bus = yield* EventBus

      const findRow = SqlSchema.findOneOption({
        Request: RoomId,
        Result: RoomRow,
        execute: (id) => sql`SELECT id, name, purpose, lifecycle, pinned, created_at AS createdAt FROM rooms WHERE id = ${id}`
      })

      const allRows = SqlSchema.findAll({
        Request: Schema.Void,
        Result: RoomRow,
        execute: () => sql`SELECT id, name, purpose, lifecycle, pinned, created_at AS createdAt FROM rooms ORDER BY created_at, rowid`
      })

      const requireRow = (roomId: RoomId) =>
        findRow(roomId).pipe(
          Effect.orDie,
          Effect.flatMap(Option.match({
            onNone: () => Effect.fail(new RoomNotFound({ roomId })),
            onSome: Effect.succeed
          }))
        )

      const find = (roomId: RoomId) => requireRow(roomId).pipe(Effect.flatMap(toRoom))

      const list = allRows().pipe(Effect.orDie, Effect.flatMap(Effect.forEach(toRoom)))

      const create = Effect.fn("Rooms.create")(function*(name: string, purpose: string) {
        const lifecycle = yield* initialLifecycle
        const room = new Room({
          id: RoomId.make(crypto.randomUUID()),
          name,
          purpose,
          status: lifecycle.status,
          pinned: false,
          createdAt: yield* Clock.currentTimeMillis
        })
        yield* sql`INSERT INTO rooms (id, name, purpose, lifecycle, pinned, created_at)
                   VALUES (${room.id}, ${name}, ${purpose}, ${lifecycle.encoded}, 0, ${room.createdAt})`.pipe(Effect.orDie)
        yield* bus.publish({ _tag: "RoomCreated", room })
        return room
      })

      const configure = Effect.fn("Rooms.configure")(function*(roomId: RoomId, name: string, purpose: string) {
        yield* requireRow(roomId)
        yield* sql`UPDATE rooms SET name = ${name}, purpose = ${purpose} WHERE id = ${roomId}`.pipe(Effect.orDie)
        const room = yield* find(roomId)
        yield* bus.publish({ _tag: "RoomUpdated", room })
        return room
      })

      const pin = Effect.fn("Rooms.pin")(function*(roomId: RoomId, pinned: boolean) {
        yield* requireRow(roomId)
        yield* sql`UPDATE rooms SET pinned = ${pinned ? 1 : 0} WHERE id = ${roomId}`.pipe(Effect.orDie)
        const room = yield* find(roomId)
        yield* bus.publish({ _tag: "RoomUpdated", room })
        return room
      })

      const busy = (roomId: RoomId) => sql`SELECT 1 FROM pending_replies WHERE room_id = ${roomId}
        UNION ALL SELECT 1 FROM subagents WHERE room_id = ${roomId}
          AND status IN ('pending','working','blocked','needs_input','unknown')
        UNION ALL SELECT 1 FROM operations JOIN subagents ON subagents.id = operations.task_id
          WHERE room_id = ${roomId} AND state IN ('dispatched','unknown') LIMIT 1`.pipe(
        Effect.map((rows) => rows.length > 0), Effect.orDie
      )
      const remove = Effect.fn("Rooms.remove")(function*(roomId: RoomId) {
        const deleted = yield* sql.withTransaction(Effect.gen(function*() {
          yield* requireRow(roomId)
          if (yield* busy(roomId)) return false
          yield* sql`DELETE FROM task_revisions WHERE task_id IN (SELECT id FROM subagents WHERE room_id = ${roomId})`
          yield* sql`DELETE FROM decisions WHERE task_id IN (SELECT id FROM subagents WHERE room_id = ${roomId})`
          yield* sql`DELETE FROM task_waits WHERE task_id IN (SELECT id FROM subagents WHERE room_id = ${roomId})
            OR dependency IN (SELECT id FROM subagents WHERE room_id = ${roomId})`
          yield* sql`DELETE FROM subagents WHERE room_id = ${roomId}`
          yield* sql`DELETE FROM messages WHERE room_id = ${roomId}`
          yield* sql`DELETE FROM rooms WHERE id = ${roomId}`
          return true
        })).pipe(Effect.catchTag("SqlError", Effect.die))
        if (!deleted) return yield* new RoomBusy({ roomId })
        yield* bus.publish({ _tag: "RoomDeleted", roomId })
      })

      const transition = Effect.fn("Rooms.transition")(
        function*<A, E extends InvalidSubmission = never>(roomId: RoomId, alongside: Effect.Effect<A, E>) {
          const [result, status] = yield* sql.withTransaction(Effect.gen(function*() {
            const row = yield* requireRow(roomId)
            const value = yield* alongside
            const next = yield* advance(row.lifecycle, (yield* busy(roomId)) ? LifecycleEvent.Send() : LifecycleEvent.Reply())
            if (Option.isNone(next)) return [value, null] as const
            yield* sql`UPDATE rooms SET lifecycle = ${next.value.encoded} WHERE id = ${roomId}`.pipe(Effect.orDie)
            return [value, next.value.status] as const
          })).pipe(Effect.catchTag("SqlError", Effect.die))
          if (status) yield* bus.publish({ _tag: "RoomStatusChanged", roomId, status })
          return result
        }
      )

      return Rooms.of({
        list,
        find,
        create,
        configure,
        pin,
        remove,
        refresh: (roomId) => transition(roomId, Effect.void),
        transition
      })
    })
  )
}
