import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Fiber, Layer } from "effect"
import { Provider } from "../src/ai/provider.ts"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { runWorker } from "../src/tasks/worker.ts"

test("interrupting a worker mid-search stops it without another model call", async () => {
  let searching!: () => void
  const reached = new Promise<void>((resolve) => { searching = resolve })
  const server = Bun.serve({ port: 0, fetch: () => { searching(); return new Promise<Response>(() => {}) } })
  let calls = 0
  const provider = Provider.of({
    disconnected: "",
    route: async () => [],
    stream: async () => ({ text: "", calls: [] }),
    complete: async () => {
      calls++
      return { content: null, calls: [{ type: "function", id: "s", function: { name: "web_search", arguments: "{\"query\":\"beans\"}" } }] }
    }
  })
  const status = await Effect.runPromise(Effect.gen(function*() {
    const room = yield* (yield* Rooms).create("Lunch", "")
    const tasks = yield* Subagents
    const job = yield* tasks.spawn(room.id, "Cook", "Chef", "Find a bean lunch", "source")
    const fiber = yield* runWorker(room, "key", "model", job).pipe(Effect.provideService(Provider, provider), Effect.forkChild)
    yield* Effect.promise(() => reached)
    yield* Fiber.interrupt(fiber)
    return (yield* tasks.list(room.id))[0]!.status
  }).pipe(Effect.provide(Subagents.layer.pipe(
    Layer.provideMerge(Rooms.layer), Layer.provideMerge(EventBus.layer),
    Layer.provideMerge(databaseLayer(migrations)),
    Layer.provideMerge(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: ":memory:", FIRECRAWL_API_KEY: "test", FIRECRAWL_URL: server.url.href })))
  ))))
  await server.stop(true)
  expect(calls).toBe(1)
  expect(status).toBe("working")
})
