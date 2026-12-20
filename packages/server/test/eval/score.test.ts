import { SubagentId } from "@atelier/protocol"
import { expect, test } from "bun:test"
import { interaction, routeMatch } from "./score.ts"

test("a read must target the original task, even when nothing changed", () => {
  const ids = new Map([["rice", SubagentId.make("a")]])
  const read = (args: string) => routeMatch("read_task:rice", ids, [], [], [{
    id: "call", type: "function", function: { name: "read_task", arguments: args }
  }], false, { body: "Result", taskIds: ["a"] }, [{ id: SubagentId.make("a"), revision: 1 }])
  expect(read('{"id":"a","revision":1}')).toBe(true)
  expect(read('{"id":"b","revision":1}')).toBe(false)
  expect(read('{"id":"a","revision":2}')).toBe(false)
  expect(read("invalid")).toBe(false)
})

test("all suites refer only to rooms and earlier steps in those rooms", async () => {
  for (const [suite, count] of [["cases", 16], ["hard", 11], ["conversation", 13], ["references", 3]] as const) {
    const { rooms, steps } = await Bun.file(import.meta.dir + "/" + suite + ".json").json()
    expect(steps).toHaveLength(count)
    const seen = new Map<string, string>()
    for (const [key, room, , expected, refs = []] of steps) {
      expect(rooms).toHaveProperty(room)
      expect(seen.has(key)).toBe(false)
      const target = String(expected).match(/^(?:rev|read_task|ask_task):(.+)$/)?.[1]
      for (const ref of target ? [...refs, target] : refs) expect(seen.get(ref)).toBe(room)
      seen.set(key, room)
    }
  }
})

const match = (expected: string, name: string, args: string, taskIds: string[] = []) =>
  routeMatch(expected, new Map(), [], [], [{
    id: "call", type: "function", function: { name, arguments: args }
  }], false, { body: "Okay", taskIds }, [])

test("conversation routes require the right tool, no new work and no linked task", () => {
  expect(match("respond:withdraw", "respond", '{"kind":"withdraw"}')).toBe(true)
  expect(match("respond:withdraw", "respond", '{"kind":"acknowledge"}')).toBe(false)
  expect(match("respond:withdraw", "respond", '{"kind":"withdraw"}', ["a"])).toBe(false)
  expect(match("quick_answer", "quick_answer", '{"question":"18% of 250?"}')).toBe(true)
  expect(match("quick_answer", "quick_answer", "{}")).toBe(false)
})

test("interaction quality is separate from routing", () => {
  expect(interaction("quick", "45", 0, true).directAnswer).toBe(true)
  expect(interaction("quick", "It is 45.", 0, true).directAnswer).toBe(false)
  expect(interaction("thanks", "Anything else?", 0, true)).toMatchObject({ questions: 1, closure: false })
  expect(interaction("stop", "Okay.", 0, true)).toMatchObject({ withdrawal: true, noUnnecessaryWork: true })
  expect(interaction("stop", "Okay.", 1, false)).toMatchObject({ withdrawal: false, noUnnecessaryWork: false })
  expect(interaction("hello", "hello ".repeat(41), 0, true).brief).toBe(false)
})
