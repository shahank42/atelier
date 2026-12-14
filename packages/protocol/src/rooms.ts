import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"

export const RoomId = Schema.String.pipe(Schema.brand("RoomId"))
export type RoomId = typeof RoomId.Type

export const RoomName = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(60)))

export const RoomStatus = Schema.Literals(["ready", "working"])
export type RoomStatus = typeof RoomStatus.Type

export class Room extends Schema.Class<Room, { readonly brand: unique symbol }>("Room")({
  id: RoomId,
  name: RoomName,
  status: RoomStatus,
  createdAt: Schema.Int
}) {}

export class RoomNotFound extends Schema.TaggedError<RoomNotFound, { readonly brand: unique symbol }>()(
  "RoomNotFound",
  { roomId: RoomId },
  { httpApiStatus: 404 }
) {}

export class RoomsGroup extends HttpApiGroup.make("rooms")
  .add(HttpApiEndpoint.get("list", "/rooms", { success: Schema.Array(Room) }))
  .add(HttpApiEndpoint.post("create", "/rooms", { payload: Schema.Struct({ name: RoomName }), success: Room }))
{}
