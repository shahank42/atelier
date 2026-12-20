import type { Message } from "@atelier/protocol"

// Bound the model's input without compacting stored messages or losing an explicit quote.
export function selectHistory(history: readonly Message[], prompt: Message | null): readonly Message[] {
  if (!prompt) return []
  const index = history.findIndex((message) => message.id === prompt.id)
  const before = history.slice(0, index < 0 ? history.length : index)
  const quote = before.find((message) => message.roomId === prompt.roomId && message.id === prompt.replyTo)
  const recent: Message[] = []
  let remaining = 24000
  for (let i = before.length - 1; i >= 0 && recent.length < 20; i--) {
    const message = before[i]!
    if (message.roomId !== prompt.roomId || message === quote) continue
    remaining -= message.body.length
    if (remaining < 0) break
    recent.unshift(message)
  }
  if (quote) recent.unshift(quote)
  return [...recent, prompt]
}

// Preserve explicit selection order. Without a selection, put quoted and recently
// discussed tasks ahead of the room's newest tasks, even after long gaps.
export function taskCandidates<T extends { id: string; status: string; updatedAt: number }>(
  tasks: readonly T[], history: readonly Message[], prompt: Message | null, selected = prompt?.taskIds
): T[] {
  const byId = new Map(tasks.map((task) => [task.id, task]))
  const ids = new Set<string>()
  if (selected?.length) {
    for (const id of selected) ids.add(id)
  } else {
    const quote = history.find((message) => message.id === prompt?.replyTo)
    for (const id of quote?.taskIds ?? []) ids.add(id)
    for (const message of history.toReversed()) {
      for (const id of message.taskIds ?? []) ids.add(id)
    }
    const recent = tasks.toSorted((a, b) => b.updatedAt - a.updatedAt)
    for (const task of recent) if (task.status === "needs_input") ids.add(task.id)
    for (const task of recent) ids.add(task.id)
  }
  return Array.from(ids).flatMap((id) => byId.get(id) ?? [])
}
