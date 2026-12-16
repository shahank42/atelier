// Model test: the live CloudLink (register, heartbeat, offline) against a fake Convex, and the tunnel guard it feeds.
// Run: bun run test:tear   (replay a failure with the printed `--replay tpbt1_…` command)
import { assert, choice, expect, host, test, type Choice } from "@anomaly/tear/mbt"
import { Database } from "bun:sqlite"
import { ConfigProvider, Effect, Layer, ManagedRuntime, Option } from "effect"
import { HttpServerRequest, HttpServerResponse } from "effect/http"
import { mkdtempSync } from "node:fs"
import { join } from "node:path"
import { guard } from "../src/auth/guard.ts"
import { CloudLink, verifyKeyFor } from "../src/cloud/cloud.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { Tunnel } from "../src/tunnel/tunnel.ts"
import { signConnectToken } from "./cloud-token.ts"
import { FakeConvex, nodeId, secretOf } from "./fake-convex.ts"

const farFuture = 4_102_444_800

type Mode = "valid" | "expired" | "forged" | "tampered" | "wrong-node"
type Origin = "loopback" | "tunnel" | "internet"
type Act =
  | { op: "issue"; mode: Mode }
  | { op: "request"; from: Origin; token: string | null }
  // A node restart (also how a new signing secret reaches the node): old registration offline, new one online.
  | { op: "restart" }
  // Link again while linked: the old registration goes offline and a new secret takes over.
  | { op: "link" }
  // Cloud switched off: the server runs local-only, with no verify key.
  | { op: "unlink" }
  // Restart with no sign-in: a saved link resumes, otherwise the server stays local.
  | { op: "reboot" }
  // The cloud removes the node while the server is down, then it restarts. `relink` signs in again at
  // once, racing the rejected link's cleanup.
  | { op: "revoke"; relink: boolean }
type Reply =
  | { token: string; gen: number | null }
  | { status: number; gen: number | null }
  | { gen: number | null; beat: boolean }
  | { gen: null }
  | { gen: number | null; rejectedCleared: boolean }
interface Issued { token: string; mode: Mode; gen: number | null }
interface Snap {
  /** Whether the server is linked to the cloud (has a verify key). */
  live: boolean
  /** The registration whose secret the server checks tokens with; null when unlinked. */
  gen: number | null
  registrations: number
  /** Whether Convex shows the node online. */
  online: boolean
  /** Whether the database holds a link for the next start. */
  saved: boolean
}

type Link = ReturnType<typeof CloudLink.of>

class Cloud {
  readonly convex = new FakeConvex()
  private readonly db: string
  private runtime: ManagedRuntime.ManagedRuntime<CloudLink, never> | undefined
  private service: Link | undefined
  /** The registration the server currently checks tokens with; null when unlinked. */
  private gen: number | null = null
  private queue: Promise<unknown> = Promise.resolve()

  constructor(dir: string) {
    this.db = join(dir, "atelier.db")
  }

  // Lifecycle changes run one at a time, so a restart never races another restart.
  private serial<A>(step: () => Promise<A>): Promise<A> {
    const next = this.queue.then(step)
    this.queue = next.catch(() => undefined)
    return next
  }

  private async boot(signedIn = true) {
    this.runtime = ManagedRuntime.make(this.live(signedIn))
    this.service = await this.runtime.runPromise(CloudLink.use((link) => Effect.succeed(link)))
  }

  private async stop() {
    await this.runtime?.dispose()
    this.runtime = undefined
  }

  // Config comes from a ConfigProvider per trial: its own Convex, its own database. Boot links from it.
  private live(signedIn: boolean) {
    const config = ConfigProvider.layer(ConfigProvider.fromEnvRecord({
      ATELIER_CLOUD_URL: this.convex.url,
      ...(signedIn ? { ATELIER_CLOUD_TOKEN: "trial-token" } : {}),
      ATELIER_NODE_NAME: "trial",
      ATELIER_DB: this.db
    }))
    const rooms = Rooms.layer.pipe(Layer.provide(EventBus.layer), Layer.provideMerge(databaseLayer(migrations)))
    return CloudLink.live(Layer.empty).pipe(Layer.provide([Tunnel.noop, rooms]), Layer.provide(config), Layer.orDie)
  }

  restart() {
    return this.serial(async () => {
      await this.stop()
      const before = this.convex.beats
      await this.boot()
      this.gen = this.convex.registrations
      return { gen: this.gen, beat: await this.convex.waitBeats(before + 1) }
    })
  }

  link() {
    return this.serial(async () => {
      const before = this.convex.beats
      await Effect.runPromise(this.service!.link({ cloudUrl: this.convex.url, token: "trial-token", name: "trial" }))
      this.gen = this.convex.registrations
      return { gen: this.gen, beat: await this.convex.waitBeats(before + 1) }
    })
  }

  unlink() {
    return this.serial(async () => {
      await Effect.runPromise(this.service!.unlink)
      this.gen = null
      return { gen: null }
    })
  }

  reboot() {
    return this.serial(async () => {
      await this.stop()
      const before = this.convex.beats
      await this.boot(false)
      return { gen: this.gen, beat: this.gen === null || await this.convex.waitBeats(before + 1) }
    })
  }

  revoke(relink: boolean) {
    return this.serial(async () => {
      await this.stop()
      this.convex.revoke()
      await this.boot(false)
      const link = this.service!
      if (relink) {
        await Effect.runPromise(link.link({ cloudUrl: this.convex.url, token: "trial-token", name: "trial" }))
        this.gen = this.convex.registrations
      } else {
        this.gen = null
      }
      const settled = () => Effect.runPromise(link.verifyKey).then((key) => Option.isNone(key) !== relink)
      for (let i = 0; i < 400 && !(await settled()); i++) await Bun.sleep(5)
      return { gen: this.gen, rejectedCleared: await settled() }
    })
  }

  private saved() {
    const database = new Database(this.db, { readonly: true })
    const rows = database.query("SELECT * FROM cloud_link").all()
    database.close()
    return rows.length > 0
  }

  issue(mode: Mode): Reply {
    // Read before any await, so the token is for the registration that was live when the request was made.
    const gen = this.gen
    const key = verifyKeyFor(nodeId, gen === null ? "no-secret" : secretOf(gen)).key
    const claims = { sub: "user-1", nodeId, iat: 1, exp: farFuture }
    const token = (() => {
      switch (mode) {
        case "valid": return signConnectToken(claims, key)
        case "expired": return signConnectToken({ ...claims, exp: 1 }, key)
        case "forged": return signConnectToken(claims, verifyKeyFor(nodeId, "not-the-secret").key)
        case "wrong-node": return signConnectToken({ ...claims, nodeId: "node-2" }, key)
        case "tampered": {
          const [head, , sig] = signConnectToken(claims, key).split(".")
          const body = Buffer.from(JSON.stringify({ ...claims, sub: "user-2" })).toString("base64url")
          return `${head}.${body}.${sig}`
        }
      }
    })()
    return { token, gen }
  }

  request(from: Origin, token: string | null): Promise<Reply> {
    // Captured before any await: a request is checked against the registration it started on.
    const gen = this.gen
    const link = this.service!
    const headers: Record<string, string> = token === null ? {} : { authorization: `Bearer ${token}` }
    const request = HttpServerRequest.fromWeb(new Request("http://atelier.test/rooms", { headers })).modify({
      remoteAddress: Option.some(from === "internet" ? "203.0.113.7" : "127.0.0.1")
    })
    return Effect.runPromise(
      guard(from === "tunnel")(Effect.succeed(HttpServerResponse.text("ok"))).pipe(
        Effect.provideService(HttpServerRequest.HttpServerRequest, request),
        Effect.provideService(CloudLink, link),
        Effect.map((response) => ({ status: response.status, gen }))
      )
    )
  }

  snapshot(): Snap {
    return { live: this.gen !== null, gen: this.gen, registrations: this.convex.registrations, online: this.convex.online, saved: this.saved() }
  }

  async close() {
    await this.stop()
    this.convex.server.stop(true)
  }
}

const cloud = host<Cloud, Act, Reply, Snap>({
  async open(ctx) {
    const c = new Cloud(mkdtempSync(join(ctx.dataDir, "trial-")))
    await c.restart()
    return c
  },
  act(c, a) {
    switch (a.op) {
      case "issue": return c.issue(a.mode)
      case "request": return c.request(a.from, a.token)
      case "restart": return c.restart()
      case "link": return c.link()
      case "unlink": return c.unlink()
      case "reboot": return c.reboot()
      case "revoke": return c.revoke(a.relink)
    }
  },
  observe: (c) => c.snapshot(),
  close: (c) => c.close()
})

const modes: Mode[] = ["valid", "expired", "forged", "tampered", "wrong-node"]
const origins: Origin[] = ["loopback", "tunnel", "internet"]

export default test<Act, { restarts: number; links: number; tokens: Issued[] }, { cloud: typeof cloud }>({
  id: "cloud-connect-tokens",
  maxSteps: 12,
  concurrency: 2,
  hosts: { cloud },
  state: () => ({ restarts: 0, links: 0, tokens: [] }),
  choices(w): Choice<Act>[] {
    // Without a cloud link the server is local-only and the main port is loopback; remote origins only exist when linked.
    const reachable = w.snapshots.cloud.live ? origins : origins.filter((from) => from !== "internet")
    const tokens = w.state.tokens.slice(-4)
    return [
      ...modes.map((mode) => choice<Act>({ op: "issue", mode })),
      ...reachable.flatMap((from) => [
        choice<Act>({ op: "request", from, token: null }),
        ...tokens.map((t) => choice<Act>({ op: "request", from, token: t.token }))
      ]),
      choice<Act>({ op: "restart" }),
      choice<Act>({ op: "link" }),
      choice<Act>({ op: "unlink" }),
      choice<Act>({ op: "reboot" }, 2),
      choice<Act>({ op: "revoke", relink: false }),
      choice<Act>({ op: "revoke", relink: true })
    ]
  },
  act(w, a) {
    if (a.op === "restart") w.state.restarts += 1
    if (a.op === "link" || (a.op === "revoke" && a.relink)) w.state.links += 1
    w.hosts.cloud.send(a)
  },
  reply(w, sent, reply) {
    const a = sent.action
    if (a.op === "issue") {
      const r = reply as { token: string; gen: number | null }
      w.state.tokens.push({ token: r.token, mode: a.mode, gen: r.gen })
    }
    if (a.op === "revoke") {
      assert((reply as { rejectedCleared: boolean }).rejectedCleared, "rejected-link-settles", "the rejected link was not replaced or cleared")
    }
    if (a.op === "restart" || a.op === "link" || a.op === "reboot") {
      const r = reply as { beat: boolean }
      assert(r.beat, "heartbeat-on-start", "the node registered but no heartbeat reached Convex")
    }
    if (a.op === "request") {
      const r = reply as { status: number; gen: number | null }
      if (a.from === "loopback") {
        assert(r.status === 200, "local-passes", `loopback request got ${r.status}`)
      } else if (r.gen === null) {
        assert(r.status === 401, "tunnel-without-secret-401", `${a.from} request with no secret got ${r.status}`)
      } else if (a.token === null) {
        assert(r.status === 401, "no-token-rejected", `${a.from} request without a token got ${r.status}`)
      } else {
        const issued = w.state.tokens.find((t) => t.token === a.token)!
        const admitted = issued.mode === "valid" && issued.gen === r.gen
        assert(
          r.status === (admitted ? 200 : 401),
          "remote-needs-current-valid-token",
          `${issued.mode} token from registration ${issued.gen} got ${r.status} at registration ${r.gen}`
        )
      }
    }
  },
  check(w) {
    const snap = w.snapshots.cloud
    expect(snap.registrations, "one-registration-per-start-or-link").toEqual(1 + w.state.restarts + w.state.links)
    expect(snap.gen, "checks-with-current-registration").toEqual(snap.live ? snap.registrations : null)
    expect(snap.online, "online-iff-linked").toEqual(snap.live)
    expect(snap.saved, "saved-iff-linked").toEqual(snap.live)
  }
})
