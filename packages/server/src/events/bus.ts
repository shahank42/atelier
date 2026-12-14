import type { ServerEvent } from "@atelier/protocol"
import { Context, Effect, Layer, PubSub, type Scope } from "effect"

export class EventBus extends Context.Service<EventBus, {
  publish(event: ServerEvent): Effect.Effect<void>
  readonly subscribe: Effect.Effect<PubSub.Subscription<ServerEvent>, never, Scope.Scope>
}>()("atelier/EventBus") {
  static readonly layer = Layer.effect(
    EventBus,
    Effect.gen(function*() {
      const bus = yield* PubSub.unbounded<ServerEvent>()
      return EventBus.of({
        publish: (event) => PubSub.publish(bus, event).pipe(Effect.asVoid),
        subscribe: PubSub.subscribe(bus)
      })
    })
  )
}
