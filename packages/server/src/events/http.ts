import { AtelierApi } from "@atelier/protocol"
import { Effect, Stream } from "effect"
import { HttpApiBuilder } from "effect/http-api"
import { Rooms } from "../rooms/rooms.ts"
import { EventBus } from "./bus.ts"

export const EventsHttp = HttpApiBuilder.group(AtelierApi, "events", Effect.fn(function*(handlers) {
  const bus = yield* EventBus
  const rooms = yield* Rooms
  return handlers.handleAll({
    events: () =>
      Effect.succeed(Stream.unwrap(Effect.gen(function*() {
        const subscription = yield* bus.subscribe
        const snapshot = yield* rooms.list
        return Stream.fromSubscription(subscription).pipe(Stream.prepend([{ _tag: "Connected" as const, rooms: snapshot }]))
      })))
  })
}))
