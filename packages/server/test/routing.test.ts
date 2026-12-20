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
