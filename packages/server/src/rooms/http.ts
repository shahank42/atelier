import { AtelierApi } from "@atelier/protocol"
import { Effect } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { FrontDesk } from "../front-desk/front-desk.ts"
import { RoomDrafter } from "./drafter.ts"
import { Rooms } from "./rooms.ts"

export const RoomsHttp = HttpApiBuilder.group(AtelierApi, "rooms", Effect.fn(function*(handlers) {
  const rooms = yield* Rooms
  const drafter = yield* RoomDrafter
  const frontDesk = yield* FrontDesk
  return handlers.handleAll({
    list: () => rooms.list,
    create: ({ payload }) =>
      Effect.gen(function*() {
        const room = yield* rooms.create(payload.name, payload.purpose)
        if (payload.onboarding === true) {
          yield* frontDesk.greet(room.id).pipe(Effect.catchTag("RoomNotFound", () => Effect.void))
          return yield* rooms.find(room.id).pipe(Effect.orElseSucceed(() => room))
        }
        return room
      }),
    draft: ({ payload }) => drafter.draft(payload.idea),
    pin: ({ params, payload }) => rooms.pin(params.roomId, payload.pinned),
    remove: ({ params }) => rooms.remove(params.roomId)
  })
}))
