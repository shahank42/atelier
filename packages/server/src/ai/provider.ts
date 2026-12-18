import { Context, Schema } from "effect"

export interface ChatMessage {
  readonly role: "system" | "user" | "assistant" | "tool"
  readonly content: string | null
  readonly tool_calls?: ReadonlyArray<ToolCall>
  readonly tool_call_id?: string
}

export const ToolCall = Schema.Struct({
  id: Schema.NonEmptyString,
  type: Schema.Literal("function"),
  function: Schema.Struct({ name: Schema.NonEmptyString, arguments: Schema.String })
})
export type ToolCall = typeof ToolCall.Type

type Complete<T> = (apiKey: string, model: string, messages: readonly ChatMessage[], tools: readonly unknown[], signal: AbortSignal) => Promise<T>

export class Provider extends Context.Service<Provider, {
  disconnected: string
  route: Complete<readonly ToolCall[]>
  complete: Complete<{ content: string | null; calls: readonly ToolCall[] }>
}>()("atelier/Provider") {}

export class ProviderHttpError extends Error {
  constructor(readonly status: number) {
    super(`Assistant service returned ${status}`)
  }
}

export function connectionNotice(error: unknown): string {
  if (error instanceof ProviderHttpError) {
    switch (error.status) {
      case 401:
      case 403: return "Access was denied. Check your OpenRouter key and permissions in Settings."
      case 402: return "There aren’t enough OpenRouter credits. Check your balance or choose a free model in Settings."
      case 429: return "Too many requests. Wait a moment and try again."
      case 404: return "The selected model is unavailable. Choose another in Settings."
    }
    if (error.status >= 500) return "The assistant service is temporarily unavailable. Please try again later."
  }
  return "I couldn’t reach the assistant. Check your connection and try again."
}
