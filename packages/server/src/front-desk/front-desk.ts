import { type Author, Message, MessageId, RoomBusy, RoomId, type RoomNotFound } from "@atelier/protocol"
import { Clock, Context, Effect, FiberSet, Layer, Option } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { LifecycleEvent } from "../rooms/lifecycle.ts"
import { Rooms } from "../rooms/rooms.ts"
import { ReplyWriter } from "./reply-writer.ts"

export class FrontDesk extends Context.Service<FrontDesk, {
  messages(roomId: RoomId): Effect.Effect<ReadonlyArray<Message>, RoomNotFound>
  send(roomId: RoomId, body: string): Effect.Effect<Message, RoomNotFound | RoomBusy>
}>()("atelier/FrontDesk") {
  static readonly layer = Layer.effect(
    FrontDesk,
    Effect.gen(function*() {
      const sql = yield* SqlClient.SqlClient
      const rooms = yield* Rooms
      const bus = yield* EventBus
      const writer = yield* ReplyWriter
      const replies = yield* FiberSet.make()

      const thread = SqlSchema.findAll({
        Request: RoomId,
        Result: Message,
        execute: (roomId) =>
          sql`SELECT id, room_id AS roomId, author, body, created_at AS createdAt
              FROM messages WHERE room_id = ${roomId} ORDER BY created_at, rowid`
      })

      const insert = (roomId: RoomId, author: Author, body: string) =>
        Effect.gen(function*() {
          const message = new Message({
            id: MessageId.make(crypto.randomUUID()),
            roomId,
            author,
            body,
            createdAt: yield* Clock.currentTimeMillis
          })
          yield* sql`INSERT INTO messages (id, room_id, author, body, created_at)
                     VALUES (${message.id}, ${roomId}, ${author}, ${body}, ${message.createdAt})`
          return message
        }).pipe(Effect.orDie)

      const reply = Effect.fn("FrontDesk.reply")(function*(roomId: RoomId, prompt: Message) {
        const body = yield* writer.reply(yield* rooms.find(roomId), prompt)
        const written = yield* rooms.transition(roomId, LifecycleEvent.Reply(), insert(roomId, "front_desk", body))
        if (Option.isSome(written)) yield* bus.publish({ _tag: "MessageAdded", message: written.value })
      }, Effect.catchTag("RoomNotFound", () => Effect.void))

      const send = Effect.fn("FrontDesk.send")(function*(roomId: RoomId, body: string) {
        const sent = yield* rooms.transition(roomId, LifecycleEvent.Send(), insert(roomId, "you", body))
        if (Option.isNone(sent)) return yield* new RoomBusy({ roomId })
        yield* bus.publish({ _tag: "MessageAdded", message: sent.value })
        yield* FiberSet.run(replies, reply(roomId, sent.value))
        return sent.value
      })

      const unanswered = (yield* rooms.list).filter((room) => room.status === "working")
      yield* Effect.forEach(unanswered, (room) =>
        thread(room.id).pipe(
          Effect.orDie,
          Effect.flatMap((messages) => {
            const prompt = messages.at(-1)
            return prompt === undefined ? Effect.void : FiberSet.run(replies, reply(room.id, prompt))
          })
        ), { discard: true })

      return FrontDesk.of({
        messages: (roomId) => rooms.find(roomId).pipe(Effect.andThen(thread(roomId).pipe(Effect.orDie))),
        send
      })
    })
  )
}
