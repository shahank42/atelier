import { captureStreams } from "./front-desk-streams.ts"
import { captureFrontDesk } from "./front-desk-gallery.ts"
import { captureRedesign } from "./ui-gallery.ts"
import { mkdirSync, mkdtempSync, readFileSync, copyFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"

const root = join(import.meta.dir, "..")
// Hover fades and drawer eases are off here: the motion gate judges layout, and pictures stay exact.
process.env.ATELIER_NO_MOTION = "1"
const work = mkdtempSync(join(tmpdir(), "atelier-desktop-e2e-"))
const artifacts = join(root, ".artifacts")
const port = 4300 + Math.floor(Math.random() * 600)
const api = `http://127.0.0.1:${port}`

const fail = (message: string): never => {
  throw new Error(`desktop e2e: ${message}`)
}

type Room = { id: string; name: string; purpose: string; status: string; pinned: boolean; createdAt: number }
type Message = { id: string; author: string; body: string; replyTo?: string; setup?: "purpose" | Pick<Room, "name" | "purpose"> }

const listRooms = async (): Promise<Array<Room>> => (await fetch(`${api}/rooms`)).json() as Promise<Array<Room>>
// The rail's order: pinned rooms first, then the rest, each by creation time.
const railOrder = (rooms: Array<Room>): Array<Room> =>
  rooms.toSorted((a, b) => Number(b.pinned) - Number(a.pinned) || a.createdAt - b.createdAt)
const settle = async <T>(read: () => Promise<T>, done: (value: T) => boolean): Promise<T> => {
  let value = await read()
  for (let i = 0; i < 20 && !done(value); i++) {
    await Bun.sleep(250)
    value = await read()
  }
  return value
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
      env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: args.includes("--snap") && args.some(path => path.includes("/front-desk/")) ? join(work,"gallery-prefs.json") : prefs },
      stdio: ["ignore", "inherit", "inherit"]
    })
    if (run.exitCode !== 0) fail(`${label} run exited with ${run.exitCode}`)
  }
  const script = (name: string): string => join(root, "client/apps/desktop/scripts", name)

  // Fresh server starts completely empty (no sample/seed rooms).
  if ((await listRooms()).length !== 0) fail("fresh server should start with 0 rooms")

  // New room creates an onboarding room and opens chat; confirming the proposal names it.
  const shot = join(work, "round-trip.png")
  const tree = join(work, "tree.json")
  desktop("round-trip", ["--script", script("round-trip.json"), "--snap", shot, "--tree", tree])

  const garden = (await listRooms()).find((room) => room.purpose === "Keep track of the garden")
    ?? fail(`no room has purpose "Keep track of the garden"`)
  if (garden.status !== "ready") fail(`${garden.name} is ${garden.status}, expected ready`)
  const thread = (await (await fetch(`${api}/rooms/${garden.id}/messages`)).json()) as Array<Message>
  const authors = thread.map((message) => message.author).join(",")
  const proposal = thread[2]?.setup
  if (authors !== "front_desk,you,front_desk,you,front_desk" || thread[1]?.body !== garden.purpose ||
      !proposal || proposal === "purpose" || proposal.name !== garden.name || proposal.purpose !== garden.purpose ||
      thread[3]?.body !== "Yes" || thread[3].replyTo !== thread[2]?.id) fail(`unexpected thread ${JSON.stringify(thread)}`)

  const greeting = "What would you like to use this room for?"
  const roundTrip = rendered(tree)
  for (const expected of [
    garden.name,
    "New room",
    "Settings",
    "Agents",
    "Widgets",
    "Nothing yet",
    greeting,
    "Keep track of the garden"
  ]) {
    if (!roundTrip.texts.has(expected)) fail(`tree is missing "${expected}"`)
  }
  if (roundTrip.texts.has("Use this")) fail("accepted name still has an active proposal")
  if (roundTrip.warnings.length > 0) fail(`layout warnings: ${JSON.stringify(roundTrip.warnings)}`)

  // Create two test rooms for multi-room E2E checks (pin, delete, context menu, phone).
  for (const name of ["Notes", "Plans"]) {
    await fetch(`${api}/rooms`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name, purpose: "" })
    })
  }

  const newRoomShot = join(work, "new-room.png")
  desktop("new room", ["--script", script("phone-new-room.json"), "--snap", newRoomShot])

  // Sidebar Settings button opens the Settings dialog box.
  const settingsBtnTree = join(work, "open-settings.tree.json")
  desktop("open settings button", ["--script", script("open-settings.json"), "--tree", settingsBtnTree])
  const settingsBtnRendered = rendered(settingsBtnTree)
  if (!settingsBtnRendered.texts.has("Appearance") || !settingsBtnRendered.texts.has("Assistant")) {
    fail("sidebar Settings button did not open the Settings dialog")
  }

  const roomMenuShot = join(work, "room-menu.png")
  desktop("room menu", ["--script", script("room-menu.json"), "--snap", roomMenuShot])

  const settingsShot = join(work, "settings.png")
  desktop("settings", ["--scene", "light", "--script", script("settings.json"), "--snap", settingsShot])
  const saved = JSON.parse(readFileSync(prefs, "utf8")) as { appearance?: string; zoom?: number }
  if (saved.appearance !== "dark" || saved.zoom !== 1.25) {
    fail(`Ctrl+, then Dark then Ctrl+= twice should save dark at 1.25, got ${JSON.stringify(saved)}`)
  }

  // Atelier Cloud page: the sign-in form, with no network (this run has no cloud address).
  const accountShot = join(work, "account.png")
  const accountTree = join(work, "account.tree.json")
  desktop("account", ["--scene", "account", "--snap", accountShot, "--tree", accountTree])
  const account = rendered(accountTree)
  for (const expected of ["Atelier Cloud", "Sign in", "Create account", "Email", "Password"]) {
    if (!account.texts.has(expected)) fail(`account page is missing "${expected}"`)
  }
  if (account.warnings.length > 0) fail(`account page layout warnings: ${JSON.stringify(account.warnings)}`)
  // Typing into the password field draws bullets: neither the tree nor the picture may show the plaintext.
  const secret = "correct-horse-9"
  const typing = join(work, "account-password.json")
  writeFileSync(typing, JSON.stringify({ events: [
    { t: 0.1, type: "tap", key: "account-password", wait_s: 10 },
    { t: 0.3, type: "type", text: secret }
  ] }))
  const maskedShot = join(work, "account-masked.png")
  const maskedTree = join(work, "account-masked.tree.json")
  desktop("account masked", ["--scene", "account", "--script", typing, "--snap", maskedShot, "--tree", maskedTree])
  const maskedRaw = readFileSync(maskedTree, "utf8")
  if (maskedRaw.includes(secret)) fail("typed password is in plaintext in the account tree")
  if (!maskedRaw.includes('"secure": true')) fail("password field is not a secure input in the account tree")
  const signedInShot = join(work, "account-signed-in.png")
  const signedInTree = join(work, "account-signed-in.tree.json")
  desktop("account signed in", ["--scene", "account-signed-in", "--snap", signedInShot, "--tree", signedInTree])
  const signedIn = rendered(signedInTree)
  for (const expected of ["YOUR COMPUTERS", "This computer", "Studio Mac", "Kitchen PC", "Online", "Offline", "Working on it", "Garden is ready", "Sign out"]) {
    if (!signedIn.texts.has(expected)) fail(`signed-in account page is missing "${expected}"`)
  }
  if (signedIn.warnings.length > 0) fail(`signed-in account layout warnings: ${JSON.stringify(signedIn.warnings)}`)

  // Phone (390x844, one screen at a time, sheets for dialogs) and medium (800x900, rail beside the room).
  const phoneRooms = ["--scene", "phone-rooms", "--size", "390x844"]
  const phoneChecked = (label: string, treePath: string, expected: Array<string | RegExp>): void => {
    const { texts, warnings } = rendered(treePath)
    for (const want of expected) {
      const found = typeof want === "string" ? texts.has(want) : [...texts].some((text) => want.test(text))
      if (!found) fail(`${label}: tree is missing ${String(want)}`)
    }
    if (warnings.length > 0) fail(`${label}: layout warnings: ${JSON.stringify(warnings)}`)
  }
  const phoneStep = (name: string, args: Array<string>, expected: Array<string | RegExp>): void => {
    const treePath = join(work, `${name}.tree.json`)
    desktop(name, [...args, "--snap", join(work, `${name}.png`), "--tree", treePath])
    phoneChecked(name, treePath, expected)
  }
  const roomName = railOrder(await listRooms())[0]?.name ?? fail("need a room for the phone checks")
  phoneStep("phone-rooms", phoneRooms, ["New room", "Settings", roomName])
  phoneStep("phone-back", [...phoneRooms, "--script", script("phone-back.json")], ["New room", "Settings"])
  phoneStep("phone-room", [...phoneRooms, "--script", script("phone-open-room.json")], [roomName])
  phoneStep("phone-new-room", [...phoneRooms, "--script", script("phone-new-room.json")], [greeting])
  phoneStep("phone-room-menu", [...phoneRooms, "--script", script("phone-long-press.json")], [/Delete/])
  phoneStep("phone-settings", [...phoneRooms, "--script", script("phone-settings.json")], ["Settings"])
  phoneStep("phone-settings-back", [...phoneRooms, "--script", script("phone-settings-back.json")], ["New room", "Settings"])
  phoneStep("phone-agents", [...phoneRooms, "--script", script("phone-agents.json")], ["Agents", "Widgets", "Nothing yet"])
  phoneStep("phone-medium-agents", ["--size", "800x900", "--script", script("phone-agents.json")], ["New room", "Agents", "Nothing yet"])

  // Motion gate: nothing may move. rune flags the frame a menu, dialog or panel lands in as
  // "animating" even when it lands whole, and its tree reports targets rather than what is drawn,
  // so judge pixels. A change may land in one step (a hover clearing a frame later is fine); motion
  // is the picture still changing after that, so the two frames after each flagged one must match.
  const frameTimes = Array.from({ length: 160 }, (_, i) => 0.3 + i / 60)
  const desktopRun = (args: Array<string>): void => {
    const run = Bun.spawnSync([join(root, "client/target/debug/atelier-desktop"), ...args], {
      env: { ...process.env, ATELIER_API: api, ATELIER_PREFS: prefs },
      stdout: "ignore",
      stderr: "ignore"
    })
    if (run.exitCode !== 0) fail(`${args.join(" ")} exited with ${run.exitCode}`)
  }
  const pixels = (name: string, at: number, base: Array<string>): string => {
    const png = join(work, `motion-${name}-${at.toFixed(4)}.png`)
    desktopRun(["--script", script(`motion-${name}.json`), "--at", at.toFixed(4), "--snap", png, ...base])
    return new Bun.CryptoHasher("sha256").update(readFileSync(png)).digest("hex")
  }
  // Each run replays a script from the server's current rooms, and a run stopped mid-script leaves
  // its pins behind (the script unpins only at its end). Every run therefore starts from no pins.
  const resetPins = async (): Promise<void> => {
    for (const room of await listRooms()) {
      if (room.name === "New room") {
        await fetch(`${api}/rooms/${room.id}`, { method: "DELETE" })
        continue
      }
      if (!room.pinned) continue
      await fetch(`${api}/rooms/${room.id}/pin`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ pinned: false })
      })
    }
  }
  const moving = async (name: string, base: Array<string>): Promise<Array<string>> => {
    const out = join(work, `motion-${name}.json`)
    await resetPins()
    desktopRun(["--script", script(`motion-${name}.json`), "--tree", out, "--tree-at", frameTimes.map((at) => at.toFixed(4)).join(","), ...base])
    const flagged = frameTimes.filter((_, i) =>
      (JSON.parse(readFileSync(out.replace(/\.json$/, `.${i}.json`), "utf8")) as { animating: boolean }).animating
    )
    const found: Array<string> = []
    for (const at of flagged) {
      await resetPins()
      // Compare two frames 83ms and 100ms after the flagged frame so an async localhost HTTP reply
      // has landed while any real animation (>150ms) is still in flight.
      const first = pixels(name, at + 5 / 60, base)
      await resetPins()
      if (first !== pixels(name, at + 6 / 60, base)) {
        found.push(`moves at ${at.toFixed(3)}s`)
        // Keep both frames so a failure can be looked at, not guessed at.
        for (const t of [at + 5 / 60, at + 6 / 60]) {
          copyFileSync(join(work, `motion-${name}-${t.toFixed(4)}.png`), join(artifacts, `motion-${name}-${t.toFixed(4)}.png`))
        }
      }
    }
    return found
  }
  const motionFailures: Array<string> = []
  // pin: right-click room-1 > Pin, then right-click the pinned room (now room-0) > Unpin, so the list ends as it began.
  // Sidebar open/close is animated: verify two consecutive frames mid-close differ, then settle.
  if (pixels("rail", 0.55, []) === pixels("rail", 0.6, [])) {
    fail("motion rail: expected the sidebar to animate smoothly when toggled")
  }
  if (pixels("rail", 1.8, []) !== pixels("rail", 1.9, [])) {
    fail("motion rail: expected the sidebar animation to settle")
  }
  process.stdout.write("desktop e2e: motion rail: animated and settled\n")
  for (const name of ["rooms", "room-menu", "pin", "settings", "new-room"]) {
    const found = await moving(name, [])
    if (found.length > 0) motionFailures.push(`motion ${name}: ${found.slice(0, 3).join("; ")}`)
    process.stdout.write(`desktop e2e: motion ${name}: ${found.length} moving elements\n`)
  }
  if (motionFailures.length > 0) fail(motionFailures.join("; "))

  const phoneMotion = ["phone-rooms", "phone-room", "phone-long-press", "phone-new-room", "phone-agents", "phone-settings", "medium-agents"]
  const phoneMotionFailures: Array<string> = []
  for (const name of phoneMotion) {
    const base = name === "medium-agents" ? ["--size", "800x900"] : phoneRooms
    const found = await moving(name, base)
    if (found.length > 0) phoneMotionFailures.push(`motion ${name}: ${found.slice(0, 3).join("; ")}`)
    process.stdout.write(`desktop e2e: motion ${name}: ${found.length} moving elements\n`)
  }
  if (phoneMotionFailures.length > 0) fail(phoneMotionFailures.join("; "))

  // Pin from the room's right-click menu must persist; the room moves to the top of the rail.
  const pinTarget = railOrder(await listRooms())[1] ?? fail("need a second room to pin")
  desktop("pin room", ["--script", script("pin-room.json")])
  const pinned = await settle(
    async () => (await listRooms()).find((room) => room.id === pinTarget.id),
    (room) => room?.pinned === true
  )
  if (pinned?.pinned !== true) fail(`right-click > Pin on ${pinTarget.name} did not persist`)

  // Delete from the right-click menu, then confirm; the room and its messages are gone.
  const doomed = railOrder(await listRooms())[1] ?? fail("need a second room to delete")
  const countBefore = (await listRooms()).length
  desktop("delete room", ["--script", script("delete-room.json")])
  const remaining = await settle(listRooms, (rooms) => !rooms.some((room) => room.id === doomed.id))
  if (remaining.some((room) => room.id === doomed.id)) fail(`right-click > Delete > confirm did not remove ${doomed.name}`)
  if (remaining.length !== countBefore - 1) fail(`expected ${countBefore - 1} rooms after delete, got ${remaining.length}`)

  mkdirSync(artifacts, { recursive: true })
  copyFileSync(shot, join(artifacts, "desktop-round-trip.png"))
  copyFileSync(tree, join(artifacts, "desktop-round-trip.tree.json"))
  copyFileSync(settingsShot, join(artifacts, "desktop-settings.png"))
  copyFileSync(accountShot, join(artifacts, "desktop-account.png"))
  copyFileSync(maskedShot, join(artifacts, "desktop-account-masked.png"))
  copyFileSync(signedInShot, join(artifacts, "desktop-account-signed-in.png"))
  copyFileSync(newRoomShot, join(artifacts, "desktop-new-room.png"))
  copyFileSync(roomMenuShot, join(artifacts, "desktop-room-menu.png"))
  for (const name of ["phone-rooms", "phone-back", "phone-room", "phone-new-room", "phone-room-menu", "phone-settings", "phone-settings-back", "phone-agents", "phone-medium-agents"]) {
    copyFileSync(join(work, `${name}.png`), join(artifacts, `${name}.png`))
  }
  await captureStreams(api, artifacts, work)
  const fixture = await fetch(api + "/rooms", {
    method: "POST", headers: { "content-type": "application/json" },
    body: JSON.stringify({ name: "Home", purpose: "Plan my week" })
  })
  if (!fixture.ok) fail("Could not create gallery room")
  captureFrontDesk(work, artifacts, (await fixture.json() as Room).id, desktop)
  const screens = await captureRedesign(api, work, artifacts, join(root, "client/target/debug/atelier-desktop"))
  process.stdout.write(`desktop e2e: ${screens.length} redesign screens at .artifacts/ui/\n`)
  process.stdout.write("desktop e2e: ok (screenshots at .artifacts/desktop-*.png)\n")
} finally {
  server.kill()
  await server.exited
  // Each run writes ~250 MB of frames; keeping them filled /tmp.
  rmSync(work, { recursive: true, force: true })
}
