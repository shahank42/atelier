import { createHmac } from "node:crypto"

// Signs a connect token the way Convex does: HS256 with the node's signingSecretHash as the key.
export const signConnectToken = (claims: Record<string, unknown>, key: string) => {
  const head = Buffer.from(JSON.stringify({ alg: "HS256", typ: "JWT" })).toString("base64url")
  const body = Buffer.from(JSON.stringify(claims)).toString("base64url")
  const sig = createHmac("sha256", key).update(`${head}.${body}`).digest("base64url")
  return `${head}.${body}.${sig}`
}
