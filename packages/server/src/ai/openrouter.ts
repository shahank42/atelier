import type { Message, Room } from "@atelier/protocol"
import { Config, Effect, Layer, Result } from "effect"
import { ReplyWriter, type ReplyContext } from "../front-desk/reply-writer.ts"
import { RoomDrafter } from "../rooms/drafter.ts"
import { Rooms } from "../rooms/rooms.ts"
import { AiSettingsStore } from "./settings.ts"
import { Subagents } from "./subagents.ts"

const MAX_BODY_CHARS = 30000
const MAX_TOOL_ROUNDS = 2
const NO_KEY_REPLY = "OpenRouter isn't connected yet. Open Settings (Ctrl+,) to add your OpenRouter API key."

interface ChatMessage {
  readonly role: "system" | "user" | "assistant" | "tool"
  readonly content: string | null
  readonly tool_calls?: ReadonlyArray<ToolCall>
  readonly tool_call_id?: string
}

interface ToolCall {
  readonly id: string
  readonly type: "function"
  readonly function: {
    readonly name: string
    readonly arguments: string
  }
}

interface StreamTurnResult {
  readonly content: string
  readonly toolCalls: ReadonlyArray<ToolCall>
}

const DELEGATE_TOOL = {
  type: "function",
  function: {
    name: "delegate_subagent",
    description:
      "Spawn a focused background helper that appears in the user's right side panel. Use this when a request benefits from parallel research, drafting, comparison, planning, or breaking down subtasks. You can call it multiple times in one turn.",
    parameters: {
      type: "object",
      properties: {
        name: {
          type: "string",
          description: "Short friendly title for this helper (2-4 words), e.g. 'Flight Options' or 'Budget Breakdown'"
        },
        role: {
          type: "string",
          description: "Short role label (1-2 words), e.g. 'Researcher', 'Planner', 'Writer', 'Analyst'"
        },
        task: {
          type: "string",
          description: "Clear, self-contained instructions for what this helper should figure out or produce"
        }
      },
      required: ["name", "role", "task"]
    }
  }
} as const

const SETUP_ROOM_TOOL = {
  type: "function",
  function: {
    name: "setup_room",
    description:
      "Name and set the purpose for this brand-new room once the user explains what they want to use it for.",
    parameters: {
      type: "object",
      properties: {
        name: {
          type: "string",
          description: "Short friendly room name (1-4 words), e.g. 'Tokyo Trip' or 'Garden'"
        },
        purpose: {
          type: "string",
          description: "One-sentence description of what this room is for"
        }
      },
      required: ["name", "purpose"]
    }
  }
} as const

const isOnboardingRoom = (room: Room): boolean =>
  room.name === "New room" && room.purpose.trim().length === 0

const parseSetupRoomArgs = (raw: string): { name: string; purpose: string } | null => {
  try {
    const parsed = JSON.parse(raw) as Record<string, unknown>
    const name = typeof parsed.name === "string" ? parsed.name.trim().slice(0, 60) : ""
    const purpose = typeof parsed.purpose === "string" ? parsed.purpose.trim().slice(0, 280) : ""
    return name.length > 0 ? { name, purpose } : null
  } catch {
    return null
  }
}

const capText = (value: string, max: number): string =>
  value.length <= max ? value : `${value.slice(0, max - 1)}…`

const summarize = (text: string): string => {
  const firstLine = text
    .split(/\r?\n/)
    .map((line) => line.replace(/^[#*\-\s]+/, "").trim())
    .find((line) => line.length > 0)
  return firstLine ? capText(firstLine, 140) : "Finished"
}

const frontDeskPrompt = (room: Room): string => {
  const purpose = room.purpose.trim()
  const onboarding = isOnboardingRoom(room)
  return [
    `You are the Front Desk assistant inside the "${room.name}" room of Atelier, a warm workspace app for everyday people.`,
    purpose ? `Room purpose: ${purpose}` : "",
    onboarding
      ? "This room is brand new and hasn't been set up yet. Once the user tells you what they want to use it for, call `setup_room` with a short friendly room name and one-sentence purpose, then welcome them and ask how they'd like to start."
      : "",
    "Write clearly, concisely, and warmly in plain language. Avoid developer jargon unless the user brings it up.",
    "When a user asks for something multi-part, complex, or that benefits from parallel analysis/research/drafting, call `delegate_subagent` to spin up one or more focused helpers. They appear live in the user's right panel and return their results to you so you can give a clear, cohesive answer.",
    "For quick, simple questions or casual chat, answer directly without spawning helpers."
  ].filter(Boolean).join("\n")
}

const historyToMessages = (room: Room, history: ReadonlyArray<Message>, isGreeting: boolean): Array<ChatMessage> => {
  const recent = history.slice(-24)
  const msgs: Array<ChatMessage> = [
    { role: "system", content: frontDeskPrompt(room) },
    ...recent.map((m): ChatMessage => ({
      role: m.author === "you" ? "user" : "assistant",
      content: m.body
    }))
  ]
  if (isGreeting && recent.length === 0) {
    msgs.push({
      role: "user",
      content: "I just opened a brand-new room. Greet me briefly in 1-2 warm sentences and ask what I want to use this room for so you can set it up."
    })
  }
  return msgs
}

const parseDelegateArgs = (raw: string): { name: string; role: string; task: string } => {
  try {
    const parsed = JSON.parse(raw) as Record<string, unknown>
    return {
      name: typeof parsed.name === "string" && parsed.name.trim() ? parsed.name.trim() : "Helper",
      role: typeof parsed.role === "string" && parsed.role.trim() ? parsed.role.trim() : "Assistant",
      task: typeof parsed.task === "string" && parsed.task.trim() ? parsed.task.trim() : "Help with the user's request"
    }
  } catch {
    return { name: "Helper", role: "Assistant", task: raw.trim() || "Help with the user's request" }
  }
}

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
  onDelta: (chunk: string) => Promise<void>
): Promise<StreamTurnResult> {
  const response = await fetch(`${baseUrl.replace(/\/$/, "")}/chat/completions`, {
    method: "POST",
    headers: requestHeaders(apiKey),
    body: JSON.stringify({
      model,
      messages,
      stream: true,
      ...(tools.length > 0 ? { tools, tool_choice: "auto" } : {})
    })
  })

  if (!response.ok) {
    const detail = await response.text().catch(() => "")
    throw new Error(`OpenRouter returned ${response.status}${detail ? `: ${detail.slice(0, 240)}` : ""}`)
  }

  const contentType = response.headers.get("content-type") ?? ""
  if (!contentType.includes("text/event-stream") || !response.body) {
    const json = (await response.json()) as {
      choices?: Array<{ message?: { content?: string | null; tool_calls?: Array<ToolCall> } }>
    }
    const msg = json.choices?.[0]?.message
    const content = msg?.content ?? ""
    if (content) await onDelta(content)
    return { content, toolCalls: msg?.tool_calls ?? [] }
  }

  const reader = response.body.getReader()
  const decoder = new TextDecoder()
  let buffer = ""
  let content = ""
  const toolCallMap = new Map<number, { id: string; name: string; arguments: string }>()

  const processLine = async (rawLine: string) => {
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
    try {
      parsed = JSON.parse(payload)
    } catch {
      return
    }
    const delta = parsed.choices?.[0]?.delta
    if (!delta) return
    if (typeof delta.content === "string" && delta.content.length > 0) {
      content += delta.content
      await onDelta(delta.content)
    }
    if (Array.isArray(delta.tool_calls)) {
      for (const tc of delta.tool_calls) {
        const index = tc.index ?? 0
        const existing = toolCallMap.get(index) ?? { id: tc.id ?? `call_${index}`, name: "", arguments: "" }
        if (tc.id) existing.id = tc.id
        if (tc.function?.name) existing.name += tc.function.name
        if (tc.function?.arguments) existing.arguments += tc.function.arguments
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
      await processLine(line)
      newline = buffer.indexOf("\n")
    }
  }
  if (buffer.trim().length > 0) {
    await processLine(buffer)
  }

  const toolCalls: Array<ToolCall> = [...toolCallMap.entries()]
    .toSorted(([a], [b]) => a - b)
    .map(([, tc]) => ({
      id: tc.id,
      type: "function",
      function: { name: tc.name, arguments: tc.arguments }
    }))

  return { content, toolCalls }
}

async function callOpenRouterSubagent(
  baseUrl: string,
  apiKey: string,
  model: string,
  room: Room,
  name: string,
  role: string,
  task: string
): Promise<string> {
  const response = await fetch(`${baseUrl.replace(/\/$/, "")}/chat/completions`, {
    method: "POST",
    headers: requestHeaders(apiKey),
    body: JSON.stringify({
      model,
      stream: false,
      messages: [
        {
          role: "system",
          content: [
            `You are "${name}" (${role}), a focused helper working inside the "${room.name}" room.`,
            room.purpose.trim() ? `Room purpose: ${room.purpose.trim()}` : "",
            "Complete the assigned task directly, concisely, and clearly. Start with a crisp one-line takeaway, then brief supporting details."
          ].filter(Boolean).join("\n")
        },
        { role: "user", content: task }
      ]
    })
  })

  if (!response.ok) {
    const detail = await response.text().catch(() => "")
    throw new Error(`OpenRouter returned ${response.status}${detail ? `: ${detail.slice(0, 200)}` : ""}`)
  }

  const json = (await response.json()) as {
    choices?: Array<{ message?: { content?: string | null } }>
  }
  return (json.choices?.[0]?.message?.content ?? "").trim() || "Done."
}

export const OpenRouterReplyWriter = Layer.effect(
  ReplyWriter,
  Effect.gen(function*() {
    const settings = yield* AiSettingsStore
    const subagents = yield* Subagents
    const rooms = yield* Rooms
    const drafter = yield* RoomDrafter
    const baseUrl = yield* Config.String("OPENROUTER_BASE_URL").pipe(
      Config.withDefault("https://openrouter.ai/api/v1"),
      Effect.orElseSucceed(() => "https://openrouter.ai/api/v1")
    )

    const runSubagent = Effect.fn("OpenRouter.subagent")(function*(
      room: Room,
      apiKey: string,
      model: string,
      toolCall: ToolCall
    ) {
      const { name, role, task } = parseDelegateArgs(toolCall.function.arguments)
      const spawned = yield* subagents.spawn(room.id, name, role, task)
      const outcome = yield* Effect.tryPromise({
        try: () => callOpenRouterSubagent(baseUrl, apiKey, model, room, name, role, task),
        catch: (error) => error instanceof Error ? error.message : String(error)
      }).pipe(Effect.result)

      if (Result.isSuccess(outcome)) {
        const output = capText(outcome.success, 12000)
        yield* subagents.finish(spawned.id, "done", summarize(output), output)
        return { toolCallId: toolCall.id, content: output }
      }
      const errMsg = capText(outcome.failure, 400)
      yield* subagents.finish(spawned.id, "failed", errMsg, "")
      return { toolCallId: toolCall.id, content: `Helper failed: ${errMsg}` }
    })

    const reply = Effect.fn("OpenRouterReplyWriter.reply")(function*(ctx: ReplyContext) {
      let currentRoom = ctx.room
      const config = yield* settings.resolve
      if (config.apiKey === null) {
        if (ctx.prompt !== null && isOnboardingRoom(currentRoom)) {
          const draft = yield* drafter.draft(ctx.prompt.body)
          yield* rooms.configure(currentRoom.id, draft.name, draft.purpose).pipe(
            Effect.catchTag("RoomNotFound", () => Effect.void)
          )
        }
        return NO_KEY_REPLY
      }
      const apiKey = config.apiKey
      const model = config.model
      const messages = historyToMessages(currentRoom, ctx.history, ctx.prompt === null)
      const runWithServices = Effect.runPromiseWith(yield* Effect.context())
      let streamedText = ""

      const emitDelta = (chunk: string) => runWithServices(ctx.onDelta(chunk))

      for (let round = 0; round <= MAX_TOOL_ROUNDS; round++) {
        const tools: Array<unknown> = round < MAX_TOOL_ROUNDS
          ? (isOnboardingRoom(currentRoom) ? [SETUP_ROOM_TOOL, DELEGATE_TOOL] : [DELEGATE_TOOL])
          : []
        const turn = yield* Effect.tryPromise({
          try: () => callOpenRouterStream(baseUrl, apiKey, model, messages, tools, async (chunk) => {
            streamedText += chunk
            await emitDelta(chunk)
          }),
          catch: (error) => error instanceof Error ? error.message : String(error)
        }).pipe(Effect.result)

        if (Result.isFailure(turn)) {
          const fallback = streamedText.trim()
            ? `${streamedText.trim()}\n\n(Stopped early: ${turn.failure})`
            : `I couldn't reach OpenRouter right now (${turn.failure}). Check your API key or model in Settings.`
          return capText(fallback, MAX_BODY_CHARS)
        }

        const { content, toolCalls } = turn.success
        const handledCalls = toolCalls.filter(
          (tc) => tc.function.name === "delegate_subagent" || tc.function.name === "setup_room"
        )
        if (handledCalls.length === 0) {
          const finalBody = (streamedText || content).trim()
          return capText(finalBody || "Done.", MAX_BODY_CHARS)
        }

        messages.push({
          role: "assistant",
          content: content || null,
          tool_calls: handledCalls
        })

        const results = yield* Effect.forEach(
          handledCalls,
          (tc) => {
            if (tc.function.name === "setup_room") {
              const args = parseSetupRoomArgs(tc.function.arguments)
              if (args === null) {
                return Effect.succeed({ toolCallId: tc.id, content: "Invalid room name." })
              }
              return rooms.configure(currentRoom.id, args.name, args.purpose).pipe(
                Effect.map((updated) => {
                  currentRoom = updated
                  return { toolCallId: tc.id, content: `Room configured as "${updated.name}".` }
                }),
                Effect.catchTag("RoomNotFound", () => Effect.succeed({ toolCallId: tc.id, content: "Room not found." }))
              )
            }
            return runSubagent(currentRoom, apiKey, model, tc)
          },
          { concurrency: "unbounded" }
        )

        for (const result of results) {
          messages.push({
            role: "tool",
            tool_call_id: result.toolCallId,
            content: result.content
          })
        }

        if (streamedText.trim().length > 0 && !streamedText.endsWith("\n")) {
          streamedText += "\n\n"
          yield* ctx.onDelta("\n\n")
        }
      }

      return capText(streamedText.trim() || "Done.", MAX_BODY_CHARS)
    })

    return ReplyWriter.of({ reply })
  })
)
