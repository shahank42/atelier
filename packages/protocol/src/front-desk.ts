import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"
import { RoomBusy, RoomId, RoomNotFound } from "./rooms.ts"

export const MessageId = Schema.String.pipe(Schema.brand("MessageId"))
export type MessageId = typeof MessageId.Type

export const MessageBody = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(32000)))

export const Author = Schema.Literals(["you", "front_desk"])
export type Author = typeof Author.Type

export class Message extends Schema.Class<Message, { readonly brand: unique symbol }>("Message")({
  id: MessageId,
  roomId: RoomId,
  author: Author,
  body: MessageBody,
  createdAt: Schema.Int
}) {}

export class FrontDeskGroup extends HttpApiGroup.make("frontDesk")
  .add(
    HttpApiEndpoint.get("messages", "/rooms/:roomId/messages", {
      params: { roomId: RoomId },
      success: Schema.Array(Message),
      error: RoomNotFound
    })
  )
  .add(
    HttpApiEndpoint.post("send", "/rooms/:roomId/messages", {
      params: { roomId: RoomId },
      payload: Schema.Struct({ body: MessageBody }),
      success: Message,
      error: [RoomNotFound, RoomBusy]
    })
  )
{}
