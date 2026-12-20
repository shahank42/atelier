import { InvalidSubmission, Message, MessageId, RoomDraft, RoomId, type RoomNotFound, type Submission } from "@atelier/protocol"
import { Clock, Config, Context, Effect, FiberSet, Layer, Schema, Semaphore } from "effect"
import { SqlClient } from "effect/sql"
import { EventBus } from "../events/bus.ts"
import { selectHistory } from "../memory/history.ts"
import { Rooms } from "../rooms/rooms.ts"
import { liveText, splitReply } from "./reply-style.ts"
import { type Answer, ReplyWriter } from "./reply-writer.ts"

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
      // One reply speaks at a time per room: from its first streamed word until its message lands,
      // nothing from another reply is published, so streams and messages never interleave.
      // The short beat between two messages of one reply.
      const pace = yield* Config.Int("ATELIER_REPLY_PACE_MS").pipe(Config.withDefault(700), Effect.orDie)
      const floors = new Map<RoomId, Semaphore.Semaphore>()
      const floorOf = (roomId: RoomId) => {
        const floor = floors.get(roomId) ?? Semaphore.makeUnsafe(1)
        floors.set(roomId, floor)
        return floor
      }

      const thread = (roomId: RoomId) =>
        sql<{ links: string }>`SELECT id, room_id AS roomId, author, body, created_at AS createdAt, links
              FROM messages WHERE room_id = ${roomId} ORDER BY created_at, rowid`.pipe(
          Effect.flatMap((rows) => Effect.forEach(rows, ({ links, ...row }) => decode({ ...row, ...JSON.parse(links) }))),
          Effect.orDie
        )

      const insert = Effect.fnUntraced(function*(roomId: RoomId, author: Message["author"], id: MessageId, { body, ...links }: Submission, at?: number) {
        const createdAt = at ?? (yield* Clock.currentTimeMillis)
        const message = new Message({ id, roomId, author, body, createdAt, ...links })
        yield* sql`INSERT INTO messages (id, room_id, author, body, created_at, links)
                     VALUES (${id}, ${roomId}, ${author}, ${body}, ${createdAt}, ${JSON.stringify(links)})`
        return message
      }, Effect.orDie)

      const reply = Effect.fn("FrontDesk.reply")(function*(roomId: RoomId, prompt: Message | null, replyId: MessageId) {
        const room = yield* rooms.find(roomId)
        const floor = floorOf(roomId)
        // A message sent while another reply streams comes after that reply: let it land first.
        yield* floor.withPermits(1)(Effect.void)
        const history = selectHistory(yield* thread(roomId), prompt)
        const [prior] = prompt && !prompt.taskIds?.length && !prompt.decision ? yield* sql<{ id: string; setup: string | null }>`
          SELECT id, CASE WHEN author = 'front_desk' THEN json_extract(links, '$.setup') END AS setup FROM messages
          WHERE room_id = ${roomId} AND (created_at, rowid) < (SELECT created_at, rowid FROM messages WHERE id = ${prompt.id})
          ORDER BY created_at DESC, rowid DESC LIMIT 1`.pipe(Effect.orDie) : []
        const first = prompt && !prior && !prompt.taskIds?.length && !prompt.decision && room.name === "New room" && !room.purpose
        const raw = first ? "purpose" : prior && (!prompt?.replyTo || prompt.replyTo === prior.id) ? prior.setup : null
        const setup = raw === null || raw === "purpose" ? raw : yield* Schema.decodeUnknownEffect(RoomDraft)(JSON.parse(raw)).pipe(Effect.orDie)
        const accept = setup && setup !== "purpose" && prompt?.body.toLowerCase() === "yes" ? setup : null
        let holding = false
        // A streamed message belongs where its first word appeared, ahead of anything sent while it streamed.
        let startedAt: number | undefined
        // What the model has written so far, and how much of it the person has been shown.
        let streamed = ""
        let shown = 0
        const delta = (messageId: MessageId, text: string) =>
          bus.publish({ _tag: "MessageDelta", roomId, messageId, delta: text, ...(prompt ? { replyTo: prompt.id } : {}) })
        const hold = Effect.uninterruptible(Effect.suspend(() => holding ? Effect.void
          : floor.take(1).pipe(Effect.tap(() => Effect.sync(() => { holding = true })))))
        const letGo = Effect.suspend(() => {
          if (!holding) return Effect.void
          holding = false
          return Effect.asVoid(floor.release(1))
        })
        const publish = (answer: Answer, partial: boolean) => hold.pipe(Effect.andThen(write(answer, partial)), Effect.ensuring(letGo))
        const write = Effect.fnUntraced(function*(answer: Answer, partial: boolean) {
          const id = partial ? MessageId.make(replyId + "-partial") : replyId
          streamed = ""
          shown = 0
          const written = yield* rooms.transition(roomId, Effect.gen(function*() {
            const pending = yield* sql`SELECT id FROM pending_replies WHERE id = ${replyId}
              AND NOT EXISTS (SELECT 1 FROM messages WHERE id = ${id})`
            if (!pending.length) return []
            if (!partial) yield* sql`DELETE FROM pending_replies WHERE id = ${replyId}`
            if (!prompt && !answer.body.trim()) return []
            if (answer.setup || accept) {
              const [latest] = yield* sql<{ id: string }>`SELECT id FROM messages WHERE room_id = ${roomId}
                AND created_at <= ${startedAt ?? Number.MAX_SAFE_INTEGER} ORDER BY created_at DESC, rowid DESC LIMIT 1`
              if (!prompt && latest) return []
              if (latest?.id !== prompt?.id) answer = { body: "I left the room unchanged because a newer message arrived." }
              else if (accept) {
                yield* sql`UPDATE rooms SET name = ${accept.name}, purpose = ${accept.purpose} WHERE id = ${roomId}`
              }
            }
            const at = startedAt ?? (yield* Clock.currentTimeMillis)
            startedAt = undefined
            // A proposal stays whole (its buttons belong to it), and so does an "on it" note.
            const split = splitReply(answer.body)
            const bodies = answer.setup || partial ? [split.join("\n\n")] : split.length ? split : [answer.body]
            // Saved together, so a restart sees either the whole reply or none of it.
            return yield* Effect.forEach(bodies, (body, i) => {
              const message = { ...answer, body }
              return insert(roomId, "front_desk", i ? MessageId.make(`${id}-${i + 1}`) : id,
                prompt ? { ...message, replyTo: prompt.id } : message, at)
            })
          }).pipe(Effect.orDie))
          if (written.length && accept) yield* bus.publish({ _tag: "RoomUpdated", room: yield* rooms.find(roomId) })
          for (const [i, message] of written.entries()) {
            const next = written[i + 1]
            // An empty start of the next message shows it is coming, and keeps the person's own messages after it.
            if (next) yield* delta(next.id, "")
            yield* bus.publish({ _tag: "MessageAdded", message })
            if (next) yield* Effect.sleep(pace)
          }
        }, Effect.catchTag("RoomNotFound", () => Effect.void))
        const stale = prompt?.replyTo && prior?.id !== prompt.replyTo && ["yes", "no"].includes(prompt.body.toLowerCase()) &&
          (yield* sql`SELECT id FROM messages WHERE id = ${prompt.replyTo} AND room_id = ${roomId}
            AND author = 'front_desk' AND json_type(links, '$.setup') = 'object'`.pipe(Effect.orDie)).length > 0
        const outcome = stale ? "The user answered an older room-name suggestion, so the room was left unchanged."
          : accept ? `The room is now called "${accept.name}". Ask what they'd like to start with.`
          : setup && prompt?.body.toLowerCase() === "no" ? "The user declined the suggested name. The room was left unchanged."
          : undefined
        const answer = yield* writer.reply({
          ...(setup ? { setup } : {}),
          ...(outcome ? { outcome } : {}),
          room, history, prompt,
          onPartial: (body, taskIds) => publish({ body, taskIds }, true),
          onDelta: (piece) => Effect.suspend(() => {
            streamed += piece
            const visible = liveText(streamed).slice(shown)
            if (!visible) return Effect.void
            shown += visible.length
            return hold.pipe(
              Effect.andThen(Clock.currentTimeMillis),
              Effect.tap((now) => Effect.sync(() => { startedAt ??= now })),
              Effect.andThen(delta(replyId, visible)))
          })
        }).pipe(Effect.onError(() => letGo))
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
