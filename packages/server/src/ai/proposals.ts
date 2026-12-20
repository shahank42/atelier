import { Schema } from "effect"
import { Skill, Tool, Toolkit } from "effect/ai"
import { Style } from "../front-desk/preferences.ts"

const text = (length: number) => Schema.Trimmed.check(Schema.isMinLength(1), Schema.isMaxLength(length))
const target = { id: text(256), revision: Schema.Int }
const criteria = {
  outcome: Schema.optionalKey(text(1000)),
  constraints: Schema.optionalKey(text(1000)),
  evidence: Schema.optionalKey(text(1000))
}
const skill = Skill.Frontmatter.schema.fields
const tool = <const Name extends string, S extends Schema.Top>(name: Name, parameters: S) => Tool.make(name, { parameters })
export const ReadSkill = Tool.make("read_skill", {
  description: "Read the full instructions of one saved skill, by its name.",
  parameters: Schema.Struct({ name: skill.name }),
  success: Schema.String
})
const { tools } = Toolkit.make(
  tool("respond", Schema.Struct({ kind: Schema.Literals(["greeting", "capabilities", "acknowledge", "withdraw", "unsupported"]) })),
  tool("quick_answer", Schema.Struct({ question: text(4000) })),
  tool("check_plan", Schema.Struct({ expectedAssignments: Schema.Int, coversRequest: Schema.Boolean, noDuplicates: Schema.Boolean, authorized: Schema.Boolean, preservesConstraints: Schema.Boolean, reason: text(1000) })),
  tool("create_task", Schema.Struct({ name: text(60), role: text(60), task: text(12000), ...criteria })),
  tool("continue_task", Schema.Struct({ ...target, task: text(12000), ...criteria })),
  tool("older_tasks", Schema.Struct({})),
  tool("retry_task", Schema.Struct(target)),
  tool("read_task", Schema.Struct(target)),
  tool("rename_intent", Schema.Struct({ source: Schema.Literals(["direct_request", "quoted_material", "other"]) })),
  tool("review_result", Schema.Struct({
    fulfillsAssignment: Schema.Boolean,
    respectsConstraints: Schema.Boolean,
    noUnrequestedPlaceholders: Schema.Boolean,
    exactFormat: Schema.Boolean,
    duplicatesCountedOnce: Schema.Boolean,
    claimsSupported: Schema.Boolean,
    reason: text(1000)
  })),
  tool("wait_for", Schema.Struct(target)),
  tool("ask_task", Schema.Struct({ ...target, question: text(4000) })),
  tool("query_room", Schema.Struct({ roomId: text(256), field: Schema.Literals(["purpose", "completed_summaries"]) })),
  tool("propose_room_name", Schema.Struct({ name: text(60), purpose: text(280) })),
  tool("clarify", Schema.Struct({ question: text(1000) })),
  tool("needs_input", Schema.Struct({ question: text(1000) })),
  tool("remember_style", Schema.Struct({ ...Style.fields, forget: Schema.optionalKey(Schema.Boolean) })),
  tool("save_skill", Schema.Struct({ name: skill.name, description: skill.description, instructions: text(12000) })),
  tool("delete_skill", Schema.Struct({ name: skill.name })),
  ReadSkill
)

type Operation = keyof typeof tools
type Proposal = { [K in Operation]: { name: K; args: typeof tools[K]["parametersSchema"]["Type"] } }[Operation]

export const toolsFor = (names: readonly Operation[]) => names.map((name) => ({
  type: "function",
  function: { name, parameters: Tool.getJsonSchema(tools[name]) }
}))

export function proposal(name: string, raw: string): Proposal | null {
  if (!Object.hasOwn(tools, name) || typeof raw !== "string" || raw.length > 32000) return null
  try {
    // All inputs are flat. JSON.parse alone silently overwrites repeated keys.
    const keys = new Set<string>()
    for (const match of raw.matchAll(/("(?:[^"\\]|\\.)*")\s*:/g)) {
      const key = JSON.parse(match[1]!) as string
      if (keys.has(key)) return null
      keys.add(key)
    }
    const schema = tools[name as Operation].parametersSchema
    const args = Schema.decodeUnknownSync(schema)(JSON.parse(raw), { onExcessProperty: "error" })
    return { name, args } as Proposal
  } catch {
    return null
  }
}
