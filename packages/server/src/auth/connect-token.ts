import { createHmac, timingSafeEqual } from "node:crypto"
import { Effect, Schema } from "effect"

/** The node's verify key: its id and sha256 of its signing secret (the hex string Convex stores). */
export interface VerifyKey {
  readonly nodeId: string
  readonly key: string
}

export class ConnectTokenError extends Schema.TaggedError<ConnectTokenError, { readonly brand: unique symbol }>()("ConnectTokenError", {
  reason: Schema.Literals(["malformed", "unsupported-alg", "bad-signature", "wrong-node", "expired"])
}) {}

const Header = Schema.Struct({ alg: Schema.String })
const Claims = Schema.Struct({ sub: Schema.String, nodeId: Schema.String, iat: Schema.Finite, exp: Schema.Finite })

const readPart = (part: string): unknown => {
  try {
    return JSON.parse(Buffer.from(part, "base64url").toString("utf8"))
  } catch {
    return undefined
  }
}

const decodePart = <A, I>(schema: Schema.Codec<A, I>, part: string) =>
  Effect.fromOption(Schema.decodeUnknownOption(schema)(readPart(part))).pipe(
    Effect.mapError(() => new ConnectTokenError({ reason: "malformed" }))
  )

/** Checks a connect token the way Convex signs it: HS256, key = the node's verify key, exp in seconds. */
export const verifyConnectToken = Effect.fnUntraced(function*(token: string, expected: VerifyKey, nowSeconds: number) {
  const [head, body, sig, ...rest] = token.split(".")
  if (head === undefined || body === undefined || sig === undefined || rest.length > 0) {
    return yield* new ConnectTokenError({ reason: "malformed" })
  }
  const header = yield* decodePart(Header, head)
  if (header.alg !== "HS256") return yield* new ConnectTokenError({ reason: "unsupported-alg" })
  const want = createHmac("sha256", expected.key).update(`${head}.${body}`).digest()
  const given = Buffer.from(sig, "base64url")
  if (given.length !== want.length || !timingSafeEqual(given, want)) {
    return yield* new ConnectTokenError({ reason: "bad-signature" })
  }
  const claims = yield* decodePart(Claims, body)
  if (claims.nodeId !== expected.nodeId) return yield* new ConnectTokenError({ reason: "wrong-node" })
  if (claims.exp <= nowSeconds) return yield* new ConnectTokenError({ reason: "expired" })
  return claims
})
