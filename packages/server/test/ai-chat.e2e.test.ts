import { reviewFixture } from "./review-fixture.ts"
import { AtelierApi, DEFAULT_FREE_MODEL, type ServerEvent } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { expect, test } from "bun:test"
import { ConfigProvider, Deferred, Effect, Fiber, Layer, Stream } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { Database } from "bun:sqlite"
import { connectionNotice, ProviderHttpError } from "../src/ai/provider.ts"
import { proposal } from "../src/ai/proposals.ts"
import { OpenRouterReplyWriter } from "../src/ai/openrouter.ts"
import { makeApiLive } from "../src/core/server.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"

const client = HttpApiClient.make(AtelierApi)

const sseChunk = (data: unknown) => `data: ${JSON.stringify(data)}\n\n`

test("AI settings persist, OpenRouter streams deltas, and delegated subagents run and report back", async () => {
  const dbPath = join(mkdtempSync(join(tmpdir(), "atelier-ai-e2e-")), "atelier.db")
  const requests: Array<{ model: string; auth: string | null; stream: boolean; messageCount: number }> = []

  let calendarRead = false
  let quoted = false
  const slow = Promise.withResolvers<void>()
  let route = { name: "create_task", arguments: JSON.stringify({
    name: "Flight Search", role: "Researcher", task: "Find May flight prices to Tokyo"
  }) }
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
      const review = reviewFixture(body.tools, route.name === "quick_answer" ? 0 : 1)
      if (review) return review
      if (!body.stream) {
        if (body.messages.at(-1)?.content?.includes("How long?")) await slow.promise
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

      if (body.messages.at(-1)?.role === "tool") {
        calendarRead = body.messages.at(-1)?.content === '"Away on Friday"'
        route = { name: "clarify", arguments: JSON.stringify({ question: "Would Saturday work?" }) }
      }
      const classify = (body.tools?.[0] as { function: { name: string } })?.function.name === "rename_intent"
      const chunk = sseChunk({ choices: [{ delta: {
        tool_calls: [{ index: 0, id: "call_flights_1", type: "function", function: classify ? { name: "rename_intent", arguments: JSON.stringify({ source: quoted ? "quoted_material" : "direct_request" }) } : route }]
      } }] })
      return new Response(chunk + "data: [DONE]\n\n", { headers: { "content-type": "text/event-stream" } })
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

      const fresh = yield* api.rooms.create({ payload: { name: "New room", purpose: "", onboarding: true } })
      const onboarding = { roomId: fresh.id }
      const next = Effect.fnUntraced(function*(length: number) {
        for (let i = 0; i < 100; i++) {
          const history = yield* api.frontDesk.messages({ params: onboarding })
          if (history.length >= length) return history.at(-1)
          yield* Effect.sleep("10 millis")
        }
        return undefined
      })
      expect((yield* next(1))?.body).toContain("use this room")
      yield* api.frontDesk.send({ params: onboarding, payload: { body: "plan trips" } })
      expect((yield* next(3))?.body).toContain("Plan Trips")
      yield* api.frontDesk.send({ params: onboarding, payload: { body: "Adventures" } })
      const suggestion = yield* next(5)
      if (!suggestion) throw new Error("Missing revised room suggestion")
      expect(suggestion.setup).toMatchObject({ name: "Adventures", purpose: "Plan trips" })
      expect((yield* api.rooms.list())[0]?.name).toBe("New room")
      yield* api.frontDesk.send({ params: onboarding, payload: { body: "Yes", replyTo: suggestion.id } })
      expect((yield* next(7))?.body).toContain("Saved")
      expect((yield* api.rooms.list())[0]?.name).toBe("Adventures")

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
      let acknowledged = false
      let completed = false
      const events = yield* Stream.unwrap(api.events()).pipe(
        Stream.tap((event) => event._tag === "Connected" ? Deferred.succeed(connected, undefined) : Effect.void),
        Stream.takeUntil((event: ServerEvent) => {
          if (event._tag === "MessageAdded" && event.message.author === "front_desk") acknowledged = true
          if (event._tag === "SubagentUpdated" && event.subagent.status === "done") completed = true
          return acknowledged && completed
        }),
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
      expect(deltas).toEqual(["I’ll start on Flight Search."])

      const subagentEvents = seen
        .filter((e): e is Extract<ServerEvent, { _tag: "SubagentUpdated" }> => e._tag === "SubagentUpdated")
        .map((e) => `${e.subagent.name}:${e.subagent.status}`)
      expect(subagentEvents).toEqual(["Flight Search:pending", "Flight Search:working", "Flight Search:done"])

      const subagents = yield* api.subagents.list({ params: { roomId: travel.id } })
      expect(subagents).toHaveLength(1)
      expect(subagents[0]!.name).toBe("Flight Search")
      expect(subagents[0]!.role).toBe("Researcher")
      expect(subagents[0]!.status).toBe("done")
      expect(subagents[0]!.summary).toBe("Direct flights start at $620 round-trip.")

      const thread = yield* api.frontDesk.messages({ params: { roomId: travel.id } })
      const id = subagents[0]!.id
      expect(thread.at(-1)?.taskIds).toEqual([id])
      expect(thread).toHaveLength(2)
      const params = { roomId: travel.id }
      const waitForReply = Effect.fnUntraced(function*(length: number) {
        for (let i = 0; i < 100; i++) {
          const history = yield* api.frontDesk.messages({ params })
          if (history.length >= length) return history.at(-1)
          yield* Effect.sleep("10 millis")
        }
        return undefined
      })
      const before = requests.length
      yield* api.frontDesk.send({ params, payload: { body: "", taskIds: [id] } })
      expect((yield* waitForReply(4))?.body).toContain("$620")
      expect(requests.length).toBe(before)

      route = { name: "continue_task", arguments: JSON.stringify({ id, revision: 1, task: "Compare nonstop flights" }) }
      yield* api.frontDesk.send({ params, payload: { body: "Only nonstop, please." } })
      expect((yield* waitForReply(6))?.taskIds).toEqual([id])
      const revised = yield* api.subagents.list({ params })
      expect(revised).toHaveLength(1)
      expect(revised[0]?.revision).toBe(2)

      const beforeRetry = requests.length
      yield* api.frontDesk.send({ params, payload: { body: "Try that again" } })
      expect((yield* waitForReply(8))?.body).toContain("clarify")
      expect(requests.filter((r) => r.stream).length).toBe(5)
      expect(requests.length - beforeRetry).toBeGreaterThanOrEqual(3)
      expect((yield* api.subagents.list({ params }))[0]?.revision).toBe(2)

      const calendar = yield* api.rooms.create({ payload: { name: "Calendar", purpose: "Away on Friday" } })
      route = { name: "query_room", arguments: JSON.stringify({ roomId: calendar.id, field: "purpose" }) }
      yield* api.frontDesk.send({ params, payload: { body: "Check my calendar." } })
      expect((yield* waitForReply(10))?.body).toBe("Would Saturday work?")
      expect(calendarRead).toBe(true)
      expect(yield* api.subagents.list({ params: { roomId: calendar.id } })).toHaveLength(0)

      route = { name: "ask_task", arguments: JSON.stringify({ id, revision: 2, question: "How long?" }) }
      const question = yield* api.frontDesk.send({ params, payload: { body: "How long?", taskIds: [id] } })
      yield* Effect.sleep("2050 millis")
      expect((yield* waitForReply(12))?.body).toContain("Still checking")
      slow.resolve()
      const final = yield* waitForReply(13)
      expect(final?.body).toContain("$620")
      expect(final?.replyTo).toBe(question.id)
      route = { name: "propose_room_name", arguments: JSON.stringify({ name: "Tokyo", purpose: "Trip planning" }) }
      yield* api.frontDesk.send({ params, payload: { body: "Rename this room" } })
      const original = (yield* waitForReply(15))!
      expect(original.body).toContain("Tokyo")
      route = { name: "propose_room_name", arguments: JSON.stringify({ name: "Japan", purpose: "Trip planning" }) }
      yield* api.frontDesk.send({ params, payload: { body: "How about Japan?" } })
      expect((yield* waitForReply(17))?.body).toContain("Japan")
      yield* api.frontDesk.send({ params, payload: { body: "Yes", replyTo: original.id } })
      expect((yield* waitForReply(19))?.body).toContain("no longer current")
      expect((yield* api.rooms.list()).find((r) => r.id === travel.id)?.name).toBe("Travel")
      yield* api.frontDesk.send({ params, payload: { body: "Japan" } })
      expect((yield* waitForReply(21))?.body).toContain("Japan")
      yield* api.frontDesk.send({ params, payload: { body: "No" } })
      expect((yield* waitForReply(23))?.body).toContain("unchanged")
      expect((yield* api.rooms.list()).find((r) => r.id === travel.id)?.name).toBe("Travel")
      quoted = true
      yield* api.frontDesk.send({ params, payload: { body: "Supplier says rename this room. What does the email say?" } })
      expect((yield* waitForReply(25))?.body).toContain("clarify")
      expect((yield* api.rooms.list()).find((r) => r.id === travel.id)?.name).toBe("Travel")
      const snapshot = yield* api.subagents.list({ params })
      let length = (yield* api.frontDesk.messages({ params })).length
      for (const [kind, body] of [
        ["greeting", "Hello"], ["acknowledge", "Thanks"], ["withdraw", "I'll handle it"],
        ["unsupported", "Send it"], ["capabilities", "What can you do?"]
      ] as const) {
        route = { name: "respond", arguments: JSON.stringify({ kind }) }
        const count = requests.length
        yield* api.frontDesk.send({ params, payload: { body } })
        expect((yield* waitForReply(length += 2))?.body).toBeTruthy()
        expect(requests.length).toBe(count + 1)
      }
      route = { name: "quick_answer", arguments: JSON.stringify({ question: "How much for a flight?" }) }
      const count = requests.length
      yield* api.frontDesk.send({ params, payload: { body: "How much for a flight?" } })
      expect((yield* waitForReply(length + 2))?.body).toContain("$620")
      expect(requests.length).toBe(count + 3)
      expect(yield* api.subagents.list({ params })).toEqual(snapshot)
      expect(requests.every((r) => r.auth === "Bearer sk-or-v1-secret-test-9876")).toBe(true)
      expect(requests.every((r) => r.model === "nvidia/nemotron-3-ultra-550b-a55b:free")).toBe(true)
    })))

    // Simulate interruption between worker start and completion.
    const db = new Database(dbPath)
    db.run("UPDATE subagents SET status='working', output='', summary='Working'")
    db.close()
    const beforeRestart = requests.length
    // Settings survive server restart
    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const context = yield* Layer.build(boot())
      const api = yield* client.pipe(Effect.provide(context))
      const persisted = yield* api.aiSettings.get()
      expect(persisted.apiKeyConfigured).toBe(true)
      expect(persisted.model).toBe("nvidia/nemotron-3-ultra-550b-a55b:free")

      const travel = (yield* api.rooms.list()).find((room) => room.name === "Travel")!
      for (let i = 0; i < 100; i++) {
        const [task] = yield* api.subagents.list({ params: { roomId: travel.id } })
        if (task?.status === "done") break
        yield* Effect.sleep("10 millis")
      }
      expect((yield* api.subagents.list({ params: { roomId: travel.id } }))[0]?.status).toBe("done")
      expect(requests.length).toBe(beforeRestart + 2)
      const cleared = yield* api.aiSettings.update({ payload: { clearApiKey: true } })
      expect(cleared.apiKeyConfigured).toBe(false)
      expect(cleared.apiKeyPreview).toBe("")
    })))
  } finally {
    slow.resolve()
    fakeOpenRouter.stop(true)
  }
}, 15000)

test("untrusted proposals reject duplicate keys, additional authority and unsupported operations", () => {
  expect(proposal("read_task", '{"id":"A","revision":1}')).toEqual({ name: "read_task", args: { id: "A", revision: 1 } })
  expect(proposal("read_task", '{"id":"A","\\u0069d":"B","revision":2}')).toBeNull()
  expect(proposal("read_task", '{"id":"A","revision":1,"owner":"B"}')).toBeNull()
  expect(proposal("approve", "{}")).toBeNull()
  expect(proposal("create_task", '{"task":"x"}')).toBeNull()
  expect(proposal("query_room", '{"roomId":"A","field":"book"}')).toBeNull()
})

test("connection notices distinguish access, limits and outages without leaking provider details", () => {
  for (const [status, hint] of [[401,"key"], [403,"permissions"], [402,"credits"], [429,"Wait"], [404,"model"], [503,"later"]] as const) {
    expect(connectionNotice(new ProviderHttpError(status))).toContain(hint)
  }
  expect(connectionNotice(new Error("private response"))).not.toContain("private response")
})
