import { proposal } from "../../src/ai/proposals.ts"
import type { Subagent, SubagentId } from "@atelier/protocol"
import type { ToolCall } from "../../src/ai/provider.ts"

export function routeMatch(
  expected: string | number,
  ids: Map<string, SubagentId>,
  added: readonly Subagent[],
  changed: readonly Subagent[],
  calls: readonly ToolCall[],
  direct: boolean,
  reply: { readonly body: string; readonly taskIds?: readonly string[] } | undefined,
  before: readonly Pick<Subagent, "id" | "revision">[]
) {
  if (expected === "new" || typeof expected === "number") {
    return added.length === (expected === "new" ? 1 : expected) && changed.length === 0
  }
  const [operation, ref] = expected.split(":")
  if (operation === "rev") {
    return added.length === 0 && changed.length === 1 && changed[0]?.id === ids.get(ref!)
  }
  if (added.length || changed.length) return false
  if (operation === "direct") return direct
  const call = calls[0]?.function
  if (calls.length !== 1 || !call || call.name !== operation) return false
  const action = proposal(call.name, call.arguments)
  if (action?.name === "respond") return action.args.kind === ref && !!reply?.body.trim() && !reply.taskIds?.length
  if (action?.name === "quick_answer") return !!reply?.body.trim() && !reply.taskIds?.length
  if (action?.name === "clarify") return reply?.body === action.args.question
  if (!ref || (action?.name !== "read_task" && action?.name !== "ask_task")) return false
  const id = ids.get(ref)
  return !!id && action.args.id === id && reply?.taskIds?.length === 1 && reply.taskIds[0] === id &&
    before.some(t => t.id === id && t.revision === action.args.revision)
}

export function interaction(key: string, body: string, work: number, matched: boolean) {
  const words = body.match(/\S+/g)?.length ?? 0
  const questions = body.match(/\?/g)?.length ?? 0
  const closes = key === "thanks" || key === "stop"
  const brief = words > 0 && words <= (closes ? 12 : 40)
  return {
    words, questions, brief,
    ...(key === "overload" || key === "change" || key === "draft" || key === "edit"
      ? {} : { noUnnecessaryWork: work === 0 }),
    ...(key === "quick" ? { directAnswer: matched && body.trim() === "45" } : {}),
    ...(closes ? { [key === "thanks" ? "closure" : "withdrawal"]: matched && brief && questions === 0 } : {})
  }
}
