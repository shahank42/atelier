import type { Room } from "@atelier/protocol"
import { Effect } from "effect"
import { Subagents } from "../ai/subagents.ts"
import { Rooms } from "../rooms/rooms.ts"

export const readRoom = Effect.fn("FrontDesk.readRoom")(function*(source: Room, roomId: string, field: string) {
  const rooms = yield* Rooms
  const subagents = yield* Subagents
  // A local database is one personal workspace. Never accept a provider-supplied account.
  const room = (yield* rooms.list).find((r) => r.id === roomId && r.id !== source.id)
  if (!room) return null
  if (field === "purpose") return room.purpose
  const tasks = yield* subagents.list(room.id).pipe(Effect.orElseSucceed(() => []))
  return JSON.stringify(tasks.filter((task) => task.status === "done").slice(0, 8).map(({ name, summary }) => ({ name, summary })))
})
