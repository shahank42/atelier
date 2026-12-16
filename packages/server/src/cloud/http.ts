import { AtelierApi, CloudForbidden, CloudLinkFailed } from "@atelier/protocol"
import { Effect, Option } from "effect"
import { HttpServerRequest } from "effect/http"
import { HttpApiBuilder } from "effect/http-api"
import { ViaTunnel } from "../auth/guard.ts"
import { CloudLink } from "./cloud.ts"

// Only the desktop app on this machine may link or unlink. Tunneled callers are remote, and a
// browser page always sends an Origin header, which the desktop app never does.
const refuseRemote = Effect.gen(function*() {
  const tunneled = yield* ViaTunnel
  const request = yield* HttpServerRequest.HttpServerRequest
  if (tunneled || request.headers.origin !== undefined) return yield* new CloudForbidden({})
})

// Read per request from the serving context. Typed without a requirement so the router can be built
// before the link exists. The serving context always holds CloudLink, so absence is a defect.
const cloudLink = Effect.serviceOption(CloudLink).pipe(
  Effect.flatMap(Option.match({
    onNone: () => Effect.die("CloudLink missing from the serving context"),
    onSome: Effect.succeed
  }))
)

export const CloudHttp = HttpApiBuilder.group(AtelierApi, "cloud", (handlers) =>
  Effect.succeed(handlers.handleAll({
    link: ({ payload }) =>
      Effect.gen(function*() {
        yield* refuseRemote
        const cloud = yield* cloudLink
        return yield* cloud.link(payload).pipe(
          Effect.mapError((error) => new CloudLinkFailed({ message: error.message }))
        )
      }),
    unlink: () =>
      Effect.gen(function*() {
        yield* refuseRemote
        return yield* (yield* cloudLink).unlink
      })
  })))
