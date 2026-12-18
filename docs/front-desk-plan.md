# Front Desk implementation and verification plan

Planning only. Read the [design decisions](front-desk.md) first. Start implementation after the user reviews this plan. All implementation, review and verification workers use GPT-6.3 Astra at low effort. These development agents are independent of Atelier’s flat runtime hierarchy.

## Baseline and migration hazards

* packages/server/src/front-desk/front-desk.ts starts replies in a FiberSet and recovers a prompt per working room. rooms/lifecycle.ts accepts Send only from Ready. rooms/rooms.ts uses Working to guard deletion. Replace the single outstanding reply assumption without weakening deletion or breaking stored snapshots.
* ai/openrouter.ts currently lets the Front Desk answer directly and runs helper calls concurrently with an unbounded join. ai/subagents.ts marks interrupted helpers failed. Replace that workflow with durable tasks. Keep provider settings and transport. Retire legacy delegation once all callers migrate.
* Inspect core/migrations.ts and append after the latest migration (currently 0007_subagents). Preserve old room, message and helper IDs. Map done to completed and failed to failed. Treat interrupted legacy work without a safe resume point as interrupted and require explicit review. Keep unlinked history readable. Never guess a source message or replay old effects. Test fresh install, populated upgrade, second startup and deletion.
* client/crates/client-core/src/state.rs gates can_send on room state and stores one stream per room. client/features/front_desk/src/lib.rs renders one trailing row. Both must change together. Keep existing auth, room creation, setup replies, settings, sizing, pinning and deletion tests.

## Working agreement

One coordinator owns shared protocol changes, root wiring, migration order and integration. Use up to three concurrent workers with disjoint file ownership. Freeze each slice’s contract and fixtures before parallel edits. One owner edits client-core, one edits the desktop harness. Separate branches only if needed. Review diffs and test evidence before integrating. Launch a fresh reviewer and a fresh desktop verifier after the owners finish. Stop at the first failed gate, fix the cause, rerun that gate and the preceding regression. No downstream slice depends on an unverified change.

Read the installed Effect AGENTS.md, Tear skill and relevant SDK sources before implementing. For each slice start with a failing behaviour test, make it pass, then check negative cases, restart and prior flows. Run bun run typecheck, bun run lint and bun run test:server for server changes. Run bun run test:client, bun run clippy and bun run fmt:check for Rust. Run bun run test:tear for every stateful server change and bun run e2e:desktop for every visible change. Require bun run ready on the integrated tree before each commit. Save commands, exit codes and failing replay seeds. Never use a screenshot alone as correctness evidence.

## Ordered slices

Within each row A, B and C can run concurrently after contract freeze. The coordinator integrates and verifies before starting the next row.

| Slice | A | B | C | Exit evidence |
| --- | --- | --- | --- | --- |
| 0. Baseline | Capture old SQLite fixture and current 409 behaviour | Inventory current Rust events, streams and scripts | Build deterministic scripted provider and clock fixtures using test layers | Existing ready gate green. Repeatable old-room round trip and baseline PNG. No live keys. |
| 1. Contract and storage | Add durable request/task links, revisions and migration | Update Rust decoding and fixture tests | Test populated upgrade, restart, orphan rows and deletion | Old history reads unchanged. New and legacy payloads round-trip. Existing app still works. |
| 2. Concurrent sends | Accept idempotent submissions, derive room status and recover all pending requests | Key client streams by reply and room, keep composer usable | Drive two interleaved responses and reversed completion through real HTTP and events | Both visible together, reply B closes before A, A survives reconnect. Deletion stays guarded. Replace obsolete 409 and one-pending invariants atomically. |
| 3. Flat delegation | Task machine, sequential runner, progress records and provider capability limits | Front Desk structured proposals, validation and bounded correction | Provisional memory layer, exact historical lookup and semantic fixtures | Ask for meal plan and rice, then an untagged correction. Exactly two threads. No nested worker. Old result cannot overwrite revision. |
| 4. Conversation and selection | Batch reads, partial answer and quoted follow-up | Client-core drafts, references, quote navigation and panel intents | Rune task rows and composer visuals against frozen intents | Live panel selection, retry, stacking and out-of-order replies. No draft loss or unsolicited completion flood. |
| 5. Decisions and recovery | Decision validation, operation journal and fake external service | Attention events, history, deadline policy and deduplication | Desktop decision, urgent, unknown and history views | Kill and restart at every write boundary. No blind retry. Verify visible decisions and history states. |
| 6. Cross-room coordination | Scoped reads through both desks | Transactional dependency cycle checks and revision ordering | Multi-room E2E fixtures and account-isolation negatives | Calendar read succeeds automatically. Wrong owner, direct sibling access, write-through-read and three-room cycle fail. |
| 7. Release evidence | Replay semantic cases and fault injection against integrated services | Complete screenshot gallery and inspect every state | Independent review of migration, recovery, authority, accessibility and regressions | Clean ready receipt, seed log, gallery, coverage manifest and documented limitations. |

If parallel work in a row would touch the same module, sequence those edits under one owner. Avoid a second fake implementation of the business logic. Script only provider outputs, time, faults and remote outcomes.

## Desktop evidence contract

Extend scripts/e2e-desktop.ts and the existing client/apps/desktop headless Rune scripts. Run the real desktop binary against a real local server and isolated SQLite database. Hold provider results behind test barriers, advance a test clock, wait for an observable event or tree condition, then capture --snap and --tree. Use one scripted checkpoint per invocation if necessary. Keep controls out of production endpoints. Static scenes may supplement coverage for layout but cannot replace a live transition test.

Each semicolon-separated checkpoint below needs its own PNG, tree and assertion. Enumerate them as stable IDs in a test manifest. Fail the suite for missing, empty or unreadable captures, unexpected tree warnings, leaked secrets, mismatched IDs or missing assertions. Check API state and event counts as well as text. Extend the manifest whenever a new visible enum case or error appears.

| Family | Required checkpoints |
| --- | --- |
| Room and transport | Empty room; loading; ready history; sending; send failed with draft retained; retry accepted; reconnecting; recovered; switch rooms with independent drafts |
| Concurrency | One stream; two streams; second finished first; both finished; unrelated reply while typing; duplicate receipt suppressed |
| Tasks | Pending; working; blocked with reason; needs input; failed; retrying; completed; cancellation requested; cancelled; revised same thread; archived; restored |
| Composer | Text only; one reference; several stacked; overflow scroll; removed reference with text intact; selection status changes; references only; section reply; whole reply |
| Front Desk | Delegation acknowledgement; live status change with unchanged prose; clarification; immediate combined answer; delayed partial; quoted final; jump to original; unavailable lookup; exhausted correction |
| Attention | Ten outcomes with zero new messages; Widgets with dot; seen but unresolved; urgent quote; resolved before alert; expired; superseded; declined; confirmed |
| Recovery | Dispatch pending; unknown outcome; reconciled success; confirmed failure; unresolved manual check; stale answer ignored after revision |
| History and scope | Ten-day-old exact quote; missing source; automatic calendar read; denied out-of-scope operation; cycle explanation |

For internally distinct outcomes with identical pixels, link the same visible state to separate API assertions and traces. Do not invent screens to expose internals. Include narrow right panel, long names, high text scale, light/dark themes and keyboard focus for changed layouts. Verify scrolling, focus return, accessible names, clipping and contrast manually in the rendered images. Save a local HTML contact sheet under .artifacts/front-desk/ with thumbnails linking to full PNGs, trees, scenario IDs, expected outcomes and test receipts. Hand back the gallery and individual failures. Never upload private user data.

## Verification beyond screenshots

* Extend packages/server/test/front-desk.tear.ts and related room/AI E2Es. Use per-trial ConfigProvider databases, concurrency 2 and snapshot invariants. Plant an intentional bug per changed lifecycle, observe shrinking, replay the reported seed, revert and rerun. Preserve failing replay commands. Cover duplicate submission, interleaved deltas, simultaneous cancellation and approval, corrections during reads, stale delivery, retries and dependency cycles.
* For requests AB, BC and AC, answers A from AB and C from BC cannot close AC. Count at most one late quote per request. Test zero, one and multiple unresolved lookups, final cutoff and results after cutoff. Confirm five failures, three input requests and two completions generate zero routine chat messages.
* Run subprocess crash tests around dispatch intent, remote commit and local acknowledgement, before and after each commit. Separately simulate delayed remote commits, unavailable or inconclusive lookup, duplicate callbacks, reconnection and cancellation after dispatch. Assert recorded effects against an independent fake remote ledger. Avoid real purchases and external messages.
* Test unknown operations, duplicate JSON keys, malformed payloads, wrong owner, mismatched target, stale version, attempts to spawn or approve, repeated invalid output and provider failure at each step. Check that capabilities come from trusted state. Test exact quote lookup after changing the memory layer with unchanged caller tests.
* Keep deterministic CI independent of model quality. Before wiring a live provider, replay structured fixtures. Once authorized, compare real models on identical synthetic conversations, then repeat against the implementation. Measure correct target, new versus follow-up, clarification, completion, latency and cost separately from invalid actions accepted (zero). Record model identity and failures. No live provider is required by ready.
* Earlier scratch models covered 50 states in six TLA+ checks and 2,132 states across additional bounded models. The 768 targeted checks and 23 detected mutations are design evidence only. The routing harness supplied intent labels, the history fixture used direct keys, and the mock remote had immediate visibility. None establishes language understanding, live-provider safety or production coverage. Port the cases into actual services before claiming parity.
