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
  greet(roomId: RoomId): Effect.Effect<void, RoomNotFound>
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

      const insert = (roomId: RoomId, author: Author, body: string, id = MessageId.make(crypto.randomUUID())) =>
        Effect.gen(function*() {
          const message = new Message({
            id,
            roomId,
            author,
            body,
            createdAt: yield* Clock.currentTimeMillis
          })
          yield* sql`INSERT INTO messages (id, room_id, author, body, created_at)
                     VALUES (${message.id}, ${roomId}, ${author}, ${body}, ${message.createdAt})`
          return message
        }).pipe(Effect.orDie)

      const reply = Effect.fn("FrontDesk.reply")(function*(roomId: RoomId, prompt: Message | null) {
        const room = yield* rooms.find(roomId)
        const history = yield* thread(roomId).pipe(Effect.orDie)
        const replyId = MessageId.make(crypto.randomUUID())
        const body = yield* writer.reply({
          room,
          history,
          prompt,
          onDelta: (delta) =>
            delta.length === 0
              ? Effect.void
              : bus.publish({ _tag: "MessageDelta", roomId, messageId: replyId, delta })
        })
        const written = yield* rooms.transition(roomId, LifecycleEvent.Reply(), insert(roomId, "front_desk", body, replyId))
        if (Option.isSome(written)) yield* bus.publish({ _tag: "MessageAdded", message: written.value })
      }, Effect.catchTag("RoomNotFound", () => Effect.void))

      const send = Effect.fn("FrontDesk.send")(function*(roomId: RoomId, body: string) {
        const sent = yield* rooms.transition(roomId, LifecycleEvent.Send(), insert(roomId, "you", body))
        if (Option.isNone(sent)) return yield* new RoomBusy({ roomId })
        yield* bus.publish({ _tag: "MessageAdded", message: sent.value })
        yield* FiberSet.run(replies, reply(roomId, sent.value))
        return sent.value
      })

      const greet = Effect.fn("FrontDesk.greet")(function*(roomId: RoomId) {
        const started = yield* rooms.transition(roomId, LifecycleEvent.Send(), Effect.void)
        if (Option.isSome(started)) {
          yield* FiberSet.run(replies, reply(roomId, null))
        }
      })

      const unanswered = (yield* rooms.list).filter((room) => room.status === "working")
      yield* Effect.forEach(unanswered, (room) =>
        thread(room.id).pipe(
          Effect.orDie,
          Effect.flatMap((messages) => {
            const prompt = messages.at(-1) ?? null
            return FiberSet.run(replies, reply(room.id, prompt))
          })
        ), { discard: true })

      return FrontDesk.of({
        messages: (roomId) => rooms.find(roomId).pipe(Effect.andThen(thread(roomId).pipe(Effect.orDie))),
        send,
        greet
      })
    })
  )
}
