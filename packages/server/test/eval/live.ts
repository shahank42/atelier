import { AtelierApi, DEFAULT_FREE_MODEL, type RoomId, type SubagentId } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { ConfigProvider, Effect, Layer, References } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { OpenRouterReplyWriter } from "../../src/ai/openrouter.ts"
import type { ToolCall } from "../../src/ai/provider.ts"
import { makeApiLive } from "../../src/core/server.ts"
import { RoomDrafter } from "../../src/rooms/drafter.ts"
import { interaction, routeMatch } from "./score.ts"

const [, , suite, model] = process.argv
const apiKey = process.env.GEMINI_FREE_API_KEY
const spacing = Number(process.env.EVAL_INTERVAL_MS ?? 6250)
if ((suite !== "cases" && suite !== "hard" && suite !== "conversation" && suite !== "references") ||
    (model !== "gemini-3.1-flash-lite" && model !== "gemini-3.5-flash-lite") ||
    !Number.isSafeInteger(spacing) || spacing < 5000 || !apiKey) {
  throw new Error("Set GEMINI_FREE_API_KEY from a billing-disabled project and EVAL_INTERVAL_MS >= 5000. Run live.ts cases|hard|conversation|references gemini-3.1-flash-lite|gemini-3.5-flash-lite")
}

const cases: {
  rooms: Record<string, string>
  steps: [string, string, string, string | number, string[]?][]
} = await Bun.file(join(import.meta.dir, suite + ".json")).json()

type Message = { tool_calls?: (ToolCall & { extra_content?: unknown })[] }
const signatures = new Map<string, unknown>()
let next = 0
let failure: string | undefined
let trace: { route: boolean, ms: number, msg: Message }[] = []
const provider = Bun.serve({
  hostname: "127.0.0.1", port: 0, idleTimeout: 65,
  async fetch(req) {
    const start = Date.now()
    const body: { stream: boolean, messages: Message[] } = await req.json()
    for (const message of body.messages) {
      for (const call of message.tool_calls ?? []) {
        if (signatures.has(call.id)) call.extra_content = signatures.get(call.id)
      }
    }
    const request = async () => {
      const slot = Math.max(Date.now(), next)
      next = slot + spacing
      await Bun.sleep(slot - Date.now())
      if (failure || req.signal.aborted) return new Response(null, { status: 499 })
      return fetch("https://generativelanguage.googleapis.com/v1beta/openai/chat/completions", {
        method: "POST", redirect: "error", signal: AbortSignal.any([req.signal, AbortSignal.timeout(25000)]),
        headers: { Authorization: "Bearer " + apiKey, "Content-Type": "application/json" },
        body: JSON.stringify({ ...body, model, stream: false })
      })
    }
    try {
      let response = await request().catch(error => {
        if (error?.name !== "TimeoutError" || req.signal.aborted) throw error
        return undefined
      })
      if (!response || response.status === 503) {
        await response?.body?.cancel()
        response = await request()
      }
      if (!response.ok) {
        failure ??= "Gemini HTTP " + response.status + (response.status === 429 ? " (quota or rate limit)" : "")
        return new Response(null, { status: response.status })
      }
      const result: { choices?: { message?: Message }[] } = await response.json()
      const msg = result.choices?.[0]?.message
      if (!msg) {
        failure = "Gemini returned no message"
        return new Response(null, { status: 503 })
      }
      for (const call of msg.tool_calls ?? []) {
        if (call.extra_content) signatures.set(call.id, call.extra_content)
      }
      trace.push({ route: body.stream, ms: Date.now() - start, msg })
      return Response.json(result)
    } catch {
      failure = "Gemini transport failure or invalid JSON"
      return new Response(null, { status: 503 })
    }
  }
})

const dir = mkdtempSync(join(tmpdir(), "atelier-eval-"))
try {
  await Effect.runPromise(Effect.gen(function*() {
    const context = yield* Layer.build(HttpRouter.serve(makeApiLive(OpenRouterReplyWriter)).pipe(
      Layer.provide(RoomDrafter.placeholder),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
        ATELIER_DB: join(dir, "eval.db"), OPENROUTER_BASE_URL: `http://127.0.0.1:${provider.port}/v1`
      }))),
      Layer.provideMerge(BunHttpServer.layerTest)
    ))
    const api = yield* HttpApiClient.make(AtelierApi).pipe(Effect.provide(context))
    yield* api.aiSettings.update({ payload: { apiKey: "sk-or-v1-local-load-test", model: DEFAULT_FREE_MODEL } })
    const rooms = new Map<string, RoomId>()
    for (const [alias, name] of Object.entries(cases.rooms)) {
      rooms.set(alias, (yield* api.rooms.create({ payload: { name, purpose: name } })).id)
    }
    const ids = new Map<string, SubagentId>()
    let matches = 0
    for (const [key, alias, body, expected, refs = []] of cases.steps) {
      const params = { roomId: rooms.get(alias)! }
      const selected = refs.flatMap(ref => ids.get(ref) ?? [])
      if (selected.length !== refs.length) {
        process.stdout.write(JSON.stringify({ model, suite, key, skip: "missing prerequisite", refs }) + "\n")
        continue
      }
      const before = yield* api.subagents.list({ params })
      const n = (yield* api.frontDesk.messages({ params })).length
      trace = []
      const start = Date.now()
      yield* api.frontDesk.send({ params, payload: { body, ...(selected.length ? { taskIds: selected } : {}) } })
      for (;;) {
        yield* Effect.sleep("200 millis")
        const chat = (yield* api.frontDesk.messages({ params })).slice(n)
        const after = yield* api.subagents.list({ params })
        const roomState = (yield* api.rooms.list()).find(r => r.id === params.roomId)
        const ms = Date.now() - start
        const busy = chat.length < 2 ||
          after.some(x => x.status === "pending" || x.status === "working") ||
          chat.at(-1)?.body.includes("Still checking")
        if (!failure && busy && ms < (expected === 10 ? 240000 : 90000)) continue
        const added = after.filter(x => !before.some(y => y.id === x.id))
        const changed = after.filter(x => before.some(y => y.id === x.id && x.revision !== y.revision))
        if (added.length === 1) ids.set(key, added[0]!.id)
        const calls = trace.findLast(x => x.route && !x.msg.tool_calls?.some(call => call.function.name === "check_plan"))?.msg.tool_calls ?? []
        const direct = !trace.length && chat.at(-1)?.body === before.find(y => y.id === selected[0])?.output
        const error = failure ?? (busy ? "Turn timed out" : undefined)
        const ok = error ? null : routeMatch(expected, ids, added, changed, calls, direct, chat.at(-1), before)
        const metrics = suite === "conversation" && !error
          ? interaction(key, chat.at(-1)!.body, added.length + changed.length, !!ok) : undefined
        process.stdout.write(JSON.stringify({ model, suite, key, expected, ok, metrics, error, ms, trace, chat, roomState, results: [...added, ...changed] }) + "\n")
        if (error) {
          process.stderr.write(key + " " + error + "\n")
          process.exitCode = 1
          return
        }
        if (ok) matches++
        break
      }
    }
    process.stderr.write(`${model} ${suite}: ${matches}/${cases.steps.length} routing matches\n`)
  }).pipe(Effect.scoped, Effect.provideService(References.MinimumLogLevel, "None")))
} finally {
  provider.stop(true)
  rmSync(dir, { recursive: true, force: true })
}
