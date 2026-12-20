import { reviewFixture, speakFixture } from "./review-fixture.ts"
import { expect, test } from "bun:test"
import { Database } from "bun:sqlite"
import { ConfigProvider, Effect, Layer } from "effect"
import { SqlClient } from "effect/sql"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { databaseLayer } from "../src/core/database.ts"
import { migrations } from "../src/core/migrations.ts"

test("application SQLite connection enforces foreign keys and uses WAL", async () => {
  const dir = mkdtempSync(join(tmpdir(), "atelier-pragmas-"))
  try {
    const layer = databaseLayer(migrations).pipe(
      Layer.provide(ConfigProvider.layer(ConfigProvider.fromEnvRecord({ ATELIER_DB: join(dir, "test.db") })))
    )
    await Effect.runPromise(
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        expect(yield* sql`PRAGMA journal_mode`).toEqual([{ journal_mode: "wal" }])
        expect(yield* sql`PRAGMA foreign_keys`).toEqual([{ foreign_keys: 1 }])
      }).pipe(Effect.provide(layer))
    )
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test("killing the server at first pending event preserves all three assignments on restart", async () => {
  const jobs = ["Flights", "Hotels", "Trains"]
  const dir = mkdtempSync(join(tmpdir(), "atelier-kill-"))
  const file = join(dir, "test.db")
  const tool_calls = jobs.map((name, index) => ({
    index,
    id: "job" + index,
    type: "function",
    function: {
      name: "create_task",
      arguments: JSON.stringify({ name, role: "Researcher", task: "Find " + name })
    }
  }))
  const server = Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    async fetch(req) {
      const body = (await req.json()) as { stream?: boolean; tools?: unknown[] }
      const spoken = speakFixture(body as Parameters<typeof speakFixture>[0])
      if (spoken) return spoken
      if (!body.stream && !body.tools) return Response.json({ choices: [{ message: { content: "In May" } }] })
      const review = reviewFixture(body.tools, 3)
      if (review) return review
      if (body.stream) {
        const db = new Database(file, { readonly: true })
        const visa = db.query("SELECT id FROM subagents WHERE name='Visa'").get() as { id: string }
        db.close()
        tool_calls.push({ index: 3, id: "job3", type: "function", function: {
          name: "ask_task", arguments: JSON.stringify({ ...visa, revision: 1, question: "When?" })
        } })
      }
      if (!body.stream) return Response.json({ choices: [{ message: { content: "Found" } }] })
      return new Response(
        "data: " + JSON.stringify({ choices: [{ delta: { tool_calls } }] }) + "\n\ndata: [DONE]\n\n",
        { headers: { "content-type": "text/event-stream" } }
      )
    }
  })
  const boot = async (mode: string) => {
    const child = Bun.spawn(
      [process.execPath, join(import.meta.dir, "delegation-process.ts"), file, server.url.href, mode],
      { stderr: "inherit" }
    )
    await child.exited
    return child
  }
  try {
    expect((await boot("crash")).signalCode).toBe("SIGKILL")
    expect((await boot("restart")).exitCode).toBe(0)
    const db = new Database(file, { readonly: true })
    try {
      expect(db.query("SELECT name, status FROM subagents ORDER BY name").all()).toEqual(
        [...jobs, "Visa"].map((name) => ({ name, status: "done" }))
      )
      const replies = db.query("SELECT body FROM messages WHERE author='front_desk'").all() as { body: string }[]
      expect(replies).toHaveLength(1)
      expect(replies[0]?.body).toContain("In May")
    } finally {
      db.close()
    }
  } finally {
    server.stop(true)
    rmSync(dir, { recursive: true, force: true })
  }
}, 15000)
