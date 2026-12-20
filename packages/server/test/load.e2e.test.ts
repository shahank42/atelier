import { reviewFixture } from "./review-fixture.ts"
import { AtelierApi, DEFAULT_FREE_MODEL } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { OpenRouterReplyWriter } from "../src/ai/openrouter.ts"
import { makeApiLive } from "../src/core/server.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"

function call(index: number, name: string, args: object) {
  return { index, id: `call_${index}`, type: "function", function: { name, arguments: JSON.stringify(args) } }
}

const until = (ready: () => boolean) => Effect.gen(function*() {
  while (!ready()) yield* Effect.sleep("5 millis")
}).pipe(Effect.timeout("5 seconds"))

test("four busy workers queue a fresh question and ten outcomes stay out of chat", async () => {
  const dir = mkdtempSync(join(tmpdir(), "atelier-load-"))
  const release = Promise.withResolvers<void>()
  let workers = 0
  let batchAttempts = 0
  let freshAt = 0
  let routedAt = 0
  let target = ""
  const provider = Bun.serve({
    port: 0,
    async fetch(req) {
      const body = await req.json() as { stream: boolean; tools?: unknown[] }
      const review = reviewFixture(body.tools, 10)
      if (review) return review
      if (body.stream) {
        const calls = target ? [call(0, "ask_task", { id: target, revision: 1, question: "How long?" })]
          : Array.from({ length: ++batchAttempts === 1 ? 1 : 10 }, (_, i) => call(i, "create_task", {
            name: `Trip ${i}`, role: "Planner", task: `Compare route ${i}`
          }))
        if (target) routedAt = performance.now()
        return new Response(`data: ${JSON.stringify({ choices: [{ delta: { tool_calls: calls } }] })}\n\ndata: [DONE]\n\n`,
          { headers: { "content-type": "text/event-stream" } })
      }
      if (!body.tools) {
        freshAt = performance.now()
        return Response.json({ choices: [{ message: { content: "Three hours." } }] })
      }
      const n = ++workers
      await release.promise
      if (n <= 5) return new Response("Unavailable", { status: 503 })
      const message = n <= 8
        ? { tool_calls: [call(0, "needs_input", { question: "Which day?" })] }
        : { content: "Route found." }
      return Response.json({ choices: [{ message }] })
    }
  })
  try {
    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const context = yield* Layer.build(HttpRouter.serve(makeApiLive(OpenRouterReplyWriter)).pipe(
        Layer.provide(RoomDrafter.placeholder),
        Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
          ATELIER_DB: join(dir, "load.db"), OPENROUTER_BASE_URL: `http://127.0.0.1:${provider.port}/v1`
        }))),
        Layer.provideMerge(BunHttpServer.layerTest)
      ))
      const api = yield* HttpApiClient.make(AtelierApi).pipe(Effect.provide(context))
      yield* api.aiSettings.update({ payload: { apiKey: "sk-or-v1-local-load-test", model: DEFAULT_FREE_MODEL } })
      const room = yield* api.rooms.create({ payload: { name: "Travel", purpose: "Trips" } })
      const params = { roomId: room.id }
      yield* api.frontDesk.send({ params, payload: { body: "Compare ten routes." } })
      yield* until(() => workers === 4)
      while ((yield* api.frontDesk.messages({ params })).length < 2) yield* Effect.sleep("5 millis")
      const tasks = yield* api.subagents.list({ params })
      expect(tasks).toHaveLength(10)
      expect(batchAttempts).toBe(2)
      const id = tasks.find(t => t.status === "working")!.id
      target = id
      const request = yield* api.frontDesk.send({ params, payload: { body: "How long?", taskIds: [id] } })
      yield* until(() => routedAt > 0)
      yield* Effect.sleep("1950 millis")
      while ((yield* api.frontDesk.messages({ params })).length < 4) yield* Effect.sleep("5 millis")
      const partial = (yield* api.frontDesk.messages({ params })).at(-1)
      expect(partial?.replyTo).toBe(request.id)
      expect(partial?.body).toContain("Still checking")
      expect(workers).toBe(4)
      expect(freshAt).toBe(0)
      const releasedAt = performance.now()
      release.resolve()
      let results = yield* api.subagents.list({ params })
      while (results.some(t => t.status === "pending" || t.status === "working")) {
        yield* Effect.sleep("5 millis")
        results = yield* api.subagents.list({ params })
      }
      while ((yield* api.frontDesk.messages({ params })).length < 5) yield* Effect.sleep("5 millis")
      const chat = yield* api.frontDesk.messages({ params })
      expect(chat).toHaveLength(5)
      expect(chat.at(-1)?.replyTo).toBe(request.id)
      expect(chat.at(-1)?.body).toContain("Three hours.")
      expect(freshAt).toBeGreaterThanOrEqual(releasedAt)
      expect(results.filter(t => t.status === "needs_input").every(t => t.inputKind == null)).toBe(true)
      expect(results.map(t => t.status).toSorted()).toEqual([
        "done", "done", "failed", "failed", "failed", "failed", "failed", "needs_input", "needs_input", "needs_input"
      ])
    }).pipe(Effect.timeout("10 seconds"))))
  } finally {
    release.resolve()
    await provider.stop(true)
    rmSync(dir, { recursive: true, force: true })
  }
}, 15000)
