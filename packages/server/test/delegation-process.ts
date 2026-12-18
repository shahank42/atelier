import { ConfigProvider, Effect, Layer } from "effect"
import { SqlClient } from "effect/sql"
import { OpenRouterReplyWriter } from "../src/ai/openrouter.ts"
import { AiSettingsStore } from "../src/ai/settings.ts"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { FrontDesk } from "../src/front-desk/front-desk.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"
import { Rooms } from "../src/rooms/rooms.ts"

const [db, endpoint, mode] = Bun.argv.slice(2)
const bus =
  mode === "crash"
    ? Layer.effect(
        EventBus,
        Effect.gen(function* () {
          const events = yield* EventBus
          return EventBus.of({
            subscribe: events.subscribe,
            publish: (event) =>
              event._tag === "SubagentUpdated" && event.subagent.status === "pending"
                ? Effect.sync(() => {
                    process.kill(process.pid, "SIGKILL")
                  })
                : events.publish(event)
          })
        })
      ).pipe(Layer.provide(EventBus.layer))
    : EventBus.layer

const live = FrontDesk.layer.pipe(
  Layer.provide(OpenRouterReplyWriter),
  Layer.provideMerge(Layer.mergeAll(RoomDrafter.placeholder, AiSettingsStore.layer, Subagents.layer)),
  Layer.provideMerge(Rooms.layer),
  Layer.provideMerge(bus),
  Layer.provideMerge(databaseLayer(migrations)),
  Layer.provide(
    ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: db!, OPENROUTER_BASE_URL: endpoint! }))
  )
)

await Effect.runPromise(
  Effect.gen(function* () {
    const desk = yield* FrontDesk
    const rooms = yield* Rooms
    if (mode === "crash") {
      yield* (yield* AiSettingsStore).update({ apiKey: "fake-key" })
      const room = yield* rooms.create("Travel", "Plan a trip")
      const tasks = yield* Subagents
      const prior = yield* tasks.spawn(room.id, "Visa", "Travel", "Check visa")
      yield* tasks.finish(prior.id, "done", "Valid", "Until May")
      yield* desk.send(room.id, { body: "Find flights, hotels and trains. When does the visa expire?" })
      return yield* Effect.never
    }
    const sql = yield* SqlClient.SqlClient
    while (
      (yield* sql`SELECT id FROM pending_replies UNION ALL SELECT id FROM subagents WHERE status IN ('pending', 'working')`)
        .length
    )
      yield* Effect.sleep("10 millis")
  }).pipe(Effect.provide(live), Effect.timeout("5 seconds"))
)
