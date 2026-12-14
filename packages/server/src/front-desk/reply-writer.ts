import type { Message, Room } from "@atelier/protocol"
import { Context, Effect, Layer } from "effect"

export class ReplyWriter extends Context.Service<ReplyWriter, {
  reply(room: Room, prompt: Message): Effect.Effect<string>
}>()("atelier/ReplyWriter") {
  static readonly placeholder = Layer.succeed(ReplyWriter, {
    reply: (room) => Effect.succeed(`[placeholder reply] Saved to ${room.name}.`)
  })
}
