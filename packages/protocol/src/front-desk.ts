import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"
import { RoomDraft, RoomId, RoomNotFound } from "./rooms.ts"

export const MessageId = Schema.String.pipe(Schema.brand("MessageId"))
export type MessageId = typeof MessageId.Type

export const MessageBody = Schema.Trimmed.pipe(Schema.check(Schema.isMaxLength(32000)))

const identifier = Schema.Trimmed.pipe(Schema.check(Schema.isMinLength(1), Schema.isMaxLength(256)))
const fields = {
  body: MessageBody,
  requestId: Schema.optionalKey(identifier),
  replyTo: Schema.optionalKey(identifier),
  taskIds: Schema.optionalKey(Schema.Array(identifier)),
  decision: Schema.optionalKey(Schema.Struct({
    taskId: identifier,
    revision: Schema.Int,
    action: Schema.Literals(["confirm", "decline", "cancel"])
  }))
}
export const Submission = Schema.Struct(fields).pipe(Schema.check(Schema.makeFilter(({ body, taskIds, decision }) =>
  (body.length > 0 || !!taskIds?.length) &&
  (!decision || (taskIds?.length === 1 && taskIds[0] === decision.taskId))
)))
export type Submission = typeof Submission.Type

export class InvalidSubmission extends Schema.TaggedError<InvalidSubmission, { readonly brand: unique symbol }>()(
  "InvalidSubmission", { roomId: RoomId }, { httpApiStatus: 400 }
) {}

export const Author = Schema.Literals(["you", "front_desk"])
export type Author = typeof Author.Type

export class Message extends Schema.Class<Message, { readonly brand: unique symbol }>("Message")({
  id: MessageId,
  roomId: RoomId,
  author: Author,
  setup: Schema.optionalKey(Schema.Union([Schema.Literal("purpose"), RoomDraft])),
  ...fields,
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
      payload: Submission,
      success: Message,
      error: [RoomNotFound, InvalidSubmission]
    })
  )
{}
