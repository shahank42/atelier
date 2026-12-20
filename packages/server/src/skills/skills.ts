import type { RoomId } from "@atelier/protocol"
import { Effect, Option, Schema } from "effect"
import { Skill } from "effect/ai"
import { SqlClient } from "effect/sql"

export const skillsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`CREATE TABLE skills (
    room_id TEXT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    instructions TEXT NOT NULL,
    PRIMARY KEY (room_id, name)
  )`
})

export const roomSetup = Skill.make({
  frontmatter: { name: "room-setup", description: "Suggest a name and purpose for a new room." },
  instructions: "Use propose_room_name to suggest a short room name and purpose from the user's description. Keep the previous purpose for alternative names. Use clarify if unclear. Never perform work or claim changes."
})

const isBuiltIn = (name: string) => name === roomSetup.frontmatter.name

/** One line per skill the user saved in this room; empty when there are none. */
export const skillIndex = Effect.fn("Skills.index")(function*(roomId: RoomId) {
  const sql = yield* SqlClient.SqlClient
  const rows = yield* sql<{ name: string; description: string }>`
    SELECT name, description FROM skills WHERE room_id = ${roomId} ORDER BY name`
  return rows.map((row) => `- ${row.name}: ${row.description.replaceAll(/\s+/g, " ")}`).join("\n")
}, Effect.orDie)

export const readSkill = Effect.fn("Skills.read")(function*(roomId: RoomId, name: string) {
  if (isBuiltIn(name)) return roomSetup.instructions
  const sql = yield* SqlClient.SqlClient
  const [row] = yield* sql<{ description: string; instructions: string }>`
    SELECT description, instructions FROM skills WHERE room_id = ${roomId} AND name = ${name}`
  return row ? `${row.description}\n\n${row.instructions}` : "No such skill."
}, Effect.orDie)

const decodeFrontmatter = Schema.decodeUnknownOption(Skill.Frontmatter)

/** Creates the skill, or replaces the one with the same name. */
export const saveSkill = Effect.fn("Skills.save")(function*(
  roomId: RoomId,
  { name, description, instructions }: { readonly name: string; readonly description: string; readonly instructions: string }
) {
  if (isBuiltIn(name)) return "That one is built in and can't be changed."
  if (Option.isNone(decodeFrontmatter({ name, description })) || !instructions.trim()) {
    return "Not saved. The name needs lowercase letters, digits and single hyphens (64 at most), with a description and instructions."
  }
  const sql = yield* SqlClient.SqlClient
  // Selecting from rooms makes a save for a deleted room a no-op instead of a foreign key error.
  const saved = yield* sql`INSERT INTO skills (room_id, name, description, instructions)
    SELECT id, ${name}, ${description}, ${instructions} FROM rooms WHERE id = ${roomId}
    ON CONFLICT (room_id, name) DO UPDATE SET description = excluded.description, instructions = excluded.instructions
    RETURNING name`
  return saved.length ? "Saved." : "No such room."
}, Effect.orDie)

export const deleteSkill = Effect.fn("Skills.delete")(function*(roomId: RoomId, name: string) {
  if (isBuiltIn(name)) return "That one is built in and can't be removed."
  const sql = yield* SqlClient.SqlClient
  const removed = yield* sql`DELETE FROM skills WHERE room_id = ${roomId} AND name = ${name} RETURNING name`
  return removed.length ? "Removed." : "No such skill."
}, Effect.orDie)
