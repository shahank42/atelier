// Effect 4.2.1 marks its MCP transport experimental. Keep it isolated here and test against a local MCP server.
// @effect-diagnostics experimentalApiUsage:off
import { ReadSkill } from "../ai/proposals.ts"
import { Config, Effect, Layer, Schema, Stream } from "effect"
import { McpClient, McpProtocol, Tool, Toolkit } from "effect/ai"
import { FetchHttpClient } from "effect/http"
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

// Exa's hosted MCP server, used without a key. There is deliberately no paid fallback.
const searchExa = (query: string) => Effect.gen(function*() {
  const url = yield* Config.String("EXA_MCP_URL").pipe(Config.withDefault("https://mcp.exa.ai/mcp"))
  return yield* Effect.gen(function*() {
    const client = yield* McpClient.McpClient
    const tool = (yield* client.listTools()).find((t) => t.name === "web_search_exa")
    if (!tool) return searchFailed
    const result = yield* client.callTool({ tool, arguments: { query, numResults: 5 } })
    const text = result.content.flatMap((part) => part.type === "text" ? [part.text] : []).join("\n")
    return result.isError || !text.trim() ? searchFailed : text.slice(0, 8000)
  }).pipe(Effect.provide(McpClient.layerHttp({
    name: "atelier", version: "0.1.0", protocol: McpProtocol.v2025_06_18, url
  }).pipe(Layer.provide(FetchHttpClient.layer))))
}).pipe(Effect.timeout("20 seconds"), Effect.orElseSucceed(() => searchFailed))

/** Runs one research call. Every failure comes back as text the model can act on. */
export const runResearch = (roomId: RoomId, call: ToolCall) => Effect.gen(function*() {
  const { name, arguments: raw } = call.function
  if (!isResearch(name) || raw.length > 4000) return "Not available. Use a listed tool with valid arguments."
  const sql = yield* SqlClient.SqlClient
  const kit = yield* Research.pipe(Effect.provide(Research.toLayer({
    web_search: ({ query }) => searchExa(query),
    read_skill: (params) => readSkill(roomId, params.name).pipe(
      Effect.provideService(SqlClient.SqlClient, sql))
  })))
  const stream = yield* kit.handle(name, JSON.parse(raw) as Schema.Json)
  const results = yield* Stream.runCollect(stream)
  return String(results.at(-1)!.result)
}).pipe(Effect.catchCause(() => Effect.succeed("That didn't work. Check the arguments or continue without it.")))
