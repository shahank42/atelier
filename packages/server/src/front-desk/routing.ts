import type { Subagent } from "@atelier/protocol"
import { proposal, toolsFor } from "../ai/proposals.ts"
import type { ToolCall } from "../ai/provider.ts"

const descriptions = {
  respond: "Reply without doing work. Use for greetings, what you can do, thanks, closing the conversation, taking over personally, or unavailable actions like sending or scheduling.",
  quick_answer: "Only standalone arithmetic or a short factual lookup. Forbidden if the user requests a task, saving, tracking, or future reference. Always use create_task for a plan, prioritization, draft or any work the user may revise.",
  retry_task: "Only when explicitly asked to try again, rerun the failed assignment unchanged. Never for status or explanation questions.",
  read_task: "Return an existing result or status. Use for 'show me this' without new work.",
  ask_task: "Answer a new question about existing work, including recalculations. Does not change the task.",
  continue_task: "Revise an existing assignment or supply missing input. Keep all previous constraints except requested changes.",
  create_task: "Start independent work, or one new synthesis from multiple selected sources. Never for a follow-up.",
  propose_room_name: "Suggest a room name and purpose for confirmation ONLY when the user requests a rename. Never for a task or another room.",
  query_room: "Read another room's data needed for this request. Use its exact ID. Include the relevant facts in the eventual assignment.",
  older_tasks: "Look up earlier tasks before guessing an older reference.",
  clarify: "Ask one short question if the request or target is unclear."
}

export function routingTools(selected: number, candidates: number, hasRooms = false, hasFailure = false) {
  const names: (keyof typeof descriptions)[] = ["respond", "clarify"]
  if (candidates) names.push("read_task", "ask_task", "continue_task")
  if (hasFailure) names.push("retry_task")
  if (selected !== 1) names.push("create_task")
  if (!selected) {
    names.push("quick_answer")
    if (candidates > 24) names.push("older_tasks")
    if (hasRooms) names.push("query_room")
    names.push("propose_room_name")
  }
  return toolsFor(names).map(({ type, function: fn }, i) => ({
    type, function: { ...fn, description: descriptions[names[i]!] }
  }))
}

type Tools = ReturnType<typeof routingTools>
type Target = Pick<Subagent, "id" | "revision" | "status">

// A correction may repair arguments, but cannot switch operations or add work.
export function checkRoute(
  calls: readonly ToolCall[], tools: Tools, visible: readonly Target[], rooms: readonly { id: string }[],
  retry?: readonly string[]
) {
  const actions = calls.map(c => proposal(c.function.name, c.function.arguments))
  const targets = new Set<string>()
  const valid = calls.length > 0 && calls.length <= 12 && actions.every((action, i) => {
    if (!action || !tools.some(t => t.function.name === action.name)) return false
    if (action.name === "clarify") return calls.length === 1
    if (retry && (calls.length !== retry.length || retry[i] !== action.name)) return false
    switch (action.name) {
      case "respond":
      case "quick_answer":
      case "older_tasks":
      case "propose_room_name": return calls.length === 1
      // Several reads in one turn are fine (purpose and summaries of one room, or two rooms), but only reads.
      case "query_room": return actions.every(a => a?.name === "query_room") && rooms.some(r => r.id === action.args.roomId)
      case "create_task": return true
      case "retry_task":
      case "read_task":
      case "ask_task":
      case "continue_task": {
        const { id, revision } = action.args
        const task = visible.find(t => t.id === id && t.revision === revision)
        if (!task || targets.has(id)) return false
        if (action.name === "retry_task" && task.status !== "failed") return false
        targets.add(id)
        return action.name !== "continue_task" || (task.status !== "unknown" && task.status !== "cancelled")
      }
      default: return false
    }
  })
  return { valid, actions }
}
