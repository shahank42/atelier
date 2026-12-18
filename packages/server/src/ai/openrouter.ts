import { Config, Effect, Layer, Schema } from "effect"
import { Provider, ProviderHttpError, ToolCall, type ChatMessage } from "./provider.ts"
import { Coordinator } from "../front-desk/coordinator.ts"

const decodeCalls = Schema.decodeUnknownSync(Schema.Array(ToolCall))

const requestHeaders = (apiKey: string): Record<string, string> => ({
  Authorization: `Bearer ${apiKey}`,
  "Content-Type": "application/json",
  "HTTP-Referer": "https://atelier.local",
  "X-Title": "Atelier"
})

async function callOpenRouterStream(
  baseUrl: string,
  apiKey: string,
  model: string,
  messages: ReadonlyArray<ChatMessage>,
  tools: ReadonlyArray<unknown>,
  signal: AbortSignal
): Promise<readonly ToolCall[]> {
  const response = await fetch(`${baseUrl.replace(/\/$/, "")}/chat/completions`, {
    method: "POST",
    signal: AbortSignal.any([signal, AbortSignal.timeout(60000)]),
    headers: requestHeaders(apiKey),
    body: JSON.stringify({
      model,
      messages,
      stream: true,
      tools, tool_choice: "required"
    })
  })

  if (!response.ok) {
    await response.body?.cancel().catch(() => {})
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
  const toolCallMap = new Map<number, { id: string; name: string; arguments: string }>()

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
      function: { name: tc.name, arguments: tc.arguments }
    }))

  return decodeCalls(toolCalls)
}

async function complete(
  baseUrl: string,
  apiKey: string,
  model: string,
  messages: readonly ChatMessage[],
  tools: readonly unknown[],
  signal: AbortSignal
) {
  const response = await fetch(`${baseUrl.replace(/\/$/, "")}/chat/completions`, {
    method: "POST",
    signal: AbortSignal.any([signal, AbortSignal.timeout(60000)]),
    headers: requestHeaders(apiKey),
    body: JSON.stringify({
      model,
      stream: false,
      ...(tools.length ? { tools } : {}),
      messages
    })
  })

  if (!response.ok) {
    const detail = await response.text().catch(() => "")
    throw new Error(`OpenRouter returned ${response.status}${detail ? `: ${detail.slice(0, 200)}` : ""}`)
  }

  const json = (await response.json()) as {
    choices?: Array<{ message?: { content?: string | null; tool_calls?: ToolCall[] } }>
  }
  const msg = json.choices?.[0]?.message
  const calls = decodeCalls(msg?.tool_calls ?? [])
  return { content: msg?.content ?? null, calls }
}

const OpenRouter = Layer.effect(Provider, Effect.gen(function*() {
    const baseUrl = yield* Config.String("OPENROUTER_BASE_URL").pipe(
      Config.withDefault("https://openrouter.ai/api/v1"),
      Effect.orElseSucceed(() => "https://openrouter.ai/api/v1")
    )

  return Provider.of({
    disconnected: "OpenRouter isn't connected yet. Open Settings (Ctrl+,) to add your OpenRouter API key.",
    route: callOpenRouterStream.bind(null, baseUrl),
    complete: complete.bind(null, baseUrl)
  })
}))

export const OpenRouterReplyWriter = Coordinator.pipe(Layer.provide(OpenRouter))
