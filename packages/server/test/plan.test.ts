import { expect, test } from "bun:test"
import { checkPlan } from "../src/front-desk/plan.ts"
import { proposal } from "../src/ai/proposals.ts"

const pass = {
  expectedAssignments: 1, coversRequest: true, noDuplicates: true, authorized: true,
  preservesConstraints: true, reason: "Repair this plan"
}

function audit(verdict: object) {
  const action = proposal("continue_task", JSON.stringify({ id: "trip", revision: 1, task: "Change date" }))
  return checkPlan({
    async complete(_, __, messages, tools) {
      expect(tools).toMatchObject([{ function: { name: "check_plan" } }])
      expect(messages[1]?.content).toContain("Change date")
      return { content: null, calls: [{
        type: "function", id: "audit", function: { name: "check_plan", arguments: JSON.stringify(verdict) }
      }] }
    }
  }, "", "", [], [action], [], "Change date", new AbortController().signal)
}

test("revision requires a complete affirmative plan review", async () => {
  expect(await audit(pass)).toBeNull()
  for (const field of ["coversRequest", "noDuplicates", "authorized", "preservesConstraints"]) {
    expect(await audit({ ...pass, [field]: false })).toBe(pass.reason)
  }
  expect(await audit({ ...pass, expectedAssignments: 0 })).toContain("Expected 0")
  expect(await audit({})).toContain("could not be verified")
})
