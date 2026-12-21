import { RateLimiter, MINUTE } from "@convex-dev/rate-limiter";
import { components } from "./_generated/api";

export const limits = new RateLimiter(components.rateLimiter, {
  generation: { kind: "token bucket", rate: 20, period: MINUTE, capacity: 5 },
});
