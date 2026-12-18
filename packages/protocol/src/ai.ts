import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"
import { RoomId, RoomNotFound } from "./rooms.ts"

export const DEFAULT_FREE_MODEL = "z-ai/glm-5.3:free"

export const SubagentId = Schema.String.pipe(Schema.brand("SubagentId"))
export type SubagentId = typeof SubagentId.Type

export const SubagentStatus = Schema.Literals(["pending", "working", "done", "failed", "blocked", "needs_input", "cancelled", "unknown"])
export type SubagentStatus = typeof SubagentStatus.Type

export class Subagent extends Schema.Class<Subagent, { readonly brand: unique symbol }>("Subagent")({
  id: SubagentId,
  roomId: RoomId,
  name: Schema.String,
  role: Schema.String,
  task: Schema.String,
  status: SubagentStatus,
  inputKind: Schema.optional(Schema.NullOr(Schema.Literal("approval"))),
  revision: Schema.optional(Schema.Int),
  sourceId: Schema.optional(Schema.NullOr(Schema.String)),
  summary: Schema.String,
  output: Schema.String,
  createdAt: Schema.Int,
  updatedAt: Schema.Int
}) {}

export const AiModelId = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(200)))

export class AiSettings extends Schema.Class<AiSettings, { readonly brand: unique symbol }>("AiSettings")({
  model: AiModelId,
  apiKeyConfigured: Schema.Boolean,
  apiKeyPreview: Schema.String
}) {}

export const UpdateAiSettingsPayload = Schema.Struct({
  apiKey: Schema.optional(Schema.String),
  clearApiKey: Schema.optional(Schema.Boolean),
  model: Schema.optional(AiModelId)
})

export class SubagentsGroup extends HttpApiGroup.make("subagents")
  .add(
    HttpApiEndpoint.get("list", "/rooms/:roomId/subagents", {
      params: { roomId: RoomId },
      success: Schema.Array(Subagent),
      error: RoomNotFound
    })
  )
{}

export class AiSettingsGroup extends HttpApiGroup.make("aiSettings")
  .add(HttpApiEndpoint.get("get", "/settings/ai", { success: AiSettings }))
  .add(
    HttpApiEndpoint.post("update", "/settings/ai", {
      payload: UpdateAiSettingsPayload,
      success: AiSettings
    })
  )
{}
