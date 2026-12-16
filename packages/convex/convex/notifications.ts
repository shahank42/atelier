import { getAuthUserId } from "@convex-dev/auth/server";
import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { nodeBySecret, nodeCredential } from "./nodes";

// Only a linked server sends; the note goes to whoever owns it.
export const send = mutation({
  args: { ...nodeCredential, title: v.string(), body: v.string() },
  handler: async (ctx, { nodeId, nodeSecret, title, body }) => {
    const { userId } = await nodeBySecret(ctx, nodeId, nodeSecret);
    await ctx.db.insert("notifications", {
      userId,
      fromNodeId: nodeId,
      title,
      body,
      createdAt: Date.now(),
    });
  },
});

export const list = query({
  args: {},
  handler: async (ctx) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const rows = await ctx.db
      .query("notifications")
      .withIndex("by_user", (q) => q.eq("userId", userId))
      .order("desc")
      .take(50);
    return rows.map((n) => ({
      _id: n._id,
      title: n.title,
      body: n.body,
      readAt: n.readAt,
      createdAt: n.createdAt,
    }));
  },
});

export const markRead = mutation({
  args: { notificationId: v.id("notifications") },
  handler: async (ctx, { notificationId }) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const note = await ctx.db.get(notificationId);
    if (note === null || note.userId !== userId) throw new ConvexError("Notification not found");
    await ctx.db.patch(notificationId, { readAt: note.readAt ?? Date.now() });
  },
});
