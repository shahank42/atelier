import { AtelierApi, DEFAULT_FREE_MODEL, type ServerEvent } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { expect, test } from "bun:test"
import { ConfigProvider, Deferred, Effect, Fiber, Layer, Stream } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { OpenRouterReplyWriter } from "../src/ai/openrouter.ts"
import { makeApiLive } from "../src/core/server.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"

const client = HttpApiClient.make(AtelierApi)

const sseChunk = (data: unknown) => `data: ${JSON.stringify(data)}\n\n`

test("AI settings persist, OpenRouter streams deltas, and delegated subagents run and report back", async () => {
  const dbPath = join(mkdtempSync(join(tmpdir(), "atelier-ai-e2e-")), "atelier.db")
  const requests: Array<{ model: string; auth: string | null; stream: boolean; messageCount: number }> = []

  const fakeOpenRouter = Bun.serve({
    port: 0,
    async fetch(req) {
      const body = (await req.json()) as {
        model: string
        stream?: boolean
        messages: Array<{ role: string; content: string | null }>
        tools?: unknown[]
      }
      requests.push({
        model: body.model,
        auth: req.headers.get("authorization"),
        stream: Boolean(body.stream),
        messageCount: body.messages.length
      })

      // Subagent call (non-streaming)
      if (!body.stream) {
        return Response.json({
          choices: [
            {
              message: {
                role: "assistant",
                content: "Direct flights start at $620 round-trip.\nChecked major carriers for May."
              }
            }
          ]
        })
      }

      // Second streaming turn (after tool result) -> stream final answer
      const hasToolResult = body.messages.some((m) => m.role === "tool")
      if (hasToolResult) {
        const encoder = new TextEncoder()
        const stream = new ReadableStream({
          start(controller) {
            controller.enqueue(encoder.encode(sseChunk({ choices: [{ delta: { content: "Found great options: " } }] })))
            controller.enqueue(encoder.encode(sseChunk({ choices: [{ delta: { content: "direct flights from $620." } }] })))
            controller.enqueue(encoder.encode("data: [DONE]\n\n"))
            controller.close()
          }
        })
        return new Response(stream, { headers: { "content-type": "text/event-stream" } })
      }

      // First streaming turn -> request a subagent delegation
      const encoder = new TextEncoder()
      const stream = new ReadableStream({
        start(controller) {
          controller.enqueue(
            encoder.encode(
              sseChunk({
                choices: [
                  {
                    delta: {
                      tool_calls: [
                        {
                          index: 0,
                          id: "call_flights_1",
                          type: "function",
                          function: {
                            name: "delegate_subagent",
                            arguments: JSON.stringify({
                              name: "Flight Search",
                              role: "Researcher",
                              task: "Find May flight prices to Tokyo"
                            })
                          }
                        }
                      ]
                    }
                  }
                ]
              })
            )
          )
          controller.enqueue(encoder.encode("data: [DONE]\n\n"))
          controller.close()
        }
      })
      return new Response(stream, { headers: { "content-type": "text/event-stream" } })
    }
  })

  try {
    const baseUrl = `http://127.0.0.1:${fakeOpenRouter.port}/v1`
    const boot = () =>
      HttpRouter.serve(makeApiLive(OpenRouterReplyWriter)).pipe(
        Layer.provide(RoomDrafter.placeholder),
        Layer.provide(
          ConfigProvider.layer(
            ConfigProvider.fromEnvRecord({
              ATELIER_DB: dbPath,
              OPENROUTER_BASE_URL: baseUrl
            })
          )
        ),
        Layer.provideMerge(BunHttpServer.layerTest)
      )

    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const context = yield* Layer.build(boot())
      const api = yield* client.pipe(Effect.provide(context))

      // Default settings before configuration
      const initial = yield* api.aiSettings.get()
      expect(initial.model).toBe(DEFAULT_FREE_MODEL)
      expect(initial.apiKeyConfigured).toBe(false)
      expect(initial.apiKeyPreview).toBe("")

      // Configure API key & model via Settings API
      const updated = yield* api.aiSettings.update({
        payload: {
          apiKey: "sk-or-v1-secret-test-9876",
          model: "nvidia/nemotron-3-ultra-550b-a55b:free"
        }
      })
      expect(updated.apiKeyConfigured).toBe(true)
      expect(updated.apiKeyPreview).toBe("sk-or-…9876")
      expect(updated.model).toBe("nvidia/nemotron-3-ultra-550b-a55b:free")

      const travel = yield* api.rooms.create({ payload: { name: "Travel", purpose: "Trip planning" } })

      const connected = yield* Deferred.make<void>()
      const events = yield* Stream.unwrap(api.events()).pipe(
        Stream.tap((event) => event._tag === "Connected" ? Deferred.succeed(connected, undefined) : Effect.void),
        Stream.takeUntil((event: ServerEvent) => event._tag === "MessageAdded" && event.message.author === "front_desk"),
        Stream.runCollect,
        Effect.forkScoped
      )
      yield* Deferred.await(connected)

      yield* api.frontDesk.send({
        params: { roomId: travel.id },
        payload: { body: "Plan a May trip to Tokyo" }
      })

      const seen = yield* Fiber.join(events)
      const deltas = seen
        .filter((e): e is Extract<ServerEvent, { _tag: "MessageDelta" }> => e._tag === "MessageDelta")
        .map((e) => e.delta)
      expect(deltas).toEqual(["Found great options: ", "direct flights from $620."])

      const subagentEvents = seen
        .filter((e): e is Extract<ServerEvent, { _tag: "SubagentUpdated" }> => e._tag === "SubagentUpdated")
        .map((e) => `${e.subagent.name}:${e.subagent.status}`)
      expect(subagentEvents).toEqual(["Flight Search:working", "Flight Search:done"])

      const subagents = yield* api.subagents.list({ params: { roomId: travel.id } })
      expect(subagents).toHaveLength(1)
      expect(subagents[0]!.name).toBe("Flight Search")
      expect(subagents[0]!.role).toBe("Researcher")
      expect(subagents[0]!.status).toBe("done")
      expect(subagents[0]!.summary).toBe("Direct flights start at $620 round-trip.")

      const thread = yield* api.frontDesk.messages({ params: { roomId: travel.id } })
      expect(thread.at(-1)?.body).toBe("Found great options: direct flights from $620.")

      expect(requests.every((r) => r.auth === "Bearer sk-or-v1-secret-test-9876")).toBe(true)
      expect(requests.every((r) => r.model === "nvidia/nemotron-3-ultra-550b-a55b:free")).toBe(true)
    })))

    // Settings survive server restart
    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const context = yield* Layer.build(boot())
      const api = yield* client.pipe(Effect.provide(context))
      const persisted = yield* api.aiSettings.get()
      expect(persisted.apiKeyConfigured).toBe(true)
      expect(persisted.model).toBe("nvidia/nemotron-3-ultra-550b-a55b:free")

      const cleared = yield* api.aiSettings.update({ payload: { clearApiKey: true } })
      expect(cleared.apiKeyConfigured).toBe(false)
      expect(cleared.apiKeyPreview).toBe("")
    })))
  } finally {
    fakeOpenRouter.stop(true)
  }
})
