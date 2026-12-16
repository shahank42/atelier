// The real Convex check behind nodes:heartbeat, nodes:setOffline and notifications:send.
import { expect, test } from "bun:test"
import { createHash } from "node:crypto"
import { nodeBySecret } from "../../convex/convex/nodes.ts"

const secret = "a".repeat(64)
const node = { signingSecretHash: createHash("sha256").update(secret).digest("hex") }

// No `auth` on the context: the check must not depend on a signed-in user.
const check = (nodeSecret: string, stored: typeof node | null = node) =>
  nodeBySecret({ db: { get: async () => stored } } as never, "node-1" as never, nodeSecret)

test("the node's secret is accepted with no user signed in", async () => {
  expect((await check(secret)).signingSecretHash).toBe(node.signingSecretHash)
})

test("a wrong or tampered secret, the stored hash, and a missing node are rejected", async () => {
  for (const wrong of ["", `${secret.slice(0, -1)}b`, `${secret}a`, node.signingSecretHash]) {
    await expect(check(wrong)).rejects.toThrow("Computer not recognized")
  }
  await expect(check(secret, null)).rejects.toThrow("Computer not recognized")
})
