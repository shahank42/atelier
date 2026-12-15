import { BunHttpServer } from "@effect/platform-bun"
import { AtelierApi } from "@atelier/protocol"
import { Config, Layer } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiBuilder } from "effect/http-api"
import { EventBus } from "../events/bus.ts"
import { EventsHttp } from "../events/http.ts"
import { FrontDesk } from "../front-desk/front-desk.ts"
import { FrontDeskHttp } from "../front-desk/http.ts"
import { HealthHttp } from "../health/http.ts"
import { RoomsHttp } from "../rooms/http.ts"
import { Rooms } from "../rooms/rooms.ts"
import { databaseLayer } from "./database.ts"
import { migrations } from "./migrations.ts"

const Database = databaseLayer(migrations)

export const ApiLive = HttpApiBuilder.layer(AtelierApi).pipe(
  Layer.provide([HealthHttp, EventsHttp, RoomsHttp, FrontDeskHttp]),
  Layer.provide(FrontDesk.layer),
  Layer.provideMerge(Rooms.layer),
  Layer.provide([EventBus.layer, Database])
)

export const ServerLive = HttpRouter.serve(ApiLive).pipe(
  Layer.provide(BunHttpServer.layerConfig({
    port: Config.Port("PORT").pipe(Config.withDefault(4319)),
    hostname: Config.succeed("127.0.0.1")
  }))
)
