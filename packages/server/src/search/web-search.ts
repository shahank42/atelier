import { ReadSkill } from "../ai/proposals.ts"
import { Config, Effect, Schema, Stream } from "effect"
import { Tool, Toolkit } from "effect/ai"
import { SqlClient } from "effect/sql"
import type { RoomId } from "@atelier/protocol"
import type { ToolCall } from "../ai/provider.ts"
import { readSkill } from "../skills/skills.ts"

const WebSearch = Tool.make("web_search", {
  description: "Search the public web. Returns page titles, URLs and excerpts.",
  parameters: Schema.Struct({ query: Schema.Trimmed.check(Schema.isMinLength(1), Schema.isMaxLength(400)) }),
  success: Schema.String
})
const Research = Toolkit.make(WebSearch, ReadSkill)

export const researchTools = (skills: boolean) => (skills ? [WebSearch, ReadSkill] : [WebSearch]).map((tool) => ({
  type: "function",
  function: { name: tool.name, description: tool.description, parameters: Tool.getJsonSchema(tool) }
}))

export const isResearch = (name: string): name is "web_search" | "read_skill" => Object.hasOwn(Research.tools, name)

const searchFailed = "Search is unavailable right now. Answer without it and say what you couldn't check."

// Firecrawl's search API. Without a key, search reports itself unavailable; there is deliberately no fallback.
const searchFirecrawl = (query: string) => Effect.gen(function*() {
  const key = yield* Config.String("FIRECRAWL_API_KEY")
  const url = yield* Config.String("FIRECRAWL_URL").pipe(Config.withDefault("https://api.firecrawl.dev/v2/search"))
  const body = yield* Effect.tryPromise(async (signal) => {
    const response = await fetch(url, {
      method: "POST", signal,
      headers: { authorization: `Bearer ${key}`, "content-type": "application/json" },
      body: JSON.stringify({ query, limit: 5 })
    })
    if (!response.ok) throw new Error(String(response.status))
    return await response.json() as { data?: { web?: Array<{ title?: string; url?: string; description?: string }> } }
  })
  const text = (body.data?.web ?? [])
    .map((r) => `Title: ${r.title ?? ""}\nURL: ${r.url ?? ""}\n${r.description ?? ""}`).join("\n\n")
  return text.trim() ? text.slice(0, 8000) : searchFailed
}).pipe(Effect.timeout("20 seconds"), Effect.orElseSucceed(() => searchFailed))

/** Runs one research call. Every failure comes back as text the model can act on. */
export const runResearch = (roomId: RoomId, call: ToolCall) => Effect.gen(function*() {
  const { name, arguments: raw } = call.function
  if (!isResearch(name) || raw.length > 4000) return "Not available. Use a listed tool with valid arguments."
  const sql = yield* SqlClient.SqlClient
  const kit = yield* Research.pipe(Effect.provide(Research.toLayer({
    web_search: ({ query }) => searchFirecrawl(query),
    read_skill: (params) => readSkill(roomId, params.name).pipe(
      Effect.provideService(SqlClient.SqlClient, sql))
  })))
  const stream = yield* kit.handle(name, JSON.parse(raw) as Schema.Json)
  const results = yield* Stream.runCollect(stream)
  return String(results.at(-1)!.result)
}).pipe(Effect.catchCause(() => Effect.succeed("That didn't work. Check the arguments or continue without it.")))
