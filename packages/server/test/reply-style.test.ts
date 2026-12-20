import { RoomId, type ServerEvent } from "@atelier/protocol"
import { expect, test } from "bun:test"
import { ConfigProvider, Effect, Layer, ManagedRuntime, PubSub } from "effect"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { proposal } from "../src/ai/proposals.ts"
import { Provider, type ChatMessage, type ToolCall } from "../src/ai/provider.ts"
import { AiSettingsStore } from "../src/ai/settings.ts"
import { Subagents } from "../src/ai/subagents.ts"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"
import { EventBus } from "../src/events/bus.ts"
import { BREAK, liveText, splitReply } from "../src/front-desk/reply-style.ts"
import { Coordinator } from "../src/front-desk/coordinator.ts"
import { FrontDesk } from "../src/front-desk/front-desk.ts"
import { RoomDrafter } from "../src/rooms/drafter.ts"
import { Rooms } from "../src/rooms/rooms.ts"

test("a reply splits into at most three messages, without repeats, keeping code and lists whole", () => {
  expect(splitReply("Hey, what's up?")).toEqual(["Hey, what's up?"])
  expect(splitReply(`Fried rice, easily.${BREAK}Especially if that's leftover rice.`))
    .toEqual(["Fried rice, easily.", "Especially if that's leftover rice."])
  expect(splitReply(`One.\n${BREAK}\n\n${BREAK}one${BREAK}Two.`)).toEqual(["One.", "Two."])
  expect(splitReply(["a", "b", "c", "d"].join(BREAK))).toEqual(["a", "b", "c\n\nd"])
  const code = "```\nfirst\n" + BREAK + "\nsecond\n```"
  expect(splitReply(code)).toEqual([code])
  expect(splitReply(`Shopping:\n- eggs\n${BREAK}\n- rice`)).toEqual(["Shopping:\n- eggs\n- rice"])
  expect(splitReply(`Dear Sam,\n\nSee you Friday.\n\nAsha`)).toEqual(["Dear Sam,\n\nSee you Friday.\n\nAsha"])
})

test("a half-written break is never shown while the reply arrives", () => {
  const full = `Sure.${BREAK}Done.`
  for (let i = 0; i <= full.length; i++) expect("Sure.").toStartWith(liveText(full.slice(0, i)))
  expect(liveText("see [1")).toBe("see [1")
})

test("only the listed style choices can be saved", () => {
  expect(proposal("remember_style", '{"length":"short"}')).not.toBeNull()
  expect(proposal("remember_style", '{"length":"Sam has diabetes"}')).toBeNull()
  expect(proposal("remember_style", '{"note":"x"}')).toBeNull()
})

type Said = { text: string; calls?: ToolCall[] }
const call = (name: string, args: object): ToolCall =>
  ({ id: name, type: "function", function: { name, arguments: JSON.stringify(args) } })

/** The real coordinator and Front Desk on a real database; only the model is scripted. */
function boot(db: string, script: (last: string) => Said | Promise<Said>, pace = 0) {
  const requests: ChatMessage[][] = []
  const provider = Layer.succeed(Provider, {
    disconnected: "disconnected",
    route: async (_key, _model, messages) => (requests.push([...messages]), [call("clarify", { question: "What is it for?" })]),
    complete: async () => ({ content: null, calls: [] }),
    stream: async (_key, _model, messages, tools, onText) => {
      requests.push([...messages])
      const last = messages.at(-1)!.content ?? ""
      // Script the opening and chat. Echo setup notes after the person replies.
      const said = tools.length || messages.length === 2 ? await script(last) : { text: (JSON.parse(last) as { notes: string }).notes }
      for (let i = 0; i < said.text.length; i += 3) onText(said.text.slice(i, i + 3))
      return { text: said.text, calls: said.calls ?? [] }
    }
  })
  const core = Layer.mergeAll(AiSettingsStore.layer, Subagents.layer).pipe(
    Layer.provideMerge(Rooms.layer),
    Layer.provideMerge(EventBus.layer),
    Layer.provideMerge(databaseLayer(migrations))
  )
  const runtime = ManagedRuntime.make(FrontDesk.layer.pipe(
    Layer.provide(Coordinator),
    Layer.provide([provider, RoomDrafter.placeholder]),
    Layer.provideMerge(core),
    Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({
      ATELIER_DB: db, OPENROUTER_API_KEY: "key", ATELIER_REPLY_PACE_MS: String(pace)
    }))),
    Layer.orDie
  ))
  const events: ServerEvent[] = []
  const listening = Promise.withResolvers<void>()
  runtime.runFork(Effect.scoped(Effect.gen(function*() {
    const subscription = yield* (yield* EventBus).subscribe
    listening.resolve()
    while (true) events.push(yield* PubSub.take(subscription))
  })))
  const room = async (name: string, purpose: string) => {
    await listening.promise
    return (await runtime.runPromise(Rooms.use((r) => r.create(name, purpose)))).id
  }
  const thread = (id: RoomId) => runtime.runPromise(FrontDesk.use((f) => f.messages(id)))
  const settled = async (id: RoomId) => {
    for (let i = 0; i < 300; i++) {
      await Bun.sleep(5)
      if ((await runtime.runPromise(Rooms.use((r) => r.find(id)))).status === "ready") break
    }
    await Bun.sleep(5 + pace * 3)
  }
  const send = (id: RoomId, body: string) => runtime.runPromise(FrontDesk.use((f) => f.send(id, { body })))
  const say = async (id: RoomId, body: string) => {
    const prompt = await send(id, body)
    await settled(id)
    return (await thread(id)).filter((m) => m.replyTo === prompt.id).map((m) => m.body)
  }
  const system = () => requests.at(-1)![0]!.content!
  return { runtime, requests, events, room, thread, send, say, settled, system }
}

const newDb = () => join(mkdtempSync(join(tmpdir(), "atelier-reply-style-")), "atelier.db")

const examples: Record<string, string> = {
  "hey": "Hey, what's up?",
  "no idea what to cook": "What's in the fridge?",
  "eggs rice vegetables": `Fried rice, easily.${BREAK}Especially if that's leftover rice.`
}

test("casual talk stays talk: short replies, two real messages, no work started, room voice carried", async () => {
  const app = boot(newDb(), (last) => ({ text: examples[last] ?? "ok" }))
  try {
    const kitchen = await app.room("Kitchen", "Cooking at home")
    expect(await app.say(kitchen, "hey")).toEqual(["Hey, what's up?"])
    expect(await app.say(kitchen, "no idea what to cook")).toEqual(["What's in the fridge?"])
    expect(await app.say(kitchen, "eggs rice vegetables")).toEqual(["Fried rice, easily.", "Especially if that's leftover rice."])
    // The follow-up is read against what was said before it.
    expect(app.requests.at(-1)!.map((m) => m.content)).toContain("What's in the fridge?")
    const prompt = app.system()
    for (const wanted of ["You are the Front Desk of Atelier", "Hey, what's up?", "What's in the fridge?", "casual remark", "unfinished thought",
      "A question", "A correction", "A request to make", "not a request for work", '"purpose":"Cooking at home"']) {
      expect(prompt).toContain(wanted)
    }
    expect(await app.runtime.runPromise(Subagents.use((s) => s.list(kitchen)))).toEqual([])
    const streamed = app.events.flatMap((e) => e._tag === "MessageDelta" ? [e.delta] : []).join("")
    expect(streamed).not.toContain("[")
    expect(streamed).toContain("Fried rice, easily.")

    const research = await app.room("Papers", "Research on sleep studies")
    await app.say(research, "hey")
    expect(app.system()).toContain('"purpose":"Research on sleep studies"')
    expect(app.system()).toContain("precise and careful")
    expect(app.system()).not.toContain('This room: {"name":"Kitchen"')
  } finally {
    await app.runtime.dispose()
  }
})

test("room setup and returning notes speak with the same voice", async () => {
  const app = boot(newDb(), () => ({ text: "What are you planning?" }))
  try {
    const id = await app.room("New room", "")
    await app.runtime.runPromise(FrontDesk.use((f) => f.greet(id)))
    await app.settled(id)
    expect(app.system()).toContain("You are the Front Desk of Atelier")
    expect(await app.thread(id)).toMatchObject([{ body: "What are you planning?", setup: "purpose" }])
    await app.say(id, "something")
    expect(app.system()).toContain("You are the Front Desk of Atelier")
    expect((await app.thread(id)).at(-1)?.body).toBe("What is it for?")
  } finally {
    await app.runtime.dispose()
  }
})

test("a late opening never interrupts the first message", async () => {
  const opening = Promise.withResolvers<Said>()
  const app = boot(newDb(), () => opening.promise)
  try {
    const id = await app.room("New room", "")
    await app.runtime.runPromise(FrontDesk.use((f) => f.greet(id)))
    await app.send(id, "something")
    opening.resolve({ text: "What are you planning?" })
    await app.settled(id)
    expect((await app.thread(id)).map(m => m.body)).toEqual(["something", "What is it for?"])
  } finally {
    await app.runtime.dispose()
  }
})

test("a message sent between two parts of a reply lands after the whole reply", async () => {
  const app = boot(newDb(), (last) => ({ text: last === "first" ? `a${BREAK}b` : "c" }), 60)
  try {
    const id = await app.room("Home", "")
    await app.send(id, "first")
    while (!app.events.some((e) => e._tag === "MessageAdded" && e.message.body === "a")) await Bun.sleep(1)
    await app.send(id, "second")
    await app.settled(id)
    expect((await app.thread(id)).map((m) => m.body)).toEqual(["first", "a", "b", "second", "c"])
  } finally {
    await app.runtime.dispose()
  }
})

const corrections = (last: string): Said =>
  last === "shorter please" ? { text: "Got it.", calls: [call("remember_style", { length: "short" })] }
  : last === "no jokes either" ? { text: "Sure.", calls: [call("remember_style", { humor: "none" })] }
  : last === "forget how I like replies" ? { text: "Forgotten.", calls: [call("remember_style", { forget: true })] }
  : { text: "ok" }

test("a correction is learned, honoured everywhere for that person, kept, private and clearable", async () => {
  const mine = newDb()
  let app = boot(mine, corrections)
  try {
    const home = await app.room("Home", "")
    const before = app.requests.length
    // Saved and answered in one message with one model turn: no double text.
    expect(await app.say(home, "shorter please")).toEqual(["Got it."])
    expect(app.requests.length).toBe(before + 1)
    await app.say(home, "no jokes either")
    await app.runtime.dispose()

    app = boot(mine, corrections)
    const work = await app.room("Work", "")
    await app.say(work, "hi")
    expect(app.system()).toContain("Keep replies short.")
    expect(app.system()).toContain("No jokes.")

    const other = boot(newDb(), corrections)
    try {
      await other.say(await other.room("Home", ""), "hi")
      expect(other.system()).not.toContain("This person has asked for")
    } finally {
      await other.runtime.dispose()
    }

    await app.say(work, "forget how I like replies")
    await app.say(work, "hi")
    expect(app.system()).not.toContain("This person has asked for")
  } finally {
    await app.runtime.dispose()
  }
})
