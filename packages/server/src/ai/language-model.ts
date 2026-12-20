// Effect's AI modules are marked experimental in 4.2.1.
// @effect-diagnostics experimentalApiUsage:off
import { Cause, Clock, Data, Effect, Exit, Schema, type Scope, Stream } from "effect"
import { AiError, LanguageModel, type Prompt, type Response, Tool } from "effect/ai"
import { ProviderHttpError, ToolCall } from "./provider.ts"
import { isGemini } from "./settings.ts"

const decodeCalls = Schema.decodeUnknownSync(Schema.Array(ToolCall))

export interface Exchange {
  readonly request: string
  readonly response: string
  readonly status: number | null
  readonly error: string | null
  readonly createdAt: number
  readonly durationMs: number
}

interface Options {
  readonly url: string
  readonly apiKey: string
  readonly model: string
  readonly signal: AbortSignal
  readonly record: (exchange: Exchange) => Effect.Effect<void>
  /** The error as the transport raised it; AiError only carries its text. */
  readonly onFailure: (cause: unknown) => void
}

// Routing and reply writing are short decisions; heavy hidden reasoning there cost ~10 s a call.
// Gemini's endpoint takes a different field, so it keeps its default.
const quick = (model: string) => isGemini(model) ? {} : { reasoning: { effort: "low" } }

/** Whatever the request or the reply raised, kept as it was. */
class TransportError extends Data.TaggedError("TransportError")<{ readonly cause: unknown }> {}
const transportError = (cause: unknown) => new TransportError({ cause })

const toMessages = (prompt: Prompt.Prompt) => prompt.content.flatMap((message): Array<unknown> => {
  if (message.role === "system") return [{ role: message.role, content: message.content }]
  if (message.role === "tool") {
    return message.content.flatMap((part) =>
      part.type === "tool-result" ? [{ role: message.role, content: part.result, tool_call_id: part.id }] : [])
  }
  const text = message.content.flatMap((part) => part.type === "text" ? [part.text] : [])
  const calls = message.content.flatMap((part) => {
    if (part.type !== "tool-call") return []
    // The model's own argument string and signature go back untouched.
    const own = part.options["openrouter"] as { arguments: string; extraContent?: unknown }
    return [{ id: part.id, type: "function", function: { name: part.name, arguments: own.arguments }, extra_content: own.extraContent }]
  })
  return [{ role: message.role, content: text.length ? text.join("") : null, ...(calls.length ? { tool_calls: calls } : {}) }]
})

const toRequest = (model: string, options: LanguageModel.ProviderOptions, stream: boolean) => ({
  model,
  messages: toMessages(options.prompt),
  stream,
  ...(options.tools.length
    ? {
      tools: options.tools.map((tool) => ({
        type: "function",
        function: { name: tool.name, description: tool.description, parameters: Tool.getJsonSchema(tool) }
      }))
    }
    : {}),
  ...(options.toolChoice === "required" ? { tool_choice: "required" } : {}),
  ...(stream ? quick(model) : {})
})

const parseArguments = (raw: string): unknown => {
  try {
    return JSON.parse(raw)
  } catch {
    return raw
  }
}

// Unparsed arguments travel in metadata: parsing loses duplicate keys, which proposals must reject.
const toolCallParts = (calls: unknown): Array<Response.ToolCallPartEncoded> =>
  decodeCalls(calls).map((call) => ({
    type: "tool-call",
    id: call.id,
    name: call.function.name,
    params: parseArguments(call.function.arguments),
    metadata: {
      openrouter: {
        arguments: call.function.arguments,
        ...(call.extra_content === undefined ? {} : { extraContent: call.extra_content as Schema.Json })
      }
    }
  }))

/** A provider that answered with one JSON document instead of a stream. */
const readCompletion = async (response: globalThis.Response) => {
  const json = await response.json() as {
    choices?: Array<{ message?: { content?: string | null; tool_calls?: unknown } }>
  }
  const message = json.choices?.[0]?.message
  const text = message?.content
  return [
    ...(typeof text === "string" ? [{ type: "text" as const, text }] : []),
    ...toolCallParts(message?.tool_calls ?? [])
  ]
}

interface Delta {
  readonly content?: string | null
  readonly tool_calls?: Array<{ index?: number; id?: string; extra_content?: unknown; function?: { name?: string; arguments?: string } }>
}

/** Server-sent events: text is passed on as it arrives, tool calls once their pieces are all in. */
const readEvents = (body: ReadableStream<Uint8Array>) =>
  Stream.suspend(() => {
    const pending = new Map<number, { id: string; name: string; arguments: string; extra_content?: unknown }>()
    const take = (raw: string): Array<Response.StreamPartEncoded> => {
      const line = raw.trim()
      const payload = line.slice(5).trim()
      if (!line.startsWith("data:") || !payload || payload === "[DONE]") return []
      const delta = (JSON.parse(payload) as { choices?: Array<{ delta?: Delta }> }).choices?.[0]?.delta
      for (const piece of delta?.tool_calls ?? []) {
        const index = piece.index ?? 0
        const call = pending.get(index) ?? { id: piece.id ?? `call_${index}`, name: "", arguments: "" }
        if (piece.id) call.id = piece.id
        if (piece.extra_content) call.extra_content = piece.extra_content
        call.name += piece.function?.name ?? ""
        call.arguments += piece.function?.arguments ?? ""
        if (index >= 12 || call.arguments.length > 32000) throw new Error("Proposal too large")
        pending.set(index, call)
      }
      return delta?.content ? [{ type: "text-delta", id: "0", delta: delta.content }] : []
    }
    const calls = Effect.try({
      try: () => toolCallParts([...pending].toSorted(([a], [b]) => a - b).map(([, c]) => ({
        id: c.id,
        type: "function",
        function: { name: c.name, arguments: c.arguments },
        extra_content: c.extra_content
      }))),
      catch: transportError
    })
    return Stream.fromReadableStream({ evaluate: () => body, onError: transportError }).pipe(
      Stream.decodeText,
      Stream.splitLines,
      Stream.mapEffect((line) => Effect.try({ try: () => take(line), catch: transportError })),
      Stream.flattenIterable,
      Stream.concat(Stream.fromIterableEffect(calls))
    )
  })

const json = (response: globalThis.Response) =>
  Effect.tryPromise({ try: () => readCompletion(response), catch: transportError })

/** An OpenAI-compatible chat endpoint as an Effect LanguageModel, for one request's key, model and signal. */
export const make = ({ url, apiKey, model, signal, record, onFailure }: Options) => {
  // The one place a request leaves for the model, so every exchange is recorded. Headers stay out: they hold the key.
  const send = Effect.fnUntraced(function*(body: unknown): Effect.fn.Return<globalThis.Response, TransportError, Scope.Scope> {
    const request = JSON.stringify(body)
    const createdAt = yield* Clock.currentTimeMillis
    let status: number | null = null
    let raw: Promise<string> = Promise.resolve("")
    yield* Effect.addFinalizer(Effect.fnUntraced(function*(exit) {
      const response = yield* Effect.promise(() => raw)
      const raised = Exit.isFailure(exit) ? Cause.squash(exit.cause) : null
      const failure = signal.aborted ? signal.reason : raised instanceof TransportError ? raised.cause : raised
      const error = failure === null ? null : String(failure)
      const durationMs = (yield* Clock.currentTimeMillis) - createdAt
      yield* record({ request, response, status, error, createdAt, durationMs })
    }))
    const response = yield* Effect.tryPromise({
      try: () => fetch(url, {
        method: "POST",
        signal: AbortSignal.any([signal, AbortSignal.timeout(60000)]),
        headers: {
          Authorization: `Bearer ${apiKey}`,
          "Content-Type": "application/json",
          "HTTP-Referer": "https://atelier.local",
          "X-Title": "Atelier"
        },
        body: request
      }),
      catch: transportError
    })
    status = response.status
    raw = response.clone().text().catch((cause) => `[unreadable: ${cause}]`)
    // Name Google so the notice points at the right key.
    if (!response.ok) return yield* transportError(new ProviderHttpError(status, isGemini(model) ? "Google" : undefined))
    return response
  })

  const aiError = (method: string) => ({ cause }: TransportError) => {
    onFailure(cause)
    return AiError.make({ module: "OpenRouter", method, reason: new AiError.UnknownError({ description: String(cause) }) })
  }

  return LanguageModel.make({
    generateText: (options) =>
      send(toRequest(model, options, false)).pipe(
        Effect.flatMap(json),
        Effect.scoped,
        Effect.mapError(aiError("generateText"))
      ),
    streamText: (options) =>
      Stream.unwrap(Effect.map(send(toRequest(model, options, true)), (response) =>
        response.body && response.headers.get("content-type")?.includes("text/event-stream")
          ? readEvents(response.body)
          : Stream.fromIterableEffect(json(response)).pipe(
            Stream.map((part): Response.StreamPartEncoded =>
              part.type === "text" ? { type: "text-delta", id: "0", delta: part.text } : part)
          ))).pipe(Stream.mapError(aiError("streamText")))
  })
}
