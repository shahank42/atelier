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
      reply: ({ room }) => gate.whenOpen(Effect.succeed(`reply from ${room.name}`))
    })),
    Layer.provide(RoomDrafter.placeholder),
    Layer.provideMerge(BunHttpServer.layerTest)
  )

const client = HttpApiClient.make(AtelierApi)

const byId = (rooms: ReadonlyArray<Room>, id: Room["id"]) => {
  const room = rooms.find((candidate) => candidate.id === id)
  expect(room).toBeDefined()
  return room!
}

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

    expect(yield* api.rooms.list()).toEqual([])
    const travel = yield* api.rooms.create({ payload: { name: "Travel", purpose: "" } })
    const starters = yield* api.rooms.list()
    expect(starters.map((room) => [room.name, room.status])).toEqual([["Travel", "ready"]])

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
    expect(yield* api.frontDesk.messages({ params: { roomId: travel.id } })).toEqual([])

    yield* gate.close
    yield* api.frontDesk.send({ params: { roomId: garden.id }, payload: { body: "Water on Sundays" } })
    const payload = { body: "Also basil", requestId: "basil" }
    const second = yield* api.frontDesk.send({ params: { roomId: garden.id }, payload })
    expect(yield* api.frontDesk.send({ params: { roomId: garden.id }, payload })).toEqual(second)
    expect(byName(yield* api.rooms.list(), "Garden").status).toBe("working")
    return garden
  })))

  await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
    const gate = yield* Latch.make(true)
    const context = yield* Layer.build(bootServer(gate))
    const api = yield* client.pipe(Effect.provide(context))

    const rooms = yield* api.rooms.list()
    expect(rooms.map((room) => room.name)).toEqual(["Travel", "Garden"])
    expect(byName(rooms, "Garden").purpose).toBe("Keep track of the garden")
    expect(rooms.filter((room) => room.name !== "Garden").map((room) => room.purpose)).toEqual([""])

    const settled = yield* api.rooms.list().pipe(
      Effect.repeat({ until: (all) => byName(all, "Garden").status === "ready", times: 50 })
    )
    expect(byName(settled, "Garden").status).toBe("ready")

    const thread = yield* api.frontDesk.messages({ params: { roomId: gardenRoom.id } })
    expect(thread.map((message) => message.body)).toEqual([
      "Plant tomatoes in May",
      "reply from Garden",
      "Water on Sundays",
      "Also basil",
      "reply from Garden",
      "reply from Garden"
    ])

    const missing = yield* api.frontDesk.messages({ params: { roomId: "no-such-room" as Room["id"] } }).pipe(Effect.flip)
    expect(missing._tag).toBe("RoomNotFound")
  })))

})

test("rooms can be pinned and deleted, but a working room cannot be deleted", async () => {
  process.env.ATELIER_DB = join(mkdtempSync(join(tmpdir(), "atelier-pin-")), "atelier.db")

  await Effect.runPromise(Effect.scoped(Effect.gen(function*() {
    const gate = yield* Latch.make(false)
    const context = yield* Layer.build(bootServer(gate))
    const api = yield* client.pipe(Effect.provide(context))

    const travel = yield* api.rooms.create({ payload: { name: "Travel", purpose: "" } })
    expect(travel.pinned).toBe(false)

    const connected = yield* Deferred.make<void>()
    const events = yield* Stream.unwrap(api.events()).pipe(
      Stream.tap((event) => event._tag === "Connected" ? Deferred.succeed(connected, undefined) : Effect.void),
      Stream.takeUntil((event: ServerEvent) => event._tag === "RoomDeleted"),
      Stream.runCollect,
      Effect.forkScoped
    )
    yield* Deferred.await(connected)

    const pinned = yield* api.rooms.pin({ params: { roomId: travel.id }, payload: { pinned: true } })
    expect(pinned.pinned).toBe(true)
    expect(byId(yield* api.rooms.list(), travel.id).pinned).toBe(true)

    const unpinned = yield* api.rooms.pin({ params: { roomId: travel.id }, payload: { pinned: false } })
    expect(unpinned.pinned).toBe(false)

    const missingPin = yield* api.rooms.pin({ params: { roomId: "no-such-room" as Room["id"] }, payload: { pinned: true } }).pipe(Effect.flip)
    expect(missingPin._tag).toBe("RoomNotFound")

    const garden = yield* api.rooms.create({ payload: { name: "Pottery", purpose: "" } })
    yield* api.frontDesk.send({ params: { roomId: garden.id }, payload: { body: "Plant tomatoes" } })
    const busy = yield* api.rooms.remove({ params: { roomId: garden.id } }).pipe(Effect.flip)
    expect(busy._tag).toBe("RoomBusy")
    expect(byId(yield* api.rooms.list(), garden.id).status).toBe("working")

    yield* gate.open
    yield* api.rooms.list().pipe(
      Effect.repeat({ until: (all) => byId(all, garden.id).status === "ready", times: 50 })
    )
    yield* api.rooms.remove({ params: { roomId: garden.id } })
    expect((yield* api.rooms.list()).some((room) => room.id === garden.id)).toBe(false)
    expect(yield* api.frontDesk.messages({ params: { roomId: garden.id } }).pipe(Effect.flip)).toMatchObject({ _tag: "RoomNotFound" })

    const seen = yield* Fiber.join(events)
    expect(seen.map((event) => event._tag)).toEqual([
      "Connected",
      "RoomUpdated",
      "RoomUpdated",
      "RoomCreated",
      "RoomStatusChanged",
      "MessageAdded",
      "RoomStatusChanged",
      "MessageAdded",
      "RoomDeleted"
    ])
    expect(seen.at(-1)).toEqual({ _tag: "RoomDeleted", roomId: garden.id })
  })))
})
