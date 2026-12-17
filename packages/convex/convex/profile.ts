import { getAuthUserId } from "@convex-dev/auth/server";
import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";

const MAX_NAME = 60;
const MAX_IMAGE = 500;

export const get = query({
  args: {},
  handler: async (ctx) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const user = await ctx.db.get(userId);
    return {
      name: user?.name ?? "",
      image: user?.image ?? "",
      email: user?.email ?? "",
    };
  },
});

export const update = mutation({
  args: { name: v.string(), image: v.string() },
  handler: async (ctx, { name, image }) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) throw new ConvexError("Sign in first");
    const cleanName = name.trim().slice(0, MAX_NAME);
    const cleanImage = image.trim().slice(0, MAX_IMAGE);
    await ctx.db.patch(userId, {
      name: cleanName,
      image: cleanImage,
    });
    return { name: cleanName, image: cleanImage };
  },
});
