import { Config, Context, Effect, Exit, Layer, Option, Ref, Schedule, Schema, Scope, Semaphore } from "effect"
import { SqlClient, SqlSchema } from "effect/sql"
import { createHash } from "node:crypto"
import { hostname } from "node:os"
import type { VerifyKey } from "../auth/connect-token.ts"
import { Rooms } from "../rooms/rooms.ts"
import { Tunnel } from "../tunnel/tunnel.ts"
import { SavedLink } from "./table.ts"

export const verifyKeyFor = (nodeId: string, signingSecret: string): VerifyKey => ({
  nodeId,
  key: createHash("sha256").update(signingSecret).digest("hex")
})

export class CloudError extends Schema.TaggedError<CloudError, { readonly brand: unique symbol }>()("CloudError", {
  message: Schema.String,
  /** The cloud no longer accepts this node's secret, so retrying cannot help. */
  nodeRejected: Schema.optional(Schema.Boolean)
}) {}

export interface LinkInput {
  readonly cloudUrl: string
  readonly token: string
  readonly name?: string | undefined
}

const Registered = Schema.Struct({ nodeId: Schema.String, signingSecret: Schema.String })
const Mutation = Schema.Struct({
  status: Schema.String,
  value: Schema.optional(Schema.Unknown),
  errorMessage: Schema.optional(Schema.String),
  errorData: Schema.optional(Schema.Unknown)
})
// The ConvexError `nodeBySecret` throws in packages/convex/convex/nodes.ts. Production Convex sends it only as errorData.
const nodeRejection = "Computer not recognized"

// Convex replies are outside input: decode them, never trust their shape.
const decodeReply = <A, I>(schema: Schema.Codec<A, I>, path: string) => (value: unknown) =>
  Effect.fromOption(Schema.decodeUnknownOption(schema)(value)).pipe(
    Effect.mapError(() => new CloudError({ message: `${path}: unexpected reply` }))
  )

// `token` is the user's sign-in, needed only to register. Later calls carry the node's secret in `args`.
const convexCall = (url: string) => (path: string, args: unknown, token?: string) =>
  Effect.tryPromise({
    try: () =>
      fetch(`${url}/api/mutation`, {
        method: "POST",
        headers: { "content-type": "application/json", ...(token === undefined ? {} : { authorization: `Bearer ${token}` }) },
        body: JSON.stringify({ path, args, format: "json" })
      }).then((res) => res.json()),
    catch: (cause) => new CloudError({ message: `${path} failed: ${String(cause)}` })
  }).pipe(
    Effect.flatMap(decodeReply(Mutation, path)),
    Effect.flatMap((reply) =>
      reply.status === "success"
        ? Effect.succeed(reply.value)
        : Effect.fail(new CloudError({
          message: `${path}: ${reply.errorMessage ?? reply.status}`,
          nodeRejected: reply.errorData === nodeRejection
        }))
    )
  )

// What a linked server does as its node: check connect tokens, and call the cloud with the node's secret.
const asNodeOf = (cloudUrl: string, nodeId: string, nodeSecret: string) => {
  const convex = convexCall(cloudUrl)
  return {
    verify: verifyKeyFor(nodeId, nodeSecret),
    asNode: (path: string, args: object) => convex(path, { nodeId, nodeSecret, ...args })
  }
}

interface Linked {
  readonly scope: Scope.Closeable
  readonly verify: VerifyKey
  readonly asNode: (path: string, args: object) => Effect.Effect<unknown, CloudError>
}

export class CloudLink extends Context.Service<CloudLink, {
  /** The key this server checks connect tokens with; none when unlinked. */
  readonly verifyKey: Effect.Effect<Option.Option<VerifyKey>>
  readonly link: (input: LinkInput) => Effect.Effect<void, CloudError>
  readonly unlink: Effect.Effect<void>
  notify(title: string, body: string): Effect.Effect<void, CloudError>
}>()("atelier/CloudLink") {
  static readonly local = Layer.succeed(CloudLink, CloudLink.of({
    verifyKey: Effect.succeedNone,
    link: () => Effect.void,
    unlink: Effect.void,
    notify: () => Effect.void
  }))

  // Linking runs `listen` (the tunneled listener) and the tunnel for as long as the link lives.
  // Both close with the link's child scope, so unlink and shutdown tear them down the same way.
  // The link is also saved in the database, so the next start resumes it without a user sign-in.
  static live<E>(listen: Layer.Layer<never, E, CloudLink>) {
    return Layer.effect(
      CloudLink,
      Effect.gen(function*() {
        const scope = yield* Effect.scope
        const rooms = yield* Rooms
        const tunnel = yield* Tunnel
        const sql = yield* SqlClient.SqlClient
        const lock = yield* Semaphore.make(1)
        const current = yield* Ref.make<Option.Option<Linked>>(Option.none())

        const findSaved = SqlSchema.findOneOption({
          Request: Schema.Void,
          Result: SavedLink,
          execute: () => sql`SELECT cloud_url AS cloudUrl, node_id AS nodeId, node_secret AS nodeSecret, name FROM cloud_link`
        })
        const save = (link: typeof SavedLink.Type) =>
          sql`INSERT OR REPLACE INTO cloud_link (id, cloud_url, node_id, node_secret, name)
            VALUES (1, ${link.cloudUrl}, ${link.nodeId}, ${link.nodeSecret}, ${link.name})`
        const forget = sql`DELETE FROM cloud_link`.pipe(Effect.orDie)

        const closeCurrent = Ref.getAndSet(current, Option.none()).pipe(
          Effect.flatMap(Option.match({
            onNone: () => Effect.void,
            onSome: (linked) => Scope.close(linked.scope, Exit.void)
          }))
        )

        // Unlinks a node the cloud rejected, unless a newer link has replaced it meanwhile.
        const drop = (link: Scope.Scope) =>
          lock.withPermits(1)(Effect.gen(function*() {
            const linked = yield* Ref.get(current)
            if (Option.isNone(linked) || linked.value.scope !== link) return
            yield* Effect.logWarning("The cloud no longer recognizes this computer. It is unlinked and stays local.")
            yield* forget
            yield* closeCurrent
          }))

        // Lives as long as the current scope, like the tunnel that forwards to it.
        const listenTunneled = Effect.suspend(() =>
          Layer.build(listen.pipe(Layer.provide(Layer.succeed(CloudLink, CloudLink.of(self)))))
        )

        const heartbeats = (link: Scope.Scope, asNode: Linked["asNode"], readUrl: Effect.Effect<Option.Option<string>>) =>
          Effect.gen(function*() {
            const all = yield* rooms.list
            const tunnelUrl = yield* readUrl
            yield* asNode("nodes:heartbeat", {
              tunnelUrl: Option.getOrNull(tunnelUrl),
              activeTasksCount: all.filter((room) => room.status === "working").length
            })
          }).pipe(
            // Forked outside the link's scope: dropping the link closes the scope this heartbeat runs in.
            Effect.catchIf(
              (error) => error instanceof CloudError && error.nodeRejected === true,
              () => Effect.forkIn(drop(link), scope)
            ),
            Effect.catchCause((cause) => Effect.logWarning("heartbeat failed", cause)),
            Effect.repeat(Schedule.spaced("30 seconds"))
          )

        // Runs in the link's child scope: whatever it acquires closes when that scope does.
        const connect = Effect.fnUntraced(function*(input: LinkInput) {
          const child = yield* Effect.scope
          yield* listenTunneled
          const readUrl = yield* tunnel.open
          const name = input.name ?? hostname()
          const registered = yield* convexCall(input.cloudUrl)("nodes:register", { name, platform: process.platform }, input.token).pipe(
            Effect.flatMap(decodeReply(Registered, "nodes:register"))
          )
          const { nodeId, signingSecret: nodeSecret } = registered
          yield* save({ cloudUrl: input.cloudUrl, nodeId, nodeSecret, name })
          const node = asNodeOf(input.cloudUrl, nodeId, nodeSecret)
          yield* Effect.addFinalizer(() => node.asNode("nodes:setOffline", {}).pipe(Effect.ignore))
          yield* Effect.forkScoped(heartbeats(child, node.asNode, readUrl))
          return node
        })

        // Restarts a saved link. It connects in the background, because the tunnel waits for the network
        // and local use must not wait with it. The saved secret verifies connect tokens straight away.
        const resume = Effect.fnUntraced(function*(saved: typeof SavedLink.Type) {
          const child = yield* Scope.fork(scope, "sequential")
          const node = asNodeOf(saved.cloudUrl, saved.nodeId, saved.nodeSecret)
          yield* Scope.addFinalizer(child, node.asNode("nodes:setOffline", {}).pipe(Effect.ignore))
          yield* Ref.set(current, Option.some({ scope: child, ...node }))
          yield* Effect.gen(function*() {
            yield* listenTunneled
            const readUrl = yield* tunnel.open.pipe(
              Effect.tapError((error) => Effect.logWarning("tunnel failed, retrying", error)),
              Effect.retry(Schedule.spaced("30 seconds"))
            )
            yield* heartbeats(child, node.asNode, readUrl)
          }).pipe(
            Effect.tapCause((cause) => Effect.logWarning("could not resume the cloud link", cause)),
            Effect.provideService(Scope.Scope, child),
            Effect.forkIn(child)
          )
        })

        const self = {
          verifyKey: Ref.get(current).pipe(Effect.map(Option.map((linked) => linked.verify))),
          link: (input: LinkInput) =>
            lock.withPermits(1)(Effect.gen(function*() {
              yield* closeCurrent
              const child = yield* Scope.fork(scope, "sequential")
              const linked = yield* connect(input).pipe(
                Effect.provideService(Scope.Scope, child),
                Effect.onError(() => Scope.close(child, Exit.void))
              )
              yield* Ref.set(current, Option.some({ scope: child, ...linked }))
            })).pipe(Effect.mapError((cause) => cause instanceof CloudError ? cause : new CloudError({ message: `link failed: ${String(cause)}` }))),
          // Forget first: a process that dies mid-unlink must not reconnect on its next start.
          unlink: lock.withPermits(1)(Effect.andThen(forget, closeCurrent)),
          notify: (title: string, body: string) =>
            Ref.get(current).pipe(Effect.flatMap(Option.match({
              onNone: () => Effect.void,
              onSome: (linked) => linked.asNode("notifications:send", { title, body }).pipe(Effect.asVoid)
            })))
        }

        const nodeName = yield* Config.option(Config.String("ATELIER_NODE_NAME"))
        const url = yield* Config.option(Config.String("ATELIER_CLOUD_URL"))
        const token = yield* Config.option(Config.String("ATELIER_CLOUD_TOKEN"))
        if (Option.isNone(token)) {
          const saved = yield* findSaved(undefined)
          if (Option.isSome(saved)) yield* resume(saved.value)
        } else if (Option.isSome(url)) {
          yield* self.link({ cloudUrl: url.value, token: token.value, name: Option.getOrUndefined(nodeName) })
        }
        return CloudLink.of(self)
      })
    )
  }
}
