import { defineMachine, defineMachines, type Machines } from "@convex-dev/state-machines";
import { v } from "convex/values";
import schema from "./schema";
import { components } from "./_generated/api";
import { getAuthUserId } from "@convex-dev/auth/server";

export const room = defineMachine(
  schema,
  {
    name: "room",
    table: "rooms",
    callers: { owner: "Sign in to your own room." },
    events: {
      owner: { DELETE: {}, OPEN: {}, SEND: { requestId: v.string() } },
      server: { FINISH: { requestId: v.string() } },
    },
    guards: { current: "This reply is out of date." },
    states: {
      start: { on: { OPEN: { to: "ready" } } },
      deleted: {},
      ready: { on: { DELETE: { to: "deleted" }, SEND: { to: "working", effect: "begin" } } },
      working: { on: { FINISH: { to: "ready", guard: "current" } } },
    },
  },
  {
    callers: { owner: async (ctx, { row }) => (await getAuthUserId(ctx)) === row.userId },
    guards: { current: (_ctx, { state, event }) => state.requestId === event.requestId },
    effects: {
      begin: async (_ctx, { event }) => ({ kind: "working", requestId: event.requestId }),
    },
  },
);
export const task = defineMachine(
  schema,
  {
    name: "task",
    table: "tasks",
    events: {
      server: {
        START: {},
        PROPOSE: {},
        CONFIRM: {},
        CANCEL: {},
        DONE: { output: v.string() },
        FAIL: {},
      },
    },
    states: {
      start: { on: { START: { to: "working" }, PROPOSE: { to: "needs_input" } } },
      needs_input: { on: { CONFIRM: { to: "working" }, CANCEL: { to: "cancelled" } } },
      working: {
        on: {
          DONE: { to: "done", effect: "complete" },
          FAIL: { to: "failed" },
          CANCEL: { to: "cancelled" },
        },
      },
      done: {},
      failed: {},
      cancelled: {},
    },
  },
  { effects: { complete: async (_ctx, { event }) => ({ kind: "done", output: event.output }) } },
);
const machines: Machines<typeof schema> = defineMachines(schema, [room, task], {
  component: components.stateMachines,
});
export const { mutation, internalMutation } = machines;
