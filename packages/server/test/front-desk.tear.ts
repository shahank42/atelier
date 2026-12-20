// Model test: drives the real Rooms + FrontDesk services on a real SQLite file.
// Run: bun run test:tear   (replay a failure with the printed `--replay tpbt1_…` command)
import { RoomDraft, type Room, type RoomId } from "@atelier/protocol"
import { assert, choice, expect, host, test, type Choice } from "@anomaly/tear/mbt"
import { ConfigProvider, Deferred, Effect, Layer, ManagedRuntime, PubSub } from "effect"
import { Database } from "bun:sqlite"
import { mkdtempSync } from "node:fs"
import { join } from "node:path"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { Subagents } from "../src/ai/subagents.ts"
import { EventBus } from "../src/events/bus.ts"
import { FrontDesk } from "../src/front-desk/front-desk.ts"
import { ReplyWriter } from "../src/front-desk/reply-writer.ts"
import { Rooms } from "../src/rooms/rooms.ts"

const roomNames = ["Travel", "Home"] as const
type RoomName = (typeof roomNames)[number]

type Act =
  | { op: "send"; room: RoomName; body: string }
  | { op: "answer"; room: RoomName }
  | { op: "pin"; room: RoomName; pinned: boolean }
  | { op: "delete"; room: RoomName }
  | { op: "restart" }
type Reply = "sent" | "busy" | "gone" | "answered" | "nothing-pending" | "pinned" | "deleted" | "restarted"
interface Snap {
  rooms: Record<string, { status: Room["status"]; purpose: string; thread: { body: string; id: string; parent: string | null }[]; workingSubagents: number }>
  /** Rooms whose reply is still being written. */
  pending: string[]
  /** Messages whose room no longer exists. */
  orphans: number
  /** Subagents whose room no longer exists. */
  orphanSubagents: number
  /** Front Desk messages that landed while another reply in the same room was mid-stream. */
  interleaved: number
}

// The reply writer waits until the test answers, so "working" lasts as long as the test wants.
class App {
  pending = new Map<string, Deferred.Deferred<void>[]>()
  runtime!: ManagedRuntime.ManagedRuntime<Rooms | FrontDesk | Subagents | EventBus, never>
  ids = new Map<string, RoomId>()
  interleaved = 0

  constructor(readonly db: string) {}

  async boot() {
    const pending = this.pending
    const writer = Layer.effect(
      ReplyWriter,
      Effect.gen(function*() {
        const subagents = yield* Subagents
        return ReplyWriter.of({
          reply: ({ room, prompt, onDelta }) =>
            Effect.gen(function*() {
              const spawned = yield* subagents.spawn(room.id, "Helper", "Assistant", `Help ${room.name}`)
              const gate = yield* Deferred.make<void>()
              pending.set(room.name, [...pending.get(room.name) ?? [], gate])
              // Some replies stream while they wait, others only land at the end.
              if (prompt?.body !== "No") yield* onDelta("…")
              yield* Deferred.await(gate)
              yield* subagents.finish(spawned.id, "done", "Done", `reply from ${room.name}`)
              return { body: "Proposal", setup: new RoomDraft({ name: room.name, purpose: "Accepted" }) }
            })
        })
      })
    )
    const core = Subagents.layer.pipe(
      Layer.provideMerge(Rooms.layer),
      Layer.provideMerge(EventBus.layer),
      Layer.provideMerge(databaseLayer(migrations))
    )
    const layer = FrontDesk.layer.pipe(
      Layer.provide(writer),
      Layer.provideMerge(core),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: this.db }))),
      Layer.orDie
    )
    this.runtime = ManagedRuntime.make(layer)
    // Watch the live feed: which replies are mid-stream, and what lands while they are.
    const open = new Map<string, Set<string>>()
    const subscribed = Promise.withResolvers<void>()
    this.runtime.runFork(Effect.scoped(Effect.gen({ self: this }, function*() {
      const subscription = yield* (yield* EventBus).subscribe
      subscribed.resolve()
      while (true) {
        const event = yield* PubSub.take(subscription)
        if (event._tag === "MessageDelta") open.set(event.roomId, (open.get(event.roomId) ?? new Set()).add(event.messageId))
        if (event._tag === "MessageAdded" && event.message.author === "front_desk") {
          const streams = open.get(event.message.roomId) ?? new Set()
          streams.delete(event.message.id)
          if (streams.size) this.interleaved++
        }
      }
    })))
    await subscribed.promise
    let rooms = await this.run(Rooms.use((r) => r.list))
    if (rooms.length === 0 && this.ids.size === 0) {
      for (const name of roomNames) {
        await this.run(Rooms.use((r) => r.create(name, "")))
      }
      rooms = await this.run(Rooms.use((r) => r.list))
    }
    for (const room of rooms) this.ids.set(room.name, room.id)
  }

  run<A, E>(effect: Effect.Effect<A, E, Rooms | FrontDesk | Subagents | EventBus>) {
    return this.runtime.runPromise(effect)
  }

  id(name: RoomName) {
    return this.ids.get(name)!
  }
}

async function actOn(app: App, a: Act): Promise<Reply> {
  switch (a.op) {
      case "send":
        return app.run(FrontDesk.use((f) => f.send(app.id(a.room), { body: a.body })).pipe(
          Effect.as("sent" as const),
          Effect.catchTags({
            InvalidSubmission: Effect.die,
            RoomNotFound: () => Effect.succeed("gone" as const)
          })
        ))
      case "pin":
        return app.run(Rooms.use((r) => r.pin(app.id(a.room), a.pinned)).pipe(
          Effect.as("pinned" as const),
          Effect.catchTag("RoomNotFound", () => Effect.succeed("gone" as const))
        ))
      case "delete":
        return app.run(Rooms.use((r) => r.remove(app.id(a.room))).pipe(
          Effect.as("deleted" as const),
          Effect.catchTags({
            RoomBusy: () => Effect.succeed("busy" as const),
            RoomNotFound: () => Effect.succeed("gone" as const)
          })
        ))
      case "answer": {
        const gate = app.pending.get(a.room)?.pop()
        if (!gate) return "nothing-pending"
        if (!app.pending.get(a.room)?.length) app.pending.delete(a.room)
        await Effect.runPromise(Deferred.succeed(gate, undefined))
        return "answered"
      }
      case "restart":
        app.pending.clear()
        await app.runtime.dispose()
        await app.boot()
        return "restarted"
    }
}

const atelier = host<App, Act, Reply, Snap>({
  async open(ctx) {
    const app = new App(join(mkdtempSync(join(ctx.dataDir, "trial-")), "atelier.db"))
    await app.boot()
    return app
  },
  act: actOn,
  // Requests in a round overlap; a restart waits for them, like a graceful shutdown.
  async round(app, actions) {
    const replies = await Promise.all(actions.map((a) => (a.op === "restart" ? undefined : actOn(app, a))))
    for (const [i, a] of actions.entries()) if (a.op === "restart") replies[i] = await actOn(app, a)
    return replies as Reply[]
  },
  async settle(app) {
    // Let a released reply fiber commit before tear observes.
    for (let i = 0; i < 20; i++) await Bun.sleep(0)
    await app.run(Effect.yieldNow)
  },
  async observe(app) {
    const rooms: Snap["rooms"] = {}
    // Deleted rooms are simply absent.
    for (const room of await app.run(Rooms.use((r) => r.list))) {
      const thread = await app.run(FrontDesk.use((f) => f.messages(room.id)))
      const subagents = await app.run(Subagents.use((s) => s.list(room.id)))
      rooms[room.name] = {
        status: room.status,
        purpose: room.purpose,
        thread: thread.map((m) => ({ body: m.body, id: m.id, parent: m.author === "you" ? null : m.replyTo ?? "" })),
        workingSubagents: subagents.filter((s) => s.status === "working").length
      }
    }
    const db = new Database(app.db, { readonly: true })
    const orphans = (db.query("SELECT count(*) AS n FROM messages WHERE room_id NOT IN (SELECT id FROM rooms)").get() as { n: number }).n
    const orphanSubagents = (db.query("SELECT count(*) AS n FROM subagents WHERE room_id NOT IN (SELECT id FROM rooms)").get() as { n: number }).n
    db.close()
    return { rooms, pending: [...app.pending.keys()], orphans, orphanSubagents, interleaved: app.interleaved }
  },
  close: (app) => app.runtime.dispose()
})

export default test<Act, { sent: number }, { atelier: typeof atelier }>({
  id: "front-desk-lifecycle",
  maxSteps: 12,
  concurrency: 2,
  hosts: { atelier },
  state: () => ({ sent: 0 }),
  choices(w): Choice<Act>[] {
    return [
      ...roomNames.map((room) => choice<Act>({ op: "send", room, body: `m${w.state.sent}` }, 2)),
      ...roomNames.map((room) => choice<Act>({ op: "send", room, body: "Yes" }, 2)),
      ...roomNames.map((room) => choice<Act>({ op: "send", room, body: "No" })),
      ...roomNames.map((room) => choice<Act>({ op: "answer", room }, 2)),
      ...roomNames.map((room) => choice<Act>({ op: "pin", room, pinned: true })),
      ...roomNames.map((room) => choice<Act>({ op: "pin", room, pinned: false })),
      ...roomNames.map((room) => choice<Act>({ op: "delete", room })),
      choice<Act>({ op: "restart" })
    ]
  },
  act(w, a) {
    if (a.op === "send") w.state.sent += 1
    w.hosts.atelier.send(a)
  },
  check(w) {
    const snap = w.snapshots.atelier
    expect(snap.orphans, "no-orphan-messages").toEqual(0)
    expect(snap.orphanSubagents, "no-orphan-subagents").toEqual(0)
    expect(snap.interleaved, "one-reply-speaks-at-a-time").toEqual(0)
    for (const name of snap.pending) {
      assert(name in snap.rooms, "working-room-survives", `${name} was deleted while its reply was being written`)
    }
    for (const [name, room] of Object.entries(w.snapshots.atelier.rooms)) {
      const open = new Set<string>()
      for (const { id, parent } of room.thread) {
        if (parent === null) open.add(id)
        else assert(open.delete(parent), "reply-has-unanswered-parent", name)
      }
      const confirmed = room.thread.some((m, i) => m.body === "Yes" && room.thread[i - 1]?.body === "Proposal" &&
        room.thread[i + 1]?.parent === m.id)
      expect(room.purpose, "only-current-confirmation-changes-room").toEqual(confirmed ? "Accepted" : "")
      const waiting = open.size > 0
      expect(snap.pending.includes(name), "pending-recovered").toEqual(waiting)
      expect(room.status, "working-iff-unanswered").toEqual(waiting ? "working" : "ready")
      if (room.status === "ready") {
        expect(room.workingSubagents, "ready-room-has-no-working-subagents").toEqual(0)
      }
    }
  }
})