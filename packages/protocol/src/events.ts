import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup, HttpApiSchema } from "effect/http-api"
import { Message } from "./front-desk.ts"
import { Room, RoomId, RoomStatus } from "./rooms.ts"

export const ServerEvent = Schema.Union([
  Schema.TaggedStruct("Connected", { rooms: Schema.Array(Room) }),
  Schema.TaggedStruct("RoomCreated", { room: Room }),
  Schema.TaggedStruct("RoomUpdated", { room: Room }),
  Schema.TaggedStruct("RoomDeleted", { roomId: RoomId }),
  Schema.TaggedStruct("RoomStatusChanged", { roomId: RoomId, status: RoomStatus }),
  Schema.TaggedStruct("MessageAdded", { message: Message })
])
export type ServerEvent = typeof ServerEvent.Type

export class EventsGroup extends HttpApiGroup.make("events", { topLevel: true })
  .add(
    HttpApiEndpoint.get("events", "/events", {
      success: HttpApiSchema.StreamSse({ data: ServerEvent, keepAlive: "15 seconds" })
    })
  )
{}
