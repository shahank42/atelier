import { InvalidSubmission, Message, MessageId, RoomId, type RoomNotFound, type Submission } from "@atelier/protocol"
import { Clock, Context, Effect, FiberSet, Layer, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { selectHistory } from "../memory/history.ts"
import { Rooms } from "../rooms/rooms.ts"
import { ReplyWriter } from "./reply-writer.ts"

export class FrontDesk extends Context.Service<FrontDesk, {
  messages(roomId: RoomId): Effect.Effect<ReadonlyArray<Message>, RoomNotFound>
  send(roomId: RoomId, submission: Submission): Effect.Effect<Message, RoomNotFound | InvalidSubmission>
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
      const decode = Schema.decodeUnknownEffect(Message)

      const thread = (roomId: RoomId) =>
        sql<{ links: string }>`SELECT id, room_id AS roomId, author, body, created_at AS createdAt, links
              FROM messages WHERE room_id = ${roomId} ORDER BY created_at, rowid`.pipe(
          Effect.flatMap((rows) => Effect.forEach(rows, ({ links, ...row }) => decode({ ...row, ...JSON.parse(links) }))),
          Effect.orDie
        )

      const insert = Effect.fnUntraced(function*(roomId: RoomId, author: Message["author"], id: MessageId, { body, ...links }: Submission) {
        const createdAt = yield* Clock.currentTimeMillis
        const message = new Message({ id, roomId, author, body, createdAt, ...links })
        yield* sql`INSERT INTO messages (id, room_id, author, body, created_at, links)
                     VALUES (${id}, ${roomId}, ${author}, ${body}, ${createdAt}, ${JSON.stringify(links)})`
        return message
      }, Effect.orDie)

      const reply = Effect.fn("FrontDesk.reply")(function*(roomId: RoomId, prompt: Message | null, replyId: MessageId) {
        const room = yield* rooms.find(roomId)
        const history = selectHistory(yield* thread(roomId), prompt)
        const publish = Effect.fnUntraced(function*(answer: Submission, partial: boolean) {
          const id = partial ? MessageId.make(replyId + "-partial") : replyId
          const written = yield* rooms.transition(roomId, Effect.gen(function*() {
            const pending = yield* sql`SELECT id FROM pending_replies WHERE id = ${replyId}
              AND NOT EXISTS (SELECT 1 FROM messages WHERE id = ${id})`
            if (!pending.length) return
            if (!partial) yield* sql`DELETE FROM pending_replies WHERE id = ${replyId}`
            return yield* insert(roomId, "front_desk", id, prompt ? { ...answer, replyTo: prompt.id } : answer)
          }).pipe(Effect.orDie))
          if (written) yield* bus.publish({ _tag: "MessageAdded", message: written })
        }, Effect.catchTag("RoomNotFound", () => Effect.void))
        const answer = yield* writer.reply({
          room, history, prompt,
          onPartial: (body, taskIds) => publish({ body, taskIds }, true),
          onDelta: (delta) => delta.length === 0
            ? Effect.void
            : bus.publish({ _tag: "MessageDelta", roomId, messageId: replyId, delta })
        })
        yield* publish(typeof answer === "string" ? { body: answer } : answer, false)
      }, Effect.catchTag("RoomNotFound", () => Effect.void))

      const queue = (roomId: RoomId, id: MessageId, prompt: Message | null) =>
        sql`INSERT INTO pending_replies(id,room_id,prompt_id) VALUES (${id}, ${roomId}, ${prompt?.id ?? null})`.pipe(Effect.orDie)

      const send = Effect.fn("FrontDesk.send")(function*(roomId: RoomId, submission: Submission) {
        const replyId = MessageId.make(crypto.randomUUID())
        const { requestId, replyTo, taskIds } = submission
        const [message, fresh] = yield* rooms.transition(roomId, Effect.gen(function*() {
          const history = requestId || replyTo ? yield* thread(roomId) : []
          const previous = requestId && history.find((m) => m.author === "you" && m.requestId === requestId)
          if (previous) {
            if (previous.body !== submission.body || previous.replyTo !== replyTo ||
              JSON.stringify(previous.taskIds) !== JSON.stringify(taskIds) ||
              JSON.stringify(previous.decision) !== JSON.stringify(submission.decision)) return yield* new InvalidSubmission({ roomId })
            return [previous, false] as const
          }
          if (replyTo && !history.some((m) => m.id === replyTo)) return yield* new InvalidSubmission({ roomId })
          if (taskIds?.length) {
            const found = yield* sql`SELECT id FROM subagents WHERE room_id = ${roomId} AND ${sql.in("id", taskIds)}`.pipe(Effect.orDie)
            if (found.length !== taskIds.length) return yield* new InvalidSubmission({ roomId })
          }
          const prompt = yield* insert(roomId, "you", MessageId.make(crypto.randomUUID()), submission)
          yield* queue(roomId, replyId, prompt)
          return [prompt, true] as const
        }))
        if (fresh) {
          yield* bus.publish({ _tag: "MessageAdded", message })
          yield* FiberSet.run(replies, reply(roomId, message, replyId))
        }
        return message
      }, Effect.uninterruptible)

      const greet = Effect.fn("FrontDesk.greet")(function*(roomId: RoomId) {
        const id = MessageId.make(crypto.randomUUID())
        yield* rooms.transition(roomId, queue(roomId, id, null))
        yield* FiberSet.run(replies, reply(roomId, null, id))
      }, Effect.uninterruptible)

      for (const room of yield* rooms.list) {
        yield* rooms.refresh(room.id).pipe(Effect.orDie)
        const pending = yield* sql<{ id: MessageId; prompt_id: string | null }>`SELECT id, prompt_id FROM pending_replies WHERE room_id = ${room.id}`.pipe(Effect.orDie)
        if (!pending.length) continue
        const messages = yield* thread(room.id)
        for (const row of pending) {
          const prompt = row.prompt_id === null ? null : messages.find((m) => m.id === row.prompt_id)
          if (prompt === undefined) return yield* Effect.die("Missing pending prompt")
          yield* FiberSet.run(replies, reply(room.id, prompt, row.id))
        }
      }

      return FrontDesk.of({
        messages: (roomId) => rooms.find(roomId).pipe(Effect.andThen(thread(roomId))),
        send,
        greet
      })
    })
  )
}
