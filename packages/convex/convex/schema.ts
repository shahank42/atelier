import { mastraMessagesTable, TABLE_MESSAGES } from "@mastra/convex/schema";
import { authTables } from "@convex-dev/auth/server";
import { defineSchema, defineTable } from "convex/server";
import { v } from "convex/values";

export default defineSchema({
  ...authTables,
  aiSettings: defineTable({
    userId: v.id("users"),
    model: v.string(),
    secret: v.optional(v.string()),
    preview: v.string(),
    style: v.optional(
      v.object({
        length: v.optional(v.string()),
        humor: v.optional(v.string()),
        directness: v.optional(v.string()),
      }),
    ),
  }).index("by_user", ["userId"]),
  tasks: defineTable({
    roomId: v.id("rooms"),
    name: v.string(),
    task: v.string(),
    revision: v.number(),
    requestId: v.string(),
    updatedAt: v.number(),
    state: v.union(
      v.object({ kind: v.literal("working") }),
      v.object({ kind: v.literal("done"), output: v.string() }),
      v.object({ kind: v.literal("failed") }),
      v.object({ kind: v.literal("cancelled") }),
      v.object({ kind: v.literal("needs_input") }),
    ),
  })
    .index("by_room", ["roomId"])
    .index("by_turn", ["roomId", "requestId"]),
  [TABLE_MESSAGES]: mastraMessagesTable,
  rooms: defineTable({
    userId: v.id("users"),
    name: v.string(),
    purpose: v.string(),
    pinned: v.boolean(),
    preview: v.optional(v.object({ intro: v.string(), body: v.string() })),
    lastReply: v.optional(v.string()),
    state: v.union(
      v.object({ kind: v.literal("deleted") }),
      v.object({ kind: v.literal("ready") }),
      v.object({ kind: v.literal("working"), requestId: v.string() }),
    ),
  }).index("by_user", ["userId"]),
  skills: defineTable({
    roomId: v.id("rooms"),
    name: v.string(),
    description: v.string(),
    instructions: v.string(),
  }).index("by_room_name", ["roomId", "name"]),
  documents: defineTable({
    roomId: v.id("rooms"),
    // The turn in which the assistant last wrote it.
    requestId: v.string(),
    title: v.string(),
    body: v.string(),
    revision: v.number(),
  }).index("by_turn", ["roomId", "requestId"]),
  notifications: defineTable({
    userId: v.id("users"),
    title: v.string(),
    body: v.string(),
    readAt: v.optional(v.number()),
    createdAt: v.number(),
  }).index("by_user", ["userId", "createdAt"]),
});
