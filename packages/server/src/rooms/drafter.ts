import { RoomDraft } from "@atelier/protocol"
import { Context, Effect, Layer } from "effect"

const fillerPhrases = ["help me ", "i want to ", "i need to ", "i'd like to ", "let's ", "can you ", "please "]

const withoutFiller = (idea: string) => {
  const lowered = idea.toLowerCase()
  // the trailing space lets a filler-only idea ("help me") strip to nothing
  const filler = fillerPhrases.find((phrase) => `${lowered} `.startsWith(phrase))
  return filler === undefined ? idea : idea.slice(filler.length)
}

// whole code points only, so an emoji is never cut in half; length stays in the units the schema counts
const cap = (text: string, max: number) => {
  let out = ""
  for (const char of text) {
    if (out.length + char.length > max) break
    out += char
  }
  return out
}

const titleCase = (words: string) =>
  words
    .split(/\s+/)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(" ")

const draftName = (idea: string) =>
  cap(titleCase(withoutFiller(idea.trim()).split(/\s+/).slice(0, 3).join(" ")), 60)
    .replace(/[\p{P}\p{S}]+$/u, "")
    .trim() || "New room"

const draftPurpose = (idea: string) => {
  const trimmed = idea.trim()
  return cap(trimmed.charAt(0).toUpperCase() + trimmed.slice(1), 280).trimEnd()
}

export class RoomDrafter extends Context.Service<RoomDrafter, {
  draft(idea: string): Effect.Effect<RoomDraft>
}>()("atelier/RoomDrafter") {
  static readonly placeholder = Layer.succeed(RoomDrafter, {
    draft: (idea) => Effect.succeed(new RoomDraft({ name: draftName(idea), purpose: draftPurpose(idea) }))
  })
}
