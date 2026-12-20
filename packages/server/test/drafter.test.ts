import { expect, test } from "bun:test"
import { Effect } from "effect"
import { RoomDrafter } from "../src/rooms/drafter.ts"

const draft = (idea: string) =>
  Effect.runPromise(Effect.gen(function*() {
    const drafter = yield* RoomDrafter
    return yield* drafter.draft(idea)
  }).pipe(Effect.provide(RoomDrafter.placeholder)))

const label = (idea: string) => idea.length > 28 ? `${JSON.stringify(idea.slice(0, 28))}…` : JSON.stringify(idea)

// [idea, expected name] — contract: strip one leading filler phrase, first 3 words, Title Case,
// trailing punctuation off, 60 chars max, "New room" when nothing is left.
const nameCases: ReadonlyArray<readonly [string, string]> = [
  ["help me plan my sister's wedding", "Plan My Sister's"],
  ["I want to learn piano", "Learn Piano"],
  ["I need to move house", "Move House"],
  ["I'd like to start a book club", "Start A Book"],
  ["Let's plan a holiday", "Plan A Holiday"],
  ["Can you organise the shed", "Organise The Shed"],
  ["Please fix the bike", "Fix The Bike"],
  ["HELP ME plan a trip", "Plan A Trip"],
  ["Help Me Plan A Trip", "Plan A Trip"],
  ["hElP mE plan a trip", "Plan A Trip"],
  ["keep track of the garden", "Keep Track Of"],
  ["keep\ttrack\nof the garden", "Keep Track Of"],
  ["keep   track of", "Keep Track Of"],
  ["Garden", "Garden"],
  ["plan a", "Plan A"],
  ["Plan a trip!", "Plan A Trip"],
  ["Plan a trip.", "Plan A Trip"],
  ["Plan a trip...", "Plan A Trip"],
  ["Plan a trip!!!", "Plan A Trip"],
  ["Sort out my finances?", "Sort Out My"],
  ["  plan a trip  ", "Plan A Trip"],
  ["a".repeat(70), "A" + "a".repeat(59)],
  [`${"x".repeat(30)} ${"y".repeat(30)} ${"z".repeat(30)}`, `${"X" + "x".repeat(29)} ${"Y" + "y".repeat(28)}`],
  ["", "New room"],
  ["   ", "New room"],
  ["🎉🎉", "New room"],
  ["🎉 party plans", "🎉 Party Plans"],
  ["café plans for spring", "Café Plans For"],
  ["über cool room", "Über Cool Room"],
  ["help me", "New room"],
  ["please", "New room"]
]

for (const [idea, expected] of nameCases) {
  test(`name ${label(idea)} -> ${JSON.stringify(expected)}`, async () => {
    expect((await draft(idea)).name).toBe(expected)
  })
}

// [idea, expected purpose] — contract: first letter uppercased, 280 chars max.
const purposeCases: ReadonlyArray<readonly [string, string]> = [
  ["keep track of the garden", "Keep track of the garden"],
  ["Plan a trip", "Plan a trip"],
  ["  plan a trip  ", "Plan a trip"],
  ["1st idea", "1st idea"],
  ["élan vital", "Élan vital"],
  ["🌱 plant seeds", "🌱 plant seeds"],
  ["a".repeat(280), "A" + "a".repeat(279)],
  ["a".repeat(300), "A" + "a".repeat(279)]
]

for (const [idea, expected] of purposeCases) {
  test(`purpose ${label(idea)} -> ${JSON.stringify(expected).slice(0, 40)}`, async () => {
    expect((await draft(idea)).purpose).toBe(expected)
  })
}

test("drafts the two contract examples whole", async () => {
  expect(await draft("help me plan my sister's wedding")).toMatchObject({
    name: "Plan My Sister's",
    purpose: "Help me plan my sister's wedding"
  })
  expect(await draft("Keep track of the garden")).toMatchObject({
    name: "Keep Track Of",
    purpose: "Keep track of the garden"
  })
})

test("every draft fits RoomName and RoomPurpose whatever the idea is", async () => {
  const ideas = ["", " ", "\n\t ", "!!!", "?", "...", "🎉", "help me", "please ", "a".repeat(1000), "ß" + "a".repeat(279), "a".repeat(279) + " b",
    "a" + "🌱".repeat(141), " word ".repeat(100), "Ünïcödé ".repeat(20), "🙂🙂🙂 🙂 🙂🙂🙂🙂"]
  for (const idea of ideas) {
    const drafted = await draft(idea)
    expect(drafted.name.length).toBeGreaterThanOrEqual(1)
    expect(drafted.name.length).toBeLessThanOrEqual(60)
    expect(drafted.name).toBe(drafted.name.trim())
    expect(drafted.purpose.length).toBeLessThanOrEqual(280)
    // a lone surrogate would make the desktop app reject the reply
    expect(drafted.purpose.isWellFormed() && drafted.name.isWellFormed()).toBe(true)
  }
})
