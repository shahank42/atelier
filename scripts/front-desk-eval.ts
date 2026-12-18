// Upper bound on routing success before running model trials. No provider calls.
import { routingTools } from "../packages/server/src/front-desk/coordinator.ts"

const cases = [
  ["Find the plan I used two months ago", 0, 80, "older_tasks"],
  ["Plan meals for this week", 0, 0, "create_task"],
  ["Make it vegetarian", 0, 1, "continue_task"],
  ["How is that going?", 1, 1, "read_task"],
  ["How much protein does this provide?", 1, 1, "ask_task"],
  ["Yes (two pending decisions)", 2, 2, "clarify"],
  ["Revise this week’s plan using last month’s as a reference", 2, 2, "continue_task"],
  ["Compare these plans in a new report, keep both originals", 2, 2, "create_task"],
  ["Use these two plans to make a third one", 2, 2, "create_task"]
] as const
for (const [message, selected, candidates, expected] of cases) {
  const available = routingTools(selected, candidates).some((tool) => tool.function.name === expected)
  if (!available) process.exitCode = 1
  process.stdout.write(`${available ? "available" : "blocked"} ${expected} ${message}\n`)
}
