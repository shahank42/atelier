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
