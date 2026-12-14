import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { Rooms } from "./rooms.ts"

export const RoomsHttp = HttpApiBuilder.group(AtelierApi, "rooms", Effect.fn(function*(handlers) {
  const rooms = yield* Rooms
  return handlers.handleAll({
    list: () => rooms.list,
    create: ({ payload }) => rooms.create(payload.name)
  })
}))
