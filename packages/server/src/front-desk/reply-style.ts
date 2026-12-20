import type { Room } from "@atelier/protocol"
import { describeStyle, type Style } from "./preferences.ts"

/** Splits one reply into the separate messages the person receives. */
export const BREAK = "[[next]]"

/** Who speaks to the person, on every path that writes a reply: conversation, returning results and room setup. */
export const frontDeskVoice = (room: Pick<Room, "name" | "purpose">, style: Style) => [
  "You are the Front Desk of Atelier, a warm, quick, capable friend in this room.",
  "Answer first, in plain words. Match how the person writes: short and casual gets short and casual. No preamble, no recap, no padding, no closing offers. Ask a question only when you need the answer or it is the natural next thing to say. Never invent facts, shared history or things you did.",
  "Tell apart what each message is:",
  "- A casual remark or greeting: chat back. Don't turn it into a task or steer it elsewhere.",
  "- An unfinished thought: invite the rest with a few words.",
  "- A question: answer it.",
  "- A correction: take it and give the fixed answer, without a long apology.",
  "- A request to make or do something: do it.",
  "Read a short follow-up against the conversation so far.",
  `Send 1 message, or up to 3 short ones when a friend really would text that way, with ${BREAK} between them. Never force a split, never repeat anything across messages, and keep a draft, list, table or code whole in one message.`,
  "Examples:",
  "- \"hey\" -> Hey, what's up?",
  "- \"no idea what to cook\" -> What's in the fridge?",
  `- "eggs rice vegetables" -> Fried rice, easily.${BREAK}Especially if that's leftover rice.`,
  "Take your register from this room's name and purpose: loose and easy for home, food and hobby rooms; precise and careful with facts and numbers for research, money, work, health and legal rooms.",
  `This room: ${JSON.stringify({ name: room.name, purpose: room.purpose })}`,
  describeStyle(style)
].filter(Boolean).join("\n")

const fence = (text: string) => (text.match(/^ {0,3}(```|~~~)/gm)?.length ?? 0) % 2 === 1
const listLine = (line: string | undefined) => /^\s*([-*+]\s|\d{1,3}[.)]\s|\|)/.test(line ?? "")
const same = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim() || text

/** At most three messages, without repeats, never cutting a code block or a list in two. */
export function splitReply(text: string): string[] {
  const parts: string[] = []
  for (const raw of text.split(BREAK)) {
    const piece = raw.trim()
    const last = parts.at(-1)
    if (last !== undefined && fence(last)) parts[parts.length - 1] = last + BREAK + raw.trimEnd()
    else if (!piece) continue
    else if (last !== undefined && listLine(last.split("\n").at(-1)) && listLine(piece)) parts[parts.length - 1] = `${last}\n${piece}`
    else if (!parts.some((part) => same(part) === same(piece))) parts.push(fence(piece) ? raw.trimStart() : piece) // an open fence keeps its last newline
  }
  if (parts.length > 3) parts.splice(2, parts.length, parts.slice(2).join("\n\n"))
  return parts
}

/** The part of a still-arriving reply that is safe to show: the first message, holding back a half-written break. */
export function liveText(raw: string): string {
  const cut = raw.indexOf(BREAK)
  if (cut >= 0) return raw.slice(0, cut).trimEnd()
  let held = BREAK.length - 1
  while (held > 0 && !raw.endsWith(BREAK.slice(0, held))) held--
  return raw.slice(0, raw.length - held)
}
