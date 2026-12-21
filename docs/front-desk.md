# Front Desk

When a person sends a message, [threads.ts](../packages/convex/convex/threads.ts) checks ownership, records the message and starts a Convex workflow. A request ID identifies the turn. The [room state machine](../packages/convex/convex/lifecycle.ts) accepts one turn at a time. Only the matching reply can return the room to ready.

[Front Desk](../packages/convex/convex/frontDesk.ts) runs Mastra in a Convex Node action. It reads recent messages, room context and the skill index. Mastra runs tools with validated arguments. A skill is a set of instructions saved in one room. Front Desk can read the full instructions by name, save a skill or remove it.

A task can start immediately or wait for a decision. Confirmation starts the work. Cancellation ends a pending task. The worker records its result or failure. The client subscribes to room changes and refreshes messages and tasks.

Remote tools come from trusted HTTPS MCP servers. The deployment owner chooses which read-only tools to expose. See [configuration](../packages/convex/README.md) and [acceptance examples](front-desk-cases.md).
