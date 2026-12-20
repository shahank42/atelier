// Model test: saves, removals, room deletion and restarts racing on a real SQLite file.
import type { RoomId } from "@atelier/protocol"
import { choice, expect, host, test, type Choice } from "@anomaly/tear/mbt"
import { ConfigProvider, Effect, Layer, ManagedRuntime } from "effect"
import { Database } from "bun:sqlite"
import { mkdtempSync } from "node:fs"
import { join } from "node:path"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { Rooms } from "../src/rooms/rooms.ts"
import { deleteSkill, readSkill, roomSetup, saveSkill, skillIndex } from "../src/skills/skills.ts"

const names = ["tone", "menu", "room-setup"] as const
type Name = (typeof names)[number]
type Act =
  | { op: "save"; name: Name; instructions: string }
  | { op: "remove"; name: Name }
  | { op: "deleteRoom" }
  | { op: "restart" }
interface Snap { index: string; listed: string[]; unreadable: number; orphans: number; builtIn: string; roomGone: boolean }

class App {
  runtime!: ReturnType<App["make"]>
  roomId!: RoomId
  constructor(readonly db: string) {}

  make() {
    return ManagedRuntime.make(Rooms.layer.pipe(
      Layer.provideMerge(EventBus.layer),
      Layer.provideMerge(databaseLayer(migrations)),
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: this.db }))),
      Layer.orDie
    ))
  }
}

async function actOn(app: App, a: Act): Promise<string> {
  switch (a.op) {
    case "save":
      return app.runtime.runPromise(saveSkill(app.roomId, { name: a.name, description: a.name, instructions: a.instructions }))
    case "remove":
      return app.runtime.runPromise(deleteSkill(app.roomId, a.name))
    case "deleteRoom":
      return app.runtime.runPromise(Rooms.use((r) => r.remove(app.roomId)).pipe(
        Effect.as("deleted"),
        Effect.catchTags({ RoomBusy: () => Effect.succeed("busy"), RoomNotFound: () => Effect.succeed("gone") })
      ))
    case "restart":
      await app.runtime.dispose()
      app.runtime = app.make()
      return "restarted"
  }
}

const skills = host<App, Act, string, Snap>({
  async open(ctx) {
    const app = new App(join(mkdtempSync(join(ctx.dataDir, "trial-")), "atelier.db"))
    app.runtime = app.make()
    app.roomId = (await app.runtime.runPromise(Rooms.use((r) => r.create("Home", "")))).id
    return app
  },
  act: actOn,
  async round(app, actions) {
    const replies = await Promise.all(actions.map((a) => (a.op === "restart" ? undefined : actOn(app, a))))
    for (const [i, a] of actions.entries()) if (a.op === "restart") replies[i] = await actOn(app, a)
    return replies as string[]
  },
  async observe(app) {
    const index = await app.runtime.runPromise(skillIndex(app.roomId))
    const listed = index ? index.split("\n").map((line) => line.slice(2, line.indexOf(":"))) : []
    let unreadable = 0
    for (const name of listed) {
      if (await app.runtime.runPromise(readSkill(app.roomId, name)) === "No such skill.") unreadable++
    }
    const builtIn = await app.runtime.runPromise(readSkill(app.roomId, "room-setup"))
    const roomGone = (await app.runtime.runPromise(Rooms.use((r) => r.list))).length === 0
    const db = new Database(app.db, { readonly: true })
    const orphans = (db.query("SELECT count(*) AS n FROM skills WHERE room_id NOT IN (SELECT id FROM rooms)").get() as { n: number }).n
    db.close()
    return { index, listed, unreadable, orphans, builtIn, roomGone }
  },
  close: (app) => app.runtime.dispose()
})

export default test<Act, { saves: number }, { skills: typeof skills }>({
  id: "skills",
  maxSteps: 10,
  concurrency: 2,
  hosts: { skills },
  state: () => ({ saves: 0 }),
  choices(w): Choice<Act>[] {
    return [
      ...names.map((name) => choice<Act>({ op: "save", name, instructions: `v${w.state.saves}` }, 2)),
      ...names.map((name) => choice<Act>({ op: "remove", name })),
      choice<Act>({ op: "deleteRoom" }),
      choice<Act>({ op: "restart" })
    ]
  },
  act(w, a) {
    if (a.op === "save") w.state.saves += 1
    w.hosts.skills.send(a)
  },
  check(w) {
    const snap = w.snapshots.skills
    expect(snap.builtIn, "built-in-never-changes").toEqual(roomSetup.instructions)
    expect(snap.listed.includes("room-setup"), "built-in-is-never-saved").toEqual(false)
    expect(snap.unreadable, "every-listed-skill-reads").toEqual(0)
    expect(snap.orphans, "no-orphan-skills").toEqual(0)
    if (snap.roomGone) expect(snap.index, "deleted-room-has-no-skills").toEqual("")
  }
})
