import { limits } from "./limits";
import { getAuthUserId } from "@convex-dev/auth/server";
import { WorkflowManager } from "@convex-dev/workflow";
import { TABLE_MESSAGES } from "@mastra/convex/schema";
import { ConvexError, v } from "convex/values";
import { components, internal } from "./_generated/api";
import type { Doc, Id } from "./_generated/dataModel";
import { query, internalQuery, type QueryCtx } from "./_generated/server";
import { task, room, mutation, internalMutation } from "./lifecycle";

const workflow = new WorkflowManager(components.workflow);
async function user(ctx: Pick<QueryCtx, "auth">) {
  const id = await getAuthUserId(ctx);
  if (!id) throw new ConvexError("Sign in first");
  return id;
}
async function owned(ctx: QueryCtx, id: Id<"rooms">) {
  const row = await ctx.db.get(id);
  if (!row || row.state.kind === "deleted" || row.userId !== (await user(ctx)))
    throw new ConvexError("Room unavailable");
  return row;
}
const newRoomName = "New room";
function onboarding(row: { name: string; purpose: string }) {
  return row.name === newRoomName && !row.purpose;
}
function view(row: Doc<"rooms">) {
  return {
    id: row._id,
    name: row.name,
    purpose: row.purpose,
    pinned: row.pinned,
    status: row.state.kind,
    lastReply: row.lastReply,
    onboarding: onboarding(row),
    createdAt: Math.floor(row._creationTime),
  };
}
export const list = query({
  args: {},
  handler: async (ctx) => {
    const id = await user(ctx);
    return (
      await ctx.db
        .query("rooms")
        .withIndex("by_user", (q) => q.eq("userId", id))
        .order("desc")
        .collect()
    )
      .filter((r) => r.state.kind !== "deleted")
      .map(view);
  },
});
export const create = mutation({
  args: { name: v.optional(v.string()), purpose: v.optional(v.string()) },
  handler: async (ctx, { name = newRoomName, purpose = "" }) => {
    if (!name.trim() || name.length > 60 || purpose.length > 280)
      throw new ConvexError("Invalid room details");
    const { id } = await room.create(
      ctx,
      { userId: await user(ctx), name: name.trim(), purpose, pinned: false },
      { type: "OPEN" },
    );
    if (onboarding({ name: name.trim(), purpose })) {
      await ctx.db.insert(TABLE_MESSAGES, {
        id: "welcome:" + id,
        resourceId: await user(ctx),
        thread_id: id,
        role: "assistant",
        type: "text",
        content: encode("What would you like to use this room for?", { setup: "purpose" }),
        createdAt: new Date().toISOString(),
      });
    }
    return view((await ctx.db.get(id))!);
  },
});
const roomArgs = { roomId: v.id("rooms") };
export const pin = mutation({
  args: { ...roomArgs, pinned: v.boolean() },
  handler: async (ctx, { roomId, pinned }) => {
    const row = await owned(ctx, roomId);
    await ctx.db.patch("rooms", roomId, { pinned });
    return view({ ...row, pinned });
  },
});
function history(ctx: QueryCtx, roomId: Id<"rooms">) {
  return ctx.db
    .query(TABLE_MESSAGES)
    .withIndex("by_thread_created", (q) => q.eq("thread_id", roomId));
}
function message(row: Doc<typeof TABLE_MESSAGES>) {
  const content = JSON.parse(row.content);
  return {
    id: row.id,
    roomId: row.thread_id,
    body: content.content,
    author: row.role === "user" ? "you" : "front_desk",
    createdAt: Date.parse(row.createdAt),
    ...content.metadata,
  };
}
async function document(ctx: QueryCtx, roomId: Id<"rooms">, id: string) {
  const key = ctx.db.normalizeId("documents", id);
  const row = key && (await ctx.db.get("documents", key));
  return row && row.roomId === roomId ? row : null;
}
function artifact({ _id, title, body, revision }: Doc<"documents">) {
  return { id: _id, title, body, revision };
}
// Messages store only the document id, so every payload carries the latest text.
async function present(ctx: QueryCtx, row: Doc<typeof TABLE_MESSAGES>) {
  const { artifactId, ...result } = message(row);
  const doc = artifactId && (await document(ctx, row.thread_id as Id<"rooms">, artifactId));
  return doc ? { ...result, artifact: artifact(doc) } : result;
}
export const messages = query({
  args: roomArgs,
  handler: async (ctx, { roomId }) => {
    await owned(ctx, roomId);
    return Promise.all((await history(ctx, roomId).collect()).map((m) => present(ctx, m)));
  },
});
const turn = { ...roomArgs, requestId: v.string() };
export const publish = internalMutation({
  args: { ...turn, intro: v.string(), body: v.string() },
  handler: async (ctx, { roomId, requestId, intro, body }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId) return;
    if (intro.length + body.length > 64000) throw new Error("Invalid reply");
    await ctx.db.patch("rooms", roomId, { preview: { intro, body } });
  },
});
export const preview = query({
  args: roomArgs,
  handler: async (ctx, { roomId }) => {
    const { state, preview: partial } = await owned(ctx, roomId);
    if (state.kind !== "working" || !partial) return [];
    const replyTo = roomId + ":" + state.requestId;
    let handoff;
    if (partial.intro) {
      const job = await ctx.db
        .query("tasks")
        .withIndex("by_turn", (q) => q.eq("roomId", roomId).eq("requestId", state.requestId))
        .first();
      handoff =
        job?.name ??
        (
          await ctx.db
            .query("documents")
            .withIndex("by_turn", (q) => q.eq("roomId", roomId).eq("requestId", state.requestId))
            .first()
        )?.title;
    }
    return [
      ...(partial.intro ? [{ id: "intro:" + replyTo, body: partial.intro, replyTo, handoff }] : []),
      ...(partial.body ? [{ id: "reply:" + replyTo, body: partial.body, replyTo }] : []),
    ];
  },
});
export const send = mutation({
  args: {
    ...turn,
    body: v.string(),
    references: v.optional(
      v.object({
        taskIds: v.array(v.id("tasks")),
        replyTo: v.optional(v.string()),
        citations: v.optional(
          v.array(
            v.object({
              source: v.string(),
              document: v.boolean(),
              quote: v.string(),
              note: v.string(),
            }),
          ),
        ),
      }),
    ),
    decision: v.optional(
      v.union(
        v.null(),
        v.object({
          taskId: v.id("tasks"),
          revision: v.number(),
          action: v.union(v.literal("confirm"), v.literal("decline"), v.literal("cancel")),
        }),
      ),
    ),
    artifactEdit: v.optional(v.object({ id: v.string(), body: v.string(), revision: v.number() })),
  },
  handler: async (ctx, { roomId, requestId, body, references, decision, artifactEdit }) => {
    const row = await owned(ctx, roomId);
    if (
      !requestId ||
      requestId.length > 128 ||
      (!body.trim() &&
        !decision &&
        !artifactEdit &&
        !references?.citations?.length &&
        !references?.taskIds.length &&
        !references?.replyTo) ||
      body.length > 16000 ||
      (artifactEdit?.body.length ?? 0) > 64000
    )
      throw new ConvexError("Invalid message");
    const messageId = roomId + ":" + requestId;
    const previous = await ctx.db
      .query(TABLE_MESSAGES)
      .withIndex("by_record_id", (q) => q.eq("id", messageId))
      .unique();
    if (previous) return present(ctx, previous);
    await limits.limit(ctx, "generation", { key: row.userId, throws: true });
    const citations = references?.citations ?? [];
    if (
      citations.length > 20 ||
      citations.reduce((n, c) => n + c.quote.length + c.note.length, 0) > 64000
    )
      throw new ConvexError("Too many citations");
    for (const c of citations) {
      if (!c.quote.trim() || !c.note.trim() || c.source.length > 256)
        throw new ConvexError("Invalid citation");
      if (c.document) {
        if (!(await document(ctx, roomId, c.source))) throw new ConvexError("Invalid citation");
      } else {
        const source = await ctx.db
          .query(TABLE_MESSAGES)
          .withIndex("by_record_id", (q) => q.eq("id", c.source))
          .unique();
        if (source?.thread_id !== roomId) throw new ConvexError("Invalid citation");
      }
    }
    if (references?.replyTo) {
      const reply = await ctx.db
        .query(TABLE_MESSAGES)
        .withIndex("by_record_id", (q) => q.eq("id", references.replyTo))
        .unique();
      if (reply?.thread_id !== roomId) throw new ConvexError("Invalid reference");
      const setup = message(reply).setup;
      if (setup && typeof setup === "object" && body.trim() === "Yes" && onboarding(row)) {
        if ((await history(ctx, roomId).order("desc").first())?._id !== reply._id)
          throw new ConvexError("Old proposal");
        await ctx.db.patch("rooms", roomId, { name: setup.name, purpose: setup.purpose });
      }
    }
    const ids = new Set(references?.taskIds);
    if (decision) ids.add(decision.taskId);
    if (ids.size > 12) throw new ConvexError("Too many references");
    for (const id of ids) {
      const t = await ctx.db.get(id);
      if (t?.roomId !== roomId) throw new ConvexError("Task unavailable");
      if (decision?.taskId === id) {
        if (t.revision !== decision.revision) throw new ConvexError("Old decision");
        await ctx.runMutation(internal.threads.decide, {
          id,
          confirm: decision.action === "confirm",
          requestId,
        });
      }
    }
    let artifactId: Id<"documents"> | undefined;
    if (artifactEdit) {
      const doc = await document(ctx, roomId, artifactEdit.id);
      if (!doc) throw new ConvexError("Document unavailable");
      if (doc.revision !== artifactEdit.revision) throw new ConvexError("Old document");
      artifactId = doc._id;
      await ctx.db.patch("documents", doc._id, {
        body: artifactEdit.body,
        revision: doc.revision + 1,
      });
    }
    await room.send(ctx, roomId, { type: "SEND", requestId });
    const key = await ctx.db.insert(TABLE_MESSAGES, {
      id: messageId,
      resourceId: row.userId,
      thread_id: roomId,
      role: "user",
      type: "text",
      content: encode(body, { requestId, ...references, decision, artifactId }),
      createdAt: new Date().toISOString(),
    });
    await workflow.start(ctx, internal.threads.reply, { roomId, requestId });
    return present(ctx, (await ctx.db.get(key))!);
  },
});
export function encode(content: string, metadata: Record<string, unknown>) {
  return JSON.stringify({ format: 2, content, parts: [{ type: "text", text: content }], metadata });
}
export const context = internalQuery({
  args: turn,
  handler: async (ctx, { roomId, requestId }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId)
      throw new Error("Stale turn");
    const skills = await ctx.db
      .query("skills")
      .withIndex("by_room_name", (q) => q.eq("roomId", roomId))
      .collect();
    const rows = (await history(ctx, roomId).order("desc").take(24)).toReversed();
    const written: string[] = [];
    const turns = [];
    for (const m of rows) {
      const { body, artifactId, citations } = message(m);
      const doc = artifactId && (await document(ctx, roomId, artifactId));
      if (doc) written.push(doc._id);
      turns.push({
        role: m.role as "user" | "assistant",
        content:
          String(body) +
          (citations?.length
            ? "\nSelected passages and user notes: " + JSON.stringify(citations)
            : "") +
          (doc ? `\n[Document ${doc._id}: ${doc.title}]` : ""),
      });
    }
    const latest = await history(ctx, roomId).order("desc").first();
    const submission = message(latest!);
    const meta = submission.decision;
    const references: string[] = [];
    // Full text of the edited, quoted and newest documents, so a rewrite never starts from a cut copy.
    const open = new Set<string>(written.slice(-1));
    for (const c of submission.citations ?? []) if (c.document) open.add(c.source);
    if (submission.artifactId) {
      open.add(submission.artifactId);
      references.push(
        "The user edited document " + submission.artifactId + ". Keep their changes.",
      );
    }
    if (submission.replyTo) {
      const target = await ctx.db
        .query(TABLE_MESSAGES)
        .withIndex("by_record_id", (q) => q.eq("id", submission.replyTo))
        .unique();
      if (target?.thread_id === roomId) {
        const quoted = message(target);
        references.push(String(quoted.body).slice(0, 8000));
        if (quoted.artifactId) open.add(quoted.artifactId);
      }
    }
    for (const id of submission.taskIds ?? []) {
      const job = await ctx.db.get("tasks", id);
      if (job?.roomId === roomId)
        references.push(JSON.stringify({ task: job.task, state: job.state }).slice(0, 4000));
    }
    for (const id of open) {
      const doc = await document(ctx, roomId, id);
      if (doc) references.push(JSON.stringify({ document: artifact(doc) }));
    }
    if (references.length)
      turns[turns.length - 1].content += "\nReferenced material:\n" + references.join("\n");
    const approved = meta?.action === "confirm" ? await ctx.db.get("tasks", meta.taskId) : null;
    const recent = await ctx.db
      .query("tasks")
      .withIndex("by_room", (q) => q.eq("roomId", roomId))
      .order("desc")
      .take(8);
    return {
      style: (await config(ctx, row.userId))?.style,
      onboarding: onboarding(row),
      approved,
      recent,
      userId: row.userId,
      purpose: row.purpose,
      skills,
      messages: turns,
    };
  },
});
export const finish = internalMutation({
  args: {
    ...turn,
    body: v.string(),
    failed: v.optional(v.boolean()),
    setup: v.optional(v.object({ name: v.string(), purpose: v.string() })),
  },
  handler: async (ctx, { roomId, requestId, body, setup, failed }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId) return;
    const unfinished = await ctx.db
      .query("tasks")
      .withIndex("by_turn", (q) => q.eq("roomId", roomId).eq("requestId", requestId))
      .collect();
    for (const job of unfinished)
      if (job.state.kind === "working") await task.send(ctx, job._id, { type: "FAIL" });
    const written = await ctx.db
      .query("documents")
      .withIndex("by_turn", (q) => q.eq("roomId", roomId).eq("requestId", requestId))
      .first();
    await room.send(ctx, roomId, { type: "FINISH", requestId });
    await ctx.db.patch("rooms", roomId, { lastReply: requestId, preview: undefined });
    const replyTo = roomId + ":" + requestId;
    const intro = !failed && row.preview?.intro;
    const taskIds = unfinished.map((t) => t._id);
    const now = Date.now();
    if (intro) {
      await ctx.db.insert(TABLE_MESSAGES, {
        id: "intro:" + replyTo,
        resourceId: row.userId,
        thread_id: roomId,
        role: "assistant",
        type: "text",
        content: encode(intro, {
          replyTo,
          taskIds,
          documentHandoff: taskIds.length ? undefined : written?._id,
        }),
        createdAt: new Date(now).toISOString(),
      });
    }
    await ctx.db.insert(TABLE_MESSAGES, {
      id: "reply:" + replyTo,
      resourceId: row.userId,
      thread_id: roomId,
      role: "assistant",
      type: "text",
      content: encode(body, {
        replyTo,
        setup,
        failed,
        taskIds: intro ? [] : taskIds,
        artifactId: written?._id,
      }),
      createdAt: new Date(now).toISOString(),
    });
  },
});
export const reply = workflow.define({
  args: turn,
  handler: async (step, args): Promise<void> => {
    let failed = false;
    let body: string;
    let setup: { name: string; purpose: string } | undefined;
    try {
      const result = await step.runAction(internal.frontDesk.answer, args);
      if (typeof result === "string") body = result;
      else {
        setup = result;
        body = result.name + "\n" + result.purpose;
      }
    } catch {
      failed = true;
      body = "I couldn’t finish that reply. Please try again.";
    }
    await step.runMutation(internal.threads.finish, { ...args, body, setup, failed });
  },
});

export const remove = mutation({
  args: roomArgs,
  handler: async (ctx, { roomId }) => {
    await owned(ctx, roomId);
    await room.send(ctx, roomId, { type: "DELETE" });
    await ctx.scheduler.runAfter(0, internal.threads.cleanup, { roomId });
  },
});
export const cleanup = internalMutation({
  args: roomArgs,
  handler: async (ctx, { roomId }) => {
    if ((await ctx.db.get(roomId))?.state.kind !== "deleted") return;
    const batch = await history(ctx, roomId).take(20);
    const skills = await ctx.db
      .query("skills")
      .withIndex("by_room_name", (q) => q.eq("roomId", roomId))
      .take(20);
    const jobs = await ctx.db
      .query("tasks")
      .withIndex("by_room", (q) => q.eq("roomId", roomId))
      .take(20);
    const documents = await ctx.db
      .query("documents")
      .withIndex("by_turn", (q) => q.eq("roomId", roomId))
      .take(10);
    for (const d of documents) await ctx.db.delete("documents", d._id);
    for (const m of batch) await ctx.db.delete(TABLE_MESSAGES, m._id);
    for (const s of skills) await ctx.db.delete("skills", s._id);
    for (const t of jobs) await task.purge(ctx, t._id, { force: true });
    if (batch.length + skills.length + jobs.length + documents.length)
      await ctx.scheduler.runAfter(0, internal.threads.cleanup, { roomId });
    else await room.purge(ctx, roomId);
  },
});
export const tasks = query({
  args: roomArgs,
  handler: async (ctx, { roomId }) => {
    await owned(ctx, roomId);
    return (
      await ctx.db
        .query("tasks")
        .withIndex("by_room", (q) => q.eq("roomId", roomId))
        .collect()
    ).map((t) => {
      const output = t.state.kind === "done" ? t.state.output : "";
      return {
        roomId,
        id: t._id,
        name: t.name,
        task: t.task,
        revision: t.revision,
        status: t.state.kind,
        role: "Assistant",
        summary: output.slice(0, 240),
        output,
        createdAt: Math.floor(t._creationTime),
        updatedAt: t.updatedAt,
        inputKind: t.state.kind === "needs_input" ? "approval" : null,
      };
    });
  },
});
async function config(ctx: QueryCtx, userId: Id<"users">) {
  return ctx.db
    .query("aiSettings")
    .withIndex("by_user", (q) => q.eq("userId", userId))
    .unique();
}
function publicSettings(row: Doc<"aiSettings"> | null) {
  const model = row?.model || process.env.ATELIER_MODEL || "meta/muse-ember-1.1";
  const provider = model.startsWith("gemini-") ? "google" : "openrouter";
  return {
    model,
    provider,
    apiKeyConfigured:
      provider === "google"
        ? !!(process.env.GEMINI_API_KEY || process.env.GOOGLE_GENERATIVE_AI_API_KEY)
        : !!(row?.secret || process.env.OPENROUTER_API_KEY),
    apiKeyPreview: row?.preview ?? "",
  };
}
export const settings = query({
  args: {},
  handler: async (ctx) => publicSettings(await config(ctx, await user(ctx))),
});
export const provider = internalQuery({
  args: { userId: v.id("users") },
  handler: async (ctx, { userId }) => {
    const row = await config(ctx, userId);
    return { ...publicSettings(row), secret: row?.secret };
  },
});
export const configure = internalMutation({
  args: {
    userId: v.id("users"),
    model: v.union(v.null(), v.string()),
    clear: v.boolean(),
    secret: v.optional(v.string()),
    preview: v.string(),
  },
  handler: async (ctx, args) => {
    const row = await config(ctx, args.userId);
    const values = {
      userId: args.userId,
      model: args.model ?? row?.model ?? "",
      secret: args.clear ? undefined : (args.secret ?? row?.secret),
      preview: args.clear ? "" : args.preview || row?.preview || "",
    };
    const id = row ? row._id : await ctx.db.insert("aiSettings", values);
    if (row) await ctx.db.patch("aiSettings", id, values);
    return publicSettings(await ctx.db.get(id));
  },
});

export const delegate = internalMutation({
  args: { ...turn, name: v.string(), assignment: v.string(), approval: v.boolean() },
  handler: async (ctx, { roomId, requestId, name, assignment, approval }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId)
      throw new Error("Stale request");
    const { id } = await task.create(
      ctx,
      { roomId, requestId, name, task: assignment, revision: 1, updatedAt: Date.now() },
      { type: approval ? "PROPOSE" : "START" },
    );
    if (approval)
      await ctx.db.insert("notifications", {
        userId: row.userId,
        title: name,
        body: "Waiting for your approval.",
        createdAt: Date.now(),
      });
    return id;
  },
});
export const resolve = internalMutation({
  args: { id: v.id("tasks"), output: v.optional(v.string()) },
  handler: async (ctx, { id, output }) => {
    const t = await ctx.db.get(id);
    if (t?.state.kind !== "working") return;
    await task.send(ctx, id, output ? { type: "DONE", output } : { type: "FAIL" });
    await ctx.db.patch("tasks", id, { updatedAt: Date.now() });
  },
});
export const decide = internalMutation({
  args: { id: v.id("tasks"), confirm: v.boolean(), requestId: v.string() },
  handler: async (ctx, { id, confirm, requestId }) => {
    await task.send(ctx, id, { type: confirm ? "CONFIRM" : "CANCEL" });
    await ctx.db.patch("tasks", id, { requestId });
    await ctx.db.patch("tasks", id, { updatedAt: Date.now() });
  },
});
// One document per turn: a retried or repeated create rewrites it instead of adding a copy.
export const writeDocument = internalMutation({
  args: { ...turn, documentId: v.optional(v.string()), title: v.string(), body: v.string() },
  handler: async (ctx, { roomId, requestId, documentId, title, body }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId)
      throw new Error("Stale request");
    if (!title.trim() || title.length > 200 || !body.trim() || body.length > 64000)
      throw new Error("Invalid document");
    const current = await ctx.db
      .query("documents")
      .withIndex("by_turn", (q) => q.eq("roomId", roomId).eq("requestId", requestId))
      .first();
    const doc = documentId ? await document(ctx, roomId, documentId) : current;
    if (documentId && !doc) throw new Error("Document unavailable");
    if (current && current._id !== doc?._id) throw new Error("One document per reply");
    if (!doc) return ctx.db.insert("documents", { roomId, requestId, title, body, revision: 1 });
    const same = doc.title === title && doc.body === body;
    await ctx.db.patch("documents", doc._id, {
      requestId,
      title,
      body,
      revision: same ? doc.revision : doc.revision + 1,
    });
    return doc._id;
  },
});
export const skill = internalMutation({
  args: {
    ...turn,
    name: v.string(),
    value: v.union(v.null(), v.object({ description: v.string(), instructions: v.string() })),
  },
  handler: async (ctx, { roomId, requestId, name, value }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId)
      throw new Error("Stale request");
    const existing = await ctx.db
      .query("skills")
      .withIndex("by_room_name", (q) => q.eq("roomId", roomId).eq("name", name))
      .unique();
    if (!value) {
      if (existing) await ctx.db.delete("skills", existing._id);
      return;
    }
    if (existing) await ctx.db.patch("skills", existing._id, value);
    else await ctx.db.insert("skills", { roomId, name, ...value });
  },
});

export const remember = internalMutation({
  args: {
    ...turn,
    style: v.object({
      length: v.optional(v.union(v.literal("short"), v.literal("detailed"))),
      humor: v.optional(v.union(v.literal("playful"), v.literal("none"))),
      directness: v.optional(v.union(v.literal("direct"), v.literal("gentle"))),
    }),
    forget: v.boolean(),
  },
  handler: async (ctx, { roomId, requestId, style, forget }) => {
    const row = await ctx.db.get(roomId);
    if (row?.state.kind !== "working" || row.state.requestId !== requestId)
      throw new Error("Stale request");
    const current = await config(ctx, row.userId);
    const next = forget ? {} : { ...current?.style, ...style };
    if (current) await ctx.db.patch("aiSettings", current._id, { style: next });
    else
      await ctx.db.insert("aiSettings", {
        userId: row.userId,
        model: "",
        preview: "",
        style: next,
      });
  },
});
