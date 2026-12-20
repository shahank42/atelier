import { SubagentId } from "@atelier/protocol"
import { expect, test } from "bun:test"
import { checkRoute, routingTools } from "../src/front-desk/routing.ts"

test("a single attached task is the scope of the request", () => {
  const names = routingTools(1, 1).map(t => t.function.name)
  expect(names.toSorted()).toEqual(["ask_task", "clarify", "continue_task", "read_task", "respond"])
})

const call = (name: string, args: object) => ({
    type: "function" as const, id: "call", function: { name, arguments: JSON.stringify(args) }
  })

test("an invalid read cannot escalate during correction, even with other tools exposed", () => {
  const tools = routingTools(0, 2, true)
  const read = call("read_task", { id: "rice", revision: 1 })
  const targets = [{ id: SubagentId.make("rice"), revision: 1, status: "done" as const }]
  const allowed = (...calls: typeof read[]) =>
    checkRoute(calls, tools, targets, [{ id: "calendar" }], ["read_task"]).valid
  expect(allowed(read)).toBe(true)
  expect(allowed(call("clarify", { question: "Which one?" }))).toBe(true)
  expect(allowed(call("read_task", { id: "other", revision: 1 }))).toBe(false)
  expect(allowed(call("read_task", { id: "rice", revision: 2 }))).toBe(false)
  for (const action of [
    call("create_task", { name: "Movies", role: "Planner", task: "Choose a film" }),
    call("continue_task", { id: "rice", revision: 1, task: "Change it" }),
    call("query_room", { roomId: "calendar", field: "purpose" }),
    call("propose_room_name", { name: "Changed", purpose: "Other" })
  ]) {
    expect(allowed(action)).toBe(false)
    expect(allowed(read, action)).toBe(false)
  }
})

test("retry requires a failed task at the current revision and cannot replace a read", () => {
  const tools = routingTools(0, 1, false, true)
  const task = { id: SubagentId.make("split"), revision: 2, status: "failed" as const }
  const calls = [call("retry_task", { id: task.id, revision: 2 })]
  expect(checkRoute(calls, tools, [task], []).valid).toBe(true)
  expect(checkRoute(calls, tools, [task], [], ["read_task"]).valid).toBe(false)
  expect(checkRoute(calls, tools, [{ ...task, revision: 3 }], []).valid).toBe(false)
  for (const status of ["working", "done", "unknown", "cancelled"] as const) {
    expect(checkRoute(calls, tools, [{ ...task, status }], []).valid).toBe(false)
  }
})

test("several room reads may share a turn, but never with other work", () => {
  const tools = routingTools(0, 0, true)
  const rooms = [{ id: "diet" }]
  const purpose = call("query_room", { roomId: "diet", field: "purpose" })
  const done = call("query_room", { roomId: "diet", field: "completed_summaries" })
  const valid = (...calls: typeof purpose[]) => checkRoute(calls, tools, [], rooms).valid
  expect(valid(purpose, done)).toBe(true)
  expect(valid(purpose, call("create_task", { name: "Diet", role: "Planner", task: "Track meals" }))).toBe(false)
  expect(valid(call("query_room", { roomId: "gone", field: "purpose" }), done)).toBe(false)
})
