import { Message, MessageId, RoomId } from "@atelier/protocol"
import { expect, test } from "bun:test"
import { answerContext, selectHistory, taskCandidates } from "../src/memory/history.ts"

test("a quote survives the context window and excludes later concurrent submissions", () => {
  const messages = Array.from({ length: 50 }, (_, i) => new Message({
    id: MessageId.make(String(i)), roomId: RoomId.make("a"), author: "you",
    body: i === 0 ? "Oats except Fridays" : String(i), createdAt: i * 86400000
  }))
  const prompt = new Message({ ...messages[40]!, replyTo: messages[0]!.id })
  const selected = selectHistory(messages, prompt)
  expect(selected.at(0)?.body).toBe("Oats except Fridays")
  expect(selected.at(-1)).toBe(prompt)
  expect(selected).toHaveLength(22)
  expect(selected).not.toContain(messages[41])
  expect(selectHistory(messages, new Message({ ...prompt, roomId: RoomId.make("b") }))).toHaveLength(1)
})

test("old quoted work and pending questions survive a busy room without overriding explicit selection", () => {
  const tasks = Array.from({ length: 80 }, (_, i) => ({
    id: String(i), updatedAt: i, status: i === 1 ? "needs_input" : "done"
  }))
  const quote = new Message({
    id: MessageId.make("original"), roomId: RoomId.make("a"), author: "front_desk",
    body: "Meal plan", createdAt: 1, taskIds: ["0"]
  })
  const prompt = new Message({ ...quote, author: "you", id: MessageId.make("later"), taskIds: [], replyTo: quote.id })
  const history = [quote, new Message({ ...quote, id: MessageId.make("other"), taskIds: ["2"] }), prompt]
  expect(taskCandidates(tasks, history, prompt).slice(0, 4).map(t => t.id)).toEqual(["0", "2", "1", "79"])
  expect(taskCandidates(tasks, history, new Message({ ...prompt, taskIds: ["7","3"] })).map(t => t.id)).toEqual(["7","3"])
})

test("a follow-up keeps a long answer unless it quotes something else", () => {
  const first = new Message({ id: MessageId.make("first"), roomId: RoomId.make("a"), author: "front_desk", body: "Earlier", createdAt: 1 })
  const plan = new Message({ ...first, id: MessageId.make("plan"), body: "x".repeat(30000), createdAt: 2 })
  const prompt = new Message({ ...first, id: MessageId.make("why"), author: "you", body: "Why?", createdAt: 3 })
  const context = (p: Message) => answerContext(selectHistory([first, plan, p], p), p)
  expect(context(prompt)).toEqual([plan])
  expect(context(new Message({ ...prompt, replyTo: first.id }))).toEqual([first])
})
