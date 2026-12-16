import { BunHttpPlatform, BunServices } from "@effect/platform-bun"
import { Database } from "bun:sqlite"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer, ManagedRuntime } from "effect"
import { Etag } from "effect/http"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { CloudLink, verifyKeyFor } from "../src/cloud/cloud.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { serverWith } from "../src/core/server.ts"
import { EventBus } from "../src/events/bus.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { ReplyWriter } from "../src/front-desk/reply-writer.ts"
import { Tunnel } from "../src/tunnel/tunnel.ts"
import { FakeConvex, nodeId, secretOf } from "./fake-convex.ts"
import { signConnectToken } from "./cloud-token.ts"

const farFuture = 4_102_444_800

const freePort = () => {
  const probe = Bun.serve({ port: 0, hostname: "127.0.0.1", fetch: () => new Response() })
  const port = probe.port
  probe.stop(true)
  return port!
}

// The server's real layer, configured through a ConfigProvider so no process.env is touched.
const boot = async (env: Record<string, string>, tunnel = Tunnel.noop) => {
  const runtime = ManagedRuntime.make(
    serverWith(tunnel).pipe(
      Layer.provide([BunServices.layer, BunHttpPlatform.layer, Etag.layer, ReplyWriter.placeholder, RoomDrafter.placeholder]),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord(env)))
    )
  )
  await runtime.runPromise(Effect.void)
  return runtime
}

const at = (port: number, path: string, init: RequestInit = {}) => fetch(`http://127.0.0.1:${port}${path}`, init)

// The node's connect token for registration `gen`, signed the way Convex signs them.
const token = (gen: number) => {
  const key = verifyKeyFor(nodeId, secretOf(gen)).key
  return signConnectToken({ sub: "user-1", nodeId, iat: 1, exp: farFuture }, key)
}

const setup = async () => {
  const convex = new FakeConvex()
  const local = freePort()
  const tunnel = freePort()
  const runtime = await boot({
    PORT: String(local),
    ATELIER_TUNNEL_PORT: String(tunnel),
    ATELIER_DB: join(mkdtempSync(join(tmpdir(), "atelier-cloud-")), "atelier.db")
  })
  const linkBody = JSON.stringify({ cloudUrl: convex.url, token: "trial-token", name: "trial" })
  const json = { "content-type": "application/json" }
  const postLocal = (path: string, headers: Record<string, string> = {}, body?: string) =>
    at(local, path, { method: "POST", headers: { ...json, ...headers }, body: body ?? null })
  return { convex, local, tunnel, runtime, at, postLocal, linkBody, json, token }
}

test("linking over the local port registers the node and starts its heartbeat", async () => {
  const s = await setup()
  const res = await s.postLocal("/cloud/link", {}, s.linkBody)
  expect(res.status).toBe(200)
  expect(s.convex.registrations).toBe(1)
  expect(s.convex.online).toBe(true)
  expect(await s.convex.waitBeats(1)).toBe(true)
  await s.runtime.dispose()
  s.convex.server.stop(true)
})

test("a request carrying an Origin header cannot link or unlink", async () => {
  const s = await setup()
  const res = await s.postLocal("/cloud/link", { origin: "https://evil.example" }, s.linkBody)
  expect(res.status).toBe(403)
  expect(s.convex.registrations).toBe(0)
  await s.runtime.dispose()
  s.convex.server.stop(true)
})

test("tunneled link and unlink are refused with 403 when the token is valid, and 401 without one", async () => {
  const s = await setup()
  expect((await s.postLocal("/cloud/link", {}, s.linkBody)).status).toBe(200)
  const auth = { authorization: `Bearer ${s.token(1)}` }
  expect((await s.at(s.tunnel, "/cloud/link", { method: "POST", headers: { ...s.json, ...auth }, body: s.linkBody })).status).toBe(403)
  expect((await s.at(s.tunnel, "/cloud/unlink", { method: "POST", headers: auth })).status).toBe(403)
  expect((await s.at(s.tunnel, "/cloud/link", { method: "POST", headers: s.json, body: s.linkBody })).status).toBe(401)
  expect((await s.at(s.tunnel, "/cloud/unlink", { method: "POST" })).status).toBe(401)
  await s.runtime.dispose()
  s.convex.server.stop(true)
})

test("unlink marks the node offline and closes the tunnel port, even with an events stream open", async () => {
  const s = await setup()
  expect((await s.postLocal("/cloud/link", {}, s.linkBody)).status).toBe(200)
  const stream = await s.at(s.tunnel, "/events", { headers: { authorization: `Bearer ${s.token(1)}` } })
  expect(stream.status).toBe(200)
  const reader = stream.body!.getReader()
  await reader.read()

  const started = Date.now()
  expect((await s.postLocal("/cloud/unlink")).status).toBe(200)
  expect(Date.now() - started).toBeLessThan(5000)
  expect(s.convex.online).toBe(false)

  let closed = false
  for (let i = 0; i < 100 && !closed; i++) {
    closed = await s.at(s.tunnel, "/health").then(() => false, () => true)
    if (!closed) await Bun.sleep(10)
  }
  expect(closed).toBe(true)
  await reader.cancel().catch(() => undefined)
  await s.runtime.dispose()
  s.convex.server.stop(true)
})

test("relinking replaces the previous link: the old secret stops working and the old node goes offline", async () => {
  const s = await setup()
  expect((await s.postLocal("/cloud/link", {}, s.linkBody)).status).toBe(200)
  expect((await s.postLocal("/cloud/link", {}, s.linkBody)).status).toBe(200)
  expect(s.convex.registrations).toBe(2)
  expect(s.convex.online).toBe(true)

  const withToken = (gen: number) => s.at(s.tunnel, "/cloud/unlink", { method: "POST", headers: { authorization: `Bearer ${s.token(gen)}` } })
  expect((await withToken(1)).status).toBe(401)
  expect((await withToken(2)).status).toBe(403)
  await s.runtime.dispose()
  s.convex.server.stop(true)
})

test("shutting the server down marks the node offline", async () => {
  const s = await setup()
  expect((await s.postLocal("/cloud/link", {}, s.linkBody)).status).toBe(200)
  await s.runtime.dispose()
  expect(s.convex.online).toBe(false)
  s.convex.server.stop(true)
})

test("starts linked when both cloud environment variables are set", async () => {
  const convex = new FakeConvex()
  const runtime = await boot({
    PORT: String(freePort()),
    ATELIER_TUNNEL_PORT: String(freePort()),
    ATELIER_DB: join(mkdtempSync(join(tmpdir(), "atelier-cloud-")), "atelier.db"),
    ATELIER_CLOUD_URL: convex.url,
    ATELIER_CLOUD_TOKEN: "trial-token"
  })
  expect(convex.registrations).toBe(1)
  expect(convex.online).toBe(true)
  await runtime.dispose()
  convex.server.stop(true)
})

test("a notification is sent with the node's secret, not the user's sign-in", async () => {
  const convex = new FakeConvex()
  const config = ConfigProvider.layer(ConfigProvider.fromEnvRecord({
    ATELIER_CLOUD_URL: convex.url,
    ATELIER_CLOUD_TOKEN: "trial-token",
    ATELIER_DB: join(mkdtempSync(join(tmpdir(), "atelier-cloud-")), "atelier.db")
  }))
  const rooms = Rooms.layer.pipe(Layer.provide(EventBus.layer), Layer.provideMerge(databaseLayer(migrations)))
  const runtime = ManagedRuntime.make(CloudLink.live(Layer.empty).pipe(Layer.provide([Tunnel.noop, rooms]), Layer.provide(config)))
  await runtime.runPromise(CloudLink.use((link) => link.notify("Done", "Your room is ready")))
  expect(convex.notes).toEqual(["Done"])
  await runtime.dispose()
  convex.server.stop(true)
})

const savedRows = (db: string) => {
  const database = new Database(db, { readonly: true })
  const rows = database.query("SELECT * FROM cloud_link").all()
  database.close()
  return rows
}

// A server that was linked over HTTP and then stopped, and what is needed to start it again with no sign-in.
const linkedThenStopped = async () => {
  const convex = new FakeConvex()
  const db = join(mkdtempSync(join(tmpdir(), "atelier-cloud-")), "atelier.db")
  const local = freePort()
  const tunnel = freePort()
  const env = { PORT: String(local), ATELIER_TUNNEL_PORT: String(tunnel), ATELIER_DB: db }
  const first = await boot(env)
  const body = JSON.stringify({ cloudUrl: convex.url, token: "trial-token", name: "trial" })
  const res = await at(local, "/cloud/link", { method: "POST", headers: { "content-type": "application/json" }, body })
  expect(res.status).toBe(200)
  expect(await convex.waitBeats(1)).toBe(true)
  await first.dispose()
  expect(convex.online).toBe(false)
  const viaTunnel = () => at(tunnel, "/rooms", { headers: { authorization: `Bearer ${token(1)}` } })
  return { convex, db, env, local, viaTunnel }
}

const until = async (done: () => boolean | Promise<boolean>) => {
  for (let i = 0; i < 400; i++) {
    if (await done()) return true
    await Bun.sleep(5)
  }
  return false
}

const reachable = (request: () => Promise<Response>) => until(() => request().then((res) => res.ok, () => false))

test("a restart resumes the saved link with no sign-in and no second registration", async () => {
  const s = await linkedThenStopped()
  const second = await boot(s.env)
  expect(await s.convex.waitBeats(2)).toBe(true)
  expect(s.convex.registrations).toBe(1)
  expect(s.convex.online).toBe(true)
  expect(await reachable(s.viaTunnel)).toBe(true)
  await second.dispose()
  expect(s.convex.online).toBe(false)
  expect(savedRows(s.db)).toHaveLength(1)
  s.convex.server.stop(true)
})

test("after unlink a restart stays local", async () => {
  const s = await linkedThenStopped()
  const second = await boot(s.env)
  expect((await at(s.local, "/cloud/unlink", { method: "POST" })).status).toBe(200)
  expect(savedRows(s.db)).toHaveLength(0)
  await second.dispose()

  const beats = s.convex.beats
  const third = await boot(s.env)
  expect((await at(s.local, "/health")).ok).toBe(true)
  await expect(s.viaTunnel()).rejects.toThrow()
  expect(s.convex.beats).toBe(beats)
  expect(s.convex.online).toBe(false)
  await third.dispose()
  s.convex.server.stop(true)
})

test("a saved secret the cloud rejects is cleared and the server keeps running locally", async () => {
  const s = await linkedThenStopped()
  s.convex.revoke()
  const second = await boot(s.env)
  expect(await until(() => savedRows(s.db).length === 0)).toBe(true)
  expect(await until(() => s.viaTunnel().then(() => false, () => true))).toBe(true)
  expect((await at(s.local, "/rooms")).ok).toBe(true)
  expect(s.convex.registrations).toBe(1)
  await second.dispose()
  s.convex.server.stop(true)
})

test("an unreachable cloud keeps the saved link for later", async () => {
  const s = await linkedThenStopped()
  s.convex.server.stop(true)
  const second = await boot(s.env)
  expect(await reachable(s.viaTunnel)).toBe(true)
  expect((await at(s.local, "/rooms")).ok).toBe(true)
  await second.dispose()
  expect(savedRows(s.db)).toHaveLength(1)
})

test("a tunnel still waiting for the network holds up neither startup nor unlink", async () => {
  const s = await linkedThenStopped()
  const second = await boot(s.env, Layer.succeed(Tunnel, Tunnel.of({ open: Effect.never })))
  expect((await at(s.local, "/health")).ok).toBe(true)
  expect((await at(s.local, "/cloud/unlink", { method: "POST" })).status).toBe(200)
  expect(savedRows(s.db)).toHaveLength(0)
  await second.dispose()
  s.convex.server.stop(true)
})
