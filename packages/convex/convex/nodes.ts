import { getAuthUserId } from "@convex-dev/auth/server";
import { ConvexError, v } from "convex/values";
import type { Doc, Id } from "./_generated/dataModel";
import { mutation, query, type QueryCtx } from "./_generated/server";

const OFFLINE_AFTER_MS = 90_000;

const toHex = (bytes: Uint8Array) =>
  Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");

const sha256Hex = async (text: string) =>
  toHex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text))));

const base64url = (bytes: Uint8Array) =>
  btoa(String.fromCharCode(...bytes))
    .replace(/=+$/, "")
    .replace(/\+/g, "-")
    .replace(/\//g, "_");

// A node is only visible to its owner.
async function ownedNode(ctx: QueryCtx, nodeId: Id<"nodes">): Promise<Doc<"nodes">> {
  const userId = await getAuthUserId(ctx);
  if (userId === null) throw new ConvexError("Sign in first");
  const node = await ctx.db.get(nodeId);
  if (node === null || node.userId !== userId) throw new ConvexError("Computer not found");
  return node;
}

// What a linked server signs its own calls with, so they outlive the user's one-hour sign-in.
export const nodeCredential = { nodeId: v.id("nodes"), nodeSecret: v.string() };

// No early exit, so the time taken says nothing about how much of the hash matched.
const sameHex = (a: string, b: string) => {
  let diff = a.length ^ b.length;
  for (let i = 0; i < a.length; i++) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
};

export async function nodeBySecret(
  ctx: QueryCtx,
  nodeId: Id<"nodes">,
  nodeSecret: string,
): Promise<Doc<"nodes">> {
  const node = await ctx.db.get(nodeId);
  if (node === null || !sameHex(await sha256Hex(nodeSecret), node.signingSecretHash)) {
    throw new ConvexError("Computer not recognized");
  }
  return node;
}

export const register = mutation({
  args: { name: v.string(), platform: v.string() },
  handler: async (ctx, { name, platform }) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const existing = await ctx.db
      .query("nodes")
      .withIndex("by_user_name", (q) => q.eq("userId", userId).eq("name", name))
      .first();
    // A restarted server re-registers under the same name: rotate its secret, old connect passes stop working.
    const secret = toHex(crypto.getRandomValues(new Uint8Array(32)));
    const fields = {
      platform,
      tunnelUrl: null,
      status: "online" as const,
      activeTasksCount: 0,
      lastHeartbeatAt: Date.now(),
      signingSecretHash: await sha256Hex(secret),
    };
    const nodeId = existing === null
      ? await ctx.db.insert("nodes", { userId, name, ...fields })
      : (await ctx.db.patch(existing._id, fields), existing._id);
    return { nodeId, signingSecret: secret };
  },
});

export const heartbeat = mutation({
  args: {
    ...nodeCredential,
    tunnelUrl: v.union(v.string(), v.null()),
    activeTasksCount: v.number(),
  },
  handler: async (ctx, { nodeId, nodeSecret, tunnelUrl, activeTasksCount }) => {
    await nodeBySecret(ctx, nodeId, nodeSecret);
    await ctx.db.patch(nodeId, {
      tunnelUrl,
      activeTasksCount,
      status: "online",
      lastHeartbeatAt: Date.now(),
    });
  },
});

export const setOffline = mutation({
  args: nodeCredential,
  handler: async (ctx, { nodeId, nodeSecret }) => {
    await nodeBySecret(ctx, nodeId, nodeSecret);
    await ctx.db.patch(nodeId, { status: "offline", tunnelUrl: null });
  },
});

export const list = query({
  args: {},
  handler: async (ctx) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const nodes = await ctx.db
      .query("nodes")
      .withIndex("by_user", (q) => q.eq("userId", userId))
      .collect();
    const now = Date.now();
    return nodes.map((node) => ({
      _id: node._id,
      name: node.name,
      platform: node.platform,
      tunnelUrl: node.tunnelUrl,
      status:
        node.status === "online" && now - node.lastHeartbeatAt <= OFFLINE_AFTER_MS
          ? ("online" as const)
          : ("offline" as const),
      activeTasksCount: node.activeTasksCount,
      lastHeartbeatAt: node.lastHeartbeatAt,
    }));
  },
});

// A mutation, not a query: it reads Date.now() for the token, and queries may be cached.
export const issueConnectToken = mutation({
  args: { nodeId: v.id("nodes") },
  handler: async (ctx, { nodeId }) => {
    const node = await ownedNode(ctx, nodeId);
    const userId = node.userId;
    const iat = Math.floor(Date.now() / 1000);
    const enc = (obj: object) => base64url(new TextEncoder().encode(JSON.stringify(obj)));
    const signingInput = `${enc({ alg: "HS256", typ: "JWT" })}.${enc({
      sub: userId,
      nodeId,
      iat,
      exp: iat + 300,
    })}`;
    const key = await crypto.subtle.importKey(
      "raw",
      new TextEncoder().encode(node.signingSecretHash),
      { name: "HMAC", hash: "SHA-256" },
      false,
      ["sign"],
    );
    const sig = new Uint8Array(
      await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(signingInput)),
    );
    return { tunnelUrl: node.tunnelUrl, connectToken: `${signingInput}.${base64url(sig)}` };
  },
});
