import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { RoomDrafter } from "./drafter.ts"
import { Rooms } from "./rooms.ts"

export const RoomsHttp = HttpApiBuilder.group(AtelierApi, "rooms", Effect.fn(function*(handlers) {
  const rooms = yield* Rooms
  const drafter = yield* RoomDrafter
  return handlers.handleAll({
    list: () => rooms.list,
    create: ({ payload }) => rooms.create(payload.name, payload.purpose),
    draft: ({ payload }) => drafter.draft(payload.idea),
    pin: ({ params, payload }) => rooms.pin(params.roomId, payload.pinned),
    remove: ({ params }) => rooms.remove(params.roomId)
  })
}))
