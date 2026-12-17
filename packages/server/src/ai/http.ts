import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { AiSettingsStore } from "./settings.ts"
import { Subagents } from "./subagents.ts"

export const AiSettingsHttp = HttpApiBuilder.group(AtelierApi, "aiSettings", Effect.fn(function*(handlers) {
  const settings = yield* AiSettingsStore
  return handlers.handleAll({
    get: () => settings.get,
    update: ({ payload }) => settings.update(payload)
  })
}))

export const SubagentsHttp = HttpApiBuilder.group(AtelierApi, "subagents", Effect.fn(function*(handlers) {
  const subagents = yield* Subagents
  return handlers.handleAll({
    list: ({ params }) => subagents.list(params.roomId)
  })
}))
