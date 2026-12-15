# Atelier

Warm workspace app for non-technical people. Effect 4 API server (Bun + SQLite) in `packages/`, Rust + Rune desktop client in `client/`.

Gate: `bun run ready` must pass before any commit.

| Rule | Enforced by |
| --- | --- |
| Effect code follows Effect's own guidance | `packages/server/node_modules/effect/AGENTS.md` (read it first), `bun run typecheck` (`@effect/tsgo` diagnostics) |
| API shapes live once, in Effect `Schema` | `packages/protocol/src`, server and typed client both compile against it |
| Server is organized by feature folder (`rooms/`, `front-desk/`, `events/`, `health/`); only `core/` is shared | review |
| Room lifecycle changes only through `rooms/lifecycle.ts` (`@typeonce/effect-machine`) | `bun run test:server` (409 while working, recovery after restart) |
| Stateful or concurrent server behavior (lifecycles, check-then-act, restart recovery) has a tear model test | `bun run test:tear` (`packages/server/test/*.tear.ts`, see "Model tests") |
| Rust client features never depend on each other; they talk through `client-core` intents and the `ui::Host` trait | `client/*/Cargo.toml`, `bun run clippy` |
| Colors, type, depth, corners and states live only in `client/crates/ui` primitives (rune-kit underneath); features compose them | `client/clippy.toml` `disallowed-methods` via `bun run clippy` |
| Client state transitions are exhaustive enums in `client-core` | `bun run clippy` (`-D warnings`), `bun run test:client` |
| No developer jargon in the UI (agent, MCP, tool call, prompt, token) | review |
| The desktop app talks to the live API; Ctrl+, opens Settings; theme and Ctrl +/− size persist | `bun run e2e:desktop` (headless Rune runs, tree + screenshots in `.artifacts/`) |
| Lint | `bun run lint` (oxlint), `bun run clippy`, `bun run fmt:check` |

## Model tests (tear)

[tear](https://github.com/anomalyco/tear) runs seeded sequences of actions, including overlapping requests, against the real services on a real SQLite file. Read its skill once: `node_modules/@anomaly/tear/skills/tear/SKILL.md`.

When a feature adds or changes state, a lifecycle, or anything two requests can race on:

1. Add its actions to an existing `packages/server/test/*.tear.ts` model, or add a new one beside it. Keep it small: a few actions, named invariants (`expect(x, "name")`) that read the app's own snapshot, `concurrency: 2`.
2. Plant a bug in the code under test, run `bun run test:tear`, see it fail and shrink, replay the printed `--replay tpbt1_…` command, then revert.
3. A real failure is a bug: fix it at the root, and keep the replay command in the PR.

Each trial gets its own database through `ConfigProvider`, never `process.env` (Effect caches env config, so trials would share state).

## Workspaces

This applies only when the `rift.create` tool is available (OpenCode). Other apps, such as T3 Code, keep using their own worktrees.

Work that changes files does not happen in the main checkout (`~/Projects/atelier`). First create a Rift workspace (`rift.create`) and move the session into it. Read-only questions can stay in main.
A Rift workspace is a separate clone with a detached `HEAD`: make a branch there, and push it or fetch it into main before `rift.remove`.
