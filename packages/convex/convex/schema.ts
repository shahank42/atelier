import { authTables } from "@convex-dev/auth/server";
import { defineSchema, defineTable } from "convex/server";
import { v } from "convex/values";

export default defineSchema({
  ...authTables,
  nodes: defineTable({
    userId: v.id("users"),
    name: v.string(),
    platform: v.string(),
    tunnelUrl: v.union(v.string(), v.null()),
    status: v.union(v.literal("online"), v.literal("offline")),
    activeTasksCount: v.number(),
    lastHeartbeatAt: v.number(),
    signingSecretHash: v.string(),
  })
    .index("by_user", ["userId"])
    .index("by_user_name", ["userId", "name"]),
  notifications: defineTable({
    userId: v.id("users"),
    fromNodeId: v.optional(v.id("nodes")),
    title: v.string(),
    body: v.string(),
    readAt: v.optional(v.number()),
    createdAt: v.number(),
  }).index("by_user", ["userId", "createdAt"]),
});
