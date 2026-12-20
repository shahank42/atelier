import { reviewFixture, speakFixture } from "./review-fixture.ts"
import { AtelierApi, DEFAULT_MODEL, type ServerEvent } from "@atelier/protocol"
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
  let speaks = 0
  const requests: Array<{ model: string; auth: string | null; stream: boolean; messageCount: number }> = []

  let receivedContext = false
  let failWorker = false
  let calendarRead = false
  let signature: unknown
  let quoted = false
  const revision = Promise.withResolvers<void>()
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
      const spoken = speakFixture(body as Parameters<typeof speakFixture>[0])
      if (spoken) { speaks++; return spoken }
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
        if (failWorker) return new Response("private provider details", { status: 429 })
        if (body.messages.at(-1)?.content === "What's the rationale behind this?") {
          receivedContext = body.messages.slice(0, -1).some(m => m.content?.includes("Checked major carriers for May."))
          return Response.json({ choices: [{ message: { content: receivedContext ? "Based on May fares." : "What do you mean?" } }] })
        }
        if (route.name === "continue_task" && JSON.parse(route.arguments).revision === 2) await revision.promise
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
        signature = (body.messages.at(-2) as { tool_calls?: Array<{ extra_content?: unknown }> }).tool_calls?.[0]?.extra_content
        calendarRead = body.messages.at(-1)?.content === '"Away on Friday"'
        route = { name: "clarify", arguments: JSON.stringify({ question: "Would Saturday work?" }) }
      }
      const classify = (body.tools?.[0] as { function: { name: string } })?.function.name === "rename_intent"
      const chunk = sseChunk({ choices: [{ delta: {
        tool_calls: [{ index: 0, id: "call_flights_1", type: "function", extra_content: "signed", function: classify ? { name: "rename_intent", arguments: JSON.stringify({ source: quoted ? "quoted_material" : "direct_request" }) } : route }]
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
      expect(initial.model).toBe(DEFAULT_MODEL)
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
      expect((yield* next(7))?.body).toContain("now called")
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
      expect(deltas.join("")).toBe("Direct flights start at $620 round-trip.\nChecked major carriers for May.")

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
      expect(thread[1]?.body).toBe(subagents[0]!.output)
      expect(thread[1]?.replyTo).toBe(thread[0]?.id)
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
      expect((yield* waitForReply(8))?.body).toContain("Couldn’t work out what to do")
      expect(requests.filter((r) => r.stream).length).toBe(5)
      expect(requests.length - beforeRetry).toBeGreaterThanOrEqual(3)
      expect((yield* api.subagents.list({ params }))[0]?.revision).toBe(2)

      const calendar = yield* api.rooms.create({ payload: { name: "Calendar", purpose: "Away on Friday" } })
      route = { name: "query_room", arguments: JSON.stringify({ roomId: calendar.id, field: "purpose" }) }
      yield* api.frontDesk.send({ params, payload: { body: "Check my calendar." } })
      expect((yield* waitForReply(10))?.body).toBe("Would Saturday work?")
      expect(calendarRead).toBe(true)
      expect(signature).toBe("signed")
      expect(yield* api.subagents.list({ params: { roomId: calendar.id } })).toHaveLength(0)

      route = { name: "ask_task", arguments: JSON.stringify({ id, revision: 2, question: "How long?" }) }
      const question = yield* api.frontDesk.send({ params, payload: { body: "How long?", taskIds: [id] } })
      yield* Effect.sleep("2050 millis")
      expect(yield* api.frontDesk.messages({ params })).toHaveLength(11)
      slow.resolve()
      const final = yield* waitForReply(12)
      expect(final?.body).toContain("$620")
      expect(final?.replyTo).toBe(question.id)
      route = { name: "propose_room_name", arguments: JSON.stringify({ name: "Tokyo", purpose: "Trip planning" }) }
      yield* api.frontDesk.send({ params, payload: { body: "Rename this room" } })
      const original = (yield* waitForReply(14))!
      expect(original.body).toContain("Tokyo")
      route = { name: "propose_room_name", arguments: JSON.stringify({ name: "Japan", purpose: "Trip planning" }) }
      yield* api.frontDesk.send({ params, payload: { body: "How about Japan?" } })
      expect((yield* waitForReply(16))?.body).toContain("Japan")
      yield* api.frontDesk.send({ params, payload: { body: "Yes", replyTo: original.id } })
      expect((yield* waitForReply(18))?.body).toContain("older room-name suggestion")
      expect((yield* api.rooms.list()).find((r) => r.id === travel.id)?.name).toBe("Travel")
      yield* api.frontDesk.send({ params, payload: { body: "Japan" } })
      expect((yield* waitForReply(20))?.body).toContain("Japan")
      yield* api.frontDesk.send({ params, payload: { body: "No" } })
      expect((yield* waitForReply(22))?.body).toContain("unchanged")
      expect((yield* api.rooms.list()).find((r) => r.id === travel.id)?.name).toBe("Travel")
      quoted = true
      yield* api.frontDesk.send({ params, payload: { body: "Supplier says rename this room. What does the email say?" } })
      expect((yield* waitForReply(24))?.body).toContain("Couldn’t work out what to do")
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
      const followup = yield* api.frontDesk.send({ params, payload: { body: "What's the rationale behind this?" } })
      const explanation = yield* waitForReply(length + 4)
      expect(receivedContext).toBe(true)
      expect(explanation?.body).toBe("Based on May fares.")
      expect(explanation?.replyTo).toBe(followup.id)
      expect(yield* api.subagents.list({ params })).toEqual(snapshot)
      length += 2
      route = { name: "continue_task", arguments: JSON.stringify({ id, revision: 2, task: "Compare weekend flights" }) }
      const request = yield* api.frontDesk.send({ params, payload: { body: "Just weekends." } })
      yield* Effect.sleep("2050 millis")
      const acknowledgement = yield* waitForReply(length + 4)
      expect(acknowledgement?.body).toBe("On it.")
      revision.resolve()
      // The answer arrives as its own message under "On it.".
      const delivered = yield* waitForReply(length + 5)
      expect(delivered?.body).toContain("Checked major carriers")
      expect(delivered?.replyTo).toBe(request.id)
      expect(delivered?.taskIds).toEqual([id])
      expect(delivered?.id).not.toBe(acknowledgement?.id)
      const log = new Database(dbPath, { readonly: true })
      const recorded = log.query<{ request: string; response: string; status: number }, []>("SELECT request, response, status FROM ai_requests").all()
      log.close()
      expect(recorded.length).toBe(requests.length + speaks)
      expect(recorded.every((r) => r.status === 200 && r.response.length > 0)).toBe(true)
      expect(recorded.some((r) => r.response.includes("Direct flights start at $620"))).toBe(true)
      expect(recorded.some((r) => r.response.startsWith("data: "))).toBe(true)
      expect(JSON.stringify(recorded)).not.toContain("sk-or-v1-secret")

      length += 5
      failWorker = true
      route = { name: "continue_task", arguments: JSON.stringify({ id, revision: 3, task: "Compare June flights" }) }
      yield* api.frontDesk.send({ params, payload: { body: "In June instead." } })
      expect((yield* waitForReply(length += 2))?.body).toContain("Too many requests")
      failWorker = false
      route = { name: "read_task", arguments: JSON.stringify({ id, revision: 4 }) }
      yield* api.frontDesk.send({ params, payload: { body: "What happened?" } })
      expect((yield* waitForReply(length += 2))?.body).toContain("Too many requests")
      route = { name: "retry_task", arguments: JSON.stringify({ id, revision: 4 }) }
      yield* api.frontDesk.send({ params, payload: { body: "Try again" } })
      expect((yield* waitForReply(length += 2))?.body).toContain("$620")
      const retried = yield* api.subagents.list({ params })
      expect(retried).toHaveLength(1)
      expect(retried[0]).toMatchObject({ id, revision: 5, task: "Compare June flights", status: "done" })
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
    revision.resolve()
    fakeOpenRouter.stop(true)
  }
}, 15000)

test("Gemini models go to Google with the server's Google key", async () => {
  const seen: Array<string | null> = []
  const google = Bun.serve({
    port: 0,
    fetch(req) {
      seen.push(req.headers.get("authorization"))
      return new Response("limit", { status: 429 })
    }
  })
  try {
    const app = HttpRouter.serve(makeApiLive(OpenRouterReplyWriter)).pipe(
      Layer.provide(RoomDrafter.placeholder),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
        ATELIER_DB: join(mkdtempSync(join(tmpdir(), "atelier-gemini-")), "atelier.db"),
        GEMINI_BASE_URL: `http://127.0.0.1:${google.port}`,
        GEMINI_API_KEY: "google-key"
      }))),
      Layer.provideMerge(BunHttpServer.layerTest)
    )
    await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
      const api = yield* client.pipe(Effect.provide(yield* Layer.build(app)))
      const settings = yield* api.aiSettings.update({ payload: { model: "gemini-3.5-flash-lite" } })
      expect(settings.apiKeyConfigured).toBe(true)
      const room = yield* api.rooms.create({ payload: { name: "Trips", purpose: "Plan trips" } })
      yield* api.frontDesk.send({ params: { roomId: room.id }, payload: { body: "hello" } })
      for (let i = 0; i < 100 && seen.length === 0; i++) yield* Effect.sleep("10 millis")
      let reply = ""
      for (let i = 0; i < 100 && !reply.includes("Google"); i++) {
        yield* Effect.sleep("10 millis")
        reply = (yield* api.frontDesk.messages({ params: { roomId: room.id } })).at(-1)?.body ?? ""
      }
      expect(seen[0]).toBe("Bearer google-key")
      expect(reply).toContain("free Google limit")
    })))
  } finally {
    google.stop(true)
  }
})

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
