import { handleDecision, openDecision } from "../src/decisions/decisions.ts"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer, Option } from "effect"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { workerBrief } from "../src/tasks/brief.ts"
import { routingTools } from "../src/front-desk/coordinator.ts"

test("comparison gets both original plans and its own criteria across revisions", () => Effect.runPromise(Effect.gen(function*() {
  const room = yield* (yield* Rooms).create("Meals", "")
  const tasks = yield* Subagents
  for (const dish of ["Soup", "Salad"]) {
    const plan = yield* tasks.spawn(room.id, dish, "Planner", "Make a plan")
    yield* tasks.finish(plan.id, "done", "Ready", dish + " for lunch")
  }
  const sources = yield* tasks.list(room.id)
  expect(routingTools(2, 2).some((t) => t.function.name === "create_task")).toBe(true)
  const [first] = yield* tasks.accept(room.id, "compare", [{
    name: "Comparison", role: "Planner", task: "Compare both plans", sources,
    outcome: "Cost difference", constraints: "Exclude tax", evidence: "Itemized costs"
  }])
  const report = Option.getOrThrow(first!)
  expect((yield* tasks.list(room.id)).filter((t) => t.id !== report.id)).toEqual([...sources])
  yield* tasks.revise(sources[0]!, "Replace menu", "edit")
  const original = yield* workerBrief(report)
  for (const expected of ["Soup for lunch", "Salad for lunch", "Exclude tax", "Itemized costs"]) {
    expect(original).toContain(expected)
  }
  const [second] = yield* tasks.accept(room.id, "change", [{
    previous: report, task: "Update costs", constraints: "Include tax"
  }])
  expect(yield* workerBrief(Option.getOrThrow(second!))).toContain("Include tax")
  expect(yield* workerBrief(report)).toBe(original)
  const revised = Option.getOrThrow(second!)
  yield* tasks.start(revised)
  yield* openDecision(revised, "Include tax?")
  yield* handleDecision(room.id, { taskId: revised.id, revision: 2, action: "confirm" }, "confirmed")
  const resumed = (yield* tasks.list(room.id)).find((t) => t.id === report.id)!
  expect(resumed.revision).toBe(3)
  expect(yield* workerBrief(resumed)).toEqual(yield* workerBrief(revised))
}).pipe(Effect.provide(Subagents.layer.pipe(
  Layer.provideMerge(Rooms.layer), Layer.provideMerge(EventBus.layer),
  Layer.provideMerge(databaseLayer(migrations)),
  Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: ":memory:" })))
)))))
