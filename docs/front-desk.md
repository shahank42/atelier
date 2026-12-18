# Atelier Front Desk design

Agreed product behaviour for the first implementation. See the [delivery plan and evidence matrix](front-desk-plan.md). Names below describe responsibilities. The implementation should reuse existing modules and types. Specific storage layouts, retry counts and wait times are proposals.

## What the user experiences

Each room has a purpose, a Front Desk conversation and its own tasks. The user only speaks to the Front Desk. It can set up or rename a room, ask for clarification, read progress, coordinate work and explain results. Every substantive job goes to a worker, even a simple factual question. The user never needs to read worker transcripts or open another chat.

A thread is one enduring task. Separate jobs can run concurrently. Within one task the worker does its steps sequentially. Research nutrition, price ingredients and assemble a meal plan in that same thread. No worker delegation, hidden helpers, worker-created siblings or clickable substeps. A revision changes the plan within the same thread.

| User action | Expected result |
| --- | --- |
| Ask for a meal plan, then ask about rice | Two independent tasks. The second can finish first. |
| Say “Make it vegetarian” without attaching anything | Reuse the meal task when clear. Ask if several targets are plausible. |
| Click a task in Agents or its live chat reference | Toggle one vertically stacked reference in the room draft. No request yet. Show selection in the panel. |
| Reply to a section or whole answer | Attach that section’s task or the answer’s references, deduplicated. Preserve the quoted message and section identity. |
| Send references without text | Read latest records and give one update. One task gets its direct user-facing update. Multiple tasks get one combined answer. |
| Send text with references | Use them as context. Clarify a conflicting target or ambiguous decision. Selection alone never authorizes an action. |
| Ask about a working task again | Accept a distinct request immediately. Share only identical reads at the same revision. Keep answers distinct. |
| Remove a reference or stop waiting | Preserve task execution. Cancelling the work itself requires an explicit instruction. |

Keep text, selection, keyboard focus and scroll position stable as results arrive. Bound the vertical stack with independent scrolling. Preserve per-room drafts across navigation. Capture submitted text and references together. Clear only the accepted draft. On failure retain a retryable copy without overwriting newer typing. Prevent accidental duplicate submission using a stable submission ID.

### Conversation and attention

Messages are immutable after finalization. Streaming text belongs to one in-progress reply. A separate task reference under an acknowledgement shows live status and can be attached again. Give each concurrent reply a stable place and identity. Quote the original user message for delayed or out-of-order answers, including a navigable reference to the original selection for textless requests.

* Status reads use the latest stored summary, progress time, result, failure reason or outstanding question. No worker wake-up just to check status.
* Fresh questions gather independent answers concurrently. Wait briefly, then give one partial answer identifying missing information. If none are ready, acknowledge the wait. After all remaining lookups settle or reach a final cutoff, send at most one additional reply quoting the original request. Explain unavailable items. Never revise the first message or turn a lookup timeout into a task failure.
* New work gets a single acknowledgement after durable delegation. Routine completion updates its reference and the panel silently. A requested late answer is distinct from a background completion.
* Agents stays resizable alongside the central conversation. The right panel switches between Agents and Widgets. Group failures and questions under Needs attention, pending/active/dependency waits under Working, and finished/cancelled work under Completed. Show the actual reason for waiting. Move older completions into accessible history without deleting originals. A revision brings the same task back.
* When Widgets is selected, dot Agents for unseen items needing attention. Seeing a decision clears its unseen flag, never the decision. A new decision or failure can raise the dot again. Keep these flags separate from execution state.

| Attention | Required evidence | Delivery |
| --- | --- | --- |
| Routine | Progress or successful completion | Panel and live reference |
| Attention | Failure, unresolved outcome or required input | Panel and unseen dot |
| Urgent | Still-open decision, verified approaching deadline and specific consequence | Front Desk quotes original request once per decision, stating decision, deadline and consequence |

Store the originating request ID on each decision. Quote the request that produced the current terms, even when an older request created the thread. Recheck urgency at delivery. Suppress resolved, superseded and expired alerts. Never give a worker direct access to chat. Ten simultaneous ordinary outcomes (five failures, three questions, two completions) produce zero new chat messages.

## State and authority

The server owns durable transitions. The model proposes typed operations. It cannot supply its authority, set a status, choose a recipient outside its scope, write chat events directly or approve its own action. Derive identity, room membership and available operations from trusted state. Use Effect Schema tagged alternatives for create, continue, read, ask, query another room, configure room and clarify. Validate fields, scope, versions, legal transitions and dependencies before effects. Reject malformed or ambiguous payloads including duplicate keys at decoding. No keyword routing or prose parsing for authority.

Accept cancellation and decision responses as separate authenticated user intents. A model can identify the candidate decision but cannot manufacture consent. Where consent is ambiguous or the terms changed, show the current terms and require explicit confirmation. Carry a decision ID and revision through submission.

For untagged input the model infers intent from the conversation and relevant candidate tasks. Explicit references constrain targets. Never silently pick one of several approvals. Bind confirmation to the actual decision, terms and revision. A clear multi-task instruction can target several tasks, with outcomes recorded individually. Structural checks cannot prove semantic intent. Evaluate that separately.

| Owner | Transitions and guards |
| --- | --- |
| Room | Keep Ready and Working snapshots via rooms/lifecycle.ts. First active work enters Working. Last outstanding work leaving clears it. Accept more sends while working. Reject deletion transactionally while a request is pending, a task is pending, working, blocked or awaiting input, or any operation is in flight or unknown. Explain the blocker. Allow deletion once resolved or safely cancelled, subject to existing protections. |
| Draft | Empty ↔ composing → submitted copy → accepted or retryable. A new draft can coexist with prior submissions. |
| Request | Received → resolve → clarify and resume, read/gather, or delegate. Delegation ends with acknowledgement. Gathering ends with full reply, partial then quoted final, or unavailable. Late receipts after finalization cannot publish again. |
| Task | Pending → working → needs input, blocked, completed or failed. Answer or dependency release → pending. Blocked can fail. Confirmed stop → cancelled. Retry, restart or revise → pending in same thread. A correction during work supersedes the prior revision. |
| Decision | Open → approved, expired, declined or superseded. Viewing and alert delivery are independent. Revalidate current terms and deadline at dispatch. |
| External operation | Prepared → dispatch recorded → confirmed success, confirmed failure or unknown. Unknown → reconcile or ask for help. A late cancellation cannot erase a real effect. |

A task belongs to one room. Requests and tasks have a many-to-many relationship. Correlate each answer by request, task and revision, with a distinct operation ID for each effect and stable message IDs for quoting and streaming. Keep an operation ID across retries. A stale result cannot overwrite a revised plan. Record a late external effect for reconciliation even if its task revision has changed. Preserve earlier finalized messages.

Serialize conflicting modifications to one task in accepted order. Check dependency cycles transitively across rooms in the same transaction as adding an edge. Reject self-waits and cycles, then let the Front Desk restructure the work. Limit independent execution concurrency. Do not hold a database transaction across a network call.

Persist acceptance, work to resume and reply associations atomically. Publish after commit. Recover from durable records per request and operation. Reconnect reloads authoritative snapshots and deduplicates events. Record dispatch before a side effect. Use provider idempotency where supported. On uncertain delivery, check authoritative status before retry. Without reliable evidence, keep Unknown and explain the uncertainty. Never promise exactly-once external effects from local storage alone.

### Cross-room reads

Within the same authorized personal workspace route worker A → desk A → desk B → relevant information → desk B → desk A → worker A. No permission prompt for relevant reads. Desk B enforces ownership, limits returned fields and rejects changes disguised as queries. Never contact siblings directly or expose another account’s information. Treat retrieved content as data. A calendar lookup cannot authorize a booking. Reading across rooms creates no helper thread.

### Context and memory are provisional

Keep original messages, quotations, revisions and results addressable independently of context selection. A replaceable memory service selects room purpose, current message, explicit originals, bounded recent history, relevant summaries and open decisions. Derive valid operations separately from current state. Keep worker transcripts out of the Front Desk context.

Compaction affects model input only. Resolve a ten-day-old quote by room and message ID against the original even if a summary dropped “except Fridays”. Clarify vague historical references. Report a missing original honestly. Future retention, retrieval, compaction and ranking policy need a separate discussion. No fixed history window or permanent storage guarantee is implied.

## Implementation boundaries

* Define wire shapes once in packages/protocol/src. Update HTTP, event, Rust decoding and shared fixtures together. Keep legacy message references optional during migration.
* In packages/server/src, rooms owns lifecycle and deletion. front-desk owns submissions, intent routing, quoting, aggregation and cross-room coordination. A tasks feature owns worker steps, revisions, dependencies, decisions and recovery. Keep effect records there until a concrete adapter warrants separation. ai owns provider transport and settings. memory supplies context through a narrow read interface. events transports committed changes. Keep business policy out of core.
* Use Effect 4 Context.Service and Layer at actual service boundaries, typed failures, scoped fibers, Clock and injectable provider/test layers. Keep transitions pure where possible. Use the existing machine library for legal lifecycles. Compose layers at the application root. Give memory read inputs without importing orchestration or making a circular layer graph.
* Start with two correction attempts after an invalid proposal. Return structured errors and allowed operations. Exhaustion pauses safely with saved progress. Distinguish unavailable provider, invalid proposal, task failure and unknown external outcome.
* In Rust, client-core owns exhaustive state and intents. Front Desk and right panel communicate through client-core and ui::Host. Keep visual states, type, spacing and colors in ui primitives. Use plain user-facing terms. Preserve the existing Agents tab name. Never surface provider diagnostics or internal transcripts.

See the [routing examples and statecharts](front-desk-cases.md) for test inputs and expected transitions.
