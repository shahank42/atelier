import type { Message, Room, RoomDraft } from "@atelier/protocol"
import { Context, Effect, Layer } from "effect"

export type Setup = "purpose" | RoomDraft
export type Answer = { readonly body: string; readonly taskIds?: readonly string[]; readonly setup?: Setup; readonly clarification?: true }

export interface ReplyContext {
  readonly setup?: Setup
  readonly room: Room
  readonly history: ReadonlyArray<Message>
  readonly prompt: Message | null
  readonly onPartial: (body: string, taskIds: readonly string[]) => Effect.Effect<void>
  readonly onDelta: (delta: string) => Effect.Effect<void>
}

export class ReplyWriter extends Context.Service<ReplyWriter, {
  reply(context: ReplyContext): Effect.Effect<string | Answer>
}>()("atelier/ReplyWriter") {
  static readonly placeholder = Layer.succeed(ReplyWriter, {
    reply: ({ room }) => Effect.succeed(`[placeholder reply] Saved to ${room.name}.`)
  })
}
