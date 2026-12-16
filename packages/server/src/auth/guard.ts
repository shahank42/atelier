import { Clock, Context, Effect, Option } from "effect"
import { HttpServerRequest, HttpServerResponse } from "effect/http"
import { CloudLink } from "../cloud/cloud.ts"
import { verifyConnectToken } from "./connect-token.ts"

const isLoopback = (address: string) => address === "127.0.0.1" || address === "::1" || address === "::ffff:127.0.0.1"

const unauthorized = HttpServerResponse.text("Unauthorized", { status: 401 })

// Whether the request being handled arrived through the tunnel. Fails closed: unset means tunneled.
export const ViaTunnel = Context.Reference<boolean>("atelier/ViaTunnel", { defaultValue: () => true })

// The tunnel forwards bytes unchanged from loopback and adds no forwarded header, so a tunneled
// request looks local by address. Tunneled traffic therefore gets its own port (see core/server.ts),
// and every request on that port counts as remote. Local calls are only trusted by address.
export const guard = (tunneled: boolean) =>
<E, R>(app: Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>) => {
  const handled = app.pipe(Effect.provideService(ViaTunnel, tunneled))
  return Effect.gen(function*() {
    const request = yield* HttpServerRequest.HttpServerRequest
    const key = yield* (yield* CloudLink).verifyKey
    const local = !tunneled && Option.exists(request.remoteAddress, isLoopback)
    if (local) return yield* handled
    // No key: local-only mode trusts the local port, but tunneled traffic can never be admitted.
    if (Option.isNone(key)) return tunneled ? unauthorized : yield* handled
    const bearer = request.headers.authorization?.match(/^Bearer (.+)$/)?.[1]
    if (bearer === undefined) return unauthorized
    const now = Math.floor((yield* Clock.currentTimeMillis) / 1000)
    const admitted = yield* verifyConnectToken(bearer, key.value, now).pipe(
      Effect.as(true),
      Effect.catchTag("ConnectTokenError", () => Effect.succeed(false))
    )
    return admitted ? yield* handled : unauthorized
  })
}
