import { Rooms } from "../rooms/rooms.ts"
import { Message, MessageId, type RoomId, Subagent, type Submission } from "@atelier/protocol"
import { Clock, Effect, Layer, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { EventBus } from "../events/bus.ts"

export const decisionsMigration = Effect.gen(function*() {
  const sql = yield* SqlClient.SqlClient
  yield* sql`CREATE TABLE decisions (
    task_id TEXT PRIMARY KEY REFERENCES subagents(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL, question TEXT NOT NULL, deadline INTEGER, consequence TEXT,
    state TEXT NOT NULL DEFAULT 'open' CHECK(state IN ('open','confirmed','declined','expired','superseded')),
    notified INTEGER NOT NULL DEFAULT 0
  )`
  yield* sql`CREATE TRIGGER supersede_decision AFTER UPDATE OF revision ON subagents
    WHEN NEW.revision > OLD.revision BEGIN
      UPDATE decisions SET state='superseded' WHERE task_id=OLD.id AND state='open';
    END`
  yield* sql`CREATE TABLE operations (
    id TEXT PRIMARY KEY, task_id TEXT NOT NULL REFERENCES subagents(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL, state TEXT NOT NULL CHECK(state IN ('dispatched','unknown','succeeded','failed')),
    UNIQUE(task_id, revision)
  )`
  yield* sql`CREATE TRIGGER remove_operations AFTER DELETE ON subagents BEGIN
    DELETE FROM operations WHERE task_id=OLD.id;
  END`
})

const taskColumns = `id, room_id AS roomId, name, role, task, status, summary, output,
  CASE WHEN EXISTS (SELECT 1 FROM decisions d WHERE d.task_id=subagents.id
    AND d.revision=subagents.revision AND d.state='open') THEN 'approval' END AS inputKind,
  revision, source_id AS sourceId, created_at AS createdAt, updated_at AS updatedAt`
const decodeTask = Schema.decodeUnknownSync(Subagent)
export const publishTask = Effect.fn("Decisions.publish")(function*(id: string) {
  const sql = yield* SqlClient.SqlClient
  const bus = yield* EventBus
  const [row] = yield* sql.unsafe<Record<string, unknown>>(`SELECT ${taskColumns} FROM subagents WHERE id=?`, [id]).pipe(Effect.orDie)
  if (row) {
    const task = decodeTask(row)
    yield* Rooms.use((rooms) => rooms.refresh(task.roomId)).pipe(Effect.ignore)
    yield* bus.publish({ _tag: "SubagentUpdated", subagent: task })
  }
})

export const openDecision = Effect.fn("Decisions.open")(function*(
  task: Subagent, question: string, deadlineMs?: number, consequence?: string
) {
  const sql = yield* SqlClient.SqlClient
  const deadline = deadlineMs !== undefined && Number.isSafeInteger(deadlineMs) && deadlineMs > 0
    && deadlineMs <= 8640000000000000 ? deadlineMs : null
  const changed = yield* sql.withTransaction(Effect.gen(function*() {
    const updated = yield* sql`UPDATE subagents SET status='needs_input',summary=${question},output='',
      updated_at=${yield* Clock.currentTimeMillis} WHERE id=${task.id} AND room_id=${task.roomId}
      AND revision=${task.revision ?? 1} AND status='working' RETURNING id`
    const opened = yield* sql`INSERT INTO decisions (task_id,revision,question,deadline,consequence)
    SELECT id,revision,${question},${deadline},${consequence?.trim() || null} FROM subagents
    WHERE id=${task.id} AND room_id=${task.roomId} AND revision=${task.revision ?? 1} AND status='needs_input'
    ON CONFLICT(task_id) DO UPDATE SET revision=excluded.revision, question=excluded.question,
      deadline=excluded.deadline, consequence=excluded.consequence, state='open', notified=0
    WHERE excluded.revision > decisions.revision RETURNING task_id`
    return updated.length > 0 || opened.length > 0
  })).pipe(Effect.orDie)
  if (changed) yield* publishTask(task.id)
  yield* checkDeadlines()
})

export const checkDeadlines = Effect.fn("Decisions.checkDeadlines")(function*() {
  const sql = yield* SqlClient.SqlClient
  const bus = yield* EventBus
  const now = yield* Clock.currentTimeMillis
  const result = yield* sql.withTransaction(Effect.gen(function*() {
    const expired = yield* sql<{ id: string }>`UPDATE subagents SET status='failed',
      summary='This decision expired. Ask for updated details.',updated_at=${now}
      WHERE status='needs_input' AND EXISTS (SELECT 1 FROM decisions d WHERE d.task_id=subagents.id
        AND d.revision=subagents.revision AND d.state='open' AND d.deadline<=${now}) RETURNING id`
    yield* sql`UPDATE decisions SET state='expired' WHERE state='open' AND deadline<=${now}`
    const due = yield* sql<{
      id: string; room: RoomId; source: string; question: string; consequence: string; deadline: number
    }>`SELECT t.id,t.room_id AS room,t.source_id AS source,d.question,d.consequence,d.deadline
      FROM decisions d JOIN subagents t ON t.id=d.task_id AND t.revision=d.revision
      JOIN messages m ON t.source_id=m.id AND m.room_id=t.room_id
      WHERE t.status='needs_input' AND d.state='open' AND d.notified=0
      AND d.deadline>${now} AND d.deadline<=${now + 600000} AND d.consequence IS NOT NULL`
    const alerts: Message[] = []
    for (const item of due) {
      const links = { taskIds: [item.id], replyTo: item.source }
      const message = new Message({
        id: MessageId.make(crypto.randomUUID()), roomId: item.room, author: "front_desk", createdAt: now,
        body: `${item.question.slice(0, 8000)}\nBy ${new Date(item.deadline).toISOString()}. ${item.consequence.slice(0, 8000)}`, ...links
      })
      yield* sql`INSERT INTO messages(id,room_id,author,body,created_at,links)
        VALUES(${message.id},${item.room},'front_desk',${message.body},${now},${JSON.stringify(links)})`
      yield* sql`UPDATE decisions SET notified=1 WHERE task_id=${item.id}`
      alerts.push(message)
    }
    return { expired, alerts }
  })).pipe(Effect.orDie)
  for (const { id } of result.expired) yield* publishTask(id)
  for (const message of result.alerts) yield* bus.publish({ _tag: "MessageAdded", message })
})

export const deadlineMonitor = Layer.effectDiscard(
  Effect.forkScoped(Effect.forever(checkDeadlines().pipe(Effect.andThen(Effect.sleep("15 seconds")))))
)

export const handleDecision = Effect.fn("Decisions.respond")(function*(
  roomId: RoomId, decision: NonNullable<Submission["decision"]>, resumeFrom?: string
) {
  const sql = yield* SqlClient.SqlClient
  const { taskId, revision, action } = decision
  const result = yield* sql.withTransaction(Effect.gen(function*() {
    const now = yield* Clock.currentTimeMillis
    if (action !== "cancel") {
      const accepted = yield* sql`UPDATE decisions SET state=${action === "confirm" ? "confirmed" : "declined"}
        WHERE task_id=${taskId} AND revision=${revision} AND state='open'
        AND (deadline IS NULL OR deadline>${now}) AND EXISTS (SELECT 1 FROM subagents WHERE id=${taskId}
          AND room_id=${roomId} AND revision=${revision} AND status='needs_input') RETURNING task_id`
      if (!accepted.length) return false
      if (action === "confirm") {
        if (resumeFrom) {
          yield* sql`UPDATE subagents SET task=task || char(10) || 'Confirmed: ' || summary,
            revision=revision+1,source_id=${resumeFrom},status='pending',summary='Waiting to start',
            output='',updated_at=${now} WHERE id=${taskId} AND revision=${revision}`
          yield* sql`INSERT INTO task_briefs(task_id,revision,outcome,constraints_text,evidence,sources)
            SELECT task_id,revision+1,outcome,constraints_text,evidence,sources FROM task_briefs
            WHERE task_id=${taskId} AND revision=${revision}`
        }
        return true
      }
    }
    const changed = yield* sql`UPDATE subagents SET status='cancelled',summary='Cancelled',updated_at=${now},
      revision=revision+1 WHERE id=${taskId} AND room_id=${roomId} AND revision=${revision}
      AND status IN ('pending','working','blocked','needs_input')
      AND NOT EXISTS (SELECT 1 FROM operations WHERE task_id=${taskId} AND state IN ('dispatched','unknown'))
      RETURNING id`
    return changed.length > 0
  })).pipe(Effect.orDie)
  if (!result) return "That request has changed or expired. Check its latest status."
  if (action === "confirm") {
    if (resumeFrom) yield* publishTask(taskId)
    return null
  }
  yield* publishTask(taskId)
  return action === "cancel" ? "Cancelled." : "Declined."
})
