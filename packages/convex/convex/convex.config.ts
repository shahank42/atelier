import rateLimiter from "@convex-dev/rate-limiter/convex.config.js";
import { defineApp } from "convex/server";
import stateMachines from "@convex-dev/state-machines/convex.config.js";
import workflow from "@convex-dev/workflow/convex.config.js";

const app = defineApp();
app.use(stateMachines);
app.use(workflow);
app.use(rateLimiter);
export default app;
