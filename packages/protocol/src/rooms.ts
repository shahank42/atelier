import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"

export const RoomId = Schema.String.pipe(Schema.brand("RoomId"))
export type RoomId = typeof RoomId.Type

export const RoomName = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(60)))

export const RoomPurpose = Schema.Trimmed.pipe(Schema.check(Schema.isMaxLength(280)))

export const RoomIdea = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(280)))

export const RoomStatus = Schema.Literals(["ready", "working"])
export type RoomStatus = typeof RoomStatus.Type

export class Room extends Schema.Class<Room, { readonly brand: unique symbol }>("Room")({
  id: RoomId,
  name: RoomName,
  purpose: RoomPurpose,
  status: RoomStatus,
  createdAt: Schema.Int
}) {}

export class RoomDraft extends Schema.Class<RoomDraft, { readonly brand: unique symbol }>("RoomDraft")({
  name: RoomName,
  purpose: RoomPurpose
}) {}

export class RoomNotFound extends Schema.TaggedError<RoomNotFound, { readonly brand: unique symbol }>()(
  "RoomNotFound",
  { roomId: RoomId },
  { httpApiStatus: 404 }
) {}

export class RoomsGroup extends HttpApiGroup.make("rooms")
  .add(HttpApiEndpoint.get("list", "/rooms", { success: Schema.Array(Room) }))
  .add(
    HttpApiEndpoint.post("create", "/rooms", {
      payload: Schema.Struct({ name: RoomName, purpose: RoomPurpose }),
      success: Room
    })
  )
  .add(HttpApiEndpoint.post("draft", "/rooms/drafts", { payload: Schema.Struct({ idea: RoomIdea }), success: RoomDraft }))
{}
