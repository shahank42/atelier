import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer } from "effect"
import { Provider } from "../src/ai/provider.ts"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { runWorker } from "../src/tasks/worker.ts"

test("workers only publish independently accepted answers and revise at most once", () => Effect.runPromise(Effect.gen(function*() {
  const rooms = yield* Rooms
  const room = yield* rooms.create("Lunch", "")
  yield* rooms.create("Private calendar", "")
  const tasks = yield* Subagents
  for (const failure of ["timeout", "fulfillsAssignment", "respectsConstraints", "claimsSupported", "noUnrequestedPlaceholders", "exactFormat", "duplicatesCountedOnce", "malformed", "corrected"]) {
    const job = yield* tasks.spawn(room.id, "Cook", "Chef", "Draft a vegan lunch", failure)
    let attempts = 0
    let reviews = 0
    const provider = Provider.of({
      disconnected: "",
      route: async () => [],
      stream: async () => ({ text: "", calls: [] }),
      complete: async (_, __, messages, tools) => {
        const names = tools.map((t) => (t as { function: { name: string } }).function.name)
        expect(JSON.stringify(messages)).not.toContain("Private calendar")
        if (names[0] === "needs_input") {
          expect(names).toEqual(["needs_input", "web_search"])
          if (attempts++) expect(messages.at(-1)?.content).toContain("Remove cheese")
          if (failure === "timeout") throw new DOMException("private details", "TimeoutError")
          return { content: attempts === 1 ? "Cheese" : "Beans", calls: [] }
        }
        expect(names).toEqual(["review_result"])
        expect(messages.at(-1)?.content).toContain("Draft a vegan lunch")
        reviews++
        const verdict = { fulfillsAssignment: true, respectsConstraints: true, claimsSupported: true, noUnrequestedPlaceholders: true, exactFormat: true, duplicatesCountedOnce: true, reason: "Remove cheese" }
        if (failure === "corrected") verdict.respectsConstraints = reviews === 2
        else Object.assign(verdict, { [failure]: false })
        return { content: null, calls: [{ type: "function", id: "review", function: {
          name: "review_result", arguments: JSON.stringify(verdict)
        } }] }
      }
    })
    yield* runWorker(room, "key", "model", job).pipe(Effect.provideService(Provider, provider))
    const result = (yield* tasks.list(room.id)).find((t) => t.id === job.id)!
    if (failure === "timeout") {
      expect(result.status).toBe("failed")
      expect(result.summary).toContain("60 seconds")
      expect(result.summary).not.toContain("private details")
      continue
    }
    expect(attempts).toBe(failure === "malformed" ? 1 : 2)
    expect(reviews).toBe(attempts)
    expect(result.status).toBe(failure === "corrected" ? "done" : "failed")
    expect(result.output).toBe(failure === "corrected" ? "Beans" : "")
  }
}).pipe(Effect.provide(Subagents.layer.pipe(
  Layer.provideMerge(Rooms.layer), Layer.provideMerge(EventBus.layer),
  Layer.provideMerge(databaseLayer(migrations)),
  Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: ":memory:" })))
)))))
