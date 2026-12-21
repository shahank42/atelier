# Atelier

Atelier is a Rust and Rune workspace for non-technical people. Desktop and Android share the client. Convex hosts authentication, rooms, conversations, preferences and Mastra actions.

Run `bun run ready` before any commit. Use `bun run dev` for desktop. See [the setup guide](README.md).

## Backend

- Read [Convex guidance](packages/convex/AGENTS.md) before changing backend code. Keep validators, owner checks and writes in Convex functions. Derive the user from Convex Auth.
- Keep room and task transitions in `packages/convex/convex/lifecycle.ts`. Test ownership, retries and overlapping requests in `packages/convex/threads.test.ts`.
- Keep provider keys and remote tool configuration in Convex. Use fixtures for ordinary tests. Confirm the account and deployment before live changes.

## State ownership

- Convex Auth owns identity. Convex stores profile, provider settings, rooms, messages, skills and task state. Mastra reads the same conversation records. Do not add another history store.
- Use the fields returned by Convex for onboarding, model provider and reply failure. Never infer these from titles, model names or message text in the client.
- Keep session credentials, layout, appearance and transient drafts on the device. Treat a successful write as an acknowledgement. Render account settings from subscriptions and clear account data on sign-out.
- Both builds use `CONVEX_URL`. See the root guide for precedence.

## Client

- Keep feature crates independent. Use client-core intents and the ui::Host trait. Keep transitions exhaustive.
- Use client/crates/ui primitives for colors, type, corners, depth and states. Use plain language in the app.
- Check desktop and phone layouts. Ctrl+, opens Settings. Check theme and text size persistence when changing preferences.

## Workspaces

This applies only when the `rift.create` tool is available (OpenCode). Other apps, such as T3 Code, keep using their own worktrees.

Work that changes files does not happen in the main checkout (`~/Projects/atelier`). First create a Rift workspace (`rift.create`) and move the session into it. Read-only questions can stay in main.
A Rift workspace is a separate clone with a detached `HEAD`: make a branch there, and push it or fetch it into main before `rift.remove`.

## Releases

Read `.github/workflows/release.yml` and `scripts/release.sh` before making release changes. Only the repository owner starts production releases with `bun run release` against remote `main`. Merging never deploys. Keep credentials out of source, artifacts and logs. Derive both client versions from the workflow. Verify Android updates against the existing signing certificate.
