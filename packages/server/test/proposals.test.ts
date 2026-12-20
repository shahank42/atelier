import { expect, test } from "bun:test"
import { proposal, toolsFor } from "../src/ai/proposals.ts"

const skill = { name: "weekly-report", description: "Writes the weekly report", instructions: "Use \"title\": then a list." }

test("skill proposals decode, including quoted keys inside instructions", () => {
  expect(proposal("save_skill", JSON.stringify(skill))).toEqual({ name: "save_skill", args: skill })
  for (const name of ["read_skill", "delete_skill"]) {
    expect(proposal(name, '{"name":"weekly-report"}')).toEqual({ name, args: { name: "weekly-report" } } as never)
  }
})

test("skill proposals reject bad names, limits, extra and duplicate keys", () => {
  for (const bad of [
    { name: "Weekly Report" }, { name: "../x" }, { name: "a".repeat(65) }, { description: "" },
    { description: "a".repeat(1025) }, { instructions: " " }, { instructions: "a".repeat(12001) }, { owner: "x" }
  ]) expect(proposal("save_skill", JSON.stringify({ ...skill, ...bad }))).toBeNull()
  expect(proposal("delete_skill", '{"name":"a","\\u006eame":"b"}')).toBeNull()
})

test("toolsFor publishes the skill limits", () => {
  expect(toolsFor(["save_skill"])[0]).toMatchObject({
    type: "function",
    function: { name: "save_skill", parameters: { required: ["name", "description", "instructions"], properties: { name: { maxLength: 64 }, description: { maxLength: 1024 } } } }
  })
})
