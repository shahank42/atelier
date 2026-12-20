import { Config, Effect, Layer, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { Provider, ProviderHttpError, ToolCall, type ChatMessage } from "./provider.ts"
import { Coordinator } from "../front-desk/coordinator.ts"
import { isGemini } from "./settings.ts"

const decodeCalls = Schema.decodeUnknownSync(Schema.Array(ToolCall))

const requestHeaders = (apiKey: string): Record<string, string> => ({
  Authorization: `Bearer ${apiKey}`,
  "Content-Type": "application/json",
  "HTTP-Referer": "https://atelier.local",
  "X-Title": "Atelier"
})

interface Exchange {
  readonly request: string
  readonly response: string
  readonly status: number | null
  readonly error: string | null
  readonly createdAt: number
  readonly durationMs: number
}
type Recorder = (exchange: Exchange) => Promise<void>

// The one place a request leaves for the model, so every exchange is recorded. Headers stay out: they hold the key.
async function send<T>(
  record: Recorder,
  url: string,
  apiKey: string,
  body: unknown,
  signal: AbortSignal,
  read: (response: Response) => Promise<T>
): Promise<T> {
  const request = JSON.stringify(body)
  const createdAt = Date.now()
  let status: number | null = null
  let raw: Promise<string> = Promise.resolve("")
  let error: string | null = null
  try {
    const response = await fetch(url, {
      method: "POST",
      signal: AbortSignal.any([signal, AbortSignal.timeout(60000)]),
      headers: requestHeaders(apiKey),
      body: request
    })
    status = response.status
    raw = response.clone().text().catch((cause) => `[unreadable: ${cause}]`)
    return await read(response).catch((cause) => {
      // The readers don't know who they called; name Google so the notice points at the right key.
      throw cause instanceof ProviderHttpError && isGemini((body as { model: string }).model)
        ? new ProviderHttpError(cause.status, "Google")
        : cause
    })
  } catch (cause) {
    error = String(cause)
    throw cause
  } finally {
    await record({ request, response: await raw, status, error, createdAt, durationMs: Date.now() - createdAt })
  }
}

async function callOpenRouterStream(
  record: Recorder,
  baseUrl: (model: string) => string,
  apiKey: string,
  model: string,
  messages: ReadonlyArray<ChatMessage>,
  tools: ReadonlyArray<unknown>,
  signal: AbortSignal
): Promise<readonly ToolCall[]> {
  const url = `${baseUrl(model).replace(/\/$/, "")}/chat/completions`
  const body = { model, messages, stream: true, tools, tool_choice: "required", ...quick(model) }
  return send(record, url, apiKey, body, signal, readStream)
}

async function readStream(response: Response): Promise<readonly ToolCall[]> {
  if (!response.ok) {
    throw new ProviderHttpError(response.status)
  }

  const contentType = response.headers.get("content-type") ?? ""
  if (!contentType.includes("text/event-stream") || !response.body) {
    const json = (await response.json()) as {
      choices?: Array<{ message?: { content?: string | null; tool_calls?: Array<ToolCall> } }>
    }
    const msg = json.choices?.[0]?.message
    return decodeCalls(msg?.tool_calls ?? [])
  }

  const reader = response.body.getReader()
  const decoder = new TextDecoder()
  let buffer = ""
  const toolCallMap = new Map<number, { id: string; name: string; arguments: string; extra_content?: unknown }>()

  const processLine = (rawLine: string) => {
    const line = rawLine.trim()
    if (!line.startsWith("data:")) return
    const payload = line.slice(5).trim()
    if (!payload || payload === "[DONE]") return
    let parsed: {
      choices?: Array<{
        delta?: {
          content?: string | null
          tool_calls?: Array<{
            index?: number
            id?: string
            extra_content?: unknown
            function?: { name?: string; arguments?: string }
          }>
        }
      }>
    }
    parsed = JSON.parse(payload)
    const delta = parsed.choices?.[0]?.delta
    if (!delta) return
    if (Array.isArray(delta.tool_calls)) {
      for (const tc of delta.tool_calls) {
        const index = tc.index ?? 0
        const existing = toolCallMap.get(index) ?? { id: tc.id ?? `call_${index}`, name: "", arguments: "" }
        if (tc.id) existing.id = tc.id
        if (tc.extra_content) existing.extra_content = tc.extra_content
        if (tc.function?.name) existing.name += tc.function.name
        if (tc.function?.arguments) existing.arguments += tc.function.arguments
        if (index >= 12 || existing.arguments.length > 32000) throw new Error("Proposal too large")
        toolCallMap.set(index, existing)
      }
    }
  }

  while (true) {
    const { done, value } = await reader.read()
    if (done) break
    buffer += decoder.decode(value, { stream: true })
    let newline = buffer.indexOf("\n")
    while (newline !== -1) {
      const line = buffer.slice(0, newline)
      buffer = buffer.slice(newline + 1)
      processLine(line)
      newline = buffer.indexOf("\n")
    }
  }
  if (buffer.trim().length > 0) {
    processLine(buffer)
  }

  const toolCalls: Array<ToolCall> = [...toolCallMap.entries()]
    .toSorted(([a], [b]) => a - b)
    .map(([, tc]) => ({
      id: tc.id,
      type: "function",
      function: { name: tc.name, arguments: tc.arguments },
      extra_content: tc.extra_content
    }))

  return decodeCalls(toolCalls)
}

async function streamText(
  record: Recorder,
  baseUrl: (model: string) => string,
  apiKey: string,
  model: string,
  messages: readonly ChatMessage[],
  tools: readonly unknown[],
  onText: (text: string) => void,
  signal: AbortSignal
): Promise<{ text: string; calls: readonly ToolCall[] }> {
  const url = `${baseUrl(model).replace(/\/$/, "")}/chat/completions`
  const body = { model, messages, stream: true, ...(tools.length ? { tools } : {}), ...quick(model) }
  return send(record, url, apiKey, body, signal, async (response) => {
    if (!response.ok) throw new ProviderHttpError(response.status)
    if (!(response.headers.get("content-type") ?? "").includes("text/event-stream") || !response.body) {
      const { content, calls } = await readCompletion(response)
      if (content) onText(content)
      return { text: content ?? "", calls }
    }
    const reader = response.body.getReader()
    const decoder = new TextDecoder()
    let buffer = ""
    let text = ""
    const pending = new Map<number, { id: string; name: string; arguments: string; extra_content?: unknown }>()
    const take = (raw: string) => {
      const line = raw.trim()
      const payload = line.slice(5).trim()
      if (!line.startsWith("data:") || !payload || payload === "[DONE]") return
      const delta = (JSON.parse(payload) as { choices?: Array<{ delta?: {
        content?: string | null
        tool_calls?: Array<{ index?: number; id?: string; extra_content?: unknown; function?: { name?: string; arguments?: string } }>
      } }> }).choices?.[0]?.delta
      if (delta?.content) { text += delta.content; onText(delta.content) }
      for (const tc of delta?.tool_calls ?? []) {
        const index = tc.index ?? 0
        const call = pending.get(index) ?? { id: tc.id ?? `call_${index}`, name: "", arguments: "" }
        if (tc.id) call.id = tc.id
        if (tc.extra_content) call.extra_content = tc.extra_content
        call.name += tc.function?.name ?? ""
        call.arguments += tc.function?.arguments ?? ""
        if (index >= 12 || call.arguments.length > 32000) throw new Error("Proposal too large")
        pending.set(index, call)
      }
    }
    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      buffer += decoder.decode(value, { stream: true })
      const lines = buffer.split("\n")
      buffer = lines.pop()!
      lines.forEach(take)
    }
    take(buffer)
    const calls = [...pending.entries()].toSorted(([a], [b]) => a - b).map(([, c]) => ({
      id: c.id, type: "function", function: { name: c.name, arguments: c.arguments }, extra_content: c.extra_content
    }))
    return { text, calls: decodeCalls(calls) }
  })
}

async function complete(
  record: Recorder,
  baseUrl: (model: string) => string,
  apiKey: string,
  model: string,
  messages: readonly ChatMessage[],
  tools: readonly unknown[],
  signal: AbortSignal
) {
  const url = `${baseUrl(model).replace(/\/$/, "")}/chat/completions`
  const body = { model, stream: false, ...(tools.length ? { tools } : {}), messages }
  return send(record, url, apiKey, body, signal, readCompletion)
}

async function readCompletion(response: Response) {
  if (!response.ok) {
    throw new ProviderHttpError(response.status)
  }

  const json = (await response.json()) as {
    choices?: Array<{ message?: { content?: string | null; tool_calls?: ToolCall[] } }>
  }
  const msg = json.choices?.[0]?.message
  const calls = decodeCalls(msg?.tool_calls ?? [])
  return { content: msg?.content ?? null, calls }
}

// Routing and reply writing are short decisions; heavy hidden reasoning there cost ~10 s a call.
// Gemini's endpoint takes a different field, so it keeps its default.
const quick = (model: string) => isGemini(model) ? {} : { reasoning: { effort: "low" } }

const urlFrom = (name: string, fallback: string) =>
  Config.String(name).pipe(Config.withDefault(fallback), Effect.orElseSucceed(() => fallback))

const OpenRouter = Layer.effect(Provider, Effect.gen(function*() {
  const openRouter = yield* urlFrom("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1")
  const gemini = yield* urlFrom("GEMINI_BASE_URL", "https://generativelanguage.googleapis.com/v1beta/openai")
  const baseUrl = (model: string) => isGemini(model) ? gemini : openRouter
  const sql = yield* SqlClient.SqlClient
  // A failed write is logged and never costs the user their reply.
  const record: Recorder = (x) => Effect.runPromise(sql`
    INSERT INTO ai_requests (request, response, status, error, created_at, duration_ms)
    VALUES (${x.request}, ${x.response}, ${x.status}, ${x.error}, ${x.createdAt}, ${x.durationMs})
  `.pipe(Effect.asVoid, Effect.catchCause((cause) => Effect.logWarning("Could not record AI request", cause))))

  return Provider.of({
    disconnected: "The assistant isn't connected yet. Open Settings (Ctrl+,) to check the connection.",
    route: callOpenRouterStream.bind(null, record, baseUrl),
    complete: complete.bind(null, record, baseUrl),
    stream: streamText.bind(null, record, baseUrl)
  })
}))

export const OpenRouterReplyWriter = Coordinator.pipe(Layer.provide(OpenRouter))
