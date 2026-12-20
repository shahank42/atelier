# Hackathon log

- **Project:** Atelier
- **Event:** Build Break
- **What it does:** A warm workspace app for non-technical people: rooms with an AI assistant, run by a local API server and a Rust desktop client, with sign-in and a computer list on Convex.
- **Live app:** not deployed
- **Repo:** https://github.com/shahank42/atelier
- **Frontend:** not deployed
- **Convex deployment:** unknown
- **Components:** none
- **Partner stack:** convex, firecrawl
- **Convex features:** schema, queries, mutations, HTTP routes, auth tables, indexes
- **Auth:** Convex Auth
- **AI models:** meta/muse-ember-1.1 (default, called through OpenRouter; overridable with `OPENROUTER_MODEL`)
- **Started:** 2026-12-14T22:09:24Z
- **Last updated:** 2026-12-20T20:47:45Z

## Partner evidence

- **Convex:** Atelier Cloud control plane for sign-in, computers and notifications (`packages/convex/convex/schema.ts`, `packages/convex/convex/nodes.ts`, `packages/convex/convex/notifications.ts`, `packages/convex/convex/profile.ts`, `packages/convex/convex/http.ts`)
- **Firecrawl:** the assistant's `web_search` tool calls the Firecrawl search API (`packages/server/src/search/web-search.ts`)

## Log

### 2026-12-15
Bootstrapped the Effect API server and Rune desktop shell, then restyled it with light and dark themes, Settings and UI zoom. Added a seeded model test for the room send/reply lifecycle (`packages/server/test`), one-sentence new rooms, phone layouts and an Android build. Not on Convex yet.

### 2026-12-16
Added Atelier Cloud: a Convex backend with Password sign-in, a `nodes` table for your computers with heartbeats and connect tokens, and a `notifications` table. The desktop app can sign in and link its server through OpenTunnel (`packages/convex/convex/`).

### 2026-12-17
Added AI chat through OpenRouter with subagents, a Discord-style UI and a Settings overhaul. Added `bun run dev` to start the API and desktop together (`packages/server/src/ai/`).

### 2026-12-20
Redesigned the UI around a single-conversation Front Desk. Added skills and an Effect AI language model with web search, then removed layout shifts and made the sidebar, chat column and reply bar slide smoothly.

### 2026-12-21 (925ed90)
Gave the assistant one voice with short replies of up to three messages and learned reply style, and dropped the invented assistant name. Switched web search from Exa to Firecrawl (`packages/server/src/search/web-search.ts`), and made the env OpenRouter key win in dev (`packages/server/src/ai/settings.ts`).
