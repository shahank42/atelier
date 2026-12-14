import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { FrontDesk } from "./front-desk.ts"

export const FrontDeskHttp = HttpApiBuilder.group(AtelierApi, "frontDesk", Effect.fn(function*(handlers) {
  const frontDesk = yield* FrontDesk
  return handlers.handleAll({
    messages: ({ params }) => frontDesk.messages(params.roomId),
    send: ({ params, payload }) => frontDesk.send(params.roomId, payload.body)
  })
}))
