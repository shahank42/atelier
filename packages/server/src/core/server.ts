import { BunHttpPlatform, BunHttpServer, BunServices } from "@effect/platform-bun"
import { AtelierApi } from "@atelier/protocol"
import { Config, Context, Duration, Effect, Layer } from "effect"
import { Etag, HttpRouter, HttpServer } from "effect/http"
import { HttpApiBuilder } from "effect/http-api"
import { guard } from "../auth/guard.ts"
import { CloudLink } from "../cloud/cloud.ts"
import { CloudHttp } from "../cloud/http.ts"
import { EventBus } from "../events/bus.ts"
import { EventsHttp } from "../events/http.ts"
import { FrontDesk } from "../front-desk/front-desk.ts"
import { FrontDeskHttp } from "../front-desk/http.ts"
import { HealthHttp } from "../health/http.ts"
import { RoomsHttp } from "../rooms/http.ts"
import { Rooms } from "../rooms/rooms.ts"
import { Tunnel, tunnelPort } from "../tunnel/tunnel.ts"
import { databaseLayer } from "./database.ts"
import { migrations } from "./migrations.ts"

const Database = databaseLayer(migrations)

export const ApiLive = HttpApiBuilder.layer(AtelierApi).pipe(
  Layer.provide([HealthHttp, EventsHttp, RoomsHttp, FrontDeskHttp, CloudHttp]),
  Layer.provide(FrontDesk.layer),
  Layer.provideMerge(Rooms.layer),
  Layer.provide(EventBus.layer),
  Layer.provideMerge(Database)
)

const localPort = BunHttpServer.layerConfig({
  port: Config.Port("PORT").pipe(Config.withDefault(4319)),
  hostname: Config.succeed("127.0.0.1")
})

// Exists only while linked (see CloudLink.live). A live events stream would otherwise hold unlink for the
// default 20 seconds, so the tunnel listener gives in-flight requests one second before it closes them.
const tunnelListener = BunHttpServer.layerConfig({
  port: tunnelPort,
  hostname: Config.succeed("127.0.0.1"),
  gracefulShutdownTimeout: Config.succeed(Duration.seconds(1))
})

// One built API serves both listeners. Local calls need no connect token; tunneled calls need one.
export const serverWith = (tunnel: Layer.Layer<Tunnel>) =>
  Layer.unwrap(Effect.gen(function*() {
    const built = yield* Layer.build(Layer.provideMerge(ApiLive, HttpRouter.layer))
    const handler = Context.get(built, HttpRouter.HttpRouter).asHttpEffect()
    const listen = HttpServer.serve(handler, guard(true)).pipe(Layer.provide(tunnelListener))
    const cloud = CloudLink.live(listen).pipe(Layer.provide([tunnel, Layer.succeedContext(built)]))
    return HttpServer.serve(handler, guard(false)).pipe(Layer.provide(localPort), Layer.provide(cloud))
  }))

export const ServerLive = serverWith(Tunnel.live).pipe(Layer.provide([BunServices.layer, BunHttpPlatform.layer, Etag.layer]))
