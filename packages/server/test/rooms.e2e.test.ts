import { AtelierApi, type Room, type ServerEvent } from "@atelier/protocol"
import { BunHttpServer } from "@effect/platform-bun"
import { expect, test } from "bun:test"
import { Deferred, Effect, Fiber, Latch, Layer, Stream } from "effect"
import { HttpRouter } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { ApiLive } from "../src/core/server.ts"
import { ReplyWriter } from "../src/front-desk/reply-writer.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"

const bootServer = (gate: Latch.Latch) =>
  HttpRouter.serve(ApiLive).pipe(
    Layer.provide(Layer.succeed(ReplyWriter, {
      reply: (room) => gate.whenOpen(Effect.succeed(`reply from ${room.name}`))
    })),
    Layer.provide(RoomDrafter.placeholder),
    Layer.provideMerge(BunHttpServer.layerTest)
  )

const client = HttpApiClient.make(AtelierApi)

const byName = (rooms: ReadonlyArray<Room>, name: string) => {
  const room = rooms.find((candidate) => candidate.name === name)
  expect(room).toBeDefined()
  return room!
}

test("rooms persist messages, isolate rooms, and walk the ready/working lifecycle across restarts", async () => {
  process.env.ATELIER_DB = join(mkdtempSync(join(tmpdir(), "atelier-e2e-")), "atelier.db")

  const gardenRoom = await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
    const gate = yield* Latch.make(false)
    const context = yield* Layer.build(bootServer(gate))
    const api = yield* client.pipe(Effect.provide(context))

    expect(yield* api.health()).toEqual({ status: "ok" })

    const starters = yield* api.rooms.list()
    expect(starters.map((room) => [room.name, room.status])).toEqual([
      ["Travel", "ready"],
      ["Finances", "ready"],
      ["Home", "ready"]
    ])

    const connected = yield* Deferred.make<void>()
    const events = yield* Stream.unwrap(api.events()).pipe(
      Stream.tap((event) => event._tag === "Connected" ? Deferred.succeed(connected, undefined) : Effect.void),
      Stream.takeUntil((event: ServerEvent) => event._tag === "MessageAdded" && event.message.author === "front_desk"),
      Stream.runCollect,
      Effect.forkScoped
    )
    yield* Deferred.await(connected)

    const drafted = yield* api.rooms.draft({ payload: { idea: "help me plan my sister's wedding" } })
    expect(drafted.name).toBe("Plan My Sister's")
    expect(drafted.purpose).toBe("Help me plan my sister's wedding")
    expect(yield* api.rooms.list()).toEqual(starters)

    const garden = yield* api.rooms.create({ payload: { name: "Garden", purpose: "Keep track of the garden" } })
    expect(garden.status).toBe("ready")
    expect(garden.purpose).toBe("Keep track of the garden")

    const sent = yield* api.frontDesk.send({ params: { roomId: garden.id }, payload: { body: "Plant tomatoes in May" } })
    expect(sent.author).toBe("you")
    expect(byName(yield* api.rooms.list(), "Garden").status).toBe("working")

    const busy = yield* api.frontDesk.send({ params: { roomId: garden.id }, payload: { body: "Also basil" } }).pipe(Effect.flip)
    expect(busy._tag).toBe("RoomBusy")

    yield* gate.open
    const seen = yield* Fiber.join(events)
    expect(seen.map((event) => event._tag)).toEqual([
      "Connected",
      "RoomCreated",
      "RoomStatusChanged",
      "MessageAdded",
      "RoomStatusChanged",
      "MessageAdded"
    ])

    const thread = yield* api.frontDesk.messages({ params: { roomId: garden.id } })
    expect(thread.map((message) => [message.author, message.body])).toEqual([
      ["you", "Plant tomatoes in May"],
      ["front_desk", "reply from Garden"]
    ])
    expect(byName(yield* api.rooms.list(), "Garden").status).toBe("ready")
    expect(yield* api.frontDesk.messages({ params: { roomId: byName(starters, "Travel").id } })).toEqual([])

    yield* gate.close
    yield* api.frontDesk.send({ params: { roomId: garden.id }, payload: { body: "Water on Sundays" } })
    expect(byName(yield* api.rooms.list(), "Garden").status).toBe("working")
    return garden
  })))

  await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
    const gate = yield* Latch.make(true)
    const context = yield* Layer.build(bootServer(gate))
    const api = yield* client.pipe(Effect.provide(context))

    const rooms = yield* api.rooms.list()
    expect(rooms.map((room) => room.name)).toEqual(["Travel", "Finances", "Home", "Garden"])
    expect(byName(rooms, "Garden").purpose).toBe("Keep track of the garden")
    expect(rooms.filter((room) => room.name !== "Garden").map((room) => room.purpose)).toEqual(["", "", ""])

    const settled = yield* api.rooms.list().pipe(
      Effect.repeat({ until: (all) => byName(all, "Garden").status === "ready", times: 50 })
    )
    expect(byName(settled, "Garden").status).toBe("ready")

    const thread = yield* api.frontDesk.messages({ params: { roomId: gardenRoom.id } })
    expect(thread.map((message) => message.body)).toEqual([
      "Plant tomatoes in May",
      "reply from Garden",
      "Water on Sundays",
      "reply from Garden"
    ])

    const missing = yield* api.frontDesk.messages({ params: { roomId: "no-such-room" as Room["id"] } }).pipe(Effect.flip)
    expect(missing._tag).toBe("RoomNotFound")
  })))

})
