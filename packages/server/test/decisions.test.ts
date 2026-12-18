import { waitFor, releaseWaits } from "../src/tasks/dependencies.ts"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer } from "effect"
import { SqlClient } from "effect/sql"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { checkDeadlines, handleDecision, openDecision } from "../src/decisions/decisions.ts"
import { runOperation } from "../src/decisions/operations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"

const layer = Subagents.layer.pipe(
  Layer.provideMerge(Rooms.layer), Layer.provideMerge(EventBus.layer),
  Layer.provideMerge(databaseLayer(migrations)),
  Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: ":memory:" })))
)

const setup = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  const rooms = yield* Rooms
  const room = yield* rooms.create("Travel", "")
  const tasks = yield* Subagents
  yield* sql`INSERT INTO messages(id,room_id,author,body,created_at) VALUES('original',${room.id},'you','Find a train',1)`
  const task = yield* tasks.spawn(room.id, "Train", "Research", "Find a train", "original")
  yield* tasks.start(task)
  yield* tasks.finish(task.id, "needs_input", "Confirm?", "")
  const confirm = { action: "confirm", taskId: task.id, revision: 1 } as const
  return { room, task, confirm, sql, tasks }
})

test("one quoted alert and one confirmation even with concurrent submissions", () => Effect.runPromise(Effect.gen(function*() {
  const { room, task, confirm, sql } = yield* setup
  yield* openDecision(task, "Confirm?", Date.now() + 60000, "The reservation expires.")
  yield* checkDeadlines()
  const alerts = yield* sql<{ links: string }>`SELECT links FROM messages WHERE author='front_desk'`
  expect(alerts.length).toBe(1)
  expect(JSON.parse(alerts[0]!.links).replyTo).toBe("original")
  const results = yield* Effect.all([handleDecision(room.id, confirm), handleDecision(room.id, confirm)], { concurrency: 2 })
  expect(results.filter((value) => value === null)).toHaveLength(1)
}).pipe(Effect.provide(layer))))

test("lost receipt reconciles the same operation without dispatching twice", () => Effect.runPromise(Effect.gen(function*() {
  const { room, task, confirm, tasks } = yield* setup
  const ledger = new Set<string>()
  let lookups = 0
  const service = {
    dispatch: (id: string) => Effect.sync(() => { ledger.add(id); return "unknown" as const }),
    lookup: (id: string) => Effect.succeed(++lookups > 3 && ledger.has(id) ? "succeeded" as const : "unknown" as const)
  }
  yield* openDecision(task, "Confirm?")
  expect(yield* runOperation(task.id, 1, service)).toBe("unavailable")
  expect(yield* handleDecision(room.id, confirm)).toBeNull()
  expect(yield* runOperation(task.id, 1, service)).toBe("unknown")
  expect(lookups).toBe(3)
  expect((yield* tasks.list(room.id))[0]?.status).toBe("unknown")
  expect(yield* runOperation(task.id, 1, service)).toBe("succeeded")
  expect(ledger.size).toBe(1)
  expect((yield* tasks.list(room.id))[0]?.status).toBe("done")
}).pipe(Effect.provide(layer))))

test("expired and superseded approvals cannot continue a changed task", () => Effect.runPromise(Effect.gen(function*() {
  const { room, task, confirm, tasks } = yield* setup
  yield* openDecision(task, "Confirm?", Date.now() - 1)
  expect(yield* handleDecision(room.id, confirm)).not.toBeNull()
  expect((yield* tasks.list(room.id))[0]?.status).toBe("failed")
  yield* tasks.revise(task, "Tomorrow instead", "original")
  expect(yield* handleDecision(room.id, confirm)).not.toBeNull()
}).pipe(Effect.provide(layer))))

test("a three-room wait cycle is rejected and a finished dependency releases its waiter", () => Effect.runPromise(Effect.gen(function*() {
  const { room, tasks } = yield* setup
  const rooms = yield* Rooms
  const a = yield* tasks.spawn(room.id, "A", "Planning", "a")
  const b = yield* tasks.spawn((yield* rooms.create("Work", "")).id, "B", "Calendar", "b")
  const c = yield* tasks.spawn((yield* rooms.create("Home", "")).id, "C", "Travel", "c")
  expect(yield* waitFor(a, a)).toBe(false)
  expect(yield* waitFor(a, b)).toBe(true)
  expect(yield* waitFor(b, c)).toBe(true)
  expect(yield* waitFor(c, a)).toBe(false)
  yield* tasks.finish(c.id, "done", "Done", "")
  expect((yield* releaseWaits()).map((row) => row.id)).toEqual([b.id])
}).pipe(Effect.provide(layer))))

test("the decision and the resumed revision each commit before publication", () => Effect.runPromise(Effect.gen(function*() {
  const { room, tasks } = yield* setup
  const task = yield* tasks.spawn(room.id, "Booking", "Travel", "Find a train")
  yield* openDecision(task, "Take the 9 AM train?")
  const decision = { taskId: task.id, revision: 1, action: "confirm" } as const
  expect(yield* handleDecision(room.id, decision, "confirmation")).toBeNull()
  expect(yield* handleDecision(room.id, decision, "replay")).not.toBeNull()
  const revised = (yield* tasks.list(room.id)).find((item) => item.id === task.id)
  expect(revised).toMatchObject({ status: "pending", revision: 2, sourceId: "confirmation" })
  expect(revised?.task).toContain("Take the 9 AM train?")
}).pipe(Effect.provide(layer))))

test("ordinary questions cannot be confirmed or declined, even with a matching revision", () => Effect.runPromise(Effect.gen(function*() {
  const { tasks, room, task, confirm } = yield* setup
  expect((yield* tasks.list(room.id))[0]?.inputKind).toBeNull()
  for (const action of ["confirm", "decline"] as const) {
    expect(yield* handleDecision(room.id, { ...confirm, action }, "reply")).toContain("changed or expired")
  }
  expect((yield* tasks.list(room.id))[0]?.status).toBe("needs_input")
  yield* openDecision(task, "Confirm?")
  expect((yield* tasks.list(room.id))[0]?.inputKind).toBe("approval")
  expect(yield* handleDecision(room.id, confirm, "reply")).toBeNull()
  expect((yield* tasks.list(room.id))[0]?.inputKind).toBeNull()
}).pipe(Effect.provide(layer))))
