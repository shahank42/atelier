// Effect's AI modules are marked experimental in 4.2.1.
// @effect-diagnostics experimentalApiUsage:off
import { Config, Effect, type JsonSchema, Layer, type Schema, Stream } from "effect"
import { LanguageModel, Prompt, type Response, Tool, Toolkit } from "effect/ai"
import { SqlClient } from "effect/sql"
import { Provider, ToolCall, type ChatMessage } from "./provider.ts"
import { Coordinator } from "../front-desk/coordinator.ts"
import * as OpenRouterModel from "./language-model.ts"
import { isGemini } from "./settings.ts"

const toPrompt = (messages: ReadonlyArray<ChatMessage>) =>
  Prompt.make(messages.map((message): Prompt.MessageEncoded => {
    switch (message.role) {
      case "system":
        return { role: message.role, content: message.content ?? "" }
      case "user":
        return { role: message.role, content: message.content ?? "" }
      case "tool":
        return {
          role: message.role,
          content: [{ type: "tool-result", id: message.tool_call_id ?? "", name: "", isFailure: false, result: message.content }]
        }
      case "assistant":
        return {
          role: message.role,
          content: [
            ...(message.content === null ? [] : [{ type: "text" as const, text: message.content }]),
            ...(message.tool_calls ?? []).map((call) => ({
              type: "tool-call" as const,
              id: call.id,
              name: call.function.name,
              params: call.function.arguments,
              options: {
                openrouter: {
                  arguments: call.function.arguments,
                  ...(call.extra_content === undefined ? {} : { extraContent: call.extra_content as Schema.Json })
                }
              }
            }))
          ]
        }
    }
  }))

type Definition = { function: { name: string; description?: string; parameters: JsonSchema.JsonSchema } }

// The Provider takes JSON tool definitions. Client execution: calls come back to the caller, so none needs a handler.
const toToolkit = (definitions: ReadonlyArray<unknown>) =>
  Toolkit.make(...(definitions as ReadonlyArray<Definition>).map(({ function: f }) =>
    Tool.dynamic(f.name, { description: f.description, parameters: f.parameters, execution: "client" })))

const request = (messages: ReadonlyArray<ChatMessage>, tools: ReadonlyArray<unknown>) => ({
  prompt: toPrompt(messages),
  toolkit: toToolkit(tools),
  disableToolCallResolution: true as const,
  toolCallValidation: "deferred" as const
})

const toCall = (part: Response.AnyPart & { type: "tool-call" }): ToolCall => {
  const { arguments: raw, extraContent } = part.metadata["openrouter"] as { arguments: string; extraContent?: Schema.Json }
  return { id: part.id, type: "function", function: { name: part.name, arguments: raw }, extra_content: extraContent }
}

const streamReply = (
  messages: ReadonlyArray<ChatMessage>,
  tools: ReadonlyArray<unknown>,
  onText: (text: string) => void,
  toolChoice: "auto" | "required"
) => Effect.suspend(() => {
  let text = ""
  const calls: Array<ToolCall> = []
  return LanguageModel.streamText({ ...request(messages, tools), toolChoice }).pipe(
    Stream.runForEach((part) => Effect.sync(() => {
      if (part.type === "text-delta" && part.delta) {
        text += part.delta
        onText(part.delta)
      } else if (part.type === "tool-call") calls.push(toCall(part))
    })),
    Effect.map(() => ({ text, calls }))
  )
})

const urlFrom = (name: string, fallback: string) =>
  Config.String(name).pipe(Config.withDefault(fallback), Effect.orElseSucceed(() => fallback))

const OpenRouter = Layer.effect(Provider, Effect.gen(function*() {
  const openRouter = yield* urlFrom("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1")
  const gemini = yield* urlFrom("GEMINI_BASE_URL", "https://generativelanguage.googleapis.com/v1beta/openai")
  const sql = yield* SqlClient.SqlClient
  const services = yield* Effect.context<never>()
  // A failed write is logged and never costs the user their reply.
  const record = (x: OpenRouterModel.Exchange) => sql`
    INSERT INTO ai_requests (request, response, status, error, created_at, duration_ms)
    VALUES (${x.request}, ${x.response}, ${x.status}, ${x.error}, ${x.createdAt}, ${x.durationMs})
  `.pipe(Effect.asVoid, Effect.catchCause((cause) => Effect.logWarning("Could not record AI request", cause)))

  // Rejects with what the transport raised (HTTP status, timeout), which callers turn into notices.
  const run = async <A, E>(
    apiKey: string,
    model: string,
    signal: AbortSignal,
    use: Effect.Effect<A, E, LanguageModel.LanguageModel>
  ): Promise<A> => {
    let failure: unknown
    const url = `${(isGemini(model) ? gemini : openRouter).replace(/\/$/, "")}/chat/completions`
    const service = OpenRouterModel.make({ url, apiKey, model, signal, record, onFailure: (cause) => failure = cause })
    try {
      return await Effect.runPromiseWith(services)(
        Effect.provideServiceEffect(use, LanguageModel.LanguageModel, service).pipe(Effect.mapError((e) => failure ?? e)),
        { signal }
      )
    } catch (error) {
      signal.throwIfAborted()
      throw error
    }
  }

  return Provider.of({
    disconnected: "The assistant isn't connected yet. Open Settings (Ctrl+,) to check the connection.",
    route: (apiKey, model, messages, tools, signal) =>
      run(apiKey, model, signal, Effect.map(streamReply(messages, tools, () => {}, "required"), (r) => r.calls)),
    complete: (apiKey, model, messages, tools, signal) =>
      run(apiKey, model, signal, Effect.map(LanguageModel.generateText(request(messages, tools)), (response) => {
        const text = response.content.flatMap((part) => part.type === "text" ? [part.text] : [])
        return { content: text.length ? text.join("") : null, calls: response.content.flatMap((part) => part.type === "tool-call" ? [toCall(part)] : []) }
      })),
    stream: (apiKey, model, messages, tools, onText, signal) =>
      run(apiKey, model, signal, streamReply(messages, tools, onText, "auto"))
  })
}))

export const OpenRouterReplyWriter = Coordinator.pipe(Layer.provide(OpenRouter))
