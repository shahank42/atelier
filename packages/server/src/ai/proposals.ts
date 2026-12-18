import { Schema } from "effect"

const text = (length: number) => Schema.Trimmed.check(Schema.isMinLength(1), Schema.isMaxLength(length))
const target = { id: text(256), revision: Schema.Int }
const criteria = {
  outcome: Schema.optionalKey(text(1000)),
  constraints: Schema.optionalKey(text(1000)),
  evidence: Schema.optionalKey(text(1000))
}
const operations = {
  create_task: Schema.Struct({ name: text(60), role: text(60), task: text(12000), ...criteria }),
  continue_task: Schema.Struct({ ...target, task: text(12000), ...criteria }),
  older_tasks: Schema.Struct({}),
  read_task: Schema.Struct(target),
  wait_for: Schema.Struct(target),
  ask_task: Schema.Struct({ ...target, question: text(4000) }),
  query_room: Schema.Struct({ roomId: text(256), field: Schema.Literals(["purpose", "completed_summaries"]) }),
  setup_room: Schema.Struct({ name: text(60), purpose: text(280) }),
  clarify: Schema.Struct({ question: text(1000) }),
  needs_input: Schema.Struct({
    question: text(1000)
  })
}

type Operation = keyof typeof operations
type Proposal = { [K in Operation]: { name: K; args: typeof operations[K]["Type"] } }[Operation]

export const toolsFor = (names: readonly Operation[]) => names.map((name) => ({
  type: "function",
  function: { name, parameters: Schema.toJsonSchemaDocument(operations[name]).schema }
}))

export function proposal(name: string, raw: string): Proposal | null {
  if (!Object.hasOwn(operations, name) || typeof raw !== "string" || raw.length > 32000) return null
  try {
    // All inputs are flat. JSON.parse alone silently overwrites repeated keys.
    const keys = new Set<string>()
    for (const match of raw.matchAll(/("(?:[^"\\]|\\.)*")\s*:/g)) {
      const key = JSON.parse(match[1]!) as string
      if (keys.has(key)) return null
      keys.add(key)
    }
    const schema = operations[name as Operation]
    const args = Schema.decodeUnknownSync(schema)(JSON.parse(raw), { onExcessProperty: "error" })
    return { name, args } as Proposal
  } catch {
    return null
  }
}
