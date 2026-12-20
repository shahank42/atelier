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
