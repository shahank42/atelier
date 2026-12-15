import { mkdirSync, mkdtempSync, readFileSync, copyFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

const root = join(import.meta.dir, "..")
const work = mkdtempSync(join(tmpdir(), "atelier-desktop-e2e-"))
const artifacts = join(root, ".artifacts")
const port = 4300 + Math.floor(Math.random() * 600)
const api = `http://127.0.0.1:${port}`

const fail = (message: string): never => {
  throw new Error(`desktop e2e: ${message}`)
}

const build = Bun.spawnSync(["cargo", "build", "--workspace"], { cwd: join(root, "client"), stdio: ["ignore", "inherit", "inherit"] })
if (build.exitCode !== 0) fail("cargo build failed")

const server = Bun.spawn(["bun", join(root, "packages/server/src/main.ts")], {
  env: { ...process.env, PORT: String(port), ATELIER_DB: join(work, "atelier.db") },
  stdout: "ignore",
  stderr: "inherit"
})

const rendered = (path: string): { texts: Set<string>; warnings: Array<unknown> } => {
  const dump = JSON.parse(readFileSync(path, "utf8")) as { warnings: Array<unknown> }
  const texts = new Set<string>()
  JSON.stringify(dump, (key, value) => {
    if ((key === "text" || key === "name") && typeof value === "string") texts.add(value)
    return value
  })
  return { texts, warnings: dump.warnings }
}

try {
  const deadline = Date.now() + 10_000
  while (!(await fetch(`${api}/health`).then((r) => r.ok, () => false))) {
    if (Date.now() > deadline) fail("server never became healthy")
    await Bun.sleep(100)
  }

  const prefs = join(work, "prefs.json")
  const desktop = (label: string, args: string[]): void => {
    const run = Bun.spawnSync([join(root, "client/target/debug/atelier-desktop"), ...args], {
      env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: prefs },
      stdio: ["ignore", "inherit", "inherit"]
    })
    if (run.exitCode !== 0) fail(`${label} run exited with ${run.exitCode}`)
  }
  const script = (name: string): string => join(root, "client/apps/desktop/scripts", name)

  const shot = join(work, "round-trip.png")
  const tree = join(work, "tree.json")
  desktop("round-trip", ["--script", script("round-trip.json"), "--snap", shot, "--tree", tree])

  const roundTrip = rendered(tree)
  for (const expected of ["Travel", "Finances", "Home", "Garden", "Needs You", "Plant tomatoes in May", "[placeholder reply] Saved to Garden.", "Connected", "Ready"]) {
    if (!roundTrip.texts.has(expected)) fail(`tree is missing "${expected}"`)
  }
  if (roundTrip.warnings.length > 0) fail(`layout warnings: ${JSON.stringify(roundTrip.warnings)}`)

  const rooms = (await (await fetch(`${api}/rooms`)).json()) as Array<{ id: string; name: string; purpose: string; status: string }>
  const garden = rooms.find((room) => room.name === "Garden") ?? fail("Garden was not persisted")
  if (garden.status !== "ready") fail(`Garden is ${garden.status}, expected ready`)
  if (garden.purpose !== "Keep track of the garden") {
    fail(`Garden's purpose is ${JSON.stringify(garden.purpose)}, expected "Keep track of the garden"`)
  }
  const thread = (await (await fetch(`${api}/rooms/${garden.id}/messages`)).json()) as Array<{ author: string; body: string }>
  const authors = thread.map((message) => message.author).join(",")
  if (authors !== "you,front_desk" || thread[0]?.body !== "Plant tomatoes in May") fail(`unexpected thread ${JSON.stringify(thread)}`)

  const newRoomShot = join(work, "new-room.png")
  desktop("new room", ["--scene", "new-room", "--snap", newRoomShot])

  const reviewShot = join(work, "new-room-review.png")
  const reviewTree = join(work, "new-room-review.tree.json")
  desktop("new room review", ["--script", script("new-room-review.json"), "--snap", reviewShot, "--tree", reviewTree])
  const review = rendered(reviewTree)
  if (!review.texts.has("Keep this room")) fail(`review step is missing "Keep this room": ${JSON.stringify([...review.texts])}`)
  if (review.warnings.length > 0) fail(`layout warnings: ${JSON.stringify(review.warnings)}`)

  const menuTree = join(work, "menu-new-room.tree.json")
  desktop("menu new room", ["--script", script("menu-new-room.json"), "--tree", menuTree])
  if (!rendered(menuTree).texts.has("Nothing is saved until you press Keep")) fail("File > New room in the app menu did not open the new-room dialog")

  const settingsShot = join(work, "settings.png")
  desktop("settings", ["--scene", "light", "--script", script("settings.json"), "--snap", settingsShot])
  const saved = JSON.parse(readFileSync(prefs, "utf8")) as { appearance?: string; zoom?: number }
  if (saved.appearance !== "dark" || saved.zoom !== 1.25) {
    fail(`Ctrl+, then Dark then Ctrl+= twice should save dark at 1.25, got ${JSON.stringify(saved)}`)
  }

  // Motion gate: each interaction must add no animating frames over an idle baseline with the same timeline.
  const motionFrames = (name: string): { animating: number; frames: number } => {
    const run = Bun.spawnSync([join(root, "client/target/debug/atelier-desktop"), "--script", script(`motion-${name}.json`)], {
      env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: prefs },
      stdout: "pipe",
      stderr: "pipe"
    })
    const log = `${run.stdout.toString()}${run.stderr.toString()}`
    process.stderr.write(log.split("\n").filter((line) => line.startsWith("rune: ")).join("\n") + "\n")
    if (run.exitCode !== 0) fail(`motion ${name} run exited with ${run.exitCode}`)
    const animating = /rune: animating frames (\d+)/.exec(log) ?? fail(`motion ${name} printed no animating count`)
    const frames = /rune: (\d+) frames at/.exec(log) ?? fail(`motion ${name} printed no frame count`)
    return { animating: Number(animating[1]), frames: Number(frames[1]) }
  }
  motionFrames("baseline") // warm-up: the first idle run after boot animates more frames
  const idle = motionFrames("baseline")
  // The modal's focus trap flags one frame on open and one on close; a tree diff of those frames
  // shows nothing drawn changes (the dialog lands at full opacity and size in its first frame).
  const flaggedButStill: Record<string, number> = { "new-room": 2 }
  const motionFailures: Array<string> = []
  for (const name of ["tabs", "rooms", "settings", "new-room", "menu"]) {
    const run = motionFrames(name)
    if (run.frames !== idle.frames) fail(`motion ${name} rendered ${run.frames} frames, baseline ${idle.frames}; timelines differ`)
    const extra = run.animating - idle.animating - (flaggedButStill[name] ?? 0)
    if (extra > 0) motionFailures.push(`motion ${name} has ${extra} animating frames (${run.animating} vs baseline ${idle.animating})`)
    process.stdout.write(`desktop e2e: motion ${name} adds ${extra} animating frames (${run.animating} vs baseline ${idle.animating})\n`)
  }

  if (motionFailures.length > 0) fail(motionFailures.join("; "))
  mkdirSync(artifacts, { recursive: true })
  copyFileSync(shot, join(artifacts, "desktop-round-trip.png"))
  copyFileSync(tree, join(artifacts, "desktop-round-trip.tree.json"))
  copyFileSync(settingsShot, join(artifacts, "desktop-settings.png"))
  copyFileSync(newRoomShot, join(artifacts, "desktop-new-room.png"))
  copyFileSync(reviewShot, join(artifacts, "desktop-new-room-review.png"))
  copyFileSync(reviewTree, join(artifacts, "desktop-new-room-review.tree.json"))
  process.stdout.write("desktop e2e: ok (screenshots at .artifacts/desktop-*.png)\n")
} finally {
  server.kill()
}
