import { BunRuntime } from "@effect/platform-bun"
import { Layer } from "effect"
import { ServerLive } from "./core/server.ts"
import { ReplyWriter } from "./front-desk/reply-writer.ts"
import { RoomDrafter } from "./rooms/drafter.ts"

Layer.launch(ServerLive.pipe(Layer.provide([ReplyWriter.placeholder, RoomDrafter.placeholder]))).pipe(BunRuntime.runMain)
