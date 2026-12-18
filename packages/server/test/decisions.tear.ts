import { choice, expect, host, test } from "@anomaly/tear/mbt"
import { ConfigProvider, Layer, ManagedRuntime } from "effect"
import { mkdtempSync } from "node:fs"
import { join } from "node:path"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { handleDecision, openDecision } from "../src/decisions/decisions.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"

async function start(dir: string) {
  const runtime = ManagedRuntime.make(Subagents.layer.pipe(
    Layer.provideMerge(Rooms.layer), Layer.provideMerge(EventBus.layer),
    Layer.provideMerge(databaseLayer(migrations)),
    Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
      ATELIER_DB: join(mkdtempSync(join(dir, "decision-")), "test.db")
    }))), Layer.orDie
  ))
  const room = await runtime.runPromise(Rooms.use((r) => r.create("Travel", "")))
  const tasks = await runtime.runPromise(Subagents)
  const task = await runtime.runPromise(tasks.spawn(room.id, "Trip", "Travel", "Plan"))
  await runtime.runPromise(tasks.finish(task.id, "needs_input", "Confirm?", ""))
  await runtime.runPromise(openDecision(task, "Confirm?"))
  return { runtime, task, room, accepted: 0, stale: 0 }
}
type App = Awaited<ReturnType<typeof start>>
type Action = "confirm" | "decline" | "cancel" | "stale"
async function act(app: App, action: Action) {
  const response = await app.runtime.runPromise(handleDecision(app.room.id, {
    taskId: app.task.id, revision: action === "stale" ? 2 : 1, action: action === "stale" ? "confirm" : action
  }))
  if (response === null) {
    app.accepted++
    if (action === "stale") app.stale++
  }
  return true
}
const desk = host<App, Action, boolean, { accepted: number; stale: number }>({
  open: (ctx) => start(ctx.dataDir), act,
  round: (app, actions) => Promise.all(actions.map((action) => act(app, action))),
  observe: async ({ accepted, stale }) => ({ accepted, stale }),
  close: ({ runtime }) => runtime.dispose()
})
export default test<Action, object, { desk: typeof desk }>({
  id: "decision-race", maxSteps: 6, concurrency: 2, hosts: { desk }, state: () => ({}),
  choices: () => [choice<Action>("confirm", 4),choice<Action>("stale"),choice<Action>("cancel"),choice<Action>("decline")],
  act: (w, action) => { w.hosts.desk.send(action) },
  check(w) {
    expect(w.snapshots.desk.accepted <= 1, "single-approval").toEqual(true)
    expect(w.snapshots.desk.stale, "current-terms-only").toEqual(0)
  }
})
