export function reviewFixture(tools?: unknown[], expectedAssignments = 1) {
  const tool = tools?.[0] as { function?: { name?: string } } | undefined
  if (tool?.function?.name === "check_plan") return Response.json({ choices: [{ message: { tool_calls: [{
    id: "plan", type: "function", function: {
      name: "check_plan",
      arguments: JSON.stringify({
        expectedAssignments, coversRequest: true, noDuplicates: true, authorized: true, preservesConstraints: true, reason: "Fixture accepted"
      })
    }
  }] } }] })
  if (tool?.function?.name !== "review_result") return
  return Response.json({ choices: [{ message: { tool_calls: [{
    id: "review", type: "function", function: {
      name: "review_result",
      arguments: JSON.stringify({
        fulfillsAssignment: true, respectsConstraints: true, claimsSupported: true, noUnrequestedPlaceholders: true, exactFormat: true, duplicatesCountedOnce: true, reason: "Fixture accepted"
      })
    }
  }] } }] })
}

/** The Front Desk's "write the reply" call (streamed, no tools): say the notes back in two pieces. */
export function speakFixture(body: { stream?: boolean; tools?: unknown[]; messages?: Array<{ content: string | null }> }) {
  if (!body.stream || body.tools?.length) return null
  const { notes } = JSON.parse(body.messages?.at(-1)?.content ?? "{}") as { notes?: string }
  const half = Math.floor((notes ?? "").length / 2)
  const sse = [notes?.slice(0, half), notes?.slice(half)]
    .map((content) => `data: ${JSON.stringify({ choices: [{ delta: { content } }] })}\n\n`).join("")
  return new Response(sse + "data: [DONE]\n\n", { headers: { "content-type": "text/event-stream" } })
}

type DeskBody = { stream?: boolean; tools?: unknown[]; messages?: Array<{ role: string; content: string | null }> }
const sse = (deltas: unknown[]) => new Response(
  deltas.map((delta) => `data: ${JSON.stringify({ choices: [{ delta }] })}\n\n`).join("") + "data: [DONE]\n\n",
  { headers: { "content-type": "text/event-stream" } })

/** The Front Desk conversation: on the user's turn use `calls` (if any), afterwards say back what the tools returned. */
export function deskFixture(body: DeskBody, calls: (prompt: string) => unknown[]) {
  if (!body.stream || !body.tools?.length) return null
  const messages = body.messages ?? []
  const last = messages.at(-1)
  const fresh = last?.role === "user" && !last.content?.startsWith('{"finished"')
  const wanted = fresh ? calls(last.content ?? "") : []
  if (wanted.length) return sse([{ tool_calls: wanted.map((call, index) => ({ index, ...(call as object) })) }])
  const finished = last?.content?.startsWith('{"finished"')
    ? (JSON.parse(last.content) as { finished: Array<{ output: string; summary: string }> }).finished.map((t) => t.output || t.summary).join("\n\n")
    : null
  const prompt = messages.findLastIndex((m) => m.role === "user" && !m.content?.startsWith('{"finished"'))
  const said = finished ?? (messages.slice(prompt + 1).filter((m) => m.role !== "assistant").map((m) => m.content).join("\n") || "Hello")
  const half = Math.floor(said.length / 2)
  return sse([{ content: said.slice(0, half) }, { content: said.slice(half) }])
}
