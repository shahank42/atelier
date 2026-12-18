import type { Message, Room } from "@atelier/protocol"
import { Context, Effect, Layer } from "effect"

export interface ReplyContext {
  readonly room: Room
  readonly history: ReadonlyArray<Message>
  readonly prompt: Message | null
  readonly onPartial: (body: string, taskIds: readonly string[]) => Effect.Effect<void>
  readonly onDelta: (delta: string) => Effect.Effect<void>
}

export class ReplyWriter extends Context.Service<ReplyWriter, {
  reply(context: ReplyContext): Effect.Effect<string | { readonly body: string; readonly taskIds: readonly string[] }>
}>()("atelier/ReplyWriter") {
  static readonly placeholder = Layer.succeed(ReplyWriter, {
    reply: ({ room }) => Effect.succeed(`[placeholder reply] Saved to ${room.name}.`)
  })
}
