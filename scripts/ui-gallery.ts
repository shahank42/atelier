import { Database } from "bun:sqlite"
import { mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"

// Screens of the redesign, from synthetic records in the temporary E2E database. Each shot is a
// headless desktop run: a script of taps, a size, a scene, then a picture and the UI tree.
type Shot = {
  id: string
  size?: string
  scene?: string
  events?: Array<object>
  expected: Array<string>
  absent?: Array<string>
  api?: string
  // Shortens the "slow reply" timers: "slow,very slow" in milliseconds.
  replyWait?: string
  // Motion on (no ATELIER_NO_MOTION); `reduced` also turns on the system's reduce-motion
  // preference. `moving` samples the tree just after the last event and expects animation or not.
  motion?: { reduced: boolean; moving: boolean; at: number }
}

const meta = (replyTo?: string, taskIds: Array<string> = []): string => JSON.stringify(replyTo ? { replyTo, taskIds } : { taskIds })
const tap = (key: string, t: number): object => ({ t, type: "tap", key, wait_s: 10 })

// Room tile colour by row label, from a tree dump.
const fills = (path: string): Map<string, string> => {
  const nodes = (JSON.parse(readFileSync(path, "utf8")) as { elements?: Array<{ key?: string; label?: string; path: string; fill?: string }> }).elements ?? []
  const out = new Map<string, string>()
  for (const row of nodes.filter((n) => n.key?.startsWith("room-") && n.label)) {
    const tile = nodes.find((n) => n.path === `${row.path}/#0`)
    if (tile?.fill) out.set(row.label!, tile.fill)
  }
  return out
}

export async function captureRedesign(
  api: string,
  work: string,
  artifacts: string,
  binary: string,
  only?: string
): Promise<Array<string>> {
  const post = async (path: string, body: object): Promise<{ id: string }> => {
    const response = await fetch(api + path, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body)
    })
    if (!response.ok) throw Error(`ui gallery: POST ${path} ${response.status}`)
    return response.json() as Promise<{ id: string }>
  }
  for (const room of await (await fetch(api + "/rooms")).json() as Array<{ id: string }>) {
    await fetch(`${api}/rooms/${room.id}`, { method: "DELETE" })
  }
  const personal = await post("/rooms", { name: "Personal", purpose: "Planning my week, meals and errands" })
  const family = await post("/rooms", { name: "Family", purpose: "School runs and weekend plans" })
  const nutrition = await post("/rooms", { name: "Nutrition", purpose: "What I eat and how much" })
  await post("/rooms", { name: "Office", purpose: "Invoices and reminders" })
  const travel = await post("/rooms", { name: "Travel", purpose: "Trips and bookings" })
  const garden = await post("/rooms", { name: "Garden", purpose: "What to plant and when" })
  const recipes = await post("/rooms", { name: "Recipes", purpose: "Things to cook" })

  const db = new Database(join(work, "atelier.db"))
  db.run("PRAGMA busy_timeout = 5000")
  const base = Date.UTC(2026, 11, 20, 9, 41)
  const minute = 60_000
  const msg = db.prepare("INSERT INTO messages VALUES(?,?,?,?,?,?)")
  msg.run("p1", personal.id, "you", "Plan three vegetarian dinners for this week. Keep it under ₹1,500.", base, "{}")
  msg.run("p2", personal.id, "you", "Also, how much protein is in 250 g of rice?", base + 10_000, "{}")
  msg.run("p3", personal.id, "front_desk", "About **6.8 g of protein** in 250 g of cooked rice. I've got two threads going for the rest.", base + 3 * minute, meta("p2", ["g1", "g2"]))
  msg.run("p4", personal.id, "you", "And for brown rice?", base + 5 * minute, meta("p3"))
  msg.run("f1", family.id, "front_desk", "Which time works, 3:15 or 3:30?", base - 30 * minute, "{}")
  msg.run("n1", nutrition.id, "front_desk", "Logged lunch, 620 kcal.", base - 60 * minute, "{}")
  const task = db.prepare("INSERT INTO subagents(id,room_id,name,role,task,status,summary,created_at,updated_at,source_id) VALUES(?,?,?,?,?,?,?,?,?,?)")
  const tasks: Array<[string, string, string, string, number]> = [
    ["g1", "Vegetarian dinners", "working", "Pricing three recipes…", 4],
    ["g2", "Rice protein", "done", "6.8 g in 250 g cooked rice", 3],
    ["g3", "School pickup note", "needs_input", "3:15 or 3:30?", 2],
    ["g4", "Flight check-in", "failed", "The airline site didn't answer.", 8],
    ["g5", "Grocery list", "working", "Checking what's in the pantry", 6],
    ["g6", "Weekend hike packing", "done", "Monday", 40]
  ]
  for (const [id, name, status, summary, ago] of tasks) {
    task.run(id, personal.id, name, "Assistant", name, status, summary, base - 60 * minute, base + 6 * minute - ago * minute, "p2")
  }
  db.run("INSERT INTO decisions(task_id,revision,question) VALUES(?,1,?)", ["g3", "3:15 or 3:30?"])
  msg.run("t1", travel.id, "you", "Find a quiet weekend trip near the city.", base, "{}")
  msg.run("g1m", garden.id, "you", "What can I plant in December?", base, "{}")
  msg.run("g2m", garden.id, "front_desk", "I couldn’t reach the assistant. Check your connection and try again.", base + minute, meta("g1m"))
  msg.run("r1", recipes.id, "you", "A quick dal for tonight?", base, "{}")
  msg.run("r2", recipes.id, "front_desk", "Masoor dal with a garlic tadka takes about 25 minutes.", base + minute, meta("r1"))
  db.run("UPDATE rooms SET lifecycle=replace(lifecycle, 'Ready', 'Working') WHERE id=?", [travel.id])
  db.run("UPDATE rooms SET pinned=(id=?)", [personal.id])
  db.close()

  // Rooms an earlier step could not delete stay in the list; find Family by its place in it.
  const listed = await (await fetch(api + "/rooms")).json() as Array<{ id: string; pinned: boolean; createdAt: number }>
  const ordered = listed.toSorted((a, b) => Number(b.pinned) - Number(a.pinned) || a.createdAt - b.createdAt)
  const roomKey = (id: string): string => "room-" + ordered.findIndex((room) => room.id === id)
  const familyKey = roomKey(family.id)
  const waited = (id: string): Array<object> => [tap(roomKey(id), 0.3), { t: 0.6, type: "move", key: "thread-thinking", wait_s: 10 }]
  const dir = join(artifacts, "ui")
  mkdirSync(dir, { recursive: true })
  const desktop = 1440 + "x" + 900
  const phone = "390x844"
  const shots: Array<Shot> = [
    { id: "desktop-room", expected: ["Confirm", "Decline", "Personal", "Vegetarian dinners", "Rice protein", "School pickup note", "Couldn't finish", "Working", "Settled", "Message Personal"], absent: ["Front Desk"] },
    { id: "desktop-message-hover", events: [{ t: 0.4, type: "move", key: "msg-2", wait_s: 10 }], expected: ["Reply"] },
    { id: "desktop-handoff-hover", events: [{ t: 0.4, type: "move", key: "reference-p3-g1", wait_s: 10 }], expected: ["Talk to Vegetarian dinners"] },
    { id: "desktop-reply", events: [tap("reply-p3-button", 0.4)], expected: ["composer-context", "Personal"] },
    { id: "desktop-agent-target", events: [tap("reference-p3-g1", 0.4)], expected: ["To Vegetarian dinners", "Message this agent"], absent: ["Started from your message"] },
    { id: "desktop-agent-row", events: [tap("subagent-g5", 0.4)], expected: ["To Grocery list"] },
    { id: "desktop-settled-open", events: [tap("group-settled", 0.4)], expected: ["Weekend hike packing"] },
    { id: "desktop-empty-agents", events: [tap(familyKey, 0.3)], expected: ["Nothing yet", "Ask this room for something and its agents show up here."] },
    { id: "desktop-widgets", events: [tap("right-panel-tabs-1", 0.4)], expected: ["No widgets yet"] },
    { id: "desktop-typing", events: [{ t: 0.4, focus_key: "composer", wait_s: 10 }, { t: 0.5, type: "type", text: "Make Wednesday tofu", every: 0.01 }], expected: ["Make Wednesday tofu"] },
    { id: "desktop-settings", events: [{ t: 0.4, type: "key", name: ",", cmd: true }], expected: ["General", "Profile", "Assistant", "Cloud", "Appearance"] },
    { id: "desktop-rail-collapsed", events: [{ t: 0.4, type: "key", name: "b", cmd: true }], expected: ["Personal"] },
    { id: "desktop-new-room", events: [tap("new-room", 0.4)], expected: ["New room"] },
    {
      id: "desktop-room-name",
      events: [
        tap("new-room", 0.4), tap("msg-0", 0.6),
        { t: 0.7, focus_key: "composer", wait_s: 10 },
        { t: 0.8, type: "type", text: "Weekly meal planning and grocery lists for two", every: 0.01 },
        tap("send", 1.4),
        { t: 1.6, type: "move", key: "use-room-name", wait_s: 10 },
        { t: 1.8, type: "move", key: "composer", wait_s: 10 }
      ],
      expected: ["How about this?", "Weekly Meal Planning", "Weekly meal planning and grocery lists for two", "Use this"],
      absent: ["Use these details?"]
    },
    { id: "desktop-light", scene: "light", expected: ["Personal", "Message Personal"] },
    { id: "desktop-light-reply", scene: "light", events: [tap("reply-p3-button", 0.4)], expected: ["composer-context"] },
    { id: "desktop-cancel-hover", events: [{ t: 0.4, type: "move", key: "subagent-g5", wait_s: 10 }], expected: ["Cancel-g5"] },
    { id: "desktop-keyboard", events: [{ t: 0.4, focus_key: "composer", wait_s: 10 }, { t: 0.5, type: "key", name: "Tab" }, { t: 0.6, type: "key", name: "Tab" }], expected: ["composer"] },
    { id: "desktop-strip-motion", events: [tap("reply-p3-button", 0.4)], expected: ["composer-context"], motion: { reduced: false, moving: true, at: 0.52 } },
    { id: "desktop-strip-reduced", events: [tap("reply-p3-button", 0.4)], expected: ["composer-context"], motion: { reduced: true, moving: false, at: 0.52 } },
    { id: "desktop-reply-pending", events: [tap(roomKey(travel.id), 0.3)], expected: ["thread-thinking"], absent: ["Still thinking", "Taking longer"] },
    { id: "desktop-reply-slow", replyWait: "0,600000", events: waited(travel.id), expected: ["Still thinking…"] },
    { id: "desktop-reply-very-slow", replyWait: "0,0", events: waited(travel.id), expected: ["Taking longer than usual"] },
    { id: "desktop-reply-failed", events: [tap(roomKey(garden.id), 0.3)], expected: ["Couldn't reply · Retry"], absent: ["reach the assistant\"", "thread-thinking"] },
    { id: "desktop-reply-cleared", events: [tap(roomKey(recipes.id), 0.3)], expected: ["garlic tadka"], absent: ["thread-thinking", "Couldn't reply"] },
    { id: "medium-agents", size: "800x900", events: [tap("agents-toggle", 0.4)], expected: ["Agents", "School pickup note"] },
    { id: "phone-chat", size: phone, scene: "dark-phone-rooms", expected: ["Personal", "Vegetarian dinners"] },
    { id: "phone-sidebar", size: phone, scene: "dark-phone-rooms", events: [tap("back-to-rooms", 0.5)], expected: ["Atelier", "Personal", "Family", "Nutrition", "Office"] },
    { id: "phone-drawer-half", size: phone, scene: "dark-phone-rooms", events: [tap("agents-toggle", 0.4)], expected: ["School pickup note", "Working", "Settled"], absent: ["Weekend hike packing"] },
    { id: "phone-drawer-full", size: phone, scene: "dark-phone-rooms", events: [tap("agents-toggle", 0.4), tap("agents-sheet-grabber", 0.8)], expected: ["Grocery list"] },
    { id: "phone-swipe-sidebar", size: phone, scene: "dark-phone-rooms", events: [{ t: 0.5, type: "drag", key: "pushed-chat", dx: 260, dy: 2, dur: 0.25, wait_s: 10 }], expected: ["Back to the chat", "Office"] },
    { id: "phone-drawer-drag", size: phone, scene: "dark-phone-rooms", events: [tap("agents-toggle", 0.4), { t: 0.8, type: "drag", key: "agents-sheet-grabber", dx: 0, dy: -300, dur: 0.25, wait_s: 10 }], expected: ["Grocery list"] },
    { id: "phone-cancel-press", size: phone, scene: "dark-phone-rooms", events: [tap("agents-toggle", 0.4), tap("agents-sheet-grabber", 0.8), tap("subagent-g5", 1.2)], expected: ["Cancel-g5", "To Grocery list"] },
    { id: "phone-target", size: phone, scene: "dark-phone-rooms", events: [tap("reference-p3-g1", 0.4)], expected: ["To Vegetarian dinners"] }
  ]
  const ids: Array<string> = []
  for (const shot of shots) {
    if (only && !shot.id.includes(only)) continue
    const path = join(dir, shot.id)
    const script = join(work, "ui-gallery.json")
    const prefer = shot.motion?.reduced ? [{ t: 0.0, prefer: { reduce_motion: true } }] : []
    writeFileSync(script, JSON.stringify({ events: [...prefer, tap("room-0", 0.1), ...(shot.events ?? [])] }))
    const sample = shot.motion ? ["--tree-at", [shot.motion.at, shot.motion.at + 0.03].map((t) => t.toFixed(3)).join(",")] : []
    const args = ["--script", script, "--size", shot.size ?? desktop, "--snap", path + ".png", "--tree", path + ".json", ...sample]
    const env: Record<string, string | undefined> = { ...process.env, ATELIER_API: shot.api ?? api, ATELIER_PREFS: join(work, `ui-${shot.id}-prefs.json`) }
    if (shot.motion) delete env.ATELIER_NO_MOTION
    if (shot.replyWait) env.ATELIER_REPLY_WAIT_MS = shot.replyWait
    const run = Bun.spawnSync([binary, ...args, "--scene", shot.scene ?? "dark"], {
      env,
      stdio: ["ignore", "inherit", "inherit"]
    })
    if (run.exitCode !== 0) throw Error(`ui gallery: ${shot.id} exited with ${run.exitCode}`)
    const raw = readFileSync(path + ".json", "utf8")
    const tree = JSON.parse(raw) as { warnings: Array<unknown>; elements: Array<{ inert?: boolean }> }
    // Inert elements are folded away (a closed group keeps its rows mounted so it can animate shut).
    const shown = JSON.stringify(tree.elements.filter((e) => !e.inert))
    if (tree.warnings.length) throw Error(`ui gallery: ${shot.id} layout warnings ${JSON.stringify(tree.warnings).slice(0, 400)}`)
    for (const text of shot.expected) if (!raw.includes(text)) throw Error(`ui gallery: ${shot.id} is missing "${text}"`)
    for (const text of shot.absent ?? []) if (shown.includes(text)) throw Error(`ui gallery: ${shot.id} still shows "${text}"`)
    if (shot.motion) {
      const moving = [0, 1].some((i) => (JSON.parse(readFileSync(`${path}.${i}.json`, "utf8")) as { animating: boolean }).animating)
      if (moving !== shot.motion.moving) throw Error(`ui gallery: ${shot.id} expected ${shot.motion.moving ? "motion" : "no motion"}`)
    }
    ids.push(shot.id)
  }
  // Room colours follow the room, not its place: pin a new room above the others, capture
  // again, and every room keeps the tile colour it had.
  if (!only || "desktop-colors".includes(only)) {
    const before = fills(join(dir, "desktop-room.json"))
    const added = await post("/rooms", { name: "Aardvark", purpose: "A room added between runs" })
    await fetch(`${api}/rooms/${added.id}/pin`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ pinned: true }) })
    const path = join(dir, "desktop-colors-after")
    writeFileSync(join(work, "ui-gallery.json"), JSON.stringify({ events: [tap("room-0", 0.1)] }))
    Bun.spawnSync([binary, "--script", join(work, "ui-gallery.json"), "--size", desktop, "--snap", path + ".png", "--tree", path + ".json", "--scene", "dark"], {
      env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: join(work, "ui-colors-prefs.json") }, stdio: ["ignore", "ignore", "inherit"]
    })
    const after = fills(path + ".json")
    if (before.size < 3 || !after.has("Aardvark")) throw Error(`ui gallery: colour check read ${before.size} rooms before, ${after.size} after`)
    for (const [name, fill] of before) {
      if (after.get(name) !== fill) throw Error(`ui gallery: ${name} changed colour ${fill} -> ${after.get(name)} when a room was added`)
    }
    ids.push("desktop-colors-after")
  }
  writeFileSync(join(dir, "index.html"), `<!doctype html><meta charset=utf-8><title>Atelier redesign</title>
<style>body{font:15px system-ui;background:#121110;color:#ECEAE6;margin:4%}main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(560px,100%),1fr));gap:24px}img{width:100%;border-radius:10px}a{color:#8EA2FF}</style>
<h1>Atelier redesign · ${ids.length} captures</h1><main>${ids.map((id) => `<article><h3>${id}</h3><a href="${id}.png"><img src="${id}.png"></a></article>`).join("")}</main>`)
  return ids
}
