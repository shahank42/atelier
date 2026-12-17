import { BunRuntime } from "@effect/platform-bun"
import { Layer } from "effect"
import { ServerLive } from "./core/server.ts"
import { RoomDrafter } from "./rooms/drafter.ts"

Layer.launch(ServerLive.pipe(Layer.provide(RoomDrafter.placeholder))).pipe(BunRuntime.runMain)
