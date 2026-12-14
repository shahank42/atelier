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

const build = Bun.spawnSync(["cargo", "build", "-p", "atelier-desktop"], { cwd: join(root, "client"), stdio: ["ignore", "inherit", "inherit"] })
if (build.exitCode !== 0) fail("cargo build failed")

const server = Bun.spawn(["bun", join(root, "packages/server/src/main.ts")], {
  env: { ...process.env, PORT: String(port), ATELIER_DB: join(work, "atelier.db") },
  stdout: "ignore",
  stderr: "inherit"
})

try {
  const deadline = Date.now() + 10_000
  while (!(await fetch(`${api}/health`).then((r) => r.ok, () => false))) {
    if (Date.now() > deadline) fail("server never became healthy")
    await Bun.sleep(100)
  }

  const prefs = join(work, "prefs.json")
  const shot = join(work, "round-trip.png")
  const tree = join(work, "tree.json")
  const desktop = Bun.spawnSync([
    join(root, "client/target/debug/atelier-desktop"),
    "--script", join(root, "client/apps/desktop/scripts/round-trip.json"),
    "--snap", shot,
    "--tree", tree
  ], { env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: prefs }, stdio: ["ignore", "inherit", "inherit"] })
  if (desktop.exitCode !== 0) fail(`headless run exited with ${desktop.exitCode}`)

  const settingsShot = join(work, "settings.png")
  const settings = Bun.spawnSync([
    join(root, "client/target/debug/atelier-desktop"),
    "--scene", "light",
    "--script", join(root, "client/apps/desktop/scripts/settings.json"),
    "--snap", settingsShot
  ], { env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: prefs }, stdio: ["ignore", "inherit", "inherit"] })
  if (settings.exitCode !== 0) fail(`settings run exited with ${settings.exitCode}`)
  const saved = JSON.parse(readFileSync(prefs, "utf8")) as { appearance?: string; zoom?: number }
  if (saved.appearance !== "dark" || saved.zoom !== 1.25) {
    fail(`Ctrl+, then Dark then Ctrl+= twice should save dark at 1.25, got ${JSON.stringify(saved)}`)
  }

  const dump = JSON.parse(readFileSync(tree, "utf8")) as { warnings: Array<unknown> }
  const rendered = new Set<string>()
  JSON.stringify(dump, (key, value) => {
    if ((key === "text" || key === "name") && typeof value === "string") rendered.add(value)
    return value
  })
  for (const expected of ["Travel", "Finances", "Home", "Garden", "Needs You", "Plant tomatoes in May", "[placeholder reply] Saved to Garden.", "Connected", "Ready"]) {
    if (!rendered.has(expected)) fail(`tree is missing "${expected}"`)
  }
  if (dump.warnings.length > 0) fail(`layout warnings: ${JSON.stringify(dump.warnings)}`)

  const rooms = (await (await fetch(`${api}/rooms`)).json()) as Array<{ id: string; name: string; status: string }>
  const garden = rooms.find((room) => room.name === "Garden") ?? fail("Garden was not persisted")
  if (garden.status !== "ready") fail(`Garden is ${garden.status}, expected ready`)
  const thread = (await (await fetch(`${api}/rooms/${garden.id}/messages`)).json()) as Array<{ author: string; body: string }>
  const authors = thread.map((message) => message.author).join(",")
  if (authors !== "you,front_desk" || thread[0]?.body !== "Plant tomatoes in May") fail(`unexpected thread ${JSON.stringify(thread)}`)

  mkdirSync(artifacts, { recursive: true })
  copyFileSync(shot, join(artifacts, "desktop-round-trip.png"))
  copyFileSync(tree, join(artifacts, "desktop-round-trip.tree.json"))
  copyFileSync(settingsShot, join(artifacts, "desktop-settings.png"))
  process.stdout.write(`desktop e2e: ok (screenshot at .artifacts/desktop-round-trip.png)\n`)
} finally {
  server.kill()
}
