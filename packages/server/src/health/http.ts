import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"

export const HealthHttp = HttpApiBuilder.group(AtelierApi, "health", (handlers) =>
  Effect.succeed(handlers.handleAll({ health: () => Effect.succeed({ status: "ok" as const }) })))
