import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"

// Exercise the production SSE decoder and virtual chat rows. Only the event source is scripted.
export async function captureStreams(api: string, artifacts: string, work: string) {
  const response = await fetch(api + "/rooms", {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: "Weekend plans", purpose: "" })
  })
  if (!response.ok) throw Error("Could not start desktop stream fixture")
  const room = await response.json() as { id: string }
  const roomId = room.id
  const dir = join(artifacts, "front-desk")
  mkdirSync(dir, { recursive: true })
  const message = (id: string, body: string, createdAt: number, replyTo?: string) => ({
    _tag: "MessageAdded", message: { id, body, roomId, author: replyTo ? "front_desk" : "you", createdAt, replyTo }
  })
  const delta = (messageId: string, chunk: string) => ({ _tag: "MessageDelta", roomId, messageId, delta: chunk })
  const events: unknown[] = [
    { _tag: "Connected", rooms: [{ ...room, status: "working" }] },
    message("meal", "Plan a picnic lunch.", 1),
    message("train", "Find a morning train.", 2),
    delta("a", "Comparing "), delta("b", "Looking up "), delta("a", "sandwiches"), delta("b", "train times")
  ]
  const proxy = Bun.serve({
    hostname: "127.0.0.1", port: 0,
    fetch(request) {
      const path = new URL(request.url).pathname
      if (path !== "/events") return fetch(api + path)
      return new Response(new ReadableStream({
        start(controller) { controller.enqueue(new TextEncoder().encode(events.map(e => "data: " + JSON.stringify(e) + "\n\n").join(""))) }
      }), { headers: { "Content-Type": "text/event-stream" } })
    }
  })
  const shot = async (name: string, key: string, expected: string[], absent: string[]) => {
    const base = join(dir, "streaming-" + name)
    const script = join(work, "streams.json")
    writeFileSync(script, JSON.stringify({ events: [{ t: 0.2, type: "tap", key, wait_s: 8 }] }))
    const run = Bun.spawn([join(import.meta.dir, "../client/target/debug/atelier-desktop"), "--script", script,
      "--snap", base + ".png", "--tree", base + ".json"], {
      env: { ...process.env, ATELIER_API: proxy.url.origin, ATELIER_PREFS: join(work, "streams-prefs.json") },
      stderr: "inherit"
    })
    if (await run.exited !== 0) throw Error(name + " stream desktop failed")
    const tree = readFileSync(base + ".json", "utf8")
    if ((JSON.parse(tree) as { warnings: unknown[] }).warnings.length) throw Error(name + " stream layout warnings")
    for (const text of expected) if (!tree.includes(text)) throw Error(name + " missing " + text)
    for (const text of absent) if (tree.includes(text)) throw Error(name + " stale " + text)
  }
  const a = "Comparing sandwiches", b = "Looking up train times"
  const first = "Try cucumber sandwiches.", second = "The train leaves at nine."
  try {
    await shot("both", "msg-b", [a, b], [first, second])
    events.push(message("b", second, 3, "train"))
    await shot("first", "quote-b", [a, second], [b, first])
    events.push(message("a", first, 4, "meal"), { _tag: "RoomStatusChanged", roomId, status: "ready" })
    await shot("done", "quote-a", [first, second], [a, b])
    // One reply sent as two messages: the second follows on, with no quote of its own.
    events.push(message("eggs", "eggs rice vegetables", 5), message("fried", "Fried rice, easily.", 6, "eggs"),
      message("leftover", "Especially if that's leftover rice.", 7, "eggs"))
    await shot("several", "msg-leftover", ["Fried rice, easily.", "Especially if that's leftover rice."], ["quote-leftover"])
  } finally {
    await proxy.stop(true)
  }
}
