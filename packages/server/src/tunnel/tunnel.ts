import { OpenTunnelClient, type OpenTunnelError } from "@opentunnel/client/effect"
import { Config, Context, Effect, Layer, Option, Scope } from "effect"

/** Loopback port the tunnel forwards to; core/server.ts serves tunneled traffic here. */
export const tunnelPort = Config.Port("ATELIER_TUNNEL_PORT").pipe(Config.withDefault(4320))

export class Tunnel extends Context.Service<Tunnel, {
  /** Connects for as long as the scope lives. Returns a reader of the public address, once connected. */
  readonly open: Effect.Effect<Effect.Effect<Option.Option<string>>, OpenTunnelError | Config.ConfigError, Scope.Scope>
}>()("atelier/Tunnel") {
  static readonly noop = Layer.succeed(Tunnel, Tunnel.of({ open: Effect.succeed(Effect.succeedNone) }))

  // Nothing touches the network until open runs, so a server that never links stays offline.
  static readonly live = Layer.succeed(Tunnel, Tunnel.of({
    open: Effect.gen(function*() {
      const port = yield* tunnelPort
      const client = Context.get(yield* Layer.build(OpenTunnelClient.layer()), OpenTunnelClient)
      const connection = yield* client.tunnel.connect({ routes: { "@": `127.0.0.1:${port}` } })
      return connection.urls.pipe(Effect.map((urls) => Option.fromNullishOr(urls["@"])))
    })
  }))
}
