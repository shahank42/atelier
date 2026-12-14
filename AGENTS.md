# Atelier

Warm workspace app for non-technical people. Effect 4 API server (Bun + SQLite) in `packages/`, Rust + Rune desktop client in `client/`.

Gate: `bun run ready` must pass before any commit.

| Rule | Enforced by |
| --- | --- |
| Effect code follows Effect's own guidance | `packages/server/node_modules/effect/AGENTS.md` (read it first), `bun run typecheck` (`@effect/tsgo` diagnostics) |
| API shapes live once, in Effect `Schema` | `packages/protocol/src`, server and typed client both compile against it |
| Server is organized by feature folder (`rooms/`, `front-desk/`, `events/`, `health/`); only `core/` is shared | review |
| Room lifecycle changes only through `rooms/lifecycle.ts` (`@typeonce/effect-machine`) | `bun run test:server` (409 while working, recovery after restart) |
| Rust client features never depend on each other; they talk through `client-core` intents and the `ui::Host` trait | `client/*/Cargo.toml`, `bun run clippy` |
| Colors, type, depth, corners and states live only in `client/crates/ui` primitives (rune-kit underneath); features compose them | `client/clippy.toml` `disallowed-methods` via `bun run clippy` |
| Visual direction | `taste/atelier/index.html` (inset panels, hairline depth, light and dark) |
| Client state transitions are exhaustive enums in `client-core` | `bun run clippy` (`-D warnings`), `bun run test:client` |
| No developer jargon in the UI (agent, MCP, tool call, prompt, token) | review |
| The desktop app talks to the live API; Ctrl+, opens Settings and the theme choice persists | `bun run e2e:desktop` (headless Rune runs, tree + screenshots in `.artifacts/`) |
| Lint | `bun run lint` (oxlint), `bun run clippy`, `bun run fmt:check` |
