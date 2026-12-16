import { expect, test } from "bun:test"
import { Effect } from "effect"
import { verifyConnectToken, type VerifyKey } from "../src/auth/connect-token.ts"
import { verifyKeyFor } from "../src/cloud/cloud.ts"
import { signConnectToken } from "./cloud-token.ts"

const now = 1_800_000_000
const node = verifyKeyFor("node-1", "a".repeat(64))
const claims = (over: Record<string, unknown> = {}) => ({ sub: "user-1", nodeId: "node-1", iat: now, exp: now + 300, ...over })

// Resolves to "ok" or the typed error's reason.
const outcome = (token: string, key: VerifyKey = node) =>
  Effect.runPromise(verifyConnectToken(token, key, now).pipe(
    Effect.as("ok"),
    Effect.catchTag("ConnectTokenError", (e) => Effect.succeed(e.reason))
  ))

test("accepts a fresh token signed with the node's verify key", async () => {
  expect(await outcome(signConnectToken(claims(), node.key))).toBe("ok")
})

test("rejects a token signed with another key", async () => {
  expect(await outcome(signConnectToken(claims(), "b".repeat(64)))).toBe("bad-signature")
})

test("rejects an expired token", async () => {
  expect(await outcome(signConnectToken(claims({ exp: now }), node.key))).toBe("expired")
})

test("rejects a token for another node even with a valid signature", async () => {
  expect(await outcome(signConnectToken(claims({ nodeId: "node-2" }), node.key))).toBe("wrong-node")
})

test("rejects alg none, with or without a signature", async () => {
  const head = Buffer.from(JSON.stringify({ alg: "none", typ: "JWT" })).toString("base64url")
  const body = Buffer.from(JSON.stringify(claims())).toString("base64url")
  expect(await outcome(`${head}.${body}.`)).toBe("unsupported-alg")
  expect(await outcome(`${head}.${body}.${signConnectToken(claims(), node.key).split(".")[2]}`)).toBe("unsupported-alg")
})

test("rejects malformed tokens", async () => {
  expect(await outcome("not-a-token")).toBe("malformed")
  expect(await outcome(`${signConnectToken(claims(), node.key)}.extra`)).toBe("malformed")
})

test("a tampered payload fails the signature check", async () => {
  const [head, , sig] = signConnectToken(claims(), node.key).split(".")
  const body = Buffer.from(JSON.stringify(claims({ exp: now + 9999 }))).toString("base64url")
  expect(await outcome(`${head}.${body}.${sig}`)).toBe("bad-signature")
})
