import { Room, RoomBusy, RoomId, RoomNotFound } from "@atelier/protocol"
import { Clock, Context, Effect, Layer, Option, Schema } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { advance, decodeLifecycle, initialLifecycle, type LifecycleEvent } from "./lifecycle.ts"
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
  transition<A>(
    roomId: RoomId,
    event: LifecycleEvent,
    alongside: Effect.Effect<A>
  ): Effect.Effect<Option.Option<A>, RoomNotFound>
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

      // A working room has a reply in flight, so it cannot be deleted until the reply lands.
      const remove = Effect.fn("Rooms.remove")(function*(roomId: RoomId) {
        const deleted = yield* sql.withTransaction(Effect.gen(function*() {
          const row = yield* requireRow(roomId)
          if ((yield* decodeLifecycle(row.lifecycle)).status === "working") return false
          yield* sql`DELETE FROM subagents WHERE room_id = ${roomId}`
          yield* sql`DELETE FROM messages WHERE room_id = ${roomId}`
          yield* sql`DELETE FROM rooms WHERE id = ${roomId}`
          return true
        })).pipe(Effect.catchTag("SqlError", Effect.die))
        if (!deleted) return yield* new RoomBusy({ roomId })
        yield* bus.publish({ _tag: "RoomDeleted", roomId })
      })

      const transition = Effect.fn("Rooms.transition")(
        function*<A>(roomId: RoomId, event: LifecycleEvent, alongside: Effect.Effect<A>) {
          const committed = yield* sql.withTransaction(Effect.gen(function*() {
            const row = yield* requireRow(roomId)
            const next = yield* advance(row.lifecycle, event)
            if (Option.isNone(next)) return Option.none<readonly [A, Room["status"]]>()
            yield* sql`UPDATE rooms SET lifecycle = ${next.value.encoded} WHERE id = ${roomId}`
            return Option.some([yield* alongside, next.value.status] as const)
          })).pipe(Effect.catchTag("SqlError", Effect.die))
          if (Option.isNone(committed)) return Option.none<A>()
          const [result, status] = committed.value
          yield* bus.publish({ _tag: "RoomStatusChanged", roomId, status })
          return Option.some(result)
        }
      )

      return Rooms.of({
        list,
        find,
        create,
        configure,
        pin,
        remove,
        transition
      })
    })
  )
}
