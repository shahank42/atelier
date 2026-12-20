import { AtelierApi } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { OpenRouterReplyWriter } from "../src/ai/openrouter.ts"
import { makeApiLive } from "../src/core/server.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"

type Body = { messages: Array<{ role: string; content: string | null; tool_call_id?: string; tool_calls?: unknown[] }> }

const signed = (sig: string) => ({ google: { thought_signature: sig, nested: { keep: [1, null] } } })
const frame = (tool_calls: unknown[]) => `data: ${JSON.stringify({ choices: [{ delta: { tool_calls } }] })}\n\n`

test("tool calls survive a cut-off stream and a plain JSON reply, signatures intact", async () => {
  const sent: Body[] = []
  // Later deltas carry only an index and more arguments; there is no finish_reason, [DONE] or final newline.
  const stream = (frame([
    { index: 0, id: "a", type: "function", extra_content: signed("one"), function: { name: "read_task", arguments: '{"id":"no' } },
    { index: 1, id: "b", type: "function", function: { name: "create_task", arguments: '{"name":"N","role":"R",' } }
  ]) + frame([
    { index: 0, function: { arguments: 'pe","revision":1}' } },
    { index: 1, function: { arguments: '"task":"safe","\\u0074ask":"swapped"}' } }
  ])).trimEnd()

  const model = Bun.serve({
    port: 0,
    async fetch(request) {
      sent.push(await request.json() as Body)
      if (sent.length === 1) {
        const bytes = new TextEncoder().encode(stream)
        return new Response(new ReadableStream({
          async start(controller) {
            for (let i = 0; i < bytes.length; i += 17) {
              controller.enqueue(bytes.slice(i, i + 17))
              await Bun.sleep(1)
            }
            controller.close()
          }
        }), { headers: { "content-type": "text/event-stream" } })
      }
      return Response.json({ choices: [{ message: sent.length === 2
        ? { content: null, tool_calls: [{ id: "c", type: "function", extra_content: signed("two"), function: { name: "read_task", arguments: '{"id":"gone","revision":1}' } }] }
        : { content: "All checked." } }] })
    }
  })
  try {
    const app = HttpRouter.serve(makeApiLive(OpenRouterReplyWriter)).pipe(
      Layer.provide(RoomDrafter.placeholder),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
        ATELIER_DB: join(mkdtempSync(join(tmpdir(), "atelier-provider-")), "atelier.db"),
        GEMINI_BASE_URL: `http://127.0.0.1:${model.port}`,
        GEMINI_API_KEY: "google-key"
      }))),
      Layer.provideMerge(BunHttpServer.layerTest)
    )
    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const api = yield* HttpApiClient.make(AtelierApi).pipe(Effect.provide(yield* Layer.build(app)))
      yield* api.aiSettings.update({ payload: { model: "gemini-3.5-flash-lite" } })
      const room = yield* api.rooms.create({ payload: { name: "Trips", purpose: "Plan trips" } })
      const params = { roomId: room.id }
      yield* api.frontDesk.send({ params, payload: { body: "Check on it" } })
      let reply = ""
      for (let i = 0; i < 200 && reply !== "All checked."; i++) {
        yield* Effect.sleep("10 millis")
        reply = (yield* api.frontDesk.messages({ params })).at(-1)?.body ?? ""
      }
      expect(reply).toBe("All checked.")
      // Repeated keys were refused, so no work was started.
      expect(yield* api.subagents.list({ params })).toEqual([])
    })))

    const history = sent[2]!.messages
    expect(history.flatMap((m) => m.tool_calls ?? [])).toMatchObject([
      { id: "a", type: "function", extra_content: signed("one"), function: { name: "read_task", arguments: '{"id":"nope","revision":1}' } },
      { id: "b", type: "function", function: { name: "create_task" } },
      { id: "c", type: "function", extra_content: signed("two"), function: { name: "read_task" } }
    ])
    const results = history.filter((m) => m.role === "tool")
    expect(results.map((m) => m.tool_call_id)).toEqual(["a", "b", "c"])
    expect(results[1]!.content).toContain("Not available")
  } finally {
    model.stop(true)
  }
}, 15000)
