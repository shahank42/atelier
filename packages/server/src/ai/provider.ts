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
  function: Schema.Struct({ name: Schema.NonEmptyString, arguments: Schema.String }),
  // Gemini signs its tool calls here and rejects the next turn without it.
  extra_content: Schema.optional(Schema.Unknown)
})
export type ToolCall = typeof ToolCall.Type

type Complete<T> = (apiKey: string, model: string, messages: readonly ChatMessage[], tools: readonly unknown[], signal: AbortSignal) => Promise<T>

export class Provider extends Context.Service<Provider, {
  disconnected: string
  route: Complete<readonly ToolCall[]>
  complete: Complete<{ content: string | null; calls: readonly ToolCall[] }>
  /** Text handed to onText piece by piece as it arrives, plus any tool calls (tool_choice auto). */
  stream: (apiKey: string, model: string, messages: readonly ChatMessage[], tools: readonly unknown[], onText: (text: string) => void, signal: AbortSignal) => Promise<{ text: string; calls: readonly ToolCall[] }>
}>()("atelier/Provider") {}

export class ProviderHttpError extends Error {
  constructor(readonly status: number, readonly service = "OpenRouter") {
    super(`Assistant service returned ${status}`)
  }
}

const notices = new Set<string>()
/** True for text connectionNotice produced: no model wrote it, so none should rewrite it. */
export const isNotice = (text: string) => notices.has(text)

export function connectionNotice(error: unknown): string {
  const text = noticeFor(error)
  notices.add(text)
  return text
}

function noticeFor(error: unknown): string {
  if (error instanceof Error && error.name === "TimeoutError") return "The assistant service didn’t finish responding within 60 seconds. Say “try again” to retry."
  if (error instanceof ProviderHttpError) {
    switch (error.status) {
      case 401:
      case 403: return error.service === "Google" ? "Google didn’t accept the access key on your Atelier server." : "Access was denied. Check your OpenRouter key and permissions in Settings."
      case 402: return "There aren’t enough OpenRouter credits. Check your balance or choose a free model in Settings."
      case 429: return error.service === "Google" ? "The free Google limit is used up for now. Wait a minute, or choose another model in Settings." : "Too many requests. Wait a moment and try again."
      case 404: return "The selected model is unavailable. Choose another in Settings."
    }
    if (error.status >= 500) return "The assistant service is temporarily unavailable. Please try again later."
  }
  return "I couldn’t reach the assistant. Check your connection and try again."
}
