# Atelier on Convex

Desktop and Android share the same Rust client. Convex Auth identifies the owner of each room. Sign in on a second device to subscribe to the same rooms. Profile and AI settings have independent subscriptions. The Rust worker refreshes the selected thread and tasks when a room changes.

## Development

For frontend work, follow the [root guide](../../README.md). To work on functions, sign in to the correct Convex account from this package and select the existing Atelier cloud development deployment. Verify `CONVEX_DEPLOYMENT` starts with `dev:` in `.env.local`. Run `bun run push:dev` for one push or `bun run dev` to watch and push changes. Both update live development resources.

For a new deployment, configure password authentication following [Convex Auth setup](https://labs.convex.dev/auth/setup). Set `JWT_PRIVATE_KEY`, `JWKS` and `SITE_URL` on the deployment. Keep keys out of the client and Git.

## Deployment settings

- Set `ATELIER_MODEL` to select a default. The fallback lives in `publicSettings` in `convex/threads.ts`. Configure `OPENROUTER_API_KEY` for shared inference. Direct `gemini-` models use `GEMINI_API_KEY` or `GOOGLE_GENERATIVE_AI_API_KEY`.
- To enable user-supplied OpenRouter keys, set `ATELIER_SETTINGS_KEY` to 32 random bytes encoded in base64. Keep it stable and backed up. Replacing it without re-encryption makes existing credentials unreadable.
- `FIRECRAWL_API_KEY` enables web search.
- `ATELIER_MCP_SERVERS` optionally registers trusted, shared HTTPS servers. For example, `{"docs":{"url":"https://docs.example.com/mcp","readTools":["lookup"]}}`. Use the server's original tool names. Mastra prefixes them with the server name during discovery. Only the listed tools reach Front Desk. Verify those tools are read-only and safe for all accounts. Every user can invoke them. Keep personal tokens and private data out of this shared configuration.
- Room skills are database records with a name, description and instructions. Mastra sees the index and calls `read_skill` for the full instructions. No filesystem or shell access is granted.

The rate limiter allows five immediate generations per account and replenishes 20 per minute. This limits requests, not spend. Review provider budgets before opening signups.

## Execution

[State Machines](https://www.convex.dev/components/state-machines) defines room and task transitions in `convex/lifecycle.ts`. [Workflow](https://www.convex.dev/components/workflow) records each turn and runs Mastra in a Node action. Workers run within that action. A failure ends unfinished assignments for that turn. The application does not automatically repeat external actions. The message table comes from [Mastra's Convex adapter](https://mastra.ai/integrations/databases/convex). The application accesses it through Convex functions, so the adapter needs no admin credential.
