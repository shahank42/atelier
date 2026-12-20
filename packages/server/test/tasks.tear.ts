import { choice, expect, host, test } from "@anomaly/tear/mbt"
import { ConfigProvider, Layer, ManagedRuntime, Option } from "effect"
import { join } from "node:path"
import { mkdtempSync } from "node:fs"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { handleDecision } from "../src/decisions/decisions.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"

const open = async (dir: string) => {
  const runtime = ManagedRuntime.make(Subagents.layer.pipe(
    Layer.provideMerge(Rooms.layer),
    Layer.provideMerge(EventBus.layer),
    Layer.provideMerge(databaseLayer(migrations)),
    Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
      ATELIER_DB: join(mkdtempSync(join(dir, "task-")), "atelier.db")
    }))),
    Layer.orDie
  ))
  const room = await runtime.runPromise(Rooms.use((r) => r.create("Kitchen", "")))
  const tasks = await runtime.runPromise(Subagents)
  await runtime.runPromise(tasks.spawn(room.id, "Meals", "Planner", "Plan"))
  return { runtime, room, tasks }
}

type Action = { op: "revise" | "finish" | "late" | "cancel" }
type App = Awaited<ReturnType<typeof open>>
type Snapshot = { status: string; output: string; revision: number; count: number }

async function act({ runtime, room, tasks }: App, { op }: Action) {
  const [task] = await runtime.runPromise(tasks.list(room.id))
  if (!task) throw new Error("Missing task")
  const revision = task.revision ?? 1
  if (op === "cancel") {
    await runtime.runPromise(handleDecision(room.id, { taskId: task.id, revision, action: "cancel" }))
  } else if (op === "revise") {
    const [next] = await runtime.runPromise(tasks.accept(room.id, crypto.randomUUID(), [{ previous: task, task: "Vegetarian" }]))
    if (next && Option.isSome(next)) await runtime.runPromise(tasks.start(next.value))
  } else {
    const version = op === "late" ? revision - 1 : revision
    await runtime.runPromise(tasks.finish(task.id, "done", "Ready", String(version), version))
  }
  return true
}

const kitchen = host<App, Action, boolean, Snapshot>({
  open: (ctx) => open(ctx.dataDir),
  act,
  round: (app, actions) => Promise.all(actions.map((action) => act(app, action))),
  async observe({ runtime, room, tasks }) {
    const rows = await runtime.runPromise(tasks.list(room.id))
    const current = rows[0]!
    return { status: current.status, output: current.output, revision: current.revision ?? 1, count: rows.length }
  },
  close: ({ runtime }) => runtime.dispose()
})

export default test<Action, object, { kitchen: typeof kitchen }>({
  id: "task-revisions",
  maxSteps: 8,
  concurrency: 2,
  hosts: { kitchen },
  state: () => ({}),
  choices: () => [choice<Action>({ op: "revise" }), choice<Action>({ op: "finish" }),
    choice<Action>({ op: "cancel" }), choice<Action>({ op: "late" })],
  act: (w, action) => { w.hosts.kitchen.send(action) },
  check(w) {
    const task = w.snapshots.kitchen
    expect(task.count, "same-task").toEqual(1)
    expect(task.output, "only-current-result").toEqual(task.status === "done" ? String(task.revision) : "")
  }
})
